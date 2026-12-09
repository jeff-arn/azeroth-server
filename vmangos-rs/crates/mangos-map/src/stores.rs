//! Read-only world stores shared by every map, plus the DBC-derived display
//! tables the aggregates consume through resolvers.

use std::collections::HashMap;

use mangos_entities::unit::ModelData;
use mangos_spells::SpellStore;
use mangos_world_data::areas::AreaStore;
use mangos_world_data::chat_channels::ChatChannelDbc;
use mangos_world_data::creature_spells::CreatureSpellsMap;
use mangos_world_data::creature_template::CreatureTemplates;
use mangos_world_data::gameobject_template::GameObjectTemplates;
use mangos_world_data::item_prototype::{ItemPrototypes, ItemPrototypesLite};
use mangos_world_data::player_info::PlayerInfos;
use mangos_world_data::reputations::FactionStore;
use mangos_world_data::skill_info::SkillDbc;
use mangos_world_data::spawn_support::{
    ClassLevelStats, CreatureAddons, DisplayInfoAddons, EquipmentTemplates,
};
use mangos_world_data::spawns::SpawnData;
use mangos_world_data::waypoints::WaypointStore;
use mangos_world_data::weather::WeatherChanceStore;

/// Static stores, built once at boot by the binary and lent
/// to maps by reference.
pub struct WorldStores {
    pub creature_templates: CreatureTemplates,
    pub gameobject_templates: GameObjectTemplates,
    pub spawns: SpawnData,
    pub creature_addons: CreatureAddons,
    pub equipment: EquipmentTemplates,
    pub cls: ClassLevelStats,
    pub display_addons: DisplayInfoAddons,
    pub player_infos: PlayerInfos,
    pub items: ItemPrototypesLite,
    pub item_prototypes: ItemPrototypes,
    pub factions: FactionStore,
    /// The `creature_onkill_reputation`,
    /// `reputation_reward_rate`, and
    /// `reputation_spillover_template` products
    /// (reputation-on-kill slice; empty until the world
    /// DB loads them).
    pub reputation_kills: mangos_world_data::reputations::ReputationKillStores,
    pub areas: AreaStore,
    pub weather_chances: WeatherChanceStore,
    pub waypoints: WaypointStore,
    pub spells: SpellStore,
    /// `spell_target_position` destinations.
    pub spell_target_positions: mangos_world_data::spell_target_position::SpellTargetPositions,
    /// `spell_script_target` bounds by spell id
    /// (JEF-25; unit script-AoE filter only).
    pub spell_script_targets: mangos_world_data::spell_script_target::SpellScriptTargets,
    /// `creature_spells` lists by `spell_list_id` (creature casting).
    pub creature_spells: CreatureSpellsMap,
    /// DB script engine stores.
    pub scripts: mangos_scripts_engine::ScriptStores,
    /// `GetScaleForDisplayId` results by display id
    /// (missing -> `DEFAULT_OBJECT_SCALE`).
    pub display_scales: HashMap<u32, f32>,
    /// `UpdateModelData` inputs by display id.
    pub model_data: HashMap<u32, ModelData>,
    /// `SpellShapeshiftForm.dbc` form → `flags1`.
    pub shapeshift_forms: HashMap<u32, u32>,
    /// Skill DBC tables with load-time validation/fixups.
    pub skills: SkillDbc,
    /// Built-in chat channel table (`ChatChannels.dbc`).
    pub chat_channels: ChatChannelDbc,
    /// Auction house table (`AuctionHouse.dbc`).
    pub auction_houses: mangos_world_data::auction_house::AuctionHouseDbc,
    /// `map_template` rows.
    pub maps: mangos_world_data::map_template::MapStore,
    /// `WorldSafeLocs.dbc` + DB facings.
    pub safe_locs: mangos_world_data::battlegrounds::SafeLocStore,
    /// `battleground_template` rows.
    pub battlegrounds: mangos_world_data::battlegrounds::BattlegroundTemplates,
    /// `battlemaster_entry` rows.
    pub battlemasters: mangos_world_data::battlegrounds::BattleMasters,
    /// `*_battleground` spawn event indexes.
    pub battle_event_indexes: mangos_world_data::battlegrounds::BattleEventIndexes,
    /// `game_graveyard_zone` links.
    pub graveyard_links: mangos_world_data::battlegrounds::GraveyardLinks,
    /// `areatrigger_bg_entrance` rows.
    pub bg_entrances: mangos_world_data::battlegrounds::BattlegroundEntrances,
    /// Area triggers + teleports.
    pub area_triggers: mangos_world_data::area_trigger::AreaTriggerStore,
    /// Quest template subset for load/save parity.
    pub quests: mangos_world_data::quest_template::QuestTemplatesLite,
    /// Full `quest_template` rows for the questgiver runtime.
    pub quest_templates: mangos_world_data::quest_template::QuestTemplates,
    /// Questgiver start/end relations.
    pub quest_relations: mangos_world_data::quest_template::QuestRelations,
    /// Default gossip menus/options/npc texts.
    pub gossip: mangos_world_data::gossip_menus::GossipStores,
    /// `areatrigger_tavern` ids.
    pub tavern_triggers: std::collections::HashSet<u32>,
    /// `exploration_basexp`.
    pub exploration_base_xp: mangos_world_data::exploration::ExplorationBaseXp,
    /// Pet level stats / create spells / name parts.
    pub pets: mangos_world_data::pet_data::PetStores,
    /// Next pet number, seeded past `MAX(character_pet.id)` at boot and
    /// bumped past any loaded row id.
    pub next_pet_number: std::sync::atomic::AtomicU32,
    /// Item-instance guid counter, seeded past `MAX(item_instance.guid)` at
    /// boot; the DB-immediate grant path bumps it past any guid it allocates
    /// (`observe_item_instance.guid`).
    pub next_item_guid: std::sync::atomic::AtomicU32,
    /// Vendor stock lists.
    pub vendor_items: mangos_world_data::vendor_items::VendorItemStores,
    /// Durability repair cost tables.
    pub durability: mangos_world_data::durability::DurabilityTables,
    /// `BankBagSlotPrices.dbc` by slot id; index 0 unused.
    pub bank_bag_slot_prices: Vec<u32>,
    /// `StableSlotPrices.dbc` indexed by slot number; index 0 unused.
    pub stable_slot_prices: Vec<u32>,
    /// Trainer spell lists and greetings.
    pub trainer_spells: mangos_world_data::trainer_spells::TrainerStores,
    /// Taxi flight graph.
    pub taxi: mangos_world_data::taxi::TaxiStore,
    /// Escort script waypoints.
    pub script_waypoints: mangos_world_data::script_waypoints::ScriptWaypointStore,
    /// Game-event definitions and spawn lists.
    pub game_events: mangos_world_data::game_events::GameEvents,
    /// Loot templates.
    pub loot: mangos_world_data::loot::LootStores,
    /// `Lock.dbc` rows (chest/mining lock gates; DBC-only, no DB/save change).
    pub locks: mangos_world_data::locks::LockStore,
    /// `skill_fishing_base_level` rows (DB read-only, no save change).
    pub fishing_base_skills: mangos_world_data::fishing::FishingBaseSkills,
    /// `WorldMapArea.dbc` extents (world → zone conversion for the
    /// CP quest-pin family; empty when the DBC is absent, in which
    /// case quest pins degrade to empty rather than guessing).
    pub world_map_areas: mangos_world_data::world_map_area::WorldMapAreas,
    /// `WMOAreaTable.dbc` triple to area id (vmap WMO area-flag
    /// overrides; empty when the DBC is absent, in which case the
    /// grid area flag stands rather than guessed).
    pub wmo_areas: mangos_world_data::wmo_area::WmoAreaStore,
    /// `SpellIcon.dbc` texture paths (VS nameplate timers + CL cast
    /// bars; empty when the DBC is absent, in which case icon-less
    /// records are skipped rather than guessed).
    pub spell_icons: mangos_world_data::spell_icons::SpellIcons,
    /// `locales_creature` rows by entry (empty when the table is absent
    /// or unreadable; query replies fall back to base text).
    pub creature_locales: HashMap<u32, mangos_world_data::locales::CreatureLocale>,
    /// `locales_gameobject` rows by entry (same empty fallback).
    pub gameobject_locales: HashMap<u32, mangos_world_data::locales::GameObjectLocale>,
    /// `locales_item` rows by entry (same empty fallback).
    pub item_locales: HashMap<u32, mangos_world_data::locales::ItemLocale>,
}

