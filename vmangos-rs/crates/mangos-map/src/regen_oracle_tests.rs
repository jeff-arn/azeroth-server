//! Differential test: Lean regen goldens vs the real tick code.
//!
//! Lean pilot regen seam, slice JEF-461. The Lean oracle
//! (`lean/AzerothSpec/RegenGen.lean`, driven as `lake exe oracle
//! regen`) emits one JSON object per line pinning a regen input to
//! the model's output; this test replays every line through the
//! real code and diffs. The checked-in copy lives at
//! `lean/goldens/regen.jsonl`.
//!
//! A child module of `regen` (the derived precedent) so the private
//! tick fns diff directly; production Rust is otherwise untouched,
//! and the oracle is driven exe-over-pipes/JSON only (no `@[extern]`
//! FFI anywhere on this path).
//!
//! Replay rules, per golden `fn`:
//!
//! * `regen_step`: player tick traces. Each step carries the scripted
//!   `diff`, trace rates, and the full pre-state; the test sets only
//!   exogenous pre-state (alive, combat, class, spirit, stand, poly
//!   holders, effects, maxima, rates) plus full state at step 0, runs
//!   the real `update_player_regen`, and diffs the full post-state.
//!   Pools, timer, and the five-second pair must match exactly; the
//!   carry diffs within `REL_TOL`; the pre-truncation rationals are
//!   knife-screened (a value strictly between integer boundaries and
//!   within float-error distance of one fails loudly). Golden
//!   chaining (pre endo of step k+1 equals post of step k) is
//!   asserted separately, so continuity is diffed, never staged.
//! * `creature_step`: creature stub traces through the live
//!   `update_ai` (timer, pools), diffed exactly. The `called`
//!   routing echo is a wiring check against the fixture kind;
//!   behavior pins via frozen-vs-evolved post-state. The post
//!   combat flag is fenced, not diffed: the live combat loop owns
//!   it (victimless combat evades, outside the regen stub) while
//!   the model treats it as exogenous input.
//! * `spirit_hp` / `spirit_mp`: the real `UnitBase` table fns within
//!   `REL_TOL` (abs-or-relative: near the warrior zero-crossing the
//!   subtraction cancels, so pure relative error would be noise).
//! * `aura_sums`: the four real sum fns; presence/totals exact, the
//!   percent product within `REL_TOL`.
//! * `mana_pair`: the pair composition is inline in
//!   `regenerate_power` (no Rust fn), so the test diffs the Lean
//!   pair against a test-side `f64` mirror fed by the LIVE `f32`
//!   base/multiplier and the live integer sums within `REL_TOL`
//!   (the derived validated-mirror precedent). The mirror failing
//!   means the mirror or the model mistranscribed; formula-vs-Rust
//!   stays with the `power_step` mana vectors, never re-pinned here.
//! * `power_step` / `health_step` / `regen_all`: the real private
//!   fns on a fixture player; pools exact, carry within `REL_TOL`,
//!   pre-truncations knife-screened (health only below max with an
//!   open gate, rage only under both gates).
//! * `five_sec_arm` / `five_sec_tick` / `five_sec_read`: the real
//!   `UnitBase` fns, exact.
//! * `take_power`: live `cast_spell` executions on fresh maps (one
//!   cast per map: the GCD would deny a second). The golden cost is
//!   cross-checked against the mana actually paid, then the
//!   five-second fields must match exactly. Spell power costs arrive
//!   as extraction inputs (their computation belongs to the
//!   cast/gating seams); the cross-check fails loudly on drift.
//! * `poly`: the real `player_is_polymorphed` over crafted holders;
//!   golden rows are cross-checked against the installed store
//!   (present rows field-for-field, missing rows asserted absent).
//!
//! Knife-screen rule: a pre-truncation rational fails iff its
//! distance to the nearest integer is strictly between 0 and the
//! margin (`1e-6` scaled). Exact integers pass the screen and rely
//! on the exact pool diff plus a hand audit (every one in the
//! goldens is a trivially exact dyadic chain: `20 * rate`,
//! `max / 10` at small max, the always-on bonus, or literal 0).
//! The test reports the minimum screen distance for review.
//!
//! Named divergence pins (hit lists asserted non-empty at the end;
//! the Lean model matches the Rust side of every EXC, so these pin
//! behavior, not divergence): EXC-REG-1 CLOSED (fresh food feeds;
//! the pin now covers contributing-period food),
//! EXC-REG-2 always-clear on over-expiry, EXC-REG-3 armor row reads
//! poly, EXC-REG-4 negative amounts saturate to a no-op,
//! EXC-REG-5 rage decay-only (post never exceeds cur),
//! EXC-REG-6 creature 1000 ms cadence with flat rearm, EXC-REG-7
//! combat mana frozen, EXC-REG-8 pet thirds, EXC-REG-9 totem skip,
//! EXC-REG-11 negative rates reach the tick math unclamped.
//! EXC-REG-10 has no pin (P-REG-24 is harness-n/a: the players-gate
//! cadence runs on live map ticks).
//!
//! Layout: `AZEROTH_GOLDENS` overrides the golden file (default:
//! `lean/goldens/regen.jsonl` beside the workspace root, located via
//! `CARGO_MANIFEST_DIR`). When the oracle binary is present
//! (`AZEROTH_ORACLE_BIN`, default
//! `lean/.lake/build/bin/oracle`) the test additionally re-emits
//! fresh lines over pipes and requires byte-identical output
//! (emitter stability); otherwise that leg is skipped with a warning
//! unless `AZEROTH_ORACLE_REQUIRED=1`, in which case absence fails.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;

use mangos_db::character_load::{CharacterLoad, CharacterRow};
use mangos_entities::aura::{AuraEffectState, AuraHolder};
use mangos_entities::player::{MAX_MONEY_AMOUNT, MaterializeInputs, Player, RestRates};
use mangos_entities::unit::{DeathState, POWER_ENERGY, POWER_MANA, POWER_RAGE, STAT_SPIRIT};
use mangos_guid::ObjectGuid;
use mangos_protocol::update_field_table::offsets;
use mangos_spells::defines::aura as aura_type;
use mangos_spells::entry::SpellEntry;
use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons, RespawnTimes};

use super::{
    has_aura_type, regenerate_all, regenerate_health, regenerate_power, total_aura_modifier,
    total_aura_modifier_by_misc, total_aura_multiplier_by_misc,
};
use crate::WorldRng;
use crate::map::{Map, MapConfig, RegenRates, TotemState};
use crate::pets::PetState;
use crate::spells::{CastOptions, CastOutcome, CastTarget};
use crate::stores::WorldStores;

/// Expected total golden lines. Bump together with the generator.
const EXPECTED_TOTAL: u32 = 182;

/// Per-`fn` line counts, in golden order.
const EXPECTED_PER_FN: &[(&str, u32)] = &[
    ("regen_step", 27),
    ("creature_step", 10),
    ("spirit_hp", 34),
    ("spirit_mp", 20),
    ("aura_sums", 12),
    ("mana_pair", 8),
    ("power_step", 22),
    ("health_step", 15),
    ("regen_all", 8),
    ("five_sec_arm", 3),
    ("five_sec_tick", 7),
    ("five_sec_read", 3),
    ("take_power", 4),
    ("poly", 9),
];

/// Abs-or-relative float tolerance: `|r - e| <= REL_TOL * max(1, |e|)`
/// (U-REG-4 measurement; the worst observed chain error sets it).
const REL_TOL: f64 = 2e-6;

/// Knife-screen margin scale: a pre-truncation rational fails iff its
/// distance to the nearest integer is in `(0, KNIFE_MARGIN * max(1,
/// |q|))`. Float chain error stays two orders of magnitude below.
const KNIFE_MARGIN: f64 = 1e-6;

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
        let mut out = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(out);
        }
        loop {
            out.push(self.parse_value()?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(out);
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

    fn parse_str(&mut self) -> Result<String, String> {
        self.pos += 1; // `"`
        let start = self.pos;
        while let Some(byte) = self.peek() {
            if byte == b'"' {
                let text = std::str::from_utf8(&self.bytes[start..self.pos])
                    .map_err(|err| format!("bad string bytes: {err}"))?;
                self.pos += 1;
                return Ok(text.to_owned());
            }
            if byte == b'\\' {
                return Err("string escapes unsupported".to_owned());
            }
            self.pos += 1;
        }
        Err("unterminated string".to_owned())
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
        Err(format!("bad bool at {}", self.pos))
    }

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
            return Err(format!("bad number at {start}"));
        }
        std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|err| format!("bad number bytes: {err}"))?
            .parse::<i128>()
            .map_err(|err| format!("number out of range: {err}"))
    }
}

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

fn as_obj<'a>(val: &'a Json, what: &str) -> Result<&'a BTreeMap<String, Json>, String> {
    match val {
        Json::Obj(map) => Ok(map),
        _ => Err(format!("{what} is not an object")),
    }
}

fn as_arr<'a>(val: &'a Json, what: &str) -> Result<&'a Vec<Json>, String> {
    match val {
        Json::Arr(items) => Ok(items),
        _ => Err(format!("{what} is not an array")),
    }
}

fn as_str<'a>(val: &'a Json, what: &str) -> Result<&'a str, String> {
    match val {
        Json::Str(text) => Ok(text),
        _ => Err(format!("{what} is not a string")),
    }
}

fn as_bool(val: &Json, what: &str) -> Result<bool, String> {
    match val {
        Json::Bool(flag) => Ok(*flag),
        _ => Err(format!("{what} is not a bool")),
    }
}

fn as_i128(val: &Json, what: &str) -> Result<i128, String> {
    match val {
        Json::Int(num) => Ok(*num),
        _ => Err(format!("{what} is not an int")),
    }
}

fn get<'a>(obj: &'a BTreeMap<String, Json>, key: &str) -> Result<&'a Json, String> {
    obj.get(key).ok_or_else(|| format!("missing key '{key}'"))
}

fn as_u32(val: &Json, what: &str) -> Result<u32, String> {
    let num = as_i128(val, what)?;
    u32::try_from(num).map_err(|_| format!("{what} out of u32 range"))
}

fn as_i32(val: &Json, what: &str) -> Result<i32, String> {
    let num = as_i128(val, what)?;
    i32::try_from(num).map_err(|_| format!("{what} out of i32 range"))
}

fn as_usize(val: &Json, what: &str) -> Result<usize, String> {
    let num = as_i128(val, what)?;
    usize::try_from(num).map_err(|_| format!("{what} out of usize range"))
}

// Float helpers: exact f32 reconstruction, abs-or-relative diffs,
// and the truncation knife screen.

fn gcd(mut a: i128, mut b: i128) -> i128 {
    while b != 0 {
        let rest = a % b;
        a = b;
        b = rest;
    }
    a.abs()
}

/// Exact value of `f32` bits as a reduced `(num, den)` pair, matching
/// `Gen.f32ToRat` normalization. Rejects non-finite bits.
fn f32_exact(bits: u32) -> Result<(i128, i128), String> {
    if bits == 0 || bits == 0x8000_0000 {
        return Ok((0, 1));
    }
    let sign: i128 = if bits >> 31 == 1 { -1 } else { 1 };
    #[allow(clippy::cast_possible_wrap)] // masked to 8 bits
    let exp = ((bits >> 23) & 0xff) as i32;
    let frac = (bits & 0x7f_ffff) as i128;
    if exp == 255 {
        return Err(format!("non-finite f32 bits {bits}"));
    }
    let (mant, shift): (i128, i32) = if exp == 0 {
        (frac, -149)
    } else {
        ((1 << 23) + frac, exp - 150)
    };
    let (num, den) = if shift >= 0 {
        let scale = 1i128
            .checked_shl(shift as u32)
            .ok_or_else(|| format!("f32 bits {bits} overflow i128"))?;
        let mag = mant
            .checked_mul(scale)
            .ok_or_else(|| format!("f32 bits {bits} overflow i128"))?;
        (sign * mag, 1)
    } else {
        let den = 1i128
            .checked_shl((-shift) as u32)
            .ok_or_else(|| format!("f32 bits {bits} overflow i128"))?;
        (sign * mant, den)
    };
    let div = gcd(num, den);
    Ok((num / div, den / div))
}

/// A golden exact rational.
#[derive(Debug, Clone, Copy)]
struct Rat {
    num: i128,
    den: i128,
}

impl Rat {
    #[allow(clippy::cast_precision_loss)] // golden rationals are small
    fn as_f64(&self) -> f64 {
        self.num as f64 / self.den as f64
    }
}

