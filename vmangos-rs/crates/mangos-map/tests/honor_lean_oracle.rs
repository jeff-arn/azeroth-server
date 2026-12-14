//! Differential test: Lean honor golden vectors (`side = map`) vs the real fns.
//!
//! Lean pilot honor seam, slice JEF-421. The Lean oracle
//! (`lean/AzerothSpec/HonorGen.lean`, driven as `lake exe oracle
//! honor`) emits one JSON object per line pinning an honor-formula
//! input to the model's output; this test replays every `side = map`
//! vector through the real map/entity code and diffs (`side = db`
//! lines belong to `mangos-db/src/honor_oracle_tests.rs`). Production
//! Rust is untouched: this file plus `lean/` is the whole map-side
//! slice, and the oracle is driven exe-over-pipes/JSON only (no
//! `@[extern]` FFI anywhere on this path).
//!
//! Comparison rules, per golden `fn`:
//!
//! * `honor_gain`: the model takes the evaluated `exp` factor as an
//!   oracle `Rat` input. Each line carries the victim rank, the exact
//!   exponent argument (verified here by exact integer arithmetic),
//!   and the factor as f64 bits (verified here against an independent
//!   exact reconstruction, then pinned against this test's own `exp`
//!   call within 1e-15 relative to absorb cross-platform libm wobble).
//!   The real `honor_gain_full` output then compares with relative
//!   tolerance `2e-6` (the XP precedent bound; the chain holds f64 ops
//!   plus one f32 cast). Zero model outputs require exactly `0.0`.
//! * `rank_arg`: exact integer arithmetic only (the `i8`-to-`u32` wrap
//!   plus the `5331/100000` scale, via `i128`); no float, no `exp`.
//! * `dk_points`: relative tolerance `2e-6` (the `3.2` band is
//!   f32-inexact; all other bands are exact).
//! * `rank_calc`: rank, visual rank, and sign side compare exactly;
//!   the RP band compares by exact-rounding audit (every band value is
//!   an f32-exact integer, so anything but the nearest `f32` fails).
//!
//! Named exclusions (generator-side predicates, the UNDERFLOW-1
//! precedent):
//! * `HON-EXP-1`: negative visual ranks in `honor_gain`. The wrap
//!   makes Rust's `exp` overflow to +inf (NaN when the same-victim
//!   factor is 0); the model takes finite factors only. The wrap is
//!   pinned by `rank_arg` vectors instead. This test fails any
//!   `honor_gain` line with a negative rank, so the predicate can
//!   never silently widen.
//!
//! Branch coverage: every feasible branch of the four map-side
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

use mangos_entities::honor::{HonorRankInfo, dishonorable_kill_points};
use mangos_map::honor::honor_gain_full;
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;

/// Expected `side = map` vector count. Bump together with the generator.
const EXPECTED_MAP_VECTORS: u32 = 121;

/// Expected total golden lines (both sides). Pins the checked-in file
/// against truncation/hand-edits when the emitter is absent.
const EXPECTED_TOTAL_VECTORS: u32 = 267;

/// Relative tolerance for the `f32`-returning functions (see module
/// docs for the rounding-count justification).
const REL_TOL: f64 = 2e-6;

/// Relative tolerance pinning the oracle `exp` factor against this
/// test's own `exp` call: libm wobble is at most a few ulps;
/// anything larger is a typo'd literal.
const FACTOR_TOL: f64 = 1e-15;

/// Coverage gate: percent of feasible branches that must be hit.
const COVERAGE_GATE_PERCENT: u32 = 95;

// Minimal JSON parser (objects, arrays, strings, integers,
// booleans). The schema has no floats or nulls; the parser rejects
// them so emitter drift fails loudly. Map-side lines carry no arrays;
// the array arm exists only so `side = db` lines parse for the
// id-sequential and total-count legs before being skipped.

