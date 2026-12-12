//! Differential test: Lean T1 XP golden vectors vs [`xp`].
//!
//! Lean pilot Phase 0, slice 5. The Lean oracle
//! (`lean/AzerothSpec/Gen.lean`, driven as `lake exe oracle`) emits one
//! JSON object per line pinning a T1 function input to the model's
//! output; this test replays every vector through `xp.rs` and diffs.
//! Production Rust is untouched: this file plus `lean/` is the whole
//! slice, and the oracle is driven exe-over-pipes/JSON only (no
//! `@[extern]` FFI anywhere on this path).
//!
//! Comparison rules:
//!
//! * `Nat` outputs (`gray_level`, `zero_difference`,
//!   `creature_xp_gain`, `exploration_xp`) must match exactly, named
//!   divergences aside (below).
//! * `Rat` outputs (`base_gain_level_factor`, `base_gain`,
//!   `xp_in_group_rate`) are compared with relative tolerance `2e-6`:
//!   Rust rounds every `f32` op while the model is exact, so e.g.
//!   count 19 (`1.0 - 19 * 0.05`) legitimately differs in the last
//!   bits. The bound covers a handful of roundings (`~2^-19`) while
//!   staying far below any wrong-constant signal. Every vector also
//!   reports whether Rust equals the exactly-rounded `f32` of the
//!   model value (see [`nearest_f32_is`]).
//! * Named divergences (allowlisted by exact predicate, never by
//!   "close enough"):
//!   * `IDEAL-1`: `creature_xp_gain` with `spell=true` and
//!     `health == 0.1f32`: Rust `0.1f32 <= 0.1f32` holds (equal bits)
//!     while the exact value `0.10000000149...` exceeds exact `1/10`,
//!     so Rust returns `0` and the model proceeds. The `0.1±ulp`
//!     neighbors must agree.
//!   * `IDEAL-2`: `exploration_xp` truncation knife-edges at the
//!     production rate `1.4`: the exact product sits a couple ulps
//!     below an integer (e.g. `139.9999976`), so exact truncation
//!     yields one less than round-then-truncate (`139` vs `140`).
//!     Allowed only when the full causal chain checks out
//!     (`rust == trunc(exact) + 1`, Rust's `f32` is exactly the
//!     correctly-rounded value of the exact rational, and integral).
//!   * `IDEAL-3`: `creature_xp_gain` rounding knife-edges: the exact
//!     value sits within `f32` noise of a rounding boundary (e.g. the
//!     exact tie `142.5` while the chain lands at `142.500015`), so
//!     exact ties-even and `f32` ties-even resolve differently
//!     (`142` vs `143`). Allowed only when both sides rounded
//!     correctly from their own pre-round values (Lean's exact `E`
//!     ties-even to `lean`, the replicated chain `P` ties-even to
//!     `rust`) and `E` sits within 8 ulps of `P` (the chain holds at
//!     most 7 roundings: 6 without the victim-pet step).
//!
//! Branch coverage: every feasible branch of the seven T1 functions is
//! inventoried with its `xp.rs` line pin and must be hit by at least
//! one golden vector (gate: `>= 95%` of feasible; the two infeasible
//! outcomes are excluded with proof notes, and `UNDERFLOW-1` — Rust
//! `u32` underflow for beyond-client mid-branch victims, where debug
//! panics and release wraps — is excluded by generator predicate).
//!
//! Layout: `AZEROTH_GOLDENS` overrides the golden file (default:
//! `lean/goldens/xp.jsonl` beside the workspace root, located via
//! `CARGO_MANIFEST_DIR`). When the oracle binary is present
//! (`AZEROTH_ORACLE_BIN`, default `lean/.lake/build/bin/oracle`) the
//! test additionally re-emits fresh vectors over pipes and requires
//! byte-identical output (emitter stability); otherwise that leg is
//! skipped with a warning unless `AZEROTH_ORACLE_REQUIRED=1`, in
//! which case absence fails (that is the slice-6 DRT mode).

use mangos_map::map::XpRates;
use mangos_map::xp;
use mangos_world_data::creature_template::CreatureInfo;
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;

