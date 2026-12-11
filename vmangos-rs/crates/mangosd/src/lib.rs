//! Rust `mangosd` world server: Tokio runtime + world actor +
//! per-map executors.
//!
//! Boot/session skeleton — listener, socket-layer auth and ping, a
//! single world actor on the 50 ms tick, and opcode dispatch over the
//! generated 828-slot table. Later systems extend this skeleton;
//! nothing here invents behaviour outside it.

pub mod account_data;
pub mod addon_info;
pub mod anticheat;
pub mod auction;
pub mod auth;
pub mod channels;
pub mod char_enum;
pub mod char_queries;
pub mod character_save;
pub mod chat;
pub mod commands;
pub mod console;
pub mod group;
pub mod guild;
pub mod mail;
pub mod petition;
pub mod ping;
pub mod player_login;
pub mod queries;
pub mod remote_admin;
pub mod session_core;
pub mod soap;
pub mod social;
pub mod socket;
pub mod ticket;
pub mod trade;
pub mod warden;
pub mod who;
pub mod wnl;
pub mod world_actor;

use std::net::{IpAddr, Ipv4Addr};

use mangos_config::Config;

/// `SHUTDOWN_EXIT_CODE`: clean shutdown.
pub const SHUTDOWN_EXIT_CODE: u8 = 0;
/// `ERROR_EXIT_CODE`: error exit.
pub const ERROR_EXIT_CODE: u8 = 1;
/// `RESTART_EXIT_CODE`: what SIGINT maps to. Load-bearing
/// for the supervisor.
pub const RESTART_EXIT_CODE: u8 = 2;

/// `EXPECTED_MANGOSD_CLIENT_BUILD` for the 1.12.1 progression gate.
pub const ACCEPTED_CLIENT_BUILDS: [u32; 3] = [5875, 6005, 6141];

/// Client-build accept check.
#[must_use]
pub fn is_acceptable_client_build(build: u32) -> bool {
    ACCEPTED_CLIENT_BUILDS.contains(&build)
}

/// Account security levels, kept as the raw u8 the DB stores.
pub mod security {
    pub const PLAYER: u8 = 0;
    /// Moderator level.
    pub const MODERATOR: u8 = 1;
    /// Ticket-master level.
    pub const TICKETMASTER: u8 = 2;
    /// Game-master level.
    pub const GAMEMASTER: u8 = 3;
    /// Basic-admin level.
    pub const BASIC_ADMIN: u8 = 4;
    /// Developer level.
    pub const DEVELOPER: u8 = 5;
    pub const ADMINISTRATOR: u8 = 6;
    /// Console level.
    pub const CONSOLE: u8 = 7;
}

