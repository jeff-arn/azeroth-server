//! Differential test: Lean honor golden vectors (`side = db`) vs the real fns.
//!
//! Lean pilot honor seam, slice JEF-421. The Lean oracle
//! (`lean/AzerothSpec/HonorGen.lean`, driven as `lake exe oracle
//! honor`) emits one JSON object per line pinning an honor-formula
//! input to the model's output; this test replays every `side = db`
//! vector through the real weekly-maintenance code and diffs
//! (`side = map` lines belong to
//! `mangos-map/tests/honor_lean_oracle.rs`).
//!
//! No production code is touched: this file (plus its one `#[cfg(test)]`
//! `mod` line) is the whole db-side slice, and the oracle is driven
//! exe-over-pipes/JSON only (no `@[extern]` FFI anywhere on this
//! path). The test lives in-crate as a child module of `honor`
//! because every formula under test is private with no public getter.
//!
//! Comparison rules, per golden `fn`:
//!
//! * `rank_calc_db`, `visual_of_rank`, `race_team`, `game_day`,
//!   `yesterday`: exact (integers/bools).
//! * `max_rp`, `gen_scores`: exact-rounding audit — every output is
//!   an f32-exact integer (level-cap bands, floored breakpoints,
//!   exact CP averages over even-hundred fixtures, literal FY table),
//!   so anything but the nearest `f32` fails.
//! * `rp_decay`, `round1`, `rp_earning`: relative tolerance `2e-6`
//!   (f32/f64 intermediate roundings; zero model outputs require
//!   exactly `0.0`).
//! * Integer-valued float inputs travel raw and are asserted
//!   f32-exact before running (combat precedent); inexact inputs
//!   (`mult`, `round1` probes) travel as honest bits with canonical
//!   labels, re-parsed by the test.
//!
//! Named exclusions (generator-side predicates, the UNDERFLOW-1
//! precedent):
//! * `ROUND1-KNIFE`: one-decimal inputs whose `v * 10` sits within
//!   `f32` noise of a rounding boundary from the other side than the
//!   exact value (screened example `123.45f32`: Rust 123.5, model
//!   123.4). Vectors use integers, exact halves, and screened
//!   decimals only.
//! * Visual-rank bytes `>= 132` (foreign DB data): Rust's
//!   `(rank - 4) as i8` wraps where the model stays mathematical.
//!   Vectors cover 0..20 only.
//!
//! Branch coverage: every feasible branch of the ten db-side
//! functions is inventoried with its source pin and must be hit by at
//! least one golden vector (gate: `>= 95%` of feasible).
//!
//! Layout: `AZEROTH_GOLDENS` overrides the golden file (default:
//! `lean/goldens/honor.jsonl` beside the workspace root, located via
//! `CARGO_MANIFEST_DIR`). When the oracle binary is present
//! (`AZEROTH_ORACLE_BIN`, default `lean/.lake/build/bin/oracle`) the
//! test additionally re-emits fresh vectors over pipes and requires
//! byte-identical output (emitter stability); otherwise that leg is
//! skipped with a warning unless `AZEROTH_ORACLE_REQUIRED=1`, in
//! which case absence fails (that is the gate DRT mode).

use super::{
    HonorStanding, calculate_rank, calculate_rp_decay, calculate_rp_earning, game_day,
    generate_scores, maximum_rp_at_level, race_is_alliance, round1, visual_of_rank,
};
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;

/// Expected `side = db` vector count. Bump together with the generator.
const EXPECTED_DB_VECTORS: u32 = 146;

/// Expected total golden lines (both sides). Pins the checked-in file
/// against truncation/hand-edits when the emitter is absent.
const EXPECTED_TOTAL_VECTORS: u32 = 267;

/// Relative tolerance for the `f32`-returning functions (see module
/// docs for the rounding-count justification).
const REL_TOL: f64 = 2e-6;

/// Coverage gate: percent of feasible branches that must be hit.
const COVERAGE_GATE_PERCENT: u32 = 95;

// Minimal JSON parser (objects, arrays, strings, integers, booleans).
// The schema has no floats or nulls; the parser rejects them so
// emitter drift fails loudly.