fn parse_rat(val: &Json, what: &str) -> Result<Rat, String> {
    let obj = as_obj(val, what)?;
    let num: i128 = as_str(get(obj, "num")?, &format!("{what}.num"))?
        .parse()
        .map_err(|err| format!("{what}.num unparsable: {err}"))?;
    let den: i128 = as_str(get(obj, "den")?, &format!("{what}.den"))?
        .parse()
        .map_err(|err| format!("{what}.den unparsable: {err}"))?;
    if den <= 0 {
        return Err(format!("{what}.den must be positive"));
    }
    Ok(Rat { num, den })
}

/// A golden `f32` input: bits plus the exact value plus the label.
/// All three are cross-checked: bits reconstruct to num/den, and the
/// label re-parses to the bits.
fn parse_float(val: &Json, what: &str) -> Result<(u32, Rat), String> {
    let obj = as_obj(val, what)?;
    let bits = as_u32(get(obj, "bits")?, &format!("{what}.bits"))?;
    let num: i128 = as_str(get(obj, "num")?, &format!("{what}.num"))?
        .parse()
        .map_err(|err| format!("{what}.num unparsable: {err}"))?;
    let den: i128 = as_str(get(obj, "den")?, &format!("{what}.den"))?
        .parse()
        .map_err(|err| format!("{what}.den unparsable: {err}"))?;
    let (want_num, want_den) = f32_exact(bits)?;
    if num != want_num || den != want_den {
        return Err(format!(
            "{what}: golden ({num}/{den}) is not the exact value of bits {bits} ({want_num}/{want_den})"
        ));
    }
    let label = as_str(get(obj, "label")?, &format!("{what}.label"))?;
    let parsed: f32 = label
        .parse()
        .map_err(|err| format!("{what}.label unparsable: {err}"))?;
    if parsed.to_bits() != bits {
        return Err(format!(
            "{what}: label '{label}' re-parses to bits {}, not {bits}",
            parsed.to_bits()
        ));
    }
    Ok((bits, Rat { num, den }))
}

/// Abs-or-relative float check. Records the worst scaled error.
fn check_close(ctx: &mut Ctx, tag: &str, rust: f64, exact: &Rat, tol: f64) {
    check_close_scaled(ctx, tag, rust, exact, tol, exact.as_f64());
}

/// Float check against an explicit scale base. The health carry uses
/// the tick total as its scale: carry error inherits the total's
/// absolute float error (U-REG-4), so scaling by the carry itself
/// would fail chains whose totals are large and exact.
fn check_close_scaled(ctx: &mut Ctx, tag: &str, rust: f64, exact: &Rat, tol: f64, scale_base: f64) {
    let want = exact.as_f64();
    if !rust.is_finite() || !want.is_finite() || !scale_base.is_finite() {
        ctx.fail(format!(
            "{tag}: non-finite float (rust {rust}, want {want}, scale {scale_base})"
        ));
        return;
    }
    let scale = scale_base.abs().max(1.0);
    let err = (rust - want).abs() / scale;
    if err > ctx.max_rel_err {
        ctx.max_rel_err = err;
        ctx.max_rel_tag = tag.to_owned();
    }
    if err > tol {
        ctx.fail(format!(
            "{tag}: rust {rust} vs exact {want} (scaled err {err:.3e} > {tol:.0e})"
        ));
    }
}

/// Knife screen: fail iff the exact rational is strictly between
/// integers and within margin distance of one. Exact integers pass
/// (audited exact chains; the pool diff binds them).
fn check_knife(ctx: &mut Ctx, tag: &str, q: &Rat) {
    let val = q.as_f64();
    if !val.is_finite() {
        ctx.fail(format!("{tag}: non-finite pre-truncation {val}"));
        return;
    }
    let frac = (val - val.trunc()).abs();
    let dist = frac.min(1.0 - frac);
    if dist > 0.0 && dist < ctx.min_knife_dist {
        ctx.min_knife_dist = dist;
        ctx.min_knife_tag = tag.to_owned();
    }
    let margin = KNIFE_MARGIN * val.abs().max(1.0);
    if dist > 0.0 && dist < margin {
        ctx.fail(format!(
            "{tag}: pre-truncation {val} is {dist:.3e} from an integer (margin {margin:.1e})"
        ));
    }
}

// Golden structs (one per `fn`).

#[derive(Debug, Clone)]
struct Fx {
    t: u32,
    amt: i32,
    misc: i32,
    per: u32,
}

fn parse_fx(val: &Json, what: &str) -> Result<Fx, String> {
    let obj = as_obj(val, what)?;
    Ok(Fx {
        t: as_u32(get(obj, "t")?, &format!("{what}.t"))?,
        amt: as_i32(get(obj, "amt")?, &format!("{what}.amt"))?,
        misc: as_i32(get(obj, "misc")?, &format!("{what}.misc"))?,
        per: as_u32(get(obj, "per")?, &format!("{what}.per"))?,
    })
}

#[derive(Debug, Clone)]
struct PHold {
    spell: u32,
    tr: bool,
    has: bool,
    fam: u32,
    flags: u32,
    aura: u32,
    prev: u32,
}

fn parse_holder(val: &Json, what: &str) -> Result<PHold, String> {
    let obj = as_obj(val, what)?;
    Ok(PHold {
        spell: as_u32(get(obj, "spell")?, &format!("{what}.spell"))?,
        tr: as_bool(get(obj, "tr")?, &format!("{what}.tr"))?,
        has: as_bool(get(obj, "has")?, &format!("{what}.has"))?,
        fam: as_u32(get(obj, "fam")?, &format!("{what}.fam"))?,
        flags: as_u32(get(obj, "flags")?, &format!("{what}.flags"))?,
        aura: as_u32(get(obj, "aura")?, &format!("{what}.aura"))?,
        prev: as_u32(get(obj, "prev")?, &format!("{what}.prev"))?,
    })
}

fn parse_fx_list(val: &Json, what: &str) -> Result<Vec<Fx>, String> {
    as_arr(val, what)?
        .iter()
        .enumerate()
        .map(|(n, item)| parse_fx(item, &format!("{what}[{n}]")))
        .collect()
}

fn parse_holder_list(val: &Json, what: &str) -> Result<Vec<PHold>, String> {
    as_arr(val, what)?
        .iter()
        .enumerate()
        .map(|(n, item)| parse_holder(item, &format!("{what}[{n}]")))
        .collect()
}

/// Five golden rate inputs as `(bits, exact)`.
type Rates = [(u32, Rat); 5];

fn parse_rates(val: &Json, what: &str) -> Result<Rates, String> {
    let obj = as_obj(val, what)?;
    Ok([
        parse_float(get(obj, "health")?, &format!("{what}.health"))?,
        parse_float(get(obj, "mana")?, &format!("{what}.mana"))?,
        parse_float(get(obj, "rageloss")?, &format!("{what}.rageloss"))?,
        parse_float(get(obj, "rageincome")?, &format!("{what}.rageincome"))?,
        parse_float(get(obj, "energy")?, &format!("{what}.energy"))?,
    ])
}

#[derive(Debug, Clone)]
struct PState {
    alive: bool,
    combat: bool,
    class: u32,
    spirit: Rat,
    stand: u32,
    poly: Vec<PHold>,
    fx: Vec<Fx>,
    hp: u32,
    maxhp: u32,
    mana: u32,
    maxmana: u32,
    rage: u32,
    maxrage: u32,
    energy: u32,
    maxenergy: u32,
    timer: i32,
    carry: Rat,
    t5: u32,
    t5spell: u32,
}

fn parse_pstate(val: &Json, what: &str) -> Result<PState, String> {
    let obj = as_obj(val, what)?;
    let f = |key: &str| format!("{what}.{key}");
    Ok(PState {
        alive: as_bool(get(obj, "alive")?, &f("alive"))?,
        combat: as_bool(get(obj, "combat")?, &f("combat"))?,
        class: as_u32(get(obj, "class")?, &f("class"))?,
        spirit: parse_rat(get(obj, "spirit")?, &f("spirit"))?,
        stand: as_u32(get(obj, "stand")?, &f("stand"))?,
        poly: parse_holder_list(get(obj, "poly")?, &f("poly"))?,
        fx: parse_fx_list(get(obj, "fx")?, &f("fx"))?,
        hp: as_u32(get(obj, "hp")?, &f("hp"))?,
        maxhp: as_u32(get(obj, "maxhp")?, &f("maxhp"))?,
        mana: as_u32(get(obj, "mana")?, &f("mana"))?,
        maxmana: as_u32(get(obj, "maxmana")?, &f("maxmana"))?,
        rage: as_u32(get(obj, "rage")?, &f("rage"))?,
        maxrage: as_u32(get(obj, "maxrage")?, &f("maxrage"))?,
        energy: as_u32(get(obj, "energy")?, &f("energy"))?,
        maxenergy: as_u32(get(obj, "maxenergy")?, &f("maxenergy"))?,
        timer: as_i32(get(obj, "timer")?, &f("timer"))?,
        carry: parse_rat(get(obj, "carry")?, &f("carry"))?,
        t5: as_u32(get(obj, "t5")?, &f("t5"))?,
        t5spell: as_u32(get(obj, "t5spell")?, &f("t5spell"))?,
    })
}

#[derive(Debug, Clone)]
struct Pre5 {
    hp_total: Rat,
    hp_clamped: Rat,
    mana: Rat,
    rage: Rat,
    energy: Rat,
}

fn parse_pre5(val: &Json, what: &str) -> Result<Pre5, String> {
    let obj = as_obj(val, what)?;
    let f = |key: &str| format!("{what}.{key}");
    Ok(Pre5 {
        hp_total: parse_rat(get(obj, "hp_total")?, &f("hp_total"))?,
        hp_clamped: parse_rat(get(obj, "hp_clamped")?, &f("hp_clamped"))?,
        mana: parse_rat(get(obj, "mana")?, &f("mana"))?,
        rage: parse_rat(get(obj, "rage")?, &f("rage"))?,
        energy: parse_rat(get(obj, "energy")?, &f("energy"))?,
    })
}

#[derive(Debug, Clone)]
struct CState {
    timer: u32,
    combat: bool,
    hp: u32,
    maxhp: u32,
    mana: u32,
    maxmana: u32,
}

fn parse_cstate(val: &Json, what: &str) -> Result<CState, String> {
    let obj = as_obj(val, what)?;
    let f = |key: &str| format!("{what}.{key}");
    Ok(CState {
        timer: as_u32(get(obj, "timer")?, &f("timer"))?,
        combat: as_bool(get(obj, "combat")?, &f("combat"))?,
        hp: as_u32(get(obj, "hp")?, &f("hp"))?,
        maxhp: as_u32(get(obj, "maxhp")?, &f("maxhp"))?,
        mana: as_u32(get(obj, "mana")?, &f("mana"))?,
        maxmana: as_u32(get(obj, "maxmana")?, &f("maxmana"))?,
    })
}

// One parsed golden line, routed by `fn`.

#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)] // golden lines vary widely by fn
enum Line {
    RegenStep {
        id: u32,
        trace: String,
        idx: u32,
        diff: u32,
        rates: Rates,
        pre: PState,
        fired: bool,
        post: PState,
        pre5: Pre5,
    },
    CreatureStep {
        id: u32,
        trace: String,
        idx: u32,
        kind: String,
        diff: u32,
        pre: CState,
        called: bool,
        fired: bool,
        post: CState,
    },
    Spirit {
        id: u32,
        hp: bool,
        class: u32,
        word: u32,
        out: Rat,
    },
    AuraSums {
        id: u32,
        fx: Vec<Fx>,
        wanted: u32,
        misc: i32,
        has: bool,
        total: i32,
        bymisc: i32,
        mult: Rat,
    },
    ManaPair {
        id: u32,
        class: u32,
        word: u32,
        fx: Vec<Fx>,
        base: Rat,
        mult: Rat,
        mp5: i32,
        pct: i32,
        full: Rat,
        interrupt: Rat,
    },
    PowerStep {
        id: u32,
        power: usize,
        cur: u32,
        max: u32,
        class: u32,
        word: u32,
        fx: Vec<Fx>,
        rates: Rates,
        armed: bool,
        add: Rat,
        post: u32,
    },
    HealthStep {
        id: u32,
        cur: u32,
        max: u32,
        carry_bits: u32,
        poly: bool,
        combat: bool,
        stand: u32,
        class: u32,
        word: u32,
        fx: Vec<Fx>,
        rates: Rates,
        total: Rat,
        clamped: Rat,
        hp: u32,
        carry_out: Rat,
    },
    RegenAll {
        id: u32,
        combat: bool,
        holders: Vec<PHold>,
        fx: Vec<Fx>,
        class: u32,
        word: u32,
        stand: u32,
        hp: u32,
        maxhp: u32,
        carry_bits: u32,
        mana: u32,
        maxmana: u32,
        rage: u32,
        maxrage: u32,
        energy: u32,
        maxenergy: u32,
        armed: bool,
        rates: Rates,
        hg: bool,
        rg: bool,
        hp_out: u32,
        carry_out: Rat,
        rage_out: u32,
        energy_out: u32,
        mana_out: u32,
        pre5: Pre5,
    },
    FiveArm {
        id: u32,
        spell: u32,
        timer: u32,
        spell_out: u32,
    },
    FiveTick {
        id: u32,
        timer: u32,
        spell: u32,
        diff: u32,
        timer_out: u32,
        spell_out: u32,
    },
    FiveRead {
        id: u32,
        timer: u32,
        under: bool,
    },
    TakePower {
        id: u32,
        spell: u32,
        power: u32,
        cost: u32,
        ex2: u32,
        arms: bool,
        timer: u32,
        spell_out: u32,
    },
    Poly {
        id: u32,
        holders: Vec<PHold>,
        poly: bool,
    },
}

