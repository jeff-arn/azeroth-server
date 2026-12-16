//! Read-only static stores loaded from the world database at boot:
//! creature and gameobject templates, spawns, quests, spells, and the
//! enum/string lookup tables the simulation reads but never mutates.
//!
//! The boot gates an empty world passes (`DataDir`, start-area asset
//! checks, `mangos_string`, enum stores). Simulation data loaders land
//! slice by slice (creature templates first); loaders that do not exist
//! yet are still logged as deferred by the binary, never
//! silently skipped.

pub mod area_trigger;
pub mod areas;
pub mod assets_check;
pub mod auction_house;
pub mod battlegrounds;
pub mod chat_channels;
pub mod creature_spells;
pub mod creature_template;
pub mod durability;
pub mod enum_stores;
pub mod exploration;
pub mod fishing;
pub mod game_events;
pub mod gameobject_template;
pub mod gossip_menus;
pub mod item_enchantment;
pub mod item_prototype;
pub mod item_set;
pub mod load_report;
pub mod locales;
pub mod locks;
pub mod loot;
pub mod map_template;
pub mod pet_data;
pub mod player_info;
pub mod proc_events;
pub mod quest_template;
pub mod reputations;
pub mod script_engine;
pub mod script_waypoints;
pub mod skill_info;
pub mod spawn_support;
pub mod spawns;
pub mod spell_chains;
pub mod spell_cone;
pub mod spell_groups;
pub mod spell_icons;
pub mod spell_script_target;
pub mod spell_target_position;
pub mod spell_template;
pub mod spell_threat;
pub mod strings;
pub mod taxi;
pub mod trainer_spells;
pub mod vendor_items;
pub mod waypoints;
pub mod weather;
pub mod wmo_area;
pub mod world_map_area;

pub use load_report::LoadReport;

use std::path::{Path, PathBuf};

use mangos_config::Config;

/// The `DataDir` config value, normalized so an empty value becomes `./`.
/// Subpaths join from here via path joins.
#[derive(Clone, Debug)]
pub struct DataDir(PathBuf);

impl DataDir {
    #[must_use]
    pub fn from_config(cfg: &Config) -> DataDir {
        let raw = cfg.string_default("DataDir", "./");
        DataDir::new(if raw.is_empty() {
            "./".to_string()
        } else {
            raw
        })
    }

    #[must_use]
    pub fn new(path: impl Into<PathBuf>) -> DataDir {
        DataDir(path.into())
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.0
    }

    /// `<DataDir>/maps`
    #[must_use]
    pub fn maps_dir(&self) -> PathBuf {
        self.0.join("maps")
    }

    /// `<DataDir>/vmaps`
    #[must_use]
    pub fn vmaps_dir(&self) -> PathBuf {
        self.0.join("vmaps")
    }

    /// `<DataDir>/mmaps`
    #[must_use]
    pub fn mmaps_dir(&self) -> PathBuf {
        self.0.join("mmaps")
    }

    /// `<DataDir>/5875` (the DBC path is suffixed with the
    /// supported client build).
    #[must_use]
    pub fn dbc_dir(&self) -> PathBuf {
        self.0.join("5875")
    }
}
