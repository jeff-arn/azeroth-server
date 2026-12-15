//! Differential trace test: Lean threat golden traces vs the real
//! `mangos-threat` machine (crate side).
//!
//! Lean pilot threat seam, slice JEF-386. The Lean oracle
//! (`lean/AzerothSpec/ThreatGen.lean`, driven as `lake exe oracle
//! threat`) emits one JSON object per line pinning a scripted threat op
//! to the model's verdict plus the FULL post-step machine state; this
//! test replays every `side = crate` step through the real
//! `ThreatManager`/`HatedByList` machine and diffs. The `side = live`
//! lines belong to the `mangos-map` harness
//! (`vmangos-rs/crates/mangos-map/src/threat_trace_tests.rs`); the
//! checked-in copy lives at `lean/goldens/threat.jsonl`.
//!
//! No production code is touched: this integration test is the whole
//! Rust side for the crate half (the crate API is public, so no
//! in-crate placement is needed), and the oracle is driven
//! exe-over-pipes/JSON only (no `@[extern]` FFI anywhere on this
//! path). One golden file, two harnesses — the SRP slice's precedent.
//!
//! Replay rules, per step:
//!
//! * The golden `host` descriptor builds a `FakeHost` with the exact
//!   gate lists and modifier rationals; the harness asserts the host
//!   is identical on every step of a trace (host constancy).
//! * Each op dispatches to the real crate call (`add_threat`,
//!   `add_threat_directly`, `modify_threat_percent`, `taunt_apply`,
//!   `select_next_victim`, `threat_assist`, ...). Query ops
//!   (`select`, `hostile`, `calc`, `query`) diff their verdicts;
//!   transition ops diff the FULL post-step state of every trace
//!   manager (owner, current victim, dirty flag, online/offline rows
//!   in list order with threat, temp modifier, online and accessible
//!   flags) plus the hated-by attacker list.
//! * Every golden rational is exactly representable in `f32`, and
//!   every `f32` operation on golden values is exact; the harness
//!   converts with `rat_to_f32_exact` (inexact goldens fail loudly)
//!   and compares with `to_bits` — except IDEAL-THR-1 below.
//!
//! Known divergence: IDEAL-THR-1. The model idealizes `f32` as exact
//! `Rat`. At the exact-integer 130% boundary (90, 117), `1.3f32 * 90`
//! rounds just below 117, so Rust switches to the challenger where
//! the model keeps the current victim. The `select-f32-130` step is
//! allowlisted by predicate: the harness asserts Rust selects the
//! challenger there (and the model verdict says current), asserts the
//! 116/118 neighbors agree, and fails if the divergence ever goes
//! missing. The other sweep pairs (170, 221), (180, 234), (190, 247)
//! share the mechanism and are documented, not re-allowlisted.
//!
//! Named behavior pins (one exact predicate each, hit lists asserted
//! non-empty at the end; the Lean model matches the Rust side of
//! every EXC, so these pin behavior, not divergence): calc zero
//! early-out and stage order; clamp at zero; the pet chain (register,
//! negative skip, self stop, GM offline, reject stop); the four dirty
//! quadrants plus zero-delta calm; offline refresh move/stay; direct
//! creation (negative, noNew, self, blocked, GM); gated
//! reject/zeroed-assist/no-threat; percent arms (`-100` keeps,
//! `-101` deletes online only, offline untouched); temp level/clamp
//! (reset lands on 15, not 10), the temp-zero asymmetry, reset
//! no-op; taunt raise/second-noop/noop-cases, fade roundtrip,
//! fade-after-damage, fade-after-clamped-loss, offline fade no-op;
//! offline appends, coming-online append + the strict 11/10 dirty
//! lines; refresh writes accessible=false (P-THR-27); destroyed rows
//! kept; removal (non-current calm, offline-current forget+dirty);
//! stable sort, clean/short update arms, head-not-max mostHated; the
//! 110/111/120/130/131 census with and without melee reach; unsorted,
//! no-current, empty, invalid, low-priority two-pass, and abort
//! selection; hostile remember (incl. none); query pins,
//! unchecked victim store (EXC-THR-15), victim-if-can, clear keeping
//! dirty; hated-by sync, divided/single/gated/empty/zero-link
//! assists (the zero-link is the EXC-THR-13 crate side),
//! missing-table skips, percent/temp/online fan-outs, table updates,
//! and the three delete shapes.
//!
//! Layout: `AZEROTH_GOLDENS` overrides the golden file (default:
//! `lean/goldens/threat.jsonl` beside the workspace root, located via
//! `CARGO_MANIFEST_DIR`). When the oracle binary is present
//! (`AZEROTH_ORACLE_BIN`, default
//! `lean/.lake/build/bin/oracle`) the test additionally re-emits
//! fresh traces over pipes and requires byte-identical output
//! (emitter stability); otherwise that leg is skipped with a warning
//! unless `AZEROTH_ORACLE_REQUIRED=1`, in which case absence fails.
#![allow(clippy::float_cmp)]

use std::collections::{BTreeMap, HashMap, HashSet};

use mangos_guid::ObjectGuid;
use mangos_threat::hated_by::ThreatManagerResolver;
use mangos_threat::{
    AddDecision, HatedByList, HostileRef, ThreatHost, ThreatManager, ThreatSpell, calc_threat,
};

/// Expected `side = crate` step count. Bump together with the generator.
const EXPECTED_CRATE_STEPS: u32 = 461;

/// Expected total golden lines (crate + live). Guards truncation.
const EXPECTED_TOTAL_LINES: u32 = 669;

/// GUID base: golden nats map to `BASE + n` (creature-kind space; the
/// fake host never reads guid kind, only golden lists).
const GUID_BASE: u64 = 0xF130_0000_0000_0000;

fn g(n: u64) -> ObjectGuid {
    ObjectGuid::from_raw(GUID_BASE + n)
}

fn raw(guid: ObjectGuid) -> u64 {
    guid.raw() - GUID_BASE
}

// Minimal JSON parser (objects, arrays, strings, integers, booleans).
// The schema has no floats or nulls; the parser rejects them so
// emitter drift fails loudly. (`null` IS in the schema for missing
// hated-by/spell/rows — parsed explicitly below.)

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

fn as_u64(val: &Json, what: &str) -> Result<u64, String> {
    let n = as_int(val, what)?;
    u64::try_from(n).map_err(|_| format!("{what} out of u64 range: {n}"))
}

fn as_u32(val: &Json, what: &str) -> Result<u32, String> {
    let n = as_int(val, what)?;
    u32::try_from(n).map_err(|_| format!("{what} out of u32 range: {n}"))
}