impl Line {
    fn id(&self) -> u32 {
        match self {
            Line::RegenStep { id, .. }
            | Line::CreatureStep { id, .. }
            | Line::Spirit { id, .. }
            | Line::AuraSums { id, .. }
            | Line::ManaPair { id, .. }
            | Line::PowerStep { id, .. }
            | Line::HealthStep { id, .. }
            | Line::RegenAll { id, .. }
            | Line::FiveArm { id, .. }
            | Line::FiveTick { id, .. }
            | Line::FiveRead { id, .. }
            | Line::TakePower { id, .. }
            | Line::Poly { id, .. } => *id,
        }
    }

    fn fname(&self) -> &'static str {
        match self {
            Line::RegenStep { .. } => "regen_step",
            Line::CreatureStep { .. } => "creature_step",
            Line::Spirit { hp: true, .. } => "spirit_hp",
            Line::Spirit { hp: false, .. } => "spirit_mp",
            Line::AuraSums { .. } => "aura_sums",
            Line::ManaPair { .. } => "mana_pair",
            Line::PowerStep { .. } => "power_step",
            Line::HealthStep { .. } => "health_step",
            Line::RegenAll { .. } => "regen_all",
            Line::FiveArm { .. } => "five_sec_arm",
            Line::FiveTick { .. } => "five_sec_tick",
            Line::FiveRead { .. } => "five_sec_read",
            Line::TakePower { .. } => "take_power",
            Line::Poly { .. } => "poly",
        }
    }
}

fn line_tag(id: u32, err: &str) -> String {
    format!("line id {id}: {err}")
}

#[allow(clippy::too_many_lines)] // one arm per golden fn
fn parse_line_full(id: u32, val: &Json) -> Result<Line, String> {
    let tag = |err: String| line_tag(id, &err);
    let obj = as_obj(val, "line").map_err(tag)?;
    let fname = as_str(get(obj, "fn").map_err(tag)?, "fn").map_err(tag)?;
    let inputs = as_obj(get(obj, "in").map_err(tag)?, "in").map_err(tag)?;
    let lean = as_obj(get(obj, "lean").map_err(tag)?, "lean").map_err(tag)?;
    let gi = |key: &str| get(inputs, key).map_err(tag);
    let gl = |key: &str| get(lean, key).map_err(tag);
    match fname {
        "regen_step" => Ok(Line::RegenStep {
            id,
            trace: as_str(gi("trace")?, "trace").map_err(tag)?.to_owned(),
            idx: as_u32(gi("step")?, "step").map_err(tag)?,
            diff: as_u32(gi("diff")?, "diff").map_err(tag)?,
            rates: parse_rates(gi("rates")?, "rates").map_err(tag)?,
            pre: parse_pstate(gi("pre")?, "pre").map_err(tag)?,
            fired: as_bool(gl("fired")?, "fired").map_err(tag)?,
            post: parse_pstate(gl("post")?, "post").map_err(tag)?,
            pre5: parse_pre5(gl("pre")?, "pre").map_err(tag)?,
        }),
        "creature_step" => Ok(Line::CreatureStep {
            id,
            trace: as_str(gi("trace")?, "trace").map_err(tag)?.to_owned(),
            idx: as_u32(gi("step")?, "step").map_err(tag)?,
            kind: as_str(gi("kind")?, "kind").map_err(tag)?.to_owned(),
            diff: as_u32(gi("diff")?, "diff").map_err(tag)?,
            pre: parse_cstate(gi("pre")?, "pre").map_err(tag)?,
            called: as_bool(gl("called")?, "called").map_err(tag)?,
            fired: as_bool(gl("fired")?, "fired").map_err(tag)?,
            post: parse_cstate(gl("post")?, "post").map_err(tag)?,
        }),
        "spirit_hp" | "spirit_mp" => Ok(Line::Spirit {
            id,
            hp: fname == "spirit_hp",
            class: as_u32(gi("class")?, "class").map_err(tag)?,
            word: as_u32(gi("word")?, "word").map_err(tag)?,
            out: parse_rat(gl("rat")?, "rat").map_err(tag)?,
        }),
        "aura_sums" => Ok(Line::AuraSums {
            id,
            fx: parse_fx_list(gi("fx")?, "fx").map_err(tag)?,
            wanted: as_u32(gi("wanted")?, "wanted").map_err(tag)?,
            misc: as_i32(gi("misc")?, "misc").map_err(tag)?,
            has: as_bool(gl("has")?, "has").map_err(tag)?,
            total: as_i32(gl("total")?, "total").map_err(tag)?,
            bymisc: as_i32(gl("bymisc")?, "bymisc").map_err(tag)?,
            mult: parse_rat(gl("mult")?, "mult").map_err(tag)?,
        }),
        "mana_pair" => Ok(Line::ManaPair {
            id,
            class: as_u32(gi("class")?, "class").map_err(tag)?,
            word: as_u32(gi("word")?, "word").map_err(tag)?,
            fx: parse_fx_list(gi("fx")?, "fx").map_err(tag)?,
            base: parse_rat(gl("base")?, "base").map_err(tag)?,
            mult: parse_rat(gl("mult")?, "mult").map_err(tag)?,
            mp5: as_i32(gl("mp5")?, "mp5").map_err(tag)?,
            pct: as_i32(gl("pct")?, "pct").map_err(tag)?,
            full: parse_rat(gl("full")?, "full").map_err(tag)?,
            interrupt: parse_rat(gl("interrupt")?, "interrupt").map_err(tag)?,
        }),
        "power_step" => Ok(Line::PowerStep {
            id,
            power: as_usize(gi("power")?, "power").map_err(tag)?,
            cur: as_u32(gi("cur")?, "cur").map_err(tag)?,
            max: as_u32(gi("max")?, "max").map_err(tag)?,
            class: as_u32(gi("class")?, "class").map_err(tag)?,
            word: as_u32(gi("word")?, "word").map_err(tag)?,
            fx: parse_fx_list(gi("fx")?, "fx").map_err(tag)?,
            rates: parse_rates(gi("rates")?, "rates").map_err(tag)?,
            armed: as_bool(gi("armed")?, "armed").map_err(tag)?,
            add: parse_rat(gl("add")?, "add").map_err(tag)?,
            post: as_u32(gl("post")?, "post").map_err(tag)?,
        }),
        "health_step" => {
            let (carry_bits, _) = parse_float(gi("carry")?, "carry").map_err(tag)?;
            Ok(Line::HealthStep {
                id,
                cur: as_u32(gi("cur")?, "cur").map_err(tag)?,
                max: as_u32(gi("max")?, "max").map_err(tag)?,
                carry_bits,
                poly: as_bool(gi("poly")?, "poly").map_err(tag)?,
                combat: as_bool(gi("combat")?, "combat").map_err(tag)?,
                stand: as_u32(gi("stand")?, "stand").map_err(tag)?,
                class: as_u32(gi("class")?, "class").map_err(tag)?,
                word: as_u32(gi("word")?, "word").map_err(tag)?,
                fx: parse_fx_list(gi("fx")?, "fx").map_err(tag)?,
                rates: parse_rates(gi("rates")?, "rates").map_err(tag)?,
                total: parse_rat(gl("total")?, "total").map_err(tag)?,
                clamped: parse_rat(gl("clamped")?, "clamped").map_err(tag)?,
                hp: as_u32(gl("hp")?, "hp").map_err(tag)?,
                carry_out: parse_rat(gl("carry")?, "carry").map_err(tag)?,
            })
        }
        "regen_all" => {
            let (carry_bits, _) = parse_float(gi("carry")?, "carry").map_err(tag)?;
            Ok(Line::RegenAll {
                id,
                combat: as_bool(gi("combat")?, "combat").map_err(tag)?,
                holders: parse_holder_list(gi("poly")?, "poly").map_err(tag)?,
                fx: parse_fx_list(gi("fx")?, "fx").map_err(tag)?,
                class: as_u32(gi("class")?, "class").map_err(tag)?,
                word: as_u32(gi("word")?, "word").map_err(tag)?,
                stand: as_u32(gi("stand")?, "stand").map_err(tag)?,
                hp: as_u32(gi("hp")?, "hp").map_err(tag)?,
                maxhp: as_u32(gi("maxhp")?, "maxhp").map_err(tag)?,
                carry_bits,
                mana: as_u32(gi("mana")?, "mana").map_err(tag)?,
                maxmana: as_u32(gi("maxmana")?, "maxmana").map_err(tag)?,
                rage: as_u32(gi("rage")?, "rage").map_err(tag)?,
                maxrage: as_u32(gi("maxrage")?, "maxrage").map_err(tag)?,
                energy: as_u32(gi("energy")?, "energy").map_err(tag)?,
                maxenergy: as_u32(gi("maxenergy")?, "maxenergy").map_err(tag)?,
                armed: as_bool(gi("armed")?, "armed").map_err(tag)?,
                rates: parse_rates(gi("rates")?, "rates").map_err(tag)?,
                hg: as_bool(gl("hg")?, "hg").map_err(tag)?,
                rg: as_bool(gl("rg")?, "rg").map_err(tag)?,
                hp_out: as_u32(gl("hp")?, "hp").map_err(tag)?,
                carry_out: parse_rat(gl("carry")?, "carry").map_err(tag)?,
                rage_out: as_u32(gl("rage")?, "rage").map_err(tag)?,
                energy_out: as_u32(gl("energy")?, "energy").map_err(tag)?,
                mana_out: as_u32(gl("mana")?, "mana").map_err(tag)?,
                pre5: parse_pre5(gl("pre")?, "pre").map_err(tag)?,
            })
        }
        "five_sec_arm" => Ok(Line::FiveArm {
            id,
            spell: as_u32(gi("spell")?, "spell").map_err(tag)?,
            timer: as_u32(gl("timer")?, "timer").map_err(tag)?,
            spell_out: as_u32(gl("spell")?, "spell").map_err(tag)?,
        }),
        "five_sec_tick" => Ok(Line::FiveTick {
            id,
            timer: as_u32(gi("timer")?, "timer").map_err(tag)?,
            spell: as_u32(gi("spell")?, "spell").map_err(tag)?,
            diff: as_u32(gi("diff")?, "diff").map_err(tag)?,
            timer_out: as_u32(gl("timer")?, "timer").map_err(tag)?,
            spell_out: as_u32(gl("spell")?, "spell").map_err(tag)?,
        }),
        "five_sec_read" => Ok(Line::FiveRead {
            id,
            timer: as_u32(gi("timer")?, "timer").map_err(tag)?,
            under: as_bool(gl("under")?, "under").map_err(tag)?,
        }),
        "take_power" => Ok(Line::TakePower {
            id,
            spell: as_u32(gi("spell")?, "spell").map_err(tag)?,
            power: as_u32(gi("power")?, "power").map_err(tag)?,
            cost: as_u32(gi("cost")?, "cost").map_err(tag)?,
            ex2: as_u32(gi("ex2")?, "ex2").map_err(tag)?,
            arms: as_bool(gl("arms")?, "arms").map_err(tag)?,
            timer: as_u32(gl("timer")?, "timer").map_err(tag)?,
            spell_out: as_u32(gl("spell")?, "spell").map_err(tag)?,
        }),
        "poly" => Ok(Line::Poly {
            id,
            holders: parse_holder_list(gi("holders")?, "holders").map_err(tag)?,
            poly: as_bool(gl("poly")?, "poly").map_err(tag)?,
        }),
        other => Err(line_tag(id, &format!("unknown fn '{other}'"))),
    }
}

// Replay context: failures accumulate so one run reports every
// divergence instead of stopping at the first.

#[derive(Default)]
struct Ctx {
    fails: Vec<String>,
    pins: BTreeMap<&'static str, Vec<String>>,
    max_rel_err: f64,
    max_rel_tag: String,
    min_knife_dist: f64,
    min_knife_tag: String,
}

impl Ctx {
    fn new() -> Self {
        Self {
            min_knife_dist: f64::INFINITY,
            ..Default::default()
        }
    }

