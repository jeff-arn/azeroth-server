//! Local stdin console regression (JEF-55 slice 3).
//!
//! Fork-exact pins for the config gate (`Master.cpp:213-220`),
//! the stdin line/prompt framing (`CliRunnable.cpp:85-169`), the
//! no-auth account-0/`SEC_CONSOLE` dispatch, and the
//! `CliHandler::isAvailable` availability shared with RA/SOAP.
//! Rendering reuses the shared executor seam, so pins assert the
//! console transport audit line (`Chat.cpp:1369-1373`).
//! Fixture input is literal protocol text only; no credentials.

use mangos_config::Config;
use mangosd::commands::{Command, CommandTable};
use mangosd::console::{
    CONSOLE_BEEP, CONSOLE_FIRST_PROMPT, CONSOLE_LINE_CAP, CONSOLE_LINE_MAX, CONSOLE_PROMPT,
    ConsoleConfig, console_is_available, render_console_command, sanitize_console_line,
};
use mangosd::remote_admin::ra_is_available;
use mangosd::{ServerConfig, security};

fn cfg(text: &str) -> Config {
    Config::parse(text.as_bytes())
}

/// Test lang resolver: visible markers instead of DB text.
fn resolve(entry: i32) -> String {
    format!("<L{entry}>")
}

#[test]
fn console_gate_defaults_off_fork_exact() {
    // The fork code defaults `Console.Enable` to true
    // (`Master.cpp:213,215`) and the dist sets 1; the Rust gate
    // defaults off so the droplet (`Console.Enable = 0`) starts
    // nothing new.
    assert!(!ConsoleConfig::default_closed().enable);
    let server = ServerConfig::from_config(&cfg("RealmID = 1\n"));
    assert!(!server.console_enable);
    let pinned = ServerConfig::from_config(&cfg("RealmID = 1\nConsole.Enable = 0\n"));
    assert!(!pinned.console_enable);
}

#[test]
fn console_gate_reads_enable() {
    let server = ServerConfig::from_config(&cfg("RealmID = 1\nConsole.Enable = 1\n"));
    assert!(server.console_enable);
}

#[test]
fn console_prompts_and_line_cap_are_fork_exact() {
    // `commandFinished` / first prompt (`CliRunnable.cpp:62-97`).
    assert_eq!(CONSOLE_PROMPT, "mangos>");
    assert_eq!(CONSOLE_FIRST_PROMPT, "\nmangos>");
    // `char commandbuf[256]` (`CliRunnable.cpp:89`).
    assert_eq!(CONSOLE_LINE_CAP, 256);
    assert_eq!(CONSOLE_LINE_MAX, 255);
    // `BeepAtStart` bell (`CliRunnable.cpp:92-93`).
    assert_eq!(CONSOLE_BEEP, "\u{7}");
}

#[test]
fn console_sanitize_matches_cli_runnable() {
    // The command ends at the first `\r` or `\n`
    // (`CliRunnable.cpp:138-143`).
    assert_eq!(sanitize_console_line(b"help\r\n"), Some("help".to_owned()));
    assert_eq!(
        sanitize_console_line(b"help\ntrailing"),
        Some("help".to_owned())
    );
    // An empty command re-prompts without dispatch
    // (`CliRunnable.cpp:146-150`).
    assert_eq!(sanitize_console_line(b""), None);
    assert_eq!(sanitize_console_line(b"\r\n"), None);
    // A console-to-UTF-8 conversion failure re-prompts too
    // (`CliRunnable.cpp:153-157`).
    assert_eq!(sanitize_console_line(&[0xFF, 0xFE]), None);
    // Over-long lines truncate to the first 255 content bytes
    // (the `fgets` buffer minus its terminator).
    let long = vec![b'a'; 300];
    let line = sanitize_console_line(&long).expect("truncated line dispatches");
    assert_eq!(line.len(), CONSOLE_LINE_MAX);
    assert!(line.bytes().all(|byte| byte == b'a'));
}

#[test]
fn console_silent_double_prefix() {
    // `..`/`!!` lines are silently accepted (`ParseCommands`,
    // `Chat.cpp`): no output, no audit, success.
    for line in ["..help", "!!help", "..", "!!"] {
        let outcome = render_console_command(&CommandTable::new(), &resolve, line);
        assert!(outcome.text.is_empty(), "line {line}");
        assert!(outcome.success, "line {line}");
        assert!(outcome.gm_log.is_none(), "line {line}");
    }
}

fn all_commands(table: &CommandTable) -> Vec<&Command> {
    fn walk<'a>(nodes: &'a [Command], out: &mut Vec<&'a Command>) {
        for node in nodes {
            out.push(node);
            walk(&node.children, out);
        }
    }
    let mut out = Vec::new();
    walk(table.roots(), &mut out);
    out
}

#[test]
fn console_availability_is_cli_handler_exact() {
    // The console always runs at `SEC_CONSOLE`
    // (`CliRunnable.cpp:159`), so availability is the shared RA
    // check pinned at console level for every command in the table.
    let table = CommandTable::new();
    let mut saw_console = false;
    let mut saw_non_console = false;
    for cmd in all_commands(&table) {
        assert_eq!(
            console_is_available(cmd),
            ra_is_available(cmd, security::CONSOLE),
            "command {}",
            cmd.full_name
        );
        if cmd.allow_console {
            assert!(console_is_available(cmd), "command {}", cmd.full_name);
            saw_console = true;
        } else {
            assert!(!console_is_available(cmd), "command {}", cmd.full_name);
            saw_non_console = true;
        }
    }
    assert!(saw_console && saw_non_console);
}

#[test]
fn console_render_unknown_unavailable_and_dot_prefix() {
    let table = CommandTable::new();
    let unknown = render_console_command(&table, &resolve, "nosuchcommandxyz");
    assert_eq!(unknown.text, "<L6>\r\n");
    assert!(!unknown.success);
    assert!(unknown.gm_log.is_none());

    // A non-console command is unavailable even at `SEC_CONSOLE`
    // (`CliHandler::isAvailable`, `Chat.cpp:3374-3381`), not
    // unknown — and denial writes no audit line.
    let non_console = all_commands(&table)
        .into_iter()
        .find(|cmd| !cmd.allow_console)
        .expect("table has a non-console command");
    let denied = render_console_command(&table, &resolve, &non_console.full_name);
    assert_eq!(denied.text, "<L50>\r\n");
    assert!(!denied.success);
    assert!(denied.gm_log.is_none());

    // `.`/`!` prefixes are optional on the console path.
    let plain = render_console_command(&table, &resolve, "help");
    let dotted = render_console_command(&table, &resolve, ".help");
    assert_eq!(plain.text, dotted.text);
    assert!(plain.success);
}

#[test]
fn console_dispatch_needs_no_auth_at_account_zero() {
    // No login: a console GM command renders through the shared
    // seam at account 0 / `SEC_CONSOLE`, and the audit line names
    // the `Console` transport (`Chat.cpp:1369-1373`), never
    // `RA-connection`.
    let table = CommandTable::new();
    let leaf = all_commands(&table)
        .into_iter()
        .find(|cmd| {
            cmd.allow_console
                && cmd.children.is_empty()
                && !cmd.name.is_empty()
                && cmd.security > security::PLAYER
        })
        .expect("table has a console GM leaf command");
    let outcome = render_console_command(&table, &resolve, &leaf.full_name);
    let gm = outcome.gm_log.expect("GM command audits");
    assert_eq!(
        gm,
        format!("Command: {} [Account: 0 from Console]", leaf.full_name)
    );
    assert!(!gm.contains("RA-connection"));
}