impl WorldStores {
    /// Empty stores (test worlds with no content).
    #[must_use]
    pub fn empty() -> WorldStores {
        WorldStores {
            creature_templates: CreatureTemplates::default(),
            gameobject_templates: GameObjectTemplates::default(),
            spawns: SpawnData::new(),
            creature_addons: CreatureAddons::default(),
            equipment: EquipmentTemplates::default(),
            cls: ClassLevelStats::default(),
            display_addons: DisplayInfoAddons::default(),
            player_infos: PlayerInfos::default(),
            items: ItemPrototypesLite::default(),
            item_prototypes: ItemPrototypes::default(),
            factions: FactionStore::default(),
            reputation_kills: mangos_world_data::reputations::ReputationKillStores::default(),
            areas: AreaStore::default(),
            weather_chances: WeatherChanceStore::default(),
            waypoints: WaypointStore::default(),
            spells: SpellStore::default(),
            spell_target_positions:
                mangos_world_data::spell_target_position::SpellTargetPositions::default(),
            spell_script_targets:
                mangos_world_data::spell_script_target::SpellScriptTargets::default(),
            creature_spells: CreatureSpellsMap::new(),
            scripts: mangos_scripts_engine::ScriptStores::default(),
            display_scales: HashMap::new(),
            model_data: HashMap::new(),
            shapeshift_forms: HashMap::new(),
            skills: SkillDbc::default(),
            maps: mangos_world_data::map_template::MapStore::default(),
            safe_locs: mangos_world_data::battlegrounds::SafeLocStore::default(),
            battlegrounds: mangos_world_data::battlegrounds::BattlegroundTemplates::default(),
            battlemasters: mangos_world_data::battlegrounds::BattleMasters::default(),
            battle_event_indexes: mangos_world_data::battlegrounds::BattleEventIndexes::default(),
            graveyard_links: mangos_world_data::battlegrounds::GraveyardLinks::default(),
            bg_entrances: mangos_world_data::battlegrounds::BattlegroundEntrances::default(),
            area_triggers: mangos_world_data::area_trigger::AreaTriggerStore::default(),
            quests: mangos_world_data::quest_template::QuestTemplatesLite::default(),
            quest_templates: mangos_world_data::quest_template::QuestTemplates::default(),
            quest_relations: mangos_world_data::quest_template::QuestRelations::default(),
            gossip: mangos_world_data::gossip_menus::GossipStores::default(),
            tavern_triggers: std::collections::HashSet::new(),
            exploration_base_xp: mangos_world_data::exploration::ExplorationBaseXp::default(),
            chat_channels: ChatChannelDbc::default(),
            auction_houses: mangos_world_data::auction_house::AuctionHouseDbc::default(),
            pets: mangos_world_data::pet_data::PetStores::default(),
            next_pet_number: std::sync::atomic::AtomicU32::new(1),
            next_item_guid: std::sync::atomic::AtomicU32::new(1),
            vendor_items: mangos_world_data::vendor_items::VendorItemStores::default(),
            durability: mangos_world_data::durability::DurabilityTables::default(),
            bank_bag_slot_prices: Vec::new(),
            stable_slot_prices: Vec::new(),
            trainer_spells: mangos_world_data::trainer_spells::TrainerStores::default(),
            taxi: mangos_world_data::taxi::TaxiStore::default(),
            script_waypoints: mangos_world_data::script_waypoints::ScriptWaypointStore::default(),
            game_events: mangos_world_data::game_events::GameEvents::default(),
            loot: mangos_world_data::loot::LootStores::default(),
            locks: mangos_world_data::locks::LockStore::default(),
            fishing_base_skills: mangos_world_data::fishing::FishingBaseSkills::default(),
            world_map_areas: mangos_world_data::world_map_area::WorldMapAreas::default(),
            wmo_areas: mangos_world_data::wmo_area::WmoAreaStore::default(),
            spell_icons: mangos_world_data::spell_icons::SpellIcons::default(),
            creature_locales: HashMap::new(),
            gameobject_locales: HashMap::new(),
            item_locales: HashMap::new(),
        }
    }