/// Parsed JSON value.
#[derive(Debug, Clone)]
enum Json {
    Str(String),
    Int(i128),
    Bool(bool),
    Obj(BTreeMap<String, Json>),
    Arr(Vec<Json>),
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

fn as_arr<'a>(val: &'a Json, what: &str) -> Result<&'a Vec<Json>, String> {
    match val {
        Json::Arr(items) => Ok(items),
        other => Err(format!("{what} is not an array: {other:?}")),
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

fn as_u64(val: &Json, what: &str) -> Result<u64, String> {
    let n = as_int(val, what)?;
    u64::try_from(n).map_err(|_| format!("{what} out of u64 range: {n}"))
}

fn as_i64(val: &Json, what: &str) -> Result<i64, String> {
    let n = as_int(val, what)?;
    i64::try_from(n).map_err(|_| format!("{what} out of i64 range: {n}"))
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

/// Parse a decimal integer string (optional leading `-`).
fn parse_dec(text: &str, what: &str) -> Result<i128, String> {
    text.parse::<i128>()
        .map_err(|err| format!("bad decimal {what} '{text}': {err}"))
}

// Exact binary32 reasoning. The goldens carry inexact `f32` inputs as
// bit patterns; both sides evaluate the exact value of those bits,
// and these helpers cross-check Lean's exact rationals against an
// independent integer reconstruction here.

/// Exact value of `bits` as `(mantissa, exp2)`: value equals
/// `mantissa * 2^exp2`. Rejects non-finite patterns outright.
#[allow(clippy::cast_possible_wrap)]
fn f32_parts(bits: u32) -> Result<(i128, i32), String> {
    let exp = (bits >> 23) & 0xff;
    let frac = bits & 0x7f_ffff;
    if exp == 0xff {
        return Err(format!("non-finite f32 bits {bits:#x}"));
    }
    // The `as` casts below are value-safe: `exp <= 0xff`, and the
    // mantissa fits 24 bits.
    let (mant, exp2) = if exp == 0 {
        (i128::from(frac), -126 - 23)
    } else {
        (i128::from(0x80_0000 | frac), (exp as i32) - 127 - 23)
    };
    let mant = if bits >> 31 == 1 { -mant } else { mant };
    Ok((mant, exp2))
}

/// Check `num/den == mant * 2^exp2` via [`cmp_rat_dyadic`] (handles
/// zero, subnormals, and negatives; `None` fails loudly, never wraps).
fn check_parts_eq(num: i128, den: i128, mant: i128, exp2: i32) -> Result<(), String> {
    if den <= 0 {
        return Err(format!("non-positive denominator {den}"));
    }
    if num == i128::MIN || mant == i128::MIN {
        return Err("rational out of range".to_owned());
    }
    let (n, m) = if mant < 0 { (-num, -mant) } else { (num, mant) };
    match cmp_rat_dyadic(n, den, m, exp2) {
        Some(Ordering::Equal) => Ok(()),
        Some(_) => Err(format!("rational {num}/{den} is not the exact f32 value")),
        None => Err("rational cross-product overflow".to_owned()),
    }
}

/// Compare `n/d` against the dyadic `c * 2^e2` (`d > 0`, `c >= 0`)
/// using only integer arithmetic. `None` means out of `i128` range.
fn cmp_rat_dyadic(n: i128, d: i128, c: i128, e2: i32) -> Option<Ordering> {
    if e2 >= 0 {
        let shift = u32::try_from(e2).ok()?;
        let scale = 1i128.checked_shl(shift)?;
        let bound = c.checked_mul(scale)?;
        let rhs = d.checked_mul(bound)?;
        Some(n.cmp(&rhs))
    } else {
        let shift = u32::try_from(-e2).ok()?;
        let dc = d.checked_mul(c)?;
        // `n/d ? c/2^s` <=> `n*2^s ? dc`; compare `n` against the
        // quotient and keep the remainder for exactness.
        let (quot, rem) = if shift >= 127 {
            (0, dc)
        } else {
            (dc >> shift, dc & ((1i128 << shift) - 1))
        };
        Some(match n.cmp(&quot) {
            Ordering::Greater => Ordering::Greater,
            Ordering::Less => Ordering::Less,
            Ordering::Equal => {
                if rem == 0 {
                    Ordering::Equal
                } else {
                    Ordering::Less
                }
            }
        })
    }
}

/// Exact: is `bits` the round-half-even `f32` of the rational
/// `num/den` (`den > 0`)? `None` means out of range (fails loudly at
/// the call site; golden values never trigger it).
#[allow(clippy::cast_possible_wrap)]
fn nearest_f32_is(num: i128, den: i128, bits: u32) -> Option<bool> {
    if den <= 0 || num == i128::MIN {
        return None;
    }
    // Round-half-even is symmetric: work non-negative.
    let (n, mag) = if num < 0 {
        (-num, bits & 0x7fff_ffff)
    } else {
        (num, bits)
    };
    if mag >> 31 == 1 {
        return Some(false);
    }
    let exp = (mag >> 23) & 0xff;
    if exp == 0xff {
        return Some(false);
    }
    // Value is `m * 2^k`; `exp <= 0xff` so the `as` cast is safe.
    let (m, k): (i128, i32) = if exp == 0 {
        (i128::from(mag & 0x7f_ffff), -126 - 23)
    } else {
        (
            i128::from(0x80_0000 | (mag & 0x7f_ffff)),
            (exp as i32) - 127 - 23,
        )
    };
    if m == 0 {
        // `+0.0`: nearest iff `n/d <= 2^-150` (the tie rounds to even).
        return cmp_rat_dyadic(n, den, 1, -150).map(|ord| ord != Ordering::Greater);
    }
    // Rounding interval `(2m-1)*2^(k-1) .. (2m+1)*2^(k-1)`; ties go to
    // the even mantissa.
    let even = m % 2 == 0;
    let lo = cmp_rat_dyadic(n, den, 2 * m - 1, k - 1)?;
    let hi = cmp_rat_dyadic(n, den, 2 * m + 1, k - 1)?;
    Some(match (lo, hi) {
        (Ordering::Greater, Ordering::Less) => true,
        (Ordering::Equal, _) | (_, Ordering::Equal) => even,
        _ => false,
    })
}

/// Canonical decimal labels must re-parse to the carried bits (this is
/// what catches a mistyped constant).
fn check_label(label: &str, bits: u32) -> Result<(), String> {
    match label {
        "0.0" | "1.0" | "-1.0" | "2.5" | "-2.5" | "0.05" | "0.15" | "-0.05" | "488.0"
        | "65000.0" | "100.0" | "-100.0" | "3.25" | "0.2" => {
            let expect = label
                .parse::<f32>()
                .map_err(|err| format!("bad label '{label}': {err}"))?;
            if expect.to_bits() == bits {
                Ok(())
            } else {
                Err(format!(
                    "label '{label}' parses to {:#x}, vector carries {bits:#x}",
                    expect.to_bits()
                ))
            }
        }
        other => Err(format!("unknown float label '{other}'")),
    }
}

/// Read one `{"bits","num","den","label"}` float input: verify the
/// label against the bits and Lean's exact rational against an
/// independent reconstruction, then return the shared `f32`.
fn get_f32(obj: &BTreeMap<String, Json>, key: &str) -> Result<f32, String> {
    let val = get(obj, key)?;
    let inner = as_obj(val, key)?;
    let bits = as_u32(get(inner, "bits")?, &format!("{key}.bits"))?;
    let label = as_str(get(inner, "label")?, &format!("{key}.label"))?;
    check_label(label, bits)?;
    let num = parse_dec(
        as_str(get(inner, "num")?, &format!("{key}.num"))?,
        &format!("{key}.num"),
    )?;
    let den = parse_dec(
        as_str(get(inner, "den")?, &format!("{key}.den"))?,
        &format!("{key}.den"),
    )?;
    let (mant, exp2) = f32_parts(bits)?;
    check_parts_eq(num, den, mant, exp2).map_err(|err| format!("{key}: {err}"))?;
    Ok(f32::from_bits(bits))
}

/// Read one `{"num","den"}` exact-rational model output.
fn get_rat(lean: &BTreeMap<String, Json>) -> Result<(i128, i128), String> {
    let num = parse_dec(as_str(get(lean, "num")?, "lean.num")?, "lean.num")?;
    let den = parse_dec(as_str(get(lean, "den")?, "lean.den")?, "lean.den")?;
    if den <= 0 {
        return Err(format!("non-positive lean denominator {den}"));
    }
    Ok((num, den))
}

/// Convert a raw-integer golden to `f32`, asserting the conversion is
/// exact (round-trip check, sound for integers: any rounding changes
/// the round-trip). Values above `i32` range fail loudly.
#[allow(clippy::cast_precision_loss)]
fn int_to_f32_exact(v: i128, what: &str) -> Result<f32, String> {
    let narrow = i32::try_from(v).map_err(|_| format!("{what} out of i32 range: {v}"))?;
    let f = narrow as f32;
    if i128::from(f as i32) == v {
        Ok(f)
    } else {
        Err(format!("{what} {v} is not f32-exact"))
    }
}

// Shared check context: failures accumulate so one run reports every
// divergence instead of stopping at the first.

#[derive(Default)]
struct Ctx {
    fails: Vec<String>,
    cov: BTreeMap<&'static str, u32>,
    per_fn: BTreeMap<String, u32>,
    max_rel: f64,
    max_rel_id: u32,
    nearest_hit: u32,
    nearest_miss: u32,
    nearest_unknown: u32,
}

impl Ctx {
    fn fail(&mut self, msg: String) {
        self.fails.push(msg);
    }

    fn hit(&mut self, branch: &'static str) {
        *self.cov.entry(branch).or_insert(0) += 1;
    }
}

/// Tolerance-tier check for the `f32`-returning functions. The
/// quotient goes through `f64` (conversion noise ~1e-16 relative, far
/// below `REL_TOL`); zero model outputs require exactly `0.0`.
#[allow(clippy::cast_precision_loss, clippy::float_cmp)]
fn check_rat_close(ctx: &mut Ctx, id: u32, fname: &str, rust: f32, num: i128, den: i128) {
    if num == 0 {
        if rust == 0.0 {
            return;
        }
        ctx.fail(format!("{fname} id {id}: lean 0, rust {rust}"));
        return;
    }
    let lean = (num as f64) / (den as f64);
    let val = f64::from(rust);
    let rel = (val - lean).abs() / lean.abs();
    if rel > ctx.max_rel {
        ctx.max_rel = rel;
        ctx.max_rel_id = id;
    }
    if rel > REL_TOL {
        ctx.fail(format!(
            "{fname} id {id}: rel error {rel:.3e} exceeds {REL_TOL:.0e} \
             (lean {num}/{den}, rust {rust})"
        ));
    }
}

/// Exact-rounding verdict for one f32-exact model output.
fn check_nearest(ctx: &mut Ctx, id: u32, fname: &str, tag: &str, num: i128, den: i128, rust: f32) {
    match nearest_f32_is(num, den, rust.to_bits()) {
        Some(true) => ctx.nearest_hit += 1,
        Some(false) => {
            ctx.nearest_miss += 1;
            ctx.fail(format!(
                "{fname} id {id}: {tag} lean {num}/{den} \
                 is not the exact f32 of rust {rust}"
            ));
        }
        None => {
            ctx.nearest_unknown += 1;
            ctx.fail(format!(
                "{fname} id {id}: {tag} exact-rounding out of range"
            ));
        }
    }
}

// Per-function checks. Coverage predicates evaluate Rust values with
// Rust operators (same types as the sources), so a hit means the
// golden input genuinely drives that branch.

fn get_u32(obj: &BTreeMap<String, Json>, key: &str) -> Result<u32, String> {
    as_u32(get(obj, key)?, key)
}

fn hit_rank_in(ctx: &mut Ctx, rp: i128) {
    let branch: &'static str = if rp == 0 {
        "dbrank.in.zero"
    } else if rp > 0 {
        if rp < 2000 {
            "dbrank.in.pos.small"
        } else if rp <= 60_000 {
            "dbrank.in.pos.mid"
        } else {
            "dbrank.in.pos.big"
        }
    } else if rp > -2000 {
        "dbrank.in.neg.small"
    } else if rp > -15_000 {
        "dbrank.in.neg.mid"
    } else if rp == -15_000 {
        "dbrank.in.neg.anomaly"
    } else {
        "dbrank.in.neg.big"
    };
    ctx.hit(branch);
}

fn check_rank_db(
    ctx: &mut Ctx,
    id: u32,
    inputs: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) {
    let rp_raw = match get(inputs, "rp").and_then(|v| as_int(v, "rp")) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("rank_calc_db id {id}: {err}")),
    };
    let rp = match int_to_f32_exact(rp_raw, "rp") {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("rank_calc_db id {id}: {err}")),
    };
    let rank = match get(lean, "rank").and_then(|v| as_u8(v, "lean.rank")) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("rank_calc_db id {id}: {err}")),
    };
    let visual = match get(lean, "visual").and_then(|v| as_int(v, "lean.visual")) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("rank_calc_db id {id}: {err}")),
    };
    hit_rank_in(ctx, rp_raw);
    let (rust_rank, rust_visual) = calculate_rank(rp);
    match rust_rank {
        0 => ctx.hit("dbrank.out.zero"),
        5 => ctx.hit("dbrank.out.five"),
        1..=4 => ctx.hit("dbrank.out.neg"),
        _ => ctx.hit("dbrank.out.hi"),
    }
    if rust_rank != rank {
        ctx.fail(format!(
            "rank_calc_db id {id}: rp {rp_raw}: lean rank {rank}, rust {rust_rank}"
        ));
    }
    if i128::from(rust_visual) != visual {
        ctx.fail(format!(
            "rank_calc_db id {id}: rp {rp_raw}: lean visual {visual}, rust {rust_visual}"
        ));
    }
}

