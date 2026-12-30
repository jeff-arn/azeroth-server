//! One simulated map: spawn activation, player visibility, values
//! replication, and movement relay. Tick order covers grid activation,
//! visibility, movement, and per-system updates; cells stay loaded,
//! and transports, scripts, weather, and adaptive visibility run in
//! their own systems.
//!
//! Session packet pumping happens in the binary's world
//! actor before/around [`tick`]; packets the map
//! produces are drained as [`MapEvent`]s tagged with the
//! receiving player's GUID.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use mangos_entities::creature::{Creature, CreatureRates, DisplayResolver, VirtualItemPrototype};
use mangos_entities::gameobject::GameObject;
use mangos_entities::player::Player;
use mangos_entities::unit::{DeathState, UnitVisibility};
use mangos_entities::update::{
    BuildEffects, MovementSection, ObjectView, Viewer, build_create_block, build_values_block,
};
use mangos_guid::ObjectGuid;
use mangos_guid::timer::ShortIntervalTimer;
use mangos_movement::movement_info::{MovementInfo, Position};
use mangos_protocol::buffer::PacketWriter;
use mangos_protocol::opcode_table::opcode_id;
use mangos_protocol::update_data::{CompressionConfig, UpdateData};
use mangos_protocol::world::WorldPacket;
use mangos_world_data::spawn_support::RespawnTimes;
use mangos_world_data::spawns::{cell_id, compute_cell_pair};

use crate::outdoor_pvp_ep::EpState;
use crate::outdoor_pvp_si::SiState;
use crate::stores::WorldStores;
use crate::visibility;

/// `def_world_states`: default
/// initial world-state pairs. Event/battleground-specific
/// pairs join with their systems.
pub(crate) const DEFAULT_WORLD_STATES: &[(u32, u32)] = &[
    (0x07AE, 0x01),
    (0x0532, 0x01),
    (0x0531, 0x00),
    (0x0530, 0x00),
    (0x07A6, 0x01),
    (0x07A5, 0x01),
    (0x07A4, 0x03),
    (0x07A7, 0x05),
    (0x07A8, 0x00),
    (0x07A9, 0x00),
    (0x07AA, 0x00),
    (0x07AB, 0x00),
    (0x07AC, 0x00),
    (0x07AD, 0x00),
    (0x08D8, 0x14),
    (0x08D7, 0x01),
    (0x08D6, 0x00),
    (0x08D5, 0x00),
    (0x08D4, 0x01),
    (0x08D3, 0x01),
    (0x0A40, 0xC8),
    (0x09F3, 0x00),
    (0x09F2, 0x00),
    (0x09F1, 0x00),
    (0x09F0, 0x01),
    (0x09EF, 0x01),
    (0x09EE, 0x00),
    (0x09ED, 0x00),
    (0x09EC, 0x00),
    (0x09EB, 0x01),
    (0x09EA, 0x01),
    (0x0A41, 0xC8),
    (0x0BC7, 0x01),
    (0x0BC6, 0x00),
    (0x0C0D, 0x00),
    (0x0C0E, 0x00),
    (0x0BAF, 0x00),
    (0x0BC5, 0x00),
    (0x0BC4, 0x00),
    (0x0BC3, 0x00),
    (0x0BC2, 0x00),
    (0x0BC1, 0x00),
    (0x0BC0, 0x00),
    (0x0BBF, 0x00),
    (0x0BBE, 0x00),
    (0x0BBD, 0x00),
    (0x0BBC, 0x00),
    (0x0BBB, 0x00),
    (0x0BBA, 0x00),
    (0x0BB9, 0x00),
    (0x0BB8, 0x00),
    (0x0BB7, 0x00),
    (0x0BB6, 0x00),
    (0x0BB5, 0x00),
    (0x0BB4, 0x00),
    (0x0BB3, 0x00),
    (0x0BB2, 0x00),
    (0x0BB1, 0x00),
    (0x0BB0, 0x00),
    (0x0C0C, 0x00),
    (0x0C0B, 0x00),
    (0x0A45, 0x00),
    (0x0A44, 0x00),
    (0x0A43, 0x00),
    (0x08DC, 0x01),
    (0x08DB, 0x00),
    (0x08DA, 0x00),
    (0x08D9, 0x01),
    (0x08E2, 0x01),
    (0x08E1, 0x01),
    (0x08E0, 0x00),
    (0x08DF, 0x00),
    (0x079F, 0x00),
    (0x079E, 0x00),
    (0x07C0, 0x00),
    (0x07C1, 0x00),
    (0x07C2, 0x00),
    (0x07C3, 0x00),
    (0x07C4, 0x00),
    (0x07C5, 0x00),
    (0x0A42, 0x0A),
    (0x0A3C, 0x00),
    (0x0A3F, 0x00),
    (0x0A3E, 0x00),
    (0x0A3D, 0x00),
    (0x0A3B, 0x00),
    (0x0A3A, 0x00),
    (0x0A39, 0x00),
    (0x0A38, 0x00),
    (0x0A36, 0x00),
    (0x0A35, 0x00),
    (0x0A37, 0x00),
    (0x0A32, 0x00),
    (0x0A33, 0x00),
    (0x0A34, 0x00),
    (0x0516, 0x00),
    (0x0517, 0x00),
    (0x0703, 0x00),
];

/// `SendInitWorldStates`: map, zone, count
/// (including the terminating zero pair), state/value
/// pairs, terminator.
#[must_use]
pub fn build_init_world_states(map_id: u32, zone_id: u32) -> WorldPacket {
    let mut writer = PacketWriter::new();
    writer.write_u32_le(map_id);
    writer.write_u32_le(zone_id);
    writer.write_u16_le(DEFAULT_WORLD_STATES.len() as u16 + 1);
    for &(state, value) in DEFAULT_WORLD_STATES {
        writer.write_u32_le(state);
        writer.write_u32_le(value);
    }
    writer.write_u32_le(0);
    writer.write_u32_le(0);
    let mut packet = WorldPacket::new(opcode_id::SMSG_INIT_WORLD_STATES);
    packet.take_writer(writer);
    packet
}
/// `Rate.XP.Kill` / `.Kill.Elite` / `.Quest` /
/// `.Explore` (, all default 1.0;
/// production runs Kill/Quest/Explore at 1.4).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct XpRates {
    pub kill: f32,
    pub kill_elite: f32,
    pub quest: f32,
    pub explore: f32,
}

impl Default for XpRates {
    fn default() -> Self {
        Self {
            kill: 1.0,
            kill_elite: 1.0,
            quest: 1.0,
            explore: 1.0,
        }
    }
}

/// `Rate.Reputation.Gain` / `.LowLevel.Kill`
///.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReputationRates {
    /// `Rate.Reputation.Gain` (1.0).
    pub gain: f32,
    /// `Rate.Reputation.LowLevel.Kill` (1.0).
    pub lowlevel_kill: f32,
}

impl Default for ReputationRates {
    fn default() -> Self {
        Self {
            gain: 1.0,
            lowlevel_kill: 1.0,
        }
    }
}

/// Map tuning (`mangosd.conf` values with their tree
/// defaults).
#[derive(Clone, Copy, Debug, PartialEq)]
#[allow(clippy::struct_excessive_bools)] // flat conf key match
pub struct MapConfig {
    /// `Visibility.Distance.*` for this map kind.
    pub visibility_distance: f32,
    /// Grid activation distance (= visibility on
    /// continents, ).
    pub grid_activation_distance: f32,
    /// `Visibility.Distance.Grey.Unit` (1).
    pub grey_unit: f32,
    /// `Visibility.Distance.Grey.Object` (10).
    pub grey_object: f32,
    /// `Visibility.RelocationLowerLimit` squared (100).
    pub relocation_lower_limit_sq: f32,
    /// `MapUpdate.UpdatePlayersDiff` (100 ms).
    pub update_players_diff: u32,
    /// `Rate.Creature.Aggro` (1.0) — ghost corpse sight.
    pub aggro_rate: f32,
    /// `Visibility.ForceActiveObjects` (true).
    pub force_active_objects: bool,
    pub creature_rates: CreatureRates,
    /// `Rate.Drop.*` loot multipliers.
    pub loot_rates: mangos_world_data::loot::LootRates,
    /// `Rate.Corpse.Decay.Looted` (0.0).
    pub corpse_decay_looted_rate: f32,
    /// `MaxGroupXPDistance` (74.0).
    pub max_group_xp_distance: f32,
    /// `ShowHealthValues` (false).
    pub show_health_values: bool,
    /// `SendLootRollUponReconnect` (false).
    pub send_loot_roll_upon_reconnect: bool,
    /// Player regen rates (`Rate.Health` etc.).
    pub regen_rates: RegenRates,
    /// `Rate.Rest.*` multipliers.
    pub rest_rates: mangos_entities::player::RestRates,
    pub compression: CompressionConfig,
    /// `ActivateWeather` (true).
    pub activate_weather: bool,
    /// `Rate.XP.*` kill/quest/explore rates (1.0).
    pub xp_rates: XpRates,
    /// `Rate.Reputation.*` kill-gain rates (1.0).
    pub reputation_rates: ReputationRates,
    /// `Spell.ProcDelay` batching window (ms;
    /// code default 400).
    pub proc_delay_ms: u32,
    /// `IsPvPRealm()` for the `UpdateZone` rest branch.
    pub pvp_realm: bool,
    /// `ChangeWeatherInterval` in milliseconds (10 min).
    pub change_weather_interval_ms: u32,
    /// `BattleGround.PrematureFinishTimer` in ms
    /// (default 5 minutes; ).
    pub bg_premature_finish_ms: u32,
    /// `Death.SicknessLevel` (default 11): at/above it
    /// spirit resurrection applies sickness.
    pub death_sickness_level: i32,
    /// `Death.CorpseReclaimDelay.PvP` (default true).
    pub corpse_reclaim_delay_pvp: bool,
    /// `Death.CorpseReclaimDelay.PvE` (default true).
    pub corpse_reclaim_delay_pve: bool,
    /// `Death.Bones.World` (default true).
    pub death_bones_world: bool,
    /// `Death.Bones.Battleground` (default true).
    pub death_bones_bg: bool,
    /// `OutdoorPvP.SI.Enable` (,
    /// default true): Silithus turn-ins, world
    /// states, dust bags and Cenarion Favor on map 1.
    pub outdoor_pvp_si_enable: bool,
    /// `OutdoorPvP.EP.Enable` (,
    /// default true): Eastern Plaguelands tower
    /// sliders, world states and Echoes buffs on map 0.
    pub outdoor_pvp_ep_enable: bool,
    /// `Rate.Respec*` + `Progression.NoRespecPriceDecay`
    ///.
    pub respec: RespecConfig,
    /// `WowPatch` content patch (0=1.2 .. 10=1.12);
    /// honor timeline/reward gates read it
    /// ).
    pub wow_patch: u32,
    /// `PvP.AccurateTimeline` (default true).
    pub accurate_pvp_timeline: bool,
    /// `PvP.AccurateRewards` (default true).
    pub accurate_pvp_rewards: bool,
    /// `PvP.DishonorableKills` (default true).
    pub enable_dk: bool,
    /// `TimeZoneOffset` in seconds, for
    /// `GetGameDay`.
    pub time_zone_offset_secs: i64,
    /// Maintenancer `GetWeekBeginDay()` at boot
    /// (last maintenance game day).
    pub honor_week_begin_day: u32,
    /// `PetUnsummonAtMount` (`World.cpp:801`,
    /// default false): with it set, mounting
    /// temp-unsummons permanent pets instead of
    /// just disabling them.
    pub pet_unsummon_at_mount: bool,
    /// `DebuffLimit` (`World.cpp:980-989`): how many
    /// debuffs fit on a target before the
    /// least-important one is evicted. Resolved at
    /// load (0 = patch rule = 16 at 1.12.1);
    /// default 16.
    pub debuff_limit: u32,
}

/// Player regeneration rates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RegenRates {
    /// `Rate.Health` (1.0).
    pub health: f32,
    /// `Rate.Mana` (1.0).
    pub mana: f32,
    /// `Rate.Rage.Loss` (1.0).
    pub rage_loss: f32,
    /// `Rate.Rage.Income` (1.0).
    pub rage_income: f32,
    /// `Rate.Energy` (1.0).
    pub energy: f32,
}

impl Default for RegenRates {
    fn default() -> Self {
        Self {
            health: 1.0,
            mana: 1.0,
            rage_loss: 1.0,
            rage_income: 1.0,
            energy: 1.0,
        }
    }
}

/// Talent respec pricing (,
/// `1081`); costs are in gold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RespecConfig {
    pub base_cost_gold: u32,
    pub multiplicative_cost_gold: u32,
    pub min_multiplier: u32,
    pub max_multiplier: u32,
    pub no_price_decay: bool,
}

impl Default for RespecConfig {
    fn default() -> Self {
        Self {
            base_cost_gold: 1,
            multiplicative_cost_gold: 5,
            min_multiplier: 2,
            max_multiplier: 10,
            no_price_decay: true,
        }
    }
}

impl Default for MapConfig {
    fn default() -> Self {
        Self {
            visibility_distance: 100.0,
            grid_activation_distance: 100.0,
            grey_unit: 1.0,
            grey_object: 10.0,
            relocation_lower_limit_sq: 100.0,
            update_players_diff: 100,
            aggro_rate: 1.0,
            force_active_objects: true,
            creature_rates: CreatureRates::default(),
            loot_rates: mangos_world_data::loot::LootRates::default(),
            corpse_decay_looted_rate: 0.0,
            max_group_xp_distance: 74.0,
            show_health_values: false,
            send_loot_roll_upon_reconnect: false,
            regen_rates: RegenRates::default(),
            rest_rates: mangos_entities::player::RestRates::default(),
            compression: CompressionConfig::default(),
            activate_weather: true,
            xp_rates: XpRates::default(),
            reputation_rates: ReputationRates::default(),
            proc_delay_ms: 400,
            pvp_realm: false,
            change_weather_interval_ms: 600_000,
            bg_premature_finish_ms: 300_000,
            death_sickness_level: 11,
            corpse_reclaim_delay_pvp: true,
            corpse_reclaim_delay_pve: true,
            death_bones_world: true,
            death_bones_bg: true,
            outdoor_pvp_si_enable: true,
            outdoor_pvp_ep_enable: true,
            respec: RespecConfig::default(),
            wow_patch: 0,
            accurate_pvp_timeline: true,
            accurate_pvp_rewards: true,
            enable_dk: true,
            time_zone_offset_secs: 0,
            honor_week_begin_day: 0,
            pet_unsummon_at_mount: false,
            debuff_limit: 16,
        }
    }
}