    fn fail(&mut self, msg: String) {
        self.fails.push(msg);
    }

    fn hit(&mut self, pin: &'static str, id: u32) {
        self.pins.entry(pin).or_default().push(format!("id{id}"));
    }
}

// Fixtures: spell rows, creature templates, players.

/// Polymorph row spells (match the golden holder spell ids).
const POLY_ROW: u32 = 118;
const WRONG_FAM_ROW: u32 = 119;
const WRONG_AURA_ROW: u32 = 120;
const WRONG_PREV_ROW: u32 = 121;
const ARMOR_ROW: u32 = 122;

/// Take-power probe spells (match the golden spell ids).
const TP_MANA: u32 = 9101;
const TP_FLAG: u32 = 9102;
const TP_ZERO: u32 = 9103;
const TP_ENERGY: u32 = 9104;

/// Creature template entries: plain + `NullAI`.
const BEAST_ENTRY: u32 = 101;
const NULL_ENTRY: u32 = 102;

/// `UNIT_FLAG_IN_COMBAT` (`unit.rs` combat bit).
const UNIT_FLAG_IN_COMBAT: u32 = 0x0008_0000;

/// Dont-block-mana-regen flag (`cast.rs` take-power gate).
const DONT_BLOCK_MANA_REGEN: u32 = 0x0200_0000;

fn poly_spell(id: u32, family: u32, flags: u64, aura: u32, prev: u32) -> SpellEntry {
    let mut entry = SpellEntry {
        id,
        spell_family_name: family,
        spell_family_flags: flags,
        prevention_type: prev,
        ..Default::default()
    };
    entry.effects[0].apply_aura_name = aura;
    entry
}

fn take_spell(id: u32, power: u32, cost: u32, ex2: u32) -> SpellEntry {
    SpellEntry {
        id,
        power_type: power,
        mana_cost: cost,
        attributes_ex2: ex2,
        ..Default::default()
    }
}

fn trace_stores() -> WorldStores {
    let mut stores = WorldStores::empty();
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(vec![
        CreatureInfo {
            entry: BEAST_ENTRY,
            display_id: [100, 0, 0, 0],
            display_probability: [100, 0, 0, 0],
            display_total_probability: 100,
            ..Default::default()
        },
        CreatureInfo {
            entry: NULL_ENTRY,
            display_id: [100, 0, 0, 0],
            display_probability: [100, 0, 0, 0],
            display_total_probability: 100,
            ai_name: "NullAI".to_owned(),
            ..Default::default()
        },
    ]);
    stores.display_addons =
        DisplayInfoAddons::from_creature_addons_for_tests(vec![CreatureDisplayInfoAddon {
            display_id: 100,
            ..Default::default()
        }]);
    for spell in [
        poly_spell(POLY_ROW, 3, 0, aura_type::MOD_CONFUSE, 1),
        poly_spell(WRONG_FAM_ROW, 4, 0, aura_type::MOD_CONFUSE, 1),
        poly_spell(WRONG_AURA_ROW, 3, 0, 6, 1),
        poly_spell(WRONG_PREV_ROW, 3, 0, aura_type::MOD_CONFUSE, 0),
        poly_spell(ARMOR_ROW, 3, 0x1200_0000, aura_type::MOD_CONFUSE, 1),
        take_spell(TP_MANA, 0, 50, 0),
        take_spell(TP_FLAG, 0, 50, DONT_BLOCK_MANA_REGEN),
        take_spell(TP_ZERO, 0, 0, 0),
        take_spell(TP_ENERGY, 3, 50, 0),
    ] {
        stores.spells.spells.insert(spell.id, spell);
    }
    stores
}

fn test_infos() -> mangos_world_data::player_info::PlayerInfos {
    use mangos_world_data::player_info::{
        PlayerClassLevelInfo, PlayerCreateInfo, PlayerInfos, PlayerLevelInfo,
    };
    PlayerInfos::from_maps_for_tests(
        60,
        HashMap::from([(
            (1, 1),
            PlayerCreateInfo {
                map_id: 0,
                area_id: 14,
                position_x: -8948.0,
                position_y: -130.0,
                position_z: 83.5,
                orientation: 0.0,
                display_id_m: 51,
                display_id_f: 52,
            },
        )]),
        HashMap::from([(
            1,
            vec![
                PlayerClassLevelInfo {
                    basehealth: 100,
                    basemana: 100
                };
                60
            ],
        )]),
        HashMap::from([((1, 1), vec![PlayerLevelInfo { stats: [20; 5] }; 60])]),
        vec![400; 61],
    )
}

fn test_load(guid: u32) -> CharacterLoad {
    CharacterLoad {
        row: CharacterRow {
            guid,
            account: 42,
            name: format!("Rg{guid}"),
            race: 1,
            class: 1,
            gender: 0,
            level: 60,
            xp: 0,
            money: 0,
            skin: 1,
            face: 2,
            hair_style: 3,
            hair_color: 4,
            facial_hair: 5,
            bank_bag_slots: 0,
            character_flags: 0,
            position_x: -8948.0,
            position_y: -130.0,
            position_z: 83.5,
            map: 0,
            orientation: 0.0,
            known_taxi_mask: String::new(),
            played_time_total: 60,
            played_time_level: 60,
            rest_bonus: 0.0,
            logout_time: 0,
            reset_talents_multiplier: 0,
            reset_talents_time: 0,
            transport_guid: 0,
            transport_x: 0.0,
            transport_y: 0.0,
            transport_z: 0.0,
            transport_o: 0.0,
            extra_flags: 0,
            stable_slots: 0,
            death_expire_time: 0,
            current_taxi_path: String::new(),
            honor_rank_points: 0.0,
            honor_highest_rank: 0,
            honor_standing: 0,
            honor_last_week_hk: 0,
            honor_last_week_cp: 0.0,
            honor_stored_hk: 0,
            honor_stored_dk: 0,
            watched_faction: -1,
            drunk: 0,
            health: 100,
            power1: 100,
            power2: 0,
            power3: 0,
            power4: 0,
            power5: 0,
            explored_zones: String::new(),
            ammo_id: 0,
            action_bars: 0,
            world_phase_mask: 0xFFFF_FFFF,
            create_time: 0,
            instance: 0,
            zone: 0,
        },
        group_id: None,
        bound_instances: vec![],
        auras: vec![],
        spells: vec![],
        quest_status: vec![],
        honor_cp: vec![],
        reputation: vec![],
        inventory: vec![],
        item_loot: vec![],
        actions: vec![],
        social: vec![],
        homebind: None,
        spell_cooldowns: vec![],
        guild: None,
        bg_data: None,
        account_data: vec![],
        skills: vec![],
        mails: vec![],
        mailed_items: vec![],
        forgotten_skills: vec![],
        pets: Vec::new(),
    }
}

fn materialize(guid: u32, infos: &mangos_world_data::player_info::PlayerInfos) -> Player {
    let inputs = MaterializeInputs {
        infos,
        race: None,
        power_type: 1,
        display_scale: 1.0,
        model: None,
        saved_map_known: true,
        saved_map_is_instance: false,
        max_money: MAX_MONEY_AMOUNT,
        now_unix: 1_800_000_000,
        rest_rates: RestRates::default(),
        skills: None,
        item_prototypes: None,
        quest_templates: None,
        taxi: None,
    };
    Player::materialize(test_load(guid), &inputs).expect("materialize")
}

struct Fixture {
    map: Map,
    guid: ObjectGuid,
}

/// Fresh map with one player; per-trace so rates/config never leak.
fn setup_player(seed: u64, guid_low: u32) -> Fixture {
    let infos = test_infos();
    let stores = Arc::new(trace_stores());
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(seed),
    );
    let guid = materialize(guid_low, &infos).unit.guid();
    assert!(guid.is_player());
    let respawns = RespawnTimes::default();
    map.add_player(materialize(guid_low, &infos), &respawns, 0, 0);
    let _ = map.drain_events();
    Fixture { map, guid }
}

fn fx_holder(fx: &Fx, caster: ObjectGuid) -> AuraHolder {
    let mut holder = AuraHolder::new(4242, caster, 60, 60_000, true, true);
    holder.effects[0] = Some(AuraEffectState {
        aura_type: fx.t,
        amount: fx.amt,
        base_points: fx.amt,
        period_ms: fx.per,
        periodic_timer: 0,
        periodic_ticks: 0,
        misc_value: fx.misc,
        mod_charges: 0,
    });
    holder
}

fn poly_holder(ph: &PHold, caster: ObjectGuid) -> AuraHolder {
    let mut holder = AuraHolder::new(ph.spell, caster, 60, 60_000, true, true);
    let aura = if ph.tr {
        aura_type::TRANSFORM
    } else {
        aura_type::MOD_STAT
    };
    holder.effects[0] = Some(AuraEffectState {
        aura_type: aura,
        amount: 0,
        base_points: 0,
        period_ms: 0,
        periodic_timer: 0,
        periodic_ticks: 0,
        misc_value: 0,
        mod_charges: 0,
    });
    holder
}

/// Aura list for regen replay: poly holders first, then one holder
/// per effect (flatten order matches the model's lists; the
/// transform/inert effects use unread types with zero amounts).
fn build_auras(poly: &[PHold], fx: &[Fx], caster: ObjectGuid) -> Vec<AuraHolder> {
    let mut out: Vec<AuraHolder> = poly.iter().map(|ph| poly_holder(ph, caster)).collect();
    out.extend(fx.iter().map(|e| fx_holder(e, caster)));
    out
}

/// Fixture-drift check: golden holder rows must match the installed
/// store field-for-field; missing rows must be absent.
fn check_rows(ctx: &mut Ctx, tag: &str, fix: &Fixture, holders: &[PHold]) {
    for (n, ph) in holders.iter().enumerate() {
        let found = fix.map.stores.spells.get(ph.spell);
        if !ph.has {
            if found.is_some() {
                ctx.fail(format!(
                    "{tag}: holder[{n}] spell {} must be absent from stores",
                    ph.spell
                ));
            }
            continue;
        }
        let Some(entry) = found else {
            ctx.fail(format!(
                "{tag}: holder[{n}] spell {} missing from stores",
                ph.spell
            ));
            continue;
        };
        let row = [
            ("fam", u64::from(entry.spell_family_name), u64::from(ph.fam)),
            ("flags", entry.spell_family_flags, u64::from(ph.flags)),
            (
                "aura",
                u64::from(entry.effects[0].apply_aura_name),
                u64::from(ph.aura),
            ),
            ("prev", u64::from(entry.prevention_type), u64::from(ph.prev)),
        ];
        for (field, got, want) in row {
            if got != want {
                ctx.fail(format!(
                    "{tag}: holder[{n}] spell {} {field} drift: store {got} vs golden {want}",
                    ph.spell
                ));
            }
        }
    }
}

fn rates_from_golden(rates: &Rates) -> RegenRates {
    RegenRates {
        health: f32::from_bits(rates[0].0),
        mana: f32::from_bits(rates[1].0),
        rage_loss: f32::from_bits(rates[2].0),
        rage_income: f32::from_bits(rates[3].0),
        energy: f32::from_bits(rates[4].0),
    }
}

fn spirit_word(ctx: &mut Ctx, tag: &str, spirit: &Rat) -> Option<i32> {
    let word = i32::try_from(spirit.num).unwrap_or(-1);
    if spirit.den != 1 || word < 0 {
        ctx.fail(format!(
            "{tag}: spirit {}/{} is not a stat word",
            spirit.num, spirit.den
        ));
        return None;
    }
    Some(word)
}

