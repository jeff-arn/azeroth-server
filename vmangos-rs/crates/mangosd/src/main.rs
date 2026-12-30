//! `mangosd` entry point: arguments, banner, and exit codes 0/1/2, with
//! SIGINT → restart (2) and SIGTERM → shutdown (0). No SIGSEGV anticrash
//! handler; crash supervision belongs to the supervisor.
//!
//! Boot sequence: `RealmID` required, then World/Character/Login/Logs
//! each connect and pass the migration gate, then online accounts are
//! cleared. Static world-data loading is a separate boot stage.

use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use mysql::prelude::Queryable;
use tokio::net::TcpListener;

use mangos_config::Config;
use mangos_db::actor::DbActor;
use mangos_db::character_load::{ActionRow, HomebindRow};
use mangos_db::character_save::{CharacterSaveBundle, CharacterStatsRow};
use mangos_db::characters::{
    AccountDataEntry, CharEnumRow, CharacterOwner, DeletePlan, NameQueryRow, NewCharacter,
};
use mangos_db::migrations::{MigrationDb, check_required_migrations};
use mangos_db::{CharacterDb, ConnectionInfo, DbError, WorldAuthDb};
use mangos_log::{Level, Log};
use mangos_world_data::DataDir;
use mangos_world_data::assets_check::check_start_area_assets;
use mangos_world_data::strings::{MangosStrings, load_mangos_strings};

use mangos_map::WorldStores;
use mangos_world_data::player_info::RaceClassDbc;
use mangos_world_data::spawn_support::RespawnTimes;
use mangosd::auth::{AuthBackend, WorldAuthAccount};
use mangosd::char_queries::{AcEarnedRows, AcFirstRows, AcProgressRows, CharQueries};
use mangosd::group::GroupWrite;
use mangosd::guild::GuildWrite;
use mangosd::mail::MailWrite;
use mangosd::petition::PetitionWrite;
use mangosd::social::SocialWrite;
use mangosd::socket::{ConnectionDeps, default_server_addresses, run_connection};
use mangosd::ticket::TicketWrite;
use mangosd::world_actor::{
    AhBotStore, AuctionStore, CharacterSaver, GroupStore, GuildBotStore, GuildStore, InitialAhBot,
    InstanceStore, MailStore, PetStore, PetitionStore, PlayerbotStore, PresenceWriter,
    QuestRewardStore, RealmPublisher, SessionId, SocialStore, TicketStore, TradeStore, WorldDeps,
    WorldVariableStore, spawn_world,
};
use mangosd::{ERROR_EXIT_CODE, RESTART_EXIT_CODE, SHUTDOWN_EXIT_CODE, ServerConfig};

const DEFAULT_CONFIG_PATH: &str = "mangosd.conf";

enum ArgOutcome {
    Run {
        config_path: String,
        stop_daemon: bool,
    },
    Exit(ExitCode),
}

fn print_usage(exe: &str) {
    println!(
        "Usage: {exe} [<options>]\n    -v, --version               print version and exist\n    -c, --config <config_file>  use config_file as configuration file\n  Running as daemon functions:\n    -s run                      run as daemon\n    -s stop                     stop daemon"
    );
}

/// Server startup argument parsing (POSIX flavour).
fn parse_args() -> ArgOutcome {
    let mut args = std::env::args();
    let exe = args.next().unwrap_or_else(|| "mangosd".to_string());
    let mut config_path = String::new();
    let mut stop_daemon = false;
    while let Some(part) = args.next() {
        match part.as_str() {
            "-h" | "--help" => {
                print_usage(&exe);
                return ArgOutcome::Exit(ExitCode::SUCCESS);
            }
            "-v" | "--version" => {
                println!("Core revision: {}", mangos_build_info::full_version());
                return ArgOutcome::Exit(ExitCode::SUCCESS);
            }
            "-c" | "--config" => {
                let Some(next) = args.next() else {
                    println!("Error: Config filename required");
                    print_usage(&exe);
                    return ArgOutcome::Exit(ExitCode::FAILURE);
                };
                config_path = next;
            }
            "-s" => match args.next().as_deref() {
                Some("run") => {}
                Some("stop") => stop_daemon = true,
                Some(_) => {
                    println!("Error: Unknown service mode");
                    print_usage(&exe);
                    return ArgOutcome::Exit(ExitCode::FAILURE);
                }
                None => {
                    println!("Error: Config filename required");
                    print_usage(&exe);
                    return ArgOutcome::Exit(ExitCode::FAILURE);
                }
            },
            other => {
                println!("Error: Unknown argument provided '{other}'");
                print_usage(&exe);
                return ArgOutcome::Exit(ExitCode::FAILURE);
            }
        }
    }
    if config_path.is_empty() {
        config_path = DEFAULT_CONFIG_PATH.to_string();
    }
    ArgOutcome::Run {
        config_path,
        stop_daemon,
    }
}

/// `-s stop`: signal the PID recorded in the configured `PidFile`.
fn stop_via_pidfile(config: &Config) -> ExitCode {
    let pidfile = config.string_default("PidFile", "");
    if pidfile.is_empty() {
        return ExitCode::FAILURE;
    }
    let Ok(contents) = std::fs::read_to_string(&pidfile) else {
        return ExitCode::FAILURE;
    };
    let Some(pid) = contents.trim().parse::<i32>().ok() else {
        return ExitCode::FAILURE;
    };
    // SIGINT is the C++ daemon-stop signal (restart code path is
    // what the run script treats as a managed stop).
    let status = std::process::Command::new("kill")
        .args(["-INT", &pid.to_string()])
        .status();
    match status {
        Ok(s) if s.success() => ExitCode::SUCCESS,
        _ => ExitCode::FAILURE,
    }
}

fn level_from_config(value: i32) -> Level {
    match value {
        i32::MIN..=0 => Level::Error,
        1 => Level::Minimal,
        2 => Level::Basic,
        3 => Level::Detail,
        _ => Level::Debug,
    }
}

/// Tokio adapter over the blocking `mangos-db` world-auth actor:
/// every call hops through `spawn_blocking` so the sync-channel
/// wait never parks a runtime worker.
struct MysqlAuthBackend {
    db: Arc<WorldAuthDb>,
}

impl AuthBackend for MysqlAuthBackend {
    fn lookup_world_account<'a>(
        &'a self,
        realm_id: u32,
        account: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<Option<WorldAuthAccount>, DbError>> + Send + 'a>> {
        let db = Arc::clone(&self.db);
        let account = account.to_string();
        Box::pin(async move {
            tokio::task::spawn_blocking(move || db.lookup_world_account(realm_id, account))
                .await
                .map_err(blocking_join_failed)?
        })
    }

    fn update_last_ip<'a>(
        &'a self,
        account: &'a str,
        ip: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<(), DbError>> + Send + 'a>> {
        let db = Arc::clone(&self.db);
        let account = account.to_string();
        let ip = ip.to_string();
        Box::pin(async move {
            tokio::task::spawn_blocking(move || db.update_last_ip(account, ip))
                .await
                .map_err(blocking_join_failed)?
        })
    }

    fn is_ip_banned<'a>(
        &'a self,
        ip: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<bool, DbError>> + Send + 'a>> {
        let db = Arc::clone(&self.db);
        let ip = ip.to_string();
        Box::pin(async move {
            tokio::task::spawn_blocking(move || db.is_ip_banned(ip))
                .await
                .map_err(blocking_join_failed)?
        })
    }
}

/// Direct `CharacterDb` forwarding (already the blocking shape
/// the world actor's `spawn_blocking` jobs expect), plus the
/// login-DB `realmcharacters` sync the create/delete
/// handlers publish.
struct MysqlCharQueries {
    db: Arc<CharacterDb>,
    login: Arc<WorldAuthDb>,
    realm_id: u32,
}

impl CharQueries for MysqlCharQueries {
    fn char_enum(&self, account_id: u32) -> Result<Vec<CharEnumRow>, DbError> {
        self.db.char_enum(account_id)
    }

    fn load_character(
        &self,
        guid_low: u32,
    ) -> Result<Option<mangos_db::character_load::CharacterLoad>, DbError> {
        self.db.load_character(guid_low)
    }

    fn name_query(&self, guid_low: u32) -> Result<Option<NameQueryRow>, DbError> {
        self.db.name_query(guid_low)
    }

    fn global_account_data(&self, account_id: u32) -> Result<Vec<AccountDataEntry>, DbError> {
        self.db.load_global_account_data(account_id)
    }

    fn tutorials(&self, account_id: u32) -> Result<Option<[u32; 8]>, DbError> {
        self.db.load_tutorials(account_id)
    }

    fn name_in_use(&self, name: &str) -> Result<bool, DbError> {
        self.db.name_in_use(name)
    }

    fn character_count(&self, account_id: u32) -> Result<u32, DbError> {
        self.db.character_count(account_id)
    }

    fn character_owner(&self, guid_low: u32) -> Result<Option<CharacterOwner>, DbError> {
        self.db.character_owner(guid_low)
    }

    fn create_character(&self, new: &NewCharacter) -> Result<u32, DbError> {
        self.db.create_character(new)
    }

    fn delete_character(&self, guid_low: u32, plan: &DeletePlan) -> Result<(), DbError> {
        self.db.delete_character(guid_low, plan)
    }

    fn rename_character(
        &self,
        guid_low: u32,
        account_id: u32,
        new_name: &str,
    ) -> Result<Option<String>, DbError> {
        self.db.rename_character(guid_low, account_id, new_name)
    }

    fn old_deleted_characters(&self, keep_days: u32, now: u64) -> Result<Vec<(u32, u32)>, DbError> {
        self.db.old_deleted_characters(keep_days, now)
    }

    fn save_corpse(&self, row: &mangos_db::corpse::CorpseRow) -> Result<(), DbError> {
        let row = row.clone();
        self.db
            .actor()
            .call(move |conn| mangos_db::corpse::save_corpse(conn, &row))
    }

    fn delete_corpse(&self, player_low: u32) -> Result<(), DbError> {
        self.db
            .actor()
            .call(move |conn| mangos_db::corpse::delete_corpse_for_player(conn, player_low))
    }

    fn load_corpses(&self) -> Result<Vec<mangos_db::corpse::LoadedCorpse>, DbError> {
        self.db.actor().call(mangos_db::corpse::load_corpses)
    }

    fn max_corpse_guid(&self) -> Result<u32, DbError> {
        self.db.actor().call(mangos_db::corpse::max_corpse_guid)
    }

    fn ac_load(&self, guid_low: u32) -> Result<(AcEarnedRows, AcProgressRows), DbError> {
        self.db.actor().call(move |conn| {
            let earned = mangos_db::wnl_achievements::load_earned(conn, guid_low)?
                .into_iter()
                .map(|row| (row.achievement_id, row.earned_at))
                .collect();
            let progress = mangos_db::wnl_achievements::load_progress(conn, guid_low)?
                .into_iter()
                .map(|row| (row.kind, row.id, row.value, row.goal))
                .collect();
            Ok((earned, progress))
        })
    }

    fn ac_record_earn(
        &self,
        guid_low: u32,
        achievement_id: u32,
        earned_at: u32,
    ) -> Result<(), DbError> {
        self.db.actor().call(move |conn| {
            mangos_db::wnl_achievements::record_earn(conn, guid_low, achievement_id, earned_at)
        })
    }

    fn ac_save_progress(
        &self,
        guid_low: u32,
        kind: u8,
        id: u32,
        value: u32,
        goal: u32,
    ) -> Result<(), DbError> {
        self.db.actor().call(move |conn| {
            mangos_db::wnl_achievements::save_progress(conn, guid_low, kind, id, value, goal)
        })
    }

    fn ac_delete_progress(&self, guid_low: u32, kind: u8, id: u32) -> Result<(), DbError> {
        self.db.actor().call(move |conn| {
            mangos_db::wnl_achievements::delete_progress(conn, guid_low, kind, id)
        })
    }

    fn ac_load_firsts(&self) -> Result<AcFirstRows, DbError> {
        self.db.actor().call(|conn| {
            Ok(mangos_db::wnl_achievements::load_realm_firsts(conn)?
                .into_iter()
                .map(|row| (row.achievement_id, row.guid, row.name, row.earned_at))
                .collect())
        })
    }

    fn ac_claim_first(
        &self,
        achievement_id: u32,
        guid_low: u32,
        name: &str,
        earned_at: u32,
    ) -> Result<(u32, String, u32), DbError> {
        let name = name.to_owned();
        self.db.actor().call(move |conn| {
            let winner = mangos_db::wnl_achievements::claim_realm_first(
                conn,
                achievement_id,
                guid_low,
                &name,
                earned_at,
            )?;
            Ok((winner.guid, winner.name, winner.earned_at))
        })
    }

    fn ac_inspect(&self, name: &str) -> Result<Option<(u32, String, u8, AcEarnedRows)>, DbError> {
        let name = name.to_owned();
        self.db.actor().call(move |conn| {
            let Some((guid, canon, class)) =
                mangos_db::wnl_achievements::inspect_identity(conn, &name)?
            else {
                return Ok(None);
            };
            let earned = mangos_db::wnl_achievements::load_earned(conn, guid)?
                .into_iter()
                .map(|row| (row.achievement_id, row.earned_at))
                .collect();
            Ok(Some((guid, canon, class, earned)))
        })
    }

    fn spec_load(&self, guid_low: u32) -> Result<Vec<(u8, String, String)>, DbError> {
        self.db.actor().call(move |conn| {
            Ok(mangos_db::wnl_specs::load_specs(conn, guid_low)?
                .into_iter()
                .map(|row| (row.index, row.name, row.talents))
                .collect())
        })
    }

    fn spec_load_active(&self, guid_low: u32) -> Result<Option<u8>, DbError> {
        self.db
            .actor()
            .call(move |conn| mangos_db::wnl_specs::load_active(conn, guid_low))
    }

    fn spec_save(
        &self,
        guid_low: u32,
        index: u8,
        name: &str,
        talents: &str,
    ) -> Result<(), DbError> {
        let (name, talents) = (name.to_owned(), talents.to_owned());
        self.db.actor().call(move |conn| {
            mangos_db::wnl_specs::save_spec(conn, guid_low, index, &name, &talents)
        })
    }

    fn spec_save_active(&self, guid_low: u32, active: u8) -> Result<(), DbError> {
        self.db
            .actor()
            .call(move |conn| mangos_db::wnl_specs::save_active(conn, guid_low, active))
    }

    fn sync_realm_char_count(&self, account_id: u32, count: u32) -> Result<(), DbError> {
        let realm_id = self.realm_id;
        self.login.actor().call(move |conn| {
            use mysql::prelude::Queryable as _;
            conn.exec_drop(
                "REPLACE INTO `realmcharacters` (`numchars`, `acctid`, `realmid`) \
                 VALUES (?, ?, ?)",
                (count, account_id, realm_id),
            )
            .map_err(DbError::Driver)
        })
    }
}

struct MysqlSocialStore {
    db: Arc<CharacterDb>,
}

impl SocialStore for MysqlSocialStore {
    fn player_data_by_name(
        &self,
        name: &str,
    ) -> Result<Option<mangos_db::social::NamedPlayerData>, DbError> {
        let name = name.to_owned();
        self.db
            .actor()
            .call(move |conn| mangos_db::social::load_player_data_by_name(conn, &name))
    }

    fn apply_social_write(
        &self,
        guid_low: u32,
        friend_low: u32,
        write: SocialWrite,
    ) -> Result<(), DbError> {
        self.db.actor().call(move |conn| match write {
            SocialWrite::Insert(flag) => {
                mangos_db::social::insert_social(conn, guid_low, friend_low, u32::from(flag))
            }
            SocialWrite::AddFlag(flag) => {
                mangos_db::social::add_social_flag(conn, guid_low, friend_low, u32::from(flag))
            }
            SocialWrite::ClearFlag(flag) => {
                mangos_db::social::clear_social_flag(conn, guid_low, friend_low, u32::from(flag))
            }
            SocialWrite::DeleteRow => mangos_db::social::delete_social(conn, guid_low, friend_low),
        })
    }
}

struct MysqlGroupStore {
    db: Arc<CharacterDb>,
}

impl GroupStore for MysqlGroupStore {
    fn apply_group_write(&self, write: GroupWrite) -> Result<(), DbError> {
        self.db.actor().call(move |conn| match write {
            GroupWrite::Create(stored) => mangos_db::group::create_group(conn, &stored),
            GroupWrite::DeleteGroup { group_id } => mangos_db::group::delete_group(conn, group_id),
            GroupWrite::InsertMember {
                group_id,
                member_low,
                assistant,
                subgroup,
            } => mangos_db::group::insert_group_member(
                conn, group_id, member_low, assistant, subgroup,
            ),
            GroupWrite::DeleteMember { member_low } => {
                mangos_db::group::delete_group_member(conn, member_low)
            }
            GroupWrite::SetLeader {
                group_id,
                leader_low,
            } => mangos_db::group::update_group_leader(conn, group_id, leader_low),
            GroupWrite::SetRaid { group_id } => mangos_db::group::update_group_raid(conn, group_id),
            GroupWrite::SetSubgroup {
                member_low,
                subgroup,
            } => mangos_db::group::update_member_subgroup(conn, member_low, subgroup),
            GroupWrite::SetAssistant {
                member_low,
                assistant,
            } => mangos_db::group::update_member_assistant(conn, member_low, assistant),
        })
    }
}

struct MysqlGuildStore {
    db: Arc<CharacterDb>,
}