/// Expected golden-vector count. Bump together with the generator:
/// the byte-stability leg pins the file to the emitter, and this
/// pins the checked-in file against truncation/hand-edits when the
/// emitter is absent.
const EXPECTED_VECTORS: u32 = 276;

/// Relative tolerance for the three `f32`-returning functions (see
/// module docs for the rounding-count justification).
const REL_TOL: f64 = 2e-6;

/// Coverage gate: percent of feasible branches that must be hit.
const COVERAGE_GATE_PERCENT: u32 = 95;

// Minimal JSON parser (objects, strings, integers, booleans). The
// schema has no arrays, floats, or nulls; the parser rejects them so
// emitter drift fails loudly.

/// Parsed JSON value.
#[derive(Debug, Clone)]
enum Json {
    Str(String),
    Int(i128),
    Bool(bool),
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

// Exact binary32 reasoning. The goldens carry `f32` inputs as bit
// patterns; both sides evaluate the exact value of those bits, and
// these helpers cross-check Lean's exact rationals against an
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
/// what catches a mistyped constant); the `0.1±ulp` probes must sit
/// exactly one ulp off `0.1f32`.
fn check_label(label: &str, bits: u32) -> Result<(), String> {
    match label {
        "1.0" | "1.4" | "2.0" | "2.5" | "0.5" | "0.0" | "0.1" | "0.09" | "0.11" | "1.25"
        | "0.75" | "-1.0" => {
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
        "0.1-ulp" | "0.1+ulp" => {
            let center = "0.1"
                .parse::<f32>()
                .map_err(|err| format!("bad 0.1 parse: {err}"))?
                .to_bits();
            let expect = if label == "0.1-ulp" {
                center - 1
            } else {
                center + 1
            };
            if expect == bits {
                Ok(())
            } else {
                Err(format!(
                    "label '{label}' expects {expect:#x}, got {bits:#x}"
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

/// Exact round-half-even of `num/den` (`den > 0`) as `u32`; negative
/// quotients saturate to `0`, mirroring `roundTiesEvenToNat`.
/// `None` means out of range (fails loudly at the call site).
fn exact_ties_even(num: i128, den: i128) -> Option<u32> {
    if den <= 0 || num == i128::MIN {
        return None;
    }
    if num < 0 {
        return Some(0);
    }
    let quot = num.div_euclid(den);
    let rem = num.rem_euclid(den);
    let twice = rem.checked_mul(2)?;
    let rounded = match twice.cmp(&den) {
        Ordering::Less => quot,
        Ordering::Greater => quot.checked_add(1)?,
        Ordering::Equal => {
            if quot % 2 == 0 {
                quot
            } else {
                quot.checked_add(1)?
            }
        }
    };
    u32::try_from(rounded).ok()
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
    ideal1_cand: Vec<u32>,
    ideal1_hit: Vec<u32>,
    ideal2_hit: Vec<u32>,
    ideal3_hit: Vec<u32>,
}

impl Ctx {
    fn fail(&mut self, msg: String) {
        self.fails.push(msg);
    }

    fn hit(&mut self, branch: &'static str) {
        *self.cov.entry(branch).or_insert(0) += 1;
    }
}

/// Tolerance-tier check for the `f32`-returning functions, plus the
/// exact-rounding audit (see [`nearest_f32_is`]).
#[allow(clippy::cast_precision_loss, clippy::float_cmp)]
fn check_rat_close(ctx: &mut Ctx, id: u32, fname: &str, rust: f32, num: i128, den: i128) {
    // Operands below `2^53` convert to `f64` exactly, so the quotient
    // is the correctly-rounded value of the exact rational.
    if num.abs() >= (1i128 << 53) || den >= (1i128 << 53) {
        ctx.fail(format!(
            "{fname} id {id}: rational {num}/{den} out of f64-exact range"
        ));
        return;
    }
    let lean = (num as f64) / (den as f64);
    let val = f64::from(rust);
    if lean == 0.0 {
        if rust == 0.0 {
            return;
        }
        ctx.fail(format!("{fname} id {id}: lean 0, rust {rust}"));
        return;
    }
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
    match nearest_f32_is(num, den, rust.to_bits()) {
        Some(true) => ctx.nearest_hit += 1,
        Some(false) => ctx.nearest_miss += 1,
        None => {
            ctx.nearest_unknown += 1;
            ctx.fail(format!(
                "{fname} id {id}: exact-rounding check out of range"
            ));
        }
    }
}

// Per-function checks. Coverage predicates evaluate Rust values with
// Rust operators (same types as `xp.rs`), so a hit means the golden
// input genuinely drives that branch.

fn lean_u32(lean: &BTreeMap<String, Json>) -> Result<u32, String> {
    as_u32(get(lean, "u32")?, "lean.u32")
}

fn get_u32(obj: &BTreeMap<String, Json>, key: &str) -> Result<u32, String> {
    as_u32(get(obj, key)?, key)
}

fn get_bool(obj: &BTreeMap<String, Json>, key: &str) -> Result<bool, String> {
    as_bool(get(obj, key)?, key)
}

fn check_gray(
    ctx: &mut Ctx,
    id: u32,
    inputs: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) {
    let pl = match get_u32(inputs, "pl") {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("gray_level id {id}: {err}")),
    };
    let expect = match lean_u32(lean) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("gray_level id {id}: {err}")),
    };
    if pl <= 5 {
        ctx.hit("gray.le5");
    } else if pl <= 39 {
        ctx.hit("gray.mid");
    } else {
        ctx.hit("gray.hi");
    }
    let rust = xp::gray_level(pl);
    if rust != expect {
        ctx.fail(format!(
            "gray_level id {id}: pl {pl}: lean {expect}, rust {rust}"
        ));
    }
}

fn check_zd(
    ctx: &mut Ctx,
    id: u32,
    inputs: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) {
    let pl = match get_u32(inputs, "pl") {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("zero_difference id {id}: {err}")),
    };
    let expect = match lean_u32(lean) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("zero_difference id {id}: {err}")),
    };
    match pl {
        0..8 => ctx.hit("zd.0"),
        8..10 => ctx.hit("zd.8"),
        10..12 => ctx.hit("zd.10"),
        12..16 => ctx.hit("zd.12"),
        16..20 => ctx.hit("zd.16"),
        20..30 => ctx.hit("zd.20"),
        30..40 => ctx.hit("zd.30"),
        40..45 => ctx.hit("zd.40"),
        45..50 => ctx.hit("zd.45"),
        50..55 => ctx.hit("zd.50"),
        55..60 => ctx.hit("zd.55"),
        _ => ctx.hit("zd.60"),
    }
    let rust = xp::zero_difference(pl);
    if rust != expect {
        ctx.fail(format!(
            "zero_difference id {id}: pl {pl}: lean {expect}, rust {rust}"
        ));
    }
}

fn check_factor(
    ctx: &mut Ctx,
    id: u32,
    inputs: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) {
    let pl = match get_u32(inputs, "pl") {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("base_gain_level_factor id {id}: {err}")),
    };
    let victim = match get_u32(inputs, "victim") {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("base_gain_level_factor id {id}: {err}")),
    };
    let (num, den) = match get_rat(lean) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("base_gain_level_factor id {id}: {err}")),
    };
    if victim >= pl {
        if victim - pl < 4 {
            ctx.hit("factor.above.lo");
        } else {
            ctx.hit("factor.above.hi");
        }
    } else if victim > xp::gray_level(pl) {
        ctx.hit("factor.mid");
    } else {
        ctx.hit("factor.gray");
    }
    let rust = xp::base_gain_level_factor(pl, victim);
    check_rat_close(ctx, id, "base_gain_level_factor", rust, num, den);
}