/// Write exogenous pre-state onto the fixture player; at step 0 also
/// write the full endogenous pre-state. Returns false on failure.
fn setup_player_pre(
    ctx: &mut Ctx,
    tag: &str,
    fix: &mut Fixture,
    pre: &PState,
    rates: &Rates,
    step_zero: bool,
) -> bool {
    let guid = fix.guid;
    let Some(word) = spirit_word(ctx, tag, &pre.spirit) else {
        return false;
    };
    let Ok(class) = u8::try_from(pre.class) else {
        ctx.fail(format!("{tag}: class {} out of u8 range", pre.class));
        return false;
    };
    let Ok(stand) = u8::try_from(pre.stand) else {
        ctx.fail(format!("{tag}: stand {} out of u8 range", pre.stand));
        return false;
    };
    fix.map.config.regen_rates = rates_from_golden(rates);
    let Some(entry) = fix.map.players.get_mut(&guid) else {
        ctx.fail(format!("{tag}: fixture player missing"));
        return false;
    };
    let player = &mut entry.player;
    let unit = &mut player.unit;
    unit.death_state = if pre.alive {
        DeathState::Alive
    } else {
        DeathState::Dead
    };
    let flags = unit.values().get_u32(offsets::UNIT_FIELD_FLAGS);
    let flags = if pre.combat {
        flags | UNIT_FLAG_IN_COMBAT
    } else {
        flags & !UNIT_FLAG_IN_COMBAT
    };
    unit.values().set_u32(offsets::UNIT_FIELD_FLAGS, flags);
    unit.values()
        .set_byte(offsets::UNIT_FIELD_BYTES_0, 1, class);
    unit.set_stat(STAT_SPIRIT, word);
    unit.values()
        .set_byte(offsets::UNIT_FIELD_BYTES_1, 0, stand);
    unit.auras = build_auras(&pre.poly, &pre.fx, guid);
    unit.set_max_health(pre.maxhp);
    unit.set_max_power(POWER_MANA, pre.maxmana);
    unit.set_max_power(POWER_RAGE, pre.maxrage);
    unit.set_max_power(POWER_ENERGY, pre.maxenergy);
    if step_zero {
        unit.set_health(pre.hp);
        unit.set_power(POWER_MANA, pre.mana);
        unit.set_power(POWER_RAGE, pre.rage);
        unit.set_power(POWER_ENERGY, pre.energy);
        player.regen_timer_ms = pre.timer;
        if pre.carry.num != 0 || pre.carry.den != 1 {
            ctx.fail(format!(
                "{tag}: nonzero initial carry {}/{} unsupported",
                pre.carry.num, pre.carry.den
            ));
            return false;
        }
        player.carry_health_regen = 0.0;
        unit.last_mana_use_timer_ms = pre.t5;
        unit.last_mana_use_spell = pre.t5spell;
    }
    true
}

/// Live post-state snapshot after a regen tick.
struct PSnap {
    alive: bool,
    combat: bool,
    class: u8,
    spirit_word: u32,
    stand: u8,
    auras: usize,
    hp: u32,
    maxhp: u32,
    mana: u32,
    maxmana: u32,
    rage: u32,
    maxrage: u32,
    energy: u32,
    maxenergy: u32,
    timer: i32,
    carry: f32,
    t5: u32,
    t5spell: u32,
}

fn snapshot_player(fix: &mut Fixture) -> Option<PSnap> {
    let entry = fix.map.players.get_mut(&fix.guid)?;
    let player = &mut entry.player;
    let timer = player.regen_timer_ms;
    let carry = player.carry_health_regen;
    let unit = &mut player.unit;
    let spirit_word = unit
        .values()
        .get_u32(offsets::UNIT_FIELD_STAT0 + STAT_SPIRIT as u16);
    Some(PSnap {
        alive: unit.is_alive(),
        combat: unit.is_in_combat(),
        class: unit.class(),
        spirit_word,
        stand: unit.stand_state(),
        auras: unit.auras.len(),
        hp: unit.health(),
        maxhp: unit.max_health(),
        mana: unit.power(POWER_MANA),
        maxmana: unit.max_power(POWER_MANA),
        rage: unit.power(POWER_RAGE),
        maxrage: unit.max_power(POWER_RAGE),
        energy: unit.power(POWER_ENERGY),
        maxenergy: unit.max_power(POWER_ENERGY),
        timer,
        carry,
        t5: unit.last_mana_use_timer_ms,
        t5spell: unit.last_mana_use_spell,
    })
}

// `regen_step` replay: golden chaining plus live-tick diffs.

/// Endogenous chaining: pre of step k+1 must equal post of step k
/// (pools, timer, carry, five-second pair).
fn check_pchain(ctx: &mut Ctx, trace: &str, steps: &[&Line]) {
    for pair in steps.windows(2) {
        let (Line::RegenStep { post: prev, .. }, Line::RegenStep { pre, idx, .. }) =
            (pair[0], pair[1])
        else {
            continue;
        };
        let tag = format!("chain {trace}:{idx}");
        for (field, got, want) in [
            ("hp", pre.hp, prev.hp),
            ("mana", pre.mana, prev.mana),
            ("rage", pre.rage, prev.rage),
            ("energy", pre.energy, prev.energy),
            ("t5", pre.t5, prev.t5),
            ("t5spell", pre.t5spell, prev.t5spell),
        ] {
            if got != want {
                ctx.fail(format!("{tag}: pre.{field} {got} != prev post {want}"));
            }
        }
        if pre.timer != prev.timer {
            ctx.fail(format!(
                "{tag}: pre.timer {} != prev post {}",
                pre.timer, prev.timer
            ));
        }
        if pre.carry.num != prev.carry.num || pre.carry.den != prev.carry.den {
            ctx.fail(format!(
                "{tag}: pre.carry {}/{} != prev post {}/{}",
                pre.carry.num, pre.carry.den, prev.carry.num, prev.carry.den
            ));
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::too_many_lines)] // golden step shape
fn check_regen_step(
    ctx: &mut Ctx,
    fix: &mut Fixture,
    id: u32,
    trace: &str,
    idx: u32,
    diff: u32,
    rates: &Rates,
    pre: &PState,
    fired: bool,
    post: &PState,
    pre5: &Pre5,
) {
    let tag = format!("regen_step {trace}:{idx} (id{id})");
    check_rows(ctx, &tag, fix, &pre.poly);
    if !setup_player_pre(ctx, &tag, fix, pre, rates, idx == 0) {
        return;
    }
    // EXC-REG-11 shape: any negative rate input reaches the tick.
    if rates.iter().any(|(_, r)| r.num < 0) {
        ctx.hit("exc-reg-11", id);
    }
    fix.map.update_player_regen(fix.guid, diff);
    let Some(snap) = snapshot_player(fix) else {
        ctx.fail(format!("{tag}: fixture player missing after tick"));
        return;
    };
    // Exogenous wiring: the tick must not rewrite what the test set.
    for (field, got, want) in [
        ("alive", snap.alive, pre.alive),
        ("combat", snap.combat, pre.combat),
    ] {
        if got != want {
            ctx.fail(format!("{tag}: {field} changed by tick"));
        }
    }
    if u32::from(snap.class) != pre.class {
        ctx.fail(format!("{tag}: class {} != pre {}", snap.class, pre.class));
    }
    if snap.spirit_word != u32::try_from(pre.spirit.num).unwrap_or(u32::MAX) {
        ctx.fail(format!(
            "{tag}: spirit word {} != pre {}",
            snap.spirit_word, pre.spirit.num
        ));
    }
    if u32::from(snap.stand) != pre.stand {
        ctx.fail(format!("{tag}: stand {} != pre {}", snap.stand, pre.stand));
    }
    if snap.maxhp != pre.maxhp
        || snap.maxmana != pre.maxmana
        || snap.maxrage != pre.maxrage
        || snap.maxenergy != pre.maxenergy
    {
        ctx.fail(format!("{tag}: maxima changed by tick"));
    }
    if snap.auras != pre.poly.len() + pre.fx.len() {
        ctx.fail(format!(
            "{tag}: aura count {} != pre {}",
            snap.auras,
            pre.poly.len() + pre.fx.len()
        ));
    }
    // Endogenous post-state: exact integers, tolerant carry.
    for (field, got, want) in [
        ("hp", snap.hp, post.hp),
        ("mana", snap.mana, post.mana),
        ("rage", snap.rage, post.rage),
        ("energy", snap.energy, post.energy),
        ("t5", snap.t5, post.t5),
        ("t5spell", snap.t5spell, post.t5spell),
    ] {
        if got != want {
            ctx.fail(format!("{tag}: {field} {got} != golden {want}"));
        }
    }
    if snap.timer != post.timer {
        ctx.fail(format!(
            "{tag}: timer {} != golden {}",
            snap.timer, post.timer
        ));
    }
    check_close_scaled(
        ctx,
        &format!("{tag} carry"),
        f64::from(snap.carry),
        &post.carry,
        REL_TOL,
        pre5.hp_total.as_f64(),
    );
    // Fired wiring: a held living tick leaves the plain decrement;
    // the dead arm zeroes instead (fired ticks already diffed above).
    let plain = pre
        .timer
        .saturating_sub(i32::try_from(diff).unwrap_or(i32::MAX));
    if !pre.alive && snap.timer != 0 {
        ctx.fail(format!("{tag}: dead arm must zero the timer"));
    }
    if pre.alive && !fired && snap.timer != plain {
        ctx.fail(format!(
            "{tag}: held tick must leave timer at {plain}, got {}",
            snap.timer
        ));
    }
    if fired {
        check_knife(ctx, &format!("{tag} hp_total"), &pre5.hp_total);
        check_knife(ctx, &format!("{tag} hp_clamped"), &pre5.hp_clamped);
        check_knife(ctx, &format!("{tag} mana"), &pre5.mana);
        check_knife(ctx, &format!("{tag} rage"), &pre5.rage);
        check_knife(ctx, &format!("{tag} energy"), &pre5.energy);
    }
    // Boundary pins.
    match (trace, idx) {
        ("gate-boundary", 0) => ctx.hit("b-fire-hold", id),
        ("gate-boundary", 1) | ("fresh-priest", 2) => {
            ctx.hit("b-fire-exact", id);
        }
        ("deep-overshoot", 1) => ctx.hit("b-overshoot-phase", id),
        ("dead-countdown", 0) => ctx.hit("b-dead-countdown", id),
        ("five-flip", 0) => ctx.hit("b-flip-full", id),
        ("five-hold", 0) => ctx.hit("b-hold-interrupt", id),
        ("five-hold", 1) => ctx.hit("b-clear-1ms", id),
        ("five-chain", 0) => ctx.hit("b-interrupt-zero", id),
        ("five-chain", 1) => ctx.hit("exc-reg-2", id),
        ("poly-tick", 0) => ctx.hit("b-poly-max10", id),
        ("poly-tick", 1) => ctx.hit("exc-reg-3", id),
        ("neg-rate", 0) => ctx.hit("b-carry-neg", id),
        _ => {}
    }
}

// `creature_step` replay through the live `update_ai`.

struct CFixture {
    map: Map,
    guid: ObjectGuid,
}

fn setup_creature(kind: &str, seed: u64, guid_low: u32) -> Option<CFixture> {
    let infos = test_infos();
    let stores = Arc::new(trace_stores());
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(seed),
    );
    let player_guid = materialize(guid_low, &infos).unit.guid();
    let respawns = RespawnTimes::default();
    map.add_player(materialize(guid_low, &infos), &respawns, 0, 0);
    let pos = map.unit_position(player_guid)?;
    let entry = if kind == "null" {
        NULL_ENTRY
    } else {
        BEAST_ENTRY
    };
    let guid = map.summon_creature(entry, pos, player_guid, 0, 0)?;
    match kind {
        "pet" => {
            map.pets.insert(
                guid,
                PetState {
                    owner: ObjectGuid::EMPTY,
                    pet_number: 0,
                    pet_type: 0,
                    created_by_spell: 0,
                    react_state: 0,
                    command_state: 0,
                    commanded_victim: None,
                    action_bar: [(0, 0); 10],
                    spells: Vec::new(),
                    teach_spells: Vec::new(),
                    loyalty_points: 0,
                    training_points: 0,
                    reset_talents_cost: 0,
                    reset_talents_time: 0,
                    enabled: false,
                },
            );
        }
        "totem" => {
            map.totems.insert(
                guid,
                TotemState {
                    owner: ObjectGuid::EMPTY,
                    slot: None,
                    totem_spell_id: 0,
                    active: false,
                    duration_ms: None,
                    victim: ObjectGuid::EMPTY,
                },
            );
        }
        _ => {}
    }
    // Priming tick: build AI records with a zero diff (no regen arm
    // can fire on it), so per-step setup can write timer and flags.
    map.update_ai(0);
    let _ = map.drain_events();
    Some(CFixture { map, guid })
}

fn setup_creature_pre(
    ctx: &mut Ctx,
    tag: &str,
    fix: &mut CFixture,
    pre: &CState,
    step_zero: bool,
) -> bool {
    let guid = fix.guid;
    if step_zero {
        let Some(creature) = fix.map.creature_mut(guid) else {
            ctx.fail(format!("{tag}: fixture creature missing"));
            return false;
        };
        creature.unit.set_max_health(pre.maxhp);
        creature.unit.set_max_power(POWER_MANA, pre.maxmana);
        creature.unit.set_health(pre.hp);
        creature.unit.set_power(POWER_MANA, pre.mana);
        let Some(ai) = fix.map.ai.get_mut(&guid) else {
            ctx.fail(format!("{tag}: fixture ai missing after prime"));
            return false;
        };
        ai.regen_timer_ms = pre.timer;
    }
    let Some(ai) = fix.map.ai.get_mut(&guid) else {
        ctx.fail(format!("{tag}: fixture ai missing"));
        return false;
    };
    ai.in_combat = pre.combat;
    true
}