impl GuildStore for MysqlGuildStore {
    fn apply_guild_write(&self, write: GuildWrite) -> Result<(), DbError> {
        self.db.actor().call(move |conn| match write {
            GuildWrite::CreateGuild(stored) => mangos_db::guild::create_guild(conn, &stored),
            GuildWrite::DeleteGuild { guild_id } => mangos_db::guild::delete_guild(conn, guild_id),
            GuildWrite::RenameGuild { guild_id, name } => {
                mangos_db::guild::rename_guild(conn, guild_id, &name)
            }
            GuildWrite::SetLeader {
                guild_id,
                leader_low,
            } => mangos_db::guild::update_guild_leader(conn, guild_id, leader_low),
            GuildWrite::SetMotd { guild_id, motd } => {
                mangos_db::guild::update_guild_motd(conn, guild_id, &motd)
            }
            GuildWrite::SetInfo { guild_id, info } => {
                mangos_db::guild::update_guild_info(conn, guild_id, &info)
            }
            GuildWrite::SetEmblem { guild_id, emblem } => {
                mangos_db::guild::update_guild_emblem(conn, guild_id, emblem)
            }
            GuildWrite::InsertMember {
                guild_id,
                member_low,
                rank_id,
            } => mangos_db::guild::insert_guild_member(conn, guild_id, member_low, rank_id),
            GuildWrite::DeleteMember { member_low } => {
                mangos_db::guild::delete_guild_member(conn, member_low)
            }
            GuildWrite::SetMemberRank {
                member_low,
                rank_id,
            } => mangos_db::guild::update_member_rank(conn, member_low, rank_id),
            GuildWrite::SetMemberPnote { member_low, note } => {
                mangos_db::guild::update_member_pnote(conn, member_low, &note)
            }
            GuildWrite::SetMemberOffnote { member_low, note } => {
                mangos_db::guild::update_member_offnote(conn, member_low, &note)
            }
            GuildWrite::InsertRank {
                guild_id,
                rank_id,
                name,
                rights,
            } => mangos_db::guild::insert_rank(conn, guild_id, rank_id, &name, rights),
            GuildWrite::DeleteAllRanks { guild_id } => {
                mangos_db::guild::delete_all_ranks(conn, guild_id)
            }
            GuildWrite::DeleteRanksFrom { guild_id, rank_id } => {
                mangos_db::guild::delete_ranks_from(conn, guild_id, rank_id)
            }
            GuildWrite::SetRankName {
                guild_id,
                rank_id,
                name,
            } => mangos_db::guild::update_rank_name(conn, guild_id, rank_id, &name),
            GuildWrite::SetRankRights {
                guild_id,
                rank_id,
                rights,
            } => mangos_db::guild::update_rank_rights(conn, guild_id, rank_id, rights),
            GuildWrite::ReplaceEventLog { guild_id, event } => {
                mangos_db::guild::replace_event_log(conn, guild_id, event)
            }
        })
    }

    fn guild_candidate(
        &self,
        guid_low: u32,
    ) -> Result<Option<mangos_db::guild::GuildCandidate>, DbError> {
        self.db
            .actor()
            .call(move |conn| mangos_db::guild::load_guild_candidate(conn, guid_low))
    }
}

struct MysqlPetitionStore {
    characters: Arc<CharacterDb>,
    world: Arc<StartedDb>,
}

impl PetitionStore for MysqlPetitionStore {
    fn apply_petition_write(&self, write: PetitionWrite) -> Result<(), DbError> {
        self.characters.actor().call(move |conn| match write {
            PetitionWrite::InsertPetition {
                petition_id,
                owner_low,
                charter_low,
                name,
            } => mangos_db::petition::insert_petition(
                conn,
                petition_id,
                owner_low,
                charter_low,
                &name,
            ),
            PetitionWrite::InsertSign {
                owner_low,
                petition_id,
                player_low,
                account_id,
            } => mangos_db::petition::insert_petition_sign(
                conn,
                owner_low,
                petition_id,
                player_low,
                account_id,
            ),
            PetitionWrite::Rename { petition_id, name } => {
                mangos_db::petition::rename_petition(conn, petition_id, &name)
            }
            PetitionWrite::Delete { petition_id } => {
                mangos_db::petition::delete_petition(conn, petition_id)
            }
            PetitionWrite::PurgePlayer { player_low } => {
                mangos_db::petition::purge_player_petitions(conn, player_low)
            }
        })
    }

    fn create_charter_item(
        &self,
        owner_low: u32,
        petition_id: u32,
    ) -> Result<Option<u32>, DbError> {
        self.characters.actor().call(move |conn| {
            mangos_db::petition::create_charter_item(conn, owner_low, petition_id)
        })
    }

    fn player_has_item(&self, owner_low: u32, item_low: u32) -> Result<bool, DbError> {
        self.characters
            .actor()
            .call(move |conn| mangos_db::petition::player_has_item(conn, owner_low, item_low))
    }

    fn delete_charter_item(&self, owner_low: u32, item_low: u32) -> Result<(), DbError> {
        self.characters
            .actor()
            .call(move |conn| mangos_db::petition::delete_charter_item(conn, owner_low, item_low))
    }

    fn is_reserved_name(&self, name: &str) -> Result<bool, DbError> {
        let name = name.to_owned();
        self.world
            .actor
            .call(move |conn| mangos_db::petition::is_reserved_name(conn, &name))
    }
}

struct MysqlTicketStore {
    characters: Arc<CharacterDb>,
}

impl TicketStore for MysqlTicketStore {
    fn apply_ticket_write(&self, write: TicketWrite) -> Result<(), DbError> {
        self.characters.actor().call(move |conn| match write {
            TicketWrite::Save(ticket) => mangos_db::ticket::save_ticket(conn, &ticket),
            TicketWrite::Delete(ticket_id) => mangos_db::ticket::delete_ticket(conn, ticket_id),
            TicketWrite::InsertSurvey {
                player_guid,
                survey_id,
                main_survey,
                comment,
            } => mangos_db::ticket::insert_survey(
                conn,
                player_guid,
                survey_id,
                main_survey,
                &comment,
            ),
            TicketWrite::InsertSubsurvey {
                survey_id,
                subsurvey_id,
                rank,
                comment,
            } => mangos_db::ticket::insert_subsurvey(conn, survey_id, subsurvey_id, rank, &comment),
        })
    }
}

/// Login-DB account lookup for RA auth. Driver failures degrade to a
/// reject with an error log. RA remote console state: cloned
/// table/strings (the originals move into the world below), bound only
/// when `Ra.Enable` is set — default off, nothing listens otherwise.
fn build_ra_server(
    server_config: &ServerConfig,
    initial: &InitialWorldSettings,
    databases: &Databases,
    log: &Arc<Log>,
) -> Option<mangosd::remote_admin::RaServer> {
    if !server_config.ra_enable {
        return None;
    }
    Some(mangosd::remote_admin::RaServer {
        endpoint: mangosd::remote_admin::RaEndpoint {
            enable: true,
            bind_ip: server_config.ra_bind_ip,
            port: server_config.ra_port,
        },
        min_level: server_config.ra_min_level,
        restricted: server_config.ra_restricted,
        motd: server_config.motd.clone(),
        user_prompt: mangosd::remote_admin::ra_prompt_text(
            &initial.strings,
            mangosd::remote_admin::LANG_RA_USER,
        ),
        pass_prompt: mangosd::remote_admin::ra_prompt_text(
            &initial.strings,
            mangosd::remote_admin::LANG_RA_PASS,
        ),
        table: Arc::new(initial.initial_commands.clone()),
        strings: Arc::new(initial.strings.clone()),
        store: Arc::new(MysqlRaStore {
            db: Arc::clone(&databases.login),
            realm_id: server_config.realm_id,
            log: Arc::clone(log),
        }),
        log: Arc::clone(log),
    })
}

/// SOAP remote admin state: cloned table/strings (the originals move into
/// the world below), bound only when `SOAP.Enabled` is set — default
/// off, nothing listens otherwise. Reuses the RA login-DB store: the
/// credential row is the same `RaAccountRow`, only the floor differs
/// (fixed administrator, no `Ra.MinLevel`, no console promotion —
/// execution is always at console level).
fn build_soap_server(
    server_config: &ServerConfig,
    initial: &InitialWorldSettings,
    databases: &Databases,
    log: &Arc<Log>,
) -> Option<mangosd::soap::SoapServer> {
    if !server_config.soap_enable {
        return None;
    }
    Some(mangosd::soap::SoapServer {
        endpoint: mangosd::soap::SoapEndpoint {
            enable: true,
            bind_ip: server_config.soap_bind_ip,
            port: server_config.soap_port,
        },
        table: Arc::new(initial.initial_commands.clone()),
        strings: Arc::new(initial.strings.clone()),
        store: Arc::new(MysqlRaStore {
            db: Arc::clone(&databases.login),
            realm_id: server_config.realm_id,
            log: Arc::clone(log),
        }),
        log: Arc::clone(log),
    })
}

struct MysqlRaStore {
    db: Arc<WorldAuthDb>,
    realm_id: u32,
    log: Arc<Log>,
}

impl mangosd::remote_admin::RaAccountLookup for MysqlRaStore {
    fn lookup(&self, username: &str) -> Option<mangos_db::world_auth::RaAccountRow> {
        match self.db.ra_account(self.realm_id, username.to_owned()) {
            Ok(row) => row,
            Err(err) => {
                self.log
                    .out(Level::Error, &format!("RA account lookup failed: {err}"));
                None
            }
        }
    }
}

struct MysqlQuestRewardStore {
    characters: Arc<CharacterDb>,
}

impl QuestRewardStore for MysqlQuestRewardStore {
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
    ) -> Result<u32, DbError> {
        let charges = charges.to_owned();
        self.characters.actor().call(move |conn| {
            mangos_db::quest_reward::create_reward_item(
                conn,
                owner_low,
                item_id,
                count,
                bag,
                slot,
                creator_low,
                durability,
                &charges,
            )
        })
    }

    fn set_item_count(&self, item_guid: u32, count: u32) -> Result<(), DbError> {
        self.characters
            .actor()
            .call(move |conn| mangos_db::quest_reward::set_item_count(conn, item_guid, count))
    }

    fn set_item_charges(&self, item_guid: u32, charges: String) -> Result<(), DbError> {
        self.characters
            .actor()
            .call(move |conn| mangos_db::quest_reward::set_item_charges(conn, item_guid, &charges))
    }

    fn set_item_flags(&self, item_guid: u32, flags: u32) -> Result<(), DbError> {
        self.characters
            .actor()
            .call(move |conn| mangos_db::quest_reward::set_item_flags(conn, item_guid, flags))
    }

    fn gift_unwrap(&self, item_guid: u32) -> Result<Option<(u32, u32)>, DbError> {
        self.characters
            .actor()
            .call(move |conn| mangos_db::quest_reward::gift_unwrap(conn, item_guid))
    }
}

struct MysqlPetStore {
    characters: Arc<CharacterDb>,
}

impl PetStore for MysqlPetStore {
    fn save_pet(&self, row: mangos_db::pet::PetRow, mode: u32) -> Result<(), DbError> {
        self.characters
            .actor()
            .call(move |conn| mangos_db::pet::save_pet(conn, &row, mode))
    }

    fn delete_pet(&self, pet_id: u32) -> Result<(), DbError> {
        self.characters
            .actor()
            .call(move |conn| mangos_db::pet::delete_pet(conn, pet_id))
    }

    fn promote_pet(&self, owner_low: u32, pet_id: u32) -> Result<(), DbError> {
        self.characters
            .actor()
            .call(move |conn| mangos_db::pet::promote_pet_to_current(conn, owner_low, pet_id))
    }

    fn rename_pet(&self, owner_low: u32, pet_id: u32, name: String) -> Result<(), DbError> {
        self.characters
            .actor()
            .call(move |conn| mangos_db::pet::rename_pet(conn, owner_low, pet_id, &name))
    }
}

struct MysqlMailStore {
    characters: Arc<CharacterDb>,
    login: Arc<WorldAuthDb>,
}

impl MailStore for MysqlMailStore {
    fn apply_mail_write(&self, write: MailWrite) -> Result<(), DbError> {
        self.characters.actor().call(move |conn| match write {
            MailWrite::Update(update) => mangos_db::mail::update_mail(conn, &update),
            MailWrite::DeleteFull {
                mail_id,
                item_lows,
                item_text_id,
                stationery,
            } => mangos_db::mail::delete_mail(conn, mail_id, &item_lows, item_text_id, stationery),
            MailWrite::DeleteRows { mail_id } => mangos_db::mail::delete_mail_rows(conn, mail_id),
            MailWrite::DeleteMailItem { item_guid } => {
                mangos_db::mail::delete_mail_item_row(conn, item_guid)
            }
            MailWrite::MoveItemToMail {
                owner_low,
                item_low,
                new_owner_low,
            } => mangos_db::mail::move_item_to_mail(conn, owner_low, item_low, new_owner_low),
            MailWrite::SetItemOwner {
                item_low,
                new_owner_low,
            } => mangos_db::mail::set_item_owner(conn, item_low, new_owner_low),
            MailWrite::DeleteItemInstance { item_low } => {
                mangos_db::mail::delete_item_instance(conn, item_low)
            }
        })
    }

    fn insert_mail(&self, mail: mangos_db::mail::NewMail) -> Result<u32, DbError> {
        self.characters
            .actor()
            .call(move |conn| mangos_db::mail::insert_mail(conn, &mail))
    }

    fn create_item_text(&self, text: &str) -> Result<u32, DbError> {
        let text = text.to_owned();
        self.characters
            .actor()
            .call(move |conn| mangos_db::mail::create_item_text(conn, &text))
    }

    fn item_text(&self, item_text_id: u32) -> Result<String, DbError> {
        self.characters
            .actor()
            .call(move |conn| mangos_db::mail::item_text(conn, item_text_id))
    }

    fn receiver_by_name(
        &self,
        name: &str,
    ) -> Result<Option<mangos_db::mail::MailReceiverInfo>, DbError> {
        let name = name.to_owned();
        self.characters
            .actor()
            .call(move |conn| mangos_db::mail::receiver_by_name(conn, &name))
    }

    fn mail_count(&self, receiver_low: u32) -> Result<u32, DbError> {
        self.characters
            .actor()
            .call(move |conn| mangos_db::mail::mail_count(conn, receiver_low))
    }

    fn account_id_by_guid(&self, guid_low: u32) -> Result<Option<u32>, DbError> {
        self.characters
            .actor()
            .call(move |conn| mangos_db::mail::account_id_by_guid(conn, guid_low))
    }

    fn account_email_verified(&self, account_id: u32) -> Result<Option<bool>, DbError> {
        self.login.account_email_verified(account_id)
    }

    fn inventory_item(
        &self,
        owner_low: u32,
        item_low: u32,
    ) -> Result<Option<mangos_db::mail::StoredInventoryItem>, DbError> {
        self.characters
            .actor()
            .call(move |conn| mangos_db::mail::inventory_item(conn, owner_low, item_low))
    }

    fn store_mailed_item(
        &self,
        owner_low: u32,
        item_low: u32,
        item_id: u32,
    ) -> Result<bool, DbError> {
        self.characters.actor().call(move |conn| {
            mangos_db::mail::store_mailed_item(conn, owner_low, item_low, item_id)
        })
    }

    fn create_text_item(
        &self,
        owner_low: u32,
        creator_low: u32,
        item_text_id: u32,
    ) -> Result<bool, DbError> {
        self.characters.actor().call(move |conn| {
            mangos_db::mail::create_text_item(conn, owner_low, creator_low, item_text_id)
        })
    }
}

struct MysqlTradeStore {
    characters: Arc<CharacterDb>,
}

impl TradeStore for MysqlTradeStore {
    fn item_at_pos(
        &self,
        owner_low: u32,
        bag: u32,
        slot: u32,
    ) -> Result<Option<mangos_db::mail::StoredInventoryItem>, DbError> {
        self.characters
            .actor()
            .call(move |conn| mangos_db::trade::item_at_pos(conn, owner_low, bag, slot))
    }

    fn inventory_item(
        &self,
        owner_low: u32,
        item_low: u32,
    ) -> Result<Option<mangos_db::mail::StoredInventoryItem>, DbError> {
        self.characters
            .actor()
            .call(move |conn| mangos_db::mail::inventory_item(conn, owner_low, item_low))
    }

    fn free_backpack_slots(&self, owner_low: u32) -> Result<u32, DbError> {
        self.characters
            .actor()
            .call(move |conn| mangos_db::trade::free_backpack_slots(conn, owner_low))
    }

    fn first_free_backpack_slot(&self, owner_low: u32) -> Result<Option<u32>, DbError> {
        self.characters
            .actor()
            .call(move |conn| mangos_db::petition::first_free_backpack_slot(conn, owner_low))
    }

    fn move_item(
        &self,
        from_low: u32,
        to_low: u32,
        item_low: u32,
        item_id: u32,
        to_slot: u32,
        gift_creator_low: Option<u32>,
    ) -> Result<(), DbError> {
        self.characters.actor().call(move |conn| {
            mangos_db::trade::move_item(
                conn,
                from_low,
                to_low,
                item_low,
                item_id,
                to_slot,
                gift_creator_low,
            )
        })
    }
}

struct MysqlCharacterSaver {
    characters: Arc<CharacterDb>,
}

struct MysqlHonorMarkerStore {
    characters: Arc<CharacterDb>,
}

impl mangosd::world_actor::HonorMarkerStore for MysqlHonorMarkerStore {
    fn set_honor_maintenance_marker(&self, marker: bool) -> Result<(), DbError> {
        self.characters
            .actor()
            .call(move |conn| mangos_db::honor::store_maintenance_marker(conn, marker))
    }
}

struct MysqlGameEventStatusStore {
    characters: Arc<CharacterDb>,
}

impl mangosd::world_actor::GameEventStatusStore for MysqlGameEventStatusStore {
    fn game_event_started(&self, event: u16) -> Result<(), DbError> {
        self.characters
            .actor()
            .call(move |conn| mangos_db::game_events::insert_status(conn, event))
    }

    fn game_event_ended(&self, event: u16) -> Result<(), DbError> {
        self.characters
            .actor()
            .call(move |conn| mangos_db::game_events::delete_status(conn, event))
    }
}

/// Boot honor maintenance: runs the weekly recompute when the marker is
/// set, writes the HCR report under `HonorDir`, and returns the effective
/// week window. Failures degrade to a zero window with an error log
/// (boot loaders in this section do not abort the boot).
fn load_initial_honor(databases: &Databases, config: &ServerConfig, log: &Log) -> InitialHonor {
    let cfg = mangos_db::honor::HonorMaintenanceConfig {
        wow_patch: config.wow_patch,
        maintenance_day: config.maintenance_day,
        min_honor_kills: config.min_honor_kills,
        rp_decay: config.rp_decay,
        pool_size_per_faction: config.pvp_pool_size_per_faction,
        city_protector: config.pvp_city_protector,
        time_zone_offset_secs: i64::from(config.time_zone_offset_hours) * 3600,
    };
    let now_unix = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let outcome = databases
        .characters
        .actor()
        .call(move |conn| mangos_db::honor::initialize_and_run(conn, &cfg, now_unix));
    match outcome {
        Ok(outcome) => {
            if outcome.ran {
                log.out(
                    Level::Minimal,
                    &format!(
                        ">> Honor maintenance done: {} alliance, {} horde, {} inactive.",
                        outcome.alliance_count, outcome.horde_count, outcome.inactive_count
                    ),
                );
                if let Some(report) = &outcome.report {
                    let path = format!(
                        "{}/HCR_{}.txt",
                        config.honor_dir.trim_end_matches('/'),
                        hcr_timestamp(now_unix)
                    );
                    if let Err(e) = std::fs::write(&path, report) {
                        log.out(Level::Error, &format!("Can't create HCR file: {e}"));
                    }
                }
            }
            InitialHonor {
                week_begin_day: outcome.week_begin_day,
                next_maintenance_day: outcome.next_maintenance_day,
            }
        }
        Err(e) => {
            log.out(Level::Error, &format!("honor maintenance failed: {e}"));
            InitialHonor::default()
        }
    }
}

