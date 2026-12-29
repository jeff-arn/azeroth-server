//! SRP6 Lean-oracle differential test (JEF-327, slice JEF-366).
//!
//! The Lean oracle (`lean/AzerothSpec/SrpGen.lean`, driven as `lake exe
//! oracle srp`) emits one JSON object per line pinning an SRP6 handshake
//! input to the model's output; this test diffs every line against
//! `mangos-protocol` (`srp.rs` math + `auth.rs` packet builders). The
//! model takes SHA-1 as an oracle argument; the emitter instantiates it
//! with a from-spec pure Lean SHA-1, and the `sha1_probe` family diffs
//! that boundary hash directly against the `sha1` crate.
//!
//! Provenance: `vmangos-rs/crates/mangos-protocol/tests/srp_golden.rs`
//! (the 5 verifier vectors + handshake shapes), `dashboard/tests/
//! test_auth.py` (the 2 canonical vectors; USER3 is the named padded-feed
//! divergence), and offline knife-edge searches (K/M1 trailing-zero
//! feeds, 31-byte S, SHA-1 padding totals — baked as literals in the
//! emitter, re-derived nowhere here).
//!
//! Schema (kept in sync with `SrpGen.lean`): `{"id", "fn", "in",
//! "lean", "pins"}`. Bytes are JSON arrays, big values are uppercase hex
//! strings (`bn_to_hex` shape), usernames/passwords are raw byte arrays.
//! No floats, no nulls; the parser rejects them so emitter drift fails
//! loudly.
//!
//! Coverage: every golden pin belongs to the static `PINS` inventory
//! below (pin + `srp.rs`/`auth.rs` line ref). An unknown pin fails the
//! vector; an unhit pin fails the suite. Pins that make falsifiable
//! input-shape claims (padding totals, arm lengths, knife-edge markers,
//! honest-`A` provenance, the baked uppercase bytes, the USER3
//! inequality) are asserted, not just counted.
//!
//! Named divergence (never smoothed): the USER3 `verifier` vector
//! carries the dashboard's recorded verifier (`dash_v`, padded-feed
//! value). The suite asserts Lean == Rust on the minimal-feed value
//! AND that the Rust value differs from `dash_v` — the trip is
//! required, so a silent fix on either side fails loudly.
//!
//! The `ra_auth`/`soap_auth` families in the same goldens file belong to
//! `vmangos-rs/crates/mangosd/tests/srp_ra_lean_oracle.rs` (the RA/SOAP
//! decision fns live in `mangosd`); this test validates their ids and
//! counts as part of the file but skips their verdicts (see the
//! explicit match arm). Oracle-mode plumbing mirrors
//! `mangos-map/tests/xp_lean_oracle.rs`: the checked-in goldens at
//! `lean/goldens/srp.jsonl` (located via `CARGO_MANIFEST_DIR`, over-
//! ridable with `AZEROTH_GOLDENS`) plus a byte-stability leg that
//! re-emits `oracle srp` over pipes (`AZEROTH_ORACLE_BIN`, default
//! `lean/.lake/build/bin/oracle`; missing binary skips unless
//! `AZEROTH_ORACLE_REQUIRED=1`).
//!
//! Deliberately NOT diffed here (no callable Rust unit; the logic is
//! inline in `mangos-auth` socket handlers, and this slice does not
//! refactor production — see the DRT cells in `agent-docs/spec-mapping.md`):
//! `dbGate` composition (P-SRP-23; its `bn_from_hex` halves are diffed),
//! `reconnectGuard` (P-SRP-18 guards; `verify_reconnect_proof` is diffed,
//! including compute-through-zero vectors), the proof-step orchestration
//! (`logonProofStep`/`reconnectProofStep`; every called unit is diffed),
//! the reconnect challenge packet, the wrong-password `build > 6005`
//! arm (its `build_logon_failure` half is diffed), and the
//! `forcedRandomValue` VALUE math (Rust shape-sampled instead — see
//! `srp_random_shape_gates`).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;

use mangos_protocol::auth::{
    ACCOUNT_FLAG_PROPASS, PinGrid, VERSION_CHALLENGE, build_challenge_failure,
    build_logon_challenge_success, build_logon_failure, build_logon_proof_success, cmd, result,
};
use mangos_protocol::srp::{
    G, N_HEX, SALT_BYTES, SrpSession, bn_as_byte_array, bn_as_byte_array_padded, bn_from_binary,
    bn_from_hex, bn_to_hex, calculate_verifier, generate_salt, hash_session_key, prime_n,
    sha_pass_hash, verify_reconnect_proof,
};
use num_bigint::BigUint;
use sha1::{Digest, Sha1};

/// Vectors in `lean/goldens/srp.jsonl` (all families, both DRTs).
const EXPECTED_VECTORS: u32 = 178;

// Minimal JSON parser (objects, strings, integers, booleans, arrays).
// The schema has no floats or nulls; the parser rejects them so
// emitter drift fails loudly.

/// Parsed JSON value.
#[derive(Debug, Clone)]
enum Json {
    Str(String),
    Int(i128),
    Bool(bool),
    Arr(Vec<Json>),
    Obj(BTreeMap<String, Json>),
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn skip_ws(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.pos += 1;
        }
    }

    fn parse_value(&mut self) -> Result<Json, String> {
        self.skip_ws();
        match self.peek() {
            Some(b'{') => self.parse_obj().map(Json::Obj),
            Some(b'[') => self.parse_arr().map(Json::Arr),
            Some(b'"') => self.parse_str().map(Json::Str),
            Some(b't' | b'f') => self.parse_bool().map(Json::Bool),
            Some(b'-' | b'0'..=b'9') => self.parse_num().map(Json::Int),
            found => Err(format!("unexpected byte {found:?} at {}", self.pos)),
        }
    }

    fn parse_obj(&mut self) -> Result<BTreeMap<String, Json>, String> {
        self.pos += 1; // `{`
        let mut map = BTreeMap::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(map);
        }
        loop {
            self.skip_ws();
            if self.peek() != Some(b'"') {
                return Err(format!("expected string key at {}", self.pos));
            }
            let key = self.parse_str()?;
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err(format!("expected ':' at {}", self.pos));
            }
            self.pos += 1;
            let val = self.parse_value()?;
            if map.insert(key, val).is_some() {
                return Err("duplicate object key".to_owned());
            }
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(map);
                }
                found => {
                    return Err(format!(
                        "expected ',' or '}}' at {}, found {found:?}",
                        self.pos
                    ));
                }
            }
        }
    }

    fn parse_arr(&mut self) -> Result<Vec<Json>, String> {
        self.pos += 1; // `[`
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(items);
        }
        loop {
            items.push(self.parse_value()?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(items);
                }
                found => {
                    return Err(format!(
                        "expected ',' or ']' at {}, found {found:?}",
                        self.pos
                    ));
                }
            }
        }
    }

    fn parse_bool(&mut self) -> Result<bool, String> {
        if self.bytes[self.pos..].starts_with(b"true") {
            self.pos += 4;
            return Ok(true);
        }
        if self.bytes[self.pos..].starts_with(b"false") {
            self.pos += 5;
            return Ok(false);
        }
        Err(format!("bad literal at {}", self.pos))
    }

    /// Strict JSON integers (the schema emits no floats). A `.`/`e`
    /// suffix is rejected rather than truncated.
    fn parse_num(&mut self) -> Result<i128, String> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        let digits = self.pos;
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.pos += 1;
        }
        if self.pos == digits {
            return Err(format!("expected digits at {start}"));
        }
        if matches!(self.peek(), Some(b'.' | b'e' | b'E')) {
            return Err(format!("float syntax not in schema at {start}"));
        }
        let text = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|err| format!("bad number bytes: {err}"))?;
        text.parse::<i128>()
            .map_err(|err| format!("bad integer '{text}': {err}"))
    }

    fn parse_str(&mut self) -> Result<String, String> {
        self.pos += 1; // `"`
        let mut out = String::new();
        loop {
            match self.peek() {
                None => return Err("unterminated string".to_owned()),
                Some(b'"') => {
                    self.pos += 1;
                    return Ok(out);
                }
                Some(b'\\') => {
                    self.pos += 1;
                    out.push(self.parse_escape()?);
                }
                Some(c) if (0x20..0x7f).contains(&c) => {
                    out.push(char::from(c));
                    self.pos += 1;
                }
                Some(c) => return Err(format!("bad string byte {c:#x}")),
            }
        }
    }

    fn parse_escape(&mut self) -> Result<char, String> {
        match self.peek() {
            Some(b'"') => {
                self.pos += 1;
                Ok('"')
            }
            Some(b'\\') => {
                self.pos += 1;
                Ok('\\')
            }
            Some(b'/') => {
                self.pos += 1;
                Ok('/')
            }
            Some(b'b') => {
                self.pos += 1;
                Ok('\u{0008}')
            }
            Some(b'f') => {
                self.pos += 1;
                Ok('\u{000C}')
            }
            Some(b'n') => {
                self.pos += 1;
                Ok('\n')
            }
            Some(b'r') => {
                self.pos += 1;
                Ok('\r')
            }
            Some(b't') => {
                self.pos += 1;
                Ok('\t')
            }
            Some(b'u') => self.parse_hex_escape(),
            found => Err(format!("bad escape {found:?} at {}", self.pos)),
        }
    }

    fn parse_hex_escape(&mut self) -> Result<char, String> {
        self.pos += 1; // `u`
        if self.pos + 4 > self.bytes.len() {
            return Err("truncated unicode escape".to_owned());
        }
        let text = std::str::from_utf8(&self.bytes[self.pos..self.pos + 4])
            .map_err(|err| format!("bad escape bytes: {err}"))?;
        self.pos += 4;
        let code =
            u32::from_str_radix(text, 16).map_err(|err| format!("bad escape '{text}': {err}"))?;
        char::from_u32(code).ok_or_else(|| format!("bad code point '{text}'"))
    }
}

