//! Warden session checks (`vmangos/src/game/Anticheat/WardenAnticheat/`).
//!
//! Slice 4 of the admin-surfaces epic (JEF-54): the fork-exact
//! session check/response state machine against the fork module
//! set, with module loading gated behind an explicit deploy
//! decision (default off / inert).
//!
//! Fork sources: `Anticheat.cpp` (`CreateWardenForInternal` gate),
//! `Warden.cpp` (`HandlePacket` dispatch, challenge/response,
//! checksum, clocks, penalty), `Warden.hpp:39-56` (sub-opcodes),
//! `WardenModule.cpp` (triplet format + validation),
//! `WardenModuleMgr.cpp` (directory scan, selection, missing
//! warnings), `WardenKeyGenerator.h` (session-key derivation),
//! `RC4.h`/`RC4.cpp` (OpenSSL EVP RC4: standard RC4),
//! `World.cpp:1215-1223` (config defaults), `WorldSession.cpp`
//! (`InitWarden` timing), `MiscHandler.cpp:1278-1288`
//! (no-session drop), `Opcodes.cpp:815-816` (742/743),
//! `Progression.h.in` (1.7.1 build gate 4695).
//!
//! What this ports: the `Warden.*` config family with fork
//! defaults (everything enforcement-capable defaults off), the
//! module-set descriptor load/select shape (`.bin` + sibling
//! `.key`/`.cr`, Windows-vs-Mac classification), session
//! creation gating (OS x enabled flag x players-only), and the
//! full `HandlePacket` verdict table (accept / respond / kick /
//! ban-policy) over already-decrypted payloads, including the
//! challenge/response handshake, the Windows checksum arm, and
//! the timeout/scan clocks as data.
//!
//! Named seams (not this slice): RC4 wire application + the
//! session-key plumbing that feeds it (keys are derived and
//! rotated here; the transport applies them), the scan-content
//! engine (`warden_checks` DB rows + scripted Lua/mem/page
//! scans, so `CHEAT_CHECKS_RESULT` bodies are consumed with no
//! positives), per-build init payloads (Lua/file/timing builders
//! need client offsets), live `world_actor` dispatch wiring for
//! `CMSG_WARDEN_DATA` (still hits the Phase 3 stub), the Warden
//! update-thread timeout pump (state is here; the pump is not),
//! fingerprint/char-enum holds, and ban/GM-announce plumbing
//! (verdicts are data; the world side enforces them).
//!
//! Security stance: no module is ever fetched (the fork reads
//! them from `Warden.ModuleDir`; so do we — local files only,
//! never a download), and with fork defaults (`WinEnabled` and
//! `OSXEnabled` both false) [`create_session`] always returns
//! `None`, so inbound `CMSG_WARDEN_DATA` keeps hitting the
//! fork-exact [`NO_WARDEN_LOG`] drop. Enabling enforcement is an
//! explicit deploy decision, exactly like the fork's.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use md5::{Digest as _, Md5};
use sha1::Sha1;

use mangos_config::Config;

use crate::auth::{ClientOs, ClientPlatform};
use crate::security;

/// `CMSG_WARDEN_DATA` sub-opcodes (`Warden.hpp:39-48`).
pub mod client_op {
    /// Client has no module cached.
    pub const MODULE_MISSING: u8 = 0;
    /// Client loaded the offered module.
    pub const MODULE_OK: u8 = 1;
    /// Cheat-check results.
    pub const CHEAT_CHECKS_RESULT: u8 = 2;
    /// Memory-check results (fork: logged, no action).
    pub const MEM_CHECKS_RESULT: u8 = 3;
    /// Challenge/response reply.
    pub const HASH_RESULT: u8 = 4;
    /// Client failed to load the module (cache fail).
    pub const MODULE_FAILED: u8 = 5;
}

/// `SMSG_WARDEN_DATA` sub-opcodes (`Warden.hpp:49-56`).
pub mod server_op {
    /// Offer a module (hash + key + size).
    pub const MODULE_USE: u8 = 0;
    /// Module chunk (u16 length + bytes).
    pub const MODULE_CACHE: u8 = 1;
    /// Cheat-check request.
    pub const CHEAT_CHECKS_REQUEST: u8 = 2;
    /// Module initialization.
    pub const MODULE_INITIALIZE: u8 = 3;
    /// Memory-check request.
    pub const MEM_CHECKS_REQUEST: u8 = 4;
    /// Challenge seed.
    pub const HASH_REQUEST: u8 = 5;
}