/// Parsed JSON value.
#[derive(Debug, Clone)]
enum Json {
    Str(String),
    Int(i128),
    Bool(bool),
    Obj(BTreeMap<String, Json>),
    /// Arrays appear only on `side = db` lines, which this test
    /// skips after parsing; the contents are validated and discarded.
    Arr,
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
            Some(b'[') => self.parse_arr().map(|()| Json::Arr),
            Some(b'"') => self.parse_str().map(Json::Str),
            Some(b't' | b'f') => self.parse_bool().map(Json::Bool),
            Some(b'-' | b'0'..=b'9') => self.parse_num().map(Json::Int),
            found => Err(format!("unexpected byte {found:?} at {}", self.pos)),
        }
    }

    /// Parse an array, validating and discarding its elements
    /// (`side = db` lines only; see [`Json::Arr`]).
    fn parse_arr(&mut self) -> Result<(), String> {
        self.pos += 1; // `[`
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(());
        }
        loop {
            self.parse_value()?;
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(());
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

fn as_u64(val: &Json, what: &str) -> Result<u64, String> {
    let n = as_int(val, what)?;
    u64::try_from(n).map_err(|_| format!("{what} out of u64 range: {n}"))
}

fn as_i8(val: &Json, what: &str) -> Result<i8, String> {
    let n = as_int(val, what)?;
    i8::try_from(n).map_err(|_| format!("{what} out of i8 range: {n}"))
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

// Exact binary reasoning. The goldens carry the `exp` oracle factor
// as f64 bit patterns; both sides evaluate the exact value of those
// bits, and these helpers cross-check Lean's exact rationals against
// an independent integer reconstruction here.

/// Exact value of `bits` as `(mantissa, exp2)`: value equals
/// `mantissa * 2^exp2`. Rejects non-finite patterns outright.
#[allow(clippy::cast_possible_wrap)]
fn f64_parts(bits: u64) -> Result<(i128, i32), String> {
    let exp = (bits >> 52) & 0x7ff;
    let frac = bits & 0xf_ffff_ffff_ffff;
    if exp == 0x7ff {
        return Err(format!("non-finite f64 bits {bits:#x}"));
    }
    let (mant, exp2) = if exp == 0 {
        (i128::from(frac), -1022 - 52)
    } else {
        (
            i128::from(0x10_0000_0000_0000 | frac),
            (exp as i32) - 1023 - 52,
        )
    };
    let mant = if bits >> 63 == 1 { -mant } else { mant };
    Ok((mant, exp2))
}

/// Check `num/den == mant * 2^exp2` via [`cmp_rat_dyadic`].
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
        Some(_) => Err(format!("rational {num}/{den} is not the exact f64 value")),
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

/// Read one `{"num","den"}` exact-rational model output.
fn get_rat(lean: &BTreeMap<String, Json>) -> Result<(i128, i128), String> {
    let num = parse_dec(as_str(get(lean, "num")?, "lean.num")?, "lean.num")?;
    let den = parse_dec(as_str(get(lean, "den")?, "lean.den")?, "lean.den")?;
    if den <= 0 {
        return Err(format!("non-positive lean denominator {den}"));
    }
    Ok((num, den))
}

/// Read one nested `{"num","den"}` rational by key.
fn get_rat_at(obj: &BTreeMap<String, Json>, key: &str) -> Result<(i128, i128), String> {
    let inner = as_obj(get(obj, key)?, key)?;
    let num = parse_dec(
        as_str(get(inner, "num")?, &format!("{key}.num"))?,
        &format!("{key}.num"),
    )?;
    let den = parse_dec(
        as_str(get(inner, "den")?, &format!("{key}.den"))?,
        &format!("{key}.den"),
    )?;
    if den <= 0 {
        return Err(format!("non-positive denominator at {key}: {den}"));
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
    max_factor_rel: f64,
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
/// quotient goes through `f64` (gain rationals carry f64-exact
/// denominators far above `2^53`, so the XP exact-range guard cannot
/// apply); the conversion noise is ~1e-16 relative, far below
/// `REL_TOL`, and zero model outputs still require exactly `0.0`.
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

// Per-function checks. Coverage predicates evaluate Rust values with
// Rust operators (same types as the sources), so a hit means the
// golden input genuinely drives that branch.

fn get_u32(obj: &BTreeMap<String, Json>, key: &str) -> Result<u32, String> {
    as_u32(get(obj, key)?, key)
}

fn get_bool(obj: &BTreeMap<String, Json>, key: &str) -> Result<bool, String> {
    as_bool(get(obj, key)?, key)
}

/// The victim-rank `u32` exactly as `honor_gain_full` computes it
/// (`honor.rs:75`): sign-extend the `i8` rank, read the bytes back.
fn victim_rank_u32(vrank: i8) -> u32 {
    u32::from_ne_bytes(i32::from(vrank).to_ne_bytes())
}

/// Verify the golden exponent argument `num/den == 5331/100000 * urank`
/// by exact integer arithmetic (`i128`, checked).
fn check_rank_arg(id: u32, urank: u32, num: i128, den: i128) -> Result<(), String> {
    let urank = i128::from(urank);
    let left = num
        .checked_mul(100_000)
        .ok_or_else(|| format!("rank_arg id {id}: cross-product overflow"))?;
    let right = den
        .checked_mul(5331)
        .and_then(|v| v.checked_mul(urank))
        .ok_or_else(|| format!("rank_arg id {id}: cross-product overflow"))?;
    if left == right {
        Ok(())
    } else {
        Err(format!(
            "rank_arg id {id}: {num}/{den} is not 5331/100000 * {urank}"
        ))
    }
}

fn hit_wrap(ctx: &mut Ctx, vrank: i8) {
    match vrank.cmp(&0) {
        Ordering::Less => ctx.hit("arg.wrap.neg"),
        Ordering::Equal => ctx.hit("arg.wrap.zero"),
        Ordering::Greater => ctx.hit("arg.wrap.pos"),
    }
}

fn check_gain_arg(ctx: &mut Ctx, id: u32, vrank: i8, inputs: &BTreeMap<String, Json>) {
    let (num, den) = match get_rat_at(inputs, "rank_arg") {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("honor_gain id {id}: {err}")),
    };
    if let Err(err) = check_rank_arg(id, victim_rank_u32(vrank), num, den) {
        ctx.fail(format!("honor_gain id {id}: {err}"));
    }
    hit_wrap(ctx, vrank);
}

/// Verify the golden oracle factor: exact-bits reconstruction plus a
/// pin against this test's own `exp` call within libm wobble.
#[allow(clippy::cast_precision_loss)]
fn check_gain_factor(ctx: &mut Ctx, id: u32, vrank: i8, inputs: &BTreeMap<String, Json>) {
    let inner = match get(inputs, "rank_factor").and_then(|v| as_obj(v, "rank_factor")) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("honor_gain id {id}: {err}")),
    };
    let bits = match get(inner, "bits").and_then(|v| as_u64(v, "rank_factor.bits")) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("honor_gain id {id}: {err}")),
    };
    let label = match get(inner, "label").and_then(|v| as_str(v, "rank_factor.label")) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("honor_gain id {id}: {err}")),
    };
    let expect_label = format!("exp(0.05331*{vrank})");
    if label != expect_label {
        ctx.fail(format!(
            "honor_gain id {id}: label '{label}' is not '{expect_label}'"
        ));
        return;
    }
    let (num, den) = match get_rat(inner) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("honor_gain id {id}: {err}")),
    };
    let (mant, exp2) = match f64_parts(bits) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("honor_gain id {id}: {err}")),
    };
    if let Err(err) = check_parts_eq(num, den, mant, exp2) {
        ctx.fail(format!("honor_gain id {id}: rank_factor: {err}"));
        return;
    }
    let rank_as_u32 = victim_rank_u32(vrank);
    let recomputed = (0.05331f64 * f64::from(rank_as_u32)).exp();
    if !recomputed.is_finite() {
        ctx.fail(format!(
            "honor_gain id {id}: recomputed factor is not finite"
        ));
        return;
    }
    let golden = f64::from_bits(bits);
    let rel = (recomputed - golden).abs() / golden.abs();
    if rel > ctx.max_factor_rel {
        ctx.max_factor_rel = rel;
    }
    if rel > FACTOR_TOL {
        ctx.fail(format!(
            "honor_gain id {id}: factor rel drift {rel:.3e} exceeds {FACTOR_TOL:.0e} \
             (golden {golden:e}, recomputed {recomputed:e})"
        ));
    }
}