fn check_visual(
    ctx: &mut Ctx,
    id: u32,
    inputs: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) {
    let rank = match get(inputs, "rank").and_then(|v| as_u8(v, "rank")) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("visual_of_rank id {id}: {err}")),
    };
    let visual = match get(lean, "visual").and_then(|v| as_int(v, "lean.visual")) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("visual_of_rank id {id}: {err}")),
    };
    match rank {
        0 => ctx.hit("vis.zero"),
        1..=4 => ctx.hit("vis.neg"),
        5 => ctx.hit("vis.five"),
        6..=18 => ctx.hit("vis.pos"),
        _ => ctx.hit("vis.foreign"),
    }
    let rust = visual_of_rank(rank);
    if i128::from(rust) != visual {
        ctx.fail(format!(
            "visual_of_rank id {id}: rank {rank}: lean {visual}, rust {rust}"
        ));
    }
}

fn check_maxrp(
    ctx: &mut Ctx,
    id: u32,
    inputs: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) {
    let level = match get(inputs, "level").and_then(|v| as_u8(v, "level")) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("max_rp id {id}: {err}")),
    };
    let (num, den) = match get_rat(lean) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("max_rp id {id}: {err}")),
    };
    match level {
        0..=29 => ctx.hit("cap.le29"),
        30..=35 => ctx.hit("cap.b30"),
        36..=39 => ctx.hit("cap.b36"),
        40..=43 => ctx.hit("cap.b40"),
        44..=52 => ctx.hit("cap.b44"),
        53..=60 => ctx.hit("cap.b53"),
        _ => ctx.hit("cap.gt60"),
    }
    let rust = maximum_rp_at_level(level);
    check_nearest(ctx, id, "max_rp", "cap", num, den, rust);
}