/// `Warden` signature size (`WardenModule.hpp`: 260).
pub const MODULE_SIGNATURE_SIZE: usize = 260;
/// RC4 key size (`WardenModule.hpp`: 16).
pub const MODULE_KEY_SIZE: usize = 16;
/// Minimum module binary size, `SignatureSize + 4`
/// (`WardenModule.cpp`: "Must be at least 264 bytes.").
pub const MODULE_MIN_BINARY_SIZE: usize = MODULE_SIGNATURE_SIZE + 4;
/// `.cr` header: `memoryRead` + `pageScanCheck` + 9 scan opcodes
/// (`WardenModule.cpp`).
pub const MODULE_CR_HEADER_SIZE: usize = 4 + 4 + 9;
/// `ChallengeResponseEntry`: 16 seed + 20 reply + 16 + 16 keys.
pub const CHALLENGE_ENTRY_SIZE: usize = 16 + 20 + 16 + 16;
/// Max `MODULE_CACHE` chunk (`Warden.cpp:208`: 500).
pub const MODULE_CACHE_CHUNK_SIZE: usize = 500;
/// Challenge seed length (`Warden.hpp`).
pub const CHALLENGE_SEED_SIZE: usize = 16;
/// Challenge reply length (`Warden.hpp`).
pub const CHALLENGE_REPLY_SIZE: usize = 20;
/// Challenge key length (`Warden.hpp`).
pub const CHALLENGE_KEY_SIZE: usize = 16;
/// `CLIENT_BUILD_1_7_1` (`Progression.h.in:26`): the hash-result
/// post-success init arm only runs above this build
/// (`Warden.cpp:593-604`).
pub const CLIENT_BUILD_1_7_1: u32 = 4695;
/// `Warden::MaxRequest` (`Warden.hpp`): scan-request budget the
/// scan engine must respect when it lands.
pub const MAX_REQUEST: usize = 256;
/// `Warden::MaxReply` (`Warden.hpp`): scan-reply budget.
pub const MAX_REPLY: usize = 256;

/// `MiscHandler.cpp:1282`: logged (then dropped) when
/// `CMSG_WARDEN_DATA` arrives with no Warden session.
pub const NO_WARDEN_LOG: &str = "HandleWardenDataOpcode: warden interface not found!";
/// `Warden::Update` short-packet kick (`Warden.cpp:640`); the
/// fork's "occured" typo is verbatim.
pub const BYTE_BUFFER_KICK: &str = "ByteBufferException occured while parsing packet.  Kicking.";
/// Response-timeout kick (`Warden.cpp:652`).
pub const TIMEOUT_KICK: &str = "Client response timeout.  Kicking.";

/// `WardenActions` (`Anticheat.h:24-30`): log < kick < ban.
/// The config default is `LOG` (`World.cpp:1221`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WardenPenalty {
    Log,
    Kick,
    Ban,
}

/// `Warden.*` config family (`World.cpp:1215-1223`).
#[derive(Clone, Debug)]
#[allow(clippy::struct_excessive_bools)] // fork Warden.* key family
pub struct WardenConfig {
    /// `Warden.WinEnabled` (default false).
    pub win_enabled: bool,
    /// `Warden.OSXEnabled` (default false).
    pub osx_enabled: bool,
    /// `Warden.PlayersOnly` (default false).
    pub players_only: bool,
    /// `Warden.NumScans` (default 10).
    pub num_scans: u32,
    /// `Warden.ClientResponseDelay` seconds (default 30).
    pub client_response_delay_secs: u32,
    /// `Warden.ScanFrequency` seconds (default 15).
    pub scan_frequency_secs: u32,
    /// `Warden.DefaultPenalty` (default log; clamped log..=ban,
    /// `World.cpp:1221`).
    pub default_penalty: WardenPenalty,
    /// `Warden.BanDuration` seconds (default 86400).
    pub ban_duration_secs: u32,
    /// `Warden.ModuleDir` (default `warden_modules`).
    pub module_dir: String,
}

impl WardenConfig {
    /// Read the family with fork defaults.
    #[must_use]
    pub fn from_config(cfg: &Config) -> Self {
        let penalty_raw = cfg.int_default("Warden.DefaultPenalty", 0).clamp(0, 2);
        Self {
            win_enabled: cfg.bool_default("Warden.WinEnabled", false),
            osx_enabled: cfg.bool_default("Warden.OSXEnabled", false),
            players_only: cfg.bool_default("Warden.PlayersOnly", false),
            num_scans: crate::to_u32(cfg.int_default("Warden.NumScans", 10)),
            client_response_delay_secs: crate::to_u32(
                cfg.int_default("Warden.ClientResponseDelay", 30),
            ),
            scan_frequency_secs: crate::to_u32(cfg.int_default("Warden.ScanFrequency", 15)),
            default_penalty: match penalty_raw {
                1 => WardenPenalty::Kick,
                2 => WardenPenalty::Ban,
                _ => WardenPenalty::Log,
            },
            ban_duration_secs: crate::to_u32(cfg.int_default("Warden.BanDuration", 86400)),
            module_dir: cfg.string_default("Warden.ModuleDir", "warden_modules"),
        }
    }

    /// Enforcement exists only behind an explicit deploy
    /// decision: both fork enable flags default off, so a
    /// default config never creates sessions.
    #[must_use]
    pub fn enforcement_enabled(&self) -> bool {
        self.win_enabled || self.osx_enabled
    }
}