#[allow(clippy::too_many_lines)]
fn check_gain(
    ctx: &mut Ctx,
    id: u32,
    inputs: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) {
    let patch = match get_u32(inputs, "patch") {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("honor_gain id {id}: {err}")),
    };
    let accurate = match get_bool(inputs, "accurate") {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("honor_gain id {id}: {err}")),
    };
    let killer = match get_u32(inputs, "killer") {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("honor_gain id {id}: {err}")),
    };
    let victim = match get_u32(inputs, "victim") {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("honor_gain id {id}: {err}")),
    };
    let vrank = match get(inputs, "vrank").and_then(|v| as_i8(v, "vrank")) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("honor_gain id {id}: {err}")),
    };
    let kills = match get_u32(inputs, "kills") {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("honor_gain id {id}: {err}")),
    };
    let group = match get_u32(inputs, "group") {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("honor_gain id {id}: {err}")),
    };
    let (num, den) = match get_rat(lean) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("honor_gain id {id}: {err}")),
    };
    // HON-EXP-1: negative ranks must never appear in gain lines.
    if vrank < 0 {
        ctx.fail(format!(
            "honor_gain id {id}: negative vrank {vrank} (HON-EXP-1)"
        ));
        return;
    }
    check_gain_arg(ctx, id, vrank, inputs);
    check_gain_factor(ctx, id, vrank, inputs);
    // Coverage on Rust values with Rust operators.
    let steps10 = patch >= 10 || !accurate;
    if steps10 {
        ctx.hit("gain.steps10");
    } else {
        ctx.hit("gain.steps4");
    }
    let steps: u32 = if steps10 { 10 } else { 4 };
    if kills >= steps {
        ctx.hit("gain.kills.zero");
    } else {
        ctx.hit("gain.kills.partial");
    }
    match killer {
        60.. => ctx.hit("gain.kl.60"),
        50..=59 => ctx.hit("gain.kl.50"),
        40..=49 => ctx.hit("gain.kl.40"),
        30..=39 => ctx.hit("gain.kl.30"),
        20..=29 => ctx.hit("gain.kl.20"),
        _ => ctx.hit("gain.kl.00"),
    }
    if patch < 6 && accurate {
        ctx.hit("gain.exp.old");
    } else {
        ctx.hit("gain.exp.new");
    }
    if victim >= killer {
        if victim - killer < 4 {
            ctx.hit("gain.above.lo");
        } else {
            ctx.hit("gain.above.hi");
        }
    } else if victim > mangos_map::xp::gray_level(killer) {
        ctx.hit("gain.mid");
    } else {
        ctx.hit("gain.gray");
    }
    if group == 0 {
        ctx.hit("gain.group.max");
    } else {
        ctx.hit("gain.group.direct");
    }
    if vrank == 0 {
        ctx.hit("gain.vrank.0");
    } else if vrank <= 14 {
        ctx.hit("gain.vrank.lo");
    } else {
        ctx.hit("gain.vrank.hi");
    }
    let rust = honor_gain_full(patch, accurate, killer, victim, vrank, kills, group);
    check_rat_close(ctx, id, "honor_gain", rust, num, den);
}

