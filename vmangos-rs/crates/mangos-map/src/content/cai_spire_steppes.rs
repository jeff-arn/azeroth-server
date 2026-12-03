//! Blackrock Spire + Burning Steppes creature scripts (LBRS/UBRS).
//!
//! Lane `cai_spire_steppes`: per-script consts + state (10 `*Ai` structs)
//! and the `Map` bodies for the LBRS/UBRS creature scripts. Shared
//! content-script dispatch (`CreatureScriptAi` variants, `for_script` arms,
//! `creature_script_*` arms) stays in the parent `content` module and routes here.
//!
//! Fork: `vmangos/src/scripts/eastern_kingdoms/burning_steppes/blackrock_spire/`
//! (per-script files cited in the moved census header below).

#[allow(clippy::wildcard_imports)]
use super::*;

// ===== lane cai_spire_steppes (consts + state) =====
// Scratch transcription: Blackrock Spire / Burning Steppes CreatureAI (Tier 3 lane).
// Integration landed: `CreatureScriptAi` variants + `for_script` arms +
// local `*_state_mut` accessors (+ `ai.rs` per-variant accessors) +
// `creature_script_*` dispatcher arms all present (parent routes here).
// Mirror shapes: `content.rs` CreatureAI framework + `ai.rs` CreatureAi.
//
// Per-script header:
// 1. { boss_halycon, Halycon, HalyconAi, reset/update/just_died }
// 2. { boss_highlord_omokk, HighlordOmokk, HighlordOmokkAi, reset/update }
// 3. { boss_overlord_wyrmthalak, OverlordWyrmthalak, OverlordWyrmthalakAi,
//      reset/aggro/update/just_summoned (+ leash helper) }
// 4. { boss_shadow_hunter_voshgajin, ShadowVosh, ShadowVoshAi, reset/update }
// 5. { boss_the_beast, TheBeast, TheBeastAi, reset/update/spell_hit }
// 6. { npc_urok_enforcer, UrokEnforcer, UrokEnforcerAi,
//      reset/update/just_died/movement_inform (+ shared underling fns) }
// 7. { npc_urok_ogre_magus, UrokOgreMagus, UrokOgreMagusAi,
//      reset/update/just_died/movement_inform (same underling shape) }
// 8. { boss_warmaster_voone, WarmasterVoone, WarmasterVooneAi,
//      reset/update/spell_hit_target }
// 9. { npc_blackhand_veteran, BlackhandVeteran, BlackhandVeteranAi,
//      reset/update/just_died }
// 10. { npc_klinfran, Klinfran, KlinfranAi,
//       reset/aggro/update/just_died/spell_hit (+ begin_event/demon_despawn) }
// Reused from `content.rs` (NOT redefined; see notes): `DONE`, `IN_PROGRESS`,
// `BRS_TYPE_ROOM_EVENT`, `BRS_TEMPSUMMON_DEAD_DESPAWN` (= 7, same kind value as
// the fork `TEMPSUMMON_DEAD_DESPAWN` used by `boss_halycon.cpp:79`).

// ---- `boss_halycon.cpp` ----
const HALYCON_SPELL_CROWD_PUMMEL: u32 = 10_887;
const HALYCON_SPELL_MIGHTY_BLOW: u32 = 14_099;
const HALYCON_NPC_GIZRUL: u32 = 10_268;

// ---- `boss_highlord_omokk.cpp` ----
const OMOKK_SPELL_WAR_STOMP: u32 = 24_375;
const OMOKK_SPELL_STRIKE: u32 = 18_368;
const OMOKK_SPELL_REND: u32 = 18_106;
const OMOKK_SPELL_SUNDER_ARMOR: u32 = 24_317;
const OMOKK_SPELL_KNOCKAWAY: u32 = 20_686;
const OMOKK_SPELL_SLOW: u32 = 22_356;

// ---- `boss_overlord_wyrmthalak.cpp` ----
const WYRM_SPELL_BLAST_WAVE: u32 = 11_130;
const WYRM_SPELL_SHOUT: u32 = 23_511;
const WYRM_SPELL_CLEAVE: u32 = 20_691;
const WYRM_SPELL_KNOCKAWAY: u32 = 20_686;
const WYRM_NPC_SPIRESTONE_WARLORD: u32 = 9216;
const WYRM_NPC_SMOLDERTHORN_BERSERKER: u32 = 9268;
const WYRM_TEMPSUMMON_TIMED_OOC: u32 = 4; // `TEMPSUMMON_TIMED_DESPAWN_OUT_OF_COMBAT`
const WYRM_SUMMON_SPOTS: [[f32; 4]; 2] = [
    [-39.355_38, -513.456_5, 88.472_046, 4.679_872],
    [-49.875_88, -511.896_94, 88.195_16, 4.613_114],
];

// ---- `boss_shadow_hunter_voshgajin.cpp` ----
const VOSH_SPELL_CURSE_OF_BLOOD: u32 = 24_673;
const VOSH_SPELL_HEX: u32 = 16_708;
const VOSH_SPELL_CLEAVE: u32 = 20_691;

// ---- `boss_the_beast.cpp` ----
// `SPELL_IMMOLATE` (20294, commented out) and `SPELL_FLAMEBREAK`-era
// `m_uiImmolateTimer` (commented out) are dropped: unused.
const BEAST_SPELL_FLAMEBREAK: u32 = 16_785;
const BEAST_AURA_IMMOLATE: u32 = 15_506;
const BEAST_SPELL_TERRIFYING_ROAR: u32 = 14_100;
const BEAST_SPELL_BERSERKER_CHARGE: u32 = 16_636;
const BEAST_SPELL_FIREBALL: u32 = 16_788;
const BEAST_SPELL_FIREBLAST: u32 = 14_144;
const BEAST_SPELL_SUMMON_FINKLE: u32 = 16_710;
const BEAST_SPELL_EFFECT_SKINNING: u32 = 95; // fork `SpellDefines.h:306`

// ---- `boss_urok.cpp` (underling arms only; GO + event kinds excluded) ----
// `SPELL_DECLENCHER_DEFIS` (16447), `SPELL_UROK_SUMMONED` (16473),
// `SPELL_UROK_ADD_SUMMONED` (16562), `SPELL_KILL_UROK_ADD` (16452),
// `SPELL_DESTROY_SPEAR2` (16558), `SPELL_BLOODLUST` (6742), `SPELL_SLOW`
// (13747), `SPELL_ARCANE_BOLT` (15979), `GO_SUMMON_CIRCLE` (175571),
// `GO_AUTEL_OFFRANDES` (175621), `NPC_UROK_MASSACRER` (10601),
// `NPC_UROK_MAGE` (10602), `NPC_UROK_DOOMHOWL` (10584) are dropped: only
// read by the GO/event arms (no CreatureAI transcription).
pub(crate) const UROK_GO_CHALLENGE: u32 = 175_584;
const UROK_SPELL_DESTROY_SPEAR: u32 = 16_557;

// ---- `boss_warmaster_voone.cpp` ----
const VOONE_SPELL_SNAP_KICK: u32 = 15_618;
const VOONE_SPELL_CLEAVE: u32 = 15_284;
const VOONE_SPELL_UPPERCUT: u32 = 10_966;
const VOONE_SPELL_MORTAL_STRIKE: u32 = 15_708;
const VOONE_SPELL_PUMMEL: u32 = 15_615;
const VOONE_SPELL_THROW_AXE: u32 = 16_075;
const VOONE_SPELL_UNARMED_PASSIVE: u32 = 16_076;
const VOONE_VIRTUAL_ITEM_AXE: u32 = 12_348;

// ---- `ubrs_trash.cpp` (`npc_blackhand_veteran`) ----
const VETERAN_SPELL_CHARGE_BOUCLIER: u32 = 15_749;
const VETERAN_SPELL_COUP_BOUCLIER: u32 = 11_972;
const VETERAN_SPELL_FRAPPE: u32 = 14_516;