    /// Allocates the next pet number. The counter is seeded past the DB max at
    /// boot, so a plain fetch-add hands out fresh ids.
    pub fn generate_pet_number(&self) -> u32 {
        self.next_pet_number
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    }

    /// Allocate the next item instance guid.
    pub fn generate_item_guid(&self) -> u32 {
        self.next_item_guid
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    }

    /// Keep the item counter past an externally
    /// allocated guid (DB-immediate grants).
    pub fn observe_item_guid(&self, item_guid: u32) {
        self.next_item_guid
            .fetch_max(item_guid + 1, std::sync::atomic::Ordering::Relaxed);
    }

    /// Keep the counter past a loaded row id (cache coherence for
    /// `generate_pet_number`).
    pub fn observe_pet_number(&self, pet_id: u32) {
        self.next_pet_number
            .fetch_max(pet_id + 1, std::sync::atomic::Ordering::Relaxed);
    }

    #[must_use]
    pub fn scale_for_display(&self, display_id: u32) -> f32 {
        self.display_scales
            .get(&display_id)
            .copied()
            .unwrap_or(mangos_entities::unit::DEFAULT_OBJECT_SCALE)
    }

    #[must_use]
    pub fn model_for_display(&self, display_id: u32) -> Option<ModelData> {
        self.model_data.get(&display_id).copied()
    }
}