#[allow(clippy::float_cmp)]
fn check_decay(
    ctx: &mut Ctx,
    id: u32,
    inputs: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) {
    let earning_raw = match get(inputs, "earning").and_then(|v| as_int(v, "earning")) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("rp_decay id {id}: {err}")),
    };
    let rp_raw = match get(inputs, "rp").and_then(|v| as_int(v, "rp")) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("rp_decay id {id}: {err}")),
    };
    let earning = match int_to_f32_exact(earning_raw, "earning") {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("rp_decay id {id}: {err}")),
    };
    let rp = match int_to_f32_exact(rp_raw, "rp") {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("rp_decay id {id}: {err}")),
    };
    let mult = match get_f32(inputs, "mult") {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("rp_decay id {id}: {err}")),
    };
    let (num, den) = match get_rat(lean) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("rp_decay id {id}: {err}")),
    };
    if mult == 0.0 {
        ctx.hit("decay.mult.zero");
    } else if mult == 1.0 {
        ctx.hit("decay.mult.one");
    } else {
        ctx.hit("decay.mult.def");
    }
    match rp_raw.cmp(&0) {
        Ordering::Less => ctx.hit("decay.rp.neg"),
        Ordering::Equal => ctx.hit("decay.rp.zero"),
        Ordering::Greater => ctx.hit("decay.rp.pos"),
    }
    if earning_raw == 0 {
        ctx.hit("decay.earn.zero");
    } else {
        ctx.hit("decay.earn.pos");
    }
    let rust = calculate_rp_decay(earning, rp, mult);
    if rust == rp {
        ctx.hit("decay.out.flat");
    } else if rust > rp {
        ctx.hit("decay.out.gain");
    } else {
        ctx.hit("decay.out.loss");
    }
    check_rat_close(ctx, id, "rp_decay", rust, num, den);
}