fn as_i32(val: &Json, what: &str) -> Result<i32, String> {
    let n = as_int(val, what)?;
    i32::try_from(n).map_err(|_| format!("{what} out of i32 range: {n}"))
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

fn as_opt_nat(val: &Json, what: &str) -> Result<Option<u64>, String> {
    let n = as_int(val, what)?;
    if n == -1 {
        Ok(None)
    } else {
        u64::try_from(n)
            .map(Some)
            .map_err(|_| format!("{what} out of range: {n}"))
    }
}

/// A `{"num": "I", "den": "D"}` rational with decimal strings.
fn as_rat(val: &Json, what: &str) -> Result<(i128, i128), String> {
    let obj = as_obj(val, what)?;
    let num = as_str(get(obj, "num")?, &format!("{what}.num"))?;
    let den = as_str(get(obj, "den")?, &format!("{what}.den"))?;
    let num = num
        .parse::<i128>()
        .map_err(|err| format!("{what}.num bad integer: {err}"))?;
    let den = den
        .parse::<i128>()
        .map_err(|err| format!("{what}.den bad integer: {err}"))?;
    if den <= 0 {
        return Err(format!("{what}.den not positive: {den}"));
    }
    Ok((num, den))
}

/// Exact rational to `f32`, asserting exact representability: every
/// golden value is `f32`-exact by construction, so an inexact
/// conversion is emitter drift and fails loudly.
#[allow(clippy::cast_precision_loss)]
fn rat_to_f32_exact((num, den): (i128, i128), what: &str) -> Result<f32, String> {
    let approx = (num as f64) / (den as f64);
    let f = approx as f32;
    let back = (f as f64) * (den as f64);
    if (back - num as f64).abs() > 0.0 {
        return Err(format!(
            "{what}={num}/{den} not f32-exact (got {f}); emitter drift"
        ));
    }
    Ok(f)
}

// Golden-driven host: every gate list plus the four modifier
// rationals comes from the line, mirroring the Lean `buildHost`
// exactly (spellmod adds, crit multiplies, total maps t to
// t * mult + add).

/// Parsed `host` descriptor (kept for the constancy check).
#[derive(Debug, Clone, PartialEq)]
struct HostSpec {
    spellmod_add: f32,
    crit_mult: f32,
    total_mult: f32,
    total_add: f32,
    reject: HashSet<u64>,
    zeroed: HashSet<u64>,
    direct_blocked: HashSet<u64>,
    gm: HashSet<u64>,
    refresh_offline: HashSet<u64>,
    pet_owners: HashMap<u64, u64>,
    out_of_area: HashSet<u64>,
    invalid: HashSet<u64>,
    low_priority: HashSet<u64>,
    melee_reach: HashSet<u64>,
    factions: HashMap<u64, u32>,
}

fn as_nat_set(val: &Json, what: &str) -> Result<HashSet<u64>, String> {
    let mut out = HashSet::new();
    for item in as_arr(val, what)? {
        out.insert(as_u64(item, &format!("{what}[]"))?);
    }
    Ok(out)
}

fn as_nat_pairs(val: &Json, what: &str) -> Result<Vec<(u64, u64)>, String> {
    let mut out = Vec::new();
    for item in as_arr(val, what)? {
        let pair = as_arr(item, &format!("{what}[]"))?;
        if pair.len() != 2 {
            return Err(format!("{what}[] pair len {} != 2", pair.len()));
        }
        out.push((as_u64(&pair[0], what)?, as_u64(&pair[1], what)?));
    }
    Ok(out)
}

fn parse_host(val: &Json, what: &str) -> Result<HostSpec, String> {
    let obj = as_obj(val, what)?;
    let rat = |key: &str| -> Result<f32, String> {
        let pair = as_rat(get(obj, key)?, &format!("{what}.{key}"))?;
        rat_to_f32_exact(pair, &format!("{what}.{key}"))
    };
    let factions: HashMap<u64, u32> = as_nat_pairs(get(obj, "factions")?, "factions")?
        .into_iter()
        .map(|(u, f)| {
            u32::try_from(f)
                .map(|f| (u, f))
                .map_err(|_| format!("faction out of u32 range: {f}"))
        })
        .collect::<Result<_, _>>()?;
    Ok(HostSpec {
        spellmod_add: rat("sa")?,
        crit_mult: rat("cm")?,
        total_mult: rat("tm")?,
        total_add: rat("ta")?,
        reject: as_nat_set(get(obj, "reject")?, "reject")?,
        zeroed: as_nat_set(get(obj, "zeroed")?, "zeroed")?,
        direct_blocked: as_nat_set(get(obj, "direct_blocked")?, "direct_blocked")?,
        gm: as_nat_set(get(obj, "gm")?, "gm")?,
        refresh_offline: as_nat_set(get(obj, "refresh_offline")?, "refresh_offline")?,
        pet_owners: as_nat_pairs(get(obj, "pet_owners")?, "pet_owners")?
            .into_iter()
            .collect(),
        out_of_area: as_nat_set(get(obj, "out")?, "out")?,
        invalid: as_nat_set(get(obj, "invalid")?, "invalid")?,
        low_priority: as_nat_set(get(obj, "low")?, "low")?,
        melee_reach: as_nat_set(get(obj, "melee")?, "melee")?,
        factions,
    })
}

struct FakeHost {
    spec: HostSpec,
}

impl FakeHost {
    fn nat(guid: ObjectGuid) -> u64 {
        raw(guid)
    }
}

impl ThreatHost for FakeHost {
    fn spellmod_threat(&self, _hated: ObjectGuid, _spell_id: u32, threat: f32) -> f32 {
        threat + self.spec.spellmod_add
    }

    fn crit_threat_multiplier(&self, _hated: ObjectGuid, _school_mask: u32) -> f32 {
        self.spec.crit_mult
    }

    fn apply_total_threat_modifier(
        &self,
        _hated: ObjectGuid,
        threat: f32,
        _school_mask: u32,
    ) -> f32 {
        threat * self.spec.total_mult + self.spec.total_add
    }

    fn add_gate(&self, _owner: ObjectGuid, victim: ObjectGuid, is_assist: bool) -> AddDecision {
        let v = Self::nat(victim);
        if self.spec.reject.contains(&v) {
            AddDecision::Reject
        } else if is_assist && self.spec.zeroed.contains(&v) {
            AddDecision::ZeroedAssist
        } else {
            AddDecision::Allow
        }
    }

    fn direct_gate(&self, _owner: ObjectGuid, victim: ObjectGuid) -> bool {
        !self.spec.direct_blocked.contains(&Self::nat(victim))
    }

    fn is_gamemaster_player(&self, victim: ObjectGuid) -> bool {
        self.spec.gm.contains(&Self::nat(victim))
    }

    fn refresh_online(&self, _owner: ObjectGuid, victim: ObjectGuid) -> bool {
        !self.spec.refresh_offline.contains(&Self::nat(victim))
    }

    fn pet_owner_to_register(&self, _owner: ObjectGuid, victim: ObjectGuid) -> Option<ObjectGuid> {
        self.spec.pet_owners.get(&Self::nat(victim)).map(|o| g(*o))
    }

    fn out_of_threat_area(&self, _attacker: ObjectGuid, target: ObjectGuid) -> bool {
        self.spec.out_of_area.contains(&Self::nat(target))
    }

    fn valid_attack_target(&self, _attacker: ObjectGuid, target: ObjectGuid) -> bool {
        !self.spec.invalid.contains(&Self::nat(target))
    }

    fn low_priority_target(&self, _attacker: ObjectGuid, target: ObjectGuid) -> bool {
        self.spec.low_priority.contains(&Self::nat(target))
    }

    fn can_reach_with_melee(&self, _attacker: ObjectGuid, target: ObjectGuid) -> bool {
        self.spec.melee_reach.contains(&Self::nat(target))
    }

    fn faction_id(&self, unit: ObjectGuid) -> u32 {
        self.spec
            .factions
            .get(&Self::nat(unit))
            .copied()
            .unwrap_or(0)
    }
}

/// Ordered resolver over the trace managers (unique owners by
/// authorship, the production shape; Lean first-key-wins duplicates
/// are theorem-pinned only).
struct MapResolver<'a> {
    managers: &'a mut HashMap<u64, ThreatManager>,
}

impl ThreatManagerResolver for MapResolver<'_> {
    fn manager_mut(&mut self, owner: ObjectGuid) -> Option<&mut ThreatManager> {
        self.managers.get_mut(&raw(owner))
    }
}

// Step context: failures plus pin hits.

struct Ctx {
    failures: Vec<String>,
    pins: BTreeMap<&'static str, Vec<String>>,
}

impl Ctx {
    fn fail(&mut self, msg: String) {
        self.failures.push(msg);
    }

    fn hit(&mut self, name: &'static str, here: String) {
        self.pins.entry(name).or_default().push(here);
    }
}

fn step_tag(trace: &str, step: u32, op: &str) -> String {
    format!("{trace}#{step} ({op})")
}