fn check_arg(
    ctx: &mut Ctx,
    id: u32,
    inputs: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) {
    let vrank = match get(inputs, "vrank").and_then(|v| as_i8(v, "vrank")) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("rank_arg id {id}: {err}")),
    };
    let (num, den) = match get_rat(lean) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("rank_arg id {id}: {err}")),
    };
    hit_wrap(ctx, vrank);
    if let Err(err) = check_rank_arg(id, victim_rank_u32(vrank), num, den) {
        ctx.fail(format!("rank_arg id {id}: {err}"));
    }
}

fn check_dk(
    ctx: &mut Ctx,
    id: u32,
    inputs: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) {
    let level = match get(inputs, "level").and_then(|v| as_u8(v, "level")) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("dk_points id {id}: {err}")),
    };
    let (num, den) = match get_rat(lean) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("dk_points id {id}: {err}")),
    };
    match level {
        0..=29 => ctx.hit("dk.band.lt30"),
        30..=35 => ctx.hit("dk.band.30"),
        36..=41 => ctx.hit("dk.band.36"),
        42..=50 => ctx.hit("dk.band.42"),
        _ => ctx.hit("dk.band.51"),
    }
    if level >= 61 {
        ctx.hit("dk.cap.hit");
    } else if level == 60 {
        ctx.hit("dk.cap.exact");
    } else {
        ctx.hit("dk.cap.below");
    }
    let rust = dishonorable_kill_points(level);
    check_rat_close(ctx, id, "dk_points", rust, num, den);
}