#[allow(clippy::float_cmp)]
fn check_round1(
    ctx: &mut Ctx,
    id: u32,
    inputs: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) {
    let v = match get_f32(inputs, "v") {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("round1 id {id}: {err}")),
    };
    let (num, den) = match get_rat(lean) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("round1 id {id}: {err}")),
    };
    if v == 0.0 {
        ctx.hit("round.zero");
    } else if v.fract() == 0.0 {
        if v > 0.0 {
            ctx.hit("round.pos.int");
        } else {
            ctx.hit("round.neg.int");
        }
    } else if v > 0.0 {
        ctx.hit("round.pos.frac");
    } else {
        ctx.hit("round.neg.frac");
    }
    // EXC-HON-5 tie pins (half away from zero, both signs).
    if v == 2.5 {
        ctx.hit("round.tie.pos");
    }
    if v == -2.5 {
        ctx.hit("round.tie.neg");
    }
    let rust = round1(v);
    check_rat_close(ctx, id, "round1", rust, num, den);
}

fn check_race(
    ctx: &mut Ctx,
    id: u32,
    inputs: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) {
    let race = match get(inputs, "race").and_then(|v| as_u8(v, "race")) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("race_team id {id}: {err}")),
    };
    let alliance = match get(lean, "alliance").and_then(|v| as_bool(v, "lean.alliance")) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("race_team id {id}: {err}")),
    };
    if matches!(race, 1 | 3 | 4 | 7) {
        ctx.hit("race.ally");
    } else {
        ctx.hit("race.horde");
    }
    let rust = race_is_alliance(race);
    if rust != alliance {
        ctx.fail(format!(
            "race_team id {id}: race {race}: lean {alliance}, rust {rust}"
        ));
    }
}

fn check_gameday(
    ctx: &mut Ctx,
    id: u32,
    inputs: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) {
    let now = match get(inputs, "now").and_then(|v| as_u64(v, "now")) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("game_day id {id}: {err}")),
    };
    let tz = match get(inputs, "tz").and_then(|v| as_i64(v, "tz")) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("game_day id {id}: {err}")),
    };
    let day = match get(lean, "day").and_then(|v| as_u32(v, "lean.day")) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("game_day id {id}: {err}")),
    };
    // Model scope: the non-negative clock (both sides agree there;
    // negative clocks wrap in Rust and saturate in the model).
    let Ok(now_signed) = i64::try_from(now) else {
        return ctx.fail(format!("game_day id {id}: now {now} out of scope"));
    };
    let Some(shifted) = now_signed.checked_add(tz) else {
        return ctx.fail(format!("game_day id {id}: clock sum out of scope"));
    };
    if shifted < 0 {
        return ctx.fail(format!("game_day id {id}: negative clock out of scope"));
    }
    match tz.cmp(&0) {
        Ordering::Less => ctx.hit("day.tz.neg"),
        Ordering::Equal => ctx.hit("day.tz.zero"),
        Ordering::Greater => ctx.hit("day.tz.pos"),
    }
    let rust = game_day(now, tz);
    if rust == 0 {
        ctx.hit("day.out.zero");
    } else {
        ctx.hit("day.out.pos");
    }
    if rust != day {
        ctx.fail(format!(
            "game_day id {id}: now {now} tz {tz}: lean {day}, rust {rust}"
        ));
    }
}

fn check_yesterday(
    ctx: &mut Ctx,
    id: u32,
    inputs: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) {
    let day = match get(inputs, "day").and_then(|v| as_u32(v, "day")) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("yesterday id {id}: {err}")),
    };
    let yesterday = match get(lean, "yesterday").and_then(|v| as_u32(v, "lean.yesterday")) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("yesterday id {id}: {err}")),
    };
    if day == 0 {
        ctx.hit("yest.wrap");
    } else {
        ctx.hit("yest.plain");
    }
    // The exact expression both sides compute (`wrapping_sub` in
    // entities/honor.rs:258, mod-2^32 in the model).
    let rust = day.wrapping_sub(1);
    if rust != yesterday {
        ctx.fail(format!(
            "yesterday id {id}: day {day}: lean {yesterday}, rust {rust}"
        ));
    }
}