// Parsed step: op inputs plus the expected post-step state.

/// Parsed spell facts (`null` = no spell).
fn parse_spell(val: &Json, what: &str) -> Result<Option<ThreatSpell>, String> {
    if matches!(val, Json::Null) {
        return Ok(None);
    }
    let obj = as_obj(val, what)?;
    Ok(Some(ThreatSpell {
        id: as_u32(get(obj, "id")?, &format!("{what}.id"))?,
        school_mask: as_u32(get(obj, "mask")?, &format!("{what}.mask"))?,
        no_threat: as_bool(get(obj, "no_threat")?, &format!("{what}.no_threat"))?,
        no_helpful_threat: as_bool(get(obj, "no_helpful")?, &format!("{what}.no_helpful"))?,
    }))
}

fn parse_rat_f32(val: &Json, what: &str) -> Result<f32, String> {
    let pair = as_rat(val, what)?;
    rat_to_f32_exact(pair, what)
}

/// Expected row.
struct ExpRef {
    target: u64,
    threat: f32,
    temp: f32,
    online: bool,
    accessible: bool,
}

fn parse_ref(val: &Json, what: &str) -> Result<ExpRef, String> {
    let obj = as_obj(val, what)?;
    Ok(ExpRef {
        target: as_u64(get(obj, "target")?, &format!("{what}.target"))?,
        threat: parse_rat_f32(get(obj, "threat")?, &format!("{what}.threat"))?,
        temp: parse_rat_f32(get(obj, "temp")?, &format!("{what}.temp"))?,
        online: as_bool(get(obj, "online")?, &format!("{what}.online"))?,
        accessible: as_bool(get(obj, "accessible")?, &format!("{what}.accessible"))?,
    })
}

/// Expected manager post-state.
struct ExpManager {
    owner: u64,
    victim: Option<u64>,
    dirty: bool,
    online: Vec<ExpRef>,
    offline: Vec<ExpRef>,
}

fn parse_manager(val: &Json, what: &str) -> Result<ExpManager, String> {
    let obj = as_obj(val, what)?;
    let rows = |key: &str| -> Result<Vec<ExpRef>, String> {
        as_arr(get(obj, key)?, &format!("{what}.{key}"))?
            .iter()
            .enumerate()
            .map(|(i, r)| parse_ref(r, &format!("{what}.{key}[{i}]")))
            .collect()
    };
    Ok(ExpManager {
        owner: as_u64(get(obj, "owner")?, &format!("{what}.owner"))?,
        victim: as_opt_nat(get(obj, "victim")?, &format!("{what}.victim"))?,
        dirty: as_bool(get(obj, "dirty")?, &format!("{what}.dirty"))?,
        online: rows("online")?,
        offline: rows("offline")?,
    })
}

/// Expected hated-by post-state.
struct ExpHatedBy {
    owner: u64,
    attackers: Vec<u64>,
}

fn parse_hated_by(val: &Json, what: &str) -> Result<Option<ExpHatedBy>, String> {
    if matches!(val, Json::Null) {
        return Ok(None);
    }
    let obj = as_obj(val, what)?;
    let mut attackers = Vec::new();
    for item in as_arr(get(obj, "attackers")?, &format!("{what}.attackers"))? {
        attackers.push(as_u64(item, &format!("{what}.attackers[]"))?);
    }
    Ok(Some(ExpHatedBy {
        owner: as_u64(get(obj, "owner")?, &format!("{what}.owner"))?,
        attackers,
    }))
}

/// One parsed crate step: inputs plus expectations.
struct Step {
    trace: String,
    idx: u32,
    mgr: u64,
    op: String,
    inputs: BTreeMap<String, Json>,
    verdict: BTreeMap<String, Json>,
    managers: Vec<ExpManager>,
    hated_by: Option<ExpHatedBy>,
}

fn parse_step(val: &Json) -> Result<Step, String> {
    let obj = as_obj(val, "line")?;
    if as_str(get(obj, "fn")?, "fn")? != "thr_step" {
        return Err("not a thr_step line".to_owned());
    }
    let inputs = as_obj(get(obj, "in")?, "in")?;
    if as_str(get(inputs, "side")?, "side")? != "crate" {
        return Err("not a crate line".to_owned());
    }
    let out = as_obj(get(obj, "lean")?, "lean")?;
    let managers = as_arr(get(out, "mgrs")?, "mgrs")?
        .iter()
        .enumerate()
        .map(|(i, m)| parse_manager(m, &format!("mgrs[{i}]")))
        .collect::<Result<_, _>>()?;
    Ok(Step {
        trace: as_str(get(inputs, "trace")?, "trace")?.to_owned(),
        idx: as_u32(get(inputs, "step")?, "step")?,
        mgr: as_u64(get(inputs, "mgr")?, "mgr")?,
        op: as_str(get(inputs, "op")?, "op")?.to_owned(),
        inputs: inputs.clone(),
        verdict: as_obj(get(out, "verdict")?, "verdict")?.clone(),
        managers,
        hated_by: parse_hated_by(get(out, "hatedby")?, "hatedby")?,
    })
}

impl Step {
    fn here(&self) -> String {
        step_tag(&self.trace, self.idx, &self.op)
    }

    fn input(&self, key: &str) -> Result<&Json, String> {
        get(&self.inputs, key).map_err(|err| format!("{}: {err}", self.here()))
    }

    fn nat(&self, key: &str) -> Result<u64, String> {
        as_u64(self.input(key)?, key).map_err(|err| format!("{}: {err}", self.here()))
    }

    fn opt_nat(&self, key: &str) -> Result<Option<u64>, String> {
        as_opt_nat(self.input(key)?, key).map_err(|err| format!("{}: {err}", self.here()))
    }

    fn boolean(&self, key: &str) -> Result<bool, String> {
        as_bool(self.input(key)?, key).map_err(|err| format!("{}: {err}", self.here()))
    }

    fn amount(&self, key: &str) -> Result<f32, String> {
        parse_rat_f32(self.input(key)?, key).map_err(|err| format!("{}: {err}", self.here()))
    }

    fn percent(&self, key: &str) -> Result<i32, String> {
        as_i32(self.input(key)?, key).map_err(|err| format!("{}: {err}", self.here()))
    }

    fn mask(&self, key: &str) -> Result<u32, String> {
        as_u32(self.input(key)?, key).map_err(|err| format!("{}: {err}", self.here()))
    }

    fn spell(&self, key: &str) -> Result<Option<ThreatSpell>, String> {
        parse_spell(self.input(key)?, key).map_err(|err| format!("{}: {err}", self.here()))
    }

    fn verdict_nat(&self, key: &str) -> Result<Option<u64>, String> {
        let val = get(&self.verdict, key).map_err(|err| format!("{}: {err}", self.here()))?;
        as_opt_nat(val, key).map_err(|err| format!("{}: {err}", self.here()))
    }

    fn verdict_rat(&self, key: &str) -> Result<f32, String> {
        let val = get(&self.verdict, key).map_err(|err| format!("{}: {err}", self.here()))?;
        parse_rat_f32(val, key).map_err(|err| format!("{}: {err}", self.here()))
    }
}

// Trace replay: one live machine per trace, exactly one step index
// sequence, host/roster constancy enforced.

/// Live trace machine.
struct TraceState {
    managers: HashMap<u64, ThreatManager>,
    hated_by: Option<HatedByList>,
    host: HostSpec,
    roster: Vec<u64>,
    roster_hated_by: Option<u64>,
    next_step: u32,
}

fn parse_roster(val: &Json, what: &str) -> Result<Vec<u64>, String> {
    as_arr(val, what)?
        .iter()
        .map(|o| as_u64(o, &format!("{what}[]")))
        .collect()
}

