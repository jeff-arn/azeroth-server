//! Map simulation for the Rust `mangosd`: grid activation from the DB
//! spawn stores, player visibility, object update replication, and
//! movement relay.
//!
//! One [`Map`] is one (map id, instance id). The binary's
//! world actor owns the maps and drives them at 50 ms with
//! real elapsed diffs; everything here is synchronous and
//! session-free — outbound packets are tagged with the
//! receiving player's GUID and drained by the caller.

pub mod ai;
pub mod area_loot;
pub mod area_triggers;
pub mod battlegrounds;
pub mod bg_ab;
pub mod bg_av;
pub mod bg_ws;
pub mod combo;
pub mod content;
pub mod creature_groups;
pub mod customs;
pub mod death;
pub mod dummy_scripts;
pub mod dynobjects;
pub mod escort;
pub mod game_events;
pub mod gameobjects;
pub mod gossip;
pub mod honor;
pub mod inventory;
pub mod loot;
pub mod map;
pub mod motion;
pub mod outdoor_pvp_ep;
pub mod outdoor_pvp_si;
pub mod pets;
pub mod process_events;
pub mod procs;
pub mod regen;
pub mod reputation;
pub mod scripts;
pub mod spell_scripts;
pub mod spells;
pub mod stable;
pub mod state;
pub mod stores;
pub mod talents;
pub mod target_select;
pub mod taxi;
pub mod trainer;
pub mod vendor;
pub mod visibility;
pub mod vmaps;
pub mod weather;
pub mod xp;

#[cfg(test)]
mod insignia_tests;
#[cfg(test)]
mod monster_move_tests;
#[cfg(test)]
mod s5b_motion_remainder_tests;
#[cfg(test)]
mod target_select_tests;

#[cfg(test)]
mod state_tests;

#[cfg(test)]
mod fishing_tests;

#[cfg(test)]
mod visibility_tests;

#[cfg(test)]
mod facing_tests;

#[cfg(test)]
mod combo_tests;

#[cfg(test)]
mod vg_tests;

#[cfg(test)]
mod vs_tests;

#[cfg(test)]
mod cl_tests;

#[cfg(test)]
mod cast_item_tests;

#[cfg(test)]
mod cast_los_tests;

#[cfg(test)]
mod dynamic_collision_tests;

#[cfg(test)]
mod script_chase_los_tests;

#[cfg(test)]
mod form_boost_tests;

#[cfg(test)]
mod form_power_tests;

#[cfg(test)]
mod f2_d47_spell_tests;

#[cfg(test)]
mod f3_script_pet_tests;

#[cfg(test)]
mod spellmod_all_effects_tests;

#[cfg(test)]
mod target_exemption_tests;

#[cfg(test)]
mod script_target_bounds_tests;

#[cfg(test)]
mod s9a_proc_gates_tests;

#[cfg(test)]
mod s9b_melee_spellmod_tests;

#[cfg(test)]
mod s9c_shapes_projectile_tests;

#[cfg(test)]
mod s9d_spell_scripts_tests;

#[cfg(test)]
mod s9x1_custom_proc_tests;

#[cfg(test)]
mod s9x2_gap_tests;

#[cfg(test)]
mod s9x3_gap_tests;

#[cfg(test)]
mod s9x4_gap_tests;

#[cfg(test)]
mod s10_quest_script_tests;

#[cfg(test)]
mod s10b_script_remainder_tests;

#[cfg(test)]
mod s11_gossip_service_tests;

#[cfg(test)]
mod s11b_av_routing_tests;

#[cfg(test)]
mod s11b_quest_end_tests;

#[cfg(test)]
mod s11c_quest_start_tests;

#[cfg(test)]
mod s12_go_triggers_tests;

#[cfg(test)]
mod s13_pet_transfer_tests;

#[cfg(test)]
mod s14_persistence_tests;

#[cfg(test)]
mod s15_bg_pvp_tests;

#[cfg(test)]
mod s16_encounter_tail_tests;

#[cfg(test)]
mod s17_formation_tests;

#[cfg(test)]
mod s19a_world_content_tests;

#[cfg(test)]
mod s19b_aq_mc_tests;

#[cfg(test)]
mod s19c_kal_zg_tests;

#[cfg(test)]
mod s19d_naxx_bwl_tests;

#[cfg(test)]
mod s19e_ek_tests;

#[cfg(test)]
mod s19e_strath_group_tests;

#[cfg(test)]
mod s19e_kal_dire_tests;

#[cfg(test)]
mod s19e_states_tests;

#[cfg(test)]
mod s19e_goai_misc_tests;

#[cfg(test)]
mod s19e_areatrigger_tests;

#[cfg(test)]
mod s19f_stamping_tests;

#[cfg(test)]
mod loot_holes_tests;

#[cfg(test)]
mod murkdeep_tests;

#[cfg(test)]
mod talent_spec_tests;

#[cfg(test)]
mod skill_train_tests;

#[cfg(test)]
mod s8_follower_dispatch_tests;

#[cfg(test)]
mod s8b_follower_content_tests;

#[cfg(test)]
mod f4_world_actor_tests;

#[cfg(test)]
mod f5_data_loading_tests;

#[cfg(test)]
mod s7b_kalimdor_escort_tests;

#[cfg(test)]
mod cooldown_trace_tests;

#[cfg(test)]
mod timer_trace_tests;

#[cfg(test)]
mod combat_oracle_tests;

#[cfg(test)]
mod coeff_oracle_tests;

#[cfg(test)]
mod aura_stack_tests;

#[cfg(test)]
mod loot_trace_tests;

#[cfg(test)]
mod threat_trace_tests;

#[cfg(test)]
mod gate_trace_tests;

pub use map::{Map, MapConfig, MapEvent, PlayerSlotId};
pub use stores::WorldStores;

use mangos_entities::creature::SpawnRng;
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

/// `urand` over a seeded standard RNG (the reference global uses
/// `rand()`; only the inclusive-range contract matters).
#[derive(Debug)]
pub struct WorldRng(StdRng);

impl WorldRng {
    #[must_use]
    pub fn from_entropy() -> Self {
        Self(StdRng::from_os_rng())
    }

    #[must_use]
    pub fn from_seed(seed: u64) -> Self {
        Self(StdRng::seed_from_u64(seed))
    }

    /// `rand_norm_f()`: uniform in [0, 1).
    pub fn rand_norm(&mut self) -> f32 {
        self.0.random::<f32>()
    }

    /// `frand(min, max)`.
    pub fn frand(&mut self, min: f32, max: f32) -> f32 {
        if max <= min {
            return min;
        }
        min + self.rand_norm() * (max - min)
    }
}

impl mangos_spells::SpellRng for WorldRng {
    fn irand(&mut self, min: i32, max: i32) -> i32 {
        if max <= min {
            return min;
        }
        // Span in i64 to cover the full i32 range.
        let span = (i64::from(max) - i64::from(min)) as u64;
        let roll = self.0.random::<u64>() % (span + 1);
        #[allow(clippy::cast_possible_truncation)]
        {
            min + roll as i32
        }
    }

    fn frand01(&mut self) -> f32 {
        self.rand_norm()
    }
}

impl SpawnRng for WorldRng {
    fn urand(&mut self, min: u32, max: u32) -> u32 {
        if max <= min {
            return min;
        }
        self.0.random_range(min..=max)
    }
}
