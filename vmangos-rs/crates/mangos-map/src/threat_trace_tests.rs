//! Differential trace test: Lean threat golden traces vs the real
//! live threat wiring (live side).
//!
//! Lean pilot threat seam, slice JEF-386. The Lean oracle
//! (`lean/AzerothSpec/ThreatGen.lean`, driven as `lake exe oracle
//! threat`) emits one JSON object per line pinning a scripted threat op
//! to the model's verdict plus the FULL post-step machine state; this
//! test replays every `side = live` step through the real `Map`
//! machinery (`MapThreatHost`, `Map::add_threat`, `assist_threat`,
//! `handle_threat_spells`, aura capture, `kill_unit`, evade, the
//! C'Thun taunt head, ...) and diffs. The `side = crate` lines belong
//! to the `mangos-threat` harness
//! (`vmangos-rs/crates/mangos-threat/tests/threat_lean_oracle.rs`); the
//! checked-in copy lives at `lean/goldens/threat.jsonl`.
//!
//! The test lives in-crate (not in `tests/`) because the live wiring
//! is `pub(crate)`, with one exception: a single `#[cfg(test)]`
//! anchor for the private C'Thun melee update (the opcode slice's
//! anchor precedent). The oracle is driven exe-over-pipes/JSON only
//! (no `@[extern]` FFI anywhere on this path). One golden file, two
//! harnesses — the SRP slice's precedent.
//!
//! Replay rules, per step:
//!
//! * The golden `fix` (units, holders, melee pairs) is cross-checked
//!   against the real `Map` BEFORE the op runs: presence, guid kind,
//!   liveness, exact position, class, level, faction, basic-AI kind,
//!   installed holders (field-for-field, in order), and the full
//!   melee-reach matrix. Fixture drift fails loudly instead of
//!   silently redefining the test.
//! * Each op dispatches to the real `Map` call. Inputs the model does
//!   not compute are cross-checked, never trusted: installed spell
//!   rows vs `threat_spell_for` facts, `spell_threat` rows vs the
//!   store, attack power vs `caster_attack_power`, positivity vs
//!   `is_positive_spell`, spellmod identity vs `apply_spell_mod`, the
//!   flat effect value vs `effect_value_bp`, the built aura holder vs
//!   the golden effects, C'Thun per-caster predicates vs
//!   `unit_targetable_by`/`can_reach_melee`, and the damage-threat
//!   arm gates (creature victim, not self, living attacker, basic
//!   kind) one by one.
//! * The FULL post-step threat state diffs exactly: the set of live
//!   tables (no more, no fewer) plus per-table victim, dirty flag,
//!   and both containers in order with bit-exact `f32` threat/temp
//!   (`rat_to_f32_exact` + `to_bits`; every golden value is
//!   `f32`-exact by construction).
//!
//! Named behavior pins (hit lists asserted non-empty at the end):
//! every `MapThreatHost` stub (spellmod identity, crit/total
//! products, the add/direct/GM/refresh/pet/out/valid/low/melee/
//! faction answers incl. the absent-guid and dead-unit arms);
//! ensure create/no-op/keep; the dead-victim and self add gates;
//! spell-fact bits incl. the ignored EXC-THR-10 bit; threat-row
//! lookup and the 1.0 default; heal half/paladin-quarter/mult,
//! periodic flat half with no class factor and its dead-caster inner
//! drop; assist division incl. the dead hater counted-but-skipped
//! (EXC-THR-13 live side) and the no-zero-link gate; damage spell/
//! white/crit arms and the attacker/kind/self gates; bonus positive/
//! negative/mixed arms (the mixed arm is the EXC-THR-14 predicate
//! choice); total-modifier gates/first-school/products/Shroud/Eye
//! bumps and the strict level-61 boundary; crit products and misc
//! filtering; temp fan-out lifecycle and gates; real aura
//! apply/remove capture; script reset/percent incl. the missing-AI
//! no-op; battleground purge; kill non-owner identity plus
//! owner-table drop (EXC-THR-2); evade wipe vs delete-list dirty
//! preservation; live
//! selection incl. the dead-front abort (EXC-THR-1), same-kind
//! invalidity (EXC-THR-12), the taunt-first head (preferred, no-table,
//! dead-skip; EXC-THR-3 closed by ARM D), and the exact 130/131 far
//! and 111 near crossings; taunt-caster order; the
//! C'Thun newest-first head (outright win, far skip, dead skip);
//! flat effect routing and creature-only gating; execute-gate
//! deny steps (JEF-564: dead-victim/dead-caster flat arms plus
//! school-damage/heal/energize dead-victim identity); group-fill
//! selection steps (JEF-478: dead member/caster fill, all-live
//! control, radius + level arms).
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

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;

use mangos_db::character_load::{CharacterLoad, CharacterRow};
use mangos_entities::aura::{AuraEffectState, AuraHolder};
use mangos_entities::player::{MAX_MONEY_AMOUNT, MaterializeInputs, Player, RestRates};
use mangos_entities::unit::DeathState;
use mangos_guid::{HighGuid, ObjectGuid};
use mangos_movement::movement_info::Position;
use mangos_protocol::opcode_table::opcode_id;
use mangos_protocol::update_field_table::offsets;
use mangos_spells::defines::{cast_result, dmg_class, effect, power, spellmod};
use mangos_spells::entry::{SpellEffectData, SpellEntry, SpellThreatEntry};
use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons};

use crate::WorldRng;
use crate::ai::MapThreatHost;
use crate::map::{Map, MapConfig, MapEvent};
use crate::stores::WorldStores;

/// Expected `side = live` step count. Bump together with the generator.
const EXPECTED_LIVE_STEPS: u32 = 244;

/// Expected total golden lines (crate + live). Guards truncation.
const EXPECTED_TOTAL_LINES: u32 = 705;

/// Fixture template entries (basic + `NullAI` kinds).
const BASIC_ENTRY: u32 = 6000;
const NULL_ENTRY: u32 = 6001;

// Minimal JSON parser (objects, arrays, strings, integers, booleans,
// null). Floats are rejected so emitter drift fails loudly.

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

fn as_opt_idx(val: &Json, what: &str) -> Result<Option<u32>, String> {
    let n = as_int(val, what)?;
    if n == -1 {
        Ok(None)
    } else {
        u32::try_from(n)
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

fn parse_rat_f32(val: &Json, what: &str) -> Result<f32, String> {
    let pair = as_rat(val, what)?;
    rat_to_f32_exact(pair, what)
}

// Fixture model: golden units, holders, spells, rows, steps.

/// One golden fixture unit.
#[derive(Debug, Clone)]
#[allow(clippy::struct_excessive_bools)]
struct LiveUnit {
    idx: u32,
    present: bool,
    is_player: bool,
    alive: bool,
    x: f32,
    y: f32,
    z: f32,
    class: u32,
    level: u32,
    faction: u32,
    basic: bool,
}

fn parse_unit(val: &Json, what: &str) -> Result<LiveUnit, String> {
    let obj = as_obj(val, what)?;
    let pos = as_arr(get(obj, "pos")?, &format!("{what}.pos"))?;
    if pos.len() != 3 {
        return Err(format!("{what}.pos len {} != 3", pos.len()));
    }
    #[allow(clippy::cast_precision_loss)]
    let coord = |i: usize| as_int(&pos[i], &format!("{what}.pos[{i}]")).map(|n| n as f32);
    Ok(LiveUnit {
        idx: as_u32(get(obj, "idx")?, &format!("{what}.idx"))?,
        present: as_bool(get(obj, "present")?, &format!("{what}.present"))?,
        is_player: as_bool(get(obj, "player")?, &format!("{what}.player"))?,
        alive: as_bool(get(obj, "alive")?, &format!("{what}.alive"))?,
        x: coord(0)?,
        y: coord(1)?,
        z: coord(2)?,
        class: as_u32(get(obj, "class")?, &format!("{what}.class"))?,
        level: as_u32(get(obj, "level")?, &format!("{what}.level"))?,
        faction: as_u32(get(obj, "faction")?, &format!("{what}.faction"))?,
        basic: as_bool(get(obj, "basic")?, &format!("{what}.basic"))?,
    })
}

/// One golden holder effect.
#[derive(Debug, Clone)]
struct LiveEff {
    aura_type: u32,
    misc: i32,
    amount: i32,
}

fn parse_eff(val: &Json, what: &str) -> Result<LiveEff, String> {
    let obj = as_obj(val, what)?;
    Ok(LiveEff {
        aura_type: as_u32(get(obj, "type")?, &format!("{what}.type"))?,
        misc: as_i32(get(obj, "misc")?, &format!("{what}.misc"))?,
        amount: as_i32(get(obj, "amount")?, &format!("{what}.amount"))?,
    })
}

/// One golden holder.
#[derive(Debug, Clone)]
struct LiveHolder {
    unit: u32,
    caster: u32,
    spell: u32,
    effects: Vec<LiveEff>,
}

fn parse_holder(val: &Json, what: &str) -> Result<LiveHolder, String> {
    let obj = as_obj(val, what)?;
    let effects = as_arr(get(obj, "effects")?, &format!("{what}.effects"))?
        .iter()
        .enumerate()
        .map(|(i, e)| parse_eff(e, &format!("{what}.effects[{i}]")))
        .collect::<Result<_, _>>()?;
    Ok(LiveHolder {
        unit: as_u32(get(obj, "unit")?, &format!("{what}.unit"))?,
        caster: as_u32(get(obj, "caster")?, &format!("{what}.caster"))?,
        spell: as_u32(get(obj, "spell")?, &format!("{what}.spell"))?,
        effects,
    })
}

/// The per-step fixture snapshot.
#[derive(Debug, Clone)]
struct LiveFix {
    units: Vec<LiveUnit>,
    holders: Vec<LiveHolder>,
    melee: Vec<(u32, u32)>,
}

fn parse_fix(val: &Json, what: &str) -> Result<LiveFix, String> {
    let obj = as_obj(val, what)?;
    let units = as_arr(get(obj, "units")?, &format!("{what}.units"))?
        .iter()
        .enumerate()
        .map(|(i, u)| parse_unit(u, &format!("{what}.units[{i}]")))
        .collect::<Result<_, _>>()?;
    let holders = as_arr(get(obj, "holders")?, &format!("{what}.holders"))?
        .iter()
        .enumerate()
        .map(|(i, h)| parse_holder(h, &format!("{what}.holders[{i}]")))
        .collect::<Result<_, _>>()?;
    let mut melee = Vec::new();
    for pair in as_arr(get(obj, "melee")?, &format!("{what}.melee"))? {
        let pair = as_arr(pair, &format!("{what}.melee[]"))?;
        if pair.len() != 2 {
            return Err(format!("{what}.melee[] len {} != 2", pair.len()));
        }
        melee.push((as_u32(&pair[0], what)?, as_u32(&pair[1], what)?));
    }
    Ok(LiveFix {
        units,
        holders,
        melee,
    })
}

impl LiveFix {
    fn unit(&self, idx: u32) -> Option<&LiveUnit> {
        self.units.iter().find(|u| u.idx == idx)
    }
}

/// One golden spell row (effect triples are
/// (`effect`, `implicit_a`, `implicit_b`)).
#[derive(Debug, Clone)]
struct LiveSpell {
    id: u32,
    school: u32,
    attr_ex: u32,
    attr_ex4: u32,
    dmg_ranged: bool,
    positive: bool,
    attr: u32,
    effects: Vec<(u32, u32, u32)>,
}

fn parse_spell(val: &Json, what: &str) -> Result<LiveSpell, String> {
    let obj = as_obj(val, what)?;
    let mut effects = Vec::new();
    for triple in as_arr(get(obj, "effects")?, &format!("{what}.effects"))? {
        let triple = as_arr(triple, &format!("{what}.effects[]"))?;
        if triple.len() != 3 {
            return Err(format!("{what}.effects[] len {} != 3", triple.len()));
        }
        effects.push((
            as_u32(&triple[0], what)?,
            as_u32(&triple[1], what)?,
            as_u32(&triple[2], what)?,
        ));
    }
    Ok(LiveSpell {
        id: as_u32(get(obj, "id")?, &format!("{what}.id"))?,
        school: as_u32(get(obj, "school")?, &format!("{what}.school"))?,
        attr_ex: as_u32(get(obj, "ex")?, &format!("{what}.ex"))?,
        attr_ex4: as_u32(get(obj, "ex4")?, &format!("{what}.ex4"))?,
        dmg_ranged: as_bool(get(obj, "ranged")?, &format!("{what}.ranged"))?,
        positive: as_bool(get(obj, "positive")?, &format!("{what}.positive"))?,
        attr: as_u32(get(obj, "attr")?, &format!("{what}.attr"))?,
        effects,
    })
}

fn parse_spell_opt(val: &Json, what: &str) -> Result<Option<LiveSpell>, String> {
    if matches!(val, Json::Null) {
        return Ok(None);
    }
    parse_spell(val, what).map(Some)
}

/// One golden `spell_threat` row.
#[derive(Debug, Clone)]
struct ThreatRow {
    threat: f32,
    mult: f32,
    ap: f32,
}

fn parse_threat_row(val: &Json, what: &str) -> Result<Option<ThreatRow>, String> {
    if matches!(val, Json::Null) {
        return Ok(None);
    }
    let obj = as_obj(val, what)?;
    Ok(Some(ThreatRow {
        threat: parse_rat_f32(get(obj, "threat")?, &format!("{what}.threat"))?,
        mult: parse_rat_f32(get(obj, "mult")?, &format!("{what}.mult"))?,
        ap: parse_rat_f32(get(obj, "ap")?, &format!("{what}.ap"))?,
    }))
}

/// One golden flat-threat spell.
#[derive(Debug, Clone)]
struct FlatSpell {
    id: u32,
    school: u32,
    attr_ex: u32,
    attr_ex4: u32,
    base_points: i32,
}

fn parse_flat_spell(val: &Json, what: &str) -> Result<FlatSpell, String> {
    let obj = as_obj(val, what)?;
    Ok(FlatSpell {
        id: as_u32(get(obj, "id")?, &format!("{what}.id"))?,
        school: as_u32(get(obj, "school")?, &format!("{what}.school"))?,
        attr_ex: as_u32(get(obj, "ex")?, &format!("{what}.ex"))?,
        attr_ex4: as_u32(get(obj, "ex4")?, &format!("{what}.ex4"))?,
        base_points: as_i32(get(obj, "bp")?, &format!("{what}.bp"))?,
    })
}

/// Execute-gate spell: flat value plus the effect id and
/// misc value (JEF-564 deny traces).
struct FlatExecSpell {
    id: u32,
    school: u32,
    attr_ex: u32,
    attr_ex4: u32,
    base_points: i32,
    eff: u32,
    misc: i32,
}

fn parse_flat_exec_spell(val: &Json, what: &str) -> Result<FlatExecSpell, String> {
    let obj = as_obj(val, what)?;
    Ok(FlatExecSpell {
        id: as_u32(get(obj, "id")?, &format!("{what}.id"))?,
        school: as_u32(get(obj, "school")?, &format!("{what}.school"))?,
        attr_ex: as_u32(get(obj, "ex")?, &format!("{what}.ex"))?,
        attr_ex4: as_u32(get(obj, "ex4")?, &format!("{what}.ex4"))?,
        base_points: as_i32(get(obj, "bp")?, &format!("{what}.bp"))?,
        eff: as_u32(get(obj, "eff")?, &format!("{what}.eff"))?,
        misc: as_i32(get(obj, "misc")?, &format!("{what}.misc"))?,
    })
}

/// Expected row.
struct ExpRef {
    target: u32,
    threat: f32,
    temp: f32,
    online: bool,
    accessible: bool,
}

fn parse_ref(val: &Json, what: &str) -> Result<ExpRef, String> {
    let obj = as_obj(val, what)?;
    Ok(ExpRef {
        target: as_u32(get(obj, "target")?, &format!("{what}.target"))?,
        threat: parse_rat_f32(get(obj, "threat")?, &format!("{what}.threat"))?,
        temp: parse_rat_f32(get(obj, "temp")?, &format!("{what}.temp"))?,
        online: as_bool(get(obj, "online")?, &format!("{what}.online"))?,
        accessible: as_bool(get(obj, "accessible")?, &format!("{what}.accessible"))?,
    })
}

/// Expected manager post-state.
struct ExpManager {
    owner: u32,
    victim: Option<u32>,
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
        owner: as_u32(get(obj, "owner")?, &format!("{what}.owner"))?,
        victim: as_opt_idx(get(obj, "victim")?, &format!("{what}.victim"))?,
        dirty: as_bool(get(obj, "dirty")?, &format!("{what}.dirty"))?,
        online: rows("online")?,
        offline: rows("offline")?,
    })
}

/// One parsed live step: fixture, op inputs, expectations.
struct Step {
    trace: String,
    idx: u32,
    op: String,
    fix: LiveFix,
    inputs: BTreeMap<String, Json>,
    verdict: BTreeMap<String, Json>,
    managers: Vec<ExpManager>,
}

fn parse_step(val: &Json) -> Result<Step, String> {
    let obj = as_obj(val, "line")?;
    if as_str(get(obj, "fn")?, "fn")? != "thr_step" {
        return Err("not a thr_step line".to_owned());
    }
    let inputs = as_obj(get(obj, "in")?, "in")?;
    if as_str(get(inputs, "side")?, "side")? != "live" {
        return Err("not a live line".to_owned());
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
        op: as_str(get(inputs, "op")?, "op")?.to_owned(),
        fix: parse_fix(get(inputs, "fix")?, "fix")?,
        inputs: inputs.clone(),
        verdict: as_obj(get(out, "verdict")?, "verdict")?.clone(),
        managers,
    })
}