fn check_base(
    ctx: &mut Ctx,
    id: u32,
    inputs: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) {
    let owner = match get_u32(inputs, "owner") {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("base_gain id {id}: {err}")),
    };
    let unit = match get_u32(inputs, "unit") {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("base_gain id {id}: {err}")),
    };
    let mob = match get_u32(inputs, "mob") {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("base_gain id {id}: {err}")),
    };
    let (num, den) = match get_rat(lean) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("base_gain id {id}: {err}")),
    };
    ctx.hit("base.call");
    let rust = xp::base_gain(owner, unit, mob);
    check_rat_close(ctx, id, "base_gain", rust, num, den);
}

#[allow(clippy::float_cmp)]
fn check_group(
    ctx: &mut Ctx,
    id: u32,
    inputs: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) {
    let count = match get_u32(inputs, "count") {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("xp_in_group_rate id {id}: {err}")),
    };
    let (num, den) = match get_rat(lean) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("xp_in_group_rate id {id}: {err}")),
    };
    let rust = xp::xp_in_group_rate(count);
    match count {
        0..=2 => ctx.hit("group.le2"),
        3 => ctx.hit("group.3"),
        4 => ctx.hit("group.4"),
        5 => ctx.hit("group.5"),
        _ => {
            ctx.hit("group.tail");
            if rust == 0.01 {
                ctx.hit("group.clamped");
            } else {
                ctx.hit("group.unclamped");
            }
        }
    }
    check_rat_close(ctx, id, "xp_in_group_rate", rust, num, den);
}

