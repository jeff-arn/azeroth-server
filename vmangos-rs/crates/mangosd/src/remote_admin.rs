//! RA remote console (`vmangos/src/mangosd/remote/RemoteAccess/`).
//!
//! Slice 1 of the admin-surfaces epic (JEF-55): the config gate,
//! the TCP listener, the line protocol, and fork-exact
//! authentication. Authenticated command dispatch covers the
//! fork's `ExecuteCommand` shape for the paths that need no
//! world state (`Unknown`, `UnknownSubcommand`, unavailable,
//! `help`/`commands`, and the handler-false help/syntax text);
//! live handler execution over RA (bot families and future
//! handlers) is the named slice-2 remainder.
//!
//! Fork sources: `RASocket.h` / `RASocket.cpp` (state machine,
//! prompts, framing), `Master.cpp:102-122,223` (gate + bind),
//! `Chat.cpp` `CliHandler` (RA availability = `AllowConsole` +
//! level, no RBAC) and `ChatHandler::ExecuteCommand` /
//! `ParseCommands` (dispatch shape, `+/-` success symbol =
//! `!HasSentErrorMessage()`), `AccountMgr.cpp`
//! (`CheckPassword` verifier check, `GetSecurity` max rule).

use std::net::IpAddr;
use std::sync::Arc;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use mangos_log::{Level, Log};
use mangos_protocol::srp::{bn_from_hex, calculate_verifier, sha_pass_hash};
use mangos_world_data::strings::MangosStrings;

use crate::commands::{
    Command, CommandTable, HelpLine, LANG_CMD_SYNTAX, LANG_COMMAND_UNAVAILABLE, LANG_NO_CMD,
    LANG_NO_SUBCMD, LANG_SUBCMDS_LIST, SearchResult,
};
use crate::security;
use mangos_db::world_auth::RaAccountRow;

/// `PROMPT` (`RASocket.cpp:34`): appended after the login line
/// and every command reply.
pub const RA_PROMPT: &str = "mangos>";
/// Line terminator (`NEWLINE`, `RASocket.cpp:33`).
pub const RA_NEWLINE: &str = "\r\n";
/// `MAX_INPUT_BUFFER_SIZE_WHILE_UNAUTHENTICATED`
/// (`RASocket.h:51`): a longer line-free buffer closes the
/// connection before auth.
pub const MAX_UNAUTH_BUFFER: usize = 128;
/// Exact-length line that trips the terminal-limit warning
/// (`RASocket.cpp:79`).
pub const LINE_WARN_LEN: usize = 4095;
/// First-packet telnet negotiation lead byte; the fork answers
/// `{0xFF, 0xF0}` and consumes no line (`RASocket.cpp:103-114`).
pub const TELNET_NEGOTIATE: u8 = 0xFF;
/// Telnet negotiation reply bytes.
pub const TELNET_NEGOTIATE_REPLY: [u8; 2] = [0xFF, 0xF0];
/// `LANG_RA_USER` (`Language.h:90`): username prompt entry.
pub const LANG_RA_USER: i32 = 61;
/// `LANG_RA_PASS` (`Language.h:91`): password prompt entry.
pub const LANG_RA_PASS: i32 = 62;
/// Success reply (`RASocket.cpp:198`).
pub const LOGGED_IN_REPLY: &str = "+Logged in.\r\n mangos>";
/// Failure reply, then disconnect (`RASocket.cpp:202`).
pub const AUTH_FAILED_REPLY: &str =
    "-Authentication failed. Verify username, password and required accountLevel.\r\n";
/// Idle reply to an empty authenticated line
/// (`RASocket.cpp:211-214`).
pub const EMPTY_LINE_REPLY: &str = " mangos>";

/// Listener endpoint (`Master.cpp:102-106,223`): bound only
/// when `enable` (`Ra.Enable`, default false).
#[derive(Clone, Copy, Debug)]
pub struct RaEndpoint {
    /// `Ra.Enable` (default false).
    pub enable: bool,
    /// `Ra.IP` (default `0.0.0.0`).
    pub bind_ip: IpAddr,
    /// `Ra.Port` (default 3443).
    pub port: u16,
}