/// One pregenerated challenge/response/key row
/// (`ChallengeResponseEntry`, `WardenModule.hpp`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ChallengeResponse {
    pub seed: [u8; CHALLENGE_SEED_SIZE],
    pub reply: [u8; CHALLENGE_REPLY_SIZE],
    pub client_key: [u8; CHALLENGE_KEY_SIZE],
    pub server_key: [u8; CHALLENGE_KEY_SIZE],
}

/// Parsed module triplet (`.bin` + `.key` + `.cr`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WardenModuleData {
    /// Compressed + RC4'd blob, exactly as sent to the client.
    pub binary: Vec<u8>,
    /// RC4 key sent alongside in `MODULE_USE`.
    pub key: [u8; MODULE_KEY_SIZE],
    /// MD5 of `binary`, computed at load (`WardenModule.cpp`).
    pub hash: [u8; MODULE_KEY_SIZE],
    /// Module offset of the memory-read function (Win only).
    pub memory_read: u32,
    /// Module offset of the page-scan check (Win only).
    pub page_scan_check: u32,
    /// Scan-function opcode map (all zero for Mac).
    pub opcodes: [u8; 9],
    /// First byte value unused by `opcodes`; Windows only —
    /// the fork leaves it unset for Mac, so this is `None`
    /// there (`WardenModule.cpp`).
    pub scan_terminator: Option<u8>,
    /// Pregenerated challenge rows from the `.cr` tail.
    pub challenges: Vec<ChallengeResponse>,
    /// `WardenModule::Windows`: any opcode byte nonzero.
    pub windows: bool,
}

/// Fork-exact module validation failures (`WardenModule.cpp`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ModuleLoadError {
    TooSmall,
    KeySize,
    UnexpectedChallengeData,
    MissingMemoryRead,
    MissingPageScanCheck,
}

impl WardenModuleData {
    /// Parse one triplet. Validation order and messages mirror
    /// the fork constructor; I/O failures are reported by the
    /// directory loader with the fork's open-failure strings.
    ///
    /// # Errors
    ///
    /// Returns the fork's validation failure for a short binary,
    /// a mis-sized key, a ragged challenge tail, or Windows rows
    /// missing either offset.
    pub fn parse(binary: &[u8], key: &[u8], challenge: &[u8]) -> Result<Self, ModuleLoadError> {
        if binary.len() < MODULE_MIN_BINARY_SIZE {
            return Err(ModuleLoadError::TooSmall);
        }
        let key: [u8; MODULE_KEY_SIZE] = key.try_into().map_err(|_| ModuleLoadError::KeySize)?;
        if challenge.len() < MODULE_CR_HEADER_SIZE
            || (challenge.len() - MODULE_CR_HEADER_SIZE) % CHALLENGE_ENTRY_SIZE != 0
        {
            return Err(ModuleLoadError::UnexpectedChallengeData);
        }
        let header_error = ModuleLoadError::UnexpectedChallengeData;
        let memory_read = u32::from_le_bytes(
            challenge
                .get(0..4)
                .and_then(|four| four.try_into().ok())
                .ok_or(header_error)?,
        );
        let page_scan_check = u32::from_le_bytes(
            challenge
                .get(4..8)
                .and_then(|four| four.try_into().ok())
                .ok_or(header_error)?,
        );
        let mut opcodes = [0u8; 9];
        opcodes
            .iter_mut()
            .zip(challenge.get(8..17).ok_or(header_error)?.iter())
            .for_each(|(slot, byte)| *slot = *byte);
        let windows = opcodes.iter().any(|&op| op != 0);
        // First byte value no scan function uses
        // (`WardenModule.cpp`); always exists (9 of 256 taken).
        let scan_terminator = if windows {
            Some(
                (u8::MIN..=u8::MAX)
                    .find(|candidate| !opcodes.contains(candidate))
                    .unwrap_or(0),
            )
        } else {
            None
        };
        if windows {
            if memory_read == 0 {
                return Err(ModuleLoadError::MissingMemoryRead);
            }
            if page_scan_check == 0 {
                return Err(ModuleLoadError::MissingPageScanCheck);
            }
        }
        let mut challenges =
            Vec::with_capacity((challenge.len() - MODULE_CR_HEADER_SIZE) / CHALLENGE_ENTRY_SIZE);
        for row in challenge[MODULE_CR_HEADER_SIZE..].chunks_exact(CHALLENGE_ENTRY_SIZE) {
            fn entry<const N: usize>(
                row: &[u8],
                range: std::ops::Range<usize>,
            ) -> Result<[u8; N], ModuleLoadError> {
                row.get(range)
                    .and_then(|part| part.try_into().ok())
                    .ok_or(ModuleLoadError::UnexpectedChallengeData)
            }
            challenges.push(ChallengeResponse {
                seed: entry(row, 0..16)?,
                reply: entry(row, 16..36)?,
                client_key: entry(row, 36..52)?,
                server_key: entry(row, 52..68)?,
            });
        }
        let hash: [u8; MODULE_KEY_SIZE] = Md5::digest(binary).into();
        Ok(Self {
            binary: binary.to_vec(),
            key,
            hash,
            memory_read,
            page_scan_check,
            opcodes,
            scan_terminator,
            challenges,
            windows,
        })
    }
}

