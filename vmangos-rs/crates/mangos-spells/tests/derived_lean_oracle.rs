//! Differential test: Lean derived-stats mitigation goldens (`side = spells`) vs the real fn.
//!
//! Lean pilot derived-stats seam, slice JEF-446. The Lean oracle
//! (`lean/AzerothSpec/DerivedGen.lean`, driven as `lake exe oracle
//! derived`) emits one JSON object per line pinning a mitigation input
//! to the model's output; this test replays every `side = spells`
//! vector through the real `armor_reduced_damage` and diffs (`side =
//! map` lines belong to `mangos-map/src/derived_oracle_tests.rs`).
//! Production Rust is untouched: this file plus `lean/` is the whole
//! spells-side slice, and the oracle is driven exe-over-pipes/JSON
//! only (no `@[extern]` FFI anywhere on this path).
//!
//! Comparison rules for `armor_reduced`:
//!
//! * Damage inputs travel as bits + exact value + label; the test
//!   rebuilds the float from bits, cross-checks the exact value by
//!   integer reconstruction, and re-parses the label (a wrong
//!   constant fails loudly, never silently). Non-finite bits are
//!   rejected outright.
//! * Armor and penetration inputs are raw integers asserted
//!   `f32`-exact by round-trip (every golden value is far below
//!   `2^24`).
//! * The real output compares with relative tolerance `2e-6` (the
//!   XP precedent bound; the chain holds ~8 `f32` ops whose
//!   worst-case rounding stays an order of magnitude below the
//!   gate). Outputs are `>= 1` by the min-1 rule on both sides.
//!
//! Branch coverage: every feasible branch of `armor_reduced_damage`
//! (`entry.rs:734-746`) is inventoried with its source pin and must
//! be hit by at least one golden vector (gate: `>= 95%` of
//! feasible). Excluded as infeasible: the clamp low arm (`tmp >= 0`
//! always).
//!
//! Layout: `AZEROTH_GOLDENS` overrides the golden file (default:
//! `lean/goldens/derived.jsonl` beside the workspace root, located
//! via `CARGO_MANIFEST_DIR`). When the oracle binary is present
//! (`AZEROTH_ORACLE_BIN`, default
//! `lean/.lake/build/bin/oracle`) the test additionally re-emits
//! fresh vectors over pipes and requires byte-identical output
//! (emitter stability); otherwise that leg is skipped with a
//! warning unless `AZEROTH_ORACLE_REQUIRED=1`, in which case
//! absence fails (that is the gate DRT mode).

use mangos_spells::armor_reduced_damage;
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;

/// Expected `side = spells` vector count. Bump together with the generator.
const EXPECTED_SPELLS_VECTORS: u32 = 51;

/// Expected total golden lines (both sides). Pins the checked-in file
/// against truncation/hand-edits when the emitter is absent.
const EXPECTED_TOTAL_VECTORS: u32 = 278;

/// Relative tolerance for the `f32`-returning function (see module
/// docs for the rounding-count justification).
const REL_TOL: f64 = 2e-6;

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
    /// Booleans appear only on `side = map` lines, which this test
    /// parses (for the id-sequential and total-count legs) and skips.
    #[allow(dead_code)]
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

/// Read one `{"bits","num","den","label"}` float input: rebuild the
/// float from bits, cross-check the exact value, and re-parse the
/// label. All three must agree.
fn get_f32(obj: &BTreeMap<String, Json>, key: &str, id: u32) -> Result<f32, String> {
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
        Ok(v) if v.to_bits() == bits => Ok(v),
        Ok(v) => Err(format!(
            "id {id}: {key}: label '{label}' parses to {:#x}, not {bits:#x}",
            v.to_bits()
        )),
        Err(err) => Err(format!(
            "id {id}: {key}: label '{label}' does not parse: {err}"
        )),
    }
}