/// Log timestamp shape (`_YYYY-MM-DD_HH-MM-SS`, UTC).
#[allow(clippy::cast_possible_wrap)]
fn hcr_timestamp(now_unix: u64) -> String {
    let days = (now_unix / 86_400) as i64;
    let secs = now_unix % 86_400;
    // Civil-from-days (Howard Hinnant algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!(
        "_{y:04}-{m:02}-{d:02}_{:02}-{:02}-{:02}",
        secs / 3600,
        (secs % 3600) / 60,
        secs % 60
    )
}

impl CharacterSaver for MysqlCharacterSaver {
    fn save_character(
        &self,
        bundle: CharacterSaveBundle,
        stats: Option<CharacterStatsRow>,
    ) -> Result<(), DbError> {
        self.characters.actor().call(move |conn| {
            mangos_db::character_save::save_to_db(conn, &bundle)?;
            if let Some(stats) = &stats {
                mangos_db::character_save::save_stats(conn, bundle.row.guid, stats)?;
            }
            Ok(())
        })
    }

    fn save_actions(
        &self,
        guid_low: u32,
        inserts: Vec<ActionRow>,
        updates: Vec<ActionRow>,
        deletes: Vec<u8>,
    ) -> Result<(), DbError> {
        self.characters.actor().call(move |conn| {
            mangos_db::character_save::save_actions(conn, guid_low, &inserts, &updates, &deletes)
        })
    }

    fn insert_homebind(&self, guid_low: u32, row: HomebindRow) -> Result<(), DbError> {
        self.characters
            .actor()
            .call(move |conn| mangos_db::character_save::insert_homebind(conn, guid_low, &row))
    }

    fn update_homebind(&self, guid_low: u32, row: HomebindRow) -> Result<(), DbError> {
        self.characters
            .actor()
            .call(move |conn| mangos_db::character_save::update_homebind(conn, guid_low, &row))
    }

    fn save_tutorials(
        &self,
        account_id: u32,
        flags: [u32; 8],
        is_new: bool,
    ) -> Result<(), DbError> {
        if is_new {
            self.characters.insert_tutorials(account_id, flags)
        } else {
            self.characters.update_tutorials(account_id, flags)
        }
    }
}

struct MysqlAuctionStore {
    characters: Arc<CharacterDb>,
}

impl AuctionStore for MysqlAuctionStore {
    fn insert_auction(&self, auction: mangos_db::auction::StoredAuction) -> Result<(), DbError> {
        self.characters
            .actor()
            .call(move |conn| mangos_db::auction::insert_auction(conn, &auction))
    }

    fn delete_auction(&self, auction_id: u32) -> Result<(), DbError> {
        self.characters
            .actor()
            .call(move |conn| mangos_db::auction::delete_auction(conn, auction_id))
    }

    fn update_bid(&self, auction_id: u32, buyer_guid: u32, last_bid: u32) -> Result<(), DbError> {
        self.characters.actor().call(move |conn| {
            mangos_db::auction::update_bid(conn, auction_id, buyer_guid, last_bid)
        })
    }

    fn detach_inventory_item(&self, owner_low: u32, item_low: u32) -> Result<(), DbError> {
        self.characters
            .actor()
            .call(move |conn| mangos_db::auction::detach_inventory_item(conn, owner_low, item_low))
    }

    fn set_item_owner(&self, item_low: u32, new_owner_low: u32) -> Result<(), DbError> {
        self.characters
            .actor()
            .call(move |conn| mangos_db::mail::set_item_owner(conn, item_low, new_owner_low))
    }

    fn delete_item_instance(&self, item_low: u32) -> Result<(), DbError> {
        self.characters
            .actor()
            .call(move |conn| mangos_db::mail::delete_item_instance(conn, item_low))
    }

    fn account_id_by_guid(&self, guid_low: u32) -> Result<Option<u32>, DbError> {
        self.characters
            .actor()
            .call(move |conn| mangos_db::mail::account_id_by_guid(conn, guid_low))
    }
}

struct MysqlPresenceWriter {
    db: Arc<CharacterDb>,
}

impl PresenceWriter for MysqlPresenceWriter {
    fn set_character_online(&self, guid_low: u32, online: bool) -> Result<(), DbError> {
        self.db.actor().call(move |conn| {
            conn.exec_drop(
                "UPDATE `characters` SET `online` = ? WHERE `guid` = ?",
                (u8::from(online), guid_low),
            )
            .map_err(DbError::Driver)?;
            Ok(())
        })
    }

    fn clear_creature_respawn(&self, guid_low: u32, instance_id: u32) -> Result<(), DbError> {
        self.db.actor().call(move |conn| {
            conn.exec_drop(
                "DELETE FROM `creature_respawn` WHERE `guid` = ? AND `instance` = ?",
                (guid_low, instance_id),
            )
            .map_err(DbError::Driver)?;
            Ok(())
        })
    }

    fn store_creature_respawn(
        &self,
        guid_low: u32,
        respawn_time: u64,
        map_id: u32,
        instance_id: u32,
    ) -> Result<(), DbError> {
        self.db.actor().call(move |conn| {
            conn.exec_drop(
                "REPLACE INTO `creature_respawn` (`guid`, `respawn_time`, `instance`, `map`) VALUES (?, ?, ?, ?)",
                (guid_low, respawn_time, instance_id, map_id),
            )
            .map_err(DbError::Driver)?;
            Ok(())
        })
    }

    fn clear_gameobject_respawn(&self, guid_low: u32, instance_id: u32) -> Result<(), DbError> {
        self.db.actor().call(move |conn| {
            conn.exec_drop(
                "DELETE FROM `gameobject_respawn` WHERE `guid` = ? AND `instance` = ?",
                (guid_low, instance_id),
            )
            .map_err(DbError::Driver)?;
            Ok(())
        })
    }
}

struct MysqlRealmPublisher {
    db: Arc<WorldAuthDb>,
}

impl RealmPublisher for MysqlRealmPublisher {
    fn set_realm_population(&self, realm_id: u32, population: f32) -> Result<(), DbError> {
        self.db.set_realm_population(realm_id, population)
    }
}

/// A panicked blocking DB job reads as "no row" to callers,
/// matching how a dead C++ connection surfaces in auth (the
/// socket layer logs it). Kept narrow on purpose.
fn blocking_join_failed(_: tokio::task::JoinError) -> DbError {
    DbError::NoRow
}

fn main() -> ExitCode {
    let (config_path, stop_daemon) = match parse_args() {
        ArgOutcome::Run {
            config_path,
            stop_daemon,
        } => (config_path, stop_daemon),
        ArgOutcome::Exit(code) => return code,
    };

    let Ok(config) = Config::load_from_file(Path::new(&config_path)) else {
        println!("Could not find or parse configuration file {config_path}");
        return ExitCode::FAILURE;
    };
    if stop_daemon {
        return stop_via_pidfile(&config);
    }

    let logs_dir = config.string_default("LogsDir", "");
    let log = match Log::open(
        Path::new(&logs_dir),
        &config.string_default("LogFile.Basic", "Server.log"),
        config.bool_default("LogFile.TimeStamp", false),
        level_from_config(config.int_default("LogLevel.File", 2)),
    ) {
        Ok(log) => log,
        Err(err) => {
            println!("Could not open log file: {err}");
            return ExitCode::FAILURE;
        }
    };
    let console_level = level_from_config(config.int_default("LogLevel.Console", 2));
    let banner = |msg: &str| {
        log.out(Level::Minimal, msg);
        if Level::Minimal <= console_level {
            println!("{msg}");
        }
    };
    banner(&format!(
        "Core revision: {} [world-daemon]",
        mangos_build_info::full_version()
    ));
    banner("<Ctrl-C> to stop.\n");
    banner(&format!("Using configuration file {config_path}."));

    let log = Arc::new(log);

    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(err) => {
            log.out(Level::Error, &format!("Failed to build runtime: {err}"));
            return ExitCode::from(ERROR_EXIT_CODE);
        }
    };
    runtime.block_on(run_server(config, log))
}

/// One started database: its actor plus the log-facing name.
struct StartedDb {
    actor: DbActor,
}

/// Starts one database: parse the connection string, log it masked,
/// connect, run the migration gate. Missing migrations refuse boot;
/// extras warn.
fn start_db(
    config: &Config,
    log: &Log,
    name: &str,
    info_key: &str,
    db: MigrationDb,
) -> Result<StartedDb, ExitCode> {
    let dbstring = config.string_default(info_key, "");
    let Some(info) = ConnectionInfo::parse(&dbstring) else {
        log.out(
            Level::Error,
            &format!("Incorrectly formatted database connection string for database {name}"),
        );
        return Err(ExitCode::from(ERROR_EXIT_CODE));
    };
    log.out(
        Level::Minimal,
        &format!("{name} Database: {}", info.masked()),
    );
    let actor = match DbActor::spawn(&format!("{name}-db"), &info.mysql_url()) {
        Ok(actor) => actor,
        Err(e) => {
            log.out(
                Level::Error,
                &format!("Cannot connect to world database {name}: {e}"),
            );
            return Err(ExitCode::from(ERROR_EXIT_CODE));
        }
    };
    report_gate(
        log,
        actor.call(move |conn| check_required_migrations(conn, db)),
    )?;
    Ok(StartedDb { actor })
}

/// Reports a gate outcome; `Err` refuses boot.
fn report_gate(
    log: &Log,
    gate: Result<(String, mangos_db::migrations::GateOutcome), DbError>,
) -> Result<(), ExitCode> {
    match gate {
        Ok((db_name, outcome)) => {
            if !outcome.passes() {
                log.out(
                    Level::Minimal,
                    &format!("Database `{db_name}` is missing the following migrations:"),
                );
                for missing in &outcome.missing {
                    log.out(Level::Minimal, &format!("\t{missing}"));
                }
                return Err(ExitCode::from(ERROR_EXIT_CODE));
            }
            if !outcome.extra.is_empty() {
                log.out(
                    Level::Minimal,
                    &format!("WARNING! Database `{db_name}` has the following extra migrations:"),
                );
                for extra in &outcome.extra {
                    log.out(Level::Minimal, &format!("\t{extra}"));
                }
            }
            Ok(())
        }
        Err(e) => {
            log.out(Level::Error, &format!("Migration gate query failed: {e}"));
            Err(ExitCode::from(ERROR_EXIT_CODE))
        }
    }
}

/// `Master::StartDB` for the login database, returning the
/// world-auth handle so gate and auth share one actor.
fn start_login_db(config: &Config, log: &Log) -> Result<Arc<WorldAuthDb>, ExitCode> {
    let dbstring = config.string_default("LoginDatabase.Info", "");
    let Some(info) = ConnectionInfo::parse(&dbstring) else {
        log.out(
            Level::Error,
            "Incorrectly formatted database connection string for database Login",
        );
        return Err(ExitCode::from(ERROR_EXIT_CODE));
    };
    log.out(
        Level::Minimal,
        &format!("Login Database: {}", info.masked()),
    );
    let db = match WorldAuthDb::spawn(&info.mysql_url()) {
        Ok(db) => Arc::new(db),
        Err(e) => {
            log.out(
                Level::Error,
                &format!("Cannot connect to world database Login: {e}"),
            );
            return Err(ExitCode::from(ERROR_EXIT_CODE));
        }
    };
    report_gate(
        log,
        db.actor()
            .call(|conn| check_required_migrations(conn, MigrationDb::Logon)),
    )?;
    Ok(db)
}

/// `Master::StartDB` for the character database, returning
/// the typed handle so gate and queries share one actor.
fn start_character_db(config: &Config, log: &Log) -> Result<Arc<CharacterDb>, ExitCode> {
    let dbstring = config.string_default("CharacterDatabase.Info", "");
    let Some(info) = ConnectionInfo::parse(&dbstring) else {
        log.out(
            Level::Error,
            "Incorrectly formatted database connection string for database Character",
        );
        return Err(ExitCode::from(ERROR_EXIT_CODE));
    };
    log.out(
        Level::Minimal,
        &format!("Character Database: {}", info.masked()),
    );
    let db = match CharacterDb::spawn(&info.mysql_url()) {
        Ok(db) => Arc::new(db),
        Err(e) => {
            log.out(
                Level::Error,
                &format!("Cannot connect to world database Character: {e}"),
            );
            return Err(ExitCode::from(ERROR_EXIT_CODE));
        }
    };
    report_gate(
        log,
        db.actor()
            .call(|conn| check_required_migrations(conn, MigrationDb::Characters)),
    )?;
    Ok(db)
}

/// All four databases, held for the process lifetime.
struct Databases {
    world: Arc<StartedDb>,
    characters: Arc<CharacterDb>,
    login: Arc<WorldAuthDb>,
    _logs: StartedDb,
}

/// Starts all databases, including the unavoidable boot writes that clear
/// online accounts.
fn start_databases(config: &Config, log: &Log, realm_id: u32) -> Result<Databases, ExitCode> {
    if realm_id == 0 {
        log.out(Level::Error, "Realm ID not defined in configuration file");
        return Err(ExitCode::from(ERROR_EXIT_CODE));
    }
    let world = start_db(
        config,
        log,
        "World",
        "WorldDatabase.Info",
        MigrationDb::World,
    )?;
    let characters = start_character_db(config, log)?;
    let login = start_login_db(config, log)?;
    let logs = start_db(config, log, "Logs", "LogsDatabase.Info", MigrationDb::Logs)?;

    // Clear online accounts on boot (recorded boot writes).
    let cleared = login.actor().call(move |conn| {
        use mangos_db::DbError as E;
        conn.exec_drop(
            "UPDATE `account` SET `current_realm` = 0 WHERE `current_realm` = ?",
            (realm_id,),
        )
        .map_err(E::Driver)?;
        Ok(())
    });
    if let Err(e) = cleared {
        log.out(Level::Error, &format!("clearOnlineAccounts (login): {e}"));
        return Err(ExitCode::from(ERROR_EXIT_CODE));
    }
    let cleared = characters.actor().call(|conn| {
        use mangos_db::DbError as E;
        conn.query_drop("UPDATE `characters` SET `online` = 0 WHERE `online`<>0")
            .map_err(E::Driver)?;
        conn.query_drop("UPDATE `character_battleground_data` SET `instance_id` = 0")
            .map_err(E::Driver)?;
        Ok(())
    });
    if let Err(e) = cleared {
        log.out(
            Level::Error,
            &format!("clearOnlineAccounts (characters): {e}"),
        );
        return Err(ExitCode::from(ERROR_EXIT_CODE));
    }

    Ok(Databases {
        world: Arc::new(world),
        characters,
        login,
        _logs: logs,
    })
}

/// Initial world settings: start-area asset gate, `mangos_string` load
/// (empty aborts), `realmlist` publish, and the corpse cleanup. The
/// remaining loaders (spells, further DBC stores, template loads,
/// scripts) come later; that deferral is logged, never silent.
struct InitialWorldSettings {
    /// Extracted `.map` directory for ground heights.
    maps_dir: std::path::PathBuf,
    /// Extracted `mmaps` directory for navmesh paths.
    mmaps_dir: std::path::PathBuf,
    /// Extracted `vmaps` directory for collision.
    vmaps_dir: std::path::PathBuf,
    strings: MangosStrings,
    enum_stores: mangos_world_data::enum_stores::EnumStores,
    world_stores: Arc<WorldStores>,
    race_class_dbc: Arc<RaceClassDbc>,
    respawn_times: RespawnTimes,
    /// Boot-loaded groups.
    initial_groups: mangos_db::group::LoadedGroups,
    /// Boot-loaded guilds.
    initial_guilds: mangos_db::guild::LoadedGuilds,
    /// Boot-loaded petitions.
    initial_petitions: mangos_db::petition::LoadedPetitions,
    initial_tickets: mangos_db::ticket::LoadedTickets,
    /// Boot-loaded auctions.
    initial_auctions: mangos_db::auction::LoadedAuctions,
    /// Boot-built GM command table.
    initial_commands: mangosd::commands::CommandTable,
    initial_playerbots: Vec<mangos_db::playerbot::PlayerbotRow>,
    initial_guild_bots: mangos_db::guild_bots::LoadedGuildBots,
    /// Boot-loaded AH bot rows.
    initial_ah_bot: InitialAhBot,
    /// Boot-loaded instances + binds.
    initial_instances: mangos_db::instance::LoadedInstances,
    /// Boot-loaded world-DB saved variables (`variables` table — S14).
    initial_saved_vars: std::collections::HashMap<u32, u32>,
    /// Honor maintenance boot outcome.
    initial_honor: InitialHonor,
    shutdown_events: Vec<u16>,
}

/// Effective honor week window after boot maintenance.
#[derive(Clone, Copy, Default)]
struct InitialHonor {
    week_begin_day: u32,
    next_maintenance_day: u32,
}