/// Build the standing list both sides consume: 1-based guids in list
/// order, CPs asserted f32-exact (the generator uses even hundreds).
#[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
fn read_standings(
    id: u32,
    fname: &str,
    inputs: &BTreeMap<String, Json>,
) -> Result<Vec<HonorStanding>, String> {
    let items = get(inputs, "cps")
        .and_then(|v| as_arr(v, "cps"))
        .map_err(|err| format!("{fname} id {id}: {err}"))?;
    let mut out = Vec::with_capacity(items.len());
    for (i, item) in items.iter().enumerate() {
        let cp_raw = as_int(item, "cps[]").map_err(|err| format!("{fname} id {id}: {err}"))?;
        let cp =
            int_to_f32_exact(cp_raw, "cps[]").map_err(|err| format!("{fname} id {id}: {err}"))?;
        // Golden lists are short; the casts below are value-safe.
        out.push(HonorStanding {
            guid: (i + 1) as u32,
            cp,
        });
    }
    Ok(out)
}

/// Read one scaffold array (`fx`/`fy`/`brk`) of `{"num","den"}` rats.
fn read_rat_list(
    id: u32,
    fname: &str,
    lean: &BTreeMap<String, Json>,
    key: &str,
) -> Result<Vec<(i128, i128)>, String> {
    let items = get(lean, key)
        .and_then(|v| as_arr(v, key))
        .map_err(|err| format!("{fname} id {id}: {err}"))?;
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let inner = as_obj(item, key).map_err(|err| format!("{fname} id {id}: {err}"))?;
        let num = parse_dec(
            as_str(get(inner, "num")?, &format!("{key}.num"))
                .map_err(|err| format!("{fname} id {id}: {err}"))?,
            &format!("{key}.num"),
        )
        .map_err(|err| format!("{fname} id {id}: {err}"))?;
        let den = parse_dec(
            as_str(get(inner, "den")?, &format!("{key}.den"))
                .map_err(|err| format!("{fname} id {id}: {err}"))?,
            &format!("{key}.den"),
        )
        .map_err(|err| format!("{fname} id {id}: {err}"))?;
        if den <= 0 {
            return Err(format!(
                "{fname} id {id}: non-positive denominator in {key}"
            ));
        }
        out.push((num, den));
    }
    Ok(out)
}

#[allow(clippy::float_cmp)]
fn check_scores(
    ctx: &mut Ctx,
    id: u32,
    inputs: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) {
    let list = match read_standings(id, "gen_scores", inputs) {
        Ok(v) => v,
        Err(err) => return ctx.fail(err),
    };
    let patch = match get_u32(inputs, "patch") {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("gen_scores id {id}: {err}")),
    };
    let pool = match get_u32(inputs, "pool") {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("gen_scores id {id}: {err}")),
    };
    let fx = match read_rat_list(id, "gen_scores", lean, "fx") {
        Ok(v) => v,
        Err(err) => return ctx.fail(err),
    };
    let fy = match read_rat_list(id, "gen_scores", lean, "fy") {
        Ok(v) => v,
        Err(err) => return ctx.fail(err),
    };
    let brk = match read_rat_list(id, "gen_scores", lean, "brk") {
        Ok(v) => v,
        Err(err) => return ctx.fail(err),
    };
    if fx.len() != 15 || fy.len() != 15 || brk.len() != 14 {
        return ctx.fail(format!(
            "gen_scores id {id}: scaffold lengths {}/{}/{} (want 15/15/14)",
            fx.len(),
            fy.len(),
            brk.len()
        ));
    }
    if patch < 10 {
        ctx.hit("scores.table.pre");
    } else {
        ctx.hit("scores.table.post");
    }
    if pool == 0 {
        ctx.hit("scores.pool.list");
    } else {
        ctx.hit("scores.pool.cfg");
    }
    match list.len() {
        0 => ctx.hit("scores.list.empty"),
        1 => ctx.hit("scores.list.single"),
        _ => ctx.hit("scores.list.multi"),
    }
    let rust = generate_scores(&list, patch, pool);
    if list.is_empty() {
        ctx.hit("scores.out.empty");
    } else if rust.fx[14] == 0.0 {
        ctx.hit("scores.out.topfill");
    } else {
        ctx.hit("scores.out.notop");
    }
    for (i, ((num, den), got)) in fx.iter().zip(rust.fx.iter()).enumerate() {
        check_nearest(ctx, id, "gen_scores", &format!("fx[{i}]"), *num, *den, *got);
    }
    for (i, ((num, den), got)) in fy.iter().zip(rust.fy.iter()).enumerate() {
        check_nearest(ctx, id, "gen_scores", &format!("fy[{i}]"), *num, *den, *got);
    }
    for (i, ((num, den), got)) in brk.iter().zip(rust.brk.iter()).enumerate() {
        check_nearest(
            ctx,
            id,
            "gen_scores",
            &format!("brk[{i}]"),
            *num,
            *den,
            *got,
        );
    }
}