/// The `mangosd.conf` keys the server consumes. Defaults
/// mirror the config-code calls and integer fallbacks,
/// not the `.dist` file's explicit values, so an absent key
/// behaves the same.
#[derive(Clone, Debug)]
#[allow(clippy::struct_excessive_bools)]
pub struct ServerConfig {
    /// `RealmID`; 0/missing fails boot.
    pub realm_id: u32,
    /// `WorldServerPort` (default 8085).
    pub port: u16,
    /// `BindIP` (default `0.0.0.0`).
    pub bind_ip: IpAddr,
    /// `MaxOverspeedPings` (default 2; 0 disables; 1 clamps to 2).
    pub max_overspeed_pings: u32,
    /// `Network.KickOnBadPacket` (default false).
    pub kick_on_bad_packet: bool,
    /// `Network.TimeoutSecsIfNoAuth` (default 10, 0 disables).
    pub no_auth_timeout_secs: u32,
    /// `CharacterScreenMaxIdleTime` seconds (code default 0 =
    /// disabled; the `.dist` file sets 900).
    pub character_screen_max_idle_secs: u32,
    /// Security level floor for auth, derived from `PlayerLimit`:
    /// a non-positive limit `-n` demands security `n`; any positive
    /// limit is a plain player count and imposes no floor.
    /// `PlayerLimit` defaults to 100.
    pub player_security_limit: u8,
    /// `Antiflood.Sanction` raw bitmask (default
    /// `CHEAT_ACTION_KICK = 0x08`). The kick bit is honored and
    /// the rest logged; the full anticheat action lands later.
    pub antiflood_sanction: u32,
    /// Raw `PlayerLimit` (default 100): positive = admission
    /// cap (login queue beyond it), non-positive encodes the
    /// security floor in `player_security_limit`.
    pub player_limit: i32,
    /// `LoginQueue.GracePeriodSecs` (default 0).
    pub login_queue_grace_secs: u32,
    /// `RestrictUnverifiedAccounts` (default false);
    /// drives the trial billing flags.
    pub restrict_unverified_accounts: bool,
    /// World available (default true); when false, plain players get the
    /// character-login-failed packet.
    pub world_available: bool,
    /// `WowPatch` (default 0 = patch 1.2, clamped to 10 at the
    /// 1.12 gate).
    pub wow_patch: u32,
    /// `MaintenanceDay` (default 4, clamped 0-6):
    /// weekday of honor maintenance.
    pub maintenance_day: u32,
    /// `MinHonorKills` raw value (default 0 = patch
    /// default resolved in the maintenancer).
    pub min_honor_kills: u32,
    /// `RpDecay` (default 0.2, clamped 0-1).
    pub rp_decay: f32,
    /// `PvP.PoolSizePerFaction` (default 0).
    pub pvp_pool_size_per_faction: u32,
    /// `PvP.DishonorableKills` (default true).
    pub pvp_dishonorable_kills: bool,
    /// `PvP.CityProtector` (default true).
    pub pvp_city_protector: bool,
    /// `AutoHonorRestart` (default true).
    pub auto_honor_restart: bool,
    /// `Event.Announce` (dist default 0).
    pub event_announce: bool,
    /// `PvP.AccurateTimeline` (default true).
    pub pvp_accurate_timeline: bool,
    /// `PvP.AccurateRewards` (default true).
    pub pvp_accurate_rewards: bool,
    /// `TimeZoneOffset` in hours (default 0).
    pub time_zone_offset_hours: i32,
    /// `HonorDir` (default `./`).
    pub honor_dir: String,
    /// `UpdateUptimeInterval` in minutes (default 10).
    /// Zero disables the periodic refresh (the timer would
    /// fire every tick at 0; recorded deviation, dist
    /// default is 10).
    pub uptime_update_mins: u32,
    /// `Motd` base text; the patch banner is appended at load.
    pub motd: String,
    /// `GameType` (default 0 = NORMAL). `FFA_PVP` (16) is
    /// published as `PVP` (1).
    pub game_type: u32,
    /// `RealmZone` (default 1 = DEVELOPMENT).
    pub realm_zone: u32,
    /// `AllowTwoSide.AddFriend` (default false).
    pub allow_two_side_add_friend: bool,
    /// `AllowTwoSide.WhoList` (default false).
    pub allow_two_side_who_list: bool,
    /// `AllowTwoSide.Interaction.Chat` (default false).
    pub allow_two_side_interaction_chat: bool,
    /// `AllowTwoSide.Interaction.Channel` (default false).
    pub allow_two_side_interaction_channel: bool,
    /// `AllowTwoSide.Interaction.Group` (default false).
    pub allow_two_side_interaction_group: bool,
    /// `AllowTwoSide.Interaction.Guild` (default false).
    pub allow_two_side_interaction_guild: bool,
    /// `Guild.EventLogRecordsCount` (default 100, min 100).
    pub guild_event_log_count: u32,
    /// `MinPetitionSigns` (default 9, clamped 0..=9):
    /// signatures that complete a guild charter petition.
    pub min_petition_signs: u32,
    /// `MinCharterName` (default 2, clamped 2..=24).
    pub min_charter_name: u32,
    /// `StrictCharterNames` (default 0).
    pub strict_charter_names: u32,
    /// `CharactersCreatingDisabled` team mask (default 0):
    /// bit 0 Alliance, bit 1 Horde.
    pub characters_creating_disabled: u32,
    /// `CharactersPerRealm` (default 10, clamped 1..=10).
    pub characters_per_realm: u32,
    /// `AllowTwoSide.Accounts` (default false): both factions
    /// on one account on a `PvP` realm.
    pub allow_two_side_accounts: bool,
    /// `StartPlayerLevel` (default 1; clamped to the DBC max
    /// level at use).
    pub start_player_level: u32,
    /// `GM.StartLevel` (default 1; floored at `StartPlayerLevel`).
    pub start_gm_level: u32,
    /// `StartPlayerMoney` (default 0 copper).
    pub start_player_money: u32,
    /// `MinPlayerName` (default 2, clamped 2..=12).
    pub min_player_name: u32,
    /// `StrictPlayerNames` (default 0).
    pub strict_player_names: u32,
    /// `CharDelete.Method` (default 0, clamped 0..=1).
    pub char_delete_method: u32,
    /// `CharDelete.MinLevel` (default 0): below it, deletes
    /// always fully erase.
    pub char_delete_min_level: u32,
    /// `CharDelete.KeepDays` (default 30): soft-deleted retention
    /// before the final sweep; 0 disables the sweep.
    pub char_delete_keep_days: u32,
    /// `Visibility.Distance.Continents` (default 100).
    pub visibility_continents: f32,
    /// `Visibility.Distance.Instances` (170).
    pub visibility_instances: f32,
    /// `Visibility.Distance.BG` (code default 533;
    /// dist template's 180 is stale).
    pub visibility_bg: f32,
    /// `Visibility.Distance.Grey.Unit` (1) /
    /// `.Grey.Object` (10).
    pub visibility_grey_unit: f32,
    pub visibility_grey_object: f32,
    /// `Visibility.RelocationLowerLimit` (10).
    pub visibility_relocation_lower_limit: f32,
    /// `Visibility.ForceActiveObjects` (true).
    pub visibility_force_active_objects: bool,
    /// `Rate.Creature.*` + `Corpse.Decay.*`
    /// (all 1.0 / decay seconds).
    pub creature_rates: mangos_entities::creature::CreatureRates,
    /// `Rate.Creature.Aggro` (1.0).
    pub rate_creature_aggro: f32,
    /// `Rate.Drop.Item.*` by quality + Referenced +
    /// `Rate.Drop.Money` (all 1.0).
    pub loot_rates: mangos_world_data::loot::LootRates,
    /// `Rate.Corpse.Decay.Looted` (0.0).
    pub rate_corpse_decay_looted: f32,
    /// `MaxGroupXPDistance` (74.0).
    pub max_group_xp_distance: f32,
    /// `Quests.LowLevelHideDiff` (4; negative
    /// disables the low-level hide icon downgrade).
    pub quest_low_level_hide_diff: i32,
    /// `Quests.HighLevelHideDiff` (7; negative
    /// disables the too-high quest hide).
    pub quest_high_level_hide_diff: i32,
    /// `ShowHealthValues` (false): strangers see
    /// real health values instead of percent words.
    pub show_health_values: bool,
    /// `SendLootRollUponReconnect` (false).
    pub send_loot_roll_upon_reconnect: bool,
    /// `AllFlightPaths` (false): login sets the
    /// taxi-cheat extra flag.
    pub all_flight_paths: bool,
    /// `AddonChannel` (true): addon-language chat
    /// is dropped when disabled.
    pub addon_channel: bool,
    /// `OpenVanilla.Enable` (default false): master switch for the
    /// HI/WNL server hook. No greeting is sent while off, and every
    /// `.wnl` line is consumed silently.
    pub openvanilla_enable: bool,
    /// `OpenVanilla.Carrier` (`addon` default, `system` fallback).
    /// Whisper is implemented but never selectable here.
    pub openvanilla_carrier: String,
    /// `OpenVanilla.HiVersion` (default `1`, cosmetic display text).
    pub openvanilla_hi_version: String,
    /// `OpenVanilla.Quests.Enable` (default: the master switch):
    /// CP quest pins + QZ/QM companions (S3/JEF-214). Off answers
    /// nothing and advertises no quest caps.
    pub openvanilla_quests_enable: bool,
    /// `OpenVanilla.Threat.Enable` (default: the master switch):
    /// VG threat feed (S4/JEF-215). Off pushes nothing and
    /// advertises no threat caps.
    pub openvanilla_threat_enable: bool,
    /// `OpenVanilla.Prices.Enable` (default: the master switch):
    /// LG price tooltips (S5/JEF-216). Off answers nothing and
    /// advertises no prices caps.
    pub openvanilla_prices_enable: bool,
    /// `OpenVanilla.Plates.Enable` (default: the master switch):
    /// VS nameplate debuff timers (S6/JEF-217). Off pushes nothing
    /// and advertises no plates caps.
    pub openvanilla_plates_enable: bool,
    /// `OpenVanilla.Achievements.Enable` (default: the master switch):
    /// AC achievements, points only (S7/JEF-218). Off answers
    /// nothing and advertises no achievement caps.
    pub openvanilla_achievements_enable: bool,
    /// `OpenVanilla.Talents.Enable` (default: the master switch):
    /// RS free resets + SP dual specs (S8/JEF-219). Off answers
    /// nothing and advertises no talent caps. The stock trainer
    /// respec path is untouched either way.
    pub openvanilla_talents_enable: bool,
    /// `OpenVanilla.Loot.Enable` (default: the master switch):
    /// AL merged area loot (S9/JEF-220). Off keeps single-corpse
    /// windows with no `AL` line and advertises no loot caps.
    /// Take-All then resolves through the stock path exactly as
    /// today — this is the kill-switch (design §7.7).
    pub openvanilla_loot_enable: bool,
    /// `OpenVanilla.Casting.Enable` (default: the master switch):
    /// CL enemy cast data (S11/JEF-222). Off pushes nothing and
    /// advertises no casting caps. Swing timers stay local either
    /// way — no wire interaction by design.
    pub openvanilla_casting_enable: bool,
    /// `Rate.Health` (1.0).
    pub rate_health: f32,
    /// `Rate.Mana` (1.0).
    pub rate_mana: f32,
    /// `Rate.Rage.Loss` (1.0).
    pub rate_rage_loss: f32,
    /// `Rate.Rage.Income` (1.0).
    pub rate_rage_income: f32,
    /// `Rate.Energy` (1.0).
    pub rate_energy: f32,
    /// `Rate.Rest.*` multipliers (all 1.0).
    pub rest_rates: mangos_entities::player::RestRates,
    /// `Death.SicknessLevel` (default 11).
    pub death_sickness_level: i32,
    /// `Death.CorpseReclaimDelay.PvP` (default true).
    pub corpse_reclaim_delay_pvp: bool,
    /// `Death.CorpseReclaimDelay.PvE` (default true).
    pub corpse_reclaim_delay_pve: bool,
    /// `Death.Bones.World` (default true).
    pub death_bones_world: bool,
    /// `Death.Bones.Battleground` (default true).
    pub death_bones_bg: bool,
    /// `Rate.Respec*` + `Progression.NoRespecPriceDecay`.
    pub respec: mangos_map::map::RespecConfig,
    /// `AllowTwoSide.Interaction.Mail` (default false).
    pub allow_two_side_interaction_mail: bool,
    /// `AllowTwoSide.Interaction.Trade` (default false).
    pub allow_two_side_interaction_trade: bool,
    /// `MailDeliveryDelay` seconds (default 3600).
    pub mail_delivery_delay_secs: u32,
    /// `GM.AllowTrades` (default true).
    pub gm_allow_trades: bool,
    /// `GMTickets.Enable` (default true): the client ticket
    /// queue switch.
    pub gm_tickets_enable: bool,
    /// `GMTickets.MinLevel` (default 0): minimum level that may
    /// open a ticket.
    pub gm_tickets_min_level: u32,
    /// `MailSpam.Level` (default 1).
    pub mailspam_level: u32,
    /// `MailSpam.Money` (default 0).
    pub mailspam_money: u32,
    /// `MailSpam.Item` (default false).
    pub mailspam_item: bool,
    /// `MailSpam.ExpireSecs` (default 0).
    pub mailspam_expire_secs: u32,
    /// `MailSpam.MaxMails` (default 2).
    pub mailspam_max_mails: u32,
    /// `Mails.COD.ForceTag.MaxLevel` (default 0).
    pub cod_force_tag_max_level: u32,
    /// `AllowTwoSide.Interaction.Auction` (default false).
    pub allow_two_side_interaction_auction: bool,
    /// `Progression.UnlinkedAuctionHouses` (default true):
    /// separate house per DBC entry before patch 1.9.
    pub unlinked_auction_houses: bool,
    /// `Rate.Auction.Time` (default 1.0).
    pub rate_auction_time: f32,
    /// `Rate.Auction.Deposit` (default 1.0).
    pub rate_auction_deposit: f32,
    /// `Rate.Auction.Cut` (default 1.0).
    pub rate_auction_cut: f32,
    /// `Instance.IgnoreLevel`.
    pub instance_ignore_level: bool,
    /// `Rate.InstanceResetTime`.
    pub rate_instance_reset_time: f32,
    /// `Rate.XP.Kill` (default 1.0; production conf runs 1.4).
    pub rate_xp_kill: f32,
    /// `Rate.XP.Kill.Elite` (default 1.0).
    pub rate_xp_kill_elite: f32,
    /// `Rate.XP.Quest` (default 1.0).
    pub rate_xp_quest: f32,
    /// `Rate.Drop.Money` (quest money rewards).
    pub rate_drop_money: f32,
    /// `Rate.XP.Explore` (default 1.0).
    pub rate_xp_explore: f32,
    /// `Rate.Reputation.Gain` (default 1.0).
    pub rate_reputation_gain: f32,
    /// `Rate.Reputation.LowLevel.Kill` (default 1.0).
    pub rate_reputation_lowlevel_kill: f32,
    /// `Spell.ProcDelay` batching window in ms (code default
    /// 400; example conf ships 800).
    pub spell_proc_delay_ms: u32,
    /// `Anticheat.*` movement-anticheat family.
    pub anticheat: crate::anticheat::AnticheatConfig,
    /// `Auction.Deposit.Min` (default 0).
    pub auction_deposit_min: u32,
    /// `Auction.AccountConcurrentLimit` (default 0 = unlimited).
    pub auction_account_concurrent_limit: u32,
    /// `PlayerCommands` (default true): whether player sessions
    /// may use dot commands at all.
    pub player_commands: bool,
    /// `GM.JoinOppositeFactionChannels` (default false,
    /// forced false when two-side chat is on).
    pub gm_join_opposite_faction_channels: bool,
    /// `Channel.SilentlyGMJoin` (default false).
    pub channel_silently_gm_join: bool,
    /// `ChannelInvite.MinLevel` (default 10).
    pub channel_invite_min_level: u32,
    /// `WorldChan.MinLevel` (default 0).
    pub world_chan_min_level: u32,
    /// `ListenRange.Say` (default 25).
    pub listen_range_say: f32,
    /// `ListenRange.Yell` (default 300).
    pub listen_range_yell: f32,
    /// `ListenRange.TextEmote` (default 25).
    pub listen_range_text_emote: f32,
    /// `YellRange.LinearScale.MaxLevel` (default 0 = off).
    pub yell_range_linear_scale_max_level: u32,
    /// `YellRange.QuadraticScale.MaxLevel` (default 0 = off).
    pub yell_range_quadratic_scale_max_level: u32,
    /// `YellRange.Min` (default 0).
    pub yell_range_min: u32,
    /// `GM.InWhoList.Level` (default `SEC_ADMINISTRATOR`):
    /// accounts above this security are hidden from player
    /// who lists.
    pub gm_level_in_who_list: u8,
    /// `Item.PreventDataMining` (default true).
    pub prevent_item_datamining: bool,
    /// `ActivateWeather` (default true).
    pub activate_weather: bool,
    /// `OutdoorPvP.SI.Enable` (default true): Silithus turn-ins
    /// on map 1.
    pub outdoor_pvp_si_enable: bool,
    /// `OutdoorPvP.EP.Enable` (default true): Eastern
    /// Plaguelands tower sliders on map 0.
    pub outdoor_pvp_ep_enable: bool,
    /// `vmap.enableLOS` (default false).
    pub vmap_enable_los: bool,
    /// `vmap.enableHeight` (default false).
    pub vmap_enable_height: bool,
    /// `ChangeWeatherInterval` in milliseconds (default
    /// 600000 = 10 minutes).
    pub change_weather_interval_ms: u32,
    /// `BotChat.*` chat config.
    pub bot_chat: mangos_bots::chat::ChatConfig,
    /// `BotService.Enable` (default true).
    pub bot_service_enable: bool,
    /// `BotService.Buy.BudgetPerDay` gold (default 200).
    pub bot_service_buy_budget_gold: u32,
    /// `RandomBot.*` / `PlayerBot.*` population config.
    pub bot_population: mangos_bots::population::PopulationConfig,
    /// `BotDirector.Enable` (default true).
    pub bot_director_enable: bool,
    /// `BotDirector.UpdateInterval` ms (default 120000).
    pub bot_director_interval_ms: u32,
    /// `GuildBot.*` config.
    pub guild_bot: mangos_bots::guild_bots::GuildBotConfig,
    /// `AHBot.*` config.
    pub ah_bot: mangos_bots::ah_bot::AhBotConfig,
    /// `PlayerSave.Interval` milliseconds (default 15 minutes).
    pub player_save_interval_ms: u32,
    /// `PlayerSave.Stats.MinLevel` (default 0,
    /// clamped from the config range).
    pub player_save_stats_min_level: u32,
    /// `PlayerSave.Stats.SaveOnlyOnLogout` (default true).
    pub player_save_stats_only_on_logout: bool,
    /// `PlayerBot.AllowSaving` (default false).
    pub player_bot_allow_saving: bool,
    /// `BenchTrace.Enable` (default false): append bot_sim-shaped JSONL
    /// decision-trace events for one named bot to `BenchTrace.Path`.
    /// Tracer scaffolding for the leveling bench; the JEF-101 planner
    /// owns the permanent logging design.
    pub bench_trace_enable: bool,
    /// `BenchTrace.Bot` (default empty = no bot traced).
    pub bench_trace_bot: String,
    /// `BenchTrace.Path` (default `bench-trace.jsonl`, relative to the
    /// server working directory).
    pub bench_trace_path: String,
    /// `BenchTrace.KillTarget` (default 10): kills after which the tracer
    /// emits `run_end`.
    pub bench_trace_kill_target: u32,
    /// `BenchSkill.Enable` (default false): run one named skill live for
    /// the configured bench bot through a `SkillRunner` in the bot tick,
    /// emitting `skill_start`/`skill_end` into the `BenchTrace` file.
    /// Bench-only leveling-bench wiring; production ships it off, and an
    /// unconfigured server behaves exactly as before.
    pub bench_skill_enable: bool,
    /// `BenchSkill.Bot` (default empty = no bot): character name of the
    /// bench bot that executes the skill (normally the `BenchTrace.Bot`).
    pub bench_skill_bot: String,
    /// `BenchSkill.Skill` (default empty = none): one of the
    /// `SKILL_NAMES` (e.g. `Travel`, `Combat`, `KillObjective`).
    pub bench_skill_skill: String,
    /// `BenchSkill.Hotspot` (default empty = none): `x,y,z` yards naming
    /// the episode hotspot (Travel destination, objective cluster).
    pub bench_skill_hotspot: String,
    /// `BenchSkill.Needed` (default 0): counted objective amount
    /// (kills, drops, objects, uses) for the objective skills.
    pub bench_skill_needed: u32,
    /// `BenchSkill.AtHub` (default false): the episode starts within
    /// interacting range of the hub (hub skills only).
    pub bench_skill_at_hub: bool,
    /// `BenchSkill.HubTurnins` / `BenchSkill.HubAccepts` (default 0):
    /// arranged hub batch for the `QuestAdmin` leg.
    pub bench_skill_hub_turnins: u32,
    /// `BenchSkill.HubAccepts` (default 0): arranged accepts, see above.
    pub bench_skill_hub_accepts: u32,
    /// `BenchSkill.NeedsTrain` (default false): arranged training need
    /// for the `TownTrip` leg.
    pub bench_skill_needs_train: bool,
    /// `BenchSkill.Quest` (default 0 = off): quest-episode mode for the
    /// leveling bench. A nonzero quest id runs the minimum quest pilot
    /// (accept to turn-in through the real quest gates) instead of the
    /// single-skill episode above. Bench-only; production ships it off.
    pub bench_skill_quest: u32,
    /// `BenchSkill.QuestGiver` / `BenchSkill.QuestTurnin` (default empty):
    /// `x,y,z` yards of the arranged accept / turn-in points (zone-data
    /// giver/ender spawns, passed by the bench driver).
    pub bench_skill_quest_giver: String,
    /// `BenchSkill.QuestTurnin` (default empty): see above.
    pub bench_skill_quest_turnin: String,
    /// `BenchSkill.GatherEntries` (default empty = loot arm): comma
    /// `id` list of the arranged gather gameobject entries for the
    /// quest-pilot gather arm (zone-data source GOs, passed by the bench
    /// driver). Empty selects the corpse-loot arm. Bench-only.
    pub bench_skill_gather_entries: String,
    /// `BenchSkill.QuestTimeout` (default 1200): quest-episode budget in
    /// seconds from episode start. Episodes covering cross-zone travel
    /// plus objective work need minutes, not the single-skill default.
    pub bench_skill_quest_timeout_s: f32,
    /// `BotTuning.*`: the external tunable set for the leveling
    /// hill-climb (global or per-class weights only, never per-zone).
    /// Every default reproduces the pre-tuning literal, so an unconfigured
    /// server behaves exactly as before; the bench driver sets overrides
    /// per episode. The active set is recorded in the trace `run_start`.
    pub bot_tuning: mangos_bots::BotTuning,
    /// `Battleground.*` / `BattleGround.*` / `Alterac.*`
    /// battleground tuning.
    pub battleground: BgConfig,
    /// `Ra.Enable` (default false): the RA listener only binds
    /// when set.
    pub ra_enable: bool,
    /// `Ra.IP` (default `0.0.0.0`).
    pub ra_bind_ip: IpAddr,
    /// `Ra.Port` (default 3443).
    pub ra_port: u16,
    /// `Ra.MinLevel` (default `SEC_ADMINISTRATOR`). NOTE: the dist
    /// template documents `Ra.MinAccountLevel = 3`, but the code
    /// reads `Ra.MinLevel` — the code wins, so this does too.
    pub ra_min_level: u8,
    /// `Ra.Restricted` (default true), with the deprecated
    /// `Ra.Stricted` alias winning when set.
    pub ra_restricted: bool,
    /// `SOAP.Enabled` (default false): the SOAP listener only
    /// binds when set.
    pub soap_enable: bool,
    /// `SOAP.IP` (default `127.0.0.1`).
    pub soap_bind_ip: IpAddr,
    /// `SOAP.Port` (default 7878).
    pub soap_port: u16,
    /// `Console.Enable` (default false; the dist sets 1, deploys
    /// pin 0). The stdin console only starts when set.
    pub console_enable: bool,
}

