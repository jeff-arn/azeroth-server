//! Differential test: Lean derived-stats mitigation goldens (`side = map`) vs the real fns.
//!
//! Lean pilot derived-stats seam, slice JEF-446. The Lean oracle
//! (`lean/AzerothSpec/DerivedGen.lean`, driven as `lake exe oracle
//! derived`) emits one JSON object per line pinning a mitigation
//! input to the model's output; this test replays every `side = map`
//! vector through the real map code and diffs (`side = spells`
//! lines belong to `mangos-spells/tests/derived_lean_oracle.rs`).
//! A child module of `spells` (the opcode precedent) so the private
//! outcome fn diffs directly; production Rust is otherwise
//! untouched, and the oracle is driven exe-over-pipes/JSON only (no
//! `@[extern]` FFI anywhere on this path).
//!
//! Comparison rules, per golden `fn`:
//!
//! * `resist_chance`: the model is CBT-8 by reference plus the DRV
//!   extraction wiring. Each line carries the extraction provenance
//!   (field, aura-22 sum, victim/caster levels, innate flag,
//!   victim-player flag, derived level diff); the test asserts the
//!   exact-integer wiring (`read = field + aura22`,
//!   `skill_max = 5 * caster`, `diff = victim - caster`) and diffs
//!   the Lean exact chance against a test-side `f64` mirror within
//!   `1e-12` (the coeff validated-mirror precedent). The mirror
//!   failing means the mirror or the model mistranscribed;
//!   formula-vs-Rust stays with the combat-seam CBT-8 DRT (live
//!   map), never re-pinned here.
//! * `resist_outcome`: the model is CBT-9 by reference with an
//!   explicit roll. Each line carries the chance (bits + exact +
//!   label, all three cross-checked), the `DoT` flag, the spell id,
//!   and the roll; the test calls the real private
//!   `resist_multiplier_outcome` with a roll-forcing RNG and
//!   requires three-way exact agreement with a test-side exact
//!   (`i128`) bucket recomputation and the Lean output. Any
//!   mismatch is a knife-edge (RESIST-KNIFE) or a bug, and fails.
//! * `resist_expectation`: the E-operator averages all 100 rolls.
//!   Each line carries chance/DoT/spell; the test requires the Lean
//!   E to equal the exact `i128` roll-sum exactly, requires every
//!   folded roll to pass the outcome three-way check (knife
//!   screen), and diffs the real folded average (one `/100`
//!   rounding) within `2e-6`.
//! * `average_mitigated`: each line carries damage (bits + exact +
//!   label) plus chance/DoT/spell; the test requires the Lean
//!   average to equal the exact product exactly (same knife
//!   screen on the fold) and diffs `damage * (1 - folded_E)`
//!   through the real fns within `2e-6`.
//!
//! Named exclusions (generator-side predicates, the UNDERFLOW-1
//! precedent):
//! * `RESIST-KNIFE`: `(chance, roll)` pairs where Rust's `f32`
//!   table interpolation (or the `DoT` `* 0.1` rounding the model
//!   idealizes as exact `/10`) lands on the other side of a bucket
//!   boundary than the exact value. The exact-bucket check detects
//!   these per vector and FAILS them, so the predicate can never
//!   silently widen; the generator avoids them with mid-bucket
//!   rolls. Vectors that pass are provably robust: exact, model,
//!   and Rust buckets coincide.
//! * Non-finite `f32` bits are rejected outright (the model takes
//!   finite values only).
//!
//! Branch coverage: every feasible branch of the diffed surface is
//! inventoried with its source pin and must be hit by at least one
//! golden vector (gate: `>= 95%` of feasible). Excluded as
//! infeasible: the penetration-zeroing arm (penetration is `0` by
//! EXC-CBT-6 reference, so `c0 == base` and the arm is dead).

use super::resist_multiplier_outcome;
use mangos_spells::SpellRng;
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;

/// Expected `side = map` vector count. Bump together with the generator.
const EXPECTED_MAP_VECTORS: u32 = 227;

/// Expected total golden lines (both sides). Pins the checked-in file
/// against truncation/hand-edits when the emitter is absent.
const EXPECTED_TOTAL_VECTORS: u32 = 278;

/// Relative tolerance for folded averages (one `/100` rounding plus
/// at most two more `f32` ops; worst-case rounding stays two orders
/// of magnitude below the gate).
const REL_TOL: f64 = 2e-6;

/// Absolute/relative tolerance for the `f64` CBT-8 mirror against the
/// exact Lean chance: `|m - e| <= 1e-12 * max(1, |e|)`. The `f64`
/// rounding noise is ~1e-15 relative; anything larger is a
/// mistranscription.
const MIRROR_TOL: f64 = 1e-12;

/// Coverage gate: percent of feasible branches that must be hit.
const COVERAGE_GATE_PERCENT: u32 = 95;