impl TraceState {
    fn new(step: &Step) -> Result<Self, String> {
        let host = parse_host(
            get(&step.inputs, "host").map_err(|err| format!("{}: {err}", step.here()))?,
            "host",
        )
        .map_err(|err| format!("{}: {err}", step.here()))?;
        let roster = parse_roster(
            get(&step.inputs, "mgrs").map_err(|err| format!("{}: {err}", step.here()))?,
            "mgrs",
        )
        .map_err(|err| format!("{}: {err}", step.here()))?;
        let roster_hated_by = as_opt_nat(
            get(&step.inputs, "hatedby").map_err(|err| format!("{}: {err}", step.here()))?,
            "hatedby",
        )
        .map_err(|err| format!("{}: {err}", step.here()))?;
        let managers = roster
            .iter()
            .map(|o| (*o, ThreatManager::new(g(*o))))
            .collect();
        Ok(Self {
            managers,
            hated_by: roster_hated_by.map(|o| HatedByList::new(g(o))),
            host,
            roster,
            roster_hated_by,
            next_step: 0,
        })
    }

    /// Enforce step order plus host/roster constancy.
    fn check_constancy(&self, ctx: &mut Ctx, step: &Step) {
        if step.idx != self.next_step {
            ctx.fail(format!(
                "{}: step {} out of order (want {})",
                step.here(),
                step.idx,
                self.next_step
            ));
        }
        match step.inputs.get("host") {
            None => ctx.fail(format!("{}: missing host", step.here())),
            Some(val) => match parse_host(val, "host") {
                Ok(host) if host == self.host => {}
                Ok(_) => ctx.fail(format!("{}: host drift within trace", step.here())),
                Err(err) => ctx.fail(format!("{}: {err}", step.here())),
            },
        }
        match step.inputs.get("mgrs") {
            None => ctx.fail(format!("{}: missing mgrs", step.here())),
            Some(val) => match parse_roster(val, "mgrs") {
                Ok(roster) if roster == self.roster => {}
                Ok(_) => ctx.fail(format!("{}: mgr roster drift within trace", step.here())),
                Err(err) => ctx.fail(format!("{}: {err}", step.here())),
            },
        }
        match step.inputs.get("hatedby") {
            None => ctx.fail(format!("{}: missing hatedby", step.here())),
            Some(val) => match as_opt_nat(val, "hatedby") {
                Ok(hb) if hb == self.roster_hated_by => {}
                Ok(_) => ctx.fail(format!(
                    "{}: hated-by roster drift within trace",
                    step.here()
                )),
                Err(err) => ctx.fail(format!("{}: {err}", step.here())),
            },
        }
    }
}

/// Exact `f32` equality on bits (no NaN appears in the goldens).
fn check_bits(ctx: &mut Ctx, here: &str, what: &str, rust: f32, lean: f32) {
    if rust.to_bits() != lean.to_bits() {
        ctx.fail(format!(
            "{here}: {what}: rust {rust} ({:#010x}) != lean {lean} ({:#010x})",
            rust.to_bits(),
            lean.to_bits()
        ));
    }
}

fn check_row(ctx: &mut Ctx, here: &str, what: &str, rust: &HostileRef, lean: &ExpRef) {
    let target = raw(rust.target());
    if target != lean.target {
        ctx.fail(format!(
            "{here}: {what}: target {target} != {}",
            lean.target
        ));
    }
    check_bits(
        ctx,
        here,
        &format!("{what}.threat"),
        rust.threat(),
        lean.threat,
    );
    check_bits(
        ctx,
        here,
        &format!("{what}.temp"),
        rust.temp_modifier(),
        lean.temp,
    );
    if rust.online() != lean.online {
        ctx.fail(format!(
            "{here}: {what}: online {} != {}",
            rust.online(),
            lean.online
        ));
    }
    if rust.accessible() != lean.accessible {
        ctx.fail(format!(
            "{here}: {what}: accessible {} != {}",
            rust.accessible(),
            lean.accessible
        ));
    }
}

/// Diff one manager fully: victim, dirty, both containers in order.
fn check_manager(ctx: &mut Ctx, here: &str, rust: &ThreatManager, lean: &ExpManager) {
    let victim = rust.current_victim().map(raw);
    if victim != lean.victim {
        ctx.fail(format!(
            "{here}: mgr {}: victim {victim:?} != {:?}",
            lean.owner, lean.victim
        ));
    }
    if rust.is_dirty() != lean.dirty {
        ctx.fail(format!(
            "{here}: mgr {}: dirty {} != {}",
            lean.owner,
            rust.is_dirty(),
            lean.dirty
        ));
    }
    if rust.threat_list().len() != lean.online.len() {
        ctx.fail(format!(
            "{here}: mgr {}: online len {} != {}",
            lean.owner,
            rust.threat_list().len(),
            lean.online.len()
        ));
    }
    for (i, (r, l)) in rust
        .threat_list()
        .iter()
        .zip(lean.online.iter())
        .enumerate()
    {
        check_row(ctx, here, &format!("mgr {} online[{i}]", lean.owner), r, l);
    }
    if rust.offline_list().len() != lean.offline.len() {
        ctx.fail(format!(
            "{here}: mgr {}: offline len {} != {}",
            lean.owner,
            rust.offline_list().len(),
            lean.offline.len()
        ));
    }
    for (i, (r, l)) in rust
        .offline_list()
        .iter()
        .zip(lean.offline.iter())
        .enumerate()
    {
        check_row(ctx, here, &format!("mgr {} offline[{i}]", lean.owner), r, l);
    }
}