/// Loaded fork module set: Windows modules vs macOS modules
/// (`WardenModuleMgr::m_winModules` / `m_macModules`).
#[derive(Clone, Debug, Default)]
pub struct ModuleSet {
    windows: Vec<Arc<WardenModuleData>>,
    mac: Vec<Arc<WardenModuleData>>,
}

/// Directory load outcome: the set plus one fork-format problem
/// line per skipped module (`WardenModuleMgr.cpp`).
#[derive(Debug)]
pub struct ModuleLoadReport {
    pub set: ModuleSet,
    pub problems: Vec<String>,
}

impl ModuleLoadError {
    /// Fork constructor message for this failure
    /// (`WardenModule.cpp`); the key-size arm needs the sibling
    /// path the fork interpolates.
    #[must_use]
    pub fn message(&self, key_path: &str) -> String {
        match self {
            // Both spaces after the period are verbatim.
            Self::TooSmall => "Warden module too small.  Must be at least 264 bytes.".to_string(),
            Self::KeySize => format!("Key file {key_path} is incorrect size!"),
            Self::UnexpectedChallengeData => {
                "Unexpected data in Warden challenge/response file".to_string()
            }
            Self::MissingMemoryRead => {
                "Module data does not include memory read information".to_string()
            }
            Self::MissingPageScanCheck => {
                "Module data does not include page scan check information".to_string()
            }
        }
    }
}

impl ModuleSet {
    /// Load every `*.bin` triplet in `dir` (flat, like the fork's
    /// `GetModuleNames` + `.bin` filter). Siblings are the same
    /// path with the trailing `bin` replaced by `key`/`cr`
    /// (`WardenModuleMgr.cpp:62-64`). A missing or unreadable
    /// directory yields an empty set; per-module failures are
    /// collected fork-format (`"Failed to load %s - %s"`) and the
    /// load continues. Read errors collapse to the fork's
    /// open-failure strings (the fork distinguishes stream-read
    /// failures with path-specific text; the trigger — a bad
    /// triplet — is identical).
    #[must_use]
    pub fn load_from_dir(dir: &Path) -> ModuleLoadReport {
        let mut set = Self::default();
        let mut problems = Vec::new();
        let mut binaries: Vec<PathBuf> = Vec::new();
        if let Ok(entries) = fs::read_dir(dir) {
            for path in entries.flatten().map(|entry| entry.path()) {
                if path.extension().is_some_and(|ext| ext == "bin") {
                    binaries.push(path);
                }
            }
        }
        // Filesystem order is nondeterministic; sort so repeated
        // loads agree (selection itself stays uniformly random).
        binaries.sort();
        for bin in binaries {
            let bin_text = bin.to_string_lossy().into_owned();
            let stem = bin_text
                .strip_suffix("bin")
                .unwrap_or(bin_text.as_str())
                .to_string();
            let key_path = format!("{stem}key");
            let cr_path = format!("{stem}cr");
            let parsed = (|| -> Result<WardenModuleData, String> {
                let binary = fs::read(&bin)
                    .map_err(|_| "Failed to open Warden module binary".to_string())?;
                let key = fs::read(&key_path)
                    .map_err(|_| "Failed to open Warden module key file".to_string())?;
                let challenge = fs::read(&cr_path)
                    .map_err(|_| "Failed to open Warden challenge/response file".to_string())?;
                WardenModuleData::parse(&binary, &key, &challenge)
                    .map_err(|error| error.message(&key_path))
            })();
            match parsed {
                Ok(module) => {
                    if module.windows {
                        set.windows.push(Arc::new(module));
                    } else {
                        set.mac.push(Arc::new(module));
                    }
                }
                Err(message) => problems.push(format!("Failed to load {bin_text} - {message}")),
            }
        }
        ModuleLoadReport { set, problems }
    }

    /// Missing-module warnings when the matching OS gate is on
    /// (`WardenModuleMgr.cpp:83-94`, backticks verbatim).
    #[must_use]
    pub fn missing_module_warnings(&self, cfg: &WardenConfig) -> Vec<String> {
        let mut warnings = Vec::new();
        if self.windows.is_empty() && cfg.win_enabled {
            warnings.push(
                "No Windows Warden module found - reduced cheat detection capabilities! Check your `Warden.ModuleDir` in config!"
                    .to_string(),
            );
        }
        if self.mac.is_empty() && cfg.osx_enabled {
            warnings.push(
                "No macOS Warden module found - reduced cheat detection capabilities! Check your `Warden.ModuleDir` in config!"
                    .to_string(),
            );
        }
        warnings
    }

    /// Module count per OS (the fork picks `urand(0, len - 1)`).
    #[must_use]
    pub fn windows_module_count(&self) -> usize {
        self.windows.len()
    }