/// Parse one JSONL line; trailing bytes are rejected.
fn parse_line(line: &str) -> Result<Json, String> {
    let mut parser = Parser {
        bytes: line.as_bytes(),
        pos: 0,
    };
    let val = parser.parse_value()?;
    parser.skip_ws();
    if parser.pos != parser.bytes.len() {
        return Err(format!("trailing bytes at {}", parser.pos));
    }
    Ok(val)
}

// Record extraction. Every lookup is total with a context message; a
// missing key or mistyped value fails the vector, never panics.

fn as_obj<'a>(val: &'a Json, what: &str) -> Result<&'a BTreeMap<String, Json>, String> {
    match val {
        Json::Obj(map) => Ok(map),
        other => Err(format!("{what} is not an object: {other:?}")),
    }
}

fn get<'a>(obj: &'a BTreeMap<String, Json>, key: &str) -> Result<&'a Json, String> {
    obj.get(key).ok_or_else(|| format!("missing key '{key}'"))
}

fn as_int(val: &Json, what: &str) -> Result<i128, String> {
    match val {
        Json::Int(n) => Ok(*n),
        other => Err(format!("{what} is not an integer: {other:?}")),
    }
}

fn as_u32(val: &Json, what: &str) -> Result<u32, String> {
    let n = as_int(val, what)?;
    u32::try_from(n).map_err(|_| format!("{what} out of u32 range: {n}"))
}

fn as_u16(val: &Json, what: &str) -> Result<u16, String> {
    let n = as_int(val, what)?;
    u16::try_from(n).map_err(|_| format!("{what} out of u16 range: {n}"))
}

fn as_u8(val: &Json, what: &str) -> Result<u8, String> {
    let n = as_int(val, what)?;
    u8::try_from(n).map_err(|_| format!("{what} out of u8 range: {n}"))
}

fn as_str<'a>(val: &'a Json, what: &str) -> Result<&'a str, String> {
    match val {
        Json::Str(s) => Ok(s),
        other => Err(format!("{what} is not a string: {other:?}")),
    }
}

fn as_bool(val: &Json, what: &str) -> Result<bool, String> {
    match val {
        Json::Bool(b) => Ok(*b),
        other => Err(format!("{what} is not a bool: {other:?}")),
    }
}

fn as_arr<'a>(val: &'a Json, what: &str) -> Result<&'a Vec<Json>, String> {
    match val {
        Json::Arr(items) => Ok(items),
        other => Err(format!("{what} is not an array: {other:?}")),
    }
}

/// A byte array: every element must fit in `u8`.
fn get_bytes(obj: &BTreeMap<String, Json>, key: &str) -> Result<Vec<u8>, String> {
    let items = get(obj, key).and_then(|val| as_arr(val, key))?;
    items
        .iter()
        .enumerate()
        .map(|(i, val)| as_u8(val, &format!("{key}[{i}]")))
        .collect()
}

/// A fixed-width byte array.
fn get_bytes_n(obj: &BTreeMap<String, Json>, key: &str, want: usize) -> Result<Vec<u8>, String> {
    let bytes = get_bytes(obj, key)?;
    if bytes.len() != want {
        return Err(format!("{key} has {} bytes, want {want}", bytes.len()));
    }
    Ok(bytes)
}

/// A big value in `bn_to_hex` shape; must parse (these inputs are
/// canonical by construction — the `hex` family covers failures).
fn get_biguint(obj: &BTreeMap<String, Json>, key: &str) -> Result<BigUint, String> {
    let text = get(obj, key).and_then(|val| as_str(val, key))?;
    bn_from_hex(text).ok_or_else(|| format!("{key} hex does not parse: '{text}'"))
}

/// Uppercase hex of raw bytes (digest shape).
fn hex_upper(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut acc, b| {
        write!(acc, "{b:02X}").expect("write to String cannot fail");
        acc
    })
}

#[derive(Default)]
struct Ctx {
    fails: Vec<String>,
    per_fn: BTreeMap<String, u32>,
    pin_hits: BTreeMap<String, u32>,
    /// USER3 must-trip: set when a `dash_v` inequality trips.
    dash_trip: bool,
    /// Case-insensitivity triple (must all agree at the end).
    case_testuser: Option<String>,
    case_lower: Option<String>,
    case_upper: Option<String>,
    /// Garbage-identity and zero-identity verifiers (must agree).
    garbage_v: Option<String>,
    zero_v: Option<String>,
}

impl Ctx {
    fn fail(&mut self, msg: String) {
        self.fails.push(msg);
    }

    /// Record one golden pin: unknown pins fail loudly (emitter drift),
    /// known pins count toward the all-hit gate.
    fn pin(&mut self, id: u32, tag: &str) {
        if PINS.iter().any(|(known, _)| *known == tag) {
            *self.pin_hits.entry(tag.to_owned()).or_insert(0) += 1;
        } else {
            self.fail(format!("id {id}: unknown pin '{tag}'"));
        }
    }
}

