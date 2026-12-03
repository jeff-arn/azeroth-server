//! Warden session-check regression (JEF-54 slice 4).
//!
//! Fork-exact pins for the session check/response state machine
//! (`Warden.cpp:472-623`), the creation gate (`Anticheat.cpp`),
//! the module-set triplet format (`WardenModule.cpp`,
//! `WardenModuleMgr.cpp`), the `Warden.*` config defaults
//! (`World.cpp:1215-1223`), and the default-inert gate: with
//! fork defaults no session is ever created, so enforcement
//! needs an explicit deploy decision. Fixture modules are
//! synthetic bytes built here; the session-key fixture is an
//! obviously-fake counter sequence, never a credential.

use std::fs;
use std::path::PathBuf;

use mangos_config::Config;
use mangos_protocol::opcode_table::opcode_id;
use mangosd::auth::{ClientOs, ClientPlatform};
use mangosd::security;
use mangosd::warden::{
    BYTE_BUFFER_KICK, CHALLENGE_REPLY_SIZE, CLIENT_BUILD_1_7_1, MODULE_CACHE_CHUNK_SIZE,
    NO_WARDEN_LOG, TIMEOUT_KICK, WardenConfig, WardenEvent, WardenModuleData, WardenPenalty,
    build_checksum, client_op, create_session, derive_initial_keys, resolve_penalty, server_op,
};

fn cfg(text: &str) -> Config {
    Config::parse(text.as_bytes())
}

fn default_cfg() -> WardenConfig {
    WardenConfig::from_config(&cfg(""))
}

/// Obviously-fake session key: bytes 0..31, never a credential.
fn fixture_key() -> Vec<u8> {
    (0u8..32).collect()
}

/// Synthetic `.cr` body: header + `rows` challenge entries.
/// Entry `i`: seed `[i; 16]`, reply `[0x10 + i; 20]`, client key
/// `[0x20 + i; 16]`, server key `[0x30 + i; 16]`.
fn fixture_cr(opcodes: [u8; 9], memory_read: u32, page_scan_check: u32, rows: u8) -> Vec<u8> {
    let mut cr = Vec::new();
    cr.extend_from_slice(&memory_read.to_le_bytes());
    cr.extend_from_slice(&page_scan_check.to_le_bytes());
    cr.extend_from_slice(&opcodes);
    for i in 0..rows {
        cr.extend_from_slice(&[i; 16]);
        cr.extend_from_slice(&[0x10 + i; 20]);
        cr.extend_from_slice(&[0x20 + i; 16]);
        cr.extend_from_slice(&[0x30 + i; 16]);
    }
    cr
}

fn row_reply(i: u8) -> Vec<u8> {
    vec![0x10 + i; CHALLENGE_REPLY_SIZE]
}

/// Scoped scratch module directory; removed on drop.
struct TempModules {
    dir: PathBuf,
}

impl TempModules {
    fn new(tag: &str, files: &[(&str, &[u8])]) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "mangosd-warden-test-{}-{}",
            std::process::id(),
            tag
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("scratch module dir");
        for (name, bytes) in files {
            fs::write(dir.join(name), bytes).expect("scratch module file");
        }
        Self { dir }
    }
}