/// Run one op against the live machine, diffing verdicts for
/// query ops. Returns `Err` on malformed inputs (missing manager,
/// missing hated-by list, unknown op); semantic mismatches go to
/// `ctx.fail`.
#[allow(clippy::too_many_lines)]
fn run_op(ctx: &mut Ctx, step: &Step, state: &mut TraceState) -> Result<(), String> {
    let here = step.here();
    let host = FakeHost {
        spec: state.host.clone(),
    };
    // Hated-by ops ignore the `mgr` field (they run on the trace
    // list); every other op needs its manager in the roster.
    let uses_mgr = !matches!(
        step.op.as_str(),
        "note_hater"
            | "forget_hater"
            | "assist"
            | "pct_all"
            | "temp_all"
            | "online_all"
            | "online_for"
            | "update_tables"
            | "del_refs"
            | "del_ref_for"
            | "del_ref_faction"
    );
    if uses_mgr && !state.managers.contains_key(&step.mgr) {
        return Err(format!("{}: mgr {} not in roster", here, step.mgr));
    }
    match step.op.as_str() {
        "add" => {
            let mgr = state.managers.get_mut(&step.mgr).expect("roster checked");
            mgr.add_threat(
                &host,
                g(step.nat("victim")?),
                step.amount("amt")?,
                step.boolean("crit")?,
                step.mask("mask")?,
                step.spell("spell")?.as_ref(),
                step.boolean("assist")?,
            );
        }
        "add_simple" => {
            let mgr = state.managers.get_mut(&step.mgr).expect("roster checked");
            mgr.add_threat_simple(&host, g(step.nat("victim")?), step.amount("amt")?);
        }
        "add_direct" => {
            let mgr = state.managers.get_mut(&step.mgr).expect("roster checked");
            mgr.add_threat_directly(
                &host,
                g(step.nat("victim")?),
                step.amount("amt")?,
                step.boolean("no_new")?,
            );
        }
        "pct" => {
            let mgr = state.managers.get_mut(&step.mgr).expect("roster checked");
            mgr.add_threat_percent_to(&host, g(step.nat("target")?), step.percent("percent")?);
        }
        "modify_pct" => {
            let mgr = state.managers.get_mut(&step.mgr).expect("roster checked");
            mgr.modify_threat_percent(&host, g(step.nat("victim")?), step.percent("percent")?);
        }
        "set" => {
            let mgr = state.managers.get_mut(&step.mgr).expect("roster checked");
            mgr.set_threat_of(&host, g(step.nat("target")?), step.amount("level")?);
        }
        "set_temp" => {
            let mgr = state.managers.get_mut(&step.mgr).expect("roster checked");
            mgr.set_temp_threat_of(&host, g(step.nat("target")?), step.amount("level")?);
        }
        "set_temp_mod" => {
            let mgr = state.managers.get_mut(&step.mgr).expect("roster checked");
            mgr.set_temp_modifier_of(&host, g(step.nat("target")?), step.amount("modifier")?);
        }
        "reset_temp" => {
            let mgr = state.managers.get_mut(&step.mgr).expect("roster checked");
            mgr.reset_temp_threat_of(&host, g(step.nat("target")?));
        }
        "taunt" => {
            let mgr = state.managers.get_mut(&step.mgr).expect("roster checked");
            mgr.taunt_apply(&host, g(step.nat("taunter")?));
        }
        "taunt_fade" => {
            let mgr = state.managers.get_mut(&step.mgr).expect("roster checked");
            mgr.taunt_fade_out(&host, g(step.nat("taunter")?));
        }
        "set_online" => {
            let mgr = state.managers.get_mut(&step.mgr).expect("roster checked");
            mgr.set_online_offline_state_of(g(step.nat("target")?), step.boolean("online")?);
        }
        "set_access" => {
            let mgr = state.managers.get_mut(&step.mgr).expect("roster checked");
            mgr.set_accessible_state_of(g(step.nat("target")?), step.boolean("accessible")?);
        }
        "refresh" => {
            let mgr = state.managers.get_mut(&step.mgr).expect("roster checked");
            mgr.update_online_status_of(&host, g(step.nat("target")?));
        }
        "destroyed" => {
            let mgr = state.managers.get_mut(&step.mgr).expect("roster checked");
            mgr.on_target_destroyed(g(step.nat("target")?));
        }
        "remove" => {
            let mgr = state.managers.get_mut(&step.mgr).expect("roster checked");
            mgr.remove_reference(g(step.nat("target")?));
        }
        "update" => {
            let mgr = state.managers.get_mut(&step.mgr).expect("roster checked");
            mgr.update();
        }
        "select" => {
            let mgr = state.managers.get(&step.mgr).expect("roster checked");
            let rust = mgr.select_next_victim(&host).map(raw);
            let lean = step.verdict_nat("victim")?;
            check_select(ctx, step, rust, lean);
        }
        "hostile" => {
            let mgr = state.managers.get_mut(&step.mgr).expect("roster checked");
            let rust = mgr.get_hostile_target(&host).map(raw);
            let lean = step.verdict_nat("victim")?;
            if rust != lean {
                ctx.fail(format!("{here}: hostile {rust:?} != {lean:?}"));
            }
        }
        "set_victim" => {
            let mgr = state.managers.get_mut(&step.mgr).expect("roster checked");
            mgr.set_current_victim(step.opt_nat("victim")?.map(g));
        }
        "set_victim_if_can" => {
            let mgr = state.managers.get_mut(&step.mgr).expect("roster checked");
            mgr.set_current_victim_if_can(g(step.nat("victim")?));
        }
        "set_dirty" => {
            let mgr = state.managers.get_mut(&step.mgr).expect("roster checked");
            mgr.set_dirty(step.boolean("dirty")?);
        }
        "clear" => {
            let mgr = state.managers.get_mut(&step.mgr).expect("roster checked");
            mgr.clear_references();
        }
        "calc" => {
            let rust = calc_threat(
                &host,
                g(step.nat("hated")?),
                step.amount("amt")?,
                step.boolean("crit")?,
                step.mask("mask")?,
                step.spell("spell")?.as_ref(),
            );
            check_bits(ctx, &here, "calc", rust, step.verdict_rat("rat")?);
        }
        "query" => {
            let mgr = state.managers.get(&step.mgr).expect("roster checked");
            check_query(ctx, step, mgr)?;
        }
        "note_hater" => {
            let list = state
                .hated_by
                .as_mut()
                .ok_or_else(|| format!("{here}: no hated-by list"))?;
            list.note_hater(g(step.nat("attacker")?));
        }
        "forget_hater" => {
            let list = state
                .hated_by
                .as_mut()
                .ok_or_else(|| format!("{here}: no hated-by list"))?;
            list.forget_hater(g(step.nat("attacker")?));
        }
        "assist" => {
            let victim = g(step.nat("victim")?);
            let amount = step.amount("amt")?;
            let spell_owned = step.spell("spell")?;
            let spell = spell_owned.as_ref();
            let single = step.boolean("single")?;
            let TraceState {
                managers, hated_by, ..
            } = state;
            let list = hated_by
                .as_ref()
                .ok_or_else(|| format!("{here}: no hated-by list"))?;
            let mut resolver = MapResolver { managers };
            list.threat_assist(&host, &mut resolver, victim, amount, spell, single);
        }
        "pct_all" => {
            let value = step.percent("value")?;
            let TraceState {
                managers, hated_by, ..
            } = state;
            let list = hated_by
                .as_ref()
                .ok_or_else(|| format!("{here}: no hated-by list"))?;
            let mut resolver = MapResolver { managers };
            list.add_threat_percent_all(&host, &mut resolver, value);
        }
        "temp_all" => {
            let amount = step.amount("amount")?;
            let apply = step.boolean("apply")?;
            let TraceState {
                managers, hated_by, ..
            } = state;
            let list = hated_by
                .as_ref()
                .ok_or_else(|| format!("{here}: no hated-by list"))?;
            let mut resolver = MapResolver { managers };
            list.add_temp_threat_all(&host, &mut resolver, amount, apply);
        }
        "online_all" => {
            let online = step.boolean("online")?;
            let TraceState {
                managers, hated_by, ..
            } = state;
            let list = hated_by
                .as_ref()
                .ok_or_else(|| format!("{here}: no hated-by list"))?;
            let mut resolver = MapResolver { managers };
            list.set_online_offline_state_all(&mut resolver, online);
        }
        "online_for" => {
            let attacker = g(step.nat("attacker")?);
            let online = step.boolean("online")?;
            let TraceState {
                managers, hated_by, ..
            } = state;
            let list = hated_by
                .as_ref()
                .ok_or_else(|| format!("{here}: no hated-by list"))?;
            let mut resolver = MapResolver { managers };
            list.set_online_offline_state_for(&mut resolver, attacker, online);
        }
        "update_tables" => {
            let TraceState {
                managers, hated_by, ..
            } = state;
            let list = hated_by
                .as_ref()
                .ok_or_else(|| format!("{here}: no hated-by list"))?;
            let mut resolver = MapResolver { managers };
            list.update_threat_tables(&host, &mut resolver);
        }
        "del_refs" => {
            let TraceState {
                managers, hated_by, ..
            } = state;
            let list = hated_by
                .as_mut()
                .ok_or_else(|| format!("{here}: no hated-by list"))?;
            let mut resolver = MapResolver { managers };
            list.delete_references(&mut resolver);
        }
        "del_ref_for" => {
            let attacker = g(step.nat("attacker")?);
            let TraceState {
                managers, hated_by, ..
            } = state;
            let list = hated_by
                .as_mut()
                .ok_or_else(|| format!("{here}: no hated-by list"))?;
            let mut resolver = MapResolver { managers };
            list.delete_reference_for(&mut resolver, attacker);
        }
        "del_ref_faction" => {
            let faction = step.mask("faction")?;
            let TraceState {
                managers, hated_by, ..
            } = state;
            let list = hated_by
                .as_mut()
                .ok_or_else(|| format!("{here}: no hated-by list"))?;
            let mut resolver = MapResolver { managers };
            list.delete_references_for_faction(&host, &mut resolver, faction);
        }
        other => return Err(format!("{here}: unknown op '{other}'")),
    }
    Ok(())
}

