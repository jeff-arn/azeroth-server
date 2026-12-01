//! RA remote console regression (JEF-55 slice 1).
//!
//! Fork-exact pins for the config gate (`Master.cpp:223`,
//! `RASocket.cpp:38-44,152-205`), the line protocol
//! (`RASocket.cpp:72-84,103-114`), the auth verdicts, the
//! framing bytes, and the `ExecuteCommand` render shape.
//! Fixture credentials are obviously fake and live only in
//! this test.

use std::net::{IpAddr, Ipv4Addr};

use mangos_config::Config;
use mangos_db::world_auth::RaAccountRow;
use mangos_protocol::srp::{bn_from_hex, bn_to_hex, calculate_verifier, sha_pass_hash};
use mangosd::commands::{Command, CommandTable};
use mangosd::remote_admin::{
    AUTH_FAILED_REPLY, EMPTY_LINE_REPLY, LANG_RA_PASS, LANG_RA_USER, LOGGED_IN_REPLY,
    MAX_UNAUTH_BUFFER, RA_NEWLINE, RA_PROMPT, RaAuthDecision, TELNET_NEGOTIATE,
    TELNET_NEGOTIATE_REPLY, decide_ra_auth, render_ra_command, split_fork_line,
};
use mangosd::{ServerConfig, security};

fn cfg(text: &str) -> Config {
    Config::parse(text.as_bytes())
}

/// Test lang resolver: visible markers instead of DB text.
fn resolve(entry: i32) -> String {
    format!("<L{entry}>")
}

#[test]
fn ra_gate_defaults_off_fork_exact() {
    let server = ServerConfig::from_config(&cfg("RealmID = 1\n"));
    assert!(!server.ra_enable);
    assert_eq!(server.ra_bind_ip, IpAddr::V4(Ipv4Addr::UNSPECIFIED));
    assert_eq!(server.ra_port, 3443);
    assert_eq!(server.ra_min_level, security::ADMINISTRATOR);
    assert!(server.ra_restricted);
    assert_eq!(MAX_UNAUTH_BUFFER, 128);
}

#[test]
fn ra_gate_reads_all_keys() {
    let server = ServerConfig::from_config(&cfg("RealmID = 1\n\
         Ra.Enable = 1\n\
         Ra.IP = 127.0.0.1\n\
         Ra.Port = 3444\n\
         Ra.MinLevel = 3\n\
         Ra.Restricted = 0\n"));
    assert!(server.ra_enable);
    assert_eq!(server.ra_bind_ip, IpAddr::V4(Ipv4Addr::LOCALHOST));
    assert_eq!(server.ra_port, 3444);
    assert_eq!(server.ra_min_level, 3);
    assert!(!server.ra_restricted);
}

#[test]
fn ra_deprecated_stricted_alias_wins_when_set() {
    let server = ServerConfig::from_config(&cfg("Ra.Restricted = 0\nRa.Stricted = 1\n"));
    assert!(server.ra_restricted);
    let server = ServerConfig::from_config(&cfg("Ra.Stricted = 0\n"));
    assert!(!server.ra_restricted);
}

#[test]
fn ra_dist_min_account_level_key_is_not_read() {
    // The dist template documents `Ra.MinAccountLevel = 3`,
    // but the fork reads `Ra.MinLevel` (`RASocket.cpp:154`),
    // so the dist key must not move the gate.
    let server = ServerConfig::from_config(&cfg("Ra.MinAccountLevel = 3\n"));
    assert_eq!(server.ra_min_level, security::ADMINISTRATOR);
}

/// Obviously-fake fixture account; the verifier is derived
/// with the same SRP helpers the realmd port uses.
fn fixture_account(security: u8) -> RaAccountRow {
    let salt_hex = "9A7F3C1D5E2B4860F1A2C3D4E5F60718293A4B5C6D7E8F90A1B2C3D4E5F607";
    let salt = bn_from_hex(salt_hex).expect("fixture salt");
    let verifier = calculate_verifier(&sha_pass_hash("RA-TESTUSER", "ra-testpass-9"), &salt);
    RaAccountRow {
        id: 7,
        security,
        salt_hex: salt_hex.to_owned(),
        verifier_hex: bn_to_hex(&verifier),
    }
}