// Pin inventory: every golden pin this test owns, with the Rust line
// reference it exercises. All-hit is gated (a pin that never fires is
// a dead vector or a dropped branch). The `ra_auth`/`soap_auth` pins
// live in the mangosd test's inventory; their vectors are skipped here
// (see the dispatch arm) but their ids still count toward the total.
const PINS: &[(&str, &str)] = &[
    // sha1_probe: the boundary hash vs the `sha1` crate.
    ("sha1-empty", "sha1 crate, empty input"),
    ("sha1-abc", "sha1 crate, \"abc\""),
    ("sha1-pad55", "sha1 crate, 55-byte input"),
    ("sha1-pad56", "sha1 crate, 56-byte input"),
    ("sha1-pad64", "sha1 crate, 64-byte input"),
    ("sha1-fips2", "sha1 crate, 112-byte FIPS vector"),
    // consts.
    ("const-n", "srp.rs:13 N_HEX"),
    ("const-g", "srp.rs:15 G"),
    ("const-saltbytes", "srp.rs:17 SALT_BYTES"),
    ("const-vc", "auth.rs:37 VERSION_CHALLENGE"),
    ("const-cmd", "auth.rs:7-18 cmd"),
    ("const-result", "auth.rs:22-33 result"),
    ("const-propass", "auth.rs:256 ACCOUNT_FLAG_PROPASS"),
    // encode: minimal-LE feed (P-SRP-1).
    ("enc-zero", "srp.rs:31-33 zero is empty"),
    ("enc-1", "srp.rs:31-33"),
    ("enc-255", "srp.rs:31-33"),
    ("enc-256", "srp.rs:31-33"),
    ("enc-258", "srp.rs:31-33"),
    ("enc-1234", "srp.rs:31-33"),
    ("enc-u32max", "srp.rs:31-33"),
    ("enc-u32max1", "srp.rs:31-33"),
    ("enc-nminus1", "srp.rs:31-33"),
    ("enc-n", "srp.rs:31-33"),
    ("enc-nplus1", "srp.rs:31-33"),
    ("enc-2n", "srp.rs:31-33"),
    // pad: padded-LE wire form (P-SRP-2).
    ("pad-0-0", "srp.rs:38-44"),
    ("pad-0-1", "srp.rs:38-44"),
    ("pad-0-32", "srp.rs:38-44"),
    ("pad-exact", "srp.rs:38-44 no-op width"),
    ("pad-grow", "srp.rs:38-44 extension"),
    ("pad-n32", "srp.rs:38-44"),
    ("pad-n33", "srp.rs:38-44"),
    ("pad-n1-32", "srp.rs:38-44"),
    ("pad-u32max", "srp.rs:38-44"),
    ("pad-u32max1", "srp.rs:38-44"),
    ("pad-2n32", "srp.rs:38-44 over-width value"),
    ("pad-2n64", "srp.rs:38-44"),
    ("pad-k40", "srp.rs:38-44"),
    // decode: LE bytes to integer (P-SRP-3).
    ("dec-empty", "srp.rs:48-50"),
    ("dec-zero1", "srp.rs:48-50"),
    ("dec-zero2", "srp.rs:48-50"),
    ("dec-1", "srp.rs:48-50"),
    ("dec-255", "srp.rs:48-50"),
    ("dec-256", "srp.rs:48-50"),
    ("dec-258", "srp.rs:48-50"),
    ("dec-zero32", "srp.rs:48-50"),
    ("dec-trail0", "srp.rs:48-50 trailing zeros"),
    ("dec-n", "srp.rs:48-50"),
    ("dec-n-trail0", "srp.rs:48-50 trailing zeros"),
    ("dec-2n", "srp.rs:48-50"),
    // hex: text boundary (P-SRP-4).
    ("hex-canonical", "srp.rs:54-63"),
    ("hex-lower", "srp.rs:61-63 lowercase"),
    ("hex-padded", "srp.rs:61-63 leading zeros"),
    ("hex-fail", "srp.rs:61-63 None arm"),
    // sha_pass: identity hashes (P-SRP-6).
    ("shapass-testuser", "srp.rs:80-92"),
    ("shapass-admingm", "srp.rs:80-92 mixed case"),
    ("shapass-ab", "srp.rs:80-92"),
    ("shapass-long", "srp.rs:80-92 spaces"),
    ("shapass-rusttest", "srp.rs:80-92"),
    ("shapass-user3", "srp.rs:80-92"),
    ("shapass-empty", "srp.rs:80-92 empty creds"),
    ("shapass-lower-user", "srp.rs:80-92 case-insensitive"),
    ("shapass-upper-pass", "srp.rs:80-92 case-insensitive"),
    ("shapass-eszett", "srp.rs:83-84 ß→SS (EXC-SRP-1)"),
    ("shapass-eacute", "srp.rs:83-84 é→É (EXC-SRP-1)"),
    ("shapass-umlaut", "srp.rs:83-84 ä/ö (EXC-SRP-1)"),
    ("shapass-dotless-i", "srp.rs:83-84 ı→I (EXC-SRP-1)"),
    ("shapass-euro", "srp.rs:83-84 € self-map (EXC-SRP-1)"),
    ("shapass-pad55", "srp.rs:80-92 55-byte input"),
    ("shapass-pad56", "srp.rs:80-92 56-byte input"),
    ("shapass-pad57", "srp.rs:80-92 57-byte input"),
    ("shapass-pad64", "srp.rs:80-92 64-byte input"),
    ("shapass-pad120", "srp.rs:80-92 120-byte input"),
    // verifier: v = g^x mod N (P-SRP-7).
    ("verifier-testuser", "srp.rs:111-124 + dashboard VECTORS[0]"),
    ("verifier-admingm", "srp.rs:111-124 + dashboard VECTORS[1]"),
    ("verifier-ab", "srp.rs:111-124"),
    ("verifier-long", "srp.rs:111-124"),
    ("verifier-rusttest", "srp.rs:111-124 31-byte salt"),
    ("verifier-user3", "srp.rs:111-124 1-byte salt"),
    ("dash-divergence-must-trip", "dashboard padded-feed defect"),
    ("ver-id19-sfull", "srp.rs:115-117 short mDigest"),
    ("ver-id21-sfull", "srp.rs:115-117 zero mDigest arm"),
    ("ver-id32-sfull", "srp.rs:115-117 zero mDigest arm"),
    ("ver-idgarbage-sfull", "srp.rs:112 unwrap_or_default"),
    ("ver-idzero-sfull", "srp.rs:112 zero identity"),
    ("ver-id20-sshort1", "srp.rs:120 minimal salt feed"),
    ("ver-id20-szero", "srp.rs:111-124 zero salt (EXC-SRP-2)"),
    // ephemeral: host public values (P-SRP-8).
    ("eph-canonical", "srp.rs:154-179"),
    ("eph-b0", "srp.rs:156 b=0"),
    ("eph-b1", "srp.rs:156 b=1"),
    ("eph-bN", "srp.rs:156 b=N"),
    ("eph-bN1", "srp.rs:156 b=N+1"),
    ("eph-v0", "srp.rs:157 v=0"),
    ("eph-s0", "srp.rs:177-179 zero salt wire"),
    ("eph-tiny", "srp.rs:154-167"),
    // session: guard + scrambler + value + key (P-SRP-10..13).
    ("sess-honest-min", "srp.rs:183-195 honest A, minimal"),
    ("sess-honest-pad32", "srp.rs:183-195 honest A, padded"),
    ("sess-a1", "srp.rs:183-195 A=7"),
    ("sess-a2", "srp.rs:183-195"),
    ("sess-trail0", "srp.rs:185 overlong A"),
    ("sess-pad55", "srp.rs:191 55-byte u input"),
    ("sess-pad56", "srp.rs:191 56-byte u input"),
    ("sess-pad57", "srp.rs:191 57-byte u input"),
    ("sess-nminus1", "srp.rs:186 accept beside N"),
    ("sess-nplus1", "srp.rs:186 accept beside N"),
    ("sess-aempty", "srp.rs:186 empty A rejects"),
    ("sess-azero1", "srp.rs:186 A=0 rejects"),
    ("sess-azero32", "srp.rs:186 A=0 rejects"),
    ("sess-aN-min", "srp.rs:186 A=N rejects"),
    ("sess-aN-pad32", "srp.rs:186 A=N rejects"),
    ("sess-a2N", "srp.rs:186 A=2N rejects"),
    ("sess-a3N", "srp.rs:186 A=3N rejects"),
    // proof: M1 compare + M2 (P-SRP-14..16).
    ("proof-canonical", "srp.rs:198-244"),
    ("proof-mixedcase-user", "srp.rs:198 as-sent username"),
    ("proof-k0-strip", "srp.rs:213 K trailing-zero feed"),
    ("proof-m0-strip", "srp.rs:227-230 M trailing-zero feed"),
    ("proof-sshort", "srp.rs:250-257 short S pad path"),
    ("proof-a1", "srp.rs:198-244"),
    ("proof-mismatch", "srp.rs:219-221 false arm"),
    // reconnect_verify: digest check (P-SRP-18).
    ("rc-honest", "srp.rs:271-286"),
    ("rc-r2flip", "srp.rs:285 false arm"),
    ("rc-r1flip", "srp.rs:285 false arm"),
    ("rc-pad55", "srp.rs:279-284 55-byte input"),
    ("rc-pad56", "srp.rs:279-284 56-byte input"),
    ("rc-pad57", "srp.rs:279-284 57-byte input"),
    ("rc-trail0-r1", "srp.rs:278-282 trailing-zero R1"),
    ("rc-empty-login", "srp.rs:271-286 compute-through"),
    ("rc-zero-proof", "srp.rs:271-286 compute-through"),
    ("rc-zero-key", "srp.rs:271-286 compute-through"),
    ("rc-r1zero", "srp.rs:278 t1=0 empty feed"),
    ("guard-inline-nodiff", "main.rs:1566-1574 inline guard"),
    // challenge_pkt: layout (P-SRP-19).
    ("pkt-5875", "auth.rs:189-216"),
    ("pkt-5427-notail", "auth.rs:212-214 no tail"),
    ("pkt-5428-tail0", "auth.rs:212-214 zero tail"),
    ("pkt-6005", "auth.rs:189-216"),
    ("pkt-8089", "auth.rs:189-216"),
    ("pkt-5875-pin", "auth.rs:208-211 PIN tail"),
    ("pkt-5428-pin", "auth.rs:208-211 PIN tail"),
    ("pkt-shortsalt", "auth.rs:206 1-byte salt"),
    ("pkt-salt31", "auth.rs:206 31-byte salt"),
    // proof_success_pkt: build arms (P-SRP-20).
    ("proofpkt-0", "auth.rs:242 <6299 arm"),
    ("proofpkt-5875", "auth.rs:242 <6299 arm"),
    ("proofpkt-6298", "auth.rs:242 <6299 arm"),
    ("proofpkt-6299", "auth.rs:244 <8089 arm"),
    ("proofpkt-8088", "auth.rs:244 <8089 arm"),
    ("proofpkt-8089", "auth.rs:246 PROPASS arm"),
    ("proofpkt-65535", "auth.rs:246 PROPASS arm"),
    // failure_pkts: failure shapes.
    ("fail-challenge-4", "auth.rs:228-230"),
    ("fail-challenge-9", "auth.rs:228-230"),
    ("fail-challenge-13", "auth.rs:228-230"),
    ("fail-proof-unknown", "auth.rs:222-224"),
    ("fail-proof-version", "auth.rs:222-224"),
    ("fail-reconnect-success", "auth.rs:222-224 P-SRP-18 tail"),
];