/// `0.1f32` bits from Rust's own parser (the IDEAL-1 anchor).
fn f32_01_bits() -> u32 {
    "0.1".parse::<f32>().map_or(0, f32::to_bits)
}

struct CreatureVec {
    gainer: u32,
    mob: u32,
    ctype: u32,
    rank: u32,
    flags: u32,
    health: f32,
    xpm: f32,
    spell: bool,
    dungeon: bool,
    pet: bool,
    kill: f32,
    kill_elite: f32,
    expect: u32,
    pre_num: i128,
    pre_den: i128,
}

fn creature_tag(id: u32, err: &str) -> String {
    format!("creature_xp_gain id {id}: {err}")
}

fn get_creature(
    id: u32,
    inputs: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) -> Result<CreatureVec, String> {
    let pre = get(lean, "rat")
        .and_then(|v| as_obj(v, "lean.rat"))
        .and_then(get_rat)
        .map_err(|err| creature_tag(id, &err))?;
    Ok(CreatureVec {
        pre_num: pre.0,
        pre_den: pre.1,
        gainer: get_u32(inputs, "gainer").map_err(|err| creature_tag(id, &err))?,
        mob: get_u32(inputs, "mob").map_err(|err| creature_tag(id, &err))?,
        ctype: get_u32(inputs, "ctype").map_err(|err| creature_tag(id, &err))?,
        rank: get_u32(inputs, "rank").map_err(|err| creature_tag(id, &err))?,
        flags: get_u32(inputs, "flags").map_err(|err| creature_tag(id, &err))?,
        health: get_f32(inputs, "health").map_err(|err| creature_tag(id, &err))?,
        xpm: get_f32(inputs, "xpm").map_err(|err| creature_tag(id, &err))?,
        spell: get_bool(inputs, "spell").map_err(|err| creature_tag(id, &err))?,
        dungeon: get_bool(inputs, "dungeon").map_err(|err| creature_tag(id, &err))?,
        pet: get_bool(inputs, "pet").map_err(|err| creature_tag(id, &err))?,
        kill: get_f32(inputs, "kill").map_err(|err| creature_tag(id, &err))?,
        kill_elite: get_f32(inputs, "kill_elite").map_err(|err| creature_tag(id, &err))?,
        expect: lean_u32(lean).map_err(|err| creature_tag(id, &err))?,
    })
}