/// Battleground tuning (code defaults;
/// `Battleground.InvitationType` dist file sets 1, code
/// default is 0 and wins when unset).
#[derive(Clone, Debug, PartialEq)]
#[allow(clippy::struct_excessive_bools)] // many config keys
pub struct BgConfig {
    /// `Alterac.MinPlayersInQueue` (default 0).
    pub av_min_players_in_queue: u32,
    /// `Alterac.InitMaxPlayers` (default 0).
    pub av_init_max_players: u32,
    /// `Battleground.CastDeserter` (default true).
    pub cast_deserter: bool,
    /// `Battleground.QueueAnnouncer.Join` (default 0,
    /// clamped 0..=2).
    pub queue_announcer_join: u32,
    /// `Battleground.QueueAnnouncer.Start` (default false).
    pub queue_announcer_start: bool,
    /// `Battleground.InvitationType` (default 0).
    pub invitation_type: u32,
    /// `BattleGround.PrematureFinishTimer` in ms
    /// (default 5 minutes).
    pub premature_finish_timer_ms: u32,
    /// `BattleGround.PremadeGroupWaitForMatch` in ms
    /// (default 0).
    pub premade_wait_for_match_ms: u32,
    /// `BattleGround.PremadeQueue.MinGroupSize` (default 6).
    pub premade_min_group_size: u32,
    /// `BattleGround.RandomizeQueues` (default false).
    pub randomize_queues: bool,
    /// `BattleGround.GroupQueueLimit` (default 40).
    pub group_queue_limit: u32,
    /// `BattleGround.TagInBattleGrounds` (default true).
    pub tag_in_battlegrounds: bool,
    /// `BattleGround.QueuesCount` with the 0-arm fallback:
    /// `WowPatch == 10 ? 3 : 1`.
    pub queues_count: u32,
}

fn bg_config(cfg: &Config, wow_patch: u32) -> BgConfig {
    let mut queues_count = to_u32(cfg.int_default("BattleGround.QueuesCount", 0)).min(3);
    if queues_count == 0 {
        queues_count = if wow_patch == 10 { 3 } else { 1 };
    }
    BgConfig {
        av_min_players_in_queue: to_u32(cfg.int_default("Alterac.MinPlayersInQueue", 0)),
        av_init_max_players: to_u32(cfg.int_default("Alterac.InitMaxPlayers", 0)),
        cast_deserter: cfg.bool_default("Battleground.CastDeserter", true),
        queue_announcer_join: to_u32(cfg.int_default("Battleground.QueueAnnouncer.Join", 0)).min(2),
        queue_announcer_start: cfg.bool_default("Battleground.QueueAnnouncer.Start", false),
        invitation_type: to_u32(cfg.int_default("Battleground.InvitationType", 0)),
        premature_finish_timer_ms: to_u32(
            cfg.int_default("BattleGround.PrematureFinishTimer", 300_000),
        ),
        premade_wait_for_match_ms: to_u32(
            cfg.int_default("BattleGround.PremadeGroupWaitForMatch", 0),
        ),
        premade_min_group_size: to_u32(
            cfg.int_default("BattleGround.PremadeQueue.MinGroupSize", 6),
        ),
        randomize_queues: cfg.bool_default("BattleGround.RandomizeQueues", false),
        group_queue_limit: to_u32(cfg.int_default("BattleGround.GroupQueueLimit", 40)),
        tag_in_battlegrounds: cfg.bool_default("BattleGround.TagInBattleGrounds", true),
        queues_count,
    }
}