/// Selection verdict diff with the IDEAL-THR-1 allowlist: the
/// `select-f32-130` step asserts the DIVERGENCE (model keeps VA at
/// 90, Rust selects VB at 117) and fails if it ever goes missing;
/// every other selection must agree.
fn check_select(ctx: &mut Ctx, step: &Step, rust: Option<u64>, lean: Option<u64>) {
    let here = step.here();
    if step.trace == "select-f32-130" {
        if lean != Some(10) {
            ctx.fail(format!(
                "{here}: allowlist drift: model no longer keeps VA: {lean:?}"
            ));
        }
        if rust != Some(11) {
            ctx.fail(format!(
                "{here}: IDEAL-THR-1 MISSING: rust {rust:?} agrees with the model; remove the allowlist"
            ));
        }
        ctx.hit("ideal-thr-1-divergence", here);
        return;
    }
    if rust != lean {
        ctx.fail(format!("{here}: select {rust:?} != {lean:?}"));
    }
    if step.trace == "select-f32-116" || step.trace == "select-f32-118" {
        ctx.hit("ideal-thr-1-neighbor-agrees", here);
    }
}

/// Query verdict diff: both threat lookups, both reference lookups,
/// the raw-head most-hated, the online-only emptiness, and dirty.
fn check_query(ctx: &mut Ctx, step: &Step, mgr: &ThreatManager) -> Result<(), String> {
    let here = step.here();
    let victim = g(step.nat("victim")?);
    let get_rat = |key: &str| -> Result<f32, String> {
        let val = get(&step.verdict, key).map_err(|err| format!("{here}: {err}"))?;
        parse_rat_f32(val, key).map_err(|err| format!("{here}: {err}"))
    };
    check_bits(
        ctx,
        &here,
        "threat_on",
        mgr.get_threat(victim, false),
        get_rat("threat_on")?,
    );
    check_bits(
        ctx,
        &here,
        "threat_off",
        mgr.get_threat(victim, true),
        get_rat("threat_off")?,
    );
    let ref_on = get(&step.verdict, "ref_on").map_err(|err| format!("{here}: {err}"))?;
    match (mgr.reference_by_target(victim), ref_on) {
        (None, Json::Null) => {}
        (Some(_), Json::Null) => ctx.fail(format!("{here}: ref_on unexpectedly present")),
        (None, _) => ctx.fail(format!("{here}: ref_on unexpectedly missing")),
        (Some(rust), lean) => {
            let lean = parse_ref(lean, "ref_on").map_err(|err| format!("{here}: {err}"))?;
            check_row(ctx, &here, "ref_on", rust, &lean);
        }
    }
    let ref_any = get(&step.verdict, "ref_any").map_err(|err| format!("{here}: {err}"))?;
    match (mgr.find_reference(victim), ref_any) {
        (None, Json::Null) => {}
        (Some(_), Json::Null) => ctx.fail(format!("{here}: ref_any unexpectedly present")),
        (None, _) => ctx.fail(format!("{here}: ref_any unexpectedly missing")),
        (Some(rust), lean) => {
            let lean = parse_ref(lean, "ref_any").map_err(|err| format!("{here}: {err}"))?;
            check_row(ctx, &here, "ref_any", rust, &lean);
        }
    }
    let most_hated = get(&step.verdict, "most_hated").map_err(|err| format!("{here}: {err}"))?;
    let most_hated =
        as_opt_nat(most_hated, "most_hated").map_err(|err| format!("{here}: {err}"))?;
    if mgr.most_hated().map(|r| raw(r.target())) != most_hated {
        ctx.fail(format!(
            "{here}: most_hated {:?} != {most_hated:?}",
            mgr.most_hated().map(|r| raw(r.target()))
        ));
    }
    let empty = get(&step.verdict, "empty").map_err(|err| format!("{here}: {err}"))?;
    let empty = as_bool(empty, "empty").map_err(|err| format!("{here}: {err}"))?;
    if mgr.is_threat_list_empty() != empty {
        ctx.fail(format!(
            "{here}: empty {} != {empty}",
            mgr.is_threat_list_empty()
        ));
    }
    let dirty = get(&step.verdict, "dirty").map_err(|err| format!("{here}: {err}"))?;
    let dirty = as_bool(dirty, "dirty").map_err(|err| format!("{here}: {err}"))?;
    if mgr.is_dirty() != dirty {
        ctx.fail(format!("{here}: dirty {} != {dirty}", mgr.is_dirty()));
    }
    Ok(())
}

/// Diff the full trace post-state: every roster manager plus the
/// hated-by list (order-sensitive everywhere).
fn check_state(ctx: &mut Ctx, step: &Step, state: &TraceState) {
    let here = step.here();
    if state.managers.len() != step.managers.len() {
        ctx.fail(format!(
            "{here}: manager count {} != {}",
            state.managers.len(),
            step.managers.len()
        ));
    }
    for lean in &step.managers {
        match state.managers.get(&lean.owner) {
            Some(rust) => check_manager(ctx, &here, rust, lean),
            None => ctx.fail(format!("{here}: mgr {} missing", lean.owner)),
        }
    }
    match (&state.hated_by, &step.hated_by) {
        (None, None) => {}
        (Some(_), None) => ctx.fail(format!("{here}: unexpected hated-by list")),
        (None, Some(_)) => ctx.fail(format!("{here}: missing hated-by list")),
        (Some(rust), Some(lean)) => {
            // The list owner is fixed at construction: the golden
            // owner must equal the roster owner (live readback has
            // no getter, by crate API design).
            if Some(lean.owner) != state.roster_hated_by {
                ctx.fail(format!(
                    "{here}: hated-by owner {} != roster {:?}",
                    lean.owner, state.roster_hated_by
                ));
            }
            let attackers: Vec<u64> = rust.attackers().iter().map(|a| raw(*a)).collect();
            if attackers != lean.attackers {
                ctx.fail(format!(
                    "{here}: hated-by attackers {attackers:?} != {:?}",
                    lean.attackers
                ));
            }
        }
    }
}

// Behavior pins: every trace must run (static list, so a deleted
// trace fails), and the highest-value behaviors re-assert their
// post-state values by name.

/// All crate traces (kept in sync with `ThreatGen.crateTraces`).
const TRACE_PINS: &[&str] = &[
    "calc-zero",
    "calc-no-spell",
    "calc-spell-nocrit",
    "calc-spell-crit",
    "calc-modshape",
    "entry-clamp",
    "entry-missing",
    "entry-pet-chain",
    "entry-pet-negative",
    "entry-pet-self-stop",
    "entry-pet-gm",
    "entry-pet-reject",
    "dirty-quadrants",
    "offline-refresh",
    "offline-stays",
    "direct-create",
    "direct-gates",
    "direct-offline-row",
    "gated-reject",
    "gated-zeroed-assist",
    "gated-no-threat",
    "gated-calc-compose",
    "simple-defaults",
    "pct-basic",
    "pct-neg100",
    "pct-missing",
    "modify-online-only",
    "modify-delete",
    "set-level",
    "set-temp-roundtrip",
    "set-temp-clamped",
    "temp-zero-asymmetry",
    "reset-zero-noop",
    "taunt-raise",
    "taunt-second-noop",
    "taunt-noops",
    "taunt-fade-roundtrip",
    "taunt-fade-after-damage",
    "taunt-fade-after-loss",
    "taunt-fade-offline-noop",
    "offline-move",
    "online-append",
    "online-dirty-clean",
    "online-dirty-mark",
    "online-same-noop",
    "refresh-flags",
    "refresh-missing",
    "destroyed-kept",
    "remove-effects",
    "sort-desc-stable",
    "sort-clean-short",
    "select-ranged-110",
    "select-ranged-111",
    "select-ranged-120",
    "select-ranged-130",
    "select-ranged-131",
    "select-melee-110",
    "select-melee-111",
    "select-melee-120",
    "select-melee-130",
    "select-melee-131",
    "select-unsorted-current-first",
    "select-unsorted-challenger-first",
    "select-no-current",
    "select-empty",
    "select-invalid-current",
    "select-all-invalid",
    "select-invalid-kept",
    "select-low-skipped",
    "select-low-only",
    "select-low-current",
    "select-abort",
    "select-abort-before-validity",
    "select-f32-116",
    "select-f32-130",
    "select-f32-118",
    "hostile-switch",
    "hostile-none",
    "query-pins",
    "victim-unchecked",
    "victim-if-can",
    "clear-keeps-dirty",
    "hb-sync",
    "hb-assist-divide",
    "hb-assist-gates",
    "hb-assist-empty",
    "hb-assist-zero",
    "hb-assist-missing-table",
    "hb-pct-all",
    "hb-temp-lifecycle",
    "hb-online",
    "hb-update-tables",
    "hb-del-refs",
    "hb-del-ref-for",
    "hb-del-ref-faction",
];