// Minimal JSON parser (objects, strings, integers, booleans). The
// schema has no floats, arrays, or nulls; the parser rejects them
// so emitter drift fails loudly.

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
                Some(c) if (0x20..0x7f).contains(&c) => {
                    out.push(char::from(c));
                    self.pos += 1;
                }
                Some(c) => return Err(format!("bad string byte {c:#x}")),
            }
        }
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

// Exact binary reasoning. The goldens carry `f32` inputs as bit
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
    let (mant, exp2) = if exp == 0 {
        (i128::from(frac), -126 - 23)
    } else {
        (i128::from(0x80_0000 | frac), (exp as i32) - 127 - 23)
    };
    let mant = if bits >> 31 == 1 { -mant } else { mant };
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

/// Read one `{"num","den"}` exact-rational model output.
fn get_rat(lean: &BTreeMap<String, Json>) -> Result<(i128, i128), String> {
    let num = parse_dec(as_str(get(lean, "num")?, "lean.num")?, "lean.num")?;
    let den = parse_dec(as_str(get(lean, "den")?, "lean.den")?, "lean.den")?;
    if den <= 0 {
        return Err(format!("non-positive lean denominator {den}"));
    }
    Ok((num, den))
}

/// A verified float input: the `f32` for the real fn plus the exact
/// rational both exact paths consume.
struct FloatInput {
    value: f32,
    num: i128,
    den: i128,
}

/// Read one `{"bits","num","den","label"}` float input: rebuild the
/// float from bits, cross-check the exact value, and re-parse the
/// label. All three must agree.
fn get_f32(obj: &BTreeMap<String, Json>, key: &str, id: u32) -> Result<FloatInput, String> {
    let inner = as_obj(get(obj, key)?, key)?;
    let bits = as_u32(get(inner, "bits")?, &format!("{key}.bits"))?;
    let num = parse_dec(
        as_str(get(inner, "num")?, &format!("{key}.num"))?,
        &format!("{key}.num"),
    )?;
    let den = parse_dec(
        as_str(get(inner, "den")?, &format!("{key}.den"))?,
        &format!("{key}.den"),
    )?;
    let label = as_str(get(inner, "label")?, &format!("{key}.label"))?;
    let (mant, exp2) = f32_parts(bits)?;
    check_parts_eq(num, den, mant, exp2).map_err(|err| format!("id {id}: {key}: {err}"))?;
    match label.parse::<f32>() {
        Ok(v) if v.to_bits() == bits => Ok(FloatInput { value: v, num, den }),
        Ok(v) => Err(format!(
            "id {id}: {key}: label '{label}' parses to {:#x}, not {bits:#x}",
            v.to_bits()
        )),
        Err(err) => Err(format!(
            "id {id}: {key}: label '{label}' does not parse: {err}"
        )),
    }
}

// Roll-forcing RNG: the golden roll is the `irand(0, 99)` draw, so
// rolls are explicit inputs, never live-map state.

struct FixedRoll {
    roll: i32,
}

impl SpellRng for FixedRoll {
    fn irand(&mut self, min: i32, max: i32) -> i32 {
        debug_assert!(
            (min..=max).contains(&self.roll),
            "golden roll {} outside [{min}, {max}]",
            self.roll
        );
        self.roll
    }

    fn frand01(&mut self) -> f32 {
        // The outcome path draws `irand` only; a `frand01` draw means
        // the Rust code changed shape under this test.
        unreachable!("resist outcome path draws no frand01")
    }
}

// Exact CBT-9 transcription. An independent exact-arithmetic mirror
// of `resist_multiplier_outcome` (`spells.rs:587-621`): the table,
// the tenth rule, row selection, interpolation, and bucketing, all
// in checked `i128`. Validated against the Lean echoes on every
// vector (two independent transcriptions must agree) before the
// real `f32` fn is compared.

/// CBT-9 table transcription (`spells.rs:547-580`):
/// `(r100, r75, r50, r25, r0, chance)`.
const RESIST_VALUES: [[i128; 6]; 31] = [
    [0, 0, 0, 0, 100, 0],
    [0, 0, 2, 6, 92, 3],
    [0, 1, 4, 12, 84, 5],
    [0, 1, 5, 18, 76, 8],
    [0, 1, 7, 23, 69, 10],
    [0, 2, 9, 28, 61, 13],
    [0, 2, 11, 33, 54, 15],
    [0, 2, 13, 37, 37, 18],
    [0, 3, 15, 41, 41, 20],
    [1, 3, 17, 46, 36, 23],
    [1, 4, 19, 47, 29, 25],
    [1, 5, 21, 48, 24, 28],
    [1, 6, 24, 49, 20, 30],
    [1, 8, 28, 47, 17, 33],
    [1, 9, 33, 43, 14, 35],
    [1, 11, 37, 39, 12, 38],
    [1, 13, 41, 35, 10, 40],
    [1, 16, 45, 30, 8, 43],
    [1, 18, 48, 26, 7, 45],
    [2, 20, 48, 24, 6, 48],
    [4, 23, 48, 21, 4, 50],
    [5, 25, 47, 19, 3, 53],
    [7, 28, 45, 17, 2, 55],
    [9, 31, 43, 16, 2, 58],
    [11, 34, 40, 14, 1, 60],
    [13, 37, 37, 12, 1, 62],
    [15, 41, 33, 10, 1, 65],
    [18, 44, 29, 8, 1, 68],
    [20, 48, 25, 7, 1, 70],
    [23, 51, 20, 5, 1, 73],
    [25, 55, 16, 3, 1, 75],
];