fn bot_chat_config(cfg: &Config) -> mangos_bots::chat::ChatConfig {
    mangos_bots::chat::ChatConfig {
        enabled: cfg.bool_default("BotChat.Enable", true),
        trade_interval_min_s: to_u32(cfg.int_default("BotChat.TradeChat.IntervalMin", 120)),
        trade_interval_max_s: to_u32(cfg.int_default("BotChat.TradeChat.IntervalMax", 300)),
        guild_interval_min_s: to_u32(cfg.int_default("BotChat.GuildChat.IntervalMin", 300)),
        guild_interval_max_s: to_u32(cfg.int_default("BotChat.GuildChat.IntervalMax", 900)),
        cooldown_trade_s: to_u32(cfg.int_default("BotChat.Cooldown.TradeChat", 300)),
        cooldown_guild_s: to_u32(cfg.int_default("BotChat.Cooldown.GuildChat", 180)),
        cooldown_party_s: to_u32(cfg.int_default("BotChat.Cooldown.PartyChat", 30)),
        cooldown_say_s: to_u32(cfg.int_default("BotChat.Cooldown.SayChat", 120)),
        cooldown_general_s: to_u32(cfg.int_default("BotChat.Cooldown.GeneralChat", 120)),
        cooldown_scale_threshold: to_u32(cfg.int_default("BotChat.Cooldown.ScaleThreshold", 30)),
    }
}