// ---- `burning_steppes.cpp` (`npc_klinfran` only; escort arm excluded) ----
// `SPELL_FOOLS_PLIGHT` (23504), `SPELL_CAPTURE_GRARK` (14250),
// `NPC_BLACKHAND_*` / `NPC_GRARK_*` / gossip + quest + escort ids are
// dropped: only read by the escort / gossip / quest / dummy arms.
const KLINFRAN_SPELL_DEMONIC_FRENZY: u32 = 23_257;
const KLINFRAN_SPELL_ENTROPIC_STING: u32 = 23_260;
const KLINFRAN_SPELL_SCORPID_STING_R4: u32 = 14_277; // fork raw `14277`
/// `CLASS_HUNTER` (u8 3; `trainer.rs` pattern: lane-local class const).
const KLINFRAN_CLASS_HUNTER: u8 = 3;
const KLINFRAN_NPC_NELSON_THE_NICE: u32 = 14_529;
const KLINFRAN_NPC_KLINFRAN_THE_CRAZED: u32 = 14_534;
/// `UNIT_NPC_FLAG_GOSSIP` (Nelson reset arm).
const KLINFRAN_UNIT_NPC_FLAG_GOSSIP: u32 = 0x1;
const KLINFRAN_NPC_THE_CLEANER: u32 = 14_503;
const KLINFRAN_TEMPSUMMON_TIMED_OR_DEAD: u32 = 1; // `TEMPSUMMON_TIMED_OR_DEAD_DESPAWN`
const KLINFRAN_EMOTE_FRENZY: i32 = 7797;

/// `boss_halyconAI` state (fork member order).
pub(crate) struct HalyconAi {
    crowd_pummel_timer_ms: u32,
    mighty_blow_timer_ms: u32,
    summoned: bool,
}

impl HalyconAi {
    pub(super) fn new() -> Self {
        Self {
            crowd_pummel_timer_ms: 0,
            mighty_blow_timer_ms: 0,
            summoned: false,
        }
    }
}

/// `boss_highlordomokkAI` state (fork member order).
#[allow(clippy::struct_field_names)]
pub(crate) struct HighlordOmokkAi {
    war_stomp_timer_ms: u32,
    strike_timer_ms: u32,
    rend_timer_ms: u32,
    sunder_armor_timer_ms: u32,
    knockaway_timer_ms: u32,
    slow_timer_ms: u32,
}

impl HighlordOmokkAi {
    pub(super) fn new() -> Self {
        Self {
            war_stomp_timer_ms: 0,
            strike_timer_ms: 0,
            rend_timer_ms: 0,
            sunder_armor_timer_ms: 0,
            knockaway_timer_ms: 0,
            slow_timer_ms: 0,
        }
    }
}

/// `boss_overlordwyrmthalakAI` state (fork member order).
pub(crate) struct OverlordWyrmthalakAi {
    blast_wave_timer_ms: u32,
    shout_timer_ms: u32,
    cleave_timer_ms: u32,
    knockaway_timer_ms: u32,
    summoned: bool,
    pulled_by_pet: bool,
    leash_check_ms: u32,
}

impl OverlordWyrmthalakAi {
    pub(super) fn new() -> Self {
        Self {
            blast_wave_timer_ms: 0,
            shout_timer_ms: 0,
            cleave_timer_ms: 0,
            knockaway_timer_ms: 0,
            summoned: false,
            pulled_by_pet: false,
            leash_check_ms: 0,
        }
    }
}

/// `boss_shadowvoshAI` state (fork member order).
#[allow(clippy::struct_field_names)]
pub(crate) struct ShadowVoshAi {
    curse_of_blood_timer_ms: u32,
    hex_timer_ms: u32,
    cleave_timer_ms: u32,
}

impl ShadowVoshAi {
    pub(super) fn new() -> Self {
        Self {
            curse_of_blood_timer_ms: 0,
            hex_timer_ms: 0,
            cleave_timer_ms: 0,
        }
    }
}

/// `boss_thebeastAI` state (fork member order).
#[allow(clippy::struct_field_names)]
pub(crate) struct TheBeastAi {
    flamebreak_timer_ms: u32,
    terrifying_roar_timer_ms: u32,
    berserker_charge_timer_ms: u32,
    fireball_timer_ms: u32,
    fire_blast_timer_ms: u32,
}

impl TheBeastAi {
    pub(super) fn new() -> Self {
        Self {
            flamebreak_timer_ms: 0,
            terrifying_roar_timer_ms: 0,
            berserker_charge_timer_ms: 0,
            fireball_timer_ms: 0,
            fire_blast_timer_ms: 0,
        }
    }
}

/// `urokUnderlingAI` shared state, one copy per concrete script
/// (fork member order: `timer`, `guidMound`).
pub(crate) struct UrokEnforcerAi {
    timer_ms: u32,
    #[allow(dead_code)] // fork field; reader unmodeled (see lane unresolved)
    mound: ObjectGuid,
}

impl UrokEnforcerAi {
    pub(super) fn new() -> Self {
        Self {
            timer_ms: 0,
            mound: ObjectGuid::EMPTY,
        }
    }
}

/// `urokUnderlingAI` shared state (`npc_urok_ogre_magus` copy).
pub(crate) struct UrokOgreMagusAi {
    timer_ms: u32,
    #[allow(dead_code)] // fork field; reader unmodeled (see lane unresolved)
    mound: ObjectGuid,
}

impl UrokOgreMagusAi {
    pub(super) fn new() -> Self {
        Self {
            timer_ms: 0,
            mound: ObjectGuid::EMPTY,
        }
    }
}

/// `boss_warmastervooneAI` state (fork member order).
pub(crate) struct WarmasterVooneAi {
    snap_kick_timer_ms: u32,
    cleave_timer_ms: u32,
    uppercut_timer_ms: u32,
    mortal_strike_timer_ms: u32,
    pummel_timer_ms: u32,
    throw_axe_timer_ms: u32,
    axes_thrown_count: u32,
}

impl WarmasterVooneAi {
    pub(super) fn new() -> Self {
        Self {
            snap_kick_timer_ms: 0,
            cleave_timer_ms: 0,
            uppercut_timer_ms: 0,
            mortal_strike_timer_ms: 0,
            pummel_timer_ms: 0,
            throw_axe_timer_ms: 0,
            axes_thrown_count: 0,
        }
    }
}

/// `npc_blackhand_veteranAI` state (fork member order; the
/// `m_pInstance` pointer is read through the instance accessor
/// at the use site instead).
pub(crate) struct BlackhandVeteranAi {
    charge_timer_ms: u32,
    coup_timer_ms: u32,
    frappe_timer_ms: u32,
    first_charge_done: bool,
}

impl BlackhandVeteranAi {
    pub(super) fn new() -> Self {
        Self {
            charge_timer_ms: 0,
            coup_timer_ms: 0,
            frappe_timer_ms: 0,
            first_charge_done: false,
        }
    }
}

/// `npc_klinfranAI` state (fork member order).
pub(crate) struct KlinfranAi {
    transform_timer_ms: u32,
    transform_emote_timer_ms: u32,
    transform: bool,
    hunter: ObjectGuid,
    demonic_frenzy_timer_ms: u32,
    despawn_timer_ms: u32,
}

impl KlinfranAi {
    pub(super) fn new() -> Self {
        Self {
            transform_timer_ms: 0,
            transform_emote_timer_ms: 0,
            transform: false,
            hunter: ObjectGuid::EMPTY,
            demonic_frenzy_timer_ms: 0,
            despawn_timer_ms: 0,
        }
    }
}