#[test]
fn ra_auth_accepts_exact_credentials() {
    let row = fixture_account(security::ADMINISTRATOR);
    let decision = decide_ra_auth(
        "RA-TESTUSER",
        "ra-testpass-9",
        Some(&row),
        security::ADMINISTRATOR,
        true,
    );
    assert_eq!(
        decision,
        RaAuthDecision::Accept {
            account_id: 7,
            security: security::ADMINISTRATOR,
        }
    );
}

#[test]
fn ra_auth_normalizes_case_like_fork() {
    // `AccountMgr::normalizeString` uppercases both parts
    // before the hash, so mixed case still verifies.
    let row = fixture_account(security::ADMINISTRATOR);
    let decision = decide_ra_auth(
        "ra-testuser",
        "RA-TESTPASS-9",
        Some(&row),
        security::ADMINISTRATOR,
        true,
    );
    assert_eq!(
        decision,
        RaAuthDecision::Accept {
            account_id: 7,
            security: security::ADMINISTRATOR,
        }
    );
}

#[test]
fn ra_auth_rejects_unknown_user_wrong_password_and_low_level() {
    let row = fixture_account(security::ADMINISTRATOR);
    assert_eq!(
        decide_ra_auth(
            "RA-TESTUSER",
            "wrongpass",
            Some(&row),
            security::ADMINISTRATOR,
            true
        ),
        RaAuthDecision::Reject
    );
    assert_eq!(
        decide_ra_auth(
            "RA-TESTUSER",
            "ra-testpass-9",
            None,
            security::ADMINISTRATOR,
            true
        ),
        RaAuthDecision::Reject
    );
    let low = fixture_account(security::GAMEMASTER);
    assert_eq!(
        decide_ra_auth(
            "RA-TESTUSER",
            "ra-testpass-9",
            Some(&low),
            security::ADMINISTRATOR,
            true
        ),
        RaAuthDecision::Reject
    );
    let mut tampered = fixture_account(security::ADMINISTRATOR);
    tampered.verifier_hex = "00".to_owned();
    assert_eq!(
        decide_ra_auth(
            "RA-TESTUSER",
            "ra-testpass-9",
            Some(&tampered),
            security::ADMINISTRATOR,
            true
        ),
        RaAuthDecision::Reject
    );
}

#[test]
fn ra_auth_promotes_unrestricted_admin_to_console() {
    // `RASocket.cpp:187-191`: unrestricted `SEC_ADMINISTRATOR`
    // acts with console level; restricted stays as-is.
    let row = fixture_account(security::ADMINISTRATOR);
    assert_eq!(
        decide_ra_auth(
            "RA-TESTUSER",
            "ra-testpass-9",
            Some(&row),
            security::ADMINISTRATOR,
            false
        ),
        RaAuthDecision::Accept {
            account_id: 7,
            security: security::CONSOLE,
        }
    );
    assert_eq!(
        decide_ra_auth(
            "RA-TESTUSER",
            "ra-testpass-9",
            Some(&row),
            security::ADMINISTRATOR,
            true
        ),
        RaAuthDecision::Accept {
            account_id: 7,
            security: security::ADMINISTRATOR,
        }
    );
}

#[test]
fn ra_line_split_matches_fork_quirks() {
    // `\r\n` split; the fork erases the terminator plus one
    // more byte, so a lone `\n` eats the next byte.
    let mut buffer = b"user\r\npass\r\n".to_vec();
    assert_eq!(split_fork_line(&mut buffer), Some(b"user".to_vec()));
    assert_eq!(buffer, b"pass\r\n");
    let mut buffer = b"a\nbc".to_vec();
    assert_eq!(split_fork_line(&mut buffer), Some(b"a".to_vec()));
    assert_eq!(buffer, b"c");
    let mut buffer = b"a\rb".to_vec();
    assert_eq!(split_fork_line(&mut buffer), Some(b"a".to_vec()));
    assert!(buffer.is_empty());
    let mut buffer = b"partial".to_vec();
    assert_eq!(split_fork_line(&mut buffer), None);
    assert_eq!(buffer, b"partial");
}