    /// Module count per OS.
    #[must_use]
    pub fn mac_module_count(&self) -> usize {
        self.mac.len()
    }

    /// Module by caller-drawn index (the caller draws
    /// `urand(0, count - 1)` like `GetWindowsModule`).
    #[must_use]
    pub fn windows_module(&self, index: usize) -> Option<&Arc<WardenModuleData>> {
        self.windows.get(index)
    }

    /// Module by caller-drawn index (like `GetMacModule`).
    #[must_use]
    pub fn mac_module(&self, index: usize) -> Option<&Arc<WardenModuleData>> {
        self.mac.get(index)
    }
}

/// Initial RC4 keys from the session key `K`
/// (`WardenKeyGenerator.h`): `taken = size / 2`,
/// `o1 = SHA1(first half)`, `o2 = SHA1(second half)`, then 16
/// bytes for input and 16 for output, refilling `o0` by
/// `SHA1(o1 || o0 || o2)` every 20 bytes.
///
/// Deviation note: the fork reads its uninitialized `taken`
/// member on the first `Generate`, so its first fill timing is
/// undefined; the port performs `FillUp` first, the only defined
/// steady state. The regression suite pins this reading with
/// golden vectors from an independent SHA1 oracle.
#[must_use]
pub fn derive_initial_keys(k_bytes: &[u8]) -> ([u8; 16], [u8; 16]) {
    fn sha1_20(data: &[u8]) -> [u8; 20] {
        Sha1::digest(data).into()
    }
    fn fill_up(state: &mut [u8; 20], first: &[u8; 20], second: &[u8; 20]) {
        let mut hasher = Sha1::new();
        hasher.update(first);
        hasher.update(&state[..]);
        hasher.update(second);
        *state = hasher.finalize().into();
    }
    let half = k_bytes.len() / 2;
    let first = sha1_20(&k_bytes[..half]);
    let second = sha1_20(&k_bytes[half..]);
    let mut state = [0u8; 20];
    let mut stream = Vec::with_capacity(32);
    while stream.len() < 32 {
        fill_up(&mut state, &first, &second);
        stream.extend_from_slice(&state);
    }
    // Exactly 32 bytes by construction; copy out without panicking.
    let mut input = [0u8; 16];
    let mut output = [0u8; 16];
    for (slot, byte) in input.iter_mut().zip(stream.iter()) {
        *slot = *byte;
    }
    for (slot, byte) in output.iter_mut().zip(stream.iter().skip(16)) {
        *slot = *byte;
    }
    (input, output)
}

/// Standard RC4 (the fork delegates to OpenSSL EVP RC4,
/// `RC4.h`): KSA over the key, PRGA XOR per byte. Carried here
/// so key rotation has a tested application point; the live
/// transport applies it around `SMSG`/`CMSG_WARDEN_DATA` frames
/// when the wire seam lands.
#[derive(Clone, Debug)]
pub struct Rc4 {
    state: [u8; 256],
    i: u8,
    j: u8,
}

impl Rc4 {
    /// Key-schedule from `key` (the fork always uses 16-byte
    /// keys; an empty key keeps the identity permutation,
    /// documented because the fork never exercises it).
    #[must_use]
    pub fn new(key: &[u8]) -> Self {
        let mut state = [0u8; 256];
        for (index, slot) in state.iter_mut().enumerate() {
            *slot = index as u8;
        }
        if !key.is_empty() {
            let mut j: u8 = 0;
            for index in 0..state.len() {
                j = j
                    .wrapping_add(state[index])
                    .wrapping_add(key[index % key.len()]);
                state.swap(index, j as usize);
            }
        }
        Self { state, i: 0, j: 0 }
    }

    /// In-place PRGA stream application (encrypt = decrypt).
    pub fn apply(&mut self, data: &mut [u8]) {
        for byte in data.iter_mut() {
            self.i = self.i.wrapping_add(1);
            self.j = self.j.wrapping_add(self.state[self.i as usize]);
            self.state.swap(self.i as usize, self.j as usize);
            let key = self.state
                [(self.state[self.i as usize].wrapping_add(self.state[self.j as usize])) as usize];
            *byte ^= key;
        }
    }
}

/// One verified packet checksum (`Warden::BuildChecksum`,
/// `Warden.cpp:411-423`): SHA1 over the bytes, XOR-folded as
/// five little-endian `u32`s.
#[must_use]
pub fn build_checksum(data: &[u8]) -> u32 {
    let digest: [u8; 20] = Sha1::digest(data).into();
    // Little-endian word fold: byte `i` lands at bit `(i % 4) * 8`
    // of its word, words XOR together.
    let mut checksum: u32 = 0;
    for (i, byte) in digest.iter().enumerate() {
        checksum ^= u32::from(*byte) << ((i % 4) * 8);
    }
    checksum
}