/// `DoT` ids exempt from the one-tenth rule (`spells.rs:596`).
fn is_dot_exempt(spell_id: u32) -> bool {
    matches!(spell_id, 23461 | 24818 | 25812 | 28531)
}

/// Exact outcome: signed bucket as quarters (`value = quarters/4`),
/// the selected row index, and whether the roll lands strictly
/// inside a positive `r100` bucket (the fold arm).
struct ExactOutcome {
    quarters: i128,
    idx: usize,
    fold_hit: bool,
}

/// Exact CBT-9 outcome for the chance `cnum/cden` (`cden > 0`), the
/// `DoT` flag, the spell id, and the roll. `None` on `i128` overflow
/// (fails loudly at the call site; golden values never trigger it:
/// numerators stay below `2^31` and denominators below `2^30`, so
/// every cross-product below stays below `2^45`).
fn exact_outcome(
    cnum: i128,
    cden: i128,
    is_dot: bool,
    spell_id: u32,
    roll: u32,
) -> Option<ExactOutcome> {
    let neg = cnum < 0;
    let mag = cnum.checked_abs()?;
    let pnum = mag.checked_mul(100)?;
    let mut pden = cden;
    if is_dot && !is_dot_exempt(spell_id) {
        pden = pden.checked_mul(10)?;
    }
    // Row selection mirrors the Rust loop exactly: first `i` in
    // `1..=30` with `row[5] >= pct`, else 30.
    let mut idx: usize = 30;
    for (i, row) in RESIST_VALUES.iter().enumerate().skip(1) {
        if row[5].checked_mul(pden)? >= pnum {
            idx = i;
            break;
        }
    }
    let prev = RESIST_VALUES[idx - 1];
    let next = RESIST_VALUES[idx];
    // Breakpoints strictly increase, so the interpolation divisor
    // is positive; anything else fails loudly.
    let dbp = next[5].checked_sub(prev[5])?;
    if dbp <= 0 {
        return None;
    }
    // `t = pct - prev_bp >= 0` over the common denominator `pden`:
    // row `idx - 1` failed selection (or is row 0 with bp 0).
    let t = pnum.checked_sub(prev[5].checked_mul(pden)?)?;
    if t < 0 {
        return None;
    }
    let scale = dbp.checked_mul(pden)?;
    // `roll < base + delta * t / scale`, cross-multiplied over the
    // positive `scale`. Sound for every sign of `(roll - base)` and
    // `delta` (extrapolation past row 30 drives sums negative).
    let below = |base: i128, delta: i128| -> Option<bool> {
        let lhs = i128::from(roll).checked_sub(base)?.checked_mul(scale)?;
        let rhs = delta.checked_mul(t)?;
        Some(lhs < rhs)
    };
    let prev75 = prev[0].checked_add(prev[1])?;
    let next75 = next[0].checked_add(next[1])?;
    let prev50 = prev75.checked_add(prev[2])?;
    let next50 = next75.checked_add(next[2])?;
    let prev25 = prev50.checked_add(prev[3])?;
    let next25 = next50.checked_add(next[3])?;
    let magnitude = if below(prev75, next75.checked_sub(prev75)?)? {
        3
    } else if below(prev50, next50.checked_sub(prev50)?)? {
        2
    } else {
        i128::from(below(prev25, next25.checked_sub(prev25)?)?)
    };
    let quarters = if neg { -magnitude } else { magnitude };
    // Fold arm: the `r100` bucket is positive and the roll lands
    // strictly inside it (Rust folds it into the 75 bucket).
    let r100_pos = prev[0]
        .checked_mul(scale)?
        .checked_add(next[0].checked_sub(prev[0])?.checked_mul(t)?)?
        > 0;
    let r100_delta = next[0].checked_sub(prev[0])?;
    let fold_hit = r100_pos && below(prev[0], r100_delta)?;
    Some(ExactOutcome {
        quarters,
        idx,
        fold_hit,
    })
}