#[test]
fn ra_framing_bytes_are_fork_exact() {
    assert_eq!(LOGGED_IN_REPLY, "+Logged in.\r\n mangos>");
    assert_eq!(
        AUTH_FAILED_REPLY,
        "-Authentication failed. Verify username, password and required accountLevel.\r\n"
    );
    assert_eq!(EMPTY_LINE_REPLY, " mangos>");
    assert_eq!(RA_PROMPT, "mangos>");
    assert_eq!(RA_NEWLINE, "\r\n");
    assert_eq!(TELNET_NEGOTIATE, 0xFF);
    assert_eq!(TELNET_NEGOTIATE_REPLY, [0xFF, 0xF0]);
    assert_eq!(LANG_RA_USER, 61);
    assert_eq!(LANG_RA_PASS, 62);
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
fn ra_render_unknown_unavailable_and_dot_prefix() {
    let table = CommandTable::new();
    let unknown = render_ra_command(&table, &resolve, 7, security::CONSOLE, "nosuchcommandxyz");
    assert_eq!(unknown.text, "<L6>\r\n");
    assert!(!unknown.success);
    assert!(unknown.gm_log.is_none());

    // A leaf GM command below the caller's level is unavailable
    // (`LANG_COMMAND_UNAVAILABLE`), not unknown.
    let leaf = all_commands(&table)
        .into_iter()
        .find(|cmd| {
            !cmd.name.is_empty() && cmd.children.is_empty() && cmd.security > security::PLAYER
        })
        .expect("table has a leaf GM command");
    let denied = render_ra_command(&table, &resolve, 7, security::PLAYER, &leaf.full_name);
    assert_eq!(denied.text, "<L50>\r\n");
    assert!(!denied.success);
    assert!(denied.gm_log.is_none());

    // `.`/`!` prefixes are optional in the console path.
    let plain = render_ra_command(&table, &resolve, 7, security::CONSOLE, "help");
    let dotted = render_ra_command(&table, &resolve, 7, security::CONSOLE, ".help");
    assert_eq!(plain.text, dotted.text);
    assert!(plain.success);

    // `..`/`!!` lines are silently accepted.
    let dots = render_ra_command(&table, &resolve, 7, security::CONSOLE, "..help");
    assert!(dots.text.is_empty());
    assert!(dots.success);
}

#[test]
fn ra_render_denies_non_console_commands_at_any_level() {
    // `CliHandler::isAvailable` gates `AllowConsole` even for
    // console-level accounts (`Chat.cpp:3374-3381`).
    let table = CommandTable::new();
    let non_console = all_commands(&table)
        .into_iter()
        .find(|cmd| !cmd.allow_console)
        .expect("table has a non-console command");
    let outcome = render_ra_command(
        &table,
        &resolve,
        7,
        security::CONSOLE,
        &non_console.full_name,
    );
    assert_eq!(outcome.text, "<L50>\r\n");
    assert!(!outcome.success);
}

#[test]
fn ra_render_handler_false_shape_for_gm_command() {
    // No live handler runs over RA in slice 1: the fork's
    // handler-false path (help text plus the console-flavored
    // subcommand list) with a `-` symbol and a GM audit line.
    let table = CommandTable::new();
    let gm = all_commands(&table)
        .into_iter()
        .find(|cmd| cmd.security >= security::ADMINISTRATOR && cmd.allow_console)
        .expect("table has a console GM command");
    let outcome = render_ra_command(&table, &resolve, 7, security::CONSOLE, &gm.full_name);
    assert!(!outcome.text.is_empty());
    assert!(!outcome.success);
    let log = outcome.gm_log.expect("GM command logs");
    assert!(log.contains("[Account: 7 from RA-connection]"));
    if !gm.children.is_empty() {
        assert!(outcome.text.contains("\n\r    "));
    }
}