/// Creature branch coverage on Rust values; returns
/// `(spell_early_out, flag_early_out, base_zero, elite)`.
#[allow(clippy::float_cmp)]
fn cover_creature(ctx: &mut Ctx, c: &CreatureVec) -> (bool, bool, bool, bool) {
    // Spell early-out disjuncts in `f32`, mirroring xp.rs:135-141
    // (Rust short-circuits on `spell`, so disjuncts only count then).
    let health_low = c.health <= 0.1;
    let mut any = false;
    if c.spell {
        for (cond, branch) in [
            (c.ctype == 8, "spell.critter"),
            (c.ctype == 10, "spell.unspec"),
            (c.ctype == 11, "spell.totem"),
            (health_low, "spell.health"),
        ] {
            if cond {
                ctx.hit(branch);
                any = true;
            }
        }
        if !any {
            ctx.hit("spell.allfalse");
        }
    } else {
        ctx.hit("spell.false");
    }
    let flag_hit = c.flags & 0x0000_0002 != 0;
    if flag_hit {
        ctx.hit("flag.set");
    } else {
        ctx.hit("flag.clear");
    }
    let base_zero = xp::base_gain(c.gainer, c.gainer, c.mob) == 0.0;
    if base_zero {
        ctx.hit("base.zero");
    } else {
        ctx.hit("base.nonzero");
    }
    // Elite test mirrors the private `is_elite` (xp.rs:115-117).
    let elite = c.rank != 0 && c.rank != 4;
    match (elite, c.dungeon) {
        (false, false) => ctx.hit("elite.00"),
        (false, true) => ctx.hit("elite.01"),
        (true, false) => ctx.hit("elite.10"),
        (true, true) => ctx.hit("elite.11"),
    }
    // Victim-pet arm (xp.rs:156-158), counted on inputs like elite.
    if c.pet {
        ctx.hit("pet.true");
    } else {
        ctx.hit("pet.false");
    }
    (c.spell && any, flag_hit, base_zero, elite)
}

/// Bit-exact replication of the xp.rs:146-160 `f32` chain (the factor
/// comes from the real `xp::base_gain_level_factor`), including the
/// victim-pet 0.75 in C++ order (xp.rs:156-158). `None` on
/// out-of-range integer inputs, which golden levels never trigger.
/// The `as f32` cast mirrors xp.rs:97 over golden-range values (far
/// below `2^24`, hence exact).
#[allow(clippy::cast_precision_loss)]
fn pre_round_f32(c: &CreatureVec, elite: bool) -> Option<f32> {
    let grown = c.gainer.checked_mul(5)?;
    let factor = xp::base_gain_level_factor(c.gainer, c.mob);
    let mut pre = ((grown as f32) + 45.0) * factor;
    if elite {
        pre *= if c.dungeon { 2.5 } else { 2.0 };
        pre *= c.kill_elite;
    }
    if c.pet {
        pre *= 0.75;
    }
    pre *= c.xpm;
    pre *= c.kill;
    Some(pre)
}

/// IDEAL-3 verdict (XP-6 rounding knife-edge): true only when both
/// sides rounded correctly from their own pre-round values — Lean's
/// exact `E = num/den` ties-even to `lean_out`, the replicated Rust
/// chain `P` ties-even to `rust_out` — while `E` sits within 8 ulps
/// of `P`. The chain holds at most 7 roundings (6 without the
/// victim-pet step), so genuine `f32` noise never exceeds this; any
/// real formula bug moves results macroscopically and fails the
/// straddle check.
#[allow(clippy::float_cmp)]
fn is_ideal3(num: i128, den: i128, pre: f32, lean_out: u32, rust_out: u32) -> bool {
    if lean_out == rust_out {
        return false;
    }
    // Negative pre-round values always agree (both sides saturate to
    // zero), so a divergence there is a real bug, never IDEAL-3.
    if num < 0 || pre < 0.0 {
        return false;
    }
    if exact_ties_even(num, den) != Some(lean_out) {
        return false;
    }
    if pre.round_ties_even() as u32 != rust_out {
        return false;
    }
    // Within-8-ulps via dyadic bounds on `P = m * 2^k`.
    let bits = pre.to_bits();
    if bits >> 31 == 1 {
        return false;
    }
    let exp = (bits >> 23) & 0xff;
    if exp == 0xff || exp == 0 {
        return false;
    }
    let Ok(exp_i32) = i32::try_from(exp) else {
        return false;
    };
    let m = i128::from(0x80_0000 | (bits & 0x7f_ffff));
    let k = exp_i32 - 150;
    if m <= 8 {
        return false;
    }
    let above_lo = cmp_rat_dyadic(num, den, m - 8, k) != Some(Ordering::Less);
    let below_hi = cmp_rat_dyadic(num, den, m + 8, k) != Some(Ordering::Greater);
    above_lo && below_hi
}

