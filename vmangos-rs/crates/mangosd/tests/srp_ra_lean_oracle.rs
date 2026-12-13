//! SRP6 RA/SOAP decision differential test (JEF-327, slice JEF-366).
//!
//! Companion to `mangos-protocol/tests/srp_lean_oracle.rs`: it diffs the
//! `ra_auth`/`soap_auth` families of the same `lean/goldens/srp.jsonl`
//! against the RA/SOAP password decisions (`decide_ra_auth`,
//! `decide_soap_auth`) — the EXC-SRP-5 call sites, where Rust compares
//! verifiers as integers (padded/lowercase stored text passes) and
//! computes through garbage salts as zero (EXC-SRP-2), while C++
//! compares exact strings and rejects.
//!
//! Security arms stay fixed so every verdict here is exactly the
//! password half (`passwordMatchesVerifier`): RA rows carry security 1
//! against min level 0, unrestricted (non-admin, no promotion); SOAP
//! rows carry security 6 (`SEC_ADMINISTRATOR`, the exact `>=` edge).
//! The unknown-user, empty-credential, min-level, and promotion arms
//! are outside the seam and carry no vectors.
//!
//! File plumbing mirrors the protocol DRT (whole-file ids + count,
//! all-hit pin gate); the oracle byte-stability leg lives there only.

use std::collections::BTreeMap;
use std::path::PathBuf;

use mangos_db::world_auth::RaAccountRow;
use mangosd::remote_admin::{RaAuthDecision, decide_ra_auth};
use mangosd::soap::{SOAP_HTTP_UNAUTHORIZED, SoapAuthDecision, decide_soap_auth};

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

fn as_u32(val: &Json, what: &str) -> Result<u32, String> {
    match val {
        Json::Int(n) => u32::try_from(*n).map_err(|_| format!("{what} out of u32 range: {n}")),
        other => Err(format!("{what} is not an integer: {other:?}")),
    }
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
        .map(|(i, val)| match val {
            Json::Int(n) => {
                u8::try_from(*n).map_err(|_| format!("{key}[{i}] out of u8 range: {n}"))
            }
            other => Err(format!("{key}[{i}] is not an integer: {other:?}")),
        })
        .collect()
}