impl ServerConfig {
    #[must_use]
    // Flat key-by-key config list; length is data, not logic.
    #[allow(clippy::too_many_lines)]
    pub fn from_config(cfg: &Config) -> Self {
        let mut max_overspeed_pings = to_u32(cfg.int_default("MaxOverspeedPings", 2));
        if max_overspeed_pings == 1 {
            max_overspeed_pings = 2;
        }
        let bind_ip: IpAddr = cfg
            .string_default("BindIP", "0.0.0.0")
            .parse()
            .unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED));
        let player_limit = cfg.int_default("PlayerLimit", 100);
        let player_security_limit = if player_limit <= 0 {
            i64::from(-player_limit).min(i64::from(security::ADMINISTRATOR)) as u8
        } else {
            security::PLAYER
        };
        // Per-family WNL toggles default to the master hook switch.
        let openvanilla_enable = cfg.bool_default("OpenVanilla.Enable", false);
        ServerConfig {
            realm_id: to_u32(cfg.int_default("RealmID", 0)),
            port: to_u32(cfg.int_default("WorldServerPort", 8085)) as u16,
            bind_ip,
            max_overspeed_pings,
            kick_on_bad_packet: cfg.bool_default("Network.KickOnBadPacket", false),
            no_auth_timeout_secs: to_u32(cfg.int_default("Network.TimeoutSecsIfNoAuth", 10)),
            character_screen_max_idle_secs: to_u32(
                cfg.int_default("CharacterScreenMaxIdleTime", 0),
            ),
            player_security_limit,
            antiflood_sanction: to_u32(cfg.int_default("Antiflood.Sanction", 8)),
            player_limit,
            login_queue_grace_secs: to_u32(cfg.int_default("LoginQueue.GracePeriodSecs", 0)),
            restrict_unverified_accounts: cfg.bool_default("RestrictUnverifiedAccounts", false),
            world_available: cfg.bool_default("WorldAvailable", true),
            wow_patch: to_u32(cfg.int_default("WowPatch", 0)).min(10),
            maintenance_day: to_u32(cfg.int_default("MaintenanceDay", 4)).min(6),
            min_honor_kills: to_u32(cfg.int_default("MinHonorKills", 0)),
            rp_decay: cfg.float_default("RpDecay", 0.2).clamp(0.0, 1.0),
            pvp_pool_size_per_faction: to_u32(cfg.int_default("PvP.PoolSizePerFaction", 0)),
            pvp_dishonorable_kills: cfg.bool_default("PvP.DishonorableKills", true),
            pvp_city_protector: cfg.bool_default("PvP.CityProtector", true),
            auto_honor_restart: cfg.bool_default("AutoHonorRestart", true),
            event_announce: cfg.bool_default("Event.Announce", false),
            pvp_accurate_timeline: cfg.bool_default("PvP.AccurateTimeline", true),
            pvp_accurate_rewards: cfg.bool_default("PvP.AccurateRewards", true),
            time_zone_offset_hours: cfg.int_default("TimeZoneOffset", 0),
            honor_dir: cfg.string_default("HonorDir", "./"),
            uptime_update_mins: to_u32(cfg.int_default("UpdateUptimeInterval", 10)),
            motd: cfg.string_default("Motd", "Welcome to the Massive Network Game Object Server."),
            game_type: to_u32(cfg.int_default("GameType", 0)),
            realm_zone: to_u32(cfg.int_default("RealmZone", 1)),
            allow_two_side_add_friend: cfg.bool_default("AllowTwoSide.AddFriend", false),
            allow_two_side_who_list: cfg.bool_default("AllowTwoSide.WhoList", false),
            allow_two_side_interaction_chat: cfg
                .bool_default("AllowTwoSide.Interaction.Chat", false),
            allow_two_side_interaction_channel: cfg
                .bool_default("AllowTwoSide.Interaction.Channel", false),
            allow_two_side_interaction_group: cfg
                .bool_default("AllowTwoSide.Interaction.Group", false),
            allow_two_side_interaction_guild: cfg
                .bool_default("AllowTwoSide.Interaction.Guild", false),
            guild_event_log_count: u32::try_from(
                cfg.int_default("Guild.EventLogRecordsCount", 100).max(100),
            )
            .unwrap_or(100),
            min_petition_signs: to_u32(cfg.int_default("MinPetitionSigns", 9)).min(9),
            min_charter_name: to_u32(cfg.int_default("MinCharterName", 2)).clamp(2, 24),
            strict_charter_names: to_u32(cfg.int_default("StrictCharterNames", 0)),
            characters_creating_disabled: to_u32(cfg.int_default("CharactersCreatingDisabled", 0)),
            characters_per_realm: to_u32(cfg.int_default("CharactersPerRealm", 10)).clamp(1, 10),
            allow_two_side_accounts: cfg.bool_default("AllowTwoSide.Accounts", false),
            start_player_level: to_u32(cfg.int_default("StartPlayerLevel", 1)).max(1),
            start_gm_level: to_u32(cfg.int_default("GM.StartLevel", 1))
                .max(to_u32(cfg.int_default("StartPlayerLevel", 1)).max(1)),
            start_player_money: to_u32(cfg.int_default("StartPlayerMoney", 0)),
            min_player_name: to_u32(cfg.int_default("MinPlayerName", 2)).clamp(2, 12),
            strict_player_names: to_u32(cfg.int_default("StrictPlayerNames", 0)),
            char_delete_method: to_u32(cfg.int_default("CharDelete.Method", 0)).min(1),
            char_delete_min_level: to_u32(cfg.int_default("CharDelete.MinLevel", 0)),
            char_delete_keep_days: to_u32(cfg.int_default("CharDelete.KeepDays", 30)),
            visibility_continents: cfg.float_default("Visibility.Distance.Continents", 100.0),
            visibility_instances: cfg.float_default("Visibility.Distance.Instances", 170.0),
            visibility_bg: cfg.float_default("Visibility.Distance.BG", 533.0),
            visibility_grey_unit: cfg.float_default("Visibility.Distance.Grey.Unit", 1.0),
            visibility_grey_object: cfg.float_default("Visibility.Distance.Grey.Object", 10.0),
            visibility_relocation_lower_limit: cfg
                .float_default("Visibility.RelocationLowerLimit", 10.0),
            visibility_force_active_objects: cfg
                .bool_default("Visibility.ForceActiveObjects", true),
            creature_rates: mangos_entities::creature::CreatureRates {
                hp: [
                    cfg.float_default("Rate.Creature.Normal.HP", 1.0),
                    cfg.float_default("Rate.Creature.Elite.Elite.HP", 1.0),
                    cfg.float_default("Rate.Creature.Elite.RAREELITE.HP", 1.0),
                    cfg.float_default("Rate.Creature.Elite.WORLDBOSS.HP", 1.0),
                    cfg.float_default("Rate.Creature.Elite.RARE.HP", 1.0),
                ],
                damage: [
                    cfg.float_default("Rate.Creature.Normal.Damage", 1.0),
                    cfg.float_default("Rate.Creature.Elite.Elite.Damage", 1.0),
                    cfg.float_default("Rate.Creature.Elite.RAREELITE.Damage", 1.0),
                    cfg.float_default("Rate.Creature.Elite.WORLDBOSS.Damage", 1.0),
                    cfg.float_default("Rate.Creature.Elite.RARE.Damage", 1.0),
                ],
                spell_damage: [
                    cfg.float_default("Rate.Creature.Normal.SpellDamage", 1.0),
                    cfg.float_default("Rate.Creature.Elite.Elite.SpellDamage", 1.0),
                    cfg.float_default("Rate.Creature.Elite.RAREELITE.SpellDamage", 1.0),
                    cfg.float_default("Rate.Creature.Elite.WORLDBOSS.SpellDamage", 1.0),
                    cfg.float_default("Rate.Creature.Elite.RARE.SpellDamage", 1.0),
                ],
                corpse_decay: [
                    to_u32(cfg.int_default("Corpse.Decay.NORMAL", 300)),
                    to_u32(cfg.int_default("Corpse.Decay.ELITE", 600)),
                    to_u32(cfg.int_default("Corpse.Decay.RAREELITE", 1200)),
                    to_u32(cfg.int_default("Corpse.Decay.WORLDBOSS", 3600)),
                    to_u32(cfg.int_default("Corpse.Decay.RARE", 900)),
                ],
            },
            rate_creature_aggro: cfg.float_default("Rate.Creature.Aggro", 1.0),
            loot_rates: mangos_world_data::loot::LootRates {
                by_quality: [
                    cfg.float_default("Rate.Drop.Item.Poor", 1.0),
                    cfg.float_default("Rate.Drop.Item.Normal", 1.0),
                    cfg.float_default("Rate.Drop.Item.Uncommon", 1.0),
                    cfg.float_default("Rate.Drop.Item.Rare", 1.0),
                    cfg.float_default("Rate.Drop.Item.Epic", 1.0),
                    cfg.float_default("Rate.Drop.Item.Legendary", 1.0),
                    cfg.float_default("Rate.Drop.Item.Artifact", 1.0),
                ],
                referenced: cfg.float_default("Rate.Drop.Item.Referenced", 1.0),
                money: cfg.float_default("Rate.Drop.Money", 1.0),
            },
            rate_corpse_decay_looted: cfg.float_default("Rate.Corpse.Decay.Looted", 0.0),
            max_group_xp_distance: cfg.float_default("MaxGroupXPDistance", 74.0),
            quest_low_level_hide_diff: cfg.int_default("Quests.LowLevelHideDiff", 4),
            quest_high_level_hide_diff: cfg.int_default("Quests.HighLevelHideDiff", 7),
            show_health_values: cfg.bool_default("ShowHealthValues", false),
            send_loot_roll_upon_reconnect: cfg.bool_default("SendLootRollUponReconnect", false),
            all_flight_paths: cfg.bool_default("AllFlightPaths", false),
            addon_channel: cfg.bool_default("AddonChannel", true),
            openvanilla_enable,
            openvanilla_carrier: cfg.string_default("OpenVanilla.Carrier", "addon"),
            openvanilla_hi_version: cfg
                .string_default("OpenVanilla.HiVersion", mangos_protocol::wnl::HI_VERSION),
            openvanilla_quests_enable: cfg
                .bool_default("OpenVanilla.Quests.Enable", openvanilla_enable),
            openvanilla_threat_enable: cfg
                .bool_default("OpenVanilla.Threat.Enable", openvanilla_enable),
            openvanilla_prices_enable: cfg
                .bool_default("OpenVanilla.Prices.Enable", openvanilla_enable),
            openvanilla_plates_enable: cfg
                .bool_default("OpenVanilla.Plates.Enable", openvanilla_enable),
            openvanilla_achievements_enable: cfg
                .bool_default("OpenVanilla.Achievements.Enable", openvanilla_enable),
            openvanilla_talents_enable: cfg
                .bool_default("OpenVanilla.Talents.Enable", openvanilla_enable),
            openvanilla_loot_enable: cfg
                .bool_default("OpenVanilla.Loot.Enable", openvanilla_enable),
            openvanilla_casting_enable: cfg
                .bool_default("OpenVanilla.Casting.Enable", openvanilla_enable),
            rate_health: cfg.float_default("Rate.Health", 1.0),
            rate_mana: cfg.float_default("Rate.Mana", 1.0),
            rate_rage_loss: cfg.float_default("Rate.Rage.Loss", 1.0),
            rate_rage_income: cfg.float_default("Rate.Rage.Income", 1.0),
            rate_energy: cfg.float_default("Rate.Energy", 1.0),
            rest_rates: mangos_entities::player::RestRates {
                in_game: cfg.float_default("Rate.Rest.InGame", 1.0),
                offline_in_tavern_or_city: cfg
                    .float_default("Rate.Rest.Offline.InTavernOrCity", 1.0),
                offline_in_wilderness: cfg.float_default("Rate.Rest.Offline.InWilderness", 1.0),
            },
            death_sickness_level: cfg.int_default("Death.SicknessLevel", 11),
            respec: mangos_map::map::RespecConfig {
                base_cost_gold: to_u32(cfg.int_default("Rate.RespecBaseCost", 1)),
                multiplicative_cost_gold: to_u32(
                    cfg.int_default("Rate.RespecMultiplicativeCost", 5),
                ),
                min_multiplier: to_u32(cfg.int_default("Rate.RespecMinMultiplier", 2)),
                max_multiplier: to_u32(cfg.int_default("Rate.RespecMaxMultiplier", 10)),
                no_price_decay: cfg.bool_default("Progression.NoRespecPriceDecay", true),
            },
            corpse_reclaim_delay_pvp: cfg.bool_default("Death.CorpseReclaimDelay.PvP", true),
            corpse_reclaim_delay_pve: cfg.bool_default("Death.CorpseReclaimDelay.PvE", true),
            death_bones_world: cfg.bool_default("Death.Bones.World", true),
            death_bones_bg: cfg.bool_default("Death.Bones.Battleground", true),
            allow_two_side_interaction_mail: cfg
                .bool_default("AllowTwoSide.Interaction.Mail", false),
            allow_two_side_interaction_trade: cfg
                .bool_default("AllowTwoSide.Interaction.Trade", false),
            mail_delivery_delay_secs: to_u32(cfg.int_default("MailDeliveryDelay", 3600)),
            gm_allow_trades: cfg.bool_default("GM.AllowTrades", true),
            gm_tickets_enable: cfg.bool_default("GMTickets.Enable", true),
            gm_tickets_min_level: to_u32(cfg.int_default("GMTickets.MinLevel", 0)),
            mailspam_level: to_u32(cfg.int_default("MailSpam.Level", 1)),
            mailspam_money: to_u32(cfg.int_default("MailSpam.Money", 0)),
            mailspam_item: cfg.bool_default("MailSpam.Item", false),
            mailspam_expire_secs: to_u32(cfg.int_default("MailSpam.ExpireSecs", 0)),
            mailspam_max_mails: to_u32(cfg.int_default("MailSpam.MaxMails", 2)),
            cod_force_tag_max_level: to_u32(cfg.int_default("Mails.COD.ForceTag.MaxLevel", 0)),
            allow_two_side_interaction_auction: cfg
                .bool_default("AllowTwoSide.Interaction.Auction", false),
            unlinked_auction_houses: cfg.bool_default("Progression.UnlinkedAuctionHouses", true),
            rate_auction_time: cfg.float_default("Rate.Auction.Time", 1.0),
            rate_auction_deposit: cfg.float_default("Rate.Auction.Deposit", 1.0),
            rate_auction_cut: cfg.float_default("Rate.Auction.Cut", 1.0),
            rate_instance_reset_time: cfg.float_default("Rate.InstanceResetTime", 1.0),
            rate_xp_kill: cfg.float_default("Rate.XP.Kill", 1.0),
            rate_xp_kill_elite: cfg.float_default("Rate.XP.Kill.Elite", 1.0),
            rate_xp_quest: cfg.float_default("Rate.XP.Quest", 1.0),
            rate_drop_money: cfg.float_default("Rate.Drop.Money", 1.0),
            rate_xp_explore: cfg.float_default("Rate.XP.Explore", 1.0),
            rate_reputation_gain: cfg.float_default("Rate.Reputation.Gain", 1.0),
            rate_reputation_lowlevel_kill: cfg.float_default("Rate.Reputation.LowLevel.Kill", 1.0),
            spell_proc_delay_ms: to_u32(cfg.int_default("Spell.ProcDelay", 400)),
            anticheat: crate::anticheat::AnticheatConfig::from_config(cfg),
            instance_ignore_level: cfg.bool_default("Instance.IgnoreLevel", false),
            auction_deposit_min: to_u32(cfg.int_default("Auction.Deposit.Min", 0)),
            auction_account_concurrent_limit: to_u32(
                cfg.int_default("Auction.AccountConcurrentLimit", 0),
            ),
            player_commands: cfg.bool_default("PlayerCommands", true),
            gm_join_opposite_faction_channels: cfg
                .bool_default("GM.JoinOppositeFactionChannels", false)
                && !cfg.bool_default("AllowTwoSide.Interaction.Chat", false),
            channel_silently_gm_join: cfg.bool_default("Channel.SilentlyGMJoin", false),
            channel_invite_min_level: to_u32(cfg.int_default("ChannelInvite.MinLevel", 10)),
            world_chan_min_level: to_u32(cfg.int_default("WorldChan.MinLevel", 0)),
            listen_range_say: cfg.float_default("ListenRange.Say", 25.0),
            listen_range_yell: cfg.float_default("ListenRange.Yell", 300.0),
            listen_range_text_emote: cfg.float_default("ListenRange.TextEmote", 25.0),
            yell_range_linear_scale_max_level: to_u32(
                cfg.int_default("YellRange.LinearScale.MaxLevel", 0),
            ),
            yell_range_quadratic_scale_max_level: to_u32(
                cfg.int_default("YellRange.QuadraticScale.MaxLevel", 0),
            ),
            yell_range_min: to_u32(cfg.int_default("YellRange.Min", 0)),
            gm_level_in_who_list: to_u32(
                cfg.int_default("GM.InWhoList.Level", i32::from(security::ADMINISTRATOR)),
            ) as u8,
            prevent_item_datamining: cfg.bool_default("Item.PreventDataMining", true),
            activate_weather: cfg.bool_default("ActivateWeather", true),
            outdoor_pvp_si_enable: cfg.bool_default("OutdoorPvP.SI.Enable", true),
            outdoor_pvp_ep_enable: cfg.bool_default("OutdoorPvP.EP.Enable", true),
            vmap_enable_los: cfg.bool_default("vmap.enableLOS", false),
            vmap_enable_height: cfg.bool_default("vmap.enableHeight", false),
            change_weather_interval_ms: to_u32(cfg.int_default("ChangeWeatherInterval", 600_000)),
            bot_chat: bot_chat_config(cfg),
            bot_population: mangos_bots::population::PopulationConfig {
                enable_random_bots: cfg.bool_default("RandomBot.Enable", false),
                min_bots: to_u32(cfg.int_default("RandomBot.MinBots", 3)),
                max_bots: to_u32(cfg.int_default("RandomBot.MaxBots", 10)),
                refresh_ms: u64::from(to_u32(cfg.int_default("RandomBot.Refresh", 60_000))),
                update_ms: u64::from(to_u32(cfg.int_default("PlayerBot.UpdateMs", 10_000))),
                debug: cfg.bool_default("PlayerBot.Debug", false),
                peak_hour: to_u32(cfg.int_default("RandomBot.PeakHour", 20)),
                off_peak_percent: to_u32(cfg.int_default("RandomBot.OffPeakPercent", 50)),
                timezone_offset: cfg.int_default("RandomBot.TimezoneOffset", -4),
            },
            ah_bot: mangos_bots::ah_bot::AhBotConfig {
                enable: cfg.bool_default("AHBot.Enable", false),
                ah_fid: to_u32(cfg.int_default("AHBot.ah.fid", 120)),
                item_count: to_u32(cfg.int_default("AHBot.itemcount", 200)),
                refresh_interval_secs: u64::from(to_u32(
                    cfg.int_default("AHBot.RefreshInterval", 259_200),
                )),
                seller_account_id: to_u32(cfg.int_default("AHBot.SellerAccountId", 99)),
                seller_count: to_u32(cfg.int_default("AHBot.SellerCount", 12)),
                quota_min: [
                    to_u32(cfg.int_default("AHBot.Quota.TradeGoods.Min", 35)),
                    to_u32(cfg.int_default("AHBot.Quota.Crafting.Min", 15)),
                    to_u32(cfg.int_default("AHBot.Quota.Consumables.Min", 20)),
                    to_u32(cfg.int_default("AHBot.Quota.Recipes.Min", 3)),
                    to_u32(cfg.int_default("AHBot.Quota.Equipment.Min", 5)),
                    to_u32(cfg.int_default("AHBot.Quota.Leveling.Min", 10)),
                ],
                quota_max: [
                    to_u32(cfg.int_default("AHBot.Quota.TradeGoods.Max", 40)),
                    to_u32(cfg.int_default("AHBot.Quota.Crafting.Max", 20)),
                    to_u32(cfg.int_default("AHBot.Quota.Consumables.Max", 25)),
                    to_u32(cfg.int_default("AHBot.Quota.Recipes.Max", 5)),
                    to_u32(cfg.int_default("AHBot.Quota.Equipment.Max", 10)),
                    to_u32(cfg.int_default("AHBot.Quota.Leveling.Max", 15)),
                ],
                buyer_interval_secs: u64::from(to_u32(
                    cfg.int_default("AHBot.Buyer.IntervalSecs", 1800),
                )),
                buyer_budget_per_cycle: to_u32(
                    cfg.int_default("AHBot.Buyer.BudgetPerCycle", 500_000),
                ),
            },
            guild_bot: mangos_bots::guild_bots::GuildBotConfig {
                enabled: cfg.bool_default("GuildBot.Enable", true),
                account_id: to_u32(cfg.int_default("GuildBot.AccountId", 98)),
                presence_enabled: cfg.bool_default("GuildBot.Presence.Enable", true),
                presence_check_interval_ms: u64::from(to_u32(
                    cfg.int_default("GuildBot.Presence.CheckInterval", 300),
                )) * 1000,
                presence_peak_hour: to_u32(cfg.int_default("GuildBot.Presence.PeakHour", 20)),
                presence_peak_count: to_u32(cfg.int_default("GuildBot.Presence.PeakCount", 14)),
                presence_off_peak_count: to_u32(
                    cfg.int_default("GuildBot.Presence.OffPeakCount", 3),
                ),
                presence_timezone_offset: cfg.int_default("GuildBot.Presence.TimezoneOffset", 0),
            },
            bot_director_enable: cfg.bool_default("BotDirector.Enable", true),
            bot_director_interval_ms: to_u32(
                cfg.int_default("BotDirector.UpdateInterval", 120_000),
            ),
            bot_service_enable: cfg.bool_default("BotService.Enable", true),
            bot_service_buy_budget_gold: to_u32(
                cfg.int_default("BotService.Buy.BudgetPerDay", 200),
            ),
            player_save_interval_ms: to_u32(cfg.int_default("PlayerSave.Interval", 900_000)),
            player_save_stats_min_level: to_u32(cfg.int_default("PlayerSave.Stats.MinLevel", 0)),
            player_save_stats_only_on_logout: cfg
                .bool_default("PlayerSave.Stats.SaveOnlyOnLogout", true),
            player_bot_allow_saving: cfg.bool_default("PlayerBot.AllowSaving", false),
            bench_trace_enable: cfg.bool_default("BenchTrace.Enable", false),
            bench_trace_bot: cfg.string_default("BenchTrace.Bot", ""),
            bench_trace_path: cfg.string_default("BenchTrace.Path", "bench-trace.jsonl"),
            bench_trace_kill_target: to_u32(cfg.int_default("BenchTrace.KillTarget", 10)),
            bench_skill_enable: cfg.bool_default("BenchSkill.Enable", false),
            bench_skill_bot: cfg.string_default("BenchSkill.Bot", ""),
            bench_skill_skill: cfg.string_default("BenchSkill.Skill", ""),
            bench_skill_hotspot: cfg.string_default("BenchSkill.Hotspot", ""),
            bench_skill_needed: to_u32(cfg.int_default("BenchSkill.Needed", 0)),
            bench_skill_at_hub: cfg.bool_default("BenchSkill.AtHub", false),
            bench_skill_hub_turnins: to_u32(cfg.int_default("BenchSkill.HubTurnins", 0)),
            bench_skill_hub_accepts: to_u32(cfg.int_default("BenchSkill.HubAccepts", 0)),
            bench_skill_needs_train: cfg.bool_default("BenchSkill.NeedsTrain", false),
            bench_skill_quest: to_u32(cfg.int_default("BenchSkill.Quest", 0)),
            bench_skill_quest_giver: cfg.string_default("BenchSkill.QuestGiver", ""),
            bench_skill_quest_turnin: cfg.string_default("BenchSkill.QuestTurnin", ""),
            bench_skill_gather_entries: cfg.string_default("BenchSkill.GatherEntries", ""),
            bench_skill_quest_timeout_s: cfg
                .float_default("BenchSkill.QuestTimeout", 1200.0)
                .max(60.0),
            bot_tuning: bot_tuning_config(cfg),
            battleground: bg_config(cfg, to_u32(cfg.int_default("WowPatch", 0)).min(10)),
            ra_enable: cfg.bool_default("Ra.Enable", false),
            ra_bind_ip: cfg
                .string_default("Ra.IP", "0.0.0.0")
                .parse()
                .unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED)),
            ra_port: to_u32(cfg.int_default("Ra.Port", 3443)) as u16,
            ra_min_level: to_u32(cfg.int_default("Ra.MinLevel", i32::from(security::ADMINISTRATOR)))
                as u8,
            ra_restricted: if cfg.is_set("Ra.Stricted") {
                cfg.bool_default("Ra.Stricted", true)
            } else {
                cfg.bool_default("Ra.Restricted", true)
            },
            soap_enable: cfg.bool_default("SOAP.Enabled", false),
            soap_bind_ip: cfg
                .string_default("SOAP.IP", "127.0.0.1")
                .parse()
                .unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST)),
            soap_port: to_u32(cfg.int_default("SOAP.Port", 7878)) as u16,
            console_enable: cfg.bool_default("Console.Enable", false),
        }
    }
}