/// Fork-exact line split (`RASocket.cpp:72-84`): the line ends
/// at the first `\r` or `\n` (`find_first_of`), and the buffer
/// advances past the terminator *plus one more byte*
/// (`erase(0, pos + NEWLINE.size())`, size 2).
#[must_use]
pub fn split_fork_line(buffer: &mut Vec<u8>) -> Option<Vec<u8>> {
    let pos = buffer
        .iter()
        .position(|byte| *byte == b'\r' || *byte == b'\n')?;
    let line = buffer[..pos].to_vec();
    let drain_end = (pos + 2).min(buffer.len());
    buffer.drain(..drain_end);
    Some(line)
}

/// Outcome of the fork's `HandleInput_GotUsername` chain
/// (`RASocket.cpp:152-205`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RaAuthDecision {
    /// All three checks passed; `security` is the effective
    /// level (promoted to `SEC_CONSOLE` for unrestricted
    /// administrators, `RASocket.cpp:187-191`).
    Accept { account_id: u32, security: u8 },
    /// Unknown user, wrong password, or below `Ra.MinLevel`.
    Reject,
}

/// Fork-exact RA auth: unknown user rejects (`GetId == 0`),
/// then the SRP verifier check (`CheckPassword`, which hashes
/// `UPPER(username):UPPER(password)`), then the
/// `Ra.MinLevel` floor (`GetSecurity`), then the unrestricted
/// administrator promotion to `SEC_CONSOLE`.
#[must_use]
pub fn decide_ra_auth(
    username: &str,
    password: &str,
    account: Option<&RaAccountRow>,
    min_level: u8,
    restricted: bool,
) -> RaAuthDecision {
    let Some(account) = account else {
        return RaAuthDecision::Reject;
    };
    let salt = bn_from_hex(&account.salt_hex).unwrap_or_default();
    let expected = calculate_verifier(&sha_pass_hash(username, password), &salt);
    let stored = bn_from_hex(&account.verifier_hex).unwrap_or_default();
    if expected != stored {
        return RaAuthDecision::Reject;
    }
    if account.security < min_level {
        return RaAuthDecision::Reject;
    }
    let effective = if account.security >= security::ADMINISTRATOR && !restricted {
        security::CONSOLE
    } else {
        account.security
    };
    RaAuthDecision::Accept {
        account_id: account.id,
        security: effective,
    }
}

/// Default-locale text for a `mangos_string` entry (the RA
/// prompts 61/62); missing entries render as the empty string
/// like the fork's miss path.
#[must_use]
pub fn ra_prompt_text(strings: &MangosStrings, entry: i32) -> String {
    strings
        .get(entry)
        .map_or(String::new(), |text| text.text(0).to_owned())
}

/// RA availability (`CliHandler::isAvailable`,
/// `Chat.cpp:3374-3381`): console commands only, level floor.
/// Unlike the session variant this deliberately ignores RBAC
/// grant/ban masks, exactly like the fork.
#[must_use]
pub fn ra_is_available(cmd: &Command, security: u8) -> bool {
    cmd.allow_console && security >= cmd.security
}

/// `CliHandler::SendSysMessage` (`Chat.cpp:3384-3388`): one
/// message plus `"\r\n"`. Missing lang entries render as the
/// empty string (the fork's `GetMangosString` miss path).
fn emit_lang(out: &mut String, resolve: &dyn Fn(i32) -> String, entry: i32) {
    out.push_str(&resolve(entry));
    out.push_str(RA_NEWLINE);
}

/// `PSendSysMessage(LANG_*, arg)`: single `%s` substitution,
/// like the world actor's `send_sys_lang_arg`.
fn emit_lang_arg(out: &mut String, resolve: &dyn Fn(i32) -> String, entry: i32, arg: &str) {
    out.push_str(&resolve(entry).replacen("%s", arg, 1));
    out.push_str(RA_NEWLINE);
}

fn emit_text(out: &mut String, text: &str) {
    out.push_str(text);
    out.push_str(RA_NEWLINE);
}

fn emit_help_output(out: &mut String, resolve: &dyn Fn(i32) -> String, lines: &[HelpLine]) {
    for line in lines {
        match line {
            HelpLine::Lang(entry) => emit_lang(out, resolve, *entry),
            HelpLine::LangArg(entry, arg) => emit_lang_arg(out, resolve, *entry, arg),
            HelpLine::Text(text) => emit_text(out, text),
        }
    }
}