/// Opaque map-local player handle = character GUID.
pub type PlayerSlotId = ObjectGuid;

/// Something the map wants the caller to do.
#[derive(Clone, Debug)]
pub enum MapEvent {
    /// Deliver a packet to this player's session.
    Packet { to: ObjectGuid, packet: WorldPacket },
    /// Player gained a level (`GiveLevel` queue-slot
    /// bracket ejection runs actor-side).
    PlayerLeveled { player: ObjectGuid, new_level: u32 },
    /// `AddOrSetPlayerToCorrectBgGroup`: the actor
    /// puts the player into the team BG raid group
    /// (creating it for the first member).
    BgRaidJoin {
        player: ObjectGuid,
        team: mangos_entities::unit::Team,
    },
    /// Raid-group removal arm of `RemovePlayerAtLeave`.
    BgRaidLeave {
        player: ObjectGuid,
        team: mangos_entities::unit::Team,
    },
    /// Chase AI reporting a floating chase target
    /// ( fly-hack arm +
    /// `OnUnreachable`): the actor
    /// records the PvE-flyhack strike session-side.
    AnticheatUnreachable { player: ObjectGuid },
    /// Area discovery: the actor
    /// records the exploration strikes session-side
    /// (plain + high-level arms in `OnExplore`).
    AnticheatExplore {
        player: ObjectGuid,
        area_level: i32,
        player_level: u32,
    },
    /// Battleground asks the manager to schedule a
    /// queue update (`ScheduleQueueUpdate`,
    /// ).
    BgScheduleQueueUpdate {
        queue_type_id: u32,
        bg_type_id: u32,
        bracket_id: u32,
    },
    /// Battleground membership in the free-slot queue
    /// changed (`AddToBGFreeSlotQueue` /
    /// `RemoveFromBGFreeSlotQueue`).
    BgFreeSlotQueue { present: bool },
    /// Map-lane item grant (`QuestAcceptGO_beached_sea`, omarian
    /// no-craftsman arm): the actor stores the item through the
    /// spell-created-item path (stack-aware plan, silent skip when
    /// full — exactly the `CanStoreNewItem` gate, no error packet).
    GrantItem {
        player: ObjectGuid,
        entry: u32,
        count: u32,
    },
    /// `RemovePlayerAtLeave` transport arm: the actor
    /// far-teleports this player to their stored BG
    /// entry point (the battleground entry-point transfer). Map-side
    /// BG bookkeeping already ran.
    BgTransportOut { player: ObjectGuid },
    /// Empty battleground with no invited players:
    /// `delete this` in `Update`;
    /// the actor drops the map and its manager handle
    /// (releasing the client-visible instance id).
    BgDelete,
    /// `OutdoorPvP` zone/defense text. Non-defense is
    /// Silithus `SendZoneText` (`CHAT_MSG_SYSTEM`
    /// to players in the zone, resolved from
    /// `mangos_string`); defense is Eastern
    /// Plaguelands `SendDefenseMessage`
    /// (`SMSG_DEFENSE_MESSAGE` to every player on
    /// the map, positive entries resolved as
    /// broadcast texts per recipient gender).
    OutdoorZoneText {
        zone_id: u32,
        entry: i32,
        defense: bool,
    },
    /// `PSendMessageToAll` with a `mangos_string` entry:
    /// the actor resolves + formats (%u single-arg
    /// forms) and sends to every BG player on this map.
    BgLangMessage {
        entry: i32,
        msg_type: u32,
        source: Option<ObjectGuid>,
        arg: Option<u32>,
    },
    /// `SendMessage2ToAll` with a `mangos_string` entry:
    /// arg ids are themselves `mangos_string` ids the
    /// actor resolves into the %s slots (0 = none).
    BgLangMessage2 {
        entry: i32,
        msg_type: u8,
        source: Option<ObjectGuid>,
        arg_ids: [i32; 2],
    },
    /// `SendWorldText` world announcement with a
    /// `mangos_string` entry (BG started announce):
    /// actor formats (name, level range carried as
    /// strings by the map) to every session.
    BgWorldText { text: String },
    /// Questgiver gameobject used (`GAMEOBJECT_TYPE_QUESTGIVER`
    /// `Use` arm): the actor sends the quest list
    /// ( `PrepareGossipMenu` + `SendPreparedGossip`).
    QuestGiverHello {
        player: ObjectGuid,
        object: ObjectGuid,
    },
    /// Persist `respawn_time = 0` for a creature spawn
    /// (expired row consumed at spawn).
    ClearCreatureRespawn { guid_low: u32, instance_id: u32 },
    /// Persist `respawn_time = 0` for a gameobject spawn.
    ClearGameObjectRespawn { guid_low: u32, instance_id: u32 },
    /// Persist a future creature respawn time
    /// (`REPLACE INTO creature_respawn`, death in
    /// the current scope).
    StoreCreatureRespawn {
        guid_low: u32,
        respawn_time: u64,
        map_id: u32,
        instance_id: u32,
    },
    /// A unit died (the current scope damage; threat/loot are
    /// the current scope consumers).
    UnitDied {
        guid: ObjectGuid,
        killer: Option<ObjectGuid>,
    },
    /// Persist a pet row (`SavePetToDB` snapshot
    /// taken by the map at the 's trigger points;
    /// `mode` is the slot value to write).
    SavePet {
        row: Box<mangos_entities::PetRow>,
        mode: u32,
    },
    /// `DeleteFromDB` (abandoned hunter pet).
    DeletePet { pet_id: u32 },
    /// The `LoadPetFromDB` slot-promotion UPDATE pair.
    PromotePet { owner_low: u32, pet_id: u32 },
    /// The `HandlePetRename` immediate name UPDATE.
    RenamePet {
        owner_low: u32,
        pet_id: u32,
        name: String,
    },
    /// `DoCreateItem` grant request: store
    /// `count` of `item_id` for `player` (count
    /// already clamped to one stack by the effect;
    /// the actor runs the `CanStoreNewItem` subset,
    /// writes the rows, and sends `SendNewItem`).
    CreateItem {
        player: ObjectGuid,
        item_id: u32,
        count: u32,
    },
    /// `TakeReagents` consumption: the map
    /// already mutated the player's live inventory
    /// rows; the actor persists each
    /// (item guid, new count) pair (0 deletes).
    ItemCountsChanged {
        player: ObjectGuid,
        changes: Vec<(u32, u32)>,
    },
    /// Cross-map player transfer request
    /// (`TeleportTo` far arm of
    /// the teleport-units effect): the actor runs
    /// its `teleport_player` far-transfer flow.
    TeleportPlayer {
        player: ObjectGuid,
        map_id: u32,
        position: Position,
    },
    /// Cross-map taxi continuation (
    /// the flight reset in the worldport-ack handler):
    /// emitted immediately after the `TeleportPlayer`
    /// of a map-switching flight; the actor applies
    /// it once the player lands in the new map.
    TaxiResume {
        player: ObjectGuid,
        resume_node: u32,
    },
    /// Knockback launched on a player
    /// (`OnKnockBack` +
    /// `SetLaunched`): the actor marks the
    /// session anticheat launched and seeds the
    /// jump initial speed.
    KnockBack {
        player: ObjectGuid,
        vertical_speed: f32,
    },
    /// Persist one item stack's count
    /// (`DestroyItemCount` consumption; 0 deletes
    /// both rows). Baseline already edited by the map.
    SetItemCount { item_guid: u32, count: u32 },
    /// Persist one item's charges text
    /// (`TakeCastItem` write-back). Baseline already
    /// edited by the map.
    SetItemCharges { item_guid: u32, charges: String },
    /// `AI()->MovementInform(type, id)` — consumed by the
    /// AI layer; emitted by Point/Waypoint generators.
    MovementInform {
        guid: ObjectGuid,
        motion_type: u32,
        point_id: u32,
    },
    /// `AI()->JustReachedHome()` (Home generator arrival).
    JustReachedHome { guid: ObjectGuid },
    /// Chase `_reachTarget`: in melee reach — the
    /// `Attack(target, true)` hook (melee is the current scope/6).
    ChaseReached {
        guid: ObjectGuid,
        target: ObjectGuid,
    },
    /// Waypoint node carried a `script_id`
    /// (`ScriptsStart(sCreatureMovementScripts, ...)`) —
    /// consumed by the script engine.
    WaypointScript {
        guid: ObjectGuid,
        script_id: u32,
        point_id: u32,
    },
    /// Persist a resurrectable corpse
    /// (persistence REPLACE).
    CorpseSave(Box<mangos_entities::corpse::CorpseSaveRow>),
    /// Delete a player's persisted corpse rows
    /// (`DeleteFromDB`; bones never persist).
    CorpseDelete { player_low: u32 },
    /// Persist one world-DB saved variable
    /// (`ObjectMgr::_SaveVariable` row write; the map already
    /// holds the live value — S14).
    SaveVariable { index: u32, value: u32 },
    /// Persist one instance's data blob for instanceable
    /// non-battleground maps (`InstanceData::SaveToDB`:
    /// `UPDATE instance SET data WHERE id` — S14; battleground
    /// maps never emit this, like the oracle's `IsBattleGround`
    /// early return).
    SaveInstanceData {
        map_id: u32,
        instance_id: u32,
        data: String,
    },
}

pub(crate) struct PlayerEntry {
    pub(crate) player: Player,
    pub(crate) visible: HashSet<ObjectGuid>,
    /// `m_lastNotifiedPosition`.
    pub(crate) last_notified: Position,
    /// A full camera re-scan is due (entry or relocation
    /// past the lower limit).
    pub(crate) scan_due: bool,
    /// `m_zoneUpdateId` / `m_areaUpdateId` (0 until the
    /// first zone refresh after map entry).
    pub(crate) zone_id: u32,
    pub(crate) area_id: u32,
}

/// One simulated map instance.
/// One cooldown entry (`CooldownData` subset):
/// expiry on the map ms clock, the item that created
/// it (0 for spell casts), and the permanent hold of
/// `SPELL_ATTR_COOLDOWN_ON_EVENT` spells (never
/// expires, never saved; converted to a timed entry
/// when the aura fades).
#[derive(Clone, Copy)]
pub(crate) struct CooldownEntry {
    pub expiry_ms: u32,
    pub item_id: u32,
    pub permanent: bool,
    /// Effective spell category recorded at add
    /// time (item spell rows can override the
    /// spell's own category); only meaningful on
    /// spell-key entries, where the save snapshot
    /// reads it.
    pub category: u32,
    /// Originating spell id (the 's per-spell
    /// cooldown entry identity; on category-key
    /// entries this is the spell that started the
    /// category cooldown, 0 when unknown).
    pub spell_id: u32,
}

impl CooldownEntry {
    pub(crate) fn timed(expiry_ms: u32) -> Self {
        Self {
            expiry_ms,
            item_id: 0,
            permanent: false,
            category: 0,
            spell_id: 0,
        }
    }
}

/// One loaded `character_spell_cooldown` row in
/// remaining-time form (`_LoadSpellCooldowns`
/// output), seeded into the map at login.
pub struct LoadedCooldown {
    pub spell: u32,
    pub item_id: u32,
    pub category: u32,
    pub spell_remaining_ms: u32,
    pub category_remaining_ms: u32,
}