fn load_initial_world_settings(
    config: &Config,
    server_config: &ServerConfig,
    databases: &Databases,
    log: &Log,
) -> Result<InitialWorldSettings, ExitCode> {
    let data_dir = DataDir::from_config(config);
    log.out(
        Level::Minimal,
        &format!("Using DataDir {}", data_dir.path().display()),
    );
    if let Err(failure) = check_start_area_assets(&data_dir) {
        log.out(Level::Error, &failure.to_string());
        log.out(
            Level::Error,
            &format!(
                "Correct *.map files not found in path '{}' or *.vmtree/*.vmtile files in '{}'. Please place *.map and vmap files in appropriate directories or correct the DataDir value in the mangosd.conf file.",
                data_dir.maps_dir().display(),
                data_dir.vmaps_dir().display()
            ),
        );
        return Err(ExitCode::from(ERROR_EXIT_CODE));
    }

    log.out(Level::Minimal, "Loading MaNGOS strings...");
    let strings = match databases.world.actor.call(load_mangos_strings) {
        Ok(strings) => strings,
        Err(e) => {
            log.out(Level::Error, &format!("Loading MaNGOS strings failed: {e}"));
            return Err(ExitCode::from(ERROR_EXIT_CODE));
        }
    };
    if strings.is_empty() {
        log.out(
            Level::Minimal,
            ">> Loaded 0 mangos strings. DB table `mangos_string` is empty. Cannot continue.",
        );
        return Err(ExitCode::from(ERROR_EXIT_CODE));
    }
    log.out(
        Level::Minimal,
        &format!(
            ">> Loaded {} MaNGOS strings from table mangos_string",
            strings.len()
        ),
    );

    // Publish realm type/zone; FFA_PVP is not sent to the realm list
    // under its custom id.
    let server_type = if server_config.game_type == 16 {
        1
    } else {
        server_config.game_type
    };
    let realm_id = server_config.realm_id;
    let realm_zone = server_config.realm_zone;
    let published = databases.login.actor().call(move |conn| {
        conn.exec_drop(
            "UPDATE `realmlist` SET `icon` = ?, `timezone` = ? WHERE `id` = ?",
            (server_type, realm_zone, realm_id),
        )
        .map_err(DbError::Driver)?;
        Ok(())
    });
    if let Err(e) = published {
        log.out(Level::Error, &format!("realmlist publish failed: {e}"));
        return Err(ExitCode::from(ERROR_EXIT_CODE));
    }

    // Remove bones and old corpses (older than 3 days).
    let cleaned = databases.characters.actor().call(|conn| {
        conn.exec_drop(
            "DELETE FROM `corpse` WHERE `corpse_type` = '0' OR `time` < (UNIX_TIMESTAMP() - ?)",
            (3 * 86_400_u32,),
        )
        .map_err(DbError::Driver)?;
        Ok(())
    });
    if let Err(e) = cleaned {
        log.out(Level::Error, &format!("corpse cleanup failed: {e}"));
        return Err(ExitCode::from(ERROR_EXIT_CODE));
    }

    let wow_patch = server_config.wow_patch;
    let enum_stores = match databases
        .world
        .actor
        .call(move |conn| mangos_world_data::enum_stores::load_enum_stores(conn, wow_patch))
    {
        Ok(stores) => stores,
        Err(e) => {
            log.out(Level::Error, &format!("enum store load failed: {e}"));
            return Err(ExitCode::from(ERROR_EXIT_CODE));
        }
    };
    log.out(
        Level::Minimal,
        &format!(
            ">> Loaded {} item definitions, {} creature templates (enum subset), {} player create infos",
            enum_stores.item_count(),
            enum_stores.creature_count(),
            enum_stores.player_info_count()
        ),
    );

    // Static stores: DBC subsets, templates, spawn/support stores, player
    // infos, persisted respawn times, and the spell store. Loader
    // diagnostics are counted and sampled, never silent; AI/script
    // stores remain later stages and are logged as deferred below.
    let phase4 = load_phase4_stores(server_config, databases, &data_dir, log)?;
    log.out(
        Level::Minimal,
        "AI/script stores load in a later stage; the simulated world runs without them by design",
    );
    sweep_old_mails(&databases.characters, log);
    Ok(InitialWorldSettings {
        maps_dir: data_dir.maps_dir(),
        mmaps_dir: data_dir.mmaps_dir(),
        vmaps_dir: data_dir.vmaps_dir(),
        strings,
        enum_stores,
        world_stores: Arc::clone(&phase4.0),
        race_class_dbc: phase4.1,
        respawn_times: phase4.2,
        initial_groups: load_initial_groups(&databases.characters, log),
        initial_guilds: load_initial_guilds(&databases.characters, config, log),
        initial_petitions: load_initial_petitions(&databases.characters, log),
        initial_tickets: load_initial_tickets(&databases.characters, log),
        initial_auctions: load_initial_auctions(&databases.characters, &phase4.0, log),
        initial_commands: load_initial_commands(databases, server_config, log),
        initial_playerbots: load_initial_playerbots(&databases.characters, server_config, log),
        initial_guild_bots: load_initial_guild_bots(&databases.characters, server_config, log),
        initial_ah_bot: load_initial_ah_bot(databases, server_config, log),
        initial_instances: load_initial_instances(&databases.characters, log),
        initial_saved_vars: load_initial_saved_vars(&databases.world, log),
        initial_honor: load_initial_honor(databases, server_config, log),
        // Game-event character-DB half: read active-at-shutdown, truncate.
        shutdown_events: match databases
            .characters
            .actor()
            .call(mangos_db::game_events::load_and_clear_status)
        {
            Ok(events) => events,
            Err(e) => {
                log.out(Level::Error, &format!("game_event_status load failed: {e}"));
                Vec::new()
            }
        },
    })
}

/// DBC display tables: display id -> (native scale,
/// collision height).
/// display id → (native scale, collision height,
/// `CreatureDisplayInfo.ModelId`).
type DisplayModelMap = std::collections::HashMap<u32, (f32, Option<f32>, u32)>;

/// The DBC half of the world stores.
struct DbcTables {
    race_class: RaceClassDbc,
    skills: mangos_world_data::skill_info::SkillDbc,
    chat_channels: mangos_world_data::chat_channels::ChatChannelDbc,
    auction_houses: mangos_world_data::auction_house::AuctionHouseDbc,
    locks: mangos_world_data::locks::LockStore,
    durability: mangos_world_data::durability::DurabilityTables,
    bank_bag_slot_prices: Vec<u32>,
    stable_slot_prices: Vec<u32>,
    display_scales: std::collections::HashMap<u32, f32>,
    display_model: DisplayModelMap,
    /// `SpellShapeshiftForm.dbc` form → `flags1`.
    shapeshift_forms: std::collections::HashMap<u32, u32>,
    /// `WorldSafeLocs.dbc` rows (id, map, x, y, z).
    safe_loc_rows: Vec<(u32, u32, f32, f32, f32)>,
    /// `SkillLineAbility.dbc` rows (trainer fit +
    /// spell-chain derivation).
    skill_line_abilities: Vec<mangos_spells::entry::SkillLineAbilityEntry>,
    /// Taxi DBC rows (nodes, paths, path vertices),
    /// assembled into the graph store once spells
    /// (send-taxi path set) are loaded.
    taxi_nodes: Vec<mangos_world_data::taxi::TaxiNode>,
    taxi_paths: Vec<mangos_world_data::taxi::TaxiPath>,
    taxi_path_nodes: Vec<mangos_world_data::taxi::TaxiPathNode>,
    /// `Talent.dbc` / `TalentTab.dbc` products.
    talents: std::collections::HashMap<u32, mangos_spells::entry::TalentEntry>,
    talent_tabs: std::collections::HashMap<u32, u32>,
    /// `WorldMapArea.dbc` extents (CP quest-pin conversion; empty
    /// when the file is absent — quest pins degrade to empty).
    world_map_areas: mangos_world_data::world_map_area::WorldMapAreas,
    /// `SpellIcon.dbc` texture paths (VS nameplate timers + CL cast
    /// bars; empty when the file is absent — icon-less records are
    /// skipped rather than guessed).
    spell_icons: mangos_world_data::spell_icons::SpellIcons,
    /// `WMOAreaTable.dbc` triple to area id (vmap WMO area-flag
    /// overrides; empty when the file is absent — the grid area
    /// flag stands rather than guessed).
    wmo_areas: mangos_world_data::wmo_area::WmoAreaStore,
    /// `ItemSet.dbc` threshold rows (required table).
    item_sets: mangos_world_data::item_set::ItemSets,
    /// `SpellItemEnchantment.dbc` effect rows (required table).
    item_enchantments: mangos_world_data::item_enchantment::ItemEnchantments,
}

#[allow(clippy::too_many_lines)] // flat per-store DBC assembly, one block per table
fn read_dbc_tables(data_dir: &DataDir, log: &Log) -> Result<DbcTables, ExitCode> {
    use mangos_dbc::{DbcFile, FieldValue, formats};
    use mangos_entities::unit::check_valid_scale;
    use mangos_world_data::player_info::RaceDbc;
    use std::collections::HashMap;

    fn uint(row: &[FieldValue], idx: usize) -> u32 {
        match row.get(idx) {
            Some(FieldValue::UInt(v)) => *v,
            _ => 0,
        }
    }
    fn float(row: &[FieldValue], idx: usize) -> f32 {
        match row.get(idx) {
            Some(FieldValue::Float(v)) => *v,
            _ => 0.0,
        }
    }
    let dbc_dir = data_dir.dbc_dir().join("dbc");
    let read_store = |def: formats::StoreDef| -> Result<Vec<Vec<FieldValue>>, ExitCode> {
        let path = dbc_dir.join(def.file);
        let bytes = std::fs::read(&path).map_err(|e| {
            log.out(
                Level::Error,
                &format!("cannot read {}: {e}", path.display()),
            );
            ExitCode::from(ERROR_EXIT_CODE)
        })?;
        let store = DbcFile::parse(&bytes, def.fmt)
            .and_then(|f| f.produce(def.fmt))
            .map_err(|e| {
                log.out(Level::Error, &format!("{}: {e}", path.display()));
                ExitCode::from(ERROR_EXIT_CODE)
            })?;
        Ok(store.rows().to_vec())
    };

    let mut race_class = RaceClassDbc::default();
    for row in read_store(formats::CHR_RACES)? {
        race_class.race_flags.insert(uint(&row, 0), uint(&row, 1));
        race_class
            .starting_taxi_mask
            .insert(uint(&row, 0), uint(&row, 10));
        race_class.races.insert(
            uint(&row, 0),
            RaceDbc {
                faction_id: uint(&row, 2),
                model_m: uint(&row, 3),
                model_f: uint(&row, 4),
                team_id: uint(&row, 5),
                res_sickness_spell_id: uint(&row, 9),
            },
        );
    }
    for row in read_store(formats::CHR_CLASSES)? {
        race_class.classes.insert(uint(&row, 0));
        race_class.class_power.insert(uint(&row, 0), uint(&row, 1));
    }
    let skill_dbc = read_skill_dbc(&read_store, uint)?;
    // Produced fields of `niiiiiiiiiiiiii`: raw DBC
    // fields 0..14 in order.
    // Taxi DBCs. Produced fields: nodes `nifff...xii`
    // -> 0 id, 1 map, 2-4 xyz, 5-12 names, 13/14
    // mounts; paths `niii` -> id/from/to/price; path
    // nodes `diiifffii` -> 0 path, 1 index, 2 map,
    // 3-5 xyz, 6 flags, 7 delay.
    // Talent DBCs. Produced fields: talents
    // `niiiiiiiixxxxixxixxxi` -> 0 id, 1 tab, 2 row,
    // 3 col, 4-8 rank spells, 9 depends-on talent,
    // 10 rank, 11 spell; tabs `nxxxxxxxxxxxiix`
    // -> 0 id, 1 class mask, 2 page (unused here).
    let talents: std::collections::HashMap<u32, mangos_spells::entry::TalentEntry> =
        read_store(formats::TALENT)?
            .iter()
            .map(|row| {
                let entry = mangos_spells::entry::TalentEntry {
                    id: uint(row, 0),
                    tab: uint(row, 1),
                    row: uint(row, 2),
                    col: uint(row, 3),
                    rank_spells: [
                        uint(row, 4),
                        uint(row, 5),
                        uint(row, 6),
                        uint(row, 7),
                        uint(row, 8),
                    ],
                    depends_on: uint(row, 9),
                    depends_on_rank: uint(row, 10),
                    depends_on_spell: uint(row, 11),
                };
                (entry.id, entry)
            })
            .collect();
    let talent_tabs: std::collections::HashMap<u32, u32> = read_store(formats::TALENT_TAB)?
        .iter()
        .map(|row| (uint(row, 0), uint(row, 1)))
        .collect();
    let taxi_nodes = read_store(formats::TAXI_NODES)?
        .iter()
        .map(|row| mangos_world_data::taxi::TaxiNode {
            id: uint(row, 0),
            map_id: uint(row, 1),
            x: float(row, 2),
            y: float(row, 3),
            z: float(row, 4),
            mount_creature_id: [uint(row, 13), uint(row, 14)],
        })
        .collect();
    let taxi_paths = read_store(formats::TAXI_PATH)?
        .iter()
        .map(|row| mangos_world_data::taxi::TaxiPath {
            id: uint(row, 0),
            from: uint(row, 1),
            to: uint(row, 2),
            price: uint(row, 3),
        })
        .collect();
    let taxi_path_nodes = read_store(formats::TAXI_PATH_NODE)?
        .iter()
        .map(|row| mangos_world_data::taxi::TaxiPathNode {
            path: uint(row, 0),
            index: uint(row, 1),
            map_id: uint(row, 2),
            x: float(row, 3),
            y: float(row, 4),
            z: float(row, 5),
            action_flag: uint(row, 6),
            delay: uint(row, 7),
        })
        .collect();
    let skill_line_abilities = read_store(formats::SKILL_LINE_ABILITY)?
        .iter()
        .map(|row| mangos_spells::entry::SkillLineAbilityEntry {
            id: uint(row, 0),
            skill_id: uint(row, 1),
            spell_id: uint(row, 2),
            race_mask: uint(row, 3),
            class_mask: uint(row, 4),
            req_skill_value: uint(row, 7),
            forward_spell_id: uint(row, 8),
            learn_on_get_skill: uint(row, 9),
            max_value: uint(row, 10),
            min_value: uint(row, 11),
            req_train_points: uint(row, 14),
        })
        .collect();
    let chat_channels = read_chat_channel_dbc(&read_store, uint)?;
    let auction_houses = read_auction_house_dbc(&read_store, uint)?;
    let locks = read_lock_dbc(&read_store)?;
    let durability = read_durability_dbc(&read_store, uint, float)?;
    let bank_bag_slot_prices = {
        let mut prices: Vec<u32> = Vec::new();
        for row in &read_store(mangos_dbc::formats::BANK_BAG_SLOT_PRICES)? {
            let (slot, price) = (uint(row, 0) as usize, uint(row, 1));
            if slot >= prices.len() {
                prices.resize(slot + 1, 0);
            }
            prices[slot] = price;
        }
        prices
    };
    let stable_slot_prices = {
        let mut prices: Vec<u32> = Vec::new();
        for row in &read_store(mangos_dbc::formats::STABLE_SLOT_PRICES)? {
            let (slot, price) = (uint(row, 0) as usize, uint(row, 1));
            if slot >= prices.len() {
                prices.resize(slot + 1, 0);
            }
            prices[slot] = price;
        }
        prices
    };
    let mut model_scale: HashMap<u32, (f32, Option<f32>)> = HashMap::new();
    for row in read_store(formats::CREATURE_MODEL_DATA)? {
        model_scale.insert(uint(&row, 0), (float(&row, 3), Some(float(&row, 4))));
    }
    let mut display_scales: HashMap<u32, f32> = HashMap::new();
    let mut display_model: DisplayModelMap = HashMap::new();
    for row in read_store(formats::CREATURE_DISPLAY_INFO)? {
        let (display_id, model_id, scale) = (uint(&row, 0), uint(&row, 1), float(&row, 3));
        match model_scale.get(&model_id) {
            Some((ms, collision)) => {
                display_scales.insert(display_id, check_valid_scale(ms * scale));
                let native = check_valid_scale(ms * scale);
                let collision = collision.map(|h| if *ms == 0.0 { h } else { h / ms });
                display_model.insert(display_id, (native, collision, model_id));
            }
            None => {
                display_scales.insert(display_id, check_valid_scale(scale));
            }
        }
    }
    // Produced fields of `nxssssssssxiix`: 0 = form id, 9 = flags1.
    let mut shapeshift_forms: HashMap<u32, u32> = HashMap::new();
    for row in read_store(formats::SPELL_SHAPESHIFT_FORM)? {
        shapeshift_forms.insert(uint(&row, 0), uint(&row, 9));
    }
    // Produced fields of `nifffxxxxxxxxx`: 0 = id, 1 = map, 2-4 = xyz.
    let safe_loc_rows = read_store(formats::WORLD_SAFE_LOCS)?
        .iter()
        .map(|row| {
            (
                uint(row, 0),
                uint(row, 1),
                float(row, 2),
                float(row, 3),
                float(row, 4),
            )
        })
        .collect();
    // Produced fields of `xinxffff`: 0 = map, 1 = area (index),
    // 2-5 = locLeft/locRight/locTop/locBottom. An absent file is a
    // warning, not a boot error: quest pins degrade to empty rather
    // than guessing, and everything else ignores this table. A
    // present-but-unparsable file stays a boot error like the rest.
    // Produced fields of `ns`: 0 = icon id, 1 = texture path. An
    // absent file is a warning, not a boot error: VS skips icon-less
    // records rather than guessing, and everything else ignores this
    // table. A present-but-unparsable file stays a boot error like
    // the rest.
    let spell_icons = if dbc_dir.join(formats::SPELL_ICON.file).exists() {
        mangos_world_data::spell_icons::SpellIcons::from_entries(
            read_store(formats::SPELL_ICON)?.iter().map(|row| {
                (
                    uint(row, 0),
                    match row.get(1) {
                        Some(mangos_dbc::FieldValue::Text(s)) => s.clone(),
                        _ => String::new(),
                    },
                )
            }),
        )
    } else {
        log.out(
            Level::Basic,
            "SpellIcon.dbc absent: nameplate debuff timers (VS) will skip icon-less records",
        );
        mangos_world_data::spell_icons::SpellIcons::default()
    };
    // Produced fields of `niiixxxxxiixxxxxxxxx`: 0 id, 1 root
    // (`m_WMOID`), 2 adt (`m_NameSetID`), 3 group
    // (`m_WMOGroupID`), 4 flags, 5 area (`m_AreaTableID`).
    // Triple ids stay signed (`as i32`), matching the C++
    // `int32` columns. An absent file is a warning, not a boot
    // error: area flags fall back to the grid flag rather than
    // guessing. A present-but-unparsable file stays a boot
    // error like the rest.
    // DBC int32 columns read as u32 bits, like the file's other signed words.
    #[allow(clippy::cast_possible_wrap)]
    let wmo_areas = if dbc_dir.join(formats::WMO_AREA_TABLE.file).exists() {
        mangos_world_data::wmo_area::WmoAreaStore::from_entries(
            read_store(formats::WMO_AREA_TABLE)?
                .iter()
                .map(|row| mangos_world_data::wmo_area::WmoAreaEntry {
                    root_id: uint(row, 1) as i32,
                    adt_id: uint(row, 2) as i32,
                    group_id: uint(row, 3) as i32,
                    area_id: uint(row, 5),
                })
                .collect(),
        )
    } else {
        log.out(
            Level::Basic,
            "WMOAreaTable.dbc absent: vmap WMO area-flag overrides will fall back to grid flags",
        );
        mangos_world_data::wmo_area::WmoAreaStore::default()
    };
    let world_map_areas = if dbc_dir.join(formats::WORLD_MAP_AREA.file).exists() {
        mangos_world_data::world_map_area::WorldMapAreas::from_entries(
            read_store(formats::WORLD_MAP_AREA)?.iter().map(|row| {
                (
                    uint(row, 1),
                    uint(row, 0),
                    float(row, 2),
                    float(row, 3),
                    float(row, 4),
                    float(row, 5),
                )
            }),
        )
    } else {
        log.out(
            Level::Basic,
            "WorldMapArea.dbc absent: quest pins (CP/QZ/QM) will answer empty",
        );
        mangos_world_data::world_map_area::WorldMapAreas::default()
    };
    // `ItemSet.dbc` threshold rows. The set id is a `d`
    // column, which `produce` skips, so this load reads raw
    // record fields instead of produced rows: 0 id, 27-34
    // `m_setSpellID[8]`, 35-42 `m_setThreshold[8]`, 43
    // `m_requiredSkill`, 44 `m_requiredSkillRank`
    // (`DBCStructure.h:430-442`). Required table: an absent
    // or unparsable file is a boot error like the rest —
    // silent sets would drop every tier bonus.
    let item_sets = {
        let path = dbc_dir.join(formats::ITEM_SET.file);
        let bytes = std::fs::read(&path).map_err(|e| {
            log.out(
                Level::Error,
                &format!("cannot read {}: {e}", path.display()),
            );
            ExitCode::from(ERROR_EXIT_CODE)
        })?;
        let file = DbcFile::parse(&bytes, formats::ITEM_SET.fmt).map_err(|e| {
            log.out(Level::Error, &format!("{}: {e}", path.display()));
            ExitCode::from(ERROR_EXIT_CODE)
        })?;
        let store = file.produce(formats::ITEM_SET.fmt).map_err(|e| {
            log.out(Level::Error, &format!("{}: {e}", path.display()));
            ExitCode::from(ERROR_EXIT_CODE)
        })?;
        let mut entries = Vec::with_capacity(store.rows().len());
        for (index, _) in store.rows().iter().enumerate() {
            let id = index as u32;
            let Some(record) = file.record(id) else {
                continue;
            };
            let mut spells = [0u32; 8];
            let mut thresholds = [0u32; 8];
            for x in 0..8 {
                spells[x] = record.u32(27 + x).unwrap_or(0);
                thresholds[x] = record.u32(35 + x).unwrap_or(0);
            }
            entries.push(mangos_world_data::item_set::ItemSetEntry {
                id: record.u32(0).unwrap_or(0),
                spells,
                thresholds,
                required_skill: record.u32(43).unwrap_or(0),
                required_skill_rank: record.u32(44).unwrap_or(0),
            });
        }
        mangos_world_data::item_set::ItemSets::from_entries(entries)
    };
    // `SpellItemEnchantment.dbc` effect rows. This load reads raw
    // record fields instead of produced rows: 0 id, 1-3
    // `m_effect[3]`, 4-6 `m_effectPointsMin[3]`, 10-12
    // `m_effectArg[3]`, 23 `m_flags` (slot;
    // `DBCStructure.h:631-642`; the `m_effectPointsMax[3]`
    // columns 7-9 are unused in the oracle and skipped).
    // Required table: an absent or unparsable file is a boot
    // error like the rest — silent enchants would drop every
    // enchant bonus.
    let item_enchantments = {
        let path = dbc_dir.join(formats::SPELL_ITEM_ENCHANTMENT.file);
        let bytes = std::fs::read(&path).map_err(|e| {
            log.out(
                Level::Error,
                &format!("cannot read {}: {e}", path.display()),
            );
            ExitCode::from(ERROR_EXIT_CODE)
        })?;
        let file = DbcFile::parse(&bytes, formats::SPELL_ITEM_ENCHANTMENT.fmt).map_err(|e| {
            log.out(Level::Error, &format!("{}: {e}", path.display()));
            ExitCode::from(ERROR_EXIT_CODE)
        })?;
        let store = file
            .produce(formats::SPELL_ITEM_ENCHANTMENT.fmt)
            .map_err(|e| {
                log.out(Level::Error, &format!("{}: {e}", path.display()));
                ExitCode::from(ERROR_EXIT_CODE)
            })?;
        let mut entries = Vec::with_capacity(store.rows().len());
        for (index, _) in store.rows().iter().enumerate() {
            let id = index as u32;
            let Some(record) = file.record(id) else {
                continue;
            };
            let mut effects =
                [mangos_world_data::item_enchantment::ItemEnchantmentEffect::default(); 3];
            for (x, slot) in effects.iter_mut().enumerate() {
                *slot = mangos_world_data::item_enchantment::ItemEnchantmentEffect {
                    effect_type: record.u32(1 + x).unwrap_or(0),
                    amount: record.u32(4 + x).unwrap_or(0),
                    spell_id: record.u32(10 + x).unwrap_or(0),
                };
            }
            entries.push(mangos_world_data::item_enchantment::ItemEnchantmentEntry {
                id: record.u32(0).unwrap_or(0),
                effects,
                slot: record.u32(23).unwrap_or(0),
            });
        }
        mangos_world_data::item_enchantment::ItemEnchantments::from_entries(entries)
    };
    Ok(DbcTables {
        race_class,
        skills: skill_dbc,
        chat_channels,
        auction_houses,
        world_map_areas,
        wmo_areas,
        spell_icons,
        item_sets,
        item_enchantments,
        locks,
        durability,
        bank_bag_slot_prices,
        stable_slot_prices,
        display_scales,
        display_model,
        shapeshift_forms,
        safe_loc_rows,
        skill_line_abilities,
        taxi_nodes,
        taxi_paths,
        taxi_path_nodes,
        talents,
        talent_tabs,
    })
}

