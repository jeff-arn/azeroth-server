//! Bot islands that need no Host API (architecture document
//! §12): formation math ([`formation`]), the combat-event ring
//! buffer and pattern learning ([`CombatEventBuffer`]), and the
//! premade talent tables. The behaviour runner, chat/services,
//! director, and guild/AH systems sit behind the Bot Host API;
//! nothing in these modules touches the world except through the
//! small query traits.

pub mod ah_bot;
pub mod behavior;
pub mod behaviors_class;
pub mod behaviors_shared;
pub mod bench_trace;
pub mod breadcrumb;
pub mod chat;
pub mod chat_pools;
pub mod class_spells;
pub mod class_spells_table;
pub mod combat_events;
pub mod context;
pub mod director;
pub mod follow;
pub mod formation;
pub mod guild_bots;
pub mod healing;
pub mod host;
pub mod patterns;
pub mod planner;
pub mod population;
pub mod role;
pub mod role_config;
pub mod services;
pub mod skill;
pub mod skills_combat;
pub mod skills_hub;
pub mod skills_objectives;
pub mod skills_survival;
pub mod spell_kit;
pub mod talent_builds;
pub mod talents;
pub mod tuning;
pub mod zone_data;

pub use behavior::{Attempt, BehaviorDebug, BehaviorSet, BotBehavior, RunReport, ScoredCandidate};
pub use breadcrumb::{BreadcrumbPoint, BreadcrumbTrail};
pub use class_spells::{ClassSpells, HealSpell, KnownSpellInfo, resolve_class_spells};
pub use combat_events::{CombatEvent, CombatEventBuffer, CombatEventType};
pub use context::SituationContext;
pub use follow::FollowLeader;
pub use formation::{FormationHost, FormationManager, FormationSlot, FormationState};
pub use host::{
    AURA_MOD_INVISIBILITY, AURA_MOD_SHAPESHIFT, AURA_MOD_STEALTH, BotChatKind, BotHost,
    CastOutcome, MotionKind, UnitView,
};
pub use patterns::{LearnedPattern, PatternResponse, PatternStore};
pub use planner::{
    BotPlanState, GrindAftermath, GrindSpotDatum, HeldQuest, ObjectiveDatum, ObjectiveKind,
    QUEST_LOG_CAP, QuestDatum, QuestOutcome, ReplanEvent, ScoredQuest, TripAction, TripPlan,
    ZoneDatum, is_blacklisted, note_grind_outcome, note_quest_completed, plan, prune_blacklist,
    quest_failure_count, replan_due, report_quest_failure, report_quest_outcome,
};
pub use role::{BotNiche, BotRole, auto_assign_role};
pub use skill::{
    BotSkill, SKILL_NAMES, SkillDone, SkillFailure, SkillHandoff, SkillOutcome, SkillRunner,
    SkillStep,
};
pub use skills_combat::{Combat, Engage};
pub use skills_hub::{QuestAdmin, TownTrip};
pub use skills_objectives::{
    CollectObjectiveDrops, CollectObjectiveObjects, EscortObjective, InteractObjective,
    KillObjective,
};
pub use skills_survival::{
    DeathRecovery, DeathRecoveryMode, Disengage, Recover, Travel, TravelMode,
};
pub use spell_kit::SpellKit;
pub use talent_builds::TALENT_BUILDS;
pub use talents::TalentBuild;
pub use tuning::{BotTuning, parse_weights, role_group};

impl From<BotRole> for Role {
    fn from(role: BotRole) -> Self {
        match role {
            BotRole::Invalid => Self::Invalid,
            BotRole::MeleeDps => Self::MeleeDps,
            BotRole::RangeDps => Self::RangeDps,
            BotRole::Tank => Self::Tank,
            BotRole::Healer => Self::Healer,
        }
    }
}

/// Bot combat roles.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
#[repr(u8)]
pub enum Role {
    #[default]
    Invalid = 0,
    MeleeDps = 1,
    RangeDps = 2,
    Tank = 3,
    Healer = 4,
}

/// Playable classes (class ids used by the talent tables).
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
#[repr(u8)]
pub enum Class {
    Warrior = 1,
    Paladin = 2,
    Hunter = 3,
    Rogue = 4,
    Priest = 5,
    Shaman = 7,
    Mage = 8,
    Warlock = 9,
    Druid = 11,
}

impl Class {
    /// The 1.12 class id.
    #[must_use]
    pub const fn id(self) -> u8 {
        self as u8
    }
}