/// Exact quarters to the `f32` the real fn must return (all eight
/// outcomes are exactly representable).
fn quarters_to_f32(quarters: i128) -> Option<f32> {
    match quarters {
        3 => Some(0.75),
        2 => Some(0.5),
        1 => Some(0.25),
        0 => Some(0.0),
        -1 => Some(-0.25),
        -2 => Some(-0.5),
        -3 => Some(-0.75),
        _ => None,
    }
}

// Exact CBT-8 transcription. An `f64` mirror of
// `spell_resist_chance` (`damage.rs:2216-2245`) over the DRV
// extraction inputs, validated against the Lean echo on every
// vector within `MIRROR_TOL`.

/// `f64` mirror of the resist chance. All inputs are small integers
/// (exact in `f64`); the innate `trunc` is safe because its exact
/// argument is a `/63` rational at least `1/63` from any nonzero
/// integer it does not equal, and exactly integral cases round-trip
/// exactly.
#[allow(clippy::cast_precision_loss)]
fn mirror_chance(
    field: i32,
    aura22: i32,
    // Retained extraction input (mirrors the Lean `_victimLevel`):
    // the divisor no longer consults it (EXC-DRV-4 closed).
    _victim_lvl: u32,
    caster_lvl: u32,
    innate: bool,
    victim_player: bool,
    level_diff: i32,
) -> f64 {
    // Patch-1.9 floor (`Unit.cpp:8029-8030`, `clamp_resistance_read`):
    // a negative raw sum reads 0 unless the field itself is negative
    // (innate vulnerability passes through; NOT a naive `max(0)`).
    let raw = i64::from(field) + i64::from(aura22);
    let clamped: i64 = if raw < 0 && field >= 0 { 0 } else { raw };
    let base = clamped as f64;
    // Penetration is 0 on the derived path (no pen input;
    // EXC-CBT-6 closed on the CBT-8 side, DRV extraction still
    // fixes 0); the zeroing test is dead in DRV (`c0 == base`)
    // and kept here for fidelity.
    let c0 = base;
    let c1 = if c0 < 0.0 && base >= 0.0 { 0.0 } else { c0 };
    if c1 < 0.0 {
        let skill = (u64::from(caster_lvl) * 5).max(100) as f64;
        return (c1 / skill).max(-0.75);
    }
    let caster1 = f64::from(caster_lvl.max(1));
    let mut c2 = c1;
    if innate && !victim_player {
        let term = (8.0 * f64::from(level_diff) * caster1 / 63.0).trunc();
        c2 += term;
    }
    (c2 * 0.15 / caster1).clamp(0.0, 0.75)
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
    max_mirror: f64,
    max_mirror_id: u32,
}

impl Ctx {
    fn fail(&mut self, msg: String) {
        self.fails.push(msg);
    }

    fn hit(&mut self, branch: &'static str) {
        *self.cov.entry(branch).or_insert(0) += 1;
    }
}

/// `num/den` as `f64` for tolerance-tier comparisons. The conversion
/// noise is ~1e-16 relative, far below every gate here.
#[allow(clippy::cast_precision_loss)]
fn f64_of_rat(num: i128, den: i128) -> f64 {
    (num as f64) / (den as f64)
}

/// Exact `num/den == p/q` (`den > 0`, `q > 0`). `None` on overflow.
fn rat_eq(num: i128, den: i128, p: i128, q: i128) -> Option<bool> {
    Some(num.checked_mul(q)? == p.checked_mul(den)?)
}