/// Session-check outcome. `Send` carries the plaintext
/// `SMSG_WARDEN_DATA` body (sub-opcode first); the transport
/// frames it as opcode 742 and RC4-encrypts it when the wire
/// seam lands. `Ban`/`Note`/`Ready` mirror `ApplyPenalty` and
/// `InitializeClient` state for the future world-side owner.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum WardenEvent {
    Send(Vec<u8>),
    Kick {
        reason: String,
    },
    Ban {
        reason: String,
        duration_secs: u32,
    },
    Note(String),
    /// `m_initialized` flipped true: the fork releases the held
    /// char-enum here (a seam; no packet is emitted by this
    /// module).
    Ready,
}

/// Live Warden session (`Warden`, `Warden.cpp:103-123`).
/// Clocks are absolute millisecond timestamps supplied by the
/// caller (`WorldTimer::getMSTime` in the fork); crypto state
/// tracks the `HandleChallengeResponse` key rotation
/// (`Warden.cpp:167-173`) while the transport seam owns
/// applying it.
#[derive(Clone, Debug)]
#[allow(clippy::struct_excessive_bools)] // fork session flag mirror
pub struct WardenSession {
    account_id: u32,
    client_build: u32,
    windows_client: bool,
    module: Option<Arc<WardenModuleData>>,
    maiev: bool,
    module_send_pending: bool,
    challenge: Option<ChallengeResponse>,
    timeout_deadline_ms: Option<u64>,
    scan_deadline_ms: Option<u64>,
    initialized: bool,
    input_key: [u8; 16],
    output_key: [u8; 16],
    xor: u8,
}

/// Create the session for an authenticated client, or `None`
/// when Warden stays inert for it (`Anticheat.cpp`
/// `CreateWardenForInternal`): GMs skip only under
/// `PlayersOnly`; Windows needs `WinEnabled`, Mac needs
/// `OSXEnabled`; Mac takes a module only on x86 (`WardenMac`
/// constructor). `pick` is the caller's `urand(0, count - 1)`
/// draw, so selection randomness stays with the world side.
#[allow(clippy::too_many_arguments)] // one fork gate row per input
#[must_use]
pub fn create_session(
    account_id: u32,
    client_build: u32,
    os: ClientOs,
    platform: ClientPlatform,
    account_security: u8,
    session_key: &[u8],
    cfg: &WardenConfig,
    modules: &ModuleSet,
    pick: usize,
) -> Option<WardenSession> {
    if account_security != security::PLAYER && cfg.players_only {
        return None;
    }
    let (windows_client, module) = match os {
        ClientOs::Win if cfg.win_enabled => (true, modules.windows_module(pick).cloned()),
        ClientOs::Mac if cfg.osx_enabled => (
            false,
            if platform == ClientPlatform::X86 {
                modules.mac_module(pick).cloned()
            } else {
                None
            },
        ),
        _ => return None,
    };
    let (input_key, output_key) = derive_initial_keys(session_key);
    Some(WardenSession {
        account_id,
        client_build,
        windows_client,
        module,
        maiev: true,
        module_send_pending: false,
        challenge: None,
        timeout_deadline_ms: None,
        scan_deadline_ms: None,
        initialized: false,
        input_key,
        output_key,
        xor: input_key[0],
    })
}

impl WardenSession {
    /// Session the packet queue belongs to (`m_accountId`).
    #[must_use]
    pub fn account_id(&self) -> u32 {
        self.account_id
    }

    /// Whether a fork module backs this session.
    #[must_use]
    pub fn has_module(&self) -> bool {
        self.module.is_some()
    }

    /// Client class: drives the checksum arm and the scan
    /// terminator framing when the scan engine lands.
    #[must_use]
    pub fn is_windows_client(&self) -> bool {
        self.windows_client
    }

    /// `m_initialized`: the fork releases the held char-enum now.
    #[must_use]
    pub fn is_initialized(&self) -> bool {
        self.initialized
    }

    /// Whether the response clock is running.
    #[must_use]
    pub fn timeout_running(&self) -> bool {
        self.timeout_deadline_ms.is_some()
    }

    /// Whether the scan clock is running.
    #[must_use]
    pub fn scan_clock_running(&self) -> bool {
        self.scan_deadline_ms.is_some()
    }

    /// Current input/output RC4 keys (rotated on challenge
    /// success; applied by the transport seam).
    #[must_use]
    pub fn crypto_keys(&self) -> ([u8; 16], [u8; 16]) {
        (self.input_key, self.output_key)
    }

    /// Current stream XOR (`m_xor`): `inputKey[0]`, updated to
    /// `clientKey[0]` on challenge success.
    #[must_use]
    pub fn stream_xor(&self) -> u8 {
        self.xor
    }

    /// Response clock expired (`Warden::Update` timeout arm,
    /// `Warden.cpp:651-656`; the fork skips it under `_DEBUG`,
    /// the port always enforces release behavior).
    #[must_use]
    pub fn check_timeout(&self, now_ms: u64) -> Option<WardenEvent> {
        if self
            .timeout_deadline_ms
            .is_some_and(|deadline| now_ms > deadline)
        {
            Some(WardenEvent::Kick {
                reason: TIMEOUT_KICK.to_string(),
            })
        } else {
            None
        }
    }