pub struct Map {
    #[allow(clippy::struct_field_names)] // matches the Rust id accessor
    pub(crate) map_id: u32,
    pub(crate) instance_id: u32,
    pub(crate) config: MapConfig,
    pub(crate) stores: Arc<WorldStores>,
    pub(crate) rng: crate::WorldRng,
    pub(crate) players: HashMap<ObjectGuid, PlayerEntry>,
    pub(crate) creatures: HashMap<ObjectGuid, Creature>,
    pub(crate) gameobjects: HashMap<ObjectGuid, GameObject>,
    /// `GameObjectAI` script state by GO guid (only
    /// GOs whose template `script_name` maps to a
    /// implemented `GOGetAI` script get an entry).
    pub(crate) go_ai: HashMap<ObjectGuid, crate::content::GoAiState>,
    /// Dynamic-GO runtime state:
    /// creating spell, trap cooldown/arming and use
    /// count for non-DB gameobjects ( `m_spellId`,
    /// `m_cooldownTime`, `m_useTimes`, loot-state
    /// subset). Static trap GOs get an entry lazily on
    /// first trap tick.
    pub(crate) go_runtime: HashMap<ObjectGuid, crate::gameobjects::GoRuntime>,
    /// escort/follower AI state
    /// (`npc_escortAI` / `FollowerAI` members).
    pub(crate) escorts: HashMap<ObjectGuid, crate::escort::EscortKind>,
    /// Creature-group (formation) membership: group shells by original
    /// leader DB guid-low (`CreatureGroupsManager::m_groups`) plus the
    /// per-creature membership link (the oracle `m_creatureGroup`
    /// pointer). Seeded at spawn time from `creature_groups` rows and
    /// joined at runtime (`JoinCreatureGroup`); see `creature_groups.rs`.
    pub(crate) creature_groups: HashMap<u32, crate::creature_groups::CreatureGroup>,
    pub(crate) creature_group_of: HashMap<ObjectGuid, u32>,
    /// Active game events on this map; pushed
    /// by the world actor's the event manager.
    pub(crate) active_game_events: std::collections::HashSet<u16>,
    /// Scripted map events (`m_mScriptedEvents`):
    /// id -> live event state. D33/S12 keep the
    /// instance/GO trigger stores; this map serves
    /// the DB-script commands 61-66/69 only.
    pub(crate) scripted_events: HashMap<u32, crate::scripts::ScriptedEvent>,
    /// Creature corpse loot by creature guid (,
    /// `loot`).
    pub(crate) loots: HashMap<ObjectGuid, crate::loot::LootState>,
    /// Item container loot by item-object guid
    /// ( `loot` + `ItemLootUpdateState`;
    /// absent is `ITEM_LOOT_NONE`).
    pub(crate) item_loots:
        HashMap<ObjectGuid, (crate::loot::LootState, crate::loot::ItemLootUpdateState)>,
    /// Loot taps by creature guid (
    /// `m_lootRecipientGuid` / group recipient id).
    pub(crate) loot_taps: HashMap<ObjectGuid, crate::loot::LootTap>,
    /// Open loot window per player (
    /// `player_loot_guid`).
    pub(crate) player_loot_guid: HashMap<ObjectGuid, ObjectGuid>,
    /// One-shot area-loot merge arming per player (S9): set by
    /// `arm_area_loot` for WNL sessions, consumed by the next
    /// window open of any kind.
    pub(crate) area_loot_armed: HashSet<ObjectGuid>,
    /// Open merged area-loot windows per player (S9): the slot →
    /// true-source mapping for the window at `player_loot_guid`.
    pub(crate) area_loot_merges: HashMap<ObjectGuid, crate::area_loot::AreaLootMerge>,
    /// Skinning head-start deadlines by creature guid
    /// ( `skinning_for_others deadline`, set to
    /// 5000 ms at `AllLootRemovedFromCorpse`, ticked in
    /// the creature update; here an absolute `now_ms`
    /// deadline — absent or expired means everyone may
    /// skin, matching `!skinningForOthersTimer`).
    /// Cleared with the loot/tap state on respawn and
    /// despawn.
    pub(crate) skinning_for_others: HashMap<ObjectGuid, u64>,
    /// Per-trigger throttle (`AreaTrigger_at_scent_larkorwi` static
    /// cooldown map, S19e): trigger id -> earliest re-fire `now_unix`.
    pub(crate) trigger_cooldown_until: HashMap<u32, u64>,
    /// Pickpocketed creatures (
    /// `pickpocketed set`): set on first
    /// pickpocket fill, cleared by body generation
    /// ( `GenerateLootForBody`) and with the
    /// loot/tap state on respawn/despawn — but NOT by
    /// window release, so a reopen after full loot
    /// refills quest-only.
    pub(crate) pickpocketed: HashSet<ObjectGuid>,
    /// `GenerateLocalLowGuid(HIGHGUID_GAMEOBJECT)`
    /// counter (seeded past the DB guid space like
    /// `summon_counter`).
    pub(crate) go_low_counter: u32,
    /// `m_ObjectSlotGuid[4]` for
    /// `SPELL_EFFECT_SUMMON_OBJECT_SLOT1..4`.
    pub(crate) unit_object_slots: HashMap<ObjectGuid, [Option<ObjectGuid>; 4]>,
    /// Live dynamic objects (the current scope).
    pub(crate) dynobjects: HashMap<ObjectGuid, mangos_entities::dynobject::DynObject>,
    /// Player corpses and bones on this map
    /// (`ObjectAccessor` corpse registry, map half).
    pub(crate) corpses: HashMap<ObjectGuid, mangos_entities::corpse::Corpse>,
    /// `GenerateCorpseLowGuid` counter, seeded by the
    /// actor past the persisted `corpse` table max.
    pub(crate) corpse_counter: u32,
    /// Pending spell resurrect offers by dead player
    /// (`m_resurrectData`, map-local half).
    pub(crate) resurrect_requests: HashMap<ObjectGuid, crate::death::ResurrectRequest>,
    /// Dynobj affected-pass throttle accumulator.
    pub(crate) dynobj_tick_ms: u32,
    /// Aura-changed victims with unconsumed VS updates (design §7.4):
    /// marked on aura apply/refresh/stack-change/removal, drained by
    /// the world actor's VS service each tick. Holds victim guids only;
    /// per-caster filtering happens at snapshot time.
    pub(crate) vs_dirty: HashSet<ObjectGuid>,
    /// Cast-state transitions with unconsumed CL updates (design
    /// §7.9): recorded beside the real lifecycle change (start,
    /// pushback, stop), drained by the world actor's CL service
    /// each tick. Stops carry their interrupt flag; starts and
    /// pushbacks re-resolve the live slot at drain time.
    pub(crate) cl_events: Vec<crate::spells::cl::ClEvent>,
    /// Runtime cell index for units/GOs (guid sets per
    /// cell id) — visibility queries walk these.
    pub(crate) cells: HashMap<u32, CellObjects>,
    /// DB spawn cells whose objects are instantiated.
    pub(crate) spawn_cells_loaded: HashSet<u32>,
    /// Transport gameobjects by guid (created at map
    /// construction from the transport spawn sets; motion
    /// deferred with the transport system).
    pub(crate) events: Vec<MapEvent>,
    /// Live per-zone weather (`m_weathers`).
    pub(crate) zone_weather: HashMap<u32, crate::weather::ZoneWeather>,
    pub(crate) players_timer: ShortIntervalTimer,
    /// Server ms clock stamped into creates/movement.
    pub(crate) now_ms: u32,
    pub(crate) now_unix: u64,
    /// Per-creature movement generators (the current scope).
    pub(crate) motion: HashMap<ObjectGuid, crate::motion::MotionMaster>,
    /// `splineCounter`.
    pub(crate) spline_counter: u32,
    /// Ground-height source (`.map` grid files).
    pub(crate) heights: crate::motion::Heights,
    /// Detour navmesh host (`.mmap`/`.mmtile` files).
    pub(crate) navhost: crate::motion::NavHost,
    /// Per-creature AI runtime (the current scope): temp summons attach
    /// at summon, others lazily
    /// on first AI update or first damage taken.
    pub(crate) ai: HashMap<ObjectGuid, crate::ai::CreatureAi>,
    /// In-progress casts by caster (the current scope).
    pub(crate) casts: HashMap<ObjectGuid, crate::spells::ActiveCast>,
    /// Queued next-swing spells by caster (`CURRENT_MELEE_SPELL`,
    /// `SpellCaster.h:85`; JEF-474 slice A): a non-triggered
    /// next-swing cast queues here instead of executing, fires on
    /// the next main-hand non-extra swing, and clears on
    /// attack-stop/death. Lives outside `casts` so a queued
    /// spell never blocks swings or normal casts (the oracle's
    /// `IsNonMeleeSpellCasted` exclusion).
    pub(crate) melee_spells: HashMap<ObjectGuid, crate::spells::ActiveCast>,
    /// Item instance guids currently offered in a trade window
    /// (`Item::IsInTrade`, `Item.h:77`): the cast-item gate
    /// fails `ITEM_GONE` for these (`Spell.cpp:7183`).
    /// Staged empty — the window itself is actor-side
    /// (`mangosd` trade state; offered rows stay in
    /// `deferred.inventory` with no in-trade mark), so the
    /// bridge populates this when that lane lands.
    pub(crate) in_trade_items: HashSet<u32>,
    /// One-shot `m_originalCasterGUID` for the next
    /// `cast_spell` begin (consumed into the cast).
    pub(crate) next_original_caster: Option<ObjectGuid>,
    /// Triggered casts with a cast timer, ticking
    /// outside the current-cast slot ( event
    /// spells; only channeled triggered casts take
    /// the slot).
    pub(crate) pending_triggered: Vec<(ObjectGuid, crate::spells::ActiveCast)>,
    /// Projectile-delayed spell hits in flight
    /// (`SPELL_STATE_DELAYED` target timers).
    pub(crate) pending_delayed: Vec<crate::spells::DelayedSpellHit>,
    /// Spell + category cooldowns (map ms clock):
    /// (caster, spell id) and (caster, category) share
    /// one map via the high-bit tag on the id.
    pub(crate) cooldowns: HashMap<(ObjectGuid, u32), CooldownEntry>,
    /// Per-caster single-target spell tracking
    /// (`Unit::m_singleCastSpellTargets`,
    /// `Unit.h:770`): (caster, spell id) -> victim for
    /// `SPELL_CUSTOM_SINGLE_TARGET_AURA` (`0x100`) aura
    /// spells. The apply hook strips pairing spells on
    /// other victims (`Unit.cpp:3437-3466`) and registers
    /// the new spell; holder removal unregisters
    /// (`SpellAuras.cpp:7328-7337`); unit removal purges
    /// (`Unit.cpp:3974-3988`, second half).
    pub(crate) single_cast_targets: HashMap<(ObjectGuid, u32), ObjectGuid>,
    /// Delayed proc checks (`m_pendingProcChecks`,
    /// dealer-side queue flushed when due).
    pub(crate) pending_procs: Vec<crate::procs::PendingProc>,
    /// True while `cast_spell` runs for a proc
    /// handler (marks the cast aura-triggered for
    /// proc-chain gating).
    pub(crate) in_proc_cast: bool,
    /// Dead creatures awaiting respawn: guid -> respawn
    /// unix time (the current scope death handling).
    pub(crate) respawns_due: HashMap<ObjectGuid, u64>,
    /// Scheduled generic script steps (`m_scriptSchedule`,
    /// the current scope): (due map ms, insertion sequence) ->
    /// step. keys by game-time seconds; the map ms
    /// clock gives the same order with finer grain
    /// (recorded deviation).
    pub(crate) script_schedule:
        std::collections::BTreeMap<(u64, u64), crate::scripts::ScheduledScript>,
    pub(crate) script_seq: u64,
    /// Server variables (`ObjectMgr::m_SavedVariables` store):
    /// the live copy of the world-DB `variables` table. Every
    /// mutation runs through `set_saved_variable`, which persists
    /// the row immediately (`MapEvent::SaveVariable` — S14); boot
    /// seeds the copy via `seed_saved_variables`.
    pub(crate) saved_variables: HashMap<u32, u32>,
    /// `InstanceData` field stores (present on instanced
    /// maps only, match `GetInstanceData` null on
    /// world maps).
    pub(crate) instance_data: HashMap<u32, u32>,
    pub(crate) instance_data64: HashMap<u32, u64>,
    /// Delayed creature despawns (the current scope
    /// `DespawnOrUnsummon(msTimeToDespawn, respawn)`):
    /// guid -> (despawn-at map ms, respawn delay sec;
    /// `u32::MAX` = never respawn).
    pub(crate) despawns_due: HashMap<ObjectGuid, (u64, u32)>,
    /// Delayed pet unsummons (`Pet::DelayedUnsummon`,
    /// S6 state family): guid -> (unsummon-at map ms, pet-save mode).
    pub(crate) pet_unsummons_due: HashMap<ObjectGuid, (u64, u32)>,
    /// Staged temporary-faction flags
    /// (`Creature::SetFactionTemporary`, S6 state family):
    /// guid -> flags. The pre-change template rides alongside in
    /// `temp_faction_original` so `RestoreFaction` can restore it.
    /// Readers are staged S6 API (see `state.rs`); the allow lapses
    /// when the faction remainder lands.
    #[allow(dead_code)]
    pub(crate) temp_faction_flags: HashMap<ObjectGuid, u32>,
    /// Pre-temporary-faction templates staged by
    /// `set_faction_temporary` (S6 state family): guid -> template.
    /// Readers are staged S6 API (see `state.rs`); the allow lapses
    /// when the faction remainder lands.
    #[allow(dead_code)]
    pub(crate) temp_faction_original: HashMap<ObjectGuid, u32>,
    /// Temporary summons (the current scope): guid -> lifecycle.
    pub(crate) summons: HashMap<ObjectGuid, SummonState>,
    /// Live totems: totem guid -> lifecycle/AI state
    /// ( `Totem` object state).
    pub(crate) totems: HashMap<ObjectGuid, TotemState>,
    /// Controlled pets: pet guid ->
    /// charm state.
    pub(crate) pets: HashMap<ObjectGuid, crate::pets::PetState>,
    /// Local counter for summon guids (DB spawn guids
    /// stay well below this band on the bench).
    pub(crate) summon_counter: u32,
    /// Objects with visibility switched off
    /// (`VISIBILITY_OFF` / `SetVisible(false)`): the
    /// Deadmines patrols and the Darkmoon chest.
    pub(crate) hidden_objects: std::collections::HashSet<ObjectGuid>,
    /// Hand-implemented instance script state
    /// (`InstanceData`), created from
    /// `map_template.script_name` for maps with a
    /// real instance id.
    pub(crate) instance: Option<crate::content::InstanceState>,
    /// Live battleground match (`BattleGround` +
    /// `BattleGroundMap` pair), created by the BG
    /// manager through `init_battleground`
    ///.
    pub bg: Option<Box<crate::battlegrounds::BgState>>,
    /// Silithus `OutdoorPvP` state (`OutdoorPvPSI`;
    /// map-local, in-memory only).
    pub(crate) outdoor_si: SiState,
    /// Eastern Plaguelands towers state (`OutdoorPvPEP`;
    /// map-local, in-memory only).
    pub(crate) outdoor_ep: EpState,
}

/// `Totem` object state: owner, slot, the
/// totem's own spell (creature template
/// `spells[0]`), passive/active split
/// (`SetTypeBySummonSpell`: cast time > 0 is
/// active), remaining duration, and the
/// `TotemAI` victim memory.
pub(crate) struct TotemState {
    pub owner: ObjectGuid,
    pub slot: Option<usize>,
    pub totem_spell_id: u32,
    pub active: bool,
    /// Remaining lifetime (`m_duration`); `None`
    /// for permanent totems.
    pub duration_ms: Option<u32>,
    pub victim: ObjectGuid,
}

/// `TempSummon` lifecycle (the current scope subset).
pub(crate) struct SummonState {
    pub summoner: ObjectGuid,
    /// `TempSummonType`.
    pub kind: u32,
    /// Absolute map-ms despawn/kill time for the timed
    /// types; `None` for manual/corpse types.
    pub despawn_at_ms: Option<u64>,
    pub despawn_delay_ms: u32,
}

#[derive(Default)]
pub(crate) struct CellObjects {
    pub(crate) players: HashSet<ObjectGuid>,
    pub(crate) creatures: HashSet<ObjectGuid>,
    pub(crate) gameobjects: HashSet<ObjectGuid>,
    pub(crate) dynobjects: HashSet<ObjectGuid>,
    pub(crate) corpses: HashSet<ObjectGuid>,
}

