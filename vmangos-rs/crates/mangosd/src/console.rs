//! Local stdin console (`vmangos/src/mangosd/CliRunnable.cpp`,
//! `Master.cpp:213-220`).
//!
//! Slice 3 of the admin-surfaces epic (JEF-55): the config gate and
//! fork-exact line/prompt/no-auth/availability semantics. Command
//! rendering reuses the shared slice-1 executor seam
//! (`remote_admin::render_ra_command` over the shared `CommandTable`
//! at the fork's `SEC_CONSOLE` level): every known-and-available
//! command renders the fork's handler-false text, exactly like RA,
//! because live world-thread dispatch (the `CliCommandHolder` queue
//! plus `World::ProcessCliCommands`, `World.cpp:2830-2844`) has no
//! Rust counterpart yet. That live dispatch stays the named
//! remainder for all three surfaces.
//!
//! Fork-exact notes: no authentication — stdin is trusted, so every
//! line runs as account 0 at `SEC_CONSOLE`
//! (`CliRunnable.cpp:159`); availability is
//! `CliHandler::isAvailable` (`Chat.cpp:3374-3381`: console-only
//! commands plus the level floor, no RBAC masks).
//!
//! Gate note: the fork reads `Console.Enable` with default **true**
//! (`Master.cpp:213,215`) and the dist template sets
//! `Console.Enable = 1`. The Rust gate defaults **off**: the
//! droplet pins `Console.Enable = 0`, nothing is enabled there,
//! and no deploy change rides along.

use std::sync::Arc;

use mangos_log::{Level, Log};
use mangos_world_data::strings::MangosStrings;

use crate::commands::{Command, CommandTable};
use crate::remote_admin::{self, RaCommandOutcome};
use crate::security;

/// `mangos>` (`CliRunnable.cpp:62-64`, `commandFinished`): printed
/// after every command reply. The reply text itself already ends in
/// `\r\n` (the shared seam renders `SendSysMessage` output), so the
/// prompt follows it directly, exactly like the fork.
pub const CONSOLE_PROMPT: &str = "mangos>";
/// First prompt (`CliRunnable.cpp:95-97`): a leading newline, then
/// the prompt.
pub const CONSOLE_FIRST_PROMPT: &str = "\nmangos>";
/// `char commandbuf[256]` (`CliRunnable.cpp:89`): `fgets` reads at
/// most 255 content bytes plus the terminator.
pub const CONSOLE_LINE_CAP: usize = 256;
/// Max content bytes per line: the cap minus the `fgets`
/// terminator.
pub const CONSOLE_LINE_MAX: usize = CONSOLE_LINE_CAP - 1;
/// `BeepAtStart` bell (`CliRunnable.cpp:92-93`): `\a`, gated on the
/// `BeepAtStart` key (default true).
pub const CONSOLE_BEEP: &str = "\u{7}";

/// `Console.Enable` (`Master.cpp:213-220`): the stdin console
/// thread only starts when set — Rust default off, nothing spawns
/// otherwise.
#[derive(Clone, Copy, Debug)]
pub struct ConsoleConfig {
    /// `Console.Enable` (Rust default false; the fork code defaults
    /// true and the dist sets 1 — the droplet pins 0 and stays).
    pub enable: bool,
}

impl ConsoleConfig {
    /// Closed default: disabled, nothing spawns.
    #[must_use]
    pub fn default_closed() -> Self {
        Self { enable: false }
    }
}

/// Fork-exact stdin line intake (`CliRunnable.cpp:135-150`): the
/// raw line is capped at 255 content bytes (the `fgets` buffer),
/// the command ends at the first `\r` or `\n`, an empty command
/// re-prompts (`None`), and a console-to-UTF-8 conversion failure
/// re-prompts too (`None` here via `from_utf8`).
///
/// Named remainder: an over-long line truncates to its first 255
/// content bytes; the fork's `fgets` continuation (the remainder
/// arriving as the next command) is not modeled — typed console
/// lines never reach that size in practice.
#[must_use]
pub fn sanitize_console_line(raw: &[u8]) -> Option<String> {
    let capped = &raw[..raw.len().min(CONSOLE_LINE_MAX)];
    let end = capped
        .iter()
        .position(|byte| *byte == b'\r' || *byte == b'\n')
        .unwrap_or(capped.len());
    if end == 0 {
        return None;
    }
    String::from_utf8(capped[..end].to_vec()).ok()
}