#[allow(clippy::too_many_lines)]
fn check_chance(
    ctx: &mut Ctx,
    id: u32,
    inputs: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) {
    macro_rules! req_i32 {
        ($key:expr) => {
            match get(inputs, $key).and_then(|v| as_int(v, $key)) {
                Ok(v) => match i32::try_from(v) {
                    Ok(n) => n,
                    Err(_) => {
                        return ctx.fail(format!(
                            "resist_chance id {id}: {} out of i32 range: {v}",
                            $key
                        ));
                    }
                },
                Err(err) => return ctx.fail(format!("resist_chance id {id}: {err}")),
            }
        };
    }
    macro_rules! req_u32 {
        ($key:expr) => {
            match get(inputs, $key).and_then(|v| as_u32(v, $key)) {
                Ok(v) => v,
                Err(err) => return ctx.fail(format!("resist_chance id {id}: {err}")),
            }
        };
    }
    let field = req_i32!("field");
    let aura22 = req_i32!("aura22");
    let victim_lvl = req_u32!("victim_lvl");
    let caster_lvl = req_u32!("caster_lvl");
    let innate = match get(inputs, "innate").and_then(|v| as_bool(v, "innate")) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("resist_chance id {id}: {err}")),
    };
    let victim_player = match get(inputs, "victim_player").and_then(|v| as_bool(v, "victim_player"))
    {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("resist_chance id {id}: {err}")),
    };
    let level_diff = req_i32!("level_diff");
    let (num, den) = match get_rat(lean) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("resist_chance id {id}: {err}")),
    };
    if victim_lvl > 255 || caster_lvl > 255 {
        return ctx.fail(format!(
            "resist_chance id {id}: levels {victim_lvl}/{caster_lvl} outside the u8 level space"
        ));
    }
    // Extraction-wiring consistency, exact integers: the golden's
    // derived inputs must match its provenance.
    if i64::from(level_diff) != i64::from(victim_lvl) - i64::from(caster_lvl) {
        return ctx.fail(format!(
            "resist_chance id {id}: level_diff {level_diff} is not victim - caster"
        ));
    }
    let read = i64::from(field) + i64::from(aura22);
    // Coverage on exact integers and the Lean echo.
    if read < 0 {
        ctx.hit("ch.read.neg");
        match rat_eq(num, den, -3, 4) {
            Some(true) => ctx.hit("ch.vuln.floor"),
            Some(false) => ctx.hit("ch.vuln.slope"),
            None => {
                ctx.fail(format!(
                    "resist_chance id {id}: exact floor check out of range"
                ));
            }
        }
        if u64::from(caster_lvl) * 5 < 100 {
            ctx.hit("ch.skill.bind");
        } else {
            ctx.hit("ch.skill.loose");
        }
    } else {
        ctx.hit("ch.read.nonneg");
        ctx.hit("ch.vuln.none");
        if num == 0 {
            ctx.hit("ch.clamp.zero");
        } else {
            match rat_eq(num, den, 3, 4) {
                Some(true) => ctx.hit("ch.clamp.hi"),
                Some(false) => ctx.hit("ch.clamp.mid"),
                None => {
                    ctx.fail(format!(
                        "resist_chance id {id}: exact cap check out of range"
                    ));
                }
            }
        }
    }
    if caster_lvl == 0 {
        ctx.hit("ch.caster.max1");
    } else {
        ctx.hit("ch.caster.direct");
    }
    if innate && !victim_player {
        ctx.hit("ch.innate.on");
    } else if !innate {
        ctx.hit("ch.innate.off.flag");
    } else {
        ctx.hit("ch.innate.off.player");
    }
    match victim_lvl.cmp(&caster_lvl) {
        Ordering::Less => ctx.hit("ch.gap.low"),
        Ordering::Equal => ctx.hit("ch.gap.equal"),
        Ordering::Greater => ctx.hit("ch.gap.high"),
    }
    let mirror = mirror_chance(
        field,
        aura22,
        victim_lvl,
        caster_lvl,
        innate,
        victim_player,
        level_diff,
    );
    let exact = f64_of_rat(num, den);
    let err = (mirror - exact).abs() / exact.abs().max(1.0);
    if err > ctx.max_mirror {
        ctx.max_mirror = err;
        ctx.max_mirror_id = id;
    }
    if err > MIRROR_TOL {
        ctx.fail(format!(
            "resist_chance id {id}: mirror drift {err:.3e} exceeds {MIRROR_TOL:.0e} \
             (lean {num}/{den}, mirror {mirror})"
        ));
    }
}

/// One roll through the three-way check: exact recomputation,
/// Lean echo, real fn. Returns the exact outcome and the Rust output
/// on success.
#[allow(clippy::float_cmp, clippy::too_many_arguments)]
fn check_roll(
    ctx: &mut Ctx,
    fname: &str,
    id: u32,
    cnum: i128,
    cden: i128,
    chance_f32: f32,
    is_dot: bool,
    spell_id: u32,
    roll: u32,
    lean_quarters: Option<(i128, i128)>,
) -> Option<(ExactOutcome, f32)> {
    let Some(exact) = exact_outcome(cnum, cden, is_dot, spell_id, roll) else {
        ctx.fail(format!("{fname} id {id}: exact recomputation out of range"));
        return None;
    };
    if let Some((num, den)) = lean_quarters {
        match rat_eq(num, den, exact.quarters, 4) {
            Some(true) => {}
            Some(false) => {
                ctx.fail(format!(
                    "{fname} id {id}: lean {num}/{den} is not the exact bucket {}/4 \
                     (model/transcription disagreement, not a knife-edge)",
                    exact.quarters
                ));
                return None;
            }
            None => {
                ctx.fail(format!("{fname} id {id}: exact lean check out of range"));
                return None;
            }
        }
    }
    let Some(expected) = quarters_to_f32(exact.quarters) else {
        ctx.fail(format!(
            "{fname} id {id}: exact bucket {} out of range",
            exact.quarters
        ));
        return None;
    };
    let roll_i32 = match i32::try_from(roll) {
        Ok(r) if r <= 99 => r,
        _ => {
            ctx.fail(format!("{fname} id {id}: roll {roll} outside 0..99"));
            return None;
        }
    };
    let rust = resist_multiplier_outcome(
        chance_f32,
        is_dot,
        spell_id,
        &mut FixedRoll { roll: roll_i32 },
    );
    if rust != expected {
        ctx.fail(format!(
            "{fname} id {id}: RESIST-KNIFE roll {roll}: rust {rust} is not the exact bucket \
             {}/4 (f32 interp/tenth noise flipped the bucket; replace the vector)",
            exact.quarters
        ));
        return None;
    }
    Some((exact, rust))
}