fn check_creature(
    ctx: &mut Ctx,
    id: u32,
    inputs: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) {
    let c = match get_creature(id, inputs, lean) {
        Ok(v) => v,
        Err(err) => return ctx.fail(err),
    };
    // Universal mirror check: Lean's emitted pre-round exact value
    // must ties-even to its own `u32` output on every vector
    // (early-outs included via the conventional `0`).
    match exact_ties_even(c.pre_num, c.pre_den) {
        Some(v) if v == c.expect => {}
        _ => {
            return ctx.fail(format!(
                "creature_xp_gain id {id}: pre-round mirror mismatch \
                 (E={}/{}, lean {})",
                c.pre_num, c.pre_den, c.expect
            ));
        }
    }
    let (spell_hit, flag_hit, base_zero, elite) = cover_creature(ctx, &c);
    let info = CreatureInfo {
        creature_type: c.ctype,
        rank: c.rank,
        static_flags1: c.flags,
        xp_multiplier: c.xpm,
        health_multiplier: c.health,
        ..CreatureInfo::default()
    };
    let rates = XpRates {
        kill: c.kill,
        kill_elite: c.kill_elite,
        quest: 1.0,
        explore: 1.0,
    };
    let rust = xp::creature_xp_gain(c.gainer, c.mob, &info, c.spell, c.dungeon, c.pet, rates);
    let early_out = spell_hit || flag_hit || base_zero;
    let pre = if early_out {
        None
    } else {
        pre_round_f32(&c, elite)
    };
    // Universal chain check: the replicated `f32` chain must reproduce
    // Rust's output wherever Rust evaluates it.
    if !early_out {
        match pre {
            Some(p) if p.round_ties_even() as u32 == rust => {}
            _ => {
                return ctx.fail(format!(
                    "creature_xp_gain id {id}: f32 chain replication mismatch"
                ));
            }
        }
    }
    let ideal1 = c.spell && c.health.to_bits() == f32_01_bits();
    if ideal1 {
        ctx.ideal1_cand.push(id);
    }
    if rust == c.expect {
        return;
    }
    if ideal1 && rust == 0 {
        ctx.ideal1_hit.push(id);
        return;
    }
    if let Some(p) = pre {
        if is_ideal3(c.pre_num, c.pre_den, p, c.expect, rust) {
            ctx.ideal3_hit.push(id);
            return;
        }
    }
    ctx.fail(format!(
        "creature_xp_gain id {id}: g {} m {} type {} rank {} flags {:#x} spell {} dungeon {} pet {}: \
         lean {}, rust {rust}",
        c.gainer,
        c.mob,
        c.ctype,
        c.rank,
        c.flags,
        c.spell,
        c.dungeon,
        c.pet,
        c.expect
    ));
}

/// IDEAL-2 verdict: recompute the exact exploration value from the
/// verified rate bits and check the full truncation-carry chain.
/// True only when `rust == trunc(exact) + 1` with Rust's `f32` exactly
/// the correctly-rounded value of `exact` and integral. The `as f32`
/// casts below mirror xp.rs:187-192 over golden-range values (all far
/// below `2^24`, hence exact).
#[allow(clippy::cast_precision_loss, clippy::float_cmp)]
fn is_ideal2(level: u32, area: i32, base_area: u32, base_plus5: u32, rate: f32, rust: u32) -> bool {
    let Ok((rmant, rexp)) = f32_parts(rate.to_bits()) else {
        return false;
    };
    let diff = i128::from(level) - i128::from(area);
    let ratio: i128 = if diff < -5 {
        i128::from(base_plus5)
    } else if diff > 5 {
        let raw = 100 - (diff - 5) * 5;
        let pct = raw.clamp(0, 100);
        i128::from(base_area) * pct / 100
    } else {
        i128::from(base_area)
    };
    let scaled = ratio.checked_mul(rmant);
    let (num, den) = if rexp >= 0 {
        let shift = u32::try_from(rexp).unwrap_or(u32::MAX);
        match (scaled, 1i128.checked_shl(shift)) {
            (Some(n), Some(s)) => match n.checked_mul(s) {
                Some(v) => (v, 1),
                None => return false,
            },
            _ => return false,
        }
    } else {
        let shift = u32::try_from(-rexp).unwrap_or(u32::MAX);
        match (scaled, 1i128.checked_shl(shift)) {
            (Some(n), Some(s)) => (n, s),
            _ => return false,
        }
    };
    // Negative exact values always agree (both sides saturate to zero),
    // so a divergence there is a real bug, never IDEAL-2.
    if num < 0 || den <= 0 {
        return false;
    }
    if i128::from(rust) != num.div_euclid(den) + 1 {
        return false;
    }
    // Recompute Rust's pre-truncation `f32` exactly as xp.rs:187-192.
    let pre = if diff < -5 {
        (base_plus5 as f32) * rate
    } else if diff > 5 {
        let raw = 100 - (diff - 5) * 5;
        let pct = raw.clamp(0, 100);
        let Ok(pct_u64) = u64::try_from(pct) else {
            return false;
        };
        let scaled = u64::from(base_area) * pct_u64 / 100;
        let Ok(scaled_u32) = u32::try_from(scaled) else {
            return false;
        };
        (scaled_u32 as f32) * rate
    } else {
        (base_area as f32) * rate
    };
    if pre.fract() != 0.0 {
        return false;
    }
    nearest_f32_is(num, den, pre.to_bits()) == Some(true)
}