/// Console availability (`CliHandler::isAvailable`,
/// `Chat.cpp:3374-3381`): console-only commands with the level
/// floor met. The console always runs at `SEC_CONSOLE`
/// (`CliRunnable.cpp:159`), so this is the shared RA check pinned
/// at console level — no RBAC masks, exactly like the fork.
#[must_use]
pub fn console_is_available(cmd: &Command) -> bool {
    remote_admin::ra_is_available(cmd, security::CONSOLE)
}

/// Console dispatch for one sanitized line: `..`/`!!` lines are
/// silently accepted (`ParseCommands`, `Chat.cpp`), everything else
/// renders through the shared RA executor at account 0 /
/// `SEC_CONSOLE`, with the GM audit line naming the `Console`
/// transport (`Chat.cpp:1369-1373`: account 0 logs
/// `[Account: 0 from Console]`, where RA logs `RA-connection`).
#[must_use]
pub fn render_console_command(
    table: &CommandTable,
    resolve: &dyn Fn(i32) -> String,
    line: &str,
) -> RaCommandOutcome {
    if line.starts_with("..") || line.starts_with("!!") {
        return RaCommandOutcome {
            text: String::new(),
            success: true,
            gm_log: None,
        };
    }
    let outcome = remote_admin::render_ra_command(table, resolve, 0, security::CONSOLE, line);
    let gm_log = outcome
        .gm_log
        .map(|log| log.replace("from RA-connection", "from Console"));
    RaCommandOutcome { gm_log, ..outcome }
}

/// Owned console state for the reader thread (mirrors `RaServer` /
/// `SoapServer`: the table/strings originals move into the world,
/// so the thread holds clones).
#[derive(Clone)]
pub struct ConsoleServer {
    pub table: Arc<CommandTable>,
    pub strings: Arc<MangosStrings>,
    pub log: Arc<Log>,
    /// `BeepAtStart` (default true, `CliRunnable.cpp:92-93`).
    pub beep: bool,
}

/// Blocking stdin console (`CliRunnable::operator()`,
/// `CliRunnable.cpp:85-169`, minus the world queue): the
/// `BeepAtStart` bell, the first prompt, then one
/// sanitize/render/print/prompt turn per line. EOF ends the reader
/// loop (the fork calls `World::StopNow(SHUTDOWN_EXIT_CODE)` there;
/// signalling shutdown from this thread rides with the live
/// world-dispatch seam, the shared named remainder).
///
/// The owned state is load-bearing: the detached reader thread
/// needs `'static` captures, so by-value is required here, like the
/// `DbActor` spawns.
#[allow(clippy::needless_pass_by_value)]
pub fn serve_console_blocking(server: ConsoleServer) {
    use std::io::{BufRead, Write as _};

    if server.beep {
        print!("{CONSOLE_BEEP}");
        let _ = std::io::stdout().flush();
    }
    print!("{CONSOLE_FIRST_PROMPT}");
    let _ = std::io::stdout().flush();
    let stdin = std::io::stdin();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        let Some(command) = sanitize_console_line(line.as_bytes()) else {
            print!("{CONSOLE_PROMPT}");
            let _ = std::io::stdout().flush();
            continue;
        };
        // `World::ProcessCliCommands` (`World.cpp:2834`).
        server
            .log
            .out(Level::Debug, "CLI command under processing...");
        let outcome = render_console_command(
            &server.table,
            &|entry| {
                server
                    .strings
                    .get(entry)
                    .map_or(String::new(), |text| text.text(0).to_owned())
            },
            &command,
        );
        if let Some(gm) = outcome.gm_log {
            server.log.out(Level::Basic, &gm);
        }
        // `commandFinished` ignores the success symbol on the
        // console path — the reply text plus the prompt is the
        // whole frame.
        print!("{}{CONSOLE_PROMPT}", outcome.text);
        let _ = std::io::stdout().flush();
    }
}
