//! Differential trace test: Lean timer golden traces vs the real machines.
//!
//! Lean pilot timers seam, slice W3-s4. The Lean oracle
//! (`lean/AzerothSpec/TimerGen.lean`, driven as `lake exe oracle
//! timer-trace`) emits one JSON object per line pinning a scripted
//! timer step to the model's FULL post-step state; this test replays
//! every step through the real `Map` machines and diffs. The
//! checked-in copy lives at `lean/goldens/tmr.jsonl`.
//!
//! No production code is touched: this file (plus its one `#[cfg(test)]`
//! `mod` line) is the whole Rust side, and the oracle is driven
//! exe-over-pipes/JSON only (no `@[extern]` FFI anywhere on this
//! path). The test lives in-crate (not in `tests/`) because the
//! machine state under test (`attack_timers`, `casts`,
//! `pending_triggered`, `auras`, `now_ms`, power pools) is
//! `pub(crate)` with no public getters by design.
//!
//! Five step families share one golden file (sequential ids):
//!
//! * `swing_step` replays through the real [`Map::update_ai`]
//!   (decrement for every unit, then the real melee step) or the real
//!   [`Map::attack_start`] (entry steps), and diffs both timers plus
//!   the derived swung/stopped flags at every step. Swung-ness is
//!   derived soundly: with reset intervals >= 1, a post-step timer
//!   equal to its interval with a saturated pre-step remainder of 0
//!   proves a swing (an idle step leaves 0 behind instead).
//! * `haste_step` installs exactly the listed fabricated haste
//!   holders and calls the real [`Map::refresh_attack_speed`], then
//!   compares pcts + fields as EXACT rationals reconstructed from
//!   `f32` bits. Amounts are exact-binary-chosen, so any rounding
//!   fails loudly.
//! * `cast_step` replays starts through the real [`Map::cast_spell`],
//!   ticks through the real [`Map::update_casts`] (slot + pending),
//!   pushes through the real [`Map::deal_damage`] (which routes to
//!   `delay_spell_at_damage`), cancels through the real
//!   [`Map::cancel_cast`], and diffs slot + pending + pools +
//!   CS-9 holders at every step. Push damage legitimately chips the
//!   health pool, so health is restored to the golden value after
//!   each push and diffed exactly on non-push steps (push traces
//!   never drain; drain traces never push).
//! * `aura_step` replays applies through the real
//!   [`Map::apply_aura_by_id`], ticks through the real
//!   [`Map::update_auras`], and diffs holders + per-effect
//!   (timer, ticks) + the expired set at every step. Consumed tick
//!   payloads are verified via the firing set (effects whose
//!   `periodic_ticks` advanced); removal ORDER is asserted as a set
//!   (order is unobservable in final state — pinned by theorems +
//!   code refs instead).
//! * `phase_step` replays through the real [`Map::tick`] (full
//!   map update) and diffs the composed swing + cast + aura state,
//!   pinning the AU-6 order behaviorally: a cast executing this tick
//!   still blocks this tick's swing, and its applied aura ticks in
//!   this tick's aura phase.
//!
//! Named divergence pins (hit lists asserted non-empty at the end;
//! the Lean model matches the Rust side of every EXC, so these pin
//! behavior, not divergence): EXC-TMR-1 (two-timer structure +
//! ranged-field rescale), -2 CLOSED by JEF-542 (separation: main
//! swings, ready off-hand pushed to 200), -5 (entry
//! keeps main, delays offhand), -6 (ready timer stays 0 out of range),
//! -7 CLOSED by JEF-543 (facing gate; legacy rows stage behind and
//! suppress, faced twins stage ahead and swing),
//! -9/-10 (cast time equals the DBC row, unscaled), -11 (triggered
//! keeps its cast time on the pending list), -14 (ranged haste does
//! not move cast time), -15 (shorten reaches exactly target-then-
//! owner, decoys untouched), -18 (channeled-spell holder ticks in
//! the general pass), -19 (raw 0 gives permanent), -20 (100 ms
//! duration stays 100), -21 (refresh keeps tick phase), -25
//! (modded duration <= 0 suppresses), -26 (timer-0-listed spell
//! starts at a full period). Schedule-purity hits cover -3/-4
//! (no haste/extra swing ever observed off-schedule); -12 (rank
//! term needs chain data), -13 (charge drop on zero-base),
//! -16 (field-reset visibility), -17 (duration read point),
//! -22/-27 (combo state), -23 (heartbeat absence), -24-over-strip
//! are code pins only, noted in `agent-docs/spec-mapping.md`. Of the two
//! W3-s2 parity candidates, JEF-321 is closed (off-hand swings
//! independently, proven by PIN-321) and JEF-322 is closed
//! (unlimited-range channels drain and decrement, proven by
//! PIN-322). The W3-s4 with-holders finding JEF-323 is closed
//! too (shortened-to-zero removes the matching holders, decoy
//! survives, proven by PIN-323).
//!
//! Layout: `AZEROTH_GOLDENS` overrides the golden file (default:
//! `lean/goldens/tmr.jsonl` beside the workspace root, located via
//! `CARGO_MANIFEST_DIR`). When the oracle binary is present
//! (`AZEROTH_ORACLE_BIN`, default
//! `lean/.lake/build/bin/oracle`) the test additionally re-emits
//! fresh timer traces over pipes and requires byte-identical output
//! (emitter stability); otherwise that leg is skipped with a warning
//! unless `AZEROTH_ORACLE_REQUIRED=1`, in which case absence fails.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;

use mangos_db::character_load::{CharacterLoad, CharacterRow};
use mangos_entities::aura::{AuraEffectState, AuraHolder};
use mangos_entities::player::{MAX_MONEY_AMOUNT, MaterializeInputs, Player, RestRates};
use mangos_guid::ObjectGuid;
use mangos_protocol::update_field_table::offsets;
use mangos_spells::defines::{aura as aura_type, effect, power, spellmod};
use mangos_spells::entry::{CastTimeEntry, DurationEntry, RangeEntry, SpellEffectData, SpellEntry};
use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
use mangos_world_data::player_info::{
    PlayerClassLevelInfo, PlayerCreateInfo, PlayerInfos, PlayerLevelInfo,
};
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons};

use crate::WorldRng;
use crate::map::{Map, MapConfig};
use crate::spells::{CastOptions, CastOutcome, CastTarget};
use crate::stores::WorldStores;

/// Expected golden-step count. Bump together with the generator.
const EXPECTED_STEPS: u32 = 161;

/// Caster level in the fixture (matches `MaterializeInputs` level 60
/// and the Lean `casterLevel := 60`).
const FIXTURE_LEVEL: u32 = 60;

/// `now_unix` passed to [`Map::tick`] (fixed; the timer seam never
/// reads wall-clock time).
const TICK_UNIX: u64 = 1_800_000_000;

// Minimal JSON parser (objects, arrays, strings, integers, booleans,
// null). The schema has no floats; the parser rejects them so
// emitter drift fails loudly.

/// Parsed JSON value.
#[derive(Debug, Clone)]
enum Json {
    Str(String),
    Int(i128),
    Bool(bool),
    Null,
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
            Some(b'n') => self.parse_null().map(|()| Json::Null),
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