/// Authenticated command reply: the rendered output, the
/// fork's `+/-` success symbol (`!HasSentErrorMessage()`,
/// `World.cpp:2842-2843`), and the optional GM audit line
/// (`sLog.Player(..., "Command: %s [Account: %u from %s]")`
/// for `SecurityLevel > SEC_PLAYER`, `Chat.cpp:1359-1373` —
/// RA has no player position, so only the account part
/// applies).
pub struct RaCommandOutcome {
    pub text: String,
    pub success: bool,
    pub gm_log: Option<String>,
}

/// `ParseCommands` console path + `ExecuteCommand`
/// (`Chat.cpp:1341-1420,1495-1535`) for an authenticated RA
/// line. The `.`/`!` prefix is optional and `..`/`!!` lines
/// are silently accepted. `help`/`commands` render through
/// the shared table; every other available command takes the
/// fork's handler-false path (help text or `LANG_CMD_SYNTAX`
/// plus the subcommand list) because live handler execution
/// over RA is the slice-2 remainder.
#[must_use]
pub fn render_ra_command(
    table: &CommandTable,
    resolve: &dyn Fn(i32) -> String,
    account_id: u32,
    security: u8,
    line: &str,
) -> RaCommandOutcome {
    if line.starts_with("..") || line.starts_with("!!") {
        return RaCommandOutcome {
            text: String::new(),
            success: true,
            gm_log: None,
        };
    }
    let text = line
        .strip_prefix('.')
        .or_else(|| line.strip_prefix('!'))
        .unwrap_or(line);
    let outcome = table.find(text, false);
    let mut reply = String::new();
    match outcome.result {
        SearchResult::Unknown => {
            emit_lang(&mut reply, resolve, LANG_NO_CMD);
            return RaCommandOutcome {
                text: reply,
                success: false,
                gm_log: None,
            };
        }
        SearchResult::UnknownSubcommand => {
            emit_lang(&mut reply, resolve, LANG_NO_SUBCMD);
            if let Some(parent) = table.get(&outcome.path) {
                let help =
                    table.help_for_in_console(&parent.children, &outcome.tail, false, security);
                emit_help_output(&mut reply, resolve, &help.lines);
            }
            return RaCommandOutcome {
                text: reply,
                success: false,
                gm_log: None,
            };
        }
        SearchResult::Ok => {}
    }
    let Some(cmd) = table.get(&outcome.path).cloned() else {
        emit_lang(&mut reply, resolve, LANG_NO_CMD);
        return RaCommandOutcome {
            text: reply,
            success: false,
            gm_log: None,
        };
    };
    if !ra_is_available(&cmd, security) {
        emit_lang(&mut reply, resolve, LANG_COMMAND_UNAVAILABLE);
        return RaCommandOutcome {
            text: reply,
            success: false,
            gm_log: None,
        };
    }
    let full_name = if outcome.tail.is_empty() {
        cmd.full_name.clone()
    } else {
        format!("{} {}", cmd.full_name, outcome.tail)
    };
    let gm_log = (cmd.security > security::PLAYER)
        .then(|| format!("Command: {full_name} [Account: {account_id} from RA-connection]"));
    let (text, success) =
        render_available_command(table, resolve, &cmd, &outcome.tail, &outcome.path, security);
    RaCommandOutcome {
        text,
        success,
        gm_log,
    }
}