impl Map {
    #[must_use]
    pub fn new(
        map_id: u32,
        instance_id: u32,
        config: MapConfig,
        stores: Arc<WorldStores>,
        rng: crate::WorldRng,
    ) -> Map {
        let mut players_timer = ShortIntervalTimer::new();
        players_timer.set_interval(config.update_players_diff);
        let instance = (instance_id != 0)
            .then(|| {
                stores
                    .maps
                    .get(map_id)
                    .and_then(|e| crate::content::InstanceState::for_script(&e.script_name))
            })
            .flatten();
        Map {
            map_id,
            instance_id,
            config,
            stores,
            rng,
            players: HashMap::new(),
            creatures: HashMap::new(),
            gameobjects: HashMap::new(),
            go_ai: HashMap::new(),
            go_runtime: HashMap::new(),
            escorts: HashMap::new(),
            creature_groups: HashMap::new(),
            creature_group_of: HashMap::new(),
            active_game_events: std::collections::HashSet::new(),
            scripted_events: HashMap::new(),
            loots: HashMap::new(),
            item_loots: HashMap::new(),
            loot_taps: HashMap::new(),
            player_loot_guid: HashMap::new(),
            area_loot_armed: HashSet::new(),
            area_loot_merges: HashMap::new(),
            skinning_for_others: HashMap::new(),
            pickpocketed: HashSet::new(),
            go_low_counter: 0x00F0_0000,
            unit_object_slots: HashMap::new(),
            dynobjects: HashMap::new(),
            corpses: HashMap::new(),
            corpse_counter: 0,
            resurrect_requests: HashMap::new(),
            dynobj_tick_ms: 0,
            vs_dirty: HashSet::new(),
            cl_events: Vec::new(),
            cells: HashMap::new(),
            spawn_cells_loaded: HashSet::new(),
            events: Vec::new(),
            zone_weather: HashMap::new(),
            players_timer,
            now_ms: 0,
            now_unix: 0,
            motion: HashMap::new(),
            spline_counter: 1,
            heights: crate::motion::Heights::new(map_id, None),
            navhost: crate::motion::NavHost::new(map_id, None),
            ai: HashMap::new(),
            casts: HashMap::new(),
            melee_spells: HashMap::new(),
            in_trade_items: HashSet::new(),
            next_original_caster: None,
            pending_triggered: Vec::new(),
            pending_delayed: Vec::new(),
            cooldowns: HashMap::new(),
            single_cast_targets: HashMap::new(),
            trigger_cooldown_until: HashMap::new(),
            pending_procs: Vec::new(),
            in_proc_cast: false,
            respawns_due: HashMap::new(),
            script_schedule: std::collections::BTreeMap::new(),
            script_seq: 0,
            saved_variables: HashMap::new(),
            instance_data: HashMap::new(),
            instance_data64: HashMap::new(),
            despawns_due: HashMap::new(),
            pet_unsummons_due: HashMap::new(),
            temp_faction_flags: HashMap::new(),
            temp_faction_original: HashMap::new(),
            summons: HashMap::new(),
            totems: HashMap::new(),
            outdoor_si: SiState::default(),
            outdoor_ep: EpState::default(),
            pets: HashMap::new(),
            summon_counter: 0x00F0_0000,
            hidden_objects: std::collections::HashSet::new(),
            instance,
            bg: None,
        }
    }

    /// Points the height source at the extracted `.map`
    /// directory (binary boot; tests may leave it unset,
    /// in which case ground queries fall back to the
    /// caller's z hint).
    pub fn set_maps_dir(&mut self, dir: Option<std::path::PathBuf>) {
        self.heights = crate::motion::Heights::new(self.map_id, dir);
    }

    /// Points the vmap host at the extracted
    /// `vmaps` directory (binary boot; call after
    /// `set_maps_dir`, which rebuilds `Heights`).
    pub fn set_vmaps_dir(
        &mut self,
        dir: Option<std::path::PathBuf>,
        enable_los: bool,
        enable_height: bool,
    ) {
        self.heights.set_vmaps_dir(dir, enable_los, enable_height);
    }

    #[must_use]
    pub fn id(&self) -> u32 {
        self.map_id
    }

    #[must_use]
    pub fn instance_id(&self) -> u32 {
        self.instance_id
    }

    /// `ObjectMgr::GetSavedVariable(index, default)`: the live
    /// value, or `default` when the index was never set (S14).
    #[must_use]
    pub fn get_saved_variable(&self, index: u32, default: u32) -> u32 {
        self.saved_variables.get(&index).copied().unwrap_or(default)
    }

    /// `ObjectMgr::SetSavedVariable(index, value)`: update the live
    /// copy and persist the row at once (`MapEvent::SaveVariable`).
    /// Unchanged values emit nothing (the oracle returns early on
    /// no-change too — `ObjectMgr.cpp:585`). Recorded deviation:
    /// the oracle defaults to `autoSave=false` with a periodic
    /// `WUPDATE_SAVE_VAR` flush; this always persists immediately
    /// (no world timer exists actor-side; see
    /// `mangos_db::world_variables`).
    pub fn set_saved_variable(&mut self, index: u32, value: u32) {
        if self.saved_variables.get(&index).copied() == Some(value) {
            return;
        }
        self.saved_variables.insert(index, value);
        self.events.push(MapEvent::SaveVariable { index, value });
    }

    /// `ObjectMgr::InitSavedVariable(index, value)`: insert only
    /// when absent (persisting the fresh row), otherwise leave the
    /// loaded value alone (S14).
    pub fn init_saved_variable(&mut self, index: u32, value: u32) {
        if self.saved_variables.contains_key(&index) {
            return;
        }
        self.saved_variables.insert(index, value);
        self.events.push(MapEvent::SaveVariable { index, value });
    }

    /// Boot seed from the world-DB `variables` load: replaces the
    /// live copy wholesale, emitting nothing (nothing changed yet —
    /// the rows are already in the DB). Silithus max-resources rides
    /// along (`OutdoorPvPSI::SetupZoneScript`,
    /// `OutdoorPvPSI.cpp:69`: max from 2317, default 200, gathered
    /// reset to 0 — the default already holds, S15).
    pub fn seed_saved_variables(&mut self, rows: &HashMap<u32, u32>) {
        self.saved_variables.clone_from(rows);
        self.outdoor_si.max_resources = rows
            .get(&crate::outdoor_pvp_si::SI_WS_SILITHYST_MAX)
            .copied()
            .unwrap_or(crate::outdoor_pvp_si::SI_MAX_DEFAULT);
    }

    /// Encode the generic `SET_INST_DATA` stores into one blob:
    /// whitespace-separated `32 <index> <value>` / `64 <index>
    /// <value>` triples sorted by (width, index). Only this generic
    /// store round-trips here — the per-dungeon `InstanceState`
    /// structs keep their own fields (encounter-state serialization
    /// is S16's, not S14's).
    #[must_use]
    pub fn encode_instance_data_blob(
        data: &HashMap<u32, u32>,
        data64: &HashMap<u32, u64>,
    ) -> String {
        let mut out = String::new();
        let mut keys: Vec<u32> = data.keys().copied().collect();
        keys.sort_unstable();
        for key in keys {
            out.push_str("32 ");
            out.push_str(&key.to_string());
            out.push(' ');
            out.push_str(&data[&key].to_string());
            out.push(' ');
        }
        let mut keys64: Vec<u32> = data64.keys().copied().collect();
        keys64.sort_unstable();
        for key in keys64 {
            out.push_str("64 ");
            out.push_str(&key.to_string());
            out.push(' ');
            out.push_str(&data64[&key].to_string());
            out.push(' ');
        }
        out
    }

    /// Parse a blob from [`Map::encode_instance_data_blob`]; a
    /// truncated tail or a malformed triple is dropped (never
    /// half-applied), and unknown widths are skipped.
    #[must_use]
    pub fn decode_instance_data_blob(blob: &str) -> (HashMap<u32, u32>, HashMap<u32, u64>) {
        let mut data = HashMap::new();
        let mut data64 = HashMap::new();
        let mut tokens = blob.split_whitespace();
        while let (Some(width), Some(index), Some(value)) =
            (tokens.next(), tokens.next(), tokens.next())
        {
            let (Ok(index), Ok(value)) = (index.parse::<u32>(), value.parse::<u64>()) else {
                continue;
            };
            match width {
                "32" => {
                    data.insert(index, value as u32);
                }
                "64" => {
                    data64.insert(index, value);
                }
                _ => {}
            }
        }
        (data, data64)
    }

    /// Seed persisted instance state (boot path; emits nothing).
    /// Format dispatch (S16): the per-dungeon `Save()` encounter
    /// string loads via `instance_load` (which scrubs `IN_PROGRESS`
    /// like the oracle `Load`); the S14 generic `32`/`64`-triples
    /// blob seeds the generic stores. Rows written by S14 keep
    /// loading; S16 rows load the encounter state.
    pub fn seed_instance_data_blob(&mut self, blob: &str) {
        if blob.split_whitespace().next().is_none() {
            return;
        }
        if Self::looks_like_generic_blob(blob) {
            let (data, data64) = Self::decode_instance_data_blob(blob);
            self.instance_data = data;
            self.instance_data64 = data64;
        } else {
            self.instance_load(blob);
        }
    }

    /// Whether `blob` is an S14 generic `32`/`64`-triples blob
    /// rather than a per-dungeon encounter string: nonempty,
    /// a multiple of three tokens, every third token a width
    /// marker.
    fn looks_like_generic_blob(blob: &str) -> bool {
        let toks: Vec<&str> = blob.split_whitespace().collect();
        !toks.is_empty()
            && toks.len() % 3 == 0
            && toks.iter().step_by(3).all(|w| *w == "32" || *w == "64")
    }

    /// Persist the generic stores for instanceable non-battleground
    /// maps (`InstanceData::SaveToDB` shape, `UPDATE instance SET
    /// data` — S14). Battleground maps emit nothing (the oracle's
    /// `IsBattleGround` early return). Non-instanceable maps have no
    /// writers (`SET_INST_DATA*` gates on `instance_id != 0`), so
    /// the oracle's `UPDATE world SET data` route stays unwired —
    /// narrowing, not a drop: nothing can populate it.
    pub fn save_instance_data(&mut self) {
        if self.bg.is_some() || !self.stores.maps.is_instance_map(self.map_id) {
            return;
        }
        // S16 content: the per-dungeon `Save()` encounter string
        // when the map kind has one (oracle-faithful: the oracle
        // stores only that string); otherwise the generic blob.
        let data = self.instance_save().unwrap_or_else(|| {
            Self::encode_instance_data_blob(&self.instance_data, &self.instance_data64)
        });
        self.events.push(MapEvent::SaveInstanceData {
            map_id: self.map_id,
            instance_id: self.instance_id,
            data,
        });
    }

    /// Persistent-state instance key for respawn rows
    /// (`m_instanceid`): dungeon
    /// maps scope rows to this instance; other maps
    /// keep the spawn's instanciated-continent id
    /// (0 when continents are not instanciated).
    pub(crate) fn respawn_instance_key(&self, continent_instance_id: u32) -> u32 {
        if self.stores.maps.is_instance_map(self.map_id) {
            self.instance_id
        } else {
            continent_instance_id
        }
    }

    /// Respawn instance key for a DB creature spawn
    /// guid (death/despawn store paths).
    pub(crate) fn creature_respawn_key(&self, guid_low: u32) -> u32 {
        let continent_id = self
            .stores
            .spawns
            .creature(guid_low)
            .map_or(0, |data| data.instanciated_continent_instance_id);
        self.respawn_instance_key(continent_id)
    }

    #[must_use]
    pub fn player_count(&self) -> usize {
        self.players.len()
    }

    #[must_use]
    pub fn creature_count(&self) -> usize {
        self.creatures.len()
    }

    #[must_use]
    pub fn gameobject_count(&self) -> usize {
        self.gameobjects.len()
    }

    /// One gameobject by guid (tests/tools).
    #[must_use]
    pub fn gameobject(&self, guid: ObjectGuid) -> Option<&GameObject> {
        self.gameobjects.get(&guid)
    }

    #[must_use]
    pub fn player(&self, guid: ObjectGuid) -> Option<&Player> {
        self.players.get(&guid).map(|e| &e.player)
    }

    pub fn player_mut(&mut self, guid: ObjectGuid) -> Option<&mut Player> {
        self.players.get_mut(&guid).map(|e| &mut e.player)
    }

    pub fn creature_mut(&mut self, guid: ObjectGuid) -> Option<&mut Creature> {
        self.creatures.get_mut(&guid)
    }

    #[must_use]
    pub fn creature(&self, guid: ObjectGuid) -> Option<&Creature> {
        self.creatures.get(&guid)
    }

    /// GUIDs currently visible to a player (tests/tools).
    #[must_use]
    pub fn visible_to(&self, guid: ObjectGuid) -> Option<&HashSet<ObjectGuid>> {
        self.players.get(&guid).map(|e| &e.visible)
    }

    pub fn drain_events(&mut self) -> Vec<MapEvent> {
        std::mem::take(&mut self.events)
    }

    pub(crate) fn cell_of(position: Position) -> u32 {
        cell_id(position.x, position.y)
    }

    /// `Add(Player*)` subset: activates spawn cells in
    /// range, registers the player, sends init-self, and
    /// only then runs the first visibility pass.
    /// Order matters: the local player
    /// create must precede surrounding object creates.
    pub fn add_player(
        &mut self,
        mut player: Player,
        respawns: &RespawnTimes,
        now_unix: u64,
        now_ms: u32,
    ) {
        self.now_unix = now_unix;
        self.now_ms = now_ms;
        let guid = player.unit.guid();
        let position = player.unit.world.position();
        let activated = self.activate_cells_around(position, respawns);
        // Grid-load spawns have already had their own
        // Add-to-world pass before this player is inserted;
        // the newcomer therefore receives CREATE_OBJECT,
        // matching Add(WorldObject*) clearing
        // m_isNewObject after UpdateObjectVisibility.
        for activated_guid in activated {
            self.clear_is_new(activated_guid);
        }
        // `m_honorMgr.Update()` (login initial
        // packets, before init-self is built).
        player.honor_update(self.game_day(), self.config.honor_week_begin_day);
        player.unit.world.object.add_to_world();
        // The player is not new yet for SendInitSelf:
        // Add(Player*) sends init-self before the
        // generic WorldObject add sets m_isNewObject, so
        // the local create uses CREATE_OBJECT.
        let cell = Self::cell_of(position);
        self.cells.entry(cell).or_default().players.insert(guid);
        let entry = PlayerEntry {
            player,
            visible: HashSet::new(),
            last_notified: position,
            scan_due: true,
            zone_id: 0,
            area_id: 0,
        };
        self.players.insert(guid, entry);
        // Rebuild persisted container loot before the
        // first visibility pass (
        // `_LoadItemLoot`, state UNCHANGED).
        self.rebuild_item_loot(guid);
        // players always carry a MotionMaster
        // (idle bottom); taxi flight (4f) is the first
        // human-player consumer.
        self.motion_initialize_player(guid);
        // `SendInitSelf` precedes `UpdateObjectVisibility`
        // in `Add`(Player*)`.
        self.build_init_self(guid);
        self.build_init_items(guid);
        // The generic add now marks the newcomer new for
        // other viewers, matching Add(WorldObject*).
        if let Some(entry) = self.players.get_mut(&guid) {
            entry.player.unit.world.object.set_is_new_object(true);
        }
        // The newcomer scans; everyone else re-scans for
        // the newcomer (object-centric path).
        self.scan_player_visibility(guid);
        let others: Vec<ObjectGuid> = self
            .players
            .keys()
            .copied()
            .filter(|g| *g != guid)
            .collect();
        for other in others {
            self.scan_player_visibility(other);
        }
        self.clear_is_new(guid);
        self.update_player_zone(guid, true);
        // `OnPlayerEnter` (instance binding).
        self.instance_on_player_enter(guid);
        // `Player::AddToMap` tail (`Player.cpp:1841`):
        // a temp-unsummoned pet reloads on map entry.
        self.resummon_pet_temporary_unsummoned_if_any(guid);
        // Pending group-loot roll prompts (`Group::
        // SendLootStartRollsForPlayer`): gates
        // this on `SendLootRollUponReconnect` for an
        // already-online reconnect; map entry is the
        // closest hook and only runs when opted in.
        if self.config.send_loot_roll_upon_reconnect {
            self.send_pending_rolls(guid);
        }
    }