    fn parse_null(&mut self) -> Result<(), String> {
        if self.bytes[self.pos..].starts_with(b"null") {
            self.pos += 4;
            return Ok(());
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
// missing key or mistyped value fails the step, never panics.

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

fn as_i32(val: &Json, what: &str) -> Result<i32, String> {
    let n = as_int(val, what)?;
    i32::try_from(n).map_err(|_| format!("{what} out of i32 range: {n}"))
}

fn as_usize(val: &Json, what: &str) -> Result<usize, String> {
    let n = as_int(val, what)?;
    usize::try_from(n).map_err(|_| format!("{what} out of usize range: {n}"))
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

/// An exact rational from a `{"num": "I", "den": "D"}` decimal-string
/// pair (mirrors `AzerothSpec.Gen.jRat`).
fn as_rat(val: &Json, what: &str) -> Result<(i128, i128), String> {
    let obj = as_obj(val, what)?;
    let num = as_str(get(obj, "num")?, &format!("{what}.num"))?;
    let den = as_str(get(obj, "den")?, &format!("{what}.den"))?;
    let num: i128 = num
        .parse()
        .map_err(|err| format!("{what}.num bad integer '{num}': {err}"))?;
    let den: i128 = den
        .parse()
        .map_err(|err| format!("{what}.den bad integer '{den}': {err}"))?;
    if den <= 0 {
        return Err(format!("{what}.den not positive: {den}"));
    }
    Ok((num, den))
}

/// Exact value of IEEE-754 binary32 bits as a reduced `(num, den)`
/// pair with `den > 0` (mirrors `AzerothSpec.Gen.f32ToRat`;
/// non-finite bits are rejected — no golden uses them).
fn f32_to_rat(bits: u32) -> Result<(i128, i128), String> {
    let sign = (bits >> 31) & 1;
    let exp = (bits >> 23) & 0xff;
    let frac = bits & 0x7f_ffff;
    if exp == 255 {
        return Err(format!("non-finite f32 bits {bits}"));
    }
    let mant: i128 = if exp == 0 {
        i128::from(frac)
    } else {
        i128::from((1 << 23) | frac)
    };
    if mant == 0 {
        return Ok((0, 1));
    }
    let biased = i32::try_from(exp).map_err(|_| format!("f32 bits {bits} outside golden scope"))?;
    let shift: i32 = if exp == 0 { -149 } else { biased - 150 };
    // Scope guard: goldens use ordinary magnitudes only (no
    // subnormals, no huge exponents); anything else fails loudly
    // instead of overflowing the shift.
    if !(-150..=100).contains(&shift) {
        return Err(format!("f32 bits {bits} outside golden scope"));
    }
    let (mut num, mut den): (i128, i128) = if shift < 0 {
        let mag = shift.unsigned_abs();
        let tz = mant.trailing_zeros().min(mag);
        let rem = mag - tz;
        if rem > 100 {
            return Err(format!("f32 bits {bits} outside golden scope"));
        }
        (mant >> tz, 1i128 << rem)
    } else {
        (mant * (1i128 << (shift as u32)), 1)
    };
    if sign == 1 {
        num = -num;
    }
    if num == 0 {
        return Ok((0, 1));
    }
    let mut a = num.abs();
    let mut b = den;
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    num /= a;
    den /= a;
    Ok((num, den))
}

/// A float input `{"bits","num","den","label"}`: the label re-parses
/// to the same bits (so a wrong constant fails loudly), and the
/// exact value of the bits equals the carried `num`/`den`.
fn as_float(val: &Json, what: &str) -> Result<(u32, (i128, i128)), String> {
    let obj = as_obj(val, what)?;
    let bits = as_u32(get(obj, "bits")?, &format!("{what}.bits"))?;
    let label = as_str(get(obj, "label")?, &format!("{what}.label"))?;
    let reparsed: f32 = label
        .parse()
        .map_err(|err| format!("{what}.label bad float '{label}': {err}"))?;
    if reparsed.to_bits() != bits {
        return Err(format!(
            "{what}.label '{label}' parses to bits {}, not {bits}",
            reparsed.to_bits()
        ));
    }
    let exact = f32_to_rat(bits)?;
    let carried = as_rat(val, what)?;
    if exact != carried {
        return Err(format!(
            "{what} bits {bits} exact {exact:?} != carried {carried:?}"
        ));
    }
    Ok((bits, exact))
}

// Fixture: spell stand-ins shared with the Lean fixture tables by id
// (see `TimerGen.lean`). All stand-ins are costless and cooldown-
// free; effectless ones default an effectless spell to the
// caster-targeted arm.

// Cast fixtures.
const T1: u32 = 9811;
const T2: u32 = 9812;
const T3: u32 = 9813;
const T4: u32 = 9814;
const T5: u32 = 9815;
const T6: u32 = 9816;
const T7: u32 = 9817;
const T8: u32 = 9818;
const T9: u32 = 9819;
const T10: u32 = 9820;
const T11: u32 = 9821;
const T12: u32 = 9822;
const T13: u32 = 9823;
const T14: u32 = 9824;
const T16: u32 = 9826;
const T17: u32 = 9827;
const T18: u32 = 9828;
// Aura fixtures.
const A1: u32 = 9841;
const A2: u32 = 9842;
const A3: u32 = 9843;
const A4: u32 = 9844;
const A5: u32 = 9845;
const A6: u32 = 7057;
const A7A: u32 = 9847;
const A7B: u32 = 9848;
const A7C: u32 = 9849;
const A8: u32 = 9850;
const A9: u32 = 9851;
const A10: u32 = 9852;
const A11: u32 = 9853;
const A12: u32 = 9854;
const A13: u32 = 9855;
const A14: u32 = 9856;
const A15: u32 = 8145;
// Haste/mod sources.
const HASTE_SRC: u32 = 9830;
const MODSRC_ACT: u32 = 9861;
const MODSRC_DUR: u32 = 9862;
/// Creature template entry for the creature unit.
const VICTIM_ENTRY: u32 = 9402;

/// `SpellCastTimes` indices for the fixture cast times.
const CT_2000: u32 = 601;
const CT_10000: u32 = 602;
const CT_1000: u32 = 603;
const CT_100: u32 = 604;
const CT_PERLEVEL: u32 = 605;
/// `SpellDuration` indices for the fixture durations.
const DUR_3000: u32 = 701;
const DUR_5000: u32 = 702;
const DUR_1000A: u32 = 703;
const DUR_6000: u32 = 704;
const DUR_2500: u32 = 705;
const DUR_5000B: u32 = 706;
const DUR_1000B: u32 = 707;
const DUR_2000: u32 = 708;
const DUR_NEG1: u32 = 709;
const DUR_100: u32 = 710;
/// `SpellRange` indices for the fixture ranges.
const RANGE_10: u32 = 801;
const RANGE_30: u32 = 802;

/// Channeled attribute bit (`is_channeled`, `entry.rs:884`).
const ATTR_EX_CHANNELED: u32 = 0x0000_0004;
/// `DAMAGE_PUSHBACK` / `DAMAGE_CANCELS` interrupt bits.
const INT_PUSHBACK: u32 = 0x02;
const INT_CANCELS: u32 = 0x10;
/// Channel `DAMAGE_CHANNEL_DURATION` / `DAMAGE_CANCELS` bits.
const CHAN_DURATION: u32 = 0x0000_4000;
const CHAN_CANCELS: u32 = 0x0000_0002;
/// Unlimited-range channel marker.
const CHAN_NO_DIST_LIMIT: u32 = 0x008;
/// Fixed-damage marker: aura amounts skip Done bonuses, so applied
/// amounts equal base points deterministically.
const CUSTOM_FIXED_DAMAGE: u32 = 0x10;

/// Rogue family id + mask shared by modded aura stand-ins and their
/// sources (mirrors the cooldown-trace fixture).
const ROGUE_FAMILY: u32 = 8;
const ROGUE_MASK: u64 = 0x1;

fn timer_spell(id: u32) -> SpellEntry {
    SpellEntry {
        id,
        base_level: 1,
        ..Default::default()
    }
}

fn aura_effect(aura: u32, amplitude: u32, base_points: i32) -> SpellEffectData {
    SpellEffectData {
        effect: effect::APPLY_AURA,
        apply_aura_name: aura,
        amplitude,
        base_points,
        ..Default::default()
    }
}

#[allow(clippy::too_many_lines)]
fn trace_stores() -> WorldStores {
    let mut stores = WorldStores::empty();
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(vec![CreatureInfo {
        entry: VICTIM_ENTRY,
        display_id: [100, 0, 0, 0],
        display_probability: [100, 0, 0, 0],
        display_total_probability: 100,
        ..Default::default()
    }]);
    stores.display_addons =
        DisplayInfoAddons::from_creature_addons_for_tests(vec![CreatureDisplayInfoAddon {
            display_id: 100,
            ..Default::default()
        }]);
    // DBC rows.
    for (idx, cast, per, min) in [
        (CT_2000, 2000, 0, 0),
        (CT_10000, 10_000, 0, 0),
        (CT_1000, 1000, 0, 0),
        (CT_100, 100, 0, 0),
        (CT_PERLEVEL, 2000, 100, 0),
    ] {
        stores.spells.tables.cast_times.insert(
            idx,
            CastTimeEntry {
                cast_time: cast,
                cast_time_per_level: per,
                min_cast_time: min,
            },
        );
    }
    for (idx, dur, per, max) in [
        (DUR_3000, 3000, 0, 3000),
        (DUR_5000, 5000, 0, 5000),
        (DUR_1000A, 1000, 0, 1000),
        (DUR_6000, 6000, 0, 6000),
        (DUR_2500, 2500, 0, 2500),
        (DUR_5000B, 5000, 0, 5000),
        (DUR_1000B, 1000, 0, 1000),
        (DUR_2000, 2000, 0, 2000),
        (DUR_NEG1, -1, 0, -1),
        (DUR_100, 100, 0, 100),
    ] {
        stores.spells.tables.durations.insert(
            idx,
            DurationEntry {
                duration: dur,
                duration_per_level: per,
                max_duration: max,
            },
        );
    }
    for (idx, max) in [(RANGE_10, 10.0f32), (RANGE_30, 30.0f32)] {
        stores
            .spells
            .tables
            .ranges
            .insert(idx, RangeEntry { min: 0.0, max });
    }
    // Cast stand-ins.
    let timed = |id: u32, ct: u32, int_flags: u32| {
        let mut s = timer_spell(id);
        s.casting_time_index = ct;
        s.interrupt_flags = int_flags;
        s
    };
    let chan = |id: u32, dur: u32, chan_flags: u32| {
        let mut s = timer_spell(id);
        s.attributes_ex = ATTR_EX_CHANNELED;
        s.duration_index = dur;
        s.channel_interrupt_flags = chan_flags;
        s
    };
    let mut spells = vec![
        timed(T1, CT_2000, INT_PUSHBACK),
        timed(T2, CT_10000, INT_PUSHBACK),
        timed(T3, CT_2000, INT_PUSHBACK | INT_CANCELS),
        timed(T4, CT_2000, 0),
        timed(T13, CT_1000, 0),
        timed(T18, CT_PERLEVEL, 0),
        timer_spell(T17),
    ];
    {
        let mut t14 = timed(T14, CT_1000, 0);
        t14.attributes_ex = ATTR_EX_CHANNELED;
        t14.duration_index = DUR_3000;
        spells.push(t14);
    }
    spells.push(chan(T5, DUR_3000, CHAN_DURATION));
    spells.push(chan(T6, DUR_3000, CHAN_CANCELS));
    spells.push(chan(T7, DUR_3000, 0));
    {
        let mut t8 = chan(T8, DUR_5000, 0);
        t8.mana_per_second = 10;
        t8.power_type = power::MANA;
        spells.push(t8);
        let mut t9 = chan(T9, DUR_5000, 0);
        t9.mana_per_second = 10;
        t9.power_type = power::HEALTH;
        spells.push(t9);
        let mut t10 = chan(T10, DUR_5000, 0);
        t10.range_index = RANGE_10;
        spells.push(t10);
        let mut t11 = chan(T11, DUR_5000, 0);
        t11.range_index = RANGE_30;
        spells.push(t11);
        let mut t12 = chan(T12, DUR_5000, 0);
        t12.custom = CHAN_NO_DIST_LIMIT;
        // JEF-322: a 10-mana per-second cost so the nodist trace
        // proves drain as well as decrement (matches `fxT12`).
        t12.mana_per_second = 10;
        t12.power_type = power::MANA;
        spells.push(t12);
    }
    {
        // T16: 100 ms cast applying a periodic aura to self.
        let mut t16 = timed(T16, CT_100, 0);
        t16.duration_index = DUR_1000A;
        t16.custom = CUSTOM_FIXED_DAMAGE;
        t16.effects[0] = aura_effect(aura_type::PERIODIC_DAMAGE, 100, 10);
        spells.push(t16);
    }
    // Aura stand-ins (all fixed-amount).
    let aura = |id: u32, dur_idx: u32, aura: u32, amp: u32| {
        let mut s = timer_spell(id);
        s.duration_index = dur_idx;
        s.custom = CUSTOM_FIXED_DAMAGE;
        s.effects[0] = aura_effect(aura, amp, 10);
        s
    };
    spells.push(aura(A1, DUR_6000, aura_type::PERIODIC_DAMAGE, 2000));
    spells.push(aura(A2, DUR_2500, aura_type::PERIODIC_HEAL, 1000));
    spells.push(aura(A3, DUR_5000B, 29, 2000));
    spells.push(aura(A4, DUR_5000B, aura_type::DUMMY, 2000));
    {
        let mut a5 = aura(A5, 0, aura_type::PERIODIC_DAMAGE, 2000);
        a5.duration_index = 0; // missing row reads raw 0, clamped to
        // 300/300 by the ctor clamp (SpellAuras.cpp:6531-6543) —
        // NOT permanent (permanent is duration -1)
        spells.push(a5);
    }
    spells.push(aura(A6, DUR_5000B, aura_type::PERIODIC_TRIGGER_SPELL, 0));
    spells.push(aura(A7A, DUR_1000B, 29, 0));
    spells.push(aura(A7B, DUR_1000B, 29, 0));
    spells.push(aura(A7C, DUR_5000B, 29, 0));
    spells.push(aura(A8, DUR_5000B, aura_type::PERIODIC_DAMAGE, 2000));
    {
        let mut a9 = aura(A9, DUR_5000B, aura_type::PERIODIC_DAMAGE, 2000);
        a9.effects[0].effect = effect::PERSISTENT_AREA_AURA;
        spells.push(a9);
    }
    spells.push(aura(A10, DUR_2000, aura_type::PERIODIC_HEAL, 2000));
    spells.push(aura(A13, DUR_NEG1, aura_type::PERIODIC_DAMAGE, 2000));
    spells.push(aura(A14, DUR_100, aura_type::PERIODIC_HEAL, 100));
    spells.push(aura(A15, DUR_5000B, aura_type::PERIODIC_DAMAGE, 2000));
    // Modded aura stand-ins join the rogue family so the real
    // `apply_spell_mod` scan matches the installed holders.
    for (id, dur, amp) in [(A11, DUR_5000B, 2000), (A12, DUR_5000B, 2000)] {
        let mut s = aura(id, dur, aura_type::PERIODIC_DAMAGE, amp);
        s.spell_family_name = ROGUE_FAMILY;
        s.spell_family_flags = ROGUE_MASK;
        spells.push(s);
    }
    // Mod sources (existence only; matched by family + op).
    for id in [HASTE_SRC, MODSRC_ACT, MODSRC_DUR] {
        let mut entry = timer_spell(id);
        entry.spell_family_name = ROGUE_FAMILY;
        entry.effects[0].item_type = ROGUE_MASK;
        spells.push(entry);
    }
    for spell in spells {
        stores.spells.spells.insert(spell.id, spell);
    }
    stores
}

fn test_infos() -> PlayerInfos {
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
            name: format!("Tm{guid}"),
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

fn materialize(guid: u32, infos: &PlayerInfos) -> Player {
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
    /// Unit index 0 = P0 (caster/attacker), 1 = P1 (other), 2 = C
    /// (creature, cast traces only).
    guids: Vec<ObjectGuid>,
    /// Extra swing victim for entry-switch steps.
    extra: Option<ObjectGuid>,
}

fn setup(with_creature: bool, with_extra: bool, victim_behind: bool, seed: u64) -> Fixture {
    let infos = test_infos();
    let stores = Arc::new(trace_stores());
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(seed),
    );
    let respawns = mangos_world_data::spawn_support::RespawnTimes::default();
    map.add_player(materialize(7, &infos), &respawns, 0, 0);
    map.add_player(materialize(8, &infos), &respawns, 0, 0);
    let p0 = materialize(7, &infos).unit.guid();
    let p1 = materialize(8, &infos).unit.guid();
    assert!(p0.is_player() && p1.is_player());
    let base = map.unit_position(p0).expect("caster positioned");
    // P1 joins P0: behind the attacker for swing traces (EXC-TMR-7:
    // every swing lands with the victim out of the front arc), at
    // the caster's spot otherwise (distance 0).
    let p1pos = mangos_movement::movement_info::Position::new(
        if victim_behind { base.x - 3.0 } else { base.x },
        base.y,
        base.z,
        0.0,
    );
    map.teleport_unit_within_map(p1, p1pos);
    let mut guids = vec![p0, p1];
    if with_creature {
        let creature = map
            .summon_creature(VICTIM_ENTRY, base, p0, 0, 0)
            .expect("summon creature");
        guids.push(creature);
    }
    let extra = if with_extra {
        map.add_player(materialize(9, &infos), &respawns, 0, 0);
        let p2 = materialize(9, &infos).unit.guid();
        let p2pos =
            mangos_movement::movement_info::Position::new(base.x, base.y + 3.0, base.z, 0.0);
        map.teleport_unit_within_map(p2, p2pos);
        Some(p2)
    } else {
        None
    };
    let _ = map.drain_events();
    Fixture { map, guids, extra }
}

// Step parsing.

fn step_tag(id: u32, err: &str) -> String {
    format!("step id {id}: {err}")
}

#[derive(Debug, Clone)]
struct LeanCast {
    spell: u32,
    target: Option<usize>,
    remaining: i32,
    total: u32,
    triggered: bool,
    channeled: bool,
    channeling: bool,
    delay_count: u32,
    cost: i32,
}

fn parse_lean_cast(val: &Json, what: &str) -> Result<LeanCast, String> {
    let obj = as_obj(val, what)?;
    let target = match get(obj, "target")? {
        Json::Null => None,
        v => Some(as_usize(v, &format!("{what}.target"))?),
    };
    Ok(LeanCast {
        spell: as_u32(get(obj, "spell")?, &format!("{what}.spell"))?,
        target,
        remaining: as_i32(get(obj, "remaining")?, &format!("{what}.remaining"))?,
        total: as_u32(get(obj, "total")?, &format!("{what}.total"))?,
        triggered: as_bool(get(obj, "triggered")?, &format!("{what}.triggered"))?,
        channeled: as_bool(get(obj, "channeled")?, &format!("{what}.channeled"))?,
        channeling: as_bool(get(obj, "channeling")?, &format!("{what}.channeling"))?,
        delay_count: as_u32(get(obj, "delayCount")?, &format!("{what}.delayCount"))?,
        cost: as_i32(get(obj, "cost")?, &format!("{what}.cost"))?,
    })
}

#[derive(Debug, Clone)]
struct LeanPending {
    caster: usize,
    cast: LeanCast,
    present: bool,
}

fn parse_pending(val: &Json, what: &str) -> Result<LeanPending, String> {
    let obj = as_obj(val, what)?;
    Ok(LeanPending {
        caster: as_usize(get(obj, "caster")?, &format!("{what}.caster"))?,
        cast: parse_lean_cast(get(obj, "cast")?, &format!("{what}.cast"))?,
        present: as_bool(get(obj, "present")?, &format!("{what}.present"))?,
    })
}

#[derive(Debug, Clone)]
struct LeanEffect {
    aura_type: u32,
    amount: i32,
    misc: i32,
    period: u32,
    timer: i32,
    ticks: u32,
}

fn parse_effect(val: &Json, what: &str) -> Result<LeanEffect, String> {
    let obj = as_obj(val, what)?;
    Ok(LeanEffect {
        aura_type: as_u32(get(obj, "type")?, &format!("{what}.type"))?,
        amount: as_i32(get(obj, "amount")?, &format!("{what}.amount"))?,
        misc: as_i32(get(obj, "misc")?, &format!("{what}.misc"))?,
        period: as_u32(get(obj, "period")?, &format!("{what}.period"))?,
        timer: as_i32(get(obj, "timer")?, &format!("{what}.timer"))?,
        ticks: as_u32(get(obj, "ticks")?, &format!("{what}.ticks"))?,
    })
}

#[derive(Debug, Clone)]
struct LeanHolder {
    spell: u32,
    caster: usize,
    duration: i32,
    max_duration: i32,
    effects: Vec<Option<LeanEffect>>,
}

fn parse_holder(val: &Json, what: &str) -> Result<LeanHolder, String> {
    let obj = as_obj(val, what)?;
    let effects = as_arr(get(obj, "effects")?, &format!("{what}.effects"))?;
    let mut parsed = Vec::new();
    for (n, e) in effects.iter().enumerate() {
        match e {
            Json::Null => parsed.push(None),
            v => parsed.push(Some(parse_effect(v, &format!("{what}.effects[{n}]"))?)),
        }
    }
    Ok(LeanHolder {
        spell: as_u32(get(obj, "spell")?, &format!("{what}.spell"))?,
        caster: as_usize(get(obj, "caster")?, &format!("{what}.caster"))?,
        duration: as_i32(get(obj, "duration")?, &format!("{what}.duration"))?,
        max_duration: as_i32(get(obj, "maxDuration")?, &format!("{what}.maxDuration"))?,
        effects: parsed,
    })
}

#[derive(Debug, Clone)]
struct LeanTick {
    target: usize,
    caster: usize,
    spell: u32,
    aura_type: u32,
    amount: i32,
    effect_index: u32,
    misc: i32,
}

fn parse_tick(val: &Json, what: &str) -> Result<LeanTick, String> {
    let obj = as_obj(val, what)?;
    Ok(LeanTick {
        target: as_usize(get(obj, "target")?, &format!("{what}.target"))?,
        caster: as_usize(get(obj, "caster")?, &format!("{what}.caster"))?,
        spell: as_u32(get(obj, "spell")?, &format!("{what}.spell"))?,
        aura_type: as_u32(get(obj, "type")?, &format!("{what}.type"))?,
        amount: as_i32(get(obj, "amount")?, &format!("{what}.amount"))?,
        effect_index: as_u32(get(obj, "effectIndex")?, &format!("{what}.effectIndex"))?,
        misc: as_i32(get(obj, "misc")?, &format!("{what}.misc"))?,
    })
}

#[derive(Debug, Clone)]
#[allow(clippy::struct_excessive_bools)]
struct SwingStep {
    id: u32,
    trace: String,
    idx: u32,
    now: u32,
    diff: u32,
    action: String,
    reach: bool,
    occupied: bool,
    kill_v: bool,
    kill_a: bool,
    offhand: bool,
    main_bits: u32,
    off_bits: u32,
    timers: (u32, u32),
    main_swung: bool,
    off_swung: bool,
    stopped: bool,
    has_victim: bool,
    victim_alive: bool,
    attacker_alive: bool,
}

fn parse_swing(
    id: u32,
    inputs: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) -> Result<SwingStep, String> {
    let tag = |err: String| step_tag(id, &err);
    let timers = get(lean, "timers")
        .and_then(|v| as_obj(v, "timers"))
        .map_err(tag)?;
    let (main_bits, _) =
        as_float(get(inputs, "mainField").map_err(tag)?, "mainField").map_err(tag)?;
    let (off_bits, _) = as_float(get(inputs, "offField").map_err(tag)?, "offField").map_err(tag)?;
    Ok(SwingStep {
        id,
        trace: as_str(get(inputs, "trace").map_err(tag)?, "trace")
            .map_err(tag)?
            .to_owned(),
        idx: as_u32(get(inputs, "step").map_err(tag)?, "step").map_err(tag)?,
        now: as_u32(get(inputs, "now").map_err(tag)?, "now").map_err(tag)?,
        diff: as_u32(get(inputs, "diff").map_err(tag)?, "diff").map_err(tag)?,
        action: as_str(get(inputs, "action").map_err(tag)?, "action")
            .map_err(tag)?
            .to_owned(),
        reach: as_bool(get(inputs, "reach").map_err(tag)?, "reach").map_err(tag)?,
        occupied: as_bool(get(inputs, "occupied").map_err(tag)?, "occupied").map_err(tag)?,
        kill_v: as_bool(get(inputs, "killV").map_err(tag)?, "killV").map_err(tag)?,
        kill_a: as_bool(get(inputs, "killA").map_err(tag)?, "killA").map_err(tag)?,
        offhand: as_bool(get(inputs, "offhand").map_err(tag)?, "offhand").map_err(tag)?,
        main_bits,
        off_bits,
        timers: (
            as_u32(get(timers, "main").map_err(tag)?, "timers.main").map_err(tag)?,
            as_u32(get(timers, "off").map_err(tag)?, "timers.off").map_err(tag)?,
        ),
        main_swung: as_bool(get(lean, "mainSwung").map_err(tag)?, "mainSwung").map_err(tag)?,
        off_swung: as_bool(get(lean, "offSwung").map_err(tag)?, "offSwung").map_err(tag)?,
        stopped: as_bool(get(lean, "stopped").map_err(tag)?, "stopped").map_err(tag)?,
        has_victim: as_bool(get(lean, "hasVictim").map_err(tag)?, "hasVictim").map_err(tag)?,
        victim_alive: as_bool(get(lean, "victimAlive").map_err(tag)?, "victimAlive")
            .map_err(tag)?,
        attacker_alive: as_bool(get(lean, "attackerAlive").map_err(tag)?, "attackerAlive")
            .map_err(tag)?,
    })
}

#[derive(Debug, Clone)]
struct HasteStep {
    id: u32,
    trace: String,
    idx: u32,
    effects: Vec<(u32, i32)>,
    pcts: [(i128, i128); 3],
    fields: [(i128, i128); 3],
}

fn parse_haste(
    id: u32,
    inputs: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) -> Result<HasteStep, String> {
    let tag = |err: String| step_tag(id, &err);
    let effects = as_arr(get(inputs, "effects").map_err(tag)?, "effects").map_err(tag)?;
    let mut parsed = Vec::new();
    for (n, e) in effects.iter().enumerate() {
        let obj = as_obj(e, &format!("effects[{n}]")).map_err(tag)?;
        parsed.push((
            as_u32(get(obj, "type").map_err(tag)?, "effect.type").map_err(tag)?,
            as_i32(get(obj, "amt").map_err(tag)?, "effect.amt").map_err(tag)?,
        ));
    }
    let pcts = as_obj(get(lean, "pcts").map_err(tag)?, "pcts").map_err(tag)?;
    let fields = as_obj(get(lean, "fields").map_err(tag)?, "fields").map_err(tag)?;
    let rat = |obj: &BTreeMap<String, Json>, key: &str| -> Result<(i128, i128), String> {
        as_rat(get(obj, key).map_err(tag)?, key).map_err(tag)
    };
    Ok(HasteStep {
        id,
        trace: as_str(get(inputs, "trace").map_err(tag)?, "trace")
            .map_err(tag)?
            .to_owned(),
        idx: as_u32(get(inputs, "step").map_err(tag)?, "step").map_err(tag)?,
        effects: parsed,
        pcts: [rat(pcts, "main")?, rat(pcts, "off")?, rat(pcts, "ranged")?],
        fields: [
            rat(fields, "main")?,
            rat(fields, "off")?,
            rat(fields, "ranged")?,
        ],
    })
}

#[derive(Debug, Clone)]
#[allow(clippy::struct_excessive_bools)]
struct CastFx {
    id: u32,
    ct_missing: bool,
    ct: i32,
    per: i32,
    base: i32,
    mn: i32,
    pb: bool,
    cancels: bool,
    chan_dur: bool,
    chan_cancel: bool,
    chan: bool,
    dur: i32,
    mps: i32,
    mpsl: i32,
    power: u32,
    range_bits: u32,
    no_dist: bool,
}

fn parse_cast_fx(val: &Json, what: &str) -> Result<CastFx, String> {
    let obj = as_obj(val, what)?;
    let (range_bits, _) = as_float(get(obj, "range")?, &format!("{what}.range"))?;
    Ok(CastFx {
        id: as_u32(get(obj, "id")?, &format!("{what}.id"))?,
        ct_missing: as_bool(get(obj, "ctMissing")?, &format!("{what}.ctMissing"))?,
        ct: as_i32(get(obj, "ct")?, &format!("{what}.ct"))?,
        per: as_i32(get(obj, "per")?, &format!("{what}.per"))?,
        base: as_i32(get(obj, "base")?, &format!("{what}.base"))?,
        mn: as_i32(get(obj, "mn")?, &format!("{what}.mn"))?,
        pb: as_bool(get(obj, "pb")?, &format!("{what}.pb"))?,
        cancels: as_bool(get(obj, "cancels")?, &format!("{what}.cancels"))?,
        chan_dur: as_bool(get(obj, "chanDur")?, &format!("{what}.chanDur"))?,
        chan_cancel: as_bool(get(obj, "chanCancel")?, &format!("{what}.chanCancel"))?,
        chan: as_bool(get(obj, "chan")?, &format!("{what}.chan"))?,
        dur: as_i32(get(obj, "dur")?, &format!("{what}.dur"))?,
        mps: as_i32(get(obj, "mps")?, &format!("{what}.mps"))?,
        mpsl: as_i32(get(obj, "mpsl")?, &format!("{what}.mpsl"))?,
        power: as_u32(get(obj, "power")?, &format!("{what}.power"))?,
        range_bits,
        no_dist: as_bool(get(obj, "noDist")?, &format!("{what}.noDist"))?,
    })
}

#[derive(Debug, Clone)]
#[allow(clippy::struct_excessive_bools)]
struct CastStep {
    id: u32,
    trace: String,
    idx: u32,
    now: u32,
    action: String,
    diff: u32,
    spell: u32,
    triggered: bool,
    target: usize,
    dx_num: u32,
    dx_den: u32,
    dist: (i128, i128),
    self_hit: bool,
    resist: i32,
    kill_t: bool,
    fab_unit: usize,
    fab_holder: LeanHolder,
    caster: usize,
    fx: Option<CastFx>,
    slot: Option<LeanCast>,
    pending: Vec<LeanPending>,
    outcome: String,
    delay_eff: i32,
    due: u32,
    mana: u32,
    health: u32,
    alive1: bool,
    alive2: bool,
    holders0: Vec<LeanHolder>,
    holders1: Vec<LeanHolder>,
}

fn parse_cast(
    id: u32,
    inputs: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) -> Result<CastStep, String> {
    let tag = |err: String| step_tag(id, &err);
    let slot = match get(lean, "slot").map_err(tag)? {
        Json::Null => None,
        v => Some(parse_lean_cast(v, "slot").map_err(tag)?),
    };
    let pending_arr = as_arr(get(lean, "pending").map_err(tag)?, "pending").map_err(tag)?;
    let mut pending = Vec::new();
    for (n, e) in pending_arr.iter().enumerate() {
        pending.push(parse_pending(e, &format!("pending[{n}]")).map_err(tag)?);
    }
    let holders = |key: &str| -> Result<Vec<LeanHolder>, String> {
        let arr = as_arr(get(lean, key).map_err(tag)?, key).map_err(tag)?;
        let mut out = Vec::new();
        for (n, e) in arr.iter().enumerate() {
            out.push(parse_holder(e, &format!("{key}[{n}]")).map_err(tag)?);
        }
        Ok(out)
    };
    let fx = match get(inputs, "fx").map_err(tag)? {
        Json::Null => None,
        v => Some(parse_cast_fx(v, "fx").map_err(tag)?),
    };
    Ok(CastStep {
        id,
        trace: as_str(get(inputs, "trace").map_err(tag)?, "trace")
            .map_err(tag)?
            .to_owned(),
        idx: as_u32(get(inputs, "step").map_err(tag)?, "step").map_err(tag)?,
        now: as_u32(get(inputs, "now").map_err(tag)?, "now").map_err(tag)?,
        action: as_str(get(inputs, "action").map_err(tag)?, "action")
            .map_err(tag)?
            .to_owned(),
        diff: as_u32(get(inputs, "diff").map_err(tag)?, "diff").map_err(tag)?,
        spell: as_u32(get(inputs, "spell").map_err(tag)?, "spell").map_err(tag)?,
        triggered: as_bool(get(inputs, "triggered").map_err(tag)?, "triggered").map_err(tag)?,
        target: as_usize(get(inputs, "target").map_err(tag)?, "target").map_err(tag)?,
        dx_num: as_u32(get(inputs, "dxNum").map_err(tag)?, "dxNum").map_err(tag)?,
        dx_den: as_u32(get(inputs, "dxDen").map_err(tag)?, "dxDen").map_err(tag)?,
        dist: as_rat(get(inputs, "dist").map_err(tag)?, "dist").map_err(tag)?,
        self_hit: as_bool(get(inputs, "selfHit").map_err(tag)?, "selfHit").map_err(tag)?,
        resist: as_i32(get(inputs, "resist").map_err(tag)?, "resist").map_err(tag)?,
        kill_t: as_bool(get(inputs, "killT").map_err(tag)?, "killT").map_err(tag)?,
        fab_unit: as_usize(get(inputs, "fabUnit").map_err(tag)?, "fabUnit").map_err(tag)?,
        fab_holder: parse_holder(get(inputs, "fabHolder").map_err(tag)?, "fabHolder")
            .map_err(tag)?,
        caster: as_usize(get(inputs, "caster").map_err(tag)?, "caster").map_err(tag)?,
        fx,
        slot,
        pending,
        outcome: as_str(get(lean, "outcome").map_err(tag)?, "outcome")
            .map_err(tag)?
            .to_owned(),
        delay_eff: as_i32(get(lean, "delayEff").map_err(tag)?, "delayEff").map_err(tag)?,
        due: as_u32(get(lean, "due").map_err(tag)?, "due").map_err(tag)?,
        mana: as_u32(get(lean, "mana").map_err(tag)?, "mana").map_err(tag)?,
        health: as_u32(get(lean, "health").map_err(tag)?, "health").map_err(tag)?,
        alive1: as_bool(get(lean, "alive1").map_err(tag)?, "alive1").map_err(tag)?,
        alive2: as_bool(get(lean, "alive2").map_err(tag)?, "alive2").map_err(tag)?,
        holders0: holders("holders0")?,
        holders1: holders("holders1")?,
    })
}

#[derive(Debug, Clone)]
struct AuraFxEffect {
    aura_type: u32,
    amount: i32,
    misc: i32,
    amp: u32,
    flat: i32,
    pct: i32,
}

#[derive(Debug, Clone)]
struct AuraFx {
    id: u32,
    raw_dur: i32,
    dur_flat: i32,
    dur_pct: i32,
    effect: AuraFxEffect,
}

fn parse_aura_fx(val: &Json, what: &str) -> Result<AuraFx, String> {
    let obj = as_obj(val, what)?;
    let effect = as_obj(get(obj, "effect")?, &format!("{what}.effect"))?;
    Ok(AuraFx {
        id: as_u32(get(obj, "id")?, &format!("{what}.id"))?,
        raw_dur: as_i32(get(obj, "rawDur")?, &format!("{what}.rawDur"))?,
        dur_flat: as_i32(get(obj, "durFlat")?, &format!("{what}.durFlat"))?,
        dur_pct: as_i32(get(obj, "durPct")?, &format!("{what}.durPct"))?,
        effect: AuraFxEffect {
            aura_type: as_u32(get(effect, "type")?, &format!("{what}.effect.type"))?,
            amount: as_i32(get(effect, "amount")?, &format!("{what}.effect.amount"))?,
            misc: as_i32(get(effect, "misc")?, &format!("{what}.effect.misc"))?,
            amp: as_u32(get(effect, "amp")?, &format!("{what}.effect.amp"))?,
            flat: as_i32(get(effect, "flat")?, &format!("{what}.effect.flat"))?,
            pct: as_i32(get(effect, "pct")?, &format!("{what}.effect.pct"))?,
        },
    })
}

#[derive(Debug, Clone)]
struct AuraStep {
    id: u32,
    trace: String,
    idx: u32,
    now: u32,
    action: String,
    diff: u32,
    spell: u32,
    fab_holder: LeanHolder,
    fab_orphan: bool,
    kill_u: bool,
    fx: Option<AuraFx>,
    holders: Vec<LeanHolder>,
    ticks: Vec<LeanTick>,
    expired: Vec<u32>,
    orphan_removed: Vec<u32>,
    alive: bool,
    outcome: String,
}

fn parse_aura(
    id: u32,
    inputs: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) -> Result<AuraStep, String> {
    let tag = |err: String| step_tag(id, &err);
    let holders_arr = as_arr(get(lean, "holders").map_err(tag)?, "holders").map_err(tag)?;
    let mut holders = Vec::new();
    for (n, e) in holders_arr.iter().enumerate() {
        holders.push(parse_holder(e, &format!("holders[{n}]")).map_err(tag)?);
    }
    let ticks_arr = as_arr(get(lean, "ticks").map_err(tag)?, "ticks").map_err(tag)?;
    let mut ticks = Vec::new();
    for (n, e) in ticks_arr.iter().enumerate() {
        ticks.push(parse_tick(e, &format!("ticks[{n}]")).map_err(tag)?);
    }
    let idx_list = |key: &str| -> Result<Vec<u32>, String> {
        let arr = as_arr(get(lean, key).map_err(tag)?, key).map_err(tag)?;
        arr.iter().map(|v| as_u32(v, key).map_err(tag)).collect()
    };
    let fx = match get(inputs, "fx").map_err(tag)? {
        Json::Null => None,
        v => Some(parse_aura_fx(v, "fx").map_err(tag)?),
    };
    Ok(AuraStep {
        id,
        trace: as_str(get(inputs, "trace").map_err(tag)?, "trace")
            .map_err(tag)?
            .to_owned(),
        idx: as_u32(get(inputs, "step").map_err(tag)?, "step").map_err(tag)?,
        now: as_u32(get(inputs, "now").map_err(tag)?, "now").map_err(tag)?,
        action: as_str(get(inputs, "action").map_err(tag)?, "action")
            .map_err(tag)?
            .to_owned(),
        diff: as_u32(get(inputs, "diff").map_err(tag)?, "diff").map_err(tag)?,
        spell: as_u32(get(inputs, "spell").map_err(tag)?, "spell").map_err(tag)?,
        fab_holder: parse_holder(get(inputs, "fabHolder").map_err(tag)?, "fabHolder")
            .map_err(tag)?,
        fab_orphan: as_bool(get(inputs, "fabOrphan").map_err(tag)?, "fabOrphan").map_err(tag)?,
        kill_u: as_bool(get(inputs, "killU").map_err(tag)?, "killU").map_err(tag)?,
        fx,
        holders,
        ticks,
        expired: idx_list("expired")?,
        orphan_removed: idx_list("orphanRemoved")?,
        alive: as_bool(get(lean, "alive").map_err(tag)?, "alive").map_err(tag)?,
        outcome: as_str(get(lean, "outcome").map_err(tag)?, "outcome")
            .map_err(tag)?
            .to_owned(),
    })
}

#[derive(Debug, Clone)]
struct PhaseStep {
    id: u32,
    idx: u32,
    now: u32,
    diff: u32,
    timers: (u32, u32),
    main_swung: bool,
    off_swung: bool,
    slot: Option<LeanCast>,
    holders: Vec<LeanHolder>,
    ticks: Vec<LeanTick>,
    expired: Vec<u32>,
}

fn parse_phase(
    id: u32,
    inputs: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) -> Result<PhaseStep, String> {
    let tag = |err: String| step_tag(id, &err);
    let timers = get(lean, "timers")
        .and_then(|v| as_obj(v, "timers"))
        .map_err(tag)?;
    let slot = match get(lean, "slot").map_err(tag)? {
        Json::Null => None,
        v => Some(parse_lean_cast(v, "slot").map_err(tag)?),
    };
    let holders_arr = as_arr(get(lean, "holders").map_err(tag)?, "holders").map_err(tag)?;
    let mut holders = Vec::new();
    for (n, e) in holders_arr.iter().enumerate() {
        holders.push(parse_holder(e, &format!("holders[{n}]")).map_err(tag)?);
    }
    let ticks_arr = as_arr(get(lean, "ticks").map_err(tag)?, "ticks").map_err(tag)?;
    let mut ticks = Vec::new();
    for (n, e) in ticks_arr.iter().enumerate() {
        ticks.push(parse_tick(e, &format!("ticks[{n}]")).map_err(tag)?);
    }
    let expired_arr = as_arr(get(lean, "expired").map_err(tag)?, "expired").map_err(tag)?;
    let mut expired = Vec::new();
    for v in expired_arr {
        expired.push(as_u32(v, "expired").map_err(tag)?);
    }
    Ok(PhaseStep {
        id,
        idx: as_u32(get(inputs, "step").map_err(tag)?, "step").map_err(tag)?,
        now: as_u32(get(inputs, "now").map_err(tag)?, "now").map_err(tag)?,
        diff: as_u32(get(inputs, "diff").map_err(tag)?, "diff").map_err(tag)?,
        timers: (
            as_u32(get(timers, "main").map_err(tag)?, "timers.main").map_err(tag)?,
            as_u32(get(timers, "off").map_err(tag)?, "timers.off").map_err(tag)?,
        ),
        main_swung: as_bool(get(lean, "mainSwung").map_err(tag)?, "mainSwung").map_err(tag)?,
        off_swung: as_bool(get(lean, "offSwung").map_err(tag)?, "offSwung").map_err(tag)?,
        slot,
        holders,
        ticks,
        expired,
    })
}

// Replay helpers.

type Hits = HashMap<&'static str, Vec<String>>;

fn hit(hits: &mut Hits, key: &'static str, trace: &str, idx: u32) {
    hits.entry(key).or_default().push(format!("{trace}#{idx}"));
}

fn read_timers(map: &Map, guid: ObjectGuid) -> Result<(u32, u32), String> {
    map.unit_base(guid)
        .map(|u| {
            if u.attack_timers.len() != 2 {
                return Err(format!(
                    "attack_timers len {} != 2 (EXC-TMR-1 structure)",
                    u.attack_timers.len()
                ));
            }
            Ok((u.attack_timers[0], u.attack_timers[1]))
        })
        .ok_or_else(|| "missing unit base for timers".to_owned())?
}

/// The Rust `swing_time_ms` interval from field bits (mirrors
/// `ai.rs:2847-2857` for the swung derivation; the timer VALUES are
/// diffed directly, so this shapes only the flag).
fn swing_interval(bits: u32) -> u32 {
    let ms = f32::from_bits(bits);
    if ms > 0.0 { ms as u32 } else { 2000 }
}

fn lethal(
    map: &mut Map,
    attacker: ObjectGuid,
    victim: ObjectGuid,
    what: &str,
) -> Result<(), String> {
    map.deal_damage(attacker, victim, 999_999, false);
    if map.unit_is_alive(victim) {
        return Err(format!("{what}: victim still alive after lethal damage"));
    }
    Ok(())
}

// Swing replay.

fn swing_has_victim(trace: &str) -> bool {
    !matches!(trace, "swing-decrement" | "swing-entry")
}

fn swing_timer_init(trace: &str) -> (u32, u32) {
    match trace {
        "swing-decrement" => (2000, 1500),
        "swing-entry" => (1234, 567),
        "swing-blocked-cast" => (500, 0),
        _ => (0, 0),
    }
}

#[allow(clippy::too_many_lines)]
fn replay_swing(steps: &[SwingStep], hits: &mut Hits, seed: u64) -> Result<(), String> {
    let trace = steps[0].trace.clone();
    // Proposal A routing (JEF-543): legacy traces stage the victim
    // behind the attacker (unfaced); `*-faced` traces stage it ahead
    // (faced). The `setup` helper itself is untouched.
    let victim_behind = !trace.ends_with("-faced");
    let mut fix = setup(false, true, victim_behind, seed);
    let p0 = fix.guids[0];
    let p1 = fix.guids[1];
    let p2 = fix.extra.ok_or("swing setup missing extra victim")?;
    // Trace setup from step 0 + the hardcoded plan (a wrong plan
    // fails the step-0 post-state diff loudly).
    let s0 = &steps[0];
    {
        let unit = fix
            .map
            .unit_base_mut(p0)
            .ok_or("swing setup missing attacker base")?;
        unit.values()
            .set_u32(offsets::UNIT_FIELD_BASEATTACKTIME, s0.main_bits);
        unit.values()
            .set_u32(offsets::UNIT_FIELD_BASEATTACKTIME + 1, s0.off_bits);
    }
    fix.map
        .players
        .get_mut(&p0)
        .ok_or("swing setup missing attacker player")?
        .player
        .has_offhand_weapon = s0.offhand;
    if swing_has_victim(&trace) {
        fix.map.attack_start(p0, p1);
        let victim = fix
            .map
            .unit_base(p0)
            .and_then(|u| u.melee_victim)
            .ok_or("swing setup victim not set")?;
        if victim != p1 {
            return Err("swing setup victim is not P1".to_owned());
        }
    }
    {
        let (init_main, init_off) = swing_timer_init(&trace);
        let unit = fix
            .map
            .unit_base_mut(p0)
            .ok_or("swing setup missing attacker base")?;
        unit.attack_timers = [init_main, init_off];
    }
    hit(hits, "EXC-TMR-1", &trace, 0);
    for step in steps {
        if step.idx as usize >= steps.len() || steps[step.idx as usize].id != step.id {
            return Err(step_tag(step.id, "swing step index mismatch"));
        }
        // Field/offhand inputs are trace-constant; drift fails loudly.
        if step.main_bits != s0.main_bits
            || step.off_bits != s0.off_bits
            || step.offhand != s0.offhand
        {
            return Err(step_tag(step.id, "swing field/offhand drift within trace"));
        }
        fix.map.now_ms = step.now;
        let base = fix
            .map
            .unit_position(p0)
            .ok_or_else(|| step_tag(step.id, "attacker unpositioned"))?;
        // Reach setup: behind the attacker (in reach, unfaced) or
        // ahead of it (in reach, faced twins) or far away.
        let pos = mangos_movement::movement_info::Position::new(
            if step.reach {
                if victim_behind {
                    base.x - 3.0
                } else {
                    base.x + 3.0
                }
            } else {
                base.x + 100.0
            },
            base.y,
            base.z,
            0.0,
        );
        fix.map.teleport_unit_within_map(p1, pos);
        if fix.map.can_reach_melee(p0, p1) != step.reach {
            return Err(step_tag(step.id, "reach setup does not match golden reach"));
        }
        // Slot-occupied setup via a real long cast (T2, 10 s).
        let occupied_now = fix.map.casts.contains_key(&p0);
        if step.occupied && !occupied_now {
            let out = fix.map.cast_spell(
                p0,
                T2,
                CastTarget::Unit(p0),
                CastOptions {
                    skip_known: true,
                    ..Default::default()
                },
            );
            if out != CastOutcome::Started {
                return Err(step_tag(step.id, &format!("blocker cast failed: {out:?}")));
            }
        } else if !step.occupied && occupied_now {
            fix.map.cancel_cast(p0, true);
        }
        if fix.map.casts.contains_key(&p0) != step.occupied {
            return Err(step_tag(step.id, "occupied setup mismatch"));
        }
        // Victim at step start: death handling may clear it eagerly
        // during kill setup (before the melee arm runs), so the stop
        // derivation anchors here, not after setup.
        let step_start_victim = fix.map.unit_base(p0).and_then(|u| u.melee_victim);
        if step.kill_v {
            lethal(&mut fix.map, p0, p1, &step_tag(step.id, "swing killV"))
                .map_err(|e| step_tag(step.id, &e))?;
        }
        if step.kill_a {
            lethal(&mut fix.map, p1, p0, &step_tag(step.id, "swing killA"))
                .map_err(|e| step_tag(step.id, &e))?;
        }
        let pre_timers = read_timers(&fix.map, p0).map_err(|e| step_tag(step.id, &e))?;
        match step.action.as_str() {
            "tick" => fix.map.update_ai(step.diff),
            "enter-new" => fix.map.attack_start(p0, p1),
            "enter-switch" => fix.map.attack_start(p0, p2),
            other => return Err(step_tag(step.id, &format!("bad swing action '{other}'"))),
        }
        let post_timers = read_timers(&fix.map, p0).map_err(|e| step_tag(step.id, &e))?;
        if post_timers != step.timers {
            return Err(step_tag(
                step.id,
                &format!(
                    "timers {post_timers:?} != golden {:?} (pre {pre_timers:?}, diff {})",
                    step.timers, step.diff
                ),
            ));
        }
        let post_victim = fix.map.unit_base(p0).and_then(|u| u.melee_victim);
        if post_victim.is_some() != step.has_victim {
            return Err(step_tag(step.id, "hasVictim mismatch"));
        }
        if step.action == "enter-switch" && post_victim != Some(p2) {
            return Err(step_tag(step.id, "enter-switch victim is not P2"));
        }
        if fix.map.unit_is_alive(p1) != step.victim_alive {
            return Err(step_tag(step.id, "victimAlive mismatch"));
        }
        if fix.map.unit_is_alive(p0) != step.attacker_alive {
            return Err(step_tag(step.id, "attackerAlive mismatch"));
        }
        // Derived flags.
        let stopped_obs = step_start_victim.is_some() && post_victim.is_none();
        if stopped_obs != step.stopped {
            return Err(step_tag(
                step.id,
                &format!(
                    "stopped {stopped_obs} != golden {} (start {step_start_victim:?} post {post_victim:?})",
                    step.stopped
                ),
            ));
        }
        let interval_main = swing_interval(step.main_bits);
        let interval_off = swing_interval(step.off_bits);
        if interval_main == 0 || interval_off == 0 {
            return Err(step_tag(
                step.id,
                "zero swing interval breaks the derivation",
            ));
        }
        let (main_obs, off_obs) = if step.action == "tick" {
            let pre_dec = (
                pre_timers.0.saturating_sub(step.diff),
                pre_timers.1.saturating_sub(step.diff),
            );
            (
                post_timers.0 == interval_main && pre_dec.0 == 0,
                post_timers.1 == interval_off && pre_dec.1 == 0,
            )
        } else {
            (false, false)
        };
        if main_obs != step.main_swung {
            return Err(step_tag(step.id, "mainSwung mismatch"));
        }
        if off_obs != step.off_swung {
            return Err(step_tag(step.id, "offSwung mismatch"));
        }
        // Pins. EXC-TMR-7 retired by JEF-543 (facing gate landed;
        // the swung-step behind-victim check and its pin go away
        // with the exception — suppression goldens + the 543a probe
        // pin the gate now). TMR-3/TMR-4 schedule-purity hits stay,
        // now fed by the faced twins' swings.
        if step.main_swung || step.off_swung {
            hit(hits, "EXC-TMR-3", &trace, step.idx);
            hit(hits, "EXC-TMR-4", &trace, step.idx);
        }
        // EXC-TMR-2 was pinned here (both-ready same-tick double
        // swing); JEF-542 closes it — the push-out plus re-check
        // make same-tick double swing impossible, so no pin fires.
        // JEF-321 rekeyed to the faced twin (Proposal A): the legacy
        // swing-offhand trace now suppresses (unfaced), so the
        // independence shape lives on swing-offhand-faced idx1 with
        // the same (500, 1500) off-only expectation.
        if trace == "swing-offhand-faced" && step.idx == 1 {
            // JEF-321 (closed): off-hand swings alone while the
            // main hand is on cooldown.
            if post_timers != (500, 1500) || step.main_swung || !step.off_swung {
                return Err(step_tag(step.id, "JEF-321 independence shape broken"));
            }
            hit(hits, "PIN-321", &trace, step.idx);
        }
        if trace == "swing-entry" {
            hit(hits, "EXC-TMR-5", &trace, step.idx);
        }
        if !step.reach
            && step.action == "tick"
            && pre_timers.0.saturating_sub(step.diff) == 0
            && post_timers.0 == 0
        {
            hit(hits, "EXC-TMR-6", &trace, step.idx);
        }
        if step.action == "tick" {
            hit(hits, "EXC-TMR-1", &trace, step.idx);
        }
    }
    Ok(())
}

// Haste replay.

fn clear_haste_holders(map: &mut Map, guid: ObjectGuid) {
    if let Some(unit) = map.unit_base_mut(guid) {
        unit.auras.retain(|h| h.spell_id != HASTE_SRC);
    }
}

fn replay_haste(steps: &[HasteStep], hits: &mut Hits, seed: u64) -> Result<(), String> {
    // Aura-type id pins (the routing test below is meaningless if the
    // ids drift from the Lean table).
    if aura_type::MOD_ATTACKSPEED != 9
        || aura_type::MOD_MELEE_HASTE != 138
        || aura_type::MOD_RANGED_HASTE != 140
        || aura_type::MOD_RANGED_AMMO_HASTE != 141
    {
        return Err("haste aura-type ids drifted".to_owned());
    }
    let trace = steps[0].trace.clone();
    let mut fix = setup(false, false, false, seed);
    let p0 = fix.guids[0];
    // Deterministic initial state regardless of materialize defaults.
    {
        let unit = fix
            .map
            .unit_base_mut(p0)
            .ok_or("haste setup missing unit base")?;
        unit.mod_attack_speed_pct = [1.0, 1.0, 1.0];
        unit.values()
            .set_f32(offsets::UNIT_FIELD_BASEATTACKTIME, 2000.0);
        unit.values()
            .set_f32(offsets::UNIT_FIELD_BASEATTACKTIME + 1, 2000.0);
        unit.values()
            .set_f32(offsets::UNIT_FIELD_RANGEDATTACKTIME, 2000.0);
    }
    for step in steps {
        clear_haste_holders(&mut fix.map, p0);
        for (n, (aura, amount)) in step.effects.iter().enumerate() {
            let mut holder = AuraHolder::new(HASTE_SRC, p0, FIXTURE_LEVEL, -1, true, false);
            holder.effects[0] = Some(AuraEffectState {
                aura_type: *aura,
                amount: *amount,
                base_points: 0,
                period_ms: 0,
                periodic_timer: 0,
                periodic_ticks: 0,
                misc_value: 0,
                mod_charges: 0,
            });
            fix.map
                .unit_base_mut(p0)
                .ok_or_else(|| step_tag(step.id, "missing unit base"))?
                .auras
                .push(holder);
            let _ = n;
        }
        fix.map.refresh_attack_speed(p0);
        let unit = fix
            .map
            .unit_base(p0)
            .ok_or_else(|| step_tag(step.id, "missing unit base"))?;
        let pcts = unit.mod_attack_speed_pct;
        let fields = [
            offsets::UNIT_FIELD_BASEATTACKTIME,
            offsets::UNIT_FIELD_BASEATTACKTIME + 1,
            offsets::UNIT_FIELD_RANGEDATTACKTIME,
        ]
        .map(|f| fix.map.unit_value_u32(p0, f));
        for (slot, (pct, field)) in pcts.iter().zip(fields.iter()).enumerate() {
            let pct_rat = f32_to_rat(pct.to_bits()).map_err(|e| step_tag(step.id, &e))?;
            if pct_rat != step.pcts[slot] {
                return Err(step_tag(
                    step.id,
                    &format!(
                        "pct slot {slot}: {pct} ({pct_rat:?}) != golden {:?}",
                        step.pcts[slot]
                    ),
                ));
            }
            let field_rat = f32_to_rat(*field).map_err(|e| step_tag(step.id, &e))?;
            if field_rat != step.fields[slot] {
                return Err(step_tag(
                    step.id,
                    &format!(
                        "field slot {slot}: bits {field} ({field_rat:?}) != golden {:?}",
                        step.fields[slot]
                    ),
                ));
            }
        }
        hit(hits, "EXC-TMR-1", &trace, step.idx);
    }
    Ok(())
}

// Cast replay.

fn cast_pool_init(trace: &str) -> (u32, u32) {
    match trace {
        "cast-channel-drain" => (10, 100),
        "cast-channel-drain-health" => (100, 10),
        _ => (100, 100),
    }
}

#[derive(Debug, Clone, PartialEq)]
struct RustCast {
    spell: u32,
    target: Option<usize>,
    remaining: i32,
    total: u32,
    triggered: bool,
    channeled: bool,
    channeling: bool,
    delay_count: u32,
    cost: i32,
}

fn read_slot(
    map: &Map,
    guids: &[ObjectGuid],
    caster: ObjectGuid,
    id: u32,
) -> Result<Option<RustCast>, String> {
    let Some(cast) = map.casts.get(&caster) else {
        return Ok(None);
    };
    let target = match cast.target {
        CastTarget::Unit(g) => Some(
            guids
                .iter()
                .position(|u| *u == g)
                .ok_or_else(|| step_tag(id, "slot target is not a fixture unit"))?,
        ),
        CastTarget::SelfCast => None,
        other => {
            return Err(step_tag(
                id,
                &format!("slot target shape {other:?} not in traces"),
            ));
        }
    };
    Ok(Some(RustCast {
        spell: cast.spell_id,
        target,
        remaining: cast.remaining_ms,
        total: cast.total_ms,
        triggered: cast.triggered,
        channeled: cast.channeled,
        channeling: cast.channeling,
        delay_count: u32::from(cast.delay_count),
        cost: cast.channel_cost_ms,
    }))
}

fn check_cast_state(
    golden: &LeanCast,
    actual: &RustCast,
    id: u32,
    what: &str,
) -> Result<(), String> {
    let tag = |err: String| step_tag(id, &err);
    if golden.spell != actual.spell
        || golden.target != actual.target
        || golden.remaining != actual.remaining
        || golden.total != actual.total
        || golden.triggered != actual.triggered
        || golden.channeled != actual.channeled
        || golden.channeling != actual.channeling
        || golden.delay_count != actual.delay_count
        || golden.cost != actual.cost
    {
        return Err(tag(format!("{what} {actual:?} != golden {golden:?}")));
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq)]
struct RustEffect {
    aura_type: u32,
    amount: i32,
    misc: i32,
    period: u32,
    timer: i32,
    ticks: u32,
}

#[derive(Debug, Clone, PartialEq)]
struct RustHolder {
    spell: u32,
    caster: usize,
    duration: i32,
    max_duration: i32,
    effects: Vec<Option<RustEffect>>,
}

fn read_holders(
    map: &Map,
    guids: &[ObjectGuid],
    unit: ObjectGuid,
    id: u32,
) -> Result<Vec<RustHolder>, String> {
    let tag = |err: String| step_tag(id, &err);
    let Some(base) = map.unit_base(unit) else {
        return Err(tag("missing unit base for holders".to_owned()));
    };
    let mut out = Vec::new();
    for holder in &base.auras {
        let caster = guids
            .iter()
            .position(|u| *u == holder.caster)
            .ok_or_else(|| {
                tag(format!(
                    "holder caster {:?} not a fixture unit",
                    holder.caster
                ))
            })?;
        let mut effects = Vec::new();
        for state in &holder.effects {
            effects.push(state.as_ref().map(|e| RustEffect {
                aura_type: e.aura_type,
                amount: e.amount,
                misc: e.misc_value,
                period: e.period_ms,
                timer: e.periodic_timer,
                ticks: e.periodic_ticks,
            }));
        }
        out.push(RustHolder {
            spell: holder.spell_id,
            caster,
            duration: holder.duration_ms,
            max_duration: holder.max_duration_ms,
            effects,
        });
    }
    Ok(out)
}

fn check_holders(
    golden: &[LeanHolder],
    actual: &[RustHolder],
    id: u32,
    what: &str,
) -> Result<(), String> {
    let tag = |err: String| step_tag(id, &err);
    if golden.len() != actual.len() {
        return Err(tag(format!(
            "{what} len {} != golden {} ({actual:?})",
            actual.len(),
            golden.len()
        )));
    }
    for (n, (g, a)) in golden.iter().zip(actual.iter()).enumerate() {
        if g.spell != a.spell
            || g.caster != a.caster
            || g.duration != a.duration
            || g.max_duration != a.max_duration
            || g.effects.len() != a.effects.len()
        {
            return Err(tag(format!("{what}[{n}] {a:?} != golden {g:?}")));
        }
        for (slot, (ge, ae)) in g.effects.iter().zip(a.effects.iter()).enumerate() {
            match (ge, ae) {
                (None, None) => {}
                (Some(g), Some(a))
                    if g.aura_type == a.aura_type
                        && g.amount == a.amount
                        && g.misc == a.misc
                        && g.period == a.period
                        && g.timer == a.timer
                        && g.ticks == a.ticks => {}
                _ => {
                    return Err(tag(format!(
                        "{what}[{n}].effects[{slot}] {ae:?} != golden {ge:?}"
                    )));
                }
            }
        }
    }
    Ok(())
}

fn push_fabricated(
    map: &mut Map,
    guids: &[ObjectGuid],
    unit: usize,
    golden: &LeanHolder,
    id: u32,
) -> Result<(), String> {
    let tag = |err: String| step_tag(id, &err);
    if golden.effects.len() != 3 {
        return Err(tag("fabricated holder must have 3 effect slots".to_owned()));
    }
    let caster = *guids
        .get(golden.caster)
        .ok_or_else(|| tag("fabricated holder caster out of range".to_owned()))?;
    let mut holder = AuraHolder::new(
        golden.spell,
        caster,
        FIXTURE_LEVEL,
        golden.duration,
        true,
        false,
    );
    holder.max_duration_ms = golden.max_duration;
    for (slot, effect) in golden.effects.iter().enumerate() {
        holder.effects[slot] = effect.as_ref().map(|e| AuraEffectState {
            aura_type: e.aura_type,
            amount: e.amount,
            base_points: 0,
            period_ms: e.period,
            periodic_timer: e.timer,
            periodic_ticks: e.ticks,
            misc_value: e.misc,
            mod_charges: 0,
        });
    }
    map.unit_base_mut(guids[unit])
        .ok_or_else(|| tag("missing unit base for fabricate".to_owned()))?
        .auras
        .push(holder);
    Ok(())
}

/// Fixture cross-check: the real installed spell + DBC rows must
/// match the golden `fx` exactly, so fixture drift fails loudly
/// instead of silently redefining the test.
fn check_cast_fx(map: &Map, fx: &CastFx, id: u32) -> Result<(), String> {
    let tag = |err: String| step_tag(id, &err);
    let spell = map
        .stores
        .spells
        .get(fx.id)
        .ok_or_else(|| tag(format!("fixture spell {} missing", fx.id)))?;
    match map
        .stores
        .spells
        .tables
        .cast_times
        .get(&spell.casting_time_index)
    {
        None => {
            if !fx.ct_missing {
                return Err(tag("cast-time row unexpectedly missing".to_owned()));
            }
        }
        Some(row) => {
            if fx.ct_missing {
                return Err(tag("cast-time row unexpectedly present".to_owned()));
            }
            if row.cast_time != fx.ct
                || row.cast_time_per_level != fx.per
                || row.min_cast_time != fx.mn
            {
                return Err(tag("cast-time row mismatch".to_owned()));
            }
        }
    }
    if spell.base_level != fx.base as u32 {
        return Err(tag("spell base_level mismatch".to_owned()));
    }
    if (spell.interrupt_flags & INT_PUSHBACK != 0) != fx.pb {
        return Err(tag("pushback flag mismatch".to_owned()));
    }
    if (spell.interrupt_flags & INT_CANCELS != 0) != fx.cancels {
        return Err(tag("cancels flag mismatch".to_owned()));
    }
    if (spell.channel_interrupt_flags & CHAN_DURATION != 0) != fx.chan_dur {
        return Err(tag("chanDur flag mismatch".to_owned()));
    }
    if (spell.channel_interrupt_flags & CHAN_CANCELS != 0) != fx.chan_cancel {
        return Err(tag("chanCancel flag mismatch".to_owned()));
    }
    if spell.is_channeled() != fx.chan {
        return Err(tag("channeled mismatch".to_owned()));
    }
    if spell.calculate_duration_ms(&map.stores.spells.tables) != fx.dur {
        return Err(tag("duration mismatch".to_owned()));
    }
    if i64::from(spell.mana_per_second) != i64::from(fx.mps)
        || i64::from(spell.mana_per_second_per_level) != i64::from(fx.mpsl)
    {
        return Err(tag("drain fields mismatch".to_owned()));
    }
    if spell.power_type != fx.power {
        return Err(tag("power type mismatch".to_owned()));
    }
    if spell.range_max(&map.stores.spells.tables).to_bits() != fx.range_bits {
        return Err(tag("range_max mismatch".to_owned()));
    }
    if (spell.custom & CHAN_NO_DIST_LIMIT != 0) != fx.no_dist {
        return Err(tag("noDist bit mismatch".to_owned()));
    }
    Ok(())
}

/// Teleport an other-unit target to the scripted `dx` offset and
/// verify the resulting `f32` distance is exactly the golden one.
/// Scripted offsets are small integers plus quarters (all < 2^24),
/// so the `u32`-to-`f32` conversions are exact.
#[allow(clippy::cast_precision_loss)]
fn place_target(
    fix: &mut Fixture,
    target: ObjectGuid,
    caster: ObjectGuid,
    dx_num: u32,
    dx_den: u32,
    golden_dist: (i128, i128),
    id: u32,
) -> Result<(), String> {
    let tag = |err: String| step_tag(id, &err);
    if dx_den == 0 {
        return Err(tag("zero dx denominator".to_owned()));
    }
    let cpos = fix
        .map
        .unit_position(caster)
        .ok_or_else(|| tag("caster unpositioned".to_owned()))?;
    let off = (dx_num as f32) / (dx_den as f32);
    let pos = mangos_movement::movement_info::Position::new(cpos.x + off, cpos.y, cpos.z, 0.0);
    fix.map.teleport_unit_within_map(target, pos);
    let cpos = fix
        .map
        .unit_position(caster)
        .ok_or_else(|| tag("caster unpositioned".to_owned()))?;
    let tpos = fix
        .map
        .unit_position(target)
        .ok_or_else(|| tag("target unpositioned".to_owned()))?;
    let dist = ((cpos.x - tpos.x).powi(2) + (cpos.y - tpos.y).powi(2)).sqrt();
    let actual = f32_to_rat(dist.to_bits()).map_err(tag)?;
    if actual != golden_dist {
        return Err(tag(format!(
            "distance {dist} ({actual:?}) != golden {golden_dist:?}"
        )));
    }
    Ok(())
}

fn sync_resist(map: &mut Map, caster: ObjectGuid, total: i32) {
    if let Some(unit) = map.unit_base_mut(caster) {
        unit.auras.retain(|h| {
            !h.effects.iter().any(|e| {
                e.as_ref()
                    .is_some_and(|e| e.aura_type == aura_type::RESIST_PUSHBACK)
            })
        });
    }
    if total > 0 {
        let mut holder = AuraHolder::new(HASTE_SRC, caster, FIXTURE_LEVEL, -1, true, false);
        holder.effects[0] = Some(AuraEffectState {
            aura_type: aura_type::RESIST_PUSHBACK,
            amount: total,
            base_points: 0,
            period_ms: 0,
            periodic_timer: 0,
            periodic_ticks: 0,
            misc_value: 0,
            mod_charges: 0,
        });
        if let Some(unit) = map.unit_base_mut(caster) {
            unit.auras.push(holder);
        }
    }
}

#[allow(clippy::too_many_lines)]
fn replay_cast(steps: &[CastStep], hits: &mut Hits, seed: u64) -> Result<(), String> {
    let trace = steps[0].trace.clone();
    let mut fix = setup(true, false, false, seed);
    let caster_idx = steps[0].caster;
    let caster = *fix
        .guids
        .get(caster_idx)
        .ok_or("cast setup caster out of range")?;
    let (init_mana, init_health) = cast_pool_init(&trace);
    fix.map.unit_set_power(caster, power::MANA, init_mana);
    fix.map.unit_set_power(caster, power::HEALTH, init_health);
    if fix.map.unit_power(caster, power::MANA) != init_mana
        || fix.map.unit_power(caster, power::HEALTH) != init_health
    {
        return Err("cast setup pools not applied".to_owned());
    }
    if trace == "cast-init-tick" {
        // EXC-TMR-14: haste the ranged slot, then prove cast time
        // still equals the DBC row on every start below.
        let mut holder = AuraHolder::new(HASTE_SRC, caster, FIXTURE_LEVEL, -1, true, false);
        holder.effects[0] = Some(AuraEffectState {
            aura_type: aura_type::MOD_RANGED_HASTE,
            amount: 100,
            base_points: 0,
            period_ms: 0,
            periodic_timer: 0,
            periodic_ticks: 0,
            misc_value: 0,
            mod_charges: 0,
        });
        fix.map
            .unit_base_mut(caster)
            .ok_or("EXC-TMR-14 setup missing base")?
            .auras
            .push(holder);
        fix.map.refresh_attack_speed(caster);
        let pcts = fix
            .map
            .unit_base(caster)
            .ok_or("EXC-TMR-14 setup missing base")?
            .mod_attack_speed_pct;
        if pcts.map(f32::to_bits) != [1.0f32.to_bits(), 1.0f32.to_bits(), 0.5f32.to_bits()] {
            return Err("EXC-TMR-14 setup did not haste ranged".to_owned());
        }
        clear_haste_holders(&mut fix.map, caster);
        hit(hits, "EXC-TMR-14", &trace, 0);
    }
    for step in steps {
        if step.caster != caster_idx {
            return Err(step_tag(step.id, "caster drift within trace"));
        }
        fix.map.now_ms = step.now;
        // Pre-state snapshot (drives outcome/delay derivations).
        let pre_slot =
            read_slot(&fix.map, &fix.guids, caster, step.id).map_err(|e| step_tag(step.id, &e))?;
        let pre_pending = fix.map.pending_triggered.len() as u32;
        let pre_mana = fix.map.unit_power(caster, power::MANA);
        let pre_health = fix.map.unit_power(caster, power::HEALTH);
        // Fixture cross-check: `fx` is Some exactly when the
        // pre-step slot is occupied (the fold threads the slot's
        // spell), or on start steps (the spell being started).
        match (&step.fx, &pre_slot, step.action.as_str()) {
            (Some(fx), _, "start") => {
                if fx.id != step.spell {
                    return Err(step_tag(step.id, "start fx is not the started spell"));
                }
                check_cast_fx(&fix.map, fx, step.id).map_err(|e| step_tag(step.id, &e))?;
            }
            (Some(fx), Some(pre), _) => {
                if fx.id != pre.spell {
                    return Err(step_tag(step.id, "step fx is not the slot spell"));
                }
                check_cast_fx(&fix.map, fx, step.id).map_err(|e| step_tag(step.id, &e))?;
            }
            (None, None, _) => {}
            _ => {
                return Err(step_tag(
                    step.id,
                    "fx presence does not match slot presence",
                ));
            }
        }
        match step.action.as_str() {
            "start" => {
                let target_guid = *fix
                    .guids
                    .get(step.target)
                    .ok_or_else(|| step_tag(step.id, "start target out of range"))?;
                if target_guid != caster {
                    place_target(
                        &mut fix,
                        target_guid,
                        caster,
                        step.dx_num,
                        step.dx_den,
                        step.dist,
                        step.id,
                    )
                    .map_err(|e| step_tag(step.id, &e))?;
                } else if step.dist != (0, 1) {
                    return Err(step_tag(step.id, "self-target step has nonzero dist"));
                }
                let out = fix.map.cast_spell(
                    caster,
                    step.spell,
                    CastTarget::Unit(target_guid),
                    CastOptions {
                        triggered: step.triggered,
                        skip_known: true,
                        ..Default::default()
                    },
                );
                if out != CastOutcome::Started {
                    return Err(step_tag(step.id, &format!("cast start failed: {out:?}")));
                }
            }
            "tick" => {
                match &pre_slot {
                    None => {
                        if step.kill_t {
                            return Err(step_tag(step.id, "kill_t with empty slot"));
                        }
                    }
                    Some(pre) => {
                        let target_guid = match pre.target {
                            Some(idx) => *fix
                                .guids
                                .get(idx)
                                .ok_or_else(|| step_tag(step.id, "slot target out of range"))?,
                            None => caster,
                        };
                        if target_guid != caster {
                            place_target(
                                &mut fix,
                                target_guid,
                                caster,
                                step.dx_num,
                                step.dx_den,
                                step.dist,
                                step.id,
                            )
                            .map_err(|e| step_tag(step.id, &e))?;
                        }
                        if step.kill_t {
                            let attacker = if target_guid == caster {
                                fix.guids[0]
                            } else {
                                caster
                            };
                            lethal(&mut fix.map, attacker, target_guid, "cast killT")
                                .map_err(|e| step_tag(step.id, &e))?;
                        }
                    }
                }
                fix.map.update_casts(step.diff);
            }
            "push" => {
                if step.resist != 0 && step.resist != 100 {
                    return Err(step_tag(step.id, "resist total not roll-independent"));
                }
                sync_resist(&mut fix.map, caster, step.resist);
                let attacker = if step.self_hit {
                    caster
                } else if caster == fix.guids[0] {
                    fix.guids[1]
                } else {
                    fix.guids[0]
                };
                fix.map.deal_damage(attacker, caster, 1, false);
            }
            "cancel" => {
                fix.map.cancel_cast(caster, true);
            }
            "fabricate" => {
                push_fabricated(
                    &mut fix.map,
                    &fix.guids,
                    step.fab_unit,
                    &step.fab_holder,
                    step.id,
                )
                .map_err(|e| step_tag(step.id, &e))?;
            }
            other => return Err(step_tag(step.id, &format!("bad cast action '{other}'"))),
        }
        // Post-state reads. Resist scaffolding is removed before the
        // holder read (it was present for the roll, which is all the
        // model sees); push-chip health is restored to the golden
        // value and health is diffed exactly on non-push steps.
        let post_slot =
            read_slot(&fix.map, &fix.guids, caster, step.id).map_err(|e| step_tag(step.id, &e))?;
        if step.action == "push" {
            sync_resist(&mut fix.map, caster, 0);
            fix.map.unit_set_power(caster, power::HEALTH, step.health);
        }
        let mut post_pending = Vec::new();
        for (owner, cast) in &fix.map.pending_triggered {
            let caster_idx = fix
                .guids
                .iter()
                .position(|u| u == owner)
                .ok_or_else(|| step_tag(step.id, "pending owner not a fixture unit"))?;
            let target = match cast.target {
                CastTarget::Unit(g) => Some(
                    fix.guids
                        .iter()
                        .position(|u| *u == g)
                        .ok_or_else(|| step_tag(step.id, "pending target not a fixture unit"))?,
                ),
                CastTarget::SelfCast => None,
                other => {
                    return Err(step_tag(
                        step.id,
                        &format!("pending target shape {other:?} not in traces"),
                    ));
                }
            };
            post_pending.push((
                caster_idx,
                RustCast {
                    spell: cast.spell_id,
                    target,
                    remaining: cast.remaining_ms,
                    total: cast.total_ms,
                    triggered: cast.triggered,
                    channeled: cast.channeled,
                    channeling: cast.channeling,
                    delay_count: u32::from(cast.delay_count),
                    cost: cast.channel_cost_ms,
                },
            ));
        }
        let post_mana = fix.map.unit_power(caster, power::MANA);
        let post_health = fix.map.unit_power(caster, power::HEALTH);
        let holders0 = read_holders(&fix.map, &fix.guids, fix.guids[0], step.id)
            .map_err(|e| step_tag(step.id, &e))?;
        let holders1 = if fix.guids.len() > 1 {
            read_holders(&fix.map, &fix.guids, fix.guids[1], step.id)
                .map_err(|e| step_tag(step.id, &e))?
        } else {
            Vec::new()
        };
        // Full post-state diff.
        match (&step.slot, &post_slot) {
            (None, None) => {}
            (Some(g), Some(a)) => {
                check_cast_state(g, a, step.id, "slot").map_err(|e| step_tag(step.id, &e))?;
            }
            _ => {
                return Err(step_tag(
                    step.id,
                    &format!(
                        "slot presence mismatch: golden {:?} actual {post_slot:?}",
                        step.slot
                    ),
                ));
            }
        }
        if post_pending.len() != step.pending.len() {
            return Err(step_tag(step.id, "pending len mismatch"));
        }
        for (n, (g, a)) in step.pending.iter().zip(post_pending.iter()).enumerate() {
            // Owners exist in every trace (absent-owner drops are not
            // scripted), so `present` is always true on both sides.
            if g.caster != a.0 || !g.present {
                return Err(step_tag(
                    step.id,
                    &format!("pending[{n}] owner/present mismatch"),
                ));
            }
            check_cast_state(&g.cast, &a.1, step.id, &format!("pending[{n}]"))
                .map_err(|e| step_tag(step.id, &e))?;
        }
        if post_mana != step.mana {
            return Err(step_tag(
                step.id,
                &format!("mana {post_mana} != golden {} (pre {pre_mana})", step.mana),
            ));
        }
        if step.action != "push" && post_health != step.health {
            return Err(step_tag(
                step.id,
                &format!(
                    "health {post_health} != golden {} (pre {pre_health})",
                    step.health
                ),
            ));
        }
        if fix.map.unit_is_alive(fix.guids[1]) != step.alive1 {
            return Err(step_tag(step.id, "alive1 mismatch"));
        }
        if fix.guids.len() > 2 && fix.map.unit_is_alive(fix.guids[2]) != step.alive2 {
            return Err(step_tag(step.id, "alive2 mismatch"));
        }
        check_holders(&step.holders0, &holders0, step.id, "holders0")
            .map_err(|e| step_tag(step.id, &e))?;
        check_holders(&step.holders1, &holders1, step.id, "holders1")
            .map_err(|e| step_tag(step.id, &e))?;
        if !fix.map.pending_delayed.is_empty() {
            return Err(step_tag(step.id, "unexpected delayed hits scheduled"));
        }
        // Derived outcome / delay / due.
        let (outcome_obs, delay_obs) = derive_cast_outcome(
            step,
            pre_slot.as_ref(),
            post_slot.as_ref(),
            pre_mana,
            pre_health,
        )?;
        if outcome_obs != step.outcome {
            return Err(step_tag(
                step.id,
                &format!("outcome '{outcome_obs}' != golden '{}'", step.outcome),
            ));
        }
        if delay_obs != step.delay_eff {
            return Err(step_tag(
                step.id,
                &format!("delayEff {delay_obs} != golden {}", step.delay_eff),
            ));
        }
        let due_obs = if step.action == "tick" {
            pre_pending.saturating_sub(post_pending.len() as u32)
        } else {
            0
        };
        if due_obs != step.due {
            return Err(step_tag(
                step.id,
                &format!("due {due_obs} != golden {}", step.due),
            ));
        }
        // Pins.
        if step.action == "start" {
            hit(hits, "EXC-TMR-9", &trace, step.idx);
            hit(hits, "EXC-TMR-10", &trace, step.idx);
        }
        if step.outcome == "pending" {
            hit(hits, "EXC-TMR-11", &trace, step.idx);
        }
        if trace == "cast-channel-shorten" && step.action == "push" {
            // Both units' matching holders shortened; the decoy
            // (spell 9000) untouched.
            hit(hits, "EXC-TMR-15", &trace, step.idx);
        }
        if trace == "cast-channel-shorten-zero"
            && step.action == "push"
            && step.outcome == "shortened-ended"
        {
            // JEF-323: the ending cut shortens first, then the
            // interrupted channel end removes the matching holders
            // on both units; the decoy (spell 9000) survives.
            for holders in [&holders0, &holders1] {
                if holders
                    .iter()
                    .any(|h| h.spell == T5 && h.caster == caster_idx)
                {
                    return Err(step_tag(
                        step.id,
                        "JEF-323 matching holder survived shorten-to-zero",
                    ));
                }
            }
            if !holders1.iter().any(|h| h.spell == 9000) {
                return Err(step_tag(
                    step.id,
                    "JEF-323 decoy must survive shorten-to-zero",
                ));
            }
            hit(hits, "PIN-323", &trace, step.idx);
        }
        if trace == "cast-channel-nodist" && step.action == "tick" {
            // JEF-322: the unlimited-range channel ticks — the slot
            // stays occupied, the remaining time decrements by
            // exactly the tick, and a due per-second drain pays
            // (T12 costs 10 mana; the far step proves the distance
            // test is skipped, not merely passed).
            let (Some(pre), Some(post)) = (pre_slot.as_ref(), post_slot.as_ref()) else {
                return Err(step_tag(step.id, "JEF-322 nodist slot must stay occupied"));
            };
            let diff = i32::try_from(step.diff).unwrap_or(i32::MAX);
            if post.remaining != pre.remaining - diff {
                return Err(step_tag(step.id, "JEF-322 nodist decrement broken"));
            }
            let due = i64::from(pre.cost) <= i64::from(step.diff);
            let want_mana = if due { pre_mana - 10 } else { pre_mana };
            if post_mana != want_mana {
                return Err(step_tag(step.id, "JEF-322 nodist drain broken"));
            }
            hit(hits, "PIN-322", &trace, step.idx);
        }
    }
    Ok(())
}

/// The Rust pushback schedule from the pre-push counter (mirrors
/// `next_delay_at_damage_ms`; shapes only the outcome flag).
fn push_delay(count: u32) -> i32 {
    match count {
        0 => 1000,
        1 => 800,
        2 => 600,
        3 => 400,
        _ => 200,
    }
}

/// Derive the step outcome + effective delay from pre/post numbers
/// (see the module docs for the soundness argument of each arm).
/// The channel-ending rule is sound for these traces: interrupted
/// ticks all have drain amount 0 (T10/T11/dead-target) and drain
/// ticks never interrupt (T8/T9 self-channels skip the range
/// block; T12 nodist skips the distance test), so due+unpaid names
/// fizzle, paid+reached names natural, and the rest is
/// interruption. Any behavior change fails against the golden
/// loudly.
#[allow(clippy::too_many_lines)]
fn derive_cast_outcome(
    step: &CastStep,
    pre: Option<&RustCast>,
    post: Option<&RustCast>,
    pre_mana: u32,
    pre_health: u32,
) -> Result<(String, i32), String> {
    let tag = |err: String| step_tag(step.id, &err);
    match step.action.as_str() {
        "start" => match post {
            Some(c) if c.channeling => Ok(("channeling".to_owned(), 0)),
            Some(_) => Ok(("slotted".to_owned(), 0)),
            None => {
                if step.outcome == "pending" {
                    Ok(("pending".to_owned(), 0))
                } else if step.fx.as_ref().is_some_and(|fx| fx.chan) {
                    Ok(("no-channel".to_owned(), 0))
                } else {
                    Ok(("executed".to_owned(), 0))
                }
            }
        },
        "tick" => match pre {
            None => Ok(("empty".to_owned(), 0)),
            Some(pre) => {
                if pre.channeling {
                    if let Some(post) = post {
                        if post == pre {
                            Ok(("frozen".to_owned(), 0))
                        } else {
                            Ok(("channel".to_owned(), 0))
                        }
                    } else {
                        // Channel ending kind: a paid drain always
                        // moves the pool (amount > 0), so due +
                        // unchanged pool is fizzle; paid + reached
                        // is natural; the rest is interruption.
                        let fx = step
                            .fx
                            .as_ref()
                            .ok_or_else(|| tag("ending tick without fx".to_owned()))?;
                        let amount =
                            i64::from(fx.mps) + i64::from(fx.mpsl) * i64::from(FIXTURE_LEVEL);
                        let due = i64::from(pre.cost) <= i64::from(step.diff);
                        let (pre_pool, post_pool) = if fx.power == power::HEALTH {
                            (pre_health, step.health)
                        } else {
                            (pre_mana, step.mana)
                        };
                        let reached = i64::from(pre.remaining) <= i64::from(step.diff);
                        if due && amount > 0 && post_pool == pre_pool {
                            Ok(("fizzle".to_owned(), 0))
                        } else if reached {
                            Ok(("natural".to_owned(), 0))
                        } else {
                            Ok(("interrupted".to_owned(), 0))
                        }
                    }
                } else {
                    match post {
                        Some(post) if post.channeling => Ok(("channeling".to_owned(), 0)),
                        Some(_) => Ok(("casting".to_owned(), 0)),
                        None => {
                            if step.fx.as_ref().is_some_and(|fx| fx.chan) {
                                Ok(("no-channel".to_owned(), 0))
                            } else {
                                Ok(("executed".to_owned(), 0))
                            }
                        }
                    }
                }
            }
        },
        "push" => match (pre, post) {
            (None, _) => Ok(("empty".to_owned(), 0)),
            (Some(pre), None) => {
                if pre.channeling {
                    // `chanDur` shortens first (post None means the
                    // shorten floored to zero); `chanCancel` ends
                    // without shortening. The flags decide; the
                    // remaining-vs-delay check guards the call.
                    let fx = step
                        .fx
                        .as_ref()
                        .ok_or_else(|| tag("channel end without fx".to_owned()))?;
                    if fx.chan_dur {
                        let delay = push_delay(pre.delay_count);
                        if pre.remaining > delay {
                            return Err(tag(
                                "chanDur channel ended with remaining above delay".to_owned()
                            ));
                        }
                        Ok(("shortened-ended".to_owned(), pre.remaining))
                    } else if fx.chan_cancel {
                        Ok(("channel-cancelled".to_owned(), 0))
                    } else {
                        Err(tag("flagless channel ended on push".to_owned()))
                    }
                } else {
                    Ok(("cast-cancelled".to_owned(), 0))
                }
            }
            (Some(pre), Some(post)) => {
                // A capped-count push (count already 5) still moves
                // remaining without advancing the counter, so either
                // movement proves the arm ran; only a fully unchanged
                // cast is ignored.
                if pre.channeling {
                    if post.remaining < pre.remaining || post.delay_count != pre.delay_count {
                        Ok(("shortened".to_owned(), pre.remaining - post.remaining))
                    } else {
                        Ok(("ignored".to_owned(), 0))
                    }
                } else if post.remaining > pre.remaining || post.delay_count != pre.delay_count {
                    Ok(("pushed".to_owned(), post.remaining - pre.remaining))
                } else {
                    Ok(("ignored".to_owned(), 0))
                }
            }
        },
        "cancel" => match pre {
            None => Ok(("empty".to_owned(), 0)),
            Some(pre) if pre.channeling => Ok(("channel-ended".to_owned(), 0)),
            Some(_) => Ok(("preparing-cancelled".to_owned(), 0)),
        },
        "fabricate" => Ok(("fabricated".to_owned(), 0)),
        other => Err(tag(format!("bad cast action '{other}'"))),
    }
}

// Aura replay.

/// Fixture cross-check for an aura apply (real rows vs golden `fx`).
fn check_aura_fx(map: &Map, fx: &AuraFx, id: u32) -> Result<(), String> {
    let tag = |err: String| step_tag(id, &err);
    let spell = map
        .stores
        .spells
        .get(fx.id)
        .ok_or_else(|| tag(format!("fixture spell {} missing", fx.id)))?;
    match map
        .stores
        .spells
        .tables
        .durations
        .get(&spell.duration_index)
    {
        None => {
            if fx.raw_dur != 0 {
                return Err(tag("duration row unexpectedly missing".to_owned()));
            }
        }
        Some(row) => {
            if row.duration != fx.raw_dur {
                return Err(tag("duration row mismatch".to_owned()));
            }
        }
    }
    let effect = &spell.effects[0];
    if fx.id == A9 {
        if effect.effect != effect::PERSISTENT_AREA_AURA {
            return Err(tag("A9 effect is not persistent-area".to_owned()));
        }
    } else if effect.effect != effect::APPLY_AURA {
        return Err(tag("effect[0] is not apply-aura".to_owned()));
    }
    if effect.apply_aura_name != fx.effect.aura_type {
        return Err(tag("aura type mismatch".to_owned()));
    }
    if effect.amplitude != fx.effect.amp {
        return Err(tag("amplitude mismatch".to_owned()));
    }
    if effect.base_points != fx.effect.amount {
        return Err(tag("base_points mismatch".to_owned()));
    }
    if effect.misc_value != fx.effect.misc {
        return Err(tag("misc_value mismatch".to_owned()));
    }
    Ok(())
}

fn push_spellmod(map: &mut Map, caster: ObjectGuid, source: u32, flat: bool, op: u32, amount: i32) {
    let mut holder = AuraHolder::new(source, caster, FIXTURE_LEVEL, -1, true, false);
    holder.effects[0] = Some(AuraEffectState {
        aura_type: if flat {
            aura_type::ADD_FLAT_MODIFIER
        } else {
            aura_type::ADD_PCT_MODIFIER
        },
        amount,
        base_points: 0,
        period_ms: 0,
        periodic_timer: 0,
        periodic_ticks: 0,
        misc_value: i32::try_from(op).expect("spellmod op fits i32"),
        mod_charges: 0,
    });
    if let Some(unit) = map.unit_base_mut(caster) {
        unit.auras.push(holder);
    }
}

fn sync_aura_mods(map: &mut Map, caster: ObjectGuid, fx: &AuraFx) {
    if let Some(unit) = map.unit_base_mut(caster) {
        unit.auras
            .retain(|h| h.spell_id != MODSRC_ACT && h.spell_id != MODSRC_DUR);
    }
    let fe = &fx.effect;
    if fe.flat != 0 {
        push_spellmod(
            map,
            caster,
            MODSRC_ACT,
            true,
            spellmod::ACTIVATION_TIME,
            fe.flat,
        );
    }
    if fe.pct != 0 {
        push_spellmod(
            map,
            caster,
            MODSRC_ACT,
            false,
            spellmod::ACTIVATION_TIME,
            fe.pct,
        );
    }
    if fx.dur_flat != 0 {
        push_spellmod(
            map,
            caster,
            MODSRC_DUR,
            true,
            spellmod::DURATION,
            fx.dur_flat,
        );
    }
    if fx.dur_pct != 0 {
        push_spellmod(
            map,
            caster,
            MODSRC_DUR,
            false,
            spellmod::DURATION,
            fx.dur_pct,
        );
    }
}

fn clear_aura_mods(map: &mut Map, caster: ObjectGuid) {
    if let Some(unit) = map.unit_base_mut(caster) {
        unit.auras
            .retain(|h| h.spell_id != MODSRC_ACT && h.spell_id != MODSRC_DUR);
    }
}

#[allow(clippy::too_many_lines)]
fn replay_aura(steps: &[AuraStep], hits: &mut Hits, seed: u64) -> Result<(), String> {
    let trace = steps[0].trace.clone();
    let mut fix = setup(false, false, false, seed);
    let p0 = fix.guids[0];
    let p1 = fix.guids[1];
    // Expire-and-tick traces use heal ticks whose firing is verified
    // via the health delta (damage ticks are armor-mitigated with
    // RNG dithering, so they cannot pin firing exactly).
    let heal_pin = matches!(
        trace.as_str(),
        "aura-expire-tick" | "aura-short-duration" | "aura-overshoot"
    );
    if heal_pin {
        fix.map.unit_set_power(p1, power::HEALTH, 50);
        if fix.map.unit_power(p1, power::HEALTH) != 50 {
            return Err("aura heal-pin setup failed".to_owned());
        }
    }
    for step in steps {
        fix.map.now_ms = step.now;
        let pre =
            read_holders(&fix.map, &fix.guids, p1, step.id).map_err(|e| step_tag(step.id, &e))?;
        let pre_health = fix.map.unit_power(p1, power::HEALTH);
        match step.action.as_str() {
            "apply" => {
                let fx = step
                    .fx
                    .as_ref()
                    .ok_or_else(|| step_tag(step.id, "apply without fx"))?;
                if fx.id != step.spell {
                    return Err(step_tag(step.id, "apply fx is not the applied spell"));
                }
                check_aura_fx(&fix.map, fx, step.id).map_err(|e| step_tag(step.id, &e))?;
                sync_aura_mods(&mut fix.map, p0, fx);
                fix.map.apply_aura_by_id(p0, step.spell, p1);
                // Mod scaffolding was present for the apply (period
                // + duration scans), which is all the model sees.
                clear_aura_mods(&mut fix.map, p0);
            }
            "tick" => {
                if step.fx.is_some() {
                    return Err(step_tag(step.id, "tick with fx"));
                }
                if step.kill_u {
                    lethal(&mut fix.map, p0, p1, "aura killU")
                        .map_err(|e| step_tag(step.id, &e))?;
                }
                fix.map.update_auras(step.diff);
            }
            "fabricate" => {
                // The fabricated orphan verdict must match the real
                // spell shape (fabricated dynobjs are EMPTY, so the
                // verdict is the persistent-effect flag alone).
                let spell = fix
                    .map
                    .stores
                    .spells
                    .get(step.fab_holder.spell)
                    .ok_or_else(|| step_tag(step.id, "fabricated spell missing"))?;
                let persistent = spell
                    .effects
                    .iter()
                    .any(|e| e.effect == effect::PERSISTENT_AREA_AURA);
                if persistent != step.fab_orphan {
                    return Err(step_tag(step.id, "fabricated orphan verdict mismatch"));
                }
                push_fabricated(&mut fix.map, &fix.guids, 1, &step.fab_holder, step.id)
                    .map_err(|e| step_tag(step.id, &e))?;
            }
            other => return Err(step_tag(step.id, &format!("bad aura action '{other}'"))),
        }
        let post =
            read_holders(&fix.map, &fix.guids, p1, step.id).map_err(|e| step_tag(step.id, &e))?;
        check_holders(&step.holders, &post, step.id, "holders")
            .map_err(|e| step_tag(step.id, &e))?;
        if fix.map.unit_is_alive(p1) != step.alive {
            return Err(step_tag(step.id, "alive mismatch"));
        }
        let outcome_obs = match step.action.as_str() {
            "apply" => "applied",
            "fabricate" => "fabricated",
            _ => {
                if step.alive {
                    "ticked"
                } else {
                    "dead"
                }
            }
        };
        if outcome_obs != step.outcome {
            return Err(step_tag(
                step.id,
                &format!("outcome '{outcome_obs}' != golden"),
            ));
        }
        if step.action == "tick" {
            // Firing set: effects whose `periodic_ticks` advanced,
            // matched by holder spell (distinct per unit here).
            let mut fired = std::collections::BTreeSet::new();
            for pre_holder in &pre {
                let Some(post_holder) = post.iter().find(|h| h.spell == pre_holder.spell) else {
                    continue;
                };
                for (slot, (pe, ae)) in pre_holder
                    .effects
                    .iter()
                    .zip(post_holder.effects.iter())
                    .enumerate()
                {
                    match (pe, ae) {
                        (Some(p), Some(a)) if a.ticks > p.ticks => {
                            fired.insert((pre_holder.spell, slot as u32));
                        }
                        _ => {}
                    }
                }
            }
            // Expired holders cannot be observed post-hoc via
            // `periodic_ticks` (gone with the holder); their firing
            // is verified via the health delta on heal-pin traces
            // instead, and excluded from the survivor set here.
            let mut golden_fired = std::collections::BTreeSet::new();
            for tick in &step.ticks {
                if post.iter().any(|h| h.spell == tick.spell) {
                    golden_fired.insert((tick.spell, tick.effect_index));
                } else if !heal_pin {
                    // JEF-497a ruling + JEF-548 ruling: tick-before-removal
                    // holds for the sweep AND the decrement paths alike
                    // (C++ aura updates inside `UpdateHolder(time)`
                    // run before the `Objects/Unit.cpp:2929-2932`
                    // remove-expired pass — the AU-4 ticks-before-sweep
                    // shape this harness comment already names).
                    // Permit an expired-holder tick iff the holder was
                    // present pre-update and is gone post-update: the
                    // 497a zero-swept shape (pre duration 0) and the
                    // 548b clamped shape (pre duration 300, expired by
                    // a large diff) coincide observably. A fabricated
                    // tick (no pre holder) is still rejected; every
                    // other expired-holder tick outside heal-pin
                    // traces still fails.
                    let same_update_expiry = pre.iter().any(|h| h.spell == tick.spell)
                        && !post.iter().any(|h| h.spell == tick.spell);
                    if !same_update_expiry {
                        return Err(step_tag(
                            step.id,
                            "expired-holder tick outside heal-pin traces",
                        ));
                    }
                }
                // Payload content pins against the post holder state,
                // or the PRE state for an expired holder (AU-4
                // ticks-before-sweep: its ticks still collected).
                let effects = post
                    .iter()
                    .find(|h| h.spell == tick.spell)
                    .map(|h| &h.effects)
                    .or_else(|| {
                        pre.iter()
                            .find(|h| h.spell == tick.spell)
                            .map(|h| &h.effects)
                    })
                    .ok_or_else(|| step_tag(step.id, "tick spell missing pre and post"))?;
                let state = effects
                    .get(tick.effect_index as usize)
                    .and_then(|e| e.as_ref())
                    .ok_or_else(|| step_tag(step.id, "tick effect missing"))?;
                if state.aura_type != tick.aura_type
                    || state.amount != tick.amount
                    || state.misc != tick.misc
                {
                    return Err(step_tag(step.id, "tick payload mismatch"));
                }
                if tick.target != 1 || tick.caster != 0 {
                    return Err(step_tag(step.id, "tick routing mismatch"));
                }
            }
            if fired != golden_fired {
                return Err(step_tag(
                    step.id,
                    &format!("fired set {fired:?} != golden {golden_fired:?}"),
                ));
            }
            // Expired + orphan sets (order unobservable in final
            // state: compared as sets; order pinned by theorems).
            let mut expired_obs = Vec::new();
            let mut orphan_obs = Vec::new();
            for (idx, pre_holder) in pre.iter().enumerate() {
                if post.iter().any(|h| h.spell == pre_holder.spell) {
                    continue;
                }
                let dur = pre_holder.duration;
                if dur > 0 && i64::from(dur) <= i64::from(step.diff) {
                    expired_obs.push(idx as u32);
                } else if dur == 0 {
                    // JEF-497a ruling companion to the tick gate
                    // above: a zero-duration holder missing post-tick
                    // was swept by the zero-duration sweep — an
                    // expire removal in oracle terms
                    // (`Objects/Unit.cpp:2929-2932`), not an orphan
                    // removal — so it lands in the expired set like
                    // the golden. Fail-closed: any golden that
                    // orphans a zero holder still mismatches loudly.
                    expired_obs.push(idx as u32);
                } else {
                    orphan_obs.push(idx as u32);
                }
            }
            expired_obs.sort_unstable();
            orphan_obs.sort_unstable();
            let mut expired_golden = step.expired.clone();
            expired_golden.sort_unstable();
            let mut orphan_golden = step.orphan_removed.clone();
            orphan_golden.sort_unstable();
            if expired_obs != expired_golden {
                return Err(step_tag(step.id, "expired set mismatch"));
            }
            if orphan_obs != orphan_golden {
                return Err(step_tag(step.id, "orphanRemoved set mismatch"));
            }
            if heal_pin {
                // Every golden tick (survivor or expired) healed for
                // exactly 10: the delta pins firing including the
                // expired holder's tick-before-sweep.
                let post_health = fix.map.unit_power(p1, power::HEALTH);
                let expected = pre_health + 10 * step.ticks.len() as u32;
                if post_health != expected {
                    return Err(step_tag(
                        step.id,
                        &format!(
                            "heal delta {post_health} - {pre_health} != 10 x {} ticks",
                            step.ticks.len()
                        ),
                    ));
                }
            }
            hit(hits, "EXC-TMR-23", &trace, step.idx);
        }
        // Pins.
        if step.action == "apply" && step.spell == A5 {
            hit(hits, "EXC-TMR-19", &trace, step.idx);
        }
        if trace == "aura-refresh" && step.idx == 2 {
            hit(hits, "EXC-TMR-21", &trace, step.idx);
        }
        if step.action == "apply" && step.spell == A12 {
            hit(hits, "EXC-TMR-25", &trace, step.idx);
        }
        if step.action == "apply" && step.spell == A15 {
            hit(hits, "EXC-TMR-26", &trace, step.idx);
        }
        if step.action == "apply" && step.spell == A14 {
            hit(hits, "EXC-TMR-20", &trace, step.idx);
        }
        if trace == "aura-channeled-pass" && step.action == "tick" {
            hit(hits, "EXC-TMR-18", &trace, step.idx);
        }
        if trace == "aura-dead-freeze" && step.action == "tick" {
            // Freeze: post holders identical to pre (verified by the
            // full diff against a golden equal to pre).
            hit(hits, "EXC-TMR-24", &trace, step.idx);
        }
    }
    Ok(())
}

// Phase replay.

fn replay_phase(steps: &[PhaseStep], hits: &mut Hits, seed: u64) -> Result<(), String> {
    // Phase-surprise ruling (JEF-543): stage the victim at the
    // caster's spot (distance 0, inside the 1.4yd no-facing-check
    // bubble) so the slot-empty swing step keeps its golden swing —
    // mirroring the offhand one-arg fix. p1 is swing-victim only.
    let mut fix = setup(false, false, false, seed);
    let p0 = fix.guids[0];
    let p1 = fix.guids[1];
    fix.map.attack_start(p0, p1);
    {
        let unit = fix
            .map
            .unit_base_mut(p0)
            .ok_or("phase setup missing attacker base")?;
        unit.attack_timers = [0, 0];
        unit.values()
            .set_f32(offsets::UNIT_FIELD_BASEATTACKTIME, 2000.0);
        unit.values()
            .set_f32(offsets::UNIT_FIELD_BASEATTACKTIME + 1, 2000.0);
    }
    let out = fix.map.cast_spell(
        p0,
        T16,
        CastTarget::Unit(p0),
        CastOptions {
            skip_known: true,
            ..Default::default()
        },
    );
    if out != CastOutcome::Started {
        return Err(format!("phase T16 start failed: {out:?}"));
    }
    let slot =
        read_slot(&fix.map, &fix.guids, p0, steps[0].id).map_err(|e| step_tag(steps[0].id, &e))?;
    match &slot {
        Some(c) if c.spell == T16 && c.remaining == 100 && c.total == 100 && !c.channeling => {}
        other => return Err(format!("phase T16 slot shape wrong: {other:?}")),
    }
    for step in steps {
        let pre_timers = read_timers(&fix.map, p0).map_err(|e| step_tag(step.id, &e))?;
        let pre_holders =
            read_holders(&fix.map, &fix.guids, p0, step.id).map_err(|e| step_tag(step.id, &e))?;
        fix.map.tick(step.diff, step.now, TICK_UNIX);
        let post_timers = read_timers(&fix.map, p0).map_err(|e| step_tag(step.id, &e))?;
        if post_timers != step.timers {
            return Err(step_tag(step.id, "phase timers mismatch"));
        }
        let pre_dec = (
            pre_timers.0.saturating_sub(step.diff),
            pre_timers.1.saturating_sub(step.diff),
        );
        let main_obs = post_timers.0 == 2000 && pre_dec.0 == 0;
        let off_obs = post_timers.1 == 2000 && pre_dec.1 == 0;
        if main_obs != step.main_swung || off_obs != step.off_swung {
            return Err(step_tag(step.id, "phase swung mismatch"));
        }
        let post_slot =
            read_slot(&fix.map, &fix.guids, p0, step.id).map_err(|e| step_tag(step.id, &e))?;
        match (&step.slot, &post_slot) {
            (None, None) => {}
            (Some(g), Some(a)) => {
                check_cast_state(g, a, step.id, "phase slot").map_err(|e| step_tag(step.id, &e))?;
            }
            _ => return Err(step_tag(step.id, "phase slot presence mismatch")),
        }
        let post =
            read_holders(&fix.map, &fix.guids, p0, step.id).map_err(|e| step_tag(step.id, &e))?;
        check_holders(&step.holders, &post, step.id, "phase holders")
            .map_err(|e| step_tag(step.id, &e))?;
        // Firing set (ticks advanced this step) pins the
        // same-tick aura consequence.
        let mut fired = std::collections::BTreeSet::new();
        for holder in &post {
            let pre_ticks = pre_holders
                .iter()
                .find(|h| h.spell == holder.spell)
                .map(|h| {
                    h.effects
                        .iter()
                        .map(|e| e.as_ref().map_or(0, |e| e.ticks))
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            for (slot_idx, effect) in holder.effects.iter().enumerate() {
                let before = pre_ticks.get(slot_idx).copied().unwrap_or(0);
                if effect.as_ref().is_some_and(|e| e.ticks > before) {
                    fired.insert((holder.spell, slot_idx as u32));
                }
            }
        }
        let golden_fired: std::collections::BTreeSet<(u32, u32)> = step
            .ticks
            .iter()
            .map(|t| (t.spell, t.effect_index))
            .collect();
        if fired != golden_fired {
            return Err(step_tag(step.id, "phase fired set mismatch"));
        }
        if !step.expired.is_empty() {
            return Err(step_tag(step.id, "unexpected phase expiry"));
        }
        let _ = p1;
        if step.idx == 0 {
            // AU-6: blocked swing + executed cast + same-tick aura.
            hit(hits, "PIN-PHASE", "phase-order", step.idx);
        }
    }
    Ok(())
}

// Driver.

fn goldens_path() -> PathBuf {
    if let Ok(path) = std::env::var("AZEROTH_GOLDENS") {
        return PathBuf::from(path);
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../lean/goldens/tmr.jsonl")
}

fn oracle_path() -> PathBuf {
    if let Ok(path) = std::env::var("AZEROTH_ORACLE_BIN") {
        return PathBuf::from(path);
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../lean/.lake/build/bin/oracle")
}

struct RawStep {
    id: u32,
    func: String,
    inputs: BTreeMap<String, Json>,
    lean: BTreeMap<String, Json>,
}

fn parse_raw(line: &str, n: usize) -> Result<RawStep, String> {
    let val = parse_line(line).map_err(|e| format!("line {n}: {e}"))?;
    let obj = as_obj(&val, &format!("line {n}"))?;
    Ok(RawStep {
        id: as_u32(get(obj, "id").map_err(|e| format!("line {n}: {e}"))?, "id")
            .map_err(|e| format!("line {n}: {e}"))?,
        func: as_str(get(obj, "fn").map_err(|e| format!("line {n}: {e}"))?, "fn")
            .map_err(|e| format!("line {n}: {e}"))?
            .to_owned(),
        inputs: as_obj(get(obj, "in").map_err(|e| format!("line {n}: {e}"))?, "in")
            .map_err(|e| format!("line {n}: {e}"))?
            .clone(),
        lean: as_obj(
            get(obj, "lean").map_err(|e| format!("line {n}: {e}"))?,
            "lean",
        )
        .map_err(|e| format!("line {n}: {e}"))?
        .clone(),
    })
}

fn trace_of(raw: &RawStep) -> Result<String, String> {
    Ok(as_str(
        get(&raw.inputs, "trace").map_err(|e| step_tag(raw.id, &e))?,
        "trace",
    )
    .map_err(|e| step_tag(raw.id, &e))?
    .to_owned())
}

#[test]
#[allow(clippy::too_many_lines)]
fn timer_trace_drt() {
    let path = goldens_path();
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(err) => panic!("read {}: {err}", path.display()),
    };
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    assert_eq!(
        lines.len(),
        EXPECTED_STEPS as usize,
        "golden step count drift (bump EXPECTED_STEPS with the generator)"
    );
    let mut raw = Vec::new();
    for (n, line) in lines.iter().enumerate() {
        raw.push(parse_raw(line, n).unwrap_or_else(|e| panic!("{e}")));
    }
    for (n, step) in raw.iter().enumerate() {
        assert_eq!(step.id, n as u32, "golden ids not sequential");
        assert!(
            matches!(
                step.func.as_str(),
                "swing_step" | "haste_step" | "cast_step" | "aura_step" | "phase_step"
            ),
            "unknown fn {}",
            step.func
        );
    }
    // Contiguous (fn, trace) groups, each replayed on a fresh map.
    let mut groups: Vec<Vec<&RawStep>> = Vec::new();
    for step in &raw {
        let key = (
            step.func.clone(),
            trace_of(step).unwrap_or_else(|e| panic!("{e}")),
        );
        let push_new = match groups.last() {
            None => true,
            Some(last) => {
                let first = last[0];
                (
                    first.func.clone(),
                    trace_of(first).unwrap_or_else(|e| panic!("{e}")),
                ) != key
            }
        };
        if push_new {
            groups.push(Vec::new());
        }
        groups.last_mut().expect("group").push(step);
    }
    let mut hits: Hits = HashMap::new();
    for (gi, group) in groups.iter().enumerate() {
        let func = group[0].func.as_str();
        let result = match func {
            "swing_step" => {
                let mut steps = Vec::new();
                for raw in group {
                    steps.push(
                        parse_swing(raw.id, &raw.inputs, &raw.lean)
                            .unwrap_or_else(|e| panic!("{e}")),
                    );
                }
                replay_swing(&steps, &mut hits, gi as u64)
            }
            "haste_step" => {
                let mut steps = Vec::new();
                for raw in group {
                    steps.push(
                        parse_haste(raw.id, &raw.inputs, &raw.lean)
                            .unwrap_or_else(|e| panic!("{e}")),
                    );
                }
                replay_haste(&steps, &mut hits, gi as u64)
            }
            "cast_step" => {
                let mut steps = Vec::new();
                for raw in group {
                    steps.push(
                        parse_cast(raw.id, &raw.inputs, &raw.lean)
                            .unwrap_or_else(|e| panic!("{e}")),
                    );
                }
                replay_cast(&steps, &mut hits, gi as u64)
            }
            "aura_step" => {
                let mut steps = Vec::new();
                for raw in group {
                    steps.push(
                        parse_aura(raw.id, &raw.inputs, &raw.lean)
                            .unwrap_or_else(|e| panic!("{e}")),
                    );
                }
                replay_aura(&steps, &mut hits, gi as u64)
            }
            "phase_step" => {
                let mut steps = Vec::new();
                for raw in group {
                    steps.push(
                        parse_phase(raw.id, &raw.inputs, &raw.lean)
                            .unwrap_or_else(|e| panic!("{e}")),
                    );
                }
                replay_phase(&steps, &mut hits, gi as u64)
            }
            other => panic!("unknown fn {other}"),
        };
        if let Err(err) = result {
            panic!("trace '{}': {err}", trace_of(group[0]).unwrap());
        }
    }
    // Emitter stability: fresh oracle output must be byte-identical.
    let oracle = oracle_path();
    let required = std::env::var("AZEROTH_ORACLE_REQUIRED").as_deref() == Ok("1");
    if oracle.exists() {
        let out = Command::new(&oracle)
            .arg("timer-trace")
            .output()
            .unwrap_or_else(|e| panic!("run oracle {}: {e}", oracle.display()));
        assert!(out.status.success(), "oracle timer-trace failed");
        assert_eq!(
            out.stdout,
            text.as_bytes(),
            "fresh oracle output != checked-in goldens (re-emit tmr.jsonl)"
        );
    } else if required {
        panic!("oracle missing at {}", oracle.display());
    } else {
        eprintln!(
            "warning: oracle missing at {}; stability leg skipped",
            oracle.display()
        );
    }
    // Every named pin must have fired at least once.
    for key in [
        "EXC-TMR-1",
        "EXC-TMR-3",
        "EXC-TMR-4",
        "EXC-TMR-5",
        "EXC-TMR-6",
        "EXC-TMR-9",
        "EXC-TMR-10",
        "EXC-TMR-11",
        "EXC-TMR-14",
        "EXC-TMR-15",
        "EXC-TMR-18",
        "EXC-TMR-19",
        "EXC-TMR-20",
        "EXC-TMR-21",
        "EXC-TMR-25",
        "EXC-TMR-26",
        "PIN-321",
        "PIN-322",
        "PIN-323",
        "PIN-PHASE",
    ] {
        let list = hits.get(key).cloned().unwrap_or_default();
        assert!(!list.is_empty(), "{key} never fired");
        eprintln!("{key}: {} hits", list.len());
    }
}

/// JEF-321: the off-hand swings while the main hand is on
/// cooldown — C++ fires the hands independently
/// (`Unit.cpp:395-396` early-out needs both timers unready,
/// `:408-428` each hand then swings on its own).
#[test]
fn offhand_swings_while_main_on_cooldown() {
    // JEF-543 Proposal A: stage the victim at the caster's spot
    // (distance 0, inside the 1.4yd no-facing-check bubble) so the
    // independence shape survives the facing gate.
    let mut fix = setup(false, false, false, 321);
    let atk = fix.guids[0];
    let victim = fix.guids[1];
    fix.map
        .players
        .get_mut(&atk)
        .expect("attacker player")
        .player
        .has_offhand_weapon = true;
    {
        let unit = fix.map.unit_base_mut(atk).expect("attacker base");
        unit.values()
            .set_f32(offsets::UNIT_FIELD_BASEATTACKTIME, 2000.0);
        unit.values()
            .set_f32(offsets::UNIT_FIELD_BASEATTACKTIME + 1, 1500.0);
    }
    fix.map.attack_start(atk, victim);
    fix.map
        .unit_base_mut(atk)
        .expect("attacker base")
        .attack_timers = [500, 0];
    assert!(
        fix.map.can_reach_melee(atk, victim),
        "victim must be in reach"
    );
    assert!(
        !fix.map.casts.contains_key(&atk),
        "no cast may block the swing"
    );
    fix.map.update_melee_attacking(atk);
    let timers = fix.map.unit_base(atk).expect("attacker base").attack_timers;
    assert_eq!(timers[0], 500, "main hand on cooldown must not swing");
    assert_eq!(
        timers[1], 1500,
        "off-hand must swing while the main hand is on cooldown"
    );
}

/// JEF-322: an unlimited-range channel on another unit still
/// drains and decrements — C++ decrements duration + drain clock
/// at `SpellAuras.cpp:7140-7176` before the `:7199-7201`
/// unlimited-range return, which skips only the distance test.
#[test]
fn nodist_channel_drains_and_decrements() {
    let mut fix = setup(true, false, false, 322);
    let caster = fix.guids[0];
    let victim = fix.guids[1];
    // T12 is the no-dist-limit stand-in with a 10-mana
    // per-second cost in the shared fixture.
    fix.map.unit_set_power(caster, power::MANA, 100);
    let out = fix.map.cast_spell(
        caster,
        T12,
        CastTarget::Unit(victim),
        CastOptions {
            triggered: false,
            skip_known: true,
            ..Default::default()
        },
    );
    assert_eq!(out, CastOutcome::Started, "nodist channel must start");
    assert!(
        fix.map.casts.get(&caster).is_some_and(|c| c.channeling),
        "instant nodist cast must enter channeling"
    );
    // Park the victim far past the friendly 1.25 tolerance: the
    // channel must neither interrupt (range skipped) nor freeze
    // (drain + decrement still run).
    let cpos = fix.map.unit_position(caster).expect("caster positioned");
    let far = mangos_movement::movement_info::Position::new(cpos.x + 100.0, cpos.y, cpos.z, 0.0);
    fix.map.teleport_unit_within_map(victim, far);
    fix.map.update_casts(1500);
    let cast = fix
        .map
        .casts
        .get(&caster)
        .expect("unlimited-range channel must survive far away");
    assert_eq!(
        cast.remaining_ms, 3500,
        "unlimited-range channel must decrement"
    );
    assert_eq!(
        cast.channel_cost_ms, 1000,
        "due drain must reset the cost clock"
    );
    assert_eq!(
        fix.map.unit_power(caster, power::MANA),
        90,
        "unlimited-range channel must drain"
    );
}

/// JEF-323: a channel shortened to zero ends interrupted and its
/// holders are removed — C++ shortens the holders in
/// `DelayedChannel` then interrupts (`Spell.cpp:7598-7618`), and
/// `cancel()` strips the hit targets' auras (`Spell.cpp:3646-3658`
/// plus `SendChannelUpdate(0, true)`).
#[test]
fn shortened_channel_to_zero_removes_holders() {
    let mut fix = setup(true, false, false, 323);
    let caster = fix.guids[0];
    let victim = fix.guids[1];
    // T5 is the channeled 3000 ms stand-in with the
    // channel-duration pushback flag in the shared fixture.
    let out = fix.map.cast_spell(
        caster,
        T5,
        CastTarget::Unit(victim),
        CastOptions {
            triggered: false,
            skip_known: true,
            ..Default::default()
        },
    );
    assert_eq!(out, CastOutcome::Started, "T5 channel must start");
    assert!(
        fix.map.casts.get(&caster).is_some_and(|c| c.channeling),
        "instant T5 cast must enter channeling"
    );
    // One matching holder per unit plus a decoy of another spell
    // on the victim (mirrors cs9Holder/cs9Decoy).
    let holder = || LeanHolder {
        spell: T5,
        caster: 0,
        duration: 5000,
        max_duration: 5000,
        effects: vec![
            Some(LeanEffect {
                aura_type: 3,
                amount: 10,
                misc: 0,
                period: 2000,
                timer: 2000,
                ticks: 0,
            }),
            None,
            None,
        ],
    };
    push_fabricated(&mut fix.map, &fix.guids, 1, &holder(), 323).expect("fab victim holder");
    push_fabricated(&mut fix.map, &fix.guids, 0, &holder(), 323).expect("fab caster holder");
    let decoy = LeanHolder {
        spell: 9000,
        ..holder()
    };
    push_fabricated(&mut fix.map, &fix.guids, 1, &decoy, 323).expect("fab decoy");
    // Five pushbacks total exactly the 3000 ms channel
    // (1000+800+600+400+200), ending it shortened-to-zero.
    for _ in 0..5 {
        fix.map.deal_damage(victim, caster, 1, false);
    }
    assert!(
        !fix.map.casts.contains_key(&caster),
        "shortened-to-zero channel must end"
    );
    for (idx, guid) in [victim, caster].iter().enumerate() {
        let base = fix.map.unit_base(*guid).expect("unit base");
        assert!(
            base.auras
                .iter()
                .all(|h| !(h.spell_id == T5 && h.caster == caster)),
            "matching holders must be removed from unit {idx}"
        );
    }
    let victim_base = fix.map.unit_base(victim).expect("victim base");
    assert!(
        victim_base.auras.iter().any(|h| h.spell_id == 9000),
        "decoy holder of another spell must survive"
    );
}