/// Known-and-available command (`CHAT_COMMAND_OK` arm,
/// `Chat.cpp:1346-1418`): `help`/`commands` render through the
/// shared table; every other command takes the handler-false
/// path until live RA dispatch lands (slice 2).
fn render_available_command(
    table: &CommandTable,
    resolve: &dyn Fn(i32) -> String,
    cmd: &Command,
    tail: &str,
    path: &[usize],
    security: u8,
) -> (String, bool) {
    // `HandleHelpCommand` / `HandleCommandsCommand` render
    // purely; everything else takes the handler-false path
    // until live RA dispatch lands (slice 2).
    let mut reply = String::new();
    if cmd.full_name == "help" {
        if tail.is_empty() {
            let first = table.help_for_console("help", security);
            emit_help_output(&mut reply, resolve, &first.lines);
            let second = table.help_for_console("", security);
            emit_help_output(&mut reply, resolve, &second.lines);
            return (reply, true);
        }
        let help = table.help_for_console(tail, security);
        let found = help.found;
        emit_help_output(&mut reply, resolve, &help.lines);
        if !found {
            emit_lang(&mut reply, resolve, LANG_NO_CMD);
        }
        return (reply, found);
    }
    if cmd.full_name == "commands" {
        let help = table.help_for_console("", security);
        let found = help.found;
        emit_help_output(&mut reply, resolve, &help.lines);
        return (reply, found);
    }
    if cmd.help.is_empty() {
        emit_lang(&mut reply, resolve, LANG_CMD_SYNTAX);
    } else {
        emit_text(&mut reply, &cmd.help);
    }
    let show = if cmd.name.is_empty() && path.len() > 1 {
        table.get(&path[..path.len() - 1])
    } else {
        table.get(path)
    };
    if let Some(show) = show
        && !show.children.is_empty()
        && let Some(list) = table.subcommand_list_console(&show.children, security)
    {
        emit_lang_arg(&mut reply, resolve, LANG_SUBCMDS_LIST, show.name);
        emit_text(&mut reply, &list);
    }
    (reply, false)
}

/// Blocking account lookup for the password step. Implemented
/// in `main.rs` over the login DB; driver failures degrade to
/// `None` (reject), like the fork's null-`QueryResult` path.
pub trait RaAccountLookup: Send + Sync {
    fn lookup(&self, username: &str) -> Option<RaAccountRow>;
}

/// Connection states (`RASocket::ConnectionState`,
/// `RASocket.h:40-46`).
#[derive(Clone, Debug)]
enum RaPhase {
    Fresh,
    GotUsername { username: String },
    Authenticated { account_id: u32, security: u8 },
}

/// Owned RA server state for the accept loop.
#[derive(Clone)]
pub struct RaServer {
    pub endpoint: RaEndpoint,
    pub min_level: u8,
    pub restricted: bool,
    pub motd: String,
    pub user_prompt: String,
    pub pass_prompt: String,
    pub table: Arc<CommandTable>,
    pub strings: Arc<MangosStrings>,
    pub store: Arc<dyn RaAccountLookup>,
    pub log: Arc<Log>,
}

impl RaServer {
    /// Lang text at the default locale (`CliHandler` uses the
    /// default DBC locale index); missing entries render as
    /// the empty string like the fork's miss path.
    #[must_use]
    pub fn resolve(&self, entry: i32) -> String {
        self.strings
            .get(entry)
            .map_or(String::new(), |text| text.text(0).to_owned())
    }
}

/// Bind and serve RA (`SetupRemoteAccessServer`,
/// `Master.cpp:102-122`): a bind failure is logged and the
/// server continues without RA, exactly like the fork's
/// null-`raServer` path.
pub async fn serve_ra(server: RaServer) {
    let address = (server.endpoint.bind_ip, server.endpoint.port);
    let listener = match TcpListener::bind(address).await {
        Ok(listener) => listener,
        Err(err) => {
            server.log.out(
                Level::Error,
                &format!(
                    "MaNGOS RA can not bind to port {} on {}: {err}",
                    server.endpoint.port, server.endpoint.bind_ip
                ),
            );
            return;
        }
    };
    server.log.out(
        Level::Minimal,
        &format!(
            "Starting Remote access listener on {}:{}",
            server.endpoint.bind_ip, server.endpoint.port
        ),
    );
    loop {
        match listener.accept().await {
            Ok((stream, _)) => {
                tokio::spawn(run_ra_connection(stream, server.clone()));
            }
            Err(err) => {
                server
                    .log
                    .out(Level::Error, &format!("RA accept failed: {err}"));
            }
        }
    }
}