    /// `Remove(Player*)` subset: out-of-range to
    /// viewers, returns the aggregate for logout handling.
    pub fn remove_player(&mut self, guid: ObjectGuid) -> Option<Player> {
        // The `Spell` object dies with the session:
        // a cast still preparing/channeling at logout
        // must not outlive it (a stale entry would read
        // SPELL_IN_PROGRESS on the next login forever).
        // A queued next-swing spell dies with it too
        // (the slot clears with the caster, JEF-474).
        self.casts.remove(&guid);
        self.melee_spells.remove(&guid);
        // `OnPlayerLeave` fires while the
        // player is still bound to the map.
        self.instance_on_player_leave(guid);
        // `RemoveFromWorld` ->
        // `RemoveAllGameObjects`.
        self.unit_remove_all_gameobjects(guid);
        // Single-target purge runs while the player is
        // still bound (same 585 pattern as the creature
        // despawn site in `despawn_creature_now`).
        self.purge_single_cast_state(guid);
        let entry = self.players.remove(&guid)?;
        self.motion.remove(&guid);
        let cell = Self::cell_of(entry.player.unit.world.position());
        if let Some(c) = self.cells.get_mut(&cell) {
            c.players.remove(&guid);
        }
        let mut player = entry.player;
        // S9: a leaver holds no window; drop merge bookkeeping with
        // the session (sources keep their own loot state).
        self.area_loot_armed.remove(&guid);
        self.area_loot_merges.remove(&guid);
        player.unit.world.object.remove_from_world();
        // Viewers lose the player; the leaver's own visible
        // set dies with the session.
        let others: Vec<ObjectGuid> = self.players.keys().copied().collect();
        for other in others {
            if self
                .players
                .get(&other)
                .is_some_and(|e| e.visible.contains(&guid))
            {
                let mut data = UpdateData::new();
                data.add_out_of_range_guid(guid);
                self.send_update_data(other, &mut data);
                if let Some(e) = self.players.get_mut(&other) {
                    e.visible.remove(&guid);
                }
            }
        }
        Some(player)
    }

    /// `TerrainInfo::GetAreaFlag`: vmap WMO area overrides,
    /// then the grid area flag, then the map-linked area
    /// fallback (the `Heights` half owns the query order).
    pub(crate) fn area_flag_at(&mut self, position: Position) -> u16 {
        self.heights
            .area_flag_at(position.x, position.y, position.z, &self.stores)
    }

    /// `GetZoneAndAreaId`.
    pub fn zone_and_area_id(&mut self, position: Position) -> (u32, u32) {
        let area_flag = self.area_flag_at(position);
        self.stores
            .areas
            .zone_and_area_by_flag(area_flag, self.map_id)
    }

    /// `SendMessageToSetInRange` for player
    /// chat: queues `packet` for every player within
    /// `range` (3D) of `origin`, including the origin
    /// player, optionally restricted to the origin's team.
    pub fn broadcast_packet_in_range(
        &mut self,
        origin: ObjectGuid,
        range: f32,
        own_team_only: bool,
        packet: &WorldPacket,
    ) {
        let Some((origin_pos, origin_team)) = self
            .players
            .get(&origin)
            .map(|entry| (entry.player.unit.world.position(), entry.player.team))
        else {
            return;
        };
        let range_sq = range * range;
        let recipients: Vec<ObjectGuid> = self
            .players
            .iter()
            .filter(|(_, entry)| {
                if own_team_only && entry.player.team != origin_team {
                    return false;
                }
                let pos = entry.player.unit.world.position();
                let dx = pos.x - origin_pos.x;
                let dy = pos.y - origin_pos.y;
                let dz = pos.z - origin_pos.z;
                dx * dx + dy * dy + dz * dz <= range_sq
            })
            .map(|(guid, _)| *guid)
            .collect();
        for recipient in recipients {
            self.events.push(MapEvent::Packet {
                to: recipient,
                packet: packet.clone(),
            });
        }
    }

    /// A player's current zone id (0 when absent or not yet
    /// refreshed), for friend-list `Area`.
    #[must_use]
    pub fn player_zone_id(&self, guid: ObjectGuid) -> u32 {
        self.players.get(&guid).map_or(0, |entry| entry.zone_id)
    }

    /// A player's current area id (0 when absent or not yet
    /// refreshed), for the binder `SMSG_PLAYERBOUND` word (F4).
    #[must_use]
    pub fn player_area_id(&self, guid: ObjectGuid) -> u32 {
        self.players.get(&guid).map_or(0, |entry| entry.area_id)
    }

    /// Refreshes one player's zone/area and, on a zone
    /// change (or forced first entry), queues
    /// `SMSG_INIT_WORLD_STATES` and the current
    /// The packet half of `UpdateZone` plus its
    /// rest-type branch: a capital
    /// zone that is not PvP-enforced for this player puts
    /// them in `REST_TYPE_IN_CITY`; any other zone change
    /// clears rest unless they are inn-resting (tavern
    /// exit is the relocation-time areatrigger box check in
    /// `check_tavern_exit`, so in-tavern rest survives zone
    /// changes exactly as in the oracle but clears on foot
    /// outside the inn box). PvP/duel side effects of
    /// `UpdateZone` remain with their own systems.
    pub fn update_player_zone(&mut self, guid: ObjectGuid, force: bool) {
        let Some(position) = self
            .players
            .get(&guid)
            .map(|entry| entry.player.unit.world.position())
        else {
            return;
        };
        let (zone_id, area_id) = self.zone_and_area_id(position);
        let (zone_changed, old_zone) = {
            let Some(entry) = self.players.get_mut(&guid) else {
                return;
            };
            let changed = force || entry.zone_id != zone_id;
            let old = entry.zone_id;
            entry.zone_id = zone_id;
            entry.area_id = area_id;
            (changed, old)
        };
        if !zone_changed {
            return;
        }
        self.update_rest_for_zone(guid, zone_id);

        let packet = match self.bg.as_ref().map(|b| b.bg_type_id) {
            Some(1) => self
                .av_fill_initial_world_states(guid)
                .unwrap_or_else(|| build_init_world_states(self.map_id, zone_id)),
            Some(2) => self
                .ws_fill_initial_world_states(guid)
                .unwrap_or_else(|| build_init_world_states(self.map_id, zone_id)),
            Some(3) => self
                .ab_fill_initial_world_states(guid)
                .unwrap_or_else(|| build_init_world_states(self.map_id, zone_id)),
            _ => self
                .si_init_world_states(zone_id)
                .or_else(|| self.ep_init_world_states(zone_id))
                .unwrap_or_else(|| build_init_world_states(self.map_id, zone_id)),
        };
        self.events.push(MapEvent::Packet { to: guid, packet });
        self.si_on_zone_change(guid, old_zone, zone_id);
        self.ep_on_zone_change(guid, old_zone, zone_id);
        if self.config.activate_weather {
            let chances = self.stores.weather_chances.get(zone_id);
            let interval = self.config.change_weather_interval_ms;
            let weather = self
                .zone_weather
                .entry(zone_id)
                .or_insert_with(|| crate::weather::ZoneWeather::new(chances, interval));
            let packet = weather.packet();
            self.events.push(MapEvent::Packet { to: guid, packet });
        }
    }

    /// Tavern areatrigger entry (`packet handler`
    /// tavern branch): `SetRestType(REST_TYPE_IN_TAVERN)`.
    pub fn set_player_rest_tavern(&mut self, guid: ObjectGuid, trigger_id: u32) {
        let now_ms = u64::from(self.now_ms);
        if let Some(entry) = self.players.get_mut(&guid) {
            entry.player.set_rest_type(
                mangos_entities::player::RestType::InTavern,
                trigger_id,
                now_ms,
            );
        }
    }

    fn update_rest_for_zone(&mut self, guid: ObjectGuid, zone_id: u32) {
        use mangos_entities::player::RestType;
        use mangos_entities::unit::Team;
        // `AREA_FLAG_CAPITAL` (AreaTable flags).
        const AREA_FLAG_CAPITAL: u32 = 0x100;
        // `AREATEAM_ALLY` / `AREATEAM_HORDE`.
        const AREATEAM_ALLY: u32 = 2;
        const AREATEAM_HORDE: u32 = 4;
        let Some(zone) = self.stores.areas.entry(zone_id).copied() else {
            return;
        };
        let Some(entry) = self.players.get_mut(&guid) else {
            return;
        };
        let player = &mut entry.player;
        let capital = zone.flags & AREA_FLAG_CAPITAL != 0;
        let pvp_enforced = match zone.team {
            AREATEAM_ALLY => player.team != Team::Alliance && (self.config.pvp_realm || capital),
            AREATEAM_HORDE => player.team != Team::Horde && (self.config.pvp_realm || capital),
            0 => self.config.pvp_realm,
            _ => false,
        };
        let now_ms = u64::from(self.now_ms);
        if capital && !pvp_enforced {
            player.set_rest_type(RestType::InCity, 0, now_ms);
        } else if player.rest_type != RestType::InTavern && player.rest_type != RestType::No {
            player.set_rest_type(RestType::No, 0, now_ms);
        } else if player.rest_type == RestType::No {
            // `HasFlag(RESTING) && restType != IN_TAVERN`
            // clears a load-restored resting flag whose rest
            // type never engaged (e.g. saved resting
            // outdoors).
            let resting = player
                .unit
                .world
                .object
                .values()
                .get_u32(mangos_protocol::update_field_table::offsets::PLAYER_FLAGS)
                & 0x20
                != 0;
            if resting {
                player.set_rest_type(RestType::No, 0, now_ms);
            }
        }
    }

    /// `UpdateWeathers`: regenerated zones
    /// broadcast to their players; a changed zone with no
    /// remaining players drops its weather object.
    fn update_weather(&mut self, diff_ms: u32) {
        if !self.config.activate_weather || self.zone_weather.is_empty() {
            return;
        }
        let zones: Vec<u32> = self.zone_weather.keys().copied().collect();
        for zone_id in zones {
            let packet = {
                let Some(weather) = self.zone_weather.get_mut(&zone_id) else {
                    continue;
                };
                if weather.update(diff_ms, self.now_unix, &mut self.rng) {
                    Some(weather.packet())
                } else {
                    None
                }
            };
            let Some(packet) = packet else {
                continue;
            };
            let recipients: Vec<ObjectGuid> = self
                .players
                .iter()
                .filter(|(_, entry)| entry.zone_id == zone_id)
                .map(|(guid, _)| *guid)
                .collect();
            if recipients.is_empty() {
                self.zone_weather.remove(&zone_id);
                continue;
            }
            for recipient in recipients {
                self.events.push(MapEvent::Packet {
                    to: recipient,
                    packet: packet.clone(),
                });
            }
        }
    }

    /// Cell ids in the activation square around a position
    /// (the cell-area computation): corner pairs from
    /// `(x-r, y-r)` to `(x+r, y+r)`, clamped to the
    /// 1024-cell axis.
    #[allow(clippy::unused_self)] // grid constants move here with grid state
    fn cell_area(&self, position: Position, radius: f32) -> Vec<u32> {
        let norm = |v: u32| v.min(1023);
        let (x0, y0) = compute_cell_pair(position.x - radius, position.y - radius);
        let (x1, y1) = compute_cell_pair(position.x + radius, position.y + radius);
        let (x0, x1) = (norm(x0.min(x1)), norm(x0.max(x1)));
        let (y0, y1) = (norm(y0.min(y1)), norm(y0.max(y1)));
        let mut out = Vec::with_capacity(((x1 - x0 + 1) * (y1 - y0 + 1)) as usize);
        for cy in y0..=y1 {
            for cx in x0..=x1 {
                out.push(cy * 1024 + cx);
            }
        }
        out
    }

    /// Instantiates DB spawns for newly entered cells
    /// (`EnsureGridLoaded` data half). Elevator transports
    /// were registered separately by the spawn loader and
    /// are created on first activation too (the current scope keeps
    /// them static). Pooled/event spawns: the loader
    /// already withheld pooled GUIDs from the grid, so
    /// cells only contain directly-spawnable objects.
    fn activate_cells_around(
        &mut self,
        position: Position,
        respawns: &RespawnTimes,
    ) -> Vec<ObjectGuid> {
        let mut spawned = Vec::new();
        for cell in self.cell_area(position, self.config.grid_activation_distance) {
            if !self.spawn_cells_loaded.insert(cell) {
                continue;
            }
            let Some(guids) = self.stores.spawns.grid().cell(self.map_id, cell) else {
                continue;
            };
            let creature_guids: Vec<u32> = guids.creatures.iter().copied().collect();
            let go_guids: Vec<u32> = guids.gameobjects.iter().copied().collect();
            for guid_low in creature_guids {
                if let Some(guid) = self.spawn_creature(guid_low, respawns) {
                    spawned.push(guid);
                }
            }
            for guid_low in go_guids {
                if let Some(guid) = self.spawn_gameobject(guid_low, respawns) {
                    spawned.push(guid);
                }
            }
        }
        // Elevator transports for this map ride along on
        // first activation (they are not in spawn cells).
        let elevators: Vec<u32> = self.stores.spawns.elevator_transports(self.map_id).to_vec();
        for guid_low in elevators {
            if let Some(guid) = self.spawn_gameobject(guid_low, respawns) {
                spawned.push(guid);
            }
        }
        spawned
    }