fn check_explore(
    ctx: &mut Ctx,
    id: u32,
    inputs: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) {
    let level = match get_u32(inputs, "level") {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("exploration_xp id {id}: {err}")),
    };
    let area = match get_u32(inputs, "area") {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("exploration_xp id {id}: {err}")),
    };
    let base_area = match get_u32(inputs, "base_at_area") {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("exploration_xp id {id}: {err}")),
    };
    let base_plus5 = match get_u32(inputs, "base_at_plus5") {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("exploration_xp id {id}: {err}")),
    };
    let rate = match get_f32(inputs, "rate") {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("exploration_xp id {id}: {err}")),
    };
    let expect = match lean_u32(lean) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("exploration_xp id {id}: {err}")),
    };
    let Ok(area_i32) = i32::try_from(area) else {
        return ctx.fail(format!("exploration_xp id {id}: area {area} out of range"));
    };
    let Ok(level_i32) = i32::try_from(level) else {
        return ctx.fail(format!(
            "exploration_xp id {id}: level {level} out of range"
        ));
    };
    let rust = xp::exploration_xp(level, area_i32, base_area, base_plus5, rate);
    // `diff` in `i64` mirrors xp.rs:185 over the golden range.
    let diff = i64::from(level_i32) - i64::from(area_i32);
    if diff < -5 {
        ctx.hit("xpl.below");
    } else if diff > 5 {
        ctx.hit("xpl.above");
        if diff > 25 {
            ctx.hit("xpl.clamp0");
        } else {
            ctx.hit("xpl.pass");
        }
    } else {
        ctx.hit("xpl.mid");
    }
    if rust == expect {
        return;
    }
    if is_ideal2(level, area_i32, base_area, base_plus5, rate, rust) {
        ctx.ideal2_hit.push(id);
        return;
    }
    ctx.fail(format!(
        "exploration_xp id {id}: level {level} area {area}: lean {expect}, rust {rust}"
    ));
}

fn check_vector(ctx: &mut Ctx, id: u32, val: &Json) {
    let obj = match as_obj(val, "vector") {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("line {id}: {err}")),
    };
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
        "gray_level" => check_gray(ctx, id, inputs, lean),
        "zero_difference" => check_zd(ctx, id, inputs, lean),
        "base_gain_level_factor" => check_factor(ctx, id, inputs, lean),
        "base_gain" => check_base(ctx, id, inputs, lean),
        "xp_in_group_rate" => check_group(ctx, id, inputs, lean),
        "creature_xp_gain" => check_creature(ctx, id, inputs, lean),
        "exploration_xp" => check_explore(ctx, id, inputs, lean),
        other => ctx.fail(format!("id {id}: unknown fn '{other}'")),
    }
}