/// One RA connection (`RASocket::Start` +
/// `DoRecvIncomingData` + `HandleInput`): welcome,
/// telnet-probe answer, three-state line machine, fork-exact
/// splits and caps.
async fn run_ra_connection(mut stream: TcpStream, server: RaServer) {
    let peer = stream
        .peer_addr()
        .map_or_else(|_| String::new(), |addr| addr.to_string());
    let welcome = format!("{}{}{}", server.motd, RA_NEWLINE, server.user_prompt);
    if stream.write_all(welcome.as_bytes()).await.is_err() {
        return;
    }
    let mut pending: Vec<u8> = Vec::new();
    let mut negotiated = false;
    let mut phase = RaPhase::Fresh;
    let mut chunk = [0u8; 1024];
    loop {
        if let Some(raw) = split_fork_line(&mut pending) {
            if raw.len() == LINE_WARN_LEN {
                server.log.out(
                    Level::Error,
                    &format!(
                        "[{peer}] A default telnet terminal only allows 4096 characters per line. This command could be executed incorrectly!"
                    ),
                );
            }
            let line = String::from_utf8_lossy(&raw).into_owned();
            if !handle_ra_line(&server, &mut stream, &peer, &mut phase, line).await {
                return;
            }
            continue;
        }
        if !matches!(phase, RaPhase::Authenticated { .. }) && pending.len() > MAX_UNAUTH_BUFFER {
            server.log.out(
                Level::Error,
                &format!("[{peer}] Unauthenticated connection had too large buffer"),
            );
            return;
        }
        match stream.read(&mut chunk).await {
            Ok(0) | Err(_) => return,
            Ok(n) => {
                if !negotiated {
                    negotiated = true;
                    if chunk[0] == TELNET_NEGOTIATE {
                        if stream.write_all(&TELNET_NEGOTIATE_REPLY).await.is_err() {
                            return;
                        }
                        continue;
                    }
                }
                pending.extend_from_slice(&chunk[..n]);
            }
        }
    }
}

/// One complete line through `HandleInput`
/// (`RASocket.cpp:121-248`): true keeps the connection,
/// false closes it (quit/logout, write failure, auth
/// reject).
async fn handle_ra_line(
    server: &RaServer,
    stream: &mut TcpStream,
    peer: &str,
    phase: &mut RaPhase,
    line: String,
) -> bool {
    match phase {
        RaPhase::Authenticated {
            account_id,
            security,
        } => {
            let (account_id, security) = (*account_id, *security);
            if line.is_empty() {
                return stream.write_all(EMPTY_LINE_REPLY.as_bytes()).await.is_ok();
            }
            if line == "quit" || line == "exit" || line == "logout" {
                return false;
            }
            server.log.out(
                Level::Minimal,
                &format!("[{peer}] Received command: {line}"),
            );
            let outcome = render_ra_command(
                &server.table,
                &|entry| server.resolve(entry),
                account_id,
                security,
                &line,
            );
            if let Some(gm) = outcome.gm_log {
                server.log.out(Level::Basic, &gm);
            }
            let symbol = if outcome.success { "+" } else { "-" };
            let reply = format!("{}{symbol}{RA_PROMPT}", outcome.text);
            stream.write_all(reply.as_bytes()).await.is_ok()
        }
        RaPhase::Fresh => {
            *phase = RaPhase::GotUsername { username: line };
            stream
                .write_all(server.pass_prompt.as_bytes())
                .await
                .is_ok()
        }
        RaPhase::GotUsername { username } => {
            let name = username.clone();
            let lookup_name = name.clone();
            let store = Arc::clone(&server.store);
            let row = tokio::task::spawn_blocking(move || store.lookup(&lookup_name))
                .await
                .unwrap_or(None);
            match decide_ra_auth(
                &name,
                &line,
                row.as_ref(),
                server.min_level,
                server.restricted,
            ) {
                RaAuthDecision::Accept {
                    account_id,
                    security,
                } => {
                    server.log.out(
                        Level::Minimal,
                        &format!("[{peer}] Account {name} has logged in"),
                    );
                    *phase = RaPhase::Authenticated {
                        account_id,
                        security,
                    };
                    stream.write_all(LOGGED_IN_REPLY.as_bytes()).await.is_ok()
                }
                RaAuthDecision::Reject => {
                    server.log.out(
                        Level::Minimal,
                        &format!("[{peer}] Account {name} has failed to log in"),
                    );
                    let _ = stream.write_all(AUTH_FAILED_REPLY.as_bytes()).await;
                    false
                }
            }
        }
    }
}