    pub(crate) fn spawn_creature(
        &mut self,
        guid_low: u32,
        respawns: &RespawnTimes,
    ) -> Option<ObjectGuid> {
        let data = self.stores.spawns.creature(guid_low).cloned()?;
        // Game-event spawn gate.
        if !self.event_spawn_allowed(data.game_event) {
            return None;
        }
        let respawn_time = respawns
            .creature(
                self.respawn_instance_key(data.instanciated_continent_instance_id),
                guid_low,
            )
            .map_or(0, |e| e.respawn_time);
        let addon = self.stores.creature_addons.get(guid_low).cloned();
        let guid = self.materialize_creature(guid_low, &data, addon.as_ref(), respawn_time)?;
        // Spawn-time group creation (`Creature::AddToWorld`,
        // `Creature.cpp:220-228`): DB-spawned members attach to their
        // `creature_groups` rows. Temp summons skip this (synthetic
        // rows carry no group rows; scripted joins use
        // `join_creature_group` directly).
        self.attach_db_creature_group(guid, guid_low);
        // Respawn re-materialization drops any stale
        // corpse loot/tap for the guid (
        // `SetDeathState(JUST_ALIVED)` clears the tap;
        // the corpse object itself is replaced).
        self.clear_loot_for_creature(guid);
        // `game_event_creature_data` for the currently
        // active event (; LoadFromDB event
        // data application).
        if let Some(event_data) = self.active_creature_event_data(guid_low) {
            self.game_event_apply_creature_data(guid, &event_data);
        }
        Some(guid)
    }

    /// Materialize one creature from a spawn row (DB
    /// spawn or a synthetic temp-summon row) and add it
    /// to the world. Returns its guid.
    pub(crate) fn materialize_creature(
        &mut self,
        guid_low: u32,
        data: &mangos_world_data::spawns::CreatureSpawn,
        addon: Option<&mangos_world_data::spawn_support::CreatureDataAddon>,
        respawn_time: u64,
    ) -> Option<ObjectGuid> {
        // ObjectGuid needs the chosen entry; spawn_from_db
        // picks it — compute the key after spawn from the
        // creature's own guid.
        let stores = &self.stores;
        let resolver = DisplayResolver {
            scale_for_display: &|id| stores.scale_for_display(id),
            model_for_display: &|id| stores.model_for_display(id),
        };
        let rates = self.config.creature_rates;
        let now_unix = self.now_unix;
        let item_store = &self.stores.items;
        let items = |id: u32| {
            item_store.get(id).map(|p| VirtualItemPrototype {
                display_id: p.display_id,
                class: p.class,
                subclass: p.subclass,
                material: p.material,
                inventory_type: p.inventory_type,
                sheath: p.sheath,
            })
        };
        let result = Creature::spawn_from_db(
            guid_low,
            data,
            &stores.creature_templates,
            addon,
            &stores.equipment,
            &items,
            &stores.cls,
            &stores.display_addons,
            &resolver,
            &rates,
            respawn_time,
            now_unix,
            false,
            &mut self.rng,
        );
        // Failures are logged at the loader level in.
        let Ok(mut creature) = result else {
            return None;
        };
        creature.unit.world.object.set_is_new_object(true);
        creature.unit.world.object.add_to_world();
        if creature.respawn_row_expired {
            self.events.push(MapEvent::ClearCreatureRespawn {
                guid_low,
                instance_id: self.respawn_instance_key(data.instanciated_continent_instance_id),
            });
        }
        let guid = creature.unit.guid();
        // Re-materialization (respawn) replaces a corpse
        // that may sit in a different cell than the spawn
        // point: drop the stale cell entry first.
        if let Some(old) = self.creatures.get(&guid) {
            let old_cell = Self::cell_of(old.unit.world.position());
            if let Some(cell) = self.cells.get_mut(&old_cell) {
                cell.creatures.remove(&guid);
            }
        }
        let cell = Self::cell_of(creature.unit.world.position());
        self.cells.entry(cell).or_default().creatures.insert(guid);
        self.creatures.insert(guid, creature);
        // `Initialize` at AddToWorld: default
        // generator from the spawn's movement type.
        self.motion_initialize(guid);
        // Spawn/addon auras (`AddAura` in LoadCreatureAddon /
        // template auras), applied now that the spell store
        // exists (the current scope/6).
        let pending: Vec<u32> = self
            .creatures
            .get(&guid)
            .map(|c| c.pending_auras.clone())
            .unwrap_or_default();
        for spell_id in pending {
            self.apply_aura_by_id(guid, spell_id, guid);
        }
        // EventAI `JustRespawned` (the current scope).
        self.eventai_on_spawn(guid);
        // Instance-script `OnCreatureCreate` (the current scope).
        self.instance_on_creature_create(guid);
        // BG event registration (`OnObjectDBLoad`,
        //; no-op off BG maps).
        self.bg_on_creature_db_load(guid);
        Some(guid)
    }

    /// `SummonCreature` subset (the current scope):
    /// materialize a temporary creature from a
    /// synthetic spawn row and track its lifecycle.
    pub(crate) fn summon_creature(
        &mut self,
        entry: u32,
        position: Position,
        summoner: ObjectGuid,
        kind: u32,
        despawn_delay_ms: u32,
    ) -> Option<ObjectGuid> {
        self.stores.creature_templates.get(entry)?;
        self.summon_counter += 1;
        let guid_low = self.summon_counter;
        let mut creature_id = [0u32; mangos_world_data::spawns::MAX_CREATURE_IDS_PER_SPAWN];
        creature_id[0] = entry;
        let data = mangos_world_data::spawns::CreatureSpawn {
            creature_id,
            position: mangos_world_data::spawns::WorldLocation {
                // Map ids above u16 do not exist in 1.12 data.
                #[allow(clippy::cast_possible_truncation)]
                map_id: self.map_id as u16,
                x: position.x,
                y: position.y,
                z: position.z,
                o: position.o,
            },
            ..Default::default()
        };
        let guid = self.materialize_creature(guid_low, &data, None, 0)?;
        // `TemporarySummon`:
        // `AIM_Initialize` runs at summon, before `Add` and
        // therefore before any trigger/script glue (e.g. `BeginEvent`)
        // touches the summon's AI state.
        self.ensure_ai(guid);
        // `Add`<T>`: every added object
        // is immediately offered to nearby viewers
        // (`UpdateObjectVisibility`, `:499`). A materialize alone is
        // NOT client-visible (the Rust grid only re-evaluates on
        // scans), so the per-viewer fan-out is mandatory — same as
        // `set_visibility`. Hidden summons stay hidden: the gate
        // lives inside `update_visibility_of`.
        let viewers: Vec<ObjectGuid> = self.players.keys().copied().collect();
        for viewer in viewers {
            let mut data = UpdateData::new();
            let mut effects = BuildEffects::default();
            self.update_visibility_of(viewer, guid, &mut data, &mut effects);
            self.send_update_data(viewer, &mut data);
        }
        let despawn_at_ms = match kind {
            // Timed types count from summoning.
            1 | 2 | 3 | 9 | 10 | 11 if despawn_delay_ms > 0 => {
                Some(u64::from(self.now_ms) + u64::from(despawn_delay_ms))
            }
            _ => None,
        };
        self.summons.insert(
            guid,
            SummonState {
                summoner,
                kind,
                despawn_at_ms,
                despawn_delay_ms,
            },
        );
        if summoner.is_creature() {
            self.eventai_process_type(
                summoner,
                mangos_scripts_engine::event_type::SUMMONED_UNIT,
                Some(guid),
            );

            self.creature_script_just_summoned(summoner, guid);
        }
        if summoner.is_game_object() {
            self.go_ai_just_summoned(guid);
        }
        Some(guid)
    }

    /// Temp-summon timers (`Update`
    /// subset).
    pub(crate) fn update_summons(&mut self) {
        if self.summons.is_empty() {
            return;
        }
        let now = u64::from(self.now_ms);
        let mut expired: Vec<(ObjectGuid, u32)> = Vec::new();
        for (guid, state) in &self.summons {
            let Some(at) = state.despawn_at_ms else {
                continue;
            };
            if at > now {
                continue;
            }
            // Out-of-combat timed types wait for combat
            // to end (checked every tick).
            if matches!(state.kind, 1..=4) && self.ai_in_combat(*guid) {
                continue;
            }
            expired.push((*guid, state.kind));
        }
        for (guid, kind) in expired {
            if kind == 11 {
                // TIMED_DEATH_AND_DEAD_DESPAWN: dies now.
                if self.unit_is_alive(guid) {
                    self.kill_unit(guid, None);
                }
            } else {
                self.despawn_creature_now(guid, u32::MAX);
            }
        }
    }

    pub(crate) fn spawn_gameobject(
        &mut self,
        guid_low: u32,
        respawns: &RespawnTimes,
    ) -> Option<ObjectGuid> {
        let data = self.stores.spawns.gameobject(guid_low).cloned()?;
        // Game-event spawn gate.
        if !self.event_spawn_allowed(data.game_event) {
            return None;
        }
        let respawn_time = respawns
            .gameobject(
                self.respawn_instance_key(data.instanciated_continent_instance_id),
                guid_low,
            )
            .map_or(0, |e| e.respawn_time);
        let now_unix = self.now_unix;
        let force_active = self.config.force_active_objects;
        let Ok(mut go) = GameObject::spawn_from_db(
            guid_low,
            &data,
            &self.stores.gameobject_templates,
            respawn_time,
            now_unix,
            false,
            force_active,
            &mut self.rng,
        ) else {
            return None;
        };
        go.world.object.set_is_new_object(true);
        go.world.object.add_to_world();
        if go.respawn_row_expired {
            self.events.push(MapEvent::ClearGameObjectRespawn {
                guid_low,
                instance_id: self.respawn_instance_key(data.instanciated_continent_instance_id),
            });
        }
        let guid = go.world.object.object_guid();
        if self.gameobjects.contains_key(&guid) {
            return None;
        }
        let cell = Self::cell_of(go.world.position());
        self.cells.entry(cell).or_default().gameobjects.insert(guid);
        self.gameobjects.insert(guid, go);
        // Dynamic collision filing (`AddToWorld` →
        // `InsertGameObjectModel`).
        self.insert_dynamic_go_for(guid);
        self.instance_on_object_create(guid);
        self.go_ai_create(guid);
        // BG event registration (`OnObjectDBLoad`).
        self.bg_on_gameobject_db_load(guid);
        Some(guid)
    }

    /// Serialized `UpdateData` -> packet events for one
    /// viewer (`SendObjectUpdates` tail: build + compress +
    /// send, normally via the Broadcaster; the current scope builds
    /// per viewer directly).
    pub(crate) fn send_update_data(&mut self, to: ObjectGuid, data: &mut UpdateData) {
        if !data.has_data() {
            return;
        }
        // has_transport: transports exist on the map; the
        // byte only tells the client to expect transport
        // movement blocks. the current scope spawns no moving
        // transports, so false matches output until a
        // transport block is written.
        for packet in data.build_packets(false, self.config.compression) {
            self.events.push(MapEvent::Packet { to, packet });
        }
    }