/// Signed int configs are reinterpreted as unsigned at use sites;
/// negative values wrap. Centralised so the cast is reviewed once.
pub(crate) const fn to_u32(value: i32) -> u32 {
    value as u32
}

/// Parses the external tunable set (`BotTuning.*`). Absent keys yield the
/// pre-tuning literals via `BotTuning::default`; malformed values fall back
/// the same way. Bench-only surface: production configs ship no overrides.
fn bot_tuning_config(cfg: &Config) -> mangos_bots::BotTuning {
    use mangos_bots::{BotTuning, parse_weights};
    let base = BotTuning::default();
    let row = |key: &str, fallback: [f32; 4]| parse_weights(&cfg.string_default(key, ""), fallback);
    let mut tune = BotTuning {
        preserve_below: cfg.float_default("BotTuning.PreserveBelow", base.preserve_below),
        preserve_base: cfg.float_default("BotTuning.PreserveBase", base.preserve_base),
        preserve_slope: cfg.float_default("BotTuning.PreserveSlope", base.preserve_slope),
        interrupt_pattern: cfg.float_default("BotTuning.InterruptPattern", base.interrupt_pattern),
        interrupt_base: cfg.float_default("BotTuning.InterruptBase", base.interrupt_base),
        execute_below: cfg.float_default("BotTuning.ExecuteBelow", base.execute_below),
        execute_score: cfg.float_default("BotTuning.ExecuteScore", base.execute_score),
        dots_above: cfg.float_default("BotTuning.DotsAbove", base.dots_above),
        dots_score: cfg.float_default("BotTuning.DotsScore", base.dots_score),
        aoe_min_enemies: to_u32(
            cfg.int_default("BotTuning.AoeMinEnemies", i32::from(base.aoe_min_enemies)),
        )
        .min(255) as u8,
        aoe_radius: cfg.float_default("BotTuning.AoeRadius", base.aoe_radius),
        aoe_score: cfg.float_default("BotTuning.AoeScore", base.aoe_score),
        direct_score: cfg.float_default("BotTuning.DirectScore", base.direct_score),
        w_self_preserve: row("BotTuning.WSelfPreserve", base.w_self_preserve),
        w_interrupt: row("BotTuning.WInterrupt", base.w_interrupt),
        w_execute: row("BotTuning.WExecute", base.w_execute),
        w_dots: row("BotTuning.WDots", base.w_dots),
        w_aoe: row("BotTuning.WAoe", base.w_aoe),
        w_direct: row("BotTuning.WDirect", base.w_direct),
        hunter_pet_score: cfg.float_default("BotTuning.HunterPetScore", base.hunter_pet_score),
        w_hunter_pet: cfg.float_default("BotTuning.WHunterPet", base.w_hunter_pet),
        w_hunter_pet_ooc: cfg.float_default("BotTuning.WHunterPetOoc", base.w_hunter_pet_ooc),
        skill_default_timeout_s: cfg.float_default(
            "BotTuning.SkillDefaultTimeout",
            base.skill_default_timeout_s,
        ),
        travel_mount_within_yd: cfg
            .float_default("BotTuning.TravelMountWithinYd", base.travel_mount_within_yd),
        travel_flight_above_yd: cfg
            .float_default("BotTuning.TravelFlightAboveYd", base.travel_flight_above_yd),
        travel_stuck_ticks: to_u32(cfg.int_default(
            "BotTuning.TravelStuckTicks",
            i32::from(base.travel_stuck_ticks),
        ))
        .min(255) as u8,
        travel_arrive_within_yd: cfg.float_default(
            "BotTuning.TravelArriveWithinYd",
            base.travel_arrive_within_yd,
        ),
        recover_drink_below_mana: cfg.float_default(
            "BotTuning.RecoverDrinkBelowMana",
            base.recover_drink_below_mana,
        ),
        recover_eat_below_health: cfg.float_default(
            "BotTuning.RecoverEatBelowHealth",
            base.recover_eat_below_health,
        ),
        recover_rate_pct_per_s: cfg
            .float_default("BotTuning.RecoverRatePctPerS", base.recover_rate_pct_per_s),
        death_max_corpse_attempts: to_u32(cfg.int_default(
            "BotTuning.DeathMaxCorpseAttempts",
            i32::from(base.death_max_corpse_attempts),
        ))
        .min(255) as u8,
        engage_min_health: cfg.float_default("BotTuning.EngageMinHealth", base.engage_min_health),
        engage_min_mana: cfg.float_default("BotTuning.EngageMinMana", base.engage_min_mana),
        engage_max_adds: to_u32(
            cfg.int_default("BotTuning.EngageMaxAdds", i32::from(base.engage_max_adds)),
        )
        .min(255) as u8,
        engage_pull_within_yd: cfg
            .float_default("BotTuning.EngagePullWithinYd", base.engage_pull_within_yd),
        engage_pull_back_yd: cfg
            .float_default("BotTuning.EngagePullBackYd", base.engage_pull_back_yd),
        warrior_rage_dump_at: cfg
            .float_default("BotTuning.WarriorRageDumpAt", base.warrior_rage_dump_at),
        warrior_interrupt_prio: cfg.float_default(
            "BotTuning.WarriorInterruptPrio",
            base.warrior_interrupt_prio,
        ),
        hunter_interrupt_prio: cfg
            .float_default("BotTuning.HunterInterruptPrio", base.hunter_interrupt_prio),
        priest_interrupt_prio: cfg
            .float_default("BotTuning.PriestInterruptPrio", base.priest_interrupt_prio),
        hunter_mana_reserve: cfg
            .float_default("BotTuning.HunterManaReserve", base.hunter_mana_reserve),
        priest_mana_reserve: cfg
            .float_default("BotTuning.PriestManaReserve", base.priest_mana_reserve),
        ..base.clone()
    };
    apply_objective_tuning(cfg, &base, &mut tune);
    apply_hub_tuning(cfg, &base, &mut tune);
    apply_planner_tuning(cfg, &base, &mut tune);
    tune
}