fn step_tag(trace: &str, idx: u32, op: &str) -> String {
    format!("{trace}#{idx} ({op})")
}

impl Step {
    fn here(&self) -> String {
        step_tag(&self.trace, self.idx, &self.op)
    }

    fn input(&self, key: &str) -> Result<&Json, String> {
        get(&self.inputs, key).map_err(|err| format!("{}: {err}", self.here()))
    }

    fn nat(&self, key: &str) -> Result<u32, String> {
        as_u32(self.input(key)?, key).map_err(|err| format!("{}: {err}", self.here()))
    }

    fn opt_nat(&self, key: &str) -> Result<Option<u32>, String> {
        as_opt_idx(self.input(key)?, key).map_err(|err| format!("{}: {err}", self.here()))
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

    fn spell(&self, key: &str) -> Result<LiveSpell, String> {
        parse_spell(self.input(key)?, key).map_err(|err| format!("{}: {err}", self.here()))
    }

    fn spell_opt(&self, key: &str) -> Result<Option<LiveSpell>, String> {
        parse_spell_opt(self.input(key)?, key).map_err(|err| format!("{}: {err}", self.here()))
    }

    fn threat_row(&self, key: &str) -> Result<Option<ThreatRow>, String> {
        parse_threat_row(self.input(key)?, key).map_err(|err| format!("{}: {err}", self.here()))
    }

    fn nat_list(&self, key: &str) -> Result<Vec<u32>, String> {
        as_arr(self.input(key)?, key)
            .map_err(|err| format!("{}: {err}", self.here()))?
            .iter()
            .map(|v| as_u32(v, key))
            .collect::<Result<_, _>>()
            .map_err(|err| format!("{}: {err}", self.here()))
    }

    fn effects(&self, key: &str) -> Result<Vec<LiveEff>, String> {
        as_arr(self.input(key)?, key)
            .map_err(|err| format!("{}: {err}", self.here()))?
            .iter()
            .enumerate()
            .map(|(i, e)| parse_eff(e, &format!("{key}[{i}]")))
            .collect::<Result<_, _>>()
            .map_err(|err| format!("{}: {err}", self.here()))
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

// Trace fixture: players, creatures, stores, holders, all driven by
// the golden inputs (pre-scanned per trace, so no trace-name tables
// except the documented C'Thun victim setup).

fn test_infos() -> mangos_world_data::player_info::PlayerInfos {
    use mangos_world_data::player_info::{
        PlayerClassLevelInfo, PlayerCreateInfo, PlayerInfos, PlayerLevelInfo,
    };
    // Warrior + paladin rows to level 70 (the fixtures need class 2
    // and levels 61/70).
    let create = PlayerCreateInfo {
        map_id: 0,
        area_id: 14,
        position_x: -8948.0,
        position_y: -130.0,
        position_z: 83.5,
        orientation: 0.0,
        display_id_m: 51,
        display_id_f: 52,
    };
    PlayerInfos::from_maps_for_tests(
        70,
        HashMap::from([((1, 1), create), ((1, 2), create)]),
        HashMap::from([
            (
                1,
                vec![
                    PlayerClassLevelInfo {
                        basehealth: 100,
                        basemana: 100
                    };
                    70
                ],
            ),
            (
                2,
                vec![
                    PlayerClassLevelInfo {
                        basehealth: 100,
                        basemana: 100
                    };
                    70
                ],
            ),
        ]),
        HashMap::from([
            ((1, 1), vec![PlayerLevelInfo { stats: [20; 5] }; 70]),
            ((1, 2), vec![PlayerLevelInfo { stats: [20; 5] }; 70]),
        ]),
        vec![400; 71],
    )
}

#[allow(clippy::cast_possible_truncation)]
fn test_load(guid: u32, class: u32, level: u32) -> CharacterLoad {
    CharacterLoad {
        row: CharacterRow {
            guid,
            account: 42,
            name: format!("Thr{guid}"),
            race: 1,
            class: class as u8,
            gender: 0,
            level: level as u8,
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

fn materialize(
    guid: u32,
    class: u32,
    level: u32,
    infos: &mangos_world_data::player_info::PlayerInfos,
) -> Player {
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
    Player::materialize(test_load(guid, class, level), &inputs).expect("materialize")
}

/// Build a fixture spell from a golden row: the threat paths read
/// school, the attribute bits, `dmg_class`, and the effect
/// (effect/targets) triples; everything else stays default.
fn fixture_spell(sp: &LiveSpell) -> SpellEntry {
    let mut entry = SpellEntry {
        id: sp.id,
        school: sp.school,
        attributes: sp.attr,
        attributes_ex: sp.attr_ex,
        attributes_ex4: sp.attr_ex4,
        dmg_class: if sp.dmg_ranged {
            dmg_class::RANGED
        } else {
            dmg_class::MAGIC
        },
        ..Default::default()
    };
    for (i, (eff, ta, tb)) in sp.effects.iter().enumerate().take(3) {
        entry.effects[i].effect = *eff;
        entry.effects[i].implicit_target_a = *ta;
        entry.effects[i].implicit_target_b = *tb;
    }
    entry
}

/// Build an aura fixture spell: golden holder effects become
/// `APPLY_AURA` spell effects (dieless, so the built amount is
/// exactly the golden amount).
fn aura_fixture_spell(sp: &LiveSpell, effects: &[LiveEff]) -> SpellEntry {
    let mut entry = fixture_spell(sp);
    for (i, e) in effects.iter().enumerate().take(3) {
        entry.effects[i] = SpellEffectData {
            effect: effect::APPLY_AURA,
            apply_aura_name: e.aura_type,
            misc_value: e.misc,
            base_points: e.amount,
            ..Default::default()
        };
        if let Some((_, ta, tb)) = sp.effects.get(i) {
            entry.effects[i].implicit_target_a = *ta;
            entry.effects[i].implicit_target_b = *tb;
        }
    }
    entry
}

/// Build a flat effect-63 fixture spell (dieless value = base points).
fn flat_fixture_spell(sp: &FlatSpell) -> SpellEntry {
    let mut entry = SpellEntry {
        id: sp.id,
        school: sp.school,
        attributes_ex: sp.attr_ex,
        attributes_ex4: sp.attr_ex4,
        dmg_class: dmg_class::MAGIC,
        ..Default::default()
    };
    entry.effects[0] = SpellEffectData {
        effect: effect::THREAT,
        base_points: sp.base_points,
        ..Default::default()
    };
    entry
}

/// Build an installed execute-gate spell: dieless unit
/// effect, unknown effect ids fail loudly.
fn exec_fixture_spell(sp: &FlatExecSpell) -> Result<SpellEntry, String> {
    let effect = match sp.eff {
        effect::SCHOOL_DAMAGE | effect::HEAL | effect::ENERGIZE => sp.eff,
        other => {
            return Err(format!("exec-gate spell {}: unknown effect {other}", sp.id));
        }
    };
    let mut entry = SpellEntry {
        id: sp.id,
        school: sp.school,
        attributes_ex: sp.attr_ex,
        attributes_ex4: sp.attr_ex4,
        dmg_class: dmg_class::MAGIC,
        ..Default::default()
    };
    entry.effects[0] = SpellEffectData {
        effect,
        implicit_target_a: 6,
        base_points: sp.base_points,
        die_sides: 1,
        base_dice: 0,
        misc_value: sp.misc,
        ..Default::default()
    };
    Ok(entry)
}

/// Full unit identity snapshot for exec-gate deny steps:
/// a gated arm writes nothing anywhere.
struct UnitSnap {
    health: u32,
    powers: [u32; 5],
    flags: u32,
}

fn unit_snapshot(map: &Map, guid: ObjectGuid) -> UnitSnap {
    UnitSnap {
        health: map.unit_value_u32(guid, offsets::UNIT_FIELD_HEALTH),
        powers: [
            map.unit_power(guid, 0),
            map.unit_power(guid, 1),
            map.unit_power(guid, 2),
            map.unit_power(guid, 3),
            map.unit_power(guid, 4),
        ],
        flags: map.unit_value_u32(guid, offsets::UNIT_FIELD_FLAGS),
    }
}

fn check_snapshot(
    ctx: &mut Ctx,
    here: &str,
    what: &str,
    map: &Map,
    guid: ObjectGuid,
    before: &UnitSnap,
) {
    let after = unit_snapshot(map, guid);
    if after.health != before.health {
        ctx.fail(format!(
            "{here}: {what} health {} != {}",
            after.health, before.health
        ));
    }
    for (i, (a, b)) in after.powers.iter().zip(before.powers.iter()).enumerate() {
        if a != b {
            ctx.fail(format!("{here}: {what} power{i} {a} != {b}"));
        }
    }
    if after.flags != before.flags {
        ctx.fail(format!(
            "{here}: {what} flags {:#x} != {:#x}",
            after.flags, before.flags
        ));
    }
}

/// Pre-scan one trace's steps for installable rows: spells (by id),
/// aura spells (id + built effects), flat spells, and threat rows
/// (by spell id). Repeats must agree field-for-field.
struct TraceStores {
    spells: HashMap<u32, SpellEntry>,
    threats: HashMap<u32, SpellThreatEntry>,
}

fn collect_stores(steps: &[Step]) -> Result<TraceStores, String> {
    let mut spells: HashMap<u32, SpellEntry> = HashMap::new();
    let mut threats: HashMap<u32, SpellThreatEntry> = HashMap::new();
    let mut insert_spell = |entry: SpellEntry| -> Result<(), String> {
        match spells.get(&entry.id) {
            None => {
                spells.insert(entry.id, entry);
                Ok(())
            }
            Some(held) if *held == entry => Ok(()),
            Some(_) => Err(format!("spell {} fixture differs across steps", entry.id)),
        }
    };
    let mut insert_threat = |spell_id: u32, row: &ThreatRow, here: &str| -> Result<(), String> {
        let entry = SpellThreatEntry {
            threat: row.threat,
            multiplier: row.mult,
            ap_bonus: row.ap,
        };
        match threats.get(&spell_id) {
            None => {
                threats.insert(spell_id, entry);
                Ok(())
            }
            Some(held) if *held == entry => Ok(()),
            Some(_) => Err(format!(
                "{here}: threat row for {spell_id} differs across steps"
            )),
        }
    };
    for step in steps {
        let here = step.here();
        match step.op.as_str() {
            "live_add_full" | "spell_facts" | "assist" => {
                insert_spell(fixture_spell(&step.spell("spell")?))?;
            }
            "spell_threat_row" => {
                if let Some(row) = step.threat_row("row")? {
                    insert_threat(step.nat("spell_id")?, &row, &here)?;
                }
            }
            "heal" | "periodic" | "bonus" => {
                let sp = step.spell("spell")?;
                insert_spell(fixture_spell(&sp))?;
                if let Some(row) = step.threat_row("row")? {
                    insert_threat(sp.id, &row, &here)?;
                }
            }
            "damage" => {
                if let Some(sp) = step.spell_opt("spell")? {
                    insert_spell(fixture_spell(&sp))?;
                    if let Some(row) = step.threat_row("row")? {
                        insert_threat(sp.id, &row, &here)?;
                    }
                }
            }
            "aura_apply" => {
                let sp = step.spell("spell")?;
                insert_spell(aura_fixture_spell(&sp, &step.effects("effects")?))?;
            }
            "flat_effect" => {
                let raw = step.input("spell")?;
                let sp = parse_flat_spell(raw, "spell").map_err(|err| format!("{here}: {err}"))?;
                insert_spell(flat_fixture_spell(&sp))?;
            }
            "exec_gate" => {
                let raw = step.input("spell")?;
                let sp =
                    parse_flat_exec_spell(raw, "spell").map_err(|err| format!("{here}: {err}"))?;
                insert_spell(exec_fixture_spell(&sp).map_err(|err| format!("{here}: {err}"))?)?;
            }
            _ => {}
        }
    }
    Ok(TraceStores { spells, threats })
}

fn trace_stores(collected: &TraceStores) -> WorldStores {
    let mut stores = WorldStores::empty();
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(vec![
        CreatureInfo {
            entry: BASIC_ENTRY,
            display_id: [100, 0, 0, 0],
            display_probability: [100, 0, 0, 0],
            display_total_probability: 100,
            ..Default::default()
        },
        CreatureInfo {
            entry: NULL_ENTRY,
            ai_name: "NullAI".to_owned(),
            display_id: [100, 0, 0, 0],
            display_probability: [100, 0, 0, 0],
            display_total_probability: 100,
            ..Default::default()
        },
    ]);
    stores.display_addons =
        DisplayInfoAddons::from_creature_addons_for_tests(vec![CreatureDisplayInfoAddon {
            display_id: 100,
            ..Default::default()
        }]);
    for spell in collected.spells.values() {
        stores.spells.spells.insert(spell.id, spell.clone());
    }
    for (id, row) in &collected.threats {
        stores.spells.threats.insert(*id, *row);
    }
    stores
}

/// Build a fabricated holder from golden effects (install-order
/// effects, slot assigned by the push order).
fn fabricated_holder(spell: u32, caster: ObjectGuid, effects: &[LiveEff]) -> AuraHolder {
    let mut holder = AuraHolder::new(spell, caster, 60, -1, true, false);
    for (i, e) in effects.iter().enumerate().take(3) {
        holder.effects[i] = Some(AuraEffectState {
            aura_type: e.aura_type,
            amount: e.amount,
            base_points: e.amount,
            period_ms: 0,
            periodic_timer: 0,
            periodic_ticks: 0,
            misc_value: e.misc,
            mod_charges: 0,
        });
    }
    holder
}

/// Live trace machine: the `Map` plus the idx -> guid wiring.
struct TraceState {
    map: Map,
    guids: HashMap<u32, ObjectGuid>,
    next_idx: u32,
}

/// Fabricated guid for absent units (kind bits set, never spawned).
fn absent_guid(is_player: bool) -> ObjectGuid {
    if is_player {
        ObjectGuid::new(HighGuid::PLAYER, 9998)
    } else {
        ObjectGuid::new(HighGuid::UNIT, 9999)
    }
}

impl TraceState {
    fn guid(&self, idx: u32, is_player: bool, present: bool) -> Result<ObjectGuid, String> {
        if !present {
            return Ok(absent_guid(is_player));
        }
        self.guids
            .get(&idx)
            .copied()
            .ok_or_else(|| format!("unit {idx} not spawned"))
    }

    /// Resolve a golden idx to its guid using the step fixture's
    /// kind/presence (absent units fabricate kind-correct guids).
    fn resolve(&self, fix: &LiveFix, idx: u32) -> Result<ObjectGuid, String> {
        let unit = fix
            .unit(idx)
            .ok_or_else(|| format!("unit {idx} missing from fixture"))?;
        self.guid(idx, unit.is_player, unit.present)
    }
}

/// Pre-scan one trace's bonus ops for (caster, ap) needs: attack
/// power is a unit field, so it is installed at setup.
fn collect_ap(steps: &[Step]) -> Result<HashMap<u32, f32>, String> {
    let mut out: HashMap<u32, f32> = HashMap::new();
    for step in steps {
        if step.op != "bonus" {
            continue;
        }
        let caster = step.nat("caster")?;
        let ap = step.amount("ap")?;
        match out.get(&caster) {
            None => {
                out.insert(caster, ap);
            }
            Some(held) if *held == ap => {}
            Some(_) => {
                return Err(format!("{}: caster ap differs across steps", step.here()));
            }
        }
    }
    Ok(out)
}

#[allow(clippy::too_many_lines)]
fn setup_trace(
    ctx: &mut Ctx,
    trace: &str,
    steps: &[Step],
    seed: u64,
) -> Result<TraceState, String> {
    let first = steps.first().ok_or_else(|| "empty trace".to_owned())?;
    let collected = collect_stores(steps)?;
    let ap_needs = collect_ap(steps)?;
    let stores = Arc::new(trace_stores(&collected));
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(seed),
    );
    let respawns = mangos_world_data::spawn_support::RespawnTimes::default();
    let infos = test_infos();
    let mut guids: HashMap<u32, ObjectGuid> = HashMap::new();
    // Players first (creature summons need a summoner).
    for unit in &first.fix.units {
        if !unit.present || !unit.is_player {
            continue;
        }
        let guid_low = 100 + unit.idx;
        let player = materialize(guid_low, unit.class, unit.level, &infos);
        let guid = player.unit.guid();
        map.add_player(player, &respawns, 0, 0);
        guids.insert(unit.idx, guid);
    }
    let summoner = guids
        .get(&0)
        .copied()
        .unwrap_or_else(|| ObjectGuid::from_raw(0));
    for unit in &first.fix.units {
        if !unit.present || unit.is_player {
            continue;
        }
        let entry = if unit.basic { BASIC_ENTRY } else { NULL_ENTRY };
        let pos = Position::new(unit.x, unit.y, unit.z, 0.0);
        let guid = map
            .summon_creature(entry, pos, summoner, 0, 0)
            .ok_or_else(|| format!("summon unit {} failed", unit.idx))?;
        guids.insert(unit.idx, guid);
    }
    // Exact positions plus unit fields.
    for unit in &first.fix.units {
        if !unit.present {
            continue;
        }
        let guid = guids
            .get(&unit.idx)
            .copied()
            .ok_or_else(|| format!("unit {} not spawned", unit.idx))?;
        if let Some(base) = map.unit_base_mut(guid) {
            base.world.position = Position::new(unit.x, unit.y, unit.z, 0.0);
        }
        if !map.object_set_field(guid, u32::from(offsets::UNIT_FIELD_LEVEL), unit.level) {
            return Err(format!("unit {}: level write refused", unit.idx));
        }
        if !map.object_set_field(
            guid,
            u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE),
            unit.faction,
        ) {
            return Err(format!("unit {}: faction write refused", unit.idx));
        }
        if !unit.is_player {
            // Patch the class byte of BYTES_0 (players carry it from
            // materialize).
            let bytes0 = map.unit_value_u32(guid, offsets::UNIT_FIELD_BYTES_0);
            let patched = (bytes0 & 0xFFFF_00FF) | ((unit.class & 0xFF) << 8);
            if !map.object_set_field(guid, u32::from(offsets::UNIT_FIELD_BYTES_0), patched) {
                return Err(format!("unit {}: class write refused", unit.idx));
            }
        }
        if !unit.alive {
            if let Some(base) = map.unit_base_mut(guid) {
                base.death_state = DeathState::Dead;
                base.set_health(0);
            }
        } else if let Some(base) = map.unit_base_mut(guid) {
            // Headroom so every damage trace is non-lethal.
            base.set_max_health(1000);
            base.set_health(1000);
        }
    }
    for (caster, ap) in &ap_needs {
        let guid = guids
            .get(caster)
            .ok_or_else(|| format!("ap caster {caster} not spawned"))?;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let bits = *ap as u32;
        if !map.object_set_field(*guid, u32::from(offsets::UNIT_FIELD_ATTACK_POWER), bits) {
            return Err(format!("caster {caster}: ap write refused"));
        }
    }
    // Fabricated holders, in golden order.
    let mut state = TraceState {
        map,
        guids,
        next_idx: 0,
    };
    for holder in &first.fix.holders {
        let unit = state.resolve(&first.fix, holder.unit)?;
        let caster = state.resolve(&first.fix, holder.caster)?;
        let fabricated = fabricated_holder(holder.spell, caster, &holder.effects);
        match state.map.unit_base_mut(unit) {
            Some(base) => base.auras.push(fabricated),
            None => return Err(format!("holder unit {} has no base", holder.unit)),
        }
    }
    // C'Thun traces fight the far victim: set the melee victim
    // directly (no `attack_start`, whose combat entry would add a
    // zero threat row and perturb the golden tables).
    if trace.starts_with("live-cthun") {
        let boss = state.resolve(&first.fix, 10)?;
        let victim = state.resolve(&first.fix, 3)?;
        match state.map.creature_mut(boss) {
            Some(creature) => creature.unit.melee_victim = Some(victim),
            None => return Err("cthun boss has no creature row".to_owned()),
        }
        ctx.hit("cthun-victim-setup", trace.to_owned());
    }
    Ok(state)
}

// Fixture cross-checks: the golden fix must match the real `Map`
// before every op runs.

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

#[allow(clippy::too_many_lines)]
fn check_fix(ctx: &mut Ctx, step: &Step, state: &TraceState) {
    let here = step.here();
    let fix = &step.fix;
    for unit in &fix.units {
        let guid = match state.resolve(fix, unit.idx) {
            Ok(guid) => guid,
            Err(err) => {
                ctx.fail(format!("{here}: {err}"));
                continue;
            }
        };
        if !unit.present {
            if state.map.unit_position(guid).is_some() {
                ctx.fail(format!("{here}: unit {} unexpectedly positioned", unit.idx));
            }
            continue;
        }
        if guid.is_player() != unit.is_player {
            ctx.fail(format!(
                "{here}: unit {}: is_player {} != {}",
                unit.idx,
                guid.is_player(),
                unit.is_player
            ));
        }
        if state.map.unit_is_alive(guid) != unit.alive {
            ctx.fail(format!(
                "{here}: unit {}: alive {} != {}",
                unit.idx,
                state.map.unit_is_alive(guid),
                unit.alive
            ));
        }
        match state.map.unit_position(guid) {
            Some(pos) if pos.x == unit.x && pos.y == unit.y && pos.z == unit.z => {}
            other => ctx.fail(format!(
                "{here}: unit {}: position {other:?} != [{}, {}, {}]",
                unit.idx, unit.x, unit.y, unit.z
            )),
        }
        let bytes0 = state.map.unit_value_u32(guid, offsets::UNIT_FIELD_BYTES_0);
        let class = (bytes0 >> 8) & 0xFF;
        if class != unit.class {
            ctx.fail(format!(
                "{here}: unit {}: class {class} != {}",
                unit.idx, unit.class
            ));
        }
        if state.map.unit_level(guid) != unit.level {
            ctx.fail(format!(
                "{here}: unit {}: level {} != {}",
                unit.idx,
                state.map.unit_level(guid),
                unit.level
            ));
        }
        let faction = state
            .map
            .unit_value_u32(guid, offsets::UNIT_FIELD_FACTIONTEMPLATE);
        if faction != unit.faction {
            ctx.fail(format!(
                "{here}: unit {}: faction {faction} != {}",
                unit.idx, unit.faction
            ));
        }
        if unit.is_player {
            if unit.basic {
                ctx.fail(format!("{here}: unit {}: player marked basic", unit.idx));
            }
        } else {
            match state.map.creatures.get(&guid) {
                Some(creature) if Map::ai_kind_is_basic(creature) == unit.basic => {}
                Some(_) => {
                    ctx.fail(format!("{here}: unit {}: basic kind mismatch", unit.idx));
                }
                None => {
                    ctx.fail(format!("{here}: unit {}: creature row missing", unit.idx));
                }
            }
        }
    }
    // Holders, per unit, field-for-field in order.
    for unit in &fix.units {
        if !unit.present {
            continue;
        }
        let Ok(guid) = state.resolve(fix, unit.idx) else {
            continue;
        };
        let want: Vec<&LiveHolder> = fix.holders.iter().filter(|h| h.unit == unit.idx).collect();
        let have = state.map.aura_holders(guid);
        if have.len() != want.len() {
            ctx.fail(format!(
                "{here}: unit {}: {} holders != {}",
                unit.idx,
                have.len(),
                want.len()
            ));
            continue;
        }
        for (holder, golden) in have.iter().zip(want.iter()) {
            if holder.spell_id != golden.spell {
                ctx.fail(format!(
                    "{here}: unit {}: holder spell {} != {}",
                    unit.idx, holder.spell_id, golden.spell
                ));
            }
            let caster = match state.resolve(fix, golden.caster) {
                Ok(guid) => guid,
                Err(err) => {
                    ctx.fail(format!("{here}: {err}"));
                    continue;
                }
            };
            if holder.caster != caster {
                ctx.fail(format!("{here}: unit {}: holder caster mismatch", unit.idx));
            }
            let effects: Vec<&AuraEffectState> = holder.effects.iter().flatten().collect();
            if effects.len() != golden.effects.len() {
                ctx.fail(format!(
                    "{here}: unit {}: {} effects != {}",
                    unit.idx,
                    effects.len(),
                    golden.effects.len()
                ));
                continue;
            }
            for (effect, golden_eff) in effects.iter().zip(golden.effects.iter()) {
                if effect.aura_type != golden_eff.aura_type
                    || effect.misc_value != golden_eff.misc
                    || effect.amount != golden_eff.amount
                {
                    ctx.fail(format!(
                        "{here}: unit {}: effect {:?}/{}/{} != {}/{}/{}",
                        unit.idx,
                        effect.aura_type,
                        effect.misc_value,
                        effect.amount,
                        golden_eff.aura_type,
                        golden_eff.misc,
                        golden_eff.amount
                    ));
                }
            }
        }
    }
    // Melee matrix over every ordered present pair.
    let present: Vec<u32> = fix
        .units
        .iter()
        .filter(|u| u.present)
        .map(|u| u.idx)
        .collect();
    for &a in &present {
        for &b in &present {
            if a == b {
                continue;
            }
            let ga = state.resolve(fix, a).expect("checked");
            let gb = state.resolve(fix, b).expect("checked");
            let want = fix.melee.contains(&(a, b));
            if state.map.can_reach_melee(ga, gb) != want {
                ctx.fail(format!("{here}: melee {a}->{b} != {want}"));
            }
        }
    }
    for (a, b) in &fix.melee {
        if !present.contains(a) || !present.contains(b) {
            ctx.fail(format!(
                "{here}: melee pair ({a}, {b}) names an absent unit"
            ));
        }
    }
}

// Op dispatch: every input the model does not compute is
// cross-checked against the real `Map` before the real call runs.

fn unresolve(state: &TraceState, guid: ObjectGuid) -> Option<u32> {
    state
        .guids
        .iter()
        .find(|(_, g)| **g == guid)
        .map(|(i, _)| *i)
}

fn verdict_rat(step: &Step, key: &str) -> Result<f32, String> {
    let here = step.here();
    let val = get(&step.verdict, key).map_err(|err| format!("{here}: {err}"))?;
    parse_rat_f32(val, key).map_err(|err| format!("{here}: {err}"))
}

fn verdict_nat(step: &Step, key: &str) -> Result<Option<u32>, String> {
    let here = step.here();
    let val = get(&step.verdict, key).map_err(|err| format!("{here}: {err}"))?;
    as_opt_idx(val, key).map_err(|err| format!("{here}: {err}"))
}

fn verdict_bool(step: &Step, key: &str) -> Result<bool, String> {
    let here = step.here();
    let val = get(&step.verdict, key).map_err(|err| format!("{here}: {err}"))?;
    as_bool(val, key).map_err(|err| format!("{here}: {err}"))
}

fn verdict_str(step: &Step, key: &str) -> Result<String, String> {
    let here = step.here();
    let val = get(&step.verdict, key).map_err(|err| format!("{here}: {err}"))?;
    as_str(val, key)
        .map(str::to_owned)
        .map_err(|err| format!("{here}: {err}"))
}

/// Clone an installed spell (the `Map` calls borrow `&mut Map`, so
/// entries are cloned out of the store first).
fn installed_spell(state: &TraceState, id: u32, here: &str) -> Result<SpellEntry, String> {
    state
        .map
        .stores
        .spells
        .spells
        .get(&id)
        .cloned()
        .ok_or_else(|| format!("{here}: spell {id} not installed"))
}

/// Cross-check the installed spell row against the golden fields.
fn check_spell_row(ctx: &mut Ctx, step: &Step, state: &TraceState, golden: &LiveSpell) {
    let here = step.here();
    let installed = match installed_spell(state, golden.id, &here) {
        Ok(spell) => spell,
        Err(err) => {
            ctx.fail(err);
            return;
        }
    };
    if installed.school != golden.school
        || installed.attributes != golden.attr
        || installed.attributes_ex != golden.attr_ex
        || installed.attributes_ex4 != golden.attr_ex4
    {
        ctx.fail(format!("{here}: spell {} row drift", golden.id));
    }
    for (i, (eff, ta, tb)) in golden.effects.iter().enumerate().take(3) {
        let have = &installed.effects[i];
        if have.effect != *eff || have.implicit_target_a != *ta || have.implicit_target_b != *tb {
            ctx.fail(format!("{here}: spell {} effect[{i}] drift", golden.id));
        }
    }
    if installed.is_positive_spell() != golden.positive {
        ctx.fail(format!(
            "{here}: spell {} positivity {} != {}",
            golden.id,
            installed.is_positive_spell(),
            golden.positive
        ));
    }
}

/// Cross-check an installed threat row against the golden row (both
/// absent is also checked).
fn check_threat_row(
    ctx: &mut Ctx,
    step: &Step,
    state: &TraceState,
    spell_id: u32,
    golden: Option<&ThreatRow>,
) {
    let here = step.here();
    match (state.map.stores.spells.threats.get(&spell_id), golden) {
        (None, None) => {}
        (Some(_), None) => ctx.fail(format!(
            "{here}: threat row {spell_id} unexpectedly present"
        )),
        (None, Some(_)) => ctx.fail(format!(
            "{here}: threat row {spell_id} unexpectedly missing"
        )),
        (Some(have), Some(want)) => {
            check_bits(ctx, &here, "row.threat", have.threat, want.threat);
            check_bits(ctx, &here, "row.mult", have.multiplier, want.mult);
            check_bits(ctx, &here, "row.ap", have.ap_bonus, want.ap);
        }
    }
}

fn check_facts(ctx: &mut Ctx, step: &Step, have: &mangos_threat::ThreatSpell, key: &str) {
    let here = step.here();
    let verdict = match get(&step.verdict, key) {
        Ok(val) => val,
        Err(err) => {
            ctx.fail(format!("{here}: {err}"));
            return;
        }
    };
    let (id, mask, no_threat, no_helpful) = match verdict {
        Json::Null => {
            ctx.fail(format!("{here}: {key} unexpectedly null"));
            return;
        }
        Json::Obj(obj) => {
            let id = get(obj, "id").and_then(|v| as_u32(v, "id"));
            let mask = get(obj, "mask").and_then(|v| as_u32(v, "mask"));
            let no_threat = get(obj, "no_threat").and_then(|v| as_bool(v, "no_threat"));
            let no_helpful = get(obj, "no_helpful").and_then(|v| as_bool(v, "no_helpful"));
            let (Ok(id), Ok(mask), Ok(no_threat), Ok(no_helpful)) =
                (id, mask, no_threat, no_helpful)
            else {
                ctx.fail(format!("{here}: {key} malformed"));
                return;
            };
            (id, mask, no_threat, no_helpful)
        }
        _ => {
            ctx.fail(format!("{here}: {key} malformed"));
            return;
        }
    };
    if have.id != id
        || have.school_mask != mask
        || have.no_threat != no_threat
        || have.no_helpful_threat != no_helpful
    {
        ctx.fail(format!("{here}: {key} facts differ"));
    }
}

/// Assert spellmod identity for a fixture (no mod holders installed):
/// the real `apply_spell_mod` must return its base.
fn check_spellmod_identity(
    ctx: &mut Ctx,
    step: &Step,
    state: &mut TraceState,
    caster: ObjectGuid,
    spell: &SpellEntry,
    op: u32,
    base: f32,
) {
    let here = step.here();
    let out = state
        .map
        .apply_spell_mod(caster, spell, op, base, true, None);
    if out.to_bits() != base.to_bits() {
        ctx.fail(format!(
            "{here}: spellmod not identity: {out} != {base} (op {op})"
        ));
    }
}

#[allow(clippy::too_many_lines)]
fn run_op(ctx: &mut Ctx, step: &Step, state: &mut TraceState) -> Result<(), String> {
    let here = step.here();
    match step.op.as_str() {
        "host_probe" => {
            let owner = state.resolve(&step.fix, step.nat("owner")?)?;
            let attacker = state.resolve(&step.fix, step.nat("attacker")?)?;
            let target = state.resolve(&step.fix, step.nat("target")?)?;
            let sample = step.amount("sample")?;
            let mask = step.nat("mask")?;
            let host = MapThreatHost { map: &state.map };
            check_bits(
                ctx,
                &here,
                "spellmod",
                mangos_threat::ThreatHost::spellmod_threat(&host, target, 7, sample),
                verdict_rat(step, "spellmod")?,
            );
            check_bits(
                ctx,
                &here,
                "crit",
                mangos_threat::ThreatHost::crit_threat_multiplier(&host, target, mask),
                verdict_rat(step, "crit")?,
            );
            check_bits(
                ctx,
                &here,
                "total",
                mangos_threat::ThreatHost::apply_total_threat_modifier(&host, target, sample, mask),
                verdict_rat(step, "total")?,
            );
            let decision = |d: mangos_threat::AddDecision| match d {
                mangos_threat::AddDecision::Allow => "allow",
                mangos_threat::AddDecision::Reject => "reject",
                mangos_threat::AddDecision::ZeroedAssist => "zeroed",
            };
            let add_f = decision(mangos_threat::ThreatHost::add_gate(
                &host, owner, target, false,
            ));
            if add_f != verdict_str(step, "add_f")? {
                ctx.fail(format!("{here}: add_f {add_f} mismatch"));
            }
            let add_t = decision(mangos_threat::ThreatHost::add_gate(
                &host, owner, target, true,
            ));
            if add_t != verdict_str(step, "add_t")? {
                ctx.fail(format!("{here}: add_t {add_t} mismatch"));
            }
            if mangos_threat::ThreatHost::direct_gate(&host, owner, target)
                != verdict_bool(step, "direct")?
            {
                ctx.fail(format!("{here}: direct mismatch"));
            }
            if mangos_threat::ThreatHost::is_gamemaster_player(&host, target)
                != verdict_bool(step, "gm")?
            {
                ctx.fail(format!("{here}: gm mismatch"));
            }
            if mangos_threat::ThreatHost::refresh_online(&host, owner, target)
                != verdict_bool(step, "refresh")?
            {
                ctx.fail(format!("{here}: refresh mismatch"));
            }
            let pet = mangos_threat::ThreatHost::pet_owner_to_register(&host, owner, target)
                .and_then(|p| unresolve(state, p));
            if pet != verdict_nat(step, "pet")? {
                ctx.fail(format!("{here}: pet {pet:?} mismatch"));
            }
            if mangos_threat::ThreatHost::out_of_threat_area(&host, attacker, target)
                != verdict_bool(step, "out")?
            {
                ctx.fail(format!("{here}: out mismatch"));
            }
            if mangos_threat::ThreatHost::valid_attack_target(&host, attacker, target)
                != verdict_bool(step, "valid")?
            {
                ctx.fail(format!("{here}: valid mismatch"));
            }
            if mangos_threat::ThreatHost::low_priority_target(&host, attacker, target)
                != verdict_bool(step, "low")?
            {
                ctx.fail(format!("{here}: low mismatch"));
            }
            if mangos_threat::ThreatHost::can_reach_with_melee(&host, attacker, target)
                != verdict_bool(step, "melee")?
            {
                ctx.fail(format!("{here}: melee mismatch"));
            }
            let faction = get(&step.verdict, "faction")
                .ok()
                .and_then(|v| as_u32(v, "faction").ok());
            if Some(mangos_threat::ThreatHost::faction_id(&host, target)) != faction {
                ctx.fail(format!("{here}: faction mismatch"));
            }
        }
        "live_add" => {
            let creature = state.resolve(&step.fix, step.nat("creature")?)?;
            let victim = state.resolve(&step.fix, step.nat("victim")?)?;
            state
                .map
                .add_threat(creature, victim, step.amount("amount")?);
        }
        "live_add_full" => {
            let creature = state.resolve(&step.fix, step.nat("creature")?)?;
            let victim = state.resolve(&step.fix, step.nat("victim")?)?;
            let amount = step.amount("amount")?;
            let crit = step.boolean("crit")?;
            let golden = step.spell("spell")?;
            let assist = step.boolean("assist")?;
            check_spell_row(ctx, step, state, &golden);
            let spell = installed_spell(state, golden.id, &here)?;
            let facts = Map::threat_spell_for(&spell);
            check_facts(ctx, step, &facts, "facts");
            state.map.add_threat_full(
                creature,
                victim,
                amount,
                crit,
                facts.school_mask,
                &facts,
                assist,
            );
        }
        "spell_facts" => {
            let golden = step.spell("spell")?;
            let crit = step.boolean("crit")?;
            check_spell_row(ctx, step, state, &golden);
            let spell = installed_spell(state, golden.id, &here)?;
            let (facts, crit_out) = Map::spell_threat_facts(&spell, crit);
            check_facts(ctx, step, &facts, "facts");
            if crit_out != verdict_bool(step, "crit")? {
                ctx.fail(format!("{here}: crit passthrough mismatch"));
            }
        }
        "spell_threat_row" => {
            let spell_id = step.nat("spell_id")?;
            let golden = step.threat_row("row")?;
            check_threat_row(ctx, step, state, spell_id, golden.as_ref());
            let entry = state.map.spell_threat_entry(spell_id);
            match (entry, &golden) {
                (None, None) => {}
                (Some(_), None) => {
                    ctx.fail(format!("{here}: entry unexpectedly present"));
                }
                (None, Some(_)) => {
                    ctx.fail(format!("{here}: entry unexpectedly missing"));
                }
                (Some(have), Some(want)) => {
                    check_bits(ctx, &here, "entry.threat", have.threat, want.threat);
                    check_bits(ctx, &here, "entry.mult", have.multiplier, want.mult);
                    check_bits(ctx, &here, "entry.ap", have.ap_bonus, want.ap);
                }
            }
            check_bits(
                ctx,
                &here,
                "multiplier",
                state.map.spell_threat_multiplier(spell_id),
                verdict_rat(step, "multiplier")?,
            );
        }
        "heal" => {
            let caster = state.resolve(&step.fix, step.nat("caster")?)?;
            let victim = state.resolve(&step.fix, step.nat("victim")?)?;
            let gain = step.amount("gain")?;
            let golden = step.spell("spell")?;
            let row = step.threat_row("row")?;
            check_spell_row(ctx, step, state, &golden);
            check_threat_row(ctx, step, state, golden.id, row.as_ref());
            let spell = installed_spell(state, golden.id, &here)?;
            check_spellmod_identity(ctx, step, state, caster, &spell, spellmod::THREAT, gain);
            state.map.heal_threat_assist(caster, victim, gain, &spell);
        }
        "periodic" => {
            let caster = state.resolve(&step.fix, step.nat("caster")?)?;
            let victim = state.resolve(&step.fix, step.nat("victim")?)?;
            let gain = step.amount("gain")?;
            let golden = step.spell("spell")?;
            let row = step.threat_row("row")?;
            check_spell_row(ctx, step, state, &golden);
            check_threat_row(ctx, step, state, golden.id, row.as_ref());
            let spell = installed_spell(state, golden.id, &here)?;
            check_spellmod_identity(ctx, step, state, caster, &spell, spellmod::THREAT, gain);
            state
                .map
                .periodic_tick_threat_assist(caster, victim, gain, &spell);
        }
        "assist" => {
            let healer = state.resolve(&step.fix, step.nat("healer")?)?;
            let victim = state.resolve(&step.fix, step.nat("victim")?)?;
            let threat = step.amount("threat")?;
            let golden = step.spell("spell")?;
            check_spell_row(ctx, step, state, &golden);
            let spell = installed_spell(state, golden.id, &here)?;
            state.map.assist_threat(healer, victim, threat, &spell);
        }
        "damage" => {
            let attacker = state.resolve(&step.fix, step.nat("attacker")?)?;
            let victim = state.resolve(&step.fix, step.nat("victim")?)?;
            let dmg = step.nat("dmg")?;
            let golden_spell = step.spell_opt("spell")?;
            let crit = step.boolean("crit")?;
            let row = step.threat_row("row")?;
            // Gate inputs, one by one (the table diff proves the
            // composed outcome).
            let victim_unit = step.fix.unit(step.nat("victim")?).expect("resolved");
            if victim.is_creature() == victim_unit.is_player {
                ctx.fail(format!("{here}: victim kind mismatch"));
            }
            if (attacker == victim) != (step.nat("attacker")? == step.nat("victim")?) {
                ctx.fail(format!("{here}: self-attack flag mismatch"));
            }
            let threat_spell = match &golden_spell {
                None => None,
                Some(golden) => {
                    check_spell_row(ctx, step, state, golden);
                    check_threat_row(ctx, step, state, golden.id, row.as_ref());
                    let spell = installed_spell(state, golden.id, &here)?;
                    #[allow(clippy::cast_precision_loss)]
                    let base = dmg as f32;
                    check_spellmod_identity(
                        ctx,
                        step,
                        state,
                        attacker,
                        &spell,
                        spellmod::THREAT,
                        base,
                    );
                    Some((Map::threat_spell_for(&spell), crit))
                }
            };
            state
                .map
                .deal_damage_school(attacker, victim, dmg, false, 0, threat_spell);
            // All damage traces are non-lethal by authorship.
            if !state.map.unit_is_alive(victim) {
                ctx.fail(format!("{here}: damage unexpectedly lethal"));
            }
        }
        "bonus" => {
            let caster = state.resolve(&step.fix, step.nat("caster")?)?;
            let golden = step.spell("spell")?;
            let row = step.threat_row("row")?;
            let ap = step.amount("ap")?;
            let victims = step.nat_list("victims")?;
            check_spell_row(ctx, step, state, &golden);
            check_threat_row(ctx, step, state, golden.id, row.as_ref());
            let spell = installed_spell(state, golden.id, &here)?;
            // The slot read: `spell_meleedamage(dmg_class)` (spells.rs
            // is private to its module, so the one-line predicate is
            // replicated here and the composed amount is proven by
            // the table diff).
            let ranged =
                spell.dmg_class == dmg_class::MELEE || spell.dmg_class == dmg_class::RANGED;
            check_bits(
                ctx,
                &here,
                "ap",
                state.map.caster_attack_power(caster, ranged),
                ap,
            );
            let amount = match &row {
                None => 0.0,
                Some(row) => row.threat + row.ap * ap,
            };
            if amount != 0.0 {
                check_spellmod_identity(ctx, step, state, caster, &spell, spellmod::THREAT, amount);
            }
            let victims: Vec<ObjectGuid> = victims
                .iter()
                .map(|v| state.resolve(&step.fix, *v))
                .collect::<Result<_, _>>()?;
            state.map.handle_threat_spells(caster, &spell, &victims);
        }
        "total_mod" => {
            let hated = state.resolve(&step.fix, step.nat("hated")?)?;
            let mask = step.nat("mask")?;
            check_bits(
                ctx,
                &here,
                "total_mod",
                state.map.total_threat_modifier(hated, mask),
                verdict_rat(step, "rat")?,
            );
        }
        "crit_mult" => {
            let hated = state.resolve(&step.fix, step.nat("hated")?)?;
            let mask = step.nat("mask")?;
            let host = MapThreatHost { map: &state.map };
            check_bits(
                ctx,
                &here,
                "crit_mult",
                mangos_threat::ThreatHost::crit_threat_multiplier(&host, hated, mask),
                verdict_rat(step, "rat")?,
            );
        }
        "fanout_total" => {
            let victim = state.resolve(&step.fix, step.nat("victim")?)?;
            let caster = state.resolve(&step.fix, step.nat("caster")?)?;
            state.map.total_threat_aura_fanout(
                victim,
                caster,
                step.amount("amount")?,
                step.boolean("apply")?,
            );
        }
        "aura_apply" => {
            let caster = state.resolve(&step.fix, step.nat("caster")?)?;
            let victim = state.resolve(&step.fix, step.nat("victim")?)?;
            let golden = step.spell("spell")?;
            let effects = step.effects("effects")?;
            let spell = installed_spell(state, golden.id, &here)?;
            let pre = state.map.aura_holders(victim);
            if pre
                .iter()
                .any(|h| h.spell_id == spell.id && h.caster == caster)
            {
                ctx.fail(format!(
                    "{here}: aura already held (would refresh, not apply)"
                ));
            }
            state.map.apply_spell_aura(
                caster,
                &spell,
                victim,
                None,
                [None, None, None],
                false,
                false,
                [false; 3],
            );
            // The built holder must match the golden effects
            // field-for-field, in slot order.
            let post = state.map.aura_holders(victim);
            if post.len() == pre.len() + 1 {
                let built = post.last().expect("count checked");
                if built.spell_id != spell.id || built.caster != caster {
                    ctx.fail(format!("{here}: built holder identity mismatch"));
                }
                let built_effects: Vec<&AuraEffectState> = built.effects.iter().flatten().collect();
                if built_effects.len() == effects.len() {
                    for (have, want) in built_effects.iter().zip(effects.iter()) {
                        if have.aura_type != want.aura_type
                            || have.misc_value != want.misc
                            || have.amount != want.amount
                        {
                            ctx.fail(format!("{here}: built effect mismatch"));
                        }
                    }
                } else {
                    ctx.fail(format!(
                        "{here}: built {} effects != {}",
                        built_effects.len(),
                        effects.len()
                    ));
                }
            } else {
                ctx.fail(format!(
                    "{here}: holder count {} != {} + 1",
                    post.len(),
                    pre.len()
                ));
            }
        }
        "aura_remove" => {
            let victim = state.resolve(&step.fix, step.nat("victim")?)?;
            let caster = state.resolve(&step.fix, step.nat("caster")?)?;
            let spell_id = step.nat("spell")?;
            let effects = step.effects("effects")?;
            let fabricated = fabricated_holder(spell_id, caster, &effects);
            let pre = state.map.aura_holders(victim).len();
            match state.map.unit_base_mut(victim) {
                Some(base) => base.auras.push(fabricated),
                None => return Err(format!("{here}: victim has no unit base")),
            }
            state.map.remove_aura_at(victim, pre);
            if state.map.aura_holders(victim).len() != pre {
                ctx.fail(format!("{here}: holder not removed"));
            }
        }
        "reset" => {
            let creature = state.resolve(&step.fix, step.nat("creature")?)?;
            state.map.do_reset_threat(creature);
        }
        "script_pct" => {
            let creature = state.resolve(&step.fix, step.nat("creature")?)?;
            let victim = state.resolve(&step.fix, step.nat("victim")?)?;
            state
                .map
                .modify_threat_percent_of(creature, victim, step.percent("percent")?);
        }
        "purge" => {
            let player = state.resolve(&step.fix, step.nat("player")?)?;
            state.map.bg_purge_player_threat(player);
        }
        "kill" => {
            let victim = state.resolve(&step.fix, step.nat("victim")?)?;
            let killer = match step.opt_nat("killer")? {
                None => None,
                Some(k) => Some(state.resolve(&step.fix, k)?),
            };
            state.map.kill_unit(victim, killer);
            if state.map.unit_is_alive(victim) {
                ctx.fail(format!("{here}: victim unexpectedly alive after kill"));
            }
        }
        "evade" => {
            let creature = state.resolve(&step.fix, step.nat("creature")?)?;
            state.map.enter_evade_mode(creature);
            if !state.map.ai.get(&creature).is_some_and(|ai| ai.evading) {
                ctx.fail(format!("{here}: creature unexpectedly not evading"));
            }
        }
        "delete_list" => {
            let creature = state.resolve(&step.fix, step.nat("creature")?)?;
            state.map.delete_threat_list(creature);
        }
        "select_live" => {
            let creature = state.resolve(&step.fix, step.nat("creature")?)?;
            // ARM D: the head's `targetable` input is cross-checked
            // per caster (the `cthun` precedent) — dead, flagged, and
            // GM casters must read false exactly where the golden says
            // so.
            let targetable = step.nat_list("targetable")?;
            for caster in state.map.taunt_aura_casters(creature) {
                let idx = unresolve(state, caster);
                let want_t = idx.is_some_and(|i| targetable.contains(&i));
                if state.map.unit_targetable_by(caster, creature) != want_t {
                    ctx.fail(format!("{here}: targetable mismatch for {idx:?}"));
                }
            }
            let rust = state
                .map
                .get_hostile_target(creature)
                .and_then(|v| unresolve(state, v));
            // A missing table selects none without creating one (the
            // state diff proves no table appears) — unless a live
            // taunter wins the head, which likewise creates none.
            if rust != verdict_nat(step, "victim")? {
                ctx.fail(format!("{here}: select_live {rust:?} mismatch"));
            }
        }
        "taunt_casters" => {
            let unit = state.resolve(&step.fix, step.nat("unit")?)?;
            let rust: Vec<Option<u32>> = state
                .map
                .taunt_aura_casters(unit)
                .iter()
                .map(|c| unresolve(state, *c))
                .collect();
            // The verdict carries the casters, not the inputs.
            let val = get(&step.verdict, "casters").map_err(|err| format!("{here}: {err}"))?;
            let want = as_arr(val, "casters")
                .map_err(|err| format!("{here}: {err}"))?
                .iter()
                .map(|v| as_u32(v, "casters"))
                .collect::<Result<Vec<_>, _>>()
                .map_err(|err| format!("{here}: {err}"))?;
            let want: Vec<Option<u32>> = want.into_iter().map(Some).collect();
            if rust != want {
                ctx.fail(format!("{here}: taunt casters {rust:?} != {want:?}"));
            }
        }
        "cthun" => {
            let boss = state.resolve(&step.fix, step.nat("boss")?)?;
            let targetable = step.nat_list("targetable")?;
            let melee = step.nat_list("melee")?;
            // Head preconditions, each cross-checked.
            let victim = state.resolve(&step.fix, 3)?;
            if state.map.unit_victim(boss) != Some(victim) {
                ctx.fail(format!("{here}: boss melee victim is not P3"));
            }
            if state.map.can_reach_melee(boss, victim) {
                ctx.fail(format!("{here}: boss unexpectedly reaches P3"));
            }
            if state.map.bot_casting_spell(boss).is_some() {
                ctx.fail(format!("{here}: boss unexpectedly casting"));
            }
            for caster in state.map.taunt_aura_casters(boss) {
                let idx = unresolve(state, caster);
                let want_t = idx.is_some_and(|i| targetable.contains(&i));
                if state.map.unit_targetable_by(caster, boss) != want_t {
                    ctx.fail(format!("{here}: targetable mismatch for {idx:?}"));
                }
                let want_m = idx.is_some_and(|i| melee.contains(&i));
                if state.map.can_reach_melee(boss, caster) != want_m {
                    ctx.fail(format!("{here}: melee mismatch for {idx:?}"));
                }
            }
            let ret = state.map.cthun_update_melee_for_tests(boss);
            if ret != verdict_bool(step, "ret")? {
                ctx.fail(format!("{here}: cthun ret {ret} mismatch"));
            }
            let winner = state
                .map
                .unit_victim(boss)
                .and_then(|v| unresolve(state, v));
            if winner != verdict_nat(step, "winner")? {
                ctx.fail(format!("{here}: cthun winner {winner:?} mismatch"));
            }
        }
        "flat_effect" => {
            let caster = state.resolve(&step.fix, step.nat("caster")?)?;
            let victim = state.resolve(&step.fix, step.nat("victim")?)?;
            let raw = step.input("spell")?;
            let golden = parse_flat_spell(raw, "spell").map_err(|err| format!("{here}: {err}"))?;
            let spell = installed_spell(state, golden.id, &here)?;
            // The dieless value is exactly the base points; the real
            // computation must agree bit-for-bit.
            let caster_level = state.map.unit_level(caster);
            #[allow(clippy::cast_precision_loss)]
            let want = golden.base_points as f32;
            let value =
                state
                    .map
                    .effect_value_bp(&spell, 0, caster_level, None, Some(caster), None);
            check_bits(ctx, &here, "flat value", value, want);
            state.map.apply_effects(
                caster,
                caster,
                caster_level,
                &spell,
                victim,
                None,
                Some(victim),
                None,
                None,
                [None, None, None],
                None,
                false,
                0,
                0,
                None,
                1.0,
            );
        }
        "exec_gate" => {
            let caster = state.resolve(&step.fix, step.nat("caster")?)?;
            let victim = state.resolve(&step.fix, step.nat("victim")?)?;
            let raw = step.input("spell")?;
            let golden =
                parse_flat_exec_spell(raw, "spell").map_err(|err| format!("{here}: {err}"))?;
            let spell = installed_spell(state, golden.id, &here)?;
            // The dieless value is exactly the base points; the real
            // computation must agree bit-for-bit.
            let caster_level = state.map.unit_level(caster);
            #[allow(clippy::cast_precision_loss)]
            let want = golden.base_points as f32;
            let value =
                state
                    .map
                    .effect_value_bp(&spell, 0, caster_level, None, Some(caster), None);
            check_bits(ctx, &here, "exec value", value, want);
            // Non-vacuity scaffold (setup-headroom precedent): max
            // health/power headroom so a missing gate would write
            // observably. Read back — silent zeros would pass dead.
            if !state
                .map
                .object_set_field(victim, u32::from(offsets::UNIT_FIELD_MAXHEALTH), 1000)
            {
                return Err(format!("{here}: victim maxhealth write refused"));
            }
            if !state
                .map
                .object_set_field(victim, u32::from(offsets::UNIT_FIELD_MAXPOWER1), 5000)
            {
                return Err(format!("{here}: victim maxpower write refused"));
            }
            state.map.unit_set_power(victim, power::MANA, 0);
            if state
                .map
                .unit_value_u32(victim, offsets::UNIT_FIELD_MAXHEALTH)
                == 0
                || state.map.unit_max_power(victim, power::MANA) == 0
            {
                return Err(format!("{here}: scaffold headroom missing"));
            }
            let snap_victim = unit_snapshot(&state.map, victim);
            let snap_caster = unit_snapshot(&state.map, caster);
            state.map.apply_effects(
                caster,
                caster,
                caster_level,
                &spell,
                victim,
                None,
                Some(victim),
                None,
                None,
                [None, None, None],
                None,
                false,
                0,
                0,
                None,
                1.0,
            );
            // Deny-only authorship: allow steps need pipeline
            // goldens this seam does not model.
            if verdict_str(step, "gate")? != "deny" {
                return Err(format!(
                    "{here}: exec-gate allow step has no pipeline golden"
                ));
            }
            // Full unit identity: a gated arm writes nothing.
            check_snapshot(ctx, &here, "victim", &state.map, victim, &snap_victim);
            check_snapshot(ctx, &here, "caster", &state.map, caster, &snap_caster);
            // The arm neither resurrects nor kills.
            if state.map.unit_is_alive(victim) {
                ctx.fail(format!("{here}: victim unexpectedly alive"));
            }
            if !state.map.unit_is_alive(caster) {
                ctx.fail(format!("{here}: caster unexpectedly dead"));
            }
        }
        "group_fill" => {
            let caster_idx = step.nat("caster")?;
            let roster = step.nat_list("roster")?;
            let radius = step.nat("radius")?;
            let spell_level = step.nat("spelllevel")?;
            // Roster cross-checks: the caster and every
            // member are present players (the fill scans
            // players only; group ids are not fixture
            // facts — the op installs them below).
            for member in std::iter::once(&caster_idx).chain(roster.iter()) {
                let unit = step.fix.unit(*member).ok_or_else(|| {
                    format!("{here}: roster member {member} missing from fixture")
                })?;
                if !unit.present {
                    return Err(format!("{here}: roster member {member} absent"));
                }
                if !unit.is_player {
                    return Err(format!("{here}: roster member {member} is not a player"));
                }
            }
            for member in &roster {
                let guid = state.resolve(&step.fix, *member)?;
                match state.map.players.get_mut(&guid) {
                    Some(entry) => entry.player.group_id = Some(7),
                    None => {
                        return Err(format!(
                            "{here}: roster member {member} has no player record"
                        ));
                    }
                }
            }
            let caster = state.resolve(&step.fix, caster_idx)?;
            // The fill reads only the spell level (the
            // `level + 10 >= spellLevel` arm).
            let spell = SpellEntry {
                id: 9024,
                spell_level,
                ..Default::default()
            };
            #[allow(clippy::cast_precision_loss)]
            let radius_f = radius as f32;
            let filled = state
                .map
                .group_fill_targets(caster, &spell, radius_f, false, true, true);
            let val = get(&step.verdict, "filled").map_err(|err| format!("{here}: {err}"))?;
            let mut want = as_arr(val, "filled")
                .map_err(|err| format!("{here}: {err}"))?
                .iter()
                .map(|v| as_u32(v, "filled"))
                .collect::<Result<Vec<_>, _>>()
                .map_err(|err| format!("{here}: {err}"))?;
            // Non-empty authorship: the Rust empty-fallback
            // push has no C++ counterpart and no trace pins
            // it.
            if want.is_empty() {
                return Err(format!("{here}: empty fill verdict has no golden"));
            }
            let mut rust: Vec<u32> = Vec::new();
            for guid in &filled {
                match unresolve(state, *guid) {
                    Some(idx) => rust.push(idx),
                    None => return Err(format!("{here}: filled unknown guid {guid:?}")),
                }
            }
            // Order-insensitive: the fill iterates the
            // player `HashMap`, so emission order is not
            // part of the pin — the filled SET is.
            want.sort_unstable();
            rust.sort_unstable();
            if rust != want {
                ctx.fail(format!("{here}: group fill {rust:?} != {want:?}"));
            }
        }
        "effect_taunt" => {
            let caster = state.resolve(&step.fix, step.nat("caster")?)?;
            let victim = state.resolve(&step.fix, step.nat("victim")?)?;
            let already = step.boolean("already_on_caster")?;
            // The dont-report input is cross-checked against
            // the live melee state, never trusted: every
            // authored trace runs false, and any future melee
            // side effect trips here instead of silently
            // redefining the pin.
            let real = !victim.is_player() && state.map.current_victim(victim) == Some(caster);
            if real != already {
                return Err(format!(
                    "{here}: already_on_caster {already} != live {real}"
                ));
            }
            // Inline ATTACK_ME fixture (effect 114 needs no
            // tuning — no value, school, or mods enter the
            // arm; the id pins the pin, not the DBC).
            let mut spell = SpellEntry {
                id: 9043,
                ..Default::default()
            };
            spell.effects[0] = SpellEffectData {
                effect: effect::ATTACK_ME,
                implicit_target_a: 6,
                ..Default::default()
            };
            let caster_level = state.map.unit_level(caster);
            state.map.drain_events();
            let ok = state.map.apply_effects(
                caster,
                caster,
                caster_level,
                &spell,
                victim,
                None,
                Some(victim),
                None,
                None,
                [None, None, None],
                None,
                false,
                0,
                0,
                None,
                1.0,
            );
            // The C++ dont-report return is handler-local, so
            // the arm never clears the flag (success and
            // dont-report alike keep it true).
            if !ok {
                ctx.fail(format!("{here}: effect_taunt cleared effects_ok"));
            }
            let want_reported = verdict_bool(step, "reported")?;
            let events = state.map.drain_events();
            let got_reported =
                !b7_packets_to(&events, caster, opcode_id::SMSG_CAST_RESULT).is_empty();
            if got_reported != want_reported {
                ctx.fail(format!(
                    "{here}: reported {got_reported} != verdict {want_reported}"
                ));
            }
        }
        "taunt_aura_apply" => {
            let victim = state.resolve(&step.fix, step.nat("victim")?)?;
            let taunter = state.resolve(&step.fix, step.nat("taunter")?)?;
            let already = step.boolean("already_on_taunter")?;
            // The melee input is cross-checked against the
            // live victim, never trusted (the
            // `effect_taunt` precedent): any future melee
            // side effect trips here instead of silently
            // redefining the pin. The wrapper runs
            // directly (the `fanout_total` precedent) —
            // the adopted aura probes cover the
            // holder-to-wrapper funnel integration.
            let real = state.map.current_victim(victim) == Some(taunter);
            if real != already {
                return Err(format!(
                    "{here}: already_on_taunter {already} != live {real}"
                ));
            }
            // ARM D (GM): the GM input is cross-checked against the
            // live GM bit, never trusted.
            let gm = step.boolean("gm")?;
            let real_gm = taunter.is_player() && state.map.player_is_game_master(taunter);
            if real_gm != gm {
                return Err(format!("{here}: gm {gm} != live {real_gm}"));
            }
            state.map.taunt_aura_apply(victim, taunter);
        }
        "taunt_aura_fade" => {
            let victim = state.resolve(&step.fix, step.nat("victim")?)?;
            let taunter = state.resolve(&step.fix, step.nat("taunter")?)?;
            let melee_is = step.boolean("melee_is_taunter")?;
            let real = state.map.current_victim(victim) == Some(taunter);
            if real != melee_is {
                return Err(format!(
                    "{here}: melee_is_taunter {melee_is} != live {real}"
                ));
            }
            // ARM D (GM): the GM input is cross-checked against the
            // live GM bit, never trusted.
            let gm = step.boolean("gm")?;
            let real_gm = taunter.is_player() && state.map.player_is_game_master(taunter);
            if real_gm != gm {
                return Err(format!("{here}: gm {gm} != live {real_gm}"));
            }
            state.map.taunt_aura_fade(victim, taunter);
            // The evict arm lands outside the table
            // (fresh wipe plus the evade flags), so the
            // verdict carries it (the `evade_check`
            // precedent); the fade/reselect victim diffs
            // through the post-state tables.
            let evicted = state.map.ai.get(&victim).is_some_and(|ai| ai.evading);
            let want_evicted = verdict_bool(step, "evicted")?;
            if evicted != want_evicted {
                ctx.fail(format!(
                    "{here}: evicted {evicted} != verdict {want_evicted}"
                ));
            }
        }
        "evade_check" => {
            let creature = state.resolve(&step.fix, step.nat("creature")?)?;
            // The AI loop reaches the none-arm only in combat; set
            // the precondition directly (no `enter_combat`, whose
            // zero-row add would perturb the golden tables).
            match state.map.ai.get_mut(&creature) {
                Some(ai) => {
                    ai.in_combat = true;
                    ai.evading = false;
                }
                None => return Err(format!("{here}: creature has no ai entry")),
            }
            // ARM D: cross-check the head's `targetable` input per
            // caster, as in the `select_live` arm.
            let targetable = step.nat_list("targetable")?;
            for caster in state.map.taunt_aura_casters(creature) {
                let idx = unresolve(state, caster);
                let want_t = idx.is_some_and(|i| targetable.contains(&i));
                if state.map.unit_targetable_by(caster, creature) != want_t {
                    ctx.fail(format!("{here}: targetable mismatch for {idx:?}"));
                }
            }
            let rust = state
                .map
                .get_hostile_target(creature)
                .and_then(|v| unresolve(state, v));
            if rust != verdict_nat(step, "victim")? {
                ctx.fail(format!("{here}: evade_check victim {rust:?} mismatch"));
            }
            let held = state
                .map
                .unit_has_aura_type(creature, mangos_spells::defines::aura::MOD_TAUNT);
            let want_evaded = verdict_bool(step, "evaded")?;
            // Mirror the none-arm (ai.rs:2188-2203) through
            // production calls: evade on none-selection
            // without a held taunt.
            if rust.is_none() && !held {
                state.map.enter_evade_mode(creature);
            }
            let ai = state.map.ai.get(&creature);
            let evaded = ai.is_some_and(|ai| ai.evading);
            if evaded != want_evaded {
                ctx.fail(format!("{here}: evaded {evaded} != verdict {want_evaded}"));
            }
            // Combat flags follow the verdict: evade drops
            // combat, suppression keeps it.
            let in_combat = ai.is_some_and(|ai| ai.in_combat);
            if in_combat == want_evaded {
                ctx.fail(format!(
                    "{here}: in_combat {in_combat} inconsistent with evaded {want_evaded}"
                ));
            }
        }
        other => return Err(format!("{here}: unknown op '{other}'")),
    }
    Ok(())
}

// Post-state diff: the live table set must equal the golden manager
// set exactly (no more, no fewer), and every table diffs fully.

fn check_state(ctx: &mut Ctx, step: &Step, state: &TraceState) {
    let here = step.here();
    // Golden owners -> guids.
    let mut want: HashMap<ObjectGuid, &ExpManager> = HashMap::new();
    for lean in &step.managers {
        match state.resolve(&step.fix, lean.owner) {
            Ok(guid) => {
                want.insert(guid, lean);
            }
            Err(err) => ctx.fail(format!("{here}: {err}")),
        }
    }
    // Live tables: every AI entry carries one.
    let mut have: HashMap<ObjectGuid, u32> = HashMap::new();
    for guid in state.map.ai.keys() {
        match unresolve(state, *guid) {
            Some(idx) => {
                have.insert(*guid, idx);
            }
            None => ctx.fail(format!("{here}: ai entry for unknown guid {guid:?}")),
        }
    }
    for guid in want.keys() {
        if !have.contains_key(guid) {
            ctx.fail(format!("{here}: table {guid:?} missing"));
        }
    }
    for (guid, idx) in &have {
        if !want.contains_key(guid) {
            ctx.fail(format!("{here}: unexpected table for unit {idx}"));
        }
    }
    for (guid, lean) in &want {
        let Some(ai) = state.map.ai.get(guid) else {
            continue;
        };
        let rust = &ai.threat;
        let victim = rust.current_victim().and_then(|v| unresolve(state, v));
        if victim != lean.victim {
            ctx.fail(format!(
                "{here}: unit {}: victim {victim:?} != {:?}",
                lean.owner, lean.victim
            ));
        }
        if rust.is_dirty() != lean.dirty {
            ctx.fail(format!(
                "{here}: unit {}: dirty {} != {}",
                lean.owner,
                rust.is_dirty(),
                lean.dirty
            ));
        }
        if rust.threat_list().len() != lean.online.len() {
            ctx.fail(format!(
                "{here}: unit {}: online len {} != {}",
                lean.owner,
                rust.threat_list().len(),
                lean.online.len()
            ));
        }
        for (i, (row, exp)) in rust
            .threat_list()
            .iter()
            .zip(lean.online.iter())
            .enumerate()
        {
            check_row(
                ctx,
                &here,
                state,
                &format!("unit {} online[{i}]", lean.owner),
                row,
                exp,
            );
        }
        if rust.offline_list().len() != lean.offline.len() {
            ctx.fail(format!(
                "{here}: unit {}: offline len {} != {}",
                lean.owner,
                rust.offline_list().len(),
                lean.offline.len()
            ));
        }
        for (i, (row, exp)) in rust
            .offline_list()
            .iter()
            .zip(lean.offline.iter())
            .enumerate()
        {
            check_row(
                ctx,
                &here,
                state,
                &format!("unit {} offline[{i}]", lean.owner),
                row,
                exp,
            );
        }
    }
}

fn check_row(
    ctx: &mut Ctx,
    here: &str,
    state: &TraceState,
    what: &str,
    rust: &mangos_threat::HostileRef,
    lean: &ExpRef,
) {
    if unresolve(state, rust.target()) != Some(lean.target) {
        ctx.fail(format!(
            "{here}: {what}: target {:?} != {}",
            unresolve(state, rust.target()),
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

// Behavior pins: every trace must run (static list, so a deleted
// trace fails), plus value pins on the highest-value arms.

/// All live traces (kept in sync with `ThreatGen.liveTraces`).
const TRACE_PINS: &[&str] = &[
    "live-host-gates",
    "live-host-dead",
    "live-host-melee",
    "live-host-crit",
    "live-add-basic",
    "live-add-gates",
    "live-add-dead",
    "live-add-full",
    "live-spell-facts",
    "live-threat-rows",
    "live-heal-half",
    "live-heal-paladin",
    "live-heal-mult",
    "live-heal-gates",
    "live-heal-dead-caster",
    "live-heal-dead-victim",
    "live-periodic",
    "live-periodic-dead",
    "live-assist-divide",
    "live-assist-dead-hater",
    "live-assist-gates",
    "live-assist-dead-healer",
    "live-assist-dead-victim",
    "live-dmg-white",
    "live-dmg-spell",
    "live-dmg-crit",
    "live-dmg-gates",
    "live-dmg-dead",
    "live-dmg-nonbasic",
    "live-bonus-pos",
    "live-bonus-neg",
    "live-bonus-mixed",
    "live-bonus-gates",
    "live-bonus-dead",
    "live-bonus-ap",
    "live-totalmod-gates",
    "live-totalmod-single",
    "live-totalmod-first-school",
    "live-totalmod-multi",
    "live-totalmod-shroud",
    "live-totalmod-eye",
    "live-totalmod-shroud61",
    "live-totalmod-nobump",
    "live-totalmod-nobump-other",
    "live-totalmod-nomatch",
    "live-totalmod-wrongtype",
    "live-crit-none",
    "live-crit-single",
    "live-crit-misc",
    "live-crit-multi",
    "live-crit-wrongtype",
    "live-fanout-lifecycle",
    "live-fanout-nonplayer",
    "live-fanout-dead-victim",
    "live-fanout-dead-caster",
    "live-aura-apply",
    "live-aura-apply-two",
    "live-aura-remove",
    "live-reset",
    "live-script-pct",
    "live-purge",
    "live-kill-victim",
    "live-kill-owner",
    "live-evade",
    "live-delete-list",
    "live-select-basic",
    "live-select-dead-front",
    "live-select-same-kind",
    "live-select-taunt-preferred",
    "live-select-taunt-no-table",
    "live-select-taunt-dead",
    "live-select-far-130",
    "live-select-melee-111",
    "live-select-missing",
    "live-taunt-casters",
    "live-cthun-winner",
    "live-cthun-skip-far",
    "live-cthun-skip-dead",
    "live-flat-creature",
    "live-flat-player",
    "live-flat-deadvictim",
    "live-flat-deadcaster",
    "live-exec-deaddmg",
    "live-exec-deadheal",
    "live-exec-deadnrg",
    "live-fill-deadmember",
    "live-fill-deadcaster",
    "live-fill-alllive",
    "live-fill-far",
    "live-fill-level",
    "live-effect-taunt-raise",
    "live-effect-taunt-rowless",
    "live-effect-taunt-no-current",
    "live-effect-taunt-player",
    "live-effect-taunt-absent-victim",
    "live-effect-taunt-absent-caster",
    "live-evade-check-held",
    "live-evade-check-unheld",
    "live-evade-check-selected",
    "live-taunt-aura-apply-fade",
    "live-taunt-aura-fade-evict",
];

/// Value pins: (trace, op) occurrence plus the named behavior they
/// highlight (the full diffs prove the values).
const VALUE_PINS: &[(&str, &str, &str)] = &[
    ("host-absent-arms", "live-host-gates", "host_probe"),
    ("host-dead-arms", "live-host-dead", "host_probe"),
    ("host-same-kind-invalid", "live-host-melee", "host_probe"),
    ("host-crit-misc", "live-host-crit", "host_probe"),
    ("ensure-absent-noop", "live-add-gates", "live_add"),
    ("add-dead-reject", "live-add-dead", "live_add"),
    ("addfull-nothreat", "live-add-full", "live_add_full"),
    ("facts-exc10", "live-spell-facts", "spell_facts"),
    ("row-default", "live-threat-rows", "spell_threat_row"),
    ("heal-half", "live-heal-half", "heal"),
    ("heal-paladin-quarter", "live-heal-paladin", "heal"),
    ("heal-mult", "live-heal-mult", "heal"),
    ("heal-gates", "live-heal-gates", "heal"),
    ("periodic-flat-half", "live-periodic", "periodic"),
    ("periodic-dead-inner-drop", "live-periodic-dead", "periodic"),
    ("assist-divide", "live-assist-divide", "assist"),
    (
        "assist-dead-hater-divisor",
        "live-assist-dead-hater",
        "assist",
    ),
    ("assist-no-zero-link", "live-assist-gates", "assist"),
    ("dmg-white", "live-dmg-white", "damage"),
    ("dmg-spell", "live-dmg-spell", "damage"),
    ("dmg-crit", "live-dmg-crit", "damage"),
    ("dmg-gates", "live-dmg-gates", "damage"),
    ("dmg-nonbasic", "live-dmg-nonbasic", "damage"),
    ("bonus-pos", "live-bonus-pos", "bonus"),
    ("bonus-neg", "live-bonus-neg", "bonus"),
    ("bonus-mixed-arm", "live-bonus-mixed", "bonus"),
    ("bonus-gates", "live-bonus-gates", "bonus"),
    ("bonus-ap", "live-bonus-ap", "bonus"),
    ("totalmod-gates", "live-totalmod-gates", "total_mod"),
    (
        "totalmod-first-school",
        "live-totalmod-first-school",
        "total_mod",
    ),
    ("totalmod-shroud", "live-totalmod-shroud", "total_mod"),
    ("totalmod-eye", "live-totalmod-eye", "total_mod"),
    ("totalmod-shroud61", "live-totalmod-shroud61", "total_mod"),
    ("crit-misc-filter", "live-crit-misc", "crit_mult"),
    ("fanout-lifecycle", "live-fanout-lifecycle", "fanout_total"),
    ("fanout-nonplayer", "live-fanout-nonplayer", "fanout_total"),
    ("aura-apply-capture", "live-aura-apply", "aura_apply"),
    ("aura-apply-two-order", "live-aura-apply-two", "aura_apply"),
    ("aura-remove-restore", "live-aura-remove", "aura_remove"),
    ("reset-mixed", "live-reset", "reset"),
    ("script-pct-missing", "live-script-pct", "script_pct"),
    ("purge-multi", "live-purge", "purge"),
    ("kill-identity", "live-kill-victim", "kill"),
    ("kill-owner-drop", "live-kill-owner", "kill"),
    ("evade-wipe", "live-evade", "evade"),
    ("delete-list-dirty", "live-delete-list", "delete_list"),
    ("select-basic", "live-select-basic", "select_live"),
    (
        "select-dead-front-abort",
        "live-select-dead-front",
        "select_live",
    ),
    ("select-same-kind", "live-select-same-kind", "select_live"),
    (
        "select-taunt-preferred",
        "live-select-taunt-preferred",
        "select_live",
    ),
    (
        "select-taunt-no-table",
        "live-select-taunt-no-table",
        "select_live",
    ),
    ("select-taunt-dead", "live-select-taunt-dead", "select_live"),
    ("select-far-130-keep", "live-select-far-130", "select_live"),
    ("select-melee-111", "live-select-melee-111", "select_live"),
    ("select-missing", "live-select-missing", "select_live"),
    ("taunt-casters-order", "live-taunt-casters", "taunt_casters"),
    ("cthun-winner", "live-cthun-winner", "cthun"),
    ("cthun-skip-far", "live-cthun-skip-far", "cthun"),
    ("cthun-skip-dead", "live-cthun-skip-dead", "cthun"),
    ("flat-creature", "live-flat-creature", "flat_effect"),
    ("flat-player-noop", "live-flat-player", "flat_effect"),
    ("flat-dead-victim", "live-flat-deadvictim", "flat_effect"),
    ("flat-dead-caster", "live-flat-deadcaster", "flat_effect"),
    ("exec-dead-dmg", "live-exec-deaddmg", "exec_gate"),
    ("exec-dead-heal", "live-exec-deadheal", "exec_gate"),
    ("exec-dead-nrg", "live-exec-deadnrg", "exec_gate"),
    ("fill-dead-member", "live-fill-deadmember", "group_fill"),
    ("fill-dead-caster", "live-fill-deadcaster", "group_fill"),
    ("fill-all-live", "live-fill-alllive", "group_fill"),
    ("fill-far", "live-fill-far", "group_fill"),
    ("fill-level", "live-fill-level", "group_fill"),
    (
        "taunt-effect-raise",
        "live-effect-taunt-raise",
        "effect_taunt",
    ),
    (
        "taunt-effect-rowless",
        "live-effect-taunt-rowless",
        "effect_taunt",
    ),
    (
        "taunt-effect-no-current",
        "live-effect-taunt-no-current",
        "effect_taunt",
    ),
    (
        "taunt-effect-player",
        "live-effect-taunt-player",
        "effect_taunt",
    ),
    (
        "taunt-effect-absent-victim",
        "live-effect-taunt-absent-victim",
        "effect_taunt",
    ),
    (
        "taunt-effect-absent-caster",
        "live-effect-taunt-absent-caster",
        "effect_taunt",
    ),
    ("evade-check-held", "live-evade-check-held", "evade_check"),
    (
        "evade-check-unheld",
        "live-evade-check-unheld",
        "evade_check",
    ),
    (
        "evade-check-selected",
        "live-evade-check-selected",
        "evade_check",
    ),
    (
        "taunt-aura-raise",
        "live-taunt-aura-apply-fade",
        "taunt_aura_apply",
    ),
    (
        "taunt-aura-fade",
        "live-taunt-aura-apply-fade",
        "taunt_aura_fade",
    ),
    (
        "taunt-aura-evict",
        "live-taunt-aura-fade-evict",
        "taunt_aura_fade",
    ),
];

fn record_pins(ctx: &mut Ctx, step: &Step) {
    for (pin, trace, op) in VALUE_PINS {
        if *trace == step.trace && *op == step.op {
            ctx.hit(pin, step.here());
        }
    }
}

fn check_pins(ctx: &mut Ctx) {
    for trace in TRACE_PINS {
        let hits = ctx.pins.get(*trace).map_or(0, Vec::len);
        if hits == 0 {
            ctx.fail(format!("pin missing: trace '{trace}' never ran"));
        }
    }
    for (pin, _, _) in VALUE_PINS {
        let hits = ctx.pins.get(*pin).map_or(0, Vec::len);
        if hits == 0 {
            ctx.fail(format!("pin missing: '{pin}' never hit"));
        }
    }
}

// Driver: grouped replay plus the oracle stability leg.

/// Replay one trace: setup from the full step list (stores
/// pre-scan), then cross-check + run + diff per step in order.
fn check_trace(ctx: &mut Ctx, trace: &str, steps: &[Step], seed: u64) {
    if !TRACE_PINS.contains(&trace) {
        ctx.fail(format!("unknown trace '{trace}'"));
        return;
    }
    let mut state = match setup_trace(ctx, trace, steps, seed) {
        Ok(state) => state,
        Err(err) => {
            ctx.fail(format!("{trace}: setup: {err}"));
            return;
        }
    };
    for step in steps {
        let here = step.here();
        if step.idx != state.next_idx {
            ctx.fail(format!(
                "{here}: step {} out of order (want {})",
                step.idx, state.next_idx
            ));
            return;
        }
        check_fix(ctx, step, &state);
        if let Err(err) = run_op(ctx, step, &mut state) {
            ctx.fail(err);
            return;
        }
        check_state(ctx, step, &state);
        record_pins(ctx, step);
        let trace_pin: &'static str = TRACE_PINS
            .iter()
            .copied()
            .find(|t| *t == step.trace)
            .expect("trace checked");
        ctx.hit(trace_pin, here);
        state.next_idx += 1;
    }
}

fn golden_path() -> PathBuf {
    if let Ok(path) = std::env::var("AZEROTH_GOLDENS") {
        return PathBuf::from(path);
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../lean/goldens/threat.jsonl")
}

fn oracle_path() -> PathBuf {
    if let Ok(path) = std::env::var("AZEROTH_ORACLE_BIN") {
        return PathBuf::from(path);
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../lean/.lake/build/bin/oracle")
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
    let output = match Command::new(&path).arg("threat").output() {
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
fn lean_threat_live_traces_match_rust() {
    let path = golden_path();
    let bytes = std::fs::read(&path).unwrap_or_else(|err| panic!("read {}: {err}", path.display()));
    let text =
        String::from_utf8(bytes.clone()).unwrap_or_else(|err| panic!("goldens not UTF-8: {err}"));
    let mut ctx = Ctx {
        failures: Vec::new(),
        pins: BTreeMap::new(),
    };
    // Group live lines by trace, preserving file order.
    let mut groups: HashMap<String, Vec<Step>> = HashMap::new();
    let mut order: Vec<String> = Vec::new();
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
        let side = as_obj(&val, "line")
            .ok()
            .and_then(|o| o.get("in"))
            .and_then(|i| as_obj(i, "in").ok())
            .and_then(|i| i.get("side"));
        let Some(Json::Str(side)) = side else {
            ctx.fail(format!("line {total}: missing side"));
            continue;
        };
        if side != "live" {
            continue;
        }
        match parse_step(&val) {
            Ok(step) => {
                if !groups.contains_key(&step.trace) {
                    order.push(step.trace.clone());
                }
                groups.entry(step.trace.clone()).or_default().push(step);
            }
            Err(err) => ctx.fail(format!("line {total}: {err}")),
        }
        count += 1;
    }
    if total != EXPECTED_TOTAL_LINES {
        ctx.fail(format!(
            "total lines {total} != EXPECTED_TOTAL_LINES {EXPECTED_TOTAL_LINES}"
        ));
    }
    if count != EXPECTED_LIVE_STEPS {
        ctx.fail(format!(
            "live steps {count} != EXPECTED_LIVE_STEPS {EXPECTED_LIVE_STEPS}"
        ));
    }
    for (i, trace) in order.iter().enumerate() {
        let steps = groups.get(trace).expect("grouped");
        #[allow(clippy::cast_possible_truncation)]
        check_trace(&mut ctx, trace, steps, 0x5EED_0000 + i as u64);
    }
    check_stability(&mut ctx, &bytes);
    check_pins(&mut ctx);
    for failure in &ctx.failures {
        eprintln!("FAIL {failure}");
    }
    eprintln!(
        "threat live DRT: {count} steps, {} pins hit",
        ctx.pins.len()
    );
    assert!(
        ctx.failures.is_empty(),
        "{} threat live oracle failures",
        ctx.failures.len()
    );
}

// ===== Batch-7 runtime RED legs: JEF-390 taunt (coordinator-triaged,
// #[ignore]d for fixer adoption). All assert FIXED behavior and FAIL on
// current code: the ATTACK_ME effect arm, the MOD_TAUNT aura capture, the
// taunt-first selection head, and the evade-suppression arm are all
// unported (EXC-THR-3 pins the ignoring side). =====

/// Self-contained taunt fixture: one basic creature plus two players parked
/// in melee. Reuses the file's `test_infos`/`materialize` helpers and a
/// minimal store (taunt fixtures are built inline; no golden spells).
fn b7_threat_setup(seed: u64) -> (Map, ObjectGuid, ObjectGuid, ObjectGuid) {
    let infos = test_infos();
    let mut stores = WorldStores::empty();
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(vec![CreatureInfo {
        entry: BASIC_ENTRY,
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
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::new(stores),
        WorldRng::from_seed(seed),
    );
    let respawns = mangos_world_data::spawn_support::RespawnTimes::default();
    let p0 = materialize(101, 1, 60, &infos);
    let p0_guid = p0.unit.guid();
    map.add_player(p0, &respawns, 0, 0);
    let p1 = materialize(102, 1, 60, &infos);
    let p1_guid = p1.unit.guid();
    map.add_player(p1, &respawns, 0, 0);
    let creature = map
        .summon_creature(
            BASIC_ENTRY,
            Position::new(0.0, 0.0, 0.0, 0.0),
            p0_guid,
            0,
            0,
        )
        .expect("summon b7 creature");
    map.relocate_unit(p0_guid, Position::new(2.0, 0.0, 0.0, 0.0));
    map.relocate_unit(p1_guid, Position::new(3.0, 0.0, 0.0, 0.0));
    (map, creature, p0_guid, p1_guid)
}

/// Prime P0@40 / P1@140 with P1 the live victim (exact adds: school-NONE
/// threat is unmodified).
fn b7_prime_p1_top(map: &mut Map, creature: ObjectGuid, p0: ObjectGuid, p1: ObjectGuid) {
    map.add_threat(creature, p0, 40.0);
    map.add_threat(creature, p1, 140.0);
    assert_eq!(
        map.get_hostile_target(creature),
        Some(p1),
        "precondition: P1 selects top"
    );
    assert_eq!(
        map.ai
            .get(&creature)
            .and_then(|ai| ai.threat.current_victim()),
        Some(p1),
        "precondition: P1 is the live victim"
    );
}

/// Taunt-debuff fixture: single `APPLY_AURA`(`MOD_TAUNT`) effect. The default
/// duration index reads permanent, so the holder cannot expire mid-probe.
fn b7_taunt_aura_spell() -> SpellEntry {
    let mut spell = SpellEntry {
        id: 70_011,
        ..Default::default()
    };
    spell.effects[0] = SpellEffectData {
        effect: effect::APPLY_AURA,
        apply_aura_name: mangos_spells::defines::aura::MOD_TAUNT,
        ..Default::default()
    };
    spell
}

/// Taunt-effect fixture: single `ATTACK_ME`(114) unit effect (mode 6, the
/// DRT's dieless-unit shape).
fn b7_attack_me_spell() -> SpellEntry {
    let mut spell = SpellEntry {
        id: 70_014,
        ..Default::default()
    };
    spell.effects[0] = SpellEffectData {
        effect: effect::ATTACK_ME,
        implicit_target_a: 6,
        ..Default::default()
    };
    spell
}

/// JEF-390 effect taunt: `EffectTaunt` (`SpellEffects.cpp:3254`) raises the
/// taunter to the live victim's threat and, on 1.10.2+ builds, switches the
/// live victim to the taunter immediately. Pre-fix the `ATTACK_ME` arm is
/// unported (the dispatch falls through to the no-op default), so the
/// victim stays P1. RED pre-fix: current victim is P1, want P0.
#[test]
fn probe_390_effect_taunt_switches_victim() {
    let (mut map, creature, p0, p1) = b7_threat_setup(3901);
    b7_prime_p1_top(&mut map, creature, p0, p1);
    let spell = b7_attack_me_spell();
    let caster_level = map.unit_level(p0);
    map.apply_effects(
        p0,
        p0,
        caster_level,
        &spell,
        creature,
        None,
        Some(creature),
        None,
        None,
        [None, None, None],
        None,
        false,
        0,
        0,
        None,
        1.0,
    );
    assert_eq!(
        map.ai
            .get(&creature)
            .and_then(|ai| ai.threat.current_victim()),
        Some(p0),
        "ATTACK_ME must switch the live victim to the taunter immediately \
         (1.10.2+ arm); RED pre-fix: stays P1"
    );
}

/// JEF-390 ARM A edge-test driver: one direct `apply_effects` hit of
/// `spell` from `caster` onto `victim`, the probe's 17-arg call shape.
/// Returns the `effects_ok` flag.
fn b7_apply_fix_390(
    map: &mut Map,
    caster: ObjectGuid,
    victim: ObjectGuid,
    spell: &SpellEntry,
) -> bool {
    let caster_level = map.unit_level(caster);
    map.apply_effects(
        caster,
        caster,
        caster_level,
        spell,
        victim,
        None,
        Some(victim),
        None,
        None,
        [None, None, None],
        None,
        false,
        0,
        0,
        None,
        1.0,
    )
}

/// JEF-390 ARM A: bodies of one opcode to one unit, in event order.
fn b7_packets_to(events: &[MapEvent], to: ObjectGuid, op: u16) -> Vec<Vec<u8>> {
    events
        .iter()
        .filter_map(|e| match e {
            MapEvent::Packet { to: t, packet } if *t == to && packet.opcode() == op => {
                Some(packet.body().to_vec())
            }
            _ => None,
        })
        .collect()
}

/// JEF-390 ARM A dont-report: the creature already attacks P0
/// (`GetVictim == m_caster`, `SpellEffects.cpp:3261-68`), so the taunt
/// reports `SPELL_FAILED_DONT_REPORT`, skips the bump and the aggro
/// switch, and — the C++ return is handler-local — keeps
/// `effects_ok` true.
#[test]
fn fix_390_effect_taunt_dont_report_skips_arm() {
    let (mut map, creature, p0, p1) = b7_threat_setup(3911);
    b7_prime_p1_top(&mut map, creature, p0, p1);
    map.unit_base_mut(creature)
        .expect("creature base")
        .melee_victim = Some(p0);
    let spell = b7_attack_me_spell();
    assert!(
        b7_apply_fix_390(&mut map, p0, creature, &spell),
        "dont-report keeps effects_ok true (handler-local return)"
    );
    let mut expected = spell.id.to_le_bytes().to_vec();
    expected.push(2);
    expected.push(cast_result::FAILED_DONT_REPORT);
    assert_eq!(
        b7_packets_to(&map.drain_events(), p0, opcode_id::SMSG_CAST_RESULT,),
        vec![expected],
        "exactly one DONT_REPORT packet to the taunter"
    );
    assert_eq!(
        map.ai
            .get(&creature)
            .and_then(|ai| ai.threat.current_victim()),
        Some(p1),
        "dont-report switches nothing"
    );
    assert_eq!(
        map.ai.get(&creature).and_then(|ai| {
            ai.threat
                .find_reference(p0)
                .map(|r| (r.threat(), r.temp_modifier()))
        }),
        Some((40.0, 0.0)),
        "dont-report bumps nothing"
    );
}

/// JEF-390 ARM A player victim: players skip the dont-report check
/// (`:3261` gate) and have no threat list (`CanHaveThreatList`,
/// `Unit.cpp:7483`), so only the execute log (`:3292`, unmodeled)
/// remains — a silent no-op that keeps `effects_ok` true.
#[test]
fn fix_390_effect_taunt_player_victim_noop() {
    let (mut map, creature, p0, p1) = b7_threat_setup(3912);
    b7_prime_p1_top(&mut map, creature, p0, p1);
    map.unit_base_mut(creature)
        .expect("creature base")
        .melee_victim = Some(p0);
    let spell = b7_attack_me_spell();
    assert!(
        b7_apply_fix_390(&mut map, p0, p1, &spell),
        "player victim keeps effects_ok true"
    );
    assert!(
        b7_packets_to(&map.drain_events(), p0, opcode_id::SMSG_CAST_RESULT).is_empty(),
        "player victim sends no fail packet (no :3261 check)"
    );
    assert!(
        !map.ai.contains_key(&p1),
        "player victim grows no threat table"
    );
}

/// JEF-390 ARM A rowless taunter: the permanent bump seats P0's row
/// at the live victim's level before the aggro switch runs, so a
/// taunter with no row still lands at 140 and becomes the victim.
/// Temp stays 0 — this is `addThreat`, not the aura's temp raise.
#[test]
fn fix_390_effect_taunt_rowless_taunter_seats_row() {
    let (mut map, creature, p0, p1) = b7_threat_setup(3913);
    map.add_threat(creature, p1, 140.0);
    map.set_current_victim_if_can(creature, p1);
    assert_eq!(
        map.ai
            .get(&creature)
            .and_then(|ai| ai.threat.current_victim()),
        Some(p1),
        "precondition: P1 is the live victim"
    );
    assert!(
        map.ai
            .get(&creature)
            .and_then(|ai| ai.threat.find_reference(p0))
            .is_none(),
        "precondition: P0 has no row"
    );
    let spell = b7_attack_me_spell();
    assert!(b7_apply_fix_390(&mut map, p0, creature, &spell));
    assert_eq!(
        map.ai.get(&creature).and_then(|ai| {
            ai.threat
                .find_reference(p0)
                .map(|r| (r.threat(), r.temp_modifier()))
        }),
        Some((140.0, 0.0)),
        "bump seats a permanent 140 row (temp 0)"
    );
    assert_eq!(
        map.ai
            .get(&creature)
            .and_then(|ai| ai.threat.current_victim()),
        Some(p0),
        "rowless taunter still switches the victim"
    );
}

/// JEF-390 ARM A null gates (`SpellEffects.cpp:3256-57`): a missing
/// caster or victim skips the arm silently with `effects_ok` true.
/// Absent-player guids reach the arm's own gates (the despawn guard
/// above only early-returns absent creatures).
#[test]
fn fix_390_effect_taunt_absent_units_skip() {
    let (mut map, creature, p0, _p1) = b7_threat_setup(3914);
    let spell = b7_attack_me_spell();
    let absent_victim = ObjectGuid::new(HighGuid::PLAYER, 999_981);
    assert!(
        b7_apply_fix_390(&mut map, p0, absent_victim, &spell),
        "absent victim skips silently"
    );
    let absent_caster = ObjectGuid::new(HighGuid::PLAYER, 999_982);
    let ok = map.apply_effects(
        absent_caster,
        absent_caster,
        60,
        &spell,
        creature,
        None,
        Some(creature),
        None,
        None,
        [None, None, None],
        None,
        false,
        0,
        0,
        None,
        1.0,
    );
    assert!(ok, "absent caster skips silently");
    let events = map.drain_events();
    assert!(
        b7_packets_to(&events, p0, opcode_id::SMSG_CAST_RESULT).is_empty()
            && b7_packets_to(&events, absent_caster, opcode_id::SMSG_CAST_RESULT).is_empty(),
        "null gates send nothing"
    );
}

/// JEF-390 ARM A U2-YES pin: after an `EffectTaunt` dont-report
/// return, the spell's remaining effects still execute — the taunt
/// aura holder lands on the victim (`DoSpellHitOnUnit` loop,
/// `Spell.cpp:1856-1872`; the aura capture itself is out of scope).
#[test]
fn fix_390_effect_taunt_dont_report_still_lands_aura() {
    let (mut map, creature, p0, p1) = b7_threat_setup(3915);
    b7_prime_p1_top(&mut map, creature, p0, p1);
    map.unit_base_mut(creature)
        .expect("creature base")
        .melee_victim = Some(p0);
    let mut spell = SpellEntry {
        id: 70_015,
        ..Default::default()
    };
    spell.effects[0] = SpellEffectData {
        effect: effect::ATTACK_ME,
        implicit_target_a: 6,
        ..Default::default()
    };
    spell.effects[1] = SpellEffectData {
        effect: effect::APPLY_AURA,
        apply_aura_name: mangos_spells::defines::aura::MOD_TAUNT,
        ..Default::default()
    };
    assert!(
        b7_apply_fix_390(&mut map, p0, creature, &spell),
        "combined spell keeps effects_ok true"
    );
    assert!(
        !b7_packets_to(&map.drain_events(), p0, opcode_id::SMSG_CAST_RESULT).is_empty(),
        "dont-report still reports"
    );
    assert!(
        map.aura_holders(creature)
            .iter()
            .any(|h| h.spell_id == spell.id),
        "U2-YES: the aura holder lands after the dont-report return"
    );
    assert_eq!(
        map.ai
            .get(&creature)
            .and_then(|ai| ai.threat.current_victim()),
        Some(p1),
        "victim still unswitched"
    );
}

/// JEF-390 taunt-aura apply: `HandleModTaunt` (`SpellAuras.cpp:3829`) routes
/// through `TauntApply`, raising the taunter's threat to the live victim's
/// level via temp threat. RED pre-fix: temp stays 0 (P0 threat stays 40).
#[test]
fn probe_390_taunt_aura_raises_temp() {
    let (mut map, creature, p0, p1) = b7_threat_setup(3902);
    b7_prime_p1_top(&mut map, creature, p0, p1);
    let spell = b7_taunt_aura_spell();
    map.apply_spell_aura(
        p0,
        &spell,
        creature,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    let threat = map
        .ai
        .get(&creature)
        .and_then(|ai| {
            ai.threat
                .find_reference(p0)
                .map(|r| (r.threat(), r.temp_modifier()))
        })
        .expect("P0 reference");
    assert_eq!(
        threat,
        (140.0, 100.0),
        "taunt aura must raise P0 to the live victim's level via 100 temp; \
         RED pre-fix: (40, 0)"
    );
}

/// JEF-390 taunt-aura fade: `TauntFadeOut` (`Unit.cpp:7576`) subtracts
/// exactly the temp, so intervening damage threat survives the fade. RED
/// pre-fix: no temp ever raised, so the fade delta is 0 (mid-taunt P0 sits
/// at 40, not 140).
#[test]
fn probe_390_taunt_fade_restores() {
    let (mut map, creature, p0, p1) = b7_threat_setup(3903);
    b7_prime_p1_top(&mut map, creature, p0, p1);
    let spell = b7_taunt_aura_spell();
    map.apply_spell_aura(
        p0,
        &spell,
        creature,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    let threat_of = |map: &Map, target: ObjectGuid| {
        map.ai
            .get(&creature)
            .and_then(|ai| {
                ai.threat
                    .find_reference(target)
                    .map(|r| (r.threat(), r.temp_modifier()))
            })
            .expect("threat reference")
    };
    // Mid-taunt pin (probe 2's claim, restated: fade math needs temp live).
    assert_eq!(
        threat_of(&map, p0),
        (140.0, 100.0),
        "mid-taunt P0 must sit at 140 via 100 temp; RED pre-fix: (40, 0)"
    );
    // Intervening damage: white 1:1 threat on the post-absorb amount (no
    // armor or avoidance on this path); de-escalated under half health so
    // the probe can never kill.
    let hp = map.unit_value_u32(creature, offsets::UNIT_FIELD_HEALTH);
    let dmg = (hp - 1).min(30);
    map.deal_damage(p0, creature, dmg, false);
    assert!(
        map.unit_is_alive(creature),
        "probe damage must be non-lethal"
    );
    #[allow(clippy::cast_precision_loss)]
    let dmg_f = dmg as f32;
    let (during, _) = threat_of(&map, p0);
    assert_eq!(
        during,
        140.0 + dmg_f,
        "damage must stack atop the taunted level; RED pre-fix: 40 + dmg"
    );
    map.remove_auras_due_to_spell(creature, spell.id);
    let (after, temp) = threat_of(&map, p0);
    assert_eq!(temp, 0.0, "fade must clear the temp modifier");
    assert_eq!(
        after,
        40.0 + dmg_f,
        "fade must land on base + intervening damage"
    );
    assert_eq!(
        during - after,
        100.0,
        "fade must subtract exactly the raised temp; RED pre-fix: delta 0"
    );
}

/// JEF-390 arm B/C edge, full recompute value (JEF-532
/// refresh fix): re-applying the same taunt spell refreshes
/// in place through the unapply/reapply funnels — one
/// holder, melee untouched, and the FULL temp value. C++
/// `Aura::Refresh` unapplies and reapplies Real
/// (`SpellAuras.cpp:344-350`), so an oracle refresh runs
/// the fade (temp cleared) and the reapply then early-outs
/// on the still-taunter melee (`Unit.cpp:7556-59`) — net
/// temp zero on the unchanged base. The BC commit pinned
/// only no-refire (never increases); this leg now pins the
/// recomputed value exactly.
#[test]
fn fix_390_taunt_refresh_no_refire() {
    let (mut map, creature, p0, p1) = b7_threat_setup(3916);
    b7_prime_p1_top(&mut map, creature, p0, p1);
    let spell = b7_taunt_aura_spell();
    map.apply_spell_aura(
        p0,
        &spell,
        creature,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    let threat_of = |map: &Map, target: ObjectGuid| {
        map.ai
            .get(&creature)
            .and_then(|ai| {
                ai.threat
                    .find_reference(target)
                    .map(|r| (r.threat(), r.temp_modifier()))
            })
            .expect("threat reference")
    };
    assert_eq!(threat_of(&map, p0), (140.0, 100.0), "precondition: raised");
    map.apply_spell_aura(
        p0,
        &spell,
        creature,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    assert_eq!(
        map.aura_holders(creature).len(),
        1,
        "refresh must not stack a second holder"
    );
    let (threat, temp) = threat_of(&map, p0);
    assert_eq!(
        (threat, temp),
        (40.0, 0.0),
        "refresh must recompute through the funnels (fade clears temp, \
         reapply early-outs on still-taunter melee): got ({threat}, {temp})"
    );
    assert_eq!(
        map.current_victim(creature),
        Some(p0),
        "refresh must not move melee"
    );
}

/// JEF-390 arm B/C edge: victim death strips the taunt
/// holder through the removal funnel with the table
/// already gone (`kill_unit` drops the AI entry before
/// `remove_all_auras`, damage.rs:2062-73) — the fade arm
/// runs into the dead gate and no-ops instead of
/// crashing (C++ runs `RemoveTauntCaster`, then the
/// `!IsAlive` gate blocks `TauntFadeOut`,
/// `SpellAuras.cpp:3837-43`).
#[test]
fn fix_390_taunt_death_funnel_strips() {
    let (mut map, creature, p0, p1) = b7_threat_setup(3917);
    b7_prime_p1_top(&mut map, creature, p0, p1);
    let spell = b7_taunt_aura_spell();
    map.apply_spell_aura(
        p0,
        &spell,
        creature,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    assert_eq!(
        map.aura_holders(creature).len(),
        1,
        "precondition: taunt holder installed"
    );
    map.kill_unit(creature, Some(p1));
    assert!(
        map.aura_holders(creature).is_empty(),
        "death must strip the taunt holder through the funnel"
    );
    assert!(
        !map.ai.contains_key(&creature),
        "death must drop the threat table"
    );
}

/// JEF-390 arm B/C edge: a non-taunt aura passes through
/// both funnels without touching threat or melee — the
/// arms key on `MOD_TAUNT` only.
#[test]
fn fix_390_taunt_nontaunt_untouched() {
    let (mut map, creature, p0, p1) = b7_threat_setup(3918);
    b7_prime_p1_top(&mut map, creature, p0, p1);
    let mut spell = SpellEntry {
        id: 70_017,
        ..Default::default()
    };
    spell.effects[0] = SpellEffectData {
        effect: effect::APPLY_AURA,
        apply_aura_name: mangos_spells::defines::aura::DUMMY,
        ..Default::default()
    };
    let threat_of = |map: &Map, target: ObjectGuid| {
        map.ai
            .get(&creature)
            .and_then(|ai| {
                ai.threat
                    .find_reference(target)
                    .map(|r| (r.threat(), r.temp_modifier()))
            })
            .expect("threat reference")
    };
    map.apply_spell_aura(
        p0,
        &spell,
        creature,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    assert_eq!(
        map.aura_holders(creature).len(),
        1,
        "precondition: dummy holder installed"
    );
    assert_eq!(threat_of(&map, p0), (40.0, 0.0), "add must not raise");
    assert_eq!(threat_of(&map, p1), (140.0, 0.0), "add must not move P1");
    assert_eq!(
        map.current_victim(creature),
        None,
        "add must not switch melee"
    );
    map.remove_auras_due_to_spell(creature, spell.id);
    assert!(
        map.aura_holders(creature).is_empty(),
        "precondition: dummy holder removed"
    );
    assert_eq!(threat_of(&map, p0), (40.0, 0.0), "remove must not move");
    assert_eq!(
        map.current_victim(creature),
        None,
        "remove must not switch melee"
    );
}

/// JEF-390 arm C edge: the apply half `AttackStart`s the
/// taunter — melee switches even though the threat-list
/// current victim still reads P1 until reselection.
#[test]
fn fix_390_taunt_apply_switches_melee() {
    let (mut map, creature, p0, p1) = b7_threat_setup(3919);
    b7_prime_p1_top(&mut map, creature, p0, p1);
    assert_eq!(
        map.current_victim(creature),
        None,
        "precondition: no melee victim"
    );
    let spell = b7_taunt_aura_spell();
    map.apply_spell_aura(
        p0,
        &spell,
        creature,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    assert_eq!(
        map.current_victim(creature),
        Some(p0),
        "apply must AttackStart the taunter"
    );
}

/// JEF-390 arm C edge: a held fear blocks the
/// facing/combat/attack switch but NOT the temp raise —
/// the raise runs outside the fear gate
/// (`Unit.cpp:7562-69` vs `:7571`).
#[test]
fn fix_390_taunt_apply_fear_blocks_switch() {
    let (mut map, creature, p0, p1) = b7_threat_setup(3920);
    b7_prime_p1_top(&mut map, creature, p0, p1);
    let mut fear = SpellEntry {
        id: 70_016,
        ..Default::default()
    };
    fear.effects[0] = SpellEffectData {
        effect: effect::APPLY_AURA,
        apply_aura_name: mangos_spells::defines::aura::MOD_FEAR,
        ..Default::default()
    };
    map.apply_spell_aura(
        p1,
        &fear,
        creature,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    assert_eq!(
        map.aura_holders(creature).len(),
        1,
        "precondition: fear holder installed"
    );
    let spell = b7_taunt_aura_spell();
    map.apply_spell_aura(
        p0,
        &spell,
        creature,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    assert_eq!(
        map.current_victim(creature),
        None,
        "fear must block the melee switch"
    );
    let (threat, temp) = map
        .ai
        .get(&creature)
        .and_then(|ai| {
            ai.threat
                .find_reference(p0)
                .map(|r| (r.threat(), r.temp_modifier()))
        })
        .expect("P0 reference");
    assert_eq!(
        (threat, temp),
        (140.0, 100.0),
        "fear must not block the temp raise"
    );
}

/// JEF-390 arm C edge: a taunter already on melee takes
/// the apply early-out (`Unit.cpp:7556-59`) — the holder
/// still lands (the arm runs post-push) but no temp is
/// raised.
#[test]
fn fix_390_taunt_apply_already_on_noop() {
    let (mut map, creature, p0, p1) = b7_threat_setup(3921);
    b7_prime_p1_top(&mut map, creature, p0, p1);
    map.unit_base_mut(creature)
        .expect("creature base")
        .melee_victim = Some(p0);
    let spell = b7_taunt_aura_spell();
    map.apply_spell_aura(
        p0,
        &spell,
        creature,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    assert_eq!(
        map.aura_holders(creature).len(),
        1,
        "holder still lands past the early-out"
    );
    let (threat, temp) = map
        .ai
        .get(&creature)
        .and_then(|ai| {
            ai.threat
                .find_reference(p0)
                .map(|r| (r.threat(), r.temp_modifier()))
        })
        .expect("P0 reference");
    assert_eq!(
        (threat, temp),
        (40.0, 0.0),
        "already-on-taunter apply must not raise"
    );
}

/// JEF-390 arm C edge: the fade melee gate
/// (`Unit.cpp:7586-89`) — melee moved off the taunter
/// before the fade keeps the raised temp.
#[test]
fn fix_390_taunt_fade_melee_gate() {
    let (mut map, creature, p0, p1) = b7_threat_setup(3922);
    b7_prime_p1_top(&mut map, creature, p0, p1);
    let spell = b7_taunt_aura_spell();
    map.apply_spell_aura(
        p0,
        &spell,
        creature,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    map.attack_stop(creature);
    assert_eq!(
        map.current_victim(creature),
        None,
        "precondition: melee moved off"
    );
    map.remove_auras_due_to_spell(creature, spell.id);
    assert!(
        map.aura_holders(creature).is_empty(),
        "precondition: taunt holder removed"
    );
    let (threat, temp) = map
        .ai
        .get(&creature)
        .and_then(|ai| {
            ai.threat
                .find_reference(p0)
                .map(|r| (r.threat(), r.temp_modifier()))
        })
        .expect("P0 reference");
    assert_eq!(
        (threat, temp),
        (140.0, 100.0),
        "off-melee fade must keep the raised temp"
    );
}

/// JEF-390 ARM D (GM): a GM-player taunter's aura apply returns before any
/// temp or melee effect (`Unit.cpp:7550`) — P0 stays (`40`, `0`) with melee
/// unmoved. The live-apply BC probe is the control (same funnel raises).
#[test]
fn fix_390_taunt_gm_apply_noop() {
    let (mut map, creature, p0, p1) = b7_threat_setup(3918);
    b7_prime_p1_top(&mut map, creature, p0, p1);
    if let Some(entry) = map.players.get_mut(&p0) {
        entry.player.extra_flags |= 0x1;
    }
    let spell = b7_taunt_aura_spell();
    map.apply_spell_aura(
        p0,
        &spell,
        creature,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    let (threat, temp) = map
        .ai
        .get(&creature)
        .and_then(|ai| {
            ai.threat
                .find_reference(p0)
                .map(|r| (r.threat(), r.temp_modifier()))
        })
        .expect("P0 reference");
    assert_eq!((threat, temp), (40.0, 0.0), "GM apply must raise nothing");
    assert_eq!(
        map.current_victim(creature),
        None,
        "GM apply must not move melee"
    );
}

/// JEF-390 ARM D (GM): fading a GM-player taunter's aura no-ops
/// (`Unit.cpp:7580`) — the raised temp is kept and melee stays. The
/// live-fade BC probe is the control (same funnel clears).
#[test]
fn fix_390_taunt_gm_fade_noop() {
    let (mut map, creature, p0, p1) = b7_threat_setup(3919);
    b7_prime_p1_top(&mut map, creature, p0, p1);
    let spell = b7_taunt_aura_spell();
    map.apply_spell_aura(
        p0,
        &spell,
        creature,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    assert_eq!(
        map.current_victim(creature),
        Some(p0),
        "precondition: live apply switches melee"
    );
    if let Some(entry) = map.players.get_mut(&p0) {
        entry.player.extra_flags |= 0x1;
    }
    map.remove_auras_due_to_spell(creature, spell.id);
    let (threat, temp) = map
        .ai
        .get(&creature)
        .and_then(|ai| {
            ai.threat
                .find_reference(p0)
                .map(|r| (r.threat(), r.temp_modifier()))
        })
        .expect("P0 reference");
    assert_eq!((threat, temp), (140.0, 100.0), "GM fade must clear nothing");
    assert_eq!(
        map.current_victim(creature),
        Some(p0),
        "GM fade must leave melee on the taunter"
    );
}

/// JEF-390 taunt-first live selection: `SelectHostileTarget`
/// (`Unit.cpp:7647`) consults `GetTauntTarget` before the threat list, so
/// the taunter wins even at lower threat. P1 sits strictly above the 130%
/// far boundary (140 > 1.3 * 100), so without the head the live selection
/// keeps P1. RED pre-fix: picks P1 (taunt ignored).
#[test]
fn probe_390_live_select_prefers_taunter() {
    let (mut map, creature, p0, p1) = b7_threat_setup(3904);
    map.add_threat(creature, p0, 100.0);
    map.add_threat(creature, p1, 140.0);
    assert_eq!(
        map.get_hostile_target(creature),
        Some(p1),
        "precondition: P1 top"
    );
    let spell = b7_taunt_aura_spell();
    map.apply_spell_aura(
        p0,
        &spell,
        creature,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    assert_eq!(
        map.get_hostile_target(creature),
        Some(p0),
        "live selection must prefer the taunt holder over higher threat; \
         RED pre-fix: picks P1"
    );
}

/// JEF-390 ARM D: a dead taunt holder's caster never wins the head — the
/// alive arm of `unit_targetable_by` skips it and selection falls through
/// to threat (P1@140 over P0@100). The holder persists after the caster's
/// death (death strips the victim's own auras, not auras it cast).
#[test]
fn fix_390_select_dead_taunter_skipped() {
    let (mut map, creature, p0, p1) = b7_threat_setup(3911);
    map.add_threat(creature, p0, 100.0);
    map.add_threat(creature, p1, 140.0);
    let spell = b7_taunt_aura_spell();
    map.apply_spell_aura(
        p0,
        &spell,
        creature,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    map.kill_unit(p0, None);
    assert!(
        map.aura_holders(creature)
            .iter()
            .any(|h| h.spell_id == spell.id),
        "precondition: holder survives caster death"
    );
    assert_eq!(
        map.get_hostile_target(creature),
        Some(p1),
        "dead taunter must be skipped, falling through to P1"
    );
}

/// JEF-390 ARM D: a dead taunter must not resurrect targeting — with the
/// only threat row purged by the kill, the surviving holder selects none.
#[test]
fn fix_390_select_dead_taunter_no_resurrect() {
    let (mut map, creature, p0, _p1) = b7_threat_setup(3912);
    map.add_threat(creature, p0, 100.0);
    assert_eq!(
        map.get_hostile_target(creature),
        Some(p0),
        "precondition: P0 selects alone"
    );
    let spell = b7_taunt_aura_spell();
    map.apply_spell_aura(
        p0,
        &spell,
        creature,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    map.kill_unit(p0, None);
    assert!(
        map.aura_holders(creature)
            .iter()
            .any(|h| h.spell_id == spell.id),
        "precondition: holder survives caster death"
    );
    assert_eq!(
        map.get_hostile_target(creature),
        None,
        "dead taunter must not resurrect targeting on an empty table"
    );
}

/// JEF-390 ARM D: an untargetable taunter is skipped like a dead one.
/// `UNIT_FLAG_NOT_SELECTABLE` (`0x0200_0000`) bars, clearing restores.
#[test]
fn fix_390_select_untargetable_skipped() {
    let (mut map, creature, p0, p1) = b7_threat_setup(3913);
    map.add_threat(creature, p0, 100.0);
    map.add_threat(creature, p1, 140.0);
    let spell = b7_taunt_aura_spell();
    map.apply_spell_aura(
        p0,
        &spell,
        creature,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    assert_eq!(
        map.get_hostile_target(creature),
        Some(p0),
        "precondition: live taunter wins"
    );
    map.object_set_field(p0, u32::from(offsets::UNIT_FIELD_FLAGS), 0x0200_0000);
    assert_eq!(
        map.get_hostile_target(creature),
        Some(p1),
        "unselectable taunter must be skipped, falling through to P1"
    );
    map.object_set_field(p0, u32::from(offsets::UNIT_FIELD_FLAGS), 0);
    assert_eq!(
        map.get_hostile_target(creature),
        Some(p0),
        "control: clearing the flag restores the taunter"
    );
}

/// JEF-390 ARM D: without any taunt holder selection is unchanged — P1@140
/// over P0@100, remembered as the live victim.
#[test]
fn fix_390_select_no_taunt_unchanged() {
    let (mut map, creature, p0, p1) = b7_threat_setup(3914);
    map.add_threat(creature, p0, 100.0);
    map.add_threat(creature, p1, 140.0);
    assert_eq!(
        map.get_hostile_target(creature),
        Some(p1),
        "holder-less selection must still pick top threat"
    );
    assert_eq!(
        map.ai
            .get(&creature)
            .and_then(|ai| ai.threat.current_victim()),
        Some(p1),
        "holder-less selection must still remember the victim"
    );
}

/// JEF-390 ARM D: a GM taunter skips via the existing GM screen
/// (`player_is_game_master`; `PLAYER_EXTRA_GM_ON` is 0x1). Clearing the
/// bit restores the taunter, proving the GM arm specifically.
#[test]
fn fix_390_select_gm_skipped() {
    let (mut map, creature, p0, p1) = b7_threat_setup(3915);
    map.add_threat(creature, p0, 100.0);
    map.add_threat(creature, p1, 140.0);
    let spell = b7_taunt_aura_spell();
    map.apply_spell_aura(
        p0,
        &spell,
        creature,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    if let Some(entry) = map.players.get_mut(&p0) {
        entry.player.extra_flags |= 0x1;
    }
    assert_eq!(
        map.get_hostile_target(creature),
        Some(p1),
        "GM taunter must be skipped, falling through to P1"
    );
    if let Some(entry) = map.players.get_mut(&p0) {
        entry.player.extra_flags &= !0x1;
    }
    assert_eq!(
        map.get_hostile_target(creature),
        Some(p0),
        "control: clearing the GM bit restores the taunter"
    );
}

/// JEF-390 ARM D: with two live taunt holders the newest caster wins even
/// at lower threat (P1@100 over top-threat P0@140). Distinct spell ids so
/// the second apply stacks a holder instead of refreshing.
#[test]
fn fix_390_select_newest_wins() {
    let (mut map, creature, p0, p1) = b7_threat_setup(3916);
    map.add_threat(creature, p0, 140.0);
    map.add_threat(creature, p1, 100.0);
    let spell0 = b7_taunt_aura_spell();
    let mut spell1 = b7_taunt_aura_spell();
    spell1.id = 70_012;
    map.apply_spell_aura(
        p0,
        &spell0,
        creature,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    map.apply_spell_aura(
        p1,
        &spell1,
        creature,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    assert_eq!(
        map.taunt_aura_casters(creature),
        vec![p1, p0],
        "precondition: two holders, newest first"
    );
    assert_eq!(
        map.get_hostile_target(creature),
        Some(p1),
        "newest live taunter must win over top threat"
    );
}

/// JEF-390 ARM D: the combat loop's inlined selection runs the head too —
/// a tick with melee moved off reselects the taunter (threat rules alone
/// would keep P1: P0 sits at or below the remembered 200).
#[test]
fn fix_390_select_live_loop_prefers_taunter() {
    let (mut map, creature, p0, p1) = b7_threat_setup(3917);
    map.enter_combat(creature, p1);
    map.add_threat(creature, p0, 100.0);
    map.add_threat(creature, p1, 200.0);
    assert_eq!(
        map.get_hostile_target(creature),
        Some(p1),
        "precondition: P1 is the remembered victim"
    );
    let spell = b7_taunt_aura_spell();
    map.apply_spell_aura(
        p0,
        &spell,
        creature,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    map.attack_stop(creature);
    assert_eq!(
        map.current_victim(creature),
        None,
        "precondition: melee moved off"
    );
    map.update_ai(1000);
    assert_eq!(
        map.current_victim(creature),
        Some(p0),
        "live loop must reselect the taunter on the next tick"
    );
}

/// Evade-suppression scenario: creature C in combat whose only threat row is
/// a second creature D (same-kind invalidity, EXC-THR-12, so live selection
/// yields none). With `holder`, a `MOD_TAUNT` aura from a then-killed P0 sits
/// on C. Drives one AI tick; reports (`in_combat`, `table_kept`).
fn b7_evade_after_tick(holder: bool) -> (bool, bool) {
    let (mut map, creature, p0, _p1) = b7_threat_setup(3905);
    let d = map
        .summon_creature(BASIC_ENTRY, Position::new(1.0, 0.0, 0.0, 0.0), p0, 0, 0)
        .expect("summon b7 second creature");
    map.enter_combat(creature, d);
    map.add_threat(creature, d, 100.0);
    assert_eq!(
        map.get_hostile_target(creature),
        None,
        "precondition: same-kind row selects none"
    );
    if holder {
        let spell = b7_taunt_aura_spell();
        map.apply_spell_aura(
            p0,
            &spell,
            creature,
            None,
            [None, None, None],
            false,
            false,
            [false; 3],
        );
        assert!(
            map.aura_holders(creature)
                .iter()
                .any(|h| h.spell_id == spell.id),
            "precondition: taunt holder installed"
        );
        // The taunter dies: the holder persists (death strips the victim's
        // own auras, not auras it cast), while taunt-first selection skips
        // the dead caster — isolating the evade arm from the selection arm.
        map.kill_unit(p0, None);
        assert!(
            map.aura_holders(creature)
                .iter()
                .any(|h| h.spell_id == spell.id),
            "precondition: holder survives caster death"
        );
    }
    map.update_ai(1000);
    let ai = map.ai.get(&creature).expect("creature ai");
    (ai.in_combat, ai.threat.find_reference(d).is_some())
}

/// JEF-390 evade suppression: the `SelectHostileTarget` tail
/// (`Unit.cpp:7692`) refuses evade while a `MOD_TAUNT` aura is held, even on
/// none-selection. RED pre-fix: evades (combat dropped, table wiped). The
/// holder-less control in the same test must still evade.
#[test]
fn probe_390_taunt_suppresses_evade() {
    let (in_combat, kept) = b7_evade_after_tick(true);
    assert!(
        in_combat,
        "taunt holder must suppress evade (stay in combat); RED pre-fix: evades"
    );
    assert!(
        kept,
        "taunt holder must suppress evade (table kept); RED pre-fix: wiped"
    );
    let (control_combat, control_kept) = b7_evade_after_tick(false);
    assert!(
        !control_combat,
        "control: holder-less none-selection must still evade"
    );
    assert!(
        !control_kept,
        "control: holder-less evade must wipe the table"
    );
}

/// JEF-390 arm E edge: in combat with an empty table and no auras,
/// a none-selection still evades (the gate is taunt presence, not
/// none-selection itself).
#[test]
fn fix_390_evade_untaunted_empty_table_still_evades() {
    let (mut map, creature, _p0, _p1) = b7_threat_setup(3911);
    map.ensure_ai(creature);
    map.ai.get_mut(&creature).expect("creature ai").in_combat = true;
    assert_eq!(
        map.get_hostile_target(creature),
        None,
        "precondition: empty table selects none"
    );
    map.update_ai(1000);
    let ai = map.ai.get(&creature).expect("creature ai");
    assert!(!ai.in_combat, "untaunted none must drop combat");
    assert!(ai.evading, "untaunted none must evade");
}

/// JEF-390 arm E edge: the gate lives at the none-arm only — a
/// direct (scripted/wipe) `enter_evade_mode` on a taunt-held
/// creature still evades.
#[test]
fn fix_390_evade_scripted_evade_unaffected() {
    let (mut map, creature, p0, _p1) = b7_threat_setup(3912);
    let d = map
        .summon_creature(BASIC_ENTRY, Position::new(1.0, 0.0, 0.0, 0.0), p0, 0, 0)
        .expect("summon second creature");
    map.enter_combat(creature, d);
    map.add_threat(creature, d, 100.0);
    let spell = b7_taunt_aura_spell();
    map.apply_spell_aura(
        p0,
        &spell,
        creature,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    assert!(
        map.aura_holders(creature)
            .iter()
            .any(|h| h.spell_id == spell.id),
        "precondition: taunt holder installed"
    );
    map.enter_evade_mode(creature);
    let ai = map.ai.get(&creature).expect("creature ai");
    assert!(
        !ai.in_combat,
        "scripted evade must drop combat even when taunted"
    );
    assert!(ai.evading, "scripted evade must evade even when taunted");
    assert!(
        ai.threat.find_reference(d).is_none(),
        "scripted evade must wipe the table even when taunted"
    );
}

/// JEF-390 arm E edge: a non-taunt aura does NOT suppress evade —
/// the presence check is taunt-specific (fabricated `MOD_THREAT`
/// holder, no dispatch side effects).
#[test]
fn fix_390_evade_other_aura_still_evades() {
    let (mut map, creature, p0, _p1) = b7_threat_setup(3913);
    let d = map
        .summon_creature(BASIC_ENTRY, Position::new(1.0, 0.0, 0.0, 0.0), p0, 0, 0)
        .expect("summon second creature");
    map.enter_combat(creature, d);
    map.add_threat(creature, d, 100.0);
    let fabricated = fabricated_holder(
        70_012,
        p0,
        &[LiveEff {
            aura_type: mangos_spells::defines::aura::MOD_THREAT,
            misc: 0,
            amount: 0,
        }],
    );
    map.unit_base_mut(creature)
        .expect("creature base")
        .auras
        .push(fabricated);
    assert_eq!(
        map.get_hostile_target(creature),
        None,
        "precondition: same-kind row selects none"
    );
    map.update_ai(1000);
    let ai = map.ai.get(&creature).expect("creature ai");
    assert!(!ai.in_combat, "non-taunt holder must not suppress evade");
    assert!(ai.evading, "non-taunt holder must still evade");
}