fn snapshot_creature(fix: &CFixture) -> Option<CState> {
    let creature = fix.map.creatures.get(&fix.guid)?;
    let ai = fix.map.ai.get(&fix.guid)?;
    Some(CState {
        timer: ai.regen_timer_ms,
        combat: ai.in_combat,
        hp: creature.unit.health(),
        maxhp: creature.unit.max_health(),
        mana: creature.unit.power(POWER_MANA),
        maxmana: creature.unit.max_power(POWER_MANA),
    })
}

fn check_cchain(ctx: &mut Ctx, trace: &str, steps: &[&Line]) {
    for pair in steps.windows(2) {
        let (Line::CreatureStep { post: prev, .. }, Line::CreatureStep { pre, idx, .. }) =
            (pair[0], pair[1])
        else {
            continue;
        };
        let tag = format!("chain {trace}:{idx}");
        for (field, got, want) in [
            ("timer", pre.timer, prev.timer),
            ("hp", pre.hp, prev.hp),
            ("mana", pre.mana, prev.mana),
        ] {
            if got != want {
                ctx.fail(format!("{tag}: pre.{field} {got} != prev post {want}"));
            }
        }
    }
}

#[allow(clippy::too_many_arguments)] // golden step shape
fn check_creature_step(
    ctx: &mut Ctx,
    fix: &mut CFixture,
    id: u32,
    trace: &str,
    idx: u32,
    kind: &str,
    diff: u32,
    pre: &CState,
    called: bool,
    fired: bool,
    post: &CState,
) {
    let tag = format!("creature_step {trace}:{idx} (id{id})");
    let want_called = matches!(kind, "pet" | "normal");
    if called != want_called {
        ctx.fail(format!("{tag}: golden called {called} vs kind '{kind}'"));
    }
    if !setup_creature_pre(ctx, &tag, fix, pre, idx == 0) {
        return;
    }
    fix.map.update_ai(diff);
    let Some(snap) = snapshot_creature(fix) else {
        ctx.fail(format!("{tag}: fixture creature missing after tick"));
        return;
    };
    for (field, got, want) in [
        ("timer", snap.timer, post.timer),
        ("hp", snap.hp, post.hp),
        ("maxhp", snap.maxhp, post.maxhp),
        ("mana", snap.mana, post.mana),
        ("maxmana", snap.maxmana, post.maxmana),
    ] {
        if got != want {
            ctx.fail(format!("{tag}: {field} {got} != golden {want}"));
        }
    }
    // The post combat flag is NOT diffed: the live combat loop owns
    // it (a victimless combat tick evades, `ai.rs` outside the regen
    // stub), while the model treats it as exogenous input. The stub
    // footprint (timer + pools) is what's pinned; golden post.combat
    // echoes pre by model construction.
    let _ = snap.combat;
    // Routing wiring: unrouted or in-combat steps freeze exactly.
    if (!want_called || pre.combat) && fired {
        ctx.fail(format!("{tag}: frozen arm must not fire"));
    }
    if want_called && !pre.combat {
        let expect_timer = if pre.timer <= diff {
            1000
        } else {
            pre.timer - diff
        };
        if snap.timer != expect_timer {
            ctx.fail(format!(
                "{tag}: routed timer {} != countdown {expect_timer}",
                snap.timer
            ));
        }
        if fired != (pre.timer <= diff) {
            ctx.fail(format!("{tag}: fired flag inconsistent with countdown"));
        }
    }
    match (trace, idx) {
        ("creature-cadence" | "creature-overshoot", _) => {
            ctx.hit("exc-reg-6", id);
        }
        ("creature-freeze", 0) => ctx.hit("exc-reg-7", id),
        ("creature-pet", 0) => ctx.hit("exc-reg-8", id),
        ("creature-totem", 0) => ctx.hit("exc-reg-9", id),
        _ => {}
    }
    if trace == "creature-cadence" && idx == 0 {
        ctx.hit("b-creature-999", id);
    }
    if trace == "creature-overshoot" && idx == 0 {
        ctx.hit("b-creature-flat", id);
    }
}

// Vector replays.

/// Standalone unit for the pure `UnitBase` vectors (class + spirit).
fn fresh_unit(
    ctx: &mut Ctx,
    tag: &str,
    class: u32,
    word: u32,
) -> Option<mangos_entities::unit::UnitBase> {
    use mangos_entities::object::ObjectBase;
    use mangos_entities::unit::{UnitBase, WorldObjectBase};
    use mangos_guid::TypeId;
    use mangos_protocol::update_data::ObjectUpdateFlags;
    use mangos_protocol::update_field_table::UNIT_END;
    use mangos_protocol::update_fields::TypeMask;
    let Ok(class_byte) = u8::try_from(class) else {
        ctx.fail(format!("{tag}: class {class} out of u8 range"));
        return None;
    };
    let Ok(word_i32) = i32::try_from(word) else {
        ctx.fail(format!("{tag}: word {word} out of i32 range"));
        return None;
    };
    let object = ObjectBase::new(
        TypeId::Player,
        TypeMask::OBJECT.union(TypeMask::UNIT),
        ObjectUpdateFlags(ObjectUpdateFlags::ALL),
        UNIT_END,
    );
    let mut unit = UnitBase::new(WorldObjectBase::new(object));
    unit.values()
        .set_byte(offsets::UNIT_FIELD_BYTES_0, 1, class_byte);
    unit.set_stat(STAT_SPIRIT, word_i32);
    Some(unit)
}

fn check_spirit(ctx: &mut Ctx, id: u32, hp: bool, class: u32, word: u32, out: &Rat) {
    let tag = format!(
        "{} id{id} (class {class} word {word})",
        if hp { "spirit_hp" } else { "spirit_mp" }
    );
    let Some(unit) = fresh_unit(ctx, &tag, class, word) else {
        return;
    };
    let rust = if hp {
        unit.regen_hp_per_spirit()
    } else {
        unit.regen_mp_per_spirit()
    };
    check_close(ctx, &tag, f64::from(rust), out, REL_TOL);
}

#[allow(clippy::too_many_arguments)] // golden vector shape
fn check_aura_sums(
    ctx: &mut Ctx,
    id: u32,
    fx: &[Fx],
    wanted: u32,
    misc: i32,
    has: bool,
    total: i32,
    bymisc: i32,
    mult: &Rat,
) {
    let tag = format!("aura_sums id{id} (wanted {wanted} misc {misc})");
    let caster = ObjectGuid::EMPTY;
    let auras: Vec<AuraHolder> = fx.iter().map(|e| fx_holder(e, caster)).collect();
    let got_has = has_aura_type(&auras, wanted);
    if got_has != has {
        ctx.fail(format!("{tag}: has {got_has} != golden {has}"));
    }
    let got_total = total_aura_modifier(&auras, wanted);
    if got_total != total {
        ctx.fail(format!("{tag}: total {got_total} != golden {total}"));
    }
    let got_bymisc = total_aura_modifier_by_misc(&auras, wanted, misc);
    if got_bymisc != bymisc {
        ctx.fail(format!("{tag}: bymisc {got_bymisc} != golden {bymisc}"));
    }
    let got_mult = total_aura_multiplier_by_misc(&auras, wanted, misc);
    check_close(
        ctx,
        &format!("{tag} mult"),
        f64::from(got_mult),
        mult,
        REL_TOL,
    );
}

#[allow(clippy::too_many_arguments)] // golden vector shape
fn check_mana_pair(
    ctx: &mut Ctx,
    id: u32,
    class: u32,
    word: u32,
    fx: &[Fx],
    base: &Rat,
    mult: &Rat,
    mp5: i32,
    pct: i32,
    full: &Rat,
    interrupt: &Rat,
) {
    let tag = format!("mana_pair id{id} (class {class} word {word})");
    let Some(mut unit) = fresh_unit(ctx, &tag, class, word) else {
        return;
    };
    unit.auras = fx.iter().map(|e| fx_holder(e, ObjectGuid::EMPTY)).collect();
    // Live inputs.
    let live_base = unit.regen_mp_per_spirit();
    check_close(
        ctx,
        &format!("{tag} base"),
        f64::from(live_base),
        base,
        REL_TOL,
    );
    let live_mult =
        total_aura_multiplier_by_misc(&unit.auras, aura_type::MOD_POWER_REGEN_PERCENT, 0);
    check_close(
        ctx,
        &format!("{tag} mult"),
        f64::from(live_mult),
        mult,
        REL_TOL,
    );
    let live_mp5 = total_aura_modifier_by_misc(&unit.auras, aura_type::MOD_POWER_REGEN, 0);
    if live_mp5 != mp5 {
        ctx.fail(format!("{tag}: mp5 {live_mp5} != golden {mp5}"));
    }
    let raw = total_aura_modifier(&unit.auras, aura_type::MOD_MANA_REGEN_INTERRUPT);
    let live_pct = if raw > 100 { 100 } else { raw };
    if live_pct != pct {
        ctx.fail(format!("{tag}: pct {live_pct} != golden {pct}"));
    }
    // Validated mirror of the inline composition, fed by LIVE values.
    let spirit_part = f64::from(live_base) * f64::from(live_mult);
    let fifths = f64::from(live_mp5) / 5.0;
    let mirror_full = fifths + spirit_part;
    let mirror_interrupt = fifths + spirit_part * f64::from(live_pct) / 100.0;
    check_close(ctx, &format!("{tag} full"), mirror_full, full, REL_TOL);
    check_close(
        ctx,
        &format!("{tag} interrupt"),
        mirror_interrupt,
        interrupt,
        REL_TOL,
    );
}

/// Shared player fixture for the private-fn vectors.
fn setup_vector_player(seed: u64) -> Fixture {
    setup_player(seed, 5000 + (seed as u32 % 1000))
}

fn set_unit_basics(
    ctx: &mut Ctx,
    tag: &str,
    fix: &mut Fixture,
    class: u32,
    word: u32,
    fx: &[Fx],
) -> bool {
    let guid = fix.guid;
    let Ok(class_byte) = u8::try_from(class) else {
        ctx.fail(format!("{tag}: class {class} out of u8 range"));
        return false;
    };
    let Ok(word_i32) = i32::try_from(word) else {
        ctx.fail(format!("{tag}: word {word} out of i32 range"));
        return false;
    };
    let Some(entry) = fix.map.players.get_mut(&guid) else {
        ctx.fail(format!("{tag}: fixture player missing"));
        return false;
    };
    let unit = &mut entry.player.unit;
    unit.values()
        .set_byte(offsets::UNIT_FIELD_BYTES_0, 1, class_byte);
    unit.set_stat(STAT_SPIRIT, word_i32);
    unit.auras = fx.iter().map(|e| fx_holder(e, guid)).collect();
    unit.death_state = DeathState::Alive;
    let flags = unit.values().get_u32(offsets::UNIT_FIELD_FLAGS);
    unit.values()
        .set_u32(offsets::UNIT_FIELD_FLAGS, flags & !UNIT_FLAG_IN_COMBAT);
    unit.values().set_byte(offsets::UNIT_FIELD_BYTES_1, 0, 0);
    unit.last_mana_use_timer_ms = 0;
    unit.last_mana_use_spell = 0;
    true
}

#[allow(clippy::too_many_arguments)] // golden vector shape
fn check_power_step(
    ctx: &mut Ctx,
    fix: &mut Fixture,
    id: u32,
    power: usize,
    cur: u32,
    max: u32,
    class: u32,
    word: u32,
    fx: &[Fx],
    rates: &Rates,
    armed: bool,
    add: &Rat,
    post: u32,
) {
    let tag = format!("power_step id{id} (power {power})");
    if power > POWER_ENERGY + 1 {
        ctx.fail(format!("{tag}: power {power} out of range"));
        return;
    }
    if !set_unit_basics(ctx, &tag, fix, class, word, fx) {
        return;
    }
    let guid = fix.guid;
    let entry = fix
        .map
        .players
        .get_mut(&guid)
        .expect("fixture player present");
    let player = &mut entry.player;
    player.unit.set_max_power(power, max);
    player.unit.set_power(power, cur);
    if armed {
        player.unit.set_last_mana_use(7);
    }
    let rr = rates_from_golden(rates);
    regenerate_power(player, power, rr);
    let got = player.unit.power(power);
    if got != post {
        ctx.fail(format!("{tag}: pool {got} != golden {post}"));
    }
    check_knife(ctx, &format!("{tag} add"), add);
    if add.num < 0 {
        ctx.hit("exc-reg-4", id);
    }
    if power == POWER_RAGE {
        if got > cur {
            ctx.fail(format!("{tag}: rage grew {cur} -> {got}"));
        }
        ctx.hit("exc-reg-5", id);
        if cur == 20 && got == 0 {
            ctx.hit("b-rage-floor-exact", id);
        }
    }
    if rates.iter().any(|(_, r)| r.num < 0) {
        ctx.hit("exc-reg-11", id);
    }
}