// Per-family checks. Each returns `Err` with a context message on any
// mismatch; the dispatcher records it against the vector id. `pins`
// carries the vector's tags for pin-keyed input-shape assertions.

type VecMap = BTreeMap<String, Json>;

fn run_sha1(input: &VecMap, golden: &VecMap) -> Result<(), String> {
    let msg = get_bytes(input, "msg")?;
    let want = get(golden, "digest").and_then(|val| as_str(val, "digest"))?;
    let got = hex_upper(&Sha1::digest(&msg));
    if got != want {
        return Err(format!("digest {got} != golden {want}"));
    }
    Ok(())
}

fn run_consts(input: &VecMap, golden: &VecMap) -> Result<(), String> {
    let which = get(input, "which").and_then(|val| as_str(val, "which"))?;
    if which == "srp" {
        let n_hex = get(golden, "n_hex").and_then(|val| as_str(val, "n_hex"))?;
        if n_hex != N_HEX {
            return Err(format!("n_hex {n_hex} != N_HEX"));
        }
        let g = get(golden, "g").and_then(|val| as_u32(val, "g"))?;
        if g != G {
            return Err(format!("g {g} != {G}"));
        }
        let salt_bytes = get(golden, "salt_bytes").and_then(|val| as_u32(val, "salt_bytes"))?;
        if salt_bytes as usize != SALT_BYTES {
            return Err(format!("salt_bytes {salt_bytes} != {SALT_BYTES}"));
        }
        return Ok(());
    }
    if which == "wire" {
        let vc = get_bytes_n(golden, "version_challenge", 16)?;
        if vc != VERSION_CHALLENGE.to_vec() {
            return Err("version_challenge mismatch".to_owned());
        }
        let cmd_got = get_bytes_n(golden, "cmd", 4)?;
        let cmd_want = [
            cmd::AUTH_LOGON_CHALLENGE,
            cmd::AUTH_LOGON_PROOF,
            cmd::AUTH_RECONNECT_CHALLENGE,
            cmd::AUTH_RECONNECT_PROOF,
        ];
        if cmd_got != cmd_want.to_vec() {
            return Err(format!("cmd {cmd_got:?} != {cmd_want:?}"));
        }
        let res = get(golden, "result").and_then(|val| as_obj(val, "result"))?;
        let check_code = |key: &str, want: u8| -> Result<(), String> {
            let got = get(res, key).and_then(|val| as_u8(val, key))?;
            if got != want {
                return Err(format!("result.{key} {got} != {want}"));
            }
            Ok(())
        };
        check_code("success", result::WOW_SUCCESS)?;
        check_code("unknown", result::WOW_FAIL_UNKNOWN_ACCOUNT)?;
        check_code("version", result::WOW_FAIL_VERSION_INVALID)?;
        check_code("noaccess", result::WOW_FAIL_FAIL_NOACCESS)?;
        let propass = get(golden, "propass").and_then(|val| as_u32(val, "propass"))?;
        if propass != ACCOUNT_FLAG_PROPASS {
            return Err(format!("propass {propass} != {ACCOUNT_FLAG_PROPASS}"));
        }
        return Ok(());
    }
    Err(format!("unknown consts which '{which}'"))
}

fn run_encode(input: &VecMap, golden: &VecMap) -> Result<(), String> {
    let val = get_biguint(input, "v")?;
    let want = get_bytes(golden, "min")?;
    let got = bn_as_byte_array(&val);
    if got != want {
        return Err(format!("encoding {got:?} != golden {want:?}"));
    }
    if (val == BigUint::ZERO) != want.is_empty() {
        return Err("zero value must encode empty and only zero does".to_owned());
    }
    Ok(())
}

fn run_pad(input: &VecMap, golden: &VecMap) -> Result<(), String> {
    let val = get_biguint(input, "v")?;
    let width = get(input, "width").and_then(|val| as_u32(val, "width"))?;
    let want = get_bytes(golden, "bytes")?;
    let got = bn_as_byte_array_padded(&val, width as usize);
    if got != want {
        return Err(format!("padded {got:?} != golden {want:?}"));
    }
    let min_len = bn_as_byte_array(&val).len();
    if got.len() != (width as usize).max(min_len) {
        return Err(format!("padded length {} breaks max-width", got.len()));
    }
    Ok(())
}

fn run_decode(input: &VecMap, golden: &VecMap) -> Result<(), String> {
    let bytes = get_bytes(input, "bytes")?;
    let want = get(golden, "v").and_then(|val| as_str(val, "v"))?;
    let got = bn_to_hex(&bn_from_binary(&bytes));
    if got != want {
        return Err(format!("decoded {got} != golden {want}"));
    }
    Ok(())
}

fn run_hex(input: &VecMap, golden: &VecMap) -> Result<(), String> {
    let text = get(input, "text").and_then(|val| as_str(val, "text"))?;
    let want_parsed = get(golden, "parsed").and_then(|val| as_bool(val, "parsed"))?;
    if let Some(val) = bn_from_hex(text) {
        if !want_parsed {
            return Err(format!("'{text}' parses here but golden says fail"));
        }
        let want_val = get(golden, "value").and_then(|val| as_str(val, "value"))?;
        let got = bn_to_hex(&val);
        if got != want_val {
            return Err(format!("value {got} != golden {want_val}"));
        }
        Ok(())
    } else {
        if want_parsed {
            return Err(format!("'{text}' fails here but golden says parse"));
        }
        if golden.contains_key("value") {
            return Err("failed parse must not carry a value".to_owned());
        }
        Ok(())
    }
}