#[allow(clippy::float_cmp)]
fn check_rank(
    ctx: &mut Ctx,
    id: u32,
    inputs: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) {
    let rp_raw = match get(inputs, "rp").and_then(|v| as_int(v, "rp")) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("rank_calc id {id}: {err}")),
    };
    let rp = match int_to_f32_exact(rp_raw, "rp") {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("rank_calc id {id}: {err}")),
    };
    let rank = match get(lean, "rank").and_then(|v| as_u8(v, "lean.rank")) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("rank_calc id {id}: {err}")),
    };
    let visual = match get(lean, "visual").and_then(|v| as_int(v, "lean.visual")) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("rank_calc id {id}: {err}")),
    };
    let positive = match get(lean, "positive").and_then(|v| as_bool(v, "lean.positive")) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("rank_calc id {id}: {err}")),
    };
    let (max_num, max_den) = match get_rat_at(lean, "max_rp") {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("rank_calc id {id}: {err}")),
    };
    let (min_num, min_den) = match get_rat_at(lean, "min_rp") {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("rank_calc id {id}: {err}")),
    };
    if rp_raw == 0 {
        ctx.hit("rank.in.zero");
    } else if rp_raw > 0 {
        if rp_raw < 2000 {
            ctx.hit("rank.in.pos.small");
        } else if rp_raw <= 60_000 {
            ctx.hit("rank.in.pos.mid");
        } else {
            ctx.hit("rank.in.pos.big");
        }
    } else if rp_raw > -2000 {
        ctx.hit("rank.in.neg.small");
    } else if rp_raw > -15_000 {
        ctx.hit("rank.in.neg.mid");
    } else if rp_raw == -15_000 {
        ctx.hit("rank.in.neg.anomaly");
    } else {
        ctx.hit("rank.in.neg.big");
    }
    let rust = HonorRankInfo::calculate(rp);
    match rust.rank {
        0 => ctx.hit("rank.out.zero"),
        5 => ctx.hit("rank.out.five"),
        1..=4 => ctx.hit("rank.out.neg"),
        _ => ctx.hit("rank.out.hi"),
    }
    if rust.rank != rank {
        ctx.fail(format!(
            "rank_calc id {id}: rp {rp_raw}: lean rank {rank}, rust {}",
            rust.rank
        ));
    }
    if i128::from(rust.visual_rank) != visual {
        ctx.fail(format!(
            "rank_calc id {id}: rp {rp_raw}: lean visual {visual}, rust {}",
            rust.visual_rank
        ));
    }
    if rust.positive != positive {
        ctx.fail(format!(
            "rank_calc id {id}: rp {rp_raw}: lean positive {positive}, rust {}",
            rust.positive
        ));
    }
    for (tag, num, den, bits) in [
        ("max_rp", max_num, max_den, rust.max_rp.to_bits()),
        ("min_rp", min_num, min_den, rust.min_rp.to_bits()),
    ] {
        match nearest_f32_is(num, den, bits) {
            Some(true) => ctx.nearest_hit += 1,
            Some(false) => {
                ctx.nearest_miss += 1;
                ctx.fail(format!(
                    "rank_calc id {id}: rp {rp_raw}: {tag} lean {num}/{den} \
                     is not the exact f32 of rust {}",
                    f32::from_bits(bits)
                ));
            }
            None => {
                ctx.nearest_unknown += 1;
                ctx.fail(format!(
                    "rank_calc id {id}: rp {rp_raw}: {tag} exact-rounding out of range"
                ));
            }
        }
    }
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
    if side != "map" {
        if side == "db" {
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
        "honor_gain" => check_gain(ctx, id, inputs, lean),
        "rank_arg" => check_arg(ctx, id, inputs, lean),
        "dk_points" => check_dk(ctx, id, inputs, lean),
        "rank_calc" => check_rank(ctx, id, inputs, lean),
        other => ctx.fail(format!("id {id}: unknown map fn '{other}'")),
    }
}