/// Census select verdicts (trace, expected victim): VA = 10 keeps,
/// VB = 11 switches. The `select-f32-130` row holds the MODEL side of
/// the allowlisted divergence.
const CENSUS_PINS: &[(&str, Option<u64>)] = &[
    ("select-ranged-110", Some(10)),
    ("select-ranged-111", Some(10)),
    ("select-ranged-120", Some(10)),
    ("select-ranged-130", Some(10)),
    ("select-ranged-131", Some(11)),
    ("select-melee-110", Some(10)),
    ("select-melee-111", Some(11)),
    ("select-melee-120", Some(11)),
    ("select-melee-130", Some(11)),
    ("select-melee-131", Some(11)),
    ("select-unsorted-current-first", Some(10)),
    ("select-unsorted-challenger-first", Some(11)),
    ("select-no-current", Some(10)),
    ("select-empty", None),
    ("select-invalid-current", Some(11)),
    ("select-all-invalid", None),
    ("select-invalid-kept", Some(10)),
    ("select-low-skipped", Some(11)),
    ("select-low-only", Some(10)),
    ("select-low-current", Some(11)),
    ("select-abort", None),
    ("select-abort-before-validity", None),
    ("select-f32-116", Some(10)),
    ("select-f32-130", Some(10)),
    ("select-f32-118", Some(11)),
];

fn row_of(mgr: &ThreatManager, target: u64) -> Option<&HostileRef> {
    mgr.find_reference(g(target))
}

fn threat_of(mgr: &ThreatManager, target: u64) -> Option<f32> {
    row_of(mgr, target).map(HostileRef::threat)
}

/// Value pins read off the live post-state after the full diff.
#[allow(clippy::too_many_lines)]
fn record_value_pins(ctx: &mut Ctx, step: &Step, state: &TraceState) {
    let here = step.here();
    let mgr1 = state.managers.get(&1);
    match (step.trace.as_str(), step.op.as_str()) {
        // Clamp lands on exact zero and the row survives.
        ("entry-clamp", "add_direct") if step.idx == 1 => {
            let threat = mgr1.and_then(|m| threat_of(m, 10));
            if threat != Some(0.0) {
                ctx.fail(format!("{here}: clamp pin: threat {threat:?} != Some(0.0)"));
            }
            ctx.hit("clamp-zero-survives", here);
        }
        // The chain registers VB then VC at zero.
        ("entry-pet-chain", "add_direct") => {
            let vb = mgr1.and_then(|m| threat_of(m, 11));
            let vc = mgr1.and_then(|m| threat_of(m, 12));
            if vb != Some(0.0) || vc != Some(0.0) {
                ctx.fail(format!("{here}: pet-chain pin: ({vb:?}, {vc:?}) != zeros"));
            }
            ctx.hit("pet-chain", here);
        }
        // The stored pre-clamp modifier resets to 15, not 10.
        ("set-temp-clamped", "reset_temp") => {
            let threat = mgr1.and_then(|m| threat_of(m, 10));
            if threat != Some(15.0) {
                ctx.fail(format!(
                    "{here}: clamped-reset pin: {threat:?} != Some(15.0)"
                ));
            }
            ctx.hit("temp-clamped-15", here);
        }
        // Zero-modifier setTempMod relinks and runs the pet hook.
        ("temp-zero-asymmetry", "set_temp_mod") => {
            let row = mgr1.and_then(|m| row_of(m, 10));
            let vb = mgr1.and_then(|m| threat_of(m, 11));
            if row.is_none_or(|r| !r.online()) || vb.is_none() {
                ctx.fail(format!("{here}: temp-zero-asymmetry pin failed"));
            }
            ctx.hit("temp-zero-asymmetry", here);
        }
        // The second taunt leaves the stored 60 alone.
        ("taunt-second-noop", "taunt") if step.idx == 5 => {
            let temp = mgr1
                .and_then(|m| row_of(m, 11))
                .map(HostileRef::temp_modifier);
            if temp != Some(60.0) {
                ctx.fail(format!(
                    "{here}: taunt-second-noop pin: temp {temp:?} != Some(60.0)"
                ));
            }
            ctx.hit("taunt-second-noop", here);
        }
        // Fade after the clamped loss lands on zero with temp cleared.
        ("taunt-fade-after-loss", "taunt_fade") => {
            let row = mgr1.and_then(|m| row_of(m, 11));
            match row {
                Some(r) if r.threat() == 0.0 && r.temp_modifier() == 0.0 => {}
                other => ctx.fail(format!(
                    "{here}: fade-after-loss pin: {other:?} != zero/zero"
                )),
            }
            ctx.hit("fade-after-loss-zero", here);
        }
        // Refresh writes accessible=false on a live row (P-THR-27).
        ("refresh-flags", "refresh") => {
            let row = mgr1.and_then(|m| row_of(m, 10));
            if row.is_none_or(HostileRef::accessible) {
                ctx.fail(format!("{here}: refresh-accessible pin failed"));
            }
            ctx.hit("refresh-accessible-false", here);
        }
        // Offline-current removal forgets and dirties.
        ("remove-effects", "remove") if step.idx == 9 => {
            let victim = mgr1.and_then(ThreatManager::current_victim);
            let dirty = mgr1.is_some_and(ThreatManager::is_dirty);
            if victim.is_some() || !dirty {
                ctx.fail(format!("{here}: offline-current-removal pin failed"));
            }
            ctx.hit("remove-offline-current", here);
        }
        // Exactly 110 vs 100 stays clean.
        ("online-dirty-clean", "set_online") if step.idx == 5 => {
            let dirty = mgr1.is_some_and(ThreatManager::is_dirty);
            if dirty {
                ctx.fail(format!("{here}: online-110-clean pin: unexpectedly dirty"));
            }
            ctx.hit("online-110-clean", here);
        }
        // 111 vs 100 marks dirty.
        ("online-dirty-mark", "set_online") if step.idx == 5 => {
            let dirty = mgr1.is_some_and(ThreatManager::is_dirty);
            if !dirty {
                ctx.fail(format!("{here}: online-111-dirty pin: unexpectedly clean"));
            }
            ctx.hit("online-111-dirty", here);
        }
        // EXC-THR-15: the victim stores with no row anywhere.
        ("victim-unchecked", "set_victim") => {
            let victim = mgr1.and_then(ThreatManager::current_victim).map(raw);
            let row = mgr1.and_then(|m| row_of(m, 13));
            if victim != Some(13) || row.is_some() {
                ctx.fail(format!("{here}: victim-unchecked pin failed"));
            }
            ctx.hit("victim-unchecked", here);
        }
        // No-threat spell adds (with spell mods) to the existing row.
        ("gated-no-threat", "add") if step.idx == 3 => {
            let threat = mgr1.and_then(|m| threat_of(m, 10));
            if threat != Some(16.0) {
                ctx.fail(format!(
                    "{here}: nothreat-adds pin: {threat:?} != Some(16.0)"
                ));
            }
            ctx.hit("nothreat-adds-existing", here);
        }
        // EXC-THR-13 crate side: the zero assist links VC at zero on
        // every hater.
        ("hb-assist-zero", "assist") => {
            let m2 = state.managers.get(&20).and_then(|m| threat_of(m, 12));
            let m3 = state.managers.get(&21).and_then(|m| threat_of(m, 12));
            if m2 != Some(0.0) || m3 != Some(0.0) {
                ctx.fail(format!("{here}: zero-link pin: ({m2:?}, {m3:?}) != zeros"));
            }
            ctx.hit("zero-link", here);
        }
        _ => {}
    }
    if step.op == "select" {
        if let Some((_, want)) = CENSUS_PINS.iter().find(|(t, _)| *t == step.trace) {
            ctx.hit("census-select", format!("{} want {want:?}", step.here()));
        }
    }
}