#[allow(clippy::float_cmp)]
fn check_earning(
    ctx: &mut Ctx,
    id: u32,
    inputs: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) {
    let list = match read_standings(id, "rp_earning", inputs) {
        Ok(v) => v,
        Err(err) => return ctx.fail(err),
    };
    let patch = match get_u32(inputs, "patch") {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("rp_earning id {id}: {err}")),
    };
    let pool = match get_u32(inputs, "pool") {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("rp_earning id {id}: {err}")),
    };
    let cp_raw = match get(inputs, "cp").and_then(|v| as_int(v, "cp")) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("rp_earning id {id}: {err}")),
    };
    let cp = match int_to_f32_exact(cp_raw, "cp") {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("rp_earning id {id}: {err}")),
    };
    let (num, den) = match get_rat(lean) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("rp_earning id {id}: {err}")),
    };
    // EXC-HON-4 model side: a negative CP stops the scan at 0 and the
    // `i > 0` guard yields FY[0].
    match cp_raw.cmp(&0) {
        Ordering::Less => ctx.hit("earn.cp.neg"),
        Ordering::Equal => ctx.hit("earn.cp.zero"),
        Ordering::Greater => ctx.hit("earn.cp.pos"),
    }
    // Earning through the real scaffold (no literal scaffold inputs).
    let sc = generate_scores(&list, patch, pool);
    let rust = calculate_rp_earning(cp, &sc);
    if rust == 0.0 {
        ctx.hit("earn.out.zero");
    } else if rust < 12_000.0 {
        ctx.hit("earn.out.mid");
    } else {
        ctx.hit("earn.out.top");
    }
    check_rat_close(ctx, id, "rp_earning", rust, num, den);
}

fn check_vector(ctx: &mut Ctx, id: u32, val: &Json) {
    let obj = match as_obj(val, "vector") {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("line {id}: {err}")),
    };
    let side = match get(obj, "side").and_then(|v| as_str(v, "side")) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("line {id}: {err}")),
    };
    if side != "db" {
        if side == "map" {
            return;
        }
        ctx.fail(format!("line {id}: unknown side '{side}'"));
        return;
    }
    let fname = match get(obj, "fn").and_then(|v| as_str(v, "fn")) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("line {id}: {err}")),
    };
    *ctx.per_fn.entry(fname.to_owned()).or_insert(0) += 1;
    let inputs = match get(obj, "in").and_then(|v| as_obj(v, "in")) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("{fname} id {id}: {err}")),
    };
    let lean = match get(obj, "lean").and_then(|v| as_obj(v, "lean")) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("{fname} id {id}: {err}")),
    };
    match fname {
        "rank_calc_db" => check_rank_db(ctx, id, inputs, lean),
        "visual_of_rank" => check_visual(ctx, id, inputs, lean),
        "max_rp" => check_maxrp(ctx, id, inputs, lean),
        "rp_decay" => check_decay(ctx, id, inputs, lean),
        "round1" => check_round1(ctx, id, inputs, lean),
        "race_team" => check_race(ctx, id, inputs, lean),
        "game_day" => check_gameday(ctx, id, inputs, lean),
        "yesterday" => check_yesterday(ctx, id, inputs, lean),
        "gen_scores" => check_scores(ctx, id, inputs, lean),
        "rp_earning" => check_earning(ctx, id, inputs, lean),
        other => ctx.fail(format!("id {id}: unknown db fn '{other}'")),
    }
}

/// Audited branch inventory: (id, `honor.rs` pin). Predicates live in
/// the `check_*` fns, evaluated on Rust values. Excluded as
/// infeasible: ROUND1-KNIFE inputs and visual-rank bytes `>= 132`
/// (model scope notes, not code branches).
const BRANCHES: &[(&str, &str)] = &[
    ("dbrank.in.zero", "rp==0 (:283-285)"),
    ("dbrank.in.pos.small", "0<rp<2000 (:290-291)"),
    ("dbrank.in.pos.mid", "2000<=rp<=60000 (:294-300)"),
    ("dbrank.in.pos.big", "rp>60000 (:292-293)"),
    ("dbrank.in.neg.small", "-2000<rp<0 (:290-291)"),
    ("dbrank.in.neg.mid", "-15000<rp<=-2000 (:294-300)"),
    ("dbrank.in.neg.anomaly", "rp==-15000 rank 0 (:294-300)"),
    ("dbrank.in.neg.big", "rp<-15000 (:292-293)"),
    ("dbrank.out.zero", "rank 0 (:302-308)"),
    ("dbrank.out.five", "rank 5 (:302-308)"),
    ("dbrank.out.neg", "visual -rank (:302-308)"),
    ("dbrank.out.hi", "visual rank-4 (:302-308)"),
    ("vis.zero", "rank 0 (:314-316)"),
    ("vis.neg", "rank 1-4 (:318-320)"),
    ("vis.five", "rank 5 (:316-318)"),
    ("vis.pos", "rank 6-18 (:316-318)"),
    ("vis.foreign", "rank 19 (:316-318)"),
    ("cap.le29", "level<=29 (:258-259)"),
    ("cap.b30", "level 30-35 (:260-261)"),
    ("cap.b36", "level 36-39 (:262-263)"),
    ("cap.b40", "level 40-43 (:264-265)"),
    ("cap.b44", "level 44-52 (:266-267)"),
    ("cap.b53", "level 53-60 (:268-269)"),
    ("cap.gt60", "level>60 (:270-272)"),
    ("decay.mult.zero", "mult 0 (:243)"),
    ("decay.mult.def", "mult 0.2 (:243)"),
    ("decay.mult.one", "mult 1 (:243)"),
    ("decay.rp.neg", "rp<0 (:243-251)"),
    ("decay.rp.zero", "rp==0 (:243-251)"),
    ("decay.rp.pos", "rp>0 (:243-251)"),
    ("decay.earn.zero", "earning 0 (:244)"),
    ("decay.earn.pos", "earning>0 (:244)"),
    ("decay.out.flat", "delta 0 (:251)"),
    ("decay.out.gain", "delta>0 (:251)"),
    ("decay.out.loss", "delta<0 (:244-251)"),
    ("round.zero", "v==0 (:75-77)"),
    ("round.pos.int", "positive int (:75-77)"),
    ("round.neg.int", "negative int (:75-77)"),
    ("round.pos.frac", "positive frac (:75-77)"),
    ("round.neg.frac", "negative frac (:75-77)"),
    ("round.tie.pos", "tie 2.5 (:76)"),
    ("round.tie.neg", "tie -2.5 (:76)"),
    ("race.ally", "races 1/3/4/7 (:155-157)"),
    ("race.horde", "other races (:155-157)"),
    ("day.tz.neg", "negative offset (:55-57)"),
    ("day.tz.zero", "zero offset (:55-57)"),
    ("day.tz.pos", "positive offset (:55-57)"),
    ("day.out.zero", "day 0 (:55-57)"),
    ("day.out.pos", "day>0 (:55-57)"),
    ("yest.wrap", "day 0 wrap (entities :258)"),
    ("yest.plain", "day>0 (entities :258)"),
    ("scores.table.pre", "pre-1.12 table (:171-175)"),
    ("scores.table.post", "post-1.12 table (:176-181)"),
    ("scores.pool.list", "pool=list len (:183-184)"),
    ("scores.pool.cfg", "pool=config (:185-187)"),
    ("scores.list.empty", "empty list (:197-225)"),
    ("scores.list.single", "singleton (:197-225)"),
    ("scores.list.multi", "multi (:197-225)"),
    ("scores.out.empty", "empty scaffold (:197-225)"),
    ("scores.out.topfill", "top fill (:211-218)"),
    ("scores.out.notop", "no fill (:220-224)"),
    ("earn.cp.neg", "cp<0 guard (:231-238)"),
    ("earn.cp.zero", "cp==0 (:231-238)"),
    ("earn.cp.pos", "cp>0 (:231-238)"),
    ("earn.out.zero", "earning 0 (:238)"),
    ("earn.out.mid", "earning mid (:234-237)"),
    ("earn.out.top", "earning top (:238)"),
];