/// Skill tables for player skills: `SkillLine` categories,
/// `SkillRaceClassInfo` rows (produced fields 0-5 of fmt `diiiiiix`),
/// and the `SkillTiers` id set.
fn read_skill_dbc(
    read_store: &impl Fn(
        mangos_dbc::formats::StoreDef,
    ) -> Result<Vec<Vec<mangos_dbc::FieldValue>>, ExitCode>,
    uint: impl Fn(&[mangos_dbc::FieldValue], usize) -> u32,
) -> Result<mangos_world_data::skill_info::SkillDbc, ExitCode> {
    use mangos_dbc::formats;
    use mangos_world_data::skill_info::{RaceClassSkill, SkillDbc};
    let mut skill_dbc = SkillDbc::default();
    for row in read_store(formats::SKILL_LINE)? {
        #[allow(clippy::cast_possible_wrap)]
        let category = uint(&row, 1) as i32;
        skill_dbc.categories.insert(uint(&row, 0), category);
    }
    for row in read_store(formats::SKILL_RACE_CLASS_INFO)? {
        skill_dbc.race_class.push(RaceClassSkill {
            skill_id: uint(&row, 0),
            race_mask: uint(&row, 1),
            class_mask: uint(&row, 2),
            flags: uint(&row, 3),
            req_level: uint(&row, 4),
            skill_tier_id: uint(&row, 5),
        });
    }
    for row in read_store(formats::SKILL_TIERS)? {
        skill_dbc.tiers.insert(uint(&row, 0));
    }
    Ok(skill_dbc)
}

/// Built-in chat channels: produced fields of fmt
/// `nixssssssssxxxxxxxxxx` are the id, flags, then the eight locale
/// patterns.
fn read_chat_channel_dbc(
    read_store: &impl Fn(
        mangos_dbc::formats::StoreDef,
    ) -> Result<Vec<Vec<mangos_dbc::FieldValue>>, ExitCode>,
    uint: impl Fn(&[mangos_dbc::FieldValue], usize) -> u32,
) -> Result<mangos_world_data::chat_channels::ChatChannelDbc, ExitCode> {
    use mangos_dbc::{FieldValue, formats};
    let mut chat_channels = mangos_world_data::chat_channels::ChatChannelDbc::default();
    for row in read_store(formats::CHAT_CHANNELS)? {
        let patterns = (2..10)
            .map(|idx| match row.get(idx) {
                Some(FieldValue::Text(s)) => s.clone(),
                _ => String::new(),
            })
            .collect();
        chat_channels
            .entries
            .push(mangos_world_data::chat_channels::ChatChannelEntry {
                channel_id: uint(&row, 0),
                flags: uint(&row, 1),
                patterns,
            });
    }
    Ok(chat_channels)
}

/// `Lock.dbc` (chest lock gates): produced fields
/// of fmt `niiiiiiiiiiiiiiiiiiiiiiiixxxxxxxx` are
/// id + 8 `Type` + 8 `Index` + 8 `Skill` (the 8
/// trailing `Action` words are skipped by the
/// producer).
fn read_lock_dbc(
    read_store: &impl Fn(
        mangos_dbc::formats::StoreDef,
    ) -> Result<Vec<Vec<mangos_dbc::FieldValue>>, ExitCode>,
) -> Result<mangos_world_data::locks::LockStore, ExitCode> {
    use mangos_dbc::formats;
    use mangos_world_data::locks::{LockEntry, LockStore};
    let mut entries = Vec::new();
    for row in read_store(formats::LOCK)? {
        let words: Vec<u32> = row
            .iter()
            .map(|field| match field {
                mangos_dbc::FieldValue::UInt(v) => *v,
                _ => 0,
            })
            .collect();
        entries.push(LockEntry::from_produced_row(&words));
    }
    Ok(LockStore::from_entries(entries))
}

/// Auction houses: produced fields of fmt `niiixxxxxxxxx` are house id,
/// faction, deposit percent, cut percent.
fn read_auction_house_dbc(
    read_store: &impl Fn(
        mangos_dbc::formats::StoreDef,
    ) -> Result<Vec<Vec<mangos_dbc::FieldValue>>, ExitCode>,
    uint: impl Fn(&[mangos_dbc::FieldValue], usize) -> u32,
) -> Result<mangos_world_data::auction_house::AuctionHouseDbc, ExitCode> {
    use mangos_dbc::formats;
    let entries = read_store(formats::AUCTION_HOUSE)?
        .iter()
        .map(|row| mangos_world_data::auction_house::AuctionHouseEntry {
            house_id: uint(row, 0),
            faction: uint(row, 1),
            deposit_percent: uint(row, 2),
            cut_percent: uint(row, 3),
        })
        .collect();
    Ok(mangos_world_data::auction_house::AuctionHouseDbc::from_entries(entries))
}

/// Durability repair tables: `DurabilityCosts.dbc` (level + 29
/// multipliers) and `DurabilityQuality.dbc` (id + quality mod).
fn read_durability_dbc(
    read_store: &impl Fn(
        mangos_dbc::formats::StoreDef,
    ) -> Result<Vec<Vec<mangos_dbc::FieldValue>>, ExitCode>,
    uint: impl Fn(&[mangos_dbc::FieldValue], usize) -> u32,
    float: impl Fn(&[mangos_dbc::FieldValue], usize) -> f32,
) -> Result<mangos_world_data::durability::DurabilityTables, ExitCode> {
    use mangos_dbc::formats;
    use mangos_world_data::durability::{DurabilityCostEntry, DurabilityTables};
    let costs = read_store(formats::DURABILITY_COSTS)?
        .iter()
        .map(|row| {
            let mut multipliers = [0u32; 29];
            for (i, m) in multipliers.iter_mut().enumerate() {
                *m = uint(row, i + 1);
            }
            DurabilityCostEntry {
                item_level: uint(row, 0),
                multipliers,
            }
        })
        .collect();
    let quality = read_store(formats::DURABILITY_QUALITY)?
        .iter()
        .map(|row| (uint(row, 0), float(row, 1)))
        .collect();
    Ok(DurabilityTables::from_entries(costs, quality))
}