fn run_sha_pass(
    ctx: &mut Ctx,
    input: &VecMap,
    golden: &VecMap,
    pins: &[String],
) -> Result<(), String> {
    let user_raw = get_bytes(input, "user")?;
    let pass_raw = get_bytes(input, "pass")?;
    let user =
        String::from_utf8(user_raw).map_err(|err| format!("user bytes are not UTF-8: {err}"))?;
    let pass =
        String::from_utf8(pass_raw).map_err(|err| format!("pass bytes are not UTF-8: {err}"))?;
    // The baked upper bytes must equal Rust's own uppercasing (this is
    // the EXC-SRP-1 mapping pin: a wrong bake fails loudly here).
    let upper_user_want = get_bytes(input, "user_upper")?;
    let upper_pass_want = get_bytes(input, "pass_upper")?;
    if user.to_uppercase().as_bytes() != upper_user_want.as_slice() {
        return Err(format!("baked user_upper != to_uppercase of {user:?}"));
    }
    if pass.to_uppercase().as_bytes() != upper_pass_want.as_slice() {
        return Err("baked pass_upper != to_uppercase of pass".to_owned());
    }
    let want = get(golden, "digest").and_then(|val| as_str(val, "digest"))?;
    let got = sha_pass_hash(&user, &pass);
    if got != want {
        return Err(format!("digest {got} != golden {want}"));
    }
    // Idempotence through the unit: pre-uppercased input hashes equal.
    let upper_user = String::from_utf8(upper_user_want)
        .map_err(|err| format!("baked user_upper not UTF-8: {err}"))?;
    let upper_pass = String::from_utf8(upper_pass_want)
        .map_err(|err| format!("baked pass_upper not UTF-8: {err}"))?;
    if sha_pass_hash(&upper_user, &upper_pass) != want {
        return Err("pre-uppercased input hashes differently".to_owned());
    }
    for tag in pins {
        if tag == "shapass-testuser" {
            ctx.case_testuser = Some(got.clone());
        } else if tag == "shapass-lower-user" {
            ctx.case_lower = Some(got.clone());
        } else if tag == "shapass-upper-pass" {
            ctx.case_upper = Some(got.clone());
        }
    }
    Ok(())
}

fn run_verifier(
    ctx: &mut Ctx,
    input: &VecMap,
    golden: &VecMap,
    pins: &[String],
) -> Result<(), String> {
    let sha_hex = get(input, "sha_hex").and_then(|val| as_str(val, "sha_hex"))?;
    let salt = get_biguint(input, "salt")?;
    let want = get(golden, "v").and_then(|val| as_str(val, "v"))?;
    let got = bn_to_hex(&calculate_verifier(sha_hex, &salt));
    if got != want {
        return Err(format!("verifier {got} != golden {want}"));
    }
    // USER3 must-trip: the dashboard's recorded padded-feed value must
    // differ from the minimal-feed value both sides compute here.
    if let Some(dash) = input.get("dash_v") {
        let dash_v = as_str(dash, "dash_v")?;
        if got == dash_v {
            return Err("dash_v inequality went silent".to_owned());
        }
        ctx.dash_trip = true;
    }
    // Pin-keyed arm shapes.
    if pins.iter().any(|tag| tag == "ver-id19-sfull") {
        check_identity_len(sha_hex, 19)?;
    }
    if pins.iter().any(|tag| tag == "ver-id21-sfull") {
        check_identity_len(sha_hex, 21)?;
    }
    if pins.iter().any(|tag| tag == "ver-id32-sfull") {
        check_identity_len(sha_hex, 32)?;
    }
    if pins.iter().any(|tag| tag == "ver-idgarbage-sfull") {
        if bn_from_hex(sha_hex).is_some() {
            return Err("garbage identity unexpectedly parses".to_owned());
        }
        ctx.garbage_v = Some(got.clone());
    }
    if pins.iter().any(|tag| tag == "ver-idzero-sfull") {
        if bn_from_hex(sha_hex) != Some(BigUint::ZERO) {
            return Err("zero identity pin has nonzero input".to_owned());
        }
        ctx.zero_v = Some(got.clone());
    }
    if pins.iter().any(|tag| tag == "ver-id20-sshort1") && salt != BigUint::from(1u32) {
        return Err("short-salt pin has non-1 salt".to_owned());
    }
    if pins.iter().any(|tag| tag == "ver-id20-szero") && salt != BigUint::ZERO {
        return Err("zero-salt pin has nonzero salt".to_owned());
    }
    Ok(())
}

/// The `ver-idNN` pins claim an exact identity byte length.
fn check_identity_len(sha_hex: &str, want: usize) -> Result<(), String> {
    let identity = bn_from_hex(sha_hex).ok_or_else(|| format!("'{sha_hex}' does not parse"))?;
    let len = bn_as_byte_array(&identity).len();
    if len != want {
        return Err(format!("identity length {len} != pin claim {want}"));
    }
    Ok(())
}

fn run_ephemeral(input: &VecMap, golden: &VecMap) -> Result<(), String> {
    let val = get_biguint(input, "v")?;
    let salt = get_biguint(input, "s")?;
    let sec = get_biguint(input, "b")?;
    let sess = SrpSession::host_ephemeral_with_b(val, salt.clone(), sec);
    let want32 = get_bytes(golden, "B32")?;
    let got32 = sess.public_b_bytes32();
    if got32 != want32 {
        return Err("B32 wire bytes mismatch".to_owned());
    }
    let want_b = get(golden, "B").and_then(|val| as_str(val, "B"))?;
    let got_b = bn_to_hex(&bn_from_binary(&got32));
    if got_b != want_b {
        return Err(format!("B {got_b} != golden {want_b}"));
    }
    let want_salt = get_bytes(golden, "salt_wire")?;
    if sess.salt_bytes() != want_salt {
        return Err("salt wire bytes mismatch".to_owned());
    }
    Ok(())
}

/// Independent client-style recomputation of `(u, S, K)` straight from
/// the `sha1` crate and `num-bigint` (the `srp_golden.rs` handshake
/// pattern): validates the golden `u`/`S` echoes, which `SrpSession`
/// keeps private, without trusting either side's pipeline.
fn independent_chain(
    big_a: &BigUint,
    val: &BigUint,
    sec: &BigUint,
    big_b: &BigUint,
) -> (BigUint, BigUint, [u8; 40]) {
    let n = prime_n();
    let mut a_feed = bn_as_byte_array(big_a);
    a_feed.extend_from_slice(&bn_as_byte_array(big_b));
    let scrambler = bn_from_binary(&Sha1::digest(&a_feed));
    let base = (big_a * val.modpow(&scrambler, &n)) % &n;
    let ses_val = base.modpow(sec, &n);
    let key = hash_session_key(&ses_val);
    (scrambler, ses_val, key)
}