/// Audited branch inventory: (id, source pin). Predicates live in the
/// `check_*` fns, evaluated on Rust values. Excluded as infeasible:
/// negative-`vrank` gains (HON-EXP-1: Rust `exp` overflows where the
/// model takes finite factors).
const BRANCHES: &[(&str, &str)] = &[
    ("gain.steps10", "penalty 10 (:51-52)"),
    ("gain.steps4", "penalty 4 (:53-55)"),
    ("gain.kills.zero", "same-victim 0 (:57-58)"),
    ("gain.kills.partial", "same-victim 1-k/s (:59-61)"),
    ("gain.kl.60", "coeff 60+ (:63)"),
    ("gain.kl.50", "coeff 50-59 (:64)"),
    ("gain.kl.40", "coeff 40-49 (:65)"),
    ("gain.kl.30", "coeff 30-39 (:66)"),
    ("gain.kl.20", "coeff 20-29 (:67)"),
    ("gain.kl.00", "coeff <20 (:68)"),
    ("gain.exp.old", "exp 157.4 (:70-71)"),
    ("gain.exp.new", "exp 188.3 (:72-74)"),
    ("gain.above.lo", "diff above, gap<4 (xp.rs:81-83)"),
    ("gain.above.hi", "diff above, gap>=4 (xp.rs:81-83)"),
    ("gain.mid", "diff mid (xp.rs:84-87)"),
    ("gain.gray", "diff gray 0 (xp.rs:88-90)"),
    ("gain.group.max", "group max(1) (:81)"),
    ("gain.group.direct", "group>=1 (:81)"),
    ("gain.vrank.0", "rank 0 (factor 1)"),
    ("gain.vrank.lo", "rank 1-14"),
    ("gain.vrank.hi", "rank 127 wide"),
    ("arg.wrap.neg", "i8->u32 wrap (honor.rs:75)"),
    ("arg.wrap.zero", "rank 0"),
    ("arg.wrap.pos", "rank positive"),
    ("dk.band.lt30", "base 10 (:154-155)"),
    ("dk.band.30", "band 30-35 (:155-157)"),
    ("dk.band.36", "band 36-41 (:158-160)"),
    ("dk.band.42", "band 42-50 (:161-163)"),
    ("dk.band.51", "band 51+ (:164-166)"),
    ("dk.cap.hit", "cap 100 (:167)"),
    ("dk.cap.exact", "exact 100 at 60 (:167)"),
    ("dk.cap.below", "below cap (:167)"),
    ("rank.in.zero", "rp==0 re-init (:106-108)"),
    ("rank.in.pos.small", "0<rp<2000 (:125-130)"),
    ("rank.in.pos.mid", "2000<=rp<=60000 (:137-144)"),
    ("rank.in.pos.big", "rp>60000 (:131-136)"),
    ("rank.in.neg.small", "-2000<rp<0 (:125-130)"),
    ("rank.in.neg.mid", "-15000<rp<=-2000 (:137-144)"),
    ("rank.in.neg.anomaly", "rp==-15000 rank 0 (:137-144)"),
    ("rank.in.neg.big", "rp<-15000 (:131-136)"),
    ("rank.out.zero", "info re-init (:66-68)"),
    ("rank.out.five", "rank-5 band (:87-90)"),
    ("rank.out.neg", "visual -rank (:93-97)"),
    ("rank.out.hi", "visual rank-4 (:93-97)"),
];

fn print_report(ctx: &Ctx, count: u32, skipped: u32) {
    println!("vectors: {count} map, {skipped} db skipped");
    for (fname, n) in &ctx.per_fn {
        println!("  {fname}: {n}");
    }
    println!(
        "max rel error on f32 fns: {:.3e} at id {}",
        ctx.max_rel, ctx.max_rel_id
    );
    println!("max exp-factor rel drift: {:.3e}", ctx.max_factor_rel);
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
fn lean_honor_goldens_match_rust() {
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
    let mut map_count: u32 = 0;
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
                if side == "map" {
                    map_count += 1;
                }
                check_vector(&mut ctx, id, &val);
            }
            Err(err) => ctx.fail(format!("line {id}: {err}")),
        }
    }
    if map_count != EXPECTED_MAP_VECTORS {
        ctx.fail(format!(
            "expected {EXPECTED_MAP_VECTORS} map vectors, got {map_count}"
        ));
    }
    if count != EXPECTED_TOTAL_VECTORS {
        ctx.fail(format!(
            "expected {EXPECTED_TOTAL_VECTORS} total vectors, got {count}"
        ));
    }
    print_report(&ctx, map_count, count - map_count);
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