/// The world-DB half of the static stores (one actor call).
#[allow(clippy::type_complexity)]
#[allow(clippy::too_many_lines)]
fn load_world_db_stores(
    databases: &Databases,
    wow_patch: u32,
    reset_rate: f32,
) -> Result<
    (
        mangos_world_data::creature_template::CreatureTemplates,
        mangos_world_data::gameobject_template::GameObjectTemplates,
        mangos_world_data::spawns::SpawnData,
        mangos_world_data::spawn_support::CreatureAddons,
        mangos_world_data::spawn_support::EquipmentTemplates,
        mangos_world_data::spawn_support::ClassLevelStats,
        mangos_world_data::spawn_support::DisplayInfoAddons,
        mangos_world_data::item_prototype::ItemPrototypesLite,
        mangos_world_data::reputations::FactionStore,
        mangos_world_data::reputations::ReputationKillStores,
        mangos_world_data::areas::AreaStore,
        mangos_world_data::exploration::ExplorationBaseXp,
        mangos_world_data::map_template::MapStore,
        mangos_world_data::area_trigger::AreaTriggerStore,
        mangos_world_data::weather::WeatherChanceStore,
        mangos_world_data::waypoints::WaypointStore,
        std::collections::HashMap<u32, mangos_spells::SpellEntry>,
        mangos_world_data::spell_target_position::SpellTargetPositions,
        mangos_world_data::spell_script_target::SpellScriptTargets,
        mangos_world_data::creature_spells::CreatureSpellsMap,
        mangos_scripts_engine::ScriptStores,
        mangos_world_data::quest_template::QuestTemplatesLite,
        mangos_world_data::quest_template::QuestTemplates,
        mangos_world_data::quest_template::QuestRelations,
        mangos_world_data::gossip_menus::GossipStores,
        std::collections::HashSet<u32>,
        mangos_world_data::pet_data::PetStores,
        std::collections::HashSet<u32>,
        Vec<(&'static str, mangos_world_data::load_report::LoadReport)>,
    ),
    DbError,
> {
    use mangos_world_data::area_trigger::load_area_triggers;
    use mangos_world_data::areas::load_areas;
    use mangos_world_data::creature_spells::load_creature_spells;
    use mangos_world_data::creature_template::{TemplateValidation, load_creature_templates};
    use mangos_world_data::gameobject_template::{GameObjectValidation, load_gameobject_templates};
    use mangos_world_data::gossip_menus::load_gossip_stores;
    use mangos_world_data::item_prototype::load_item_prototypes_lite;
    use mangos_world_data::load_report::LoadReport;
    use mangos_world_data::map_template::load_map_templates;
    use mangos_world_data::quest_template::{
        load_quest_relations, load_quest_templates, load_quest_templates_lite, load_tavern_triggers,
    };
    use mangos_world_data::reputations::load_factions;
    use mangos_world_data::script_engine::load_script_stores;
    use mangos_world_data::spawn_support::{
        load_class_level_stats, load_creature_addons, load_display_info_addons,
        load_equipment_templates,
    };
    use mangos_world_data::spawns::{SpawnData, load_map_ids};
    use mangos_world_data::spell_template::load_spell_templates;
    use mangos_world_data::waypoints::load_waypoints;
    use mangos_world_data::weather::load_weather_chances;

    databases.world.actor.call(move |conn| {
        let (creature_templates, r) =
            load_creature_templates(conn, wow_patch, &TemplateValidation::default())?;
        let reports = [("creature_template", r)];
        let (gameobject_templates, r2) =
            load_gameobject_templates(conn, wow_patch, &GameObjectValidation::default())?;
        let map_ids = load_map_ids(conn)?;
        let mut spawns = SpawnData::new();
        let r3 =
            spawns.load_creatures(conn, wow_patch, &creature_templates, Some(&map_ids), false)?;
        // Creature-group rows for the S17 formation store (spawn-time
        // creation attaches them per spawn; `CreatureGroupsManager::Load`).
        let r_groups = spawns.load_creature_groups(conn)?;
        let r4 = spawns.load_gameobjects(
            conn,
            wow_patch,
            &gameobject_templates,
            Some(&map_ids),
            None,
            false,
        )?;
        let (creature_addons, r5) = load_creature_addons(conn, wow_patch, None, None, None)?;
        let items = load_item_prototypes_lite(conn, wow_patch)?;
        let factions = load_factions(conn)?;
        // Reputation-gain stores (after creature templates + factions for
        // validation).
        let mut r_rep = LoadReport::default();
        let reputation_kills = mangos_world_data::reputations::load_reputation_kill_stores(
            conn,
            wow_patch,
            &creature_templates,
            &factions,
            &mut r_rep,
        )?;
        let areas = load_areas(conn, wow_patch)?;
        let exploration_base_xp = mangos_world_data::exploration::load_exploration_base_xp(conn)?;
        let maps = load_map_templates(conn, wow_patch, reset_rate)?;
        let area_triggers = load_area_triggers(conn, wow_patch, &|m| maps.known(m))?;
        let quests = load_quest_templates_lite(conn)?;
        let quest_templates = load_quest_templates(conn, wow_patch)?;
        let quest_relations = load_quest_relations(conn)?;
        let gossip = load_gossip_stores(conn)?;
        let tavern_triggers = load_tavern_triggers(conn)?;
        let weather_chances = load_weather_chances(conn)?;
        let inv_types = items.inventory_types();
        let (equipment, r6) = load_equipment_templates(conn, wow_patch, Some(&inv_types))?;
        let (cls, r7) = load_class_level_stats(conn)?;
        let (display_addons, r8) = load_display_info_addons(conn, 5875, None, None)?;
        let mut r9 = LoadReport::default();
        let waypoints = load_waypoints(conn, &mut r9)?;
        let mut r10 = LoadReport::default();
        let spell_entries = load_spell_templates(conn, 5875, &mut r10)?;
        let spell_id_set: std::collections::HashSet<u32> = spell_entries.keys().copied().collect();
        let spell_target_positions =
            mangos_world_data::spell_target_position::load_spell_target_positions(
                conn,
                5875,
                &|m| maps.known(m),
                &|spell_id| {
                    spell_entries.get(&spell_id).is_some_and(|entry| {
                        entry
                            .effects
                            .iter()
                            .any(|eff| eff.implicit_target_a == 17 || eff.implicit_target_b == 17)
                    })
                },
            )?;
        let mut r11 = LoadReport::default();
        let creature_spells = load_creature_spells(conn, &spell_id_set, &mut r11)?;
        let template_ids: std::collections::HashSet<u32> =
            creature_templates.iter().map(|(id, _)| *id).collect();
        let mut r13 = LoadReport::default();
        let pet_stores = mangos_world_data::pet_data::load_pet_stores(
            conn,
            &template_ids,
            &|entry| {
                creature_templates
                    .get(entry)
                    .map_or(0, |t| t.pet_spell_list_id)
            },
            &spell_id_set,
            wow_patch,
            60,
            &mut r13,
        )?;
        let mut r12 = LoadReport::default();
        let script_stores = load_script_stores(conn, &template_ids, &mut r12)?;
        // `spell_script_target` bounds (JEF-25): needs the
        // spell entries (script-target gate), the script
        // conditions, and both template tables, so it
        // loads after all four.
        let condition_ids: std::collections::HashSet<u32> =
            script_stores.conditions.keys().copied().collect();
        let gameobject_template_ids: std::collections::HashSet<u32> =
            gameobject_templates.iter().map(|(id, _)| *id).collect();
        let mut r_script_targets = LoadReport::default();
        let spell_script_targets =
            mangos_world_data::spell_script_target::load_spell_script_targets(
                conn,
                5875,
                &spell_entries,
                &condition_ids,
                &template_ids,
                &gameobject_template_ids,
                &mut r_script_targets,
            )?;
        let mut reports_all: Vec<(&str, LoadReport)> = reports.into_iter().collect();
        reports_all.extend([
            ("gameobject_template", r2),
            ("creature spawns", r3),
            ("creature groups", r_groups),
            ("gameobject spawns", r4),
            ("creature_addon", r5),
            ("creature_equip_template", r6),
            ("creature_classlevelstats", r7),
            ("display_info_addon", r8),
            ("creature_movement", r9),
            ("spell_template", r10),
            ("creature_spells", r11),
            ("script engine", r12),
            ("pet stores", r13),
            ("reputation kill stores", r_rep),
            ("spell_script_target", r_script_targets),
        ]);
        Ok((
            creature_templates,
            gameobject_templates,
            spawns,
            creature_addons,
            equipment,
            cls,
            display_addons,
            items,
            factions,
            reputation_kills,
            areas,
            exploration_base_xp,
            maps,
            area_triggers,
            weather_chances,
            waypoints,
            spell_entries,
            spell_target_positions,
            spell_script_targets,
            creature_spells,
            script_stores,
            quests,
            quest_templates,
            quest_relations,
            gossip,
            tavern_triggers,
            pet_stores,
            map_ids,
            reports_all,
        ))
    })
}

/// Expired-row cleanup (write register) + respawn load.
fn load_persisted_respawns(
    databases: &Databases,
    stores: &WorldStores,
    map_ids: std::collections::HashSet<u32>,
    log: &Log,
) -> Result<RespawnTimes, ExitCode> {
    use mangos_world_data::spawn_support::load_respawn_times;
    use std::collections::HashMap;

    // Expired respawn cleanup (write register) then load.
    let cleaned = databases.characters.actor().call(|conn| {
        conn.query_drop(
            "DELETE FROM `creature_respawn` WHERE `respawn_time` <= UNIX_TIMESTAMP(NOW())",
        )
        .map_err(DbError::Driver)?;
        conn.query_drop(
            "DELETE FROM `gameobject_respawn` WHERE `respawn_time` <= UNIX_TIMESTAMP(NOW())",
        )
        .map_err(DbError::Driver)?;
        Ok(())
    });
    if let Err(e) = cleaned {
        log.out(Level::Error, &format!("respawn cleanup failed: {e}"));
        return Err(ExitCode::from(ERROR_EXIT_CODE));
    }
    let creature_maps: HashMap<u32, u32> = stores
        .spawns
        .creatures()
        .map(|(g, s)| (*g, u32::from(s.position.map_id)))
        .collect();
    let go_maps: HashMap<u32, u32> = stores
        .spawns
        .gameobjects()
        .map(|(g, s)| (*g, u32::from(s.position.map_id)))
        .collect();
    let now_unix = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let respawn_times =
        match databases.characters.actor().call(move |conn| {
            load_respawn_times(conn, now_unix, &creature_maps, &go_maps, &map_ids)
        }) {
            Ok(times) => times,
            Err(e) => {
                log.out(Level::Error, &format!("respawn time load failed: {e}"));
                return Err(ExitCode::from(ERROR_EXIT_CODE));
            }
        };
    log.out(
        Level::Minimal,
        &format!(
            ">> Loaded {} creature and {} gameobject respawn times",
            respawn_times.creature_len(),
            respawn_times.gameobject_len()
        ),
    );
    Ok(respawn_times)
}
/// Static stores: the DBC subsets the aggregates consume, the world-DB
/// template/spawn/support loaders, and persisted respawn times. The
/// expired-respawn DELETEs run before the load.
fn log_loaded_counts(
    log: &Log,
    creature_templates: &mangos_world_data::creature_template::CreatureTemplates,
    gameobject_templates: &mangos_world_data::gameobject_template::GameObjectTemplates,
    spawns: &mangos_world_data::spawns::SpawnData,
    waypoints: &mangos_world_data::waypoints::WaypointStore,
    maps: &mangos_world_data::map_template::MapStore,
    area_triggers: &mangos_world_data::area_trigger::AreaTriggerStore,
) {
    log.out(
        Level::Minimal,
        &format!(
            ">> Loaded {} map templates, {} area triggers, {} area trigger teleport definitions",
            maps.len(),
            area_triggers.trigger_count(),
            area_triggers.teleport_count()
        ),
    );
    log.out(
        Level::Minimal,
        &format!(
            ">> Loaded {} creature templates, {} GO templates, {} creature spawns, {} GO spawns, {} waypoint nodes",
            creature_templates.len(),
            gameobject_templates.len(),
            spawns.creature_count(),
            spawns.gameobject_count(),
            waypoints.total_nodes()
        ),
    );
}

/// Spell DBC aux tables (cast times/durations/ranges/radii).
fn load_spell_tables(
    data_dir: &DataDir,
    log: &Log,
) -> Result<mangos_spells::SpellDbcTables, ExitCode> {
    match mangos_spells::load_spell_dbc_tables(&data_dir.dbc_dir().join("dbc")) {
        Ok(t) => Ok(t),
        Err(e) => {
            log.out(Level::Error, &format!("spell DBC load failed: {e}"));
            Err(ExitCode::from(ERROR_EXIT_CODE))
        }
    }
}

/// Model data join: display-addon bounding/combat reach
/// with DBC native scale + collision height.
fn build_model_data(
    display_model: &DisplayModelMap,
    display_addons: &mangos_world_data::spawn_support::DisplayInfoAddons,
) -> std::collections::HashMap<u32, mangos_entities::unit::ModelData> {
    use mangos_entities::unit::ModelData;
    let mut model_data = std::collections::HashMap::new();
    for (display_id, (native, collision, model_id)) in display_model {
        if let Some(addon) = display_addons.creature(*display_id) {
            model_data.insert(
                *display_id,
                ModelData {
                    model_id: *model_id,
                    native_scale: *native,
                    bounding_radius: addon.bounding_radius,
                    combat_reach: addon.combat_reach,
                    collision_height: *collision,
                },
            );
        }
    }
    model_data
}

#[allow(clippy::type_complexity)]
#[allow(clippy::too_many_lines)]
fn load_phase4_stores(
    server_config: &ServerConfig,
    databases: &Databases,
    data_dir: &DataDir,
    log: &Log,
) -> Result<(Arc<WorldStores>, Arc<RaceClassDbc>, RespawnTimes), ExitCode> {
    use mangos_world_data::load_report::LoadReport;
    use mangos_world_data::player_info::load_player_infos;
    use std::collections::HashSet;

    let DbcTables {
        race_class,
        skills: skill_dbc,
        chat_channels,
        auction_houses,
        world_map_areas,
        wmo_areas,
        spell_icons,
        item_sets,
        item_enchantments,
        locks,
        durability,
        bank_bag_slot_prices,
        stable_slot_prices,
        display_scales,
        display_model,
        shapeshift_forms,
        safe_loc_rows,
        skill_line_abilities,
        taxi_nodes,
        taxi_paths,
        taxi_path_nodes,
        talents,
        talent_tabs,
    } = read_dbc_tables(data_dir, log)?;

    let wow_patch = server_config.wow_patch;
    let report = |r: &LoadReport, what: &str| {
        if !r.is_empty() {
            log.out(
                Level::Error,
                &format!(
                    "{what}: {} loader diagnostics (first: {})",
                    r.len(),
                    r.errors[0]
                ),
            );
        }
    };
    let (
        creature_templates,
        gameobject_templates,
        spawns,
        creature_addons,
        equipment,
        cls,
        display_addons,
        items,
        factions,
        reputation_kills,
        areas,
        exploration_base_xp,
        maps,
        area_triggers,
        weather_chances,
        waypoints,
        spell_entries,
        spell_target_positions,
        spell_script_targets,
        creature_spells,
        script_stores,
        quests,
        quest_templates,
        quest_relations,
        gossip,
        tavern_triggers,
        pet_stores,
        map_ids,
        reports,
    ) = match load_world_db_stores(databases, wow_patch, server_config.rate_instance_reset_time) {
        Ok(v) => v,
        Err(e) => {
            log.out(Level::Error, &format!("world store load failed: {e}"));
            return Err(ExitCode::from(ERROR_EXIT_CODE));
        }
    };
    for (what, r) in &reports {
        report(r, what);
    }
    // `locales_*` sidecar maps for localized query replies: best-effort
    // (a world DB without these tables still boots; replies fall back to
    // base text, matching the oracle's empty-cell fallback).
    let creature_locales = match databases
        .world
        .actor
        .call(mangos_world_data::locales::load_creature_locales)
    {
        Ok(map) => map,
        Err(e) => {
            log.out(
                Level::Error,
                &format!("locales_creature load failed, base text only: {e}"),
            );
            std::collections::HashMap::new()
        }
    };
    let gameobject_locales = match databases
        .world
        .actor
        .call(mangos_world_data::locales::load_gameobject_locales)
    {
        Ok(map) => map,
        Err(e) => {
            log.out(
                Level::Error,
                &format!("locales_gameobject load failed, base text only: {e}"),
            );
            std::collections::HashMap::new()
        }
    };
    let item_locales = match databases
        .world
        .actor
        .call(mangos_world_data::locales::load_item_locales)
    {
        Ok(map) => map,
        Err(e) => {
            log.out(
                Level::Error,
                &format!("locales_item load failed, base text only: {e}"),
            );
            std::collections::HashMap::new()
        }
    };
    // Player infos need the DBC tables (display ids).
    let race_class_owned = race_class.clone();
    let map_ids_owned: HashSet<u32> = map_ids.clone();
    let player_infos = match databases.world.actor.call(move |conn| {
        let (infos, r) = load_player_infos(
            conn,
            60,
            Some(&race_class_owned),
            Some(&map_ids_owned),
            None,
        )?;
        Ok((infos, r))
    }) {
        Ok((infos, r)) => {
            report(&r, "player info");
            infos
        }
        Err(e) => {
            log.out(Level::Error, &format!("player info load failed: {e}"));
            return Err(ExitCode::from(ERROR_EXIT_CODE));
        }
    };
    let proc_events = match databases
        .world
        .actor
        .call(|conn| mangos_world_data::proc_events::load_spell_proc_events(conn, 5875))
    {
        Ok(v) => v,
        Err(e) => {
            log.out(Level::Error, &format!("spell proc event load failed: {e}"));
            return Err(ExitCode::from(ERROR_EXIT_CODE));
        }
    };
    let cones = match databases
        .world
        .actor
        .call(mangos_world_data::spell_cone::load_spell_cones)
    {
        Ok(v) => v,
        Err(e) => {
            log.out(Level::Error, &format!("spell cone load failed: {e}"));
            return Err(ExitCode::from(ERROR_EXIT_CODE));
        }
    };
    let threats = match databases
        .world
        .actor
        .call(mangos_world_data::spell_threat::load_spell_threats)
    {
        Ok(v) => v,
        Err(e) => {
            log.out(Level::Error, &format!("spell threat load failed: {e}"));
            return Err(ExitCode::from(ERROR_EXIT_CODE));
        }
    };
    // `LoadSpellChains`: ability-derived chains with
    // the `spell_chain` DB overlay applied over them.
    let spell_chain_db = match databases
        .world
        .actor
        .call(|conn| mangos_world_data::spell_chains::load_spell_chain_rows(conn, 5875))
    {
        Ok(v) => v,
        Err(e) => {
            log.out(Level::Error, &format!("spell chain load failed: {e}"));
            return Err(ExitCode::from(ERROR_EXIT_CODE));
        }
    };
    let mut spell_chains =
        mangos_spells::entry::derive_spell_chains(&spell_entries, &skill_line_abilities, &talents);
    spell_chains.extend(spell_chain_db);
    // `LoadSpellGroups` + `LoadSpellGroupStackRules`: raw
    // rows here, maps built at store assembly below.
    let spell_group_rows = match databases
        .world
        .actor
        .call(|conn| mangos_world_data::spell_groups::load_spell_group_rows(conn, 5875))
    {
        Ok(v) => v,
        Err(e) => {
            log.out(Level::Error, &format!("spell group load failed: {e}"));
            return Err(ExitCode::from(ERROR_EXIT_CODE));
        }
    };
    let spell_group_stack_rules = match databases
        .world
        .actor
        .call(|conn| mangos_world_data::spell_groups::load_spell_group_stack_rules(conn, 5875))
    {
        Ok(v) => v,
        Err(e) => {
            log.out(
                Level::Error,
                &format!("spell group stack rule load failed: {e}"),
            );
            return Err(ExitCode::from(ERROR_EXIT_CODE));
        }
    };
    let talent_spell_pos = mangos_spells::SpellStore::build_talent_spell_pos(&talents);
    let model_data = build_model_data(&display_model, &display_addons);
    log_loaded_counts(
        log,
        &creature_templates,
        &gameobject_templates,
        &spawns,
        &waypoints,
        &maps,
        &area_triggers,
    );
    let spell_tables = load_spell_tables(data_dir, log)?;
    log.out(
        Level::Minimal,
        &format!(
            ">> Loaded {} spells, {} creature spell templates.",
            spell_entries.len(),
            creature_spells.len()
        ),
    );
    let obtained_items = match databases
        .characters
        .actor()
        .call(mangos_world_data::item_prototype::load_obtained_item_ids)
    {
        Ok(items) => items,
        Err(e) => {
            log.out(Level::Error, &format!("obtained item load failed: {e}"));
            return Err(ExitCode::from(ERROR_EXIT_CODE));
        }
    };
    let prevent_item_datamining = server_config.prevent_item_datamining;
    let mut item_prototypes = match databases.world.actor.call(move |conn| {
        let mut discovered_items = obtained_items;
        discovered_items
            .extend(mangos_world_data::spell_template::load_spell_referenced_item_ids(conn, 5875)?);
        mangos_world_data::item_prototype::load_item_prototypes(
            conn,
            wow_patch,
            prevent_item_datamining,
            &discovered_items,
        )
    }) {
        Ok(prototypes) => prototypes,
        Err(e) => {
            log.out(Level::Error, &format!("item prototype load failed: {e}"));
            return Err(ExitCode::from(ERROR_EXIT_CODE));
        }
    };
    log.out(
        Level::Minimal,
        &format!(">> Loaded {} item prototypes.", item_prototypes.len()),
    );
    item_prototypes.set_item_sets(item_sets);
    item_prototypes.set_item_enchantments(item_enchantments);
    // Vendor stock (after prototypes/templates exist).
    let vendor_creature_templates = creature_templates.clone();
    let vendor_protos = item_prototypes.clone();
    let vendor_conditions: HashSet<u32> = script_stores.conditions.keys().copied().collect();
    let vendor_items = match databases.world.actor.call(move |conn| {
        mangos_world_data::vendor_items::load_vendor_items(
            conn,
            wow_patch,
            &vendor_creature_templates,
            &vendor_protos,
            &vendor_conditions,
        )
    }) {
        Ok((items, discovered, r)) => {
            report(&r, "vendor items");
            item_prototypes.mark_discovered(discovered);
            log.out(
                Level::Minimal,
                &format!(
                    ">> Loaded {} vendor template items, {} vendor items.",
                    items.template_item_count(),
                    items.creature_item_count()
                ),
            );
            items
        }
        Err(e) => {
            log.out(Level::Error, &format!("vendor item load failed: {e}"));
            return Err(ExitCode::from(ERROR_EXIT_CODE));
        }
    };
    log.out(
        Level::Minimal,
        &format!(
            ">> Loaded {} EventAI events, {} creature AI script steps, \
             {} generic script steps, {} conditions, {} broadcast texts.",
            script_stores.event_count(),
            script_stores.creature_script_steps(),
            script_stores.generic_script_steps(),
            script_stores.conditions.len(),
            script_stores.broadcast_texts.len()
        ),
    );
    // Loot templates: loaded before the battleground templates so the BG
    // ref-loot zeroing can probe the reference store.
    let loot_stores = {
        let wow_patch = server_config.wow_patch;
        match databases.world.actor.call(move |conn| {
            let mut r = LoadReport::default();
            let loaded = mangos_world_data::loot::load_loot_stores(conn, wow_patch, &mut r)?;
            Ok::<_, mangos_db::DbError>((loaded, r))
        }) {
            Ok((loaded, r)) => {
                report(&r, "loot templates");
                log.out(
                    Level::Minimal,
                    &format!(
                        ">> Loaded {} creature loot templates.",
                        loaded.creature.template_count()
                    ),
                );
                loaded
            }
            Err(e) => {
                log.out(Level::Error, &format!("loot template load failed: {e}"));
                return Err(ExitCode::from(ERROR_EXIT_CODE));
            }
        }
    };
    // Fishing base skills: read-only zone minimums, validated against
    // the area store.
    let fishing_base_skills = {
        let skill_areas = areas.clone();
        match databases.world.actor.call(move |conn| {
            let mut r = LoadReport::default();
            let loaded =
                mangos_world_data::fishing::load_fishing_base_skills(conn, &skill_areas, &mut r)?;
            Ok::<_, mangos_db::DbError>((loaded, r))
        }) {
            Ok((loaded, r)) => {
                report(&r, "fishing base skills");
                log.out(
                    Level::Minimal,
                    &format!(
                        ">> Loaded {} areas for fishing base skill level.",
                        loaded.len()
                    ),
                );
                loaded
            }
            Err(e) => {
                log.out(
                    Level::Error,
                    &format!("fishing base skill load failed: {e}"),
                );
                return Err(ExitCode::from(ERROR_EXIT_CODE));
            }
        }
    };
    // Safe-loc facings + battleground templates. Map names resolve
    // against the just-loaded `map_template` store.
    let bg_rows = safe_loc_rows;
    let bg_maps = maps.clone();
    let bg_areas = areas.clone();
    let bg_area_triggers = area_triggers.clone();
    let bg_reference = loot_stores.reference.clone();
    let (
        safe_locs,
        battlegrounds,
        battlemasters,
        battle_event_indexes,
        graveyard_links,
        bg_entrances,
    ) = match databases.world.actor.call(move |conn| {
        use mangos_world_data::battlegrounds::{
            SafeLocStore, load_battle_event_indexes, load_battleground_entrances,
            load_battleground_templates, load_battlemasters, load_graveyard_links,
            load_safe_loc_facings,
        };
        let facings = load_safe_loc_facings(conn)?;
        let safe_locs = SafeLocStore::from_rows(&bg_rows, &facings);
        let mut r = LoadReport::default();
        let battlegrounds = load_battleground_templates(
            conn,
            wow_patch,
            &safe_locs,
            &|m| bg_maps.get(m).map(|e| e.name.clone()),
            &mut r,
            &bg_reference,
        )?;
        let battlemasters = load_battlemasters(conn)?;
        let battle_event_indexes = load_battle_event_indexes(conn)?;
        let graveyard_links = load_graveyard_links(
            conn,
            wow_patch,
            &safe_locs,
            &|z| bg_areas.entry(z).is_some(),
            &mut r,
        )?;
        let bg_entrances =
            load_battleground_entrances(conn, &|t| bg_area_triggers.get(t).is_some(), &mut r)?;
        Ok((
            safe_locs,
            battlegrounds,
            battlemasters,
            battle_event_indexes,
            graveyard_links,
            bg_entrances,
        ))
    }) {
        Ok(v) => v,
        Err(e) => {
            log.out(
                Level::Error,
                &format!("battleground store load failed: {e}"),
            );
            return Err(ExitCode::from(ERROR_EXIT_CODE));
        }
    };
    log.out(
        Level::Minimal,
        &format!(
            "battlegrounds: {} templates, {} safe locs, {} battlemasters, {} event indexes, {} graveyard links, {} entrances",
            battlegrounds.len(),
            safe_locs.len(),
            battlemasters.len(),
            battle_event_indexes.len(),
            graveyard_links.len(),
            bg_entrances.len()
        ),
    );
    let mut spell_store = mangos_spells::SpellStore {
        spells: spell_entries,
        tables: spell_tables,
        skill_line_abilities,
        spell_chains,
        talents,
        talent_tabs,
        talent_spell_pos,
        proc_events,
        cones,
        threats,
        spell_group_members: std::collections::HashMap::new(),
        spell_group_membership: std::collections::HashMap::new(),
        spell_group_stack: std::collections::HashMap::new(),
    };
    spell_store.install_spell_groups(&spell_group_rows, &spell_group_stack_rules);
    let trainer_templates = creature_templates.clone();
    let trainer_skills = skill_dbc.clone();
    let trainer_spells = match databases.world.actor.call(move |conn| {
        let mut r = LoadReport::default();
        let loaded = mangos_world_data::trainer_spells::load_trainer_stores(
            conn,
            5875,
            &spell_store,
            &trainer_skills,
            &trainer_templates,
            &mut r,
        )?;
        Ok::<_, mangos_db::DbError>((loaded, spell_store, r))
    }) {
        Ok((loaded, store, r)) => {
            report(&r, "trainer spells");
            log.out(
                Level::Minimal,
                &format!(">> Loaded {} trainer spells", loaded.spell_count()),
            );
            (loaded, store)
        }
        Err(e) => {
            log.out(Level::Error, &format!("trainer spell load failed: {e}"));
            return Err(ExitCode::from(ERROR_EXIT_CODE));
        }
    };
    let (trainer_spells, spell_store) = trainer_spells;
    let script_waypoint_templates = creature_templates.clone();
    let script_waypoints = match databases.world.actor.call(move |conn| {
        let mut r = LoadReport::default();
        let loaded = mangos_world_data::script_waypoints::load_script_waypoints(
            conn,
            &script_waypoint_templates,
            &mut r,
        )?;
        Ok::<_, mangos_db::DbError>((loaded, r))
    }) {
        Ok((loaded, r)) => {
            report(&r, "script waypoints");
            log.out(
                Level::Minimal,
                &format!(">> Loaded {} Script Waypoint nodes.", loaded.total_nodes()),
            );
            loaded
        }
        Err(e) => {
            log.out(Level::Error, &format!("script waypoint load failed: {e}"));
            return Err(ExitCode::from(ERROR_EXIT_CODE));
        }
    };
    // Game events: existence probes read the just-loaded spawn/quest/
    // template sets.
    let game_events = {
        let spawns_probe = spawns.clone();
        let templates_probe = creature_templates.clone();
        let quest_probe = quest_templates.clone();
        let wow_patch = server_config.wow_patch;
        let now_unix = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        match databases.world.actor.call(move |conn| {
            mangos_world_data::game_events::load_game_events(
                conn,
                now_unix,
                wow_patch,
                &|guid| spawns_probe.creature(guid).is_some(),
                &|guid| spawns_probe.gameobject(guid).is_some(),
                &|quest| quest_probe.get(quest).is_some(),
                // Mail templates are not a loaded store; existence is probed
                // by the send path instead.
                &|_template| true,
                &|entry| templates_probe.get(entry).is_some(),
            )
        }) {
            Ok((loaded, r)) => {
                report(&r, "game events");
                log.out(
                    Level::Minimal,
                    &format!(">> Loaded {} game events.", loaded.entries().count()),
                );
                loaded
            }
            Err(e) => {
                log.out(Level::Error, &format!("game event load failed: {e}"));
                return Err(ExitCode::from(ERROR_EXIT_CODE));
            }
        }
    };
    let taxi_transitions = match databases
        .world
        .actor
        .call(|conn| mangos_world_data::taxi::load_taxi_path_transitions(conn, 5875))
    {
        Ok(v) => v,
        Err(e) => {
            log.out(Level::Error, &format!("taxi transition load failed: {e}"));
            return Err(ExitCode::from(ERROR_EXIT_CODE));
        }
    };
    let spell_paths = mangos_world_data::taxi::spell_taxi_paths(spell_store.spells.values());
    let taxi = mangos_world_data::taxi::TaxiStore::from_rows(
        taxi_nodes,
        taxi_paths,
        taxi_path_nodes,
        &spell_paths,
        taxi_transitions,
    );
    {
        let (nodes, paths, vertices) = taxi.counts();
        log.out(
            Level::Minimal,
            &format!(">> Loaded {nodes} taxi nodes, {paths} taxi paths, {vertices} path vertices"),
        );
    }
    let stores = Arc::new(WorldStores {
        creature_templates,
        gameobject_templates,
        spawns,
        creature_addons,
        equipment,
        cls,
        display_addons,
        player_infos,
        items,
        item_prototypes,
        factions,
        reputation_kills,
        areas,
        weather_chances,
        waypoints,
        spells: spell_store,
        spell_target_positions,
        spell_script_targets,
        creature_spells,
        scripts: script_stores,
        display_scales,
        model_data,
        skills: skill_dbc,
        chat_channels,
        auction_houses,
        locks,
        maps,
        safe_locs,
        battlegrounds,
        battlemasters,
        battle_event_indexes,
        graveyard_links,
        bg_entrances,
        area_triggers,
        quests,
        quest_templates,
        quest_relations,
        gossip,
        tavern_triggers,
        exploration_base_xp,
        pets: pet_stores,
        shapeshift_forms,
        next_pet_number: std::sync::atomic::AtomicU32::new(1),
        next_item_guid: std::sync::atomic::AtomicU32::new(1),
        vendor_items,
        durability,
        bank_bag_slot_prices,
        stable_slot_prices,
        trainer_spells,
        taxi,
        script_waypoints,
        game_events,
        loot: loot_stores,
        fishing_base_skills,
        world_map_areas,
        wmo_areas,
        spell_icons,
        creature_locales,
        gameobject_locales,
        item_locales,
    });

    // Pet-number cache seed: next free `character_pet.id`.
    match databases
        .characters
        .actor()
        .call(mangos_db::pet::next_pet_number_seed)
    {
        Ok(seed) => stores
            .next_pet_number
            .store(seed, std::sync::atomic::Ordering::Relaxed),
        Err(e) => {
            log.out(Level::Error, &format!("pet number seed failed: {e}"));
            return Err(ExitCode::from(ERROR_EXIT_CODE));
        }
    }
    // Item guid seed past persisted instances.
    match databases
        .characters
        .actor()
        .call(mangos_db::quest_reward::max_item_guid)
    {
        Ok(max_guid) => stores
            .next_item_guid
            .store(max_guid + 1, std::sync::atomic::Ordering::Relaxed),
        Err(e) => {
            log.out(Level::Error, &format!("item guid seed failed: {e}"));
            return Err(ExitCode::from(ERROR_EXIT_CODE));
        }
    }
    let respawn_times = load_persisted_respawns(databases, &stores, map_ids, log)?;
    Ok((stores, Arc::new(race_class), respawn_times))
}

async fn accept_loop(
    listener: TcpListener,
    deps: Arc<ConnectionDeps>,
    session_counter: Arc<AtomicU64>,
    log: &Log,
) -> u8 {
    loop {
        tokio::select! {
            accept = listener.accept() => {
                match accept {
                    Ok((stream, _peer)) => {
                        let deps = Arc::clone(&deps);
                        let id = SessionId(session_counter.fetch_add(1, Ordering::Relaxed));
                        tokio::spawn(run_connection(stream, id, deps));
                    }
                    Err(err) => {
                        log.out(Level::Error, &format!("Accept failed: {err}"));
                    }
                }
            }
            _ = tokio::signal::ctrl_c() => {
                log.out(Level::Minimal, "Received SIGINT; exiting with restart code");
                return RESTART_EXIT_CODE;
            }
            () = sigterm() => {
                log.out(Level::Minimal, "Received SIGTERM; shutting down");
                return SHUTDOWN_EXIT_CODE;
            }
        }
    }
}

/// Freeze detector: a plain thread watching the world actor's tick stamp.
/// No signal handlers, no crash masking — a stalled world is logged after
/// 10 s and the process exits non-zero after 30 s so the supervisor
/// restarts it.
fn spawn_watchdog(log: Arc<Log>, health: Arc<mangosd::world_actor::WorldHealth>) {
    use mangosd::world_actor::{WATCHDOG_ERROR_AFTER, WATCHDOG_EXIT_AFTER};
    std::thread::Builder::new()
        .name("world-watchdog".to_string())
        .spawn(move || {
            let mut error_logged = false;
            loop {
                std::thread::sleep(std::time::Duration::from_secs(1));
                let age = health.tick_age();
                if age > WATCHDOG_EXIT_AFTER {
                    log.out(
                        Level::Error,
                        &format!(
                            "World tick stalled for {age:?} ({} ticks run); exiting for supervisor restart",
                            health.tick_count()
                        ),
                    );
                    std::process::exit(i32::from(ERROR_EXIT_CODE));
                }
                if age > WATCHDOG_ERROR_AFTER {
                    if !error_logged {
                        log.out(
                            Level::Error,
                            &format!(
                                "World tick stalled for {age:?} ({} ticks run)",
                                health.tick_count()
                            ),
                        );
                        error_logged = true;
                    }
                } else {
                    error_logged = false;
                }
            }
        })
        .expect("spawn watchdog");
}

/// Realm online publish + uptime row: runs once the world actor exists,
/// before connections are accepted. Returns the start time the uptime
/// refresh keys on.
fn publish_realm_online(
    databases: &Databases,
    server_config: &ServerConfig,
    log: &Log,
) -> Result<u64, ExitCode> {
    let mut builds = String::new();
    for build in mangosd::ACCEPTED_CLIENT_BUILDS {
        use std::fmt::Write as _;
        let _ = write!(builds, "{build} ");
    }
    if let Err(e) = databases
        .login
        .set_realm_online(server_config.realm_id, builds)
    {
        log.out(Level::Error, &format!("realm online publish failed: {e}"));
        return Err(ExitCode::from(ERROR_EXIT_CODE));
    }
    let start_time = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let now = time::OffsetDateTime::now_local().unwrap_or_else(|_| time::OffsetDateTime::now_utc());
    let start_string = format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        now.year(),
        u8::from(now.month()),
        now.day(),
        now.hour(),
        now.minute(),
        now.second()
    );
    if let Err(e) = databases.login.insert_uptime(
        server_config.realm_id,
        start_time,
        start_string,
        mangos_build_info::REVISION_HASH.to_string(),
    ) {
        log.out(Level::Error, &format!("uptime insert failed: {e}"));
        return Err(ExitCode::from(ERROR_EXIT_CODE));
    }
    Ok(start_time)
}