    /// Scan clock expired. The fork additionally requires empty
    /// pending/enqueued scans; that half belongs to the scan
    /// engine seam, so this only reports the clock.
    #[must_use]
    pub fn scan_due(&self, now_ms: u64) -> bool {
        self.scan_deadline_ms
            .is_some_and(|deadline| now_ms > deadline)
    }

    /// (Re)start the scan clock (`BeginScanClock`).
    pub fn begin_scan_clock(&mut self, now_ms: u64, cfg: &WardenConfig) {
        self.scan_deadline_ms = Some(now_ms + u64::from(cfg.scan_frequency_secs) * 1000);
    }

    fn begin_timeout(&mut self, now_ms: u64, cfg: &WardenConfig) {
        self.timeout_deadline_ms = Some(now_ms + u64::from(cfg.client_response_delay_secs) * 1000);
    }

    fn stop_timeout(&mut self) {
        self.timeout_deadline_ms = None;
    }

    fn stop_scan_clock(&mut self) {
        self.scan_deadline_ms = None;
    }

    /// Fork-exact `HandlePacket` verdicts (`Warden.cpp:472-623`)
    /// over the already-decrypted body (RC4 application is the
    /// transport seam). `challenge_pick` selects the challenge
    /// row on `MODULE_OK`, like the fork's `urand`.
    #[allow(clippy::too_many_lines)] // fork dispatch table transcription
    pub fn handle_packet(
        &mut self,
        now_ms: u64,
        payload: &[u8],
        challenge_pick: usize,
        cfg: &WardenConfig,
    ) -> Vec<WardenEvent> {
        let mut events = Vec::new();
        let Some((&opcode, body)) = payload.split_first() else {
            events.push(WardenEvent::Kick {
                reason: BYTE_BUFFER_KICK.to_string(),
            });
            return events;
        };
        // While a challenge is pending, only the hash result is
        // accepted (`Warden.cpp:483-489`).
        if self.challenge.is_some() && opcode != client_op::HASH_RESULT {
            events.push(WardenEvent::Kick {
                reason: format!(
                    "sent unexpected opcode ({opcode}) while awaiting hash challenge response"
                ),
            });
            return events;
        }
        match opcode {
            client_op::MODULE_MISSING => match self.module.clone() {
                None => events.push(WardenEvent::Kick {
                    reason: "Requested module when none was offered.".to_string(),
                }),
                Some(_) if self.maiev => events.push(WardenEvent::Kick {
                    reason: "Requested module when none was offered.".to_string(),
                }),
                Some(module) => {
                    if self.module_send_pending {
                        self.module_send_pending = false;
                        events.push(WardenEvent::Kick {
                            reason: "Failed to load module.  Kicking.".to_string(),
                        });
                    } else {
                        // `SendModuleToClient` (`Warden.cpp:199-225`):
                        // 500-byte MODULE_CACHE chunks, then the
                        // response clock runs.
                        for chunk in module.binary.chunks(MODULE_CACHE_CHUNK_SIZE) {
                            let mut packet = Vec::with_capacity(1 + 2 + chunk.len());
                            packet.push(server_op::MODULE_CACHE);
                            packet.extend_from_slice(&(chunk.len() as u16).to_le_bytes());
                            packet.extend_from_slice(chunk);
                            events.push(WardenEvent::Send(packet));
                        }
                        self.module_send_pending = true;
                        self.begin_timeout(now_ms, cfg);
                        events.push(WardenEvent::Note("Sending module".to_string()));
                    }
                }
            },
            client_op::MODULE_OK => match self.module.clone() {
                None => events.push(WardenEvent::Kick {
                    reason: "Loaded module without server request.".to_string(),
                }),
                Some(_) if self.maiev => events.push(WardenEvent::Kick {
                    reason: "Loaded module without server request.".to_string(),
                }),
                Some(module) => {
                    self.module_send_pending = false;
                    // `RequestChallenge` (`Warden.cpp:125-145`):
                    // random row, HASH_REQUEST + seed, clock runs.
                    // The fork asserts a non-empty row table; an
                    // empty table withholds the challenge instead
                    // (safe direction: the fork would abort).
                    if module.challenges.is_empty() {
                        events.push(WardenEvent::Note(
                            "Module has no challenge rows; challenge withheld".to_string(),
                        ));
                    } else {
                        let row = module.challenges[challenge_pick % module.challenges.len()];
                        let mut packet = Vec::with_capacity(1 + CHALLENGE_SEED_SIZE);
                        packet.push(server_op::HASH_REQUEST);
                        packet.extend_from_slice(&row.seed);
                        events.push(WardenEvent::Send(packet));
                        events.push(WardenEvent::Note("Sending challenge".to_string()));
                        self.challenge = Some(row);
                        self.begin_timeout(now_ms, cfg);
                    }
                }
            },
            client_op::CHEAT_CHECKS_RESULT => {
                // Windows non-maiev checksum arm
                // (`Warden.cpp:533-552`).
                if self.windows_client && !self.maiev {
                    // Short headers throw in the fork's stream
                    // reads (`ByteBufferException` → kick).
                    let (Some(len_bytes), Some(sum_bytes)) = (body.get(0..2), body.get(2..6))
                    else {
                        events.push(WardenEvent::Kick {
                            reason: BYTE_BUFFER_KICK.to_string(),
                        });
                        return events;
                    };
                    let length = u16::from_le_bytes([len_bytes[0], len_bytes[1]]) as usize;
                    let checksum = u32::from_le_bytes([
                        sum_bytes[0],
                        sum_bytes[1],
                        sum_bytes[2],
                        sum_bytes[3],
                    ]);
                    let rest = &body[6..];
                    if length > rest.len() {
                        events.push(WardenEvent::Kick {
                            reason: "wrong checksum length".to_string(),
                        });
                        return events;
                    }
                    if build_checksum(&rest[..length]) != checksum {
                        events.push(WardenEvent::Kick {
                            reason: "failed packet checksum".to_string(),
                        });
                        return events;
                    }
                }
                // `ReadScanResults` (`Warden.cpp:322-351`): no scan
                // engine is ported, so the pending set is always
                // empty and results are consumed with no
                // positives (named seam).
                self.stop_timeout();
                if self.maiev {
                    if let Some(module) = self.module.clone() {
                        // `SendModuleUse` (`Warden.cpp:177-197`).
                        let mut packet =
                            Vec::with_capacity(1 + MODULE_KEY_SIZE + MODULE_KEY_SIZE + 4);
                        packet.push(server_op::MODULE_USE);
                        packet.extend_from_slice(&module.hash);
                        packet.extend_from_slice(&module.key);
                        packet.extend_from_slice(&(module.binary.len() as u32).to_le_bytes());
                        events.push(WardenEvent::Send(packet));
                        self.stop_scan_clock();
                        self.begin_timeout(now_ms, cfg);
                        self.maiev = false;
                    } else {
                        self.begin_scan_clock(now_ms, cfg);
                    }
                } else {
                    self.begin_scan_clock(now_ms, cfg);
                }
                // Maiev without a module initializes on the first
                // check (`Warden.cpp:565-567`).
                if self.maiev && self.module.is_none() && !self.initialized {
                    self.initialized = true;
                    events.push(WardenEvent::Ready);
                }
            }
            client_op::MEM_CHECKS_RESULT => {
                // `Warden.cpp:572-577`: logged, explicitly no
                // action ("FIXME: Find when/why/how ...").
                events.push(WardenEvent::Note("Received mem checks result".to_string()));
            }
            client_op::HASH_RESULT => {
                events.push(WardenEvent::Note("Received hash result".to_string()));
                match self.challenge.take() {
                    // `HandleChallengeResponse` (`Warden.cpp:147-175`).
                    None => events.push(WardenEvent::Kick {
                        reason: "sent challenge response without request having been made"
                            .to_string(),
                    }),
                    Some(row) => {
                        if body.len() != CHALLENGE_REPLY_SIZE || body != row.reply.as_slice() {
                            // The fork leaves the pending row set
                            // and kicks; keep it so a second stray
                            // reply hits the same arm.
                            self.challenge = Some(row);
                            events.push(WardenEvent::Kick {
                                reason: "failed challenge response".to_string(),
                            });
                        } else {
                            self.stop_timeout();
                            self.input_key = row.client_key;
                            self.output_key = row.server_key;
                            self.xor = row.client_key[0];
                            events.push(WardenEvent::Note(
                                "Challenge response validated.  Warden packet encryption initialized."
                                    .to_string(),
                            ));
                            // Pre-1.8 clients never tick the module
                            // (`Warden.cpp:589-604`): no init, no
                            // scans, nothing further to enforce.
                            if self.client_build > CLIENT_BUILD_1_7_1 {
                                if !self.initialized {
                                    self.initialized = true;
                                    events.push(WardenEvent::Ready);
                                }
                                self.begin_scan_clock(now_ms, cfg);
                                // `RequestScans(InitialLogin)` bytes
                                // belong to the scan engine seam.
                            }
                        }
                    }
                }
            }
            client_op::MODULE_FAILED => events.push(WardenEvent::Kick {
                reason: "Module load failed.  Kicking.".to_string(),
            }),
            _ => events.push(WardenEvent::Kick {
                reason: format!("sent unknown opcode {opcode} of size {}", payload.len() - 1),
            }),
        }
        events
    }
}

/// Penalty resolution (`Warden::ApplyPenalty`,
/// `Warden.cpp:425-434`): an explicit penalty wins, else the
/// scan's own, else the configured default. Scans are a seam, so
/// callers pass `None` until they land; the ban duration comes
/// from `Warden.BanDuration` at the enforcement site.
#[must_use]
pub fn resolve_penalty(scan_penalty: Option<WardenPenalty>, cfg: &WardenConfig) -> WardenPenalty {
    scan_penalty.unwrap_or(cfg.default_penalty)
}