#[allow(clippy::float_cmp)]
fn check_outcome(
    ctx: &mut Ctx,
    id: u32,
    inputs: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) {
    let chance = match get_f32(inputs, "chance", id) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("resist_outcome id {id}: {err}")),
    };
    let is_dot = match get(inputs, "is_dot").and_then(|v| as_bool(v, "is_dot")) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("resist_outcome id {id}: {err}")),
    };
    let spell_id = match get(inputs, "spell_id").and_then(|v| as_u32(v, "spell_id")) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("resist_outcome id {id}: {err}")),
    };
    let roll = match get(inputs, "roll").and_then(|v| as_u32(v, "roll")) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("resist_outcome id {id}: {err}")),
    };
    let (num, den) = match get_rat(lean) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("resist_outcome id {id}: {err}")),
    };
    let Some((exact, rust)) = check_roll(
        ctx,
        "resist_outcome",
        id,
        chance.num,
        chance.den,
        chance.value,
        is_dot,
        spell_id,
        roll,
        Some((num, den)),
    ) else {
        return;
    };
    if chance.num < 0 {
        ctx.hit("out.sign.neg");
    } else {
        ctx.hit("out.sign.nonneg");
    }
    if is_dot && !is_dot_exempt(spell_id) {
        ctx.hit("out.dot.tenth");
    } else if is_dot {
        ctx.hit("out.dot.exempt");
    } else {
        ctx.hit("out.dot.direct");
    }
    if !is_dot && spell_id != 0 {
        ctx.hit("out.id.irrelevant");
    }
    match exact.idx {
        1 => ctx.hit("out.idx.first"),
        30 => ctx.hit("out.idx.last"),
        _ => ctx.hit("out.idx.mid"),
    }
    if exact.fold_hit {
        ctx.hit("out.fold.hit");
    }
    // Bucket arms on the Rust output.
    if rust.abs() == 0.75 {
        ctx.hit("out.bucket.75");
    } else if rust.abs() == 0.5 {
        ctx.hit("out.bucket.50");
    } else if rust.abs() == 0.25 {
        ctx.hit("out.bucket.25");
    } else if rust == 0.0 {
        ctx.hit("out.bucket.0");
    }
}

/// Fold all 100 rolls: exact quarter-sum plus the real `f32` sum,
/// every roll through the three-way knife screen (no Lean echo per
/// roll on fold vectors; the sums validate below).
#[allow(clippy::float_cmp, clippy::too_many_arguments)]
fn fold_rolls(
    ctx: &mut Ctx,
    fname: &str,
    id: u32,
    cnum: i128,
    cden: i128,
    chance_f32: f32,
    is_dot: bool,
    spell_id: u32,
) -> Option<(i128, f32)> {
    let mut total: i128 = 0;
    let mut sum: f32 = 0.0;
    for roll in 0..100 {
        let (exact, rust) = check_roll(
            ctx, fname, id, cnum, cden, chance_f32, is_dot, spell_id, roll, None,
        )?;
        total += exact.quarters;
        sum += rust;
    }
    // The `f32` sum is exact: every partial sum is a quarter-multiple
    // below 2^24 in magnitude, so each correctly-rounded addition is
    // exact. Asserted, not assumed.
    #[allow(clippy::cast_precision_loss)]
    let expected_sum = (total as f32) / 4.0;
    if sum != expected_sum {
        ctx.fail(format!(
            "{fname} id {id}: f32 fold sum {sum} is not the exact {expected_sum}"
        ));
        return None;
    }
    Some((total, sum))
}