fn run_session(input: &VecMap, golden: &VecMap, pins: &[String]) -> Result<(), String> {
    let val = get_biguint(input, "v")?;
    let salt = get_biguint(input, "s")?;
    let sec = get_biguint(input, "b")?;
    let a_bytes = get_bytes(input, "a_bytes")?;
    let mut sess = SrpSession::host_ephemeral_with_b(val.clone(), salt, sec.clone());
    let want_ok = get(golden, "accepted").and_then(|val| as_bool(val, "accepted"))?;
    let got_ok = sess.calculate_session_key(&a_bytes);
    if got_ok != want_ok {
        return Err(format!("accepted {got_ok} != golden {want_ok}"));
    }
    let big_a = bn_from_binary(&a_bytes);
    let want_a = get(golden, "A").and_then(|val| as_str(val, "A"))?;
    if bn_to_hex(&big_a) != want_a {
        return Err("A echo mismatch".to_owned());
    }
    // Honest-A provenance: A must equal g^a mod N for the carried secret.
    if let Some(secret) = input.get("a_secret") {
        let sec_str = as_str(secret, "a_secret")?;
        let client_a = bn_from_hex(sec_str).ok_or_else(|| format!("a_secret '{sec_str}' bad"))?;
        let expect_a = BigUint::from(G).modpow(&client_a, &prime_n());
        if big_a != expect_a {
            return Err("A != g^a mod N for the carried secret".to_owned());
        }
    }
    let big_b = bn_from_binary(&sess.public_b_bytes32());
    check_session_pin_shapes(&a_bytes, &big_a, &big_b, pins)?;
    if !want_ok {
        for key in ["u", "S", "K", "Khex"] {
            if golden.contains_key(key) {
                return Err(format!("rejected vector must not carry {key}"));
            }
        }
        return Ok(());
    }
    let want_k_bytes = get_bytes_n(golden, "K", 40)?;
    if sess.session_key_bytes().as_slice() != want_k_bytes.as_slice() {
        return Err("K bytes mismatch".to_owned());
    }
    let want_hex = get(golden, "Khex").and_then(|val| as_str(val, "Khex"))?;
    if sess.session_key_hex() != want_hex {
        return Err("Khex mismatch".to_owned());
    }
    // The u/S echoes, checked against the independent chain.
    let (scrambler, ses_val, key) = independent_chain(&big_a, &val, &sec, &big_b);
    let want_u = get(golden, "u").and_then(|val| as_str(val, "u"))?;
    if bn_to_hex(&scrambler) != want_u {
        return Err("u echo mismatch vs independent chain".to_owned());
    }
    let want_s = get(golden, "S").and_then(|val| as_str(val, "S"))?;
    if bn_to_hex(&ses_val) != want_s {
        return Err("S echo mismatch vs independent chain".to_owned());
    }
    if key.as_slice() != want_k_bytes.as_slice() {
        return Err("K mismatch vs independent chain".to_owned());
    }
    Ok(())
}

/// Pin-keyed `session` input shapes: every falsifiable pin claim.
fn check_session_pin_shapes(
    a_bytes: &[u8],
    big_a: &BigUint,
    big_b: &BigUint,
    pins: &[String],
) -> Result<(), String> {
    let prime = prime_n();
    let has = |tag: &str| pins.iter().any(|pin| pin == tag);
    if (has("sess-aN-min") || has("sess-aN-pad32")) && big_a != &prime {
        return Err("A=N pin without A == N".to_owned());
    }
    if has("sess-a2N") && big_a != &(BigUint::from(2u32) * &prime) {
        return Err("A=2N pin without A == 2N".to_owned());
    }
    if has("sess-a3N") && big_a != &(BigUint::from(3u32) * &prime) {
        return Err("A=3N pin without A == 3N".to_owned());
    }
    if has("sess-nminus1") && big_a + BigUint::from(1u32) != prime {
        return Err("N-1 pin without A == N-1".to_owned());
    }
    if has("sess-nplus1") && big_a != &(prime.clone() + BigUint::from(1u32)) {
        return Err("N+1 pin without A == N+1".to_owned());
    }
    if has("sess-aempty") && !a_bytes.is_empty() {
        return Err("empty-A pin with nonempty input".to_owned());
    }
    if has("sess-trail0") && (big_a != &BigUint::from(7u32) || a_bytes.last() != Some(&0)) {
        return Err("overlong-A pin shape broken".to_owned());
    }
    if has("sess-a1") && big_a != &BigUint::from(7u32) {
        return Err("a=1 pin without A == 7".to_owned());
    }
    if has("sess-honest-min") && a_bytes.to_vec() != bn_as_byte_array(big_a) {
        return Err("minimal-A pin with padded input".to_owned());
    }
    if has("sess-honest-pad32") && a_bytes.len() != 32 {
        return Err("padded-A pin without 32 input bytes".to_owned());
    }
    for (tag, want_total) in [("sess-pad55", 55), ("sess-pad56", 56), ("sess-pad57", 57)] {
        if has(tag) {
            let total = bn_as_byte_array(big_a).len() + bn_as_byte_array(big_b).len();
            if total != want_total {
                return Err(format!("{tag} feeds total {total}, want {want_total}"));
            }
        }
    }
    Ok(())
}

fn run_proof(input: &VecMap, golden: &VecMap, pins: &[String]) -> Result<(), String> {
    let val = get_biguint(input, "v")?;
    let salt = get_biguint(input, "s")?;
    let sec = get_biguint(input, "b")?;
    let user_raw = get_bytes(input, "user")?;
    let user =
        String::from_utf8(user_raw).map_err(|err| format!("user bytes are not UTF-8: {err}"))?;
    let secret = get(input, "a_secret").and_then(|val| as_str(val, "a_secret"))?;
    let client_a = bn_from_hex(secret).ok_or_else(|| format!("a_secret '{secret}' bad"))?;
    let big_a = BigUint::from(G).modpow(&client_a, &prime_n());
    let want_a = get(golden, "A").and_then(|val| as_str(val, "A"))?;
    if bn_to_hex(&big_a) != want_a {
        return Err("A != g^a mod N".to_owned());
    }
    let mut sess = SrpSession::host_ephemeral_with_b(val.clone(), salt, sec.clone());
    let wire_a = bn_as_byte_array_padded(&big_a, 32);
    if !sess.calculate_session_key(&wire_a) {
        return Err("honest A rejected".to_owned());
    }
    let want_ok = get(golden, "accepted").and_then(|val| as_bool(val, "accepted"))?;
    if !want_ok {
        return Err("proof vector must be accepted".to_owned());
    }
    sess.calculate_proof(&user);
    let m1_hex = get(golden, "M1").and_then(|val| as_str(val, "M1"))?;
    let m1 = hex_to_20(m1_hex)?;
    if !sess.proof_matches(&m1) {
        return Err("true M1 does not match".to_owned());
    }
    let mismatched = pins.iter().any(|tag| tag == "proof-mismatch");
    if mismatched {
        let mut bad = m1;
        bad[0] ^= 0xFF;
        if sess.proof_matches(&bad) {
            return Err("flipped M1 unexpectedly matches".to_owned());
        }
    }
    let want_match = get(golden, "match").and_then(|val| as_bool(val, "match"))?;
    if want_match == mismatched {
        return Err("golden match flag disagrees with pins".to_owned());
    }
    let want_k_bytes = get_bytes_n(golden, "K", 40)?;
    if sess.session_key_bytes().as_slice() != want_k_bytes.as_slice() {
        return Err("K bytes mismatch".to_owned());
    }
    let want_hex = get(golden, "Khex").and_then(|val| as_str(val, "Khex"))?;
    if sess.session_key_hex() != want_hex {
        return Err("Khex mismatch".to_owned());
    }
    let want_m2 = get(golden, "M2").and_then(|val| as_str(val, "M2"))?;
    if hex_upper(&sess.finalize()) != want_m2 {
        return Err("M2 mismatch".to_owned());
    }
    if pins.iter().any(|tag| tag == "proof-sshort") {
        // S is private, so re-derive it independently and check the
        // short pad path actually fired.
        let big_b = bn_from_binary(&sess.public_b_bytes32());
        let (_, ses_val, _) = independent_chain(&big_a, &val, &sec, &big_b);
        let s_len = bn_as_byte_array(&ses_val).len();
        if s_len >= 32 {
            return Err(format!("short-S pin with {s_len}-byte S"));
        }
    }
    check_proof_pin_shapes(&user, &m1, &want_k_bytes, &big_a, pins)
}

/// Pin-keyed `proof` shapes: the trap arms and knife-edge markers.
fn check_proof_pin_shapes(
    user: &str,
    m1: &[u8; 20],
    key: &[u8],
    big_a: &BigUint,
    pins: &[String],
) -> Result<(), String> {
    let has = |tag: &str| pins.iter().any(|pin| pin == tag);
    if has("proof-mixedcase-user") && user == user.to_uppercase() {
        return Err("mixed-case pin with all-upper username".to_owned());
    }
    if has("proof-k0-strip") && key.last() != Some(&0) {
        return Err("K-strip pin without trailing-zero K".to_owned());
    }
    if has("proof-m0-strip") && m1.last() != Some(&0) {
        return Err("M-strip pin without trailing-zero M1".to_owned());
    }
    if has("proof-sshort") && bn_as_byte_array(big_a).len() != 32 {
        return Err("short-S pin without full-width A".to_owned());
    }
    Ok(())
}