/// All value pins that must hit (trace pins are checked from
/// `TRACE_PINS`).
const VALUE_PINS: &[&str] = &[
    "clamp-zero-survives",
    "pet-chain",
    "temp-clamped-15",
    "temp-zero-asymmetry",
    "taunt-second-noop",
    "fade-after-loss-zero",
    "refresh-accessible-false",
    "remove-offline-current",
    "online-110-clean",
    "online-111-dirty",
    "victim-unchecked",
    "nothreat-adds-existing",
    "zero-link",
    "census-select",
    "ideal-thr-1-divergence",
    "ideal-thr-1-neighbor-agrees",
];

fn check_pins(ctx: &mut Ctx) {
    for trace in TRACE_PINS {
        let hits = ctx.pins.get(*trace).map_or(0, Vec::len);
        if hits == 0 {
            ctx.fail(format!("pin missing: trace '{trace}' never ran"));
        }
    }
    for pin in VALUE_PINS {
        let hits = ctx.pins.get(*pin).map_or(0, Vec::len);
        if hits == 0 {
            ctx.fail(format!("pin missing: '{pin}' never hit"));
        }
    }
    // The allowlist must hit exactly once (one allowlisted step).
    let ideal = ctx.pins.get("ideal-thr-1-divergence").map_or(0, Vec::len);
    if ideal != 1 {
        ctx.fail(format!(
            "ideal-thr-1-divergence hit {ideal}x, want exactly 1"
        ));
    }
}

// Driver: golden replay plus the oracle stability leg.

fn check_step(ctx: &mut Ctx, states: &mut HashMap<String, TraceState>, step: &Step) {
    let here = step.here();
    if !TRACE_PINS.contains(&step.trace.as_str()) {
        ctx.fail(format!("{here}: unknown trace '{}'", step.trace));
        return;
    }
    if !states.contains_key(&step.trace) {
        if step.idx != 0 {
            ctx.fail(format!("{here}: first step of trace is not step 0"));
            return;
        }
        match TraceState::new(step) {
            Ok(state) => {
                states.insert(step.trace.clone(), state);
            }
            Err(err) => {
                ctx.fail(err);
                return;
            }
        }
    }
    let state = states.get_mut(&step.trace).expect("just inserted");
    state.check_constancy(ctx, step);
    if let Err(err) = run_op(ctx, step, state) {
        ctx.fail(err);
        return;
    }
    check_state(ctx, step, state);
    record_value_pins(ctx, step, state);
    let trace_pin: &'static str = TRACE_PINS
        .iter()
        .copied()
        .find(|t| *t == step.trace)
        .expect("trace checked");
    ctx.hit(trace_pin, here);
    state.next_step += 1;
}

fn golden_path() -> std::path::PathBuf {
    if let Ok(path) = std::env::var("AZEROTH_GOLDENS") {
        return std::path::PathBuf::from(path);
    }
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../lean/goldens/threat.jsonl")
}

fn oracle_path() -> std::path::PathBuf {
    if let Ok(path) = std::env::var("AZEROTH_ORACLE_BIN") {
        return std::path::PathBuf::from(path);
    }
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../lean/.lake/build/bin/oracle")
}

fn check_stability(ctx: &mut Ctx, golden_bytes: &[u8]) {
    let path = oracle_path();
    if !path.exists() {
        if std::env::var("AZEROTH_ORACLE_REQUIRED").as_deref() == Ok("1") {
            ctx.fail("oracle binary absent with AZEROTH_ORACLE_REQUIRED=1".to_owned());
        } else {
            eprintln!("threat oracle: binary absent, stability leg skipped");
        }
        return;
    }
    let output = match std::process::Command::new(&path).arg("threat").output() {
        Ok(output) => output,
        Err(err) => {
            return ctx.fail(format!("oracle threat failed: {err}"));
        }
    };
    if !output.status.success() {
        return ctx.fail(format!(
            "oracle threat exit {}: {}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    if output.stdout.as_slice() != golden_bytes {
        ctx.fail(format!(
            "oracle threat output differs from goldens ({} vs {} bytes)",
            output.stdout.len(),
            golden_bytes.len()
        ));
    }
}

#[test]
fn lean_threat_crate_traces_match_rust() {
    let path = golden_path();
    let bytes = std::fs::read(&path).unwrap_or_else(|err| panic!("read {}: {err}", path.display()));
    let text =
        String::from_utf8(bytes.clone()).unwrap_or_else(|err| panic!("goldens not UTF-8: {err}"));
    let mut ctx = Ctx {
        failures: Vec::new(),
        pins: BTreeMap::new(),
    };
    let mut states: HashMap<String, TraceState> = HashMap::new();
    let mut total: u32 = 0;
    let mut count: u32 = 0;
    for line in text.lines() {
        if line.trim().is_empty() {
            continue;
        }
        total += 1;
        let val = match parse_line(line) {
            Ok(val) => val,
            Err(err) => {
                ctx.fail(format!("line {total}: {err}"));
                continue;
            }
        };
        // This harness owns the crate side; live lines belong to the
        // mangos-map harness.
        let side = as_obj(&val, "line")
            .ok()
            .and_then(|o| o.get("in"))
            .and_then(|i| as_obj(i, "in").ok())
            .and_then(|i| i.get("side"));
        let Some(Json::Str(side)) = side else {
            ctx.fail(format!("line {total}: missing side"));
            continue;
        };
        let side = side.clone();
        if side != "crate" {
            continue;
        }
        match parse_step(&val) {
            Ok(step) => check_step(&mut ctx, &mut states, &step),
            Err(err) => ctx.fail(format!("line {total}: {err}")),
        }
        count += 1;
    }
    if total != EXPECTED_TOTAL_LINES {
        ctx.fail(format!(
            "total lines {total} != EXPECTED_TOTAL_LINES {EXPECTED_TOTAL_LINES}"
        ));
    }
    if count != EXPECTED_CRATE_STEPS {
        ctx.fail(format!(
            "crate steps {count} != EXPECTED_CRATE_STEPS {EXPECTED_CRATE_STEPS}"
        ));
    }
    check_stability(&mut ctx, &bytes);
    check_pins(&mut ctx);
    for failure in &ctx.failures {
        eprintln!("FAIL {failure}");
    }
    eprintln!(
        "threat crate DRT: {count} steps, {} pins hit",
        ctx.pins.len()
    );
    assert!(
        ctx.failures.is_empty(),
        "{} threat crate oracle failures",
        ctx.failures.len()
    );
}