/// Periodic uptime refresh.
fn spawn_uptime_refresh(
    databases_login: Arc<WorldAuthDb>,
    server_config: &ServerConfig,
    health: Arc<mangosd::world_actor::WorldHealth>,
    start_time: u64,
) {
    let interval_mins = server_config.uptime_update_mins;
    if interval_mins == 0 {
        return;
    }
    let realm_id = server_config.realm_id;
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(std::time::Duration::from_secs(
            u64::from(interval_mins) * 60,
        ));
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        tick.tick().await; // first interval elapses before updating
        loop {
            tick.tick().await;
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs());
            let db = Arc::clone(&databases_login);
            let uptime = now.saturating_sub(start_time) as u32;
            let online = health.active_sessions();
            let max_online = health.max_active_sessions();
            let _ = tokio::task::spawn_blocking(move || {
                db.update_uptime(realm_id, start_time, uptime, online, max_online)
            })
            .await;
        }
    });
}

/// Loads groups at boot (with stale-row cleanups); a failure starts with
/// no groups, matching the respawn-times boot posture.
/// Writes the `PidFile` when configured and returns its path for shutdown
/// cleanup; `None` on write failure.
fn write_pid_file(config: &Config, log: &Log) -> Option<String> {
    let pidfile = config.string_default("PidFile", "");
    if pidfile.is_empty() {
        return Some(pidfile);
    }
    match std::fs::write(&pidfile, format!("{}\n", std::process::id())) {
        Ok(()) => Some(pidfile),
        Err(err) => {
            log.out(Level::Error, &format!("Could not create PID file: {err}"));
            None
        }
    }
}

/// Loads guilds at boot; a failure starts with no guilds, matching the
/// group boot posture.
fn load_initial_guilds(
    characters: &CharacterDb,
    config: &Config,
    log: &Log,
) -> mangos_db::guild::LoadedGuilds {
    let event_log_count = u32::try_from(
        config
            .int_default("Guild.EventLogRecordsCount", 100)
            .max(100),
    )
    .unwrap_or(100);
    match characters
        .actor()
        .call(move |conn| mangos_db::guild::load_guilds(conn, event_log_count))
    {
        Ok(loaded) => {
            log.out(
                Level::Minimal,
                &format!(">> Loaded {} guild definitions", loaded.guilds.len()),
            );
            loaded
        }
        Err(e) => {
            log.out(Level::Error, &format!("guild boot load failed: {e}"));
            mangos_db::guild::LoadedGuilds::default()
        }
    }
}

/// Returns or deletes old mails at boot (the daily re-run is not
/// implemented yet).
fn sweep_old_mails(characters: &CharacterDb, log: &Log) {
    #[allow(clippy::cast_possible_wrap)]
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs()) as i64;
    match characters
        .actor()
        .call(move |conn| mangos_db::mail::return_or_delete_old_mails(conn, now))
    {
        Ok(0) => {}
        Ok(count) => log.out(
            Level::Minimal,
            &format!(">> Returned or deleted {count} expired mails"),
        ),
        Err(e) => log.out(Level::Error, &format!("expired mail sweep failed: {e}")),
    }
}

/// Loads petitions at boot; a failure starts with no petitions.
fn load_initial_petitions(
    characters: &CharacterDb,
    log: &Log,
) -> mangos_db::petition::LoadedPetitions {
    match characters.actor().call(mangos_db::petition::load_petitions) {
        Ok(loaded) => {
            log.out(
                Level::Minimal,
                &format!(">> Loaded {} petitions", loaded.petitions.len()),
            );
            loaded
        }
        Err(e) => {
            log.out(Level::Error, &format!("petition boot load failed: {e}"));
            mangos_db::petition::LoadedPetitions::default()
        }
    }
}

/// Loads tickets + surveys at boot; a failure starts with no tickets.
/// Shape problems come back as a report (the loader never hard-fails on
/// a missing table or column) and are logged alongside the count.
fn load_initial_tickets(characters: &CharacterDb, log: &Log) -> mangos_db::ticket::LoadedTickets {
    match characters.actor().call(mangos_db::ticket::load_tickets) {
        Ok((loaded, report)) => {
            for error in &report.errors {
                log.out(Level::Error, &format!("ticket boot load: {error}"));
            }
            log.out(
                Level::Minimal,
                &format!(">> Loaded {} GM tickets", loaded.tickets.len()),
            );
            loaded
        }
        Err(e) => {
            log.out(Level::Error, &format!("ticket boot load failed: {e}"));
            mangos_db::ticket::LoadedTickets::default()
        }
    }
}

/// Loads auction items + auctions at boot (with orphan cleanup); a
/// failure starts with empty houses.
fn load_initial_auctions(
    characters: &CharacterDb,
    world_stores: &Arc<WorldStores>,
    log: &Log,
) -> mangos_db::auction::LoadedAuctions {
    let valid_house_ids: std::collections::HashSet<u32> = world_stores
        .auction_houses
        .entries
        .iter()
        .map(|entry| entry.house_id)
        .collect();
    let stores = Arc::clone(world_stores);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX));
    match characters.actor().call(move |conn| {
        mangos_db::auction::load_auctions(
            conn,
            &valid_house_ids,
            |id| stores.item_prototypes.get(id).is_some(),
            now,
        )
    }) {
        Ok(loaded) => {
            log.out(
                Level::Minimal,
                &format!(">> Loaded {} auctions", loaded.auctions.len()),
            );
            loaded
        }
        Err(e) => {
            log.out(Level::Error, &format!("auction boot load failed: {e}"));
            mangos_db::auction::LoadedAuctions::default()
        }
    }
}

/// The GM command table at boot (DB overrides + RBAC permissions);
/// failures keep the static defaults, like empty tables do.
fn load_initial_commands(
    databases: &Databases,
    config: &ServerConfig,
    log: &Log,
) -> mangosd::commands::CommandTable {
    let mut table = mangosd::commands::CommandTable::new();
    match databases
        .world
        .actor
        .call(mangos_db::commands::load_command_overrides)
    {
        Ok(rows) => {
            for row in &rows {
                for line in table.apply_override(row) {
                    log.out(Level::Detail, &line);
                }
            }
        }
        Err(e) => log.out(Level::Error, &format!("command override load failed: {e}")),
    }
    match databases
        .login
        .actor()
        .call(mangos_db::commands::load_rbac_rows)
    {
        Ok(rows) => {
            for line in table.apply_rbac(&rows) {
                log.out(Level::Error, &line);
            }
        }
        Err(e) => log.out(Level::Error, &format!("rbac load failed: {e}")),
    }
    log.out(
        Level::Minimal,
        &format!(">> Loaded {} chat commands", table.count()),
    );
    log.out(
        Level::Minimal,
        &format!(
            "BotChat: Loaded. Trade chat interval: {}-{}s, Guild chat interval: {}-{}s.",
            config.bot_chat.trade_interval_min_s,
            config.bot_chat.trade_interval_max_s,
            config.bot_chat.guild_interval_min_s,
            config.bot_chat.guild_interval_max_s,
        ),
    );
    log.out(
        Level::Minimal,
        &format!(
            "BotServiceMgr: Loaded. Enabled: {}, Buy budget: {}g/day",
            if config.bot_service_enable {
                "yes"
            } else {
                "no"
            },
            config.bot_service_buy_budget_gold,
        ),
    );
    table
}

fn load_initial_groups(characters: &CharacterDb, log: &Log) -> mangos_db::group::LoadedGroups {
    match characters.actor().call(mangos_db::group::load_groups) {
        Ok(loaded) => {
            log.out(
                Level::Minimal,
                &format!(">> Loaded {} group definitions", loaded.groups.len()),
            );
            loaded
        }
        Err(e) => {
            log.out(Level::Error, &format!("group boot load failed: {e}"));
            mangos_db::group::LoadedGroups::default()
        }
    }
}