#[derive(Default)]
struct Ctx {
    fails: Vec<String>,
    per_fn: BTreeMap<String, u32>,
    pin_hits: BTreeMap<String, u32>,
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

// Pin inventory: every `ra_auth`/`soap_auth` golden pin, with the Rust
// line reference. All-hit is gated. The protocol families' pins live
// in the protocol DRT's inventory; their vectors are skipped here but
// their ids still count toward the total.
const PINS: &[(&str, &str)] = &[
    (
        "site-canonical",
        "remote_admin.rs:105-110 / soap.rs:112-119",
    ),
    ("site-padded", "remote_admin.rs:105-110 padded (EXC-SRP-5)"),
    (
        "site-lower",
        "remote_admin.rs:105-110 lowercase (EXC-SRP-5)",
    ),
    (
        "site-garbagesalt",
        "remote_admin.rs:105 compute-through (EXC-SRP-2)",
    ),
    ("site-garbageboth", "remote_admin.rs:105-110 double garbage"),
    ("site-wrongpw", "remote_admin.rs:108-110 reject"),
    ("site-shortsalt", "remote_admin.rs:105-110 1-byte salt"),
    ("site-zerosalt", "remote_admin.rs:105 zero salt (EXC-SRP-2)"),
    (
        "site-emptystored",
        "remote_admin.rs:107 empty stored (EXC-SRP-5)",
    ),
    ("exc-srp-2", "compute-through divergence"),
    ("exc-srp-5", "integer-compare divergence"),
];

/// Account id echoed through every decision (proves the accept arm
/// carries the row through, not just a boolean).
const ACCOUNT_ID: u32 = 7;

fn run_ra(input: &BTreeMap<String, Json>, golden: &BTreeMap<String, Json>) -> Result<(), String> {
    let (user, pass, row) = site_row(input, 1)?;
    let want_match = get(golden, "pw_match").and_then(|val| as_bool(val, "pw_match"))?;
    let want = get(golden, "decision").and_then(|val| as_str(val, "decision"))?;
    match decide_ra_auth(&user, &pass, Some(&row), 0, false) {
        RaAuthDecision::Accept {
            account_id,
            security,
        } => {
            if !want_match || want != "accept" {
                return Err("RA accepted against a reject golden".to_owned());
            }
            if account_id != ACCOUNT_ID || security != 1 {
                return Err(format!("RA accept arm {account_id}/{security} garbled"));
            }
            Ok(())
        }
        RaAuthDecision::Reject => {
            if want_match || want != "reject" {
                return Err("RA rejected against an accept golden".to_owned());
            }
            Ok(())
        }
    }
}

fn run_soap(input: &BTreeMap<String, Json>, golden: &BTreeMap<String, Json>) -> Result<(), String> {
    let (user, pass, row) = site_row(input, 6)?;
    let want_match = get(golden, "pw_match").and_then(|val| as_bool(val, "pw_match"))?;
    let want = get(golden, "decision").and_then(|val| as_str(val, "decision"))?;
    match decide_soap_auth(Some(&user), Some(&pass), Some(&row)) {
        SoapAuthDecision::Accept { account_id } => {
            if !want_match || want != "accept" {
                return Err("SOAP accepted against a deny golden".to_owned());
            }
            if account_id != ACCOUNT_ID {
                return Err(format!("SOAP accept arm id {account_id} garbled"));
            }
            Ok(())
        }
        SoapAuthDecision::Deny { status } => {
            if want_match || want != "deny401" || status != SOAP_HTTP_UNAUTHORIZED {
                return Err(format!("SOAP deny {status} against golden {want}"));
            }
            Ok(())
        }
    }
}

/// One site vector's credentials plus its database row.
fn site_row(
    input: &BTreeMap<String, Json>,
    security: u8,
) -> Result<(String, String, RaAccountRow), String> {
    let user_raw = get_bytes(input, "user")?;
    let pass_raw = get_bytes(input, "pass")?;
    let user =
        String::from_utf8(user_raw).map_err(|err| format!("user bytes are not UTF-8: {err}"))?;
    let pass =
        String::from_utf8(pass_raw).map_err(|err| format!("pass bytes are not UTF-8: {err}"))?;
    let salt_hex = get(input, "salt_hex").and_then(|val| as_str(val, "salt_hex"))?;
    let stored_hex = get(input, "stored_hex").and_then(|val| as_str(val, "stored_hex"))?;
    Ok((
        user,
        pass,
        RaAccountRow {
            id: ACCOUNT_ID,
            security,
            salt_hex: salt_hex.to_owned(),
            verifier_hex: stored_hex.to_owned(),
        },
    ))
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
    // Only the RA/SOAP families live here (their decision fns are in
    // this crate); the protocol families belong to the protocol DRT,
    // but their ids still validate file-wide.
    if fname != "ra_auth" && fname != "soap_auth" {
        return Ok(Vec::new());
    }
    match fname {
        "ra_auth" => run_ra(input, golden)?,
        "soap_auth" => run_soap(input, golden)?,
        other => return Err(format!("unknown fn '{other}'")),
    }
    Ok(pins)
}

fn print_report(ctx: &Ctx, count: u32) {
    println!("vectors: {count}");
    for (fname, n) in &ctx.per_fn {
        println!("  {fname}: {n}");
    }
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

#[test]
fn lean_srp_site_goldens_match_rust() {
    let path = golden_path();
    let bytes = match std::fs::read(&path) {
        Ok(found) => found,
        Err(err) => panic!("read {}: {err}", path.display()),
    };
    let text = match String::from_utf8(bytes) {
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
    print_report(&ctx, count);
    for (tag, loc) in PINS {
        if !ctx.pin_hits.contains_key(*tag) {
            ctx.fail(format!("pin never hit: {tag} ({loc})"));
        }
    }
    assert!(
        ctx.fails.is_empty(),
        "{} failure(s):\n{}",
        ctx.fails.len(),
        ctx.fails.join("\n")
    );
}