#[allow(clippy::too_many_arguments)] // golden vector shape
fn check_health_step(
    ctx: &mut Ctx,
    fix: &mut Fixture,
    id: u32,
    cur: u32,
    max: u32,
    carry_bits: u32,
    poly: bool,
    combat: bool,
    stand: u32,
    class: u32,
    word: u32,
    fx: &[Fx],
    rates: &Rates,
    total: &Rat,
    clamped: &Rat,
    hp: u32,
    carry_out: &Rat,
) {
    let tag = format!("health_step id{id}");
    if !set_unit_basics(ctx, &tag, fix, class, word, fx) {
        return;
    }
    let guid = fix.guid;
    let Ok(stand_byte) = u8::try_from(stand) else {
        ctx.fail(format!("{tag}: stand {stand} out of u8 range"));
        return;
    };
    let entry = fix
        .map
        .players
        .get_mut(&guid)
        .expect("fixture player present");
    let player = &mut entry.player;
    let flags = player.unit.values().get_u32(offsets::UNIT_FIELD_FLAGS);
    player.unit.values().set_u32(
        offsets::UNIT_FIELD_FLAGS,
        if combat {
            flags | UNIT_FLAG_IN_COMBAT
        } else {
            flags & !UNIT_FLAG_IN_COMBAT
        },
    );
    player
        .unit
        .values()
        .set_byte(offsets::UNIT_FIELD_BYTES_1, 0, stand_byte);
    player.unit.set_max_health(max);
    player.unit.set_health(cur);
    player.carry_health_regen = f32::from_bits(carry_bits);
    let rr = rates_from_golden(rates);
    regenerate_health(player, poly, rr);
    let got_hp = player.unit.health();
    if got_hp != hp {
        ctx.fail(format!("{tag}: hp {got_hp} != golden {hp}"));
    }
    check_close_scaled(
        ctx,
        &format!("{tag} carry"),
        f64::from(player.carry_health_regen),
        carry_out,
        REL_TOL,
        total.as_f64(),
    );
    if cur < max {
        check_knife(ctx, &format!("{tag} total"), total);
        check_knife(ctx, &format!("{tag} clamped"), clamped);
    }
    // EXC-REG-1 closed: apply seeds a nonzero food period, so the
    // coverage now pins contributing-period food on the fixed arm.
    if fx.iter().any(|e| e.t == aura_type::MOD_REGEN && e.per > 0) {
        ctx.hit("exc-reg-1", id);
    }
    if cur == max {
        ctx.hit("b-full-early", id);
    }
    if rates.iter().any(|(_, r)| r.num < 0) {
        ctx.hit("exc-reg-11", id);
    }
}

#[allow(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    clippy::fn_params_excessive_bools
)] // golden vector shape
fn check_regen_all(
    ctx: &mut Ctx,
    fix: &mut Fixture,
    id: u32,
    combat: bool,
    holders: &[PHold],
    fx: &[Fx],
    class: u32,
    word: u32,
    stand: u32,
    hp: u32,
    maxhp: u32,
    carry_bits: u32,
    mana: u32,
    maxmana: u32,
    rage: u32,
    maxrage: u32,
    energy: u32,
    maxenergy: u32,
    armed: bool,
    rates: &Rates,
    hg: bool,
    rg: bool,
    hp_out: u32,
    carry_out: &Rat,
    rage_out: u32,
    energy_out: u32,
    mana_out: u32,
    pre5: &Pre5,
) {
    let tag = format!("regen_all id{id}");
    check_rows(ctx, &tag, fix, holders);
    if !set_unit_basics(ctx, &tag, fix, class, word, fx) {
        return;
    }
    let guid = fix.guid;
    let Ok(stand_byte) = u8::try_from(stand) else {
        ctx.fail(format!("{tag}: stand {stand} out of u8 range"));
        return;
    };
    {
        let entry = fix
            .map
            .players
            .get_mut(&guid)
            .expect("fixture player present");
        let player = &mut entry.player;
        let flags = player.unit.values().get_u32(offsets::UNIT_FIELD_FLAGS);
        player.unit.values().set_u32(
            offsets::UNIT_FIELD_FLAGS,
            if combat {
                flags | UNIT_FLAG_IN_COMBAT
            } else {
                flags & !UNIT_FLAG_IN_COMBAT
            },
        );
        player
            .unit
            .values()
            .set_byte(offsets::UNIT_FIELD_BYTES_1, 0, stand_byte);
        // Poly holders join the aura list ahead of the effects.
        let mut auras: Vec<AuraHolder> = holders.iter().map(|ph| poly_holder(ph, guid)).collect();
        auras.append(&mut player.unit.auras);
        player.unit.auras = auras;
        player.unit.set_max_health(maxhp);
        player.unit.set_health(hp);
        player.unit.set_max_power(POWER_MANA, maxmana);
        player.unit.set_power(POWER_MANA, mana);
        player.unit.set_max_power(POWER_RAGE, maxrage);
        player.unit.set_power(POWER_RAGE, rage);
        player.unit.set_max_power(POWER_ENERGY, maxenergy);
        player.unit.set_power(POWER_ENERGY, energy);
        player.carry_health_regen = f32::from_bits(carry_bits);
        if armed {
            player.unit.set_last_mana_use(7);
        }
    }
    // Gate-input wiring: the live presence checks must see what the
    // golden gates ran on.
    let live_poly = fix.map.player_is_polymorphed(guid);
    let probe = fix.map.players.get(&guid).expect("fixture player present");
    let live_during = has_aura_type(&probe.player.unit.auras, aura_type::MOD_REGEN_DURING_COMBAT);
    let live_bonus = has_aura_type(
        &probe.player.unit.auras,
        aura_type::MOD_HEALTH_REGEN_IN_COMBAT,
    );
    let live_interrupt = has_aura_type(&probe.player.unit.auras, aura_type::INTERRUPT_REGEN);
    let want_health = !combat || live_during || live_bonus || live_poly;
    if hg != want_health {
        ctx.fail(format!(
            "{tag}: golden hg {hg} vs live inputs {want_health}"
        ));
    }
    let want_rage = !combat && !live_interrupt;
    if rg != want_rage {
        ctx.fail(format!("{tag}: golden rg {rg} vs live inputs {want_rage}"));
    }
    let rr = rates_from_golden(rates);
    let entry = fix
        .map
        .players
        .get_mut(&guid)
        .expect("fixture player present");
    let player = &mut entry.player;
    regenerate_all(player, live_poly, rr);
    let got_hp = player.unit.health();
    if got_hp != hp_out {
        ctx.fail(format!("{tag}: hp {got_hp} != golden {hp_out}"));
    }
    check_close_scaled(
        ctx,
        &format!("{tag} carry"),
        f64::from(player.carry_health_regen),
        carry_out,
        REL_TOL,
        pre5.hp_total.as_f64(),
    );
    for (field, got, want) in [
        ("rage", player.unit.power(POWER_RAGE), rage_out),
        ("energy", player.unit.power(POWER_ENERGY), energy_out),
        ("mana", player.unit.power(POWER_MANA), mana_out),
    ] {
        if got != want {
            ctx.fail(format!("{tag}: {field} {got} != golden {want}"));
        }
    }
    if hg && hp < maxhp {
        check_knife(ctx, &format!("{tag} hp_total"), &pre5.hp_total);
        check_knife(ctx, &format!("{tag} hp_clamped"), &pre5.hp_clamped);
    }
    if hg && rg {
        check_knife(ctx, &format!("{tag} rage"), &pre5.rage);
    }
    check_knife(ctx, &format!("{tag} mana"), &pre5.mana);
    check_knife(ctx, &format!("{tag} energy"), &pre5.energy);
}

fn check_five_arm(ctx: &mut Ctx, id: u32, spell: u32, timer: u32, spell_out: u32) {
    let tag = format!("five_sec_arm id{id} (spell {spell})");
    let Some(mut unit) = fresh_unit(ctx, &tag, 5, 100) else {
        return;
    };
    unit.set_last_mana_use(spell);
    if unit.last_mana_use_timer_ms != timer {
        ctx.fail(format!(
            "{tag}: timer {} != golden {timer}",
            unit.last_mana_use_timer_ms
        ));
    }
    if unit.last_mana_use_spell != spell_out {
        ctx.fail(format!(
            "{tag}: spell {} != golden {spell_out}",
            unit.last_mana_use_spell
        ));
    }
}

fn check_five_tick(
    ctx: &mut Ctx,
    id: u32,
    timer: u32,
    spell: u32,
    diff: u32,
    timer_out: u32,
    spell_out: u32,
) {
    let tag = format!("five_sec_tick id{id} ({timer},{spell},{diff})");
    let Some(mut unit) = fresh_unit(ctx, &tag, 5, 100) else {
        return;
    };
    unit.last_mana_use_timer_ms = timer;
    unit.last_mana_use_spell = spell;
    unit.update_last_mana_use(diff);
    if unit.last_mana_use_timer_ms != timer_out {
        ctx.fail(format!(
            "{tag}: timer {} != golden {timer_out}",
            unit.last_mana_use_timer_ms
        ));
    }
    if unit.last_mana_use_spell != spell_out {
        ctx.fail(format!(
            "{tag}: spell {} != golden {spell_out}",
            unit.last_mana_use_spell
        ));
    }
    if timer == 0 && spell != 0 {
        ctx.hit("b-stale-spell", id);
    }
    if timer > 0 && diff > timer {
        ctx.hit("exc-reg-2", id);
    }
}

fn check_five_read(ctx: &mut Ctx, id: u32, timer: u32, under: bool) {
    let tag = format!("five_sec_read id{id} (timer {timer})");
    let Some(mut unit) = fresh_unit(ctx, &tag, 5, 100) else {
        return;
    };
    unit.last_mana_use_timer_ms = timer;
    let got = unit.is_under_last_mana_use_effect();
    if got != under {
        ctx.fail(format!("{tag}: under {got} != golden {under}"));
    }
}

#[allow(clippy::too_many_arguments)] // golden vector shape
fn check_take_power(
    ctx: &mut Ctx,
    id: u32,
    spell: u32,
    power: u32,
    cost: u32,
    ex2: u32,
    arms: bool,
    timer: u32,
    spell_out: u32,
) {
    let tag = format!("take_power id{id} (spell {spell})");
    // Fresh map per cast: an executed instant arms the GCD, which
    // would deny the next probe.
    let mut fix = setup_player(9000 + u64::from(id), 6000 + id);
    let guid = fix.guid;
    // Cross-check the crafted spell against the golden extraction
    // inputs before casting.
    let entry = fix.map.stores.spells.get(spell).cloned();
    let Some(entry) = entry else {
        ctx.fail(format!("{tag}: spell {spell} missing from stores"));
        return;
    };
    if entry.power_type != power {
        ctx.fail(format!(
            "{tag}: store power {} != golden {power}",
            entry.power_type
        ));
    }
    if entry.attributes_ex2 != ex2 {
        ctx.fail(format!(
            "{tag}: store ex2 {:#x} != golden {:#x}",
            entry.attributes_ex2, ex2
        ));
    }
    let Ok(power_idx) = usize::try_from(power) else {
        ctx.fail(format!("{tag}: power {power} huge"));
        return;
    };
    {
        let probe = fix
            .map
            .players
            .get_mut(&guid)
            .expect("fixture player present");
        let max = probe.player.unit.max_power(power_idx);
        probe.player.unit.set_power(power_idx, max);
    }
    let before = fix
        .map
        .players
        .get(&guid)
        .expect("fixture player present")
        .player
        .unit
        .power(power_idx);
    let outcome = fix.map.cast_spell(
        guid,
        spell,
        CastTarget::SelfCast,
        CastOptions {
            skip_known: true,
            ..Default::default()
        },
    );
    if outcome != CastOutcome::Started {
        ctx.fail(format!("{tag}: cast outcome {outcome:?} != Started"));
        return;
    }
    let probe = fix.map.players.get(&guid).expect("fixture player present");
    let paid = before.saturating_sub(probe.player.unit.power(power_idx));
    if paid != cost {
        ctx.fail(format!("{tag}: paid {paid} != golden cost {cost}"));
    }
    let got_timer = probe.player.unit.last_mana_use_timer_ms;
    let got_spell = probe.player.unit.last_mana_use_spell;
    if got_timer != timer || got_spell != spell_out {
        ctx.fail(format!(
            "{tag}: five-sec ({got_timer},{got_spell}) != golden ({timer},{spell_out})"
        ));
    }
    if arms {
        ctx.hit("b-take-arms", id);
    } else if ex2 & DONT_BLOCK_MANA_REGEN != 0 {
        ctx.hit("b-take-flag", id);
    } else if cost == 0 {
        ctx.hit("b-take-zero", id);
    } else {
        ctx.hit("b-take-nonmana", id);
    }
}