/// Assert a raw-integer golden is `f32`-exact by round-trip (sound
/// for integers: any rounding changes the round-trip).
#[allow(clippy::cast_precision_loss)]
fn assert_i32_f32_exact(v: i128, what: &str) -> Result<i32, String> {
    let narrow = i32::try_from(v).map_err(|_| format!("{what} out of i32 range: {v}"))?;
    let f = narrow as f32;
    if i128::from(f as i32) == v {
        Ok(narrow)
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
}

impl Ctx {
    fn fail(&mut self, msg: String) {
        self.fails.push(msg);
    }

    fn hit(&mut self, branch: &'static str) {
        *self.cov.entry(branch).or_insert(0) += 1;
    }
}

/// Tolerance-tier check for the `f32`-returning function. The
/// quotient goes through `f64`; the conversion noise is ~1e-16
/// relative, far below `REL_TOL`. Outputs are `>= 1` by the min-1
/// rule on both sides, so no zero arm exists.
#[allow(clippy::cast_precision_loss)]
fn check_rat_close(ctx: &mut Ctx, id: u32, rust: f32, num: i128, den: i128) {
    let lean = (num as f64) / (den as f64);
    let val = f64::from(rust);
    let rel = (val - lean).abs() / lean.abs();
    if rel > ctx.max_rel {
        ctx.max_rel = rel;
        ctx.max_rel_id = id;
    }
    if rel > REL_TOL {
        ctx.fail(format!(
            "armor_reduced id {id}: rel error {rel:.3e} exceeds {REL_TOL:.0e} \
             (lean {num}/{den}, rust {rust})"
        ));
    }
}

#[allow(clippy::float_cmp)]
fn check_armor(
    ctx: &mut Ctx,
    id: u32,
    inputs: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) {
    let dmg = match get_f32(inputs, "dmg", id) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("armor_reduced id {id}: {err}")),
    };
    let armor_raw = match get(inputs, "armor").and_then(|v| as_int(v, "armor")) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("armor_reduced id {id}: {err}")),
    };
    let armor = match assert_i32_f32_exact(armor_raw, "armor") {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("armor_reduced id {id}: {err}")),
    };
    let pen_raw = match get(inputs, "pen").and_then(|v| as_int(v, "pen")) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("armor_reduced id {id}: {err}")),
    };
    let pen = match assert_i32_f32_exact(pen_raw, "pen") {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("armor_reduced id {id}: {err}")),
    };
    let level = match get(inputs, "level").and_then(|v| as_u32(v, "level")) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("armor_reduced id {id}: {err}")),
    };
    let (num, den) = match get_rat(lean) {
        Ok(v) => v,
        Err(err) => return ctx.fail(format!("armor_reduced id {id}: {err}")),
    };
    // Coverage on exact integers (classification only; verification
    // is the tolerance check below). Floor/clamp/cap classify on the
    // EFFECTIVE armor (`armor + pen`), which is what the formula
    // floors and caps. The cap boundary is the proven
    // `armorFraction_eq_cap_iff`: exact raw hits `3/4` exactly at
    // `effective = 255 * level + 1200`, and `f32` agrees away from
    // the boundary by far more than the ±1000 margins here.
    let effective = armor_raw + pen_raw;
    if effective < 0 {
        ctx.hit("armor.floor.neg");
    } else {
        ctx.hit("armor.floor.nonneg");
    }
    match pen_raw.cmp(&0) {
        Ordering::Less => ctx.hit("armor.pen.neg"),
        Ordering::Equal => ctx.hit("armor.pen.zero"),
        Ordering::Greater => ctx.hit("armor.pen.pos"),
    }
    if level == 0 {
        ctx.hit("armor.level.zero");
    } else {
        ctx.hit("armor.level.pos");
    }
    let cap: i128 = 255 * i128::from(level) + 1200;
    if effective >= cap + 1000 {
        ctx.hit("armor.clamp.hi");
    } else if effective <= cap - 1000 {
        ctx.hit("armor.clamp.mid");
    }
    if effective == cap - 1 {
        ctx.hit("armor.cap.below");
    } else if effective == cap {
        ctx.hit("armor.cap.exact");
    } else if effective == cap + 1 {
        ctx.hit("armor.cap.above");
    }
    let rust = armor_reduced_damage(dmg, armor, pen, level);
    if rust == 1.0 {
        ctx.hit("armor.min1.take");
    } else if rust > 1.0 {
        ctx.hit("armor.min1.keep");
    } else {
        ctx.fail(format!(
            "armor_reduced id {id}: rust output {rust} violates the min-1 rule"
        ));
        return;
    }
    check_rat_close(ctx, id, rust, num, den);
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
    if side != "spells" {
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
        "armor_reduced" => check_armor(ctx, id, inputs, lean),
        other => ctx.fail(format!("id {id}: unknown spells fn '{other}'")),
    }
}

/// Audited branch inventory: (id, source pin). Predicates live in
/// `check_armor`. Excluded as infeasible: the clamp low arm
/// (`tmp >= 0` always, `:743`).
const BRANCHES: &[(&str, &str)] = &[
    ("armor.floor.neg", "effective max 0, neg (:740)"),
    ("armor.floor.nonneg", "effective max 0, nonneg (:740)"),
    ("armor.pen.neg", "pen < 0 (EXC-DRV-1 fix)"),
    ("armor.pen.zero", "pen = 0 (identity)"),
    ("armor.pen.pos", "pen > 0 (increases)"),
    ("armor.level.zero", "level 0, denom 40 (:741)"),
    ("armor.level.pos", "level >= 1 (:741)"),
    ("armor.clamp.hi", "clamp takes 0.75 (:743)"),
    ("armor.clamp.mid", "clamp keeps raw (:743)"),
    ("armor.cap.below", "effective = cap-1 (P-DRV-27)"),
    ("armor.cap.exact", "effective = cap (P-DRV-27)"),
    ("armor.cap.above", "effective = cap+1 (P-DRV-27)"),
    ("armor.min1.take", "reduced <= 1 -> 1 (:745)"),
    ("armor.min1.keep", "reduced > 1 kept (:745)"),
];

fn print_report(ctx: &Ctx, count: u32, skipped: u32) {
    println!("vectors: {count} spells, {skipped} map skipped");
    for (fname, n) in &ctx.per_fn {
        println!("  {fname}: {n}");
    }
    println!(
        "max rel error on f32 fns: {:.3e} at id {}",
        ctx.max_rel, ctx.max_rel_id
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
fn lean_derived_goldens_match_rust() {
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
                if side == "spells" {
                    side_count += 1;
                }
                check_vector(&mut ctx, id, &val);
            }
            Err(err) => ctx.fail(format!("line {id}: {err}")),
        }
    }
    if side_count != EXPECTED_SPELLS_VECTORS {
        ctx.fail(format!(
            "expected {EXPECTED_SPELLS_VECTORS} spells vectors, got {side_count}"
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