fn print_report(ctx: &Ctx, count: u32, skipped: u32) {
    println!("vectors: {count} db, {skipped} map skipped");
    for (fname, n) in &ctx.per_fn {
        println!("  {fname}: {n}");
    }
    println!(
        "max rel error on f32 fns: {:.3e} at id {}",
        ctx.max_rel, ctx.max_rel_id
    );
    println!(
        "exact-rounding audit: {} nearest, {} off, {} unknown",
        ctx.nearest_hit, ctx.nearest_miss, ctx.nearest_unknown
    );
    for &(name, pin) in BRANCHES {
        let hits = ctx.cov.get(name).copied().unwrap_or(0);
        println!("  cov {name} ({pin}): {hits}");
    }
    let hit = BRANCHES
        .iter()
        .filter(|pair| ctx.cov.contains_key(pair.0))
        .count();
    println!("coverage: {hit}/{} feasible branches", BRANCHES.len());
}

fn golden_path() -> PathBuf {
    if let Ok(path) = std::env::var("AZEROTH_GOLDENS") {
        return PathBuf::from(path);
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../lean/goldens/honor.jsonl")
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
    match Command::new(&bin).arg("honor").output() {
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
fn lean_honor_db_goldens_match_rust() {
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
    let mut db_count: u32 = 0;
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
                    .and_then(|v| as_u32(v, "id"));
                match serial {
                    Ok(got) if got == id => {}
                    Ok(got) => ctx.fail(format!("line {id}: id field is {got}")),
                    Err(err) => ctx.fail(format!("line {id}: {err}")),
                }
                let side = as_obj(&val, "vector")
                    .and_then(|obj| get(obj, "side"))
                    .and_then(|v| as_str(v, "side"))
                    .unwrap_or("?");
                if side == "db" {
                    db_count += 1;
                }
                check_vector(&mut ctx, id, &val);
            }
            Err(err) => ctx.fail(format!("line {id}: {err}")),
        }
    }
    if db_count != EXPECTED_DB_VECTORS {
        ctx.fail(format!(
            "expected {EXPECTED_DB_VECTORS} db vectors, got {db_count}"
        ));
    }
    if count != EXPECTED_TOTAL_VECTORS {
        ctx.fail(format!(
            "expected {EXPECTED_TOTAL_VECTORS} total vectors, got {count}"
        ));
    }
    print_report(&ctx, db_count, count - db_count);
    let hit = BRANCHES
        .iter()
        .filter(|pair| ctx.cov.contains_key(pair.0))
        .count();
    if hit * 100 < BRANCHES.len() * COVERAGE_GATE_PERCENT as usize {
        ctx.fail(format!(
            "coverage {hit}/{} below {COVERAGE_GATE_PERCENT}%",
            BRANCHES.len()
        ));
    }
    check_stability(&mut ctx, &bytes);
    assert!(
        ctx.fails.is_empty(),
        "{} failure(s):\n{}",
        ctx.fails.len(),
        ctx.fails.join("\n")
    );
}