/// Hub-loop skill keys (JEF-97). Split from [`bot_tuning_config`] like the
/// objective phase: same global-only, never-per-zone rule, one field per
/// key.
fn apply_hub_tuning(
    cfg: &Config,
    base: &mangos_bots::BotTuning,
    tune: &mut mangos_bots::BotTuning,
) {
    tune.quest_admin_seconds_per_item = cfg.float_default(
        "BotTuning.QuestAdminSecondsPerItem",
        base.quest_admin_seconds_per_item,
    );
    tune.towntrip_bag_full_pct =
        cfg.float_default("BotTuning.TownTripBagFullPct", base.towntrip_bag_full_pct);
    tune.towntrip_repair_below_durability = cfg.float_default(
        "BotTuning.TownTripRepairBelowDurability",
        base.towntrip_repair_below_durability,
    );
    tune.towntrip_restock_below_stock = cfg.float_default(
        "BotTuning.TownTripRestockBelowStock",
        base.towntrip_restock_below_stock,
    );
    tune.towntrip_timeout_s =
        cfg.float_default("BotTuning.TownTripTimeout", base.towntrip_timeout_s);
}

/// Objective-skill keys (JEF-96). Split from [`bot_tuning_config`] when the
/// shared constructor outgrew the line-count lint; the split is by skill
/// phase only, and every key still maps one field, global-only, never
/// per-zone.
fn apply_objective_tuning(
    cfg: &Config,
    base: &mangos_bots::BotTuning,
    tune: &mut mangos_bots::BotTuning,
) {
    tune.objective_roam_radius_yd = cfg.float_default(
        "BotTuning.ObjectiveRoamRadiusYd",
        base.objective_roam_radius_yd,
    );
    tune.objective_empty_stuck_ticks = to_u32(cfg.int_default(
        "BotTuning.ObjectiveEmptyStuckTicks",
        i32::from(base.objective_empty_stuck_ticks),
    ))
    .min(255) as u8;
    tune.objective_seconds_per_count = cfg.float_default(
        "BotTuning.ObjectiveSecondsPerCount",
        base.objective_seconds_per_count,
    );
    tune.objective_drop_stuck_kills = to_u32(cfg.int_default(
        "BotTuning.ObjectiveDropStuckKills",
        i32::from(base.objective_drop_stuck_kills),
    ))
    .min(255) as u8;
    tune.escort_follow_within_yd = cfg.float_default(
        "BotTuning.EscortFollowWithinYd",
        base.escort_follow_within_yd,
    );
    tune.escort_timeout_s = cfg.float_default("BotTuning.EscortTimeout", base.escort_timeout_s);
}