/// Wires the world-actor dependency set out of the
/// started databases and the boot-loaded settings.
fn build_world_deps(
    databases: &Databases,
    initial: &mut InitialWorldSettings,
    char_queries: &Arc<dyn CharQueries>,
) -> WorldDeps {
    WorldDeps {
        enum_stores: Arc::new(std::mem::take(&mut initial.enum_stores)),
        char_queries: Arc::clone(char_queries),
        realm_publisher: Arc::new(MysqlRealmPublisher {
            db: Arc::clone(&databases.login),
        }),
        world_stores: Arc::clone(&initial.world_stores),
        maps_dir: Some(initial.maps_dir.clone()),
        mmaps_dir: Some(initial.mmaps_dir.clone()),
        vmaps_dir: Some(initial.vmaps_dir.clone()),
        race_class_dbc: Arc::clone(&initial.race_class_dbc),
        respawn_times: std::mem::take(&mut initial.respawn_times),
        presence: Arc::new(MysqlPresenceWriter {
            db: Arc::clone(&databases.characters),
        }),
        character_saver: Arc::new(MysqlCharacterSaver {
            characters: Arc::clone(&databases.characters),
        }),
        social: Arc::new(MysqlSocialStore {
            db: Arc::clone(&databases.characters),
        }),
        group: Arc::new(MysqlGroupStore {
            db: Arc::clone(&databases.characters),
        }),
        initial_groups: std::mem::take(&mut initial.initial_groups),
        guild: Arc::new(MysqlGuildStore {
            db: Arc::clone(&databases.characters),
        }),
        initial_guilds: std::mem::take(&mut initial.initial_guilds),
        petition: Arc::new(MysqlPetitionStore {
            characters: Arc::clone(&databases.characters),
            world: Arc::clone(&databases.world),
        }),
        initial_petitions: std::mem::take(&mut initial.initial_petitions),
        ticket: Arc::new(MysqlTicketStore {
            characters: Arc::clone(&databases.characters),
        }),
        initial_tickets: std::mem::take(&mut initial.initial_tickets),
        mail: Arc::new(MysqlMailStore {
            characters: Arc::clone(&databases.characters),
            login: Arc::clone(&databases.login),
        }),
        pets: Arc::new(MysqlPetStore {
            characters: Arc::clone(&databases.characters),
        }),
        quest_reward: Arc::new(MysqlQuestRewardStore {
            characters: Arc::clone(&databases.characters),
        }),
        trade: Arc::new(MysqlTradeStore {
            characters: Arc::clone(&databases.characters),
        }),
        auction: Arc::new(MysqlAuctionStore {
            characters: Arc::clone(&databases.characters),
        }),
        initial_auctions: std::mem::take(&mut initial.initial_auctions),
        initial_commands: std::mem::take(&mut initial.initial_commands),
        playerbot: Arc::new(MysqlPlayerbotStore {
            db: Arc::clone(&databases.characters),
        }),
        initial_playerbots: std::mem::take(&mut initial.initial_playerbots),
        guild_bot: Arc::new(MysqlGuildBotStore {
            db: Arc::clone(&databases.characters),
        }),
        initial_guild_bots: std::mem::take(&mut initial.initial_guild_bots),
        ah_bot: Arc::new(MysqlAhBotStore {
            world: Arc::clone(&databases.world),
            characters: Arc::clone(&databases.characters),
        }),
        initial_ah_bot: std::mem::take(&mut initial.initial_ah_bot),
        instance: Arc::new(MysqlInstanceStore {
            characters: Arc::clone(&databases.characters),
        }),
        initial_instances: std::mem::take(&mut initial.initial_instances),
        world_vars: Arc::new(MysqlWorldVariableStore {
            world: Arc::clone(&databases.world),
        }),
        initial_saved_vars: std::mem::take(&mut initial.initial_saved_vars),
        initial_honor_week_begin: initial.initial_honor.week_begin_day,
        initial_shutdown_events: initial.shutdown_events.clone(),
        game_event_status: Arc::new(MysqlGameEventStatusStore {
            characters: Arc::clone(&databases.characters),
        }),
        initial_honor_next_day: initial.initial_honor.next_maintenance_day,
        honor_marker: Arc::new(MysqlHonorMarkerStore {
            characters: Arc::clone(&databases.characters),
        }),
    }
}

struct MysqlGuildBotStore {
    db: Arc<CharacterDb>,
}

impl GuildBotStore for MysqlGuildBotStore {
    fn character_level(&self, guid_low: u32) -> Result<Option<u32>, DbError> {
        self.db
            .actor()
            .call(move |conn| mangos_db::guild_bots::character_level(conn, guid_low))
    }

    fn set_character_level(&self, guid_low: u32, level: u32) -> Result<(), DbError> {
        self.db
            .actor()
            .call(move |conn| mangos_db::guild_bots::set_character_level(conn, guid_low, level))
    }
}

struct MysqlInstanceStore {
    characters: Arc<CharacterDb>,
}

impl InstanceStore for MysqlInstanceStore {
    fn insert_instance(
        &self,
        instance_id: u32,
        map_id: u32,
        reset_time: i64,
    ) -> Result<(), DbError> {
        self.characters.actor().call(move |conn| {
            mangos_db::instance::insert_instance(conn, instance_id, map_id, reset_time, "")
        })
    }

    fn insert_character_bind(
        &self,
        guid_low: u32,
        instance_id: u32,
        permanent: bool,
    ) -> Result<(), DbError> {
        self.characters.actor().call(move |conn| {
            mangos_db::instance::insert_character_bind(conn, guid_low, instance_id, permanent)
        })
    }

    fn update_character_bind(
        &self,
        guid_low: u32,
        old_instance_id: u32,
        new_instance_id: u32,
        permanent: bool,
    ) -> Result<(), DbError> {
        self.characters.actor().call(move |conn| {
            mangos_db::instance::update_character_bind(
                conn,
                guid_low,
                old_instance_id,
                new_instance_id,
                permanent,
            )
        })
    }

    fn delete_character_bind(&self, guid_low: u32, instance_id: u32) -> Result<(), DbError> {
        self.characters.actor().call(move |conn| {
            mangos_db::instance::delete_character_bind(conn, guid_low, instance_id)
        })
    }

    fn insert_group_bind(
        &self,
        leader_low: u32,
        instance_id: u32,
        permanent: bool,
    ) -> Result<(), DbError> {
        self.characters.actor().call(move |conn| {
            mangos_db::instance::insert_group_bind(conn, leader_low, instance_id, permanent)
        })
    }

    fn delete_group_bind(&self, leader_low: u32, instance_id: u32) -> Result<(), DbError> {
        self.characters
            .actor()
            .call(move |conn| mangos_db::instance::delete_group_bind(conn, leader_low, instance_id))
    }

    fn load_instance_data(&self, instance_id: u32) -> Result<Option<String>, DbError> {
        self.characters
            .actor()
            .call(move |conn| mangos_db::instance::load_instance_data(conn, instance_id))
    }

    fn update_instance_data(&self, instance_id: u32, data: String) -> Result<(), DbError> {
        self.characters
            .actor()
            .call(move |conn| mangos_db::instance::update_instance_data(conn, instance_id, &data))
    }
}

struct MysqlWorldVariableStore {
    world: Arc<StartedDb>,
}

impl WorldVariableStore for MysqlWorldVariableStore {
    fn load_saved_variables(
        &self,
    ) -> Result<Vec<mangos_db::world_variables::SavedVariable>, DbError> {
        self.world
            .actor
            .call(mangos_db::world_variables::load_saved_variables)
    }

    fn save_saved_variable(&self, index: u32, value: u32) -> Result<(), DbError> {
        self.world
            .actor
            .call(move |conn| mangos_db::world_variables::save_saved_variable(conn, index, value))
    }
}

/// Saved-variable boot load (`ObjectMgr::LoadSavedVariable` — S14:
/// `SELECT index, value FROM variables`, folded first-row-wins).
fn load_initial_saved_vars(world: &StartedDb, log: &Log) -> std::collections::HashMap<u32, u32> {
    match world
        .actor
        .call(mangos_db::world_variables::load_saved_variables)
    {
        Ok(rows) => {
            let folded = mangos_db::world_variables::fold_saved_variables(&rows);
            log.out(
                Level::Minimal,
                &format!(">> Loaded {} saved variables", folded.len()),
            );
            folded
        }
        Err(e) => {
            log.out(Level::Error, &format!("saved variables load failed: {e}"));
            std::collections::HashMap::new()
        }
    }
}

/// Instance/binding boot read (`MapManager::InitMaxInstanceId`
/// + saved states).
fn load_initial_instances(
    characters: &CharacterDb,
    log: &Log,
) -> mangos_db::instance::LoadedInstances {
    match characters.actor().call(mangos_db::instance::load_instances) {
        Ok(loaded) => {
            log.out(
                Level::Minimal,
                &format!(
                    ">> Loaded {} instances, {} character binds, {} group binds (max id {})",
                    loaded.instances.len(),
                    loaded.character_binds.len(),
                    loaded.group_binds.len(),
                    loaded.max_instance_id
                ),
            );
            loaded
        }
        Err(e) => {
            log.out(Level::Error, &format!("instances load failed: {e}"));
            mangos_db::instance::LoadedInstances {
                max_instance_id: mangos_db::instance::RESERVED_INSTANCES_LAST,
                ..mangos_db::instance::LoadedInstances::default()
            }
        }
    }
}

struct MysqlAhBotStore {
    world: Arc<StartedDb>,
    characters: Arc<CharacterDb>,
}

impl AhBotStore for MysqlAhBotStore {
    fn load_ah_bot(
        &self,
        seller_account_id: u32,
        seller_count: u32,
    ) -> Result<InitialAhBot, DbError> {
        load_ah_bot_data(
            &self.world,
            &self.characters,
            seller_account_id,
            seller_count,
        )
    }

    fn save_refresh_time(&self, now: i64) -> Result<(), DbError> {
        self.world
            .actor
            .call(move |conn| mangos_db::auction::save_ahbot_refresh_time(conn, now))
    }

    fn create_ahbot_item(&self, item_id: u32, count: u32, charges: &str) -> Result<u32, DbError> {
        let charges = charges.to_owned();
        self.characters
            .actor()
            .call(move |conn| mangos_db::auction::create_ahbot_item(conn, item_id, count, &charges))
    }

    fn delete_item_instance(&self, item_guid: u32) -> Result<(), DbError> {
        self.characters
            .actor()
            .call(move |conn| mangos_db::auction::delete_item_instance(conn, item_guid))
    }
}

/// `AuctionHouseBotMgr::Load` DB half (incl.
/// `CreateSellerIdentities`).
fn load_ah_bot_data(
    world: &StartedDb,
    characters: &CharacterDb,
    seller_account_id: u32,
    seller_count: u32,
) -> Result<InitialAhBot, DbError> {
    let items = world.actor.call(mangos_db::auction::load_ahbot_items)?;
    let last_refresh_s = world
        .actor
        .call(mangos_db::auction::load_ahbot_refresh_time)?;
    let mut sellers = characters
        .actor()
        .call(move |conn| mangos_db::auction::load_ahbot_sellers(conn, seller_account_id))?;
    let mut next_guid = 900_001u32;
    let owned_names: std::collections::BTreeSet<String> =
        sellers.iter().map(|(_, owned)| owned.clone()).collect();
    let mut names = mangos_bots::ah_bot::SELLER_NAMES
        .iter()
        .filter(|name| !owned_names.contains(**name));
    while u32::try_from(sellers.len()).unwrap_or(u32::MAX) < seller_count {
        let Some(name) = names.next() else { break };
        while next_guid <= 900_100 && sellers.iter().any(|(guid, _)| *guid == next_guid) {
            next_guid += 1;
        }
        if next_guid > 900_100 {
            break;
        }
        let guid = next_guid;
        let created = characters.actor().call(move |conn| {
            mangos_db::auction::create_ahbot_seller(conn, guid, seller_account_id, name)
        })?;
        if created {
            sellers.push((guid, (*name).to_owned()));
            next_guid += 1;
        }
    }
    Ok(InitialAhBot {
        items,
        sellers,
        last_refresh_s,
    })
}

/// AH bot boot read (rows load regardless of
/// `AHBot.Enable`; the update gate lives in the actor).
fn load_initial_ah_bot(databases: &Databases, config: &ServerConfig, log: &Log) -> InitialAhBot {
    match load_ah_bot_data(
        &databases.world,
        &databases.characters,
        config.ah_bot.seller_account_id,
        config.ah_bot.seller_count,
    ) {
        Ok(initial) => initial,
        Err(e) => {
            log.out(Level::Error, &format!("ahbot load failed: {e}"));
            InitialAhBot::default()
        }
    }
}

/// `GuildBotMgr::Load` boot read.
fn load_initial_guild_bots(
    characters: &CharacterDb,
    config: &ServerConfig,
    log: &Log,
) -> mangos_db::guild_bots::LoadedGuildBots {
    if !config.guild_bot.enabled {
        log.out(Level::Minimal, "[GuildBotMgr] Disabled.");
        return mangos_db::guild_bots::LoadedGuildBots::default();
    }
    match characters
        .actor()
        .call(mangos_db::guild_bots::load_guild_bots)
    {
        Ok(loaded) => loaded,
        Err(e) => {
            log.out(Level::Error, &format!("guild bot load failed: {e}"));
            mangos_db::guild_bots::LoadedGuildBots::default()
        }
    }
}

struct MysqlPlayerbotStore {
    db: Arc<CharacterDb>,
}

impl PlayerbotStore for MysqlPlayerbotStore {
    fn update_chances(&self, chances: &[(u32, u32)]) -> Result<(), DbError> {
        let chances = chances.to_vec();
        self.db
            .actor()
            .call(move |conn| mangos_db::playerbot::update_playerbot_chances(conn, &chances))
    }
}

/// `PlayerBotMgr::Load` + `BotDirector::Load` boot reads.
fn load_initial_playerbots(
    characters: &CharacterDb,
    config: &ServerConfig,
    log: &Log,
) -> Vec<mangos_db::playerbot::PlayerbotRow> {
    log.out(Level::Minimal, ">> [PlayerBotMgr] Loading Bots ...");
    if config.bot_director_enable {
        log.out(
            Level::Minimal,
            &format!(
                "[BotDirector] Loaded (interval: {} ms)",
                config.bot_director_interval_ms
            ),
        );
    } else {
        log.out(Level::Minimal, "[BotDirector] Disabled by config");
    }
    match characters
        .actor()
        .call(mangos_db::playerbot::load_playerbots)
    {
        Ok(rows) => rows,
        Err(e) => {
            log.out(Level::Error, &format!("playerbot load failed: {e}"));
            Vec::new()
        }
    }
}

async fn run_server(config: Config, log: Arc<Log>) -> ExitCode {
    let server_config = ServerConfig::from_config(&config);

    // Databases before the listener: no logins are accepted
    // until boot data paths are proven (architecture section 3.2).
    let databases = match start_databases(&config, &log, server_config.realm_id) {
        Ok(databases) => databases,
        Err(code) => return code,
    };
    let mut initial = match load_initial_world_settings(&config, &server_config, &databases, &log) {
        Ok(initial) => initial,
        Err(code) => return code,
    };
    let _characters_db = &databases.characters; // character slice consumes this
    let auth_backend: Arc<dyn AuthBackend> = Arc::new(MysqlAuthBackend {
        db: Arc::clone(&databases.login),
    });

    let bind = (server_config.bind_ip, server_config.port);
    let listener = match TcpListener::bind(bind).await {
        Ok(listener) => listener,
        Err(err) => {
            log.out(
                Level::Error,
                &format!("Failed to bind {}:{}: {err}", bind.0, bind.1),
            );
            return ExitCode::from(ERROR_EXIT_CODE);
        }
    };
    log.out(
        Level::Minimal,
        &format!(
            "World server listening on {}:{} (realm {})",
            bind.0, bind.1, server_config.realm_id
        ),
    );

    let Some(pidfile) = write_pid_file(&config, &log) else {
        return ExitCode::from(ERROR_EXIT_CODE);
    };

    let char_queries: Arc<dyn CharQueries> = Arc::new(MysqlCharQueries {
        db: Arc::clone(&databases.characters),
        login: Arc::clone(&databases.login),
        realm_id: server_config.realm_id,
    });
    // RA remote console: cloned table/strings (the originals move into
    // the world below) and bound only when `Ra.Enable` is set — default
    // off, nothing listens otherwise.
    let ra_server = build_ra_server(&server_config, &initial, &databases, &log);
    let soap_server = build_soap_server(&server_config, &initial, &databases, &log);
    // Local stdin console: cloned table/strings (the originals move into
    // the world below), kept only when `Console.Enable` is set — default
    // off, nothing spawns otherwise.
    let console_state = server_config
        .console_enable
        .then(|| mangosd::console::ConsoleServer {
            table: Arc::new(initial.initial_commands.clone()),
            strings: Arc::new(initial.strings.clone()),
            log: Arc::clone(&log),
            beep: config.bool_default("BeepAtStart", true),
        });
    let world_deps = build_world_deps(&databases, &mut initial, &char_queries);
    let (world_tx, _world_handle, world_health) = spawn_world(
        server_config.clone(),
        Arc::clone(&log),
        initial.strings,
        world_deps,
    );
    let realm_id_for_shutdown = server_config.realm_id;
    spawn_watchdog(Arc::clone(&log), Arc::clone(&world_health));
    let start_time = match publish_realm_online(&databases, &server_config, &log) {
        Ok(t) => t,
        Err(code) => return code,
    };
    spawn_uptime_refresh(
        Arc::clone(&databases.login),
        &server_config,
        world_health,
        start_time,
    );
    let deps = Arc::new(ConnectionDeps {
        config: Arc::new(server_config),
        backend: auth_backend,
        char_queries,
        world: world_tx,
        log: Arc::clone(&log),
        server_addresses: Arc::new(default_server_addresses()),
    });
    let session_counter = Arc::new(AtomicU64::new(1));

    if let Some(ra) = ra_server {
        tokio::spawn(async move { mangosd::remote_admin::serve_ra(ra).await });
    }
    // SOAP remote admin: same default-off gate as RA —
    // `build_soap_server` returns `None` unless `SOAP.Enabled` is set.
    if let Some(soap) = soap_server {
        tokio::spawn(async move { mangosd::soap::serve_soap(soap).await });
    }
    // Local stdin console: same default-off gate — `console_state` is
    // `None` unless `Console.Enable` is set.
    if let Some(server) = console_state {
        std::thread::spawn(move || mangosd::console::serve_console_blocking(server));
    }

    let exit_code = accept_loop(listener, deps, session_counter, &log).await;

    // Set server offline in realmlist.
    if let Err(e) = databases.login.set_realm_offline(realm_id_for_shutdown) {
        log.out(Level::Error, &format!("realm offline publish failed: {e}"));
    }
    if !pidfile.is_empty() {
        let _ = std::fs::remove_file(&pidfile);
    }
    ExitCode::from(exit_code)
}

#[cfg(unix)]
async fn sigterm() {
    match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
        Ok(mut stream) => {
            stream.recv().await;
        }
        Err(_) => std::future::pending::<()>().await,
    }
}

#[cfg(not(unix))]
async fn sigterm() {
    std::future::pending::<()>().await
}