#[allow(clippy::cast_precision_loss)]
fn check_expectation(
    ctx: &mut Ctx,
    id: u32,
    inputs: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) {
    let chance = match get_f32(inputs, "chance", id) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("resist_expectation id {id}: {err}")),
    };
    let is_dot = match get(inputs, "is_dot").and_then(|v| as_bool(v, "is_dot")) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("resist_expectation id {id}: {err}")),
    };
    let spell_id = match get(inputs, "spell_id").and_then(|v| as_u32(v, "spell_id")) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("resist_expectation id {id}: {err}")),
    };
    let (num, den) = match get_rat(lean) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("resist_expectation id {id}: {err}")),
    };
    let Some((total, sum)) = fold_rolls(
        ctx,
        "resist_expectation",
        id,
        chance.num,
        chance.den,
        chance.value,
        is_dot,
        spell_id,
    ) else {
        return;
    };
    // Lean E must equal the exact roll-sum `total/400` exactly.
    match rat_eq(num, den, total, 400) {
        Some(true) => {}
        Some(false) => {
            return ctx.fail(format!(
                "resist_expectation id {id}: lean {num}/{den} is not the exact sum {total}/400"
            ));
        }
        None => {
            return ctx.fail(format!(
                "resist_expectation id {id}: exact sum check out of range"
            ));
        }
    }
    if is_dot {
        ctx.hit("e.dot");
    } else {
        ctx.hit("e.direct");
    }
    match num.cmp(&0) {
        Ordering::Less => ctx.hit("e.neg"),
        Ordering::Equal => ctx.hit("e.zero"),
        Ordering::Greater => match rat_eq(num, den, 11, 16) {
            Some(true) => ctx.hit("e.cap"),
            Some(false) => ctx.hit("e.mid"),
            None => {
                ctx.fail(format!(
                    "resist_expectation id {id}: exact cap check out of range"
                ));
            }
        },
    }
    let rust_e = sum / 100.0;
    if total == 0 {
        if rust_e != 0.0 {
            ctx.fail(format!("resist_expectation id {id}: lean 0, rust {rust_e}"));
        }
        return;
    }
    let exact_e = (total as f64) / 400.0;
    let rel = (f64::from(rust_e) - exact_e).abs() / exact_e.abs();
    if rel > ctx.max_rel {
        ctx.max_rel = rel;
        ctx.max_rel_id = id;
    }
    if rel > REL_TOL {
        ctx.fail(format!(
            "resist_expectation id {id}: rel error {rel:.3e} exceeds {REL_TOL:.0e} \
             (exact {total}/400, rust {rust_e})"
        ));
    }
}

#[allow(clippy::cast_precision_loss, clippy::float_cmp)]
fn check_average(
    ctx: &mut Ctx,
    id: u32,
    inputs: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) {
    let dmg = match get_f32(inputs, "dmg", id) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("average_mitigated id {id}: {err}")),
    };
    let chance = match get_f32(inputs, "chance", id) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("average_mitigated id {id}: {err}")),
    };
    let is_dot = match get(inputs, "is_dot").and_then(|v| as_bool(v, "is_dot")) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("average_mitigated id {id}: {err}")),
    };
    let spell_id = match get(inputs, "spell_id").and_then(|v| as_u32(v, "spell_id")) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("average_mitigated id {id}: {err}")),
    };
    let (num, den) = match get_rat(lean) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("average_mitigated id {id}: {err}")),
    };
    let Some((total, sum)) = fold_rolls(
        ctx,
        "average_mitigated",
        id,
        chance.num,
        chance.den,
        chance.value,
        is_dot,
        spell_id,
    ) else {
        return;
    };
    // Lean average must equal the exact product
    // `dmg * (400 - total)/400` exactly:
    // `num/den == dnum/dden * (400-total)/400`.
    let factor = 400 - total;
    let left = num.checked_mul(dmg.den).and_then(|v| v.checked_mul(400));
    let right = den.checked_mul(dmg.num).and_then(|v| v.checked_mul(factor));
    match (left, right) {
        (Some(l), Some(r)) if l == r => {}
        (Some(_), Some(_)) => {
            return ctx.fail(format!(
                "average_mitigated id {id}: lean {num}/{den} is not the exact product \
                 {}/{} * {factor}/400",
                dmg.num, dmg.den
            ));
        }
        _ => {
            return ctx.fail(format!(
                "average_mitigated id {id}: exact product check out of range"
            ));
        }
    }
    if dmg.den == 1 {
        ctx.hit("avg.shape.int");
    } else {
        ctx.hit("avg.shape.frac");
    }
    match chance.num.cmp(&0) {
        Ordering::Less => ctx.hit("avg.dir.amplify"),
        Ordering::Equal => ctx.hit("avg.dir.identity"),
        Ordering::Greater => ctx.hit("avg.dir.reduce"),
    }
    if dmg.num < 0 {
        ctx.hit("avg.dmg.neg");
    }
    let rust = dmg.value * (1.0 - sum / 100.0);
    if dmg.num == 0 {
        if rust != 0.0 {
            ctx.fail(format!("average_mitigated id {id}: lean 0, rust {rust}"));
        }
        return;
    }
    let exact_avg = (dmg.num as f64) / (dmg.den as f64) * (factor as f64) / 400.0;
    let rel = (f64::from(rust) - exact_avg).abs() / exact_avg.abs();
    if rel > ctx.max_rel {
        ctx.max_rel = rel;
        ctx.max_rel_id = id;
    }
    if rel > REL_TOL {
        ctx.fail(format!(
            "average_mitigated id {id}: rel error {rel:.3e} exceeds {REL_TOL:.0e} \
             (lean {num}/{den}, rust {rust})"
        ));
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
        if side == "spells" {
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
        "resist_chance" => check_chance(ctx, id, inputs, lean),
        "resist_outcome" => check_outcome(ctx, id, inputs, lean),
        "resist_expectation" => check_expectation(ctx, id, inputs, lean),
        "average_mitigated" => check_average(ctx, id, inputs, lean),
        other => ctx.fail(format!("id {id}: unknown map fn '{other}'")),
    }
}