impl Map {
    fn halycon_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut HalyconAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::Halycon(s)) => Some(s),
            _ => None,
        }
    }

    fn highlord_omokk_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut HighlordOmokkAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::HighlordOmokk(s)) => Some(s),
            _ => None,
        }
    }

    fn overlord_wyrmthalak_state_mut(
        &mut self,
        guid: ObjectGuid,
    ) -> Option<&mut OverlordWyrmthalakAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::OverlordWyrmthalak(s)) => Some(s),
            _ => None,
        }
    }

    fn shadow_vosh_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut ShadowVoshAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::ShadowVosh(s)) => Some(s),
            _ => None,
        }
    }

    fn the_beast_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut TheBeastAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::TheBeast(s)) => Some(s),
            _ => None,
        }
    }

    fn urok_enforcer_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut UrokEnforcerAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::UrokEnforcer(s)) => Some(s),
            _ => None,
        }
    }

    fn urok_ogre_magus_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut UrokOgreMagusAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::UrokOgreMagus(s)) => Some(s),
            _ => None,
        }
    }

    fn warmaster_voone_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut WarmasterVooneAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::WarmasterVoone(s)) => Some(s),
            _ => None,
        }
    }

    fn blackhand_veteran_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut BlackhandVeteranAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::BlackhandVeteran(s)) => Some(s),
            _ => None,
        }
    }

    fn klinfran_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut KlinfranAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::Klinfran(s)) => Some(s),
            _ => None,
        }
    }

    /// `boss_halyconAI::Reset`.
    pub(super) fn halycon_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.halycon_state_mut(guid) {
            s.crowd_pummel_timer_ms = 8000;
            s.mighty_blow_timer_ms = 14_000;
        }
    }

    /// `boss_halyconAI::UpdateAI`.
    pub(super) fn halycon_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let due = {
            let Some(s) = self.halycon_state_mut(guid) else {
                return;
            };
            if s.crowd_pummel_timer_ms < diff_ms {
                true
            } else {
                s.crowd_pummel_timer_ms -= diff_ms;
                false
            }
        };
        if due
            && self.do_cast_spell_if_can(guid, HALYCON_SPELL_CROWD_PUMMEL, CastTarget::Unit(victim))
        {
            if let Some(s) = self.halycon_state_mut(guid) {
                s.crowd_pummel_timer_ms = 14_000;
            }
        }
        let due = {
            let Some(s) = self.halycon_state_mut(guid) else {
                return;
            };
            if s.mighty_blow_timer_ms < diff_ms {
                true
            } else {
                s.mighty_blow_timer_ms -= diff_ms;
                false
            }
        };
        if due
            && self.do_cast_spell_if_can(guid, HALYCON_SPELL_MIGHTY_BLOW, CastTarget::Unit(victim))
        {
            if let Some(s) = self.halycon_state_mut(guid) {
                s.mighty_blow_timer_ms = 10_000;
            }
        }
    }

    /// `boss_halyconAI::JustDied`.
    pub(super) fn halycon_just_died(&mut self, guid: ObjectGuid) {
        let summon = self.halycon_state_mut(guid).is_some_and(|s| !s.summoned);
        if !summon {
            return;
        }
        // Fork Gizrul call (boss_halycon.cpp:78, full literal).
        self.monster_say_text(
            guid,
            MonsterSayKind::TextEmote,
            "Halycon lets loose a gutteral growl as her body collapses. A horrifying howl can be heard echoing through the halls of Blackrock Spire. Something is very, very angry.",
            None,
        );
        let gizrul = self.summon_creature(
            HALYCON_NPC_GIZRUL,
            Position::new(-167.58, -382.41, 64.401, 1.563),
            guid,
            BRS_TEMPSUMMON_DEAD_DESPAWN,
            0,
        );
        if let Some(gizrul) = gizrul {
            // `SetHomePosition` (cpp 81): direct field write
            // (home_position precedent in content.rs).
            if let Some(c) = self.creatures.get_mut(&gizrul) {
                c.home_position = Position::new(-172.633, -324.253, 64.401, 4.74);
            }
            self.set_in_combat_with_zone(gizrul);
        }
        if let Some(s) = self.halycon_state_mut(guid) {
            s.summoned = true;
        }
    }

    /// `boss_highlordomokkAI::Reset`.
    pub(super) fn highlord_omokk_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.highlord_omokk_state_mut(guid) {
            s.war_stomp_timer_ms = 15_000;
            s.strike_timer_ms = 10_000;
            s.rend_timer_ms = 14_000;
            s.sunder_armor_timer_ms = 2000;
            s.knockaway_timer_ms = 18_000;
            s.slow_timer_ms = 24_000;
        }
    }

    /// `boss_highlordomokkAI::UpdateAI`.
    #[allow(clippy::too_many_lines)]
    pub(super) fn highlord_omokk_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let due = {
            let Some(s) = self.highlord_omokk_state_mut(guid) else {
                return;
            };
            if s.war_stomp_timer_ms < diff_ms {
                true
            } else {
                s.war_stomp_timer_ms -= diff_ms;
                false
            }
        };
        if due && self.do_cast_spell_if_can(guid, OMOKK_SPELL_WAR_STOMP, CastTarget::SelfCast) {
            if let Some(s) = self.highlord_omokk_state_mut(guid) {
                s.war_stomp_timer_ms = 14_000;
            }
        }
        let due = {
            let Some(s) = self.highlord_omokk_state_mut(guid) else {
                return;
            };
            if s.strike_timer_ms < diff_ms {
                true
            } else {
                s.strike_timer_ms -= diff_ms;
                false
            }
        };
        if due && self.do_cast_spell_if_can(guid, OMOKK_SPELL_STRIKE, CastTarget::Unit(victim)) {
            if let Some(s) = self.highlord_omokk_state_mut(guid) {
                s.strike_timer_ms = 10_000;
            }
        }
        let due = {
            let Some(s) = self.highlord_omokk_state_mut(guid) else {
                return;
            };
            if s.rend_timer_ms < diff_ms {
                true
            } else {
                s.rend_timer_ms -= diff_ms;
                false
            }
        };
        if due && self.do_cast_spell_if_can(guid, OMOKK_SPELL_REND, CastTarget::Unit(victim)) {
            if let Some(s) = self.highlord_omokk_state_mut(guid) {
                s.rend_timer_ms = 18_000;
            }
        }
        let due = {
            let Some(s) = self.highlord_omokk_state_mut(guid) else {
                return;
            };
            if s.sunder_armor_timer_ms < diff_ms {
                true
            } else {
                s.sunder_armor_timer_ms -= diff_ms;
                false
            }
        };
        if due
            && self.do_cast_spell_if_can(guid, OMOKK_SPELL_SUNDER_ARMOR, CastTarget::Unit(victim))
        {
            if let Some(s) = self.highlord_omokk_state_mut(guid) {
                s.sunder_armor_timer_ms = 25_000;
            }
        }
        let due = {
            let Some(s) = self.highlord_omokk_state_mut(guid) else {
                return;
            };
            if s.knockaway_timer_ms < diff_ms {
                true
            } else {
                s.knockaway_timer_ms -= diff_ms;
                false
            }
        };
        if due && self.do_cast_spell_if_can(guid, OMOKK_SPELL_KNOCKAWAY, CastTarget::SelfCast) {
            if let Some(s) = self.highlord_omokk_state_mut(guid) {
                s.knockaway_timer_ms = 12_000;
            }
        }
        let due = {
            let Some(s) = self.highlord_omokk_state_mut(guid) else {
                return;
            };
            if s.slow_timer_ms < diff_ms {
                true
            } else {
                s.slow_timer_ms -= diff_ms;
                false
            }
        };
        if due && self.do_cast_spell_if_can(guid, OMOKK_SPELL_SLOW, CastTarget::SelfCast) {
            if let Some(s) = self.highlord_omokk_state_mut(guid) {
                s.slow_timer_ms = 18_000;
            }
        }
    }

    /// `boss_overlordwyrmthalakAI::Reset`.
    pub(super) fn overlord_wyrmthalak_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.overlord_wyrmthalak_state_mut(guid) {
            s.blast_wave_timer_ms = 20_000;
            s.shout_timer_ms = 2000;
            s.cleave_timer_ms = 6000;
            s.knockaway_timer_ms = 12_000;
            s.summoned = false;
            s.pulled_by_pet = false;
            s.leash_check_ms = 5000;
        }
    }

    /// `boss_overlordwyrmthalakAI::EnterCombat` (fork override body;
    /// the base `ScriptedAI::EnterCombat` is the dispatcher's own work).
    pub(super) fn overlord_wyrmthalak_aggro(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        // Fork pet-exploit guard (cpp 79-81): a pulling pet out of its
        // owner's LOS marks the pull (read by the leash check).
        if let Some(owner) = self.pet_owner(who)
            && !self.units_in_line_of_sight(owner, guid)
            && let Some(s) = self.overlord_wyrmthalak_state_mut(guid)
        {
            s.pulled_by_pet = true;
        }
    }

    /// `boss_overlordwyrmthalakAI::JustSummoned`.
    pub(super) fn overlord_wyrmthalak_just_summoned(
        &mut self,
        guid: ObjectGuid,
        created: ObjectGuid,
    ) {
        let entry = self.creatures.get(&created).map(|c| c.info.entry);
        if entry != Some(WYRM_NPC_SPIRESTONE_WARLORD)
            && entry != Some(WYRM_NPC_SMOLDERTHORN_BERSERKER)
        {
            return;
        }
        if let Some(victim) = self.unit_victim(guid) {
            // Fork: SelectAttackingTarget(RANDOM, 0), default flags (NO_TOTEM) — boss_overlord_wyrmthalak.cpp:70.
            // with victim fallback (cpp 69-73).
            let target = self
                .select_attacking_target(created, 0, 0, 0x100)
                .or(Some(victim));
            if let Some(target) = target {
                self.attack_start(created, target);
            }
        }
    }

    /// `boss_overlordwyrmthalakAI::LeashIfOutOfCombatArea`.
    fn wyrmthalak_leash(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let tick = {
            let Some(s) = self.overlord_wyrmthalak_state_mut(guid) else {
                return;
            };
            if s.leash_check_ms < diff_ms {
                s.leash_check_ms = 3500;
                true
            } else {
                s.leash_check_ms -= diff_ms;
                false
            }
        };
        if !tick {
            return;
        }
        let high = self.unit_position(guid).is_some_and(|p| p.z > 100.0);
        let pulled = self
            .overlord_wyrmthalak_state_mut(guid)
            .is_some_and(|s| s.pulled_by_pet);
        if pulled || high {
            self.enter_evade_mode(guid);
        }
    }

    /// `boss_overlordwyrmthalakAI::UpdateAI`.
    pub(super) fn overlord_wyrmthalak_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Fork order: leash check runs before the spell timers.
        self.wyrmthalak_leash(guid, diff_ms);
        let due = {
            let Some(s) = self.overlord_wyrmthalak_state_mut(guid) else {
                return;
            };
            if s.blast_wave_timer_ms < diff_ms {
                true
            } else {
                s.blast_wave_timer_ms -= diff_ms;
                false
            }
        };
        if due && self.do_cast_spell_if_can(guid, WYRM_SPELL_BLAST_WAVE, CastTarget::SelfCast) {
            if let Some(s) = self.overlord_wyrmthalak_state_mut(guid) {
                s.blast_wave_timer_ms = 20_000;
            }
        }
        let due = {
            let Some(s) = self.overlord_wyrmthalak_state_mut(guid) else {
                return;
            };
            if s.shout_timer_ms < diff_ms {
                true
            } else {
                s.shout_timer_ms -= diff_ms;
                false
            }
        };
        if due && self.do_cast_spell_if_can(guid, WYRM_SPELL_SHOUT, CastTarget::SelfCast) {
            if let Some(s) = self.overlord_wyrmthalak_state_mut(guid) {
                s.shout_timer_ms = 10_000;
            }
        }
        let due = {
            let Some(s) = self.overlord_wyrmthalak_state_mut(guid) else {
                return;
            };
            if s.cleave_timer_ms < diff_ms {
                true
            } else {
                s.cleave_timer_ms -= diff_ms;
                false
            }
        };
        if due && self.do_cast_spell_if_can(guid, WYRM_SPELL_CLEAVE, CastTarget::Unit(victim)) {
            if let Some(s) = self.overlord_wyrmthalak_state_mut(guid) {
                s.cleave_timer_ms = 7000;
            }
        }
        let due = {
            let Some(s) = self.overlord_wyrmthalak_state_mut(guid) else {
                return;
            };
            if s.knockaway_timer_ms < diff_ms {
                true
            } else {
                s.knockaway_timer_ms -= diff_ms;
                false
            }
        };
        if due && self.do_cast_spell_if_can(guid, WYRM_SPELL_KNOCKAWAY, CastTarget::SelfCast) {
            if let Some(s) = self.overlord_wyrmthalak_state_mut(guid) {
                s.knockaway_timer_ms = 14_000;
            }
        }
        let summon = !self
            .overlord_wyrmthalak_state_mut(guid)
            .is_some_and(|s| s.summoned)
            && self.creature_health_percent(guid) < 51.0;
        if summon {
            // Entry alternates warlord / berserker by slot.
            let spots = [
                (WYRM_NPC_SPIRESTONE_WARLORD, WYRM_SUMMON_SPOTS[0]),
                (WYRM_NPC_SMOLDERTHORN_BERSERKER, WYRM_SUMMON_SPOTS[1]),
            ];
            for (entry, spot) in spots {
                self.summon_creature(
                    entry,
                    Position::new(spot[0], spot[1], spot[2], spot[3]),
                    guid,
                    WYRM_TEMPSUMMON_TIMED_OOC,
                    10_000,
                );
            }
            if let Some(s) = self.overlord_wyrmthalak_state_mut(guid) {
                s.summoned = true;
            }
        }
    }

    /// `boss_shadowvoshAI::Reset` (the commented-out ice-armor
    /// cast is dropped with the comment).
    pub(super) fn shadow_vosh_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.shadow_vosh_state_mut(guid) {
            s.curse_of_blood_timer_ms = 2000;
            s.hex_timer_ms = 8000;
            s.cleave_timer_ms = 14_000;
        }
    }

    /// `boss_shadowvoshAI::UpdateAI`.
    pub(super) fn shadow_vosh_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let due = {
            let Some(s) = self.shadow_vosh_state_mut(guid) else {
                return;
            };
            if s.curse_of_blood_timer_ms < diff_ms {
                true
            } else {
                s.curse_of_blood_timer_ms -= diff_ms;
                false
            }
        };
        if due && self.do_cast_spell_if_can(guid, VOSH_SPELL_CURSE_OF_BLOOD, CastTarget::SelfCast) {
            if let Some(s) = self.shadow_vosh_state_mut(guid) {
                s.curse_of_blood_timer_ms = 45_000;
            }
        }
        // Fork `Hex`: on due with a random target the cast fires and
        // the timer `+= 15000` (no reset on failure, no decrement).
        let hex_due = {
            let Some(s) = self.shadow_vosh_state_mut(guid) else {
                return;
            };
            if s.hex_timer_ms < diff_ms {
                true
            } else {
                s.hex_timer_ms -= diff_ms;
                false
            }
        };
        if hex_due {
            // Fork: SelectAttackingTarget(RANDOM, 0), default flags (NO_TOTEM) — boss_shadow_hunter_voshgajin.cpp:68.
            if let Some(target) = self.select_attacking_target(guid, 0, 0, 0x100) {
                self.do_cast_spell_if_can(guid, VOSH_SPELL_HEX, CastTarget::Unit(target));
                if let Some(s) = self.shadow_vosh_state_mut(guid) {
                    s.hex_timer_ms = s.hex_timer_ms.wrapping_add(15_000);
                }
            }
        }
        let due = {
            let Some(s) = self.shadow_vosh_state_mut(guid) else {
                return;
            };
            if s.cleave_timer_ms < diff_ms {
                true
            } else {
                s.cleave_timer_ms -= diff_ms;
                false
            }
        };
        if due && self.do_cast_spell_if_can(guid, VOSH_SPELL_CLEAVE, CastTarget::Unit(victim)) {
            if let Some(s) = self.shadow_vosh_state_mut(guid) {
                s.cleave_timer_ms = 7000;
            }
        }
    }

    /// `boss_thebeastAI::Reset` (`urand` rolls run here, as in the fork).
    pub(super) fn the_beast_reset(&mut self, guid: ObjectGuid) {
        let flamebreak = self.rng.urand(8000, 12_000);
        let fire_blast = self.rng.urand(8000, 11_000);
        if let Some(s) = self.the_beast_state_mut(guid) {
            s.flamebreak_timer_ms = flamebreak;
            s.terrifying_roar_timer_ms = 13_000;
            s.berserker_charge_timer_ms = 0;
            s.fireball_timer_ms = 10_000;
            s.fire_blast_timer_ms = fire_blast;
        }
    }

    /// `boss_thebeastAI::SpellHit` (routed via `creature_script_spell_hit`).
    pub(super) fn the_beast_spell_hit(
        &mut self,
        _guid: ObjectGuid,
        caster: ObjectGuid,
        spell_id: u32,
    ) {
        let skinned = self
            .stores
            .spells
            .get(spell_id)
            .is_some_and(|s| s.effects[0].effect == BEAST_SPELL_EFFECT_SKINNING);
        if skinned {
            // `pCaster->CastSpell(pCaster, SPELL_SUMMON_FINKLE, true)` (cpp 62).
            let _ = self.cast_spell(
                caster,
                BEAST_SPELL_SUMMON_FINKLE,
                CastTarget::SelfCast,
                CastOptions {
                    triggered: true,
                    skip_known: true,
                    ..Default::default()
                },
            );
        }
    }

    /// `boss_thebeastAI::UpdateAI`.
    #[allow(clippy::too_many_lines)]
    pub(super) fn the_beast_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Fork order: the immolate-aura upkeep runs before the
        // hostile-target check (cpp 67-68).
        if !self.bot_has_aura(guid, BEAST_AURA_IMMOLATE) {
            // `CastSpell(me, AURA_IMMOLATE, true)` (cpp 68).
            let _ = self.cast_spell(
                guid,
                BEAST_AURA_IMMOLATE,
                CastTarget::SelfCast,
                CastOptions {
                    triggered: true,
                    skip_known: true,
                    ..Default::default()
                },
            );
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let due = {
            let Some(s) = self.the_beast_state_mut(guid) else {
                return;
            };
            if s.flamebreak_timer_ms < diff_ms {
                true
            } else {
                s.flamebreak_timer_ms -= diff_ms;
                false
            }
        };
        if due && self.do_cast_spell_if_can(guid, BEAST_SPELL_FLAMEBREAK, CastTarget::SelfCast) {
            let next = self.rng.urand(14_000, 20_000);
            if let Some(s) = self.the_beast_state_mut(guid) {
                s.flamebreak_timer_ms = next;
            }
        }
        let due = {
            let Some(s) = self.the_beast_state_mut(guid) else {
                return;
            };
            if s.terrifying_roar_timer_ms < diff_ms {
                true
            } else {
                s.terrifying_roar_timer_ms -= diff_ms;
                false
            }
        };
        if due && self.do_cast_spell_if_can(guid, BEAST_SPELL_TERRIFYING_ROAR, CastTarget::SelfCast)
        {
            let next = self.rng.urand(16_000, 18_000);
            if let Some(s) = self.the_beast_state_mut(guid) {
                s.terrifying_roar_timer_ms = next;
            }
        }
        // Fork `Berserker Charge` uses `<= diff` (cpp 104); the
        // zeroed timer fires on the first tick against the victim
        // (cpp 107-108), then against a random target at index 1.
        let charge_due = {
            let Some(s) = self.the_beast_state_mut(guid) else {
                return;
            };
            if s.berserker_charge_timer_ms <= diff_ms {
                true
            } else {
                s.berserker_charge_timer_ms -= diff_ms;
                false
            }
        };
        if charge_due {
            let first = self
                .the_beast_state_mut(guid)
                .is_some_and(|s| s.berserker_charge_timer_ms == 0);
            // Fork: SelectAttackingTarget(RANDOM, 1), default flags (NO_TOTEM) — boss_the_beast.cpp:106.
            let target = if first {
                Some(victim)
            } else {
                self.select_attacking_target(guid, 0, 1, 0x100)
            };
            if let Some(target) = target
                && self.do_cast_spell_if_can(
                    guid,
                    BEAST_SPELL_BERSERKER_CHARGE,
                    CastTarget::Unit(target),
                )
            {
                let next = self.rng.urand(15_000, 20_000);
                if let Some(s) = self.the_beast_state_mut(guid) {
                    s.berserker_charge_timer_ms = next;
                }
            }
        }
        // Fork `Fireball`: on due with a random target at index 1
        // the cast fires and re-arms `urand(10000, 12000)` (cpp 116-127).
        let fireball_due = {
            let Some(s) = self.the_beast_state_mut(guid) else {
                return;
            };
            if s.fireball_timer_ms < diff_ms {
                true
            } else {
                s.fireball_timer_ms -= diff_ms;
                false
            }
        };
        if fireball_due {
            // Fork: SelectAttackingTarget(RANDOM, 1), default flags (NO_TOTEM) — boss_the_beast.cpp:119.
            if let Some(target) = self.select_attacking_target(guid, 0, 1, 0x100)
                && self.do_cast_spell_if_can(guid, BEAST_SPELL_FIREBALL, CastTarget::Unit(target))
            {
                let next = self.rng.urand(10_000, 12_000);
                if let Some(s) = self.the_beast_state_mut(guid) {
                    s.fireball_timer_ms = next;
                }
            }
        }
        let due = {
            let Some(s) = self.the_beast_state_mut(guid) else {
                return;
            };
            if s.fire_blast_timer_ms < diff_ms {
                true
            } else {
                s.fire_blast_timer_ms -= diff_ms;
                false
            }
        };
        if due && self.do_cast_spell_if_can(guid, BEAST_SPELL_FIREBLAST, CastTarget::Unit(victim)) {
            let next = self.rng.urand(14_000, 20_000);
            if let Some(s) = self.the_beast_state_mut(guid) {
                s.fire_blast_timer_ms = next;
            }
        }
    }

    /// `urokUnderlingAI::Reset` (`npc_urok_enforcer` copy).
    pub(super) fn urok_enforcer_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.urok_enforcer_state_mut(guid) {
            s.timer_ms = 0;
        }
    }

    /// `urokUnderlingAI::Reset` (`npc_urok_ogre_magus` copy).
    pub(super) fn urok_ogre_magus_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.urok_ogre_magus_state_mut(guid) {
            s.timer_ms = 0;
        }
    }

    /// `urokUnderlingAI::HitBanner` shared shape: nearest
    /// `GO_CHALLENGE_UROK` within `CONTACT_DISTANCE + 1` takes
    /// the position-targeted spear, else the caller walks to it.
    fn urok_hit_banner(&mut self, guid: ObjectGuid) -> bool {
        let me = self.unit_position(guid).unwrap_or_default();
        let near = self
            .gameobjects
            .iter()
            .filter(|(_, g)| g.info.id == UROK_GO_CHALLENGE)
            .filter_map(|(g, _)| {
                self.object_position(*g).map(|p| {
                    let dx = p.x - me.x;
                    let dy = p.y - me.y;
                    (*g, dx * dx + dy * dy)
                })
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            // `CONTACT_DISTANCE + 1` (cpp: `CONTACT_DISTANCE` is 0.5).
            .filter(|(_, d)| *d <= 1.5 * 1.5)
            .map(|(g, _)| g);
        let Some(go) = near else {
            return false;
        };
        let Some(p) = self.object_position(go) else {
            return false;
        };
        // `CastSpell(x, y, z, SPELL_DESTROY_SPEAR, false)` (cpp 192).
        self.do_cast_spell_if_can(
            guid,
            UROK_SPELL_DESTROY_SPEAR,
            CastTarget::Dest(Position::new(p.x, p.y, p.z, 0.0)),
        );
        true
    }

    /// `urokUnderlingAI::UpdateAI` OOC banner arm shared shape
    /// (fork order: banner work runs when targetless, then return).
    /// Returns true when the caller should continue into combat.
    fn urok_underling_timer(&self, guid: ObjectGuid) -> u32 {
        self.ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::UrokEnforcer(s)) => Some(s.timer_ms),
                Some(CreatureScriptAi::UrokOgreMagus(s)) => Some(s.timer_ms),
                _ => None,
            })
            .unwrap_or(0)
    }

    fn urok_set_underling_timer(&mut self, guid: ObjectGuid, value: u32) {
        if let Some(ai) = self.ai.get_mut(&guid) {
            match &mut ai.script {
                Some(CreatureScriptAi::UrokEnforcer(s)) => {
                    s.timer_ms = value;
                }
                Some(CreatureScriptAi::UrokOgreMagus(s)) => {
                    s.timer_ms = value;
                }
                _ => {}
            }
        }
    }

    fn urok_banner_update(&mut self, guid: ObjectGuid, diff_ms: u32) -> bool {
        if self.get_hostile_target(guid).is_some() {
            return true;
        }
        let timer = self.urok_underling_timer(guid);
        if timer >= diff_ms {
            self.urok_set_underling_timer(guid, timer.saturating_sub(diff_ms));
            return false;
        }
        if self.urok_hit_banner(guid) {
            self.urok_set_underling_timer(guid, 11_000);
            return false;
        }
        // Fork `GetContactPoint(challenge banner, CONTACT_DISTANCE)`
        // + `MovePoint(2, ..., MOVE_PATHFINDING)` (cpp 200-204).
        if let Some(banner) = self.nearest_gameobject_with_entry(guid, UROK_GO_CHALLENGE, 50.0)
            && let Some(dest) = self.contact_point(guid, banner, CONTACT_DISTANCE)
        {
            self.creature_move_point(guid, 2, dest, crate::motion::MOVE_PATHFINDING, 0.0, 0.0);
        }
        self.urok_set_underling_timer(guid, 10_000);
        false
    }

    /// `urokUnderlingAI::UpdateAI` (`npc_urok_enforcer` copy).
    pub(super) fn urok_enforcer_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        if !self.urok_banner_update(guid, diff_ms) {
            return;
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Fork `UpdateSpellsList(uiDiff)` guarded on a non-empty list
        // (cpp 214-215).
        if self.ai.get(&guid).is_some_and(|ai| !ai.spells.is_empty()) {
            self.update_spells_list(guid, victim, diff_ms);
        }
    }

    /// `urokUnderlingAI::UpdateAI` (`npc_urok_ogre_magus` copy).
    pub(super) fn urok_ogre_magus_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        if !self.urok_banner_update(guid, diff_ms) {
            return;
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Fork `UpdateSpellsList(uiDiff)` guarded on a non-empty list
        // (cpp 228-229).
        if self.ai.get(&guid).is_some_and(|ai| !ai.spells.is_empty()) {
            self.update_spells_list(guid, victim, diff_ms);
        }
    }

    /// `urokUnderlingAI::JustDied` (`npc_urok_enforcer` copy; routed via
    /// `creature_script_just_died`).
    #[allow(clippy::unused_self)]
    pub(super) fn urok_enforcer_just_died(&mut self, guid: ObjectGuid) {
        // NEEDS-MAP-HELPER: mound link `SetMoundGuid` (cpp `DefineGoChallenge`)
        // has no setter dispatcher, and the `go_urok_challengeAI::
        // UrokUnderlingDied` GO-side hook has no `Map` dispatcher.
        let _ = guid;
    }

    /// `urokUnderlingAI::JustDied` (`npc_urok_ogre_magus` copy; routed via
    /// `creature_script_just_died`).
    #[allow(clippy::unused_self)]
    pub(super) fn urok_ogre_magus_just_died(&mut self, guid: ObjectGuid) {
        // NEEDS-MAP-HELPER: as `urok_enforcer_just_died`.
        let _ = guid;
    }

    /// `urokUnderlingAI::MovementInform` (`npc_urok_enforcer`
    /// copy; `POINT_MOTION_TYPE` filter folds into the
    /// point-motion dispatcher (parent routes here).
    pub(super) fn urok_enforcer_movement_inform(&mut self, guid: ObjectGuid, point_id: u32) {
        if point_id != 2 {
            return;
        }
        // `HitBanner()` sets `timer = 11000` on success (cpp 186-197).
        if self.urok_hit_banner(guid) {
            self.urok_set_underling_timer(guid, 11_000);
        }
    }

    /// `urokUnderlingAI::MovementInform` (`npc_urok_ogre_magus` copy).
    pub(super) fn urok_ogre_magus_movement_inform(&mut self, guid: ObjectGuid, point_id: u32) {
        if point_id != 2 {
            return;
        }
        if self.urok_hit_banner(guid) {
            self.urok_set_underling_timer(guid, 11_000);
        }
    }

    /// `boss_warmastervooneAI::Reset`.
    pub(super) fn warmaster_voone_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.warmaster_voone_state_mut(guid) {
            s.snap_kick_timer_ms = 8000;
            s.cleave_timer_ms = 14_000;
            s.uppercut_timer_ms = 20_000;
            s.mortal_strike_timer_ms = 12_000;
            s.pummel_timer_ms = 32_000;
            s.throw_axe_timer_ms = 1000;
            s.axes_thrown_count = 0;
        }
    }

    /// `boss_warmastervooneAI::SpellHitTarget` (routed via
    /// `creature_script_spell_hit_target`).
    pub(super) fn warmaster_voone_spell_hit_target(
        &mut self,
        guid: ObjectGuid,
        _target: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id != VOONE_SPELL_THROW_AXE {
            return;
        }
        let count = self
            .warmaster_voone_state_mut(guid)
            .map_or(0, |s| s.axes_thrown_count);
        match count {
            0 => {
                // `SetVirtualItem(BASE_ATTACK, 12348)` /
                // `SetVirtualItem(OFF_ATTACK, 0)` (cpp 65-66).
                self.set_virtual_item_by_id(guid, 0, VOONE_VIRTUAL_ITEM_AXE);
                self.set_virtual_item_by_id(guid, 1, 0);
            }
            1 => {
                self.set_virtual_item_by_id(guid, 0, 0);
                self.set_virtual_item_by_id(guid, 1, 0);
                // `CastSpell(me, SPELL_UNARMED_PASSIVE, true)` (cpp 73).
                let _ = self.cast_spell(
                    guid,
                    VOONE_SPELL_UNARMED_PASSIVE,
                    CastTarget::SelfCast,
                    CastOptions {
                        triggered: true,
                        skip_known: true,
                        ..Default::default()
                    },
                );
            }
            _ => {}
        }
        if let Some(s) = self.warmaster_voone_state_mut(guid) {
            s.axes_thrown_count = s.axes_thrown_count.saturating_add(1);
        }
    }

    /// `boss_warmastervooneAI::UpdateAI`.
    #[allow(clippy::too_many_lines)]
    pub(super) fn warmaster_voone_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let due = {
            let Some(s) = self.warmaster_voone_state_mut(guid) else {
                return;
            };
            if s.snap_kick_timer_ms < diff_ms {
                true
            } else {
                s.snap_kick_timer_ms -= diff_ms;
                false
            }
        };
        if due && self.do_cast_spell_if_can(guid, VOONE_SPELL_SNAP_KICK, CastTarget::Unit(victim)) {
            if let Some(s) = self.warmaster_voone_state_mut(guid) {
                s.snap_kick_timer_ms = 6000;
            }
        }
        let due = {
            let Some(s) = self.warmaster_voone_state_mut(guid) else {
                return;
            };
            if s.cleave_timer_ms < diff_ms {
                true
            } else {
                s.cleave_timer_ms -= diff_ms;
                false
            }
        };
        if due && self.do_cast_spell_if_can(guid, VOONE_SPELL_CLEAVE, CastTarget::Unit(victim)) {
            if let Some(s) = self.warmaster_voone_state_mut(guid) {
                s.cleave_timer_ms = 12_000;
            }
        }
        let due = {
            let Some(s) = self.warmaster_voone_state_mut(guid) else {
                return;
            };
            if s.uppercut_timer_ms < diff_ms {
                true
            } else {
                s.uppercut_timer_ms -= diff_ms;
                false
            }
        };
        if due && self.do_cast_spell_if_can(guid, VOONE_SPELL_UPPERCUT, CastTarget::Unit(victim)) {
            if let Some(s) = self.warmaster_voone_state_mut(guid) {
                s.uppercut_timer_ms = 14_000;
            }
        }
        let due = {
            let Some(s) = self.warmaster_voone_state_mut(guid) else {
                return;
            };
            if s.mortal_strike_timer_ms < diff_ms {
                true
            } else {
                s.mortal_strike_timer_ms -= diff_ms;
                false
            }
        };
        if due
            && self.do_cast_spell_if_can(guid, VOONE_SPELL_MORTAL_STRIKE, CastTarget::Unit(victim))
        {
            if let Some(s) = self.warmaster_voone_state_mut(guid) {
                s.mortal_strike_timer_ms = 10_000;
            }
        }
        let due = {
            let Some(s) = self.warmaster_voone_state_mut(guid) else {
                return;
            };
            if s.pummel_timer_ms < diff_ms {
                true
            } else {
                s.pummel_timer_ms -= diff_ms;
                false
            }
        };
        if due && self.do_cast_spell_if_can(guid, VOONE_SPELL_PUMMEL, CastTarget::Unit(victim)) {
            if let Some(s) = self.warmaster_voone_state_mut(guid) {
                s.pummel_timer_ms = 16_000;
            }
        }
        // Fork `ThrowAxe` only ticks while the unarmed aura is absent (cpp 131).
        if !self.bot_has_aura(guid, VOONE_SPELL_UNARMED_PASSIVE) {
            let due = {
                let Some(s) = self.warmaster_voone_state_mut(guid) else {
                    return;
                };
                if s.throw_axe_timer_ms < diff_ms {
                    true
                } else {
                    s.throw_axe_timer_ms -= diff_ms;
                    false
                }
            };
            if due
                && self.do_cast_spell_if_can(guid, VOONE_SPELL_THROW_AXE, CastTarget::Unit(victim))
            {
                if let Some(s) = self.warmaster_voone_state_mut(guid) {
                    s.throw_axe_timer_ms = 8000;
                }
            }
        }
    }

    /// `npc_blackhand_veteranAI::Reset`.
    pub(super) fn blackhand_veteran_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.blackhand_veteran_state_mut(guid) {
            s.charge_timer_ms = 0;
            s.coup_timer_ms = 2000;
            s.frappe_timer_ms = 5000;
            s.first_charge_done = false;
        }
    }

    /// `npc_blackhand_veteranAI::JustDied`.
    pub(super) fn blackhand_veteran_just_died(&mut self, guid: ObjectGuid) {
        // `m_pInstance->SetData64(TYPE_ROOM_EVENT, GetGUID())` (cpp 45-49).
        self.instance_set_data64(BRS_TYPE_ROOM_EVENT, guid);
    }

    /// `npc_blackhand_veteranAI::UpdateAI`. The fork `ManageTimer`
    /// fold (`timer < diff` due with no decrement, else decrement)
    /// is transcribed per timer in the standard shape.
    pub(super) fn blackhand_veteran_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Charge: first cast goes to the victim and sets the flag,
        // later casts to a random target (cpp 56-71).
        let charge_due = {
            let Some(s) = self.blackhand_veteran_state_mut(guid) else {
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
            let first = self
                .blackhand_veteran_state_mut(guid)
                .is_some_and(|s| !s.first_charge_done);
            // Fork: SelectAttackingTarget(RANDOM, 0), default flags (NO_TOTEM) — ubrs_trash.cpp:60.
            let target = if first {
                Some(victim)
            } else {
                self.select_attacking_target(guid, 0, 0, 0x100)
            };
            if let Some(target) = target {
                if first {
                    if let Some(s) = self.blackhand_veteran_state_mut(guid) {
                        s.first_charge_done = true;
                    }
                }
                if self.do_cast_spell_if_can(
                    guid,
                    VETERAN_SPELL_CHARGE_BOUCLIER,
                    CastTarget::Unit(target),
                ) {
                    let next = self.rng.urand(8000, 14_000);
                    if let Some(s) = self.blackhand_veteran_state_mut(guid) {
                        s.charge_timer_ms = next;
                    }
                }
            }
        }
        // Coup: only attempted against a non-melee caster, and only
        // 1-in-4 rolls cast (else the timer stays due, cpp 72-85).
        let coup_due = {
            let Some(s) = self.blackhand_veteran_state_mut(guid) else {
                return;
            };
            if s.coup_timer_ms < diff_ms {
                true
            } else {
                s.coup_timer_ms -= diff_ms;
                false
            }
        };
        if coup_due {
            // Fork: SelectAttackingTarget(RANDOM, 0), default flags (NO_TOTEM) — ubrs_trash.cpp:74
            // plus `IsNonMeleeSpellCasted(false, false, true)` (cpp 76).
            if let Some(target) = self.select_attacking_target(guid, 0, 0, 0x100) {
                // Reduced active-cast check (herod enrage-gate precedent).
                let casting = self.bot_casting_spell(guid).is_some();
                if casting
                    && self.rng.urand(0, 3) == 0
                    && self.do_cast_spell_if_can(
                        guid,
                        VETERAN_SPELL_COUP_BOUCLIER,
                        CastTarget::Unit(target),
                    )
                {
                    if let Some(s) = self.blackhand_veteran_state_mut(guid) {
                        s.coup_timer_ms = 10_000;
                    }
                }
            }
        }
        let frappe_due = {
            let Some(s) = self.blackhand_veteran_state_mut(guid) else {
                return;
            };
            if s.frappe_timer_ms < diff_ms {
                true
            } else {
                s.frappe_timer_ms -= diff_ms;
                false
            }
        };
        if frappe_due {
            // Fork: SelectAttackingTarget(RANDOM, 0), default flags (NO_TOTEM) — ubrs_trash.cpp:88.
            if let Some(target) = self.select_attacking_target(guid, 0, 0, 0x100)
                && self.do_cast_spell_if_can(guid, VETERAN_SPELL_FRAPPE, CastTarget::Unit(target))
            {
                if let Some(s) = self.blackhand_veteran_state_mut(guid) {
                    s.frappe_timer_ms = 6000;
                }
            }
        }
    }

    /// `npc_klinfranAI::Reset`. Fork `Reset` branches on entry
    /// (cpp 444-471); the Nelson arm's respawn/home/teleport/
    /// movement/gossip writes have no helpers (noted inline).
    pub(super) fn klinfran_reset(&mut self, guid: ObjectGuid) {
        let entry = self.creatures.get(&guid).map(|c| c.info.entry);
        if entry == Some(KLINFRAN_NPC_NELSON_THE_NICE) {
            // `SetRespawnDelay/Time(35min)` (cpp 447) + home snap +
            // teleport (cpp 448-449) + gossip flag (cpp 457); the
            // waypoint-motion re-init (cpp 450-456) rides S-41G.
            self.set_creature_respawn_delay(guid, 35 * 60);
            self.set_creature_respawn_time(guid, 35 * 60);
            if let Some(c) = self.creatures.get_mut(&guid) {
                c.home_position = Position::new(-8_318.19, -993.662, 176.956, 5.650_24);
            }
            self.teleport_home(guid);
            let _ = self.object_set_field(
                guid,
                u32::from(offsets::UNIT_NPC_FLAGS),
                KLINFRAN_UNIT_NPC_FLAG_GOSSIP,
            );
            if let Some(s) = self.klinfran_state_mut(guid) {
                s.transform_timer_ms = 10_000;
                s.transform_emote_timer_ms = 5000;
                s.transform = false;
                s.despawn_timer_ms = 0;
            }
        } else if entry == Some(KLINFRAN_NPC_KLINFRAN_THE_CRAZED) {
            let arm = self
                .klinfran_state_mut(guid)
                .map_or(0, |s| s.despawn_timer_ms);
            if let Some(s) = self.klinfran_state_mut(guid) {
                // `20 * MINUTE * IN_MILLISECONDS` (cpp 466).
                if arm == 0 {
                    s.despawn_timer_ms = 1_200_000;
                }
                s.hunter = ObjectGuid::EMPTY;
                s.demonic_frenzy_timer_ms = 5000;
            }
        }
    }

    /// `npc_klinfranAI::BeginEvent` (gossip-select entry; no dispatcher yet).
    #[allow(dead_code)] // NO-DISPATCHER-YET (step-3 remainder)
    fn klinfran_begin_event(&mut self, guid: ObjectGuid, player: ObjectGuid) {
        // Fork event start (burning_steppes.cpp:487-489): motion stop
        // + idle plus npc-flags clear (ported below); the motion stop
        // and the gossip-select dispatch stay (S-41G motion seam +
        // unmodeled dispatcher).
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_NPC_FLAGS), 0);
        if let Some(s) = self.klinfran_state_mut(guid) {
            s.hunter = player;
            s.transform = true;
        }
    }

    /// `npc_klinfranAI::Transform` (called from `UpdateAI` when the
    /// transform timer lapses, cpp 473-482).
    #[allow(clippy::unused_self)]
    fn klinfran_transform(&mut self, guid: ObjectGuid) {
        // Fork `Transform` (burning_steppes.cpp:473-482): entry morph,
        // home to current, idle default movement, motion re-init,
        // then `Reset()`. `UpdateEntry` also swaps display/faction
        // via the template (`creature_update_entry`).
        self.creature_update_entry(guid, KLINFRAN_NPC_KLINFRAN_THE_CRAZED);
        if let Some(pos) = self.object_position(guid) {
            if let Some(c) = self.creatures.get_mut(&guid) {
                c.home_position = pos;
                c.default_movement_type = crate::motion::IDLE_MOTION_TYPE;
            }
        }
        self.motion_initialize(guid);
        self.klinfran_reset(guid);
    }

    /// `npc_klinfranAI::DemonDespawn`.
    fn klinfran_demon_despawn(&mut self, guid: ObjectGuid, triggered: bool) {
        // `SetHomePosition(-8318.19, -993.662, 176.956, 5.65024)` (cpp 520/540):
        // direct field write (home_position precedent in content.rs).
        if let Some(c) = self.creatures.get_mut(&guid) {
            c.home_position = Position::new(-8_318.19, -993.662, 176.956, 5.650_24);
        }
        // `SetRespawnDelay/Time(15min)` + `SaveRespawnTime` (cpp 521-523):
        // saved-row write rides the helper's store event.
        self.set_creature_respawn_delay(guid, 15 * 60);
        self.set_creature_respawn_time(guid, 15 * 60);
        if triggered {
            // `SummonCreature(NPC_THE_CLEANER, pos, GetAngle,
            // TEMPSUMMON_TIMED_OR_DEAD_DESPAWN, 20min)` (cpp 527) plus the
            // threat-list pulse (cpp 530-544): `unit_position` carries the
            // orientation; `enter_combat` covers the combat handshake.
            if let Some(pos) = self.unit_position(guid) {
                let cleaner = self.summon_creature(
                    KLINFRAN_NPC_THE_CLEANER,
                    pos,
                    guid,
                    KLINFRAN_TEMPSUMMON_TIMED_OR_DEAD,
                    1_200_000,
                );
                if let Some(cleaner) = cleaner {
                    let hated = self.threat_targets_sorted(guid);
                    for unit in hated {
                        if self.unit_is_alive(unit) {
                            self.enter_combat(cleaner, unit);
                        }
                    }
                }
            }
        }
        // `ForcedDespawn()` (cpp 547): out now, back on the staged 15min.
        self.despawn_creature_now(guid, 15 * 60);
    }

    /// `npc_klinfranAI::Aggro` (routed via `creature_script_aggro`).
    pub(super) fn klinfran_aggro(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        // Fork also requires the hunter class (cpp 495).
        let mine = self
            .klinfran_state_mut(guid)
            .is_some_and(|s| s.hunter.is_empty() || s.hunter == who);
        if mine && self.unit_class_of(who) == u32::from(KLINFRAN_CLASS_HUNTER) {
            if let Some(s) = self.klinfran_state_mut(guid) {
                s.hunter = who;
            }
        } else {
            self.klinfran_demon_despawn(guid, true);
        }
    }

    /// `npc_klinfranAI::JustDied`.
    pub(super) fn klinfran_just_died(&mut self, guid: ObjectGuid) {
        if let Some(c) = self.creatures.get_mut(&guid) {
            c.home_position = Position::new(-8_318.19, -993.662, 176.956, 5.650_24);
        }
        // Fork DRSS respawn scaling (cpp 508-515): 3h base, pop-scaled,
        // staged + saved (S-41E respawn family).
        let scaled = self.drss_respawn_delay(3 * 3_600);
        self.set_creature_respawn_time(guid, scaled);
    }

    /// `npc_klinfranAI::SpellHit` (routed via `creature_script_spell_hit`).
    pub(super) fn klinfran_spell_hit(
        &mut self,
        guid: ObjectGuid,
        _caster: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id != KLINFRAN_SPELL_SCORPID_STING_R4 {
            return;
        }
        self.cancel_aura(guid, KLINFRAN_SPELL_DEMONIC_FRENZY);
        // `DoCastSpellIfCan(me, SPELL_ENTROPIC_STING, CF_TRIGGERED)` (cpp 555).
        let _ = self.cast_spell(
            guid,
            KLINFRAN_SPELL_ENTROPIC_STING,
            CastTarget::SelfCast,
            CastOptions {
                triggered: true,
                skip_known: true,
                ..Default::default()
            },
        );
    }

    /// `npc_klinfranAI::UpdateAI`.
    pub(super) fn klinfran_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Franklin arm (runs with or without a victim, cpp 562-582).
        let transforming = self.klinfran_state_mut(guid).is_some_and(|s| s.transform);
        if transforming {
            let emote_due = {
                let Some(s) = self.klinfran_state_mut(guid) else {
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
                // Fork point emote (burning_steppes.cpp:568;
                // `EMOTE_ONESHOT_POINT` = 25, one-shot arm).
                self.handle_emote_command(guid, 25);
            }
            let due = {
                let Some(s) = self.klinfran_state_mut(guid) else {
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
                if let Some(s) = self.klinfran_state_mut(guid) {
                    s.transform = false;
                }
                self.klinfran_transform(guid);
            }
        }
        // Despawn arm (cpp 585-594).
        let despawn = self
            .klinfran_state_mut(guid)
            .map_or(0, |s| s.despawn_timer_ms);
        if despawn != 0 {
            if despawn <= diff_ms {
                if self.unit_is_alive(guid) && !self.ai_in_combat(guid) {
                    self.klinfran_demon_despawn(guid, false);
                    return;
                }
            } else if let Some(s) = self.klinfran_state_mut(guid) {
                s.despawn_timer_ms -= diff_ms;
            }
        }
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Fork `getThreatManager().getThreatList().size() > 1`
        // (cpp 599); dead/offline refs stay filtered (recorded deviation).
        if self.threat_targets_sorted(guid).len() > 1 {
            self.klinfran_demon_despawn(guid, true);
            return;
        }
        let due = {
            let Some(s) = self.klinfran_state_mut(guid) else {
                return;
            };
            if s.demonic_frenzy_timer_ms < diff_ms {
                true
            } else {
                s.demonic_frenzy_timer_ms -= diff_ms;
                false
            }
        };
        if due
            && self.do_cast_spell_if_can(guid, KLINFRAN_SPELL_DEMONIC_FRENZY, CastTarget::SelfCast)
        {
            self.do_script_text(KLINFRAN_EMOTE_FRENZY, guid, None, -1);
            if let Some(s) = self.klinfran_state_mut(guid) {
                s.demonic_frenzy_timer_ms = 15_000;
            }
        }
    }
}
