//! Behaviour-set assembly: shared behaviours with per-role weights,
//! combat vs out-of-combat sets, plus class-unique behaviours below.

use crate::behavior::BehaviorSet;
use crate::behaviors_class as class;
use crate::behaviors_shared as shared;
use crate::role::BotRole;
use crate::tuning::{BotTuning, role_group};

/// Picks the weight for a role from the four class slots.
fn weight(role: BotRole, tank: f32, healer: f32, melee: f32, ranged: f32) -> f32 {
    match role {
        BotRole::Tank => tank,
        BotRole::Healer => healer,
        BotRole::RangeDps => ranged,
        _ => melee, // MeleeDps + Invalid fallback
    }
}

/// Builds one set. `is_party` includes party behaviours.
#[must_use]
pub fn build_behavior_set(
    class_id: u8,
    role: BotRole,
    in_combat: bool,
    is_party: bool,
    tune: &BotTuning,
) -> BehaviorSet {
    let mut set = BehaviorSet::new();
    let group = role_group(role);
    if in_combat {
        set.add(Box::new(shared::SelfPreserve), tune.w_self_preserve[group]);
        set.add(Box::new(shared::Interrupt), tune.w_interrupt[group]);
        if is_party {
            set.add(Box::new(shared::Taunt), weight(role, 1.5, 0.0, 0.0, 0.0));
            set.add(
                Box::new(shared::CrowdControl),
                weight(role, 0.3, 0.5, 0.8, 1.0),
            );
            set.add(Box::new(shared::Kite), weight(role, 0.0, 1.0, 0.0, 1.2));
            set.add(Box::new(shared::Dispel), weight(role, 0.8, 1.2, 0.5, 0.5));
        }
        set.add(
            Box::new(shared::HealParty),
            weight(role, 0.3, 1.5, 0.0, 0.0),
        );
        set.add(
            Box::new(shared::EmergencyHeal),
            weight(role, 0.0, 0.0, 0.5, 0.5),
        );
        set.add(
            Box::new(shared::TankThreat),
            weight(role, 1.5, 0.0, 0.0, 0.0),
        );
        set.add(
            Box::new(shared::ThreatDump),
            weight(role, 0.0, 1.0, 1.2, 1.2),
        );
        set.add(Box::new(shared::ExecuteTarget), tune.w_execute[group]);
        // Solo healers DOT like ranged DPS: with no tank holding
        // aggro the instant, unpushable Shadow Word: Pain is the
        // survival-neutral damage that lets a solo priest outpace a
        // same-level mob. Grouped healers keep the zero healer weight
        // (heal, don't DPS), so the grouped path is untouched.
        if !is_party && role == BotRole::Healer {
            set.add(
                Box::new(shared::ApplyDots),
                tune.w_dots[role_group(BotRole::RangeDps)],
            );
        } else {
            set.add(Box::new(shared::ApplyDots), tune.w_dots[group]);
        }
        set.add(Box::new(shared::AoeDamage), tune.w_aoe[group]);
        set.add(Box::new(shared::DirectDamage), tune.w_direct[group]);
        set.add(Box::new(shared::SelfBuff), weight(role, 0.8, 0.8, 0.8, 0.8));
        set.add(Box::new(shared::Position), weight(role, 0.8, 0.8, 0.8, 1.0));
        if is_party {
            set.add(
                Box::new(shared::WandFiller),
                weight(role, 0.0, 1.0, 0.0, 0.0),
            );
        }
        add_class_combat(&mut set, class_id, tune);
    } else {
        set.add(Box::new(shared::SelfBuff), 1.0);
        set.add(Box::new(shared::PartyBuff), 1.0);
        set.add(
            Box::new(shared::HealParty),
            weight(role, 0.3, 1.5, 0.0, 0.0),
        );
        set.add(Box::new(shared::Position), 0.5);
        if is_party {
            set.add(Box::new(shared::Dispel), 1.0);
        }
        add_class_ooc(&mut set, class_id, role, tune);
    }
    set
}

/// Class combat behaviours with per-class weights.
fn add_class_combat(set: &mut BehaviorSet, class_id: u8, tune: &BotTuning) {
    match class_id {
        1 => {
            set.add(Box::new(class::WarriorStanceDance), 1.1);
            set.add(Box::new(class::WarriorRageDump), 0.8);
        }
        4 => {
            set.add(Box::new(class::RogueStealthOpener), 1.2);
            set.add(Box::new(class::RogueComboFinisher), 1.0);
        }
        3 => {
            set.add(Box::new(class::HunterDeadZone), 1.2);
            set.add(Box::new(class::HunterPetManage), tune.w_hunter_pet);
            set.add(Box::new(class::HunterAspectSwap), 0.5);
        }
        2 => {
            set.add(Box::new(class::PaladinSealJudge), 0.9);
        }
        7 => {
            set.add(Box::new(class::ShamanTotemManage), 1.1);
        }
        5 => {
            set.add(Box::new(class::PriestShadowformToggle), 0.9);
            set.add(Box::new(class::PriestShieldLogic), 1.0);
        }
        9 => {
            set.add(Box::new(class::WarlockPetSummon), 0.9);
            set.add(Box::new(class::WarlockCurseManage), 0.9);
            set.add(Box::new(class::WarlockLifeTap), 0.9);
        }
        11 => {
            set.add(Box::new(class::DruidFormShift), 1.1);
            set.add(Box::new(class::DruidRebirth), 1.2);
            set.add(Box::new(class::DruidInnervate), 0.9);
        }
        _ => {}
    }
}

/// Class out-of-combat behaviours.
fn add_class_ooc(set: &mut BehaviorSet, class_id: u8, role: BotRole, tune: &BotTuning) {
    match class_id {
        2 => {
            set.add(Box::new(class::PaladinBlessing), 1.0);
        }
        4 => {
            set.add(Box::new(class::RoguePoisonWeapons), 1.0);
            set.add(Box::new(class::RogueStealth), 1.0);
        }
        3 => {
            set.add(Box::new(class::HunterPetManage), tune.w_hunter_pet_ooc);
        }
        9 => {
            set.add(Box::new(class::WarlockPetSummon), 1.0);
        }
        11 if role == BotRole::Tank => {
            set.add(Box::new(class::DruidFormShift), 0.8);
        }
        _ => {}
    }
}