/// Audited branch inventory: (id, `xp.rs` pin). Predicates live in the
/// `check_*` fns, evaluated on Rust values. Excluded as infeasible:
/// the exploration upper-clamp arm (`rawPercent > 100` needs
/// `diff < 5`, contradicting the `diff > 5` gate) and UNDERFLOW-1
/// (generator-side predicate; debug Rust panics there).
const BRANCHES: &[(&str, &str)] = &[
    ("gray.le5", "gray_level pl<=5 (:50)"),
    ("gray.mid", "gray_level 6..39 (:52)"),
    ("gray.hi", "gray_level pl>=40 (:54)"),
    ("zd.0", "zero_difference 0..8 (:63)"),
    ("zd.8", "zero_difference 8..10 (:64)"),
    ("zd.10", "zero_difference 10..12 (:65)"),
    ("zd.12", "zero_difference 12..16 (:66)"),
    ("zd.16", "zero_difference 16..20 (:67)"),
    ("zd.20", "zero_difference 20..30 (:68)"),
    ("zd.30", "zero_difference 30..40 (:69)"),
    ("zd.40", "zero_difference 40..45 (:70)"),
    ("zd.45", "zero_difference 45..50 (:71)"),
    ("zd.50", "zero_difference 50..55 (:72)"),
    ("zd.55", "zero_difference 55..60 (:73)"),
    ("zd.60", "zero_difference 60+ (:74)"),
    ("factor.above.lo", "factor above, diff<4 (:82-84)"),
    ("factor.above.hi", "factor above, diff>=4 (:82-84)"),
    ("factor.mid", "factor mid (:85-87)"),
    ("factor.gray", "factor gray (:88-90)"),
    ("base.call", "base_gain (:96-98)"),
    ("group.le2", "group count<=2 (:106)"),
    ("group.3", "group count=3 (:107)"),
    ("group.4", "group count=4 (:108)"),
    ("group.5", "group count=5 (:109)"),
    ("group.tail", "group count>=6 (:110)"),
    ("group.unclamped", "group tail above floor (:110)"),
    ("group.clamped", "group tail clamped (:110)"),
    ("spell.critter", "spell+critter (:135-141)"),
    ("spell.unspec", "spell+unspecified (:135-141)"),
    ("spell.totem", "spell+totem (:135-141)"),
    ("spell.health", "spell+low-health (:139)"),
    ("spell.false", "not spell-created (:135)"),
    ("spell.allfalse", "spell, no disjunct (:135-141)"),
    ("flag.set", "NO_XP set (:143-145)"),
    ("flag.clear", "NO_XP clear (:143-145)"),
    ("base.zero", "base==0 (:146-149)"),
    ("base.nonzero", "base!=0 (:146-149)"),
    ("elite.00", "non-elite outdoor (:150-153)"),
    ("elite.01", "non-elite dungeon (:150-153)"),
    ("elite.10", "elite outdoor (:150-153)"),
    ("elite.11", "elite dungeon (:150-153)"),
    ("pet.false", "non-pet victim (:156-158)"),
    ("pet.true", "pet victim 0.75 (:156-158)"),
    ("xpl.below", "diff<-5 (:186-187)"),
    ("xpl.mid", "|diff|<=5 (:191-193)"),
    ("xpl.above", "diff>5 (:188-190)"),
    ("xpl.pass", "percent passthrough (:189)"),
    ("xpl.clamp0", "percent clamped 0 (:189)"),
];

fn print_report(ctx: &Ctx, count: u32) {
    println!("vectors: {count}");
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
    println!(
        "IDEAL-1 candidates {:?}, allowed {:?}",
        ctx.ideal1_cand, ctx.ideal1_hit
    );
    println!("IDEAL-2 allowed {:?}", ctx.ideal2_hit);
    println!("IDEAL-3 allowed {:?}", ctx.ideal3_hit);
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
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../lean/goldens/xp.jsonl")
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
    match Command::new(&bin).arg("gen").output() {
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
fn lean_xp_goldens_match_rust() {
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
                    .and_then(|v| as_u32(v, "id"));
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
    if ctx.ideal1_hit.is_empty() {
        ctx.fail("IDEAL-1 allowlist never consumed".to_owned());
    }
    if ctx.ideal2_hit.is_empty() {
        ctx.fail("IDEAL-2 allowlist never consumed".to_owned());
    }
    if ctx.ideal3_hit.is_empty() {
        ctx.fail("IDEAL-3 allowlist never consumed".to_owned());
    }
    print_report(&ctx, count);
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