    /// `ObjectView` for a unit (player or creature arm).
    /// The active spline rides along when the unit is
    /// server-moving (`SPLINE_ENABLED` in the info); the
    /// block builder checks the flag itself.
    fn unit_view(
        info: MovementInfo,
        position: Position,
        speeds: [f32; 6],
        is_creature: bool,
        spline: Option<&mangos_movement::MoveSpline>,
    ) -> ObjectView<'_> {
        ObjectView {
            movement: MovementSection::Living {
                info,
                position,
                speeds,
                is_creature,
                spline,
            },
            rewrites: mangos_entities::update::RewriteInputs::default(),
            melee_victim: None,
            transport_path_progress: None,
            is_transport: false,
        }
    }

    /// Viewer context for `viewer_guid` looking at
    /// `target`: the `GetUpdateFieldFlagsForTarget`
    /// grants plus `CanSeeHealthOf`
    ///.
    /// Owner/charmer resolve from the unit's
    /// SUMMONEDBY/CHARMEDBY fields, the same stored
    /// state the reads through `GetOwnerGuid` /
    /// `GetCharmerGuid`.
    fn viewer_for(&self, viewer_guid: ObjectGuid, target: ObjectGuid) -> Viewer {
        let is_self = viewer_guid == target;
        let (owner_guid, charmer_guid) =
            self.unit_base(target)
                .map_or((ObjectGuid::EMPTY, ObjectGuid::EMPTY), |unit| {
                    let values = unit.world.object.values();
                    (
                        values.get_guid(
                            mangos_protocol::update_field_table::offsets::UNIT_FIELD_SUMMONEDBY,
                        ),
                        values.get_guid(
                            mangos_protocol::update_field_table::offsets::UNIT_FIELD_CHARMEDBY,
                        ),
                    )
                });
        // `GetCharmerOrOwnerPlayerOrPlayerItself`.
        let charmer_or_owner = if charmer_guid.is_empty() {
            owner_guid
        } else {
            charmer_guid
        };
        let owner_player = if charmer_or_owner.is_player() {
            Some(charmer_or_owner)
        } else if target.is_player() {
            Some(target)
        } else {
            None
        };
        // `IsInSameRaidWith`: self, or one shared group.
        let same_raid = owner_player.is_some_and(|owner| {
            owner == viewer_guid
                || (self
                    .players
                    .get(&viewer_guid)
                    .and_then(|e| e.player.group_id)
                    .is_some()
                    && self
                        .players
                        .get(&viewer_guid)
                        .and_then(|e| e.player.group_id)
                        == self.players.get(&owner).and_then(|e| e.player.group_id))
        });
        // Beast Lore: empathy aura on the target cast
        // by the viewer (`CanSeeSpecialInfoOf` minus the
        // unmodeled debug-target cheat).
        let empathy = self.unit_base(target).is_some_and(|unit| {
            unit.auras.iter().any(|holder| {
                holder.caster == viewer_guid
                    && holder
                        .effects
                        .iter()
                        .flatten()
                        .any(|eff| eff.aura_type == 121)
            })
        });
        Viewer {
            is_self,
            owner_or_charmer_is_target: (!owner_guid.is_empty() && owner_guid == viewer_guid)
                || (!charmer_guid.is_empty() && charmer_guid == viewer_guid),
            can_see_special_info: empathy,
            group_only_granted: same_raid,
            can_see_health: same_raid || empathy,
            show_health_values: self.config.show_health_values,
            strip_ffa_pvp: owner_player.is_some_and(|owner| owner != viewer_guid) && same_raid,
            ..Viewer::default()
        }
    }

    /// `SetVisibility`:
    /// writes the flag, then fans out to every player
    /// viewer when the unit is in the world
    /// (`UpdateVisibilityAndView` minus the unmodeled
    /// BindSight/FarSight purge, owner-camera call, AI
    /// notify and viewpoint-changed arms — no Rust
    /// equivalents exist, recorded).
    /// The legacy `hidden_objects` binary switch stays
    /// in sync so pre-migration script sites keep
    /// agreeing with the flag (single observable
    /// state). A field write alone is NOT client-visible
    /// (the Rust grid only re-evaluates on scans), so
    /// the immediate per-viewer fan-out is mandatory.
    pub(crate) fn set_visibility(&mut self, guid: ObjectGuid, visibility: UnitVisibility) {
        let Some(unit) = self.unit_base_mut(guid) else {
            return;
        };
        unit.visibility = visibility;
        if visibility == UnitVisibility::Off {
            self.hidden_objects.insert(guid);
        } else {
            self.hidden_objects.remove(&guid);
        }
        if !self.players.contains_key(&guid) && !self.creatures.contains_key(&guid) {
            return;
        }
        let viewers: Vec<ObjectGuid> = self
            .players
            .keys()
            .copied()
            .filter(|viewer| *viewer != guid)
            .collect();
        for viewer in viewers {
            let mut data = UpdateData::new();
            let mut effects = BuildEffects::default();
            self.update_visibility_of(viewer, guid, &mut data, &mut effects);
            self.send_update_data(viewer, &mut data);
        }
    }

    /// `GetVisibility` with the
    /// legacy alias folded in: a pre-migration
    /// `hidden_objects` entry still reads back as `Off`.
    pub(crate) fn get_visibility(&self, guid: ObjectGuid) -> UnitVisibility {
        if self.hidden_objects.contains(&guid) {
            return UnitVisibility::Off;
        }
        self.unit_base(guid).map_or(
            UnitVisibility::On,
            mangos_entities::unit::UnitBase::get_visibility,
        )
    }

    /// Camera-side visibility recomputation
    /// (`UpdateObjectVisibility`): collects the
    /// full visible candidate set around the view point,
    /// then applies creates/destroys.
    fn scan_player_visibility(&mut self, viewer_guid: ObjectGuid) {
        let (view_point, search_radius) = {
            let Some(entry) = self.players.get(&viewer_guid) else {
                return;
            };
            let pos = entry.player.unit.world.position();
            // Grey distances extend the outgoing edge; the
            // search must cover the larger of the two.
            let r = self.config.visibility_distance
                + self.config.grey_unit.max(self.config.grey_object);
            (pos, r)
        };
        let mut candidates: Vec<ObjectGuid> = Vec::new();
        for cell in self.cell_area(view_point, search_radius) {
            let Some(objects) = self.cells.get(&cell) else {
                continue;
            };
            candidates.extend(objects.players.iter().copied());
            candidates.extend(objects.creatures.iter().copied());
            candidates.extend(objects.gameobjects.iter().copied());
            candidates.extend(objects.dynobjects.iter().copied());
            candidates.extend(objects.corpses.iter().copied());
        }
        // Objects already visible but outside the cell
        // search (they moved, or the viewer teleported) must
        // still be visited to fall out.
        if let Some(entry) = self.players.get(&viewer_guid) {
            for guid in &entry.visible {
                if !candidates.contains(guid) {
                    candidates.push(*guid);
                }
            }
        }
        let mut data = UpdateData::new();
        let mut effects = BuildEffects::default();
        for target in candidates {
            if target == viewer_guid {
                continue;
            }
            self.update_visibility_of(viewer_guid, target, &mut data, &mut effects);
        }
        self.send_update_data(viewer_guid, &mut data);
        if let Some(entry) = self.players.get_mut(&viewer_guid) {
            entry.last_notified = view_point;
            entry.scan_due = false;
        }
        // Objects that produced their first create are no
        // longer new (clears in SendObjectUpdates/AOI
        // after CreateObject2).
    }

    /// `UpdateVisibilityOf<T>` for one target.
    fn update_visibility_of(
        &mut self,
        viewer_guid: ObjectGuid,
        target: ObjectGuid,
        data: &mut UpdateData,
        effects: &mut BuildEffects,
    ) {
        let in_visible_list = self
            .players
            .get(&viewer_guid)
            .is_some_and(|e| e.visible.contains(&target));
        // `get_visibility` already folds the legacy
        // `hidden_objects` alias in, so both pre- and
        // post-migration sites gate here identically.
        let visible_now = visibility::unit_visibility_allows(self.get_visibility(target))
            && self.is_visible(viewer_guid, target, in_visible_list);
        match (in_visible_list, visible_now) {
            (false, true) => {
                self.build_create_for(viewer_guid, target, data, effects);
                if let Some(e) = self.players.get_mut(&viewer_guid) {
                    e.visible.insert(target);
                }
            }
            (true, false) => {
                data.add_out_of_range_guid(target);
                if let Some(e) = self.players.get_mut(&viewer_guid) {
                    e.visible.remove(&target);
                }
            }
            _ => {}
        }
    }

    /// `IsInvisibleForAlive` for a player:
    /// ghost aura 9036 (players are never spirit
    /// services).
    fn player_invisible_for_alive(&self, guid: ObjectGuid) -> bool {
        self.aura_holders(guid).iter().any(|h| h.spell_id == 9036)
    }

    /// Distance + state visibility for one pair.
    fn is_visible(
        &self,
        viewer_guid: ObjectGuid,
        target: ObjectGuid,
        in_visible_list: bool,
    ) -> bool {
        let Some(viewer) = self.players.get(&viewer_guid).map(|e| &e.player) else {
            return false;
        };
        let view_point = viewer.unit.world.position();
        if let Some(target_player) = self.players.get(&target).map(|e| &e.player) {
            let dist = visibility::dist2d(view_point, target_player.unit.world.position());
            if !visibility::within_unit_visibility(
                dist,
                self.config.visibility_distance,
                self.config.grey_unit,
                in_visible_list,
                0.0,
            ) {
                return false;
            }
            // `IsVisibleForOrDetect` invisible-for-alive
            // symmetry (, GM bypass
            // unmodeled): an alive unit only sees an
            // alive target when both share the ghost
            // (9036) state.
            if viewer.unit.is_alive()
                && target_player.unit.is_alive()
                && self.player_invisible_for_alive(target)
                    != self.player_invisible_for_alive(viewer_guid)
            {
                return false;
            }
            return visibility::unit_visible_for_player(
                viewer,
                None,
                Some(target_player),
                None,
                self.config.aggro_rate,
            );
        }
        if let Some(target_creature) = self.creatures.get(&target) {
            let dist = visibility::dist2d(view_point, target_creature.unit.world.position());
            if !visibility::within_unit_visibility(
                dist,
                self.config.visibility_distance,
                self.config.grey_unit,
                in_visible_list,
                target_creature.visibility_modifier,
            ) {
                return false;
            }
            // Invisible-for-alive symmetry (spirit
            // healers/guides and ghost aura 9036).
            if viewer.unit.is_alive()
                && target_creature.unit.is_alive()
                && self.creature_invisible_for_alive(target)
                    != self.player_invisible_for_alive(viewer_guid)
            {
                return false;
            }
            return target_creature.respawn_time <= self.now_unix
                && visibility::unit_visible_for_player(
                    viewer,
                    None,
                    None,
                    Some(target_creature),
                    self.config.aggro_rate,
                );
        }
        if let Some(target_go) = self.gameobjects.get(&target) {
            let dist = visibility::dist2d(view_point, target_go.world.position());
            return visibility::gameobject_visible(
                target_go,
                dist,
                self.config.visibility_distance,
                self.config.grey_object,
                in_visible_list,
                self.now_unix,
            );
        }
        if let Some(target_obj) = self.dynobjects.get(&target) {
            let dist = visibility::dist2d(view_point, target_obj.world.position());
            // dynobjects use the object visibility
            // band (grey object distance).
            let edge = self.config.visibility_distance
                + if in_visible_list {
                    self.config.grey_object
                } else {
                    0.0
                };
            return dist <= edge;
        }
        if let Some(target_corpse) = self.corpses.get(&target) {
            // `IsVisibleFor` world-object band:
            // same object distance rule as dynobjects.
            let dist = visibility::dist2d(view_point, target_corpse.world.position());
            let edge = self.config.visibility_distance
                + if in_visible_list {
                    self.config.grey_object
                } else {
                    0.0
                };
            return dist <= edge;
        }
        false
    }

    fn build_create_for(
        &mut self,
        viewer_guid: ObjectGuid,
        target: ObjectGuid,
        data: &mut UpdateData,
        effects: &mut BuildEffects,
    ) {
        let viewer = self.viewer_for(viewer_guid, target);
        let now_ms = self.now_ms;
        if let Some(p) = self.players.get(&target).map(|e| &e.player) {
            let view = Self::unit_view(
                p.unit.world.movement_info,
                p.unit.world.position(),
                p.unit.speeds(),
                false,
                Some(&p.unit.spline),
            );
            build_create_block(&p.unit.world.object, &view, &viewer, data, now_ms, effects);
            return;
        }
        if let Some(c) = self.creatures.get(&target) {
            let mut view = Self::unit_view(
                c.unit.world.movement_info,
                c.unit.world.position(),
                c.unit.speeds(),
                true,
                Some(&c.unit.spline),
            );
            let stored = c
                .unit
                .world
                .object
                .values()
                .get_u32(mangos_protocol::update_field_table::offsets::UNIT_DYNAMIC_FLAGS);
            view.rewrites.dynamic_flags =
                Some(self.creature_dynamic_flags(viewer_guid, target, stored));
            build_create_block(&c.unit.world.object, &view, &viewer, data, now_ms, effects);
            return;
        }
        if let Some(obj) = self.dynobjects.get(&target) {
            let view = ObjectView {
                movement: MovementSection::HasPosition(obj.world.position()),
                rewrites: mangos_entities::update::RewriteInputs::default(),
                melee_victim: None,
                transport_path_progress: None,
                is_transport: false,
            };
            build_create_block(&obj.world.object, &view, &viewer, data, now_ms, effects);
            return;
        }
        if let Some(go) = self.gameobjects.get(&target) {
            let _ = viewer_guid;
            let view = ObjectView {
                movement: MovementSection::HasPosition(go.stationary_position),
                rewrites: mangos_entities::update::RewriteInputs::default(),
                melee_victim: None,
                transport_path_progress: None,
                is_transport: go.world.object.update_flag().0
                    & mangos_protocol::update_data::ObjectUpdateFlags::TRANSPORT
                    != 0,
            };
            build_create_block(&go.world.object, &view, &viewer, data, now_ms, effects);
            return;
        }
        if let Some(corpse) = self.corpses.get(&target) {
            let view = ObjectView {
                movement: MovementSection::HasPosition(corpse.world.position()),
                rewrites: mangos_entities::update::RewriteInputs::default(),
                melee_victim: None,
                transport_path_progress: None,
                is_transport: false,
            };
            build_create_block(&corpse.world.object, &view, &viewer, data, now_ms, effects);
        }
    }

    /// `SendInitSelf` create (own object to own
    /// session). The login flow sends this before the
    /// first tick; transports/owned summons join later.
    pub fn build_init_self(&mut self, guid: ObjectGuid) {
        let Some(entry) = self.players.get(&guid) else {
            return;
        };
        let player = &entry.player;
        let view = Self::unit_view(
            player.unit.world.movement_info,
            player.unit.world.position(),
            player.unit.speeds(),
            false,
            Some(&player.unit.spline),
        );
        let viewer = self.viewer_for(guid, guid);
        let mut data = UpdateData::new();
        let mut effects = BuildEffects::default();
        build_create_block(
            &player.unit.world.object,
            &view,
            &viewer,
            &mut data,
            self.now_ms,
            &mut effects,
        );
        self.send_update_data(guid, &mut data);
    }

    /// Item creates for the owner at `AddToMap`
    /// ( sends them through visibility; items
    /// have no world position, so one owner batch
    /// right after init-self is the equivalent).
    pub fn build_init_items(&mut self, guid: ObjectGuid) {
        let Some(entry) = self.players.get(&guid) else {
            return;
        };
        let rows = &entry.player.deferred.inventory;
        if rows.is_empty() {
            return;
        }
        // Loaded instances raise the split-clone GUID
        // counter past every persisted low GUID (the
        // boot seed covers the DB max; this keeps the
        // invariant if a row was inserted out-of-band).
        for row in rows {
            self.stores.observe_item_guid(row.item.item_guid);
        }
        let viewer = Viewer {
            is_self: false,
            is_game_master: false,
            has_debug_target_cheat: false,
            item_owner_is_target: true,
            owner_or_charmer_is_target: false,
            can_see_special_info: false,
            group_only_granted: false,
            can_see_health: false,
            show_health_values: false,
            strip_ffa_pvp: false,
        };
        let view = ObjectView::default();
        let mut data = UpdateData::new();
        let mut effects = BuildEffects::default();
        let now_ms = self.now_ms;
        let prototypes = &self.stores.item_prototypes;
        // Contents per bag item guid, for container
        // slot fields.
        let mut contents: HashMap<u32, Vec<(u8, ObjectGuid)>> = HashMap::new();
        for row in rows.iter().filter(|r| r.bag != 0) {
            contents.entry(row.bag).or_default().push((
                row.slot,
                mangos_entities::item::item_guid(row.item.item_guid),
            ));
        }
        for row in rows {
            let facts = prototypes.get(row.item.item_id).map_or_else(
                mangos_entities::item::ItemProtoFacts::default,
                |proto| mangos_entities::item::ItemProtoFacts {
                    max_durability: proto.max_durability,
                    container_slots: proto.container_slots,
                },
            );
            let bag_contents = contents
                .get(&row.item.item_guid)
                .map_or(&[][..], Vec::as_slice);
            let base = mangos_entities::item::item_object(row, guid, facts, bag_contents);
            build_create_block(&base, &view, &viewer, &mut data, now_ms, &mut effects);
        }
        self.send_update_data(guid, &mut data);
    }

    /// Applies a client movement packet (`packet handlers`
    /// relay half): verify, relocate, broadcast to viewers
    /// of the mover, schedule visibility/activation.
    /// Returns false when the mover is unknown or the info
    /// is rejected (anticheat is a later anticheat stage; position
    /// validity is the only gate here).
    pub fn apply_movement(
        &mut self,
        guid: ObjectGuid,
        opcode: u16,
        info: MovementInfo,
        respawns: &RespawnTimes,
    ) -> bool {
        self.apply_movement_impl(guid, Some(opcode), info, respawns)
    }

    /// `HandleMoverRelocation` as used by the ACK
    /// handlers: relocate + visibility, no packet relay
    /// (observers get the change packet instead).
    pub fn relocate_from_client(
        &mut self,
        guid: ObjectGuid,
        info: MovementInfo,
        respawns: &RespawnTimes,
    ) -> bool {
        self.apply_movement_impl(guid, None, info, respawns)
    }

    fn apply_movement_impl(
        &mut self,
        guid: ObjectGuid,
        relay_opcode: Option<u16>,
        info: MovementInfo,
        respawns: &RespawnTimes,
    ) -> bool {
        if !mangos_movement::movement_info::is_valid_map_coord(
            info.pos.x, info.pos.y, info.pos.z, info.pos.o,
        ) {
            return false;
        }
        let (old_cell, old_position, new_position) = {
            let Some(entry) = self.players.get(&guid) else {
                return false;
            };
            let position = entry.player.unit.world.position();
            (Self::cell_of(position), position, info.pos)
        };
        // `positionChanged`: exact float compares.
        #[allow(clippy::float_cmp)]
        let position_changed = old_position.x != new_position.x
            || old_position.y != new_position.y
            || old_position.z != new_position.z;
        let new_cell = Self::cell_of(new_position);
        // Moving interrupts a timed cast
        // (`CheckAllowedToMove` subset — no
        // cast-while-moving attributes in the slice).
        // Triggered casts are exempt (oracle
        // `Spell.cpp:4152` `!m_IsTriggeredSpell`).
        if self.casts.get(&guid).is_some_and(|cast| !cast.triggered)
            && info
                .flags
                .has(mangos_movement::movement_info::MovementFlags::MASK_MOVING)
        {
            self.cancel_cast(guid, true);
        }
        // Grid transition loads new spawn cells.
        self.activate_cells_around(new_position, respawns);
        let relocation_due = {
            let Some(entry) = self.players.get_mut(&guid) else {
                return false;
            };
            entry.player.unit.world.movement_info = info;
            entry.player.unit.world.relocate(new_position);
            visibility::dist_sq(entry.last_notified, new_position)
                >= self.config.relocation_lower_limit_sq
        };
        if old_cell != new_cell {
            if let Some(c) = self.cells.get_mut(&old_cell) {
                c.players.remove(&guid);
            }
            self.cells.entry(new_cell).or_default().players.insert(guid);
        }
        if position_changed {
            // `CheckAreaExploreAndOutdoor` on relocation
            // (discovery arm; delays only under a
            // nonzero `Movement.RelocationVmapsCheckDelay`).
            self.check_area_explore(guid);
            // Tavern rest exit box (`CheckAreaExploreAndOutdoor`
            // outdoor arm).
            self.check_tavern_exit(guid);
        }
        if relocation_due {
            if let Some(entry) = self.players.get_mut(&guid) {
                entry.scan_due = true;
            }
            // Object-centric pass (`OnRelocated` ->
            // watchers' `UpdateVisibilityOf`): players who
            // see the mover re-evaluate it immediately.
            let watchers: Vec<ObjectGuid> = self
                .players
                .iter()
                .filter(|(g, e)| **g != guid && e.visible.contains(&guid))
                .map(|(g, _)| *g)
                .collect();
            for watcher in watchers {
                let mut data = UpdateData::new();
                let mut effects = BuildEffects::default();
                self.update_visibility_of(watcher, guid, &mut data, &mut effects);
                self.send_update_data(watcher, &mut data);
            }
        }
        // Relay: packed mover GUID + MovementInfo under the
        // original opcode, to every player who sees the
        // mover (PlayerBroadcaster listener set). Skipped
        // for ACK relocations.
        let Some(opcode) = relay_opcode else {
            return true;
        };
        let mut guid_bytes = Vec::new();
        guid.write_packed(&mut guid_bytes);
        let mut payload = PacketWriter::new();
        payload.write_bytes(&guid_bytes);
        info.write(&mut payload);
        let packet = WorldPacket::with_body(opcode, payload.into_vec());
        let viewers: Vec<ObjectGuid> = self
            .players
            .iter()
            .filter(|(g, e)| **g != guid && e.visible.contains(&guid))
            .map(|(g, _)| *g)
            .collect();
        for viewer in viewers {
            self.events.push(MapEvent::Packet {
                to: viewer,
                packet: packet.clone(),
            });
        }
        true
    }

    /// Forced heartbeat after an anticheat reject
    /// (`SendHeartBeat(true)` + the flag-test
    /// `RemoveUnitMovementFlag`): strip `remove_flags`
    /// from the stored info, restamp, and send
    /// `MSG_MOVE_HEARTBEAT` to the mover and watchers.
    pub fn send_forced_heartbeat(&mut self, guid: ObjectGuid, remove_flags: u32) {
        let Some(entry) = self.players.get_mut(&guid) else {
            return;
        };
        let info = &mut entry.player.unit.world.movement_info;
        info.flags.remove(remove_flags);
        info.update_time(self.now_ms);
        let info = *info;
        let mut guid_bytes = Vec::new();
        guid.write_packed(&mut guid_bytes);
        let mut payload = PacketWriter::new();
        payload.write_bytes(&guid_bytes);
        info.write(&mut payload);
        let packet = WorldPacket::with_body(
            mangos_protocol::opcode_table::opcode_id::MSG_MOVE_HEARTBEAT,
            payload.into_vec(),
        );
        self.events.push(MapEvent::Packet {
            to: guid,
            packet: packet.clone(),
        });
        let viewers: Vec<ObjectGuid> = self
            .players
            .iter()
            .filter(|(g, e)| **g != guid && e.visible.contains(&guid))
            .map(|(g, _)| *g)
            .collect();
        for viewer in viewers {
            self.events.push(MapEvent::Packet {
                to: viewer,
                packet: packet.clone(),
            });
        }
    }

    /// Zone + area ids at a position (anticheat
    /// transport-area test; explore resolution path).
    pub fn zone_area_at(&mut self, position: Position) -> (u32, u32) {
        let flag = self.area_flag_at(position);
        if flag == 0xffff {
            return (0, 0);
        }
        self.stores.areas.zone_and_area_by_flag(flag, self.map_id)
    }

    /// Claimed transport exists, is a transport, and
    /// is within 70 yd (fake-transport check).
    #[must_use]
    pub fn claimed_transport_ok(&self, t_guid: ObjectGuid, pos: Position) -> bool {
        let Some(go) = self.gameobject(t_guid) else {
            return false;
        };
        if go.info.go_type != 11 {
            return false;
        }
        let gp = go.world.position();
        let d2 = (gp.x - pos.x).powi(2) + (gp.y - pos.y).powi(2) + (gp.z - pos.z).powi(2);
        d2 < 70.0 * 70.0
    }

    /// One map tick (`Update` subset). `diff_ms` is
    /// real elapsed milliseconds.
    pub fn tick(&mut self, diff_ms: u32, now_ms: u32, now_unix: u64) {
        self.now_ms = now_ms;
        self.now_unix = now_unix;
        self.players_timer.update(diff_ms);
        if self.players_timer.passed() {
            let player_guids: Vec<ObjectGuid> = self.players.keys().copied().collect();
            for guid in player_guids {
                self.update_player_zone(guid, false);
            }
            let accumulated = self.players_timer.current();
            debug_assert!(accumulated >= diff_ms);
            // `UpdatePlayers` -> `Update` with
            // the accumulated gate diff (regen arm).
            self.update_players(accumulated);
            self.players_timer.reset();
            let due: Vec<ObjectGuid> = self
                .players
                .iter()
                .filter(|(_, e)| e.scan_due)
                .map(|(g, _)| *g)
                .collect();
            for guid in due {
                self.scan_player_visibility(guid);
            }
        }
        // the current scope: spline integration then creature
        // movement generators (runs both inside
        // `Update` during the grid pass, before
        // `SendObjectUpdates`; the relative order vs the
        // values pass only matters for same-tick creates,
        // which read post-move positions either way here).
        self.update_spline_movement(diff_ms);
        self.update_creature_motion(diff_ms);
        // the current scope: creature AI (aggro/threat/chase/spell
        // lists) + melee swings.
        self.update_ai(diff_ms);
        // the current scope: casts finish, auras tick/expire, dead
        // creatures respawn.
        self.update_casts(diff_ms);
        self.process_pending_procs();
        // the current scope: due generic script steps
        // (`ScriptsProcess` inside `Update`).
        self.scripts_process();
        // Scripted map-event expiry/condition checks
        // (`UpdateScriptedEvents` inside `Update`).
        self.update_scripted_events();
        self.process_despawns_due();
        self.process_pet_unsummons_due();
        self.update_summons();
        self.update_totems(diff_ms);
        self.instance_update(diff_ms);
        // battleground match update.
        self.bg_update(diff_ms);
        // Eastern Plaguelands towers (`Update`).
        self.ep_update(diff_ms);
        self.go_ai_update(diff_ms);
        self.update_dynobjects(diff_ms);
        // dynamic GO lifetime + trap
        // triggers (`Update`).
        self.update_gameobjects();
        // Dynamic-tree enable refresh + orphan reconcile
        // (`m_dynamicTree.update`).
        self.reconcile_dynamic_tree();
        // escort/follower AI
        // (`npc_escortAI`/`UpdateAI`).
        self.update_escorts(diff_ms);
        self.update_auras(diff_ms);
        // Reactive expiry (`Unit::UpdateReactives`):
        // lapsed overpower windows clear the warrior
        // mark (timer + target + combo).
        self.update_reactives();
        // group loot roll timeouts.
        self.update_loot_rolls();
        self.update_corpse_decay(diff_ms);
        self.update_respawns();
        self.update_weather(diff_ms);
        self.send_object_updates();
        // The second players gate runs the same scan for
        // late relocations.
        let due: Vec<ObjectGuid> = self
            .players
            .iter()
            .filter(|(_, e)| e.scan_due)
            .map(|(g, _)| *g)
            .collect();
        for guid in due {
            self.scan_player_visibility(guid);
        }
    }

    /// `SendObjectUpdates`: values blocks for updated
    /// objects to every viewer that sees them; masks clear
    /// afterwards (`clear_update_mask(false)`). The
    /// queues objects through `MarkForClientUpdate`'s
    /// delayed mark; here writers mostly write the raw
    /// `Values` store, so a non-empty match diff also
    /// queues the object (same outbound set either way).
    fn send_object_updates(&mut self) {
        fn queued(object: &mangos_entities::object::ObjectBase) -> bool {
            object.is_object_updated() || object.values().has_changes()
        }
        let mut updated: Vec<ObjectGuid> = Vec::new();
        for (guid, entry) in &self.players {
            if queued(&entry.player.unit.world.object) {
                updated.push(*guid);
            }
        }
        for (guid, creature) in &self.creatures {
            if queued(&creature.unit.world.object) {
                updated.push(*guid);
            }
        }
        for (guid, go) in &self.gameobjects {
            if queued(&go.world.object) {
                updated.push(*guid);
            }
        }
        if updated.is_empty() {
            return;
        }
        let viewers: Vec<ObjectGuid> = self.players.keys().copied().collect();
        for viewer_guid in viewers {
            let mut data = UpdateData::new();
            let mut effects = BuildEffects::default();
            for target in &updated {
                let sees = *target == viewer_guid
                    || self
                        .players
                        .get(&viewer_guid)
                        .is_some_and(|e| e.visible.contains(target));
                if !sees {
                    continue;
                }
                let viewer = self.viewer_for(viewer_guid, *target);
                self.build_values_for(viewer_guid, *target, &viewer, &mut data, &mut effects);
            }
            self.send_update_data(viewer_guid, &mut data);
        }
        for guid in &updated {
            self.clear_object_update(*guid);
        }
        // New-object state persists until the first values
        // pass after creation (matches create-then-update
        // ordering closely enough for the current scope; the flag
        // only changes CREATE_OBJECT vs CREATE_OBJECT2).
        for guid in &updated {
            self.clear_is_new(*guid);
        }
    }

    fn build_values_for(
        &self,
        viewer_guid: ObjectGuid,
        target: ObjectGuid,
        viewer: &Viewer,
        data: &mut UpdateData,
        effects: &mut BuildEffects,
    ) {
        if let Some(p) = self.players.get(&target).map(|e| &e.player) {
            let view = Self::unit_view(
                p.unit.world.movement_info,
                p.unit.world.position(),
                p.unit.speeds(),
                false,
                Some(&p.unit.spline),
            );
            build_values_block(&p.unit.world.object, &view, viewer, data, effects);
            return;
        }
        if let Some(c) = self.creatures.get(&target) {
            let mut view = Self::unit_view(
                c.unit.world.movement_info,
                c.unit.world.position(),
                c.unit.speeds(),
                true,
                Some(&c.unit.spline),
            );
            let stored = c
                .unit
                .world
                .object
                .values()
                .get_u32(mangos_protocol::update_field_table::offsets::UNIT_DYNAMIC_FLAGS);
            view.rewrites.dynamic_flags =
                Some(self.creature_dynamic_flags(viewer_guid, target, stored));
            build_values_block(&c.unit.world.object, &view, viewer, data, effects);
            return;
        }
        if let Some(go) = self.gameobjects.get(&target) {
            let view = ObjectView {
                movement: MovementSection::HasPosition(go.stationary_position),
                rewrites: mangos_entities::update::RewriteInputs::default(),
                melee_victim: None,
                transport_path_progress: None,
                is_transport: go.world.object.update_flag().0
                    & mangos_protocol::update_data::ObjectUpdateFlags::TRANSPORT
                    != 0,
            };
            build_values_block(&go.world.object, &view, viewer, data, effects);
        }
    }

    fn clear_object_update(&mut self, guid: ObjectGuid) {
        if let Some(e) = self.players.get_mut(&guid) {
            e.player.unit.world.object.clear_update_mask(false);
        } else if let Some(c) = self.creatures.get_mut(&guid) {
            c.unit.world.object.clear_update_mask(false);
        } else if let Some(go) = self.gameobjects.get_mut(&guid) {
            go.world.object.clear_update_mask(false);
        }
    }

    fn clear_is_new(&mut self, guid: ObjectGuid) {
        if let Some(e) = self.players.get_mut(&guid) {
            e.player.unit.world.object.set_is_new_object(false);
        } else if let Some(c) = self.creatures.get_mut(&guid) {
            c.unit.world.object.set_is_new_object(false);
        } else if let Some(go) = self.gameobjects.get_mut(&guid) {
            go.world.object.set_is_new_object(false);
        }
    }

    /// Death-state helper for tests/tools (logout cleanup
    /// and kill paths use the aggregate directly later).
    #[must_use]
    pub fn player_death_state(&self, guid: ObjectGuid) -> Option<DeathState> {
        self.players.get(&guid).map(|e| e.player.unit.death_state)
    }
}
