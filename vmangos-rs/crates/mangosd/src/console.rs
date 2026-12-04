//! Local stdin console: the config gate and
//! line/prompt/no-auth/availability semantics. Command
//! rendering reuses the shared executor seam
//! (`remote_admin::render_ra_command` over the shared `CommandTable`
//! at `SEC_CONSOLE` level): every known-and-available
//! command renders the handler-false text, exactly like RA,
//! because live world-thread dispatch (the command-holder queue
//! plus world command processing) has no
//! Rust counterpart yet. That live dispatch stays the named
//! remainder for all three surfaces.
//!
//! Notes: no authentication — stdin is trusted, so every
//! line runs as account 0 at `SEC_CONSOLE`;
//! availability is console-only commands plus the level
//! floor, no RBAC masks.
//!
//! Gate note: the config code default for `Console.Enable` is
//! **true** and the dist template sets `Console.Enable = 1`.
//! The Rust gate defaults **off**: deploys pin
//! `Console.Enable = 0`, nothing is enabled there,
//! and no deploy change rides along.

use std::sync::Arc;

use mangos_log::{Level, Log};
use mangos_world_data::strings::MangosStrings;

use crate::commands::{Command, CommandTable};
use crate::remote_admin::{self, RaCommandOutcome};
use crate::security;

/// Console prompt, printed after every command reply. The reply
/// text itself already ends in `\r\n` (the shared seam renders
/// message output), so the prompt follows it directly.
pub const CONSOLE_PROMPT: &str = "mangos>";
/// First prompt: a leading newline, then the prompt.
pub const CONSOLE_FIRST_PROMPT: &str = "\nmangos>";
/// Line buffer (256 bytes): reads take at most 255 content
/// bytes plus the terminator.
pub const CONSOLE_LINE_CAP: usize = 256;
/// Max content bytes per line: the cap minus the read
/// terminator.
pub const CONSOLE_LINE_MAX: usize = CONSOLE_LINE_CAP - 1;
/// Startup bell: `\a`, gated on the `BeepAtStart` key
/// (default true).
pub const CONSOLE_BEEP: &str = "\u{7}";

/// `Console.Enable`: the stdin console thread only starts
/// when set — default off, nothing spawns otherwise.
#[derive(Clone, Copy, Debug)]
pub struct ConsoleConfig {
    /// `Console.Enable` (default false; the dist sets 1,
    /// deploys pin 0).
    pub enable: bool,
}

impl ConsoleConfig {
    /// Closed default: disabled, nothing spawns.
    #[must_use]
    pub fn default_closed() -> Self {
        Self { enable: false }
    }
}

/// Stdin line intake: the raw line is capped at 255 content
/// bytes, the command ends at the first `\r` or `\n`, an empty
/// command re-prompts (`None`), and a console-to-UTF-8 conversion
/// failure re-prompts too (`None` here via `from_utf8`).
///
/// Named remainder: an over-long line truncates to its first 255
/// content bytes; the read continuation (the remainder arriving
/// as the next command) is not modeled — typed console lines
/// never reach that size in practice.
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

/// Console availability: console-only commands with the level
/// floor met. The console always runs at `SEC_CONSOLE`, so this
/// is the shared RA check pinned at console level — no RBAC
/// masks, same as RA.
#[must_use]
pub fn console_is_available(cmd: &Command) -> bool {
    remote_admin::ra_is_available(cmd, security::CONSOLE)
}

/// Console dispatch for one sanitized line: `..`/`!!` lines are
/// silently accepted, everything else renders through the shared
/// RA executor at account 0 / `SEC_CONSOLE`, with the GM audit
/// line naming the `Console` transport (account 0 logs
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

/// Owned console state for the reader thread (like the RA /
/// SOAP servers: the table/strings originals move into the
/// world, so the thread holds clones).
#[derive(Clone)]
pub struct ConsoleServer {
    pub table: Arc<CommandTable>,
    pub strings: Arc<MangosStrings>,
    pub log: Arc<Log>,
    /// Startup bell (default true).
    pub beep: bool,
}

/// Blocking stdin console (minus the world queue): the
/// startup bell, the first prompt, then one
/// sanitize/render/print/prompt turn per line. EOF ends the
/// reader loop (EOF signals shutdown via `SHUTDOWN_EXIT_CODE`;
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
        // Trace each queued line at debug level.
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
        // The success symbol is swallowed on the console path —
        // the reply text plus the prompt is the whole frame.
        print!("{}{CONSOLE_PROMPT}", outcome.text);
        let _ = std::io::stdout().flush();
    }
}