fn check_poly(ctx: &mut Ctx, fix: &mut Fixture, id: u32, holders: &[PHold], poly: bool) {
    let tag = format!("poly id{id}");
    check_rows(ctx, &tag, fix, holders);
    let guid = fix.guid;
    let entry = fix
        .map
        .players
        .get_mut(&guid)
        .expect("fixture player present");
    entry.player.unit.auras = holders.iter().map(|ph| poly_holder(ph, guid)).collect();
    let got = fix.map.player_is_polymorphed(guid);
    if got != poly {
        ctx.fail(format!("{tag}: poly {got} != golden {poly}"));
    }
    if holders.iter().any(|ph| ph.spell == ARMOR_ROW) {
        ctx.hit("exc-reg-3", id);
    }
}

// Runner: parse, replay, count, pin, stabilize, report.

fn golden_path() -> PathBuf {
    if let Ok(path) = std::env::var("AZEROTH_GOLDENS") {
        return PathBuf::from(path);
    }
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    manifest
        .ancestors()
        .nth(3)
        .expect("workspace root")
        .join("lean/goldens/regen.jsonl")
}

fn oracle_bin() -> PathBuf {
    if let Ok(path) = std::env::var("AZEROTH_ORACLE_BIN") {
        return PathBuf::from(path);
    }
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    manifest
        .ancestors()
        .nth(3)
        .expect("workspace root")
        .join("lean/.lake/build/bin/oracle")
}

fn check_stability(ctx: &mut Ctx, golden_bytes: &[u8]) {
    let bin = oracle_bin();
    if !bin.exists() {
        if std::env::var("AZEROTH_ORACLE_REQUIRED").as_deref() == Ok("1") {
            ctx.fail(format!("oracle binary missing: {}", bin.display()));
        } else {
            eprintln!("warning: oracle binary missing, stability leg skipped");
        }
        return;
    }
    let lean_dir = bin.ancestors().nth(4).expect("lean dir").to_path_buf();
    match Command::new(&bin)
        .arg("regen")
        .current_dir(&lean_dir)
        .output()
    {
        Ok(out) => {
            if !out.status.success() {
                ctx.fail(format!("oracle regen exit {}", out.status));
            } else if out.stdout.as_slice() != golden_bytes {
                ctx.fail("fresh oracle regen emission differs from goldens".to_owned());
            }
        }
        Err(err) => ctx.fail(format!("run oracle {}: {err}", bin.display())),
    }
}

fn print_report(ctx: &Ctx, total: u32, per_fn: &BTreeMap<&str, u32>) {
    eprintln!("regen oracle: {total} lines");
    for (name, count) in per_fn {
        eprintln!("  {name}: {count}");
    }
    eprintln!(
        "  max scaled float err {:.3e} at {}",
        ctx.max_rel_err, ctx.max_rel_tag
    );
    if ctx.min_knife_dist.is_finite() {
        eprintln!(
            "  min knife distance {:.3e} at {}",
            ctx.min_knife_dist, ctx.min_knife_tag
        );
    } else {
        eprintln!("  min knife distance: none screened");
    }
    eprintln!("  pins hit: {}", ctx.pins.len());
    for (pin, hits) in &ctx.pins {
        eprintln!("    {pin}: {}", hits.join(","));
    }
    if !ctx.fails.is_empty() {
        eprintln!("  {} failure(s)", ctx.fails.len());
    }
}

#[test]
#[allow(clippy::too_many_lines)] // one replay block per golden fn
fn lean_regen_mixed_matches_rust() {
    let path = golden_path();
    let bytes = match std::fs::read(&path) {
        Ok(found) => found,
        Err(err) => panic!("read {}: {err}", path.display()),
    };
    let text = match String::from_utf8(bytes.clone()) {
        Ok(found) => found,
        Err(err) => panic!("goldens not UTF-8: {err}"),
    };
    let mut lines: Vec<Line> = Vec::new();
    let mut ctx = Ctx::new();
    for raw in text.lines() {
        let raw = raw.trim();
        if raw.is_empty() {
            continue;
        }
        let id = u32::try_from(lines.len()).unwrap_or(u32::MAX);
        match parse_line(raw).and_then(|val| parse_line_full(id, &val)) {
            Ok(line) => {
                if line.id() != id {
                    ctx.fail(format!("line {id}: id field is {}", line.id()));
                }
                lines.push(line);
            }
            Err(err) => ctx.fail(err),
        }
    }
    // Per-fn counts.
    let mut per_fn: BTreeMap<&str, u32> = BTreeMap::new();
    for line in &lines {
        *per_fn.entry(line.fname()).or_default() += 1;
    }
    for (name, want) in EXPECTED_PER_FN {
        let got = per_fn.get(name).copied().unwrap_or(0);
        if got != *want {
            ctx.fail(format!("fn {name}: expected {want} lines, got {got}"));
        }
    }
    if lines.len() as u32 != EXPECTED_TOTAL {
        ctx.fail(format!(
            "expected {EXPECTED_TOTAL} lines, got {}",
            lines.len()
        ));
    }
    // Player traces: one fresh machine per trace, steps in order.
    let mut trace_order: Vec<String> = Vec::new();
    for line in &lines {
        if let Line::RegenStep { trace, .. } = line
            && !trace_order.contains(trace)
        {
            trace_order.push(trace.clone());
        }
    }
    for (n, trace) in trace_order.iter().enumerate() {
        let steps: Vec<&Line> = lines
            .iter()
            .filter(|l| matches!(l, Line::RegenStep { trace: t, .. } if t == trace))
            .collect();
        check_pchain(&mut ctx, trace, &steps);
        let mut fix = setup_player(
            u64::try_from(n).unwrap_or(0) + 1,
            u32::try_from(n).unwrap_or(0) + 7,
        );
        for (k, step) in steps.iter().enumerate() {
            let Line::RegenStep {
                id,
                idx,
                diff,
                rates,
                pre,
                fired,
                post,
                pre5,
                ..
            } = step
            else {
                continue;
            };
            let want = u32::try_from(k).unwrap_or(u32::MAX);
            if *idx != want {
                ctx.fail(format!(
                    "{trace}: step index {idx} out of order (want {want})"
                ));
            }
            check_regen_step(
                &mut ctx, &mut fix, *id, trace, *idx, *diff, rates, pre, *fired, post, pre5,
            );
        }
    }
    // Creature traces: one fresh machine per trace (kind fixtures).
    let mut ctrace_order: Vec<String> = Vec::new();
    for line in &lines {
        if let Line::CreatureStep { trace, .. } = line
            && !ctrace_order.contains(trace)
        {
            ctrace_order.push(trace.clone());
        }
    }
    for (n, trace) in ctrace_order.iter().enumerate() {
        let steps: Vec<&Line> = lines
            .iter()
            .filter(|l| matches!(l, Line::CreatureStep { trace: t, .. } if t == trace))
            .collect();
        check_cchain(&mut ctx, trace, &steps);
        let Some(Line::CreatureStep { kind, .. }) = steps.first() else {
            ctx.fail(format!("{trace}: no creature steps"));
            continue;
        };
        let kind = kind.clone();
        let Some(mut fix) = setup_creature(
            &kind,
            u64::try_from(n).unwrap_or(0) + 101,
            u32::try_from(n).unwrap_or(0) + 107,
        ) else {
            ctx.fail(format!("{trace}: creature fixture failed"));
            continue;
        };
        for (k, step) in steps.iter().enumerate() {
            let Line::CreatureStep {
                id,
                idx,
                diff,
                pre,
                called,
                fired,
                post,
                ..
            } = step
            else {
                continue;
            };
            let want = u32::try_from(k).unwrap_or(u32::MAX);
            if *idx != want {
                ctx.fail(format!(
                    "{trace}: step index {idx} out of order (want {want})"
                ));
            }
            check_creature_step(
                &mut ctx, &mut fix, *id, trace, *idx, &kind, *diff, pre, *called, *fired, post,
            );
        }
    }
    // Vectors: shared fixtures (take-power gets fresh maps per cast).
    let mut vfix = setup_vector_player(5001);
    let mut pfix = setup_vector_player(5002);
    for line in &lines {
        match line {
            Line::Spirit {
                id,
                hp,
                class,
                word,
                out,
            } => check_spirit(&mut ctx, *id, *hp, *class, *word, out),
            Line::AuraSums {
                id,
                fx,
                wanted,
                misc,
                has,
                total,
                bymisc,
                mult,
            } => check_aura_sums(
                &mut ctx, *id, fx, *wanted, *misc, *has, *total, *bymisc, mult,
            ),
            Line::ManaPair {
                id,
                class,
                word,
                fx,
                base,
                mult,
                mp5,
                pct,
                full,
                interrupt,
            } => check_mana_pair(
                &mut ctx, *id, *class, *word, fx, base, mult, *mp5, *pct, full, interrupt,
            ),
            Line::PowerStep {
                id,
                power,
                cur,
                max,
                class,
                word,
                fx,
                rates,
                armed,
                add,
                post,
            } => check_power_step(
                &mut ctx, &mut vfix, *id, *power, *cur, *max, *class, *word, fx, rates, *armed,
                add, *post,
            ),
            Line::HealthStep {
                id,
                cur,
                max,
                carry_bits,
                poly,
                combat,
                stand,
                class,
                word,
                fx,
                rates,
                total,
                clamped,
                hp,
                carry_out,
            } => check_health_step(
                &mut ctx,
                &mut vfix,
                *id,
                *cur,
                *max,
                *carry_bits,
                *poly,
                *combat,
                *stand,
                *class,
                *word,
                fx,
                rates,
                total,
                clamped,
                *hp,
                carry_out,
            ),
            Line::RegenAll {
                id,
                combat,
                holders,
                fx,
                class,
                word,
                stand,
                hp,
                maxhp,
                carry_bits,
                mana,
                maxmana,
                rage,
                maxrage,
                energy,
                maxenergy,
                armed,
                rates,
                hg,
                rg,
                hp_out,
                carry_out,
                rage_out,
                energy_out,
                mana_out,
                pre5,
            } => check_regen_all(
                &mut ctx,
                &mut vfix,
                *id,
                *combat,
                holders,
                fx,
                *class,
                *word,
                *stand,
                *hp,
                *maxhp,
                *carry_bits,
                *mana,
                *maxmana,
                *rage,
                *maxrage,
                *energy,
                *maxenergy,
                *armed,
                rates,
                *hg,
                *rg,
                *hp_out,
                carry_out,
                *rage_out,
                *energy_out,
                *mana_out,
                pre5,
            ),
            Line::FiveArm {
                id,
                spell,
                timer,
                spell_out,
            } => check_five_arm(&mut ctx, *id, *spell, *timer, *spell_out),
            Line::FiveTick {
                id,
                timer,
                spell,
                diff,
                timer_out,
                spell_out,
            } => check_five_tick(&mut ctx, *id, *timer, *spell, *diff, *timer_out, *spell_out),
            Line::FiveRead { id, timer, under } => {
                check_five_read(&mut ctx, *id, *timer, *under);
            }
            Line::TakePower {
                id,
                spell,
                power,
                cost,
                ex2,
                arms,
                timer,
                spell_out,
            } => check_take_power(
                &mut ctx, *id, *spell, *power, *cost, *ex2, *arms, *timer, *spell_out,
            ),
            Line::Poly { id, holders, poly } => {
                check_poly(&mut ctx, &mut pfix, *id, holders, *poly);
            }
            Line::RegenStep { .. } | Line::CreatureStep { .. } => {}
        }
    }
    for pin in [
        "exc-reg-1",
        "exc-reg-2",
        "exc-reg-3",
        "exc-reg-4",
        "exc-reg-5",
        "exc-reg-6",
        "exc-reg-7",
        "exc-reg-8",
        "exc-reg-9",
        "exc-reg-11",
        "b-fire-hold",
        "b-fire-exact",
        "b-overshoot-phase",
        "b-dead-countdown",
        "b-flip-full",
        "b-hold-interrupt",
        "b-clear-1ms",
        "b-interrupt-zero",
        "b-stale-spell",
        "b-rage-floor-exact",
        "b-poly-max10",
        "b-carry-neg",
        "b-full-early",
        "b-take-arms",
        "b-take-flag",
        "b-take-zero",
        "b-take-nonmana",
        "b-creature-999",
        "b-creature-flat",
    ] {
        if ctx.pins.get(pin).is_none_or(Vec::is_empty) {
            ctx.fail(format!("pin {pin} never hit"));
        }
    }
    print_report(&ctx, lines.len() as u32, &per_fn);
    check_stability(&mut ctx, &bytes);
    assert!(
        ctx.fails.is_empty(),
        "{} failure(s):\n{}",
        ctx.fails.len(),
        ctx.fails.join("\n")
    );
}