/// Audited branch inventory: (id, source pin). Predicates live in
/// the `check_*` fns. Excluded as infeasible: the CBT-8
/// penetration-zeroing arm (penetration is `0` by EXC-CBT-6
/// reference, so `c0 == base` and the test is dead).
const BRANCHES: &[(&str, &str)] = &[
    ("ch.read.neg", "read < 0, vuln arm (D:2225)"),
    ("ch.read.nonneg", "read >= 0, positive arm (D:2225)"),
    ("ch.vuln.slope", "vuln above floor (D:2230-2231)"),
    ("ch.vuln.floor", "vuln at -3/4 (D:2231)"),
    ("ch.vuln.none", "no vuln (D:2225)"),
    ("ch.caster.max1", "caster max(1) binds (D:2235)"),
    ("ch.caster.direct", "caster >= 1 (D:2235)"),
    ("ch.innate.on", "innate term applies (D:2236-2242)"),
    ("ch.innate.off.flag", "innate flag off (D:2236)"),
    ("ch.innate.off.player", "victim player (D:2236)"),
    ("ch.skill.bind", "skill max(.,100) binds (D:2230)"),
    ("ch.skill.loose", "skill >= 100 (D:2230)"),
    ("ch.clamp.hi", "chance = 3/4 (D:2245)"),
    ("ch.clamp.zero", "chance = 0 (D:2245)"),
    ("ch.clamp.mid", "chance interior (D:2245)"),
    ("ch.gap.low", "victim < caster"),
    ("ch.gap.equal", "victim = caster"),
    ("ch.gap.high", "victim > caster"),
    ("out.sign.neg", "negative chance (S:592)"),
    ("out.sign.nonneg", "nonneg chance (S:592)"),
    ("out.dot.tenth", "DoT tenth rule (S:595-597)"),
    ("out.dot.exempt", "DoT-exempt id (S:596)"),
    ("out.dot.direct", "direct spell (S:595)"),
    ("out.id.irrelevant", "id ignored off-DoT (S:595)"),
    ("out.idx.first", "first row (S:599-604)"),
    ("out.idx.last", "last row (S:599-604)"),
    ("out.idx.mid", "interior row (S:599-604)"),
    ("out.fold.hit", "r100 folds into 75 (S:613-614)"),
    ("out.bucket.75", "resist 3/4 (S:613-614)"),
    ("out.bucket.50", "resist 1/2 (S:615-616)"),
    ("out.bucket.25", "resist 1/4 (S:617-618)"),
    ("out.bucket.0", "no resist (S:619-620)"),
    ("e.dot", "E over DoT outcomes"),
    ("e.direct", "E over direct outcomes"),
    ("e.neg", "E < 0 (vuln)"),
    ("e.zero", "E = 0"),
    ("e.cap", "E = 11/16 at cap"),
    ("e.mid", "E interior positive"),
    ("avg.shape.int", "integer damage"),
    ("avg.shape.frac", "fractional damage"),
    ("avg.dir.amplify", "E < 0 amplifies"),
    ("avg.dir.identity", "E = 0 identity"),
    ("avg.dir.reduce", "E > 0 reduces"),
    ("avg.dmg.neg", "negative damage"),
];

fn print_report(ctx: &Ctx, count: u32, skipped: u32) {
    println!("vectors: {count} map, {skipped} spells skipped");
    for (fname, n) in &ctx.per_fn {
        println!("  {fname}: {n}");
    }
    println!(
        "max rel error on folded fns: {:.3e} at id {}",
        ctx.max_rel, ctx.max_rel_id
    );
    println!(
        "max mirror drift on chance fns: {:.3e} at id {}",
        ctx.max_mirror, ctx.max_mirror_id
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
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../lean/goldens/derived.jsonl")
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
    match Command::new(&bin).arg("derived").output() {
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
fn lean_derived_goldens_match_map() {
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
    let mut side_count: u32 = 0;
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
                    side_count += 1;
                }
                check_vector(&mut ctx, id, &val);
            }
            Err(err) => ctx.fail(format!("line {id}: {err}")),
        }
    }
    if side_count != EXPECTED_MAP_VECTORS {
        ctx.fail(format!(
            "expected {EXPECTED_MAP_VECTORS} map vectors, got {side_count}"
        ));
    }
    if count != EXPECTED_TOTAL_VECTORS {
        ctx.fail(format!(
            "expected {EXPECTED_TOTAL_VECTORS} total vectors, got {count}"
        ));
    }
    print_report(&ctx, side_count, count - side_count);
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