/// Trip-planner keys (JEF-98). Split from [`bot_tuning_config`] like the
/// skill phases: same global-or-per-class-only rule, one field per key.
/// The grind switch is the only bool in the tunable set.
fn apply_planner_tuning(
    cfg: &Config,
    base: &mangos_bots::BotTuning,
    tune: &mut mangos_bots::BotTuning,
) {
    tune.planner_level_window_above = to_u32(cfg.int_default(
        "BotTuning.PlannerLevelWindowAbove",
        i32::from(base.planner_level_window_above),
    ))
    .min(255) as u8;
    tune.planner_abandon_after_deaths = to_u32(cfg.int_default(
        "BotTuning.PlannerAbandonAfterDeaths",
        i32::from(base.planner_abandon_after_deaths),
    ))
    .min(255) as u8;
    tune.planner_defer_after_failures = to_u32(cfg.int_default(
        "BotTuning.PlannerDeferAfterFailures",
        i32::from(base.planner_defer_after_failures),
    ))
    .min(255) as u8;
    tune.planner_abandon_after_failures = to_u32(cfg.int_default(
        "BotTuning.PlannerAbandonAfterFailures",
        i32::from(base.planner_abandon_after_failures),
    ))
    .min(255) as u8;
    tune.planner_overlap_bonus_per_quest = cfg.float_default(
        "BotTuning.PlannerOverlapBonusPerQuest",
        base.planner_overlap_bonus_per_quest,
    );
    tune.planner_overlap_radius_yd = cfg.float_default(
        "BotTuning.PlannerOverlapRadiusYd",
        base.planner_overlap_radius_yd,
    );
    tune.planner_grind_score_floor = cfg.float_default(
        "BotTuning.PlannerGrindScoreFloor",
        base.planner_grind_score_floor,
    );
    tune.planner_grind_when_empty = cfg.bool_default(
        "BotTuning.PlannerGrindWhenEmpty",
        base.planner_grind_when_empty,
    );
    tune.planner_keep_bonus =
        cfg.float_default("BotTuning.PlannerKeepBonus", base.planner_keep_bonus);
    tune.planner_abandon_cooldown_s = cfg.float_default(
        "BotTuning.PlannerAbandonCooldown",
        base.planner_abandon_cooldown_s,
    );
    tune.planner_travel_speed_yps = cfg.float_default(
        "BotTuning.PlannerTravelSpeedYps",
        base.planner_travel_speed_yps,
    );
    tune.planner_congestion_penalty = cfg.float_default(
        "BotTuning.PlannerCongestionPenalty",
        base.planner_congestion_penalty,
    );
    tune.planner_survival_floor = cfg.float_default(
        "BotTuning.PlannerSurvivalFloor",
        base.planner_survival_floor,
    );
    tune.planner_zone_exit_ramp =
        cfg.float_default("BotTuning.PlannerZoneExitRamp", base.planner_zone_exit_ramp);
    tune.planner_overlevel_penalty_warrior = cfg.float_default(
        "BotTuning.PlannerOverlevelPenaltyWarrior",
        base.planner_overlevel_penalty_warrior,
    );
    tune.planner_overlevel_penalty_hunter = cfg.float_default(
        "BotTuning.PlannerOverlevelPenaltyHunter",
        base.planner_overlevel_penalty_hunter,
    );
    tune.planner_overlevel_penalty_priest = cfg.float_default(
        "BotTuning.PlannerOverlevelPenaltyPriest",
        base.planner_overlevel_penalty_priest,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg(text: &str) -> Config {
        Config::parse(text.as_bytes())
    }

    #[test]
    #[allow(clippy::float_cmp)] // exact config defaults
    fn defaults_match_cpp_code() {
        let s = ServerConfig::from_config(&cfg("RealmID = 1\n"));
        assert_eq!(s.realm_id, 1);
        assert_eq!(s.port, 8085);
        assert_eq!(s.max_overspeed_pings, 2);
        assert!(!s.kick_on_bad_packet);
        assert_eq!(s.no_auth_timeout_secs, 10);
        assert_eq!(s.character_screen_max_idle_secs, 0);
        assert_eq!(s.player_security_limit, security::PLAYER);
        assert_eq!(s.max_group_xp_distance, 74.0);
        assert_eq!(s.quest_low_level_hide_diff, 4);
        assert_eq!(s.quest_high_level_hide_diff, 7);
        assert!(!s.show_health_values);
        assert!(!s.send_loot_roll_upon_reconnect);
        assert!(!s.all_flight_paths);
        assert!(s.addon_channel);
        assert_eq!(s.rate_health, 1.0);
        assert_eq!(s.rate_mana, 1.0);
        assert_eq!(s.rate_rage_loss, 1.0);
        assert_eq!(s.rate_rage_income, 1.0);
        assert_eq!(s.rate_energy, 1.0);
        assert_eq!(s.rest_rates.in_game, 1.0);
        assert_eq!(s.rest_rates.offline_in_tavern_or_city, 1.0);
        assert_eq!(s.rest_rates.offline_in_wilderness, 1.0);
    }

    #[test]
    #[allow(clippy::float_cmp)] // exact config values
    fn tier4_config_closeout_values_are_read() {
        let s = ServerConfig::from_config(&cfg("MaxGroupXPDistance = 99.5\n\
             Quests.LowLevelHideDiff = -1\n\
             Quests.HighLevelHideDiff = 12\n\
             ShowHealthValues = 1\n\
             SendLootRollUponReconnect = 1\n\
             AllFlightPaths = 1\n\
             AddonChannel = 0\n\
             Rate.Health = 2\n\
             Rate.Mana = 3\n\
             Rate.Rage.Loss = 4\n\
             Rate.Rage.Income = 9\n\
             Rate.Energy = 5\n\
             Rate.Rest.InGame = 6\n\
             Rate.Rest.Offline.InTavernOrCity = 7\n\
             Rate.Rest.Offline.InWilderness = 8\n"));
        assert_eq!(s.max_group_xp_distance, 99.5);
        assert_eq!(s.quest_low_level_hide_diff, -1);
        assert_eq!(s.quest_high_level_hide_diff, 12);
        assert!(s.show_health_values);
        assert!(s.send_loot_roll_upon_reconnect);
        assert!(s.all_flight_paths);
        assert!(!s.addon_channel);
        assert_eq!(s.rate_health, 2.0);
        assert_eq!(s.rate_mana, 3.0);
        assert_eq!(s.rate_rage_loss, 4.0);
        assert_eq!(s.rate_rage_income, 9.0);
        assert_eq!(s.rate_energy, 5.0);
        assert_eq!(s.rest_rates.in_game, 6.0);
        assert_eq!(s.rest_rates.offline_in_tavern_or_city, 7.0);
        assert_eq!(s.rest_rates.offline_in_wilderness, 8.0);
    }

    #[test]
    fn bot_tuning_defaults_reproduce_pre_tuning_literals() {
        let s = ServerConfig::from_config(&cfg("RealmID = 1\n"));
        assert_eq!(s.bot_tuning, mangos_bots::BotTuning::default());
    }

    #[test]
    #[allow(clippy::float_cmp)] // exact config values
    fn bot_tuning_overrides_and_malformed_fallback() {
        let s = ServerConfig::from_config(&cfg("RealmID = 1\n\
             BotTuning.DirectScore = 60\n\
             BotTuning.AoeMinEnemies = 5\n\
             BotTuning.WDirect = 0.9,0.4,1.1,1.0\n\
             BotTuning.WAoe = bogus\n\
             BotTuning.PreserveBelow = bogus\n"));
        assert_eq!(s.bot_tuning.direct_score, 60.0);
        assert_eq!(s.bot_tuning.aoe_min_enemies, 5);
        assert_eq!(s.bot_tuning.w_direct, [0.9, 0.4, 1.1, 1.0]);
        // Malformed values fall back to the pre-tuning literals.
        assert_eq!(s.bot_tuning.w_aoe, [0.5, 0.0, 1.0, 1.0]);
        assert_eq!(s.bot_tuning.preserve_below, 20.0);
    }

    #[test]
    #[allow(clippy::float_cmp)] // exact config values
    fn bot_tuning_survival_skill_overrides() {
        let s = ServerConfig::from_config(&cfg("RealmID = 1\n\
             BotTuning.TravelMountWithinYd = 100\n\
             BotTuning.TravelFlightAboveYd = 1200\n\
             BotTuning.TravelStuckTicks = 5\n\
             BotTuning.TravelArriveWithinYd = 5\n\
             BotTuning.RecoverDrinkBelowMana = 0.4\n\
             BotTuning.RecoverEatBelowHealth = 0.6\n\
             BotTuning.RecoverRatePctPerS = 0.05\n\
             BotTuning.DeathMaxCorpseAttempts = 1\n"));
        assert_eq!(s.bot_tuning.travel_mount_within_yd, 100.0);
        assert_eq!(s.bot_tuning.travel_flight_above_yd, 1200.0);
        assert_eq!(s.bot_tuning.travel_stuck_ticks, 5);
        assert_eq!(s.bot_tuning.travel_arrive_within_yd, 5.0);
        assert_eq!(s.bot_tuning.recover_drink_below_mana, 0.4);
        assert_eq!(s.bot_tuning.recover_eat_below_health, 0.6);
        assert_eq!(s.bot_tuning.recover_rate_pct_per_s, 0.05);
        assert_eq!(s.bot_tuning.death_max_corpse_attempts, 1);
    }

    #[test]
    #[allow(clippy::float_cmp)] // exact config values
    fn bot_tuning_hub_skill_overrides() {
        let s = ServerConfig::from_config(&cfg("RealmID = 1\n\
             BotTuning.QuestAdminSecondsPerItem = 3\n\
             BotTuning.TownTripBagFullPct = 0.9\n\
             BotTuning.TownTripRepairBelowDurability = 0.5\n\
             BotTuning.TownTripRestockBelowStock = 0.2\n\
             BotTuning.TownTripTimeout = 120\n"));
        assert_eq!(s.bot_tuning.quest_admin_seconds_per_item, 3.0);
        assert_eq!(s.bot_tuning.towntrip_bag_full_pct, 0.9);
        assert_eq!(s.bot_tuning.towntrip_repair_below_durability, 0.5);
        assert_eq!(s.bot_tuning.towntrip_restock_below_stock, 0.2);
        assert_eq!(s.bot_tuning.towntrip_timeout_s, 120.0);
    }

    #[test]
    #[allow(clippy::float_cmp)] // exact config values
    fn bot_tuning_planner_overrides() {
        let s = ServerConfig::from_config(&cfg("RealmID = 1\n\
             BotTuning.PlannerLevelWindowAbove = 3\n\
             BotTuning.PlannerAbandonAfterDeaths = 2\n\
             BotTuning.PlannerDeferAfterFailures = 1\n\
             BotTuning.PlannerAbandonAfterFailures = 2\n\
             BotTuning.PlannerOverlapBonusPerQuest = 0.1\n\
             BotTuning.PlannerOverlapRadiusYd = 200\n\
             BotTuning.PlannerGrindScoreFloor = 50\n\
             BotTuning.PlannerGrindWhenEmpty = 0\n\
             BotTuning.PlannerKeepBonus = 0.7\n\
             BotTuning.PlannerAbandonCooldown = 900\n\
             BotTuning.PlannerTravelSpeedYps = 8\n\
             BotTuning.PlannerCongestionPenalty = 0.2\n\
             BotTuning.PlannerSurvivalFloor = 0.3\n\
             BotTuning.PlannerZoneExitRamp = 60\n\
             BotTuning.PlannerOverlevelPenaltyWarrior = 0.2\n\
             BotTuning.PlannerOverlevelPenaltyHunter = 0.1\n\
             BotTuning.PlannerOverlevelPenaltyPriest = 0.15\n"));
        assert_eq!(s.bot_tuning.planner_level_window_above, 3);
        assert_eq!(s.bot_tuning.planner_abandon_after_deaths, 2);
        assert_eq!(s.bot_tuning.planner_defer_after_failures, 1);
        assert_eq!(s.bot_tuning.planner_abandon_after_failures, 2);
        assert_eq!(s.bot_tuning.planner_overlap_bonus_per_quest, 0.1);
        assert_eq!(s.bot_tuning.planner_overlap_radius_yd, 200.0);
        assert_eq!(s.bot_tuning.planner_grind_score_floor, 50.0);
        assert!(!s.bot_tuning.planner_grind_when_empty);
        assert_eq!(s.bot_tuning.planner_keep_bonus, 0.7);
        assert_eq!(s.bot_tuning.planner_abandon_cooldown_s, 900.0);
        assert_eq!(s.bot_tuning.planner_travel_speed_yps, 8.0);
        assert_eq!(s.bot_tuning.planner_congestion_penalty, 0.2);
        assert_eq!(s.bot_tuning.planner_survival_floor, 0.3);
        assert_eq!(s.bot_tuning.planner_zone_exit_ramp, 60.0);
        assert_eq!(s.bot_tuning.planner_overlevel_penalty_warrior, 0.2);
        assert_eq!(s.bot_tuning.planner_overlevel_penalty_hunter, 0.1);
        assert_eq!(s.bot_tuning.planner_overlevel_penalty_priest, 0.15);
        // Absent keys fall back to the shared defaults.
        let s = ServerConfig::from_config(&cfg("RealmID = 1\n"));
        assert_eq!(s.bot_tuning.planner_level_window_above, 2);
        assert!(s.bot_tuning.planner_grind_when_empty);
    }

    #[test]
    fn openvanilla_hook_defaults_off_addon_carrier() {
        let s = ServerConfig::from_config(&cfg("RealmID = 1\n"));
        assert!(!s.openvanilla_enable);
        assert_eq!(s.openvanilla_carrier, "addon");
        assert_eq!(s.openvanilla_hi_version, "1");
        // Per-family quests toggle defaults to the master switch.
        assert!(!s.openvanilla_quests_enable);
        // Per-family threat toggle defaults to the master switch.
        assert!(!s.openvanilla_threat_enable);
        // Per-family prices toggle defaults to the master switch.
        assert!(!s.openvanilla_prices_enable);
        // Per-family plates toggle defaults to the master switch.
        assert!(!s.openvanilla_plates_enable);
        // Per-family achievements toggle defaults to the master switch.
        assert!(!s.openvanilla_achievements_enable);
        // Per-family talents toggle defaults to the master switch.
        assert!(!s.openvanilla_talents_enable);
        // Per-family loot toggle defaults to the master switch.
        assert!(!s.openvanilla_loot_enable);
        // Per-family casting toggle defaults to the master switch.
        assert!(!s.openvanilla_casting_enable);
        let s = ServerConfig::from_config(&cfg(
            "OpenVanilla.Enable = 1\nOpenVanilla.Carrier = system\nOpenVanilla.HiVersion = 1\n",
        ));
        assert!(s.openvanilla_enable);
        assert_eq!(s.openvanilla_carrier, "system");
        assert_eq!(s.openvanilla_hi_version, "1");
        assert!(s.openvanilla_quests_enable);
        assert!(s.openvanilla_threat_enable);
        assert!(s.openvanilla_prices_enable);
        assert!(s.openvanilla_plates_enable);
        assert!(s.openvanilla_achievements_enable);
        assert!(s.openvanilla_loot_enable);
        assert!(s.openvanilla_casting_enable);
        let s = ServerConfig::from_config(&cfg(
            "OpenVanilla.Enable = 1\nOpenVanilla.Quests.Enable = 0\n",
        ));
        assert!(s.openvanilla_enable);
        assert!(!s.openvanilla_quests_enable);
        let s = ServerConfig::from_config(&cfg(
            "OpenVanilla.Enable = 1\nOpenVanilla.Threat.Enable = 0\n",
        ));
        assert!(s.openvanilla_enable);
        assert!(s.openvanilla_quests_enable);
        assert!(!s.openvanilla_threat_enable);
        let s = ServerConfig::from_config(&cfg(
            "OpenVanilla.Enable = 1\nOpenVanilla.Prices.Enable = 0\n",
        ));
        assert!(s.openvanilla_enable);
        assert!(s.openvanilla_threat_enable);
        assert!(!s.openvanilla_prices_enable);
        let s = ServerConfig::from_config(&cfg(
            "OpenVanilla.Enable = 1\nOpenVanilla.Plates.Enable = 0\n",
        ));
        assert!(s.openvanilla_enable);
        assert!(s.openvanilla_prices_enable);
        assert!(!s.openvanilla_plates_enable);
    }

    #[test]
    fn overspeed_clamp_and_security_floor() {
        let s = ServerConfig::from_config(&cfg("MaxOverspeedPings = 1\nPlayerLimit = -3\n"));
        assert_eq!(s.max_overspeed_pings, 2);
        assert_eq!(s.player_security_limit, 3);
        let s = ServerConfig::from_config(&cfg("MaxOverspeedPings = 0\nPlayerLimit = 50\n"));
        assert_eq!(s.max_overspeed_pings, 0);
        assert_eq!(s.player_security_limit, security::PLAYER);
    }

    #[test]
    fn accepted_builds() {
        assert!(is_acceptable_client_build(5875));
        assert!(is_acceptable_client_build(6141));
        assert!(!is_acceptable_client_build(5464));
        assert!(!is_acceptable_client_build(0));
    }
}
