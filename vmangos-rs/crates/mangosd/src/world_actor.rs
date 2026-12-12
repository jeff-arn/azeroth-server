//! The world actor: single owner of all session state, driven at the 50 ms
//! tick. Socket tasks reach it only through the bounded [`WorldMessage`]
//! channel; outbound packets flow back over a per-session bounded control
//! channel.
//!
//! Accepted simplifications: the five per-class receive queues collapse
//! into one FIFO per session (cross-class reordering inside a tick is
//! unobservable while every handler is a stub), and a duplicate login
//! simply replaces the old session (without save-on-logout machinery,
//! which lands with logout persistence).

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use tokio::sync::mpsc;
use tokio::task::JoinHandle;

use mangos_db::DbError;
use mangos_db::character_load::{ActionRow, CharacterLoad, HomebindRow};
use mangos_db::character_save::{CharacterSaveBundle, CharacterStatsRow};
use mangos_db::characters::{CharEnumRow, NameQueryRow};
use mangos_entities::player::{
    MAX_MONEY_AMOUNT, MaterializeError, MaterializeInputs, Player, QuestShareInfo,
};
use mangos_entities::unit::Team;
use mangos_guid::ObjectGuid;
use mangos_log::{Level, Log};
use mangos_map::{Map, MapConfig, MapEvent, WorldRng, WorldStores};
use mangos_movement::movement_info::MovementInfo;
use mangos_protocol::buffer::PacketWriter;
use mangos_protocol::opcode_table::opcode_id;

use mangos_protocol::world::{WorldPacket, auth_response, opcode};
use mangos_world_data::enum_stores::EnumStores;
use mangos_world_data::player_info::RaceClassDbc;
use mangos_world_data::quest_template::QuestTemplate;
use mangos_world_data::spawn_support::RespawnTimes;
use mangos_world_data::strings::MangosStrings;

mod auction;
mod battleground;
mod bench_skill;
mod char;
mod chat;
mod gossip;
mod group;
mod guild;
mod helpers;
mod item;
mod mail;
mod misc;
mod movement;
mod pet;
mod petition;
mod query;
mod quest;
mod social;
mod spell;
mod tick;
mod ticket;
mod trade;
mod wnl;
mod wnl_achievements;
mod wnl_casts;
mod wnl_loot;
mod wnl_npcs;
mod wnl_plates;
mod wnl_prices;
mod wnl_quests;
mod wnl_talents;
mod wnl_threat;

use helpers::{
    CHAR_NAME_SUCCESS, MailReceiver, OutgoingMail, QUEST_STATUS_COMPLETE, QUEST_STATUS_INCOMPLETE,
    QUEST_STATUS_NONE, QuestRewardSpace, SendMailRequest, StoreDest, build_quest_details,
    build_quest_list, build_quest_offer_reward, build_quest_query_response,
    build_quest_request_items, buy_failed_packet, check_player_name, default_guild_rank_names,
    equip_error_packet, inventory_full_packet, is_action_button_data_valid, new_item_packet,
    plan_store_new_item, quest_can_complete_repeatable, quest_can_reward, quest_can_reward_choice,
    quest_can_take, quest_dialog_status, quest_prepare_menu, quest_rel_ends, quest_rel_starts,
    reputation_rank, show_signatures_packet, sign_results_packet, turn_in_results_packet,
    write_guid,
};

use crate::ServerConfig;
use crate::account_data::{AccountDataSet, PER_CHARACTER_CACHE_MASK};
use crate::auth::AcceptedAuth;
use crate::channels::{ChannelActor, ChannelMgr, ChannelOut, not_on_packet, notify};
use crate::char_enum::build_char_enum;
use crate::char_queries::CharQueries;
use crate::character_save::{
    SaveContext, build_action_writes, build_save_bundle, homebind_row, rebaseline,
    rebaseline_actions,
};
use crate::chat::{
    build_chat_packet, build_player_not_found, build_wrong_faction, chat_msg, language,
    language_allowed, language_spell, parse_message_chat, yell_range,
};
use crate::group::{
    Group, GroupFx, GroupWrite, group_decline_packet, group_invite_packet, loot_method,
    member_status, party_op, party_result, party_result_packet, player_guid, remove_method,
};
use crate::guild::{
    Guild, GuildFx, GuildWrite, NewMemberStats, RosterOnline, command_error, command_result_packet,
    emblem_result, event_log, guild_decline_packet as guild_decline_notice, guild_event,
    guild_event_packet, guild_info_packet, guild_invite_packet as guild_invite_notice, rights,
    type_command,
};
use crate::mail::{
    BODY_MAX_BYTES, COD_MAX, MAILBOX_CAP, MailListItem, MailSpamLedger, MailTracker, MailWrite,
    POSTAGE, SUBJECT_MAX_BYTES, check_mask, is_visible as mail_is_visible, mail_list_packet,
    mail_result_packet, mail_times, mail_update, message_type, next_mail_time_packet,
    perm_enchant_id, received_mail_packet, response_result, response_type, spell_charges,
};
use crate::petition::{
    CHARTER_COST, CHARTER_DISPLAY_ID, Petition, PetitionService, PetitionWrite,
    SIGNATURES_HARD_LIMIT, is_valid_charter_name, sign_result,
};
use crate::player_login::{
    LoginGate, build_action_buttons, build_bindpoint_update, build_character_login_failed,
    build_friend_list, build_ignore_list, build_initial_spells, build_initialize_factions,
    build_login_set_time_speed, build_login_verify_world_at, build_set_rest_start,
    build_sys_message, build_tutorial_flags, evaluate_load, initial_spell_cooldowns, motd_lines,
    time_bit_fields_now,
};
use crate::queries::{
    build_corpse_query_response, build_creature_query_response, build_gameobject_query_response,
    build_item_name_response, build_item_query_response, build_name_query_response,
    build_npc_text_update, build_page_text_missing, build_query_time_response,
};
use crate::security;
use crate::session_core::{Dispatch, SessionCore};
use crate::social::{
    FRIEND_STATUS_AFK, FRIEND_STATUS_DND, FRIEND_STATUS_ONLINE, FriendOnlineInfo, FriendsResult,
    SOCIAL_FLAG_FRIEND, SOCIAL_FLAG_IGNORED, SocialWrite, add_to_social_list,
    build_friend_list_full, build_friend_status, early_add_result, has_flag, normalize_player_name,
    remove_from_social_list,
};
use crate::ticket::{TicketService, TicketWrite};
use crate::who::{WhoCandidate, WhoViewer, build_who_response, filter_who, parse_who_request};

/// World tick (50 ms).
pub const WORLD_TICK: Duration = Duration::from_millis(50);

/// Socket→world channel capacity.
pub const WORLD_CHANNEL_CAPACITY: usize = 1024;

/// Freeze-detector state: the world actor stamps every tick; an external
/// watchdog (in the binary) reads the age and applies the stall policy
/// (error log past 10 s, non-zero exit past 30 s) on world-loop liveness.
pub struct WorldHealth {
    epoch: Instant,
    last_tick_ms: AtomicU64,
    tick_count: AtomicU64,
    /// Active session count (sessions incl. queued) and its high-water
    /// mark, for the uptime row.
    active_sessions: AtomicU64,
    max_active_sessions: AtomicU64,
}

impl WorldHealth {
    fn new() -> WorldHealth {
        WorldHealth {
            epoch: Instant::now(),
            last_tick_ms: AtomicU64::new(0),
            tick_count: AtomicU64::new(0),
            active_sessions: AtomicU64::new(0),
            max_active_sessions: AtomicU64::new(0),
        }
    }

    fn stamp_tick(&self) {
        self.last_tick_ms
            .store(self.epoch.elapsed().as_millis() as u64, Ordering::Relaxed);
        self.tick_count.fetch_add(1, Ordering::Relaxed);
    }

    /// Age of the most recent world tick.
    #[must_use]
    pub fn tick_age(&self) -> Duration {
        let now = self.epoch.elapsed().as_millis() as u64;
        Duration::from_millis(now.saturating_sub(self.last_tick_ms.load(Ordering::Relaxed)))
    }

    #[must_use]
    pub fn tick_count(&self) -> u64 {
        self.tick_count.load(Ordering::Relaxed)
    }

    fn set_active_sessions(&self, count: usize) {
        self.active_sessions.store(count as u64, Ordering::Relaxed);
        self.max_active_sessions
            .fetch_max(count as u64, Ordering::Relaxed);
    }

    #[must_use]
    pub fn active_sessions(&self) -> u32 {
        self.active_sessions.load(Ordering::Relaxed) as u32
    }

    #[must_use]
    pub fn max_active_sessions(&self) -> u32 {
        self.max_active_sessions.load(Ordering::Relaxed) as u32
    }
}

/// Stall thresholds for the watchdog.
pub const WATCHDOG_ERROR_AFTER: Duration = Duration::from_secs(10);
pub const WATCHDOG_EXIT_AFTER: Duration = Duration::from_secs(30);

/// Per-session outbound capacity. The session closes when the send queue
/// already holds more than 1024 packets at push time, i.e. 1025 may be
/// queued.
pub const SESSION_SEND_CAPACITY: usize = 1025;

/// Kick bit in the antiflood sanction mask.
const SANCTION_KICK: u32 = 0x08;

/// Monotonic session identifier.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct SessionId(pub u64);

/// Movement ACK handler families.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum AckKind {
    Speed,
    FlagToggle,
    Root,
    SplineDone,
    KnockBack,
    Teleport,
}

fn ack_kind(handler_name: &str) -> Option<AckKind> {
    Some(match handler_name {
        "HandleForceSpeedChangeAckOpcodes" => AckKind::Speed,
        "HandleMovementFlagChangeToggleAck" => AckKind::FlagToggle,
        "HandleMoveRootAck" => AckKind::Root,
        "HandleMoveSplineDoneOpcode" => AckKind::SplineDone,
        "HandleMoveKnockBackAck" => AckKind::KnockBack,
        "HandleMoveTeleportAckOpcode" => AckKind::Teleport,
        _ => return None,
    })
}

/// Tutorial persistence state (`TutorialDataState` in the C++):
/// `New` = no `character_tutorial` row yet (INSERT on save),
/// `Changed` = row exists with unsaved edits (UPDATE on save).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TutorialState {
    Unchanged,
    Changed,
    New,
}

/// Initial state for a freshly authenticated session.
pub struct SessionInit {
    pub auth: AcceptedAuth,
    pub remote_ip: String,
    /// Global account-data slots loaded during auth.
    pub account_data: AccountDataSet,
    /// Tutorial flags loaded during auth; sent by the login packet train.
    pub tutorials: [u32; 8],
    /// Row-existence from the auth load: `New` when no row exists
    /// (or the load failed, like the C++ null result), `Unchanged`
    /// when a row was read.
    pub tutorial_state: TutorialState,
}

/// Dependencies the world actor calls out to. Grouped so the
/// spawn signature stays stable as handlers land.
pub struct WorldDeps {
    pub enum_stores: Arc<EnumStores>,
    pub char_queries: Arc<dyn CharQueries>,
    pub realm_publisher: Arc<dyn RealmPublisher>,
    /// Static world stores for map simulation.
    pub world_stores: Arc<WorldStores>,
    /// Extracted `.map` directory (ground heights); `None`
    /// in tests that do not exercise terrain.
    pub maps_dir: Option<std::path::PathBuf>,
    /// Extracted `mmaps` directory (navmesh); `None` in
    /// tests that do not exercise pathfinding.
    pub mmaps_dir: Option<std::path::PathBuf>,
    /// Extracted `vmaps` directory (collision);
    /// `None` in tests that do not exercise vmaps.
    pub vmaps_dir: Option<std::path::PathBuf>,
    pub race_class_dbc: Arc<RaceClassDbc>,
    /// Persisted respawn times loaded at boot.
    pub respawn_times: RespawnTimes,
    /// Write-register statements (presence + respawn clears).
    pub presence: Arc<dyn PresenceWriter>,
    pub character_saver: Arc<dyn CharacterSaver>,
    /// Characters-DB social service.
    pub social: Arc<dyn SocialStore>,
    /// Characters-DB group service.
    pub group: Arc<dyn GroupStore>,
    /// Boot-loaded groups, consumed at spawn.
    pub initial_groups: mangos_db::group::LoadedGroups,
    /// Characters-DB guild service.
    pub guild: Arc<dyn GuildStore>,
    /// Boot-loaded guilds, consumed at spawn.
    pub initial_guilds: mangos_db::guild::LoadedGuilds,
    /// Petition service.
    pub petition: Arc<dyn PetitionStore>,
    /// Boot-loaded petitions, consumed at spawn.
    pub initial_petitions: mangos_db::petition::LoadedPetitions,
    /// Ticket service: the `gm_tickets`-family
    /// statements plus the survey inserts.
    pub ticket: Arc<dyn TicketStore>,
    /// Boot-loaded tickets, consumed at spawn.
    pub initial_tickets: mangos_db::ticket::LoadedTickets,
    /// Mail service.
    pub mail: Arc<dyn MailStore>,
    /// Quest reward item rows.
    pub quest_reward: Arc<dyn QuestRewardStore>,
    /// Trade item-move service.
    pub trade: Arc<dyn TradeStore>,
    /// Auction persistence.
    pub auction: Arc<dyn AuctionStore>,
    /// Boot-loaded auctions, consumed at spawn.
    pub initial_auctions: mangos_db::auction::LoadedAuctions,
    /// Boot-built GM command table (static table + `command` overrides +
    /// RBAC).
    pub initial_commands: crate::commands::CommandTable,
    /// `playerbot` persistence (director chance writes).
    pub playerbot: Arc<dyn PlayerbotStore>,
    /// Boot-loaded `playerbot` rows, consumed at spawn.
    pub initial_playerbots: Vec<mangos_db::playerbot::PlayerbotRow>,
    /// Guild-bot persistence (level sync).
    pub guild_bot: Arc<dyn GuildBotStore>,
    /// Boot-loaded guild bots, consumed at spawn.
    pub initial_guild_bots: mangos_db::guild_bots::LoadedGuildBots,
    /// AH bot persistence.
    pub ah_bot: Arc<dyn AhBotStore>,
    /// Boot-loaded AH bot data, consumed at spawn.
    pub initial_ah_bot: InitialAhBot,
    /// Pet persistence.
    pub pets: Arc<dyn PetStore>,
    /// Instance binding persistence.
    pub instance: Arc<dyn InstanceStore>,
    /// Boot-loaded instances + binds, consumed at spawn.
    pub initial_instances: mangos_db::instance::LoadedInstances,
    /// Honor week-begin day after boot maintenance
    /// (`HonorMaintenancer::GetWeekBeginDay`).
    pub initial_honor_week_begin: u32,
    /// Next honor maintenance game day.
    pub initial_honor_next_day: u32,
    /// Honor maintenance marker writer.
    pub honor_marker: Arc<dyn HonorMarkerStore>,
    /// Events active at the previous shutdown
    /// (`game_event_status` read at boot).
    pub initial_shutdown_events: Vec<u16>,
    /// `game_event_status` writer.
    pub game_event_status: Arc<dyn GameEventStatusStore>,
    /// World-DB saved-variable persistence (`variables` table).
    pub world_vars: Arc<dyn WorldVariableStore>,
    /// Boot-loaded saved variables, seeded into every map at
    /// creation (`ObjectMgr::LoadSavedVariable` counterpart — S14).
    pub initial_saved_vars: std::collections::HashMap<u32, u32>,
}

/// Boot-loaded AH bot rows (`AuctionHouseBotMgr::Load`
/// DB half; empty when the world table is missing).
#[derive(Clone, Debug, Default)]
pub struct InitialAhBot {
    pub items: Vec<mangos_db::auction::AhBotItemRow>,
    pub sellers: Vec<(u32, String)>,
    pub last_refresh_s: i64,
}

/// One simulated map instance (`MapID`): continent
/// and non-instanceable maps run as instance 0.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct MapKey {
    pub map_id: u32,
    pub instance_id: u32,
}

impl MapKey {
    /// The shared (instance 0) key for a map.
    #[must_use]
    pub fn shared(map_id: u32) -> Self {
        Self {
            map_id,
            instance_id: 0,
        }
    }
}

/// Instance binding persistence
/// (`MapPersistentStateMgr` write side).
pub trait InstanceStore: Send + Sync {
    /// `DungeonPersistentState::SaveToDB`.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn insert_instance(
        &self,
        instance_id: u32,
        map_id: u32,
        reset_time: i64,
    ) -> Result<(), DbError>;

    /// `Player::BindToInstance` insert arm.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn insert_character_bind(
        &self,
        guid_low: u32,
        instance_id: u32,
        permanent: bool,
    ) -> Result<(), DbError>;

    /// `Player::BindToInstance` update arm.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn update_character_bind(
        &self,
        guid_low: u32,
        old_instance_id: u32,
        new_instance_id: u32,
        permanent: bool,
    ) -> Result<(), DbError>;

    /// `Player::UnbindInstance` (non-unload path).
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn delete_character_bind(&self, guid_low: u32, instance_id: u32) -> Result<(), DbError>;

    /// `Group::BindToInstance` insert arm.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn insert_group_bind(
        &self,
        leader_low: u32,
        instance_id: u32,
        permanent: bool,
    ) -> Result<(), DbError>;

    /// `Group::ResetInstances` unbind arm (F4).
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn delete_group_bind(&self, leader_low: u32, instance_id: u32) -> Result<(), DbError>;

    /// Load one instance's persisted data blob (`None` when the row
    /// is missing or the blob is NULL — S14).
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn load_instance_data(&self, instance_id: u32) -> Result<Option<String>, DbError>;

    /// Persist one instance's data blob (`InstanceData::SaveToDB`
    /// shape — S14).
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn update_instance_data(&self, instance_id: u32, data: String) -> Result<(), DbError>;
}

/// `(instance_id, permanent)` bind by map.
type BindMap = std::collections::HashMap<u32, (u32, bool)>;

/// Live instance/binding state
/// (`MapPersistentStateManager` subset: allocation +
/// binds; reset scheduling lands later).
#[derive(Clone, Debug, Default)]
pub struct InstanceRuntime {
    next_instance_id: u32,
    /// instance id -> map id.
    instance_maps: std::collections::HashMap<u32, u32>,
    /// character guid low -> binds by map.
    char_binds: std::collections::HashMap<u32, BindMap>,
    /// group leader guid low -> binds by map.
    group_binds: std::collections::HashMap<u32, BindMap>,
}

impl InstanceRuntime {
    fn from_loaded(loaded: &mangos_db::instance::LoadedInstances) -> Self {
        let instance_maps: std::collections::HashMap<u32, u32> = loaded
            .instances
            .iter()
            .map(|row| (row.id, row.map_id))
            .collect();
        let mut char_binds: std::collections::HashMap<u32, BindMap> =
            std::collections::HashMap::new();
        for bind in &loaded.character_binds {
            if let Some(map_id) = instance_maps.get(&bind.instance_id) {
                char_binds
                    .entry(bind.guid_low)
                    .or_default()
                    .insert(*map_id, (bind.instance_id, bind.permanent));
            }
        }
        let mut group_binds: std::collections::HashMap<u32, BindMap> =
            std::collections::HashMap::new();
        for bind in &loaded.group_binds {
            if let Some(map_id) = instance_maps.get(&bind.instance_id) {
                group_binds
                    .entry(bind.guid_low)
                    .or_default()
                    .insert(*map_id, (bind.instance_id, bind.permanent));
            }
        }
        Self {
            next_instance_id: loaded.max_instance_id,
            instance_maps,
            char_binds,
            group_binds,
        }
    }

    fn allocate(&mut self, map_id: u32) -> u32 {
        self.next_instance_id = self.next_instance_id.saturating_add(1);
        self.instance_maps.insert(self.next_instance_id, map_id);
        self.next_instance_id
    }

    /// Drops the in-memory id registration (battleground deletion removes
    /// the map; BG instance ids never persist binds).
    fn release(&mut self, instance_id: u32) {
        self.instance_maps.remove(&instance_id);
    }

    fn char_bind(&self, guid_low: u32, map_id: u32) -> Option<(u32, bool)> {
        self.char_binds
            .get(&guid_low)
            .and_then(|binds| binds.get(&map_id))
            .copied()
    }

    fn group_bind(&self, leader_low: u32, map_id: u32) -> Option<(u32, bool)> {
        self.group_binds
            .get(&leader_low)
            .and_then(|binds| binds.get(&map_id))
            .copied()
    }

    fn set_char_bind(&mut self, guid_low: u32, map_id: u32, bind: (u32, bool)) {
        self.char_binds
            .entry(guid_low)
            .or_default()
            .insert(map_id, bind);
    }

    fn set_group_bind(&mut self, leader_low: u32, map_id: u32, bind: (u32, bool)) {
        self.group_binds
            .entry(leader_low)
            .or_default()
            .insert(map_id, bind);
    }

    fn remove_char_bind(&mut self, guid_low: u32, map_id: u32) -> Option<(u32, bool)> {
        self.char_binds
            .get_mut(&guid_low)
            .and_then(|binds| binds.remove(&map_id))
    }

    /// Live group binds for one leader, as `(map, instance,
    /// permanent)` triples (F4 reset arm honors permanence).
    fn group_binds_for(&self, leader_low: u32) -> Vec<(u32, u32, bool)> {
        self.group_binds
            .get(&leader_low)
            .map(|binds| {
                binds
                    .iter()
                    .map(|(map_id, (instance_id, permanent))| (*map_id, *instance_id, *permanent))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Drops one live group bind (F4 reset arm).
    fn remove_group_bind(&mut self, leader_low: u32, map_id: u32) {
        if let Some(binds) = self.group_binds.get_mut(&leader_low) {
            binds.remove(&map_id);
        }
    }
}

/// A player extracted from its old map mid-teleport (between the new-world
/// packet and the worldport ACK).
struct PendingTeleport {
    player: mangos_entities::player::Player,
    source_key: MapKey,
    key: MapKey,
    /// Fresh permanent personal bind granted at entry: the instance-saved
    /// packet is sent at worldport-ACK finish.
    granted: bool,
    /// Delayed Deserter cast (26013) after the ACK (battleground-leave
    /// far arm).
    cast_deserter: bool,
    /// Cross-map taxi continuation vertex (flight reset at worldport ACK);
    /// set by the `TaxiResume` map event that follows the flight's
    /// teleport.
    taxi_resume_node: Option<u32>,
}

/// World+characters AH bot service.
pub trait AhBotStore: Send + Sync {
    /// Reloads items + refresh stamp + sellers (incl. seller creation up
    /// to `seller_count`).
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn load_ah_bot(
        &self,
        seller_account_id: u32,
        seller_count: u32,
    ) -> Result<InitialAhBot, DbError>;

    /// Writes the refresh stamp (world DB).
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn save_refresh_time(&self, now: i64) -> Result<(), DbError>;

    /// Creates one bot item instance; returns its guid.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn create_ahbot_item(&self, item_id: u32, count: u32, charges: &str) -> Result<u32, DbError>;

    /// Deletes one item instance.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn delete_item_instance(&self, item_guid: u32) -> Result<(), DbError>;
}

/// Characters-DB guild-bot service.
pub trait GuildBotStore: Send + Sync {
    /// `SELECT level FROM characters`.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn character_level(&self, guid_low: u32) -> Result<Option<u32>, DbError>;

    /// `UPDATE characters SET level`.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn set_character_level(&self, guid_low: u32, level: u32) -> Result<(), DbError>;
}

/// Characters-DB `playerbot` service.
pub trait PlayerbotStore: Send + Sync {
    /// Applies director chance updates.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn update_chances(&self, chances: &[(u32, u32)]) -> Result<(), DbError>;
}

/// Characters-DB guild service: the `guild`-family
/// statements `Guild` issues plus the cached-character
/// read `AddMember` uses. Errors are logged by the
/// caller (C++ `PExecute` cannot observe failure).
pub trait GuildStore: Send + Sync {
    /// Applies one guild write.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn apply_guild_write(&self, write: GuildWrite) -> Result<(), DbError>;

    /// Cached character stats for a guild join.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn guild_candidate(
        &self,
        guid_low: u32,
    ) -> Result<Option<mangos_db::guild::GuildCandidate>, DbError>;
}

/// Petition service: the `petition`-family statements
/// plus the charter item rows and the reserved-name
/// check. Charter creation is synchronous because the
/// buy handler needs the free-slot verdict (and the
/// allocated item guid) before it charges.
pub trait PetitionStore: Send + Sync {
    /// Applies one petition write.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn apply_petition_write(&self, write: PetitionWrite) -> Result<(), DbError>;

    /// Creates the charter item rows; `None` when the
    /// backpack has no free slot.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn create_charter_item(&self, owner_low: u32, petition_id: u32)
    -> Result<Option<u32>, DbError>;

    /// Whether the character carries the item.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn player_has_item(&self, owner_low: u32, item_low: u32) -> Result<bool, DbError>;

    /// Destroys the charter item rows.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn delete_charter_item(&self, owner_low: u32, item_low: u32) -> Result<(), DbError>;

    /// Whether the name is reserved.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn is_reserved_name(&self, name: &str) -> Result<bool, DbError>;
}

/// Ticket persistence: the `gm_tickets`-family
/// statements (`GmTicket::SaveToDB` / `DeleteFromDB`)
/// plus the `gm_surveys` / `gm_subsurveys` inserts
/// from the survey submit handler.
pub trait TicketStore: Send + Sync {
    /// Applies one ticket write.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn apply_ticket_write(&self, write: TicketWrite) -> Result<(), DbError>;
}

/// Quest reward service: the DB-row half of storing new items and
/// destroying item counts for quest turn-in rewards. Synchronous because
/// the reward-quest handler sequences grants and the required-item
/// destruction together.
pub trait QuestRewardStore: Send + Sync {
    /// Creates one reward item stack at the given
    /// inventory position; returns the new item guid.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    #[allow(clippy::too_many_arguments)] // flat item-instance column list
    fn create_reward_item(
        &self,
        owner_low: u32,
        item_id: u32,
        count: u32,
        bag: u32,
        slot: u32,
        creator_low: u32,
        durability: u32,
        charges: &str,
    ) -> Result<u32, DbError>;

    /// Sets a stack count (0 deletes both rows).
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn set_item_count(&self, item_guid: u32, count: u32) -> Result<(), DbError>;

    /// Persists one item's charges text
    /// (`TakeCastItem` write-back).
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn set_item_charges(&self, item_guid: u32, charges: String) -> Result<(), DbError>;

    /// Persists one item's dynamic flags
    /// (bind-on-use stamp).
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn set_item_flags(&self, item_guid: u32, flags: u32) -> Result<(), DbError>;

    /// Wrapped-gift lookup (wrapped-flag arm): the persisted `(item_id,
    /// flags)` for one wrapped item, with the gift row deleted on hit
    /// (`None` when no gift row exists: destroy the wrapper).
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn gift_unwrap(&self, item_guid: u32) -> Result<Option<(u32, u32)>, DbError>;
}

/// Mail service: the `mail`-family statements, item
/// text, and the inventory <-> mail item moves.
/// Sends are synchronous because the handler needs
/// the allocated mail id for the online-receiver
/// push; item stores because the reply depends on
/// the free-slot verdict.
pub trait MailStore: Send + Sync {
    /// Applies one mail write.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn apply_mail_write(&self, write: MailWrite) -> Result<(), DbError>;

    /// Inserts a mail and returns its id.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn insert_mail(&self, mail: mangos_db::mail::NewMail) -> Result<u32, DbError>;

    /// Creates an `item_text` body and returns its id.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn create_item_text(&self, text: &str) -> Result<u32, DbError>;

    /// Reads an `item_text` body (empty when unknown).
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn item_text(&self, item_text_id: u32) -> Result<String, DbError>;

    /// Receiver lookup by normalized character name.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn receiver_by_name(
        &self,
        name: &str,
    ) -> Result<Option<mangos_db::mail::MailReceiverInfo>, DbError>;

    /// Mailbox size for the send cap.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn mail_count(&self, receiver_low: u32) -> Result<u32, DbError>;

    /// Account id for a character guid.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn account_id_by_guid(&self, guid_low: u32) -> Result<Option<u32>, DbError>;

    /// Whether the account has a verified email
    /// (offline trial-restriction check); `None` when
    /// the account does not exist.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn account_email_verified(&self, account_id: u32) -> Result<Option<bool>, DbError>;

    /// One carried item by guid, with bag contents.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn inventory_item(
        &self,
        owner_low: u32,
        item_low: u32,
    ) -> Result<Option<mangos_db::mail::StoredInventoryItem>, DbError>;

    /// Stores a mailed item into a free backpack
    /// slot; `false` when full.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn store_mailed_item(
        &self,
        owner_low: u32,
        item_low: u32,
        item_id: u32,
    ) -> Result<bool, DbError>;

    /// Creates the permanent letter item; `false`
    /// when the backpack is full.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn create_text_item(
        &self,
        owner_low: u32,
        creator_low: u32,
        item_text_id: u32,
    ) -> Result<bool, DbError>;
}

/// Characters-DB trade service: position reads and
/// the cross-player item move (`TradeHandler.cpp`).
pub trait TradeStore: Send + Sync {
    /// The item at one inventory position.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn item_at_pos(
        &self,
        owner_low: u32,
        bag: u32,
        slot: u32,
    ) -> Result<Option<mangos_db::mail::StoredInventoryItem>, DbError>;

    /// One carried item by guid (accept revalidation).
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn inventory_item(
        &self,
        owner_low: u32,
        item_low: u32,
    ) -> Result<Option<mangos_db::mail::StoredInventoryItem>, DbError>;

    /// Free backpack slots (`CanStoreItems` capacity).
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn free_backpack_slots(&self, owner_low: u32) -> Result<u32, DbError>;

    /// First free backpack slot, if any.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn first_free_backpack_slot(&self, owner_low: u32) -> Result<Option<u32>, DbError>;

    /// Moves an item between two inventories.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    #[allow(clippy::too_many_arguments)]
    fn move_item(
        &self,
        from_low: u32,
        to_low: u32,
        item_low: u32,
        item_id: u32,
        to_slot: u32,
        gift_creator_low: Option<u32>,
    ) -> Result<(), DbError>;
}

/// Characters-DB auction service: the `auction`
/// statements the handlers issue. Errors are logged
/// by the caller (C++ `PExecute` cannot observe
/// failure).
pub trait AuctionStore: Send + Sync {
    /// `AuctionEntry::SaveToDB`.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn insert_auction(&self, auction: mangos_db::auction::StoredAuction) -> Result<(), DbError>;

    /// `AuctionEntry::DeleteFromDB`.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn delete_auction(&self, auction_id: u32) -> Result<(), DbError>;

    /// The place-bid buyer/bid update.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn update_bid(&self, auction_id: u32, buyer_guid: u32, last_bid: u32) -> Result<(), DbError>;

    /// Detaches a sold item from the seller's
    /// inventory rows.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn detach_inventory_item(&self, owner_low: u32, item_low: u32) -> Result<(), DbError>;

    /// Rewrites an item instance owner (won mail).
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn set_item_owner(&self, item_low: u32, new_owner_low: u32) -> Result<(), DbError>;

    /// Destroys an item instance (receiver gone).
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn delete_item_instance(&self, item_low: u32) -> Result<(), DbError>;

    /// Account id for a character guid (bid-own and
    /// mail-receiver existence checks).
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn account_id_by_guid(&self, guid_low: u32) -> Result<Option<u32>, DbError>;
}

/// Characters-DB group service: the `groups` /
/// `group_member` statements `Group` issues. The world
/// actor picks the statement from its in-memory group
/// state, as C++ does; errors are logged by the caller
/// (C++ queues the writes with `PExecute` and cannot
/// observe failure).
pub trait GroupStore: Send + Sync {
    /// Applies one group write.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn apply_group_write(&self, write: GroupWrite) -> Result<(), DbError>;
}

/// Character persistence (save-to-DB bundles, action saves, and
/// synthesized homebind insertion). Implementations execute each bundle
/// atomically with respect to other calls on the characters DB actor,
/// mirroring the per-character delayed-transaction lane.
/// Honor maintenance marker persistence.
pub trait HonorMarkerStore: Send + Sync {
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn set_honor_maintenance_marker(&self, marker: bool) -> Result<(), DbError>;
}

/// `game_event_status` persistence.
pub trait GameEventStatusStore: Send + Sync {
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn game_event_started(&self, event: u16) -> Result<(), DbError>;

    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn game_event_ended(&self, event: u16) -> Result<(), DbError>;
}

/// World-DB saved-variable persistence (`variables` table,
/// `ObjectMgr::LoadSavedVariable` / `_SaveVariable` — S14).
pub trait WorldVariableStore: Send + Sync {
    /// Boot load of every saved variable.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn load_saved_variables(
        &self,
    ) -> Result<Vec<mangos_db::world_variables::SavedVariable>, DbError>;

    /// Persist one saved variable (`DELETE` + `INSERT`).
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn save_saved_variable(&self, index: u32, value: u32) -> Result<(), DbError>;
}

pub trait CharacterSaver: Send + Sync {
    /// Save the character bundle and, when present, its post-commit stats
    /// row.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn save_character(
        &self,
        bundle: CharacterSaveBundle,
        stats: Option<CharacterStatsRow>,
    ) -> Result<(), DbError>;

    /// Save action-button rows.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn save_actions(
        &self,
        guid_low: u32,
        inserts: Vec<ActionRow>,
        updates: Vec<ActionRow>,
        deletes: Vec<u8>,
    ) -> Result<(), DbError>;

    /// Insert a synthesized homebind.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn insert_homebind(&self, guid_low: u32, row: HomebindRow) -> Result<(), DbError>;

    /// Homebind row update.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn update_homebind(&self, guid_low: u32, row: HomebindRow) -> Result<(), DbError>;

    /// Tutorial flags for one account (`WorldSession::SaveTutorialsData`):
    /// INSERT when `is_new`, UPDATE otherwise.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn save_tutorials(&self, account_id: u32, flags: [u32; 8], is_new: bool)
    -> Result<(), DbError>;
}

/// Characters-DB presence/respawn writes.
pub trait PresenceWriter: Send + Sync {
    /// `UPDATE characters SET online = ? WHERE guid = ?`.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn set_character_online(&self, guid_low: u32, online: bool) -> Result<(), DbError>;

    /// `DELETE FROM creature_respawn WHERE guid = ? AND instance = ?` (the
    /// instance is the map's persistent-state id).
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn clear_creature_respawn(&self, guid_low: u32, instance_id: u32) -> Result<(), DbError>;

    /// `REPLACE INTO creature_respawn (guid, respawn_time, instance, map)
    /// VALUES (?, ?, ?, ?)` — future-time arm.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn store_creature_respawn(
        &self,
        guid_low: u32,
        respawn_time: u64,
        map_id: u32,
        instance_id: u32,
    ) -> Result<(), DbError>;

    /// `DELETE FROM gameobject_respawn WHERE guid = ? AND instance = ?`.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn clear_gameobject_respawn(&self, guid_low: u32, instance_id: u32) -> Result<(), DbError>;
}

/// Characters-DB social service: the name lookup and the four
/// `character_social` statements. The world actor picks the statement
/// from its in-memory social list; errors are logged by the caller (the
/// writes queue and cannot observe failure).
pub trait SocialStore: Send + Sync {
    /// Player data by name (guid + race).
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn player_data_by_name(
        &self,
        name: &str,
    ) -> Result<Option<mangos_db::social::NamedPlayerData>, DbError>;

    /// Applies one `character_social` write.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn apply_social_write(
        &self,
        guid_low: u32,
        friend_low: u32,
        write: SocialWrite,
    ) -> Result<(), DbError>;
}

/// Characters-DB pet service: the `character_pet` writes for pet save /
/// delete / load promotion / rename. The map produces row snapshots;
/// statement choice lives in `mangos_db::pet`.
pub trait PetStore: Send + Sync {
    /// Save a pet (`mode` = slot to write).
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn save_pet(&self, row: mangos_db::pet::PetRow, mode: u32) -> Result<(), DbError>;

    /// Delete a pet.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn delete_pet(&self, pet_id: u32) -> Result<(), DbError>;

    /// The slot-promotion UPDATE pair for loaded pets.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn promote_pet(&self, owner_low: u32, pet_id: u32) -> Result<(), DbError>;

    /// The pet-rename name UPDATE.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn rename_pet(&self, owner_low: u32, pet_id: u32, name: String) -> Result<(), DbError>;
}

/// Login-DB writes the world performs at admission (population update).
pub trait RealmPublisher: Send + Sync {
    /// `UPDATE realmlist SET population = ? WHERE id = ?`.
    ///
    /// # Errors
    ///
    /// Returns [`DbError`] on driver failure.
    fn set_realm_population(&self, realm_id: u32, population: f32) -> Result<(), DbError>;
}

/// Billing flags for trial-restricted accounts: TRIAL 0x04 | RESTRICTED
/// 0x40.
const BILLING_FLAG_TRIAL: u8 = 0x04;
const BILLING_FLAG_RESTRICTED: u8 = 0x40;

/// World→socket control flow for one session.
#[derive(Debug)]
pub enum SessionControl {
    Packet(WorldPacket),
    Disconnect,
}

/// Socket→world messages, processed in arrival order.
pub enum WorldMessage {
    AddSession {
        id: SessionId,
        init: Box<SessionInit>,
        control: mpsc::Sender<SessionControl>,
    },
    Packet {
        id: SessionId,
        packet: WorldPacket,
    },
    /// Latency set from the socket's ping handler.
    SetLatency {
        id: SessionId,
        latency: u32,
    },
    RemoveSession {
        id: SessionId,
    },
    /// Async char-enum result, delivered by account id — the session may
    /// have been replaced since the query started.
    CharEnumReady {
        account_id: u32,
        rows: Result<Vec<CharEnumRow>, DbError>,
    },
    /// Async character-load result. Keyed by session: a session that
    /// logged out mid-load must not be resurrected.
    PlayerLoginReady {
        id: SessionId,
        guid_low: u32,
        load: Result<Option<Box<CharacterLoad>>, DbError>,
    },
    /// Async name-query fallback result for a GUID with no live player in
    /// any map.
    NameQueryReady {
        id: SessionId,
        guid_low: u32,
        row: Result<Option<NameQueryRow>, DbError>,
    },
}

/// One headless bot player (minimum: session + 500 ms behaviour tick).
#[allow(clippy::struct_excessive_bools)]
struct BotState {
    session_id: SessionId,
    guid_low: u32,
    /// Outbound sink drained every actor tick.
    control_rx: mpsc::Receiver<SessionControl>,
    next_tick: Instant,
    combat_behaviors: mangos_bots::BehaviorSet,
    ooc_behaviors: mangos_bots::BehaviorSet,
    /// Raid icons this bot must CC.
    cc_marks: Vec<u8>,
    /// Last totem cast per slot (presence
    /// approximation until totem tracking exists).
    totem_cast_at: [Option<Instant>; 4],
    /// Formation slot index (`None` = unassigned).
    formation_slot: Option<u32>,
    /// First in-combat tick (opener delay).
    combat_engaged_at: Option<Instant>,
    /// Formation leader (`.bot add` invoker).
    leader_low: Option<u32>,
    role: mangos_bots::BotRole,
    class_id: u8,
    kit: mangos_bots::SpellKit,
    /// Classified spellbook, resolved on world entry.
    spells: std::sync::Arc<mangos_bots::ClassSpells>,
    /// `.partybot debug` state; trace goes to the log.
    debug: bool,
    /// Explicit role override (`.partybot setrole`);
    /// auto-assign only fills `role` when unset.
    role_locked: bool,
    /// Wipe-reacted latch.
    wipe_reacted: bool,
    /// Last combat target (boss-kill detection).
    last_combat_target: Option<ObjectGuid>,
    /// Raid icons to focus.
    focus_marks: Vec<u8>,
    /// Tank pull-announce internal cooldown end.
    pull_chat_until: Option<Instant>,
    /// Next director-assignment wander move.
    wander_at: Option<Instant>,
    /// Set once the player is in a map.
    in_world: bool,
    /// Bench decision trace (only for the configured `BenchTrace.Bot`).
    bench: Option<BenchTrace>,
    /// Bench-only live skill episode (only for the configured
    /// `BenchSkill.Bot`; `None` unless `BenchSkill.Enable` names a known
    /// skill). Production bots never carry one.
    bench_skill: Option<bench_skill::BenchSkillEpisode>,
    /// Bench-only quest episode (only for the configured `BenchSkill.Bot`
    /// when `BenchSkill.Quest` names a quest; the JEF-103 minimum quest
    /// pilot). Production bots never carry one.
    bench_quest: Option<bench_skill::BenchQuestEpisode>,
}

/// Process-wide bench run sequence backing trace `run_id`s
/// (`<bot>-<seq>`). Monotonic per boot; unique per traced run.
static BENCH_RUN_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// Bench decision-trace state for one bot: an append-only JSONL file in
/// the `bot_sim.py` event shape plus run-relative counters. Tracer
/// scaffolding for the leveling bench (JEF-101 owns the permanent
/// logging design); all writes are best-effort and never fail the tick.
struct BenchTrace {
    file: std::fs::File,
    run_id: String,
    bot_name: String,
    tunables: String,
    started: Instant,
    level: u32,
    kills: u32,
    deaths: u32,
    target: u32,
    finished: bool,
    last_combat_tick: Option<Instant>,
    was_full_hp_ooc: bool,
}

impl BenchTrace {
    fn elapsed_s(&self) -> f64 {
        self.started.elapsed().as_secs_f64()
    }

    fn write_line(&mut self, log: &Log, line: &str) {
        use std::io::Write as _;
        if let Err(e) = writeln!(self.file, "{line}") {
            log.out(Level::Error, &format!("bench trace write failed: {e}"));
        }
    }
}

/// One stored gossip menu item for select dispatch: script menus carry
/// `(sender, action)`; default menus carry the full item.
#[derive(Clone, Debug)]
enum StoredGossipItem {
    Script { sender: u32, action: u32 },
    Default(mangos_map::gossip::DefaultGossipItem),
}

struct SessionEntry {
    account_id: u32,
    auth: AcceptedAuth,
    remote_ip: String,
    created: Instant,
    latency: u32,
    core: SessionCore,
    queue: VecDeque<WorldPacket>,
    control: mpsc::Sender<SessionControl>,
    #[allow(dead_code)] // read by the player-login packet train
    account_data: AccountDataSet,
    /// Tutorial flags loaded at auth, mutated by the tutorial
    /// handlers, persisted by the character saves.
    tutorials: [u32; 8],
    /// `character_tutorial` row state for this account.
    tutorial_state: TutorialState,
    /// Character count from the last enum.
    characters_count: u8,
    /// Character max level from the last enum.
    character_max_level: u32,
    in_queue: bool,
    /// Whether the async load runs (also true transiently during logout;
    /// there is no logout packet yet).
    player_loading: bool,
    /// The character being loaded while `player_loading` (char-delete
    /// target).
    loading_guid: Option<u32>,
    /// The entered character, once login completed.
    player_guid: Option<u32>,
    /// Wall-clock anchor for played-time accumulation (whole seconds).
    played_last_tick: Instant,
    /// Last level observed by played-time accounting; a change resets
    /// the level-time counter.
    played_level: u32,
    /// Client mover guid (empty until the set-active-mover packet).
    client_mover_guid: Option<ObjectGuid>,
    /// Move-reject instant on the server-ms clock: movement packets at
    /// or before it drop.
    move_reject_until_ms: u32,
    /// Movement anticheat state + finalize timer
    /// (server-ms of the last 4 s finalize).
    anticheat: crate::anticheat::MovementAnticheat,
    anticheat_last_ms: u32,
    /// Next periodic character-save instant, randomized on login.
    next_player_save: Option<Instant>,
    /// Last in-map zone, retained for forced saves while a far teleport is
    /// pending.
    cached_zone: u32,
    /// The read-only snapshot backing the empty-world session.
    #[allow(dead_code)] // consumed as handlers grow past stubs
    character_load: Option<CharacterLoad>,
    /// Chat tag (0 none, 1 AFK, 2 DND; GM tag 3 has no state yet).
    chat_tag: u8,
    /// AFK/DND auto-replies.
    afk_msg: String,
    dnd_msg: String,
    /// Accept-whispers flag (set by the GM whispers toggle).
    accept_whispers: bool,
    /// Player guid lows this session has whispered first, for the staff
    /// whisper gate.
    allowed_whisperers: HashSet<u32>,
    /// Unread/pending-delivery mail tracking.
    mail_tracker: crate::mail::MailTracker,
    /// Open gossip menu: NPC guid + per-item select payload.
    gossip_menu: Option<(ObjectGuid, Vec<StoredGossipItem>)>,
    /// HI/WNL transport state: greeting, handshake, flood bucket.
    wnl: crate::wnl::WnlState,
}

/// Packet-send queue-full policy: `false` means close the session.
fn send_packet(entry: &SessionEntry, packet: WorldPacket) -> bool {
    entry
        .control
        .try_send(SessionControl::Packet(packet))
        .is_ok()
}

struct World {
    config: ServerConfig,
    log: Arc<Log>,
    #[allow(dead_code)] // read by handlers landing in later slices
    strings: MangosStrings,
    deps: WorldDeps,
    /// Simulated maps by (map id, instance id);
    /// continents run as instance 0.
    maps: HashMap<MapKey, Map>,
    /// Boot-loaded persisted corpses not yet placed (drained per map at
    /// first creation), the corpse guid seed, and the seeded-map set.
    pending_corpses: Vec<mangos_db::corpse::LoadedCorpse>,
    corpse_guid_seed: u32,
    corpse_seeded_maps: HashSet<MapKey>,
    /// Player guid low -> map key.
    player_map: HashMap<u32, MapKey>,
    /// Instance allocation + binds.
    instances: InstanceRuntime,
    /// Honor maintenance runtime state: week begin for map configs, next
    /// day + marker for the maintenance-day check.
    honor_week_begin: u32,
    honor_next_day: u32,
    honor_marker_set: bool,
    honor_last_check: Option<Instant>,
    /// Game-event runtime state: active set, initialized flag, and the
    /// next scheduled re-check instant.
    game_events_active: HashSet<u16>,
    game_events_initialized: bool,
    game_events_shutdown: HashSet<u16>,
    game_events_next_check: Option<Instant>,
    /// S3 quest-pin spawn index (lazy, never invalidated).
    wnl_spawn_index: Option<wnl_quests::WnlSpawnIndex>,
    wnl_np_cache: HashMap<(u32, u32), String>,
    /// S4 VG last bodies: recipient guid low -> (creature raw, body),
    /// for the one `VG -` on transition out.
    wnl_vg_last: HashMap<u32, (u64, String)>,
    /// S4 VG victim memory: creature raw -> victim raw (0 = none),
    /// for immediate pushes on victim change.
    wnl_vg_victims: HashMap<u64, u64>,
    /// S4 VG tick counter (500 ms = every 10th 50 ms world tick).
    wnl_vg_ticks: u64,
    /// S5 LG distinct-id windows: session -> asked ids in the current
    /// 60 s window (id-scan blunt, design §7.3). `SessionId` is
    /// monotonic, so entries never collide; they are dropped with the
    /// session in `remove`.
    wnl_lg_windows: HashMap<SessionId, wnl_prices::LgWindow>,
    /// S6 VS live tables: (caster low, victim raw) -> (map, body,
    /// tick) for the 5 s heartbeat resend (design §7.4). Caster-low
    /// entries are dropped with the session in `remove`.
    wnl_vs_last: HashMap<(u32, u64), (MapKey, String, u64)>,
    /// S6 VS tick counter (heartbeat every 100th 50 ms world tick).
    wnl_vs_ticks: u64,
    /// S7 AC realm-first cache: achievement id -> (winner guid,
    /// name, earned unix). Loaded once per process, updated on
    /// every claim (design §9: first writer wins in the DB).
    wnl_ac_firsts: Option<HashMap<u32, (u32, String, u32)>>,
    /// S7 AC inspect rate-limit: session -> last ask (1 per 2 s).
    /// Session-keyed entries are dropped in `remove`.
    wnl_ac_inspect: HashMap<SessionId, Instant>,
    /// S7 AC progress-push throttle: guid -> last `P` batch.
    wnl_ac_progress_at: HashMap<u32, Instant>,
    /// S7 AC coalesced progress batches: guid -> (id -> value, goal).
    wnl_ac_pending: HashMap<u32, HashMap<u32, (u32, u32)>>,
    /// S8 RS anti-spam: guid -> last reset instant (5 s, decision
    /// 13.2: anti-spam only — "free resets" is the feature, so no
    /// real cooldown; the wire still supports one via `cooldown`).
    wnl_rs_last: HashMap<u32, Instant>,
    /// Far teleports waiting for the worldport ACK (bot sessions finish
    /// inline).
    pending_teleports: HashMap<SessionId, PendingTeleport>,
    /// Per-map area-trigger script cooldowns (unix seconds).
    area_trigger_cooldowns: HashMap<(MapKey, u32), i64>,
    /// Player guid low -> session.
    player_session: HashMap<u32, SessionId>,
    /// Boot instant for the server ms clock.
    started: Instant,
    last_tick: Instant,
    sessions: HashMap<SessionId, SessionEntry>,
    by_account: HashMap<u32, SessionId>,
    /// Login queue, front first.
    login_queue: VecDeque<SessionId>,
    /// Last disconnect per account (queue grace period).
    last_logout: HashMap<u32, Instant>,
    /// Own sender, for async DB callbacks. Set at spawn.
    self_tx: Option<mpsc::Sender<WorldMessage>>,
    health: Arc<WorldHealth>,
    /// Per-faction channel managers.
    channels_alliance: ChannelMgr,
    channels_horde: ChannelMgr,
    /// All live groups by internal key (including uncreated invite shells).
    groups: HashMap<u64, Group>,
    /// Persisted group id -> internal key.
    group_by_db_id: HashMap<u32, u64>,
    /// Member guid low -> group key.
    player_group: HashMap<u32, u64>,
    /// Original group while inside a BG raid: guid low -> (group key,
    /// subgroup).
    player_original_group: HashMap<u32, (u64, u8)>,
    /// Battleground manager + queues.
    bg_manager: battleground::BgManager,
    /// Invitee guid low -> group key.
    player_group_invite: HashMap<u32, u64>,
    /// Solo LFG queue: guid low -> meetingstone area id
    /// (`LFGMgr::AddToQueue` player arm, F4). The matchmaker
    /// half (auto-forming groups from queued entries) is a
    /// permanent deviation: no proposal engine exists, so
    /// entries wait until their owner leaves or logs out.
    lfg_queue: HashMap<u32, u32>,
    /// Group LFG queue: group key -> meetingstone area id (F4).
    lfg_group_queue: HashMap<u64, u32>,
    next_group_key: u64,
    /// Group id sequence.
    next_group_db_id: u32,
    /// Dice for random rolls.
    roll_rng: WorldRng,
    /// All live guilds by persisted id.
    guilds: HashMap<u32, Guild>,
    /// Member guid low -> guild id.
    player_guild: HashMap<u32, u32>,
    /// Invitee guid low -> guild id.
    player_guild_invite: HashMap<u32, u32>,
    /// Guild id sequence.
    next_guild_id: u32,
    /// Live guild charter petitions (`GuildMgr`
    /// petition map).
    petitions: PetitionService,
    /// Live GM tickets.
    tickets: TicketService,
    /// Account mail-spam ledger.
    mail_spam: MailSpamLedger,
    /// Live trades by owner guid low.
    trades: HashMap<u32, crate::trade::TradeData>,
    /// DBC house id -> auction object index.
    auction_house_map: HashMap<u32, usize>,
    /// Live auctions per house object, by auction id.
    auction_houses: Vec<std::collections::BTreeMap<u32, crate::auction::AuctionEntry>>,
    /// Auctioned item rows by item guid.
    auction_items: HashMap<u32, mangos_db::character_load::ItemInstanceRow>,
    /// Auction id sequence.
    next_auction_id: u32,
    /// GM command table + RBAC.
    commands: crate::commands::CommandTable,
    /// Headless bot players by guid low.
    bots: HashMap<u32, BotState>,
    /// Bot session id -> guid low.
    bot_sessions: HashMap<SessionId, u32>,
    /// Explicit `.partyrole` assignments by guid low.
    player_roles: HashMap<u32, mangos_bots::BotRole>,
    /// Party formations by leader.
    formations: mangos_bots::FormationManager,
    /// Ambient bot chat.
    bot_chat: mangos_bots::chat::ChatCore,
    /// Whisper bot services.
    bot_services: mangos_bots::services::ServiceCore,
    /// World-presence director.
    bot_director: mangos_bots::director::DirectorCore,
    /// Random-bot population.
    bot_population: mangos_bots::population::PopulationCore,
    /// Population logins queued at spawn.
    pending_bot_logins: Vec<u32>,
    /// `.partybot load` attachments awaiting the
    /// bot's world entry: (bot, leader).
    pending_party_attach: Vec<(u32, u32)>,
    /// Guild bot roster/presence.
    guild_bots: mangos_bots::guild_bots::GuildBotCore,
    /// Auction house bot.
    ah_bot: mangos_bots::ah_bot::AhBotCore,
    /// Resolved AH bot house (entry + house index).
    ah_bot_house: Option<(mangos_world_data::auction_house::AuctionHouseEntry, usize)>,
    /// Raid-assembly attachments awaiting world
    /// entry: (bot, leader, roster role).
    pending_raid_attach: Vec<(u32, u32, mangos_bots::BotRole)>,
    /// One-shot guild-bot bootstrap (personalities
    /// + guild population) ran.
    guild_bots_bootstrapped: bool,
    /// Bot session id sequence (kept far from the
    /// socket session counter range).
    next_bot_session: u64,
}

/// Auction boot state (house placement of loaded auctions).
#[allow(clippy::type_complexity)]
fn build_auction_state(
    deps: &mut WorldDeps,
    config: &ServerConfig,
) -> (
    HashMap<u32, usize>,
    Vec<std::collections::BTreeMap<u32, crate::auction::AuctionEntry>>,
    HashMap<u32, mangos_db::character_load::ItemInstanceRow>,
    u32,
) {
    let initial_auctions = std::mem::take(&mut deps.initial_auctions);
    let (house_map, house_count) = crate::auction::build_house_map(
        &deps.world_stores.auction_houses,
        config.allow_two_side_interaction_auction,
        config.unlinked_auction_houses,
        config.wow_patch,
    );
    let mut houses: Vec<std::collections::BTreeMap<u32, crate::auction::AuctionEntry>> = (0
        ..house_count.max(1))
        .map(|_| std::collections::BTreeMap::default())
        .collect();
    let accounts: HashMap<u32, u32> = initial_auctions.owner_accounts.iter().copied().collect();
    for stored in &initial_auctions.auctions {
        let Some(house) = deps.world_stores.auction_houses.get(stored.house_id) else {
            continue;
        };
        let Some(&index) = house_map.get(&stored.house_id) else {
            continue;
        };
        let entry = crate::auction::AuctionEntry::from_stored(
            stored,
            house,
            accounts.get(&stored.id).copied().unwrap_or(0),
        );
        houses[index].insert(entry.id, entry);
    }
    let items = initial_auctions
        .items
        .into_iter()
        .map(|item| (item.item_guid, item))
        .collect();
    (
        house_map,
        houses,
        items,
        initial_auctions.next_auction_id.max(1),
    )
}

/// Spawn the world actor task. Dropping every sender ends it.
fn guild_bot_roster(
    rows: Vec<mangos_db::guild_bots::GuildBotRosterRow>,
) -> Vec<mangos_bots::guild_bots::GuildBotInfo> {
    use mangos_bots::guild_bots::{GearTier, GuildBotInfo, GuildBotRole};
    rows.into_iter()
        .map(|row| GuildBotInfo {
            guid: row.guid,
            name: row.name,
            race: row.race,
            class_id: row.class,
            spec: row.spec,
            role: match row.role.as_str() {
                "tank" => GuildBotRole::Tank,
                "healer" => GuildBotRole::Healer,
                _ => GuildBotRole::Dps,
            },
            raid_assigned: row.raid_assigned,
            active: row.active,
            gear_score: row.gear_score,
            gear_tier: match row.gear_tier.as_str() {
                "fresh_60" => GearTier::Fresh60,
                "pre_raid_bis" => GearTier::PreRaidBis,
                _ => GearTier::DungeonGeared,
            },
            has_loot_upgrades: false,
            online: false,
            personality: mangos_bots::guild_bots::personality_from_str(&row.personality),
        })
        .collect()
}

fn guild_bot_weights(
    rows: Vec<(mangos_db::guild_bots::GuildBotWeightsRow, String)>,
) -> Vec<(u8, String, mangos_bots::guild_bots::SpecWeights)> {
    use mangos_bots::guild_bots::SpecWeights;
    rows.into_iter()
        .map(|(row, spec)| {
            let w = row.weights;
            (
                row.class,
                spec,
                SpecWeights {
                    stamina: w[0],
                    strength: w[1],
                    agility: w[2],
                    intellect: w[3],
                    spirit: w[4],
                    attack_power: w[5],
                    spell_power: w[6],
                    healing_power: w[7],
                    hit_rating: w[8],
                    crit_rating: w[9],
                    defense: w[10],
                    dodge: w[11],
                    parry: w[12],
                    block: w[13],
                    mp5: w[14],
                },
            )
        })
        .collect()
}

fn guild_bot_core(
    config: &ServerConfig,
    deps: &mut WorldDeps,
    log: &Log,
) -> mangos_bots::guild_bots::GuildBotCore {
    let loaded = std::mem::take(&mut deps.initial_guild_bots);
    if !config.guild_bot.enabled {
        return mangos_bots::guild_bots::GuildBotCore::load(
            config.guild_bot.clone(),
            Vec::new(),
            Vec::new(),
            0,
        );
    }
    let guild_id = if let Some(id) = loaded.bot_guild_id {
        log.out(
            Level::Minimal,
            &format!("[GuildBotMgr] Bots already in guild {id}."),
        );
        id
    } else if let Some(id) = loaded.player_guild_id {
        log.out(
            Level::Minimal,
            &format!("[GuildBotMgr] Found player guild {id}. Adding bots..."),
        );
        id
    } else {
        log.out(
            Level::Minimal,
            "[GuildBotMgr] No player guild found. Bots will join when a player creates a guild.",
        );
        0
    };
    let core = mangos_bots::guild_bots::GuildBotCore::load(
        config.guild_bot.clone(),
        guild_bot_roster(loaded.roster),
        guild_bot_weights(loaded.weights),
        guild_id,
    );
    if core.roster().is_empty() {
        log.out(
            Level::Error,
            "[GuildBotMgr] No guild bots found in guild_bot_roster!",
        );
    }
    log.out(
        Level::Minimal,
        &format!(
            "[GuildBotMgr] Loaded {} guild bots, {} spec weight entries. Presence: {} (peak={}, offpeak={}, tz={})",
            core.roster().len(),
            core.weights_count(),
            if core.config.presence_enabled { "ON" } else { "OFF" },
            core.config.presence_peak_count,
            core.config.presence_off_peak_count,
            core.config.presence_timezone_offset,
        ),
    );
    core
}

fn ah_bot_core(
    config: &ServerConfig,
    deps: &mut WorldDeps,
    auction_house_map: &HashMap<u32, usize>,
    log: &Log,
) -> (
    mangos_bots::ah_bot::AhBotCore,
    Option<(mangos_world_data::auction_house::AuctionHouseEntry, usize)>,
) {
    let initial = std::mem::take(&mut deps.initial_ah_bot);
    log.out(
        Level::Minimal,
        &format!(">> Loaded {} AuctionHouseBot items", initial.items.len()),
    );
    // `GetAuctionHouseEntry(ahfid)`: faction template
    // id -> house id -> DBC row.
    let house_id = crate::auction::house_id_for_faction_template(config.ah_bot.ah_fid);
    let house = deps
        .world_stores
        .auction_houses
        .entries
        .iter()
        .find(|entry| entry.house_id == house_id)
        .copied();
    let resolved = if let Some(entry) = house {
        auction_house_map
            .get(&entry.house_id)
            .map(|index| (entry, *index))
    } else {
        log.out(
            Level::Minimal,
            &format!(
                "AHBot::Load() : No auction house for faction {}.",
                config.ah_bot.ah_fid
            ),
        );
        None
    };
    let items: Vec<mangos_bots::ah_bot::AhBotEntry> = initial
        .items
        .into_iter()
        .map(|row| mangos_bots::ah_bot::AhBotEntry {
            item: row.item,
            min_stack: row.min_stack,
            max_stack: row.max_stack,
            bid: row.bid,
            buyout: row.buyout,
            weight: row.weight,
            category: mangos_bots::ah_bot::parse_category(&row.category),
            price_variance_pct: row.price_variance_pct,
        })
        .collect();
    let sellers: Vec<mangos_bots::ah_bot::SellerIdentity> = initial
        .sellers
        .into_iter()
        .map(|(guid, name)| mangos_bots::ah_bot::SellerIdentity {
            character_guid: guid,
            name,
            seller_type: mangos_bots::ah_bot::SellerType::Casual,
        })
        .collect();
    let core = mangos_bots::ah_bot::AhBotCore::load(
        config.ah_bot.clone(),
        items,
        sellers,
        initial.last_refresh_s,
        resolved.is_some(),
    );
    for (name, count, weight) in core.category_stats() {
        log.out(
            Level::Minimal,
            &format!("AHBot: Category '{name}' has {count} items, total weight {weight:.1}"),
        );
    }
    log.out(
        Level::Minimal,
        &format!("AHBot: {} seller identities loaded.", core.seller_count()),
    );
    (core, resolved)
}

fn bot_spawn_cores(
    config: &ServerConfig,
    deps: &mut WorldDeps,
    log: &Log,
) -> (
    mangos_bots::chat::ChatCore,
    mangos_bots::services::ServiceCore,
    mangos_bots::director::DirectorCore,
    mangos_bots::population::PopulationCore,
    Vec<u32>,
    mangos_bots::guild_bots::GuildBotCore,
) {
    let (chat, services) = bot_cores(config);
    let (director, population, pending) = bot_population_cores(config, deps, log);
    let guild = guild_bot_core(config, deps, log);
    (chat, services, director, population, pending, guild)
}

fn bot_population_cores(
    config: &ServerConfig,
    deps: &mut WorldDeps,
    log: &Log,
) -> (
    mangos_bots::director::DirectorCore,
    mangos_bots::population::PopulationCore,
    Vec<u32>,
) {
    use mangos_spells::SpellRng as _;
    let rows = std::mem::take(&mut deps.initial_playerbots);
    let total = rows.len();
    let mut population = mangos_bots::population::PopulationCore::load(
        config.bot_population.clone(),
        rows.into_iter()
            .map(|row| (row.char_guid, row.chance, row.ai))
            .collect(),
    );
    if total == 0 {
        log.out(Level::Minimal, "Table `playerbot` is empty.");
    } else {
        log.out(Level::Minimal, &format!("{total} bots loaded"));
    }
    if population.config.debug {
        log.out(
            Level::Minimal,
            &format!(
                "[PlayerBotMgr] Between {} and {} bots online",
                population.config.min_bots, population.config.max_bots
            ),
        );
    }
    let mut rng = WorldRng::from_entropy();
    let mut pick = |lo: u32, hi: u32| {
        #[allow(clippy::cast_possible_wrap, clippy::cast_sign_loss)]
        {
            rng.irand(lo as i32, hi as i32) as u32
        }
    };
    let pending = population
        .initial_bots(&mut pick)
        .into_iter()
        .filter_map(|action| match action {
            mangos_bots::population::PopulationAction::Login(guid) => Some(guid),
            mangos_bots::population::PopulationAction::Logout(_) => None,
        })
        .collect();
    (
        mangos_bots::director::DirectorCore::new(
            config.bot_director_enable,
            u64::from(config.bot_director_interval_ms),
        ),
        population,
        pending,
    )
}

fn bot_cores(
    config: &ServerConfig,
) -> (
    mangos_bots::chat::ChatCore,
    mangos_bots::services::ServiceCore,
) {
    (
        mangos_bots::chat::ChatCore::new(config.bot_chat.clone()),
        mangos_bots::services::ServiceCore::new(
            config.bot_service_enable,
            config.bot_service_buy_budget_gold,
        ),
    )
}

// World-literal construction; length is fields, not logic.
#[allow(clippy::too_many_lines)]
pub fn spawn_world(
    config: ServerConfig,
    log: Arc<Log>,
    strings: MangosStrings,
    deps: WorldDeps,
) -> (mpsc::Sender<WorldMessage>, JoinHandle<()>, Arc<WorldHealth>) {
    let (tx, rx) = mpsc::channel(WORLD_CHANNEL_CAPACITY);
    let health = Arc::new(WorldHealth::new());
    let channels_alliance = ChannelMgr::new_with_defaults(&deps.world_stores.chat_channels);
    let channels_horde = ChannelMgr::new_with_defaults(&deps.world_stores.chat_channels);
    let mut deps = deps;
    let initial_groups = std::mem::take(&mut deps.initial_groups);
    let mut groups: HashMap<u64, Group> = HashMap::new();
    let mut group_by_db_id: HashMap<u32, u64> = HashMap::new();
    let mut player_group: HashMap<u32, u64> = HashMap::new();
    let mut next_group_key: u64 = 1;
    for (stored, leader_name, members) in &initial_groups.groups {
        let key = next_group_key;
        next_group_key += 1;
        for member in members {
            player_group.insert(member.member_low, key);
        }
        group_by_db_id.insert(stored.group_id, key);
        groups.insert(
            key,
            Group::from_stored(stored, leader_name.clone(), members),
        );
    }
    let next_group_db_id = initial_groups.next_group_id.max(1);
    let initial_guilds = std::mem::take(&mut deps.initial_guilds);
    let mut guilds: HashMap<u32, Guild> = HashMap::new();
    let mut player_guild: HashMap<u32, u32> = HashMap::new();
    {
        let boot_rank_names = default_guild_rank_names(&strings, 0);
        for loaded in &initial_guilds.guilds {
            let (live, fx) = Guild::from_stored(loaded, &boot_rank_names);
            for write in fx.writes {
                if let Err(e) = deps.guild.apply_guild_write(write) {
                    log.out(Level::Error, &format!("guild boot write failed: {e}"));
                }
            }
            if let Some(guild) = live {
                for low in guild.members().keys() {
                    player_guild.insert(*low, guild.id());
                }
                guilds.insert(guild.id(), guild);
            }
        }
    }
    let next_guild_id = initial_guilds.next_guild_id.max(1);
    let initial_petitions = std::mem::take(&mut deps.initial_petitions);
    let petitions = PetitionService::from_loaded(&initial_petitions);
    let initial_tickets = std::mem::take(&mut deps.initial_tickets);
    let tickets =
        TicketService::from_loaded(&initial_tickets, config.gm_tickets_enable, unix_now());
    let (auction_house_map, auction_houses, auction_items, next_auction_id) =
        build_auction_state(&mut deps, &config);
    let (ah_bot_core, ah_bot_house) = ah_bot_core(&config, &mut deps, &auction_house_map, &log);
    let commands = std::mem::take(&mut deps.initial_commands);
    let (
        bot_chat_core,
        bot_service_core,
        bot_director_core,
        bot_population_core,
        pending_bot_logins,
        guild_bot_core,
    ) = bot_spawn_cores(&config, &mut deps, &log);
    let instances = InstanceRuntime::from_loaded(&deps.initial_instances);
    let honor_week_begin = deps.initial_honor_week_begin;
    let honor_next_day = deps.initial_honor_next_day;
    let shutdown_events: HashSet<u16> = deps.initial_shutdown_events.iter().copied().collect();
    let mut world = World {
        config,
        log,
        strings,
        deps,
        channels_alliance,
        channels_horde,
        groups,
        group_by_db_id,
        player_group,
        player_group_invite: HashMap::new(),
        lfg_queue: HashMap::new(),
        lfg_group_queue: HashMap::new(),
        next_group_key,
        next_group_db_id,
        honor_week_begin,
        honor_next_day,
        honor_marker_set: false,
        honor_last_check: None,
        game_events_active: HashSet::new(),
        game_events_initialized: false,
        game_events_shutdown: shutdown_events,
        game_events_next_check: None,
        wnl_spawn_index: None,
        wnl_np_cache: HashMap::new(),
        wnl_lg_windows: HashMap::new(),
        wnl_vg_last: HashMap::new(),
        wnl_vg_victims: HashMap::new(),
        wnl_vg_ticks: 0,
        wnl_vs_last: HashMap::new(),
        wnl_vs_ticks: 0,
        wnl_ac_firsts: None,
        wnl_ac_inspect: HashMap::new(),
        wnl_ac_progress_at: HashMap::new(),
        wnl_ac_pending: HashMap::new(),
        wnl_rs_last: HashMap::new(),
        roll_rng: WorldRng::from_entropy(),
        guilds,
        player_guild,
        player_guild_invite: HashMap::new(),
        next_guild_id,
        petitions,
        tickets,
        mail_spam: MailSpamLedger::default(),
        trades: HashMap::new(),
        auction_house_map,
        auction_houses,
        auction_items,
        next_auction_id,
        commands,
        bots: HashMap::new(),
        bot_sessions: HashMap::new(),
        player_roles: HashMap::new(),
        formations: mangos_bots::FormationManager::new(),
        bot_chat: bot_chat_core,
        bot_services: bot_service_core,
        bot_director: bot_director_core,
        bot_population: bot_population_core,
        pending_bot_logins,
        pending_party_attach: Vec::new(),
        guild_bots: guild_bot_core,
        ah_bot: ah_bot_core,
        ah_bot_house,
        pending_raid_attach: Vec::new(),
        guild_bots_bootstrapped: false,
        next_bot_session: 1 << 62,
        maps: HashMap::new(),
        pending_corpses: Vec::new(),
        corpse_guid_seed: 0,
        corpse_seeded_maps: HashSet::new(),
        instances,
        player_original_group: HashMap::new(),
        bg_manager: battleground::BgManager::default(),
        pending_teleports: HashMap::new(),
        area_trigger_cooldowns: HashMap::new(),
        player_map: HashMap::new(),
        player_session: HashMap::new(),
        started: Instant::now(),
        last_tick: Instant::now(),
        sessions: HashMap::new(),
        by_account: HashMap::new(),
        login_queue: VecDeque::new(),
        last_logout: HashMap::new(),
        self_tx: None,
        health: Arc::clone(&health),
    };
    world.self_tx = Some(tx.clone());
    let handle = tokio::spawn(world.run(rx));
    (tx, handle, health)
}

/// `Map::SendDefenseMessage` packet body.
fn build_defense_message_packet(zone_id: u32, text: &str) -> WorldPacket {
    let mut writer = PacketWriter::new();
    writer.write_u32_le(zone_id);
    writer.write_u32_le(text.len() as u32 + 1);
    writer.write_cstring(text);
    WorldPacket::with_body(opcode_id::SMSG_DEFENSE_MESSAGE, writer.into_vec())
}

impl World {
    fn handle(&mut self, message: WorldMessage) {
        match message {
            WorldMessage::AddSession { id, init, control } => {
                let account_id = init.auth.account_id;
                if let Some(old_id) = self.by_account.get(&account_id).copied() {
                    if old_id != id {
                        self.disconnect(old_id);
                    }
                }
                self.by_account.insert(account_id, id);
                self.sessions.insert(
                    id,
                    SessionEntry {
                        account_id,
                        auth: init.auth,
                        remote_ip: init.remote_ip,
                        created: Instant::now(),
                        latency: 0,
                        core: SessionCore::new(),
                        queue: VecDeque::new(),
                        control,
                        account_data: init.account_data,
                        tutorials: init.tutorials,
                        tutorial_state: init.tutorial_state,
                        characters_count: 10, // C++ session default
                        character_max_level: 0,
                        in_queue: false,
                        player_loading: false,
                        loading_guid: None,
                        player_guid: None,
                        played_last_tick: Instant::now(),
                        played_level: 0,
                        gossip_menu: None,
                        client_mover_guid: None,
                        move_reject_until_ms: 0,
                        anticheat: crate::anticheat::MovementAnticheat::default(),
                        anticheat_last_ms: 0,
                        next_player_save: None,
                        cached_zone: 0,
                        character_load: None,
                        chat_tag: 0,
                        afk_msg: String::new(),
                        dnd_msg: String::new(),
                        accept_whispers: false,
                        allowed_whisperers: HashSet::new(),
                        mail_tracker: crate::mail::MailTracker::default(),
                        wnl: crate::wnl::WnlState::new(),
                    },
                );
                self.admit(id);
                self.health.set_active_sessions(self.sessions.len());
            }
            WorldMessage::Packet { id, packet } => {
                if let Some(entry) = self.sessions.get_mut(&id) {
                    entry.queue.push_back(packet);
                }
            }
            WorldMessage::SetLatency { id, latency } => {
                if let Some(entry) = self.sessions.get_mut(&id) {
                    entry.latency = latency;
                    let _ = entry.latency; // stored like C++; consumers later
                }
            }
            WorldMessage::RemoveSession { id } => {
                self.remove(id);
                self.promote_from_queue();
                self.health.set_active_sessions(self.sessions.len());
            }
            WorldMessage::CharEnumReady { account_id, rows } => {
                self.on_char_enum_ready(account_id, rows);
            }
            WorldMessage::PlayerLoginReady { id, guid_low, load } => {
                self.on_player_login_ready(id, guid_low, load);
            }
            WorldMessage::NameQueryReady { id, guid_low, row } => {
                self.on_name_query_ready(id, guid_low, row);
            }
        }
    }

    fn remove(&mut self, id: SessionId) {
        if self.pending_teleports.contains_key(&id) {
            self.save_pending_player(id, true);
        }
        self.pending_teleports.remove(&id);
        self.wnl_lg_windows.remove(&id);
        self.wnl_ac_inspect.remove(&id);
        if let Some(low) = self.sessions.get(&id).and_then(|entry| entry.player_guid) {
            self.wnl_vs_last.retain(|(caster, _), _| *caster != low);
        }
        if let Some(bot_low) = self.bot_sessions.remove(&id) {
            self.bots.remove(&bot_low);
        }
        if let Some(entry) = self.sessions.remove(&id) {
            if let Some(guid_low) = entry.player_guid {
                self.player_guild_invite.remove(&guid_low);
                // `LogoutPlayer` guild arm: refresh the
                // offline roster stats, stamp logout time,
                // and broadcast signed-off while the player
                // is still in the map. Membership persists.
                if let Some(guild_id) = self.player_guild.get(&guid_low).copied() {
                    let stats = self
                        .guilds
                        .get(&guild_id)
                        .and_then(|guild| self.guild_roster_online(guild).get(&guid_low).copied());
                    if let (Some(stats), Some(guild)) = (stats, self.guilds.get_mut(&guild_id)) {
                        guild.note_logout(&stats, guid_low, unix_now());
                    }
                    if let Some((player_name, _)) = self.player_name_race_of(guid_low)
                        && let Some(guild) = self.guilds.get(&guild_id)
                    {
                        let fx = guild.broadcast_event(
                            guild_event::SIGNED_OFF,
                            Some(guid_low),
                            &[&player_name],
                        );
                        self.apply_guild_fx(fx);
                    }
                }
                // Channel cleanup: silent leave everywhere (both faction
                // managers cover the GM opposite-faction join), then map
                // removal.
                let outs = self.channels_alliance.cleanup_player(guid_low);
                self.deliver_channel_outs(outs);
                let outs = self.channels_horde.cleanup_player(guid_low);
                self.deliver_channel_outs(outs);
                // Logout: pending invites die with the session; membership
                // persists offline and the group sees a status update once
                // the player is out of the map (the status then reads
                // offline).
                self.uninvite_from_group(guid_low);
                self.leave_map(guid_low);
                if let Some(key) = self.player_group.get(&guid_low).copied() {
                    self.group_send_update(key);
                }
            }
            if self.by_account.get(&entry.account_id) == Some(&id) {
                self.by_account.remove(&entry.account_id);
            }
            self.login_queue.retain(|queued| *queued != id);
            self.last_logout.insert(entry.account_id, Instant::now());
        }
    }

    /// Sessions holding a world slot (not waiting in queue).
    fn admitted_count(&self) -> usize {
        self.sessions.values().filter(|e| !e.in_queue).count()
    }

    fn player_amount_limit(&self) -> u32 {
        if self.config.player_limit > 0 {
            self.config.player_limit as u32
        } else {
            0
        }
    }

    /// Billing flags for trial-restricted sessions.
    fn billing_flags(&self, entry: &SessionEntry) -> u8 {
        if !entry.auth.verified_email
            && entry.auth.security == security::PLAYER
            && self.config.restrict_unverified_accounts
        {
            BILLING_FLAG_TRIAL | BILLING_FLAG_RESTRICTED
        } else {
            0
        }
    }

    /// Whether the session skips the login queue: staff, or a recent
    /// logout inside the grace period.
    fn can_skip_queue(&self, entry: &SessionEntry) -> bool {
        if entry.auth.security > security::PLAYER {
            return true;
        }
        let grace = self.config.login_queue_grace_secs;
        if grace == 0 {
            return false;
        }
        self.last_logout.get(&entry.account_id).is_some_and(|at| {
            Instant::now().saturating_duration_since(*at) < Duration::from_secs(u64::from(grace))
        })
    }

    /// Auth-wait-queue long forms: code + billing fields (+ position).
    fn auth_response_long(
        &self,
        entry: &SessionEntry,
        code: u8,
        position: Option<u32>,
    ) -> WorldPacket {
        let mut writer = PacketWriter::new();
        writer.write_u8(code);
        writer.write_u32_le(0);
        writer.write_u8(self.billing_flags(entry));
        writer.write_u32_le(0);
        if let Some(position) = position {
            writer.write_u32_le(position);
        }
        let mut packet = WorldPacket::new(opcode::SMSG_AUTH_RESPONSE);
        packet.take_writer(writer);
        packet
    }

    /// Admission: queue when the player limit is full, else `AUTH_OK`
    /// plus the population publish.
    fn admit(&mut self, id: SessionId) {
        let limit = self.player_amount_limit();
        let others = self.admitted_count().saturating_sub(1);
        let must_queue = limit > 0
            && others as u32 >= limit
            && !self
                .sessions
                .get(&id)
                .is_some_and(|e| self.can_skip_queue(e));

        if must_queue {
            if let Some(entry) = self.sessions.get_mut(&id) {
                entry.in_queue = true;
                entry.core.set_in_queue(true);
            }
            self.login_queue.push_back(id);
            let position = self.login_queue.len() as u32;
            let packet = self
                .sessions
                .get(&id)
                .map(|e| self.auth_response_long(e, auth_response::WAIT_QUEUE, Some(position)));
            if let Some(packet) = packet {
                let alive = self
                    .sessions
                    .get(&id)
                    .is_some_and(|e| send_packet(e, packet));
                if !alive {
                    self.disconnect(id);
                }
            }
            return;
        }

        let packet = self
            .sessions
            .get(&id)
            .map(|e| self.auth_response_long(e, auth_response::OK, None));
        if let Some(packet) = packet {
            let alive = self
                .sessions
                .get(&id)
                .is_some_and(|e| send_packet(e, packet));
            if !alive {
                self.disconnect(id);
                return;
            }
        }
        if limit > 0 {
            #[allow(clippy::cast_precision_loss)]
            let population = self.admitted_count() as f32 / limit as f32 * 2.0;
            if let Err(e) = self
                .deps
                .realm_publisher
                .set_realm_population(self.config.realm_id, population)
            {
                self.log
                    .out(Level::Error, &format!("population publish failed: {e}"));
            }
        }
    }

    /// Queue promotion after a departure: short `AUTH_OK`, idle clock
    /// reset, then short position updates for those still waiting.
    fn promote_from_queue(&mut self) {
        let limit = self.player_amount_limit();
        let mut promoted = false;
        while limit == 0 || (self.admitted_count() as u32) < limit {
            let Some(next) = self.login_queue.pop_front() else {
                break;
            };
            let Some(entry) = self.sessions.get_mut(&next) else {
                continue;
            };
            entry.in_queue = false;
            entry.core.set_in_queue(false);
            entry.created = Instant::now();
            promoted = true;
            let packet = WorldPacket::with_body(opcode::SMSG_AUTH_RESPONSE, [auth_response::OK]);
            if !send_packet(entry, packet) {
                self.disconnect(next);
            }
        }
        if promoted {
            let waiting: Vec<SessionId> = self.login_queue.iter().copied().collect();
            for (index, queued) in waiting.iter().enumerate() {
                let mut writer = PacketWriter::new();
                writer.write_u8(auth_response::WAIT_QUEUE);
                writer.write_u32_le(index as u32 + 1);
                let mut packet = WorldPacket::new(opcode::SMSG_AUTH_RESPONSE);
                packet.take_writer(writer);
                if let Some(entry) = self.sessions.get(queued)
                    && !send_packet(entry, packet)
                {
                    self.disconnect(*queued);
                }
            }
        }
    }

    /// Fire the async enum query: one blocking job, result back as a
    /// message.
    fn start_char_enum(&self, account_id: u32) {
        let Some(tx) = self.self_tx.clone() else {
            return;
        };
        let queries = Arc::clone(&self.deps.char_queries);
        tokio::task::spawn_blocking(move || {
            let rows = queries.char_enum(account_id);
            let _ = tx.blocking_send(WorldMessage::CharEnumReady { account_id, rows });
        });
    }

    /// Stage the persisted resurrectable corpses for per-map placement
    /// and seed the corpse guid counter.
    fn load_persisted_corpses(&mut self) {
        match self.deps.char_queries.load_corpses() {
            Ok(rows) => {
                self.log.out(
                    Level::Basic,
                    &format!("Loaded {} persisted corpses", rows.len()),
                );
                self.pending_corpses = rows;
            }
            Err(e) => self
                .log
                .out(Level::Error, &format!("corpse boot load failed: {e}")),
        }
        self.corpse_guid_seed = self.deps.char_queries.max_corpse_guid().unwrap_or(0);
    }

    /// First-touch placement of staged corpses into a freshly created map:
    /// seed the guid counter, build entities from the owner-appearance
    /// join, convert expired reclaimable corpses to bones.
    fn seed_map_corpses(&mut self, map_key: MapKey) {
        if !self.corpse_seeded_maps.insert(map_key) {
            return;
        }
        let seed = self.corpse_guid_seed;
        let now = unix_now();
        let mut place: Vec<mangos_entities::corpse::Corpse> = Vec::new();
        let mut expired_owners: Vec<u32> = Vec::new();
        self.pending_corpses.retain(|loaded| {
            if loaded.row.map != map_key.map_id || loaded.row.instance != map_key.instance_id {
                return true;
            }
            let row = &loaded.row;
            let infos = &self.deps.world_stores.player_infos;
            let display_id = infos
                .create_info(u32::from(loaded.race), u32::from(loaded.class))
                .map_or(0, |info| {
                    if loaded.gender == 1 {
                        info.display_id_f
                    } else {
                        info.display_id_m
                    }
                });
            let mut flags = mangos_entities::corpse::CORPSE_FLAG_UNK2;
            if loaded.character_flags & 0x0000_0400 != 0 {
                flags |= mangos_entities::corpse::CORPSE_FLAG_HIDE_HELM;
            }
            if loaded.character_flags & 0x0000_0800 != 0 {
                flags |= mangos_entities::corpse::CORPSE_FLAG_HIDE_CLOAK;
            }
            let mut items = [0u32; 19];
            if let Some(cache) = &loaded.equipment_cache {
                let tokens: Vec<u32> = cache
                    .split_whitespace()
                    .map(|t| t.parse().unwrap_or(0))
                    .collect();
                for (slot, item) in items.iter_mut().enumerate() {
                    let item_id = tokens.get(slot * 2).copied().unwrap_or(0);
                    if let Some(proto) = self.deps.world_stores.items.get(item_id) {
                        *item = proto.display_id | (u32::from(proto.inventory_type) << 24);
                    }
                }
            }
            let appearance = mangos_entities::corpse::CorpseAppearance {
                race: loaded.race,
                gender: loaded.gender,
                skin: loaded.skin,
                face: loaded.face,
                hair_style: loaded.hair_style,
                hair_color: loaded.hair_color,
                facial_hair: loaded.facial_hair,
                display_id,
                guild_id: loaded.guild_id,
                flags,
                items,
            };
            let corpse_type = if row.corpse_type == 2 {
                mangos_entities::corpse::CorpseType::ResurrectablePvP
            } else {
                mangos_entities::corpse::CorpseType::ResurrectablePvE
            };
            let corpse = mangos_entities::corpse::Corpse::create(
                row.guid,
                row.map,
                row.instance,
                player_guid(row.player_guid),
                corpse_type,
                mangos_movement::movement_info::Position::new(
                    row.position_x,
                    row.position_y,
                    row.position_z,
                    row.orientation,
                ),
                &appearance,
                row.time,
            );
            if row.time + 3 * 86_400 < now {
                expired_owners.push(row.player_guid);
                // A converted bones object is a newly created corpse, so
                // its one-hour bones lifetime starts now.
                let mut bones = corpse.to_bones();
                bones.ghost_time = now;
                place.push(bones);
            } else {
                place.push(corpse);
            }
            false
        });
        if let Some(map) = self.maps.get_mut(&map_key) {
            map.seed_corpse_counter(seed);
            for corpse in place {
                map.add_corpse(corpse);
            }
        }
        for player_low in expired_owners {
            if let Err(e) = self.deps.char_queries.delete_corpse(player_low) {
                self.log
                    .out(Level::Error, &format!("expired corpse delete failed: {e}"));
            }
        }
    }

    fn reply_packet(&mut self, id: SessionId, packet: WorldPacket) {
        let alive = self
            .sessions
            .get(&id)
            .is_some_and(|entry| send_packet(entry, packet));
        if !alive {
            self.disconnect(id);
        }
    }

    /// Account-data request handler: reads the data-type field, replies
    /// with the update packet.
    fn on_request_account_data(&mut self, id: SessionId, packet: &WorldPacket) {
        let mut reader = packet.reader();
        let Ok(data_type) = reader.read_u32_le() else {
            self.bad_packet(id, opcode_id::CMSG_REQUEST_ACCOUNT_DATA);
            return;
        };
        if data_type >= crate::account_data::NUM_ACCOUNT_DATA_TYPES as u32 {
            self.log.out(
                Level::Error,
                &format!(
                    "Client requested invalid account data type {data_type} in \
                     CMSG_REQUEST_ACCOUNT_DATA."
                ),
            );
            return;
        }
        let response = self
            .sessions
            .get(&id)
            .and_then(|entry| entry.account_data.build_update_packet(data_type));
        if let Some(packet) = response {
            self.reply_packet(id, packet);
        }
    }

    /// Tutorial-flag packet dispatch (`HandleTutorialFlagOpcode` /
    /// `HandleTutorialClearOpcode` / `HandleTutorialResetOpcode`).
    fn on_tutorial_packet(&mut self, id: SessionId, packet: &WorldPacket) {
        match packet.opcode() {
            opcode_id::CMSG_TUTORIAL_FLAG => {
                let mut reader = packet.reader();
                let Ok(flag) = reader.read_u32_le() else {
                    self.bad_packet(id, opcode_id::CMSG_TUTORIAL_FLAG);
                    return;
                };
                let Some((word, bit)) = tutorial_flag_slot(flag) else {
                    return;
                };
                if let Some(entry) = self.sessions.get_mut(&id) {
                    let value = entry.tutorials[word] | (1 << bit);
                    set_tutorial_int(&mut entry.tutorials, &mut entry.tutorial_state, word, value);
                }
            }
            opcode_id::CMSG_TUTORIAL_CLEAR => {
                if let Some(entry) = self.sessions.get_mut(&id) {
                    for word in 0..8 {
                        set_tutorial_int(
                            &mut entry.tutorials,
                            &mut entry.tutorial_state,
                            word,
                            0xFFFF_FFFF,
                        );
                    }
                }
            }
            opcode_id::CMSG_TUTORIAL_RESET => {
                if let Some(entry) = self.sessions.get_mut(&id) {
                    for word in 0..8 {
                        set_tutorial_int(&mut entry.tutorials, &mut entry.tutorial_state, word, 0);
                    }
                }
            }
            _ => {}
        }
    }

    /// Tutorial persistence for one session
    /// (`WorldSession::SaveTutorialsData`): INSERT for `New`, UPDATE
    /// for `Changed`, skip for `Unchanged`. Resets to `Unchanged`
    /// only on success; a failed save logs and keeps the dirty
    /// state (it never fails the character save).
    fn save_tutorials(&mut self, id: SessionId) {
        let Some((account_id, flags, is_new)) =
            self.sessions
                .get(&id)
                .and_then(|entry| match entry.tutorial_state {
                    TutorialState::Unchanged => None,
                    TutorialState::Changed => Some((entry.account_id, entry.tutorials, false)),
                    TutorialState::New => Some((entry.account_id, entry.tutorials, true)),
                })
        else {
            return;
        };
        match self
            .deps
            .character_saver
            .save_tutorials(account_id, flags, is_new)
        {
            Ok(()) => {
                if let Some(entry) = self.sessions.get_mut(&id) {
                    entry.tutorial_state = TutorialState::Unchanged;
                }
            }
            Err(e) => {
                self.log.out(
                    Level::Error,
                    &format!("tutorial save failed for account {account_id}: {e}"),
                );
            }
        }
    }

    fn alloc_group_key(&mut self) -> u64 {
        let key = self.next_group_key;
        self.next_group_key += 1;
        key
    }

    /// The session's entered character guid low.
    fn actor_low(&self, id: SessionId) -> Option<u32> {
        self.sessions.get(&id).and_then(|entry| entry.player_guid)
    }

    /// Online (name, race) for a guid low in a map.
    fn player_name_race_of(&self, guid_low: u32) -> Option<(String, u8)> {
        let map = self.maps.get(self.player_map.get(&guid_low)?)?;
        let player = map.player(player_guid(guid_low))?;
        Some((player.unit.world.name.clone(), player.unit.race()))
    }

    /// `GetGroupMemberStatus`: `None` when the player has
    /// no live session/player (offline).
    fn member_status_of(&self, guid_low: u32) -> Option<u8> {
        use mangos_protocol::update_field_table::offsets;
        let session_id = self.player_session.get(&guid_low).copied()?;
        let entry = self.sessions.get(&session_id)?;
        let map = self.maps.get(self.player_map.get(&guid_low)?)?;
        let player = map.player(player_guid(guid_low))?;
        let values = player.unit.world.object.values();
        let mut status = member_status::ONLINE;
        if values.get_u32(offsets::UNIT_FIELD_FLAGS) & 0x0000_1000 != 0 {
            status |= member_status::PVP;
        }
        if !player.unit.is_alive() {
            status |= member_status::DEAD;
        }
        let player_flags = values.get_u32(offsets::PLAYER_FLAGS);
        if player_flags & 0x0000_0010 != 0 {
            status |= member_status::GHOST;
        }
        if player_flags & mangos_entities::update::PLAYER_FLAGS_FFA_PVP != 0 {
            status |= member_status::PVP_FFA;
        }
        match entry.chat_tag {
            1 => status |= member_status::AFK,
            2 => status |= member_status::DND,
            _ => {}
        }
        Some(status)
    }

    /// Status snapshot for the given guid lows (online
    /// entries only), backing [`StatusView`] closures.
    fn group_statuses(&self, lows: &[u32]) -> HashMap<u32, u8> {
        lows.iter()
            .filter_map(|low| self.member_status_of(*low).map(|status| (*low, status)))
            .collect()
    }

    /// Statuses for every member and invitee of a group,
    /// plus any extra lows the operation touches.
    fn statuses_for_group(&self, key: u64, extra: &[u32]) -> HashMap<u32, u8> {
        let mut lows: Vec<u32> = extra.to_vec();
        if let Some(group) = self.groups.get(&key) {
            lows.extend(group.members().iter().map(|member| member.guid_low));
            lows.extend_from_slice(group.invitees());
        }
        self.group_statuses(&lows)
    }

    /// `UpdateGroupLeaderFlag`: bit 0x01 of `PLAYER_FLAGS`
    /// follows current group leadership (membership first
    /// — a leader invitee is not in a group yet).
    fn refresh_leader_flag(&mut self, guid_low: u32) {
        use mangos_protocol::update_field_table::offsets;
        const GROUP_LEADER: u32 = 0x0000_0001;
        let should_have = self
            .player_group
            .get(&guid_low)
            .and_then(|key| self.groups.get(key))
            .is_some_and(|group| group.is_leader(guid_low));
        let Some(map_key) = self.player_map.get(&guid_low).copied() else {
            return;
        };
        if let Some(player) = self
            .maps
            .get_mut(&map_key)
            .and_then(|map| map.player_mut(player_guid(guid_low)))
        {
            let values = player.unit.values();
            let current = values.get_u32(offsets::PLAYER_FLAGS);
            let next = if should_have {
                current | GROUP_LEADER
            } else {
                current & !GROUP_LEADER
            };
            values.set_u32(offsets::PLAYER_FLAGS, next);
        }
    }

    /// Delivers one group operation's DB writes, packets,
    /// and leader-flag refreshes. Indexes must already
    /// reflect the post-operation membership.
    fn apply_group_fx(&mut self, fx: GroupFx) {
        for write in fx.writes {
            if let Err(e) = self.deps.group.apply_group_write(write) {
                self.log
                    .out(Level::Error, &format!("group write failed: {e}"));
            }
        }
        for (guid_low, packet) in fx.sends {
            if let Some(session_id) = self.player_session.get(&guid_low).copied() {
                self.reply_packet(session_id, packet);
            }
        }
        for guid_low in fx.flag_refresh {
            self.refresh_leader_flag(guid_low);
        }
    }

    /// Syncs the actor's membership into the map entity's `group_id` (DB
    /// group id, the namespace materialize loads): map-local systems such
    /// as group kill XP read membership from the entity, which otherwise
    /// only reflects login-time state.
    /// Uncreated invite shells (`db_id == 0`) read as no group (no group
    /// exists until creation).
    fn sync_entity_group(&mut self, guid_low: u32) {
        let group = self
            .player_group
            .get(&guid_low)
            .and_then(|key| self.groups.get(key));
        let db_id = group.map(Group::db_id).filter(|id| *id != 0);
        let (method, threshold, master_low) = group.map_or((3, 2, 0), |g| {
            let master = ObjectGuid::from_raw(g.looter_raw());
            let master_low = if master.is_empty() {
                g.leader_low()
            } else {
                master.counter()
            };
            (g.loot_method(), g.loot_threshold(), master_low)
        });
        if let Some(&map_key) = self.player_map.get(&guid_low)
            && let Some(map) = self.maps.get_mut(&map_key)
            && let Some(player) = map.player_mut(player_guid(guid_low))
        {
            player.group_id = db_id;
            player.group_loot_method = method;
            player.group_loot_threshold = threshold;
            player.group_loot_master_low = master_low;
            // F4 mirrors the raid flag the kill-credit gate reads
            // (`Player.cpp:13921`; helper + field landed in F3).
            player.group_is_raid = group.is_some_and(Group::is_raid);
        }
    }

    /// Removes a group and every index pointing at it.
    fn destroy_group(&mut self, key: u64) {
        // Queued groups leave the meetingstone queue with the
        // group (`LFGQueue` group removal, F4).
        self.lfg_group_queue.remove(&key);
        let members: Vec<u32> = self
            .player_group
            .iter()
            .filter(|(_, k)| **k == key)
            .map(|(guid, _)| *guid)
            .collect();
        if let Some(group) = self.groups.remove(&key)
            && group.db_id() != 0
        {
            self.group_by_db_id.remove(&group.db_id());
        }
        self.player_group.retain(|_, k| *k != key);
        self.player_group_invite.retain(|_, k| *k != key);
        for guid in members {
            self.sync_entity_group(guid);
            self.guild_bot_removed_from_group(guid);
        }
    }

    /// Despawn the party bot on group removal; presence re-logins it later.
    fn guild_bot_removed_from_group(&mut self, guid_low: u32) {
        if !self.guild_bots.is_presence_bot(guid_low)
            || !self.bots.contains_key(&guid_low)
            || self
                .pending_raid_attach
                .iter()
                .any(|(b, _, _)| *b == guid_low)
        {
            return;
        }
        let name = self
            .guild_bots
            .bot_info(guid_low)
            .map(|info| info.name.clone())
            .unwrap_or_default();
        self.guild_bots.set_online(guid_low, false);
        self.logout_bot(guid_low);
        self.log.out(
            Level::Minimal,
            &format!("[GuildBotMgr] {name} removed from group, will rejoin via presence"),
        );
    }

    /// Drop the invite, and tear the group down when it is down to one
    /// member (created: silent disband; shell: all invites die).
    fn uninvite_from_group(&mut self, guid_low: u32) {
        let Some(key) = self.player_group_invite.remove(&guid_low) else {
            return;
        };
        let Some(group) = self.groups.get_mut(&key) else {
            return;
        };
        group.remove_invite(guid_low);
        if group.members_count() > 1 {
            return;
        }
        if group.is_created() {
            let statuses = self.statuses_for_group(key, &[]);
            let view = |low: u32| statuses.get(&low).copied();
            let fx = self
                .groups
                .get_mut(&key)
                .map(|group| group.disband(true, &view))
                .unwrap_or_default();
            self.destroy_group(key);
            self.apply_group_fx(fx);
        } else {
            self.destroy_group(key);
        }
    }

    /// Remove a member with leave semantics unless the caller is the rare
    /// kick path, destroying the group when the result drops to one (the
    /// disband branch returns 0).
    fn remove_from_group(&mut self, key: u64, guid_low: u32, method: u8) {
        let statuses = self.statuses_for_group(key, &[guid_low]);
        let view = |low: u32| statuses.get(&low).copied();
        let Some(group) = self.groups.get_mut(&key) else {
            return;
        };
        let (fx, _remaining, destroyed) = group.remove_member(guid_low, method, &view);
        if destroyed {
            self.destroy_group(key);
        } else {
            self.player_group.remove(&guid_low);
            self.sync_entity_group(guid_low);
        }
        self.apply_group_fx(fx);
        self.guild_bot_removed_from_group(guid_low);
    }

    /// Group update for the online-status hooks.
    fn group_send_update(&mut self, key: u64) {
        let statuses = self.statuses_for_group(key, &[]);
        let view = |low: u32| statuses.get(&low).copied();
        if let Some(group) = self.groups.get(&key) {
            let fx = group.send_update(&view);
            self.apply_group_fx(fx);
        }
    }

    /// `Player::CanUninviteFromGroup`.
    fn can_uninvite(&self, actor_low: u32, target_low: u32) -> u32 {
        let Some(group) = self
            .player_group
            .get(&actor_low)
            .and_then(|key| self.groups.get(key))
        else {
            return party_result::NOT_IN_GROUP;
        };
        if group.is_leader(target_low) {
            return party_result::NOT_LEADER;
        }
        if !group.is_leader(actor_low) && !group.is_assistant(actor_low) {
            return party_result::NOT_LEADER;
        }
        party_result::OK
    }

    fn send_party_result(&mut self, id: SessionId, operation: u32, member: &str, result: u32) {
        self.reply_packet(id, party_result_packet(operation, member, result));
    }

    /// `SendNotification(LANG_RESTRICTED_ACCOUNT)`.
    fn send_trial_notification(&mut self, id: SessionId) {
        let locale = self.sessions.get(&id).map_or(0, |entry| entry.auth.locale);
        let text = self.strings.get(184).map_or("", |entry| entry.text(locale));
        let mut writer = PacketWriter::new();
        writer.write_cstring(text);
        let mut packet = WorldPacket::new(opcode_id::SMSG_NOTIFICATION);
        packet.take_writer(writer);
        self.reply_packet(id, packet);
    }

    /// `HasTrialRestrictions` for a live session.
    fn has_trial_restrictions(&self, id: SessionId) -> bool {
        self.sessions
            .get(&id)
            .is_some_and(|entry| self.billing_flags(entry) != 0)
    }

    /// Applies one mail persistence intent.
    fn apply_mail_write(&mut self, write: MailWrite) {
        if let Err(e) = self.deps.mail.apply_mail_write(write) {
            self.log
                .out(Level::Error, &format!("mail write failed: {e}"));
        }
    }

    /// `WorldSession::SendMailResult` (plain form).
    fn send_mail_result(&mut self, id: SessionId, mail_id: u32, action: u32, error: u32) {
        self.reply_packet(id, mail_result_packet(mail_id, action, error, 0, 0, 0));
    }

    /// `CheckMailBox`: mailbox gameobject exists in
    /// the actor's map and is in interaction range
    /// (state/spawn gates join with general GO use).
    fn mailbox_ok(&self, actor_low: u32, mailbox_guid: ObjectGuid) -> bool {
        let Some(map) = self
            .player_map
            .get(&actor_low)
            .and_then(|map_id| self.maps.get(map_id))
        else {
            return false;
        };
        let Some(go) = map.gameobject(mailbox_guid) else {
            return false;
        };
        // GAMEOBJECT_TYPE_MAILBOX = 19.
        if go.info.go_type != 19 {
            return false;
        }
        let Some(player) = map.player(player_guid(actor_low)) else {
            return false;
        };
        let actor_pos = player.unit.world.position();
        let go_pos = go.world.position();
        let dx = actor_pos.x - go_pos.x;
        let dy = actor_pos.y - go_pos.y;
        let dz = actor_pos.z - go_pos.z;
        dx * dx + dy * dy + dz * dz <= 6.0 * 6.0
    }

    /// Mutable access to a live player's mail rows
    /// (the `MasterPlayer` mail list).
    fn with_mail_deferred<R>(
        &mut self,
        guid_low: u32,
        f: impl FnOnce(
            &mut Vec<mangos_db::character_load::MailRow>,
            &mut Vec<mangos_db::character_load::MailedItemRow>,
        ) -> R,
    ) -> Option<R> {
        let map_id = *self.player_map.get(&guid_low)?;
        let player = self
            .maps
            .get_mut(&map_id)?
            .player_mut(player_guid(guid_low))?;
        Some(f(
            &mut player.deferred.mails,
            &mut player.deferred.mailed_items,
        ))
    }

    /// Mail count for a live player (0 when not in a
    /// map).
    fn live_mail_count(&self, guid_low: u32) -> usize {
        self.player_map
            .get(&guid_low)
            .and_then(|map_id| self.maps.get(map_id))
            .and_then(|map| map.player(player_guid(guid_low)))
            .map_or(0, |player| player.deferred.mails.len())
    }

    /// Push a freshly sent mail into an online
    /// receiver's list + delivery notice
    /// (`SendMailTo` online arm).
    fn deliver_mail_online(
        &mut self,
        receiver_low: u32,
        mail: mangos_db::character_load::MailRow,
        item: Option<mangos_db::character_load::MailedItemRow>,
    ) {
        let deliver_time = mail.deliver_time;
        let inserted = self
            .with_mail_deferred(receiver_low, |mails, items| {
                mails.insert(0, mail);
                if let Some(item) = item {
                    items.push(item);
                }
            })
            .is_some();
        if !inserted {
            return;
        }
        if let Some(session_id) = self.player_session.get(&receiver_low).copied() {
            let now = unix_now_i64();
            let notify = self
                .sessions
                .get_mut(&session_id)
                .is_some_and(|entry| entry.mail_tracker.note_new_mail(deliver_time, now));
            if notify {
                self.reply_packet(session_id, received_mail_packet());
            }
        }
    }

    /// `MailDraft::SendMailTo` flattened: insert the
    /// mail (+ attachment row), then push to an
    /// online receiver. Returns the new mail id.
    fn send_mail_to(
        &mut self,
        sender_low: u32,
        receiver_low: u32,
        out: OutgoingMail,
        item: Option<&mangos_db::mail::StoredInventoryItem>,
    ) -> Option<u32> {
        let now = unix_now_i64();
        let (deliver_time, expire_time) = mail_times(now, out.cod, out.deliver_delay_secs);
        let new_mail = mangos_db::mail::NewMail {
            message_type: out.message_type,
            stationery: out.stationery,
            mail_template_id: out.mail_template_id,
            sender_low,
            receiver_low,
            subject: out.subject.clone(),
            item_text_id: out.item_text_id,
            expire_time,
            deliver_time,
            money: out.money,
            cod: out.cod,
            checked: out.checked,
            item: item.map(|item| (item.item_guid, item.item_id)),
        };
        let mail_id = match self.deps.mail.insert_mail(new_mail) {
            Ok(id) => id,
            Err(e) => {
                self.log
                    .out(Level::Error, &format!("mail insert failed: {e}"));
                return None;
            }
        };
        let row = mangos_db::character_load::MailRow {
            id: mail_id,
            message_type: out.message_type,
            sender_guid: sender_low,
            receiver_guid: receiver_low,
            subject: out.subject,
            item_text_id: out.item_text_id,
            expire_time,
            deliver_time,
            money: money_as_i32(out.money),
            cod: money_as_i32(out.cod),
            checked: out.checked as u8,
            stationery: out.stationery,
            mail_template_id: u32::from(out.mail_template_id),
            has_items: u8::from(item.is_some()),
        };
        let mailed_item = item.map(|item| mangos_db::character_load::MailedItemRow {
            mail_id,
            item: mangos_db::character_load::ItemInstanceRow {
                creator_guid: item.creator_guid,
                gift_creator_guid: item.gift_creator_guid,
                count: item.count,
                duration: item.duration,
                charges: item.charges.clone(),
                flags: item.flags,
                enchantments: item.enchantments.clone(),
                random_property_id: item.random_property_id,
                durability: item.durability,
                text: item.text,
                item_guid: item.item_guid,
                item_id: item.item_id,
                generated_loot: item.generated_loot,
            },
        });
        self.deliver_mail_online(receiver_low, row, mailed_item);
        Some(mail_id)
    }

    /// `WipeAllBotAuctions`.
    fn ah_bot_wipe(&mut self, house_index: usize) {
        let account_id = self.ah_bot.config.seller_account_id;
        let doomed: Vec<crate::auction::AuctionEntry> = self.auction_houses[house_index]
            .values()
            .filter(|entry| entry.owner_account == account_id || entry.owner == 0)
            .cloned()
            .collect();
        let count = doomed.len();
        for entry in doomed {
            if self.auction_items.remove(&entry.item_guid_low).is_some() {
                if let Err(e) = self.deps.ah_bot.delete_item_instance(entry.item_guid_low) {
                    self.log
                        .out(Level::Error, &format!("ahbot wipe item delete failed: {e}"));
                }
            }
            if let Err(e) = self.deps.auction.delete_auction(entry.id) {
                self.log.out(
                    Level::Error,
                    &format!("ahbot wipe auction delete failed: {e}"),
                );
            }
            self.auction_houses[house_index].remove(&entry.id);
        }
        self.log.out(
            Level::Minimal,
            &format!("AHBot: Wiped {count} bot-owned auctions."),
        );
    }

    /// `PopulateAuctions` + `AddItem`.
    fn ah_bot_populate(
        &mut self,
        house: mangos_world_data::auction_house::AuctionHouseEntry,
        house_index: usize,
        pick: &mut (dyn FnMut(u32, u32) -> u32 + '_),
    ) {
        let current = u32::try_from(self.auction_houses[house_index].len()).unwrap_or(u32::MAX);
        let plan = self.ah_bot.plan_populate(current, pick);
        let now = unix_now_i64();
        for listing in plan {
            let Some(proto) = self.deps.world_stores.item_prototypes.get(listing.item_id) else {
                self.log.out(
                    Level::Minimal,
                    &format!(
                        "AHBot::AddItem() : Item {} does not exist.",
                        listing.item_id
                    ),
                );
                continue;
            };
            let item_low = match self.deps.ah_bot.create_ahbot_item(
                listing.item_id,
                listing.stack_size,
                &proto.fresh_charges_text(),
            ) {
                Ok(guid) => guid,
                Err(e) => {
                    self.log.out(
                        Level::Minimal,
                        &format!(
                            "AHBot::AddItem() : Cannot create item {}. ({e})",
                            listing.item_id
                        ),
                    );
                    continue;
                }
            };
            let deposit = crate::auction::auction_deposit(
                &house,
                172_800,
                proto.sell_price,
                listing.stack_size,
                self.config.auction_deposit_min,
                self.config.rate_auction_deposit,
            );
            let entry = crate::auction::AuctionEntry {
                id: self.next_auction_id,
                item_guid_low: item_low,
                item_template: listing.item_id,
                owner: listing.seller_guid,
                owner_account: self.ah_bot.config.seller_account_id,
                start_bid: listing.bid,
                bid: 0,
                buyout: listing.buyout,
                locked_ip: String::new(),
                deposit_time: now,
                expire_time: now + 172_800,
                bidder: 0,
                deposit,
                house,
            };
            self.next_auction_id = self.next_auction_id.saturating_add(1);
            if let Err(e) = self.deps.auction.insert_auction(entry.to_stored()) {
                self.log
                    .out(Level::Error, &format!("ahbot auction insert failed: {e}"));
                continue;
            }
            self.auction_items.insert(
                item_low,
                mangos_db::character_load::ItemInstanceRow {
                    creator_guid: 0,
                    gift_creator_guid: 0,
                    count: listing.stack_size,
                    duration: 0,
                    charges: proto.fresh_charges_text(),
                    flags: 0,
                    enchantments: "0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0".to_owned(),
                    random_property_id: 0,
                    durability: 0,
                    text: 0,
                    item_guid: item_low,
                    item_id: listing.item_id,
                    generated_loot: 0,
                },
            );
            self.auction_houses[house_index].insert(entry.id, entry);
        }
    }

    /// `UpdateBotBuyers`.
    fn ah_bot_buyers(&mut self, house_index: usize, pick: &mut (dyn FnMut(u32, u32) -> u32 + '_)) {
        let candidates: Vec<mangos_bots::ah_bot::BuyerCandidate> = self.auction_houses[house_index]
            .values()
            .filter(|entry| entry.bidder == 0)
            .map(|entry| mangos_bots::ah_bot::BuyerCandidate {
                auction_id: entry.id,
                item_id: entry.item_template,
                stack_size: self
                    .auction_items
                    .get(&entry.item_guid_low)
                    .map_or(1, |item| item.count),
                buyout: entry.buyout,
                owner_guid: entry.owner,
            })
            .collect();
        let (bought, spent) = self.ah_bot.plan_buyer_purchases(candidates, pick);
        let buyer = self.ah_bot.random_seller_guid(pick);
        for auction_id in &bought {
            let Some(mut entry) = self.auction_houses[house_index].get(auction_id).cloned() else {
                continue;
            };
            entry.bidder = buyer;
            entry.bid = entry.buyout;
            self.send_auction_successful_mail(&entry);
            if self.auction_items.remove(&entry.item_guid_low).is_some() {
                if let Err(e) = self.deps.ah_bot.delete_item_instance(entry.item_guid_low) {
                    self.log.out(
                        Level::Error,
                        &format!("ahbot buyer item delete failed: {e}"),
                    );
                }
            }
            if let Err(e) = self.deps.auction.delete_auction(entry.id) {
                self.log.out(
                    Level::Error,
                    &format!("ahbot buyer auction delete failed: {e}"),
                );
            }
            self.auction_houses[house_index].remove(&entry.id);
        }
        if !bought.is_empty() {
            self.log.out(
                Level::Minimal,
                &format!(
                    "AHBot Buyer: Purchased {} player auctions (budget used: {}g {}s {}c).",
                    bought.len(),
                    spent / 10_000,
                    (spent % 10_000) / 100,
                    spent % 100
                ),
            );
        }
    }

    /// `HandleAHBotUpdateCommand`.
    fn command_ahbot_update(&mut self, id: SessionId) -> bool {
        self.update_ah_bot(true);
        self.send_sys_text(id, "[AHBot] Update finished.");
        true
    }

    /// `HandleAHBotReloadCommand`.
    fn command_ahbot_reload(&mut self, id: SessionId) -> bool {
        match self.deps.ah_bot.load_ah_bot(
            self.ah_bot.config.seller_account_id,
            self.ah_bot.config.seller_count,
        ) {
            Ok(initial) => {
                let entries: Vec<mangos_bots::ah_bot::AhBotEntry> = initial
                    .items
                    .into_iter()
                    .map(|row| mangos_bots::ah_bot::AhBotEntry {
                        item: row.item,
                        min_stack: row.min_stack,
                        max_stack: row.max_stack,
                        bid: row.bid,
                        buyout: row.buyout,
                        weight: row.weight,
                        category: mangos_bots::ah_bot::parse_category(&row.category),
                        price_variance_pct: row.price_variance_pct,
                    })
                    .collect();
                let identities: Vec<mangos_bots::ah_bot::SellerIdentity> = initial
                    .sellers
                    .into_iter()
                    .map(|(guid, name)| mangos_bots::ah_bot::SellerIdentity {
                        character_guid: guid,
                        name,
                        seller_type: mangos_bots::ah_bot::SellerType::Casual,
                    })
                    .collect();
                self.ah_bot = mangos_bots::ah_bot::AhBotCore::load(
                    self.config.ah_bot.clone(),
                    entries,
                    identities,
                    initial.last_refresh_s,
                    self.ah_bot_house.is_some(),
                );
            }
            Err(e) => {
                self.log
                    .out(Level::Error, &format!("ahbot reload load failed: {e}"));
            }
        }
        self.update_ah_bot(true);
        self.send_sys_text(id, "[AHBot] Reload finished.");
        true
    }

    /// Parses the shared `(mailbox guid, mail id)`
    /// packet head.
    fn mail_packet_head(packet: &WorldPacket) -> Option<(ObjectGuid, u32)> {
        let mut reader = packet.reader();
        let mailbox = ObjectGuid::from_wire_raw(reader.read_u64_le().ok()?);
        Some((mailbox, reader.read_u32_le().ok()?))
    }

    /// Per-container loot save projection for one map
    /// (`Item::SaveToDB` loot arms read the live item
    /// the same way; empty when the map is gone).
    fn map_item_loot_saves(
        &self,
        map_key: MapKey,
    ) -> std::collections::HashMap<u32, (mangos_db::character_save::LootSave, bool)> {
        self.maps
            .get(&map_key)
            .map(Map::item_loot_saves)
            .unwrap_or_default()
    }

    /// Live generated-loot check for the trade/mail/auction row guards: the
    /// map's unlooted window state when the owner is online, else the
    /// persisted bool (offline rows only carry the word).
    fn item_loot_blocks_trade(&self, owner_low: u32, item_low: u32, stored_generated: u8) -> bool {
        if let Some(map_key) = self.player_map.get(&owner_low).copied()
            && let Some(map) = self.maps.get(&map_key)
        {
            return map.item_has_generated_loot(item_low);
        }
        stored_generated != 0
    }

    /// Finds a mail's index in a live player's list, requiring it to be
    /// delivered by `now`.
    fn find_delivered_mail(
        mails: &[mangos_db::character_load::MailRow],
        mail_id: u32,
        now: i64,
    ) -> Option<usize> {
        mails
            .iter()
            .position(|mail| mail.id == mail_id && mail.deliver_time <= now)
    }

    /// Charge the COD sum and mail it to the sender
    /// (`HandleMailTakeItem` COD draft).
    fn send_cod_payment(
        &mut self,
        actor_low: u32,
        mail: &mangos_db::character_load::MailRow,
        cod: u32,
    ) {
        let sender_low = mail.sender_guid;
        let sender_exists = self.player_session.contains_key(&sender_low)
            || matches!(self.deps.mail.account_id_by_guid(sender_low), Ok(Some(_)));
        if sender_exists {
            let _ = self.send_mail_to(
                actor_low,
                sender_low,
                OutgoingMail {
                    subject: mail.subject.clone(),
                    item_text_id: 0,
                    mail_template_id: 0,
                    stationery: crate::mail::stationery::DEFAULT,
                    message_type: message_type::NORMAL,
                    money: cod,
                    cod: 0,
                    checked: check_mask::COD_PAYMENT,
                    deliver_delay_secs: 0,
                },
                None,
            );
        }
        self.modify_money(actor_low, -i64::from(cod));
    }

    /// The store + COD + completion half of
    /// `HandleMailTakeItem` (snapshot resolved).
    fn complete_mail_take_item(
        &mut self,
        id: SessionId,
        actor_low: u32,
        mail_id: u32,
        mail_snapshot: &mangos_db::character_load::MailRow,
        cod: u32,
        mailed: &mangos_db::character_load::MailedItemRow,
    ) {
        use response_result as err;
        let now = unix_now_i64();
        let item_low = mailed.item.item_guid;
        let item_id = mailed.item.item_id;
        let item_count = mailed.item.count;
        match self
            .deps
            .mail
            .store_mailed_item(actor_low, item_low, item_id)
        {
            Ok(true) => {}
            Ok(false) => {
                self.reply_packet(
                    id,
                    mail_result_packet(
                        mail_id,
                        response_type::ITEM_TAKEN,
                        err::EQUIP_ERROR,
                        50, // EQUIP_ERR_INVENTORY_FULL
                        0,
                        0,
                    ),
                );
                return;
            }
            Err(e) => {
                self.log
                    .out(Level::Error, &format!("mail item store failed: {e}"));
                self.reply_packet(
                    id,
                    mail_result_packet(
                        mail_id,
                        response_type::ITEM_TAKEN,
                        err::EQUIP_ERROR,
                        50,
                        0,
                        0,
                    ),
                );
                return;
            }
        }
        if cod > 0 {
            self.send_cod_payment(actor_low, mail_snapshot, cod);
        }
        self.apply_mail_write(MailWrite::DeleteMailItem {
            item_guid: item_low,
        });
        let update = self.with_mail_deferred(actor_low, |mails, items| {
            items.retain(|item| item.item.item_guid != item_low);
            let index = Self::find_delivered_mail(mails, mail_id, now)?;
            mails[index].cod = 0;
            Some(mail_update(&mails[index]))
        });
        if let Some(Some(update)) = update {
            self.apply_mail_write(MailWrite::Update(update));
        }
        self.reply_packet(
            id,
            mail_result_packet(
                mail_id,
                response_type::ITEM_TAKEN,
                err::OK,
                0,
                item_id,
                item_count,
            ),
        );
    }

    /// Whether any live guild already uses the name
    /// (`GuildMgr::GetGuildByName`).
    fn guild_name_taken(&self, name: &str) -> bool {
        self.guilds.values().any(|guild| guild.name() == name)
    }

    /// Member stats for a guild join, DB candidate
    /// first then live stats (`AddMember` data fill).
    fn member_stats_for(&self, guid_low: u32) -> Option<NewMemberStats> {
        match self.deps.guild.guild_candidate(guid_low) {
            Ok(Some(candidate)) => Some(NewMemberStats {
                guid_low,
                account_id: candidate.account_id,
                name: candidate.name,
                level: candidate.level,
                class: candidate.class,
                zone_id: candidate.zone_id,
            }),
            Ok(None) => self.guild_stats_of(guid_low),
            Err(e) => {
                self.log
                    .out(Level::Error, &format!("guild candidate read failed: {e}"));
                self.guild_stats_of(guid_low)
            }
        }
    }

    // ---- Questgiver runtime ----

    /// Money off the live entity.
    fn player_money(&self, actor_low: u32) -> Option<u32> {
        use mangos_protocol::update_field_table::offsets;
        let map = self.maps.get(self.player_map.get(&actor_low)?)?;
        let player = map.player(player_guid(actor_low))?;
        Some(
            player
                .unit
                .world
                .object
                .values()
                .get_u32(offsets::PLAYER_FIELD_COINAGE),
        )
    }

    /// Modifies money (clamped to `[0, MAX_MONEY_AMOUNT]`).
    fn modify_money(&mut self, actor_low: u32, delta: i64) {
        use mangos_protocol::update_field_table::offsets;
        let Some(player) = self
            .player_map
            .get(&actor_low)
            .copied()
            .and_then(|map_id| self.maps.get_mut(&map_id))
            .and_then(|map| map.player_mut(player_guid(actor_low)))
        else {
            return;
        };
        let money = i64::from(
            player
                .unit
                .world
                .object
                .values()
                .get_u32(offsets::PLAYER_FIELD_COINAGE),
        )
        .saturating_add(delta)
        .clamp(0, i64::from(mangos_entities::player::MAX_MONEY_AMOUNT));
        player
            .unit
            .values()
            .set_u32(offsets::PLAYER_FIELD_COINAGE, money as u32);
    }

    /// Whether the actor carries the charter item
    /// (`Player::GetItemByGuid` over inventory rows;
    /// error reads as "no item").
    fn actor_has_item(&self, actor_low: u32, item_low: u32) -> bool {
        match self.deps.petition.player_has_item(actor_low, item_low) {
            Ok(has) => has,
            Err(e) => {
                self.log
                    .out(Level::Error, &format!("charter item check failed: {e}"));
                false
            }
        }
    }

    /// Async character-load dispatch shared by the
    /// login opcode and bot login.
    fn begin_player_login(&mut self, id: SessionId, guid_low: u32) {
        let Some(tx) = self.self_tx.clone() else {
            return;
        };
        let queries = Arc::clone(&self.deps.char_queries);
        tokio::task::spawn_blocking(move || {
            let load = queries
                .load_character(guid_low)
                .map(|opt| opt.map(Box::new));
            let _ = tx.blocking_send(WorldMessage::PlayerLoginReady { id, guid_low, load });
        });
    }

    /// `PlayerBotMgr::AddBot` minimum: log an
    /// existing character in headlessly. The fake
    /// session bypasses admission/queue (like
    /// console-created bot sessions); global account
    /// data and tutorials default (client-UI state a
    /// headless session never surfaces).
    #[allow(clippy::too_many_lines)] // at the limit; S1's one-line WNL field init tipped it
    fn login_bot(&mut self, guid_low: u32) -> bool {
        if self.bots.contains_key(&guid_low) || self.player_session.contains_key(&guid_low) {
            return false;
        }
        let Ok(Some(real_account)) = self.deps.auction.account_id_by_guid(guid_low) else {
            self.log.out(
                Level::Detail,
                &format!("Player account for GUID {guid_low} not found..."),
            );
            return false;
        };
        let _ = real_account;
        self.next_bot_session += 1;
        let id = SessionId(self.next_bot_session);
        let account_id = u32::try_from(self.next_bot_session & 0x3FFF_FFFF)
            .unwrap_or(0)
            .saturating_add(0x4000_0000);
        let (control_tx, control_rx) = mpsc::channel(SESSION_SEND_CAPACITY);
        let auth = crate::auth::AcceptedAuth {
            account_id,
            username: format!("BOT{guid_low}"),
            security: security::PLAYER,
            mutetime: 0,
            locale: 0,
            client_build: 5875,
            account_flags: 0,
            client_os: crate::auth::ClientOs::Win,
            client_platform: crate::auth::ClientPlatform::X86,
            verified_email: true,
            email: String::new(),
            session_key: num_bigint::BigUint::ZERO,
        };
        self.by_account.insert(account_id, id);
        self.sessions.insert(
            id,
            SessionEntry {
                account_id,
                auth,
                remote_ip: "127.0.0.1".to_owned(),
                created: Instant::now(),
                latency: 0,
                core: SessionCore::new(),
                queue: VecDeque::new(),
                control: control_tx,
                account_data: AccountDataSet::default(),
                tutorials: [0; 8],
                // Headless bot sessions never surface tutorial UI and
                // never persist it (their synthetic accounts own no
                // `character_tutorial` row).
                tutorial_state: TutorialState::Unchanged,
                characters_count: 10,
                character_max_level: 0,
                in_queue: false,
                player_loading: true,
                loading_guid: Some(guid_low),
                player_guid: None,
                played_last_tick: Instant::now(),
                played_level: 0,
                gossip_menu: None,
                client_mover_guid: None,
                move_reject_until_ms: 0,
                anticheat: crate::anticheat::MovementAnticheat::default(),
                anticheat_last_ms: 0,
                next_player_save: None,
                cached_zone: 0,
                character_load: None,
                chat_tag: 0,
                afk_msg: String::new(),
                dnd_msg: String::new(),
                accept_whispers: false,
                allowed_whisperers: HashSet::new(),
                mail_tracker: crate::mail::MailTracker::default(),
                wnl: crate::wnl::WnlState::new(),
            },
        );
        self.bot_sessions.insert(id, guid_low);
        self.bots.insert(
            guid_low,
            BotState {
                session_id: id,
                guid_low,
                control_rx,
                next_tick: Instant::now() + std::time::Duration::from_millis(500),
                combat_behaviors: mangos_bots::BehaviorSet::new(),
                ooc_behaviors: mangos_bots::BehaviorSet::new(),
                cc_marks: Vec::new(),
                totem_cast_at: [None; 4],
                formation_slot: None,
                combat_engaged_at: None,
                leader_low: None,
                role: mangos_bots::BotRole::MeleeDps,
                class_id: 0,
                kit: mangos_bots::SpellKit::default(),
                spells: std::sync::Arc::default(),
                debug: false,
                role_locked: false,
                wipe_reacted: false,
                last_combat_target: None,
                focus_marks: Vec::new(),
                pull_chat_until: None,
                wander_at: None,
                in_world: false,
                bench: None,
                bench_skill: None,
                bench_quest: None,
            },
        );
        self.begin_player_login(id, guid_low);
        true
    }

    /// `PlayerBotMgr::DeleteBot`: full session
    /// teardown for one bot.
    fn logout_bot(&mut self, guid_low: u32) -> bool {
        self.bot_population.on_logout(guid_low);
        let Some(bot) = self.bots.remove(&guid_low) else {
            return false;
        };
        self.bot_sessions.remove(&bot.session_id);
        self.remove(bot.session_id);
        true
    }

    /// Bot activation once the login train put the
    /// player in a map: motion master + tick from
    /// here.
    fn on_bot_entered_world(&mut self, session: SessionId, guid_low: u32, map_key: MapKey) {
        if !self.bot_sessions.contains_key(&session) {
            return;
        }
        let guid = player_guid(guid_low);
        // JEF-84 runtime morph: complete the bot's level-dependent
        // state (trainer spells by level, level-banded weapon fills)
        // before the spellbook resolves below, so the kit reflects
        // morphed spells on the first tick. Additive-only and
        // idempotent: a bot that already knows its spells and holds
        // weapons morphs to a no-op.
        let mut morph = self
            .maps
            .get_mut(&map_key)
            .map(|map| map.morph_bot_at_login(guid))
            .unwrap_or_default();
        let resolved = self.maps.get(&map_key).and_then(|map| {
            let player = map.player(guid)?;
            let class_id = player.unit.class();
            let level = player.unit.level();
            let known = self.bot_known_spells(map, guid);
            Some((class_id, level, known))
        });
        // Talents-after-role (R2S1): the premade build is role-matched,
        // and signature talents (Shadowform, Shield Slam) flip
        // `auto_assign_role`, so the build resolves from the pre-talent
        // role exactly as the login block below assigns it. The
        // spellbook resolves after, so talent-taught actives join the
        // kit on this same login.
        self.bot_login_talents(guid_low, guid, map_key, &mut morph, resolved.as_ref());
        if morph.level > 0 {
            // Minimal: one line per bot login, matching the `bots
            // loaded` precedent; Detail file logs would drop it on
            // bench configs, and this line is the login-morph evidence.
            self.log.out(
                Level::Minimal,
                &format!(
                    "[BotMorph] bot {guid_low} level {} spells_learned={} gear_granted={:?} talents_learned={}",
                    morph.level,
                    morph.spells_learned.len(),
                    morph.gear_granted,
                    morph.talents_learned.len(),
                ),
            );
        }
        let resolved = self.maps.get(&map_key).and_then(|map| {
            let player = map.player(guid)?;
            let class_id = player.unit.class();
            let level = player.unit.level();
            let known = self.bot_known_spells(map, guid);
            Some((class_id, level, known))
        });
        if let Some(map) = self.maps.get_mut(&map_key) {
            map.motion_initialize_player(guid);
        }
        self.bot_population.on_login(guid_low);
        self.apply_director_assignment(guid_low, map_key);
        if let Some(bot) = self.bots.get_mut(&guid_low) {
            bot.in_world = true;
            bot.next_tick = Instant::now() + std::time::Duration::from_millis(500);
            if let Some((class_id, level, known)) = resolved {
                if !bot.role_locked {
                    bot.role = mangos_bots::auto_assign_role(class_id, &|spell| {
                        known.iter().any(|info| info.id == spell)
                    });
                }
                let store = &self.deps.world_stores.spells;
                let poison_lookup = |name: &str, max_level: u32| {
                    store
                        .spells
                        .values()
                        .filter(|e| {
                            e.effects[0].effect
                                == mangos_spells::defines::effect::ENCHANT_ITEM_TEMPORARY
                                && e.name == name
                                && e.spell_level <= max_level
                        })
                        .max_by_key(|e| e.spell_level)
                        .map(|e| e.id)
                };
                let mut rng = rand::rng();
                let mut pick = |len: usize| rand::Rng::random_range(&mut rng, 0..len.max(1));
                bot.spells = std::sync::Arc::new(mangos_bots::resolve_class_spells(
                    class_id,
                    level,
                    bot.role == mangos_bots::BotRole::Tank,
                    bot.role == mangos_bots::BotRole::MeleeDps,
                    &known,
                    &poison_lookup,
                    &mut pick,
                ));
                bot.kit = mangos_bots::SpellKit::resolve(
                    &bot.spells,
                    bot.role == mangos_bots::BotRole::Tank,
                    bot.role == mangos_bots::BotRole::Healer,
                    0,
                );
                bot.class_id = class_id;
                Self::bot_build_sets(bot, &self.config.bot_tuning);
            }
        }
        let entry_level = self
            .player_map
            .get(&guid_low)
            .and_then(|key| self.maps.get(key))
            .and_then(|map| map.player(player_guid(guid_low)))
            .map_or(0, |player| player.unit.level());
        self.emit_bench_run_start(guid_low, entry_level);
        self.apply_raid_attach(guid_low);
        self.apply_party_attach(guid_low);
    }

    /// Role-matched premade-build talents for one bot login (R2S1 slice
    /// of `on_bot_entered_world`). Runs after the pre-talent role
    /// resolution and before the spellbook resolves, mirroring the
    /// oracle order (role assigned at spawn, then
    /// `LearnPremadeSpecForClass`, then `LearnClassSpellsForLevel`).
    fn bot_login_talents(
        &mut self,
        guid_low: u32,
        guid: ObjectGuid,
        map_key: MapKey,
        morph: &mut mangos_map::morph::BotMorphOutcome,
        resolved: Option<&(u8, u32, Vec<mangos_bots::KnownSpellInfo>)>,
    ) {
        if let Some((class_id, _, known)) = resolved {
            let role_no = self.bots.get(&guid_low).map(|bot| {
                if bot.role_locked {
                    bot.role.as_u8()
                } else {
                    mangos_bots::auto_assign_role(*class_id, &|spell| {
                        known.iter().any(|info| info.id == spell)
                    })
                    .as_u8()
                }
            });
            if let Some(role_no) = role_no
                && let Some(map) = self.maps.get_mut(&map_key)
            {
                morph.talents_learned = map.morph_bot_talents(guid, *class_id, role_no);
            }
        }
    }

    /// Formation section of `EvaluateSituation`.
    fn evaluate_bot_formation(
        &self,
        ctx: &mut mangos_bots::SituationContext,
        map: &Map,
        guid_low: u32,
        me_pos: mangos_movement::movement_info::Position,
    ) {
        if let Some(bot) = self.bots.get(&guid_low) {
            if let (Some(leader_low), Some(slot_index)) = (bot.leader_low, bot.formation_slot) {
                let leader_guid = player_guid(leader_low);
                if let Some(state) = self.formations.get(leader_guid) {
                    if !state.trail.is_empty() {
                        let host = ActorFormationHost { map };
                        if let Some(point) =
                            state.calculate_slot_position(&host, slot_index, Some(ctx.me))
                        {
                            ctx.formation_target_x = point.x;
                            ctx.formation_target_y = point.y;
                            ctx.formation_target_z = point.z;
                            ctx.dist_to_formation_pos = ((me_pos.x - point.x).powi(2)
                                + (me_pos.y - point.y).powi(2)
                                + (me_pos.z - point.z).powi(2))
                            .sqrt();
                            ctx.has_formation_target = true;
                        }
                        if ctx.is_being_meleed {
                            if let Some(flee) = state.calculate_flee_point(
                                &host,
                                ctx.me,
                                mangos_movement::Vec3::new(me_pos.x, me_pos.y, me_pos.z),
                            ) {
                                ctx.flee_target_x = flee.x;
                                ctx.flee_target_y = flee.y;
                                ctx.flee_target_z = flee.z;
                                ctx.has_flee_target = true;
                            }
                        }
                    }
                }
            }
            if !ctx.has_formation_target {
                if let Some(leader_low) = bot.leader_low {
                    if let Some(leader) = map.player(player_guid(leader_low)) {
                        let target = leader.unit.world.position();
                        ctx.formation_target_x = target.x;
                        ctx.formation_target_y = target.y;
                        ctx.formation_target_z = target.z;
                        ctx.dist_to_formation_pos = ((me_pos.x - target.x).powi(2)
                            + (me_pos.y - target.y).powi(2)
                            + (me_pos.z - target.z).powi(2))
                        .sqrt();
                        ctx.has_formation_target = true;
                    }
                }
            }
        }
    }

    /// Party section of `EvaluateSituation`.
    fn evaluate_bot_party(
        &self,
        ctx: &mut mangos_bots::SituationContext,
        map: &Map,
        guid_low: u32,
        pct: &dyn Fn(u32, u32) -> f32,
    ) {
        // Solo means no leader and no group: no party tank owns pulling,
        // so solo acquisition (including solo-healer DPS) applies.
        ctx.has_party = self
            .bots
            .get(&guid_low)
            .is_some_and(|bot| bot.leader_low.is_some())
            || self.player_group.contains_key(&guid_low);
        ctx.tank_health_pct = 0.0;
        let tank_low = self.find_party_tank(guid_low);
        if let Some(tank_low) = tank_low {
            ctx.has_tank = true;
            if let Some(tank) = map.player(player_guid(tank_low)) {
                ctx.tank_is_alive = tank.unit.is_alive();
                ctx.tank_health_pct = if ctx.tank_is_alive {
                    pct(tank.unit.health(), tank.unit.max_health())
                } else {
                    0.0
                };
                ctx.tank_unit = Some(player_guid(tank_low));
                ctx.tank_needs_heal = ctx.tank_is_alive && ctx.tank_health_pct < 80.0;
            }
        }
        if let Some(group) = self
            .player_group
            .get(&guid_low)
            .and_then(|key| self.groups.get(key))
        {
            for slot in group.members() {
                let Some(member) = map.player(player_guid(slot.guid_low)) else {
                    continue;
                };
                if !member.unit.is_alive() {
                    ctx.dead_party_members = ctx.dead_party_members.saturating_add(1);
                    continue;
                }
                ctx.alive_party_members = ctx.alive_party_members.saturating_add(1);
                if slot.guid_low == guid_low {
                    continue;
                }
                let hp = pct(member.unit.health(), member.unit.max_health());
                if hp < ctx.lowest_ally_health_pct {
                    ctx.lowest_ally_health_pct = hp;
                    ctx.most_injured_ally = Some(player_guid(slot.guid_low));
                }
                let is_tank = Some(slot.guid_low) == tank_low;
                if (is_tank && hp < 80.0) || (!is_tank && hp < 50.0) {
                    ctx.any_ally_needs_heal = true;
                }
                if hp < 30.0 {
                    ctx.critical_heal_needed = true;
                }
                let class = member.unit.class();
                if matches!(class, 2 | 5 | 7 | 11)
                    && pct(member.unit.power(0), member.unit.max_power(0)) > 10.0
                {
                    ctx.healer_available = true;
                }
            }
            // Loose adds: attackers on the party that
            // aren't the tank's victim and aren't CC'd.
            let tank_target = tank_low
                .and_then(|t| map.player(player_guid(t)))
                .filter(|t| t.unit.is_alive())
                .and_then(|t| t.unit.melee_victim);
            'loose: for slot in group.members() {
                for attacker in map.bot_attackers_of(player_guid(slot.guid_low)) {
                    if Some(attacker) != tank_target && !map.bot_is_ccd(attacker) {
                        ctx.has_loose_adds = true;
                        break 'loose;
                    }
                }
            }
        }
    }

    /// Spellbook metadata for the bot classifier
    /// (`PopulateSpellData` inputs). Rank is 0 (the
    /// Rust spell store has no rank subtext; the
    /// classifier falls back to id order like
    /// unranked C++ spells).
    fn bot_known_spells(&self, map: &Map, guid: ObjectGuid) -> Vec<mangos_bots::KnownSpellInfo> {
        use mangos_spells::defines::{aura, effect};
        let store = &self.deps.world_stores.spells;
        map.bot_spell_ids(guid)
            .into_iter()
            .filter_map(|id| store.get(id))
            .map(|entry| {
                let mut direct: Option<i32> = None;
                let mut periodic: Option<i32> = None;
                let mut periodic_total: Option<i32> = None;
                let mut taunt_effects = 0u32;
                let mut is_resurrect = false;
                for eff in &entry.effects {
                    match eff.effect {
                        effect::HEAL => {
                            *direct.get_or_insert(0) += eff.base_points;
                        }
                        effect::ATTACK_ME => taunt_effects += 1,
                        effect::RESURRECT | effect::RESURRECT_NEW => is_resurrect = true,
                        effect::APPLY_AURA => match eff.apply_aura_name {
                            aura::PERIODIC_HEAL => {
                                *periodic.get_or_insert(0) += eff.base_points;
                                let duration = entry.duration_ms(&store.tables).max(0);
                                let ticks = if eff.amplitude > 0 {
                                    duration / i32::try_from(eff.amplitude).unwrap_or(1).max(1)
                                } else {
                                    0
                                };
                                *periodic_total.get_or_insert(0) += ticks * eff.base_points;
                            }
                            aura::MOD_TAUNT => taunt_effects += 1,
                            _ => {}
                        },
                        _ => {}
                    }
                }
                mangos_bots::KnownSpellInfo {
                    id: entry.id,
                    name: entry.name.clone(),
                    rank: 0,
                    spell_level: entry.spell_level,
                    direct_heal_points: direct,
                    periodic_heal_points: periodic,
                    periodic_heal_total: periodic_total,
                    taunt_effects,
                    is_resurrect,
                    skip: entry.attributes & (0x40 | 0x80) != 0,
                }
            })
            .collect()
    }

    /// Registers the exemplar behaviour (formation follow of `master_low`)
    /// on a bot. (Re)builds both behaviour sets for a bot (combat + OOC;
    /// party when a leader is assigned) under the active tuning set.
    fn bot_build_sets(bot: &mut BotState, tune: &mangos_bots::BotTuning) {
        let is_party = bot.leader_low.is_some();
        bot.combat_behaviors = mangos_bots::role_config::build_behavior_set(
            bot.class_id,
            bot.role,
            true,
            is_party,
            tune,
        );
        bot.ooc_behaviors = mangos_bots::role_config::build_behavior_set(
            bot.class_id,
            bot.role,
            false,
            is_party,
            tune,
        );
    }

    /// `.goname <leader>` catch-up: returns true when a teleport was
    /// issued (clears the formation trail and stops motion; the teleport
    /// paths re-seat motion on landing).
    fn bot_catch_up_to_leader(&mut self, guid_low: u32) -> bool {
        let Some(leader_low) = self.bots.get(&guid_low).and_then(|bot| bot.leader_low) else {
            return false;
        };
        if leader_low == guid_low {
            return false;
        }
        let Some(&bot_key) = self.player_map.get(&guid_low) else {
            return false;
        };
        let Some(&leader_key) = self.player_map.get(&leader_low) else {
            return false;
        };
        let Some((leader_pos, leader_alive)) = self.maps.get(&leader_key).and_then(|map| {
            map.player(player_guid(leader_low))
                .map(|p| (p.unit.world.position(), p.unit.is_alive()))
        }) else {
            return false;
        };
        if !leader_alive {
            return false;
        }
        if leader_key == bot_key {
            let within = self.maps.get(&bot_key).is_some_and(|map| {
                map.player(player_guid(guid_low)).is_some_and(|me| {
                    let pos = me.unit.world.position();
                    let dx = pos.x - leader_pos.x;
                    let dy = pos.y - leader_pos.y;
                    let dz = pos.z - leader_pos.z;
                    dx * dx + dy * dy + dz * dz <= 100.0 * 100.0
                })
            });
            if within {
                return false;
            }
        }
        let Some(session) = self
            .bot_sessions
            .iter()
            .find(|(_, low)| **low == guid_low)
            .map(|(id, _)| *id)
        else {
            return false;
        };
        self.formations
            .formation(player_guid(leader_low))
            .trail
            .clear();
        self.teleport_player(session, leader_key.map_id, leader_pos);
        true
    }

    fn bot_follow_master(&mut self, guid_low: u32, master_low: u32) {
        if let Some(bot) = self.bots.get_mut(&guid_low) {
            bot.leader_low = Some(master_low);
            Self::bot_build_sets(bot, &self.config.bot_tuning);
        }
    }

    /// Bot scheduler tick: drain sinks, then run due
    /// behaviour sets (500 ms cadence, absolute
    /// deadlines from the last due time).
    fn update_bots(&mut self) {
        self.update_bot_population();
        if self.bots.is_empty() {
            return;
        }
        for bot in self.bots.values_mut() {
            let mut drained = 0;
            while drained < 4096 && bot.control_rx.try_recv().is_ok() {
                drained += 1;
            }
        }
        self.update_bot_chat_and_services();
        let now = Instant::now();
        let due: Vec<u32> = self
            .bots
            .values()
            .filter(|bot| bot.in_world && now >= bot.next_tick)
            .map(|bot| bot.guid_low)
            .collect();
        for guid_low in due {
            self.update_bot_formation(guid_low);
            self.bot_acquire_target(guid_low);
            self.bot_wander(guid_low);
            let ctx = self.evaluate_bot_situation(guid_low);
            // Party-bot catch-up (out-of-combat arm): leader beyond 100 yd
            // (or on another map/instance) teleports the bot to the
            // leader and ends the tick. The duel gate has no duel system
            // yet.
            if !ctx.in_combat && self.bot_catch_up_to_leader(guid_low) {
                if let Some(bot) = self.bots.get_mut(&guid_low) {
                    bot.next_tick = now + std::time::Duration::from_millis(500);
                }
                continue;
            }
            let in_combat_set = ctx.current_target.is_some() || ctx.in_combat;
            self.bot_party_events(guid_low, &ctx, in_combat_set);
            let (mut behaviors, kit, debug_enabled, opener_blocked) = {
                let Some(bot) = self.bots.get_mut(&guid_low) else {
                    continue;
                };
                bot.next_tick = now + std::time::Duration::from_millis(500);
                // Opener delay: non-tank/healer waits 2s after combat
                // starts.
                let mut opener_blocked = false;
                if in_combat_set {
                    let engaged_at = *bot.combat_engaged_at.get_or_insert(now);
                    if !matches!(
                        bot.role,
                        mangos_bots::BotRole::Tank | mangos_bots::BotRole::Healer
                    ) && now.duration_since(engaged_at) < std::time::Duration::from_millis(2000)
                    {
                        opener_blocked = true;
                    }
                } else {
                    bot.combat_engaged_at = None;
                }
                let taken = if in_combat_set {
                    std::mem::take(&mut bot.combat_behaviors)
                } else {
                    std::mem::take(&mut bot.ooc_behaviors)
                };
                (taken, bot.kit.clone(), bot.debug, opener_blocked)
            };
            let bot_name = self
                .player_name_race_of(guid_low)
                .map_or_else(|| format!("Bot{guid_low}"), |(name, _)| name);
            let mut lines: Vec<String> = Vec::new();
            let mut report: Option<mangos_bots::RunReport> = None;
            {
                let mut host = ActorBotHost {
                    world: self,
                    bot_low: guid_low,
                };
                // Dispatcher pre-steps: dispel scan (consumes the tick).
                // No per-tick caster attack-stop (R2S1): the oracle's
                // `BehaviorCasterAttackStop` runs in the C++ dispatcher,
                // but there the MotionMaster absorbs the per-tick chase
                // re-issue that follows the victim clear, so the bot
                // stands still and timed casts complete. The Rust chase
                // restarts motion on every re-issue, so stop-then-rechase
                // kept casters in perpetual motion and the
                // move-cancels-cast rule fizzled every timed cast (live
                // proof: 62 same-target re-engages, zero damage, all
                // Smite/Mind Blast attempts `SPELL_IN_PROGRESS`/GCD
                // churn). The melee victim is the fight latch (pilot
                // `current_valid`, `in_combat`, `current_target` all key
                // off it); victimless casters re-engaged every tick.
                // Casters out of melee range never swing, and in melee
                // range staff swings are oracle-normal.
                let dispelled =
                    mangos_bots::behaviors_shared::check_for_dispel_targets(&ctx, &kit, &mut host);
                if !dispelled && !opener_blocked {
                    let mut sink = VecDebug(&mut lines);
                    report = Some(behaviors.run(
                        &bot_name,
                        &ctx,
                        &kit,
                        &mut host,
                        &mut sink,
                        debug_enabled,
                    ));
                }
            }
            if let Some(bot) = self.bots.get_mut(&guid_low) {
                if in_combat_set {
                    bot.combat_behaviors = behaviors;
                } else {
                    bot.ooc_behaviors = behaviors;
                }
            }
            self.emit_bench_tick(guid_low, &ctx, report.as_ref(), in_combat_set);
            self.update_bench_skill(guid_low, &ctx);
            for line in lines {
                self.log.out(Level::Debug, &line);
            }
        }
    }

    /// `IsValidHostileTarget` folded to the sources
    /// acquisition draws from: alive, and creature
    /// or opposite-team player (visibility/CC/immune
    /// gates have no Rust equivalents yet).
    fn bot_valid_hostile(&self, map: &Map, me: ObjectGuid, target: ObjectGuid) -> bool {
        if target == me {
            return false;
        }
        if let Some(creature) = map.creature(target) {
            if !creature.unit.is_alive() {
                return false;
            }
            // Evading victims never clear on their own (leash reset
            // keeps them alive but unfightable) and latch `in_combat`
            // forever, interrupt-looping every objective skill (R2S1:
            // 1795 instant Combat-interrupts wedged one 421 leg). Drop
            // them so the pilot re-acquires the reset mob or idles
            // clean; the evade itself is the oracle's `EnterEvadeMode`.
            return !map.creature_is_evading(target);
        }
        if let Some(player) = map.player(target) {
            if !player.unit.is_alive() {
                return false;
            }
            let my_race = map.player(me).map_or(0, |p| p.unit.race());
            return self.team_id_for_race(my_race) != self.team_id_for_race(player.unit.race());
        }
        false
    }

    /// `SelectAttackTarget` + `AttackStart` switch. Solo (leaderless,
    /// groupless) bots of every role — healers included — acquire through
    /// `bot_solo_acquire`; grouped healers never pull, so the party tank
    /// keeps the pull. The fleeing-attacker step has no Rust motion type
    /// to detect yet and is skipped.
    fn bot_acquire_target(&mut self, guid_low: u32) {
        let (role, leader_low, focus_marks) = match self.bots.get(&guid_low) {
            Some(bot) => (bot.role, bot.leader_low, bot.focus_marks.clone()),
            None => return,
        };
        let leader_low = leader_low.or_else(|| {
            self.player_group
                .get(&guid_low)
                .and_then(|key| self.groups.get(key))
                .map(Group::leader_low)
        });
        let me = player_guid(guid_low);
        let Some(leader_low) = leader_low else {
            // Solo (leaderless, groupless): every role acquires — healers
            // included, since no party tank owns pulling out here. Retaliate
            // first, then pull on the bot's own terms (see
            // `bot_solo_acquire`). Grouped healers still never pull (below).
            self.bot_solo_acquire(guid_low);
            return;
        };
        if role == mangos_bots::BotRole::Healer {
            return;
        }
        let Some(map_key) = self.player_map.get(&guid_low).copied() else {
            return;
        };
        let best = self.bot_best_target(guid_low, map_key, leader_low, &focus_marks);
        let current = self
            .maps
            .get(&map_key)
            .and_then(|map| map.player(me).and_then(|p| p.unit.melee_victim));
        let current_valid = current.is_some_and(|victim| {
            self.maps
                .get(&map_key)
                .is_some_and(|map| self.bot_valid_hostile(map, me, victim))
        });
        if !current_valid {
            if current.is_some() {
                if let Some(map) = self.maps.get_mut(&map_key) {
                    map.attack_stop(me);
                }
            }
            if let Some(target) = best {
                self.bot_attack_start(guid_low, target);
            }
        } else if let Some(target) = best {
            if Some(target) != current {
                if let Some(map) = self.maps.get_mut(&map_key) {
                    map.attack_stop(me);
                }
                self.bot_attack_start(guid_low, target);
            }
        }
    }

    /// Solo acquisition (see `bot_acquire_target`): keep fighting a valid
    /// current victim, otherwise retaliate against the first valid hostile
    /// attacker, otherwise pull the nearest hostile creature on the bot's
    /// own terms. The pull mirrors the `Engage` skill's terms (bars above
    /// the oracle minima, adds tolerated, target in pull range); when the
    /// terms fail the bot holds (recovers or disengages via the behavior
    /// layer) instead of pulling. Solo-only: grouped bots acquire through
    /// `bot_best_target`, and grouped healers never pull.
    fn bot_solo_acquire(&mut self, guid_low: u32) {
        let me = player_guid(guid_low);
        let Some(map_key) = self.player_map.get(&guid_low).copied() else {
            return;
        };
        let current = self
            .maps
            .get(&map_key)
            .and_then(|map| map.player(me).and_then(|p| p.unit.melee_victim));
        let current_valid = current.is_some_and(|victim| {
            self.maps
                .get(&map_key)
                .is_some_and(|map| self.bot_valid_hostile(map, me, victim))
        });
        if current_valid {
            return;
        }
        // Drop a dead/evaded victim the death path never cleared
        // (leash resets keep the creature alive, so the alive check
        // passes and `melee_victim` latches `in_combat` forever —
        // R2S2: one evade wedged a whole 421 leg in 0.0s
        // Combat-interrupts). Mirrors the grouped acquire path.
        if current.is_some() {
            if let Some(map) = self.maps.get_mut(&map_key) {
                map.attack_stop(me);
            }
        }
        let attacker = self.maps.get(&map_key).and_then(|map| {
            map.bot_attackers_of(me)
                .into_iter()
                .find(|attacker| self.bot_valid_hostile(map, me, *attacker))
        });
        if let Some(target) = attacker {
            self.bot_attack_start(guid_low, target);
            return;
        }
        if let Some(target) = self.bot_solo_pull_target(guid_low, map_key) {
            self.bot_attack_start(guid_low, target);
        }
    }

    /// Solo pull candidate: the nearest hostile-to-the-bot creature within
    /// `engage_pull_within_yd`, or `None` when the pull terms fail (low
    /// bars, too many adds) or nothing is in range. Reaction-hostile only —
    /// town guards, quest givers, and neutral critters are never pulled.
    /// Player enemies are never pulled (no solo `PvP` pulls).
    fn bot_solo_pull_target(&self, guid_low: u32, map_key: MapKey) -> Option<ObjectGuid> {
        let me = player_guid(guid_low);
        let map = self.maps.get(&map_key)?;
        let player = map.player(me)?;
        if !player.unit.is_alive() {
            return None;
        }
        let tune = &self.config.bot_tuning;
        let pct = |cur: u32, max: u32| {
            if max == 0 {
                0.0
            } else {
                f64::from(cur) * 100.0 / f64::from(max)
            }
        };
        if pct(player.unit.health(), player.unit.max_health())
            < f64::from(tune.engage_min_health * 100.0)
        {
            return None;
        }
        // Warriors (1) and rogues (4) spend rage/energy; every other class
        // drinks, mirroring the `Engage` skill's mana gate.
        if !matches!(player.unit.class(), 1 | 4)
            && pct(player.unit.power(0), player.unit.max_power(0))
                < f64::from(tune.engage_min_mana * 100.0)
        {
            return None;
        }
        let my_pos = player.unit.world.position();
        if Self::bot_melee_attackers(map, me, my_pos) > tune.engage_max_adds {
            return None;
        }
        let range = tune.engage_pull_within_yd;
        let mut best: Option<(f32, ObjectGuid)> = None;
        // Creature keys only (never player GUIDs); each resolves through
        // the public accessor.
        for guid in map.creature_guids() {
            if !self.bot_valid_hostile(map, me, guid) {
                continue;
            }
            if !map.creature_hostile_to_player(guid, me) {
                continue;
            }
            let Some(pos) = map.creature(guid).map(|c| c.unit.world.position()) else {
                continue;
            };
            let dist = ((pos.x - my_pos.x).powi(2)
                + (pos.y - my_pos.y).powi(2)
                + (pos.z - my_pos.z).powi(2))
            .sqrt();
            if dist > range {
                continue;
            }
            if best.is_none_or(|(d, _)| dist < d) {
                best = Some((dist, guid));
            }
        }
        best.map(|(_, guid)| guid)
    }

    /// Bench decision-trace tick: `plan` on combat ticks (or ticks where a
    /// behaviour scored) plus `recover` when the bot returns to full
    /// health out of combat. No-op unless this bot is the configured
    /// trace target.
    fn emit_bench_tick(
        &mut self,
        guid_low: u32,
        ctx: &mangos_bots::SituationContext,
        report: Option<&mangos_bots::RunReport>,
        in_combat: bool,
    ) {
        let Some(report) = report else {
            return;
        };
        if self
            .bots
            .get(&guid_low)
            .is_none_or(|bot| bot.bench.is_none())
        {
            return;
        }
        let me = player_guid(guid_low);
        let level = self
            .player_map
            .get(&guid_low)
            .and_then(|key| self.maps.get(key))
            .and_then(|map| map.player(me))
            .map_or(0, |player| player.unit.level());
        let Some(bot) = self.bots.get_mut(&guid_low) else {
            return;
        };
        let Some(bench) = bot.bench.as_mut() else {
            return;
        };
        if bench.finished {
            return;
        }
        bench.level = level;
        let t = bench.elapsed_s();
        if in_combat {
            bench.last_combat_tick = Some(Instant::now());
            bench.was_full_hp_ooc = false;
        } else if ctx.health_pct >= 0.999 && !bench.was_full_hp_ooc {
            bench.was_full_hp_ooc = true;
            let seconds = bench
                .last_combat_tick
                .map_or(0.0, |at| at.elapsed().as_secs_f32());
            let line = mangos_bots::bench_trace::recover(
                t,
                &bench.run_id.clone(),
                &bench.bot_name.clone(),
                level,
                "post-combat",
                seconds,
            );
            bench.write_line(&self.log, &line);
        } else if ctx.health_pct < 0.999 {
            bench.was_full_hp_ooc = false;
        }
        if in_combat || !report.candidates.is_empty() {
            let (chosen, score) = report
                .attempts
                .iter()
                .find(|attempt| attempt.ok)
                .map_or((None, 0.0), |attempt| (Some(attempt.name), attempt.score));
            // Live pet presence for the pet slice (JEF-85): the hunter
            // bench legs must show the arranged pet actually loaded.
            let has_pet = self
                .player_map
                .get(&guid_low)
                .and_then(|key| self.maps.get(key))
                .is_some_and(|map| map.pet_of(player_guid(guid_low)).is_some());
            let line = mangos_bots::bench_trace::plan(
                t,
                &bench.run_id.clone(),
                &bench.bot_name.clone(),
                level,
                chosen,
                ctx.current_target.is_some(),
                score,
                &report.candidates,
                &report.attempts,
                has_pet,
            );
            bench.write_line(&self.log, &line);
        }
    }

    /// Bench decision-trace start: open the trace file and emit
    /// `run_start` when the configured bot enters the world.
    fn emit_bench_run_start(&mut self, guid_low: u32, level: u32) {
        if !self.config.bench_trace_enable || self.config.bench_trace_bot.is_empty() {
            return;
        }
        let bot_name = self
            .player_name_race_of(guid_low)
            .map_or_else(|| format!("Bot{guid_low}"), |(name, _)| name);
        if bot_name != self.config.bench_trace_bot {
            return;
        }
        let path = self.config.bench_trace_path.clone();
        let target = self.config.bench_trace_kill_target;
        match std::fs::File::create(&path) {
            Ok(file) => {
                self.log.out(
                    Level::Minimal,
                    &format!("[BenchTrace] tracing {bot_name} -> {path} (target {target} kills)"),
                );
                if let Some(bot) = self.bots.get_mut(&guid_low) {
                    let mut bench = BenchTrace {
                        file,
                        run_id: format!(
                            "{bot_name}-{}",
                            BENCH_RUN_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
                        ),
                        bot_name: bot_name.clone(),
                        tunables: self.config.bot_tuning.to_json(),
                        started: Instant::now(),
                        level,
                        kills: 0,
                        deaths: 0,
                        target,
                        finished: false,
                        last_combat_tick: None,
                        was_full_hp_ooc: true,
                    };
                    let line = mangos_bots::bench_trace::run_start(
                        0.0,
                        &bench.run_id,
                        &bench.bot_name,
                        level,
                        level,
                        target,
                        &bench.tunables,
                    );
                    bench.write_line(&self.log, &line);
                    bot.bench = Some(bench);
                }
            }
            Err(e) => {
                self.log.out(
                    Level::Error,
                    &format!("[BenchTrace] cannot open {path}: {e}"),
                );
            }
        }
    }

    /// Killer attribution for the bench trace: players credit
    /// themselves; a pet's killing blow credits its player owner (the
    /// pet acts for the hunter — XP already attributes this owner
    /// chain in `xp.rs`; the trace was the only place pet blows went
    /// unrecorded). Returns the credited low guid plus whether the
    /// blow was the pet's (the `by_pet` trace marker).
    fn bench_kill_attribution(
        &self,
        map_key: MapKey,
        killer: Option<ObjectGuid>,
    ) -> (Option<u32>, bool) {
        match killer {
            Some(k) if k.is_player() => (Some(k.counter()), false),
            Some(k) => {
                let owner_low = self
                    .maps
                    .get(&map_key)
                    .and_then(|map| map.pet_owner(k))
                    .filter(|owner| ObjectGuid::is_player(*owner))
                    .map(ObjectGuid::counter);
                (owner_low, owner_low.is_some())
            }
            None => (None, false),
        }
    }

    /// Traced-bot kill credit: bump the counter, emit the `kill` line
    /// (with the `by_pet` marker when the pet struck the blow), and
    /// close the run at the kill target.
    fn bench_credit_kill(
        &mut self,
        map_key: MapKey,
        traced_low: u32,
        victim: ObjectGuid,
        killer_is_pet: bool,
    ) {
        let victim_name = self
            .maps
            .get(&map_key)
            .map_or_else(String::new, |map| map.object_name(victim));
        let Some(bot) = self.bots.get_mut(&traced_low) else {
            return;
        };
        let Some(bench) = bot.bench.as_mut() else {
            return;
        };
        if bench.finished {
            return;
        }
        bench.kills += 1;
        let line = mangos_bots::bench_trace::kill(
            bench.elapsed_s(),
            &bench.run_id.clone(),
            &bench.bot_name.clone(),
            bench.level,
            victim.raw(),
            &victim_name,
            bench.kills,
            killer_is_pet,
        );
        bench.write_line(&self.log, &line);
        if bench.kills >= bench.target {
            bench.finished = true;
            let line = mangos_bots::bench_trace::run_end(
                bench.elapsed_s(),
                &bench.run_id.clone(),
                &bench.bot_name.clone(),
                bench.level,
                bench.deaths,
                bench.kills,
                "target_reached",
            );
            bench.write_line(&self.log, &line);
            self.log.out(
                Level::Minimal,
                &format!(
                    "[BenchTrace] {} reached {} kills",
                    bench.bot_name, bench.kills,
                ),
            );
        }
    }

    /// Bench decision-trace for a unit death: `kill` when the configured
    /// bot landed it (`run_end` at the kill target), `death` plus
    /// `run_stalled` when the configured bot died.
    fn emit_bench_unit_died(
        &mut self,
        map_key: MapKey,
        victim: ObjectGuid,
        killer: Option<ObjectGuid>,
    ) {
        let low_of = |guid: ObjectGuid| guid.is_player().then(|| guid.counter());
        let (killer_low, killer_is_pet) = self.bench_kill_attribution(map_key, killer);
        let victim_low = low_of(victim);
        let traced_low = self
            .bots
            .iter()
            .find(|(_, bot)| bot.bench.is_some())
            .map(|(low, _)| *low);
        let Some(traced_low) = traced_low else {
            return;
        };
        if killer_low.is_some_and(|low| low == traced_low) {
            self.bench_credit_kill(map_key, traced_low, victim, killer_is_pet);
        }
        if victim_low.is_some_and(|low| low == traced_low) {
            let (killer_name, mob_level) =
                self.maps
                    .get(&map_key)
                    .map_or((String::new(), None), |map| {
                        let name = map.object_name(killer.unwrap_or(ObjectGuid::EMPTY));
                        let level = killer
                            .and_then(|k| map.creature(k))
                            .map(|creature| creature.unit.level());
                        (name, level)
                    });
            let Some(bot) = self.bots.get_mut(&traced_low) else {
                return;
            };
            let Some(bench) = bot.bench.as_mut() else {
                return;
            };
            if bench.finished {
                return;
            }
            bench.deaths += 1;
            bench.finished = true;
            let killer_raw = killer.map_or(0, ObjectGuid::raw);
            let line = mangos_bots::bench_trace::death(
                bench.elapsed_s(),
                &bench.run_id.clone(),
                &bench.bot_name.clone(),
                bench.level,
                mob_level,
                killer_raw,
                &killer_name,
            );
            bench.write_line(&self.log, &line);
            let reason = format!("bot died with {} kills", bench.kills);
            let line = mangos_bots::bench_trace::run_stalled(
                bench.elapsed_s(),
                &bench.run_id.clone(),
                &bench.bot_name.clone(),
                bench.level,
                &reason,
            );
            bench.write_line(&self.log, &line);
        }
    }

    /// Bench decision-trace for an attack start: `engage` plus the
    /// `travel` leg toward the target. No-op unless traced.
    fn emit_bench_engage(&mut self, guid_low: u32, map_key: MapKey, target: ObjectGuid) {
        if self
            .bots
            .get(&guid_low)
            .is_none_or(|bot| bot.bench.is_none())
        {
            return;
        }
        let (to_x, to_y, target_name) =
            self.maps
                .get(&map_key)
                .map_or((0.0, 0.0, String::new()), |map| {
                    let pos = map
                        .creature(target)
                        .map(|creature| creature.unit.world.position())
                        .or_else(|| {
                            map.player(target)
                                .map(|player| player.unit.world.position())
                        });
                    let (x, y) = pos.map_or((0.0, 0.0), |p| (p.x, p.y));
                    (x, y, map.object_name(target))
                });
        let Some(bot) = self.bots.get_mut(&guid_low) else {
            return;
        };
        let Some(bench) = bot.bench.as_mut() else {
            return;
        };
        if bench.finished {
            return;
        }
        let level = bench.level;
        let line = mangos_bots::bench_trace::engage(
            bench.elapsed_s(),
            &bench.run_id.clone(),
            &bench.bot_name.clone(),
            level,
            target.raw(),
            &target_name,
        );
        bench.write_line(&self.log, &line);
        let line = mangos_bots::bench_trace::travel(
            bench.elapsed_s(),
            &bench.run_id.clone(),
            &bench.bot_name.clone(),
            level,
            "engage",
            0.0,
            to_x,
            to_y,
        );
        bench.write_line(&self.log, &line);
    }

    /// `SelectAttackTarget` body.
    fn bot_best_target(
        &self,
        guid_low: u32,
        map_key: MapKey,
        leader_low: u32,
        focus_marks: &[u8],
    ) -> Option<ObjectGuid> {
        let me = player_guid(guid_low);
        let map = self.maps.get(&map_key)?;
        let player = map.player(me)?;
        if !player.unit.is_alive() {
            return None;
        }
        let in_combat = player.unit.melee_victim.is_some();
        let mut best: Option<ObjectGuid> = None;
        // Focus marks (in combat or leader engaged).
        let leader_victim = map
            .player(player_guid(leader_low))
            .and_then(|p| p.unit.melee_victim);
        if in_combat || leader_victim.is_some() {
            if let Some(group) = self
                .player_group
                .get(&guid_low)
                .and_then(|key| self.groups.get(key))
            {
                for mark in focus_marks {
                    let raw = group.target_with_icon(usize::from(*mark));
                    if raw != 0 {
                        let target = ObjectGuid::from_raw(raw);
                        if target.is_unit() && self.bot_valid_hostile(map, me, target) {
                            best = Some(target);
                            break;
                        }
                    }
                }
            }
        }
        // Tank's target, then leader's target.
        if best.is_none() {
            if let Some(tank_low) = self.find_party_tank(guid_low) {
                if tank_low != guid_low {
                    if let Some(victim) = map
                        .player(player_guid(tank_low))
                        .and_then(|p| p.unit.melee_victim)
                    {
                        if self.bot_valid_hostile(map, me, victim) {
                            best = Some(victim);
                        }
                    }
                }
            }
        }
        if best.is_none() {
            if let Some(victim) = leader_victim {
                if self.bot_valid_hostile(map, me, victim) {
                    best = Some(victim);
                }
            }
        }
        // My attackers, then party attackers (50y).
        if best.is_none() {
            for attacker in map.bot_attackers_of(me) {
                if self.bot_valid_hostile(map, me, attacker) {
                    best = Some(attacker);
                    break;
                }
            }
        }
        if best.is_none() {
            if let Some(group) = self
                .player_group
                .get(&guid_low)
                .and_then(|key| self.groups.get(key))
            {
                let my_pos = player.unit.world.position();
                'party: for slot in group.members() {
                    if slot.guid_low == guid_low {
                        continue;
                    }
                    for attacker in map.bot_attackers_of(player_guid(slot.guid_low)) {
                        if !self.bot_valid_hostile(map, me, attacker) {
                            continue;
                        }
                        let dist_ok = map
                            .creature(attacker)
                            .map(|c| c.unit.world.position())
                            .or_else(|| map.player(attacker).map(|p| p.unit.world.position()))
                            .is_some_and(|pos| {
                                (pos.x - my_pos.x).powi(2)
                                    + (pos.y - my_pos.y).powi(2)
                                    + (pos.z - my_pos.z).powi(2)
                                    <= 50.0f32.powi(2)
                            });
                        if dist_ok {
                            best = Some(attacker);
                            break 'party;
                        }
                    }
                }
            }
        }
        best
    }

    /// `AttackStart`: melee start + role chase +
    /// tank pull announce.
    fn bot_attack_start(&mut self, guid_low: u32, target: ObjectGuid) {
        use mangos_spells::SpellRng as _;
        let me = player_guid(guid_low);
        let Some(map_key) = self.player_map.get(&guid_low).copied() else {
            return;
        };
        let (role, was_in_combat) = {
            let Some(map) = self.maps.get_mut(&map_key) else {
                return;
            };
            let was = map
                .player(me)
                .is_some_and(|p| p.unit.melee_victim.is_some());
            map.attack_start(me, target);
            let role = self
                .bots
                .get(&guid_low)
                .map_or(mangos_bots::BotRole::MeleeDps, |bot| bot.role);
            let (dist, angle) = match role {
                mangos_bots::BotRole::RangeDps | mangos_bots::BotRole::Healer => (25.0, 0.0),
                mangos_bots::BotRole::MeleeDps => (1.0, 3.0),
                _ => (1.0, 0.0),
            };
            map.creature_move_chase(me, target, dist, angle);
            (role, was)
        };
        self.emit_bench_engage(guid_low, map_key, target);
        self.drain_map_events();
        // Tank pull announce (15s internal cooldown).
        if role == mangos_bots::BotRole::Tank && !was_in_combat {
            let now = Instant::now();
            let cooled = self
                .bots
                .get(&guid_low)
                .and_then(|bot| bot.pull_chat_until)
                .is_none_or(|until| now >= until);
            if cooled {
                let mut rng = WorldRng::from_entropy();
                let idx = usize::try_from(rng.irand(0, 2)).unwrap_or(0);
                let text = ["pulling", "inc", "going in"][idx];
                let total = self.bots.len();
                if let Some(action) =
                    self.bot_chat
                        .party_announce(me, text, self.bot_now_ms() / 1000, total)
                {
                    self.apply_chat_actions(vec![action]);
                    if let Some(bot) = self.bots.get_mut(&guid_low) {
                        bot.pull_chat_until = Some(now + std::time::Duration::from_secs(15));
                    }
                }
            }
        }
    }

    /// Director-assignment wander for leaderless
    /// crowd/presence bots (`DynamicBotAI` roaming
    /// reduced to radius wander; its player-versus-
    /// player ganking
    /// has no Rust combat-target source yet).
    fn bot_wander(&mut self, guid_low: u32) {
        let Some(assignment) = self.bot_director.assignment(guid_low) else {
            return;
        };
        let Some(bot) = self.bots.get(&guid_low) else {
            return;
        };
        if bot.leader_low.is_some() || !bot.in_world {
            return;
        }
        let now = Instant::now();
        if bot.wander_at.is_some_and(|at| now < at) {
            return;
        }
        let Some(map_key) = self.player_map.get(&guid_low).copied() else {
            return;
        };
        if map_key.map_id != assignment.target_map {
            return;
        }
        let me = player_guid(guid_low);
        let mut rng = rand::rng();
        let dx = rand::Rng::random_range(&mut rng, -0.5..0.5) * assignment.radius;
        let dy = rand::Rng::random_range(&mut rng, -0.5..0.5) * assignment.radius;
        let dest = mangos_movement::movement_info::Position {
            x: assignment.target_x + dx,
            y: assignment.target_y + dy,
            z: assignment.target_z,
            o: 0.0,
        };
        if let Some(map) = self.maps.get_mut(&map_key) {
            let alive = map
                .player(me)
                .is_some_and(|p| p.unit.is_alive() && p.unit.melee_victim.is_none());
            if !alive {
                return;
            }
            map.creature_move_point(me, 0, dest, 0, 0.0, -10.0);
        }
        if let Some(bot) = self.bots.get_mut(&guid_low) {
            bot.wander_at = Some(
                now + std::time::Duration::from_millis(
                    u64::try_from(rand::Rng::random_range(&mut rng, 8_000..20_000))
                        .unwrap_or(10_000),
                ),
            );
        }
        self.drain_map_events();
    }

    const BOT_CLASS_NAMES: [&str; 12] = [
        "", "Warrior", "Paladin", "Hunter", "Rogue", "Priest", "", "Shaman", "Mage", "Warlock", "",
        "Druid",
    ];
    const BOT_ROLE_NAMES: [&str; 3] = ["Tank", "Healer", "DPS"];

    /// Party wipe/boss-kill chat events
    /// (`PartyBotAI` dead/combat sections).
    fn bot_party_events(
        &mut self,
        guid_low: u32,
        ctx: &mangos_bots::SituationContext,
        in_combat: bool,
    ) {
        use mangos_spells::SpellRng as _;
        let Some(group_key) = self.player_group.get(&guid_low).copied() else {
            return;
        };
        let group_bots: Vec<mangos_bots::chat::BotChatInfo> = self
            .bot_chat_infos()
            .into_iter()
            .filter(|info| info.party == Some(group_key))
            .collect();
        if group_bots.is_empty() {
            return;
        }
        let now_s = self.bot_now_ms() / 1000;
        let mut actions = Vec::new();
        {
            let mut rng = WorldRng::from_entropy();
            let mut pick = |lo: u32, hi: u32| {
                #[allow(clippy::cast_possible_wrap, clippy::cast_sign_loss)]
                {
                    rng.irand(lo as i32, hi as i32) as u32
                }
            };
            if in_combat {
                if let Some(bot) = self.bots.get_mut(&guid_low) {
                    bot.wipe_reacted = false;
                }
                // Boss kill: last target now a dead rank>=3 creature.
                let last = self
                    .bots
                    .get(&guid_low)
                    .and_then(|bot| bot.last_combat_target);
                if let Some(last) = last {
                    let boss_dead = self
                        .player_map
                        .get(&guid_low)
                        .and_then(|id| self.maps.get(id))
                        .and_then(|map| map.creature(last))
                        .is_some_and(|creature| {
                            !creature.unit.is_alive()
                                && self
                                    .deps
                                    .world_stores
                                    .creature_templates
                                    .get(creature.info.entry)
                                    .is_some_and(|info| info.rank >= 3)
                        });
                    if boss_dead {
                        if let Some(bot) = self.bots.get_mut(&guid_low) {
                            bot.last_combat_target = None;
                        }
                        actions.extend(self.bot_chat.on_boss_killed(&group_bots, now_s, &mut pick));
                    }
                }
                if let Some(target) = ctx.current_target {
                    if let Some(bot) = self.bots.get_mut(&guid_low) {
                        bot.last_combat_target = Some(target);
                    }
                }
            } else if ctx.health_pct <= 0.0 {
                let reacted = self.bots.get(&guid_low).is_some_and(|bot| bot.wipe_reacted);
                if !reacted {
                    let all_dead = self.groups.get(&group_key).is_some_and(|group| {
                        group.members().iter().all(|slot| {
                            self.player_map
                                .get(&slot.guid_low)
                                .and_then(|id| self.maps.get(id))
                                .and_then(|map| map.player(player_guid(slot.guid_low)))
                                .is_some_and(|player| !player.unit.is_alive())
                        })
                    });
                    if all_dead {
                        if let Some(bot) = self.bots.get_mut(&guid_low) {
                            bot.wipe_reacted = true;
                        }
                        actions.extend(self.bot_chat.on_party_wipe(&group_bots, now_s, &mut pick));
                    }
                }
            }
        }
        self.apply_chat_actions(actions);
    }

    /// `SelectDispelTarget` + friendly
    /// `IsValidDispelTarget` arm: first group
    /// member (group order, self included as in
    /// C++) within 30y carrying an aura the spell
    /// can dispel.
    fn bot_dispel_target(&self, guid_low: u32, spell_id: u32) -> Option<ObjectGuid> {
        const EFFECT_DISPEL: u32 = 38;
        const DISPEL_ALL: u32 = 7;
        const DISPEL_ALL_MASK: u32 = (1 << 1) | (1 << 2) | (1 << 3) | (1 << 4);
        let store = &self.deps.world_stores.spells;
        let entry = store.get(spell_id)?;
        let mut mask = 0u32;
        for eff in &entry.effects {
            if eff.effect == EFFECT_DISPEL {
                let dispel_type = u32::try_from(eff.misc_value).unwrap_or(0);
                mask |= if dispel_type == DISPEL_ALL {
                    DISPEL_ALL_MASK
                } else {
                    1u32.checked_shl(dispel_type).unwrap_or(0)
                };
            }
        }
        if mask == 0 {
            return None;
        }
        let map = self
            .player_map
            .get(&guid_low)
            .and_then(|map_id| self.maps.get(map_id))?;
        let me_pos = map.player(player_guid(guid_low))?.unit.world.position();
        let members: Vec<u32> = match self
            .player_group
            .get(&guid_low)
            .and_then(|key| self.groups.get(key))
        {
            Some(group) => group.members().iter().map(|slot| slot.guid_low).collect(),
            None => vec![guid_low],
        };
        for member_low in members {
            let member_guid = player_guid(member_low);
            let Some(member) = map.player(member_guid) else {
                continue;
            };
            if !member.unit.is_alive() {
                continue;
            }
            let pos = member.unit.world.position();
            let dist = ((pos.x - me_pos.x).powi(2)
                + (pos.y - me_pos.y).powi(2)
                + (pos.z - me_pos.z).powi(2))
            .sqrt();
            if dist > 30.0 {
                continue;
            }
            for holder in map.aura_holders(member_guid) {
                let Some(proto) = store.get(holder.spell_id) else {
                    continue;
                };
                if (1u32.checked_shl(proto.dispel).unwrap_or(0) & mask) == 0 {
                    continue;
                }
                if matches!(proto.dispel, 1 | 3 | 4) && holder.positive {
                    continue;
                }
                return Some(member_guid);
            }
        }
        None
    }

    /// Attackers within 10y (`GetAttackersInRangeCount(10)`).
    fn bot_melee_attackers(
        map: &Map,
        me: ObjectGuid,
        me_pos: mangos_movement::movement_info::Position,
    ) -> u8 {
        let mut count = 0u8;
        for attacker in map.bot_attackers_of(me) {
            let attacker_pos = map
                .creature(attacker)
                .map(|c| c.unit.world.position())
                .or_else(|| map.player(attacker).map(|pl| pl.unit.world.position()));
            if let Some(pos) = attacker_pos {
                let dist = ((pos.x - me_pos.x).powi(2)
                    + (pos.y - me_pos.y).powi(2)
                    + (pos.z - me_pos.z).powi(2))
                .sqrt();
                if dist <= 10.0 {
                    count = count.saturating_add(1);
                }
            }
        }
        count
    }

    /// `FindPartyTank`: explicit `.partyrole`
    /// assignment, then bot role, then tanking-form
    /// heuristic (shield heuristic deferred — no
    /// equipment query on players yet).
    fn find_party_tank(&self, guid_low: u32) -> Option<u32> {
        let map = self
            .player_map
            .get(&guid_low)
            .and_then(|map_id| self.maps.get(map_id))?;
        let group = self
            .player_group
            .get(&guid_low)
            .and_then(|key| self.groups.get(key))?;
        for slot in group.members() {
            if slot.guid_low == guid_low {
                continue;
            }
            let Some(member) = map.player(player_guid(slot.guid_low)) else {
                continue;
            };
            if !member.unit.is_alive() {
                continue;
            }
            if let Some(role) = self.player_roles.get(&slot.guid_low) {
                if *role == mangos_bots::BotRole::Tank {
                    return Some(slot.guid_low);
                }
                continue;
            }
            if self
                .bots
                .get(&slot.guid_low)
                .is_some_and(|bot| bot.role == mangos_bots::BotRole::Tank)
            {
                return Some(slot.guid_low);
            }
            let form = member.unit.world.object.values().get_byte(
                mangos_protocol::update_field_table::offsets::UNIT_FIELD_BYTES_1,
                2,
            );
            if matches!(form, 0x05 | 0x08 | 0x12) {
                return Some(slot.guid_low);
            }
        }
        None
    }

    /// `GetThreatRatio` + `ShouldThrottleDPS`.
    fn bot_threat_ratio(&self, map: &Map, guid_low: u32, enemy: ObjectGuid) -> (f32, bool) {
        let me = player_guid(guid_low);
        let my_threat = map.threat_on(enemy, me);
        if my_threat <= 0.0 {
            return (0.0, false);
        }
        let ratio = if let Some(tank_low) = self.find_party_tank(guid_low) {
            let tank_threat = map.threat_on(enemy, player_guid(tank_low));
            if tank_threat > 0.0 {
                my_threat / tank_threat
            } else {
                0.0
            }
        } else if let Some(victim) = map.creature(enemy).and_then(|c| c.unit.melee_victim) {
            if victim == me {
                0.0
            } else {
                let victim_threat = map.threat_on(enemy, victim);
                if victim_threat > 0.0 {
                    my_threat / victim_threat
                } else {
                    0.0
                }
            }
        } else {
            0.0
        };
        let role = self
            .bots
            .get(&guid_low)
            .map_or(mangos_bots::BotRole::Invalid, |bot| bot.role);
        let throttle = !matches!(
            role,
            mangos_bots::BotRole::Tank | mangos_bots::BotRole::Healer
        ) && ratio > 0.0
            && ratio >= 0.90;
        (ratio, throttle)
    }

    /// Formation upkeep (`UpdateTrail` +
    /// `AssignSlots` on group-size change).
    fn update_bot_formation(&mut self, guid_low: u32) {
        let Some(leader_low) = self.bots.get(&guid_low).and_then(|bot| bot.leader_low) else {
            return;
        };
        let leader_guid = player_guid(leader_low);
        let Some(map) = self
            .player_map
            .get(&guid_low)
            .and_then(|map_id| self.maps.get(map_id))
        else {
            return;
        };
        let Some(leader) = map.player(leader_guid) else {
            return;
        };
        let pos = leader.unit.world.position();
        let now_ms = u32::try_from(unix_now().saturating_mul(1000) & 0xFFFF_FFFF).unwrap_or(0);
        self.formations.update_trail(
            leader_guid,
            mangos_movement::Vec3::new(pos.x, pos.y, pos.z),
            pos.o,
            now_ms,
        );
        // Member list: real group when grouped,
        // else leader + sibling bots.
        let members: Vec<mangos_bots::formation::MemberInfo> = if let Some(group) = self
            .player_group
            .get(&guid_low)
            .and_then(|key| self.groups.get(key))
        {
            group
                .members()
                .iter()
                .map(|slot| mangos_bots::formation::MemberInfo {
                    guid: player_guid(slot.guid_low),
                    bot_role: self
                        .bots
                        .get(&slot.guid_low)
                        .map(|bot| mangos_bots::Role::from(bot.role)),
                })
                .collect()
        } else {
            let mut members = vec![mangos_bots::formation::MemberInfo {
                guid: leader_guid,
                bot_role: None,
            }];
            for (low, bot) in &self.bots {
                if bot.leader_low == Some(leader_low) {
                    members.push(mangos_bots::formation::MemberInfo {
                        guid: player_guid(*low),
                        bot_role: Some(mangos_bots::Role::from(bot.role)),
                    });
                }
            }
            members
        };
        let size = u8::try_from(members.len()).unwrap_or(u8::MAX);
        let state = self.formations.formation(leader_guid);
        if state.last_group_size != size {
            state.assign_slots(&members);
            let assignments: Vec<(u32, u32)> = state
                .slots
                .iter()
                .map(|slot| (slot.assigned_bot.counter(), u32::from(slot.slot_index)))
                .collect();
            for (low, index) in assignments {
                if let Some(bot) = self.bots.get_mut(&low) {
                    bot.formation_slot = Some(index);
                }
            }
        }
    }

    /// `EvaluateSituation` (BotSituationContext.cpp).
    /// Still-unfilled fields (sources land with
    /// their consumers): shield check, combo points,
    /// learned patterns, boss/pattern detection.
    fn evaluate_bot_situation(&self, guid_low: u32) -> mangos_bots::SituationContext {
        let mut ctx = mangos_bots::SituationContext {
            me: player_guid(guid_low),
            tune: self.config.bot_tuning.clone(),
            ..Default::default()
        };
        let Some(map) = self
            .player_map
            .get(&guid_low)
            .and_then(|map_id| self.maps.get(map_id))
        else {
            return ctx;
        };
        let Some(player) = map.player(player_guid(guid_low)) else {
            return ctx;
        };
        let unit = &player.unit;
        let pct = |cur: u32, max: u32| {
            if max == 0 {
                0.0
            } else {
                (f64::from(cur) * 100.0 / f64::from(max)) as f32
            }
        };
        // === Self ===
        ctx.health_pct = pct(unit.health(), unit.max_health());
        ctx.mana_pct = pct(unit.power(0), unit.max_power(0));
        ctx.power_type = unit.power_type();
        ctx.rage_pct = if ctx.power_type == 1 {
            pct(unit.power(1), unit.max_power(1))
        } else {
            0.0
        };
        ctx.energy_pct = if ctx.power_type == 3 {
            pct(unit.power(3), unit.max_power(3))
        } else {
            0.0
        };
        ctx.player_class = unit.class();
        ctx.current_form = unit.world.object.values().get_byte(
            mangos_protocol::update_field_table::offsets::UNIT_FIELD_BYTES_1,
            2,
        );
        ctx.is_casting = map.bot_casting_spell(ctx.me).is_some();
        ctx.is_moving = map.motion_type_of(ctx.me) != mangos_map::motion::IDLE_MOTION_TYPE;
        ctx.in_combat = unit.melee_victim.is_some();
        ctx.melee_attacker_count = Self::bot_melee_attackers(map, ctx.me, unit.world.position());
        ctx.is_being_meleed = ctx.melee_attacker_count > 0;
        if let Some(bot) = self.bots.get(&guid_low) {
            ctx.role = bot.role;
        }

        // === Target === (melee victim)
        if let Some(victim) = unit.melee_victim {
            ctx.current_target = Some(victim);
            let view = map.player(victim).map_or_else(
                || map.creature(victim).map(|c| (&c.unit, Some(c.info.entry))),
                |p| Some((&p.unit, None)),
            );
            if let Some((target, entry)) = view {
                ctx.target_health_pct = pct(target.health(), target.max_health());
                ctx.target_is_player = entry.is_none();
                ctx.target_creature_entry = entry.unwrap_or(0);
                let a = unit.world.position();
                let b = target.world.position();
                ctx.distance_to_target =
                    ((a.x - b.x).powi(2) + (a.y - b.y).powi(2) + (a.z - b.z).powi(2)).sqrt();
                if let Some(spell_id) = map.bot_casting_spell(victim) {
                    ctx.target_is_casting = true;
                    ctx.target_cast_spell_id = spell_id;
                }
            }
            let (ratio, throttle) = self.bot_threat_ratio(map, guid_low, victim);
            ctx.threat_ratio = ratio;
            ctx.should_throttle = throttle;
        }

        self.evaluate_bot_party(&mut ctx, map, guid_low, &pct);

        self.evaluate_bot_formation(&mut ctx, map, guid_low, unit.world.position());
        ctx
    }

    /// Bot chat delivery: universal language, party fan-out to the whole
    /// group, guild through the normal guild chat path.
    /// Local-hour helper for peak scaling (UTC hour + timezone offset).
    fn bot_local_hour(&self) -> u32 {
        let offset = i64::from(self.config.bot_population.timezone_offset);
        u32::try_from((unix_now_i64() / 3600 + offset).rem_euclid(24)).unwrap_or(0)
    }

    /// Bot population + director update (absolute deadlines; the director
    /// runs off the auction timer's interval).
    fn update_bot_population(&mut self) {
        use mangos_spells::SpellRng as _;
        let mut rng = WorldRng::from_entropy();
        let mut pick = |lo: u32, hi: u32| {
            #[allow(clippy::cast_possible_wrap, clippy::cast_sign_loss)]
            {
                rng.irand(lo as i32, hi as i32) as u32
            }
        };
        let now_ms = self.bot_now_ms();
        let pending = std::mem::take(&mut self.pending_bot_logins);
        for guid in pending {
            self.login_bot(guid);
        }
        let hour = self.bot_local_hour();
        for action in self.bot_population.update(now_ms, hour, &mut pick) {
            match action {
                mangos_bots::population::PopulationAction::Login(guid) => {
                    self.login_bot(guid);
                }
                mangos_bots::population::PopulationAction::Logout(guid) => {
                    self.logout_bot(guid);
                }
            }
        }
        if self.bot_director.due(now_ms) {
            self.run_bot_director_cycle(&mut pick);
        }
        self.update_guild_bots(now_ms, &mut pick);
    }

    /// Guild-bot update + one-shot bootstrap (roster personalities,
    /// guild population).
    fn update_guild_bots(&mut self, now_ms: u64, pick: &mut (dyn FnMut(u32, u32) -> u32 + '_)) {
        if !self.guild_bots_bootstrapped {
            self.guild_bots_bootstrapped = true;
            for info in self.guild_bots.roster() {
                self.bot_chat.set_personality(info.guid, info.personality);
            }
            self.populate_guild_bots();
        }
        let offset = i64::from(self.guild_bots.config.presence_timezone_offset);
        let hour = u32::try_from((unix_now_i64() / 3600 + offset).rem_euclid(24)).unwrap_or(0);
        for action in self.guild_bots.update(now_ms, hour, pick) {
            use mangos_bots::guild_bots::GuildBotAction;
            match action {
                GuildBotAction::LoginPresence(guid) => {
                    if self.player_session.contains_key(&guid) {
                        let name = self
                            .guild_bots
                            .bot_info(guid)
                            .map(|info| info.name.clone())
                            .unwrap_or_default();
                        self.log.out(
                            Level::Minimal,
                            &format!(
                                "[GuildBotMgr] Presence login skip (already in world): {name} (GUID {guid})"
                            ),
                        );
                    } else if self.login_bot(guid) {
                        self.guild_bots.set_online(guid, true);
                        let name = self
                            .guild_bots
                            .bot_info(guid)
                            .map(|info| info.name.clone())
                            .unwrap_or_default();
                        self.log.out(
                            Level::Minimal,
                            &format!("[GuildBotMgr] Presence login: {name} (GUID {guid})"),
                        );
                    } else {
                        let name = self
                            .guild_bots
                            .bot_info(guid)
                            .map(|info| info.name.clone())
                            .unwrap_or_default();
                        self.log.out(
                            Level::Minimal,
                            &format!(
                                "[GuildBotMgr] Presence login FAILED: {name} (GUID {guid}) \u{2014} AddBot returned false"
                            ),
                        );
                    }
                }
                GuildBotAction::LogoutPresence(guid) => {
                    if self.logout_bot(guid) {
                        self.guild_bots.set_online(guid, false);
                        let name = self
                            .guild_bots
                            .bot_info(guid)
                            .map(|info| info.name.clone())
                            .unwrap_or_default();
                        self.log.out(
                            Level::Minimal,
                            &format!("[GuildBotMgr] Presence logout: {name}"),
                        );
                    }
                }
                GuildBotAction::SyncLevels => self.sync_guild_bot_levels(pick),
            }
        }
    }

    /// `PopulateBotsIntoGuild` (idempotent; also the
    /// `.guildraid fill` body via `DetectAndPopulateGuild`).
    fn populate_guild_bots(&mut self) {
        let guild_id = self.guild_bots.guild_id;
        if guild_id == 0 || !self.guild_bots.config.enabled {
            return;
        }
        if !self.guilds.contains_key(&guild_id) {
            self.log.out(
                Level::Error,
                &format!("[GuildBotMgr] Guild {guild_id} not found in GuildMgr."),
            );
            return;
        }
        let mut added = 0u32;
        let roster: Vec<(u32, mangos_bots::guild_bots::GuildBotRole)> = self
            .guild_bots
            .roster()
            .iter()
            .map(|info| (info.guid, info.role))
            .collect();
        for (guid, role) in roster {
            if self.player_guild.contains_key(&guid) {
                continue;
            }
            let Some(stats) = self.member_stats_for(guid) else {
                self.log.out(
                    Level::Error,
                    &format!("[GuildBotMgr] Failed to add bot {guid} to guild: status 1"),
                );
                continue;
            };
            let note = match role {
                mangos_bots::guild_bots::GuildBotRole::Tank => "Tank",
                mangos_bots::guild_bots::GuildBotRole::Healer => "Healer",
                mangos_bots::guild_bots::GuildBotRole::Dps => "DPS",
            }
            .to_owned();
            let now = u64::try_from(unix_now_i64()).unwrap_or(0);
            let Some(guild) = self.guilds.get_mut(&guild_id) else {
                return;
            };
            if let Some(fx) = guild.add_member(stats, 2, now) {
                self.player_guild.insert(guid, guild_id);
                self.apply_guild_fx(fx);
                if let Some(guild) = self.guilds.get_mut(&guild_id) {
                    let fx = guild.set_pnote(guid, note);
                    self.apply_guild_fx(fx);
                }
                added += 1;
            }
        }
        if added > 0 {
            self.log.out(
                Level::Minimal,
                &format!("[GuildBotMgr] Added {added} bots to guild {guild_id}."),
            );
            self.guild_roster_broadcast(guild_id);
        }
    }

    /// `SyncBotLevels`: roster levels track the guild
    /// leader ±3 (DB + roster slot).
    fn sync_guild_bot_levels(&mut self, pick: &mut (dyn FnMut(u32, u32) -> u32 + '_)) {
        let guild_id = self.guild_bots.guild_id;
        let Some(guild) = self.guilds.get(&guild_id) else {
            return;
        };
        let leader_low = guild.leader_low();
        let leader_level = self
            .player_map
            .get(&leader_low)
            .and_then(|id| self.maps.get(id))
            .and_then(|map| map.player(player_guid(leader_low)))
            .map(|player| player.unit.level())
            .or_else(|| match self.deps.guild_bot.character_level(leader_low) {
                Ok(level) => level,
                Err(e) => {
                    self.log.out(
                        Level::Error,
                        &format!("guild leader level read failed: {e}"),
                    );
                    None
                }
            })
            .unwrap_or(0);
        if leader_level == 0 {
            return;
        }
        let mut updated = 0u32;
        let guids: Vec<u32> = self
            .guild_bots
            .roster()
            .iter()
            .map(|info| info.guid)
            .collect();
        for guid in guids {
            let offset = i64::from(pick(0, 6)) - 3;
            let target = u32::try_from((i64::from(leader_level) + offset).clamp(1, 60))
                .unwrap_or(leader_level);
            let current = match self.deps.guild_bot.character_level(guid) {
                Ok(Some(level)) => level,
                Ok(None) => continue,
                Err(e) => {
                    self.log
                        .out(Level::Error, &format!("guild bot level read failed: {e}"));
                    continue;
                }
            };
            if current == target {
                continue;
            }
            if let Some(guild) = self.guilds.get_mut(&guild_id) {
                guild.set_member_level(guid, u8::try_from(target).unwrap_or(255));
            }
            if let Err(e) = self.deps.guild_bot.set_character_level(guid, target) {
                self.log
                    .out(Level::Error, &format!("guild bot level write failed: {e}"));
                continue;
            }
            updated += 1;
        }
        if updated > 0 {
            self.log.out(
                Level::Detail,
                &format!(
                    "[GuildBotMgr] Synced {updated} bot levels to GM level {leader_level} (\u{b1}3)."
                ),
            );
            self.guild_roster_broadcast(guild_id);
        }
    }

    fn run_bot_director_cycle(&mut self, pick: &mut (dyn FnMut(u32, u32) -> u32 + '_)) {
        // Humans: real sessions with account < 100, in a map.
        let mut humans = Vec::new();
        for entry in self.sessions.values() {
            if entry.auth.account_id >= 100 {
                continue;
            }
            let Some(low) = entry.player_guid else {
                continue;
            };
            let guid = player_guid(low);
            let Some(map) = self.player_map.get(&low).and_then(|id| self.maps.get(id)) else {
                continue;
            };
            let Some(player) = map.player(guid) else {
                continue;
            };
            humans.push(mangos_bots::director::HumanInfo {
                level: player.unit.level(),
                zone: map.player_zone_id(guid),
                name: self
                    .player_name_race_of(low)
                    .map(|(name, _)| name)
                    .unwrap_or_default(),
            });
        }
        let (lines, chances) = self.bot_director.run_cycle(&humans, pick);
        for line in lines {
            self.log.out(Level::Detail, &line);
        }
        for (guid, chance) in &chances {
            self.bot_population.set_chance(*guid, *chance);
        }
        if let Err(e) = self.deps.playerbot.update_chances(&chances) {
            self.log.out(
                Level::Error,
                &format!("playerbot chance update failed: {e}"),
            );
        }
    }

    /// `DynamicBotAI::BeforeAddToMap` relocation:
    /// assigned crowd bots spawn inside their zone
    /// (same-map teleport; cross-map assignment
    /// waits for player map transfer).
    fn apply_director_assignment(&mut self, guid_low: u32, map_key: MapKey) {
        let Some(assignment) = self.bot_director.assignment(guid_low) else {
            return;
        };
        if assignment.target_map != map_key.map_id {
            self.log.out(
                Level::Detail,
                &format!(
                    "[BotDirector] bot {guid_low} assignment map {} != spawn map {}; relocation deferred",
                    assignment.target_map, map_key.map_id
                ),
            );
            return;
        }
        let guid = player_guid(guid_low);
        let target = mangos_movement::movement_info::Position {
            x: assignment.target_x,
            y: assignment.target_y,
            z: assignment.target_z,
            o: 0.0,
        };
        if let Some(map) = self.maps.get_mut(&map_key) {
            map.teleport_unit_within_map(guid, target);
        }
        self.drain_map_events();
    }

    /// Monotonic bot clock (`getMSTime`-style).
    fn bot_now_ms(&self) -> u64 {
        u64::try_from(self.started.elapsed().as_millis()).unwrap_or(u64::MAX)
    }

    /// `BotChatInfo` snapshots for every in-world bot.
    fn bot_chat_infos(&self) -> Vec<mangos_bots::chat::BotChatInfo> {
        const CITY_ZONES: [u32; 6] = [1519, 1537, 1657, 1637, 1638, 1497];
        let mut infos = Vec::new();
        for bot in self.bots.values().filter(|b| b.in_world) {
            let guid = player_guid(bot.guid_low);
            let Some(map) = self
                .player_map
                .get(&bot.guid_low)
                .and_then(|id| self.maps.get(id))
            else {
                continue;
            };
            let Some(player) = map.player(guid) else {
                continue;
            };
            let race = player.unit.race();
            infos.push(mangos_bots::chat::BotChatInfo {
                guid,
                class_id: player.unit.class(),
                level: player.unit.level(),
                is_alive: player.unit.is_alive(),
                in_city: CITY_ZONES.contains(&map.player_zone_id(guid)),
                is_alliance: self.team_id_for_race(race) == 7,
                guild_id: self.player_guild.get(&bot.guid_low).copied().unwrap_or(0),
                party: self.player_group.get(&bot.guid_low).copied(),
            });
        }
        infos
    }

    /// `BotChatManager::Update` + `BotServiceMgr::Update`.
    fn update_bot_chat_and_services(&mut self) {
        use mangos_spells::SpellRng as _;
        let now_ms = self.bot_now_ms();
        let infos = self.bot_chat_infos();
        let actions = {
            let mut rng = WorldRng::from_entropy();
            let mut pick = |lo: u32, hi: u32| {
                #[allow(clippy::cast_possible_wrap, clippy::cast_sign_loss)]
                {
                    rng.irand(lo as i32, hi as i32) as u32
                }
            };
            self.bot_chat.update(now_ms, &infos, &mut pick)
        };
        self.apply_chat_actions(actions);
        let now_unix = u64::try_from(unix_now_i64()).unwrap_or(0);
        self.bot_services.update(now_ms, now_unix);
    }

    /// Apply `ChatAction`s to the world.
    fn apply_chat_actions(&mut self, actions: Vec<mangos_bots::chat::ChatAction>) {
        use mangos_bots::chat::ChatAction;
        for action in actions {
            match action {
                ChatAction::Say { bot, kind, text } => {
                    self.bot_say(bot.counter(), kind, &text);
                }
                ChatAction::Whisper { bot, target, text } => {
                    self.bot_whisper(bot.counter(), target.counter(), &text);
                }
                ChatAction::TradeChannel { bot, text } => {
                    let bot_low = bot.counter();
                    let team = match self
                        .player_name_race_of(bot_low)
                        .map_or(0, |(_, race)| self.team_id_for_race(race))
                    {
                        7 => mangos_entities::unit::Team::Alliance,
                        1 => mangos_entities::unit::Team::Horde,
                        _ => mangos_entities::unit::Team::None,
                    };
                    let stores = Arc::clone(&self.deps.world_stores);
                    let mut outs = Vec::new();
                    if let Some(mgr) = self.channel_mgr_mut(team) {
                        outs = mgr
                            .get_join_channel("Trade - City", &stores.chat_channels)
                            .say_skip_check(bot_low, &text);
                    }
                    self.deliver_channel_outs(outs);
                }
                ChatAction::Emote { bot, emote_id } => {
                    if let Some(map) = self
                        .player_map
                        .get(&bot.counter())
                        .copied()
                        .and_then(|id| self.maps.get_mut(&id))
                    {
                        map.player_text_emote(bot, emote_id, emote_id, ObjectGuid::EMPTY);
                    }
                    self.drain_map_events();
                }
            }
        }
    }

    /// Whisper-to-bot routing (`OnWhisperReceived`):
    /// services, then buy, then generic delayed reply.
    fn route_bot_whisper(&mut self, sender_low: u32, bot_low: u32, text: &str) {
        use mangos_spells::SpellRng as _;
        let bot_guid = player_guid(bot_low);
        let sender_guid = player_guid(sender_low);
        let Some(info) = self
            .bot_chat_infos()
            .into_iter()
            .find(|i| i.guid.counter() == bot_low)
        else {
            return;
        };
        let svc_info = mangos_bots::services::ServiceBotInfo {
            guid: bot_guid,
            class_id: info.class_id,
            is_alliance: info.is_alliance,
        };
        let now_s = u64::try_from(unix_now_i64()).unwrap_or(0);
        let mut rng = WorldRng::from_entropy();
        let mut pick = |lo: u32, hi: u32| {
            #[allow(clippy::cast_possible_wrap, clippy::cast_sign_loss)]
            {
                rng.irand(lo as i32, hi as i32) as u32
            }
        };
        if let Some(actions) =
            self.bot_services
                .handle_service_whisper(svc_info, sender_guid, text, now_s, &mut pick)
        {
            self.apply_chat_actions(actions);
            return;
        }
        if let Some(actions) = self.bot_services.handle_buy_whisper(
            svc_info,
            sender_guid,
            text,
            now_s,
            &|item: u32, stack: u32| self.ah_bot.fair_buyout(item, stack),
        ) {
            self.apply_chat_actions(actions);
            return;
        }
        let reply = mangos_bots::chat::ChatCore::pick_whisper_response(text, &mut pick);
        if !reply.is_empty() {
            let delay_ms = u64::from(5000 + pick(0, 15_000));
            self.bot_chat
                .queue_whisper(bot_guid, sender_guid, reply, delay_ms, self.bot_now_ms());
        }
    }

    fn bot_say(&mut self, bot_low: u32, kind: mangos_bots::BotChatKind, text: &str) {
        use crate::chat::{chat_msg, language};
        use mangos_bots::BotChatKind;
        if text.is_empty() {
            return;
        }
        let guid = player_guid(bot_low);
        let bot_name = self
            .player_name_race_of(bot_low)
            .map_or_else(|| format!("Bot{bot_low}"), |(name, _)| name);
        match kind {
            BotChatKind::Say | BotChatKind::Yell => {
                let Some(map_id) = self.player_map.get(&bot_low).copied() else {
                    return;
                };
                let Some((alive, level)) = self.maps.get(&map_id).and_then(|map| {
                    map.player(guid)
                        .map(|player| (player.unit.is_alive(), player.unit.level()))
                }) else {
                    return;
                };
                if !alive {
                    return;
                }
                let yr = yell_range(
                    self.config.listen_range_yell,
                    level,
                    self.config.yell_range_linear_scale_max_level,
                    self.config.yell_range_quadratic_scale_max_level,
                    self.config.yell_range_min,
                );
                let (msg_type, range) = match kind {
                    BotChatKind::Say => (chat_msg::SAY, self.config.listen_range_say.min(yr)),
                    _ => (chat_msg::YELL, yr),
                };
                let packet =
                    crate::chat::build_chat_packet(msg_type, text, language::UNIVERSAL, 0, guid);
                if let Some(map) = self.maps.get_mut(&map_id) {
                    map.broadcast_packet_in_range(guid, range, false, &packet);
                }
                self.drain_map_events();
            }
            BotChatKind::Party => {
                let Some(group) = self
                    .player_group
                    .get(&bot_low)
                    .and_then(|key| self.groups.get(key))
                else {
                    return;
                };
                let packet = crate::chat::build_chat_packet(
                    chat_msg::PARTY,
                    text,
                    language::UNIVERSAL,
                    0,
                    guid,
                );
                for (guid_low, packet) in group.broadcast(&packet, None, None) {
                    if let Some(session_id) = self.player_session.get(&guid_low).copied() {
                        self.reply_packet(session_id, packet);
                    }
                }
                self.log.out(
                    Level::Detail,
                    &format!("BotChat: {bot_name} says in party: {text}"),
                );
            }
            BotChatKind::Guild => {
                let request = crate::chat::ChatRequest {
                    msg_type: chat_msg::GUILD,
                    lang: language::UNIVERSAL,
                    target: String::new(),
                    text: text.to_owned(),
                };
                self.on_guild_chat(guid, 0, &request);
                self.log.out(
                    Level::Detail,
                    &format!("BotChat: {bot_name} says in guild: {text}"),
                );
            }
            BotChatKind::Whisper(target) => {
                self.bot_whisper(bot_low, target.counter(), text);
            }
        }
    }

    /// `SendWhisperToPlayer`.
    fn bot_whisper(&mut self, bot_low: u32, target_low: u32, text: &str) {
        use crate::chat::{chat_msg, language};
        let Some(session_id) = self.player_session.get(&target_low).copied() else {
            return;
        };
        let packet = crate::chat::build_chat_packet(
            chat_msg::WHISPER,
            text,
            language::UNIVERSAL,
            0,
            player_guid(bot_low),
        );
        self.reply_packet(session_id, packet);
        let bot_name = self
            .player_name_race_of(bot_low)
            .map_or_else(|| format!("Bot{bot_low}"), |(name, _)| name);
        let target_name = self
            .player_name_race_of(target_low)
            .map_or_else(|| "?".to_owned(), |(name, _)| name);
        self.log.out(
            Level::Detail,
            &format!("BotChat: {bot_name} whispers to {target_name}: {text}"),
        );
    }

    /// Party greet for a freshly grouped bot.
    fn bot_party_greet(&mut self, bot_low: u32) {
        use mangos_spells::SpellRng as _;
        let Some(info) = self
            .bot_chat_infos()
            .into_iter()
            .find(|i| i.guid.counter() == bot_low)
        else {
            return;
        };
        let total_bots = self.bots.len();
        let now_s = self.bot_now_ms() / 1000;
        let actions = {
            let mut rng = WorldRng::from_entropy();
            let mut pick = |lo: u32, hi: u32| {
                #[allow(clippy::cast_possible_wrap, clippy::cast_sign_loss)]
                {
                    rng.irand(lo as i32, hi as i32) as u32
                }
            };
            self.bot_chat
                .on_bot_joined_group(info, now_s, total_bots, &mut pick)
        };
        self.apply_chat_actions(actions);
    }

    /// `PartyBotAI::AddToPlayerGroup` via the real
    /// invite/accept train so packets and DB writes
    /// match a player-accepted invite exactly.
    fn bot_join_leader_group(&mut self, bot_low: u32, leader_low: u32) {
        if bot_low == leader_low || self.player_group.contains_key(&bot_low) {
            return;
        }
        let Some(bot_session) = self.player_session.get(&bot_low).copied() else {
            return;
        };
        let key = if let Some(key) = self.player_group.get(&leader_low).copied() {
            key
        } else {
            let Some((leader_name, _)) = self.player_name_race_of(leader_low) else {
                return;
            };
            let key = self.alloc_group_key();
            self.groups
                .insert(key, Group::new_invite_shell(leader_low, leader_name));
            self.player_group_invite.insert(leader_low, key);
            self.refresh_leader_flag(leader_low);
            key
        };
        let invited = self
            .groups
            .get_mut(&key)
            .is_some_and(|group| group.add_invite(bot_low));
        if !invited {
            return;
        }
        self.player_group_invite.insert(bot_low, key);
        self.on_group_accept(bot_session, bot_low);
        if self.player_group.contains_key(&bot_low) {
            self.bot_party_greet(bot_low);
        }
    }

    /// Deferred `.partybot load` attachment, run at
    /// world entry: relocate near the leader (same
    /// map), follow, group, greet.
    fn apply_party_attach(&mut self, bot_low: u32) {
        let Some(pos) = self
            .pending_party_attach
            .iter()
            .position(|(bot, _)| *bot == bot_low)
        else {
            return;
        };
        let (_, leader_low) = self.pending_party_attach.remove(pos);
        if let (Some(bot_map), Some(leader_map)) = (
            self.player_map.get(&bot_low).copied(),
            self.player_map.get(&leader_low).copied(),
        ) {
            if bot_map == leader_map {
                let leader_pos = self.maps.get(&leader_map).and_then(|map| {
                    map.player(player_guid(leader_low))
                        .map(|p| p.unit.world.position())
                });
                if let Some(pos) = leader_pos {
                    let target = mangos_movement::movement_info::Position {
                        x: pos.x + 2.0,
                        y: pos.y,
                        z: pos.z,
                        o: pos.o,
                    };
                    if let Some(map) = self.maps.get_mut(&bot_map) {
                        map.teleport_unit_within_map(player_guid(bot_low), target);
                    }
                    self.drain_map_events();
                }
            }
        }
        self.bot_follow_master(bot_low, leader_low);
        self.bot_join_leader_group(bot_low, leader_low);
    }

    /// Raid-assembly attachment at world entry:
    /// roster role (locked) + follow + group join.
    fn apply_raid_attach(&mut self, bot_low: u32) {
        let Some(pos) = self
            .pending_raid_attach
            .iter()
            .position(|(bot, _, _)| *bot == bot_low)
        else {
            return;
        };
        let (_, leader_low, role) = self.pending_raid_attach.remove(pos);
        if let Some(bot) = self.bots.get_mut(&bot_low) {
            bot.role = role;
            bot.role_locked = true;
            Self::bot_build_sets(bot, &self.config.bot_tuning);
        }
        self.bot_follow_master(bot_low, leader_low);
        self.bot_join_leader_group(bot_low, leader_low);
    }

    /// Bot-add command (existing character by name; follow-the-invoker
    /// is the exemplar attachment).
    fn command_bot_add(&mut self, id: SessionId, args: &str) -> bool {
        let Some(name_token) = args.split_whitespace().next() else {
            return false;
        };
        let Some(name) = normalize_player_name(name_token) else {
            return false;
        };
        let data = match self.deps.social.player_data_by_name(&name) {
            Ok(data) => data,
            Err(e) => {
                self.log
                    .out(Level::Error, &format!("bot add lookup failed: {e}"));
                None
            }
        };
        let Some(data) = data else {
            self.send_sys_text(id, &format!("Player not found : '{name}'"));
            return true;
        };
        self.bot_population.mark_manual_add(data.guid_low);
        if !self.login_bot(data.guid_low) {
            self.send_sys_text(id, "[PlayerBotMgr] Unable to load bot.");
            return true;
        }
        if let Some(master_low) = self.actor_low(id) {
            self.bot_follow_master(data.guid_low, master_low);
        }
        // Party greet (`OnGroupMemberJoined`) when the
        // bot lands in a group immediately.
        if self.player_group.contains_key(&data.guid_low) {
            self.bot_party_greet(data.guid_low);
        }
        self.send_sys_text(
            id,
            &format!(
                "[PlayerBotMgr] Bot added : '{name}', GUID={}",
                data.guid_low
            ),
        );
        true
    }

    /// `HandleBotDeleteCommand`.
    fn command_bot_delete(&mut self, id: SessionId, args: &str) -> bool {
        let Some(name_token) = args.split_whitespace().next() else {
            self.send_sys_text(id, "Syntax : $playerName");
            return true;
        };
        let Some(name) = normalize_player_name(name_token) else {
            return false;
        };
        let data = self.deps.social.player_data_by_name(&name).ok().flatten();
        let Some(data) = data else {
            self.send_sys_text(id, &format!("Unable to find player: '{name}'"));
            return true;
        };
        if self.logout_bot(data.guid_low) {
            self.send_sys_text(
                id,
                &format!("Bot {name} (GUID:{}) disconnected.", data.guid_low),
            );
        } else {
            self.send_sys_text(
                id,
                &format!(
                    "Bot {name} (GUID:{}) : unable to disconnect.",
                    data.guid_low
                ),
            );
        }
        true
    }

    /// `HandleBotInfoCommand`.
    fn command_bot_info(&mut self, id: SessionId) -> bool {
        let online = self.sessions.values().filter(|e| !e.in_queue).count();
        let stats = self.bot_population.stats();
        self.send_sys_text(id, "-- PlayerBot stats --");
        self.send_sys_text(
            id,
            &format!(
                "Min:{} Max:{} Total:{}",
                stats.conf_min_online, stats.conf_max_online, stats.total_bots
            ),
        );
        self.send_sys_text(
            id,
            &format!(
                "Loading : {}, Online : {}, Chat : {}",
                stats.loading_count, stats.online_count, stats.online_chat
            ),
        );
        self.send_sys_text(
            id,
            &format!(
                "{}p + {}b = {}",
                online.saturating_sub(stats.online_count as usize),
                stats.online_count,
                online
            ),
        );
        true
    }

    /// `HandleBotStartCommand`.
    fn command_bot_start(&mut self, _id: SessionId) -> bool {
        self.bot_population.set_enabled(true);
        true
    }

    /// `HandleBotStopCommand` (`DeleteAll` + logout).
    fn command_bot_stop(&mut self, id: SessionId) -> bool {
        let guids: Vec<u32> = self.bots.keys().copied().collect();
        for guid in guids {
            self.logout_bot(guid);
        }
        self.send_sys_text(id, "All the bots have been unloaded.");
        true
    }

    /// `HandleBotAddRandomCommand`.
    fn command_bot_ranadd(&mut self, id: SessionId, args: &str) -> bool {
        use mangos_spells::SpellRng as _;
        let count: u32 = args
            .split_whitespace()
            .next()
            .and_then(|tok| tok.parse().ok())
            .unwrap_or(1);
        let mut rng = WorldRng::from_entropy();
        let mut pick = |lo: u32, hi: u32| {
            #[allow(clippy::cast_possible_wrap, clippy::cast_sign_loss)]
            {
                rng.irand(lo as i32, hi as i32) as u32
            }
        };
        for _ in 0..count {
            if let Some(guid) = self.bot_population.add_random(&mut pick) {
                self.login_bot(guid);
            }
        }
        self.send_sys_text(id, &format!("{count} bots added"));
        true
    }

    /// `HandleBotAddAllCommand`.
    fn command_bot_add_all(&mut self, id: SessionId) -> bool {
        for guid in self.bot_population.add_all() {
            self.login_bot(guid);
        }
        self.send_sys_text(id, "All bots have been loaded.");
        true
    }

    /// `HandlePartyBotLoadCommand`.
    fn command_partybot_load(&mut self, id: SessionId, args: &str) -> bool {
        let Some(name_token) = args.split_whitespace().next() else {
            return false;
        };
        let Some(name) = normalize_player_name(name_token) else {
            return false;
        };
        let data = match self.deps.social.player_data_by_name(&name) {
            Ok(data) => data,
            Err(e) => {
                self.log
                    .out(Level::Error, &format!("partybot load lookup failed: {e}"));
                None
            }
        };
        let Some(data) = data else {
            self.send_sys_text(id, "Player not found.");
            return false;
        };
        if self.player_session.contains_key(&data.guid_low) {
            self.send_sys_text(id, "Player is already online!");
            return false;
        }
        let Some(leader_low) = self.actor_low(id) else {
            return false;
        };
        if self
            .player_group
            .get(&leader_low)
            .and_then(|key| self.groups.get(key))
            .is_some_and(Group::is_full)
        {
            self.send_sys_text(id, "Cannot add more bots. Group is full.");
            return false;
        }
        if !self.login_bot(data.guid_low) {
            self.send_sys_text(id, "Error spawning bot.");
            return false;
        }
        self.pending_party_attach.push((data.guid_low, leader_low));
        self.send_sys_text(id, &format!("Loading {name} as party bot."));
        true
    }

    /// Invoker's selected unit guid, if any.
    fn selected_unit_low(&self, actor_low: u32) -> Option<ObjectGuid> {
        let guid = self
            .player_map
            .get(&actor_low)
            .and_then(|mid| self.maps.get(mid))
            .and_then(|map| map.player(player_guid(actor_low)))
            .map(|player| {
                player
                    .unit
                    .world
                    .object
                    .values()
                    .get_guid(mangos_protocol::update_field_table::offsets::UNIT_FIELD_TARGET)
            })?;
        (guid != ObjectGuid::EMPTY).then_some(guid)
    }

    /// `HandlePartyBotAttackStartCommand`.
    fn command_partybot_attackstart(&mut self, id: SessionId) -> bool {
        let Some(actor_low) = self.actor_low(id) else {
            return false;
        };
        let Some(target) = self
            .selected_unit_low(actor_low)
            .filter(|guid| guid.counter() != actor_low || !guid.is_player())
        else {
            self.send_sys_text(id, "You must select a character or creature.");
            return false;
        };
        let Some(key) = self.player_group.get(&actor_low).copied() else {
            self.send_sys_text(id, "You are not in a group.");
            return false;
        };
        let members: Vec<u32> = self.groups.get(&key).map_or_else(Vec::new, |group| {
            group.members().iter().map(|slot| slot.guid_low).collect()
        });
        let target_name = self
            .player_map
            .get(&actor_low)
            .and_then(|mid| self.maps.get(mid))
            .map(|map| map.object_name(target))
            .unwrap_or_default();
        for member in members {
            if member == actor_low || !self.bots.contains_key(&member) {
                continue;
            }
            self.bot_attack_start(member, target);
        }
        self.send_sys_text(
            id,
            &format!("All party bots are now attacking {target_name}."),
        );
        true
    }

    /// `HandlePartyBotAttackStopCommand`.
    fn command_partybot_attackstop(&mut self, id: SessionId) -> bool {
        let Some(actor_low) = self.actor_low(id) else {
            return false;
        };
        let Some(target) = self.selected_unit_low(actor_low) else {
            self.send_sys_text(id, "You must select a character or creature.");
            return false;
        };
        let Some(key) = self.player_group.get(&actor_low).copied() else {
            self.send_sys_text(id, "You are not in a group.");
            return false;
        };
        let members: Vec<u32> = self.groups.get(&key).map_or_else(Vec::new, |group| {
            group.members().iter().map(|slot| slot.guid_low).collect()
        });
        let target_name = self
            .player_map
            .get(&actor_low)
            .and_then(|mid| self.maps.get(mid))
            .map(|map| map.object_name(target))
            .unwrap_or_default();
        for member in members {
            if member == actor_low || !self.bots.contains_key(&member) {
                continue;
            }
            if let Some(map) = self
                .player_map
                .get(&member)
                .copied()
                .and_then(|mid| self.maps.get_mut(&mid))
            {
                map.attack_stop(player_guid(member));
            }
        }
        self.drain_map_events();
        self.send_sys_text(
            id,
            &format!("All party bots have stopped attacking {target_name}."),
        );
        true
    }

    /// Mark-command target resolution: named group
    /// member, else selected player, else empty
    /// (group-wide). Errors already messaged on
    /// `Some(false)`... returns None on hard error.
    fn mark_targets(
        &mut self,
        id: SessionId,
        actor_low: u32,
        name_arg: Option<&str>,
    ) -> Option<Vec<u32>> {
        let mut targets: Vec<u32> = Vec::new();
        if let Some(name_arg) = name_arg {
            if let Some(key) = self.player_group.get(&actor_low).copied() {
                if let Some(group) = self.groups.get(&key) {
                    for slot in group.members() {
                        if slot.guid_low != actor_low
                            && self
                                .player_name_race_of(slot.guid_low)
                                .is_some_and(|(name, _)| name == name_arg)
                        {
                            targets.push(slot.guid_low);
                        }
                    }
                }
            }
            if targets.is_empty() {
                self.send_sys_text(id, &format!("Bot '{name_arg}' not found in your group."));
                return None;
            }
        } else if let Some(selected) = self
            .selected_unit_low(actor_low)
            .filter(|guid| guid.is_player() && guid.counter() != actor_low)
        {
            targets.push(selected.counter());
        }
        Some(targets)
    }

    /// Shared `ccmark`/`focusmark` body.
    fn command_partybot_mark(&mut self, id: SessionId, args: &str, focus: bool) -> bool {
        const MARKS: [(&str, u8); 8] = [
            ("star", 0),
            ("circle", 1),
            ("diamond", 2),
            ("triangle", 3),
            ("moon", 4),
            ("square", 5),
            ("cross", 6),
            ("skull", 7),
        ];
        let mut parts = args.split_whitespace();
        let Some(mark_arg) = parts.next() else {
            self.send_sys_text(
                id,
                if focus {
                    "Syntax: .partybot focusmark <mark> [botname]"
                } else {
                    "Syntax: .partybot ccmark <mark> [botname]"
                },
            );
            return false;
        };
        let Some((_, mark)) = MARKS.iter().find(|(name, _)| *name == mark_arg) else {
            self.send_sys_text(id, "Invalid mark.");
            return false;
        };
        let mark = *mark;
        let Some(actor_low) = self.actor_low(id) else {
            return false;
        };
        let Some(targets) = self.mark_targets(id, actor_low, parts.next()) else {
            return false;
        };
        let verb = if focus { "focus" } else { "CC" };
        if targets.is_empty() {
            let Some(key) = self.player_group.get(&actor_low).copied() else {
                self.send_sys_text(id, "You are not in a group.");
                return false;
            };
            let members: Vec<u32> = self.groups.get(&key).map_or_else(Vec::new, |group| {
                group.members().iter().map(|slot| slot.guid_low).collect()
            });
            for member in members {
                if member == actor_low {
                    continue;
                }
                if let Some(bot) = self.bots.get_mut(&member) {
                    let list = if focus {
                        &mut bot.focus_marks
                    } else {
                        &mut bot.cc_marks
                    };
                    if !list.contains(&mark) {
                        list.push(mark);
                    }
                }
            }
            self.send_sys_text(id, &format!("All party bots will {verb} {mark_arg}."));
            return true;
        }
        for target in targets {
            let name = self
                .player_name_race_of(target)
                .map(|(name, _)| name)
                .unwrap_or_default();
            let Some(bot) = self.bots.get_mut(&target) else {
                self.send_sys_text(id, "Target is not a party bot.");
                return false;
            };
            let list = if focus {
                &mut bot.focus_marks
            } else {
                &mut bot.cc_marks
            };
            if list.contains(&mark) {
                self.send_sys_text(id, &format!("{name} already has {verb} {mark_arg}."));
                return false;
            }
            list.push(mark);
            self.send_sys_text(id, &format!("{name} will {verb} {mark_arg}."));
        }
        true
    }

    /// `HandlePartyBotClearMarksCommand`.
    fn command_partybot_clearmarks(&mut self, id: SessionId, args: &str) -> bool {
        let Some(actor_low) = self.actor_low(id) else {
            return false;
        };
        let Some(targets) = self.mark_targets(id, actor_low, args.split_whitespace().next()) else {
            return false;
        };
        if targets.is_empty() {
            let Some(key) = self.player_group.get(&actor_low).copied() else {
                self.send_sys_text(id, "You are not in a group.");
                return false;
            };
            let members: Vec<u32> = self.groups.get(&key).map_or_else(Vec::new, |group| {
                group.members().iter().map(|slot| slot.guid_low).collect()
            });
            for member in members {
                if let Some(bot) = self.bots.get_mut(&member) {
                    bot.cc_marks.clear();
                    bot.focus_marks.clear();
                }
            }
            self.send_sys_text(id, "All mark assignments cleared for all party bots.");
            return true;
        }
        for target in targets {
            let name = self
                .player_name_race_of(target)
                .map(|(name, _)| name)
                .unwrap_or_default();
            let Some(bot) = self.bots.get_mut(&target) else {
                self.send_sys_text(id, "Target is not a party bot.");
                return false;
            };
            bot.cc_marks.clear();
            bot.focus_marks.clear();
            self.send_sys_text(id, &format!("All mark assignments cleared for {name}."));
        }
        true
    }

    /// `HandlePartyBotSetRoleCommand` (selection =
    /// invoker's `UNIT_FIELD_TARGET`).
    fn command_partybot_setrole(&mut self, id: SessionId, args: &str) -> bool {
        let role_str = args.trim();
        let Some(leader_low) = self.actor_low(id) else {
            return false;
        };
        let target_low = self
            .player_map
            .get(&leader_low)
            .and_then(|mid| self.maps.get(mid))
            .and_then(|map| map.player(player_guid(leader_low)))
            .map(|player| {
                player
                    .unit
                    .world
                    .object
                    .values()
                    .get_guid(mangos_protocol::update_field_table::offsets::UNIT_FIELD_TARGET)
                    .counter()
            });
        let Some(target_low) = target_low.filter(|low| *low != 0) else {
            self.send_sys_text(id, "You must select a character.");
            return false;
        };
        let role = match role_str {
            "tank" => Some(mangos_bots::BotRole::Tank),
            "healer" => Some(mangos_bots::BotRole::Healer),
            "meleedps" => Some(mangos_bots::BotRole::MeleeDps),
            "rangedps" => Some(mangos_bots::BotRole::RangeDps),
            "dps" => self.bots.get(&target_low).map(|bot| {
                if matches!(bot.class_id, 3 | 8 | 9) {
                    mangos_bots::BotRole::RangeDps
                } else {
                    mangos_bots::BotRole::MeleeDps
                }
            }),
            _ => None,
        };
        let Some(role) = role else {
            return false;
        };
        let Some(bot) = self.bots.get_mut(&target_low) else {
            self.send_sys_text(id, "Target is not a party bot.");
            return false;
        };
        bot.role = role;
        bot.role_locked = true;
        Self::bot_build_sets(bot, &self.config.bot_tuning);
        let name = self
            .player_name_race_of(target_low)
            .map(|(name, _)| name)
            .unwrap_or_default();
        self.send_sys_text(id, &format!("{name} is now a {role_str}."));
        true
    }

    fn guild_bots_disabled(&mut self, id: SessionId) -> bool {
        if self.guild_bots.config.enabled {
            return false;
        }
        self.send_sys_text(id, "Guild bot system is disabled.");
        true
    }

    /// `HandleGuildRaidFillCommand`.
    fn command_guildraid_fill(&mut self, id: SessionId) -> bool {
        if self.guild_bots_disabled(id) {
            return true;
        }
        self.populate_guild_bots();
        if self.guild_bots.guild_id == 0 {
            self.send_sys_text(
                id,
                "No guild found. Create a guild first using a Guild Charter.",
            );
        } else {
            self.send_sys_text(
                id,
                &format!(
                    "Guild roster populated. {} bots in roster.",
                    self.guild_bots.roster().len()
                ),
            );
        }
        true
    }

    /// `HandleGuildRaidAssembleCommand` + `AssembleRaid`.
    fn command_guildraid_assemble(&mut self, id: SessionId) -> bool {
        let Some(leader_low) = self.actor_low(id) else {
            return false;
        };
        if self.guild_bots_disabled(id) {
            return true;
        }
        if self.guild_bots.guild_id == 0 {
            self.populate_guild_bots();
            if self.guild_bots.guild_id == 0 {
                self.send_sys_text(id, "No guild bots available to assemble.");
                return true;
            }
        }
        let mut spawned = 0u32;
        let roster: Vec<(u32, mangos_bots::BotRole)> = self
            .guild_bots
            .roster()
            .iter()
            .filter(|info| info.raid_assigned && info.active && !info.online)
            .map(|info| (info.guid, mangos_bots::guild_bots::behavior_role(info)))
            .collect();
        for (guid, role) in roster {
            if self.player_session.contains_key(&guid) {
                continue;
            }
            if self.login_bot(guid) {
                self.guild_bots.set_online(guid, true);
                self.pending_raid_attach.push((guid, leader_low, role));
                spawned += 1;
            }
        }
        let leader_name = self
            .player_name_race_of(leader_low)
            .map(|(name, _)| name)
            .unwrap_or_default();
        self.log.out(
            Level::Minimal,
            &format!(
                "[GuildBotMgr] Assembled raid: {spawned} guild bots spawned for {leader_name}."
            ),
        );
        if spawned > 0 {
            self.send_sys_text(
                id,
                &format!(
                    "Assembling guild raid ({} bots assigned).",
                    self.guild_bots.online_count()
                ),
            );
        } else {
            self.send_sys_text(id, "No guild bots available to assemble.");
        }
        true
    }

    /// `HandleGuildRaidDisbandCommand` + `DisbandRaid`.
    fn command_guildraid_disband(&mut self, id: SessionId) -> bool {
        if self.actor_low(id).is_none() {
            return false;
        }
        let mut dismissed = 0u32;
        let online: Vec<u32> = self
            .guild_bots
            .roster()
            .iter()
            .filter(|info| info.online)
            .map(|info| info.guid)
            .collect();
        for guid in online {
            self.pending_raid_attach.retain(|(b, _, _)| *b != guid);
            if self.logout_bot(guid) {
                self.guild_bots.set_online(guid, false);
                dismissed += 1;
            }
        }
        self.log.out(
            Level::Minimal,
            &format!("[GuildBotMgr] Disbanded raid: {dismissed} guild bots dismissed."),
        );
        if dismissed > 0 {
            self.send_sys_text(id, "Guild raid disbanded.");
        } else {
            self.send_sys_text(id, "No guild bots online to disband.");
        }
        true
    }

    /// `HandleGuildRaidCheckCommand`.
    fn command_guildraid_check(&mut self, id: SessionId) -> bool {
        if self.guild_bots_disabled(id) {
            return true;
        }
        let (tanks, healers, melee, ranged, mark, fort, kings, trueshot) =
            self.guild_bots.raid_composition();
        self.send_sys_text(
            id,
            &format!(
                "Raid composition: {tanks} tanks, {healers} healers, {melee} melee DPS, {ranged} ranged DPS ({} total)",
                tanks + healers + melee + ranged
            ),
        );
        if !fort {
            self.send_sys_text(id, "  WARNING: No Priest for Fortitude!");
        }
        if !mark {
            self.send_sys_text(id, "  WARNING: No Druid for Mark of the Wild!");
        }
        if !kings {
            self.send_sys_text(id, "  WARNING: No Paladin for Blessings!");
        }
        if !trueshot {
            self.send_sys_text(id, "  WARNING: No Hunter for Trueshot Aura!");
        }
        true
    }

    /// `HandleGuildRosterCommand`.
    fn command_guildraid_roster(&mut self, id: SessionId) -> bool {
        if self.guild_bots_disabled(id) {
            return true;
        }
        self.send_sys_text(
            id,
            &format!("Guild Roster ({} bots):", self.guild_bots.roster().len()),
        );
        let lines: Vec<String> = self
            .guild_bots
            .roster()
            .iter()
            .map(|info| {
                let class_name = Self::BOT_CLASS_NAMES
                    .get(usize::from(info.class_id))
                    .copied()
                    .unwrap_or("Unknown");
                format!(
                    "  {}{} - {} {} ({}) - GS: {:.0}",
                    if info.raid_assigned { "[R] " } else { "    " },
                    info.name,
                    class_name,
                    info.spec,
                    Self::BOT_ROLE_NAMES[info.role as usize],
                    info.gear_score
                )
            })
            .collect();
        for line in lines {
            self.send_sys_text(id, &line);
        }
        true
    }

    /// `HandleGuildBotInfoCommand`.
    fn command_guildraid_botinfo(&mut self, id: SessionId, args: &str) -> bool {
        let search = args.trim();
        if search.is_empty() {
            self.send_sys_text(id, "Usage: .guildraid botinfo <name>");
            return true;
        }
        if self.guild_bots_disabled(id) {
            return true;
        }
        let found = self
            .guild_bots
            .roster()
            .iter()
            .find(|info| info.name == search)
            .cloned();
        if let Some(info) = found {
            let class_name = Self::BOT_CLASS_NAMES
                .get(usize::from(info.class_id))
                .copied()
                .unwrap_or("Unknown");
            self.send_sys_text(id, &format!("{} - Level 60 {}", info.name, class_name));
            self.send_sys_text(
                id,
                &format!(
                    "  Spec: {} | Role: {}",
                    info.spec,
                    Self::BOT_ROLE_NAMES[info.role as usize]
                ),
            );
            self.send_sys_text(id, &format!("  Gear Score: {:.0}", info.gear_score));
            self.send_sys_text(
                id,
                &format!(
                    "  Raid Assigned: {} | Active: {}",
                    if info.raid_assigned { "Yes" } else { "No" },
                    if info.active { "Yes" } else { "No" }
                ),
            );
            self.send_sys_text(
                id,
                &format!("  Online: {}", if info.online { "Yes" } else { "No" }),
            );
        }
        true
    }

    /// `HandlePartyRoleCommand`.
    fn command_partyrole(&mut self, id: SessionId, args: &str) -> bool {
        let Some(actor_low) = self.actor_low(id) else {
            return false;
        };
        let arg = args.trim();
        if arg.is_empty() {
            match self.player_roles.get(&actor_low) {
                None => self.send_sys_text(
                    id,
                    "Your role is unset (bots use heuristics to identify you).",
                ),
                Some(mangos_bots::BotRole::Tank) => {
                    self.send_sys_text(id, "Your role is: tank.");
                }
                Some(mangos_bots::BotRole::Healer) => {
                    self.send_sys_text(id, "Your role is: healer.");
                }
                Some(_) => self.send_sys_text(id, "Your role is: dps."),
            }
            self.send_sys_text(id, "Usage: .partyrole tank|healer|dps|clear");
            return true;
        }
        match arg {
            "tank" => {
                self.player_roles
                    .insert(actor_low, mangos_bots::BotRole::Tank);
                self.send_sys_text(id, "Role set to tank. Bots will treat you as the tank.");
            }
            "healer" => {
                self.player_roles
                    .insert(actor_low, mangos_bots::BotRole::Healer);
                self.send_sys_text(
                    id,
                    "Role set to healer. Bots will not shield you in tank role.",
                );
            }
            "dps" => {
                self.player_roles
                    .insert(actor_low, mangos_bots::BotRole::MeleeDps);
                self.send_sys_text(
                    id,
                    "Role set to dps. Bots will not treat you as tank or healer.",
                );
            }
            "clear" => {
                self.player_roles.remove(&actor_low);
                self.send_sys_text(
                    id,
                    "Role cleared. Bots will use heuristics to identify your role.",
                );
            }
            _ => {
                self.send_sys_text(id, "Usage: .partyrole tank|healer|dps|clear");
                return false;
            }
        }
        true
    }

    /// `HandlePartyBotDebugCommand` minimum: toggles
    /// behaviour debug on every bot (selection-based
    /// targeting lands with selection state).
    fn command_partybot_debug(&mut self, id: SessionId) -> bool {
        if self.bots.is_empty() {
            self.send_sys_text(id, "Target is not a party bot.");
            return true;
        }
        let enabling = !self.bots.values().any(|bot| bot.debug);
        for bot in self.bots.values_mut() {
            bot.debug = enabling;
        }
        self.send_sys_text(
            id,
            &format!(
                "Behavior debug {} for all bots. Check Server.log.",
                if enabling { "ENABLED" } else { "DISABLED" }
            ),
        );
        true
    }

    /// Command parsing for a chat session: true when the text was consumed
    /// as a command attempt. Execution is inline (the actor is the world
    /// thread).
    fn parse_commands(&mut self, id: SessionId, text: &str) -> bool {
        let mut chars = text.chars();
        let Some(first) = chars.next() else {
            return false;
        };
        if first != '!' && first != '.' {
            return false;
        }
        if text.len() < 2 {
            return false;
        }
        let security = self
            .sessions
            .get(&id)
            .map_or(security::PLAYER, |entry| entry.auth.security);
        if security == security::PLAYER && !self.config.player_commands {
            return false;
        }
        if text.starts_with("..") || text.starts_with("!!") {
            return false;
        }
        self.execute_command(id, &text[1..]);
        true
    }

    /// Sends one system chat packet per non-empty line (blank lines
    /// collapse).
    fn send_sys_text(&mut self, id: SessionId, text: &str) {
        for line in text.split('\n') {
            if !line.is_empty() {
                self.reply_packet(id, build_sys_message(line));
            }
        }
    }

    /// Sends a localized system message with the session locale.
    fn send_sys_lang(&mut self, id: SessionId, lang_id: i32) {
        let locale = self.sessions.get(&id).map_or(0, |entry| entry.auth.locale);
        let text = self
            .strings
            .get(lang_id)
            .map_or("", |entry| entry.text(locale))
            .to_owned();
        self.send_sys_text(id, &text);
    }

    /// Sends a localized system message with one substitution.
    fn send_sys_lang_arg(&mut self, id: SessionId, lang_id: i32, arg: &str) {
        let locale = self.sessions.get(&id).map_or(0, |entry| entry.auth.locale);
        let text = self
            .strings
            .get(lang_id)
            .map_or("", |entry| entry.text(locale))
            .replacen("%s", arg, 1);
        self.send_sys_text(id, &text);
    }

    /// Emits a `commands::HelpOutput`.
    fn send_help_output(&mut self, id: SessionId, output: &crate::commands::HelpOutput) {
        for line in &output.lines {
            match line {
                crate::commands::HelpLine::Lang(lang_id) => self.send_sys_lang(id, *lang_id),
                crate::commands::HelpLine::LangArg(lang_id, arg) => {
                    self.send_sys_lang_arg(id, *lang_id, arg);
                }
                crate::commands::HelpLine::Text(text) => self.send_sys_text(id, text),
            }
        }
    }

    /// `ShowHelpForCommand(getCommandTable(), text)`.
    fn show_help(&mut self, id: SessionId, text: &str, security: u8, account_id: u32) -> bool {
        let output = self.commands.help_for(text, security, account_id);
        let found = output.found;
        self.send_help_output(id, &output);
        found
    }

    /// Help command.
    fn command_help(&mut self, id: SessionId, args: &str, security: u8, account_id: u32) {
        if args.is_empty() {
            self.show_help(id, "help", security, account_id);
            self.show_help(id, "", security, account_id);
        } else if !self.show_help(id, args, security, account_id) {
            self.send_sys_lang(id, crate::commands::LANG_NO_CMD);
        }
    }

    /// Command availability, GM logging, and dispatch. Handlers registered
    /// so far: `help` and `commands`; every other known command takes the
    /// handler-false path (help or syntax + subcommand list) until its
    /// handler lands. The DB-flags only-on-self/critical log extras depend
    /// on selection state the actor does not track yet.
    fn is_bot_command(name: &str) -> bool {
        name.starts_with("bot ")
            || name.starts_with("partybot ")
            || name == "partyrole"
            || name.starts_with("guildraid ")
            || name.starts_with("ahbot ")
    }

    /// Bot command family dispatch.
    fn execute_bot_command(&mut self, id: SessionId, name: &str, tail: &str) -> bool {
        match name {
            "ahbot update" => self.command_ahbot_update(id),
            "ahbot reload" => self.command_ahbot_reload(id),
            "bot add" => self.command_bot_add(id, tail),
            "bot delete" => self.command_bot_delete(id, tail),
            "bot info" => self.command_bot_info(id),
            "bot start" => self.command_bot_start(id),
            "bot stop" => self.command_bot_stop(id),
            "bot ranadd" => self.command_bot_ranadd(id, tail),
            "bot add_all" => self.command_bot_add_all(id),
            "partybot debug" => self.command_partybot_debug(id),
            "partybot load" => self.command_partybot_load(id, tail),
            "partybot setrole" => self.command_partybot_setrole(id, tail),
            "partybot attackstart" => self.command_partybot_attackstart(id),
            "partybot attackstop" => self.command_partybot_attackstop(id),
            "partybot ccmark" => self.command_partybot_mark(id, tail, false),
            "partybot focusmark" => self.command_partybot_mark(id, tail, true),
            "partybot clearmarks" => self.command_partybot_clearmarks(id, tail),
            "partyrole" => self.command_partyrole(id, tail),
            "guildraid fill" => self.command_guildraid_fill(id),
            "guildraid assemble" => self.command_guildraid_assemble(id),
            "guildraid disband" => self.command_guildraid_disband(id),
            "guildraid check" => self.command_guildraid_check(id),
            "guildraid roster" => self.command_guildraid_roster(id),
            "guildraid botinfo" => self.command_guildraid_botinfo(id, tail),
            _ => false,
        }
    }

    fn execute_command(&mut self, id: SessionId, text: &str) {
        use crate::commands::SearchResult;
        let (security, account_id) = self
            .sessions
            .get(&id)
            .map_or((security::PLAYER, 0), |entry| {
                (entry.auth.security, entry.account_id)
            });
        let outcome = self.commands.find(text, false);
        match outcome.result {
            SearchResult::Ok => {
                let Some(cmd) = self.commands.get(&outcome.path).cloned() else {
                    return;
                };
                if !self.commands.is_available(&cmd, security, account_id) {
                    self.send_sys_lang(id, crate::commands::LANG_COMMAND_UNAVAILABLE);
                    return;
                }
                if cmd.security > security::PLAYER {
                    self.log.out(
                        Level::Basic,
                        &format!(
                            "Command: {} [Account: {account_id}]",
                            if outcome.tail.is_empty() {
                                cmd.full_name.clone()
                            } else {
                                format!("{} {}", cmd.full_name, outcome.tail)
                            }
                        ),
                    );
                }
                let handled = match cmd.full_name.as_str() {
                    "help" => {
                        self.command_help(id, &outcome.tail, security, account_id);
                        true
                    }
                    "commands" => {
                        self.show_help(id, "", security, account_id);
                        true
                    }
                    _ if Self::is_bot_command(&cmd.full_name) => {
                        self.execute_bot_command(id, &cmd.full_name, &outcome.tail)
                    }
                    _ => false,
                };
                if !handled {
                    if cmd.help.is_empty() {
                        self.send_sys_lang(id, crate::commands::LANG_CMD_SYNTAX);
                    } else {
                        self.send_sys_text(id, &cmd.help.clone());
                    }
                    let show = if cmd.name.is_empty() && outcome.path.len() > 1 {
                        self.commands
                            .get(&outcome.path[..outcome.path.len() - 1])
                            .cloned()
                    } else {
                        Some(cmd.clone())
                    };
                    if let Some(show) = show
                        && !show.children.is_empty()
                        && let Some(list) =
                            self.commands
                                .subcommand_list(&show.children, security, account_id)
                    {
                        self.send_sys_lang_arg(id, crate::commands::LANG_SUBCMDS_LIST, show.name);
                        self.send_sys_text(id, &list);
                    }
                }
            }
            SearchResult::UnknownSubcommand => {
                self.send_sys_lang(id, crate::commands::LANG_NO_SUBCMD);
                if let Some(parent) = self.commands.get(&outcome.path).cloned() {
                    let output = self.commands.help_for_in(
                        &parent.children,
                        &outcome.tail,
                        false,
                        security,
                        account_id,
                    );
                    self.send_help_output(id, &output);
                }
            }
            SearchResult::Unknown => {
                self.send_sys_lang(id, crate::commands::LANG_NO_CMD);
            }
        }
    }

    /// `Player::TeamForRace` via the `ChrRaces` `TeamID` the
    /// materializer also uses (7 Alliance, 1 Horde, else 0).
    fn team_id_for_race(&self, race: u8) -> u32 {
        self.deps
            .race_class_dbc
            .races
            .get(&u32::from(race))
            .map_or(0, |entry| entry.team_id)
    }

    fn live_name_query_row(&self, guid: ObjectGuid) -> Option<NameQueryRow> {
        if !guid.is_player() {
            return None;
        }
        let &map_id = self.player_map.get(&guid.counter())?;
        let player = self.maps.get(&map_id)?.player(guid)?;
        Some(NameQueryRow {
            name: player.unit.world.name.clone(),
            race: player.unit.race(),
            gender: player.unit.gender(),
            class: player.unit.class(),
        })
    }

    fn disconnect(&mut self, id: SessionId) {
        // Anticheat counts finalize on disconnect; a kick action here is
        // moot (already leaving) but still logs.
        if self.config.anticheat.enabled
            && let Some(entry) = self.sessions.get_mut(&id)
            && entry.player_guid.is_some()
        {
            let (action, reason, _, _) = entry.anticheat.finalize(&self.config.anticheat);
            if action != 0 {
                self.log.out(
                    Level::Error,
                    &format!(
                        "MovementAnticheat: account {} Cheat: {reason} Action: {action} (disconnect)",
                        entry.account_id
                    ),
                );
            }
        }
        if let Some(entry) = self.sessions.get(&id) {
            let _ = entry.control.try_send(SessionControl::Disconnect);
        }
        self.remove(id);
    }

    /// Player-login opcode handler up to the async query dispatch: reads
    /// the character guid, refuses duplicate/invalid logins.
    fn on_player_login_opcode(&mut self, id: SessionId, packet: &WorldPacket) {
        let mut reader = packet.reader();
        let Ok(raw_guid) = reader.read_u64_le() else {
            self.bad_packet(id, opcode::CMSG_PLAYER_LOGIN);
            return;
        };
        let guid = ObjectGuid::from_raw(raw_guid);
        let refused = {
            let Some(entry) = self.sessions.get_mut(&id) else {
                return;
            };
            if (!self.config.world_available && entry.auth.security == security::PLAYER)
                || entry.player_loading
                || entry.player_guid.is_some()
                || !guid.is_player()
            {
                true
            } else {
                entry.player_loading = true;
                entry.loading_guid = Some(guid.counter());
                false
            }
        };
        if refused {
            let alive = self
                .sessions
                .get(&id)
                .is_some_and(|e| send_packet(e, build_character_login_failed()));
            if !alive {
                self.disconnect(id);
            }
            return;
        }
        self.begin_player_login(id, guid.counter());
    }

    /// Character-login completion: gates, per-character account data, then
    /// the map-independent packet train. Everything from the initial
    /// packets onward (including the online-presence writes) waits for
    /// the simulated world.
    #[allow(clippy::too_many_lines)]
    fn on_player_login_ready(
        &mut self,
        id: SessionId,
        guid_low: u32,
        load: Result<Option<Box<CharacterLoad>>, DbError>,
    ) {
        let load = match load {
            Ok(load) => load,
            Err(e) => {
                self.log
                    .out(Level::Error, &format!("character load failed: {e}"));
                None
            }
        };
        let Some(entry) = self.sessions.get_mut(&id) else {
            return;
        };
        if !entry.player_loading {
            return; // stale callback (C++ asserts this cannot happen)
        }
        entry.player_loading = false;
        entry.loading_guid = None;

        // Bot sessions carry synthetic account ids; their login holder is
        // keyed to the character's real account, so the ownership gate
        // compares against the row.
        let gate_account = if self.bot_sessions.contains_key(&id) {
            load.as_deref().map_or(entry.account_id, |l| l.row.account)
        } else {
            entry.account_id
        };
        match evaluate_load(load.as_deref(), gate_account) {
            LoginGate::Proceed => {}
            gate => {
                self.log.out(
                    Level::Error,
                    &format!(
                        "SESSION: player login refused for account {} guid {guid_low}: {gate:?}",
                        entry.account_id
                    ),
                );
                self.disconnect(id);
                return;
            }
        }
        let load = *load.expect("gate proceeded");

        entry
            .account_data
            .load(&load.account_data, PER_CHARACTER_CACHE_MASK);
        entry.player_guid = Some(guid_low);
        entry.core.set_player_state(true, true);

        // Presence write: online is set before the packet train.
        if let Err(e) = self.deps.presence.set_character_online(guid_low, true) {
            self.log
                .out(Level::Error, &format!("presence online write failed: {e}"));
        }

        // Materialize the aggregate and enter the map. The packet order is
        // kept: verify-world uses the materialized position (homebind
        // fallback may have moved the character).
        let account_data_packet = entry.account_data.build_md5_packet();
        let tutorials_packet = build_tutorial_flags(&entry.tutorials);
        let social_packets = [
            build_friend_list(&load.social),
            build_ignore_list(&load.social),
        ];
        let load_group_id = load.group_id;
        let loaded_zone = load.row.zone;
        let load_guild_id = load.guild.as_ref().map(|guild| guild.guild_id);
        let mut player = match self.materialize_player(load) {
            Ok(player) => player,
            Err(e) => {
                self.log.out(
                    Level::Error,
                    &format!("SESSION: materialize failed for guid {guid_low}: {e:?}"),
                );
                let _ = self.deps.presence.set_character_online(guid_low, false);
                self.disconnect(id);
                return;
            }
        };
        if player.homebind.synthesized && self.character_saving_allowed(id) {
            match self
                .deps
                .character_saver
                .insert_homebind(guid_low, homebind_row(&player))
            {
                Ok(()) => player.homebind.synthesized = false,
                Err(e) => self.log.out(
                    Level::Error,
                    &format!("synthesized homebind insert failed for guid {guid_low}: {e}"),
                ),
            }
        }
        let verify_position = player.unit.world.position();
        let map_id = player.unit.world.map_id;
        let bindpoint_packet =
            build_bindpoint_update(player.homebind.location, player.homebind.area_id);
        let initial_cooldowns = initial_spell_cooldowns(
            &player.deferred.spell_cooldowns,
            unix_now(),
            |spell| self.deps.world_stores.spells.spells.contains_key(&spell),
            |item| self.deps.world_stores.items.get(item).is_some(),
        );
        let default_spells = self.deps.world_stores.player_infos.default_spells(
            u32::from(player.unit.race()),
            u32::from(player.unit.class()),
        );
        let initial_spells_packet = build_initial_spells(
            &player.deferred.spells,
            default_spells,
            &initial_cooldowns,
            |spell| self.deps.world_stores.spells.spells.contains_key(&spell),
        );
        let action_buttons_packet = build_action_buttons(
            &player.deferred.actions,
            |spell| self.deps.world_stores.spells.spells.contains_key(&spell),
            |item| self.deps.world_stores.items.get(item).is_some(),
        );
        let factions_packet =
            build_initialize_factions(&self.deps.world_stores.factions.initial_slots(
                player.unit.race(),
                player.unit.class(),
                &player.deferred.reputation,
            ));
        self.enter_map(id, player);
        if let Some(entry) = self.sessions.get_mut(&id) {
            entry.cached_zone = loaded_zone;
        }

        let mut packets = vec![
            build_login_verify_world_at(map_id, verify_position),
            account_data_packet,
        ];
        packets.extend(social_packets);
        for line in motd_lines(&self.config.motd, self.config.wow_patch) {
            packets.push(build_sys_message(&line));
        }
        // SendInitialPacketsBeforeAddToMap, in C++ order:
        // rest start, bindpoint, tutorial flags (the client's
        // tutorial bitsets are null without them), initial
        // spells, action buttons (sent twice by the C++
        // login path), and game-time speed (the local mover
        // never advances without it).
        packets.push(build_set_rest_start());
        packets.push(bindpoint_packet);
        packets.push(tutorials_packet);
        packets.push(initial_spells_packet);
        packets.push(action_buttons_packet.clone());
        packets.push(action_buttons_packet);
        packets.push(factions_packet);
        packets.push(build_login_set_time_speed(time_bit_fields_now()));

        let entry = self.sessions.get(&id).expect("present");
        for packet in packets {
            if !send_packet(entry, packet) {
                self.disconnect(id);
                return;
            }
        }
        // The HI greeting goes out once per world entry, after the
        // verify-world + initial dump above (design §3.1).
        self.maybe_greet_wnl(id);
        // Map::add_player queued init-self before visibility creates.
        self.drain_map_events();
        // `Player::_LoadGroup` + `UpdatePlayerOnlineStatus`
        // at login completion: reattach the persisted
        // group (boot-loaded; the spawn index already
        // points at it, this validates against the
        // `group_member` row the load carried and updates
        // everyone), and normalize the leader flag (C++
        // `UpdateGroupLeaderFlag` runs unconditionally).
        if let Some(db_id) = load_group_id
            && let Some(key) = self.group_by_db_id.get(&db_id).copied()
            && self
                .groups
                .get(&key)
                .is_some_and(|group| group.is_member(guid_low))
        {
            self.player_group.insert(guid_low, key);
            self.group_send_update(key);
        }
        self.refresh_leader_flag(guid_low);
        // Guild login (then MOTD + signed-on broadcasts): attach the
        // boot-loaded guild or clear the materialized fields when it is
        // gone.
        if let Some(guild_id) = load_guild_id {
            let member = self.guilds.get(&guild_id).and_then(|guild| {
                guild
                    .rank_of(guid_low)
                    .map(|rank| (rank, guild.motd().to_owned()))
            });
            match member {
                Some((rank, motd)) => {
                    self.player_guild.insert(guid_low, guild_id);
                    self.apply_guild_fx(GuildFx {
                        fields: vec![crate::guild::GuildFieldUpdate {
                            guid_low,
                            guild_id,
                            rank_id: rank,
                        }],
                        ..GuildFx::default()
                    });
                    self.reply_packet(id, guild_event_packet(guild_event::MOTD, None, &[&motd]));
                    if let Some((player_name, _)) = self.player_name_race_of(guid_low)
                        && let Some(guild) = self.guilds.get(&guild_id)
                    {
                        let fx = guild.broadcast_event(
                            guild_event::SIGNED_ON,
                            Some(guid_low),
                            &[&player_name],
                        );
                        self.apply_guild_fx(fx);
                    }
                }
                None => {
                    self.apply_guild_fx(GuildFx {
                        fields: vec![crate::guild::GuildFieldUpdate {
                            guid_low,
                            guild_id: 0,
                            rank_id: 0,
                        }],
                        ..GuildFx::default()
                    });
                }
            }
        }
        // Mail tracking seed (login-time
        // `UpdateNextMailTimeAndUnreads`).
        let tracker = self
            .player_map
            .get(&guid_low)
            .and_then(|key| self.maps.get(key))
            .and_then(|map| map.player(player_guid(guid_low)))
            .map_or_else(MailTracker::default, |player| {
                MailTracker::recompute(&player.deferred.mails, unix_now_i64())
            });
        if let Some(entry) = self.sessions.get_mut(&id) {
            entry.mail_tracker = tracker;
        }
        self.log.out(
            Level::Debug,
            &format!("SESSION: player guid {guid_low} entered map {map_id}"),
        );
    }

    /// Starting items for a never-played character (inventory load came back
    /// empty): store each `playercreateinfo_item` in its best slot —
    /// equipment/bag slot first, then backpack stacks. Rows are created in
    /// the DB now and pushed into the load so materialization sees them.
    /// Subsets: no proficiency recheck (create rows are equippable by
    /// construction) and no second equip pass; ammo id rides the character
    /// row written at create.
    /// One starting-item DB row + load append.
    #[allow(clippy::too_many_arguments)]
    fn create_starting_row(
        &self,
        load: &mut CharacterLoad,
        owner: u32,
        item_id: u32,
        max_durability: u32,
        bag: u32,
        slot: u32,
        count: u32,
        charges: &str,
    ) -> bool {
        match self.deps.quest_reward.create_reward_item(
            owner,
            item_id,
            count,
            bag,
            slot,
            0,
            max_durability,
            charges,
        ) {
            Ok(item_guid) => {
                self.deps.world_stores.observe_item_guid(item_guid);
                load.inventory
                    .push(mangos_db::character_load::InventoryRow {
                        item: mangos_db::character_load::ItemInstanceRow {
                            creator_guid: 0,
                            gift_creator_guid: 0,
                            count,
                            duration: 0,
                            charges: charges.to_string(),
                            flags: 0,
                            enchantments: "0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0".to_string(),
                            random_property_id: 0,
                            #[allow(clippy::cast_possible_truncation)]
                            durability: max_durability as u16,
                            text: 0,
                            item_guid,
                            item_id,
                            generated_loot: 0,
                        },
                        bag,
                        #[allow(clippy::cast_possible_truncation)]
                        slot: slot as u8,
                    });
                true
            }
            Err(e) => {
                self.log.out(
                    Level::Error,
                    &format!("starting item grant failed for guid {owner}: {e}"),
                );
                false
            }
        }
    }

    fn grant_starting_items(&self, load: &mut CharacterLoad) {
        let race = u32::from(load.row.race);
        let class = u32::from(load.row.class);
        let owner = load.row.guid;
        let infos = &self.deps.world_stores.player_infos;
        let prototypes = &self.deps.world_stores.item_prototypes;
        let can_dual_wield = infos.default_spells(race, class).contains(&674);
        let items: Vec<_> = infos.create_items(race, class).to_vec();
        for item in items {
            let Some(proto) = prototypes.get(item.item_id) else {
                continue;
            };
            // Best-slot equip for unstackables; bags and quivers (no
            // equip-slot arm) take the bag slots 19..22 by container
            // capacity.
            let mut placed = false;
            if proto.stackable <= 1 {
                let mut candidates: Vec<u8> =
                    mangos_world_data::item_prototype::allowed_equip_slots(
                        proto,
                        class,
                        can_dual_wield,
                    )
                    .into_iter()
                    .flatten()
                    .collect();
                if candidates.is_empty() && proto.container_slots > 0 {
                    candidates = vec![19, 20, 21, 22];
                }
                for slot in candidates {
                    if !load
                        .inventory
                        .iter()
                        .any(|row| row.bag == 0 && row.slot == slot)
                    {
                        placed = self.create_starting_row(
                            load,
                            owner,
                            item.item_id,
                            proto.max_durability,
                            0,
                            u32::from(slot),
                            item.amount.max(1),
                            &proto.fresh_charges_text(),
                        );
                        break;
                    }
                }
            }
            if placed {
                continue;
            }
            for dest in plan_store_new_item(&load.inventory, proto, item.amount, prototypes) {
                match dest {
                    StoreDest::Merge {
                        item_guid,
                        new_count,
                        ..
                    } => {
                        if self
                            .deps
                            .quest_reward
                            .set_item_count(item_guid, new_count)
                            .is_ok()
                            && let Some(row) = load
                                .inventory
                                .iter_mut()
                                .find(|row| row.item.item_guid == item_guid)
                        {
                            row.item.count = new_count;
                        }
                    }
                    StoreDest::New { bag, slot, count } => {
                        self.create_starting_row(
                            load,
                            owner,
                            item.item_id,
                            proto.max_durability,
                            bag,
                            slot,
                            count,
                            &proto.fresh_charges_text(),
                        );
                    }
                }
            }
        }
    }

    /// `Player::LoadFromDB` aggregate construction with the
    /// boot-resolved DBC inputs.
    #[allow(clippy::approx_constant)] // fork Naxxramas exit orientation literal
    fn materialize_player(&self, mut load: CharacterLoad) -> Result<Player, MaterializeError> {
        // `LoadFromDB`: first-ever login with an empty
        // inventory load seeds the starting items.
        if load.row.played_time_total == 0 && load.inventory.is_empty() {
            self.grant_starting_items(&mut load);
        }
        // Instance branch for loads: an unbound in-dungeon save relocates
        // to the go-back trigger destination (homebind below only when no
        // go-back trigger exists).
        if self.deps.world_stores.maps.is_instance_map(load.row.map) {
            // The saved position survives only when a personal or group
            // bind still names the saved instance.
            let personal_matches = load
                .bound_instances
                .iter()
                .any(|bind| bind.id == Some(load.row.instance) && bind.map == Some(load.row.map));
            let group_matches = self
                .group_leader_of(load.row.guid)
                .and_then(|leader| self.instances.group_bind(leader, load.row.map))
                .is_some_and(|(instance_id, _)| instance_id == load.row.instance);
            if !personal_matches && !group_matches {
                let go_back = self
                    .deps
                    .world_stores
                    .maps
                    .get(load.row.map)
                    .and_then(|entry| {
                        self.deps
                            .world_stores
                            .area_triggers
                            .go_back_trigger(load.row.map, entry.ghost_entrance_map)
                    })
                    .map(|(_, tele)| {
                        (
                            tele.dest_map_id,
                            tele.dest_x,
                            tele.dest_y,
                            tele.dest_z,
                            tele.dest_o,
                        )
                    })
                    // Naxxramas special case: no exit trigger; hardcoded
                    // Eastern Kingdoms exit.
                    .or_else(|| {
                        (load.row.map == 533).then_some((0, 3362.15, -3379.35, 144.782, 6.28319))
                    });
                if let Some((map, x, y, z, o)) = go_back {
                    load.row.map = map;
                    load.row.position_x = x;
                    load.row.position_y = y;
                    load.row.position_z = z;
                    load.row.orientation = o;
                    load.row.instance = 0;
                }
            }
        }
        let race = self
            .deps
            .race_class_dbc
            .races
            .get(&u32::from(load.row.race));
        let power_type = self
            .deps
            .race_class_dbc
            .class_power
            .get(&u32::from(load.row.class))
            .copied()
            .unwrap_or(0) as u8;
        let gender = load.row.gender & 0x01;
        let display_id = self
            .deps
            .world_stores
            .player_infos
            .create_info(u32::from(load.row.race), u32::from(load.row.class))
            .map_or(0, |c| {
                if gender == 1 {
                    c.display_id_f
                } else {
                    c.display_id_m
                }
            });
        let inputs = MaterializeInputs {
            infos: &self.deps.world_stores.player_infos,
            race,
            power_type,
            display_scale: self.deps.world_stores.scale_for_display(display_id),
            model: self.deps.world_stores.model_for_display(display_id),
            saved_map_known: self.deps.world_stores.maps.known(load.row.map),
            // The saved in-instance position is kept only when a bound
            // instance still matches the saved instance id; the go-back
            // rewrite above already relocated unbound saves, so anything
            // still flagged here (no go-back trigger) falls back to
            // homebind in the materialize position gate.
            saved_map_is_instance: self.deps.world_stores.maps.is_instance_map(load.row.map)
                && !load.bound_instances.iter().any(|bind| {
                    bind.id == Some(load.row.instance) && bind.map == Some(load.row.map)
                }),
            max_money: MAX_MONEY_AMOUNT,
            now_unix: unix_now(),
            skills: Some(&self.deps.world_stores.skills),
            item_prototypes: Some(&self.deps.world_stores.item_prototypes),
            quest_templates: Some(&self.deps.world_stores.quest_templates),
            taxi: Some(&self.deps.world_stores.taxi),
            rest_rates: self.config.rest_rates,
        };
        let mut player = Player::materialize(load, &inputs)?;
        // Skill backfill for characters created before starting
        // skills were seeded (`LearnDefaultSpells` shape): merge
        // the trained-skill grants of the default spells. Owned
        // rows are skipped and existing values only merge upward,
        // so this is a no-op for already-seeded characters; the
        // save diff persists the merged rows.
        let stores = &self.deps.world_stores;
        let default_spells = stores.player_infos.default_spells(
            u32::from(player.unit.race()),
            u32::from(player.unit.class()),
        );
        for &spell in default_spells {
            player.update_spell_trained_skills(spell, true, &stores.spells, Some(&stores.skills));
        }
        Ok(player)
    }

    /// Group leader guid low for a player (boot groups
    /// are keyed before `player_group` is seeded at
    /// login, so fall back to a membership scan).
    fn group_leader_of(&self, guid_low: u32) -> Option<u32> {
        if let Some(key) = self.player_group.get(&guid_low)
            && let Some(group) = self.groups.get(key)
        {
            return Some(group.leader_low());
        }
        self.groups
            .values()
            .find(|group| group.is_member(guid_low))
            .map(crate::group::Group::leader_low)
    }

    /// Map-entry instance resolution: bound instance for self-or-group, else
    /// a fresh allocation with the entry binds. Returns the dest key plus
    /// whether this entry granted a fresh permanent personal bind (the
    /// instance-saved packet).
    fn resolve_map_key(&mut self, guid_low: u32, map_id: u32, player: &Player) -> (MapKey, bool) {
        if mangos_world_data::battlegrounds::bg_type_by_map_id(map_id) != 0 {
            // Login into a BG map: the live match's key when the saved bg
            // instance still runs, else the BG entry point. Entry-point
            // relocation runs in `bg_relocate_login` before this resolves.
            let bg_instance = player.battleground.bg_instance_id;
            if bg_instance != 0
                && self.bg_manager.live.contains_key(&bg_instance)
                && self.bg_manager.live[&bg_instance].map_key.map_id == map_id
            {
                return (self.bg_manager.live[&bg_instance].map_key, false);
            }
            // Fall through: `bg_relocate_login` already
            // moved the player to the entry point, so
            // this arm is only a safety net.
            return (MapKey::shared(player.battleground.join_pos.0), false);
        }
        if !self.deps.world_stores.maps.is_instance_map(map_id) {
            return (MapKey::shared(map_id), false);
        }
        self.seed_char_binds(guid_low, &player.deferred.bound_instances);
        self.resolve_dest_key(guid_low, map_id)
    }

    /// Fresh instance allocation + entry binds (the no-bound-state arm of
    /// map-key resolution).
    fn allocate_instance_for(&mut self, guid_low: u32, map_id: u32, leader: Option<u32>) -> MapKey {
        let instance_id = self.instances.allocate(map_id);
        let is_raid = self
            .deps
            .world_stores
            .maps
            .get(map_id)
            .is_some_and(mangos_world_data::map_template::MapEntry::is_raid);
        let reset_time = if is_raid {
            0
        } else {
            unix_now_i64().saturating_add(2 * 3600)
        };
        if let Err(e) = self
            .deps
            .instance
            .insert_instance(instance_id, map_id, reset_time)
        {
            self.log
                .out(Level::Error, &format!("instance insert failed: {e}"));
        }
        if let Some(leader) = leader {
            self.instances
                .set_group_bind(leader, map_id, (instance_id, false));
            if let Err(e) = self
                .deps
                .instance
                .insert_group_bind(leader, instance_id, false)
            {
                self.log
                    .out(Level::Error, &format!("group bind insert failed: {e}"));
            }
            // Other members' non-permanent personal
            // binds for this map are dropped.
            let members: Vec<u32> = self
                .groups
                .values()
                .find(|group| group.leader_low() == leader)
                .map_or_else(Vec::new, |group| {
                    group.members().iter().map(|slot| slot.guid_low).collect()
                });
            for member in members {
                if member != guid_low
                    && let Some((old_id, false)) = self.instances.char_bind(member, map_id)
                {
                    self.instances.remove_char_bind(member, map_id);
                    if let Err(e) = self.deps.instance.delete_character_bind(member, old_id) {
                        self.log
                            .out(Level::Error, &format!("instance unbind delete failed: {e}"));
                    }
                }
            }
        } else {
            self.instances
                .set_char_bind(guid_low, map_id, (instance_id, false));
            if let Err(e) = self
                .deps
                .instance
                .insert_character_bind(guid_low, instance_id, false)
            {
                self.log
                    .out(Level::Error, &format!("instance bind insert failed: {e}"));
            }
        }
        MapKey {
            map_id,
            instance_id,
        }
    }

    /// `Player::SendSavedInstances` (permanent binds only).
    fn send_saved_instances(&mut self, id: SessionId, guid_low: u32) {
        use crate::player_login::{build_update_instance_ownership, build_update_last_instance};
        let permanent_maps: Vec<u32> = self
            .instances
            .char_binds
            .get(&guid_low)
            .map(|binds| {
                binds
                    .iter()
                    .filter(|(_, (_, perm))| *perm)
                    .map(|(map_id, _)| *map_id)
                    .collect()
            })
            .unwrap_or_default();
        self.reply_packet(
            id,
            build_update_instance_ownership(!permanent_maps.is_empty()),
        );
        for map_id in permanent_maps {
            self.reply_packet(id, build_update_last_instance(map_id));
        }
    }

    /// Teleport subset (area-trigger driven): same-instance teleports
    /// relocate in place; cross-instance teleports run the far transfer
    /// (transfer-pending/new-world packets, completed by the worldport
    /// ACK; bot sessions finish inline). Death/transport/duel side
    /// effects land with their systems.
    fn teleport_player(
        &mut self,
        id: SessionId,
        dest_map_id: u32,
        dest: mangos_movement::movement_info::Position,
    ) {
        let Some(guid_low) = self.sessions.get(&id).and_then(|entry| entry.player_guid) else {
            return;
        };
        if self.pending_teleports.contains_key(&id) {
            return;
        }
        let Some(&current_key) = self.player_map.get(&guid_low) else {
            return;
        };
        let guid = player_guid(guid_low);
        // Peek the player for bind seeding, then resolve.
        let (dest_key, granted) = {
            let Some(player_ref) = self
                .maps
                .get(&current_key)
                .and_then(|map| map.player(guid))
                .map(|p| {
                    // resolve_map_key only reads deferred
                    // binds; pass through a temporary by
                    // resolving with the live reference is
                    // impossible while &mut self is held
                    // elsewhere, so snapshot the rows.
                    p.deferred.bound_instances.clone()
                })
            else {
                return;
            };
            self.seed_char_binds(guid_low, &player_ref);
            self.resolve_dest_key(guid_low, dest_map_id)
        };
        if dest_key == current_key {
            if let Some(map) = self.maps.get_mut(&current_key) {
                map.teleport_player_in_map(guid, dest);
            }
            self.drain_map_events();
            return;
        }
        self.teleport_player_to_key(id, dest_key, dest, granted, false);
    }

    /// Far transfer to an already-resolved dest key (battleground
    /// port-in/out bypasses instance-bind resolution; entry checks are
    /// the manager's job).
    fn teleport_player_to_key(
        &mut self,
        id: SessionId,
        dest_key: MapKey,
        dest: mangos_movement::movement_info::Position,
        granted: bool,
        cast_deserter: bool,
    ) {
        let Some(guid_low) = self.sessions.get(&id).and_then(|entry| entry.player_guid) else {
            return;
        };
        if self.pending_teleports.contains_key(&id) {
            return;
        }
        let Some(&current_key) = self.player_map.get(&guid_low) else {
            return;
        };
        let dest_map_id = dest_key.map_id;
        let guid = player_guid(guid_low);
        if dest_key == current_key {
            if let Some(map) = self.maps.get_mut(&current_key) {
                map.teleport_player_in_map(guid, dest);
            }
            if cast_deserter {
                self.bg_cast_deserter(guid_low);
            }
            self.drain_map_events();
            return;
        }
        // Far transfer: the pet reloads on the new map from its refreshed
        // row (live transfer of the pet aggregate is not implemented).
        if let Some(map) = self.maps.get_mut(&current_key) {
            map.unsummon_owner_pet(guid, mangos_db::pet::PET_SAVE_AS_CURRENT);
        }
        let Some(mut player) = self
            .maps
            .get_mut(&current_key)
            .and_then(|map| map.remove_player(guid))
        else {
            return;
        };
        self.drain_map_events();
        self.player_map.remove(&guid_low);
        player.unit.world.map_id = dest_map_id;
        player.unit.world.relocate(dest);
        player.unit.world.movement_info.pos = dest;
        if let Some(entry) = self.sessions.get_mut(&id) {
            entry.core.set_player_state(true, false);
        }
        // Packet order: transfer-pending, then new-world with saved
        // instances.
        self.reply_packet(id, crate::player_login::build_transfer_pending(dest_map_id));
        self.reply_packet(id, crate::player_login::build_new_world(dest_map_id, dest));
        self.send_saved_instances(id, guid_low);
        self.pending_teleports.insert(
            id,
            PendingTeleport {
                player,
                source_key: current_key,
                key: dest_key,
                granted,
                cast_deserter,
                taxi_resume_node: None,
            },
        );
        if self.bot_sessions.contains_key(&id) {
            self.finish_teleport(id);
        }
    }

    /// Seeds runtime binds from a character-load
    /// `bound_instances` snapshot.
    fn seed_char_binds(
        &mut self,
        guid_low: u32,
        rows: &[mangos_db::character_load::BoundInstanceRow],
    ) {
        for bind in rows {
            if let (Some(instance_id), Some(bind_map)) = (bind.id, bind.map)
                && self.instances.char_bind(guid_low, bind_map).is_none()
            {
                self.instances.set_char_bind(
                    guid_low,
                    bind_map,
                    (instance_id, bind.permanent != 0),
                );
            }
        }
    }

    /// Bound-or-fresh dest key (resolution tail without the load-time
    /// seeding).
    fn resolve_dest_key(&mut self, guid_low: u32, map_id: u32) -> (MapKey, bool) {
        if !self.deps.world_stores.maps.is_instance_map(map_id) {
            return (MapKey::shared(map_id), false);
        }
        let leader = self.group_leader_of(guid_low);
        let personal = self.instances.char_bind(guid_low, map_id);
        let grouped = leader.and_then(|l| self.instances.group_bind(l, map_id));
        if let Some((instance_id, _)) = personal.or(grouped) {
            let mut granted = false;
            if personal.is_none()
                && let Some((_, true)) = grouped
            {
                granted = true;
                self.instances
                    .set_char_bind(guid_low, map_id, (instance_id, true));
                if let Err(e) =
                    self.deps
                        .instance
                        .insert_character_bind(guid_low, instance_id, true)
                {
                    self.log
                        .out(Level::Error, &format!("instance bind insert failed: {e}"));
                }
            }
            return (
                MapKey {
                    map_id,
                    instance_id,
                },
                granted,
            );
        }
        (self.allocate_instance_for(guid_low, map_id, leader), false)
    }

    /// Worldport-ACK completion: places the pending player on the dest map.
    fn finish_teleport(&mut self, id: SessionId) {
        let Some(pending) = self.pending_teleports.remove(&id) else {
            return;
        };
        let guid_low = pending.player.unit.guid().counter();
        let cast_deserter = pending.cast_deserter;
        let taxi_resume_node = pending.taxi_resume_node;
        let dest_key = pending.key;
        self.add_player_to_map(id, pending.player, pending.key, false);
        if let Some(resume_node) = taxi_resume_node
            && let Some(map) = self.maps.get_mut(&dest_key)
        {
            // Worldport-ACK flight reset.
            map.taxi_resume_after_teleport(player_guid(guid_low), resume_node);
        }
        if cast_deserter {
            self.bg_cast_deserter(guid_low);
        }
        self.bg_maybe_add_player(pending.key, guid_low);
        if pending.granted {
            self.reply_packet(id, crate::player_login::build_instance_save_created());
        }
        if let Some(entry) = self.sessions.get_mut(&id) {
            entry.core.set_player_state(true, true);
        }
        self.drain_map_events();
        // Re-greet on every world entry (idempotent client-side).
        self.maybe_greet_wnl(id);
    }

    fn enter_map(&mut self, session: SessionId, mut player: Player) {
        // All-flight-paths config: grant the taxi-cheat flag (0x0008).
        if self.config.all_flight_paths {
            player.extra_flags |= 0x0008;
        }
        // BG login relocation (teleport to the BG entry point when the saved
        // battleground is gone).
        self.bg_relocate_login(&mut player);
        let map_id = player.unit.world.map_id;
        let guid_low = player.unit.guid().counter();
        let (map_key, granted) = self.resolve_map_key(guid_low, map_id, &player);
        self.add_player_to_map(session, player, map_key, true);
        self.bg_maybe_add_player(map_key, guid_low);
        self.bg_player_logged_in(session, guid_low);
        if granted {
            self.reply_packet(session, crate::player_login::build_instance_save_created());
        }
        // Saved instances are sent only on far teleport, never at login.
    }

    /// Character-save gate. Non-bot sessions always save; bot sessions save
    /// only when the config explicitly allows it.
    fn character_saving_allowed(&self, session_id: SessionId) -> bool {
        !self.bot_sessions.contains_key(&session_id) || self.config.player_bot_allow_saving
    }

    fn initial_player_save_instant(&self, guid_low: u32) -> Option<Instant> {
        let interval = self.config.player_save_interval_ms;
        if interval == 0 {
            return None;
        }
        // Random stagger in [interval / 2, interval * 3 / 2]. A splitmix64
        // stagger keeps the actor free of an RNG dependency while
        // preserving the range.
        let mut state = u64::from(guid_low) ^ unix_now().wrapping_mul(0x9E37_79B9_7F4A_7C15);
        state = (state ^ (state >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        state = (state ^ (state >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        state ^= state >> 31;
        let delay = u64::from(interval / 2) + state % (u64::from(interval) + 1);
        Some(Instant::now() + Duration::from_millis(delay))
    }

    fn should_save_stats(&self, level: u32, logout: bool) -> bool {
        let min_level = self.config.player_save_stats_min_level;
        min_level > 0
            && level >= min_level
            && (logout || !self.config.player_save_stats_only_on_logout)
    }

    /// Played-time tick: both counters gain whole in-world seconds; an
    /// observed level change first resets the level segment.
    fn advance_played_time(&mut self, guid_low: u32) {
        let Some(session_id) = self.player_session.get(&guid_low).copied() else {
            return;
        };
        let now = Instant::now();
        let (elapsed, observed_level) = {
            let Some(entry) = self.sessions.get(&session_id) else {
                return;
            };
            (
                now.saturating_duration_since(entry.played_last_tick)
                    .as_secs(),
                entry.played_level,
            )
        };
        if elapsed == 0 {
            return;
        }
        let Some(map_key) = self.player_map.get(&guid_low).copied() else {
            if let Some(entry) = self.sessions.get_mut(&session_id) {
                entry.played_last_tick = now;
            }
            return;
        };
        let guid = player_guid(guid_low);
        if let Some(player) = self
            .maps
            .get_mut(&map_key)
            .and_then(|map| map.player_mut(guid))
        {
            if player.unit.level() != observed_level {
                player.played_time_level = 0;
            }
            #[allow(clippy::cast_possible_truncation)]
            let seconds = elapsed as u32;
            player.played_time_total = player.played_time_total.saturating_add(seconds);
            player.played_time_level = player.played_time_level.saturating_add(seconds);
            let level = player.unit.level();
            if let Some(entry) = self.sessions.get_mut(&session_id) {
                entry.played_level = level;
                entry.played_last_tick += Duration::from_secs(elapsed);
            }
        }
    }

    fn advance_pending_played_time(&mut self, session_id: SessionId) {
        let now = Instant::now();
        let (elapsed, observed_level) = {
            let Some(entry) = self.sessions.get(&session_id) else {
                return;
            };
            (
                now.saturating_duration_since(entry.played_last_tick)
                    .as_secs(),
                entry.played_level,
            )
        };
        if elapsed == 0 {
            return;
        }
        if let Some(pending) = self.pending_teleports.get_mut(&session_id) {
            if pending.player.unit.level() != observed_level {
                pending.player.played_time_level = 0;
            }
            #[allow(clippy::cast_possible_truncation)]
            let seconds = elapsed as u32;
            pending.player.played_time_total =
                pending.player.played_time_total.saturating_add(seconds);
            pending.player.played_time_level =
                pending.player.played_time_level.saturating_add(seconds);
            let level = pending.player.unit.level();
            if let Some(entry) = self.sessions.get_mut(&session_id) {
                entry.played_level = level;
                entry.played_last_tick += Duration::from_secs(elapsed);
            }
        }
    }

    /// `Player::SaveToDB` for an in-map player.
    /// Returns true when the saver accepted the bundle.
    #[allow(clippy::too_many_lines)] // character save plus tutorial persistence
    fn save_player(&mut self, guid_low: u32, online: bool, logout: bool) -> bool {
        let Some(session_id) = self.player_session.get(&guid_low).copied() else {
            return false;
        };
        if !self.character_saving_allowed(session_id) {
            return false;
        }
        if self.pending_teleports.contains_key(&session_id) {
            return logout && self.save_pending_player(session_id, logout);
        }
        if let Some(entry) = self.sessions.get_mut(&session_id)
            && self.config.player_save_interval_ms > 0
        {
            entry.next_player_save = Some(
                Instant::now()
                    + Duration::from_millis(u64::from(self.config.player_save_interval_ms)),
            );
        }
        self.advance_played_time(guid_low);
        let Some(map_key) = self.player_map.get(&guid_low).copied() else {
            return false;
        };
        let guid = player_guid(guid_low);
        // `m_honorMgr.Update()` at `SaveToDB`.
        if let Some(map) = self.maps.get_mut(&map_key) {
            map.honor_refresh_player(guid);
        }
        let now_unix = unix_now();
        let can_speak = self
            .sessions
            .get(&session_id)
            .is_none_or(|entry| entry.auth.mutetime <= now_unix);
        let Some((auras, cooldowns, zone, level)) = self.maps.get(&map_key).map(|map| {
            (
                map.player_savable_auras(guid),
                map.player_cooldown_rows(guid, unix_now_i64()),
                map.player_zone_id(guid),
                map.player(guid).map_or(0, |player| player.unit.level()),
            )
        }) else {
            return false;
        };
        if let Some(entry) = self.sessions.get_mut(&session_id) {
            entry.cached_zone = zone;
        }
        let ctx = SaveContext {
            map_id: map_key.map_id,
            instance_id: map_key.instance_id,
            zone,
            online,
            logout_time: now_unix,
            save_stats: self.should_save_stats(level, logout),
            can_speak,
        };
        let item_loots = self.map_item_loot_saves(map_key);
        let Some((bundle, stats, action_writes, projected_quests)) = self
            .maps
            .get(&map_key)
            .and_then(|map| map.player(guid))
            .map(|player| {
                let action_writes = logout.then(|| build_action_writes(player));
                let (bundle, stats, projected_quests) =
                    build_save_bundle(player, auras, cooldowns, &ctx, &item_loots);
                (bundle, stats, action_writes, projected_quests)
            })
        else {
            return false;
        };
        if let Err(e) = self.deps.character_saver.save_character(bundle, stats) {
            self.log.out(
                Level::Error,
                &format!("character save failed for guid {guid_low}: {e}"),
            );
            return false;
        }
        let actions_saved = action_writes.is_none_or(|(inserts, updates, deletes)| {
            match self
                .deps
                .character_saver
                .save_actions(guid_low, inserts, updates, deletes)
            {
                Ok(()) => true,
                Err(e) => {
                    self.log.out(
                        Level::Error,
                        &format!("character action save failed for guid {guid_low}: {e}"),
                    );
                    false
                }
            }
        });
        if let Some(player) = self
            .maps
            .get_mut(&map_key)
            .and_then(|map| map.player_mut(guid))
        {
            rebaseline(player, now_unix, projected_quests);
            if actions_saved {
                rebaseline_actions(player);
            }
        }
        // Tutorials persist with the character save, like the C++
        // `SaveTutorialsData` call at the end of `Player::SaveToDB`.
        self.save_tutorials(session_id);
        true
    }

    /// Forced character save while far teleport is pending: destination
    /// map/position with instance 0.
    fn save_pending_player(&mut self, session_id: SessionId, logout: bool) -> bool {
        if !self.character_saving_allowed(session_id) {
            return false;
        }
        self.advance_pending_played_time(session_id);
        let Some((guid_low, dest_key, source_key, level)) =
            self.pending_teleports.get(&session_id).map(|pending| {
                (
                    pending.player.unit.guid().counter(),
                    pending.key,
                    pending.source_key,
                    pending.player.unit.level(),
                )
            })
        else {
            return false;
        };
        let now_unix = unix_now();
        let can_speak = self
            .sessions
            .get(&session_id)
            .is_none_or(|entry| entry.auth.mutetime <= now_unix);
        let zone = self
            .sessions
            .get(&session_id)
            .map_or(0, |entry| entry.cached_zone);
        let guid = player_guid(guid_low);
        let (auras, cooldowns) = match (
            self.pending_teleports.get(&session_id),
            self.maps.get(&source_key),
        ) {
            (Some(pending), Some(map)) => (
                map.savable_auras_for_player(&pending.player),
                map.player_cooldown_rows(guid, unix_now_i64()),
            ),
            _ => (Vec::new(), Vec::new()),
        };
        let ctx = SaveContext {
            map_id: dest_key.map_id,
            instance_id: 0,
            zone,
            online: false,
            logout_time: now_unix,
            save_stats: self.should_save_stats(level, logout),
            can_speak,
        };
        // Teleport saves project the source map's
        // container loot (the in-flight player copy
        // carries no map-side loot state of its own).
        let item_loots = self.map_item_loot_saves(source_key);
        let Some((bundle, stats, action_writes, projected_quests)) =
            self.pending_teleports.get(&session_id).map(|pending| {
                let action_writes = logout.then(|| build_action_writes(&pending.player));
                let (bundle, stats, projected_quests) =
                    build_save_bundle(&pending.player, auras, cooldowns, &ctx, &item_loots);
                (bundle, stats, action_writes, projected_quests)
            })
        else {
            return false;
        };
        if let Err(e) = self.deps.character_saver.save_character(bundle, stats) {
            self.log.out(
                Level::Error,
                &format!("character save failed for guid {guid_low}: {e}"),
            );
            return false;
        }
        let actions_saved = action_writes.is_none_or(|(inserts, updates, deletes)| {
            match self
                .deps
                .character_saver
                .save_actions(guid_low, inserts, updates, deletes)
            {
                Ok(()) => true,
                Err(e) => {
                    self.log.out(
                        Level::Error,
                        &format!("character action save failed for guid {guid_low}: {e}"),
                    );
                    false
                }
            }
        });
        if let Some(pending) = self.pending_teleports.get_mut(&session_id) {
            rebaseline(&mut pending.player, now_unix, projected_quests);
            if actions_saved {
                rebaseline_actions(&mut pending.player);
            }
        }
        // Tutorials persist with the character save, like the C++
        // `SaveTutorialsData` call at the end of `Player::SaveToDB`.
        self.save_tutorials(session_id);
        true
    }

    fn save_all_players(&mut self) {
        let guids: Vec<u32> = self.player_session.keys().copied().collect();
        for guid_low in guids {
            self.save_player(guid_low, false, true);
        }
        let pending_sessions: Vec<SessionId> = self.pending_teleports.keys().copied().collect();
        for session_id in pending_sessions {
            if !self
                .sessions
                .get(&session_id)
                .and_then(|entry| entry.player_guid)
                .is_some_and(|guid_low| self.player_session.contains_key(&guid_low))
            {
                self.save_pending_player(session_id, true);
            }
        }
    }

    /// World-map `MapConfig` from the server config (visibility by map
    /// kind).
    fn world_map_config(&self, map_key: MapKey) -> MapConfig {
        // Visibility by map kind: instanced maps use the instance
        // distance.
        let visibility = if map_key.instance_id != 0 {
            self.config.visibility_instances
        } else {
            self.config.visibility_continents
        };
        MapConfig {
            visibility_distance: visibility,
            grid_activation_distance: visibility,
            grey_unit: self.config.visibility_grey_unit,
            grey_object: self.config.visibility_grey_object,
            relocation_lower_limit_sq: self.config.visibility_relocation_lower_limit
                * self.config.visibility_relocation_lower_limit,
            force_active_objects: self.config.visibility_force_active_objects,
            creature_rates: self.config.creature_rates,
            loot_rates: self.config.loot_rates,
            corpse_decay_looted_rate: self.config.rate_corpse_decay_looted,
            max_group_xp_distance: self.config.max_group_xp_distance,
            show_health_values: self.config.show_health_values,
            send_loot_roll_upon_reconnect: self.config.send_loot_roll_upon_reconnect,
            regen_rates: mangos_map::map::RegenRates {
                health: self.config.rate_health,
                mana: self.config.rate_mana,
                rage_loss: self.config.rate_rage_loss,
                rage_income: self.config.rate_rage_income,
                energy: self.config.rate_energy,
            },
            rest_rates: self.config.rest_rates,
            aggro_rate: self.config.rate_creature_aggro,
            // `IsPvPRealm()`: REALM_TYPE_PVP (1), RPPVP (8), FFA_PVP (16).
            pvp_realm: matches!(self.config.game_type, 1 | 8 | 16),
            xp_rates: mangos_map::map::XpRates {
                kill: self.config.rate_xp_kill,
                kill_elite: self.config.rate_xp_kill_elite,
                quest: self.config.rate_xp_quest,
                explore: self.config.rate_xp_explore,
            },
            reputation_rates: mangos_map::map::ReputationRates {
                gain: self.config.rate_reputation_gain,
                lowlevel_kill: self.config.rate_reputation_lowlevel_kill,
            },
            activate_weather: self.config.activate_weather,
            outdoor_pvp_si_enable: self.config.outdoor_pvp_si_enable,
            outdoor_pvp_ep_enable: self.config.outdoor_pvp_ep_enable,
            change_weather_interval_ms: self.config.change_weather_interval_ms,
            proc_delay_ms: self.config.spell_proc_delay_ms,
            death_sickness_level: self.config.death_sickness_level,
            respec: self.config.respec,
            corpse_reclaim_delay_pvp: self.config.corpse_reclaim_delay_pvp,
            corpse_reclaim_delay_pve: self.config.corpse_reclaim_delay_pve,
            death_bones_world: self.config.death_bones_world,
            death_bones_bg: self.config.death_bones_bg,
            wow_patch: self.config.wow_patch,
            accurate_pvp_timeline: self.config.pvp_accurate_timeline,
            accurate_pvp_rewards: self.config.pvp_accurate_rewards,
            enable_dk: self.config.pvp_dishonorable_kills,
            time_zone_offset_secs: i64::from(self.config.time_zone_offset_hours) * 3600,
            honor_week_begin_day: self.honor_week_begin,
            ..MapConfig::default()
        }
    }

    /// `Player::LoadCorpse` at fresh login: convert a
    /// live player's leftover resurrectable corpse, or
    /// finish a dead login against the global corpse
    /// state (seeded maps plus not-yet-seeded rows).
    fn load_corpse_on_login(&mut self, guid_low: u32, current_key: MapKey) {
        let guid = player_guid(guid_low);
        let Some(is_alive) = self
            .maps
            .get(&current_key)
            .and_then(|map| map.player(guid))
            .map(|player| player.unit.is_alive())
        else {
            return;
        };
        let existing_key = self
            .maps
            .iter()
            .find(|(_, map)| map.corpse_for_player(guid).is_some())
            .map(|(key, _)| *key);
        if is_alive {
            if let Some(key) = existing_key {
                if let Some(map) = self.maps.get_mut(&key) {
                    map.spawn_corpse_bones_for(guid);
                }
            } else {
                let before = self.pending_corpses.len();
                self.pending_corpses
                    .retain(|loaded| loaded.row.player_guid != guid_low);
                if self.pending_corpses.len() != before
                    && let Err(e) = self.deps.char_queries.delete_corpse(guid_low)
                {
                    self.log
                        .out(Level::Error, &format!("login corpse delete failed: {e}"));
                }
            }
            return;
        }
        let pending_map_id = self.pending_corpses.iter().find_map(|loaded| {
            (loaded.row.player_guid == guid_low && loaded.row.corpse_type != 0)
                .then_some(loaded.row.map)
        });
        let corpse_map_id = existing_key.map(|key| key.map_id).or(pending_map_id);
        if let Some(map) = self.maps.get_mut(&current_key) {
            map.finish_dead_login(guid, corpse_map_id);
        }
    }

    /// Shared map-entry body (login + teleport finish).
    fn add_player_to_map(
        &mut self,
        session: SessionId,
        player: Player,
        map_key: MapKey,
        apply_auras: bool,
    ) {
        let map_id = map_key.map_id;
        let guid_low = player.unit.guid().counter();
        let player_level = player.unit.level();
        let reset_talents_on_login = player.character_flags
            & mangos_map::talents::CHARACTER_FLAG_RESET_TALENTS_ON_LOGIN
            != 0;
        let initial_player_save = self.initial_player_save_instant(guid_low);
        let now_ms = self.server_ms();
        let now_unix = unix_now();
        let maps_dir = self.deps.maps_dir.clone();
        let navmesh_dir = self.deps.mmaps_dir.clone();
        let vmaps_dir = self.deps.vmaps_dir.clone();
        let (vmap_los, vmap_height) = (self.config.vmap_enable_los, self.config.vmap_enable_height);
        let map_config = self.world_map_config(map_key);

        if !self.maps.contains_key(&map_key) {
            let mut map = Map::new(
                map_id,
                map_key.instance_id,
                map_config,
                Arc::clone(&self.deps.world_stores),
                WorldRng::from_entropy(),
            );
            map.set_maps_dir(maps_dir);
            map.set_mmaps_dir(navmesh_dir);
            map.set_vmaps_dir(vmaps_dir, vmap_los, vmap_height);
            // Install the current event set.
            map.set_active_game_events(self.game_events_active.clone(), &RespawnTimes::default());
            // S14: seed the world-DB saved variables (global copy,
            // like `ObjectMgr::LoadSavedVariable`) and the
            // instance's persisted data blob, if any.
            map.seed_saved_variables(&self.deps.initial_saved_vars);
            if map_key.instance_id != 0 {
                match self.deps.instance.load_instance_data(map_key.instance_id) {
                    Ok(Some(blob)) => map.seed_instance_data_blob(&blob),
                    Ok(None) => {}
                    Err(e) => self.log.out(
                        Level::Error,
                        &format!("instance data load failed for {}: {e}", map_key.instance_id),
                    ),
                }
            }
            self.maps.insert(map_key, map);
        }
        self.seed_map_corpses(map_key);
        let map = self.maps.get_mut(&map_key).expect("map just ensured");
        // Loaded cooldowns seed after saved auras (some cooldowns may
        // already be set at aura load).
        let loaded_cooldowns: Vec<mangos_map::map::LoadedCooldown> = if apply_auras {
            initial_spell_cooldowns(
                &player.deferred.spell_cooldowns,
                unix_now(),
                |spell| self.deps.world_stores.spells.spells.contains_key(&spell),
                |item| self.deps.world_stores.items.get(item).is_some(),
            )
            .iter()
            .map(|c| mangos_map::map::LoadedCooldown {
                spell: c.spell_id,
                item_id: c.item_id,
                category: u32::from(c.category),
                spell_remaining_ms: c.cooldown_ms,
                category_remaining_ms: c.category_cooldown_ms,
            })
            .collect()
        } else {
            Vec::new()
        };
        map.add_player(player, &self.deps.respawn_times, now_unix, now_ms);
        if apply_auras {
            // Talent init for level (load-time recount + free-point refresh).
            map.init_talent_for_level(player_guid(guid_low));
            // Continue taxi flight (fresh login only; teleport re-entry
            // resumes through the worldport-ack taxi reset).
            map.continue_taxi_flight(player_guid(guid_low));
            if reset_talents_on_login {
                map.reset_talents(player_guid(guid_low), true);
            }
        }
        // Load the current pet once the player is in the map; far-teleport
        // re-entry reloads from the rows the old map's unsummon refreshed.
        map.load_current_pet(player_guid(guid_low));
        if apply_auras {
            // Saved auras land after the player is in the map (at login
            // completion; teleports keep live auras).
            let player_guid = ObjectGuid::with_entry(mangos_guid::HighGuid::PLAYER, 0, guid_low);
            map.apply_saved_auras(player_guid);
            map.seed_cooldowns(player_guid, &loaded_cooldowns);
        }
        if apply_auras {
            self.load_corpse_on_login(guid_low, map_key);
        }
        self.player_map.insert(guid_low, map_key);
        self.player_session.insert(guid_low, session);
        if let Some(entry) = self.sessions.get_mut(&session) {
            entry.played_last_tick = Instant::now();
            if entry.next_player_save.is_none() {
                entry.played_level = player_level;
                entry.next_player_save = initial_player_save;
            }
        }
        self.on_bot_entered_world(session, guid_low, map_key);
    }

    /// Removes the session's player from its map (logout and disconnect
    /// share this, including the character save).
    fn leave_map(&mut self, guid_low: u32) {
        // Battleground leave + queue offline mark run while the player is
        // still in its map (logout order: deserter applies before the
        // save).
        self.bg_player_logged_out(guid_low);
        // Solo meetingstone entries leave with the player (F4); group
        // entries stay with the group until it disbands.
        self.lfg_queue.remove(&guid_low);
        // Logout pet removal (saved as current) while the pet is still live
        // in the map.
        if let Some(map_id) = self.player_map.get(&guid_low).copied()
            && let Some(map) = self.maps.get_mut(&map_id)
        {
            map.unsummon_owner_pet(player_guid(guid_low), mangos_db::pet::PET_SAVE_AS_CURRENT);
        }
        // Logout: save while the aggregate is still in its map, then remove
        // it.
        self.save_player(guid_low, false, true);
        // Logout trade cancel.
        self.trade_cancel(guid_low, true, crate::trade::status::TRADE_CANCELED);
        if let Some(map_id) = self.player_map.remove(&guid_low) {
            if let Some(map) = self.maps.get_mut(&map_id) {
                let _ = map.remove_player(ObjectGuid::with_entry(
                    mangos_guid::HighGuid::PLAYER,
                    0,
                    guid_low,
                ));
            }
        }
        self.player_session.remove(&guid_low);
        if let Err(e) = self.deps.presence.set_character_online(guid_low, false) {
            self.log
                .out(Level::Error, &format!("presence offline write failed: {e}"));
        }
        self.drain_map_events();
    }

    /// Routes queued [`MapEvent`]s: packets to sessions,
    /// respawn clears to the characters DB.
    #[allow(clippy::too_many_lines)] // flat MapEvent dispatcher
    fn drain_map_events(&mut self) {
        let mut events: Vec<(MapKey, MapEvent)> = Vec::new();
        for (key, map) in &mut self.maps {
            let key = *key;
            events.extend(map.drain_events().into_iter().map(|e| (key, e)));
        }
        let mut dead: Vec<SessionId> = Vec::new();
        // S3 (JEF-214): actor lows whose quest log completed map-side
        // this drain (kill/item/explore credit emits
        // `SMSG_QUESTUPDATE_COMPLETE` from the map). Flushed to CP
        // pushes after the loop, deduplicated.
        let mut quest_completed: Vec<u32> = Vec::new();
        for (source_key, event) in events {
            match event {
                MapEvent::Packet { to, packet } => {
                    if packet.opcode() == opcode_id::SMSG_QUESTUPDATE_COMPLETE
                        && !quest_completed.contains(&to.counter())
                    {
                        quest_completed.push(to.counter());
                    }
                    if let Some(id) = self.player_session.get(&to.counter()).copied()
                        && let Some(entry) = self.sessions.get(&id)
                        && !send_packet(entry, packet)
                    {
                        dead.push(id);
                    }
                }
                MapEvent::PlayerLeveled { player, new_level } => {
                    self.bg_on_player_leveled(player.counter(), new_level);
                    self.ac_sync_player(player.counter());
                }
                MapEvent::GrantItem {
                    player,
                    entry,
                    count,
                } => {
                    self.store_created_item(player.counter(), entry, count);
                }
                MapEvent::BgScheduleQueueUpdate {
                    queue_type_id,
                    bg_type_id,
                    bracket_id,
                } => {
                    self.bg_schedule_queue_update(queue_type_id, bg_type_id, bracket_id);
                }
                MapEvent::BgFreeSlotQueue { present } => {
                    self.bg_free_slot_queue_set(source_key, present);
                }
                MapEvent::BgTransportOut { player } => {
                    self.bg_transport_out(player.counter());
                }
                MapEvent::BgDelete => {
                    self.bg_delete_map(source_key);
                }
                MapEvent::BgLangMessage {
                    entry,
                    msg_type,
                    source,
                    arg,
                } => {
                    self.bg_send_lang_message(source_key, entry, msg_type, source, arg);
                }
                MapEvent::BgLangMessage2 {
                    entry,
                    msg_type,
                    source,
                    arg_ids,
                } => {
                    self.bg_send_lang2_message(source_key, entry, msg_type, source, arg_ids);
                }
                MapEvent::BgWorldText { text } => {
                    self.bg_send_world_text(&text);
                }
                MapEvent::OutdoorZoneText {
                    zone_id,
                    entry,
                    defense,
                } => {
                    self.outdoor_send_zone_text(source_key, zone_id, entry, defense);
                }
                MapEvent::BgRaidJoin { player, team } => {
                    self.bg_raid_join(source_key, player.counter(), team);
                }
                MapEvent::BgRaidLeave { player, team } => {
                    self.bg_raid_leave(source_key, player.counter(), team);
                }
                MapEvent::AnticheatUnreachable { player } => {
                    if let Some(id) = self.player_session.get(&player.counter()).copied()
                        && let Some(entry) = self.sessions.get_mut(&id)
                    {
                        let security = u32::from(entry.auth.security);
                        entry
                            .anticheat
                            .on_unreachable(&self.config.anticheat, security);
                    }
                }
                MapEvent::AnticheatExplore {
                    player,
                    area_level,
                    player_level,
                } => {
                    if let Some(id) = self.player_session.get(&player.counter()).copied()
                        && let Some(entry) = self.sessions.get_mut(&id)
                    {
                        let security = u32::from(entry.auth.security);
                        entry.anticheat.on_explore(
                            &self.config.anticheat,
                            security,
                            player_level,
                            area_level,
                        );
                    }
                    self.ac_sync_player(player.counter());
                }
                MapEvent::QuestGiverHello { player, object } => {
                    if let Some(id) = self.player_session.get(&player.counter()).copied() {
                        self.send_quest_list(id, player.counter(), object);
                    }
                }
                MapEvent::ClearCreatureRespawn {
                    guid_low,
                    instance_id,
                } => {
                    if let Err(e) = self
                        .deps
                        .presence
                        .clear_creature_respawn(guid_low, instance_id)
                    {
                        self.log
                            .out(Level::Error, &format!("creature respawn clear failed: {e}"));
                    }
                }
                MapEvent::StoreCreatureRespawn {
                    guid_low,
                    respawn_time,
                    map_id,
                    instance_id,
                } => {
                    if let Err(e) = self.deps.presence.store_creature_respawn(
                        guid_low,
                        respawn_time,
                        map_id,
                        instance_id,
                    ) {
                        self.log
                            .out(Level::Error, &format!("creature respawn store failed: {e}"));
                    }
                }
                MapEvent::UnitDied { guid, killer } => {
                    self.log.out(
                        Level::Detail,
                        &format!(
                            "UnitDied {} killer={}",
                            guid.raw(),
                            killer.map_or(0, ObjectGuid::raw)
                        ),
                    );
                    self.emit_bench_unit_died(source_key, guid, killer);
                }
                // AI/script consumers land in Slices 6-7;
                // until then these are observable only.
                MapEvent::MovementInform {
                    guid,
                    motion_type,
                    point_id,
                } => {
                    self.log.out(
                        Level::Detail,
                        &format!(
                            "MovementInform {} type={} point={}",
                            guid.raw(),
                            motion_type,
                            point_id
                        ),
                    );
                }
                MapEvent::ChaseReached { guid, target } => {
                    self.log.out(
                        Level::Detail,
                        &format!("ChaseReached {} -> {}", guid.raw(), target.raw()),
                    );
                }
                MapEvent::JustReachedHome { guid } => {
                    self.log
                        .out(Level::Detail, &format!("JustReachedHome {}", guid.raw()));
                }
                MapEvent::WaypointScript {
                    guid,
                    script_id,
                    point_id,
                } => {
                    self.log.out(
                        Level::Detail,
                        &format!(
                            "WaypointScript {} script={} point={}",
                            guid.raw(),
                            script_id,
                            point_id
                        ),
                    );
                }
                MapEvent::SavePet { row, mode } => {
                    if let Err(e) = self.deps.pets.save_pet(*row, mode) {
                        self.log.out(Level::Error, &format!("pet save failed: {e}"));
                    }
                }
                MapEvent::SaveVariable { index, value } => {
                    // S14: world-DB `variables` row write
                    // (`ObjectMgr::_SaveVariable` shape).
                    if let Err(e) = self.deps.world_vars.save_saved_variable(index, value) {
                        self.log.out(
                            Level::Error,
                            &format!("saved variable save failed for {index}: {e}"),
                        );
                    }
                }
                MapEvent::SaveInstanceData {
                    map_id,
                    instance_id,
                    data,
                } => {
                    // S14: instance `data` blob write
                    // (`InstanceData::SaveToDB` shape).
                    if let Err(e) = self.deps.instance.update_instance_data(instance_id, data) {
                        self.log.out(
                            Level::Error,
                            &format!(
                                "instance data save failed for map {map_id} instance {instance_id}: {e}"
                            ),
                        );
                    }
                }
                MapEvent::CorpseSave(row) => {
                    let row = mangos_db::corpse::CorpseRow {
                        guid: row.guid,
                        player_guid: row.player_guid,
                        position_x: row.position_x,
                        position_y: row.position_y,
                        position_z: row.position_z,
                        orientation: row.orientation,
                        map: row.map,
                        time: row.time,
                        corpse_type: row.corpse_type,
                        instance: row.instance,
                    };
                    if let Err(e) = self.deps.char_queries.save_corpse(&row) {
                        self.log
                            .out(Level::Error, &format!("corpse save failed: {e}"));
                    }
                }
                MapEvent::CorpseDelete { player_low } => {
                    if let Err(e) = self.deps.char_queries.delete_corpse(player_low) {
                        self.log
                            .out(Level::Error, &format!("corpse delete failed: {e}"));
                    }
                }
                MapEvent::DeletePet { pet_id } => {
                    if let Err(e) = self.deps.pets.delete_pet(pet_id) {
                        self.log
                            .out(Level::Error, &format!("pet delete failed: {e}"));
                    }
                }
                MapEvent::PromotePet { owner_low, pet_id } => {
                    if let Err(e) = self.deps.pets.promote_pet(owner_low, pet_id) {
                        self.log
                            .out(Level::Error, &format!("pet promote failed: {e}"));
                    }
                }
                MapEvent::RenamePet {
                    owner_low,
                    pet_id,
                    name,
                } => {
                    if let Err(e) = self.deps.pets.rename_pet(owner_low, pet_id, name) {
                        self.log
                            .out(Level::Error, &format!("pet rename failed: {e}"));
                    }
                }
                MapEvent::CreateItem {
                    player,
                    item_id,
                    count,
                } => {
                    self.store_created_item(player.counter(), item_id, count);
                }
                MapEvent::ItemCountsChanged { changes, .. } => {
                    // Reagent-take persistence: rows already mutated map-side
                    // in lockstep, mirrored to the DB.
                    for (item_guid, new_count) in changes {
                        if let Err(e) = self.deps.quest_reward.set_item_count(item_guid, new_count)
                        {
                            self.log
                                .out(Level::Error, &format!("reagent take failed: {e}"));
                        }
                    }
                }
                MapEvent::TeleportPlayer {
                    player,
                    map_id,
                    position,
                } => {
                    if let Some(id) = self.player_session.get(&player.counter()).copied() {
                        self.teleport_player(id, map_id, position);
                    }
                }
                MapEvent::TaxiResume {
                    player,
                    resume_node,
                } => {
                    if let Some(id) = self.player_session.get(&player.counter()).copied()
                        && let Some(pending) = self.pending_teleports.get_mut(&id)
                    {
                        pending.taxi_resume_node = Some(resume_node);
                    }
                }
                MapEvent::KnockBack {
                    player,
                    vertical_speed,
                } => {
                    if let Some(id) = self.player_session.get(&player.counter()).copied()
                        && let Some(entry) = self.sessions.get_mut(&id)
                    {
                        entry.anticheat.on_knock_back(vertical_speed);
                    }
                }
                MapEvent::SetItemCount { item_guid, count } => {
                    if let Err(e) = self.deps.quest_reward.set_item_count(item_guid, count) {
                        self.log
                            .out(Level::Error, &format!("item count write failed: {e}"));
                    }
                }
                MapEvent::SetItemCharges { item_guid, charges } => {
                    if let Err(e) = self.deps.quest_reward.set_item_charges(item_guid, charges) {
                        self.log
                            .out(Level::Error, &format!("item charges write failed: {e}"));
                    }
                }
                MapEvent::ClearGameObjectRespawn {
                    guid_low,
                    instance_id,
                } => {
                    if let Err(e) = self
                        .deps
                        .presence
                        .clear_gameobject_respawn(guid_low, instance_id)
                    {
                        self.log.out(
                            Level::Error,
                            &format!("gameobject respawn clear failed: {e}"),
                        );
                    }
                }
            }
        }
        for guid_low in quest_completed {
            self.wnl_push_quest_pins(guid_low);
            self.ac_sync_player(guid_low);
        }
        for id in dead {
            self.disconnect(id);
        }
    }

    /// Server ms clock (mstime): monotonic from boot.
    fn server_ms(&self) -> u32 {
        u32::try_from(self.started.elapsed().as_millis() & 0xFFFF_FFFF).unwrap_or(0)
    }

    fn player_map_guid(&self, id: SessionId) -> Option<(MapKey, ObjectGuid)> {
        let entry = self.sessions.get(&id)?;
        let guid_low = entry.player_guid?;
        let &map_id = self.player_map.get(&guid_low)?;
        Some((
            map_id,
            ObjectGuid::with_entry(mangos_guid::HighGuid::PLAYER, 0, guid_low),
        ))
    }

    /// Session locale for localized query paths (`AcceptedAuth.locale`,
    /// clamped at auth; 0 is the default client locale).
    fn session_locale(&self, id: SessionId) -> u8 {
        self.sessions.get(&id).map_or(0, |entry| entry.auth.locale)
    }

    /// Bad-packet policy for handler parse failures
    /// (`ProcessPackets` `ByteBufferException` catch).
    fn bad_packet(&mut self, id: SessionId, opcode: u16) {
        self.log.out(
            Level::Error,
            &format!("SESSION: ByteBufferException while handling opcode {opcode}"),
        );
        if self.config.kick_on_bad_packet {
            self.disconnect(id);
        }
    }

    /// One update-sessions pass over sessions with work, plus the
    /// character-screen idle kick.
    #[allow(clippy::too_many_lines)] // one dispatch pass
    /// Anticheat sanction processing: log the sanction; kick/ban bits
    /// disconnect player sessions only. Ban bits degrade to a plain
    /// disconnect — no account/IP ban writer exists on this side, so the
    /// log line names the intended ban instead of applying it. GM
    /// text/global announce have no actor surface; the error log carries
    /// detector, reason, and action. Returns true when the session was
    /// disconnected.
    fn process_anticheat_action(&mut self, id: SessionId, reason: &str, action: u32) -> bool {
        use crate::anticheat::{Enforcement, enforcement_for};
        if action == 0 {
            return false;
        }
        let (who, security) = self.sessions.get(&id).map_or_else(
            || ("<gone>".to_owned(), 0),
            |e| {
                (
                    format!("account {} guid {:?}", e.account_id, e.player_guid),
                    u32::from(e.auth.security),
                )
            },
        );
        self.log.out(
            Level::Error,
            &format!("MovementAnticheat: {who} Cheat: {reason} Action: {action}"),
        );
        if enforcement_for(action, security) == Enforcement::Disconnect {
            self.disconnect(id);
            return true;
        }
        false
    }

    /// Anticheat finalize tick (4 s combine).
    fn anticheat_tick(&mut self) {
        if !self.config.anticheat.enabled {
            return;
        }
        let now_ms = self.server_ms();
        let ids: Vec<SessionId> = self
            .sessions
            .iter()
            .filter(|(_, e)| e.player_guid.is_some())
            .map(|(id, _)| *id)
            .collect();
        for id in ids {
            let outcome = {
                let Some(entry) = self.sessions.get_mut(&id) else {
                    continue;
                };
                if entry.anticheat_last_ms == 0 {
                    entry.anticheat_last_ms = now_ms;
                    continue;
                }
                let diff = now_ms.wrapping_sub(entry.anticheat_last_ms);
                entry.anticheat_last_ms = now_ms;
                entry.anticheat.update(&self.config.anticheat, diff)
            };
            if let Some((action, reason, desync, dist)) = outcome {
                if self.config.anticheat.log_data {
                    self.log.out(
                        Level::Basic,
                        &format!(
                            "MovementAnticheat data: DesyncMs {desync} DesyncDist {dist} Cheats {reason}"
                        ),
                    );
                }
                self.process_anticheat_action(id, &reason, action);
            }
        }
    }
}

/// Wall-clock unix seconds.
/// Formation world queries over a map (walk-hit approximated by
/// passthrough until the map exposes walk-hit queries).
struct ActorFormationHost<'a> {
    map: &'a Map,
}

impl mangos_bots::FormationHost for ActorFormationHost<'_> {
    fn walk_hit_position(
        &self,
        _from: mangos_movement::Vec3,
        to: mangos_movement::Vec3,
    ) -> Option<mangos_movement::Vec3> {
        Some(to)
    }

    fn hostiles_near(&self, _bot: ObjectGuid, at: mangos_movement::Vec3, range: f32) -> bool {
        self.map.bot_hostiles_near_point(at.x, at.y, at.z, range)
    }
}

/// Bot-AI debug-line collector (logged after the tick).
struct VecDebug<'a>(&'a mut Vec<String>);

impl mangos_bots::BehaviorDebug for VecDebug<'_> {
    fn line(&mut self, text: String) {
        self.0.push(text);
    }
}

/// Bot host over the world actor (host boundary: maps + actor group/chat
/// state; no `&mut Map` crosses into `mangos-bots`).
struct ActorBotHost<'a> {
    world: &'a mut World,
    bot_low: u32,
}

impl ActorBotHost<'_> {
    fn map_key(&self) -> Option<MapKey> {
        self.world.player_map.get(&self.bot_low).copied()
    }

    fn unit_view(
        unit: &mangos_entities::unit::UnitBase,
        guid: ObjectGuid,
        is_player: bool,
        is_casting: bool,
    ) -> mangos_bots::UnitView {
        let pos = unit.world.position();
        let health_pct = if unit.max_health() == 0 {
            100.0
        } else {
            (f64::from(unit.health()) * 100.0 / f64::from(unit.max_health())) as f32
        };
        let target = unit
            .world
            .object
            .values()
            .get_guid(mangos_protocol::update_field_table::offsets::UNIT_FIELD_TARGET);
        mangos_bots::UnitView {
            guid,
            is_alive: unit.is_alive(),
            health_pct,
            health: unit.health(),
            max_health: unit.max_health(),
            position: (pos.x, pos.y, pos.z),
            orientation: pos.o,
            in_combat: unit.melee_victim.is_some(),
            is_player,
            class_id: unit.class(),
            victim: unit.melee_victim,
            target: if target.is_empty() {
                None
            } else {
                Some(target)
            },
            is_casting,
            power_type: unit.power_type(),
            power_pct: {
                let idx = usize::from(unit.power_type().min(4));
                let max = unit.max_power(idx);
                if max == 0 {
                    100.0
                } else {
                    (f64::from(unit.power(idx)) * 100.0 / f64::from(max)) as f32
                }
            },
        }
    }
}

impl mangos_bots::BotHost for ActorBotHost<'_> {
    fn me(&self) -> ObjectGuid {
        player_guid(self.bot_low)
    }

    fn unit(&self, guid: ObjectGuid) -> Option<mangos_bots::UnitView> {
        let map = self.map_key().and_then(|id| self.world.maps.get(&id))?;
        let casting = map.bot_casting_spell(guid).is_some();
        if let Some(player) = map.player(guid) {
            return Some(Self::unit_view(&player.unit, guid, true, casting));
        }
        map.creature(guid)
            .map(|creature| Self::unit_view(&creature.unit, guid, false, casting))
    }

    fn party_members(&self) -> Vec<ObjectGuid> {
        match self
            .world
            .player_group
            .get(&self.bot_low)
            .and_then(|key| self.world.groups.get(key))
        {
            Some(group) => group
                .members()
                .iter()
                .map(|slot| player_guid(slot.guid_low))
                .collect(),
            None => vec![self.me()],
        }
    }

    fn can_try_cast(&self, target: Option<ObjectGuid>, spell_id: u32) -> bool {
        // Cast precondition approximation (full range/LoS/power/cooldown
        // checks join the behaviours that need them): known spell, alive
        // self, alive target.
        let Some(map) = self.map_key().and_then(|id| self.world.maps.get(&id)) else {
            return false;
        };
        if !map.bot_knows_spell(self.me(), spell_id) {
            return false;
        }
        if !map.player(self.me()).is_some_and(|p| p.unit.is_alive()) {
            return false;
        }
        match target {
            Some(t) => self.unit(t).is_some_and(|v| v.is_alive),
            None => true,
        }
    }

    fn cast_spell(
        &mut self,
        target: Option<ObjectGuid>,
        spell_id: u32,
    ) -> mangos_bots::CastOutcome {
        let me = self.me();
        let Some(map) = self.map_key().and_then(|id| self.world.maps.get_mut(&id)) else {
            return mangos_bots::CastOutcome::Failed(0);
        };
        let target = match target {
            Some(t) => mangos_map::spells::CastTarget::Unit(t),
            None => mangos_map::spells::CastTarget::SelfCast,
        };
        let outcome = map.cast_spell(
            me,
            spell_id,
            target,
            mangos_map::spells::CastOptions::default(),
        );
        self.world.log.out(
            Level::Debug,
            &format!(
                "[BotCast] bot={} spell={spell_id} outcome={outcome:?}",
                self.bot_low
            ),
        );
        match outcome {
            mangos_map::spells::CastOutcome::Started => mangos_bots::CastOutcome::Ok,
            mangos_map::spells::CastOutcome::Failed(reason) => {
                mangos_bots::CastOutcome::Failed(reason)
            }
            mangos_map::spells::CastOutcome::UnknownSpell => mangos_bots::CastOutcome::UnknownSpell,
        }
    }

    fn move_chase(&mut self, target: ObjectGuid, distance: f32, angle: f32) {
        let me = self.me();
        if let Some(map) = self.map_key().and_then(|id| self.world.maps.get_mut(&id)) {
            map.creature_move_chase(me, target, distance, angle);
        }
    }

    fn move_follow(&mut self, target: ObjectGuid, distance: f32, angle: f32) {
        self.move_chase(target, distance, angle);
    }

    fn move_point(&mut self, x: f32, y: f32, z: f32) {
        let me = self.me();
        if let Some(map) = self.map_key().and_then(|id| self.world.maps.get_mut(&id)) {
            let dest = mangos_movement::movement_info::Position { x, y, z, o: 0.0 };
            map.creature_move_point(me, 0, dest, 0, 0.0, -10.0);
        }
    }

    fn stop_moving(&mut self) {
        let me = self.me();
        if let Some(map) = self.map_key().and_then(|id| self.world.maps.get_mut(&id)) {
            map.stop_moving(me);
        }
    }

    fn set_target(&mut self, target: Option<ObjectGuid>) {
        let me = self.me();
        if let Some(map) = self.map_key().and_then(|id| self.world.maps.get_mut(&id)) {
            map.bot_set_target(me, target.unwrap_or(ObjectGuid::EMPTY));
        }
    }

    fn say(&mut self, kind: mangos_bots::BotChatKind, text: &str) {
        self.world.bot_say(self.bot_low, kind, text);
    }

    fn whisper(&mut self, target: ObjectGuid, text: &str) {
        self.world.bot_whisper(self.bot_low, target.counter(), text);
    }

    fn attackers_of(&self, guid: ObjectGuid) -> Vec<ObjectGuid> {
        self.map_key()
            .and_then(|id| self.world.maps.get(&id))
            .map_or_else(Vec::new, |map| map.bot_attackers_of(guid))
    }

    fn has_aura(&self, guid: ObjectGuid, spell_id: u32) -> bool {
        self.map_key()
            .and_then(|id| self.world.maps.get(&id))
            .is_some_and(|map| map.bot_has_aura(guid, spell_id))
    }

    fn has_periodic_heal_aura(&self, guid: ObjectGuid) -> bool {
        self.map_key()
            .and_then(|id| self.world.maps.get(&id))
            .is_some_and(|map| map.bot_has_periodic_heal(guid))
    }

    fn knows_spell(&self, spell_id: u32) -> bool {
        let me = self.me();
        self.map_key()
            .and_then(|id| self.world.maps.get(&id))
            .is_some_and(|map| map.bot_knows_spell(me, spell_id))
    }

    fn hostile_count_around(&self, center: ObjectGuid, radius: f32) -> u8 {
        self.map_key()
            .and_then(|id| self.world.maps.get(&id))
            .map_or(0, |map| map.bot_hostile_count_around(center, radius))
    }

    fn incoming_damage(&self, guid: ObjectGuid) -> i32 {
        self.map_key()
            .and_then(|id| self.world.maps.get(&id))
            .map_or(0, |map| map.bot_incoming_damage(guid))
    }

    fn party_tank(&self) -> Option<ObjectGuid> {
        self.world.find_party_tank(self.bot_low).map(player_guid)
    }

    fn party_leader(&self) -> Option<ObjectGuid> {
        if let Some(group) = self
            .world
            .player_group
            .get(&self.bot_low)
            .and_then(|key| self.world.groups.get(key))
        {
            return Some(player_guid(group.leader_low()));
        }
        self.world
            .bots
            .get(&self.bot_low)
            .and_then(|bot| bot.leader_low)
            .map(player_guid)
    }

    fn threat_of(&self, enemy: ObjectGuid, who: ObjectGuid) -> f32 {
        self.map_key()
            .and_then(|id| self.world.maps.get(&id))
            .map_or(0.0, |map| map.threat_on(enemy, who))
    }

    fn motion_kind(&self) -> mangos_bots::MotionKind {
        let me = self.me();
        let motion_type = self
            .map_key()
            .and_then(|id| self.world.maps.get(&id))
            .map_or(0, |map| map.motion_type_of(me));
        match motion_type {
            x if x == mangos_map::motion::IDLE_MOTION_TYPE => mangos_bots::MotionKind::Idle,
            x if x == mangos_map::motion::CHASE_MOTION_TYPE => mangos_bots::MotionKind::Chase,
            x if x == mangos_map::motion::POINT_MOTION_TYPE => mangos_bots::MotionKind::Point,
            _ => mangos_bots::MotionKind::Other,
        }
    }

    fn attack_stop(&mut self) {
        let me = self.me();
        if let Some(map) = self.map_key().and_then(|id| self.world.maps.get_mut(&id)) {
            map.bot_attack_stop(me);
        }
    }

    fn can_reach_melee(&self, target: ObjectGuid) -> bool {
        let me = self.me();
        self.map_key()
            .and_then(|id| self.world.maps.get(&id))
            .is_some_and(|map| map.bot_can_reach_melee(me, target))
    }

    fn dispel_target(&self, spell_id: u32) -> Option<ObjectGuid> {
        self.world.bot_dispel_target(self.bot_low, spell_id)
    }

    fn cc_marks(&self) -> Vec<u8> {
        self.world
            .bots
            .get(&self.bot_low)
            .map_or_else(Vec::new, |bot| bot.cc_marks.clone())
    }

    fn marked_target(&self, icon: u8) -> Option<ObjectGuid> {
        let group = self
            .world
            .player_group
            .get(&self.bot_low)
            .and_then(|key| self.world.groups.get(key))?;
        let raw = group.target_with_icon(usize::from(icon));
        if raw == 0 {
            None
        } else {
            Some(ObjectGuid::from_raw(raw))
        }
    }

    fn is_marked(&self, guid: ObjectGuid) -> bool {
        let Some(group) = self
            .world
            .player_group
            .get(&self.bot_low)
            .and_then(|key| self.world.groups.get(key))
        else {
            return false;
        };
        (0..crate::group::TARGET_ICON_COUNT).any(|icon| group.target_with_icon(icon) == guid.raw())
    }

    fn auto_mark_cc(&mut self, target: ObjectGuid) -> bool {
        // Moon > Square > Diamond > Triangle.
        const CC_ICONS: [u8; 4] = [4, 5, 2, 3];
        let Some(key) = self.world.player_group.get(&self.bot_low).copied() else {
            return false;
        };
        for icon in CC_ICONS {
            let free = self
                .world
                .groups
                .get(&key)
                .is_some_and(|group| group.target_with_icon(usize::from(icon)) == 0);
            if !free {
                continue;
            }
            if let Some(group) = self.world.groups.get_mut(&key) {
                let fx = group.set_target_icon(usize::from(icon), target.raw());
                self.world.apply_group_fx(fx);
            }
            if let Some(bot) = self.world.bots.get_mut(&self.bot_low) {
                bot.cc_marks.push(icon);
            }
            return true;
        }
        false
    }

    fn is_ccd(&self, guid: ObjectGuid) -> bool {
        self.map_key()
            .and_then(|id| self.world.maps.get(&id))
            .is_some_and(|map| map.bot_is_ccd(guid))
    }

    fn clear_target(&mut self) {
        self.set_target(None);
    }

    fn has_aura_type(&self, guid: ObjectGuid, aura_type: u32) -> bool {
        self.map_key()
            .and_then(|id| self.world.maps.get(&id))
            .is_some_and(|map| map.bot_has_aura_type(guid, aura_type))
    }

    fn cancel_aura(&mut self, spell_id: u32) {
        let me = self.me();
        if let Some(map) = self.map_key().and_then(|id| self.world.maps.get_mut(&id)) {
            map.cancel_aura(me, spell_id);
        }
    }

    fn remove_shapeshift(&mut self) {
        let me = self.me();
        if let Some(map) = self.map_key().and_then(|id| self.world.maps.get_mut(&id)) {
            map.bot_remove_shapeshift(me);
        }
    }

    fn pet(&self) -> Option<ObjectGuid> {
        // No pet system host-side yet; pet behaviours stay inert.
        None
    }

    fn pet_attack(&mut self, _target: ObjectGuid) {}

    fn summon_pet_if_needed(&mut self) {}

    fn cast_weapon_buff(&mut self, _spell_id: u32, _offhand: bool) -> bool {
        false
    }

    fn totem_present(&self, slot: u32) -> bool {
        self.world.bots.get(&self.bot_low).is_some_and(|bot| {
            bot.totem_cast_at
                .get(usize::try_from(slot).unwrap_or(usize::MAX))
                .copied()
                .flatten()
                .is_some_and(|at| at.elapsed() < std::time::Duration::from_secs(60))
        })
    }

    fn note_totem_cast(&mut self, slot: u32) {
        if let Some(bot) = self.world.bots.get_mut(&self.bot_low) {
            if let Ok(idx) = usize::try_from(slot) {
                if let Some(entry) = bot.totem_cast_at.get_mut(idx) {
                    *entry = Some(Instant::now());
                }
            }
        }
    }

    fn face(&mut self, target: ObjectGuid) {
        let me = self.me();
        if let Some(map) = self.map_key().and_then(|id| self.world.maps.get_mut(&id)) {
            map.bot_face(me, target);
        }
    }

    fn pick_index(&mut self, len: usize) -> usize {
        if len == 0 {
            return 0;
        }
        let mut rng = rand::rng();
        rand::Rng::random_range(&mut rng, 0..len)
    }
}

/// `unix_now` as a mail-time i64.
#[allow(clippy::cast_possible_wrap)]
fn unix_now_i64() -> i64 {
    unix_now() as i64
}

/// u32 money into the mail rows' i32 columns (C++
/// stores both as unsigned; the row type is signed).
#[allow(clippy::cast_possible_wrap)]
fn money_as_i32(value: u32) -> i32 {
    value as i32
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Tutorial word/bit split for a `CMSG_TUTORIAL_FLAG` flag value
/// (`WorldSession::HandleTutorialFlagOpcode`): `None` when the word
/// index is out of range (the C++ handler silently returns).
fn tutorial_flag_slot(flag: u32) -> Option<(usize, u32)> {
    let word = flag / 32;
    if word >= 8 {
        return None;
    }
    Some((word as usize, flag % 32))
}

/// `WorldSession::SetTutorialInt`: write on change, promoting
/// `Unchanged` to `Changed` (`New` stays `New`).
fn set_tutorial_int(flags: &mut [u32; 8], state: &mut TutorialState, index: usize, value: u32) {
    if flags[index] != value {
        flags[index] = value;
        if *state == TutorialState::Unchanged {
            *state = TutorialState::Changed;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inv_row(
        item_guid: u32,
        item_id: u32,
        count: u32,
        bag: u32,
        slot: u8,
    ) -> mangos_db::character_load::InventoryRow {
        mangos_db::character_load::InventoryRow {
            item: mangos_db::character_load::ItemInstanceRow {
                creator_guid: 0,
                gift_creator_guid: 0,
                count,
                duration: 0,
                charges: String::new(),
                flags: 0,
                enchantments: String::new(),
                random_property_id: 0,
                durability: 0,
                text: 0,
                item_guid,
                item_id,
                generated_loot: 0,
            },
            bag,
            slot,
        }
    }

    fn test_proto(
        item_id: u32,
        stackable: u32,
    ) -> mangos_world_data::item_prototype::ItemPrototype {
        mangos_world_data::item_prototype::ItemPrototype {
            item_id,
            stackable,
            ..Default::default()
        }
    }

    #[test]
    fn store_plan_merges_then_fills_free_slots() {
        let protos = mangos_world_data::item_prototype::ItemPrototypes::default();
        let inv = vec![inv_row(10, 118, 3, 0, 23)];
        let plan = plan_store_new_item(&inv, &test_proto(118, 5), 4, &protos);
        assert_eq!(
            plan,
            vec![
                StoreDest::Merge {
                    item_guid: 10,
                    add: 2,
                    new_count: 5,
                },
                StoreDest::New {
                    bag: 0,
                    slot: 24,
                    count: 2,
                },
            ]
        );
    }

    #[test]
    fn store_plan_unique_cap_blocks() {
        let protos = mangos_world_data::item_prototype::ItemPrototypes::default();
        let inv = vec![inv_row(10, 6948, 1, 0, 23)];
        let mut proto = test_proto(6948, 1);
        proto.max_count = 1;
        assert!(plan_store_new_item(&inv, &proto, 1, &protos).is_empty());
    }

    #[test]
    fn store_plan_spills_into_equipped_bag() {
        let mut bag_proto = test_proto(4500, 1);
        bag_proto.container_slots = 2;
        let protos = mangos_world_data::item_prototype::ItemPrototypes::from_entries_for_tests(
            std::collections::HashMap::from([(4500, bag_proto)]),
        );
        let mut inv: Vec<_> = (23..39u8)
            .map(|slot| inv_row(100 + u32::from(slot), 999, 1, 0, slot))
            .collect();
        inv.push(inv_row(77, 4500, 1, 0, 19));
        let plan = plan_store_new_item(&inv, &test_proto(118, 5), 1, &protos);
        assert_eq!(
            plan,
            vec![StoreDest::New {
                bag: 77,
                slot: 0,
                count: 1,
            }]
        );
    }

    #[test]
    fn store_plan_unstackable_uses_one_slot_each() {
        let protos = mangos_world_data::item_prototype::ItemPrototypes::default();
        let plan = plan_store_new_item(&[], &test_proto(25, 1), 2, &protos);
        assert_eq!(
            plan,
            vec![
                StoreDest::New {
                    bag: 0,
                    slot: 23,
                    count: 1,
                },
                StoreDest::New {
                    bag: 0,
                    slot: 24,
                    count: 1,
                },
            ]
        );
    }

    #[test]
    fn defense_message_packet_bytes() {
        let packet = build_defense_message_packet(139, "Taken");
        assert_eq!(packet.opcode(), opcode_id::SMSG_DEFENSE_MESSAGE);
        let mut expected = 139u32.to_le_bytes().to_vec();
        expected.extend_from_slice(&6u32.to_le_bytes());
        expected.extend_from_slice(b"Taken\0");
        assert_eq!(packet.body(), expected.as_slice());
    }

    #[test]
    fn health_stamp_advances() {
        let health = WorldHealth::new();
        assert_eq!(health.tick_count(), 0);
        health.stamp_tick();
        health.stamp_tick();
        assert_eq!(health.tick_count(), 2);
        assert!(health.tick_age() < Duration::from_secs(1));
    }

    #[test]
    fn tutorial_flag_slot_splits_word_and_bit() {
        assert_eq!(tutorial_flag_slot(0), Some((0, 0)));
        assert_eq!(tutorial_flag_slot(31), Some((0, 31)));
        assert_eq!(tutorial_flag_slot(32), Some((1, 0)));
        assert_eq!(tutorial_flag_slot(255), Some((7, 31)));
    }

    #[test]
    fn tutorial_flag_slot_rejects_word_eight_and_up() {
        assert_eq!(tutorial_flag_slot(256), None);
        assert_eq!(tutorial_flag_slot(257), None);
        assert_eq!(tutorial_flag_slot(u32::MAX), None);
    }

    #[test]
    fn set_tutorial_int_promotes_unchanged_to_changed() {
        let mut flags = [0u32; 8];
        let mut state = TutorialState::Unchanged;
        set_tutorial_int(&mut flags, &mut state, 0, 0x3);
        assert_eq!(flags[0], 0x3);
        assert_eq!(state, TutorialState::Changed);
    }

    #[test]
    fn set_tutorial_int_same_value_keeps_state() {
        let mut flags = [0xFFFF_FFFFu32; 8];
        let mut state = TutorialState::Unchanged;
        set_tutorial_int(&mut flags, &mut state, 3, 0xFFFF_FFFF);
        assert_eq!(state, TutorialState::Unchanged);
    }

    #[test]
    fn set_tutorial_int_new_stays_new() {
        let mut flags = [0u32; 8];
        let mut state = TutorialState::New;
        set_tutorial_int(&mut flags, &mut state, 1, 0x5);
        assert_eq!(flags[1], 0x5);
        assert_eq!(state, TutorialState::New);
    }

    #[test]
    fn set_tutorial_int_changed_stays_changed() {
        let mut flags = [0u32; 8];
        let mut state = TutorialState::Changed;
        set_tutorial_int(&mut flags, &mut state, 2, 0x1);
        assert_eq!(state, TutorialState::Changed);
    }

    #[test]
    fn set_tutorial_int_flag_bit_or_matches_handler() {
        // `HandleTutorialFlagOpcode` for flag 0: word 0, bit 0.
        let mut flags = [0x2u32, 0, 0, 0, 0, 0, 0, 0x8000_0000];
        let mut state = TutorialState::Unchanged;
        let (word, bit) = tutorial_flag_slot(0).expect("slot");
        let value = flags[word] | (1 << bit);
        set_tutorial_int(&mut flags, &mut state, word, value);
        assert_eq!(flags[0], 0x3);
        assert_eq!(state, TutorialState::Changed);
    }

    #[test]
    fn set_tutorial_int_clear_and_reset_words() {
        // `HandleTutorialClearOpcode` then `HandleTutorialResetOpcode`.
        let mut flags = [0u32; 8];
        let mut state = TutorialState::Unchanged;
        for word in 0..8 {
            set_tutorial_int(&mut flags, &mut state, word, 0xFFFF_FFFF);
        }
        assert_eq!(flags, [0xFFFF_FFFF; 8]);
        assert_eq!(state, TutorialState::Changed);
        for word in 0..8 {
            set_tutorial_int(&mut flags, &mut state, word, 0);
        }
        assert_eq!(flags, [0; 8]);
    }
}