/// 40-char uppercase hex to a 20-byte digest.
fn hex_to_20(text: &str) -> Result<[u8; 20], String> {
    if text.len() != 40 {
        return Err(format!("digest hex length {} != 40", text.len()));
    }
    let mut out = [0u8; 20];
    for (i, slot) in out.iter_mut().enumerate() {
        let pair = text
            .get(2 * i..2 * i + 2)
            .ok_or_else(|| format!("digest hex truncated at byte {i}"))?;
        *slot =
            u8::from_str_radix(pair, 16).map_err(|_| format!("digest hex pair '{pair}' bad"))?;
    }
    Ok(out)
}

fn run_reconnect(input: &VecMap, golden: &VecMap, pins: &[String]) -> Result<(), String> {
    let login_raw = get_bytes(input, "login")?;
    let login = String::from_utf8(login_raw.clone())
        .map_err(|err| format!("login bytes are not UTF-8: {err}"))?;
    let r1_vec = get_bytes_n(input, "r1", 16)?;
    let mut r1 = [0u8; 16];
    r1.copy_from_slice(&r1_vec);
    let proof = get_biguint(input, "proof")?;
    let key = get_biguint(input, "key")?;
    let r2_vec = get_bytes_n(input, "r2", 20)?;
    let mut r2 = [0u8; 20];
    r2.copy_from_slice(&r2_vec);
    let want_match = get(golden, "match").and_then(|val| as_bool(val, "match"))?;
    let got = verify_reconnect_proof(&login, &r1, &proof, &key, &r2);
    if got != want_match {
        return Err(format!("verdict {got} != golden {want_match}"));
    }
    // The golden digest, checked against an independent `sha1` hashing
    // (validates the digest field; the unit call above validates the
    // verdict).
    let mut feed = login_raw;
    feed.extend_from_slice(&bn_as_byte_array(&bn_from_binary(&r1_vec)));
    feed.extend_from_slice(&bn_as_byte_array(&proof));
    feed.extend_from_slice(&bn_as_byte_array(&key));
    let want_digest = get(golden, "digest").and_then(|val| as_str(val, "digest"))?;
    if hex_upper(&Sha1::digest(&feed)) != want_digest {
        return Err("digest mismatch vs independent hashing".to_owned());
    }
    check_reconnect_pin_shapes(&r1_vec, &proof, &key, &feed, &login, pins)
}

/// Pin-keyed `reconnect_verify` shapes: padding totals, zero arms, and
/// the polarity of every verdict (positives must trip true).
fn check_reconnect_pin_shapes(
    r1: &[u8],
    proof: &BigUint,
    key: &BigUint,
    feed: &[u8],
    login: &str,
    pins: &[String],
) -> Result<(), String> {
    let has = |tag: &str| pins.iter().any(|pin| pin == tag);
    for (tag, want_total) in [("rc-pad55", 55), ("rc-pad56", 56), ("rc-pad57", 57)] {
        if has(tag) && feed.len() != want_total {
            return Err(format!(
                "{tag} input totals {}, want {want_total}",
                feed.len()
            ));
        }
    }
    if has("rc-trail0-r1") && (r1[0] == 0 || r1[1..].iter().any(|b| *b != 0)) {
        return Err("trailing-zero R1 pin shape broken".to_owned());
    }
    if has("rc-r1zero") && r1.iter().any(|b| *b != 0) {
        return Err("zero-R1 pin with nonzero input".to_owned());
    }
    if has("rc-empty-login") && !login.is_empty() {
        return Err("empty-login pin with nonempty login".to_owned());
    }
    if has("rc-zero-proof") && proof != &BigUint::ZERO {
        return Err("zero-proof pin with nonzero value".to_owned());
    }
    if has("rc-zero-key") && key != &BigUint::ZERO {
        return Err("zero-key pin with nonzero value".to_owned());
    }
    Ok(())
}

fn run_challenge(input: &VecMap, golden: &VecMap, pins: &[String]) -> Result<(), String> {
    let b32 = get_bytes(input, "B32")?;
    let g = get_bytes(input, "g")?;
    let n32 = get_bytes(input, "N32")?;
    let salt = get_bytes(input, "salt")?;
    let build = get(input, "build").and_then(|val| as_u16(val, "build"))?;
    let pin_obj = get(input, "pin").and_then(|val| as_obj(val, "pin"))?;
    let present = get(pin_obj, "present").and_then(|val| as_bool(val, "present"))?;
    let pin = if present {
        let seed = get_bytes_n(pin_obj, "seed", 4)?;
        let salt16_vec = get_bytes_n(pin_obj, "salt16", 16)?;
        let mut salt16 = [0u8; 16];
        salt16.copy_from_slice(&salt16_vec);
        // The golden carries wire bytes (little-endian on the wire);
        // the builder takes the `u32` it writes little-endian.
        Some(PinGrid {
            grid_seed_be: u32::from_le_bytes([seed[0], seed[1], seed[2], seed[3]]),
            salt: salt16,
        })
    } else {
        None
    };
    let want = get_bytes(golden, "pkt")?;
    let got = build_logon_challenge_success(&b32, &g, &n32, &salt, build, pin);
    if got != want {
        return Err(format!(
            "packet len {} != golden len {}",
            got.len(),
            want.len()
        ));
    }
    let has = |tag: &str| pins.iter().any(|pin| pin == tag);
    if has("pkt-shortsalt") && salt.len() != 1 {
        return Err("short-salt pin without 1-byte salt".to_owned());
    }
    if has("pkt-salt31") && salt.len() != 31 {
        return Err("salt31 pin without 31-byte salt".to_owned());
    }
    if (has("pkt-5875-pin") || has("pkt-5428-pin")) && !present {
        return Err("PIN pin without a PIN tail".to_owned());
    }
    Ok(())
}

fn run_proof_success(input: &VecMap, golden: &VecMap) -> Result<(), String> {
    let build = get(input, "build").and_then(|val| as_u16(val, "build"))?;
    let m2_vec = get_bytes_n(input, "m2", 20)?;
    let mut m2 = [0u8; 20];
    m2.copy_from_slice(&m2_vec);
    let want = get_bytes(golden, "pkt")?;
    if build_logon_proof_success(build, &m2) != want {
        return Err("packet mismatch".to_owned());
    }
    Ok(())
}

fn run_failure(input: &VecMap, golden: &VecMap) -> Result<(), String> {
    let stage = get(input, "stage").and_then(|val| as_str(val, "stage"))?;
    let want = get_bytes(golden, "pkt")?;
    if stage == "challenge" {
        let err = get(input, "error").and_then(|val| as_u8(val, "error"))?;
        if build_challenge_failure(err) != want {
            return Err("challenge failure packet mismatch".to_owned());
        }
        return Ok(());
    }
    if stage == "logon" {
        let code = get(input, "cmd").and_then(|val| as_u8(val, "cmd"))?;
        let err = get(input, "error").and_then(|val| as_u8(val, "error"))?;
        if build_logon_failure(code, err) != want {
            return Err("logon failure packet mismatch".to_owned());
        }
        return Ok(());
    }
    Err(format!("unknown failure stage '{stage}'"))
}

fn check_vector(ctx: &mut Ctx, id: u32, val: &Json) {
    match dispatch_vector(ctx, val) {
        // Pins count as hit only when the verdict agrees.
        Ok(pins) => {
            for tag in &pins {
                ctx.pin(id, tag);
            }
        }
        Err(err) => ctx.fail(format!("id {id}: {err}")),
    }
}