impl Drop for TempModules {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

/// One Windows triplet + one Mac triplet on disk.
fn win_mac_dir(tag: &str) -> TempModules {
    let binary = vec![0xABu8; 300];
    let key: Vec<u8> = (1u8..=16).collect();
    TempModules::new(
        tag,
        &[
            ("win.bin", &binary),
            ("win.key", &key),
            (
                "win.cr",
                &fixture_cr([1, 2, 3, 4, 5, 6, 7, 8, 9], 0x1122_3344, 0x5566_7788, 2),
            ),
            ("mac.bin", &binary),
            ("mac.key", &key),
            ("mac.cr", &fixture_cr([0; 9], 0, 0, 1)),
        ],
    )
}

fn win_cfg() -> WardenConfig {
    WardenConfig::from_config(&cfg("Warden.WinEnabled = 1\n"))
}

#[test]
fn wire_opcodes_match_fork_table() {
    // `Opcodes.cpp:815-816`: the seam this slice feeds.
    assert_eq!(opcode_id::SMSG_WARDEN_DATA, 742);
    assert_eq!(opcode_id::CMSG_WARDEN_DATA, 743);
    assert_eq!(client_op::MODULE_MISSING, 0);
    assert_eq!(client_op::MODULE_OK, 1);
    assert_eq!(client_op::CHEAT_CHECKS_RESULT, 2);
    assert_eq!(client_op::MEM_CHECKS_RESULT, 3);
    assert_eq!(client_op::HASH_RESULT, 4);
    assert_eq!(client_op::MODULE_FAILED, 5);
    assert_eq!(server_op::MODULE_USE, 0);
    assert_eq!(server_op::MODULE_CACHE, 1);
    assert_eq!(server_op::HASH_REQUEST, 5);
    assert_eq!(CLIENT_BUILD_1_7_1, 4695);
}

#[test]
fn gate_defaults_off_inert() {
    // `World.cpp:1215-1223` fork defaults: both OS gates off, so
    // no session is ever created (default-inert).
    let config = default_cfg();
    assert!(!config.win_enabled);
    assert!(!config.osx_enabled);
    assert!(!config.players_only);
    assert!(!config.enforcement_enabled());
    assert_eq!(config.num_scans, 10);
    assert_eq!(config.client_response_delay_secs, 30);
    assert_eq!(config.scan_frequency_secs, 15);
    assert_eq!(config.default_penalty, WardenPenalty::Log);
    assert_eq!(config.ban_duration_secs, 86400);
    assert_eq!(config.module_dir, "warden_modules");
    let modules = mangosd::warden::ModuleSet::default();
    for os in [ClientOs::Win, ClientOs::Mac] {
        assert!(
            create_session(
                7,
                5875,
                os,
                ClientPlatform::X86,
                security::PLAYER,
                &fixture_key(),
                &config,
                &modules,
                0,
            )
            .is_none()
        );
    }
}

#[test]
fn gate_reads_all_keys() {
    let config = WardenConfig::from_config(&cfg("Warden.WinEnabled = 1\n\
         Warden.OSXEnabled = 1\n\
         Warden.PlayersOnly = 1\n\
         Warden.NumScans = 4\n\
         Warden.ClientResponseDelay = 7\n\
         Warden.ScanFrequency = 9\n\
         Warden.DefaultPenalty = 2\n\
         Warden.BanDuration = 60\n\
         Warden.ModuleDir = deployments/warden\n"));
    assert!(config.enforcement_enabled());
    assert!(config.players_only);
    assert_eq!(config.num_scans, 4);
    assert_eq!(config.client_response_delay_secs, 7);
    assert_eq!(config.scan_frequency_secs, 9);
    assert_eq!(config.default_penalty, WardenPenalty::Ban);
    assert_eq!(config.ban_duration_secs, 60);
    assert_eq!(config.module_dir, "deployments/warden");
    // `setConfigMinMax(LOG..=BAN)`: out-of-range clamps.
    let clamped = WardenConfig::from_config(&cfg("Warden.DefaultPenalty = 9\n"));
    assert_eq!(clamped.default_penalty, WardenPenalty::Ban);
    let clamped_low = WardenConfig::from_config(&cfg("Warden.DefaultPenalty = -3\n"));
    assert_eq!(clamped_low.default_penalty, WardenPenalty::Log);
}

#[test]
fn players_only_gate_skips_elevated() {
    let config = WardenConfig::from_config(&cfg("Warden.WinEnabled = 1\nWarden.PlayersOnly = 1\n"));
    let modules = mangosd::warden::ModuleSet::default();
    let mk = |security: u8| {
        create_session(
            7,
            5875,
            ClientOs::Win,
            ClientPlatform::X86,
            security,
            &fixture_key(),
            &config,
            &modules,
            0,
        )
    };
    assert!(mk(security::GAMEMASTER).is_none());
    let player = mk(security::PLAYER).expect("player session");
    assert!(!player.has_module());
    assert!(player.is_windows_client());
    // ... but the OS gate still rules without the flag.
    let permissive = WardenConfig::from_config(&cfg("Warden.WinEnabled = 1\n"));
    assert!(
        create_session(
            7,
            5875,
            ClientOs::Win,
            ClientPlatform::X86,
            security::GAMEMASTER,
            &fixture_key(),
            &permissive,
            &modules,
            0,
        )
        .is_some()
    );
}

#[test]
fn module_set_load_and_classify() {
    let dir = win_mac_dir("classify");
    let report = mangosd::warden::ModuleSet::load_from_dir(&dir.dir);
    assert!(report.problems.is_empty());
    assert_eq!(report.set.windows_module_count(), 1);
    assert_eq!(report.set.mac_module_count(), 1);
    let win = report.set.windows_module(0).expect("win module");
    assert!(win.windows);
    // Opcodes 1..=9 leave 0 as the terminator.
    assert_eq!(win.scan_terminator, Some(0));
    assert_eq!(win.challenges.len(), 2);
    assert_eq!(win.memory_read, 0x1122_3344);
    assert_eq!(win.page_scan_check, 0x5566_7788);
    // MD5 of the 300-byte 0xAB blob (independent oracle).
    assert_eq!(
        win.hash,
        [
            0xb3, 0x1c, 0x7c, 0xec, 0x2e, 0xf6, 0xa2, 0xc5, 0x72, 0xc4, 0x8e, 0x50, 0x96, 0x13,
            0xdf, 0x2e
        ]
    );
    let mac = report.set.mac_module(0).expect("mac module");
    assert!(!mac.windows);
    assert_eq!(mac.scan_terminator, None);
    assert!(report.set.windows_module(1).is_none());
}

#[test]
fn module_set_scan_terminator_skips_used_values() {
    let module = WardenModuleData::parse(
        &[0xABu8; 300],
        &[1u8; 16],
        &fixture_cr([0, 1, 2, 3, 4, 5, 6, 7, 8], 1, 1, 0),
    )
    .expect("valid windows module");
    assert!(module.windows);
    assert_eq!(module.scan_terminator, Some(9));
    assert!(module.challenges.is_empty());
}

#[test]
fn module_set_rejects_bad_triplets_fork_exact() {
    let binary = vec![0xABu8; 300];
    let key: Vec<u8> = (1u8..=16).collect();
    // Too small.
    assert_eq!(
        WardenModuleData::parse(&binary[..100], &key, &fixture_cr([1; 9], 1, 1, 0)),
        Err(mangosd::warden::ModuleLoadError::TooSmall)
    );
    assert_eq!(
        mangosd::warden::ModuleLoadError::TooSmall.message("x.key"),
        "Warden module too small.  Must be at least 264 bytes."
    );
    // Bad key size (message interpolates the sibling path).
    assert_eq!(
        WardenModuleData::parse(&binary, &key[..8], &fixture_cr([1; 9], 1, 1, 0)),
        Err(mangosd::warden::ModuleLoadError::KeySize)
    );
    assert_eq!(
        mangosd::warden::ModuleLoadError::KeySize.message("/mods/a.key"),
        "Key file /mods/a.key is incorrect size!"
    );
    // Ragged challenge tail.
    let mut ragged = fixture_cr([1; 9], 1, 1, 1);
    ragged.push(0xFF);
    assert_eq!(
        WardenModuleData::parse(&binary, &key, &ragged),
        Err(mangosd::warden::ModuleLoadError::UnexpectedChallengeData)
    );
    // Windows rows need both offsets.
    assert_eq!(
        WardenModuleData::parse(&binary, &key, &fixture_cr([1; 9], 0, 1, 0)),
        Err(mangosd::warden::ModuleLoadError::MissingMemoryRead)
    );
    assert_eq!(
        WardenModuleData::parse(&binary, &key, &fixture_cr([1; 9], 1, 0, 0)),
        Err(mangosd::warden::ModuleLoadError::MissingPageScanCheck)
    );
    // A bad triplet on disk is skipped fork-format; good ones load.
    let dir = TempModules::new(
        "bad-triplets",
        &[
            ("good.bin", &binary),
            ("good.key", &key),
            ("good.cr", &fixture_cr([1; 9], 1, 1, 0)),
            ("short.bin", &binary[..100]),
            ("short.key", &key),
            ("short.cr", &fixture_cr([1; 9], 1, 1, 0)),
            ("nolines.txt", b"ignored"),
        ],
    );
    let report = mangosd::warden::ModuleSet::load_from_dir(&dir.dir);
    assert_eq!(report.set.windows_module_count(), 1);
    assert_eq!(report.problems.len(), 1);
    assert!(report.problems[0].contains("short.bin"));
    assert!(report.problems[0].contains("264 bytes."));
}

#[test]
fn missing_module_warnings_are_fork_verbatim() {
    let empty = mangosd::warden::ModuleSet::default();
    assert!(empty.missing_module_warnings(&default_cfg()).is_empty());
    let both = WardenConfig::from_config(&cfg("Warden.WinEnabled = 1\nWarden.OSXEnabled = 1\n"));
    assert_eq!(
        empty.missing_module_warnings(&both),
        vec![
            "No Windows Warden module found - reduced cheat detection capabilities! Check your `Warden.ModuleDir` in config!".to_string(),
            "No macOS Warden module found - reduced cheat detection capabilities! Check your `Warden.ModuleDir` in config!".to_string(),
        ]
    );
    let win_only = WardenConfig::from_config(&cfg("Warden.WinEnabled = 1\n"));
    assert_eq!(empty.missing_module_warnings(&both).len(), 2);
    assert_eq!(empty.missing_module_warnings(&win_only).len(), 1);
    let dir = win_mac_dir("warnings");
    let report = mangosd::warden::ModuleSet::load_from_dir(&dir.dir);
    assert!(report.set.missing_module_warnings(&both).is_empty());
    // A missing directory loads empty without failing.
    let missing = mangosd::warden::ModuleSet::load_from_dir(&dir.dir.join("no-such-dir"));
    assert_eq!(missing.set.windows_module_count(), 0);
    assert!(missing.problems.is_empty());
}

/// Session backed by the scratch Windows module (2 challenge
/// rows), 1.12.1-era build 5875. The `TempModules` must outlive
/// the session borrow, so tests keep it alive.
fn win_session(dir: &TempModules, build: u32) -> mangosd::warden::WardenSession {
    let report = mangosd::warden::ModuleSet::load_from_dir(&dir.dir);
    assert!(report.problems.is_empty());
    create_session(
        7,
        build,
        ClientOs::Win,
        ClientPlatform::X86,
        security::PLAYER,
        &fixture_key(),
        &win_cfg(),
        &report.set,
        0,
    )
    .expect("enabled win session")
}

fn sends(events: &[WardenEvent]) -> Vec<&Vec<u8>> {
    events
        .iter()
        .filter_map(|event| match event {
            WardenEvent::Send(body) => Some(body),
            _ => None,
        })
        .collect()
}

fn kicks(events: &[WardenEvent]) -> Vec<&String> {
    events
        .iter()
        .filter_map(|event| match event {
            WardenEvent::Kick { reason } => Some(reason),
            _ => None,
        })
        .collect()
}

#[test]
fn no_session_drop_log_is_fork_verbatim() {
    assert_eq!(
        NO_WARDEN_LOG,
        "HandleWardenDataOpcode: warden interface not found!"
    );
}

#[test]
fn unknown_module_paths_kick_fork_exact() {
    // Enabled but no modules on disk: the fork still creates the
    // session (`GetWindowsModule` returns null) and every module
    // step kicks.
    let config = win_cfg();
    let empty = mangosd::warden::ModuleSet::default();
    let mut session = create_session(
        7,
        5875,
        ClientOs::Win,
        ClientPlatform::X86,
        security::PLAYER,
        &fixture_key(),
        &config,
        &empty,
        0,
    )
    .expect("module-less session");
    assert!(!session.has_module());
    let missing = session.handle_packet(0, &[client_op::MODULE_MISSING], 0, &config);
    assert_eq!(
        kicks(&missing),
        vec!["Requested module when none was offered."]
    );
    let ok = session.handle_packet(0, &[client_op::MODULE_OK], 0, &config);
    assert_eq!(kicks(&ok), vec!["Loaded module without server request."]);
    // ... yet plain check results still initialize maiev sessions
    // (`Warden.cpp:565-567`) instead of kicking.
    let checks = session.handle_packet(0, &[client_op::CHEAT_CHECKS_RESULT], 0, &config);
    assert!(kicks(&checks).is_empty());
    assert!(sends(&checks).is_empty());
    assert!(session.is_initialized());
    assert!(checks.contains(&WardenEvent::Ready));
    // PPC Mac takes no module either (`WardenMac` constructor).
    let osx = WardenConfig::from_config(&cfg("Warden.OSXEnabled = 1\n"));
    let ppc = create_session(
        9,
        5875,
        ClientOs::Mac,
        ClientPlatform::Ppc,
        security::PLAYER,
        &fixture_key(),
        &osx,
        &empty,
        0,
    )
    .expect("ppc session");
    assert!(!ppc.has_module());
    assert!(!ppc.is_windows_client());
}

#[test]
fn module_use_then_cache_transfer_is_fork_framed() {
    let dir = win_mac_dir("transfer");
    let config = win_cfg();
    let mut session = win_session(&dir, 5875);
    // First check result while maiev: MODULE_USE offer.
    let offered = session.handle_packet(0, &[client_op::CHEAT_CHECKS_RESULT], 0, &config);
    assert!(kicks(&offered).is_empty());
    let bodies = sends(&offered);
    assert_eq!(bodies.len(), 1);
    let body = bodies[0];
    assert_eq!(body[0], server_op::MODULE_USE);
    assert_eq!(body.len(), 1 + 16 + 16 + 4);
    assert_eq!(&body[1..17], &win_hash(&dir));
    assert_eq!(&body[17..33], &(1u8..=16).collect::<Vec<u8>>());
    assert_eq!(&body[33..37], &300u32.to_le_bytes());
    assert!(session.timeout_running());
    // MODULE_MISSING now pulls the 500-byte-chunked transfer.
    let sent = session.handle_packet(1000, &[client_op::MODULE_MISSING], 0, &config);
    assert!(kicks(&sent).is_empty());
    let chunks = sends(&sent);
    assert_eq!(chunks.len(), 1);
    assert_eq!(chunks[0][0], server_op::MODULE_CACHE);
    assert_eq!(&chunks[0][1..3], &300u16.to_le_bytes());
    assert_eq!(&chunks[0][3..], vec![0xABu8; 300].as_slice());
    // A second MISSING while the transfer is pending kicks and
    // clears the flag (`Warden.cpp:502-508`).
    let failed = session.handle_packet(1000, &[client_op::MODULE_MISSING], 0, &config);
    assert_eq!(kicks(&failed), vec!["Failed to load module.  Kicking."]);
}

fn win_hash(dir: &TempModules) -> [u8; 16] {
    let report = mangosd::warden::ModuleSet::load_from_dir(&dir.dir);
    report.set.windows_module(0).expect("win").hash
}

#[test]
fn large_module_chunks_at_500_bytes() {
    let binary = vec![0xCDu8; 1200];
    let key: Vec<u8> = (1u8..=16).collect();
    let dir = TempModules::new(
        "chunking",
        &[
            ("big.bin", &binary),
            ("big.key", &key),
            ("big.cr", &fixture_cr([1; 9], 1, 1, 1)),
        ],
    );
    let config = win_cfg();
    let report = mangosd::warden::ModuleSet::load_from_dir(&dir.dir);
    assert_eq!(
        report.set.windows_module(0).expect("big").hash,
        [
            0x22, 0x65, 0x5c, 0x4b, 0xe7, 0x51, 0x05, 0xba, 0x8e, 0xad, 0x5e, 0x2c, 0xb3, 0xa2,
            0x06, 0x44
        ]
    );
    let mut session = create_session(
        7,
        5875,
        ClientOs::Win,
        ClientPlatform::X86,
        security::PLAYER,
        &fixture_key(),
        &config,
        &report.set,
        0,
    )
    .expect("session");
    session.handle_packet(0, &[client_op::CHEAT_CHECKS_RESULT], 0, &config);
    let sent = session.handle_packet(0, &[client_op::MODULE_MISSING], 0, &config);
    let chunks = sends(&sent);
    assert_eq!(chunks.len(), 3);
    let mut rebuilt = Vec::new();
    for chunk in &chunks {
        assert_eq!(chunk[0], server_op::MODULE_CACHE);
        let len = u16::from_le_bytes([chunk[1], chunk[2]]) as usize;
        assert!(len <= MODULE_CACHE_CHUNK_SIZE);
        assert_eq!(chunk.len(), 3 + len);
        rebuilt.extend_from_slice(&chunk[3..]);
    }
    assert_eq!(rebuilt, binary);
}

#[test]
fn challenge_accept_rotates_keys_and_readies() {
    let dir = win_mac_dir("challenge");
    let config = win_cfg();
    let mut session = win_session(&dir, 5875);
    session.handle_packet(0, &[client_op::CHEAT_CHECKS_RESULT], 0, &config);
    // MODULE_OK issues the challenge off row 0.
    let challenged = session.handle_packet(1000, &[client_op::MODULE_OK], 0, &config);
    assert!(kicks(&challenged).is_empty());
    let bodies = sends(&challenged);
    assert_eq!(bodies.len(), 1);
    assert_eq!(bodies[0][0], server_op::HASH_REQUEST);
    assert_eq!(bodies[0].len(), 1 + 16);
    assert_eq!(&bodies[0][1..], &[0u8; 16]);
    assert!(session.timeout_running());
    // Correct reply: keys rotate, stream XOR follows the client
    // key, the session readies, the scan clock starts.
    let mut good = vec![client_op::HASH_RESULT];
    good.extend_from_slice(&row_reply(0));
    let accepted = session.handle_packet(2000, &good, 0, &config);
    assert!(kicks(&accepted).is_empty());
    assert!(sends(&accepted).is_empty());
    let (input, output) = session.crypto_keys();
    assert_eq!(input, [0x20u8; 16]);
    assert_eq!(output, [0x30u8; 16]);
    assert_eq!(session.stream_xor(), 0x20);
    assert!(session.is_initialized());
    assert!(accepted.contains(&WardenEvent::Ready));
    assert!(session.scan_clock_running());
    assert!(!session.timeout_running());
    // Second row is addressable by pick.
    let mut session2 = win_session(&dir, 5875);
    session2.handle_packet(0, &[client_op::CHEAT_CHECKS_RESULT], 0, &config);
    let challenged2 = session2.handle_packet(0, &[client_op::MODULE_OK], 1, &config);
    assert_eq!(&sends(&challenged2)[0][1..], &[1u8; 16]);
    let mut good2 = vec![client_op::HASH_RESULT];
    good2.extend_from_slice(&row_reply(1));
    let accepted2 = session2.handle_packet(0, &good2, 0, &config);
    assert!(kicks(&accepted2).is_empty());
    assert_eq!(session2.crypto_keys().0, [0x21u8; 16]);
}

#[test]
fn challenge_reject_paths_kick_fork_exact() {
    let dir = win_mac_dir("reject");
    let config = win_cfg();
    // No pending challenge at all.
    let mut bare = win_session(&dir, 5875);
    let mut stray = vec![client_op::HASH_RESULT];
    stray.extend_from_slice(&row_reply(0));
    assert_eq!(
        kicks(&bare.handle_packet(0, &stray, 0, &config)),
        vec!["sent challenge response without request having been made"]
    );
    // Wrong reply bytes.
    let mut session = win_session(&dir, 5875);
    session.handle_packet(0, &[client_op::CHEAT_CHECKS_RESULT], 0, &config);
    session.handle_packet(0, &[client_op::MODULE_OK], 0, &config);
    let mut bad = vec![client_op::HASH_RESULT];
    bad.extend_from_slice(&[0xFFu8; 20]);
    assert_eq!(
        kicks(&session.handle_packet(0, &bad, 0, &config)),
        vec!["failed challenge response"]
    );
    // Short reply (size gate: 1 + 20 exactly).
    let mut short = vec![client_op::HASH_RESULT];
    short.extend_from_slice(&[0x10u8; 4]);
    assert_eq!(
        kicks(&session.handle_packet(0, &short, 0, &config)),
        vec!["failed challenge response"]
    );
    // While the challenge is pending, nothing else is accepted.
    let mut gated = win_session(&dir, 5875);
    gated.handle_packet(0, &[client_op::CHEAT_CHECKS_RESULT], 0, &config);
    gated.handle_packet(0, &[client_op::MODULE_OK], 0, &config);
    assert_eq!(
        kicks(&gated.handle_packet(0, &[client_op::MODULE_MISSING], 0, &config)),
        vec!["sent unexpected opcode (0) while awaiting hash challenge response"]
    );
}

#[test]
fn cheat_result_checksum_arm_is_windows_only() {
    let dir = win_mac_dir("checksum");
    let config = win_cfg();
    let mut session = win_session(&dir, 5875);
    session.handle_packet(0, &[client_op::CHEAT_CHECKS_RESULT], 0, &config);
    session.handle_packet(0, &[client_op::MODULE_OK], 0, &config);
    let mut good = vec![client_op::HASH_RESULT];
    good.extend_from_slice(&row_reply(0));
    session.handle_packet(0, &good, 0, &config);
    assert!(!session.timeout_running());
    // Correct checksum over the trailing bytes: accepted.
    let scan_bytes = vec![0x31u8, 0x32, 0x33];
    let sum = build_checksum(&scan_bytes);
    let mut packet = vec![client_op::CHEAT_CHECKS_RESULT];
    packet.extend_from_slice(&(scan_bytes.len() as u16).to_le_bytes());
    packet.extend_from_slice(&sum.to_le_bytes());
    packet.extend_from_slice(&scan_bytes);
    let accepted = session.handle_packet(10_000, &packet, 0, &config);
    assert!(kicks(&accepted).is_empty());
    assert!(session.scan_clock_running());
    // Tampered trailing byte: kicked.
    let mut tampered = packet.clone();
    tampered[8] ^= 0xFF;
    assert_eq!(
        kicks(&session.handle_packet(10_000, &tampered, 0, &config)),
        vec!["failed packet checksum"]
    );
    // Declared length beyond the body: kicked.
    let mut long = vec![client_op::CHEAT_CHECKS_RESULT];
    long.extend_from_slice(&99u16.to_le_bytes());
    long.extend_from_slice(&sum.to_le_bytes());
    long.extend_from_slice(&scan_bytes);
    assert_eq!(
        kicks(&session.handle_packet(10_000, &long, 0, &config)),
        vec!["wrong checksum length"]
    );
    // Truncated header: short-read kick, fork `ByteBufferException`.
    assert_eq!(
        kicks(&session.handle_packet(10_000, &[client_op::CHEAT_CHECKS_RESULT, 0, 0], 0, &config)),
        vec![BYTE_BUFFER_KICK]
    );
    // Mac sessions skip the arm entirely.
    let osx = WardenConfig::from_config(&cfg("Warden.OSXEnabled = 1\n"));
    let report = mangosd::warden::ModuleSet::load_from_dir(&dir.dir);
    let mut mac = create_session(
        9,
        5875,
        ClientOs::Mac,
        ClientPlatform::X86,
        security::PLAYER,
        &fixture_key(),
        &osx,
        &report.set,
        0,
    )
    .expect("mac session");
    mac.handle_packet(0, &[client_op::CHEAT_CHECKS_RESULT], 0, &osx);
    let junk = vec![client_op::CHEAT_CHECKS_RESULT, 0xFF, 0xFF, 0xFF];
    assert!(kicks(&mac.handle_packet(0, &junk, 0, &osx)).is_empty());
}

#[test]
fn housekeeping_opcodes_and_timeouts() {
    let dir = win_mac_dir("housekeeping");
    let config = win_cfg();
    let mut session = win_session(&dir, 5875);
    // Unknown sub-opcode kicks with its size.
    assert_eq!(
        kicks(&session.handle_packet(0, &[9], 0, &config)),
        vec!["sent unknown opcode 9 of size 0"]
    );
    // Module failure kicks.
    assert_eq!(
        kicks(&session.handle_packet(0, &[client_op::MODULE_FAILED], 0, &config)),
        vec!["Module load failed.  Kicking."]
    );
    // Memory results: logged, no action, no clock touched.
    let mem = session.handle_packet(0, &[client_op::MEM_CHECKS_RESULT], 0, &config);
    assert!(kicks(&mem).is_empty());
    assert!(sends(&mem).is_empty());
    assert!(!session.timeout_running());
    // Empty payload: short-read kick.
    assert_eq!(
        kicks(&session.handle_packet(0, &[], 0, &config)),
        vec![BYTE_BUFFER_KICK]
    );
    // Response clock: strict `>` expiry at +30s.
    session.handle_packet(0, &[client_op::CHEAT_CHECKS_RESULT], 0, &config);
    session.handle_packet(0, &[client_op::MODULE_OK], 0, &config);
    assert!(session.check_timeout(29_999).is_none());
    assert!(session.check_timeout(30_000).is_none());
    assert_eq!(
        session.check_timeout(30_001),
        Some(WardenEvent::Kick {
            reason: TIMEOUT_KICK.to_string(),
        })
    );
}

#[test]
fn pre_18_build_skips_post_challenge_init() {
    // `Warden.cpp:593`: at or below 1.7.1 the client never ticks
    // the module, so success initializes nothing further.
    let dir = win_mac_dir("pre18");
    let config = win_cfg();
    let mut session = win_session(&dir, 4449);
    session.handle_packet(0, &[client_op::CHEAT_CHECKS_RESULT], 0, &config);
    session.handle_packet(0, &[client_op::MODULE_OK], 0, &config);
    let mut good = vec![client_op::HASH_RESULT];
    good.extend_from_slice(&row_reply(0));
    let accepted = session.handle_packet(0, &good, 0, &config);
    assert!(kicks(&accepted).is_empty());
    assert!(!session.is_initialized());
    assert!(!accepted.contains(&WardenEvent::Ready));
    assert!(!session.scan_clock_running());
}

#[test]
fn penalty_resolution_prefers_scan_then_default() {
    let config = default_cfg();
    assert_eq!(resolve_penalty(None, &config), WardenPenalty::Log);
    assert_eq!(
        resolve_penalty(Some(WardenPenalty::Kick), &config),
        WardenPenalty::Kick
    );
    let banning = WardenConfig::from_config(&cfg("Warden.DefaultPenalty = 2\n"));
    assert_eq!(resolve_penalty(None, &banning), WardenPenalty::Ban);
    assert_eq!(
        resolve_penalty(Some(WardenPenalty::Log), &banning),
        WardenPenalty::Log
    );
}

#[test]
fn checksum_matches_independent_oracle() {
    // SHA1(`warden-checksum-fixture`) XOR-folded LE, via Python
    // hashlib: digest 6bdddb95488c9d582b3f74550d86b12926ebb3d.
    assert_eq!(build_checksum(b"warden-checksum-fixture"), 0xb7e2_d8ca);
}

#[test]
fn key_derivation_matches_independent_oracle() {
    // Python hashlib, FillUp-first reading, K = bytes 0..31:
    // o1 = sha1(K[..16]), o2 = sha1(K[16..]),
    // o0 = sha1(o1 || zeros(20) || o2); input = o0[..16].
    let (input, output) = derive_initial_keys(&fixture_key());
    assert_eq!(
        input,
        [
            0xa6, 0xb5, 0xeb, 0x9b, 0x06, 0x13, 0xfa, 0xf7, 0x5c, 0x04, 0x95, 0xd1, 0x98, 0xf6,
            0x05, 0x8f
        ]
    );
    assert_eq!(
        output,
        [
            0x54, 0xc4, 0x8d, 0xbb, 0x1c, 0xb2, 0xf9, 0x0b, 0x52, 0x69, 0x0e, 0xbe, 0x8f, 0x7a,
            0x3e, 0x33
        ]
    );
}

#[test]
fn rc4_is_standard_and_inverts() {
    // Canonical RC4("Key", "Plaintext") vector.
    let mut rc4 = mangosd::warden::Rc4::new(b"Key");
    let mut data = b"Plaintext".to_vec();
    rc4.apply(&mut data);
    assert_eq!(
        data,
        vec![0xBB, 0xF3, 0x16, 0xE8, 0xD9, 0x40, 0xAF, 0x0A, 0xD3]
    );
    // Stream symmetry: re-keyed decrypt inverts.
    let mut back = data.clone();
    mangosd::warden::Rc4::new(b"Key").apply(&mut back);
    assert_eq!(back, b"Plaintext");
    // Fork sessions start from the derived input key.
    let dir = win_mac_dir("rc4keys");
    let session = win_session(&dir, 5875);
    let (input, _) = session.crypto_keys();
    let (expected_in, _) = derive_initial_keys(&fixture_key());
    assert_eq!(input, expected_in);
    assert_eq!(session.stream_xor(), expected_in[0]);
}