/// Run one vector's family check, returning its pins on agreement.
fn dispatch_vector(ctx: &mut Ctx, val: &Json) -> Result<Vec<String>, String> {
    let vec = as_obj(val, "vector")?;
    let fname = get(vec, "fn").and_then(|val| as_str(val, "fn"))?;
    *ctx.per_fn.entry(fname.to_owned()).or_insert(0) += 1;
    let input = get(vec, "in").and_then(|val| as_obj(val, "in"))?;
    let golden = get(vec, "lean").and_then(|val| as_obj(val, "lean"))?;
    let pin_vals = get(vec, "pins").and_then(|val| as_arr(val, "pins"))?;
    let mut pins = Vec::with_capacity(pin_vals.len());
    for pin in pin_vals {
        pins.push(as_str(pin, "pin")?.to_owned());
    }
    // The RA/SOAP families belong to the mangosd DRT (their decision
    // fns live there); ids and counts still validate file-wide.
    if fname == "ra_auth" || fname == "soap_auth" {
        return Ok(Vec::new());
    }
    match fname {
        "sha1_probe" => run_sha1(input, golden)?,
        "consts" => run_consts(input, golden)?,
        "encode" => run_encode(input, golden)?,
        "pad" => run_pad(input, golden)?,
        "decode" => run_decode(input, golden)?,
        "hex" => run_hex(input, golden)?,
        "sha_pass" => run_sha_pass(ctx, input, golden, &pins)?,
        "verifier" => run_verifier(ctx, input, golden, &pins)?,
        "ephemeral" => run_ephemeral(input, golden)?,
        "session" => run_session(input, golden, &pins)?,
        "proof" => run_proof(input, golden, &pins)?,
        "reconnect_verify" => run_reconnect(input, golden, &pins)?,
        "challenge_pkt" => run_challenge(input, golden, &pins)?,
        "proof_success_pkt" => run_proof_success(input, golden)?,
        "failure_pkts" => run_failure(input, golden)?,
        other => return Err(format!("unknown fn '{other}'")),
    }
    Ok(pins)
}

fn print_report(ctx: &Ctx, count: u32) {
    println!("vectors: {count}");
    for (fname, n) in &ctx.per_fn {
        println!("  {fname}: {n}");
    }
    println!("dash-divergence tripped: {}", ctx.dash_trip);
    for (tag, loc) in PINS {
        let hits = ctx.pin_hits.get(*tag).copied().unwrap_or(0);
        println!("  pin {tag} ({loc}): {hits}");
    }
    let hit = PINS
        .iter()
        .filter(|pair| ctx.pin_hits.contains_key(pair.0))
        .count();
    println!("pins: {hit}/{} hit", PINS.len());
}

fn golden_path() -> PathBuf {
    if let Ok(path) = std::env::var("AZEROTH_GOLDENS") {
        return PathBuf::from(path);
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../lean/goldens/srp.jsonl")
}

fn oracle_path() -> PathBuf {
    if let Ok(path) = std::env::var("AZEROTH_ORACLE_BIN") {
        return PathBuf::from(path);
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../lean/.lake/build/bin/oracle")
}

fn check_stability(ctx: &mut Ctx, golden_bytes: &[u8]) {
    let bin = oracle_path();
    if !bin.exists() {
        if std::env::var("AZEROTH_ORACLE_REQUIRED").as_deref() == Ok("1") {
            ctx.fail(format!("oracle binary missing at {}", bin.display()));
        } else {
            println!(
                "oracle binary absent ({}): stability leg skipped",
                bin.display()
            );
        }
        return;
    }
    match Command::new(&bin).arg("srp").output() {
        Ok(out) if out.status.success() && out.stdout.as_slice() == golden_bytes => {
            println!("stability: fresh oracle emission byte-identical");
        }
        Ok(out) => {
            let fresh = String::from_utf8_lossy(&out.stdout);
            let filed = String::from_utf8_lossy(golden_bytes);
            let mut detail = format!(
                "line count {} vs {}",
                fresh.lines().count(),
                filed.lines().count()
            );
            for (n, (a, b)) in fresh.lines().zip(filed.lines()).enumerate() {
                if a != b {
                    detail = format!("first diff at line {n}:\n  fresh: {a}\n  filed: {b}");
                    break;
                }
            }
            let stderr: String = String::from_utf8_lossy(&out.stderr)
                .chars()
                .take(500)
                .collect();
            ctx.fail(format!(
                "oracle stability mismatch ({detail}); status {}; stderr: {stderr}",
                out.status
            ));
        }
        Err(err) => ctx.fail(format!("run oracle {}: {err}", bin.display())),
    }
}

#[test]
fn lean_srp_goldens_match_rust() {
    let path = golden_path();
    let bytes = match std::fs::read(&path) {
        Ok(found) => found,
        Err(err) => panic!("read {}: {err}", path.display()),
    };
    let text = match String::from_utf8(bytes.clone()) {
        Ok(found) => found,
        Err(err) => panic!("goldens not UTF-8: {err}"),
    };
    let mut ctx = Ctx::default();
    let mut count: u32 = 0;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let id = count;
        count += 1;
        match parse_line(line) {
            Ok(val) => {
                let serial = as_obj(&val, "vector")
                    .and_then(|obj| get(obj, "id"))
                    .and_then(|val| as_u32(val, "id"));
                match serial {
                    Ok(got) if got == id => {}
                    Ok(got) => ctx.fail(format!("line {id}: id field is {got}")),
                    Err(err) => ctx.fail(format!("line {id}: {err}")),
                }
                check_vector(&mut ctx, id, &val);
            }
            Err(err) => ctx.fail(format!("line {id}: {err}")),
        }
    }
    if count != EXPECTED_VECTORS {
        ctx.fail(format!("expected {EXPECTED_VECTORS} vectors, got {count}"));
    }
    if !ctx.dash_trip {
        ctx.fail("dash-divergence pin never tripped".to_owned());
    }
    match (&ctx.case_testuser, &ctx.case_lower, &ctx.case_upper) {
        (Some(a), Some(b), Some(c)) if a == b && b == c => {}
        triple => ctx.fail(format!("case-insensitive triple disagrees: {triple:?}")),
    }
    match (&ctx.garbage_v, &ctx.zero_v) {
        (Some(a), Some(b)) if a == b => {}
        pair => ctx.fail(format!(
            "garbage-vs-zero identity verifiers disagree: {pair:?}"
        )),
    }
    print_report(&ctx, count);
    for (tag, loc) in PINS {
        if !ctx.pin_hits.contains_key(*tag) {
            ctx.fail(format!("pin never hit: {tag} ({loc})"));
        }
    }
    check_stability(&mut ctx, &bytes);
    assert!(
        ctx.fails.is_empty(),
        "{} failure(s):\n{}",
        ctx.fails.len(),
        ctx.fails.join("\n")
    );
}

/// Shape gates for the live-RNG paths (`generate_salt`,
/// `host_ephemeral`): the forcing VALUE math has no injectable Rust
/// unit (srp.rs:100-102, :146-148 inline), so the suite samples the
/// observable shape instead — full byte length, odd, top bit set —
/// the same statistical style as `srp_golden.rs`.
#[test]
fn srp_random_shape_gates() {
    for _ in 0..64 {
        let salt = generate_salt();
        let bytes = bn_as_byte_array(&salt);
        assert_eq!(bytes.len(), 32, "salt must be 32 minimal bytes");
        assert_eq!(bytes[0] & 1, 1, "salt must be odd");
        let padded = bn_as_byte_array_padded(&salt, 32);
        assert_ne!(padded[31] & 0x80, 0, "salt must keep its top bit");
    }
    for _ in 0..8 {
        let salt = generate_salt();
        let val = calculate_verifier(&sha_pass_hash("SHAPEUSER", "shapepass"), &salt);
        let sess = SrpSession::host_ephemeral(val, salt.clone());
        let b32 = sess.public_b_bytes32();
        assert_eq!(b32.len(), 32, "B must pad to 32 wire bytes");
        assert!(bn_from_binary(&b32) < prime_n(), "B must be below N");
        assert_eq!(sess.salt_bytes(), bn_as_byte_array(&salt));
    }
}
