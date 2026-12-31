//! Differential trace test: Lean gating goldens vs the real cast gate.
//!
//! Lean pilot gating seam, slice JEF-403. The Lean oracle
//! (`lean/AzerothSpec/GateGen.lean`, driven as `lake exe oracle
//! gate`) emits one JSON object per line pinning a scripted cast
//! attempt to the model's verdict (`allow` = `started`,
//! `deny:NN`, `unknown`); this test installs every step's full
//! input state on a real `Map`, calls the real [`Map::cast_spell`],
//! and diffs the exact [`CastOutcome`]. The checked-in copy lives
//! at `lean/goldens/gate.jsonl`.
//!
//! No production code is touched: this file (plus its one
//! `#[cfg(test)]` `mod` line) is the whole Rust side, and the oracle
//! is driven exe-over-pipes/JSON only (no `@[extern]` FFI anywhere
//! on this path). The test lives in-crate (not in `tests/`) because
//! the gate inputs under test (cooldowns, GCD, known spells, combo,
//! pets, corpses, BG state) are `pub(crate)` with no public getters
//! by design.
//!
//! Replay rules, per step:
//!
//! * The golden `in` block is the setup script: `now_ms`, the
//!   caster record (alive, flags, known spells, slot, GCD, form,
//!   pools, class, combo, reactive, items), the victim record
//!   (position, alive, level, health, flags, states, melee victim,
//!   casting, auras, ownership, type), the cooldown store (cleared,
//!   then the input rows), the pet/corpse/destination points, the
//!   loot/tap/skill states, the AV BG state, and the holder installs.
//!   Every step is installed fresh, so allow-steps' execution
//!   effects (GCD arm, cooldown adds, power/reagent takes, applied
//!   auras) never leak into the next step.
//! * Guids are symbolic: the golden `Nat` ids map to fixture guids
//!   (`sym_to_guid`) before installing and map back when
//!   cross-checking, so only equality (never the value) drives a
//!   verdict. Bodies: two players plus six creatures (humanoid,
//!   beast, undead, critter, immune-mask, shredder-entry).
//! * Extraction inputs are cross-checked live, never trusted:
//!   installed spell rows field-for-field plus the computed
//!   projections (`is_positive_spell`/`is_positive_effect`,
//!   `range_min > 0`, `talent_spell_cost`), facing/arc via the real
//!   `is_facing_target`/`has_in_arc`, range predicates recomputed
//!   from live positions + `range_max`/`range_min` +
//!   `bounding_radius_of`, LOS votes via the real
//!   `is_in_line_of_sight` on the replicated ray, immunity votes
//!   via `is_immune_to_spell`/`is_immune_to_damage`, the chain vote
//!   via `chain_rank_compare`, the script verdict via a direct
//!   `spell_script_on_check_cast` call, and script-row presence via
//!   the store read. A mismatch fails the step as fixture drift.
//! * Geometry comes from the golden stance (integer coords; the
//!   caster stands at (0,0,10), the (20,0,10) wall spot is an
//!   ordinary point behind the installed static wall, copied from
//!   `cast_los_tests`). Orientations face +x or -x only, with wide
//!   margins from the arc boundary.
//! * The verdict diffs exactly (`Started` vs `Failed(code)` vs
//!   `UnknownSpell`). Failure packets are decoded too: a deny
//!   must emit exactly one `SMSG_CAST_RESULT` carrying the
//!   requested id, status 2, and the problem byte (the golden
//!   code, except passive rows send 23, on-event gate denies
//!   carry 23 with no tail (EXC-GATE-7 CLOSED — the
//!   `NOT_READY + COOLDOWN_ON_EVENT` `u32` arm survives only
//!   for non-gate 60s, none staged), and `ex2 0x80` rows
//!   collapse to the OK shape; the downrank id pin) — triggered
//!   denies included (EXC-GAT-29 CLOSED). Triggered allows and
//!   unknown spells emit none.
//!
//! Named divergence pins (one exact predicate each, hit lists
//! asserted non-empty at the end; the Lean model matches the Rust
//! side of every EXC, so these pin behavior, not divergence):
//! EXC-GAT-1 CLOSED (triggered control-flag skip), -2 (dead
//! before GCD), -3 CLOSED (cooldown before control), -4 (power
//! before targets), -5
//! (triggered combo deny), -6 (reactive deadline strict), -7
//! (live 20% pass with no aura), -8 (behind before targets), -9
//! (triggered dead pass), -10 (unknown code 145), -11 CLOSED
//! (in-block LOWLEVEL miss), -12 (slot occupancy), -13 (passive GCD deny),
//! -14 (rank-0 per-level cost), -15 (health `<` boundary), -16
//! (reagent arm), -17 (dead victim), -18 (missing unit 9), -19
//! (damage-immunity OR), -20 (hostile xor), -21 (bounce
//! fires triggered too), -22 (range predicate), -23
//! (combat-range generic max), -24 (no dest min), -25 (added
//! range arms), -26 (insignia dead
//! start), -27 (no-pet 76; the charm fallback has no Rust runtime
//! to arrange), -28 CLOSED (AV code 99, triggered/by-aura
//! skips), -29 CLOSED (triggered
//! failures send), -30/31/32 (no hidden arms on all-clean start), -33
//! (single check), -34 (single-mode collapse), EXC-GATE-7 CLOSED
//! (JEF-559: on-event gate denies carry 23; by-aura GCD-only
//! denies stay 60 — the GCD half has no by-aura term),
//! EXC-GATE-11 (creature gated).
//!
//! Layout: `AZEROTH_GOLDENS` overrides the golden file (default:
//! `lean/goldens/gate.jsonl` beside the workspace root, located via
//! `CARGO_MANIFEST_DIR`). When the oracle binary is present
//! (`AZEROTH_ORACLE_BIN`, default
//! `lean/.lake/build/bin/oracle`) the test additionally re-emits
//! fresh traces over pipes and requires byte-identical output
//! (emitter stability); otherwise that leg is skipped with a warning
//! unless `AZEROTH_ORACLE_REQUIRED=1`, in which case absence fails.
//! `AZEROTH_GATE_TRACE` restricts replay to one trace (iteration
//! aid; the step-count assert is skipped while set).

// Golden-JSON plumbing across a 3000-line install/replay/diff
// harness: small-int/float casts mirror the JSON number model,
// echo structs carry one bool per golden flag, and the long
// install/dispatch functions read top to bottom per trace.
#![allow(clippy::cast_possible_wrap)]
#![allow(clippy::cast_precision_loss)]
#![allow(clippy::excessive_precision)]
#![allow(clippy::if_not_else)]
#![allow(clippy::items_after_statements)]
#![allow(clippy::manual_let_else)]
#![allow(clippy::match_same_arms)]
#![allow(clippy::redundant_closure_for_method_calls)]
#![allow(clippy::single_match_else)]
#![allow(clippy::struct_excessive_bools)]
#![allow(clippy::too_many_lines)]

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use mangos_db::character_load::{
    CharacterLoad, CharacterRow, InventoryRow, ItemInstanceRow, SkillRow, SpellRow,
};
use mangos_entities::aura::{AuraEffectState, AuraHolder};
use mangos_entities::corpse::{Corpse, CorpseAppearance, CorpseType};
use mangos_entities::gameobject::GameObject;
use mangos_entities::player::{MaterializeInputs, Player, RestRates};
use mangos_entities::unit::{DeathState, UNIT_STATE_CAN_NOT_REACT_OR_LOST_CONTROL};
use mangos_guid::ObjectGuid;
use mangos_movement::movement_info::Position;
use mangos_protocol::opcode_table::opcode_id as op;
use mangos_protocol::update_field_table::offsets;
use mangos_spells::defines::{aura as aura_type, effect, power, spellmod};
use mangos_spells::entry::{RangeEntry, SpellChainNode, SpellEffectData, SpellEntry};
use mangos_world_data::creature_template::{
    CREATURE_TYPE_BEAST, CREATURE_TYPE_CRITTER, CREATURE_TYPE_HUMANOID, CREATURE_TYPE_UNDEAD,
    CreatureInfo, CreatureTemplates,
};
use mangos_world_data::gameobject_template::{
    GameObjectInfo, GameObjectTemplates, TYPE_SPELL_FOCUS,
};
use mangos_world_data::item_prototype::{ItemPrototype, ItemSpell, MAX_ITEM_PROTO_SPELLS};
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons};
use mangos_world_data::spawns::{GameObjectSpawn, WorldLocation};

use crate::WorldRng;
use crate::loot::{LootState, LootTap};
use crate::map::{Map, MapConfig};
use crate::spells::{CastItemCtx, CastOptions, CastOutcome, CastTarget};
use crate::stores::WorldStores;
use crate::vmaps::INTERNAL_MID;

/// Expected golden-step count. Bump together with the generator.
const EXPECTED_STEPS: u32 = 275;

/// Symbolic guids (mirrored from `GateGen.lean`).
const SYM_P1: u32 = 11;
const SYM_P2: u32 = 12;
const SYM_POCKETS: u32 = 28;
const SYM_HUM: u32 = 21;
const SYM_BEAST: u32 = 22;
const SYM_UND: u32 = 23;
const SYM_CRIT: u32 = 24;
const SYM_IMM: u32 = 25;
const SYM_SHRED: u32 = 26;
const SYM_CORPSE: u32 = 51;

/// Fixture creature template entries.
const T_HUM: u32 = 91701;
const T_BEAST: u32 = 91702;
const T_UND: u32 = 91703;
const T_CRIT: u32 = 91704;
const T_IMM: u32 = 91705;
const T_BEAST_POCKETS: u32 = 91706;

/// Fixture item entries (reagent, totem, item-CD row, rowless).
const I_REAGENT: u32 = 91601;
const I_TOTEM: u32 = 91602;
const I_CDROW: u32 = 91603;
const I_ROWLESS: u32 = 91604;

/// Range table rows (mirrored from `GateGen.lean`).
const RANGE_STD: u32 = 77;
const RANGE_MIN5: u32 = 78;
const RANGE_COMBAT: u32 = 2;

/// Shapeshift form rows: form 2 acts shifted (flags1 0), form 3
/// is a stance (flags1 `SHAPESHIFT_FLAG_STANCE`).
const FORM_SHIFTED: u32 = 2;
const FORM_STANCE: u32 = 3;

/// `SKILL_SKINNING` (loot.rs).
const SKILL_SKINNING: u32 = 393;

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
        other => Err(format!("{what} is not an int: {other:?}")),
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

// Step records (mirroring the golden schema field for field).

#[derive(Debug, Clone)]
struct EffectEcho {
    effect: u32,
    a: u32,
    b: u32,
    pos: bool,
}

#[derive(Debug, Clone)]
struct ReagentEcho {
    id: i32,
    count: u32,
}

#[derive(Debug, Clone)]
struct RowEcho {
    id: u32,
    cat: u32,
    attr: u32,
    ex: u32,
    ex2: u32,
    ex3: u32,
    custom: u32,
    prev: u32,
    stances: u32,
    stances_not: u32,
    aurastate: u32,
    pow: u32,
    cost: u32,
    perlvl: u32,
    base: u32,
    pct: u32,
    range: u32,
    ctype: u32,
    rec: u32,
    catrec: u32,
    startcat: u32,
    startrec: u32,
    lvl: u32,
    talent: u32,
    minpos: bool,
    pos: bool,
    effects: Vec<EffectEcho>,
    reagents: Vec<ReagentEcho>,
    totems: Vec<u32>,
}

#[derive(Debug, Clone)]
struct CasterEcho {
    guid: u32,
    isplayer: bool,
    hasplayer: bool,
    present: bool,
    alive: bool,
    flags: u32,
    knows: bool,
    slot: bool,
    gcd: u32,
    form: u32,
    formflags: i32,
    power: u32,
    maxpower: u32,
    health: u32,
    createmana: u32,
    createhealth: u32,
    modflat: i32,
    modpct: i32,
    class: u32,
    combo: u32,
    reactive: u32,
    deadline: u32,
    items: Vec<(u32, u32)>,
}

#[derive(Debug, Clone)]
struct VictimEcho {
    positioned: bool,
    alive: bool,
    isplayer: bool,
    iscreature: bool,
    level: u32,
    health: u32,
    maxhealth: u32,
    flags: u32,
    cannotreact: bool,
    melee: u32,
    casting: bool,
    inarc: bool,
    los: bool,
    aura8179: bool,
    playerowned: bool,
    ctype: u32,
    spellimmune: bool,
    damageimmune: bool,
    chainhigher: bool,
    faced: bool,
    rangeout: bool,
    tooclose: bool,
}

#[derive(Debug, Clone)]
struct ItemRowEcho {
    spell: u32,
    cd: i32,
    cat: u32,
    catcd: i32,
}

#[derive(Debug, Clone)]
struct OptsEcho {
    triggered: bool,
    byaura: bool,
    skipknown: bool,
    itementry: u32,
    itemrows: Vec<ItemRowEcho>,
    byauraspell: u32,
    byspell: u32,
}

#[derive(Debug, Clone)]
struct StoreEcho {
    caster: u32,
    key: u32,
    expiry: u32,
    item: u32,
    perm: bool,
    cat: u32,
    spell: u32,
}

#[derive(Debug, Clone)]
struct ChainEcho {
    id: u32,
    prev: u32,
    first: u32,
    rank: u32,
    req: u32,
}

#[derive(Debug, Clone)]
#[allow(dead_code)] // Batch C (loot) and D (AV) read the rest;
// `skinroll` stays unread by design (live RNG, theorems only).
struct CtxEcho {
    table: Vec<u32>,
    lookrows: Vec<RowEcho>,
    chains: Vec<ChainEcho>,
    pet: u32,
    petalive: bool,
    petlos: bool,
    corpse: bool,
    corpselos: bool,
    corpserange: bool,
    corpsedist: bool,
    destdist: bool,
    destlos: bool,
    scriptrows: bool,
    skinvictim: bool,
    skinnableby: bool,
    skinskill: u32,
    maxskill: u32,
    skinned: bool,
    looted: bool,
    skinroll: i32,
    skindist: bool,
    pickexists: bool,
    pickowned: bool,
    pickloot: u32,
    picktype: u32,
    script: i32,
    av: bool,
    avowners: Vec<u32>,
    avpets: Vec<i32>,
}

#[derive(Debug, Clone)]
struct Point3 {
    x: i32,
    y: i32,
    z: i32,
}

#[derive(Debug, Clone)]
struct Point4 {
    x: i32,
    y: i32,
    z: i32,
    o_pi: bool,
}

#[derive(Debug, Clone)]
struct StanceEcho {
    co_pi: bool,
    victim: Option<Point4>,
    dest: Option<Point3>,
    corpse: Option<Point3>,
    pet: Option<Point3>,
}

#[derive(Debug, Clone)]
struct HolderEcho {
    spell: u32,
    caster: u32,
    aura: u32,
    amount: i32,
    misc: i32,
}

#[derive(Debug, Clone)]
struct Step {
    id: u32,
    trace: String,
    idx: u32,
    now: u32,
    req_id: u32,
    eff_id: u32,
    req_row: RowEcho,
    caster_idx: u32,
    caster: CasterEcho,
    target_kind: String,
    target_unit: u32,
    target_xyz: (i32, i32, i32),
    victim: VictimEcho,
    opts: OptsEcho,
    store: Vec<StoreEcho>,
    ctx: CtxEcho,
    stance: StanceEcho,
    holdcaster: Vec<HolderEcho>,
    holdvictim: Vec<HolderEcho>,
    gate: String,
}

fn parse_effect(val: &Json) -> Result<EffectEcho, String> {
    let obj = as_obj(val, "effect")?;
    Ok(EffectEcho {
        effect: as_u32(get(obj, "e")?, "effect.e")?,
        a: as_u32(get(obj, "a")?, "effect.a")?,
        b: as_u32(get(obj, "b")?, "effect.b")?,
        pos: as_bool(get(obj, "pos")?, "effect.pos")?,
    })
}

fn parse_reagent(val: &Json) -> Result<ReagentEcho, String> {
    let obj = as_obj(val, "reagent")?;
    Ok(ReagentEcho {
        id: as_i32(get(obj, "id")?, "reagent.id")?,
        count: as_u32(get(obj, "count")?, "reagent.count")?,
    })
}

fn parse_row(val: &Json) -> Result<RowEcho, String> {
    let obj = as_obj(val, "row")?;
    let mut effects = Vec::new();
    for e in as_arr(get(obj, "effects")?, "row.effects")? {
        effects.push(parse_effect(e)?);
    }
    let mut reagents = Vec::new();
    for r in as_arr(get(obj, "reagents")?, "row.reagents")? {
        reagents.push(parse_reagent(r)?);
    }
    let mut totems = Vec::new();
    for t in as_arr(get(obj, "totems")?, "row.totems")? {
        totems.push(as_u32(t, "row.totem")?);
    }
    Ok(RowEcho {
        id: as_u32(get(obj, "id")?, "row.id")?,
        cat: as_u32(get(obj, "cat")?, "row.cat")?,
        attr: as_u32(get(obj, "attr")?, "row.attr")?,
        ex: as_u32(get(obj, "ex")?, "row.ex")?,
        ex2: as_u32(get(obj, "ex2")?, "row.ex2")?,
        ex3: as_u32(get(obj, "ex3")?, "row.ex3")?,
        custom: as_u32(get(obj, "custom")?, "row.custom")?,
        prev: as_u32(get(obj, "prev")?, "row.prev")?,
        stances: as_u32(get(obj, "stances")?, "row.stances")?,
        stances_not: as_u32(get(obj, "stancesNot")?, "row.stancesNot")?,
        aurastate: as_u32(get(obj, "aurastate")?, "row.aurastate")?,
        pow: as_u32(get(obj, "pow")?, "row.pow")?,
        cost: as_u32(get(obj, "cost")?, "row.cost")?,
        perlvl: as_u32(get(obj, "perlvl")?, "row.perlvl")?,
        base: as_u32(get(obj, "base")?, "row.base")?,
        pct: as_u32(get(obj, "pct")?, "row.pct")?,
        range: as_u32(get(obj, "range")?, "row.range")?,
        ctype: as_u32(get(obj, "ctype")?, "row.ctype")?,
        rec: as_u32(get(obj, "rec")?, "row.rec")?,
        catrec: as_u32(get(obj, "catrec")?, "row.catrec")?,
        startcat: as_u32(get(obj, "startcat")?, "row.startcat")?,
        startrec: as_u32(get(obj, "startrec")?, "row.startrec")?,
        lvl: as_u32(get(obj, "lvl")?, "row.lvl")?,
        talent: as_u32(get(obj, "talent")?, "row.talent")?,
        minpos: as_bool(get(obj, "minpos")?, "row.minpos")?,
        pos: as_bool(get(obj, "pos")?, "row.pos")?,
        effects,
        reagents,
        totems,
    })
}

fn parse_caster(val: &Json) -> Result<CasterEcho, String> {
    let obj = as_obj(val, "caster")?;
    let mut items = Vec::new();
    for it in as_arr(get(obj, "items")?, "caster.items")? {
        let o = as_obj(it, "caster.item")?;
        items.push((
            as_u32(get(o, "item")?, "caster.item.item")?,
            as_u32(get(o, "count")?, "caster.item.count")?,
        ));
    }
    Ok(CasterEcho {
        guid: as_u32(get(obj, "guid")?, "caster.guid")?,
        isplayer: as_bool(get(obj, "isplayer")?, "caster.isplayer")?,
        hasplayer: as_bool(get(obj, "hasplayer")?, "caster.hasplayer")?,
        present: as_bool(get(obj, "present")?, "caster.present")?,
        alive: as_bool(get(obj, "alive")?, "caster.alive")?,
        flags: as_u32(get(obj, "flags")?, "caster.flags")?,
        knows: as_bool(get(obj, "knows")?, "caster.knows")?,
        slot: as_bool(get(obj, "slot")?, "caster.slot")?,
        gcd: as_u32(get(obj, "gcd")?, "caster.gcd")?,
        form: as_u32(get(obj, "form")?, "caster.form")?,
        formflags: as_i32(get(obj, "formflags")?, "caster.formflags")?,
        power: as_u32(get(obj, "power")?, "caster.power")?,
        maxpower: as_u32(get(obj, "maxpower")?, "caster.maxpower")?,
        health: as_u32(get(obj, "health")?, "caster.health")?,
        createmana: as_u32(get(obj, "createmana")?, "caster.createmana")?,
        createhealth: as_u32(get(obj, "createhealth")?, "caster.createhealth")?,
        modflat: as_i32(get(obj, "modflat")?, "caster.modflat")?,
        modpct: as_i32(get(obj, "modpct")?, "caster.modpct")?,
        class: as_u32(get(obj, "class")?, "caster.class")?,
        combo: as_u32(get(obj, "combo")?, "caster.combo")?,
        reactive: as_u32(get(obj, "reactive")?, "caster.reactive")?,
        deadline: as_u32(get(obj, "deadline")?, "caster.deadline")?,
        items,
    })
}

fn parse_victim(val: &Json) -> Result<VictimEcho, String> {
    let obj = as_obj(val, "victim")?;
    Ok(VictimEcho {
        positioned: as_bool(get(obj, "positioned")?, "victim.positioned")?,
        alive: as_bool(get(obj, "alive")?, "victim.alive")?,
        isplayer: as_bool(get(obj, "isplayer")?, "victim.isplayer")?,
        iscreature: as_bool(get(obj, "iscreature")?, "victim.iscreature")?,
        level: as_u32(get(obj, "level")?, "victim.level")?,
        health: as_u32(get(obj, "health")?, "victim.health")?,
        maxhealth: as_u32(get(obj, "maxhealth")?, "victim.maxhealth")?,
        flags: as_u32(get(obj, "flags")?, "victim.flags")?,
        cannotreact: as_bool(get(obj, "cannotreact")?, "victim.cannotreact")?,
        melee: as_u32(get(obj, "melee")?, "victim.melee")?,
        casting: as_bool(get(obj, "casting")?, "victim.casting")?,
        inarc: as_bool(get(obj, "inarc")?, "victim.inarc")?,
        los: as_bool(get(obj, "los")?, "victim.los")?,
        aura8179: as_bool(get(obj, "aura8179")?, "victim.aura8179")?,
        playerowned: as_bool(get(obj, "playerowned")?, "victim.playerowned")?,
        ctype: as_u32(get(obj, "ctype")?, "victim.ctype")?,
        spellimmune: as_bool(get(obj, "spellimmune")?, "victim.spellimmune")?,
        damageimmune: as_bool(get(obj, "damageimmune")?, "victim.damageimmune")?,
        chainhigher: as_bool(get(obj, "chainhigher")?, "victim.chainhigher")?,
        faced: as_bool(get(obj, "faced")?, "victim.faced")?,
        rangeout: as_bool(get(obj, "rangeout")?, "victim.rangeout")?,
        tooclose: as_bool(get(obj, "tooclose")?, "victim.tooclose")?,
    })
}

fn parse_item_row(val: &Json) -> Result<ItemRowEcho, String> {
    let obj = as_obj(val, "itemrow")?;
    Ok(ItemRowEcho {
        spell: as_u32(get(obj, "spell")?, "itemrow.spell")?,
        cd: as_i32(get(obj, "cd")?, "itemrow.cd")?,
        cat: as_u32(get(obj, "cat")?, "itemrow.cat")?,
        catcd: as_i32(get(obj, "catcd")?, "itemrow.catcd")?,
    })
}

fn parse_opts(val: &Json) -> Result<OptsEcho, String> {
    let obj = as_obj(val, "opts")?;
    let mut itemrows = Vec::new();
    for r in as_arr(get(obj, "itemrows")?, "opts.itemrows")? {
        itemrows.push(parse_item_row(r)?);
    }
    Ok(OptsEcho {
        triggered: as_bool(get(obj, "triggered")?, "opts.triggered")?,
        byaura: as_bool(get(obj, "byaura")?, "opts.byaura")?,
        skipknown: as_bool(get(obj, "skipknown")?, "opts.skipknown")?,
        itementry: as_u32(get(obj, "itementry")?, "opts.itementry")?,
        itemrows,
        byauraspell: as_u32(get(obj, "byauraspell")?, "opts.byauraspell")?,
        byspell: as_u32(get(obj, "byspell")?, "opts.byspell")?,
    })
}

fn parse_store_row(val: &Json) -> Result<StoreEcho, String> {
    let obj = as_obj(val, "store")?;
    Ok(StoreEcho {
        caster: as_u32(get(obj, "caster")?, "store.caster")?,
        key: as_u32(get(obj, "key")?, "store.key")?,
        expiry: as_u32(get(obj, "expiry")?, "store.expiry")?,
        item: as_u32(get(obj, "item")?, "store.item")?,
        perm: as_bool(get(obj, "perm")?, "store.perm")?,
        cat: as_u32(get(obj, "cat")?, "store.cat")?,
        spell: as_u32(get(obj, "spell")?, "store.spell")?,
    })
}

fn parse_chain(val: &Json) -> Result<ChainEcho, String> {
    let obj = as_obj(val, "chain")?;
    Ok(ChainEcho {
        id: as_u32(get(obj, "id")?, "chain.id")?,
        prev: as_u32(get(obj, "prev")?, "chain.prev")?,
        first: as_u32(get(obj, "first")?, "chain.first")?,
        rank: as_u32(get(obj, "rank")?, "chain.rank")?,
        req: as_u32(get(obj, "req")?, "chain.req")?,
    })
}

fn parse_ctx(val: &Json) -> Result<CtxEcho, String> {
    let obj = as_obj(val, "ctx")?;
    let mut table = Vec::new();
    for t in as_arr(get(obj, "table")?, "ctx.table")? {
        table.push(as_u32(t, "ctx.table.id")?);
    }
    let mut lookrows = Vec::new();
    for r in as_arr(get(obj, "lookrows")?, "ctx.lookrows")? {
        lookrows.push(parse_row(r)?);
    }
    let mut chains = Vec::new();
    for c in as_arr(get(obj, "chains")?, "ctx.chains")? {
        chains.push(parse_chain(c)?);
    }
    let mut avowners = Vec::new();
    for o in as_arr(get(obj, "avowners")?, "ctx.avowners")? {
        avowners.push(as_u32(o, "ctx.avowner")?);
    }
    let mut avpets = Vec::new();
    for p in as_arr(get(obj, "avpets")?, "ctx.avpets")? {
        avpets.push(as_i32(p, "ctx.avpet")?);
    }
    Ok(CtxEcho {
        table,
        lookrows,
        chains,
        pet: as_u32(get(obj, "pet")?, "ctx.pet")?,
        petalive: as_bool(get(obj, "petalive")?, "ctx.petalive")?,
        petlos: as_bool(get(obj, "petlos")?, "ctx.petlos")?,
        corpse: as_bool(get(obj, "corpse")?, "ctx.corpse")?,
        corpselos: as_bool(get(obj, "corpselos")?, "ctx.corpselos")?,
        corpserange: as_bool(get(obj, "corpserange")?, "ctx.corpserange")?,
        corpsedist: as_bool(get(obj, "corpsedist")?, "ctx.corpsedist")?,
        destdist: as_bool(get(obj, "destdist")?, "ctx.destdist")?,
        destlos: as_bool(get(obj, "destlos")?, "ctx.destlos")?,
        scriptrows: as_bool(get(obj, "scriptrows")?, "ctx.scriptrows")?,
        skinvictim: as_bool(get(obj, "skinvictim")?, "ctx.skinvictim")?,
        skinnableby: as_bool(get(obj, "skinnableby")?, "ctx.skinnableby")?,
        skinskill: as_u32(get(obj, "skinskill")?, "ctx.skinskill")?,
        maxskill: as_u32(get(obj, "maxskill")?, "ctx.maxskill")?,
        skinned: as_bool(get(obj, "skinned")?, "ctx.skinned")?,
        looted: as_bool(get(obj, "looted")?, "ctx.looted")?,
        skinroll: as_i32(get(obj, "skinroll")?, "ctx.skinroll")?,
        skindist: as_bool(get(obj, "skindist")?, "ctx.skindist")?,
        pickexists: as_bool(get(obj, "pickexists")?, "ctx.pickexists")?,
        pickowned: as_bool(get(obj, "pickowned")?, "ctx.pickowned")?,
        pickloot: as_u32(get(obj, "pickloot")?, "ctx.pickloot")?,
        picktype: as_u32(get(obj, "picktype")?, "ctx.picktype")?,
        script: as_i32(get(obj, "script")?, "ctx.script")?,
        av: as_bool(get(obj, "av")?, "ctx.av")?,
        avowners,
        avpets,
    })
}

fn parse_point3(val: &Json) -> Result<Option<Point3>, String> {
    match val {
        Json::Int(0) => Ok(None),
        Json::Obj(obj) => Ok(Some(Point3 {
            x: as_i32(get(obj, "x")?, "pt.x")?,
            y: as_i32(get(obj, "y")?, "pt.y")?,
            z: as_i32(get(obj, "z")?, "pt.z")?,
        })),
        other => Err(format!("point3 is not 0 or object: {other:?}")),
    }
}

fn parse_point4(val: &Json) -> Result<Option<Point4>, String> {
    match val {
        Json::Int(0) => Ok(None),
        Json::Obj(obj) => Ok(Some(Point4 {
            x: as_i32(get(obj, "x")?, "pt.x")?,
            y: as_i32(get(obj, "y")?, "pt.y")?,
            z: as_i32(get(obj, "z")?, "pt.z")?,
            o_pi: as_str(get(obj, "o")?, "pt.o")? == "pi",
        })),
        other => Err(format!("point4 is not 0 or object: {other:?}")),
    }
}

fn parse_stance(val: &Json) -> Result<StanceEcho, String> {
    let obj = as_obj(val, "stance")?;
    Ok(StanceEcho {
        co_pi: as_str(get(obj, "co")?, "stance.co")? == "pi",
        victim: parse_point4(get(obj, "v")?)?,
        dest: parse_point3(get(obj, "dest")?)?,
        corpse: parse_point3(get(obj, "corpse")?)?,
        pet: parse_point3(get(obj, "pet")?)?,
    })
}

fn parse_holder(val: &Json) -> Result<HolderEcho, String> {
    let obj = as_obj(val, "holder")?;
    Ok(HolderEcho {
        spell: as_u32(get(obj, "spell")?, "holder.spell")?,
        caster: as_u32(get(obj, "caster")?, "holder.caster")?,
        aura: as_u32(get(obj, "aura")?, "holder.aura")?,
        amount: as_i32(get(obj, "amount")?, "holder.amount")?,
        misc: as_i32(get(obj, "misc")?, "holder.misc")?,
    })
}

fn parse_holders(val: &Json, what: &str) -> Result<Vec<HolderEcho>, String> {
    let mut out = Vec::new();
    for h in as_arr(val, what)? {
        out.push(parse_holder(h)?);
    }
    Ok(out)
}

fn parse_step(id: u32, val: &Json) -> Result<Step, String> {
    let obj = as_obj(val, "step")?;
    let fun = as_str(get(obj, "fn")?, "fn")?;
    if fun != "gate_step" {
        return Err(format!("id {id}: fn '{fun}' != gate_step"));
    }
    let ino = as_obj(get(obj, "in")?, "in")?;
    let lean = as_obj(get(obj, "lean")?, "lean")?;
    let req = as_obj(get(ino, "req")?, "req")?;
    let caster = as_obj(get(ino, "caster")?, "caster")?;
    let target = as_obj(get(ino, "target")?, "target")?;
    let mut store = Vec::new();
    for s in as_arr(get(ino, "store")?, "store")? {
        store.push(parse_store_row(s)?);
    }
    Ok(Step {
        id: as_u32(get(obj, "id")?, "id")?,
        trace: as_str(get(ino, "trace")?, "trace")?.to_owned(),
        idx: as_u32(get(ino, "step")?, "step")?,
        now: as_u32(get(ino, "now")?, "now")?,
        req_id: as_u32(get(req, "id")?, "req.id")?,
        eff_id: as_u32(get(req, "eff")?, "req.eff")?,
        req_row: parse_row(get(req, "row")?)?,
        caster_idx: as_u32(get(caster, "idx")?, "caster.idx")?,
        caster: parse_caster(get(caster, "row")?)?,
        target_kind: as_str(get(target, "kind")?, "target.kind")?.to_owned(),
        target_unit: as_u32(get(target, "unit")?, "target.unit")?,
        target_xyz: (
            as_i32(get(target, "x")?, "target.x")?,
            as_i32(get(target, "y")?, "target.y")?,
            as_i32(get(target, "z")?, "target.z")?,
        ),
        victim: parse_victim(get(ino, "victim")?)?,
        opts: parse_opts(get(ino, "opts")?)?,
        store,
        ctx: parse_ctx(get(ino, "ctx")?)?,
        stance: parse_stance(get(ino, "stance")?)?,
        holdcaster: parse_holders(get(ino, "holdcaster")?, "holdcaster")?,
        holdvictim: parse_holders(get(ino, "holdvictim")?, "holdvictim")?,
        gate: as_str(get(lean, "gate")?, "gate")?.to_owned(),
    })
}

// Fixture: the installed stores mirror `GateGen.lean`'s tables by id.
// Every requested row is cross-checked field-for-field against its
// golden echo on every step (`check_row`); the id list itself is
// asserted as well, so fixture drift fails loudly.

fn fx1(effect: u32, a: u32, b: u32) -> SpellEffectData {
    SpellEffectData {
        effect,
        implicit_target_a: a,
        implicit_target_b: b,
        ..Default::default()
    }
}

fn gate_spell(id: u32) -> SpellEntry {
    SpellEntry {
        id,
        range_index: RANGE_STD,
        ..Default::default()
    }
}

fn trace_stores() -> WorldStores {
    let mut stores = WorldStores::empty();
    // Cap-60 player infos (the skinning ceiling reads the live cap).
    stores.player_infos = test_infos();
    // Creatures: humanoid / beast / undead / critter /
    // immune-mask / pockets-beast / shredder entries (the AV gate
    // matches 13378/13416 exactly).
    let mut templates = Vec::new();
    for (entry, ctype) in [
        (T_HUM, CREATURE_TYPE_HUMANOID),
        (T_BEAST, CREATURE_TYPE_BEAST),
        (T_UND, CREATURE_TYPE_UNDEAD),
        (T_CRIT, CREATURE_TYPE_CRITTER),
        (T_IMM, CREATURE_TYPE_BEAST),
        (T_BEAST_POCKETS, CREATURE_TYPE_BEAST),
        (13378, CREATURE_TYPE_BEAST),
        (13416, CREATURE_TYPE_BEAST),
    ] {
        let mut info = CreatureInfo {
            entry,
            creature_type: ctype,
            display_id: [100, 0, 0, 0],
            display_probability: [100, 0, 0, 0],
            display_total_probability: 100,
            ..Default::default()
        };
        if entry == T_IMM {
            info.school_immune_mask = 0b10;
            info.mechanic_immune_mask = 0b01;
        }
        if entry == T_BEAST_POCKETS {
            info.pickpocket_loot_id = 5;
        }
        templates.push(info);
    }
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(templates);
    stores.display_addons =
        DisplayInfoAddons::from_creature_addons_for_tests(vec![CreatureDisplayInfoAddon {
            display_id: 100,
            ..Default::default()
        }]);
    // Spell rows (same order as `GateGen.lean`).
    let mut rows: Vec<SpellEntry> = Vec::new();
    let mut push = |e: SpellEntry| rows.push(e);
    push(gate_spell(91001));
    push(SpellEntry {
        prevention_type: 1,
        ..gate_spell(91002)
    });
    push(SpellEntry {
        prevention_type: 2,
        ..gate_spell(91003)
    });
    for (id, a) in [
        (91004, 6),
        (91005, 21),
        (91006, 25),
        (91007, 45),
        (91008, 57),
        (91009, 61),
        (91010, 38),
        (91011, 53),
        (91012, 46),
        (91013, 40),
        (91014, 16),
        (91015, 8),
        (91016, 99),
        (91017, 0),
    ] {
        let mut e = gate_spell(id);
        e.effects[0] = fx1(2, a, 0);
        push(e);
    }
    let mut e = gate_spell(91018);
    e.effects[0] = fx1(2, 1, 0);
    e.effects[1] = fx1(2, 6, 0);
    push(e);
    let mut e = gate_spell(91019);
    e.effects[1] = fx1(2, 6, 0);
    push(e);
    push(SpellEntry {
        mana_cost: 100,
        spell_level: 50,
        spell_family_name: 8,
        spell_family_flags: 1,
        ..gate_spell(91020)
    });
    push(SpellEntry {
        attributes_ex: 0x2,
        spell_family_name: 8,
        spell_family_flags: 1,
        ..gate_spell(91021)
    });
    push(SpellEntry {
        attributes_ex: 0x2,
        power_type: power::HEALTH,
        ..gate_spell(91022)
    });
    push(SpellEntry {
        mana_cost_percentage: 50,
        ..gate_spell(91023)
    });
    push(SpellEntry {
        mana_cost_percentage: 50,
        power_type: power::HEALTH,
        ..gate_spell(91024)
    });
    push(SpellEntry {
        mana_cost_percentage: 50,
        power_type: 1,
        ..gate_spell(91025)
    });
    push(SpellEntry {
        mana_cost: 50,
        mana_cost_per_level: 10,
        base_level: 3,
        ..gate_spell(91026)
    });
    push(SpellEntry {
        mana_cost: 10,
        mana_cost_per_level: 10,
        base_level: 3,
        ..gate_spell(91027)
    });
    push(SpellEntry {
        power_type: 99,
        mana_cost: 10,
        ..gate_spell(91028)
    });
    push(SpellEntry {
        mana_cost: 30,
        power_type: power::HEALTH,
        ..gate_spell(91029)
    });
    let mut e = gate_spell(91030);
    e.reagents[0] = I_REAGENT as i32;
    e.reagent_counts[0] = 2;
    push(e);
    let mut e = gate_spell(91031);
    e.totems[0] = I_TOTEM;
    push(e);
    let mut e = gate_spell(91032);
    e.reagents[0] = I_REAGENT as i32;
    e.reagent_counts[0] = 1;
    push(e);
    push(gate_spell(91033));
    let mut e = gate_spell(91034);
    e.attributes_ex = 0x0010_0000;
    e.effects[0] = fx1(2, 6, 0);
    push(e);
    let mut e = gate_spell(91035);
    e.attributes_ex = 0x0010_0000;
    e.effects[0] = fx1(2, 35, 0);
    push(e);
    push(SpellEntry {
        target_aura_state: 2,
        ..gate_spell(91036)
    });
    let mut e = gate_spell(91037);
    e.attributes_ex = 0x200;
    e.attributes_ex2 = 0x0010_0000;
    e.effects[0] = fx1(2, 6, 0);
    push(e);
    push(SpellEntry {
        custom: 0x040,
        ..gate_spell(91038)
    });
    push(SpellEntry {
        attributes_ex2: 0x0010_0000,
        ..gate_spell(91039)
    });
    let mut e = gate_spell(91040);
    e.attributes = 0x0015_0010;
    e.effects[0] = fx1(2, 38, 0);
    push(e);
    for id in [603, 2641, 23356] {
        let mut e = gate_spell(id);
        e.effects[0] = fx1(2, 6, 0);
        push(e);
    }
    let mut e = gate_spell(91041);
    e.target_creature_type = 1;
    e.effects[0] = fx1(2, 6, 0);
    push(e);
    // Positive + school/mechanic 1 (fixture contract: the Lean row
    // has no school/mechanic; the votes pin them live).
    let mut e = gate_spell(91042);
    e.custom = 0x004;
    e.school = 1;
    e.mechanic = 1;
    e.effects[0] = fx1(2, 6, 0);
    push(e);
    let mut e = gate_spell(91043);
    e.school = 1;
    e.mechanic = 1;
    e.effects[0] = fx1(2, 6, 0);
    push(e);
    let mut e = gate_spell(91044);
    e.custom = 0x004;
    e.effects[0] = fx1(2, 6, 0);
    push(e);
    let mut e = gate_spell(91045);
    e.custom = 0x004;
    e.attributes = 0x2000_0000;
    e.school = 1;
    e.mechanic = 1;
    e.effects[0] = fx1(2, 6, 0);
    push(e);
    for id in [91046, 91047] {
        let mut e = gate_spell(id);
        e.custom = 0x004;
        if id == 91046 {
            e.spell_level = 50;
        }
        e.effects[0] = fx1(effect::APPLY_AURA, 6, 0);
        push(e);
    }
    for (id, lvl, cost) in [(91048, 10, 10), (91049, 20, 50), (91050, 30, 100)] {
        let mut e = gate_spell(id);
        e.custom = 0x004;
        e.spell_level = lvl;
        e.mana_cost = cost;
        e.effects[0] = fx1(effect::APPLY_AURA, 21, 0);
        push(e);
    }
    push(SpellEntry {
        attributes: 0x40,
        spell_level: 99,
        mana_cost: 10,
        ..gate_spell(91051)
    });
    push(SpellEntry {
        attributes_ex2: 0x8,
        spell_level: 99,
        mana_cost: 10,
        ..gate_spell(91052)
    });
    push(SpellEntry {
        stances: 0x2,
        ..gate_spell(91053)
    });
    push(SpellEntry {
        stances_not: 0x2,
        ..gate_spell(91054)
    });
    push(SpellEntry {
        attributes: 0x10000,
        ..gate_spell(91055)
    });
    push(SpellEntry {
        stances: 0x2,
        attributes_ex2: 0x80000,
        ..gate_spell(91056)
    });
    let mut e = gate_spell(91057);
    e.stances = 0x2;
    e.effects[0] = fx1(effect::LEARN_SPELL, 1, 0);
    push(e);
    // Stance-mask spell: matrix miss arm (shape step 5).
    push(SpellEntry {
        stances: 0x4,
        ..gate_spell(91081)
    });
    // Ranked passive with a reagent row: passive skip arm (reagent step 4).
    let mut e = gate_spell(91082);
    e.attributes = 0x40;
    e.reagents[0] = I_REAGENT as i32;
    e.reagent_counts[0] = 1;
    push(e);
    // Allow-while-dead probe (dead-gate bypass, 406-GAT-9): request-row
    // staged only, mirroring `GateGen.gAllowDead` (not in `tableIds`, so
    // the golden `table` echo stays byte-identical).
    push(SpellEntry {
        attributes: 0x0080_0000,
        ..gate_spell(91083)
    });
    // Rowless script-near probes (no script-target rows fail closed).
    for (id, a) in [(91084, 38), (91085, 40)] {
        let mut e = gate_spell(id);
        e.effects[0] = fx1(2, a, 0);
        push(e);
    }
    push(SpellEntry {
        start_recovery_time: 1500,
        start_recovery_category: 1,
        ..gate_spell(91058)
    });
    push(SpellEntry {
        recovery_time: 8000,
        ..gate_spell(91059)
    });
    push(SpellEntry {
        category: 38,
        category_recovery_time: 10000,
        ..gate_spell(91060)
    });
    push(SpellEntry {
        attributes: 0x0200_0000,
        start_recovery_time: 1500,
        start_recovery_category: 1,
        ..gate_spell(91061)
    });
    push(SpellEntry {
        category: 5,
        recovery_time: 5000,
        category_recovery_time: 9000,
        ..gate_spell(91062)
    });
    for (id, eff) in [(91063, effect::SKINNING), (91064, 71), (91065, 116)] {
        let mut e = gate_spell(id);
        e.effects[0] = fx1(eff, 6, 0);
        push(e);
    }
    let mut e = gate_spell(91066);
    e.effects[0] = fx1(116, 6, 0);
    e.effects[1] = fx1(71, 6, 0);
    e.effects[2] = fx1(effect::SKINNING, 6, 0);
    push(e);
    let mut e = gate_spell(91067);
    e.effects[0] = fx1(18, 25, 0);
    push(e);
    let mut e = gate_spell(91068);
    e.effects[0] = fx1(113, 6, 0);
    push(e);
    let mut e = gate_spell(91069);
    e.effects[0] = fx1(2, 6, 0);
    e.effects[1] = fx1(2, 5, 0);
    push(e);
    let mut e = gate_spell(91070);
    e.effects[0] = fx1(2, 5, 0);
    push(e);
    for (id, script) in [
        (91071, "spell_paladin_holy_shock"),
        (91072, "spell_warlock_conflagrate"),
        (5699, "spell_warlock_create_healthstone"),
    ] {
        let mut e = gate_spell(id);
        e.script_name = script.to_owned();
        e.effects[0] = fx1(2, 6, 0);
        push(e);
    }
    for id in [21565, 21544] {
        let mut e = gate_spell(id);
        e.effects[0] = fx1(2, 1, 0);
        push(e);
    }
    let mut e = gate_spell(91074);
    e.range_index = RANGE_COMBAT;
    e.effects[0] = fx1(2, 6, 0);
    push(e);
    let mut e = gate_spell(91075);
    e.custom = 0x080;
    e.effects[0] = fx1(2, 6, 0);
    push(e);
    let mut e = gate_spell(91076);
    e.attributes = 0x400;
    e.range_index = RANGE_COMBAT;
    e.effects[0] = fx1(2, 6, 0);
    push(e);
    let mut e = gate_spell(91077);
    e.range_index = RANGE_MIN5;
    e.effects[0] = fx1(2, 6, 0);
    push(e);
    let mut e = gate_spell(91078);
    e.attributes_ex2 = 0x4;
    e.effects[0] = fx1(2, 6, 0);
    push(e);
    for (id, lvl, cost) in [(91079, 40, 10), (91080, 50, 50)] {
        let mut e = gate_spell(id);
        e.custom = 0x004;
        e.spell_level = lvl;
        e.mana_cost = cost;
        e.effects[0] = fx1(effect::APPLY_AURA, 21, 0);
        push(e);
    }
    push(SpellEntry {
        spell_family_name: 5,
        spell_family_flags: 0x4,
        ..gate_spell(94001)
    });
    let mut e = gate_spell(94002);
    e.spell_family_name = 8;
    e.effects[0].item_type = 1;
    push(e);
    for spell in rows {
        stores.spells.spells.insert(spell.id, spell);
    }
    for (id, prev, first, rank) in [
        (91046, 0, 91046, 1),
        (91047, 91046, 91046, 2),
        (91048, 0, 91048, 1),
        (91049, 91048, 91048, 2),
        (91050, 91049, 91048, 3),
        (91079, 0, 91079, 1),
        (91080, 91079, 91079, 2),
        (91051, 0, 91051, 1),
        (91052, 0, 91052, 1),
    ] {
        stores.spells.spell_chains.insert(
            id,
            SpellChainNode {
                prev,
                first,
                rank,
                req: 0,
            },
        );
    }
    stores.spells.tables.ranges.insert(
        RANGE_STD,
        RangeEntry {
            min: 0.0,
            max: 30.0,
        },
    );
    stores.spells.tables.ranges.insert(
        RANGE_MIN5,
        RangeEntry {
            min: 5.0,
            max: 30.0,
        },
    );
    stores
        .spells
        .tables
        .ranges
        .insert(RANGE_COMBAT, RangeEntry { min: 0.0, max: 5.0 });
    stores.shapeshift_forms.insert(FORM_SHIFTED, 0);
    stores.shapeshift_forms.insert(FORM_STANCE, 1);
    stores.spells.talent_spell_pos.insert(
        91057,
        mangos_spells::entry::TalentSpellPos {
            talent_id: 1,
            rank: 0,
        },
    );
    use mangos_world_data::spell_script_target::{SpellScriptTargetEntry, target_type};
    let script_row = || SpellScriptTargetEntry {
        target_type: target_type::CREATURE,
        target_entry: 17690,
        condition_id: 0,
        inverse_effect_mask: 0,
    };
    stores.spell_script_targets =
        mangos_world_data::spell_script_target::SpellScriptTargets::from_entries_for_tests(
            [91010, 91012, 91013, 91040]
                .into_iter()
                .map(|id| (id, script_row()))
                .collect(),
        );
    // Items: reagent / totem / item-CD row / rowless / stone.
    let mut cdrows = [ItemSpell::default(); MAX_ITEM_PROTO_SPELLS];
    cdrows[0] = ItemSpell {
        spell_id: 91062,
        cooldown: 3000,
        category: 6,
        category_cooldown: 12000,
        ..Default::default()
    };
    for proto in [
        ItemPrototype {
            item_id: I_REAGENT,
            ..Default::default()
        },
        ItemPrototype {
            item_id: I_TOTEM,
            ..Default::default()
        },
        ItemPrototype {
            item_id: I_CDROW,
            spells: cdrows,
            ..Default::default()
        },
        ItemPrototype {
            item_id: I_ROWLESS,
            ..Default::default()
        },
        ItemPrototype {
            item_id: 5509,
            max_count: 1,
            stackable: 1,
            ..Default::default()
        },
    ] {
        stores.item_prototypes.insert_for_tests(proto);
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

#[allow(clippy::too_many_lines)]
fn test_load(guid: u32) -> CharacterLoad {
    CharacterLoad {
        row: CharacterRow {
            guid,
            account: 42,
            name: format!("Gate{guid}"),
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
    use mangos_entities::player::MAX_MONEY_AMOUNT;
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

// Static wall vmaps (copied from `cast_los_tests`): a two-triangle
// plane at world x = 10 spanning y +/- 5 and z -15..=35. Rays from
// the caster spot (0,0,10) to the (20,0,10) wall spot cross it.

fn w_u8(v: &mut Vec<u8>, x: u8) {
    v.push(x);
}

fn w_u16(v: &mut Vec<u8>, x: u16) {
    v.extend_from_slice(&x.to_le_bytes());
}

fn w_u32(v: &mut Vec<u8>, x: u32) {
    v.extend_from_slice(&x.to_le_bytes());
}

fn w_f32(v: &mut Vec<u8>, x: f32) {
    v.extend_from_slice(&x.to_le_bytes());
}

fn w_vec3(v: &mut Vec<u8>, x: f32, y: f32, z: f32) {
    w_f32(v, x);
    w_f32(v, y);
    w_f32(v, z);
}

fn w_aabox(v: &mut Vec<u8>, lo: (f32, f32, f32), hi: (f32, f32, f32)) {
    w_vec3(v, lo.0, lo.1, lo.2);
    w_vec3(v, hi.0, hi.1, hi.2);
}

/// BIH chunk body: bounds, node words, object table.
fn w_bih(v: &mut Vec<u8>, lo: (f32, f32, f32), hi: (f32, f32, f32), tree: &[u32], objects: &[u32]) {
    w_aabox(v, lo, hi);
    w_u32(v, tree.len() as u32);
    for w in tree {
        w_u32(v, *w);
    }
    w_u32(v, objects.len() as u32);
    for o in objects {
        w_u32(v, *o);
    }
}

/// Wall: a two-triangle plane at internal `x = MID - 10`
/// (`world x = 10`), spanning `y = MID +/- 5` and
/// `z = -15..=35`, written as `.vmtree` (tiled, one root
/// primitive), one `.vmtile` (tile 32/32, the tile under
/// both test endpoints), and one `.vmo`.
fn write_wall_vmaps(dir: &std::path::Path) {
    std::fs::create_dir_all(dir).expect("wall dir");
    let wall_x = INTERNAL_MID - 10.0;
    let wall_y = INTERNAL_MID;
    // `.vmtree`: tiled root with a single leaf primitive.
    let mut tree = Vec::new();
    tree.extend_from_slice(b"VMAP_7.0");
    w_u8(&mut tree, 1);
    tree.extend_from_slice(b"NODE");
    w_bih(
        &mut tree,
        (0.0, 0.0, -1000.0),
        (40000.0, 40000.0, 1000.0),
        &[3 << 30, 1, 0],
        &[0],
    );
    tree.extend_from_slice(b"GOBJ");
    std::fs::write(dir.join("000.vmtree"), &tree).expect("vmtree");
    // `.vmtile`: one spawn (slot 0) carrying the wall model.
    let mut tile = Vec::new();
    tile.extend_from_slice(b"VMAP_7.0");
    w_u32(&mut tile, 1);
    w_u32(&mut tile, 0); // flags: not M2, no bound
    w_u16(&mut tile, 0); // adt_id
    w_u32(&mut tile, 0); // id
    w_vec3(&mut tile, wall_x, wall_y, 10.0); // pos
    w_vec3(&mut tile, 0.0, 0.0, 0.0); // rot
    w_f32(&mut tile, 1.0); // scale
    let name = b"wall";
    w_u32(&mut tile, name.len() as u32);
    tile.extend_from_slice(name);
    w_u32(&mut tile, 0); // referenced slot
    std::fs::write(dir.join("000_32_32.vmtile"), &tile).expect("vmtile");
    // `.vmo`: one group, one quad (two triangles) in
    // spawn-local space (wall plane at local x = 0).
    let mut vmo = Vec::new();
    vmo.extend_from_slice(b"VMAP_7.0");
    vmo.extend_from_slice(b"WMOD");
    w_u32(&mut vmo, 4);
    w_u32(&mut vmo, 7); // root_wmo_id
    vmo.extend_from_slice(b"GMOD");
    w_u32(&mut vmo, 1);
    w_aabox(&mut vmo, (0.0, -5.0, -25.0), (0.0, 5.0, 25.0));
    w_u32(&mut vmo, 0); // mogp_flags
    w_u32(&mut vmo, 0); // group_wmo_id
    vmo.extend_from_slice(b"VERT");
    w_u32(&mut vmo, 16);
    w_u32(&mut vmo, 4);
    w_vec3(&mut vmo, 0.0, -5.0, -25.0);
    w_vec3(&mut vmo, 0.0, 5.0, -25.0);
    w_vec3(&mut vmo, 0.0, 5.0, 25.0);
    w_vec3(&mut vmo, 0.0, -5.0, 25.0);
    vmo.extend_from_slice(b"TRIM");
    w_u32(&mut vmo, 24);
    w_u32(&mut vmo, 2);
    for idx in [0u32, 1, 2, 0, 2, 3] {
        w_u32(&mut vmo, idx);
    }
    vmo.extend_from_slice(b"MBIH");
    w_bih(
        &mut vmo,
        (0.0, -5.0, -25.0),
        (0.0, 5.0, 25.0),
        &[3 << 30, 2, 0],
        &[0, 1],
    );
    vmo.extend_from_slice(b"LIQU");
    w_u32(&mut vmo, 0);
    vmo.extend_from_slice(b"GBIH");
    w_bih(
        &mut vmo,
        (0.0, 0.0, 0.0),
        (0.0, 0.0, 0.0),
        &[3 << 30, 0, 0],
        &[],
    );
    std::fs::write(dir.join("wall.vmo"), &vmo).expect("vmo");
}

static WALL_SEQ: AtomicU64 = AtomicU64::new(0);

fn wall_dir(tag: &str) -> PathBuf {
    // Per-invocation unique dir: parallel tests share one process (one pid)
    // and one tag ("gate"), so pid-only names race remove/create/write
    // (AlreadyExists / vmtree InvalidInput flakes). Thread id + an atomic
    // sequence make every setup() call own its dir; the remove only clears
    // a stale dir from a reused pid, never a sibling test's live dir.
    let seq = WALL_SEQ.fetch_add(1, Ordering::Relaxed);
    let tid = format!("{:?}", std::thread::current().id());
    let tid: String = tid.chars().filter(char::is_ascii_digit).collect();
    let mut dir = std::env::temp_dir();
    dir.push(format!("gate_los_{tag}_{}_{tid}_{seq}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    write_wall_vmaps(&dir);
    dir
}

struct Fixture {
    map: Map,
    stores: Arc<WorldStores>,
    p1: ObjectGuid,
    p2: ObjectGuid,
    hum: ObjectGuid,
    beast: ObjectGuid,
    und: ObjectGuid,
    crit: ObjectGuid,
    imm: ObjectGuid,
    shred: ObjectGuid,
    pockets: ObjectGuid,
    shred_a2: ObjectGuid,
    corpse: ObjectGuid,
    bogus_caster: ObjectGuid,
    bogus_victim: ObjectGuid,
}

impl Fixture {
    fn sym_to_guid(&self, sym: u32) -> Result<ObjectGuid, String> {
        match sym {
            SYM_P1 => Ok(self.p1),
            SYM_P2 => Ok(self.p2),
            SYM_HUM => Ok(self.hum),
            SYM_BEAST => Ok(self.beast),
            SYM_UND => Ok(self.und),
            SYM_CRIT => Ok(self.crit),
            SYM_IMM => Ok(self.imm),
            SYM_SHRED => Ok(self.shred),
            SYM_POCKETS => Ok(self.pockets),
            SYM_CORPSE => Ok(self.corpse),
            91 => Ok(self.bogus_caster),
            92 => Ok(self.bogus_victim),
            0 => Ok(ObjectGuid::EMPTY),
            other => Err(format!("unknown symbolic guid {other}")),
        }
    }

    fn guid_to_sym(&self, guid: ObjectGuid) -> Result<u32, String> {
        for (sym, g) in [
            (SYM_P1, self.p1),
            (SYM_P2, self.p2),
            (SYM_HUM, self.hum),
            (SYM_BEAST, self.beast),
            (SYM_UND, self.und),
            (SYM_CRIT, self.crit),
            (SYM_IMM, self.imm),
            (SYM_SHRED, self.shred),
            (SYM_POCKETS, self.pockets),
            (SYM_CORPSE, self.corpse),
            (91, self.bogus_caster),
            (92, self.bogus_victim),
            (0, ObjectGuid::EMPTY),
        ] {
            if g == guid {
                return Ok(sym);
            }
        }
        Err(format!("guid {guid:?} not in fixture"))
    }

    fn caster_guid(&self, idx: u32) -> Result<ObjectGuid, String> {
        match idx {
            0 => Ok(self.p1),
            1 => Ok(self.beast),
            9 => Ok(self.bogus_caster),
            other => Err(format!("bad caster idx {other}")),
        }
    }

    fn victim_guid(&self, idx: u32, caster: ObjectGuid) -> Result<ObjectGuid, String> {
        match idx {
            0 => Ok(caster),
            1 => Ok(self.p2),
            2 => Ok(self.hum),
            3 => Ok(self.beast),
            4 => Ok(self.und),
            5 => Ok(self.crit),
            6 => Ok(self.imm),
            7 => Ok(self.shred),
            8 => Ok(self.pockets),
            9 => Ok(self.bogus_victim),
            other => Err(format!("bad victim idx {other}")),
        }
    }
}

fn setup(seed: u64) -> Fixture {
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
    let p1 = materialize(7, &infos).unit.guid();
    map.add_player(materialize(7, &infos), &respawns, 0, 0);
    let p2 = materialize(8, &infos).unit.guid();
    map.add_player(materialize(8, &infos), &respawns, 0, 0);
    assert!(p1.is_player() && p2.is_player() && p1 != p2);
    let park = Position::new(-50.0, -50.0, 10.0, 0.0);
    let mut summon = |entry: u32| {
        map.summon_creature(entry, park, p1, 0, 0)
            .expect("summon creature")
    };
    let hum = summon(T_HUM);
    let beast = summon(T_BEAST);
    let und = summon(T_UND);
    let crit = summon(T_CRIT);
    let imm = summon(T_IMM);
    let shred = summon(13378);
    let pockets = summon(T_BEAST_POCKETS);
    let shred_a2 = summon(13416);
    map.set_vmaps_dir(Some(wall_dir("gate")), true, false);
    map.seed_corpse_counter(1000);
    let corpse_body = Corpse::create(
        1001,
        0,
        0,
        p2,
        CorpseType::ResurrectablePvE,
        Position::new(5.0, 0.0, 10.0, 0.0),
        &CorpseAppearance::default(),
        1_800_000_000,
    );
    let corpse = corpse_body.guid();
    map.add_corpse(corpse_body);
    let bogus_caster = ObjectGuid::new(mangos_guid::HighGuid::PLAYER, 91_091);
    let bogus_victim = ObjectGuid::new(mangos_guid::HighGuid::PLAYER, 91_092);
    let _ = map.drain_events();
    Fixture {
        map,
        stores,
        p1,
        p2,
        hum,
        beast,
        und,
        crit,
        imm,
        shred,
        pockets,
        shred_a2,
        corpse,
        bogus_caster,
        bogus_victim,
    }
}

// Replay context: failures accumulate so one run reports every
// divergence instead of stopping at the first.

#[derive(Default)]
struct Ctx {
    fails: Vec<String>,
    per_trace: BTreeMap<String, u32>,
    pins: BTreeMap<&'static str, Vec<String>>,
}

impl Ctx {
    fn fail(&mut self, msg: String) {
        self.fails.push(msg);
    }

    fn hit(&mut self, pin: &'static str, step: &Step) {
        self.pins
            .entry(pin)
            .or_default()
            .push(format!("{}:{}", step.trace, step.idx));
    }
}

fn here(step: &Step) -> String {
    format!("{}:{} (id {})", step.trace, step.idx, step.id)
}

const PARK: Position = Position::new(-50.0, -50.0, 10.0, 0.0);

fn orient(pi: bool) -> f32 {
    if pi { std::f32::consts::PI } else { 0.0 }
}

fn fabricated_cast(spell_id: u32, caster: ObjectGuid) -> crate::spells::ActiveCast {
    crate::spells::ActiveCast {
        spell_id,
        target: CastTarget::Unit(caster),
        remaining_ms: 5000,
        total_ms: 5000,
        triggered: false,
        triggered_by_aura: false,
        delay_count: 0,
        channeled: false,
        channeling: false,
        channel_cost_ms: 0,
        applied_mods: Vec::new(),
        proc_attacker_flags: 0,
        proc_victim_flags: 0,
        can_trigger_procs: false,
        from_proc: false,
        cast_item: None,
        custom_base_points: [None, None, None],
        triggered_by_aura_spell: 0,
        triggered_by_spell: 0,
        script_effect_pick: None,
        position: PARK,
        original_caster: None,
    }
}

fn make_holder(spec: &HolderEcho, caster: ObjectGuid) -> AuraHolder {
    let mut holder = AuraHolder::new(spec.spell, caster, 60, -1, true, false);
    holder.effects[0] = Some(AuraEffectState {
        aura_type: spec.aura,
        amount: spec.amount,
        base_points: 0,
        period_ms: 0,
        periodic_timer: 0,
        periodic_ticks: 0,
        misc_value: spec.misc,
        // 0 = infinite: sums stay stable across steps.
        mod_charges: 0,
    });
    holder
}

/// Set life, level, health, flags, and states on a live unit.
#[allow(clippy::too_many_arguments)]
fn set_unit_life(
    map: &mut Map,
    guid: ObjectGuid,
    alive: bool,
    level: u32,
    health: u32,
    maxhealth: u32,
    flags: u32,
    cannotreact: bool,
) -> Result<(), String> {
    let base = map
        .unit_base_mut(guid)
        .ok_or_else(|| format!("unit base missing for {guid:?}"))?;
    base.death_state = if alive {
        DeathState::Alive
    } else {
        DeathState::Dead
    };
    base.values().set_u32(offsets::UNIT_FIELD_LEVEL, level);
    base.values()
        .set_u32(offsets::UNIT_FIELD_MAXHEALTH, maxhealth);
    base.values()
        .set_u32(offsets::UNIT_FIELD_HEALTH, health.min(maxhealth));
    base.values().set_u32(offsets::UNIT_FIELD_FLAGS, flags);
    if cannotreact {
        base.unit_state |= UNIT_STATE_CAN_NOT_REACT_OR_LOST_CONTROL;
    } else {
        base.unit_state &= !UNIT_STATE_CAN_NOT_REACT_OR_LOST_CONTROL;
    }
    // Post-tick aura-state sync: the flag mirrors a unit
    // that has ticked since its last health/death change
    // (`Unit.cpp:312-313` + `:7463`).
    base.refresh_healthless_20_flag();
    Ok(())
}

fn set_pools(
    map: &mut Map,
    guid: ObjectGuid,
    power_type: u32,
    power: u32,
    maxpower: u32,
    createmana: u32,
    createhealth: u32,
) -> Result<(), String> {
    let base = map
        .unit_base_mut(guid)
        .ok_or_else(|| format!("unit base missing for {guid:?}"))?;
    base.create_mana = createmana;
    base.create_health = createhealth;
    if power_type == power::HEALTH {
        base.values()
            .set_u32(offsets::UNIT_FIELD_MAXHEALTH, maxpower.max(power));
        base.values().set_u32(offsets::UNIT_FIELD_HEALTH, power);
    } else if power_type <= power::ENERGY {
        let idx = offsets::UNIT_FIELD_MAXPOWER1 + power_type as u16;
        base.values().set_u32(idx, maxpower.max(power));
        let idx = offsets::UNIT_FIELD_POWER1 + power_type as u16;
        base.values().set_u32(idx, power);
    }
    // Unknown power types read pool 0; nothing to install.
    Ok(())
}

/// Full per-step install: every gate input is written from the
/// golden block, so steps never observe each other's execution.
#[allow(clippy::too_many_lines)]
fn install_step(ctx: &mut Ctx, fix: &mut Fixture, step: &Step) -> Result<(), String> {
    let tag = here(step);
    let caster = fix.caster_guid(step.caster_idx)?;
    let victim = fix.victim_guid(step.target_unit, caster)?;
    // Symbol resolutions up front (later borrows are exclusive).
    let combo_g = fix.sym_to_guid(step.caster.combo)?;
    let reactive_g = if step.caster.reactive == 0 {
        None
    } else {
        Some((fix.sym_to_guid(step.caster.reactive)?, step.caster.deadline))
    };
    let melee_g = if step.victim.melee == 0 {
        None
    } else {
        Some(fix.sym_to_guid(step.victim.melee)?)
    };
    let mut holdcaster_g = Vec::new();
    for spec in &step.holdcaster {
        holdcaster_g.push((spec, fix.sym_to_guid(spec.caster)?));
    }
    let mut holdvictim_g = Vec::new();
    for spec in &step.holdvictim {
        holdvictim_g.push((spec, fix.sym_to_guid(spec.caster)?));
    }
    fix.map.now_ms = step.now;
    // Cooldown store: cleared, then the input rows.
    fix.map.cooldowns.clear();
    for row in &step.store {
        let cg = fix.sym_to_guid(row.caster)?;
        fix.map.cooldowns.insert(
            (cg, row.key),
            crate::map::CooldownEntry {
                expiry_ms: row.expiry,
                item_id: row.item,
                permanent: row.perm,
                category: row.cat,
                spell_id: row.spell,
            },
        );
    }
    // Pending casts cleared (slot/casting installed below).
    fix.map.casts.clear();
    // Loot/tap/skin states cleared (loot vectors install in batch C).
    fix.map.loots.clear();
    fix.map.loot_taps.clear();
    fix.map.skinning_for_others.clear();
    // Pets cleared (pet ctx installed below).
    fix.map.pets.clear();
    // BG cleared (AV vectors install below).
    fix.map.bg = None;
    // Alterac match (shredder gate): type-1 BG with the golden
    // team owners; owner pets ride the shredder/beast bodies.
    if step.ctx.av {
        let safe = mangos_world_data::battlegrounds::WorldSafeLoc {
            id: 0,
            map_id: 0,
            x: 0.0,
            y: 0.0,
            z: 0.0,
            orientation: 0.0,
        };
        fix.map.bg = Some(Box::new(crate::battlegrounds::BgState::new(
            crate::battlegrounds::BgInit {
                bg_type_id: 1,
                bracket_id: 0,
                client_instance_id: 0,
                name: String::new(),
                min_players_per_team: 0,
                max_players_per_team: 0,
                alliance_win_spell: 0,
                alliance_lose_spell: 0,
                horde_win_spell: 0,
                horde_lose_spell: 0,
                alliance_start: safe,
                horde_start: safe,
                player_skin_ref_loot_id: 0,
                level_min: 0,
                level_max: 0,
            },
            0,
        )));
        for (i, owner_sym) in step.ctx.avowners.iter().enumerate().take(2) {
            if *owner_sym == 0 {
                continue;
            }
            let owner = fix.sym_to_guid(*owner_sym)?;
            if let Some(bg) = fix.map.bg.as_mut() {
                if let crate::battlegrounds::BgKind::Av(av) = &mut bg.kind {
                    av.shredder_owners[i] = owner;
                }
            }
            let entry = step.ctx.avpets.get(i).copied().unwrap_or(-1);
            if entry >= 0 {
                let body = match entry as u32 {
                    13378 => fix.shred,
                    13416 => fix.shred_a2,
                    91702 => fix.beast,
                    other => {
                        return Err(format!("{tag}: AV pet entry {other} has no body"));
                    }
                };
                if body == victim {
                    return Err(format!("{tag}: AV pet doubles as victim"));
                }
                fix.map.pets.insert(body, new_pet(owner));
            }
        }
    }
    // Stance: caster fixed at (0,0,10) + orientation.
    if step.caster_idx != 9 {
        fix.map.teleport_unit_within_map(
            caster,
            Position::new(0.0, 0.0, 10.0, orient(step.stance.co_pi)),
        );
    }
    // Target-body point (parked when the stance leaves it out).
    if step.target_unit != 9 {
        if let Some(p) = &step.stance.victim {
            fix.map.teleport_unit_within_map(
                victim,
                Position::new(p.x as f32, p.y as f32, p.z as f32, orient(p.o_pi)),
            );
        } else if victim != caster {
            fix.map.teleport_unit_within_map(victim, PARK);
        }
    }
    // Caster record.
    if step.caster_idx != 9 {
        let c = &step.caster;
        set_unit_life(
            &mut fix.map,
            caster,
            c.alive,
            60,
            c.health,
            c.health.max(1),
            c.flags,
            false,
        )?;
        // Known spells: exactly the golden membership (req 0 skips:
        // the unknown arm fires before the known gate).
        if caster.is_player() {
            if let Some(player) = fix.map.player_mut(caster) {
                player.deferred.spells.clear();
                if c.knows && step.req_id != 0 {
                    player.deferred.spells.push(SpellRow {
                        spell: step.req_id,
                        active: 1,
                        disabled: 0,
                    });
                }
                // Inventory: exactly the golden counts.
                player.deferred.inventory.clear();
                let mut guid_ctr = 5000u32;
                let mut slot = 0u8;
                for (item, count) in &c.items {
                    if *count == 0 {
                        continue;
                    }
                    guid_ctr += 1;
                    player.deferred.inventory.push(InventoryRow {
                        item: ItemInstanceRow {
                            creator_guid: 0,
                            gift_creator_guid: 0,
                            count: *count,
                            duration: 0,
                            charges: String::new(),
                            flags: 0,
                            enchantments: String::new(),
                            random_property_id: 0,
                            durability: 0,
                            text: 0,
                            item_guid: guid_ctr,
                            item_id: *item,
                            generated_loot: 0,
                        },
                        bag: 0,
                        slot,
                    });
                    slot += 1;
                }
                // Skinning skill row (read only by skinning vectors).
                player.deferred.skills.clear();
                player.deferred.skills.push(SkillRow {
                    skill: SKILL_SKINNING,
                    value: step.ctx.skinskill,
                    max: step.ctx.maxskill,
                });
                player.combo_target = combo_g;
            } else {
                ctx.fail(format!("{tag}: caster player record missing"));
            }
        }
        if c.slot {
            fix.map
                .casts
                .insert(caster, fabricated_cast(step.req_id, caster));
        }
        if let Some(base) = fix.map.unit_base_mut(caster) {
            base.gcd_until_ms = c.gcd;
            base.values()
                .set_byte(offsets::UNIT_FIELD_BYTES_1, 2, c.form as u8);
            base.values()
                .set_byte(offsets::UNIT_FIELD_BYTES_0, 1, c.class as u8);
            base.reactive_overpower = reactive_g;
        } else {
            ctx.fail(format!("{tag}: caster unit base missing"));
        }
        // Pools (typed by the requested row; req 0 skips).
        if step.req_id != 0 {
            if let Some(entry) = fix.stores.spells.spells.get(&step.req_id) {
                let power_type = entry.power_type;
                // Health-pool spells share the health field: install
                // max/current from the pool echo (life above used
                // the caster health echo, which matches on those
                // steps by construction).
                set_pools(
                    &mut fix.map,
                    caster,
                    power_type,
                    c.power,
                    c.maxpower,
                    c.createmana,
                    c.createhealth,
                )?;
            }
        }
        // Caster holders (cleared first).
        if caster.is_player() {
            if let Some(base) = fix.map.unit_base_mut(caster) {
                base.auras.clear();
                for (spec, hc) in &holdcaster_g {
                    base.auras.push(make_holder(spec, *hc));
                }
            }
        } else if let Some(creature) = fix.map.creature_mut(caster) {
            creature.unit.auras.clear();
            for (spec, hc) in &holdcaster_g {
                creature.unit.auras.push(make_holder(spec, *hc));
            }
        }
    }
    // Victim record.
    if step.target_unit != 9 {
        let v = &step.victim;
        set_unit_life(
            &mut fix.map,
            victim,
            v.alive,
            v.level,
            v.health,
            v.maxhealth,
            v.flags,
            v.cannotreact,
        )?;
        if let Some(base) = fix.map.unit_base_mut(victim) {
            base.melee_victim = melee_g;
        }
        if v.casting {
            fix.map
                .casts
                .insert(victim, fabricated_cast(step.req_id, victim));
        }
        // Victim holders (cleared first).
        if victim.is_player() {
            if let Some(base) = fix.map.unit_base_mut(victim) {
                base.auras.clear();
                for (spec, hc) in &holdvictim_g {
                    base.auras.push(make_holder(spec, *hc));
                }
            }
        } else if let Some(creature) = fix.map.creature_mut(victim) {
            creature.unit.auras.clear();
            for (spec, hc) in &holdvictim_g {
                creature.unit.auras.push(make_holder(spec, *hc));
            }
        }
        // Player-owned-pet marker (pickpocket arm reads the pets
        // map; the 603 arm reads summoned-by/charmed-by fields).
        // Both sources move with the one golden flag and are
        // always rewritten (fields persist across steps).
        if v.playerowned {
            fix.map.pets.insert(victim, new_pet(fix.p1));
        }
        if let Some(base) = fix.map.unit_base_mut(victim) {
            let owner = if v.playerowned {
                fix.p1
            } else {
                ObjectGuid::EMPTY
            };
            base.values()
                .set_guid(offsets::UNIT_FIELD_SUMMONEDBY, owner);
            base.values().set_guid(offsets::UNIT_FIELD_CHARMEDBY, owner);
        }
    }
    // Caster pet (pet arm + AV): registered under the caster with
    // the golden aliveness at the golden point (parked when out).
    if step.ctx.pet != 0 {
        let pet = fix.sym_to_guid(step.ctx.pet)?;
        if pet == victim && step.ctx.pet != 0 && step.target_unit != 9 {
            return Err(format!("{tag}: pet body doubles as victim"));
        }
        fix.map.pets.insert(pet, new_pet(caster));
        if let Some(base) = fix.map.unit_base_mut(pet) {
            base.death_state = if step.ctx.petalive {
                DeathState::Alive
            } else {
                DeathState::Dead
            };
        }
        if let Some(p) = &step.stance.pet {
            fix.map.teleport_unit_within_map(
                pet,
                Position::new(p.x as f32, p.y as f32, p.z as f32, 0.0),
            );
        } else {
            fix.map.teleport_unit_within_map(pet, PARK);
        }
    }
    // Corpse (resurrect arm): present at the golden point or absent.
    if step.ctx.corpse {
        if !fix.map.corpses.contains_key(&fix.corpse) {
            let body = Corpse::create(
                1001,
                0,
                0,
                fix.p2,
                CorpseType::ResurrectablePvE,
                Position::new(5.0, 0.0, 10.0, 0.0),
                &CorpseAppearance::default(),
                1_800_000_000,
            );
            fix.map.add_corpse(body);
        }
        if let Some(p) = &step.stance.corpse {
            if let Some(corpse) = fix.map.corpses.get_mut(&fix.corpse) {
                corpse
                    .world
                    .relocate(Position::new(p.x as f32, p.y as f32, p.z as f32, 0.0));
            }
        }
    } else {
        fix.map.corpses.remove(&fix.corpse);
    }
    // Loot state (skinning arm): tap rights, skinned/looted body.
    // Cleared above, so defaults are the pass shape (untapped,
    // unlooted-absent reads looted, unskinned).
    if step.target_unit != 9 {
        if !step.ctx.skinnableby {
            fix.map.skinning_for_others.insert(victim, 60_000);
            fix.map.loot_taps.insert(
                victim,
                LootTap {
                    recipient: fix.p2,
                    group_id: None,
                },
            );
        }
        if step.ctx.skinned || !step.ctx.looted {
            let gold = u32::from(!step.ctx.looted);
            fix.map.loots.insert(
                victim,
                LootState {
                    loot_for_skin: step.ctx.skinned,
                    gold,
                    ..LootState::default()
                },
            );
        }
    }
    Ok(())
}

fn new_pet(owner: ObjectGuid) -> crate::pets::PetState {
    crate::pets::PetState {
        owner,
        pet_number: 1,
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
    }
}

// Cross-checks: every extraction input is re-read live. A mismatch
// fails the step as fixture drift (never a verdict diff).

fn eq_field(ctx: &mut Ctx, here: &str, name: &str, want: u32, got: u32) {
    if want != got {
        ctx.fail(format!("{here}: {name} golden {want} != installed {got}"));
    }
}

fn check_row(ctx: &mut Ctx, fix: &Fixture, echo: &RowEcho, tag: &str) {
    let here = format!("{tag}: row {}", echo.id);
    let entry = match fix.stores.spells.spells.get(&echo.id) {
        Some(e) => e,
        None => {
            ctx.fail(format!("{here}: not installed"));
            return;
        }
    };
    eq_field(ctx, &here, "cat", echo.cat, entry.category);
    eq_field(ctx, &here, "attr", echo.attr, entry.attributes);
    eq_field(ctx, &here, "ex", echo.ex, entry.attributes_ex);
    eq_field(ctx, &here, "ex2", echo.ex2, entry.attributes_ex2);
    eq_field(ctx, &here, "ex3", echo.ex3, entry.attributes_ex3);
    eq_field(ctx, &here, "custom", echo.custom, entry.custom);
    eq_field(ctx, &here, "prev", echo.prev, entry.prevention_type);
    eq_field(ctx, &here, "stances", echo.stances, entry.stances);
    eq_field(
        ctx,
        &here,
        "stancesNot",
        echo.stances_not,
        entry.stances_not,
    );
    eq_field(
        ctx,
        &here,
        "aurastate",
        echo.aurastate,
        entry.target_aura_state,
    );
    eq_field(ctx, &here, "pow", echo.pow, entry.power_type);
    eq_field(ctx, &here, "cost", echo.cost, entry.mana_cost);
    eq_field(ctx, &here, "perlvl", echo.perlvl, entry.mana_cost_per_level);
    eq_field(ctx, &here, "base", echo.base, entry.base_level);
    eq_field(ctx, &here, "pct", echo.pct, entry.mana_cost_percentage);
    eq_field(ctx, &here, "range", echo.range, entry.range_index);
    eq_field(ctx, &here, "ctype", echo.ctype, entry.target_creature_type);
    eq_field(ctx, &here, "rec", echo.rec, entry.recovery_time);
    eq_field(
        ctx,
        &here,
        "catrec",
        echo.catrec,
        entry.category_recovery_time,
    );
    eq_field(
        ctx,
        &here,
        "startcat",
        echo.startcat,
        entry.start_recovery_category,
    );
    eq_field(
        ctx,
        &here,
        "startrec",
        echo.startrec,
        entry.start_recovery_time,
    );
    eq_field(ctx, &here, "lvl", echo.lvl, entry.spell_level);
    if echo.effects.len() > 3 {
        ctx.fail(format!("{here}: {} effects", echo.effects.len()));
        return;
    }
    for (i, e) in echo.effects.iter().enumerate() {
        let r = &entry.effects[i];
        eq_field(ctx, &here, &format!("eff{i}.e"), e.effect, r.effect);
        eq_field(ctx, &here, &format!("eff{i}.a"), e.a, r.implicit_target_a);
        eq_field(ctx, &here, &format!("eff{i}.b"), e.b, r.implicit_target_b);
        if e.pos != entry.is_positive_effect(i) {
            ctx.fail(format!(
                "{here}: eff{i}.pos golden {} != real {}",
                e.pos,
                entry.is_positive_effect(i)
            ));
        }
    }
    for (i, r) in entry.effects.iter().enumerate().skip(echo.effects.len()) {
        if r.effect != 0 {
            ctx.fail(format!("{here}: installed eff{i} nonzero beyond echo"));
        }
    }
    if echo.pos != entry.is_positive_spell() {
        ctx.fail(format!(
            "{here}: pos golden {} != real {}",
            echo.pos,
            entry.is_positive_spell()
        ));
    }
    for i in 0..8 {
        let (id, count) = echo.reagents.get(i).map_or((0, 0), |r| (r.id, r.count));
        if entry.reagents[i] != id || entry.reagent_counts[i] != count {
            ctx.fail(format!(
                "{here}: reagent{i} golden ({id},{count}) != installed ({},{})",
                entry.reagents[i], entry.reagent_counts[i]
            ));
        }
    }
    for i in 0..2 {
        let want = echo.totems.get(i).copied().unwrap_or(0);
        if entry.totems[i] != want {
            ctx.fail(format!(
                "{here}: totem{i} golden {want} != installed {}",
                entry.totems[i]
            ));
        }
    }
    let minpos = entry.range_min(&fix.stores.spells.tables) > 0.0;
    if echo.minpos != minpos {
        ctx.fail(format!(
            "{here}: minpos golden {} != real {minpos}",
            echo.minpos
        ));
    }
    let talent = fix.stores.spells.talent_spell_cost(echo.id);
    if echo.talent != talent {
        ctx.fail(format!(
            "{here}: talent golden {} != real {talent}",
            echo.talent
        ));
    }
}

fn los_height(fix: &Fixture, guid: ObjectGuid) -> f32 {
    // Mirrors `los_caster_height` (`cast.rs:1723`): the unit's
    // model collision height, 1.0 when absent.
    fix.map
        .unit_base(guid)
        .map_or(1.0, |u| u.model_collision_height)
}

fn los_unit(fix: &mut Fixture, a: ObjectGuid, b: ObjectGuid) -> bool {
    // Mirrors `unit_los_clear` (`cast.rs:1730`).
    let (Some(p), Some(q)) = (fix.map.unit_position(a), fix.map.unit_position(b)) else {
        return false;
    };
    fix.map.is_in_line_of_sight(
        p.x,
        p.y,
        p.z + los_height(fix, a),
        q.x,
        q.y,
        q.z + 1.0,
        true,
    )
}

fn los_point(fix: &mut Fixture, caster: ObjectGuid, x: f32, y: f32, z: f32) -> bool {
    // Mirrors `point_los_clear` (`cast.rs:1746`).
    let Some(p) = fix.map.unit_position(caster) else {
        return false;
    };
    fix.map
        .is_in_line_of_sight(p.x, p.y, p.z + los_height(fix, caster), x, y, z, true)
}

fn los_corpse(fix: &mut Fixture, corpse: ObjectGuid, caster: ObjectGuid) -> bool {
    // Mirrors `corpse_los_clear` (`cast.rs:1764`): both ends +1.0.
    let (Some(p), Some(q)) = (
        fix.map.corpses.get(&corpse).map(|c| c.world.position()),
        fix.map.unit_position(caster),
    ) else {
        return false;
    };
    fix.map
        .is_in_line_of_sight(p.x, p.y, p.z + 1.0, q.x, q.y, q.z + 1.0, true)
}

#[allow(clippy::too_many_lines)]
fn check_fixture(ctx: &mut Ctx, fix: &mut Fixture, step: &Step) {
    let tag = here(step);
    let caster = match fix.caster_guid(step.caster_idx) {
        Ok(g) => g,
        Err(err) => {
            ctx.fail(format!("{tag}: {err}"));
            return;
        }
    };
    let victim = match fix.victim_guid(step.target_unit, caster) {
        Ok(g) => g,
        Err(err) => {
            ctx.fail(format!("{tag}: {err}"));
            return;
        }
    };
    for id in &step.ctx.table {
        if !fix.stores.spells.spells.contains_key(id) {
            ctx.fail(format!("{tag}: table id {id} not installed"));
        }
    }
    if step.req_id != 0 {
        check_row(ctx, fix, &step.req_row, &tag);
    }
    for row in &step.ctx.lookrows {
        check_row(ctx, fix, row, &tag);
    }
    for c in &step.ctx.chains {
        match fix.stores.spells.spell_chains.get(&c.id) {
            Some(n)
                if n.prev == c.prev && n.first == c.first && n.rank == c.rank && n.req == c.req => {
            }
            other => ctx.fail(format!(
                "{tag}: chain {} golden {}/{}/{}/{} != installed {other:?}",
                c.id, c.prev, c.first, c.rank, c.req
            )),
        }
    }
    // Rowless means absent here: the installed store holds rows
    // only for the script ids.
    let rows_empty =
        step.req_id == 0 || fix.stores.spell_script_targets.get(step.req_id).is_empty();
    if step.ctx.scriptrows != rows_empty {
        ctx.fail(format!(
            "{tag}: scriptrows golden {} != real {rows_empty}",
            step.ctx.scriptrows
        ));
    }
    if step.opts.itementry != 0 {
        match fix.stores.item_prototypes.get(step.opts.itementry) {
            Some(proto) => {
                let real: Vec<(u32, i32, u32, i32)> = proto
                    .spells
                    .iter()
                    .filter(|r| r.spell_id != 0)
                    .map(|r| (r.spell_id, r.cooldown, r.category, r.category_cooldown))
                    .collect();
                let golden: Vec<(u32, i32, u32, i32)> = step
                    .opts
                    .itemrows
                    .iter()
                    .map(|r| (r.spell, r.cd, r.cat, r.catcd))
                    .collect();
                if real != golden {
                    ctx.fail(format!(
                        "{tag}: itemrows golden {golden:?} != real {real:?}"
                    ));
                }
            }
            None => ctx.fail(format!("{tag}: item {} not installed", step.opts.itementry)),
        }
    }
    // Caster extraction.
    if step.caster_idx != 9 {
        let c = &step.caster;
        match fix.sym_to_guid(c.guid) {
            Ok(g) if g == caster => {}
            _ => ctx.fail(format!("{tag}: caster guid echo {} != body", c.guid)),
        }
        if c.isplayer != caster.is_player() {
            ctx.fail(format!("{tag}: caster isplayer"));
        }
        if c.hasplayer != fix.map.player(caster).is_some() {
            ctx.fail(format!("{tag}: caster hasplayer"));
        }
        if c.present != fix.map.unit_base(caster).is_some() {
            ctx.fail(format!("{tag}: caster present"));
        }
        let alive = fix.map.unit_base(caster).is_some_and(|u| u.is_alive());
        if c.alive != alive {
            ctx.fail(format!(
                "{tag}: caster alive golden {} != real {alive}",
                c.alive
            ));
        }
        let flags = fix.map.unit_value_u32(caster, offsets::UNIT_FIELD_FLAGS);
        if c.flags != flags {
            ctx.fail(format!("{tag}: caster flags {} != {flags}", c.flags));
        }
        if step.req_id != 0 {
            let knows = fix.map.player_knows_spell(caster, step.req_id);
            if c.knows != knows {
                ctx.fail(format!("{tag}: caster knows {} != {knows}", c.knows));
            }
        }
        if c.slot != fix.map.casts.contains_key(&caster) {
            ctx.fail(format!("{tag}: caster slot"));
        }
        let gcd = fix.map.unit_base(caster).map_or(0, |u| u.gcd_until_ms);
        if c.gcd != gcd {
            ctx.fail(format!("{tag}: caster gcd {} != {gcd}", c.gcd));
        }
        let form = (fix.map.unit_value_u32(caster, offsets::UNIT_FIELD_BYTES_1) >> 16) & 0xFF;
        if c.form != form {
            ctx.fail(format!("{tag}: caster form {} != {form}", c.form));
        }
        let formflags = fix
            .stores
            .shapeshift_forms
            .get(&form)
            .copied()
            .map_or(-1, |f| f as i32);
        if c.formflags != formflags {
            ctx.fail(format!(
                "{tag}: caster formflags {} != {formflags}",
                c.formflags
            ));
        }
        if step.req_id != 0 {
            if let Some(entry) = fix.stores.spells.spells.get(&step.req_id) {
                let power = fix.map.unit_power(caster, entry.power_type);
                if c.power != power {
                    ctx.fail(format!("{tag}: caster power {} != {power}", c.power));
                }
                let maxpower = fix.map.unit_max_power(caster, entry.power_type);
                if c.maxpower != maxpower {
                    ctx.fail(format!(
                        "{tag}: caster maxpower {} != {maxpower}",
                        c.maxpower
                    ));
                }
            }
        }
        let health = fix.map.unit_value_u32(caster, offsets::UNIT_FIELD_HEALTH);
        if c.health != health {
            ctx.fail(format!("{tag}: caster health {} != {health}", c.health));
        }
        if let Some(base) = fix.map.unit_base(caster) {
            if c.createmana != base.create_mana || c.createhealth != base.create_health {
                ctx.fail(format!("{tag}: caster create pools"));
            }
        }
        // COST-mod sums derived from the installed holder specs
        // (self-consistency; the verdict pins the real scan).
        let mut flat = 0i32;
        let mut pct = 0i32;
        for spec in &step.holdcaster {
            if spec.misc != spellmod::COST as i32 {
                ctx.fail(format!("{tag}: non-COST holder {}", spec.misc));
                continue;
            }
            if spec.aura == aura_type::ADD_FLAT_MODIFIER {
                flat += spec.amount;
            } else if spec.aura == aura_type::ADD_PCT_MODIFIER {
                pct += spec.amount;
            } else {
                ctx.fail(format!("{tag}: non-mod holder aura {}", spec.aura));
            }
        }
        if c.modflat != flat || c.modpct != pct {
            ctx.fail(format!(
                "{tag}: caster mods golden ({},{}) != derived ({flat},{pct})",
                c.modflat, c.modpct
            ));
        }
        let class = (fix.map.unit_value_u32(caster, offsets::UNIT_FIELD_BYTES_0) >> 8) & 0xFF;
        if c.class != class {
            ctx.fail(format!("{tag}: caster class {} != {class}", c.class));
        }
        if caster.is_player() {
            match fix.guid_to_sym(fix.map.combo_target(caster)) {
                Ok(sym) if sym == c.combo => {}
                other => ctx.fail(format!("{tag}: caster combo {other:?} != {}", c.combo)),
            }
        }
        let (reactive, deadline) = fix
            .map
            .unit_base(caster)
            .and_then(|u| u.reactive_overpower)
            .map_or((0, 0), |(g, d)| (fix.guid_to_sym(g).unwrap_or(u32::MAX), d));
        if c.reactive != reactive || c.deadline != deadline {
            ctx.fail(format!("{tag}: caster reactive"));
        }
        if caster.is_player() {
            if let Some(player) = fix.map.player(caster) {
                for (item, count) in &c.items {
                    let real = player.quest_item_count(*item);
                    if *count != real {
                        ctx.fail(format!("{tag}: caster item {item} count {count} != {real}"));
                    }
                }
            }
        }
        // Holder installs read back.
        let mut spells: Vec<u32> = fix
            .map
            .aura_holders(caster)
            .iter()
            .map(|h| h.spell_id)
            .collect();
        spells.sort_unstable();
        let mut want: Vec<u32> = step.holdcaster.iter().map(|h| h.spell).collect();
        want.sort_unstable();
        if spells != want {
            ctx.fail(format!("{tag}: caster holders {spells:?} != {want:?}"));
        }
    }
    // Victim extraction.
    if step.target_unit != 9 {
        let v = &step.victim;
        if !v.positioned {
            ctx.fail(format!("{tag}: live victim echoes unpositioned"));
        }
        if fix.map.unit_position(victim).is_none() {
            ctx.fail(format!("{tag}: victim unpositioned"));
        }
        let alive = fix.map.unit_base(victim).is_some_and(|u| u.is_alive());
        if v.alive != alive {
            ctx.fail(format!("{tag}: victim alive"));
        }
        if v.isplayer != victim.is_player() {
            ctx.fail(format!("{tag}: victim isplayer"));
        }
        if v.iscreature != fix.map.creatures.contains_key(&victim) {
            ctx.fail(format!("{tag}: victim iscreature"));
        }
        if victim.is_player() {
            if v.ctype != 7 {
                ctx.fail(format!("{tag}: player victim ctype {}", v.ctype));
            }
        } else if let Some(creature) = fix.map.creatures.get(&victim) {
            if v.ctype != creature.info.creature_type {
                ctx.fail(format!(
                    "{tag}: victim ctype {} != {}",
                    v.ctype, creature.info.creature_type
                ));
            }
        } else {
            ctx.fail(format!("{tag}: victim creature record missing"));
        }
        let level = fix.map.unit_level(victim);
        if v.level != level {
            ctx.fail(format!("{tag}: victim level {} != {level}", v.level));
        }
        let health = fix.map.unit_value_u32(victim, offsets::UNIT_FIELD_HEALTH);
        let maxhealth = fix
            .map
            .unit_value_u32(victim, offsets::UNIT_FIELD_MAXHEALTH);
        if v.health != health || v.maxhealth != maxhealth {
            ctx.fail(format!(
                "{tag}: victim health {}/{} != {health}/{maxhealth}",
                v.health, v.maxhealth
            ));
        }
        let flags = fix.map.unit_value_u32(victim, offsets::UNIT_FIELD_FLAGS);
        if v.flags != flags {
            ctx.fail(format!("{tag}: victim flags"));
        }
        let cannotreact = fix
            .map
            .unit_base(victim)
            .is_some_and(|u| u.unit_state & UNIT_STATE_CAN_NOT_REACT_OR_LOST_CONTROL != 0);
        if v.cannotreact != cannotreact {
            ctx.fail(format!("{tag}: victim cannotreact"));
        }
        let melee = fix
            .map
            .unit_base(victim)
            .and_then(|u| u.melee_victim)
            .map_or(0, |g| fix.guid_to_sym(g).unwrap_or(u32::MAX));
        if v.melee != melee {
            ctx.fail(format!("{tag}: victim melee"));
        }
        if v.casting != fix.map.casts.contains_key(&victim) {
            ctx.fail(format!("{tag}: victim casting"));
        }
        let inarc = fix.map.has_in_arc(victim, caster, std::f32::consts::PI);
        if v.inarc != inarc {
            ctx.fail(format!(
                "{tag}: victim inarc golden {} != real {inarc}",
                v.inarc
            ));
        }
        let faced = fix.map.is_facing_target(caster, victim);
        if v.faced != faced {
            ctx.fail(format!(
                "{tag}: victim faced golden {} != real {faced}",
                v.faced
            ));
        }
        let los = los_unit(fix, caster, victim);
        if v.los != los {
            ctx.fail(format!("{tag}: victim los golden {} != real {los}", v.los));
        }
        let aura8179 = fix
            .map
            .aura_holders(victim)
            .iter()
            .any(|h| h.spell_id == 8179);
        if v.aura8179 != aura8179 {
            ctx.fail(format!("{tag}: victim aura8179"));
        }
        let playerowned = fix.map.pet_owner(victim).is_some_and(|o| o.is_player());
        if v.playerowned != playerowned {
            ctx.fail(format!("{tag}: victim playerowned"));
        }
        // Owned-by fields move with the same flag (603 arm source).
        if let Some(base) = fix.map.unit_base(victim) {
            let want_owner = if v.playerowned {
                fix.p1
            } else {
                ObjectGuid::EMPTY
            };
            let summoned = base
                .world
                .object
                .values()
                .get_guid(offsets::UNIT_FIELD_SUMMONEDBY);
            let charmed = base
                .world
                .object
                .values()
                .get_guid(offsets::UNIT_FIELD_CHARMEDBY);
            if summoned != want_owner || charmed != want_owner {
                ctx.fail(format!("{tag}: victim owned-by fields"));
            }
        }
        if step.req_id != 0 {
            if let Some(entry) = fix.stores.spells.spells.get(&step.req_id) {
                let spellimmune = fix.map.is_immune_to_spell(victim, entry, false);
                if v.spellimmune != spellimmune {
                    ctx.fail(format!("{tag}: victim spellimmune"));
                }
                let damageimmune =
                    fix.map
                        .is_immune_to_damage(victim, 1i32 << entry.school, Some(entry));
                if v.damageimmune != damageimmune {
                    ctx.fail(format!("{tag}: victim damageimmune"));
                }
                let chainhigher = fix.map.chain_rank_compare(victim, entry).0;
                if v.chainhigher != chainhigher {
                    ctx.fail(format!("{tag}: victim chainhigher"));
                }
                // Range predicates recomputed from live components
                // (`cast.rs:910` / `cast.rs:921`).
                if let (Some(cp), Some(vp)) =
                    (fix.map.unit_position(caster), fix.map.unit_position(victim))
                {
                    let dist =
                        ((cp.x - vp.x).powi(2) + (cp.y - vp.y).powi(2) + (cp.z - vp.z).powi(2))
                            .sqrt();
                    let max = entry.range_max(&fix.stores.spells.tables);
                    let min = entry.range_min(&fix.stores.spells.tables);
                    let r1 = fix.map.bounding_radius_of(caster);
                    let r2 = fix.map.bounding_radius_of(victim);
                    let rangeout = dist > max + r1 + r2;
                    let tooclose = min > 0.0 && dist < min + r1 + r2;
                    if v.rangeout != rangeout {
                        ctx.fail(format!(
                            "{tag}: victim rangeout golden {} != real {rangeout} (dist {dist}, max {max})",
                            v.rangeout
                        ));
                    }
                    if v.tooclose != tooclose {
                        ctx.fail(format!(
                            "{tag}: victim tooclose golden {} != real {tooclose} (dist {dist}, min {min})",
                            v.tooclose
                        ));
                    }
                }
            }
        }
        let mut spells: Vec<u32> = fix
            .map
            .aura_holders(victim)
            .iter()
            .map(|h| h.spell_id)
            .collect();
        spells.sort_unstable();
        let mut want: Vec<u32> = step.holdvictim.iter().map(|h| h.spell).collect();
        want.sort_unstable();
        if spells != want {
            ctx.fail(format!("{tag}: victim holders {spells:?} != {want:?}"));
        }
    }
    // Loot extraction (skinning/pickpocket arms): components
    // re-read live; the verdict pins the real error fns.
    if step.target_unit != 9 {
        if caster.is_player() {
            if let Some(player) = fix.map.player(caster) {
                let skill = Map::skill_value(player, SKILL_SKINNING);
                if step.ctx.skinskill != skill {
                    ctx.fail(format!(
                        "{tag}: skinskill golden {} != real {skill}",
                        step.ctx.skinskill
                    ));
                }
            }
        }
        let cap = fix.stores.player_infos.max_player_level();
        let max = if cap > 60 {
            300 + ((cap - 60) * 75) / 10
        } else {
            cap * 5
        };
        if step.ctx.maxskill != max {
            ctx.fail(format!(
                "{tag}: maxskill golden {} != real {max}",
                step.ctx.maxskill
            ));
        }
        let state = fix.map.loots.get(&victim);
        if step.ctx.skinned != state.is_some_and(|s| s.loot_for_skin) {
            ctx.fail(format!(
                "{tag}: skinned golden {} != real",
                step.ctx.skinned
            ));
        }
        if step.ctx.looted != state.is_none_or(crate::loot::LootState::is_looted) {
            ctx.fail(format!("{tag}: looted golden {} != real", step.ctx.looted));
        }
        // `is_skinnable_by` from its components (deadline map +
        // tap record; our installs never set group taps).
        if let Some(tap) = fix.map.loot_taps.get(&victim) {
            if tap.group_id.is_some() {
                ctx.fail(format!("{tag}: unexpected group tap"));
            }
        }
        let tap_ok = match fix.map.loot_taps.get(&victim) {
            None => false,
            Some(tap) => {
                caster == tap.recipient
                    || (!tap.recipient.is_empty()
                        && fix.map.pet_owner(tap.recipient) == Some(caster))
            }
        };
        let by = fix
            .map
            .skinning_for_others
            .get(&victim)
            .is_none_or(|until| u64::from(fix.map.now_ms) >= *until)
            || tap_ok;
        if step.ctx.skinnableby != by {
            ctx.fail(format!(
                "{tag}: skinnableby golden {} != real {by}",
                step.ctx.skinnableby
            ));
        }
        let is_creature = victim.is_creature() && fix.map.creatures.contains_key(&victim);
        // Skin/pick model inputs only read on loot-fx rows (other
        // steps carry base defaults the arms never see).
        let skin_row = matches!(step.req_id, 91063 | 91066);
        let pick_row = matches!(step.req_id, 91064 | 91066);
        if skin_row && step.ctx.skinvictim != is_creature {
            ctx.fail(format!("{tag}: skinvictim golden {}", step.ctx.skinvictim));
        }
        let pick_exists = fix.map.creatures.contains_key(&victim);
        if pick_row && step.ctx.pickexists != pick_exists {
            ctx.fail(format!("{tag}: pickexists golden {}", step.ctx.pickexists));
        }
        let pick_owned = fix.map.pet_owner(victim).is_some_and(|o| o.is_player());
        if pick_row && step.ctx.pickowned != pick_owned {
            ctx.fail(format!("{tag}: pickowned golden {}", step.ctx.pickowned));
        }
        // Template inputs only read on creature victims (the arm
        // fails at `exists` first otherwise).
        if pick_row && is_creature {
            if let Some(creature) = fix.map.creatures.get(&victim) {
                let loot = fix
                    .stores
                    .creature_templates
                    .get(creature.info.entry)
                    .map_or(0, |t| t.pickpocket_loot_id);
                if step.ctx.pickloot != loot {
                    ctx.fail(format!(
                        "{tag}: pickloot golden {} != real {loot}",
                        step.ctx.pickloot
                    ));
                }
                if step.ctx.picktype != creature.info.creature_type {
                    ctx.fail(format!(
                        "{tag}: picktype golden {} != real {}",
                        step.ctx.picktype, creature.info.creature_type
                    ));
                }
            }
        }
    }
    // Pet aliveness (dead-pet arm input).
    if step.ctx.pet != 0 {
        match fix.sym_to_guid(step.ctx.pet) {
            Ok(pet) => {
                let alive = fix.map.unit_base(pet).is_some_and(|u| u.is_alive());
                if step.ctx.petalive != alive {
                    ctx.fail(format!("{tag}: petalive golden {}", step.ctx.petalive));
                }
            }
            Err(err) => ctx.fail(format!("{tag}: {err}")),
        }
    }
    // AV extraction (shredder gate inputs): BG presence, team
    // owners, owner-pet entries.
    let in_av = fix.map.bg.as_ref().is_some_and(|b| b.bg_type_id == 1);
    if step.ctx.av != in_av {
        ctx.fail(format!("{tag}: av golden {} != real {in_av}", step.ctx.av));
    }
    if step.ctx.av {
        for i in 0..2 {
            let want_owner = step.ctx.avowners.get(i).copied().unwrap_or(0);
            let live_owner = match fix.map.bg.as_ref().map(|b| &b.kind) {
                Some(crate::battlegrounds::BgKind::Av(av)) => av.shredder_owners[i],
                _ => ObjectGuid::EMPTY,
            };
            match fix.guid_to_sym(live_owner) {
                Ok(sym) if sym == want_owner => {}
                _ => ctx.fail(format!("{tag}: avowners[{i}] golden {want_owner}")),
            }
            let want_pet = step.ctx.avpets.get(i).copied().unwrap_or(-1);
            let live_pet = fix
                .sym_to_guid(want_owner)
                .ok()
                .and_then(|o| fix.map.pet_of(o))
                .and_then(|p| fix.map.object_entry(p))
                .map_or(-1, |e| e as i32);
            if want_pet != live_pet {
                ctx.fail(format!(
                    "{tag}: avpets[{i}] golden {want_pet} != real {live_pet}"
                ));
            }
        }
    }
}

fn check_ranges(ctx: &mut Ctx, fix: &mut Fixture, step: &Step) {
    let tag = here(step);
    let caster = match fix.caster_guid(step.caster_idx) {
        Ok(g) => g,
        Err(_) => return,
    };
    if step.caster_idx == 9 || step.req_id == 0 {
        return;
    }
    let entry = match fix.stores.spells.spells.get(&step.req_id) {
        Some(e) => e.clone(),
        None => return,
    };
    let max = entry.range_max(&fix.stores.spells.tables);
    // Corpse arm (`cast.rs:619` / `cast.rs:622`).
    if step.ctx.corpserange != (max > 0.0) {
        ctx.fail(format!("{tag}: corpsedist range-positive"));
    }
    if step.ctx.corpse {
        if let (Some(cp), Some(q)) = (
            fix.map.unit_position(caster),
            fix.map.corpses.get(&fix.corpse).map(|c| c.world.position()),
        ) {
            let dist = ((cp.x - q.x).powi(2) + (cp.y - q.y).powi(2) + (cp.z - q.z).powi(2)).sqrt();
            let dist_exceeds = max > 0.0 && dist > max + fix.map.bounding_radius_of(caster);
            if step.ctx.corpsedist != dist_exceeds {
                ctx.fail(format!(
                    "{tag}: corpsedist golden {} != real {dist_exceeds} (dist {dist}, max {max})",
                    step.ctx.corpsedist
                ));
            }
        }
        let los = los_corpse(fix, fix.corpse, caster);
        if step.ctx.corpselos != los {
            ctx.fail(format!(
                "{tag}: corpselos golden {} != real {los}",
                step.ctx.corpselos
            ));
        }
    }
    // Destination arm (`cast.rs:788` / `cast.rs:797`).
    if let Some(d) = &step.stance.dest {
        if let Some(cp) = fix.map.unit_position(caster) {
            let (dx, dy, dz) = (d.x as f32, d.y as f32, d.z as f32);
            let dist = ((cp.x - dx).powi(2) + (cp.y - dy).powi(2) + (cp.z - dz).powi(2)).sqrt();
            let dist_exceeds = dist > max + fix.map.bounding_radius_of(caster);
            if step.ctx.destdist != dist_exceeds {
                ctx.fail(format!(
                    "{tag}: destdist golden {} != real {dist_exceeds} (dist {dist}, max {max})",
                    step.ctx.destdist
                ));
            }
        }
        let los = los_point(fix, caster, d.x as f32, d.y as f32, d.z as f32 + 2.0);
        if step.ctx.destlos != los {
            ctx.fail(format!(
                "{tag}: destlos golden {} != real {los}",
                step.ctx.destlos
            ));
        }
    }
    // Skinning range (`cast.rs:460`, 2-D + both radii, no mods here).
    if let Some(vp) = step
        .target_unit
        .ne(&9)
        .then(|| fix.victim_guid(step.target_unit, caster))
        .and_then(Result::ok)
        .and_then(|v| fix.map.unit_position(v))
    {
        if let Some(cp) = fix.map.unit_position(caster) {
            let dist = ((cp.x - vp.x).powi(2) + (cp.y - vp.y).powi(2)).sqrt();
            let victim = fix.victim_guid(step.target_unit, caster).unwrap_or(caster);
            let r1 = fix.map.bounding_radius_of(caster);
            let r2 = fix.map.bounding_radius_of(victim);
            let dist_exceeds = dist > max + r1 + r2;
            if step.ctx.skindist != dist_exceeds {
                ctx.fail(format!(
                    "{tag}: skindist golden {} != real {dist_exceeds} (dist {dist}, max {max})",
                    step.ctx.skindist
                ));
            }
        }
    }
    // Pet LOS (`cast.rs:574`).
    if step.ctx.pet != 0 {
        let pet = match fix.sym_to_guid(step.ctx.pet) {
            Ok(g) => g,
            Err(err) => {
                ctx.fail(format!("{tag}: {err}"));
                return;
            }
        };
        let los = los_unit(fix, pet, caster);
        if step.ctx.petlos != los {
            ctx.fail(format!(
                "{tag}: petlos golden {} != real {los}",
                step.ctx.petlos
            ));
        }
    }
}

fn build_target(fix: &Fixture, step: &Step) -> Result<CastTarget, String> {
    let caster = fix.caster_guid(step.caster_idx)?;
    let victim = fix.victim_guid(step.target_unit, caster)?;
    match step.target_kind.as_str() {
        "self" => Ok(CastTarget::SelfCast),
        "unit" => Ok(CastTarget::Unit(victim)),
        "dest" => Ok(CastTarget::Dest(Position::new(
            step.target_xyz.0 as f32,
            step.target_xyz.1 as f32,
            step.target_xyz.2 as f32,
            0.0,
        ))),
        "corpse" => Ok(CastTarget::Corpse(fix.corpse)),
        "item" => Ok(CastTarget::Item(ObjectGuid::new(
            mangos_guid::HighGuid::ITEM,
            7701,
        ))),
        other => Err(format!("bad target kind '{other}'")),
    }
}

fn build_opts(step: &Step) -> CastOptions {
    CastOptions {
        triggered: step.opts.triggered,
        triggered_by_aura: step.opts.byaura,
        skip_known: step.opts.skipknown,
        cast_item: if step.opts.itementry == 0 {
            None
        } else {
            Some(CastItemCtx {
                item_guid: 0,
                item_entry: step.opts.itementry,
            })
        },
        triggered_by_aura_spell: step.opts.byauraspell,
        triggered_by_spell: step.opts.byspell,
        custom_base_points: [None, None, None],
    }
}

fn check_script(ctx: &mut Ctx, fix: &mut Fixture, step: &Step, target: &CastTarget) {
    let tag = here(step);
    if step.req_id == 0 {
        if step.ctx.script != -1 {
            ctx.fail(format!(
                "{tag}: unknown-req script echo {}",
                step.ctx.script
            ));
        }
        return;
    }
    let entry = match fix.stores.spells.spells.get(&step.req_id) {
        Some(e) => e.clone(),
        None => {
            ctx.fail(format!("{tag}: requested {} not installed", step.req_id));
            return;
        }
    };
    let caster = match fix.caster_guid(step.caster_idx) {
        Ok(g) => g,
        Err(_) => return,
    };
    // The script verdict is re-read by calling the real dispatch
    // with the same inputs (extraction, not reimplementation).
    let verdict = fix
        .map
        .spell_script_on_check_cast(caster, &entry, *target)
        .map_or(-1, |code| code as i32);
    if step.ctx.script != verdict {
        ctx.fail(format!(
            "{tag}: script golden {} != real {verdict}",
            step.ctx.script
        ));
    }
}

fn check_step(ctx: &mut Ctx, fix: &mut Fixture, step: &Step) {
    let tag = here(step);
    *ctx.per_trace.entry(step.trace.clone()).or_insert(0) += 1;
    if let Err(err) = install_step(ctx, fix, step) {
        ctx.fail(format!("{tag}: install: {err}"));
        return;
    }
    check_fixture(ctx, fix, step);
    check_ranges(ctx, fix, step);
    let target = match build_target(fix, step) {
        Ok(t) => t,
        Err(err) => {
            ctx.fail(format!("{tag}: {err}"));
            return;
        }
    };
    check_script(ctx, fix, step, &target);
    let caster = match fix.caster_guid(step.caster_idx) {
        Ok(g) => g,
        Err(err) => {
            ctx.fail(format!("{tag}: {err}"));
            return;
        }
    };
    let opts = build_opts(step);
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(caster, step.req_id, target, opts);
    let want = step.gate.as_str();
    let ok = match (&outcome, want) {
        (CastOutcome::Started, "allow") => true,
        (CastOutcome::UnknownSpell, "unknown") => true,
        (CastOutcome::Failed(code), w) if w.strip_prefix("deny:") == Some(&code.to_string()) => {
            true
        }
        _ => false,
    };
    if !ok {
        ctx.fail(format!("{tag}: golden {want} != real {outcome:?}"));
    }
    // Cast-result pins (`cast.rs` fail closure,
    // `cast.rs` success send,
    // `cooldown.rs:send_cast_result`): denies emit exactly one
    // packet with a player caster — triggered denies included
    // (EXC-GAT-29 CLOSED: C++ `Spell.cpp:4530` silences ONLY
    // `OK + triggered`). Allows emit the success close only
    // when non-triggered with a live caster: triggered allows
    // stay silent (the execute-path `!cast.triggered` guard),
    // and allows from a DEAD caster emit none —
    // `execute_cast` returns early for dead non-triggered
    // casters before the success send.
    // (Residual: whether C++ would send GO + the success close
    // for a dead bypass-cast is unstageable there — passives
    // are never player-cast — so the DRT records current Rust
    // execution, and pins only the verdict here.) Denies
    // carry the REQUESTED id; allows carry the EFFECTIVE
    // (post-downrank) id plus code 0 (success close); unknown
    // spells emit none. Wire shape
    // (`Spell.cpp:4536-4576`, the EXC-GAT-29 shape half): allows
    // are the 5-byte OK shape (`u32 id + u8 0`); denies are 6-byte
    // (`u32 id + 02 + problem`) with passive rows sending 23 for
    // any verdict, except `NOT_READY + COOLDOWN_ON_EVENT` rows,
    // which append the `u32` stored permanent-hold flag
    // (present ? flag : false; 10 bytes), and `ex2 0x80` rows,
    // which collapse to the OK shape.
    let mut results = Vec::new();
    for event in fix.map.drain_events() {
        if let crate::map::MapEvent::Packet { packet, .. } = event {
            if packet.opcode() == op::SMSG_CAST_RESULT {
                results.push(packet.body().to_vec());
            }
        }
    }
    // Next-swing allows queue without executing (`GetCurrentContainer`,
    // `Spell.cpp:7676-7679` → `CURRENT_MELEE_SPELL`; JEF-474): the
    // queue-time cast emits no cast-result — the success close rides
    // the fire-time `cast()`. The golden verdict stays `allow`; only
    // this packet pin is exempt for next-swing rows.
    let next_swing = fix
        .map
        .stores
        .spells
        .get(step.req_id)
        .is_some_and(|spell| spell.attributes & (0x0000_0400 | 0x0000_0004) != 0);
    let expect_packet = caster.is_player()
        && want != "unknown"
        && (want != "allow" || (step.caster.alive && !step.opts.triggered && !next_swing));
    if expect_packet {
        if results.len() != 1 {
            ctx.fail(format!("{tag}: {} cast-result packets", results.len()));
        } else {
            let body = &results[0];
            let id = match body.as_slice() {
                [a, b, c, d, ..] => u32::from_le_bytes([*a, *b, *c, *d]),
                _ => {
                    ctx.fail(format!("{tag}: cast-result len {}", body.len()));
                    u32::MAX
                }
            };
            let want_id = if want == "allow" {
                step.eff_id
            } else {
                step.req_id
            };
            if id != want_id {
                ctx.fail(format!(
                    "{tag}: cast-result id {id} != {} {}",
                    if want == "allow" {
                        "effective"
                    } else {
                        "requested"
                    },
                    want_id
                ));
            }
            if want == "allow" {
                if body.len() != 5 {
                    ctx.fail(format!("{tag}: cast-result len {}", body.len()));
                } else if body[4] != 0 {
                    ctx.fail(format!("{tag}: cast-result status {} != 0", body[4]));
                }
            } else {
                let deny_code: u8 = match want.strip_prefix("deny:").unwrap_or("?").parse() {
                    Ok(code) => code,
                    Err(_) => {
                        ctx.fail(format!("{tag}: cast-result unparseable gate {want}"));
                        return;
                    }
                };
                let passive = step.req_row.attr & 0x40 != 0;
                let dnr = step.req_row.ex2 & 0x80 != 0;
                let on_event = step.req_row.attr & 0x0200_0000 != 0;
                if dnr {
                    if body.len() != 5 {
                        ctx.fail(format!("{tag}: cast-result len {}", body.len()));
                    } else if body[4] != 0 {
                        ctx.fail(format!(
                            "{tag}: cast-result collapse status {} != 0",
                            body[4]
                        ));
                    }
                } else if deny_code == 60 && on_event {
                    if body.len() != 10 {
                        ctx.fail(format!("{tag}: cast-result len {}", body.len()));
                    } else {
                        if body[4] != 2 || body[5] != 60 {
                            ctx.fail(format!(
                                "{tag}: cast-result status/problem {:02x?} != [02, 3c]",
                                &body[4..6]
                            ));
                        }
                        let mut want_perm = 0u32;
                        for row in &step.store {
                            let Ok(cg) = fix.sym_to_guid(row.caster) else {
                                continue;
                            };
                            if cg == caster
                                && row.key == step.req_id
                                && (row.perm || row.expiry > step.now)
                            {
                                want_perm = u32::from(row.perm);
                            }
                        }
                        if body[6..10] != want_perm.to_le_bytes() {
                            ctx.fail(format!(
                                "{tag}: cast-result perm {:02x?} != {want_perm:08x}",
                                &body[6..10]
                            ));
                        }
                    }
                } else {
                    let want_problem = if passive { 23 } else { deny_code };
                    if body.len() != 6 {
                        ctx.fail(format!("{tag}: cast-result len {}", body.len()));
                    } else {
                        if body[4] != 2 {
                            ctx.fail(format!("{tag}: cast-result status {} != 2", body[4]));
                        }
                        if body[5] != want_problem {
                            ctx.fail(format!(
                                "{tag}: cast-result problem {} != {want_problem}",
                                body[5]
                            ));
                        }
                    }
                }
            }
        }
    } else if !results.is_empty() {
        ctx.fail(format!(
            "{tag}: unexpected {} cast-result packet(s) for {want} (triggered {})",
            results.len(),
            step.opts.triggered
        ));
    }
    ctx.hit("smoke", step);
    check_pins(ctx, step);
}

fn check_pins(ctx: &mut Ctx, step: &Step) {
    let here = here(step);
    // EXC-GAT-1 CLOSED (405-C1): triggered casts skip the
    // control flags (smoke:6 allows).
    if step.trace == "smoke" && step.idx == 6 {
        if step.gate != "allow" || !step.opts.triggered {
            ctx.fail(format!("{here}: EXC-GAT-1: gate {}", step.gate));
        }
        ctx.hit("exc-gat-1", step);
    }
    // EXC-GAT-2 CLOSED (405-GAT-2): the split sequences
    // slot -> spell-CD -> dead -> GCD. dead:0 denies 19
    // (dead beats an active GCD); dead:1 denies 97
    // (an occupied slot beats dead).
    if step.trace == "dead" && step.idx == 0 {
        if step.gate != "deny:19" || step.caster.gcd <= step.now {
            ctx.fail(format!("{here}: EXC-GAT-2: gate {}", step.gate));
        }
        ctx.hit("exc-gat-2", step);
    }
    if step.trace == "dead" && step.idx == 1 {
        if step.gate != "deny:97" || !step.caster.slot {
            ctx.fail(format!("{here}: EXC-GAT-2: gate {}", step.gate));
        }
        ctx.hit("exc-gat-2", step);
    }
    // EXC-GAT-3 CLOSED (405-C1): cooldown wins over control
    // (control:7 reads 60).
    if step.trace == "control" && step.idx == 7 {
        if step.gate != "deny:60" || step.caster.gcd <= step.now {
            ctx.fail(format!("{here}: EXC-GAT-3: gate {}", step.gate));
        }
        ctx.hit("exc-gat-3", step);
    }
    // EXC-GAT-9: dead + triggered passes the dead gate.
    if step.trace == "smoke" && step.idx == 3 {
        if step.gate != "allow" || step.caster.alive || !step.opts.triggered {
            ctx.fail(format!("{here}: EXC-GAT-9: gate {}", step.gate));
        }
        ctx.hit("exc-gat-9", step);
    }
    // EXC-GAT-10 unknown-drop CLOSED (407a): plain untaught
    // drops silently, triggered untaught allows.
    if step.trace == "smoke" && step.idx == 9 {
        if step.gate != "unknown" || step.caster.knows {
            ctx.fail(format!("{here}: EXC-GAT-10: gate {}", step.gate));
        }
        ctx.hit("exc-gat-10", step);
    }
    if step.trace == "known" && step.idx == 2 {
        if step.gate != "allow" || step.caster.knows || !step.opts.triggered {
            ctx.fail(format!("{here}: EXC-GAT-10: gate {}", step.gate));
        }
        ctx.hit("exc-gat-10", step);
    }
    // EXC-GAT-12 CLOSED (408-GAT-12): an occupied
    // non-channeled slot reads 97 (channeled/GO
    // skips are probe-only).
    if step.trace == "smoke" && step.idx == 11 {
        if step.gate != "deny:97" || !step.caster.slot {
            ctx.fail(format!("{here}: EXC-GAT-12: gate {}", step.gate));
        }
        ctx.hit("exc-gat-12", step);
    }
    // Required: occupied slot + triggered passes.
    if step.trace == "slot" && step.idx == 0 {
        if step.gate != "allow" || !step.caster.slot || !step.opts.triggered {
            ctx.fail(format!("{here}: slot-triggered-skip: gate {}", step.gate));
        }
        ctx.hit("slot-triggered-skip", step);
    }
    // EXC-GAT-13 + 407b handler drop: passive client-path casts drop
    // silent before reaching GCD (the GCD arm itself keeps no passive
    // exemption — now internal-only, unpinned by goldens since L2 moved
    // to pet-76 for the suppression handoff).
    if step.trace == "gcdcd" && step.idx == 8 {
        if step.gate != "unknown" || step.req_row.attr & 0x40 == 0 {
            ctx.fail(format!("{here}: EXC-GAT-13: gate {}", step.gate));
        }
        ctx.hit("exc-gat-13", step);
    }
    // EXC-GATE-7 CLOSED (JEF-559): the on-event GCD row denies
    // 23 (`:5502`); the by-aura non-on-event GCD row stays 60
    // (the GCD half has no by-aura term).
    if step.trace == "gcdcd" && step.idx == 4 {
        if step.gate != "deny:23" {
            ctx.fail(format!("{here}: EXC-GATE-7: gate {}", step.gate));
        }
        ctx.hit("exc-gate-7", step);
    }
    if step.trace == "gcdcd" && step.idx == 5 {
        if step.gate != "deny:60" {
            ctx.fail(format!("{here}: EXC-GATE-7: gate {}", step.gate));
        }
        ctx.hit("exc-gate-7", step);
    }
    // EXC-GATE-11: the gate keys any caster (creature gated).
    if step.trace == "gcdcd" && step.idx == 7 {
        if step.gate != "deny:60" || step.caster_idx != 1 {
            ctx.fail(format!("{here}: EXC-GATE-11: gate {}", step.gate));
        }
        ctx.hit("exc-gate-11", step);
    }
    // EXC-GAT-4 CLOSED (405-GAT-4): targets run before combo
    // (the friendly victim fails the enemy mode with 10).
    if step.trace == "combo" && step.idx == 11 {
        if step.gate != "deny:10" || !step.victim.isplayer {
            ctx.fail(format!("{here}: EXC-GAT-4: gate {}", step.gate));
        }
        ctx.hit("exc-gat-4", step);
    }
    // EXC-GAT-5 CLOSED (410-GAT-5): triggered casts skip
    // the combo gate (C++ `CheckPower` :7105-7106
    // early-out; `!triggered`-only, no by-aura half).
    if step.trace == "combo" && step.idx == 10 {
        if step.gate != "allow" || !step.opts.triggered {
            ctx.fail(format!("{here}: EXC-GAT-5: gate {}", step.gate));
        }
        ctx.hit("exc-gat-5", step);
    }
    // EXC-GAT-6 CLOSED (410-GAT-6): the combo gate
    // reads combo-target only (C++ `CheckPower` :7108);
    // the overpower window is enforced by
    // `update_reactives` expiry clearing
    // (`Unit.cpp:9496-9537`). Off-victim still denies
    // `BAD_TARGETS` (5); on-victim allows with a
    // mismatched (7) or expired (8) mark.
    if step.trace == "combo" && (step.idx == 5 || step.idx == 7 || step.idx == 8) {
        let want = if step.idx == 5 { "deny:10" } else { "allow" };
        if step.gate != want || step.caster.class != 1 {
            ctx.fail(format!("{here}: EXC-GAT-6: gate {}", step.gate));
        }
        ctx.hit("exc-gat-6", step);
    }
    // EXC-GAT-7 CLOSED (408-GAT-7): maintained-flag
    // below-20% predicate (at-threshold, zero-max, and
    // triggered all deny).
    if step.trace == "aura20" && (step.idx == 2 || step.idx == 3 || step.idx == 5) {
        if step.gate != "deny:10" || step.req_row.aurastate != 2 {
            ctx.fail(format!("{here}: EXC-GAT-7: gate {}", step.gate));
        }
        ctx.hit("exc-gat-7", step);
    }
    // EXC-GAT-8 CLOSED (408-GAT-8): behind runs post-xor
    // (the hostile-pair 10 beats 51 on the friendly
    // victim); the mode-1 custom-flag row still denies
    // 51 via the (G) gate.
    if step.trace == "behind" && (step.idx == 7 || step.idx == 10) {
        let want = if step.idx == 10 { "deny:10" } else { "deny:51" };
        if step.gate != want || (step.idx == 10 && !step.victim.isplayer) {
            ctx.fail(format!("{here}: EXC-GAT-8: gate {}", step.gate));
        }
        ctx.hit("exc-gat-8", step);
    }
    // EXC-GAT-11 CLOSED (405-GAT-11): the pending miss
    // fails in-block (both pairs deny 43: friendly :9 and
    // hostile :10; the hostile-pair 10 no longer masks it).
    if step.trace == "downrank" && (step.idx == 9 || step.idx == 10) {
        if step.gate != "deny:43" {
            ctx.fail(format!("{here}: EXC-GAT-11: gate {}", step.gate));
        }
        ctx.hit("exc-gat-11", step);
    }
    // EXC-GAT-14: per-level term at rank 0 (19 fails, 20 passes).
    if step.trace == "power" && (step.idx == 10 || step.idx == 11) {
        let want = if step.idx == 10 { "deny:77" } else { "allow" };
        if step.gate != want {
            ctx.fail(format!("{here}: EXC-GAT-14: gate {}", step.gate));
        }
        ctx.hit("exc-gat-14", step);
    }
    // EXC-GAT-15 CLOSED (unknown-power half by 406-GAT-15;
    // health `<=`/CASTER_AURASTATE + creature exemption by
    // 580): health-pool costs fail CASTER_AURASTATE on `<=`;
    // unknown power fails DONT_REPORT.
    if step.trace == "power" && (step.idx == 3 || step.idx == 6 || step.idx == 13) {
        let want = if step.idx == 13 { "deny:23" } else { "deny:18" };
        if step.gate != want {
            ctx.fail(format!("{here}: EXC-GAT-15: gate {}", step.gate));
        }
        ctx.hit("exc-gat-15", step);
    }
    // EXC-GAT-16 (narrowed by GAT-16a: the cast-item head runs
    // only with a cast item; master slot-0 row allows with no
    // further item gate).
    if step.trace == "reagent" && step.idx == 9 {
        if step.gate != "allow" {
            ctx.fail(format!("{here}: EXC-GAT-16: gate {}", step.gate));
        }
        ctx.hit("exc-gat-16", step);
    }
    // EXC-GAT-20 CLOSED: xor-proxy hostility per the C++
    // explicit sets (enemy mode passes on the hostile
    // humanoid; friend mode fails 10 on it — the friend leg
    // moved to explicit:19 since downrank:10 now denies 43
    // via the in-block LOWLEVEL miss; 53/35/pet arms pinned
    // by the live GAT-20 probes).
    if (step.trace == "combo" && step.idx == 3) || (step.trace == "explicit" && step.idx == 19) {
        let want = if step.trace == "combo" {
            "allow"
        } else {
            "deny:10"
        };
        if step.gate != want {
            ctx.fail(format!("{here}: EXC-GAT-20: gate {}", step.gate));
        }
        ctx.hit("exc-gat-20", step);
    }
    // EXC-GAT-29 CLOSED (414-suppression): packet shape reps
    // (code-0 allow, coded deny).
    if (step.trace == "downrank" && step.idx == 0) || (step.trace == "combo" && step.idx == 4) {
        let want = if step.trace == "downrank" {
            "allow"
        } else {
            "deny:70"
        };
        if step.gate != want {
            ctx.fail(format!("{here}: EXC-GAT-29: gate {}", step.gate));
        }
        ctx.hit("exc-gat-29", step);
    }
    // EXC-GAT-30/31/32/33: absent C++ arms fire nothing and
    // the single check suffices (full-pipeline allow).
    if step.trace == "downrank" && step.idx == 0 {
        if step.gate != "allow" {
            ctx.fail(format!("{here}: EXC-GAT-30-33: gate {}", step.gate));
        }
        for pin in ["exc-gat-30", "exc-gat-31", "exc-gat-32", "exc-gat-33"] {
            ctx.hit(pin, step);
        }
    }
    // Shape deny arms: stance-not 61, act-shifted 61/86,
    // mask-miss 86, unshifted 86.
    if step.trace == "shape" && [1, 3, 4, 5, 7].contains(&step.idx) {
        let want = if step.idx == 1 || step.idx == 3 {
            "deny:61"
        } else {
            "deny:86"
        };
        if step.gate != want {
            ctx.fail(format!("{here}: shape-deny-arms: gate {}", step.gate));
        }
        ctx.hit("shape-deny-arms", step);
    }
    // Shape pass arms: mask hit, unknown form, ex2 bypass,
    // stance-form, talent-learn, triggered skip.
    if step.trace == "shape" && [0, 2, 6, 8, 9, 10].contains(&step.idx) {
        if step.gate != "allow" {
            ctx.fail(format!("{here}: shape-pass-arms: gate {}", step.gate));
        }
        ctx.hit("shape-pass-arms", step);
    }
    // Power boundaries: flat 99/100 plus the percent splits
    // (health rows 6/7 fail CASTER_AURASTATE under 580).
    if step.trace == "power" && [0, 1, 4, 5, 6, 7, 8, 9].contains(&step.idx) {
        let want = if step.idx == 6 || step.idx == 7 {
            "deny:18"
        } else if step.idx % 2 == 0 {
            "deny:77"
        } else {
            "allow"
        };
        if step.gate != want {
            ctx.fail(format!("{here}: power-boundaries: gate {}", step.gate));
        }
        ctx.hit("power-boundaries", step);
    }
    // Power use-all-mana basis.
    if step.trace == "power" && step.idx == 2 {
        if step.gate != "allow" {
            ctx.fail(format!("{here}: power-useall: gate {}", step.gate));
        }
        ctx.hit("power-useall", step);
    }
    // Power item/triggered skips (GAT-16a: the item leg runs the
    // cast-item head and denies 40 on the absent entry; the
    // triggered leg still skips).
    if step.trace == "power" && (step.idx == 18 || step.idx == 19) {
        let want = if step.idx == 18 { "deny:40" } else { "allow" };
        if step.gate != want {
            ctx.fail(format!("{here}: power-skips: gate {}", step.gate));
        }
        ctx.hit("power-skips", step);
    }
    // Power COST mods: flat/pct boundaries and use-all+flat.
    if step.trace == "power" && [14, 15, 16, 17, 20].contains(&step.idx) {
        let want = if step.idx == 15 || step.idx == 17 {
            "allow"
        } else {
            "deny:77"
        };
        if step.gate != want {
            ctx.fail(format!("{here}: power-mods: gate {}", step.gate));
        }
        ctx.hit("power-mods", step);
    }
    // Power negative-flat floor at zero (allows on empty pool).
    if step.trace == "power" && step.idx == 12 {
        if step.gate != "allow" {
            ctx.fail(format!("{here}: power-floor: gate {}", step.gate));
        }
        ctx.hit("power-floor", step);
    }
    // Reagent 40 / totem 38 arms (incl. the triggered master
    // that pays its own reagents).
    if step.trace == "reagent" && [0, 2, 7].contains(&step.idx) {
        let want = if step.idx == 2 { "deny:38" } else { "deny:40" };
        if step.gate != want {
            ctx.fail(format!("{here}: reagent-arms: gate {}", step.gate));
        }
        ctx.hit("reagent-arms", step);
    }
    // Reagent skips: counts met, totem met, creature,
    // triggered masters (reagent:4 passive moved to the 407b handler
    // drop — `unknown`, no longer reaching reagents).
    if step.trace == "reagent" && [1, 3, 5, 6, 8, 9].contains(&step.idx) {
        if step.gate != "allow" {
            ctx.fail(format!("{here}: reagent-skips: gate {}", step.gate));
        }
        ctx.hit("reagent-skips", step);
    }
    // Combo arms: creature skip, no-bit skip, explicit-A35,
    // rogue mismatch.
    if step.trace == "combo" && [0, 1, 2, 4].contains(&step.idx) {
        let want = if step.idx == 0 || step.idx == 1 {
            "allow"
        } else {
            "deny:70"
        };
        if step.gate != want {
            ctx.fail(format!("{here}: combo-arms: gate {}", step.gate));
        }
        ctx.hit("combo-arms", step);
    }
    // Combo warrior on-victim allows (the gate reads
    // combo-target only: 7/8 allow with a mismatched or
    // expired mark, 410-GAT-6).
    if step.trace == "combo" && [6, 7, 8, 9].contains(&step.idx) {
        if step.gate != "allow" {
            ctx.fail(format!("{here}: combo-wlive: gate {}", step.gate));
        }
        ctx.hit("combo-wlive", step);
    }
    // Aura-state passes: no-requirement skip, below-threshold.
    if step.trace == "aura20" && (step.idx == 0 || step.idx == 1) {
        if step.gate != "allow" {
            ctx.fail(format!("{here}: aura20-pass: gate {}", step.gate));
        }
        ctx.hit("aura20-pass", step);
    }
    // Aura-state self-target 9.
    if step.trace == "aura20" && step.idx == 4 {
        if step.gate != "deny:9" {
            ctx.fail(format!("{here}: aura20-self9: gate {}", step.gate));
        }
        ctx.hit("aura20-self9", step);
    }
    // Behind arc arms: quiet skip, arc deny, custom deny,
    // ex2-off pass.
    if step.trace == "behind" && [0, 1, 7, 8].contains(&step.idx) {
        let want = if step.idx == 0 || step.idx == 8 {
            "allow"
        } else {
            "deny:51"
        };
        if step.gate != want {
            ctx.fail(format!("{here}: behind-arms: gate {}", step.gate));
        }
        ctx.hit("behind-arms", step);
    }
    // Behind creature-facing deny (melee victim, no incap).
    if step.trace == "behind" && step.idx == 3 {
        if step.gate != "deny:51" || step.victim.melee == 0 {
            ctx.fail(format!("{here}: behind-melee: gate {}", step.gate));
        }
        ctx.hit("behind-melee", step);
    }
    // Behind incapacitation allows.
    if step.trace == "behind" && [2, 4, 5, 6, 9].contains(&step.idx) {
        if step.gate != "allow" {
            ctx.fail(format!("{here}: behind-allows: gate {}", step.gate));
        }
        ctx.hit("behind-allows", step);
    }
    // Downrank swap proof (effective rank walks r3 -> r1).
    if step.trace == "downrank" && step.idx == 0 {
        if step.gate != "allow" || step.eff_id != 91048 {
            ctx.fail(format!("{here}: downrank-swap: gate {}", step.gate));
        }
        ctx.hit("downrank-swap", step);
    }
    // Downrank keep proofs: fast, allow-bit, unranked,
    // triggered, item, non-unit, mid-walk (downrank:2 passive moved
    // to the 407b handler drop — `unknown`, no longer reaching
    // downrank).
    if step.trace == "downrank" && [1, 3, 4, 5, 6, 7, 8, 11].contains(&step.idx) {
        let want = if [3, 5, 6].contains(&step.idx) {
            "allow"
        } else if step.idx == 7 {
            // GAT-16a: the item keep-proof now runs the cast-item
            // head and denies 40 on the absent entry.
            "deny:40"
        } else {
            "deny:77"
        };
        if step.gate != want {
            ctx.fail(format!("{here}: downrank-keeps: gate {}", step.gate));
        }
        ctx.hit("downrank-keeps", step);
    }
    // EXC-GAT-17 CLOSED (408-GAT-17): a dead victim of a plain
    // explicit-unit spell fails BAD_TARGETS (10, :5706); death-only
    // shapes on live victims fail 110 (:5593, probe-only).
    if step.trace == "explicit" && step.idx == 2 {
        if step.gate != "deny:10" || step.victim.alive {
            ctx.fail(format!("{here}: EXC-GAT-17: gate {}", step.gate));
        }
        ctx.hit("exc-gat-17", step);
    }
    // EXC-GAT-18 NARROWED (stays open; the full `:5515`
    // port is GAT-30): non-triggered missing-unit shapes
    // (self, dest, corpse against an explicit mode) are
    // mask failures (`BAD_TARGETS`); triggered null-unit
    // shapes skip both guards (probe-only, no golden).
    if step.trace == "explicit" && [26, 27, 28].contains(&step.idx) {
        if step.gate != "deny:10" {
            ctx.fail(format!("{here}: EXC-GAT-18: gate {}", step.gate));
        }
        ctx.hit("exc-gat-18", step);
    }
    // EXC-GAT-19 CLOSED: spell leg fires 103 (explicit:12); the
    // self-unit runs the arm and falls through to 10 (never 109).
    if step.trace == "explicit" && (step.idx == 12 || step.idx == 35) {
        let want = if step.idx == 12 {
            "deny:103"
        } else {
            "deny:10"
        };
        if step.gate != want {
            ctx.fail(format!("{here}: EXC-GAT-19: gate {}", step.gate));
        }
        ctx.hit("exc-gat-19", step);
    }
    // EXC-GAT-21 CLOSED (408-GAT-21): higher-held aura
    // bounces (7), triggered casts included (`:5581` has no
    // exemption); the group-list vote and the
    // shapeshift/mount interrupt arms ride the live GAT-21
    // probes (no golden stages them).
    if step.trace == "bounce" && (step.idx == 1 || step.idx == 2) {
        if step.gate != "deny:7" {
            ctx.fail(format!("{here}: EXC-GAT-21: gate {}", step.gate));
        }
        ctx.hit("exc-gat-21", step);
    }
    // EXC-GAT-22: range predicates stay inputs (generic max arm
    // on the far-clear stance).
    if step.trace == "range" && step.idx == 4 {
        if step.gate != "deny:89" || !step.victim.rangeout {
            ctx.fail(format!("{here}: EXC-GAT-22: gate {}", step.gate));
        }
        ctx.hit("exc-gat-22", step);
    }
    // EXC-GAT-23: combat-range spells take the generic max arm.
    if step.trace == "range" && step.idx == 2 {
        if step.gate != "deny:89" {
            ctx.fail(format!("{here}: EXC-GAT-23: gate {}", step.gate));
        }
        ctx.hit("exc-gat-23", step);
    }
    // EXC-GAT-24 CLOSED (409-24): unset point-blank dest
    // starts via the :7017 skip; non-dest targets skip the arm.
    if step.trace == "dest" && (step.idx == 3 || step.idx == 4) {
        if step.gate != "allow" {
            ctx.fail(format!("{here}: EXC-GAT-24: gate {}", step.gate));
        }
        ctx.hit("exc-gat-24", step);
    }
    // EXC-GAT-25 CLOSED (409-25): the skin arm keeps its
    // planted `deny:89` (corrected generic-max measurement);
    // the deleted corpse range arm falls through to the
    // wall-LOS `deny:42`.
    if (step.trace == "loot" && step.idx == 6) || (step.trace == "resurrect" && step.idx == 2) {
        let want = if step.trace == "loot" {
            "deny:89"
        } else {
            "deny:42"
        };
        if step.gate != want {
            ctx.fail(format!("{here}: EXC-GAT-25: gate {}", step.gate));
        }
        ctx.hit("exc-gat-25", step);
    }
    // EXC-GAT-26: insignia skips every generic gate (dead
    // victim starts) and wins the loot dispatch outright.
    if step.trace == "loot" && (step.idx == 15 || step.idx == 17) {
        if step.gate != "allow" {
            ctx.fail(format!("{here}: EXC-GAT-26: gate {}", step.gate));
        }
        ctx.hit("exc-gat-26", step);
    }
    // EXC-GAT-34 CLOSED: per-effect dispatch (caster-mode
    // effect 0 no longer hides the later unit-mode effect —
    // modes:0 denies 10 on the friendly victim where the
    // collapse allowed).
    if step.trace == "modes" && step.idx == 0 {
        if step.gate != "deny:10" {
            ctx.fail(format!("{here}: EXC-GAT-34: gate {}", step.gate));
        }
        ctx.hit("exc-gat-34", step);
    }
    // Script dispatch: rowed 38/40/46 proceed, rowless 38/40
    // fail closed.
    if step.trace == "explicit" && [0, 1, 32, 33, 34].contains(&step.idx) {
        let want = if step.idx == 1 || step.idx == 33 {
            "deny:10"
        } else {
            "allow"
        };
        if step.gate != want {
            ctx.fail(format!("{here}: explicit-script: gate {}", step.gate));
        }
        ctx.hit("explicit-script", step);
    }
    // Unit LOS: wall-blocked fails, triggered and ignore-LOS
    // skip.
    if step.trace == "explicit" && [3, 4, 5].contains(&step.idx) {
        let want = if step.idx == 3 { "deny:42" } else { "allow" };
        if step.gate != want {
            ctx.fail(format!("{here}: explicit-los: gate {}", step.gate));
        }
        ctx.hit("explicit-los", step);
    }
    // Creature type: mismatch 10/109, match, 8179 bypass, the
    // 603 player-owned exception and mask pass.
    if step.trace == "explicit" && [6, 7, 8, 9, 10, 11].contains(&step.idx) {
        let want = match step.idx {
            7 => "deny:109",
            6 | 10 => "deny:10",
            _ => "allow",
        };
        if step.gate != want {
            ctx.fail(format!("{here}: explicit-ctype: gate {}", step.gate));
        }
        ctx.hit("explicit-ctype", step);
    }
    // Positive immunity: template-mask fire, clean pass,
    // NO_IMMUNITIES bypass, zero-mask pass.
    if step.trace == "explicit" && [12, 13, 14, 15].contains(&step.idx) {
        let want = if step.idx == 12 { "deny:103" } else { "allow" };
        if step.gate != want {
            ctx.fail(format!("{here}: explicit-immune: gate {}", step.gate));
        }
        ctx.hit("explicit-immune", step);
    }
    // Faces-caster: arc-miss 54, arc-hit pass.
    if step.trace == "explicit" && (step.idx == 16 || step.idx == 17) {
        let want = if step.idx == 16 { "deny:54" } else { "allow" };
        if step.gate != want {
            ctx.fail(format!("{here}: explicit-faces: gate {}", step.gate));
        }
        ctx.hit("explicit-faces", step);
    }
    // Hostility census: enemy/friend/chain/raid/raid-class
    // fail on the wrong side, pass on the right one; modes
    // 25/38 skip the xor entirely, and 53 checks as enemy
    // (EXC-GAT-20 CLOSED; 35-hostile denied probe-only,
    // golden modes:4 keeps the 35-friendly allow).
    if step.trace == "explicit" && [18, 19, 20, 21, 22, 23, 24, 25, 29].contains(&step.idx) {
        let want = if [20, 21, 24, 25].contains(&step.idx) {
            "allow"
        } else {
            "deny:10"
        };
        if step.gate != want {
            ctx.fail(format!("{here}: explicit-xor: gate {}", step.gate));
        }
        ctx.hit("explicit-xor", step);
    }
    // Dispatch census: mode 0 behaves caster-targeted, mode 99
    // fails unknown.
    if step.trace == "explicit" && (step.idx == 30 || step.idx == 31) {
        let want = if step.idx == 31 { "deny:145" } else { "allow" };
        if step.gate != want {
            ctx.fail(format!("{here}: explicit-modes: gate {}", step.gate));
        }
        ctx.hit("explicit-modes", step);
    }
    // Self-unit: ctype skipped (xor 10, never 109), enemy xor
    // fails on self.
    if step.trace == "explicit" && (step.idx == 35 || step.idx == 36) {
        if step.gate != "deny:10" {
            ctx.fail(format!("{here}: explicit-self: gate {}", step.gate));
        }
        ctx.hit("explicit-self", step);
    }
    // Facing: combat and custom-face fire, face beats range.
    if step.trace == "range" && [1, 3, 7].contains(&step.idx) {
        if step.gate != "deny:124" {
            ctx.fail(format!("{here}: range-face: gate {}", step.gate));
        }
        ctx.hit("range-face", step);
    }
    // Combat max: near pass, far fail.
    if step.trace == "range" && (step.idx == 0 || step.idx == 2) {
        let want = if step.idx == 2 { "deny:89" } else { "allow" };
        if step.gate != want {
            ctx.fail(format!("{here}: range-max: gate {}", step.gate));
        }
        ctx.hit("range-max", step);
    }
    // Min gate: inside fails, outside passes.
    if step.trace == "range" && (step.idx == 5 || step.idx == 6) {
        let want = if step.idx == 5 { "deny:118" } else { "allow" };
        if step.gate != want {
            ctx.fail(format!("{here}: range-min: gate {}", step.gate));
        }
        ctx.hit("range-min", step);
    }
    // Tail skips: triggered, creature caster (custom-face is
    // player-only), next-swing bypass.
    if step.trace == "range" && [8, 9, 10].contains(&step.idx) {
        if step.gate != "allow" {
            ctx.fail(format!("{here}: range-skips: gate {}", step.gate));
        }
        ctx.hit("range-skips", step);
    }
    // Bounce bookends: no-holder pass, xor beats the vote.
    if step.trace == "bounce" && (step.idx == 0 || step.idx == 3) {
        let want = if step.idx == 3 { "deny:10" } else { "allow" };
        if step.gate != want {
            ctx.fail(format!("{here}: bounce-arms: gate {}", step.gate));
        }
        ctx.hit("bounce-arms", step);
    }
    // Skinning matrix: full pass, flag, rights, skill, skinned,
    // looted, range, triggered bypass, victim, caster.
    if step.trace == "loot" && step.idx <= 9 {
        let want = match step.idx {
            0 | 7 => "allow",
            1 => "deny:116",
            3 => "deny:44",
            6 => "deny:89",
            2 | 4 | 5 => "deny:112",
            _ => "deny:10",
        };
        if step.gate != want {
            ctx.fail(format!("{here}: loot-skin: gate {}", step.gate));
        }
        ctx.hit("loot-skin", step);
    }
    // Pickpocket matrix: fallthrough pass, non-creature, no
    // pockets, loot-id pockets, owned pet.
    if step.trace == "loot" && [10, 11, 12, 13, 14].contains(&step.idx) {
        let want = match step.idx {
            10 | 13 => "allow",
            12 => "deny:114",
            _ => "deny:10",
        };
        if step.gate != want {
            ctx.fail(format!("{here}: loot-pick: gate {}", step.gate));
        }
        ctx.hit("loot-pick", step);
    }
    // Insignia: skip-all pass, non-unit fail, dispatch order.
    if step.trace == "loot" && [15, 16, 17, 18].contains(&step.idx) {
        let want = if step.idx == 15 || step.idx == 17 {
            "allow"
        } else {
            "deny:10"
        };
        if step.gate != want {
            ctx.fail(format!("{here}: loot-insignia: gate {}", step.gate));
        }
        ctx.hit("loot-insignia", step);
    }
    // Resurrect matrix: pass, missing, range-ignored LOS,
    // LOS, unit fallthroughs, effect-113 shape, dead-unit
    // generic (idx 7 reads 10 under 408-GAT-17, `:5706`).
    if step.trace == "resurrect" {
        let want = match step.idx {
            1 => "deny:10",
            2 => "deny:42",
            3 => "deny:42",
            7 => "deny:10",
            _ => "allow",
        };
        if step.gate != want {
            ctx.fail(format!("{here}: resurrect-arms: gate {}", step.gate));
        }
        ctx.hit("resurrect-arms", step);
    }
    // Pet matrix: missing/dead/LOS, by-aura 23s, any-effect
    // shape, triggered no-exemption, mode-5 pass.
    if step.trace == "pet" {
        let want = match step.idx {
            1 | 3 => "deny:23",
            0 | 6 | 8 => "deny:76",
            2 => "deny:101",
            5 => "deny:42",
            _ => "allow",
        };
        if step.gate != want {
            ctx.fail(format!("{here}: pet-arms: gate {}", step.gate));
        }
        ctx.hit("pet-arms", step);
    }
    // Dest matrix (409-24: every stance is y=0-only, hence
    // oracle-unset per Spell.cpp:7017 — all verdicts allow).
    if step.trace == "dest" {
        let want = "allow";
        if step.gate != want {
            ctx.fail(format!("{here}: dest-arms: gate {}", step.gate));
        }
        ctx.hit("dest-arms", step);
    }
    // Mode census: collapse now denies on the friendly
    // victim (EXC-GAT-34 CLOSED) but allows on the hostile
    // in-range one, skip-NONE fail/pass, combo+mode-35,
    // mode-53 friendly (denies 10 since 408-GAT-20: 53
    // checks as explicit-negative).
    if step.trace == "modes" {
        let want = if step.idx == 0 || step.idx == 2 || step.idx == 5 {
            "deny:10"
        } else {
            "allow"
        };
        if step.gate != want {
            ctx.fail(format!("{here}: modes-arms: gate {}", step.gate));
        }
        ctx.hit("modes-arms", step);
    }
    // EXC-GAT-28 CLOSED: the AV shredder gate fails 99
    // on a held shredder (av:2) and skips triggered
    // (av:7) and by-aura (av:8) casts.
    if step.trace == "av" && [2, 7, 8].contains(&step.idx) {
        let want = if step.idx == 2 { "deny:99" } else { "allow" };
        if step.gate != want {
            ctx.fail(format!("{here}: EXC-GAT-28: gate {}", step.gate));
        }
        ctx.hit("exc-gat-28", step);
    }
    // Script dispatch: holy-shock facing/friendly, conflagrate
    // immolate, healthstone store/owner, targets-first order
    // (idx 8 reads 10 under 408-GAT-17, `:5706`).
    if step.trace == "script" {
        let want = match step.idx {
            1 | 4 | 5 | 6 => "allow",
            0 => "deny:124",
            2 => "deny:10",
            3 => "deny:103",
            8 => "deny:10",
            _ => "deny:23",
        };
        if step.gate != want {
            ctx.fail(format!("{here}: script-arms: gate {}", step.gate));
        }
        ctx.hit("script-arms", step);
    }
    // AV matrix: presence, owner/pet/entry gates, team index,
    // triggered/by-aura exemptions, non-player/non-shredder
    // passes (EXC-GAT-28 CLOSED).
    if step.trace == "av" {
        let want = if [2, 6, 11].contains(&step.idx) {
            "deny:99"
        } else {
            "allow"
        };
        if step.gate != want {
            ctx.fail(format!("{here}: av-arms: gate {}", step.gate));
        }
        ctx.hit("av-arms", step);
    }
    // Precedence: dead/control/known/slot/gcd/shape/power/
    // script pairs, earlier failure wins (known wins silently
    // post-407a).
    if step.trace == "precedence" {
        let want = match step.idx {
            0 => "deny:19",
            1 | 2 => "unknown",
            3 | 5 => "deny:97",
            4 | 6 | 7 => "deny:60",
            _ => "allow",
        };
        if step.gate != want {
            ctx.fail(format!("{here}: precedence-arms: gate {}", step.gate));
        }
        ctx.hit("precedence-arms", step);
    }
    // Item casts: known skipped; GCD/shape/slot/reagents run;
    // item-target shapes.
    if step.trace == "itemcast" {
        let want = match step.idx {
            // GAT-16a: idx 1 runs the cast-item head and denies 40
            // on the absent entry (idx 0 already denied 40).
            0 | 1 => "deny:40",
            5 => "allow",
            2 => "deny:60",
            3 => "deny:61",
            4 => "deny:97",
            6 | 8 => "deny:10",
            _ => "deny:10",
        };
        if step.gate != want {
            ctx.fail(format!("{here}: itemcast-arms: gate {}", step.gate));
        }
        ctx.hit("itemcast-arms", step);
    }
    // Triggered matrix: known skips (407a), behind/script
    // run, dead skips.
    if step.trace == "triggered" {
        let want = match step.idx {
            0 => "allow",
            1 => "deny:51",
            2 => "allow",
            _ => "deny:124",
        };
        if step.gate != want {
            ctx.fail(format!("{here}: triggered-arms: gate {}", step.gate));
        }
        ctx.hit("triggered-arms", step);
    }
}

const PINS: [&str; 80] = [
    "smoke",
    "exc-gat-1",
    "exc-gat-2",
    "exc-gat-3",
    "exc-gat-9",
    "exc-gat-10",
    "exc-gat-12",
    "slot-triggered-skip",
    "exc-gat-13",
    "exc-gate-7",
    "exc-gate-11",
    "exc-gat-4",
    "exc-gat-5",
    "exc-gat-6",
    "exc-gat-7",
    "exc-gat-8",
    "exc-gat-11",
    "exc-gat-14",
    "exc-gat-15",
    "exc-gat-16",
    "exc-gat-20",
    "exc-gat-29",
    "exc-gat-30",
    "exc-gat-31",
    "exc-gat-32",
    "exc-gat-33",
    "shape-deny-arms",
    "shape-pass-arms",
    "power-boundaries",
    "power-useall",
    "power-skips",
    "power-mods",
    "power-floor",
    "reagent-arms",
    "reagent-skips",
    "combo-arms",
    "combo-wlive",
    "aura20-pass",
    "aura20-self9",
    "behind-arms",
    "behind-melee",
    "behind-allows",
    "downrank-swap",
    "downrank-keeps",
    "exc-gat-17",
    "exc-gat-18",
    "exc-gat-19",
    "exc-gat-21",
    "exc-gat-22",
    "exc-gat-23",
    "exc-gat-24",
    "exc-gat-25",
    "exc-gat-26",
    "exc-gat-34",
    "explicit-script",
    "explicit-los",
    "explicit-ctype",
    "explicit-immune",
    "explicit-faces",
    "explicit-xor",
    "explicit-modes",
    "explicit-self",
    "range-face",
    "range-max",
    "range-min",
    "range-skips",
    "bounce-arms",
    "loot-skin",
    "loot-pick",
    "loot-insignia",
    "resurrect-arms",
    "pet-arms",
    "dest-arms",
    "modes-arms",
    "exc-gat-28",
    "script-arms",
    "av-arms",
    "precedence-arms",
    "itemcast-arms",
    "triggered-arms",
];

fn print_report(ctx: &Ctx, count: u32) {
    println!("steps: {count}");
    for (trace, n) in &ctx.per_trace {
        println!("  {trace}: {n}");
    }
    for pin in PINS {
        let hits = ctx.pins.get(pin).map_or(0, Vec::len);
        println!("  pin {pin}: {hits}");
    }
}

fn golden_path() -> PathBuf {
    if let Ok(path) = std::env::var("AZEROTH_GOLDENS") {
        return PathBuf::from(path);
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../lean/goldens/gate.jsonl")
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
    match Command::new(&bin).arg("gate").output() {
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
fn lean_gate_traces_match_rust() {
    let path = golden_path();
    let bytes = match std::fs::read(&path) {
        Ok(found) => found,
        Err(err) => panic!("read {}: {err}", path.display()),
    };
    let text = match String::from_utf8(bytes.clone()) {
        Ok(found) => found,
        Err(err) => panic!("goldens not UTF-8: {err}"),
    };
    let trace_filter = std::env::var("AZEROTH_GATE_TRACE").ok();
    let mut steps = Vec::new();
    let mut ctx = Ctx::default();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let id = u32::try_from(steps.len()).unwrap_or(u32::MAX);
        match parse_line(line).and_then(|val| parse_step(id, &val)) {
            Ok(step) => {
                if step.id != id {
                    ctx.fail(format!("line {id}: id field is {}", step.id));
                }
                steps.push(step);
            }
            Err(err) => ctx.fail(err),
        }
    }
    // One fresh machine per trace; steps must run in script order.
    let mut trace_order: Vec<String> = Vec::new();
    for step in &steps {
        if !trace_order.contains(&step.trace) {
            trace_order.push(step.trace.clone());
        }
    }
    for (n, trace) in trace_order.iter().enumerate() {
        if let Some(want) = &trace_filter {
            if want != trace {
                continue;
            }
        }
        let mut fix = setup(u64::try_from(n).unwrap_or(0) + 1);
        for (k, step) in steps.iter().filter(|s| &s.trace == trace).enumerate() {
            let want = u32::try_from(k).unwrap_or(u32::MAX);
            if step.idx != want {
                ctx.fail(format!(
                    "{}: step index {} out of order (want {want})",
                    step.trace, step.idx
                ));
            }
            check_step(&mut ctx, &mut fix, step);
        }
    }
    if trace_filter.is_none() && steps.len() as u32 != EXPECTED_STEPS {
        ctx.fail(format!(
            "expected {EXPECTED_STEPS} steps, got {}",
            steps.len()
        ));
    }
    for pin in PINS {
        if ctx.pins.get(pin).is_none_or(Vec::is_empty) {
            ctx.fail(format!("pin {pin} never hit"));
        }
    }
    print_report(&ctx, steps.len() as u32);
    if trace_filter.is_none() {
        check_stability(&mut ctx, &bytes);
    }
    assert!(
        ctx.fails.is_empty(),
        "{} failure(s):\n{}",
        ctx.fails.len(),
        ctx.fails.join("\n")
    );
}

// ===== Batch-8a runtime RED legs: JEF-405 gating precedence (EXC-GAT-1/2/3/4/11)
// (coordinator-triaged, #[ignore]d for fixer adoption). Unit level
// (`cast_spell`-direct): GAT-1's triggered failure sends (EXC-GAT-29
// CLOSED by 414-suppression), and combo-points have no loopback
// staging; the DRT already pins the
// result byte equal to the outcome, so non-triggered legs assert both.
// Staging mirrors `install_step` exactly (golden trace:step cited per
// leg). Each asserts FIXED behavior; RED pre-fix matches the golden
// lean deny code. =====

/// Batch-8a helper: golden duel stance (caster origin facing +X, victim
/// 5yd out facing back).
fn park_duel(fix: &mut Fixture, caster: ObjectGuid, victim: ObjectGuid) {
    fix.map
        .teleport_unit_within_map(caster, Position::new(0.0, 0.0, 10.0, orient(false)));
    fix.map
        .teleport_unit_within_map(victim, Position::new(5.0, 0.0, 10.0, orient(true)));
}

/// Batch-8a helper: golden known-membership (exactly one spell).
fn teach_only(fix: &mut Fixture, caster: ObjectGuid, spell: u32) {
    let player = fix.map.player_mut(caster).expect("caster player");
    player.deferred.spells.clear();
    player.deferred.spells.push(SpellRow {
        spell,
        active: 1,
        disabled: 0,
    });
}

/// Batch-8a helper: golden class byte (class 1 would route the combo
/// gate to `BAD_TARGETS`, `cast.rs:215`).
fn set_class(fix: &mut Fixture, guid: ObjectGuid, class: u8) {
    fix.map
        .unit_base_mut(guid)
        .expect("unit")
        .values()
        .set_byte(offsets::UNIT_FIELD_BYTES_0, 1, class);
}

/// Batch-8a helper: `SMSG_CAST_RESULT` bodies from drained events (DRT
/// pin shape, `check_step`).
fn cast_result_packets(fix: &mut Fixture) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    for event in fix.map.drain_events() {
        if let crate::map::MapEvent::Packet { packet, .. } = event {
            if packet.opcode() == op::SMSG_CAST_RESULT {
                out.push(packet.body().to_vec());
            }
        }
    }
    out
}

/// Batch-8a helper: slim two-player map over caller-built stores (the
/// reagents leg inserts a custom row; the shared fixtures stay
/// untouched).
fn setup_with_stores(stores: WorldStores, seed: u64) -> Fixture {
    let infos = test_infos();
    let stores = Arc::new(stores);
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(seed),
    );
    let respawns = mangos_world_data::spawn_support::RespawnTimes::default();
    let p1 = materialize(7, &infos).unit.guid();
    map.add_player(materialize(7, &infos), &respawns, 0, 0);
    let p2 = materialize(8, &infos).unit.guid();
    map.add_player(materialize(8, &infos), &respawns, 0, 0);
    let park = Position::new(-50.0, -50.0, 10.0, 0.0);
    let mut summon = |entry: u32| {
        map.summon_creature(entry, park, p1, 0, 0)
            .expect("summon creature")
    };
    let hum = summon(T_HUM);
    let beast = summon(T_BEAST);
    let und = summon(T_UND);
    let crit = summon(T_CRIT);
    let imm = summon(T_IMM);
    let shred = summon(13378);
    let pockets = summon(T_BEAST_POCKETS);
    let shred_a2 = summon(13416);
    map.seed_corpse_counter(1000);
    let corpse_body = Corpse::create(
        1001,
        0,
        0,
        p2,
        CorpseType::ResurrectablePvE,
        Position::new(5.0, 0.0, 10.0, 0.0),
        &CorpseAppearance::default(),
        1_800_000_000,
    );
    let corpse = corpse_body.guid();
    map.add_corpse(corpse_body);
    let bogus_caster = ObjectGuid::new(mangos_guid::HighGuid::PLAYER, 91_091);
    let bogus_victim = ObjectGuid::new(mangos_guid::HighGuid::PLAYER, 91_092);
    let _ = map.drain_events();
    Fixture {
        map,
        stores,
        p1,
        p2,
        hum,
        beast,
        und,
        crit,
        imm,
        shred,
        pockets,
        shred_a2,
        corpse,
        bogus_caster,
        bogus_victim,
    }
}

/// JEF-405 GAT-1 (golden smoke:6): a triggered cast from a stunned
/// caster must be ALLOWED (oracle guards `LoC` with `!m_IsTriggeredSpell`;
/// Rust `cast.rs:56-73` has no exemption). Staging: flags 0x40000,
/// triggered=true, 91001. The silence below is the triggered SUCCESS
/// rule (`OK + triggered`, `Spell.cpp:4530`) — triggered failures
/// send (EXC-GAT-29 CLOSED). RED pre-fix: Failed(100).
#[test]
fn probe_405_gat1_triggered_stun_allows() {
    let mut fix = setup(4051);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0x0004_0000, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91001);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91001,
        CastTarget::Unit(p2),
        CastOptions {
            triggered: true,
            ..Default::default()
        },
    );
    eprintln!("405 GAT-1 smoke:6: stun+triggered => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "triggered cast while stunned must allow; RED pre-fix: Failed(100)"
    );
    assert!(
        cast_result_packets(&mut fix).is_empty(),
        "triggered success emits no cast-result packet (OK + triggered)"
    );
}

/// JEF-405 GAT-2a RESTAGED 434-class (probe-only, no golden): a dead
/// caster with a LIVE SPELL cooldown must fail `NOT_READY` (60) —
/// spell-cooldown-first. Staging: dead + `add_cooldowns` plant on 91059
/// (`recovery_time` 8000, production plant path) + cast 91059.
///
/// SUPERSEDES the triage staging (dead + `gcd_until` 1500 must fail
/// 60): oracle-false — C++ runs the dead check (Spell.cpp:5489-5495)
/// BEFORE the GCD check (:5497-5502), so dead+GCD is 19 in Tier-1
/// (kept as the live `gcd_second` characterization pin + golden
/// dead:0, which stays deny:19). The genuine divergence cell is
/// dead+spell-CD: C++ runs `IsSpellReady` (:5481-5486) BEFORE dead.
/// Correction rides JEF-405 via coordinator. RED pre-fix: Failed(19)
/// (dead gate first).
#[test]
fn probe_405_gat2_dead_caster_cooldown_first() {
    let mut fix = setup(4052);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, false, 60, 100, 100, 0, false).expect("caster dead");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91059);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let entry = fix.stores.spells.get(91059).cloned().expect("91059 row");
    fix.map.add_cooldowns(p1, &entry, &mut Vec::new(), None);
    assert!(
        fix.map.has_cooldown(p1, &entry, None),
        "plant must take: 91059 rec 8000 live at now 0"
    );
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91059,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("405 GAT-2 2a-restaged: dead+spellCD => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_NOT_READY),
        "dead caster with live spell CD must fail 60 (spell-CD first); RED pre-fix: Failed(19)"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][4], 2, "status byte must be 2");
    assert_eq!(packets[0][5], 60, "wire byte must be 60");
}

/// JEF-405 GAT-2 GCD characterization pin (golden dead:0, stays
/// deny:19): a dead caster with live GCD fails `CASTER_DEAD` (19) —
/// dead beats GCD. Staging: dead + `gcd_until` 1500 + 91001 (the
/// superseded 2a staging, kept as the seam's other half). Tier-1:
/// the C++ dead check (Spell.cpp:5489-5495) runs BEFORE the GCD check
/// (:5497-5502). Live pin, never ignored: guards the split with the
/// 60-leg both ways. EXC-GAT-2 CLOSED.
#[test]
fn probe_405_gat2_dead_caster_gcd_second() {
    let mut fix = setup(4059);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, false, 60, 100, 100, 0, false).expect("caster dead");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91001);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    fix.map.unit_base_mut(p1).expect("caster").gcd_until_ms = 1500;
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91001,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("405 GAT-2 char-pin: dead+gcd => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_CASTER_DEAD),
        "dead caster with live GCD must fail 19 (dead beats GCD)"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][4], 2, "status byte must be 2");
    assert_eq!(packets[0][5], 19, "wire byte must be 19");
}

/// JEF-405 GAT-2b (golden dead:1): a dead caster with a cast in the slot
/// (and power 0/100 vs cost 100) must fail `SPELL_IN_PROGRESS` (97) —
/// slot-first. Staging: dead + fabricated slot + 91020. RED pre-fix:
/// Failed(19).
#[test]
fn probe_405_gat2_dead_caster_slot_first() {
    let mut fix = setup(4053);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, false, 60, 100, 100, 0, false).expect("caster dead");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91020);
    set_pools(&mut fix.map, p1, 0, 0, 100, 100, 100).expect("pools");
    fix.map.casts.insert(p1, fabricated_cast(91020, p1));
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91020,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("405 GAT-2 dead:1: dead+slot => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_SPELL_IN_PROGRESS),
        "dead caster with a live slot must fail 97 (slot first); RED pre-fix: Failed(19)"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][4], 2, "status byte must be 2");
    assert_eq!(packets[0][5], 97, "wire byte must be 97");
}

/// JEF-405 GAT-3a (golden control:7): a stunned caster with GCD 1500
/// must fail `NOT_READY` (60) — `LoC` runs near-last, so cooldown fires
/// first. Staging: flags 0x40000 + gcd + 91001. RED pre-fix: Failed(100)
/// (`LoC` 3rd).
#[test]
fn probe_405_gat3_loc_cooldown_first() {
    let mut fix = setup(4054);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0x0004_0000, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91001);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    fix.map.unit_base_mut(p1).expect("caster").gcd_until_ms = 1500;
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91001,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("405 GAT-3 control:7: stun+gcd => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_NOT_READY),
        "stunned caster with live GCD must fail 60 (cooldown first); RED pre-fix: Failed(100)"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][4], 2, "status byte must be 2");
    assert_eq!(packets[0][5], 60, "wire byte must be 60");
}

/// JEF-405 GAT-3b (golden precedence:1): a stunned caster casting an
/// UNKNOWN spell at self must drop SILENTLY — the known gate runs
/// before near-last `LoC` (407a: silent `UnknownSpell`, was 145).
/// Staging: flags 0x40000 + knows=false + `SelfCast` + 91001.
/// RED pre-fix: Failed(100).
#[test]
fn probe_405_gat3_loc_known_first() {
    let mut fix = setup(4055);
    let p1 = fix.p1;
    fix.map.now_ms = 0;
    fix.map
        .teleport_unit_within_map(p1, Position::new(0.0, 0.0, 10.0, orient(false)));
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0x0004_0000, false).expect("caster life");
    set_class(&mut fix, p1, 8);
    fix.map
        .player_mut(p1)
        .expect("caster player")
        .deferred
        .spells
        .clear();
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91001,
        CastTarget::SelfCast,
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("405 GAT-3 precedence:1: stun+unknown self => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::UnknownSpell,
        "stunned unknown self-cast must drop silently (known first); 407a: was Failed(145)"
    );
    let packets = cast_result_packets(&mut fix);
    assert!(
        packets.is_empty(),
        "client unknown must drop silently (0 packets)"
    );
}

/// JEF-405 GAT-4a (golden combo:11): a finisher (91034, ex 0x100000)
/// aimed at a unit that is NOT the combo target must fail `BAD_TARGETS`
/// (10) — targets-first. Staging: `combo_target` = p1 (self) while the
/// target is p2 (friendly: the ENEMY-implicit hostile-pair gate fires
/// 10 once targets run first). Unit level: no combo staging exists in
/// loopback. RED pre-fix: Failed(70) (combo gate first).
#[test]
fn probe_405_gat4_combo_targets_first() {
    let mut fix = setup(4056);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91034);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    fix.map.player_mut(p1).expect("caster player").combo_target = p1;
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91034,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("405 GAT-4 combo:11: finisher off-target => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_BAD_TARGETS),
        "finisher off the combo target must fail 10 (targets first); RED pre-fix: Failed(70)"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][4], 2, "status byte must be 2");
    assert_eq!(packets[0][5], 10, "wire byte must be 10");
}

/// JEF-405 GAT-4b (THEOREM pin, no golden): a reagent spell cast with
/// missing reagents at a DEAD unit target must fail `BAD_TARGETS` (10)
/// — targets-first (code moved 101->10 under 408-GAT-17, `:5706`).
/// Custom row 91999 (reagents 91601 x2 + ENEMY-implicit damage effect)
/// in a store copy. Staging: inventory cleared + p2 dead. RED pre-fix:
/// Failed(40) (reagents gate, `cast.rs:169`, before `check_target`,
/// `:287`).
#[test]
fn probe_405_gat4_reagents_targets_first() {
    let mut stores = trace_stores();
    let mut row = gate_spell(91999);
    row.reagents[0] = I_REAGENT as i32;
    row.reagent_counts[0] = 2;
    row.effects[0] = fx1(2, 6, 0);
    stores.spells.spells.insert(row.id, row);
    let mut fix = setup_with_stores(stores, 4057);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 0, 100, 0, false).expect("victim dead");
    // Death state must read dead (zero health alone does not kill).
    fix.map.unit_base_mut(p2).expect("victim").death_state = DeathState::Dead;
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91999);
    fix.map
        .player_mut(p1)
        .expect("caster player")
        .deferred
        .inventory
        .clear();
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91999,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("405 GAT-4 reagents: missing+dead => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_BAD_TARGETS),
        "reagent-missing cast at a dead target must fail 10 (targets first); RED pre-fix: Failed(40)"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][4], 2, "status byte must be 2");
    assert_eq!(packets[0][5], 10, "wire byte must be 10");
}

/// JEF-405 GAT-4 null-unit skip pin (GAT-18 sub-item, absorbed): a
/// friendly explicit-unit spell (91050, mode 21) cast with a self target
/// (null unit) and insufficient power must fail `NO_POWER` (77) — the
/// unit checks are skipped per `Spell.cpp:5576`, items run, then power
/// decides. Without the skip, targets-first would fail 10 here (the
/// GAT-18 mask arm), flipping downrank:8 77->10. Enemy self
/// (explicit:26) and all dest/corpse/item null-unit shapes fail 10 —
/// the mask-failure half (408-GAT-18; triggered shapes skip).
#[test]
fn probe_405_gat4_null_unit_skip_pins_power() {
    let mut fix = setup(4059);
    let p1 = fix.p1;
    fix.map.now_ms = 0;
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91050);
    set_pools(&mut fix.map, p1, 0, 60, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91050,
        CastTarget::SelfCast,
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("405 GAT-4 null-unit skip: friendly self low-power => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_NO_POWER),
        "friendly self with low power must fail 77 (skip-then-power); without skip: Failed(10)"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][4], 2, "status byte must be 2");
    assert_eq!(packets[0][5], 77, "wire byte must be 77");
}

/// Round-trip pin 1/3 (resurrect + reagents): a resurrect-corpse cast
/// with a passing corpse arm (exists + LOS ignored) but missing
/// reagents must fail `ITEM_NOT_READY` (40) — items run before the
/// resurrect pass. No live spell carries reagents on a resurrect
/// shape, so the fixture row 91996 clones 91067 with reagents x2 and
/// `attributes_ex2` LOS-ignore. RED-before (items skipped): Started.
#[test]
fn probe_405_gat4_resurrect_reagents_pin() {
    let mut stores = trace_stores();
    let mut row = stores.spells.spells[&91067].clone();
    row.id = 91996;
    row.reagents[0] = I_REAGENT as i32;
    row.reagent_counts[0] = 2;
    row.attributes_ex2 = 0x4;
    stores.spells.spells.insert(row.id, row);
    let mut fix = setup_with_stores(stores, 4060);
    let p1 = fix.p1;
    let corpse = fix.corpse;
    fix.map.now_ms = 0;
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91996);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    fix.map
        .player_mut(p1)
        .expect("caster player")
        .deferred
        .inventory
        .clear();
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91996,
        CastTarget::Corpse(corpse),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("405 GAT-4 resurrect+reagents: missing => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_ITEM_NOT_READY),
        "resurrect with missing reagents must fail 40; without items: Started"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][4], 2, "status byte must be 2");
    assert_eq!(packets[0][5], 40, "wire byte must be 40");
}

/// Round-trip pin 2/3 (skinning + reagents): a skinning cast with a
/// passing victim (skinnable crit level 5 in range, skill-0 req
/// negative) but missing reagents must fail `ITEM_NOT_READY` (40).
/// Fixture row 91997 clones 91063 with reagents x2. RED-before: Started.
#[test]
fn probe_405_gat4_skinning_reagents_pin() {
    const UNIT_FLAG_SKINNABLE: u32 = 0x0400_0000;
    let mut stores = trace_stores();
    let mut row = stores.spells.spells[&91063].clone();
    row.id = 91997;
    row.reagents[0] = I_REAGENT as i32;
    row.reagent_counts[0] = 2;
    stores.spells.spells.insert(row.id, row);
    let mut fix = setup_with_stores(stores, 4061);
    let p1 = fix.p1;
    let crit = fix.crit;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, crit);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(
        &mut fix.map,
        crit,
        true,
        5,
        100,
        100,
        UNIT_FLAG_SKINNABLE,
        false,
    )
    .expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91997);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    fix.map
        .player_mut(p1)
        .expect("caster player")
        .deferred
        .inventory
        .clear();
    // Max skinning skill skips the orange try-again roll.
    fix.map
        .player_mut(p1)
        .expect("caster player")
        .deferred
        .skills
        .push(SkillRow {
            skill: SKILL_SKINNING,
            value: 300,
            max: 300,
        });
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91997,
        CastTarget::Unit(crit),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("405 GAT-4 skinning+reagents: missing => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_ITEM_NOT_READY),
        "skinning with missing reagents must fail 40; without items: Started"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][4], 2, "status byte must be 2");
    assert_eq!(packets[0][5], 40, "wire byte must be 40");
}

/// Round-trip pin 3/3 (insignia + reagents): a skin-player-corpse cast
/// on a unit target with missing reagents must fail `ITEM_NOT_READY`
/// (40). Fixture row 91998 clones 91065 with reagents x2. RED-before:
/// Started.
#[test]
fn probe_405_gat4_insignia_reagents_pin() {
    let mut stores = trace_stores();
    let mut row = stores.spells.spells[&91065].clone();
    row.id = 91998;
    row.reagents[0] = I_REAGENT as i32;
    row.reagent_counts[0] = 2;
    stores.spells.spells.insert(row.id, row);
    let mut fix = setup_with_stores(stores, 4062);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91998);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    fix.map
        .player_mut(p1)
        .expect("caster player")
        .deferred
        .inventory
        .clear();
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91998,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("405 GAT-4 insignia+reagents: missing => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_ITEM_NOT_READY),
        "insignia with missing reagents must fail 40; without items: Started"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][4], 2, "status byte must be 2");
    assert_eq!(packets[0][5], 40, "wire byte must be 40");
}

/// JEF-405 GAT-11 (golden downrank:10): casting 91080 (rank 2, lvl 50)
/// at a level-5 creature must fail LOWLEVEL (43) — the in-target-block
/// downrank miss fires before the hostile-pair gate. Staging: hum at
/// level 5 + knows 91080. RED pre-fix: Failed(10) (target gates first,
/// `lowlevel_fail` checked after at `cast.rs:300`).
#[test]
fn probe_405_gat11_downrank_in_target_block() {
    let mut fix = setup(4058);
    let p1 = fix.p1;
    let hum = fix.hum;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, hum);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, hum, true, 5, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91080);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91080,
        CastTarget::Unit(hum),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("405 GAT-11 downrank:10: rank2 at lvl5 => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_LOWLEVEL),
        "downrank miss must fail 43 (in-target-block); RED pre-fix: Failed(10)"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][4], 2, "status byte must be 2");
    assert_eq!(packets[0][5], 43, "wire byte must be 43");
}

/// JEF-405 GAT-11 control: rank-adequate hostile target still fails
/// the hostile-pair gate (10) — the in-block LOWLEVEL arm only fires
/// when no rank qualifies. Same staging as the probe, victim at
/// level 45 (45 + 10 >= 50: fast case, no pending miss).
#[test]
fn fix_405_gat11_adequate_rank_still_hostile() {
    let mut fix = setup(4059);
    let p1 = fix.p1;
    let hum = fix.hum;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, hum);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, hum, true, 45, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91080);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91080,
        CastTarget::Unit(hum),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("405 GAT-11 control: rank2 at lvl45 => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_BAD_TARGETS),
        "adequate rank must not trip LOWLEVEL; hostile pair still fails 10"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][4], 2, "status byte must be 2");
    assert_eq!(packets[0][5], 10, "wire byte must be 10");
}

/// JEF-405 GAT-11 friendly polarity: rank 2 91080 at a level-5
/// player victim fails LOWLEVEL (43) — the in-block miss fires for
/// friendly pairs too (golden downrank:9 stays 43).
#[test]
fn fix_405_gat11_friendly_inadequate_lowlevel() {
    let mut fix = setup(4060);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 5, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91080);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91080,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("405 GAT-11 friendly: rank2 at lvl5 player => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_LOWLEVEL),
        "friendly inadequate rank must fail 43 in-block"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][4], 2, "status byte must be 2");
    assert_eq!(packets[0][5], 43, "wire byte must be 43");
}

/// JEF-405 GAT-11 fallback: a non-unit-arm mode (63 =
/// `LOCATION_UNIT_POSITION`, caster-centered) with a unit target
/// and no qualifying rank fails LOWLEVEL (43) via the deferred
/// fallback. Rank shape rides effect 1 (`APPLY_AURA` friend);
/// mode rides effect 0. Staging: hum level 5 + knows 91995.
/// RED pre-restore: Started (deleting the fallback regressed
/// non-unit-arm Unit+pending to Started).
#[test]
fn fix_405_gat11_nonunit_mode_deferred_fallback() {
    let mut stores = trace_stores();
    for (id, lvl, cost) in [(91994, 40, 10), (91995, 50, 10)] {
        let mut e = gate_spell(id);
        e.custom = 0x004;
        e.spell_level = lvl;
        e.mana_cost = cost;
        e.effects[0] = fx1(effect::APPLY_AURA, 63, 0);
        e.effects[1] = fx1(effect::APPLY_AURA, 21, 0);
        stores.spells.spells.insert(e.id, e);
    }
    for (id, prev, first, rank) in [(91994, 0, 91994, 1), (91995, 91994, 91994, 2)] {
        stores.spells.spell_chains.insert(
            id,
            SpellChainNode {
                prev,
                first,
                rank,
                req: 0,
            },
        );
    }
    let mut fix = setup_with_stores(stores, 4063);
    let p1 = fix.p1;
    let hum = fix.hum;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, hum);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, hum, true, 5, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91995);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91995,
        CastTarget::Unit(hum),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("405 GAT-11 fallback: mode63 rank2 at lvl5 => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_LOWLEVEL),
        "non-unit-arm Unit+pending must fail 43 via the deferred fallback"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][4], 2, "status byte must be 2");
    assert_eq!(packets[0][5], 43, "wire byte must be 43");
}

// JEF-414 packet-shape pins (ARM2, adopted live).
/// JEF-414 ARM2-L0 (JEF-299): a successful instant keeps the 5-byte `OK`
/// shape (`u32 id + u8 0`, `Spell.cpp:4546`) — GREEN both pre/post shape fix.
/// Staging: alive + 91001 `Unit` non-triggered.
#[test]
fn probe_414_arm2_l0_success_ok_shape_stays() {
    let mut fix = setup(41420);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91001);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91001,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("414 ARM2-L0 success => {outcome:?}");
    assert_eq!(outcome, CastOutcome::Started, "clean cast must start");
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0].len(), 5, "OK shape stays 5 bytes");
    assert_eq!(packets[0][4], 0, "status byte must be 0");
    eprintln!("414 ARM2-L0 wire bytes: {:02x?}", packets[0]);
}

/// JEF-414 ARM2-L1 (mirrors golden explicit:3): an `LOS` failure must emit
/// the 6-byte shape (`u32 id + 02 + 2a`, `Spell.cpp:4541-4543`). Staging:
/// caster origin + victim wall spot `(20,0,10)` + 91004. RED pre-fix: 5-byte
/// body `[id]2a`.
#[test]
fn probe_414_arm2_l1_los_failure_shifted_shape() {
    let mut fix = setup(41421);
    let p1 = fix.p1;
    let hum = fix.hum;
    fix.map.now_ms = 0;
    fix.map
        .teleport_unit_within_map(p1, Position::new(0.0, 0.0, 10.0, orient(false)));
    fix.map
        .teleport_unit_within_map(hum, Position::new(20.0, 0.0, 10.0, orient(true)));
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, hum, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91004);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91004,
        CastTarget::Unit(hum),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("414 ARM2-L1 wall LOS => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_LINE_OF_SIGHT),
        "wall-blocked cast must fail 42"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    eprintln!("414 ARM2-L1 wire bytes: {:02x?}", packets[0]);
    assert_eq!(
        packets[0].len(),
        6,
        "failure shape must be 6 bytes; RED pre-fix: 5"
    );
    assert_eq!(packets[0][4], 2, "status byte must be 2");
    assert_eq!(packets[0][5], 42, "reason byte must be 42");
}

/// JEF-414 ARM2-L2 (was golden gcdcd:8, now decoupled): a triggered passive
/// `NO_PET` failure EMITS one packet post-suppression — C++ sends triggered
/// failures (`Spell.cpp:4522-4533`), and the 414-suppression commit closed
/// EXC-GAT-29. Restaged by JEF-407 arm (b): the handler passive drop
/// silences client-path passives, and triggered casts skip the GCD gate
/// (both sides, `Spell.cpp:5498`), so the pin moved from passive+GCD-60
/// to passive+pet-76 to keep a triggered passive failure. Staging is
/// alive, triggered, no pet, custom passive 91070 (pet-target). The
/// verdict stays 76; the wire problem byte is `DONT_REPORT` 23 per the
/// passive shift (`Spell.cpp:4543`).
#[test]
fn probe_414_arm2_l2_passive_notready_shifted_code() {
    const ATTR_PASSIVE: u32 = 0x40;
    let mut stores = trace_stores();
    let mut row = gate_spell(91070);
    row.attributes |= ATTR_PASSIVE;
    row.effects[0] = fx1(2, 5, 0);
    stores.spells.spells.insert(row.id, row);
    let mut fix = setup_with_stores(stores, 41422);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91070);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91070,
        CastTarget::Unit(p2),
        CastOptions {
            triggered: true,
            ..Default::default()
        },
    );
    eprintln!("414 ARM2-L2 passive pet => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_NO_PET),
        "triggered passive with no pet must fail 76"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(
        packets.len(),
        1,
        "triggered failures send (414-suppression closed EXC-GAT-29)"
    );
    eprintln!("414 ARM2-L2 wire bytes: {:02x?}", packets[0]);
    assert_eq!(packets[0].len(), 6, "failure shape must be 6 bytes");
    assert_eq!(packets[0][4], 2, "status byte must be 2");
    assert_eq!(
        packets[0][5], 23,
        "passive failure shifts to DONT_REPORT (Spell.cpp:4543)"
    );
}

/// JEF-414 ARM2-L3 (golden gcdcd:4): a cooldown-on-event gate deny
/// is silent-23 (EXC-GATE-7 CLOSED by JEF-559: `Spell.cpp:5502`)
/// and emits the 6-byte shape (`u32 id + 02 + 17`, no `u32` tail —
/// the tail keys on `NOT_READY` only, `Spell.cpp:4546-4549`).
/// Staging: alive + GCD 1500 + 91061 (on-event). Pre-559: 60 + 10B.
#[test]
fn probe_414_arm2_l3_onevent_notready_perm_flag() {
    let mut fix = setup(41423);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91061);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    fix.map.unit_base_mut(p1).expect("caster").gcd_until_ms = 1500;
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91061,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("414 ARM2-L3 on-event GCD => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_DONT_REPORT),
        "on-event with live GCD must fail silent 23 (EXC-GATE-7 CLOSED)"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    eprintln!("414 ARM2-L3 wire bytes: {:02x?}", packets[0]);
    assert_eq!(
        packets[0].len(),
        6,
        "silent-23 shape must be 6 bytes (no u32 tail)"
    );
    assert_eq!(packets[0][4], 2, "status byte must be 2");
    assert_eq!(packets[0][5], 23, "reason byte must be 23");
}

/// JEF-414 ARM2-L4 (fresh-staged): a `DO_NOT_REPORT_SPELL_FAILURE`
/// (`ex2 0x80`) `NOT_READY` collapses to the 5-byte OK shape (`u32 id +
/// u8 0`, `Spell.cpp:4541-4542 + :4572-4573`) while the verdict stays 60.
/// Staging: alive + GCD 1500 + custom row 91993 (`ex2 0x80`). RED
/// pre-fix: 5-byte body `[id]3c` (status byte reads the verdict).
#[test]
fn probe_414_arm2_l4_dnr_notready_ok_shape() {
    const ATTR_EX2_DO_NOT_REPORT_SPELL_FAILURE: u32 = 0x80;
    let mut stores = trace_stores();
    let mut row = gate_spell(91993);
    row.attributes_ex2 |= ATTR_EX2_DO_NOT_REPORT_SPELL_FAILURE;
    stores.spells.spells.insert(row.id, row);
    let mut fix = setup_with_stores(stores, 41424);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91993);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    fix.map.unit_base_mut(p1).expect("caster").gcd_until_ms = 1500;
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91993,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("414 ARM2-L4 DNR GCD => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_NOT_READY),
        "DNR with live GCD must fail 60"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    eprintln!("414 ARM2-L4 wire bytes: {:02x?}", packets[0]);
    assert_eq!(
        packets[0].len(),
        5,
        "DNR collapse must be 5 bytes (OK shape)"
    );
    assert_eq!(
        u32::from_le_bytes([packets[0][0], packets[0][1], packets[0][2], packets[0][3]]),
        91993,
        "collapse carries the requested id"
    );
    assert_eq!(
        packets[0][4], 0,
        "collapse status byte must be 0; RED pre-fix: 60"
    );
}

/// JEF-414 ARM2-L3b (fresh-staged): a cooldown-on-event spell-CD
/// deny is silent-23 (EXC-GATE-7 CLOSED by JEF-559:
/// `Spell.cpp:5485`) with the 6-byte shape — no `u32` tail (the
/// tail keys on `NOT_READY` only, `Spell.cpp:4546-4549`).
/// Staging: alive + forced (non-permanent) live plant on 91061
/// (on-event) + cast 91061. Pre-559: 60 + 10B with perm `u32` 0.
#[test]
fn probe_414_arm2_l3b_onevent_live_nonperm_perm_zero() {
    let mut fix = setup(41425);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91061);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    // Forced plant: a live NON-permanent entry (forced adds pass
    // `permanent=false` explicitly).
    let entry = fix.stores.spells.get(91061).cloned().expect("91061 row");
    fix.map
        .add_cooldowns(p1, &entry, &mut Vec::new(), Some(8000));
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91061,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("414 ARM2-L3b forced live => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_DONT_REPORT),
        "live on-event spell CD must fail silent 23 (EXC-GATE-7 CLOSED)"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    eprintln!("414 ARM2-L3b wire bytes: {:02x?}", packets[0]);
    assert_eq!(
        packets[0].len(),
        6,
        "silent-23 shape must be 6 bytes (no u32 tail)"
    );
    assert_eq!(packets[0][4], 2, "status byte must be 2");
    assert_eq!(packets[0][5], 23, "reason byte must be 23");
}

// ===== Batch-8b runtime RED legs: JEF-406 dead gate (GAT-9) + power (GAT-15)
// (coordinator-triaged, `#[ignore]`d for fixer adoption). Each asserts FIXED
// behavior; RED pre-fix matches the predicted buggy observation quoted in
// its message. Staging mirrors `install_step` exactly. =====

/// JEF-406 GAT-9a: a dead aura-triggered cast must fail `DONT_REPORT` (23) —
/// the C++ dead check (`Spell.cpp:5489-5495`) only bypasses triggered
/// non-`byaura` casts, returning 23 for `byaura`. Staging: dead + triggered +
/// `byaura` + cost-0 instant 91001. Wire: one `SMSG_CAST_RESULT` carrying
/// 23 (triggered failures send, EXC-GAT-29 CLOSED); `SMSG_SPELL_GO` stays
/// absent (fixed `Failed`). RED pre-fix: `Started` + GO present.
#[test]
fn probe_406_gat9a_dead_triggered_byaura_dont_report() {
    let mut fix = setup(40610);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, false, 60, 100, 100, 0, false).expect("caster dead");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91001);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91001,
        CastTarget::Unit(p2),
        CastOptions {
            triggered: true,
            triggered_by_aura: true,
            ..Default::default()
        },
    );
    eprintln!("406 GAT-9a dead+triggered+byaura => {outcome:?}");
    let mut cast_packets = Vec::new();
    let mut go_count = 0;
    for event in fix.map.drain_events() {
        if let crate::map::MapEvent::Packet { packet, .. } = event {
            if packet.opcode() == op::SMSG_CAST_RESULT {
                cast_packets.push(packet.body().to_vec());
            }
            if packet.opcode() == op::SMSG_SPELL_GO {
                go_count += 1;
            }
        }
    }
    eprintln!("406 GAT-9a wire: cast={} go={go_count}", cast_packets.len());
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_DONT_REPORT),
        "dead aura-triggered cast must fail 23; RED pre-fix: Started"
    );
    assert_eq!(
        cast_packets.len(),
        1,
        "triggered failures send (EXC-GAT-29 CLOSED)"
    );
    assert_eq!(cast_packets[0].len(), 6, "failure shape must be 6 bytes");
    assert_eq!(cast_packets[0][4], 2, "status byte must be 2");
    assert_eq!(cast_packets[0][5], 23, "wire byte must be 23");
    assert_eq!(
        go_count, 0,
        "failed cast emits no GO; RED pre-fix: GO present"
    );
}

/// JEF-406 GAT-9b: a dead caster casting a passive spell (internal path) must
/// be ALLOWED — the C++ dead check skips `SPELL_ATTR_PASSIVE`
/// (`Spell.cpp:5490`). Staging: dead + 91051 (passive, cost 10) +
/// `skip_known` (non-triggered internal; restaged by JEF-407 arm (b) — the
/// handler passive drop silences client-path passives, so the pin moved
/// internal to keep reaching the dead gate; `triggered` would also bypass
/// via the triggered arm, weakening the pin). RED pre-fix: `Failed(19)`.
#[test]
fn probe_406_gat9b_dead_passive_allows() {
    let mut fix = setup(40611);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, false, 60, 100, 100, 0, false).expect("caster dead");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91051);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91051,
        CastTarget::Unit(p2),
        CastOptions {
            skip_known: true,
            ..Default::default()
        },
    );
    eprintln!("406 GAT-9b dead+passive => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "dead caster with passive must allow; RED pre-fix: Failed(19)"
    );
    let packets = cast_result_packets(&mut fix);
    eprintln!("406 GAT-9b wire: {} cast-result packets", packets.len());
}

/// JEF-406 GAT-9c: a dead caster casting an `ALLOW_CAST_WHILE_DEAD` spell
/// (non-triggered) must be ALLOWED — the C++ dead check bypasses
/// `SPELL_ATTR_ALLOW_CAST_WHILE_DEAD` (`SpellDefines.h:800`,
/// `Spell.cpp:5490`). Staging: dead + custom 91990 (91001 clone + allow-dead
/// bit) + non-triggered. RED pre-fix: `Failed(19)`.
#[test]
fn probe_406_gat9c_dead_allow_while_dead_allows() {
    const ALLOW_CAST_WHILE_DEAD: u32 = 0x0080_0000;
    let mut stores = trace_stores();
    let mut row = gate_spell(91990);
    row.attributes |= ALLOW_CAST_WHILE_DEAD;
    stores.spells.spells.insert(row.id, row);
    let mut fix = setup_with_stores(stores, 40612);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, false, 60, 100, 100, 0, false).expect("caster dead");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91990);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91990,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("406 GAT-9c dead+allow-dead => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "dead caster with allow-while-dead must allow; RED pre-fix: Failed(19)"
    );
    let packets = cast_result_packets(&mut fix);
    eprintln!("406 GAT-9c wire: {} cast-result packets", packets.len());
}

/// JEF-406 Q2 (absorbed one-liner, GAT-13 passive-cooldown half): a dead
/// caster casting a passive spell with a LIVE spell cooldown must still be
/// ALLOWED — the C++ cooldown arm skips passive spells (`Spell.cpp:5482`),
/// so post-GAT-9 the dead-gate passive bypass stays reachable. Staging:
/// dead + 91051 (passive, cost 10) + `skip_known` (non-triggered internal;
/// restaged by JEF-407 arm (b) — the handler passive drop silences
/// client-path passives, so the pin moved internal to keep reaching the
/// cooldown + dead gates) + live spell CD (expiry 8000 @ now 0). RED
/// pre-fix: `Failed(60)` (the spell-CD arm fires before the dead gate).
#[test]
fn fix_406_q2_dead_passive_live_cd_allows() {
    let mut fix = setup(40615);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, false, 60, 100, 100, 0, false).expect("caster dead");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91051);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    fix.map.cooldowns.insert(
        (p1, 91051),
        crate::map::CooldownEntry {
            expiry_ms: 8000,
            item_id: 0,
            permanent: false,
            category: 0,
            spell_id: 91051,
        },
    );
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91051,
        CastTarget::Unit(p2),
        CastOptions {
            skip_known: true,
            ..Default::default()
        },
    );
    eprintln!("406 Q2 dead+passive+live-CD => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "dead caster with passive + live CD must allow; RED pre-fix: Failed(60)"
    );
    let packets = cast_result_packets(&mut fix);
    eprintln!("406 Q2 wire: {} cast-result packets", packets.len());
}

/// JEF-406 GAT-15 (golden id67, power:13): an unknown power type (99) with
/// cost 10 must fail `DONT_REPORT` (23) — C++ `CheckPower` returns 23 for
/// `powerType >= MAX_POWERS` (`Spell.cpp:7121-7125`) before the pool read.
/// Staging: alive + 91028 (pow 99, cost 10). Wire: one packet, code byte 23
/// (pre-414 5-byte shape; 414 shifts it to `b[5]`). RED pre-fix: `Failed(77)`
/// + byte 77.
#[test]
fn probe_406_gat15_unknown_power_dont_report() {
    let mut fix = setup(40613);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91028);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91028,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("406 GAT-15 pow99 cost10 => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_DONT_REPORT),
        "unknown power must fail 23; RED pre-fix: Failed(77)"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][4], 2, "status byte must be 2");
    assert_eq!(packets[0][5], 23, "wire byte must be 23");
}

/// JEF-406 GAT-15b: a zero-cost unknown power type must still fail
/// `DONT_REPORT` (23) — the C++ unknown-type arm fires before the pool read
/// regardless of cost (`Spell.cpp:7121-7125`). Staging: alive + custom 91991
/// (pow 99, cost 0). RED pre-fix: `Started` (zero cost passes the pool read).
#[test]
fn probe_406_gat15b_zero_cost_unknown_power_dont_report() {
    let mut stores = trace_stores();
    let mut row = gate_spell(91991);
    row.power_type = 99;
    row.mana_cost = 0;
    stores.spells.spells.insert(row.id, row);
    let mut fix = setup_with_stores(stores, 40614);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91991);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91991,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("406 GAT-15b pow99 cost0 => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_DONT_REPORT),
        "zero-cost unknown power must fail 23; RED pre-fix: Started"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][4], 2, "status byte must be 2");
    assert_eq!(packets[0][5], 23, "wire byte must be 23");
}

// ===== Batch-8b runtime RED legs: JEF-414 suppression (ARM1) + shape (ARM2)
// (coordinator-triaged, `#[ignore]`d for fixer adoption). ARM1 asserts the
// C++ suppression rule (`Spell.cpp:4522-4533`: only `OK + triggered` and
// loading/non-player stay silent; triggered failures SEND). ARM2 asserts the
// C++ wire shape (`Spell.cpp:4536-4547`: `u32 id + u8 status + u8 problem`
// plus the `NOT_READY + COOLDOWN_ON_EVENT` `u32` perm flag). =====

/// JEF-414 ARM1-L0 control (restaged by 407a): a non-triggered
/// pet-missing cast fails `NO_PET` (76) with one packet — GREEN both
/// pre/post suppression fix. Staging: alive + taught 91070 + no pet
/// at `Unit(p2)`. (Pre-407a staging was knows-cleared 91001 failing
/// 145; 407a silenced unknown, so the control moved to a taught
/// failure that still sends.)
#[test]
fn probe_414_arm1_l0_nontriggered_unknown_sends() {
    let mut fix = setup(41410);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91070);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91070,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("414 ARM1-L0 non-triggered pet-missing => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_NO_PET),
        "pet-missing must fail 76"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    eprintln!("414 ARM1-L0 wire bytes: {:02x?}", packets[0]);
}

/// JEF-414 ARM1-L1 (golden pet:8): a triggered pet-missing cast must fail
/// `NO_PET` (76) WITH one packet — C++ sends triggered failures
/// (`Spell.cpp:4522-4533` only silences `OK + triggered`). Staging: alive +
/// triggered + no pet + 91070. RED pre-fix: outcome `Failed(76)` GREEN, wire
/// 0 packets (suppressed).
#[test]
fn probe_414_arm1_l1_triggered_pet_sends() {
    let mut fix = setup(41411);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91070);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91070,
        CastTarget::Unit(p2),
        CastOptions {
            triggered: true,
            ..Default::default()
        },
    );
    eprintln!("414 ARM1-L1 triggered pet-missing => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_NO_PET),
        "triggered pet-missing must fail 76"
    );
    let packets = cast_result_packets(&mut fix);
    eprintln!(
        "414 ARM1-L1 wire: {} packets (want 1); RED pre-fix: 0",
        packets.len()
    );
    assert_eq!(packets.len(), 1, "triggered failures send; RED pre-fix: 0");
}

/// JEF-414 ARM1-L2 overcorrection guard: a triggered successful instant stays
/// silent (zero packets) — C++ silences `OK + triggered`
/// (`Spell.cpp:4530-4531`). Staging: alive + triggered 91001 (mirrors
/// `cl_instant_triggered_and_unknown_casts_stay_silent`). GREEN both.
#[test]
fn probe_414_arm1_l2_triggered_ok_silent() {
    let mut fix = setup(41412);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91001);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91001,
        CastTarget::Unit(p2),
        CastOptions {
            triggered: true,
            ..Default::default()
        },
    );
    eprintln!("414 ARM1-L2 triggered OK => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "triggered instant must start"
    );
    let packets = cast_result_packets(&mut fix);
    assert!(
        packets.is_empty(),
        "triggered success stays silent (0 packets)"
    );
}

/// JEF-414 ARM1-L3 guard: an unknown spell id (999999) returns `UnknownSpell`
/// with zero packets — the early return sends nothing. GREEN both.
#[test]
fn probe_414_arm1_l3_unknown_spell_silent() {
    let mut fix = setup(41413);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91001);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        999_999,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("414 ARM1-L3 unknown 999999 => {outcome:?}");
    assert_eq!(outcome, CastOutcome::UnknownSpell, "999999 must be unknown");
    let packets = cast_result_packets(&mut fix);
    assert!(packets.is_empty(), "unknown spell sends nothing");
}

/// JEF-414 ARM1-L4 documentation: a triggered finisher off the combo target
/// (golden combo:10) — records the current outcome. Post-410-GAT-5
/// (EXC-GAT-5 CLOSED: triggered casts skip the combo gate) the outcome
/// is `Started`, and post-suppression the success stays wire-silent
/// (`OK + triggered`, `Spell.cpp:4530`). No fixed-behavior assert;
/// this leg only records. Staging: combo `p2` + target `hum` +
/// triggered 91034.
#[test]
fn probe_414_arm1_l4_triggered_combo_records() {
    let mut fix = setup(41414);
    let p1 = fix.p1;
    let hum = fix.hum;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, hum);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, hum, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91034);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    fix.map.player_mut(p1).expect("caster player").combo_target = fix.p2;
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91034,
        CastTarget::Unit(hum),
        CastOptions {
            triggered: true,
            ..Default::default()
        },
    );
    let packets = cast_result_packets(&mut fix);
    eprintln!(
        "414 ARM1-L4 triggered finisher off-target => {outcome:?} wire={}",
        packets.len()
    );
}
/// JEF-408 GAT-7a: an alive 19%-hp victim passes the 20% aura-state gate —
/// C++ checks `HasAuraState` (`Spell.cpp:5874`), maintained from live hp for
/// alive units (`Unit.cpp:313`: `hp < max*0.2`). Staging: alive 19/100 +
/// 91036. Both flag-shape and live-hp-shape allow here (GREEN both); the
/// discriminating leg is GAT-7c (dead).
#[test]
fn probe_408_gat7_execute_19_allows() {
    let mut fix = setup(40810);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 19, 100, 0, false).expect("victim 19%");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91036);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91036,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("408 GAT-7a 19% alive => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "19% alive must allow (flag true)"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one success packet");
    assert_eq!(packets[0][4], 0, "success byte must be 0");
}

/// JEF-408 GAT-7b: an alive 21%-hp victim fails the 20% gate with
/// `BAD_TARGETS` (10) — C++ flag false (`Unit.cpp:313`), `Spell.cpp:5875`.
/// Staging: alive 21/100 + 91036. GREEN both (live-hp agrees).
#[test]
fn probe_408_gat7_execute_21_denies() {
    let mut fix = setup(40811);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 21, 100, 0, false).expect("victim 21%");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91036);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91036,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("408 GAT-7b 21% alive => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_BAD_TARGETS),
        "21% alive must fail 10 (flag false)"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][4], 2, "status byte must be 2");
    assert_eq!(packets[0][5], 10, "wire byte must be 10");
}

/// JEF-408 GAT-7c: a DEAD victim fails the 20% gate with `BAD_TARGETS` (10)
/// — C++ clears the flag on death (`Unit.cpp:7463`), so `HasAuraState` is
/// false (`Spell.cpp:5874-5875`). Staging: dead 0/100 + 91036 (mode 0, no
/// alive gate to mask it). RED pre-fix: `Started` (live `0 < 20` passes).
#[test]
fn probe_408_gat7_execute_dead_denies() {
    let mut fix = setup(40812);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, false, 10, 0, 100, 0, false).expect("victim dead");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91036);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91036,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("408 GAT-7c dead 0% => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_BAD_TARGETS),
        "dead victim must fail 10 (flag cleared); RED pre-fix: Started"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][4], 2, "status byte must be 2");
    assert_eq!(packets[0][5], 10, "wire byte must be 10");
}

/// JEF-408 GAT-8 (golden behind:10 flips 51->10): a behind-only ENEMY spell
/// cast from the front at a FRIENDLY (player-player) victim must fail the
/// hostile-pair xor (10) — post-move the behind gate runs after immunity
/// (`Spell.cpp:5773`), so xor fires first. Staging: duel front (victim faces
/// caster) + 91037 at `p2`. RED pre-fix: `Failed(51)` (behind pre-target).
#[test]
fn probe_408_gat8_backstab_front_friendly_xor_first() {
    let mut fix = setup(40813);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91037);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91037,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("408 GAT-8 front at friendly => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_BAD_TARGETS),
        "front ENEMY at friendly must fail 10 (xor first); RED pre-fix: Failed(51)"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][4], 2, "status byte must be 2");
    assert_eq!(packets[0][5], 10, "wire byte must be 10");
}

/// JEF-408 GAT-8 wire leg: a behind-only failure at a HOSTILE front victim
/// still fails 51 post-move (xor passes, behind fires) AND broadcasts
/// `SMSG_SPELL_FAILED_OTHER` (`Spell.cpp:5775` `SendInterrupted(2)`).
/// Staging: player vs `hum` front + 91037. Outcome GREEN 51 both; broadcast
/// RED absent pre-fix.
#[test]
fn probe_408_gat8_backstab_front_broadcasts() {
    let mut fix = setup(40814);
    let p1 = fix.p1;
    let hum = fix.hum;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, hum);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, hum, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91037);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91037,
        CastTarget::Unit(hum),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("408 GAT-8 wire hostile front => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_NOT_BEHIND),
        "hostile front must still fail 51 (xor passes, behind fires)"
    );
    let mut failed_other = 0;
    for event in fix.map.drain_events() {
        if let crate::map::MapEvent::Packet { packet, .. } = event {
            if packet.opcode() == op::SMSG_SPELL_FAILED_OTHER {
                failed_other += 1;
            }
        }
    }
    eprintln!("408 GAT-8 wire: FAILED_OTHER={failed_other} (want >=1)");
    assert!(
        failed_other >= 1,
        "behind failure must broadcast FAILED_OTHER; RED pre-fix: absent"
    );
}

/// JEF-408 GAT-8 (G) pin: a behind-only spell with a NON-explicit mode
/// (91038: custom `0x040`, empty effects => mode 1) cast from the front
/// at a hostile unit victim still fails 51 post-move — the (G) gate at
/// the top of `check_target` (after loot/resurrect/pet, before the mode
/// dispatch) covers non-explicit modes, matching C++ `:5576` (the unit
/// block is mode-independent) — AND broadcasts `SMSG_SPELL_FAILED_OTHER`
/// (`Spell.cpp:5775` `SendInterrupted(2)`). Staging: player vs `hum`
/// front + 91038. RED pre-fix: outcome 51 via the pre-target arm but the
/// broadcast absent.
#[test]
fn probe_408_gat8_mode1_custom_front_broadcasts() {
    let mut fix = setup(40830);
    let p1 = fix.p1;
    let hum = fix.hum;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, hum);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, hum, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91038);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91038,
        CastTarget::Unit(hum),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("408 GAT-8 (G) mode-1 front => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_NOT_BEHIND),
        "mode-1 behind-only front must fail 51 via the (G) gate"
    );
    let mut failed_other = 0;
    for event in fix.map.drain_events() {
        if let crate::map::MapEvent::Packet { packet, .. } = event {
            if packet.opcode() == op::SMSG_SPELL_FAILED_OTHER {
                failed_other += 1;
            }
        }
    }
    eprintln!("408 GAT-8 (G): FAILED_OTHER={failed_other} (want >=1)");
    assert!(
        failed_other >= 1,
        "(G) behind failure must broadcast FAILED_OTHER; RED pre-fix: absent"
    );
}

/// JEF-408 GAT-8 triggered wire leg: a triggered behind-only failure at a
/// HOSTILE front victim still fails 51 (no triggered skip, matching C++
/// `:5772` — no `!m_IsTriggeredSpell` guard there) AND still broadcasts
/// `SMSG_SPELL_FAILED_OTHER` unguarded (`SendInterrupted(2)` likewise
/// unguarded). Staging: triggered 91037 at `hum` front. RED pre-fix: the
/// broadcast absent (outcome 51 both).
#[test]
fn probe_408_gat8_triggered_front_broadcasts() {
    let mut fix = setup(40831);
    let p1 = fix.p1;
    let hum = fix.hum;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, hum);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, hum, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91037);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91037,
        CastTarget::Unit(hum),
        CastOptions {
            triggered: true,
            ..Default::default()
        },
    );
    eprintln!("408 GAT-8 triggered hostile front => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_NOT_BEHIND),
        "triggered hostile front must fail 51 (no triggered skip)"
    );
    let mut failed_other = 0;
    for event in fix.map.drain_events() {
        if let crate::map::MapEvent::Packet { packet, .. } = event {
            if packet.opcode() == op::SMSG_SPELL_FAILED_OTHER {
                failed_other += 1;
            }
        }
    }
    eprintln!("408 GAT-8 triggered: FAILED_OTHER={failed_other} (want >=1)");
    assert!(
        failed_other >= 1,
        "triggered behind failure must broadcast FAILED_OTHER; RED pre-fix: absent"
    );
}

/// JEF-408 GAT-12a: a channeled cast in the slot does NOT block a new instant
/// — C++ `IsNonMeleeSpellCasted(false, true, true)` skips channeled
/// (`SpellCaster.cpp:1727-1745`). Staging: fabricated channeled holder +
/// instant 91001. RED pre-fix: `Failed(97)` (single-map occupancy).
#[test]
fn probe_408_gat12_channel_then_instant_allows() {
    let mut fix = setup(40815);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91001);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let mut held = fabricated_cast(91001, p1);
    held.channeled = true;
    fix.map.casts.insert(p1, held);
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91001,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("408 GAT-12a channeled+instant => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "channeled holder must skip occupancy; RED pre-fix: Failed(97)"
    );
    let packets = cast_result_packets(&mut fix);
    eprintln!("408 GAT-12a wire: {} packets", packets.len());
}

/// JEF-408 GAT-12b: a GO-original-caster cast while the caster is busy starts
/// — C++ `prepare` exempts `m_originalCasterGUID.IsGameObject()`
/// (`Spell.cpp:3480`). Staging: fabricated busy slot + GO original caster +
/// instant 91001. RED pre-fix: `Failed(97)`.
#[test]
fn probe_408_gat12_go_caster_while_busy_allows() {
    let mut fix = setup(40816);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91001);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    fix.map.casts.insert(p1, fabricated_cast(91020, p1));
    let go = ObjectGuid::new(mangos_guid::HighGuid::GAMEOBJECT, 91_001);
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell_with_original_caster(
        p1,
        go,
        91001,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("408 GAT-12b GO-caster busy => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "GO original caster must skip occupancy; RED pre-fix: Failed(97)"
    );
    let packets = cast_result_packets(&mut fix);
    eprintln!("408 GAT-12b wire: {} packets", packets.len());
}

/// JEF-408 GAT-17a: a death-only spell on a LIVE victim must fail
/// `TARGET_NOT_DEAD` (110) — C++ `!triggered && IsDeathOnlySpell &&
/// alive` (`Spell.cpp:5593-5594`). Staging: custom 91988 (EX3 ghost bit,
/// ENEMY) at live `hum`.
#[test]
fn probe_408_gat17_death_only_on_live_fails_110() {
    let mut stores = trace_stores();
    let mut row = gate_spell(91988);
    row.attributes_ex3 = 0x1000;
    row.effects[0] = fx1(2, 6, 0);
    stores.spells.spells.insert(row.id, row);
    let mut fix = setup_with_stores(stores, 40817);
    let p1 = fix.p1;
    let hum = fix.hum;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, hum);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, hum, true, 10, 100, 100, 0, false).expect("victim live");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91988);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91988,
        CastTarget::Unit(hum),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("408 GAT-17a death-only on live => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_TARGET_NOT_DEAD),
        "death-only on live must fail 110; RED pre-fix: other (likely Started)"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][4], 2, "status byte must be 2");
    assert_eq!(packets[0][5], 110, "wire byte must be 110");
}

/// JEF-408 GAT-17b (golden explicit:2 flips 101->10): a normal spell on a
/// DEAD victim must fail `BAD_TARGETS` (10) — C++
/// `CanTargetAliveState` (`Spell.cpp:5706`), not `TARGETS_DEAD` (101, pet
/// only `:5700`). Staging: 91004 at dead `hum`. RED pre-fix: `Failed(101)`.
#[test]
fn probe_408_gat17_explicit_dead_fails_10() {
    let mut fix = setup(40818);
    let p1 = fix.p1;
    let hum = fix.hum;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, hum);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, hum, false, 10, 0, 100, 0, false).expect("victim dead");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91004);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91004,
        CastTarget::Unit(hum),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("408 GAT-17b dead victim => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_BAD_TARGETS),
        "dead victim must fail 10 (alive-state); RED pre-fix: Failed(101)"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][4], 2, "status byte must be 2");
    assert_eq!(packets[0][5], 10, "wire byte must be 10");
}

/// JEF-408 GAT-17c (RESTAGED, 434-class correction): skinning a LIVE
/// victim with a death-only shape must fail `TARGET_NOT_DEAD` (110) —
/// C++ `!triggered && IsDeathOnlySpell && alive` (`Spell.cpp:5593-5594`)
/// runs inside the unit block, ahead of the skinning effect arm
/// (`:6069`). The banked 10-expectation was oracle-false: `:5706`
/// passes live non-death-only shapes to the loot arm (116), so a plain
/// fixture can never read 10 here. Real 8613 settles it: MPQ read of
/// dbc.MPQ Spell.dbc record 8613 shows `Targets = 0x402`
/// (`UNIT|UNIT_DEAD`), `AttributesEx2 = 0`, `AttributesEx3 = 0`,
/// `Effect0 = 95`, `TargetA0 = 25` — death-only via the `UNIT_DEAD`
/// mask, hence live fails 110. Staging: custom 91989 (91063 clone +
/// `0x402` targets, mirroring 8613's death bits; mode stays 6 — the
/// skinning path returns before the mode dispatch, so 6-vs-25 is
/// inert here) at live `hum` (no skinnable flag). RED pre-fix:
/// `Failed(116)` (loot arm first).
#[test]
fn probe_408_gat17_live_skinning_fails_110() {
    let mut stores = trace_stores();
    let mut row = stores.spells.spells[&91063].clone();
    row.id = 91989;
    row.targets = 0x402;
    stores.spells.spells.insert(row.id, row);
    let mut fix = setup_with_stores(stores, 40819);
    let p1 = fix.p1;
    let hum = fix.hum;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, hum);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, hum, true, 10, 100, 100, 0, false).expect("victim live");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91989);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91989,
        CastTarget::Unit(hum),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("408 GAT-17c live skinning => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_TARGET_NOT_DEAD),
        "death-only live skinning must fail 110; RED pre-fix: Failed(116)"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][4], 2, "status byte must be 2");
    assert_eq!(packets[0][5], 110, "wire byte must be 110");
}

/// JEF-408 GAT-18a (golden explicit:26/27/28 flip 9->10): a `SelfCast` with an
/// ENEMY explicit-unit mode must fail `BAD_TARGETS` (10) — C++ skips the
/// unit block for null units (`Spell.cpp:5576`) and mask failure is 10
/// (`ValidateExplicitTargetMask`, GAT-30). Staging: `SelfCast` 91004,
/// non-triggered. RED pre-fix: `Failed(9)`.
#[test]
fn probe_408_gat18_selfcast_enemy_fails_10() {
    let mut fix = setup(40820);
    let p1 = fix.p1;
    fix.map.now_ms = 0;
    fix.map
        .teleport_unit_within_map(p1, Position::new(0.0, 0.0, 10.0, orient(false)));
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91004);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91004,
        CastTarget::SelfCast,
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("408 GAT-18a self ENEMY => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_BAD_TARGETS),
        "self ENEMY must fail 10 (mask); RED pre-fix: Failed(9)"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][4], 2, "status byte must be 2");
    assert_eq!(packets[0][5], 10, "wire byte must be 10");
}

/// JEF-408 GAT-18b: a TRIGGERED `SelfCast` with an ENEMY mode must START — C++
/// skips the unit block for null units and server-triggered casts skip mask
/// validation (`m_isClientStarted` false). Staging: `SelfCast` 91004,
/// triggered. RED pre-fix: `Failed(9)`.
#[test]
fn probe_408_gat18_triggered_null_unit_starts() {
    let mut fix = setup(40821);
    let p1 = fix.p1;
    fix.map.now_ms = 0;
    fix.map
        .teleport_unit_within_map(p1, Position::new(0.0, 0.0, 10.0, orient(false)));
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91004);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91004,
        CastTarget::SelfCast,
        CastOptions {
            triggered: true,
            ..Default::default()
        },
    );
    eprintln!("408 GAT-18b triggered self ENEMY => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "triggered null-unit must start (skip + no mask); RED pre-fix: Failed(9)"
    );
    let packets = cast_result_packets(&mut fix);
    assert!(
        packets.is_empty(),
        "triggered success stays silent (0 packets)"
    );
}

/// JEF-408 GAT-19a: a positive spell on a damage-only-immune victim must
/// START — C++ checks only spell immunity at cast time
/// (`IsImmuneToSpell`, `Spell.cpp:5769`); damage immunity misses at
/// execution (`:1174`). Staging: custom 91987 (positive, school 1, mech 0,
/// ENEMY) at `imm` (school mask matches, mech does not). Outcome only (miss
/// at execution unasserted). RED pre-fix: `Failed(103)` (OR).
#[test]
fn probe_408_gat19_damage_only_immune_starts() {
    let mut stores = trace_stores();
    let mut row = gate_spell(91987);
    row.custom = 0x004;
    row.school = 1;
    row.mechanic = 0;
    row.effects[0] = fx1(2, 6, 0);
    stores.spells.spells.insert(row.id, row);
    let mut fix = setup_with_stores(stores, 40822);
    let p1 = fix.p1;
    let imm = fix.imm;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, imm);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, imm, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91987);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91987,
        CastTarget::Unit(imm),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("408 GAT-19a damage-only immune => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "damage-only immune must start (miss at execution); RED pre-fix: Failed(103)"
    );
    let packets = cast_result_packets(&mut fix);
    eprintln!("408 GAT-19a wire: {} packets", packets.len());
}

/// JEF-408 GAT-19 instant pin: a positive INSTANT spell on a
/// damage-only-immune victim starts AND hits — C++ has no
/// execution gate on the instant path (the `:1724` recheck
/// needs `speed`), and both Rust execution arms are
/// positivity-gated (delayed `cast.rs:2072`, direct `:2563`).
/// Staging mirrors GAT-19a (custom 91987, positive, school 1,
/// mech 0, ENEMY) at `imm`. Hit evidence is the GO wire list
/// (1 hit, 0 misses). DELAY SPLIT: delayed (speed>0) positive
/// damage-only MISSES in the oracle (`:1724` unguarded
/// recheck, which Rust lacks) — named GAT-19 residual; this
/// pin covers the instant shape only.
#[test]
fn probe_408_gat19_damage_only_immune_instant_hits() {
    let mut stores = trace_stores();
    let mut row = gate_spell(91987);
    row.custom = 0x004;
    row.school = 1;
    row.mechanic = 0;
    row.effects[0] = fx1(2, 6, 0);
    stores.spells.spells.insert(row.id, row);
    let mut fix = setup_with_stores(stores, 40825);
    let p1 = fix.p1;
    let imm = fix.imm;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, imm);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, imm, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91987);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91987,
        CastTarget::Unit(imm),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("408 GAT-19 instant damage-only immune => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "damage-only immune must start (instant shape)"
    );
    let mut gos = Vec::new();
    for event in fix.map.drain_events() {
        if let crate::map::MapEvent::Packet { packet, .. } = event {
            if packet.opcode() == op::SMSG_SPELL_GO {
                gos.push(packet.body().to_vec());
            }
        }
    }
    // The GO broadcast reaches both players; the bodies are
    // identical, so dedupe to the one wire shape.
    gos.dedup();
    assert_eq!(gos.len(), 1, "one GO shape for the instant cast");
    let go = &gos[0];
    let guids = Map::packed_guid_bytes(p1);
    assert!(go.starts_with(&guids), "GO first guid is the caster");
    let rest = &go[guids.len()..];
    assert!(rest.starts_with(&guids), "GO second guid is the caster");
    let rest = &rest[guids.len()..];
    assert_eq!(
        u32::from_le_bytes(rest[..4].try_into().expect("spell id")),
        91987,
        "GO spell id"
    );
    let rest = &rest[6..];
    assert_eq!(rest[0], 1, "victim is HIT on the instant path");
    let hit = u64::from_le_bytes(rest[1..9].try_into().expect("hit guid"));
    assert_eq!(hit, imm.raw(), "hit victim is imm");
    assert_eq!(rest[9], 0, "no miss on the instant path");
}

/// JEF-408 GAT-19 self pin: the gate runs even on self (C++
/// `Unit.cpp:5604` ignores `castOnSelf`) — a self-cast positive
/// spell fails 103 when the caster is spell-immune. Staging:
/// custom 91988 (positive, school 1, UNIT) self-cast by p1
/// holding a school-1 immunity holder (EX row 91990).
/// Pre-fix: `Started` (self skip).
#[test]
fn probe_408_gat19_self_spell_immune_denies_103() {
    let mut stores = trace_stores();
    let mut row = gate_spell(91988);
    row.custom = 0x004;
    row.school = 1;
    row.effects[0] = fx1(2, 25, 0);
    stores.spells.spells.insert(row.id, row);
    let mut imm_row = gate_spell(91990);
    imm_row.attributes_ex = 0x0001_0000;
    stores.spells.spells.insert(imm_row.id, imm_row);
    let mut fix = setup_with_stores(stores, 40826);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91988);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    {
        let mut holder = AuraHolder::new(91990, p1, 60, -1, true, false);
        holder.effects[0] = Some(AuraEffectState {
            aura_type: aura_type::SCHOOL_IMMUNITY,
            amount: 0,
            base_points: 0,
            period_ms: 0,
            periodic_timer: 0,
            periodic_ticks: 0,
            misc_value: 0b10,
            mod_charges: 0,
        });
        fix.map.unit_base_mut(p1).expect("unit").auras.push(holder);
    }
    assert!(
        fix.map
            .is_immune_to_spell(p1, fix.map.stores.spells.get(91988).expect("row"), true),
        "staged self immunity must hold"
    );
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91988,
        CastTarget::Unit(p1),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("408 GAT-19 self spell-immune => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_TARGET_AURASTATE),
        "self-cast positive spell-immune must fail 103"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][4], 2, "status byte must be 2");
    assert_eq!(packets[0][5], 103, "wire byte must be 103");
}

/// JEF-408 GAT-19 hostile-dispel pin: dispel reads the pair —
/// hostile dispel is negative, so the gate skips and the cast
/// starts even on a spell-immune victim. Staging: custom 91989
/// (DISPEL, UNIT target so 0-arg reads positive, school 1,
/// mech 1) p1 -> imm (hostile, spell-immune via mech mask).
/// Gate outcome only (execution positivity stays 0-arg there —
/// named skew residual).
#[test]
fn probe_408_gat19_hostile_dispel_starts() {
    let mut stores = trace_stores();
    let mut row = gate_spell(91989);
    row.school = 1;
    row.mechanic = 1;
    row.effects[0] = fx1(effect::DISPEL, 25, 0);
    stores.spells.spells.insert(row.id, row);
    let mut fix = setup_with_stores(stores, 40827);
    let p1 = fix.p1;
    let imm = fix.imm;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, imm);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, imm, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91989);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let staged = fix.map.stores.spells.get(91989).expect("row").clone();
    assert!(
        staged.is_positive_spell(),
        "0-arg must read positive (UNIT fallback)"
    );
    assert!(
        !staged.is_positive_spell_for(false),
        "hostile two-arg must read negative"
    );
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91989,
        CastTarget::Unit(imm),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("408 GAT-19 hostile dispel => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "hostile dispel must start (gate skips negative)"
    );
}

/// JEF-408 GAT-19 friendly-dispel control: friendly dispel is
/// positive under both positivities, so a spell-immune victim
/// stays 103 pre and post fix. Staging: 91989 (DISPEL, UNIT,
/// school 1) p1 -> p2 (both players, friendly) with p2 holding
/// the school-1 immunity holder (EX row 91990). GREEN both.
#[test]
fn probe_408_gat19_friendly_dispel_immune_stays_103() {
    let mut stores = trace_stores();
    let mut row = gate_spell(91989);
    row.school = 1;
    row.effects[0] = fx1(effect::DISPEL, 25, 0);
    stores.spells.spells.insert(row.id, row);
    let mut imm_row = gate_spell(91990);
    imm_row.attributes_ex = 0x0001_0000;
    stores.spells.spells.insert(imm_row.id, imm_row);
    let mut fix = setup_with_stores(stores, 40828);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91989);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    {
        let mut holder = AuraHolder::new(91990, p2, 60, -1, true, false);
        holder.effects[0] = Some(AuraEffectState {
            aura_type: aura_type::SCHOOL_IMMUNITY,
            amount: 0,
            base_points: 0,
            period_ms: 0,
            periodic_timer: 0,
            periodic_ticks: 0,
            misc_value: 0b10,
            mod_charges: 0,
        });
        fix.map.unit_base_mut(p2).expect("unit").auras.push(holder);
    }
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91989,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("408 GAT-19 friendly dispel immune => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_TARGET_AURASTATE),
        "friendly dispel on spell-immune must stay 103"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][4], 2, "status byte must be 2");
    assert_eq!(packets[0][5], 103, "wire byte must be 103");
}

// ===== Batch-8b runtime RED legs: JEF-408 GAT-21 (bounce/group/mount)
// (coordinator-triaged, `#[ignore]`d for fixer adoption). GAT-20
// (friendly-faction heal) is NOT-RUNNABLE (no faction/reaction infra;
// see final report) and has no probe here. =====

/// JEF-408 GAT-21a: an R1 `HoT` cast under a held R2 (same `POWERFUL_CHAIN`
/// group) must fail `AURA_BOUNCED` (7) — C++
/// `HasMorePowerfulSpellActive` (`SpellMgr.cpp:620-659` via `:5581-5582`)
/// catches `HoTs` where the chain vote excludes them
/// (`is_rank_replacement_shaped` skips `PERIODIC_HEAL`). Staging: custom
/// H1 91986 / H2 91985 (`HoT`, FRIEND, group 9001 `POWERFUL_CHAIN`,
/// `[H1, H2]` order) + H2 held + cast H1 non-triggered. RED pre-fix:
/// `Started` (chain vote false, group unconsulted).
#[test]
fn probe_408_gat21_hot_r1_under_r2_bounces() {
    use mangos_spells::defines::{aura as aura_type, effect, group_stack_rule};
    const H1: u32 = 91986;
    const H2: u32 = 91985;
    const GROUP_H: u32 = 9001;
    let mut stores = trace_stores();
    for (id, bp) in [(H1, 10), (H2, 20)] {
        let mut row = gate_spell(id);
        row.custom = 0x004;
        row.spell_level = 0;
        let mut fx = fx1(effect::APPLY_AURA, 21, 0);
        fx.apply_aura_name = aura_type::PERIODIC_HEAL;
        fx.base_points = bp;
        row.effects[0] = fx;
        stores.spells.spells.insert(row.id, row);
    }
    for (id, prev, first, rank) in [(H1, 0, H1, 1), (H2, H1, H1, 2)] {
        stores.spells.spell_chains.insert(
            id,
            SpellChainNode {
                prev,
                first,
                rank,
                req: 0,
            },
        );
    }
    #[allow(clippy::cast_possible_wrap)]
    stores.spells.install_spell_groups(
        &[(GROUP_H, H1 as i32), (GROUP_H, H2 as i32)],
        &[(GROUP_H, u32::from(group_stack_rule::POWERFULL_CHAIN))],
    );
    let mut fix = setup_with_stores(stores, 40824);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, H1);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let held = fix.stores.spells.get(H2).cloned().expect("H2 row");
    fix.map.apply_spell_aura(
        p1,
        &held,
        p2,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    assert_eq!(fix.map.aura_holders(p2).len(), 1, "precondition: H2 held");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        H1,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("408 GAT-21a H1 under H2 => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_AURA_BOUNCED),
        "HoT R1 under R2 must bounce 7 (group); RED pre-fix: Started"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][4], 2, "status byte must be 2");
    assert_eq!(packets[0][5], 7, "wire byte must be 7");
}

/// JEF-408 GAT-21b (golden bounce:2 flips allow->7): a TRIGGERED `HoT` R1
/// cast under a held R2 must still fail `AURA_BOUNCED` (7) — C++ has no
/// triggered exemption (`Spell.cpp:5581-5582`). Staging: H-group fixture
/// (same H1/H2/group as GAT-21a) + H2 held + triggered H1. Wire: one
/// `SMSG_CAST_RESULT` carrying 7 (triggered failures send, EXC-GAT-29
/// CLOSED). RED pre-fix: `Started` (`!triggered` guard skips the gate;
/// group unconsulted).
#[test]
fn probe_408_gat21_triggered_under_held_bounces() {
    use mangos_spells::defines::{aura as aura_type, effect, group_stack_rule};
    const H1: u32 = 91986;
    const H2: u32 = 91985;
    const GROUP_H: u32 = 9001;
    let mut stores = trace_stores();
    for (id, bp) in [(H1, 10), (H2, 20)] {
        let mut row = gate_spell(id);
        row.custom = 0x004;
        row.spell_level = 0;
        let mut fx = fx1(effect::APPLY_AURA, 21, 0);
        fx.apply_aura_name = aura_type::PERIODIC_HEAL;
        fx.base_points = bp;
        row.effects[0] = fx;
        stores.spells.spells.insert(row.id, row);
    }
    for (id, prev, first, rank) in [(H1, 0, H1, 1), (H2, H1, H1, 2)] {
        stores.spells.spell_chains.insert(
            id,
            SpellChainNode {
                prev,
                first,
                rank,
                req: 0,
            },
        );
    }
    #[allow(clippy::cast_possible_wrap)]
    stores.spells.install_spell_groups(
        &[(GROUP_H, H1 as i32), (GROUP_H, H2 as i32)],
        &[(GROUP_H, u32::from(group_stack_rule::POWERFULL_CHAIN))],
    );
    let mut fix = setup_with_stores(stores, 40825);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, H1);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let held = fix.stores.spells.get(H2).cloned().expect("H2 row");
    fix.map.apply_spell_aura(
        p1,
        &held,
        p2,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    assert_eq!(fix.map.aura_holders(p2).len(), 1, "precondition: H2 held");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        H1,
        CastTarget::Unit(p2),
        CastOptions {
            triggered: true,
            ..Default::default()
        },
    );
    eprintln!("408 GAT-21b triggered H1 under H2 => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_AURA_BOUNCED),
        "triggered under held must bounce 7 (no skip); RED pre-fix: Started"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(
        packets.len(),
        1,
        "triggered failures send (EXC-GAT-29 CLOSED)"
    );
    assert_eq!(packets[0].len(), 6, "failure shape must be 6 bytes");
    assert_eq!(packets[0][4], 2, "status byte must be 2");
    assert_eq!(packets[0][5], 7, "wire byte must be 7");
}

/// JEF-408 GAT-21c: a positive aura with `MOUNT_CANCELS` cast on a MOUNTED
/// victim must fail `BAD_TARGETS` (10) — C++
/// (`Spell.cpp:5588-5590`). Staging: custom 91984 (positive `APPLY_AURA`
/// FRIEND + `AURA_INTERRUPT_MOUNT_CANCELS` 0x20000) at `p2` with
/// `UNIT_FIELD_MOUNTDISPLAYID` 100. RED pre-fix: `Started` (no mount arm).
#[test]
fn probe_408_gat21_mounted_victim_fails_10() {
    use mangos_spells::defines::effect;
    let mut stores = trace_stores();
    let mut row = gate_spell(91984);
    row.custom = 0x004;
    row.aura_interrupt_flags = 0x0002_0000;
    row.effects[0] = fx1(effect::APPLY_AURA, 21, 0);
    stores.spells.spells.insert(row.id, row);
    let mut fix = setup_with_stores(stores, 40826);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    fix.map
        .unit_base_mut(p2)
        .expect("victim")
        .values()
        .set_u32(offsets::UNIT_FIELD_MOUNTDISPLAYID, 100);
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91984);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91984,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("408 GAT-21c mounted victim => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_BAD_TARGETS),
        "mounted victim with MOUNT_CANCELS must fail 10; RED pre-fix: Started"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][4], 2, "status byte must be 2");
    assert_eq!(packets[0][5], 10, "wire byte must be 10");
}

/// JEF-408 GAT-21 shapeshift leg: a positive aura with
/// `SHAPESHIFTING_CANCELS` cast on a SHAPESHIFTED victim must
/// fail `BAD_TARGETS` (10) — C++ (`Spell.cpp:5585-5587`,
/// `IsShapeShifted` `Unit.cpp:6006-6015`: form nonzero with no
/// `STANCE` flag). A stance-form victim (flags1 `STANCE`) is
/// not shifted and the cast proceeds. Positivity gates only
/// the bounce arm (`:5581`), so a NON-positive flagged aura
/// fails 10 on the shifted victim too and proceeds with
/// form 0. Staging: custom 91983 (positive `APPLY_AURA`
/// FRIEND + interrupt `0x8000`) and 91979 (debuff twin, no
/// custom) at `p2` with form byte 2 (`FORM_SHIFTED`,
/// flags1 0), then 3 (`FORM_STANCE`), then 0. RED pre-fix:
/// `Started` (no shapeshift arm).
#[test]
fn probe_408_gat21_shapeshifted_victim_fails_10() {
    use mangos_spells::defines::effect;
    let mut stores = trace_stores();
    let mut row = gate_spell(91983);
    row.custom = 0x004;
    row.aura_interrupt_flags = 0x0000_8000;
    row.effects[0] = fx1(effect::APPLY_AURA, 21, 0);
    stores.spells.spells.insert(row.id, row);
    let mut neg = gate_spell(91979);
    neg.attributes = 0x0400_0000; // SPELL_ATTR_AURA_IS_DEBUFF, bit 26
    neg.aura_interrupt_flags = 0x0000_8000;
    neg.effects[0] = fx1(effect::APPLY_AURA, 21, 0);
    assert!(
        !neg.is_positive_spell(),
        "precondition: 91979 stages non-positive"
    );
    stores.spells.spells.insert(neg.id, neg);
    let mut fix = setup_with_stores(stores, 40829);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    fix.map
        .unit_base_mut(p2)
        .expect("victim")
        .values()
        .set_byte(offsets::UNIT_FIELD_BYTES_1, 2, FORM_SHIFTED as u8);
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91983);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91983,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("408 GAT-21 shifted victim => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_BAD_TARGETS),
        "shifted victim with SHAPESHIFTING_CANCELS must fail 10; RED pre-fix: Started"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][4], 2, "status byte must be 2");
    assert_eq!(packets[0][5], 10, "wire byte must be 10");
    // Stance direction: the same cast at a stance-form victim
    // proceeds (stance is not shifted).
    let _ = fix.map.drain_events();
    fix.map
        .unit_base_mut(p2)
        .expect("victim")
        .values()
        .set_byte(offsets::UNIT_FIELD_BYTES_1, 2, FORM_STANCE as u8);
    let outcome = fix.map.cast_spell(
        p1,
        91983,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("408 GAT-21 stance victim => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "stance-form victim is not shifted: cast proceeds"
    );
    // Non-positive direction: the flagged debuff twin fails 10
    // on the shifted victim (positivity gates only the bounce
    // arm) and proceeds with form 0.
    teach_only(&mut fix, p1, 91979);
    let _ = fix.map.drain_events();
    fix.map
        .unit_base_mut(p2)
        .expect("victim")
        .values()
        .set_byte(offsets::UNIT_FIELD_BYTES_1, 2, FORM_SHIFTED as u8);
    let outcome = fix.map.cast_spell(
        p1,
        91979,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("408 GAT-21 shifted victim, non-positive => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_BAD_TARGETS),
        "shifted victim with flagged non-positive aura must fail 10"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][4], 2, "status byte must be 2");
    assert_eq!(packets[0][5], 10, "wire byte must be 10");
    let _ = fix.map.drain_events();
    fix.map
        .unit_base_mut(p2)
        .expect("victim")
        .values()
        .set_byte(offsets::UNIT_FIELD_BYTES_1, 2, 0);
    let outcome = fix.map.cast_spell(
        p1,
        91979,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("408 GAT-21 form-0 victim, non-positive => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "form-0 victim: flagged non-positive aura proceeds"
    );
}

// ===== JEF-408 GAT-20 hostile-pair reaction fix (Batch-8b 10/11)
// (fixer-staged, LIVE pins). Each asserts FIXED behavior per the C++
// bodies cited; the RED set failed on pre-fix code (see slice report),
// the guards stayed green both sides. =====

/// JEF-408 GAT-20 explicit:19 re-proof: a friendly-mode spell (91005,
/// mode 21) from a player at a creature still fails `BAD_TARGETS` (10)
/// — the hostile pair denies on friendly modes. GREEN both (pre-fix
/// xor and post-fix `IsValidHelpfulTarget` arm agree; the golden
/// `explicit:19` row pins the same verdict in the DRT).
#[test]
fn probe_408_gat20_explicit19_still_denies() {
    let mut fix = setup(40842);
    let p1 = fix.p1;
    let hum = fix.hum;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, hum);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, hum, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91005);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91005,
        CastTarget::Unit(hum),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("408 GAT-20 explicit:19 => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_BAD_TARGETS),
        "mode-21 player->creature must fail 10 (helpful arm)"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][4], 2, "status byte must be 2");
    assert_eq!(packets[0][5], 10, "wire byte must be 10");
}

/// JEF-408 GAT-20 mode-53 enemy arm: a mode-53 spell at a FRIENDLY unit
/// must fail `BAD_TARGETS` — C++ checks 53 as explicit-negative
/// (`IsExplicitNegativeTarget`, `SpellEntry.h:250-262`) via
/// `IsValidAttackTarget` (`Spell.cpp:5738-5747`), and 53 spells carry
/// unit targets (`:3013-3025`). Staging: 91011 (mode 53) at p2.
/// RED pre-fix: `Started` (53 skipped the xor).
#[test]
fn probe_408_gat20_mode53_friendly_denies() {
    let mut fix = setup(40832);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91011);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91011,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("408 GAT-20 53a friendly-53 => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_BAD_TARGETS),
        "mode-53 at friendly unit must fail 10; RED pre-fix: Started"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][4], 2, "status byte must be 2");
    assert_eq!(packets[0][5], 10, "wire byte must be 10");
}

/// JEF-408 GAT-20 mode-53 guard (golden `explicit:24` shape): a mode-53
/// spell at a HOSTILE unit starts — the enemy arm passes hostile pairs.
/// GREEN both (pre-fix skip and post-fix enemy arm agree).
#[test]
fn probe_408_gat20_mode53_hostile_allows() {
    let mut fix = setup(40833);
    let p1 = fix.p1;
    let hum = fix.hum;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, hum);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, hum, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91011);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91011,
        CastTarget::Unit(hum),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("408 GAT-20 53b hostile-53 => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "mode-53 at hostile unit must start (enemy arm passes)"
    );
}

/// JEF-408 GAT-20 mode-35 friendly arm: a mode-35 (`TARGET_UNIT_PARTY`)
/// spell at a HOSTILE unit must fail `BAD_TARGETS` — C++ checks 35 as
/// explicit-positive (`IsExplicitPositiveTarget`, `SpellEntry.h:233-248`)
/// via `IsValidHelpfulTarget` (`Spell.cpp:5728-5737`), and 35 spells
/// carry client unit targets (`:2658-2662`). Staging: custom 91980
/// (mode 35, 91005 shape) at hum. RED pre-fix: `Started` (35 routed
/// via the caster-centered arm with no hostility check).
#[test]
fn probe_408_gat20_mode35_hostile_denies() {
    let mut stores = trace_stores();
    let mut row = gate_spell(91980);
    row.effects[0] = fx1(2, 35, 0);
    stores.spells.spells.insert(row.id, row);
    let mut fix = setup_with_stores(stores, 40834);
    let p1 = fix.p1;
    let hum = fix.hum;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, hum);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, hum, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91980);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91980,
        CastTarget::Unit(hum),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("408 GAT-20 35a hostile-35 => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_BAD_TARGETS),
        "mode-35 at hostile unit must fail 10; RED pre-fix: Started"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][4], 2, "status byte must be 2");
    assert_eq!(packets[0][5], 10, "wire byte must be 10");
}

/// JEF-408 GAT-20 mode-35 guard: a mode-35 spell at a FRIENDLY unit
/// starts — the helpful arm passes friendly pairs. Staging: custom
/// 91980 at p2. GREEN both (pre-fix caster-centered pass and post-fix
/// helpful arm agree).
#[test]
fn probe_408_gat20_mode35_friendly_allows() {
    let mut stores = trace_stores();
    let mut row = gate_spell(91980);
    row.effects[0] = fx1(2, 35, 0);
    stores.spells.spells.insert(row.id, row);
    let mut fix = setup_with_stores(stores, 40835);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91980);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91980,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("408 GAT-20 35b friendly-35 => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "mode-35 at friendly unit must start (helpful arm passes)"
    );
}

/// JEF-408 GAT-20 mode-35 self guard: a mode-35 self cast starts — the
/// friendly-self null-unit skip covers 35 (C++ skips unit checks when
/// the target is the caster, `non_caster_target`, `Spell.cpp:5611`).
/// Staging: custom 91980 `SelfCast`. GREEN both.
#[test]
fn probe_408_gat20_mode35_self_starts() {
    let mut stores = trace_stores();
    let mut row = gate_spell(91980);
    row.effects[0] = fx1(2, 35, 0);
    stores.spells.spells.insert(row.id, row);
    let mut fix = setup_with_stores(stores, 40836);
    let p1 = fix.p1;
    fix.map.now_ms = 0;
    fix.map
        .teleport_unit_within_map(p1, Position::new(0.0, 0.0, 10.0, orient(false)));
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91980);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91980,
        CastTarget::SelfCast,
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("408 GAT-20 35c self-35 => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "mode-35 self cast must start"
    );
}

/// JEF-408 GAT-20 mode-35 dest mask: a mode-35 spell with a non-unit
/// target fails `BAD_TARGETS` — 35 is explicitly-selected-unit
/// (`SpellEntry.h:264-279`), so the GAT-18 mask-failure family covers
/// it. Staging: custom 91980 at a dest point. RED pre-fix: `Started`
/// (caster-centered arm ignored the target).
#[test]
fn probe_408_gat20_mode35_dest_denies() {
    let mut stores = trace_stores();
    let mut row = gate_spell(91980);
    row.effects[0] = fx1(2, 35, 0);
    stores.spells.spells.insert(row.id, row);
    let mut fix = setup_with_stores(stores, 40837);
    let p1 = fix.p1;
    fix.map.now_ms = 0;
    fix.map
        .teleport_unit_within_map(p1, Position::new(0.0, 0.0, 10.0, orient(false)));
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91980);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91980,
        CastTarget::Dest(Position::new(5.0, 0.0, 10.0, 0.0)),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("408 GAT-20 35d dest-35 => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_BAD_TARGETS),
        "mode-35 at dest must fail 10 (mask); RED pre-fix: Started"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][4], 2, "status byte must be 2");
    assert_eq!(packets[0][5], 10, "wire byte must be 10");
}

/// JEF-408 GAT-20 pet rule (positive branch): an owned creature casting
/// a POSITIVE non-explicit-mode spell at a hostile victim must fail
/// `BAD_TARGETS` — C++ `Spell.cpp:5752-5762` (`!explicit_target_mode` +
/// `IsCreature` + `GetCharmerOrOwnerGuid` + non-dispel, positive branch
/// vs `IsHostileTo`, here the kind xor). Staging: beast with
/// `SUMMONEDBY = p1` + custom 91981 (mode 25, `custom 0x004` positive)
/// at p2. RED pre-fix: `Started` (no pet rule).
#[test]
fn probe_408_gat20_pet_positive_hostile_denies() {
    let mut stores = trace_stores();
    let mut row = gate_spell(91981);
    row.custom = 0x004;
    row.effects[0] = fx1(2, 25, 0);
    stores.spells.spells.insert(row.id, row);
    let mut fix = setup_with_stores(stores, 40838);
    let beast = fix.beast;
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, beast, p2);
    set_unit_life(&mut fix.map, beast, true, 10, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_pools(&mut fix.map, beast, 0, 100, 100, 100, 100).expect("pools");
    fix.map
        .unit_base_mut(beast)
        .expect("caster")
        .values()
        .set_guid(offsets::UNIT_FIELD_SUMMONEDBY, p1);
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        beast,
        91981,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("408 GAT-20 pet-a owned positive at hostile => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_BAD_TARGETS),
        "owned pet positive at hostile must fail 10; RED pre-fix: Started"
    );
    let packets = cast_result_packets(&mut fix);
    assert!(
        packets.is_empty(),
        "creature caster sends no cast-result packet"
    );
}

/// JEF-408 GAT-20 pet rule owner gate (guard): an UNOWNED creature
/// casting the same positive non-explicit-mode spell at a hostile
/// victim starts — the pet rule needs `GetCharmerOrOwnerGuid`.
/// Staging: beast with empty summoned/charmed fields + 91981 at p2.
/// GREEN both.
#[test]
fn probe_408_gat20_pet_unowned_allows() {
    let mut stores = trace_stores();
    let mut row = gate_spell(91981);
    row.custom = 0x004;
    row.effects[0] = fx1(2, 25, 0);
    stores.spells.spells.insert(row.id, row);
    let mut fix = setup_with_stores(stores, 40839);
    let beast = fix.beast;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, beast, p2);
    set_unit_life(&mut fix.map, beast, true, 10, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_pools(&mut fix.map, beast, 0, 100, 100, 100, 100).expect("pools");
    fix.map
        .unit_base_mut(beast)
        .expect("caster")
        .values()
        .set_guid(offsets::UNIT_FIELD_SUMMONEDBY, ObjectGuid::EMPTY);
    fix.map
        .unit_base_mut(beast)
        .expect("caster")
        .values()
        .set_guid(offsets::UNIT_FIELD_CHARMEDBY, ObjectGuid::EMPTY);
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        beast,
        91981,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("408 GAT-20 pet-b unowned positive at hostile => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "unowned creature positive at hostile must start (no pet rule)"
    );
}

/// JEF-408 GAT-20 pet rule friendly pass (guard): an owned creature
/// casting a POSITIVE non-explicit-mode spell at a friendly victim
/// starts — the positive branch denies only hostiles. Staging: beast
/// with `SUMMONEDBY = p1` + 91981 at hum (same kind). GREEN both.
#[test]
fn probe_408_gat20_pet_positive_friendly_allows() {
    let mut stores = trace_stores();
    let mut row = gate_spell(91981);
    row.custom = 0x004;
    row.effects[0] = fx1(2, 25, 0);
    stores.spells.spells.insert(row.id, row);
    let mut fix = setup_with_stores(stores, 40840);
    let beast = fix.beast;
    let p1 = fix.p1;
    let hum = fix.hum;
    fix.map.now_ms = 0;
    park_duel(&mut fix, beast, hum);
    set_unit_life(&mut fix.map, beast, true, 10, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, hum, true, 10, 100, 100, 0, false).expect("victim life");
    set_pools(&mut fix.map, beast, 0, 100, 100, 100, 100).expect("pools");
    fix.map
        .unit_base_mut(beast)
        .expect("caster")
        .values()
        .set_guid(offsets::UNIT_FIELD_SUMMONEDBY, p1);
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        beast,
        91981,
        CastTarget::Unit(hum),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("408 GAT-20 pet-c owned positive at friendly => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "owned pet positive at friendly must start (branch passes)"
    );
}

/// JEF-408 GAT-20 pet rule (negative branch): an owned creature casting
/// a NEGATIVE non-explicit-mode spell at a friendly victim must fail
/// `BAD_TARGETS` — C++ `Spell.cpp:5763-5766` (negative branch vs
/// `IsFriendlyTo`, here the kind xor). Staging: beast with
/// `SUMMONEDBY = p1` + custom 91982 (mode 25, `custom 0x002`
/// negative) at hum (same kind). RED pre-fix: `Started`.
#[test]
fn probe_408_gat20_pet_negative_friendly_denies() {
    let mut stores = trace_stores();
    let mut row = gate_spell(91982);
    row.custom = 0x002;
    row.effects[0] = fx1(2, 25, 0);
    stores.spells.spells.insert(row.id, row);
    let mut fix = setup_with_stores(stores, 40841);
    let beast = fix.beast;
    let p1 = fix.p1;
    let hum = fix.hum;
    fix.map.now_ms = 0;
    park_duel(&mut fix, beast, hum);
    set_unit_life(&mut fix.map, beast, true, 10, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, hum, true, 10, 100, 100, 0, false).expect("victim life");
    set_pools(&mut fix.map, beast, 0, 100, 100, 100, 100).expect("pools");
    fix.map
        .unit_base_mut(beast)
        .expect("caster")
        .values()
        .set_guid(offsets::UNIT_FIELD_SUMMONEDBY, p1);
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        beast,
        91982,
        CastTarget::Unit(hum),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("408 GAT-20 pet-d owned negative at friendly => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_BAD_TARGETS),
        "owned pet negative at friendly must fail 10; RED pre-fix: Started"
    );
    let packets = cast_result_packets(&mut fix);
    assert!(
        packets.is_empty(),
        "creature caster sends no cast-result packet"
    );
}

// ===== Batch-8c runtime RED legs: JEF-407 handler-path arms (a/b/c)
// (coordinator-triaged, `#[ignore]`d for fixer adoption). C++ checks
// known-spell, passive, and self-negative ONLY in the client opcode
// handler (`SpellHandler.cpp:291-328`): unknown ids and untaught or
// passive spells are dropped silently (no `SMSG_CAST_RESULT`), and an
// explicit negative unit target on self fails `BAD_TARGETS` (10) with
// a packet. Internal (triggered) casts skip all three checks. The
// handler shape in `cast_spell` is `!triggered && !skip_known &&
// cast_item.is_none()` (only `on_cast_spell`/`on_self_res` call with
// `Default`); every other internal caller passes `skip_known` or
// `triggered`. =====

/// JEF-407 arm (a), triggered half (golden known:2/triggered:0): a
/// triggered cast of an untaught spell must proceed — C++ has no
/// known check outside the client handler, so triggered unknown
/// ALLOWS. Staging: knows-cleared + triggered 91001 `SelfCast`.
/// RED pre-fix: `Failed(145)`.
#[test]
fn probe_407a_triggered_unknown_allowed() {
    let mut fix = setup(40710);
    let p1 = fix.p1;
    fix.map.now_ms = 0;
    fix.map
        .teleport_unit_within_map(p1, Position::new(0.0, 0.0, 10.0, orient(false)));
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_class(&mut fix, p1, 8);
    fix.map
        .player_mut(p1)
        .expect("caster player")
        .deferred
        .spells
        .clear();
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91001,
        CastTarget::SelfCast,
        CastOptions {
            triggered: true,
            ..Default::default()
        },
    );
    eprintln!("407a triggered unknown self => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "triggered unknown must start (no known check off-handler); RED pre-fix: Failed(145)"
    );
    let packets = cast_result_packets(&mut fix);
    assert!(
        packets.is_empty(),
        "triggered success stays silent (0 packets)"
    );
}

/// JEF-407 arm (a), client half (golden smoke:4,9 + precedence:1,2):
/// a client-path cast of an untaught spell must drop SILENTLY — C++
/// returns from the handler with no packet
/// (`SpellHandler.cpp:299-306`). Only the wire is pinned: the outcome
/// shape is `UnknownSpell` (shared with the unknown-id arm).
/// Companion to banked `probe_414_arm1_l0` (restaged by this fix
/// to a taught pet-missing control). RED pre-fix: 1 packet.
#[test]
fn probe_407a_nontriggered_unknown_silent() {
    let mut fix = setup(40711);
    let p1 = fix.p1;
    fix.map.now_ms = 0;
    fix.map
        .teleport_unit_within_map(p1, Position::new(0.0, 0.0, 10.0, orient(false)));
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_class(&mut fix, p1, 8);
    fix.map
        .player_mut(p1)
        .expect("caster player")
        .deferred
        .spells
        .clear();
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91001,
        CastTarget::SelfCast,
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("407a client unknown self => {outcome:?}");
    let packets = cast_result_packets(&mut fix);
    eprintln!(
        "407a client unknown wire: {} packets (want 0); RED pre-fix: 1",
        packets.len()
    );
    assert!(
        packets.is_empty(),
        "client unknown must drop silently; RED pre-fix: 1 packet"
    );
}

/// JEF-407 arm (b), client half: a client-path cast of a TAUGHT
/// passive spell must drop SILENTLY — C++ drops
/// `IsPassiveSpell()` in the handler (`SpellHandler.cpp:300`), same
/// arm as untaught. Only the wire is pinned (fixer picks the outcome
/// shape). Staging: taught 91051 (passive, cost 10) + no GCD.
/// SIBLING WARNING: the 407(b) fix also silences live
/// `probe_414_arm2_l2` (passive + GCD asserts 1 packet); that pin
/// must move to a triggered cast post-414. RED pre-fix: Started + 1
/// success packet.
#[test]
fn probe_407b_passive_client_silent() {
    let mut fix = setup(40712);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91051);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91051,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("407b client passive => {outcome:?}");
    let packets = cast_result_packets(&mut fix);
    eprintln!(
        "407b client passive wire: {} packets (want 0); RED pre-fix: 1",
        packets.len()
    );
    assert!(
        packets.is_empty(),
        "client passive must drop silently; RED pre-fix: 1 packet"
    );
}

/// JEF-407 arm (b), internal half ("internal allows both sides"): a
/// triggered cast of an UNTAUGHT passive must proceed — triggered
/// skips the known check (arm (a)) and the passive drop is
/// handler-only. Staging: knows-cleared + triggered 91051 at `p2`.
/// RED pre-fix: `Failed(145)`.
#[test]
fn probe_407b_triggered_passive_untaught_allowed() {
    let mut fix = setup(40713);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    fix.map
        .player_mut(p1)
        .expect("caster player")
        .deferred
        .spells
        .clear();
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91051,
        CastTarget::Unit(p2),
        CastOptions {
            triggered: true,
            ..Default::default()
        },
    );
    eprintln!("407b triggered untaught passive => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "triggered untaught passive must start; RED pre-fix: Failed(145)"
    );
    let packets = cast_result_packets(&mut fix);
    assert!(
        packets.is_empty(),
        "triggered success stays silent (0 packets)"
    );
}

/// JEF-407 arm (c): an explicit negative unit target on SELF must fail
/// `BAD_TARGETS` (10) with a packet — C++ sends it from the handler
/// (`SpellHandler.cpp:316-328`); internal self-negative casts stay
/// legal. Mode 25 (`TARGET_UNIT`) is explicitly-selected but in
/// neither GAT-20 mode set, so no landed gate fires: the handler arm
/// is the only cover. (No `trace_stores` row pairs an explicit
/// non-enemy mode with a negative spell — mode-25 effect-2 rows read
/// positive via the positive-target fallback — hence the probe-local
/// custom, per the GAT-20 91982 precedent.) Staging: custom 91981
/// (mode 25, `custom 0x002` negative) taught to `p1`, cast at
/// `Unit(p1)` self. RED pre-fix: Started. Adopted by the 407c
/// handler arm (ignore removed in place, body untouched).
#[test]
fn probe_407c_self_negative_bad_targets() {
    let mut stores = trace_stores();
    let mut row = gate_spell(91981);
    row.custom = 0x002;
    row.effects[0] = fx1(2, 25, 0);
    stores.spells.spells.insert(row.id, row);
    let mut fix = setup_with_stores(stores, 40714);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91981);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let staged = fix
        .map
        .stores
        .spells
        .get(91981)
        .cloned()
        .expect("91981 custom");
    assert!(
        !staged.is_positive_spell_for(true) && !staged.is_positive_spell_for(false),
        "precondition: 91981 is negative on both sides"
    );
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91981,
        CastTarget::Unit(p1),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("407c self negative mode-25 => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_BAD_TARGETS),
        "self negative explicit-unit must fail 10; RED pre-fix: Started"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][4], 2, "status byte must be 2");
    assert_eq!(packets[0][5], 10, "wire byte must be 10");
}

// ===== Batch-8c runtime RED legs: JEF-413 AV shredder gate
// (coordinator-triaged, `#[ignore]`d for fixer adoption, ONE commit).
// C++ runs the BG check mid-chain (`Spell.cpp:5840-5845`: after
// `CheckRange`, before `CheckPower`), skips it for triggered AND
// by-aura casts (`!m_IsTriggeredSpell && !m_triggeredByAuraSpell`),
// and the AV override fails `SPELL_FAILED_SPELL_UNAVAILABLE`, which
// is 99 — Rust's hardcoded `0x2F` (47) is `NEED_AMMO`, the wrong
// code. Rust also runs the check LAST. Golden flips: av:2,6,11 ->
// deny:99; av:7,8 -> allow; av:9,10 hold. The position move
// (post-check_target/pre-power) rides the same commit with no
// dedicated probe: no later gate can fail for the fixed 21565/21544
// rows (cost-0, reagentless, stance-free), so position has no
// fixture-discriminable behavior. Arm (c) (AV-vs-virtual) is
// behaviorally vacuous — no probe. =====

/// Stage a type-1 AV battleground whose `team` shredder slot is held
/// by `owner` riding the `body` pet (JEF-413 probe helper; mirrors
/// the DRT `ctx.av` staging).
fn stage_av_shredder_owner_413(
    fix: &mut Fixture,
    team: usize,
    owner: ObjectGuid,
    body: ObjectGuid,
) {
    let safe = mangos_world_data::battlegrounds::WorldSafeLoc {
        id: 0,
        map_id: 0,
        x: 0.0,
        y: 0.0,
        z: 0.0,
        orientation: 0.0,
    };
    fix.map.bg = Some(Box::new(crate::battlegrounds::BgState::new(
        crate::battlegrounds::BgInit {
            bg_type_id: 1,
            bracket_id: 0,
            client_instance_id: 0,
            name: String::new(),
            min_players_per_team: 0,
            max_players_per_team: 0,
            alliance_win_spell: 0,
            alliance_lose_spell: 0,
            horde_win_spell: 0,
            horde_lose_spell: 0,
            alliance_start: safe,
            horde_start: safe,
            player_skin_ref_loot_id: 0,
            level_min: 0,
            level_max: 0,
        },
        0,
    )));
    if let Some(bg) = fix.map.bg.as_mut()
        && let crate::battlegrounds::BgKind::Av(av) = &mut bg.kind
    {
        av.shredder_owners[team] = owner;
    }
    fix.map.pets.insert(body, new_pet(owner));
}

/// JEF-413 code leg (golden av:2): a shredder summon while the team's
/// shredder is held must fail 99 (`SPELL_UNAVAILABLE`) — Rust's
/// `0x2F` (47) is `NEED_AMMO`. Staging: AV + owner[0]=p2 on shredder
/// + taught 21565 (A2) at `Unit(p2)`. RED pre-fix: `Failed(47)`.
#[test]
fn probe_413_code_shredder_deny_99() {
    let mut fix = setup(41320);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 21565);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let shred = fix.shred;
    stage_av_shredder_owner_413(&mut fix, 0, p2, shred);
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        21565,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("413 code held shredder => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(99),
        "held shredder must fail 99; RED pre-fix: Failed(47)"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][4], 2, "status byte must be 2");
    assert_eq!(packets[0][5], 99, "wire byte must be 99");
}

/// JEF-413 triggered leg (golden av:7): a TRIGGERED shredder summon
/// skips the AV gate entirely (`Spell.cpp:5832`) — C++ never consults
/// the battleground. Staging: av:2 shape + `triggered`. (Taught: the
/// known check is 407's business, not this leg's.) RED pre-fix:
/// `Failed(47)`.
#[test]
fn probe_413_triggered_shredder_skips() {
    let mut fix = setup(41321);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 21565);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let shred = fix.shred;
    stage_av_shredder_owner_413(&mut fix, 0, p2, shred);
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        21565,
        CastTarget::Unit(p2),
        CastOptions {
            triggered: true,
            ..Default::default()
        },
    );
    eprintln!("413 triggered held shredder => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "triggered shredder must skip the AV gate; RED pre-fix: Failed(47)"
    );
    let packets = cast_result_packets(&mut fix);
    assert!(
        packets.is_empty(),
        "triggered success stays silent (0 packets)"
    );
}

/// JEF-413 by-aura leg (golden av:8): a by-aura (non-triggered)
/// shredder summon skips the AV gate (`!m_triggeredByAuraSpell`,
/// `Spell.cpp:5833`) — mirrors av:8 exactly (`byaura` bool set,
/// aura-spell id 0). Staging: av:2 shape + `triggered_by_aura`. RED
/// pre-fix: `Failed(47)`.
#[test]
fn probe_413_byaura_shredder_skips() {
    let mut fix = setup(41322);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 21565);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let shred = fix.shred;
    stage_av_shredder_owner_413(&mut fix, 0, p2, shred);
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        21565,
        CastTarget::Unit(p2),
        CastOptions {
            triggered_by_aura: true,
            ..Default::default()
        },
    );
    eprintln!("413 by-aura held shredder => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "by-aura shredder must skip the AV gate; RED pre-fix: Failed(47)"
    );
    let packets = cast_result_packets(&mut fix);
    eprintln!("413 by-aura wire: {} packets", packets.len());
}

/// JEF-577 generic-max leg (golden range:4 shape + triggered): a
/// triggered cast past max range skips the generic arm. Staging:
/// 91004 (STD max 30) at hum 35yd out, triggered. RED pre-fix:
/// `Failed(89)`.
#[test]
fn probe_577_generic_max_triggered_allows() {
    let mut fix = setup(57710);
    let p1 = fix.p1;
    let hum = fix.hum;
    fix.map.now_ms = 0;
    fix.map
        .teleport_unit_within_map(p1, Position::new(0.0, 0.0, 10.0, orient(true)));
    fix.map
        .teleport_unit_within_map(hum, Position::new(-35.0, 0.0, 10.0, orient(false)));
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, hum, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91004);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91004,
        CastTarget::Unit(hum),
        CastOptions {
            triggered: true,
            ..Default::default()
        },
    );
    eprintln!("577 generic-max triggered => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "triggered past-max must skip the generic arm; RED pre-fix: Failed(89)"
    );
    let packets = cast_result_packets(&mut fix);
    assert!(
        packets.is_empty(),
        "triggered success stays silent (0 packets)"
    );
}

/// JEF-577 generic-min leg (golden range:5 shape + triggered): a
/// triggered cast inside min range skips the generic arm. Staging:
/// 91077 (MIN5) at hum 3yd out, triggered. RED pre-fix:
/// `Failed(118)`.
#[test]
fn probe_577_generic_min_triggered_allows() {
    let mut fix = setup(57711);
    let p1 = fix.p1;
    let hum = fix.hum;
    fix.map.now_ms = 0;
    fix.map
        .teleport_unit_within_map(p1, Position::new(0.0, 0.0, 10.0, orient(false)));
    fix.map
        .teleport_unit_within_map(hum, Position::new(3.0, 0.0, 10.0, orient(true)));
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, hum, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91077);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91077,
        CastTarget::Unit(hum),
        CastOptions {
            triggered: true,
            ..Default::default()
        },
    );
    eprintln!("577 generic-min triggered => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "triggered inside-min must skip the generic arm; RED pre-fix: Failed(118)"
    );
    let packets = cast_result_packets(&mut fix);
    assert!(
        packets.is_empty(),
        "triggered success stays silent (0 packets)"
    );
}

/// JEF-577 combat-reach leg (golden range:2 shape + triggered): a
/// triggered combat-range cast past melee reach skips the reach arm
/// (facing already skips via `need_face`). Staging: 91074
/// (`RANGE_COMBAT`) at hum 9yd out, triggered. RED pre-fix:
/// `Failed(89)`.
#[test]
fn probe_577_combat_reach_triggered_allows() {
    let mut fix = setup(57712);
    let p1 = fix.p1;
    let hum = fix.hum;
    fix.map.now_ms = 0;
    fix.map
        .teleport_unit_within_map(p1, Position::new(0.0, 0.0, 10.0, orient(false)));
    fix.map
        .teleport_unit_within_map(hum, Position::new(9.0, 0.0, 10.0, orient(true)));
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, hum, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91074);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91074,
        CastTarget::Unit(hum),
        CastOptions {
            triggered: true,
            ..Default::default()
        },
    );
    eprintln!("577 combat-reach triggered => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "triggered past-reach must skip the combat arm; RED pre-fix: Failed(89)"
    );
    let packets = cast_result_packets(&mut fix);
    assert!(
        packets.is_empty(),
        "triggered success stays silent (0 packets)"
    );
}

/// JEF-577 dest-range leg: a triggered dest cast past max range skips
/// the dest arm (dest LOS still runs for triggered, per the oracle —
/// the point sits on a proven-clear ray). Staging: 91015 (mode 8,
/// STD max 30) at `Dest(-35, 5, 10)` (dist ~35.4), triggered. RED
/// pre-fix: `Failed(89)`.
#[test]
fn probe_577_dest_range_triggered_allows() {
    let mut fix = setup(57713);
    let p1 = fix.p1;
    fix.map.now_ms = 0;
    fix.map
        .teleport_unit_within_map(p1, Position::new(0.0, 0.0, 10.0, orient(false)));
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91015);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91015,
        CastTarget::Dest(Position::new(-35.0, 5.0, 10.0, 0.0)),
        CastOptions {
            triggered: true,
            ..Default::default()
        },
    );
    eprintln!("577 dest-range triggered => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "triggered past-max dest must skip the dest arm; RED pre-fix: Failed(89)"
    );
    let packets = cast_result_packets(&mut fix);
    assert!(
        packets.is_empty(),
        "triggered success stays silent (0 packets)"
    );
}

/// JEF-577 by-aura leg (pins the `||by_aura` half of the wrap on the
/// generic arm): a by-aura (non-triggered) cast past max range skips
/// the generic arm. Staging: range:4 shape + `triggered_by_aura`,
/// caster facing the victim (passes `need_face` either way). RED
/// pre-fix: `Failed(89)`.
#[test]
fn probe_577_generic_max_byaura_allows() {
    let mut fix = setup(57714);
    let p1 = fix.p1;
    let hum = fix.hum;
    fix.map.now_ms = 0;
    fix.map
        .teleport_unit_within_map(p1, Position::new(0.0, 0.0, 10.0, orient(true)));
    fix.map
        .teleport_unit_within_map(hum, Position::new(-35.0, 0.0, 10.0, orient(false)));
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, hum, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91004);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91004,
        CastTarget::Unit(hum),
        CastOptions {
            triggered_by_aura: true,
            ..Default::default()
        },
    );
    eprintln!("577 generic-max by-aura => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "by-aura past-max must skip the generic arm; RED pre-fix: Failed(89)"
    );
    let packets = cast_result_packets(&mut fix);
    eprintln!("577 generic-max by-aura wire: {} packets", packets.len());
}

// ===== Batch-8c runtime RED legs: JEF-410 GAT-5/6/14 (GAT-16 skipped
// per the batch-split ruling pending). GAT-5: C++ `CheckPower`
// returns OK early for triggered casts (`Spell.cpp:7105-7106`),
// skipping the combo gate — the guard is `!triggered` ONLY (no
// by-aura half; do NOT copy the 577 shape). GAT-6 CLOSED
// (410-GAT-6): the overpower window — C++ enforces it
// purely by EXPIRY CLEARING (`UpdateReactives`,
// `Unit.cpp:9496-9537`: timer + target + warrior combo
// cleared every tick) with NO cast-time reactive gate
// (`:7108` checks combo-target only); Rust dropped the
// `reactive==victim && deadline > now` conjunct and
// sweeps expired marks in `update_reactives` every
// tick. GAT-14: `CalculatePowerCost` parity
// (`Spell.cpp:7028-7099`) — (a) the rank term (`perlevel *
// (rank/5 - base)`, rank = skill value or creature level, capped at
// `maxLevel*5`; Rust hardcodes rank 0), (b) the school flat mod
// (`UNIT_FIELD_POWER_COST_MODIFIER`), (c) creature-level scaling
// (`SPELL_ATTR_SCALES_WITH_CREATURE_LEVEL`), (d) the school pct mult
// (`UNIT_FIELD_POWER_COST_MULTIPLIER`). Zero golden flips: (b)/(d)
// goldens pin the HOLDER/spellmod path, never the unit fields; (a)
// needs a creature caster (players read rank 0 without skill data).
// (b)/(d) pin the field READ; aura maintenance of the fields is
// triaged follow-up. =====

/// JEF-410 GAT-5 (golden combo:10 / id95): a triggered finisher off
/// the combo target must ALLOW — C++ `CheckPower` returns OK before
/// the combo gate for triggered casts (`Spell.cpp:7105-7106`).
/// Staging: combo `p2` + target `hum` + triggered 91034 (mirrors
/// banked `probe_414_arm1_l4`, which records `Failed(70)` wire 0).
/// Guard is `!triggered` ONLY. RED pre-fix: `Failed(70)`.
#[test]
fn probe_410_gat5_triggered_finisher_off_target_allows() {
    let mut fix = setup(41050);
    let p1 = fix.p1;
    let hum = fix.hum;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, hum);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, hum, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91034);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    fix.map.player_mut(p1).expect("caster player").combo_target = fix.p2;
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91034,
        CastTarget::Unit(hum),
        CastOptions {
            triggered: true,
            ..Default::default()
        },
    );
    eprintln!("410 GAT-5 triggered finisher off-target => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "triggered finisher must skip the combo gate; RED pre-fix: Failed(70)"
    );
    let packets = cast_result_packets(&mut fix);
    assert!(
        packets.is_empty(),
        "triggered success stays silent (0 packets)"
    );
}

/// JEF-410 GAT-6 gate leg: a warrior finisher at the combo target
/// with NO reactive window (raw mark, never dodged) must START — C++
/// `:7108` checks combo-target only; there is no cast-time
/// reactive/deadline gate. Staging: warrior p1 + `add_combo_points`
/// on hum + taught 91034, no dodge raised. RED pre-fix: `Failed(10)`
/// (reactive `None` fails `overpower_live`).
#[test]
fn probe_410_gat6_raw_mark_enables_warrior_finisher() {
    let mut fix = setup(41060);
    let p1 = fix.p1;
    let hum = fix.hum;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, hum);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, hum, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 1);
    teach_only(&mut fix, p1, 91034);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    fix.map.add_combo_points(p1, hum, 1);
    assert!(
        fix.map
            .unit_base(p1)
            .is_some_and(|u| u.reactive_overpower.is_none()),
        "precondition: no reactive window (raw mark only)"
    );
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91034,
        CastTarget::Unit(hum),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("410 GAT-6 raw-mark finisher => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "raw combo mark must enable the finisher (no reactive gate); RED pre-fix: Failed(10)"
    );
    let packets = cast_result_packets(&mut fix);
    eprintln!("410 GAT-6 raw-mark wire: {} packets", packets.len());
}

/// JEF-410 GAT-6 clearing leg: past the 4s dodge deadline the warrior
/// mark must be GONE — combo points, combo target, AND the reactive
/// slot (`Unit.cpp:9504-9530` clears all three at expiry). Staging:
/// warrior p1 dodged by p2 at t=0 (real `raise_melee_procs` path),
/// then `tick` to t=5000. Reads (not the gate) pin the clearing: a
/// post-expiry cast denies `Failed(10)` both pre-fix (dead deadline)
/// and post-fix (cleared combo), so the gate cannot discriminate.
/// Greens under either fix shape (tick sweep or lazy reader
/// clearing). RED pre-fix: combo 1 + target + `Some` reactive.
#[test]
fn probe_410_gat6_expired_window_clears_mark() {
    let mut fix = setup(41061);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    fix.map
        .teleport_unit_within_map(p1, Position::new(0.0, 0.0, 10.0, orient(false)));
    fix.map
        .teleport_unit_within_map(p2, Position::new(2.0, 0.0, 10.0, orient(true)));
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 1);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    fix.map
        .raise_melee_procs(p1, p2, mangos_spells::defines::proc_ex::DODGE, 0, false);
    assert_eq!(
        fix.map.combo_points(p1),
        1,
        "precondition: dodge marked 1 CP"
    );
    assert_eq!(
        fix.map.combo_target(p1),
        p2,
        "precondition: dodge marked p2"
    );
    assert!(
        fix.map
            .unit_base(p1)
            .is_some_and(|u| u.reactive_overpower.is_some()),
        "precondition: reactive window open"
    );
    fix.map.tick(5000, 5000, 1_800_000_000);
    eprintln!(
        "410 GAT-6 post-expiry: cp={} target={:?} reactive={:?}",
        fix.map.combo_points(p1),
        fix.map.combo_target(p1),
        fix.map.unit_base(p1).and_then(|u| u.reactive_overpower)
    );
    assert_eq!(
        fix.map.combo_points(p1),
        0,
        "expired window must clear combo points; RED pre-fix: 1"
    );
    assert_eq!(
        fix.map.combo_target(p1),
        ObjectGuid::EMPTY,
        "expired window must clear the combo target"
    );
    assert!(
        fix.map
            .unit_base(p1)
            .is_some_and(|u| u.reactive_overpower.is_none()),
        "expired window must clear the reactive slot"
    );
}

/// JEF-410 GAT-14(a) rank leg: a level-10 CREATURE casting 91026
/// (cost 50, per-level 10, base 3, `maxLevel` 0) pays
/// `50 + 10 * (10/5 - 3)` = 40 — C++ ranks creatures by level
/// (`Unit::GetSpellRank`, `Unit.cpp:5332`); players without skill
/// data read rank 0 (the Rust shape today, pinned by power:10/11).
/// Staging: hum (level 10, mana 39, `create_mana` 100 so the 580
/// exemption cannot engage) + `skip_known` 91026 at `Unit(p2)`.
/// RED pre-fix: Started (rank-0 cost 20).
#[test]
fn probe_410_gat14a_creature_rank_scales_cost() {
    let mut fix = setup(41070);
    let hum = fix.hum;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, hum, p2);
    set_unit_life(&mut fix.map, hum, true, 10, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_pools(&mut fix.map, hum, 0, 39, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        hum,
        91026,
        CastTarget::Unit(p2),
        CastOptions {
            skip_known: true,
            ..Default::default()
        },
    );
    eprintln!("410 GAT-14(a) creature rank cost => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_NO_POWER),
        "level-10 creature must pay rank cost 40 (39 short); RED pre-fix: Started (rank-0 cost 20)"
    );
    let packets = cast_result_packets(&mut fix);
    assert!(
        packets.is_empty(),
        "creature caster sends no cast-result packet"
    );
}

/// JEF-410 GAT-14(b) flat-mod leg: `UNIT_FIELD_POWER_COST_MODIFIER +
/// school` shifts the cost — C++ adds the field
/// (`Spell.cpp:7080`). Staging: p1 + 91020 (cost 100, school 0) at
/// mana 100 + field `+50` (no spellmod holders: this pins the FIELD
/// read, not the holder path power:14/15 pin). RED pre-fix: Started
/// (field unread). Aura maintenance of the field is triaged
/// follow-up.
#[test]
fn probe_410_gat14b_school_flat_mod_shifts_cost() {
    let mut fix = setup(41071);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91020);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    fix.map
        .player_mut(p1)
        .expect("caster player")
        .unit
        .world
        .object
        .values_mut()
        .set_u32(offsets::UNIT_FIELD_POWER_COST_MODIFIER, 50);
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91020,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("410 GAT-14(b) flat-mod cost => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_NO_POWER),
        "flat +50 must raise cost to 150 (100 short); RED pre-fix: Started"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][5], 77, "wire byte must be 77");
}

/// JEF-410 GAT-14(c) creature-scaling leg: `SPELL_ATTR_SCALES_WITH_
/// CREATURE_LEVEL` (`0x80000`) divides the cost by
/// `(1.117 * spellLevel/casterLevel - 0.1327)` (`Spell.cpp:7082`).
/// Staging: custom 91980 (attr set, cost 100, `spellLevel` 20,
/// per-level 0 to isolate from arm (a), enemy mode) cast by hum
/// (level 10, mana 50, `create_mana` 100) at p2: C++ cost
/// `100/2.1013` = 47; 50 pays. RED pre-fix: `Failed(77)` (unscaled
/// 100).
#[test]
fn probe_410_gat14c_creature_level_scales_cost() {
    let mut stores = trace_stores();
    let mut row = gate_spell(91980);
    row.attributes = 0x0008_0000;
    row.mana_cost = 100;
    row.spell_level = 20;
    row.effects[0] = fx1(2, 6, 0);
    stores.spells.spells.insert(row.id, row);
    let mut fix = setup_with_stores(stores, 41072);
    let hum = fix.hum;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, hum, p2);
    set_unit_life(&mut fix.map, hum, true, 10, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_pools(&mut fix.map, hum, 0, 50, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        hum,
        91980,
        CastTarget::Unit(p2),
        CastOptions {
            skip_known: true,
            ..Default::default()
        },
    );
    eprintln!("410 GAT-14(c) scaled cost => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "scaled cost 47 must fit mana 50; RED pre-fix: Failed(77) (unscaled 100)"
    );
    let packets = cast_result_packets(&mut fix);
    eprintln!("410 GAT-14(c) wire: {} packets", packets.len());
}

/// JEF-410 GAT-14(d) pct-mult leg: `UNIT_FIELD_POWER_COST_
/// MULTIPLIER + school` scales the cost by `(1 + x)` — C++ applies
/// it after the flat mod and creature scaling (`Spell.cpp:7093`).
/// Staging: p1 + 91020 (cost 100, school 0) at mana 100 + field
/// `0.5` (no holders, no scaling attr). RED pre-fix: Started.
/// Aura maintenance of the field is triaged follow-up.
#[test]
fn probe_410_gat14d_school_pct_mult_scales_cost() {
    let mut fix = setup(41073);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91020);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    fix.map
        .player_mut(p1)
        .expect("caster player")
        .unit
        .world
        .object
        .values_mut()
        .set_f32(offsets::UNIT_FIELD_POWER_COST_MULTIPLIER, 0.5);
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91020,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("410 GAT-14(d) pct-mult cost => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_NO_POWER),
        "mult 0.5 must raise cost to 150 (100 short); RED pre-fix: Started"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][5], 77, "wire byte must be 77");
}

/// JEF-578 core leg: a dest cast past max range AND behind the wall
/// must fail 42 (`LINE_OF_SIGHT`) — LOS runs before range. Staging:
/// taught 91015 (mode 8, STD max 30, reagentless) at
/// `Dest(35, 2, 10)`: dist ~35.1 denies range, and the ray crosses
/// the `x = 10` wall plane inside its bounds (`y ~0.6` of `+/- 5`,
/// `z 12` of `-15..35`). RED pre-fix: `Failed(89)`.
#[test]
fn probe_578_dest_range_wall_fails_los() {
    let mut fix = setup(57810);
    let p1 = fix.p1;
    fix.map.now_ms = 0;
    fix.map
        .teleport_unit_within_map(p1, Position::new(0.0, 0.0, 10.0, orient(false)));
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91015);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91015,
        CastTarget::Dest(Position::new(35.0, 2.0, 10.0, 0.0)),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("578 dest range+wall => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_LINE_OF_SIGHT),
        "dest past-range behind wall must fail 42 (LOS first); RED pre-fix: Failed(89)"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][4], 2, "status byte must be 2");
    assert_eq!(packets[0][5], 42, "wire byte must be 42");
}

/// Insert a probe-local 2-rank chain (R1 91978 @30, R2 91979 @50)
/// shaped by `shape` (JEF-579 Arm-A helper). R2 carries the requested
/// spell id; victim level 5 always misses (`5+10 < 30`, `prev 0`).
fn downrank_chain_579(stores: &mut WorldStores, shape: &dyn Fn(&mut SpellEntry)) {
    let mut r1 = gate_spell(91978);
    r1.spell_level = 30;
    r1.custom = 0x004;
    r1.effects[0] = fx1(effect::APPLY_AURA, 21, 0);
    let mut r2 = gate_spell(91979);
    r2.spell_level = 50;
    r2.custom = 0x004;
    r2.effects[0] = fx1(effect::APPLY_AURA, 21, 0);
    shape(&mut r2);
    stores.spells.spells.insert(r1.id, r1);
    stores.spells.spells.insert(r2.id, r2);
    stores.spells.spell_chains.insert(
        91978,
        SpellChainNode {
            prev: 0,
            first: 91978,
            rank: 1,
            req: 0,
        },
    );
    stores.spells.spell_chains.insert(
        91979,
        SpellChainNode {
            prev: 91978,
            first: 91978,
            rank: 2,
            req: 0,
        },
    );
}

/// JEF-579 Arm A ctype leg: pending + player-victim ctype miss must
/// fail 43 — LOWLEVEL runs pre-ctype post-move. Staging: custom R2
/// (`target_creature_type` 1, beast bit, missing the player humanoid
/// bit) at live level-5 p2. RED pre-fix: `Failed(109)`.
#[test]
fn probe_579a_pending_ctype_fails_lowlevel() {
    let mut stores = trace_stores();
    downrank_chain_579(&mut stores, &|r2: &mut SpellEntry| {
        r2.target_creature_type = 1;
    });
    let mut fix = setup_with_stores(stores, 57910);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 5, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91979);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91979,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("579a pending+ctype => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_LOWLEVEL),
        "pending+ctype must fail 43 (LOWLEVEL pre-ctype); RED pre-fix: Failed(109)"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][5], 43, "wire byte must be 43");
}

/// JEF-579 Arm A immunity leg: pending + spell-immune victim must fail
/// 43. Staging: custom R2 (school 1 / mech 1, mirroring proven-103
/// 91042) at live level-5 `imm`. RED pre-fix: `Failed(103)`.
#[test]
fn probe_579a_pending_immunity_fails_lowlevel() {
    let mut stores = trace_stores();
    downrank_chain_579(&mut stores, &|r2: &mut SpellEntry| {
        r2.school = 1;
        r2.mechanic = 1;
    });
    let mut fix = setup_with_stores(stores, 57911);
    let p1 = fix.p1;
    let imm = fix.imm;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, imm);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, imm, true, 5, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91979);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91979,
        CastTarget::Unit(imm),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("579a pending+immunity => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_LOWLEVEL),
        "pending+immunity must fail 43; RED pre-fix: Failed(103)"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][5], 43, "wire byte must be 43");
}

/// JEF-579 Arm A faces leg: pending + victim-facing-away must fail 43.
/// Staging: custom R2 (`attributes` exactly `0x150010`, the `:5780`
/// mirror) at live level-5 hum with the caster behind the victim.
/// RED pre-fix: `Failed(54)`.
#[test]
fn probe_579a_pending_faces_fails_lowlevel() {
    let mut stores = trace_stores();
    downrank_chain_579(&mut stores, &|r2: &mut SpellEntry| {
        r2.attributes = 0x0015_0010;
    });
    let mut fix = setup_with_stores(stores, 57912);
    let p1 = fix.p1;
    let hum = fix.hum;
    fix.map.now_ms = 0;
    fix.map
        .teleport_unit_within_map(p1, Position::new(0.0, 0.0, 10.0, orient(false)));
    fix.map
        .teleport_unit_within_map(hum, Position::new(2.0, 0.0, 10.0, orient(false)));
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, hum, true, 5, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91979);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91979,
        CastTarget::Unit(hum),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("579a pending+faces => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_LOWLEVEL),
        "pending+faces must fail 43; RED pre-fix: Failed(54)"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][5], 43, "wire byte must be 43");
}

/// JEF-579 Arm A alive leg: pending + dead victim must fail 43.
/// Staging: fixture 91080 (downrank:9 shape) at DEAD level-5 p2.
/// RED pre-fix: `Failed(10)` (alive-state).
#[test]
fn probe_579a_pending_dead_fails_lowlevel() {
    let mut fix = setup(57913);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, false, 5, 0, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91080);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91080,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("579a pending+dead => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_LOWLEVEL),
        "pending+dead must fail 43; RED pre-fix: Failed(10)"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][5], 43, "wire byte must be 43");
}

/// JEF-579 Arm B leg: an explicit SELF cast never arms pending — the
/// arming chain carries a victim!=caster guard. Staging: level-5 p1
/// casting 91080 (would miss at self level: `5+10 < 40`) at
/// `Unit(p1)`. Unaffected by the Arm-A move (still 43 post-A-only:
/// the moved check fires for armed self casts). RED pre-fix:
/// `Failed(43)`.
#[test]
fn probe_579b_self_unit_cast_starts() {
    let mut fix = setup(57914);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 5, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91080);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91080,
        CastTarget::Unit(p1),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("579b self unit-cast => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "self unit-cast must not arm pending; RED pre-fix: Failed(43)"
    );
    let packets = cast_result_packets(&mut fix);
    eprintln!("579b self wire: {} packets", packets.len());
}

// ===== Batch-8c runtime RED legs: JEF-580 power health-shape +
// creature exemption (coordinator-triaged, `#[ignore]`d for fixer
// adoption, MERGE 1 commit — the GAT-15 health/creature residuals).
// C++ `CheckPower` (`Spell.cpp:7113-7131`): HEALTH power fails
// `CASTER_AURASTATE` (18) when `health <= cost` (else OK, skipping
// the rest); non-pet creatures casting mana spells without
// create-mana, or any non-mana power, skip the amount check. Rust
// has neither arm. DRT flips: id57 allow->18, id60 77->18, id61
// allow->18. Guards pin the fix boundaries (green both sides). =====

/// JEF-580 Arm1(a) (golden id57): hp==cost on a HEALTH use-all spell
/// must fail 18 — C++ compares `<=` (`Spell.cpp:7115`). Staging: p1
/// casting 91022 (ex `USE_ALL`, HEALTH; cost = full hp) at hp 50.
/// RED pre-fix: Started (proceeds past power).
#[test]
fn probe_580a1_health_use_all_equal_fails_18() {
    let mut fix = setup(58010);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91022);
    set_pools(&mut fix.map, p1, power::HEALTH, 50, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91022,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("580a1 hp==cost use-all => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(18),
        "hp==cost health must fail 18; RED pre-fix: Started"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][5], 18, "wire byte must be 18");
}

/// JEF-580 Arm1(b) (golden id60): hp==cost-1 on a HEALTH pct spell
/// must fail 18 (not 77). Staging: p1 + 91024 (pct 50 HEALTH, cost
/// `50*80/100` = 40) at hp 39. RED pre-fix: `Failed(77)` (generic
/// amount check).
#[test]
fn probe_580a2_health_pct_short_fails_18() {
    let mut fix = setup(58011);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91024);
    set_pools(&mut fix.map, p1, power::HEALTH, 39, 80, 100, 80).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91024,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("580a2 hp==cost-1 pct => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(18),
        "hp 39 vs cost 40 must fail 18; RED pre-fix: Failed(77)"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][5], 18, "wire byte must be 18");
}

/// JEF-580 Arm1(c) (golden id61): hp==cost on a HEALTH pct spell must
/// fail 18 — the `<=` boundary on the pct cost path. Staging: p1 +
/// 91024 (cost 40) at hp 40. RED pre-fix: Started.
#[test]
fn probe_580a3_health_pct_equal_fails_18() {
    let mut fix = setup(58012);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91024);
    set_pools(&mut fix.map, p1, power::HEALTH, 40, 80, 100, 80).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91024,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("580a3 hp==cost pct => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(18),
        "hp==cost pct must fail 18; RED pre-fix: Started"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][5], 18, "wire byte must be 18");
}

/// JEF-580 Arm1 guard: hp==cost+1 on a HEALTH pct spell proceeds on
/// BOTH sides (strict `<=`: 41 > 40 pays). Staging: p1 + 91024 (cost
/// 40) at hp 41. GREEN both by design; pins the fix boundary.
#[test]
fn probe_580a4_health_pct_above_pays() {
    let mut fix = setup(58013);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91024);
    set_pools(&mut fix.map, p1, power::HEALTH, 41, 80, 100, 80).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91024,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("580a4 hp==cost+1 pct => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "hp 41 vs cost 40 must pay (guard, green both)"
    );
    let packets = cast_result_packets(&mut fix);
    eprintln!("580a4 wire: {} packets", packets.len());
}

/// JEF-580 Arm1 guard (golden id54 twin): player mana-short stays
/// `Failed(77)` on BOTH sides — the health arm must not touch mana.
/// Staging: p1 + 91020 (cost 100) at mana 99. GREEN both by design.
#[test]
fn probe_580a5_mana_short_stays_77() {
    let mut fix = setup(58014);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91020);
    set_pools(&mut fix.map, p1, 0, 99, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91020,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("580a5 mana-short => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_NO_POWER),
        "mana-short must stay 77 (guard, green both)"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][5], 77, "wire byte must be 77");
}

/// JEF-580 Arm2 mana leg: a non-pet creature with `create_mana` 0
/// casting a mana spell it cannot afford must PROCEED past power
/// (`Spell.cpp:7128-7131`). Staging: hum (mana 0, `create_mana` 0)
/// casting `skip_known` 91020 (cost 100) at `Unit(p2)`.
/// RED pre-fix: `Failed(77)`.
#[test]
fn probe_580b1_creature_no_mana_skips_power() {
    let mut fix = setup(58020);
    let hum = fix.hum;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, hum, p2);
    set_unit_life(&mut fix.map, hum, true, 10, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_pools(&mut fix.map, hum, 0, 0, 100, 0, 100).expect("pools");
    assert!(
        !fix.map.is_pet(hum),
        "precondition: hum is not a registered pet"
    );
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        hum,
        91020,
        CastTarget::Unit(p2),
        CastOptions {
            skip_known: true,
            ..Default::default()
        },
    );
    eprintln!("580b1 manaless creature mana spell => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "manaless creature must skip the mana amount check; RED pre-fix: Failed(77)"
    );
    let packets = cast_result_packets(&mut fix);
    assert!(
        packets.is_empty(),
        "creature caster sends no cast-result packet"
    );
}

/// JEF-580 Arm2 rage leg: a non-pet creature casting a RAGE spell it
/// cannot afford must PROCEED past power (non-mana powers exempt
/// regardless of pools, `:7130`). Staging: hum (rage 0/100,
/// `create_mana` 0) + `skip_known` 91025 (pct 50 rage, cost 50) at
/// `Unit(p2)`. RED pre-fix: `Failed(77)`.
#[test]
fn probe_580b2_creature_rage_skips_power() {
    let mut fix = setup(58021);
    let hum = fix.hum;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, hum, p2);
    set_unit_life(&mut fix.map, hum, true, 10, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_pools(&mut fix.map, hum, power::RAGE, 0, 100, 0, 100).expect("pools");
    assert!(
        !fix.map.is_pet(hum),
        "precondition: hum is not a registered pet"
    );
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        hum,
        91025,
        CastTarget::Unit(p2),
        CastOptions {
            skip_known: true,
            ..Default::default()
        },
    );
    eprintln!("580b2 creature rage spell => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "creature rage must skip the amount check; RED pre-fix: Failed(77)"
    );
    let packets = cast_result_packets(&mut fix);
    assert!(
        packets.is_empty(),
        "creature caster sends no cast-result packet"
    );
}

/// JEF-580 Arm2 guard: a REGISTERED pet short on mana stays
/// `Failed(77)` on BOTH sides (pets are not exempt, `:7128`).
/// Staging: `summon_pet_effect` beast (mana 0, `create_mana` 0) +
/// 91020 at `Unit(p2)`. GREEN both by design.
#[test]
fn probe_580b3_pet_short_stays_77() {
    let mut fix = setup(58022);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let pet = fix
        .map
        .summon_pet_effect(p1, 91001, T_BEAST, 10)
        .expect("pet summon registers");
    assert_eq!(fix.map.pet_of(p1), Some(pet), "precondition: pet is live");
    assert!(fix.map.is_pet(pet), "precondition: pet reads as pet");
    set_unit_life(&mut fix.map, pet, true, 10, 100, 100, 0, false).expect("pet life");
    set_pools(&mut fix.map, pet, 0, 0, 100, 0, 100).expect("pet pools");
    fix.map
        .teleport_unit_within_map(pet, Position::new(1.0, 0.0, 10.0, orient(false)));
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        pet,
        91020,
        CastTarget::Unit(p2),
        CastOptions {
            skip_known: true,
            ..Default::default()
        },
    );
    eprintln!("580b3 pet short => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_NO_POWER),
        "pet short on mana must stay 77 (guard, green both)"
    );
    let packets = cast_result_packets(&mut fix);
    assert!(
        packets.is_empty(),
        "creature caster sends no cast-result packet"
    );
}

/// JEF-580 Arm2 guard: a `create_mana` 100 creature short on mana
/// stays `Failed(77)` on BOTH sides (the exemption needs
/// create-mana 0). Staging: hum (mana 0, `create_mana` 100) + 91020
/// at `Unit(p2)`. GREEN both by design.
#[test]
fn probe_580b4_creature_with_mana_short_stays_77() {
    let mut fix = setup(58023);
    let hum = fix.hum;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, hum, p2);
    set_unit_life(&mut fix.map, hum, true, 10, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_pools(&mut fix.map, hum, 0, 0, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        hum,
        91020,
        CastTarget::Unit(p2),
        CastOptions {
            skip_known: true,
            ..Default::default()
        },
    );
    eprintln!("580b4 manapool creature short => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_NO_POWER),
        "create-mana creature short must stay 77 (guard, green both)"
    );
    let packets = cast_result_packets(&mut fix);
    assert!(
        packets.is_empty(),
        "creature caster sends no cast-result packet"
    );
}

// ===== Batch-8d runtime RED legs: JEF-410 GAT-16 CheckItems remainder
// (coordinator-triaged, `#[ignore]`d for fixer adoption). C++ `Spell::CheckItems`
// (`Spell.cpp:7158-7533`) runs after targets (`:5576-5800`) and before range
// (`:5837`); Rust `cast.rs` implements only the reagent+totem slice
// (`check_reagents`, `:2417-2453`). Every arm below asserts FIXED behavior;
// RED pre-fix is `Started` (or the wrong code) with the noted wire shape.
// Numeric codes are first-hand from `SpellDefines.h:350-525` under this build:
// `SUPPORTED_CLIENT_BUILD` is `CLIENT_BUILD_1_12_1` (5875,
// `cmake/generators/Progression.h.in:31,36`, `cmake/options.cmake:11`), so
// every `SUPPORTED_CLIENT_BUILD > ...` gate is true and the enum counts
// 0..145 with `CANT_BE_PROSPECTED` at 13 shifting the tail (hence
// `ITEM_GONE` 38, `ITEM_NOT_READY` 40, `NO_CHARGES_REMAIN` 68,
// `REQUIRES_SPELL_FOCUS` 94, `NOT_TRADEABLE` 63, `NO_AMMO` 67,
// `CANT_BE_DISENCHANTED` 12, `EQUIPPED_ITEM` 24, `EQUIPPED_ITEM_CLASS` 25,
// `MAINHAND_CLASS` 26, `OFFHAND_CLASS` 27, `MAINHAND_EMPTY` 45,
// `ALREADY_AT_FULL_HEALTH` 1, `ALREADY_AT_FULL_POWER` 2). =====

/// GAT-16 helper: item-target guid for probe-owned item instances.
fn gat16_item_guid(guid: u32) -> ObjectGuid {
    ObjectGuid::new(mangos_guid::HighGuid::ITEM, guid)
}

/// GAT-16 helper: one deferred-inventory row (bag 0, caller slot).
fn gat16_row(item_guid: u32, item_id: u32, count: u32, slot: u8, charges: &str) -> InventoryRow {
    InventoryRow {
        item: ItemInstanceRow {
            creator_guid: 0,
            gift_creator_guid: 0,
            count,
            duration: 0,
            charges: charges.to_owned(),
            flags: 0,
            enchantments: String::new(),
            random_property_id: 0,
            durability: 0,
            text: 0,
            item_guid,
            item_id,
            generated_loot: 0,
        },
        bag: 0,
        slot,
    }
}

/// JEF-410 GAT-16a: item-cast with entry absent from player inventory must fail
/// `ITEM_NOT_READY` (40) — C++ `!HasItemCount(itemid,1)` (`Spell.cpp:7187-7188`).
/// Staging: custom 91810 + proto 91801, inventory cleared, cast-item points at
/// 91801. RED pre-fix: `Started` (no cast-item arm in `cast.rs`).
#[test]
fn probe_410_gat16a_cast_item_absent_fails_40() {
    let mut stores = trace_stores();
    let mut row = gate_spell(91810);
    row.effects[0] = fx1(2, 6, 0);
    stores.spells.spells.insert(row.id, row);
    stores.item_prototypes.insert_for_tests(ItemPrototype {
        item_id: 91801,
        ..Default::default()
    });
    let mut fix = setup_with_stores(stores, 41060);
    let p1 = fix.p1;
    let hum = fix.hum;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, hum);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, hum, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91810);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    fix.map
        .player_mut(p1)
        .expect("caster player")
        .deferred
        .inventory
        .clear();
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91810,
        CastTarget::Unit(hum),
        CastOptions {
            cast_item: Some(CastItemCtx {
                item_guid: 6001,
                item_entry: 91801,
            }),
            ..Default::default()
        },
    );
    eprintln!("GAT-16a absent cast-item => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_ITEM_NOT_READY),
        "absent cast-item entry must fail 40; RED pre-fix: Started"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][4], 2, "status byte must be 2");
    assert_eq!(packets[0][5], 40, "wire byte must be 40");
}

/// JEF-410 GAT-16a: cast-item with every charge slot zero must fail
/// `NO_CHARGES_REMAIN` (68, first-hand enum count `SpellDefines.h:428` at
/// 1.12.1) — C++ `proto->Spells[i].SpellCharges && GetSpellCharges(i)==0`
/// (`Spell.cpp:7194-7197`). Staging: proto 91802 with charges 5, inventory row
/// guid 6002 charges `"0 0 0 0 0 "`. RED pre-fix: `Started` (`CastItemCtx`
/// carries no charges, `cast.rs:2422`).
#[test]
fn probe_410_gat16a_cast_item_no_charges_fails_68() {
    let mut stores = trace_stores();
    let mut row = gate_spell(91811);
    row.effects[0] = fx1(2, 6, 0);
    stores.spells.spells.insert(row.id, row);
    let mut spells = [ItemSpell::default(); MAX_ITEM_PROTO_SPELLS];
    spells[0] = ItemSpell {
        spell_id: 91811,
        charges: 5,
        ..Default::default()
    };
    stores.item_prototypes.insert_for_tests(ItemPrototype {
        item_id: 91802,
        spells,
        ..Default::default()
    });
    let mut fix = setup_with_stores(stores, 41061);
    let p1 = fix.p1;
    let hum = fix.hum;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, hum);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, hum, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91811);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let inv = &mut fix
        .map
        .player_mut(p1)
        .expect("caster player")
        .deferred
        .inventory;
    inv.clear();
    inv.push(gat16_row(6002, 91802, 1, 0, "0 0 0 0 0 "));
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91811,
        CastTarget::Unit(hum),
        CastOptions {
            cast_item: Some(CastItemCtx {
                item_guid: 6002,
                item_entry: 91802,
            }),
            ..Default::default()
        },
    );
    eprintln!("GAT-16a zero-charges cast-item => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(68),
        "all-zero charges must fail 68 (NO_CHARGES_REMAIN); RED pre-fix: Started"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][5], 68, "wire byte must be 68");
}

/// JEF-410 GAT-16a traded-charge bump: cast-item entry equals the reagent with
/// negative proto charges must bump the required count (`Spell.cpp:7326-7341`
/// gate, `:5275-5294` take). Staging: spell 91812 reagents 91803 x2, proto
/// 91803 charges -1, inventory 2 (guid 6003, charges `"1 0 0 0 0 "` so
/// `abs<2`), cast-item 6003/91803. C++ bumps to 3 and fails 40 with no take,
/// so the count stays 2. Unit assertion on count, not gate. RED pre-fix:
/// `Started` with take to 0.
#[test]
fn probe_410_gat16a_cast_item_reagent_bump_keeps_count() {
    let mut stores = trace_stores();
    let mut row = gate_spell(91812);
    row.reagents[0] = 91803;
    row.reagent_counts[0] = 2;
    row.effects[0] = fx1(2, 6, 0);
    stores.spells.spells.insert(row.id, row);
    let mut spells = [ItemSpell::default(); MAX_ITEM_PROTO_SPELLS];
    spells[0] = ItemSpell {
        spell_id: 91812,
        charges: -1,
        ..Default::default()
    };
    stores.item_prototypes.insert_for_tests(ItemPrototype {
        item_id: 91803,
        spells,
        ..Default::default()
    });
    let mut fix = setup_with_stores(stores, 41062);
    let p1 = fix.p1;
    let hum = fix.hum;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, hum);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, hum, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91812);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let inv = &mut fix
        .map
        .player_mut(p1)
        .expect("caster player")
        .deferred
        .inventory;
    inv.clear();
    inv.push(gat16_row(6003, 91803, 2, 0, "1 0 0 0 0 "));
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91812,
        CastTarget::Unit(hum),
        CastOptions {
            cast_item: Some(CastItemCtx {
                item_guid: 6003,
                item_entry: 91803,
            }),
            ..Default::default()
        },
    );
    eprintln!("GAT-16a reagent-bump => {outcome:?}");
    let left = fix
        .map
        .player(p1)
        .expect("caster player")
        .quest_item_count(91803);
    assert_eq!(
        left, 2,
        "bumped requirement (2->3) must fail before take, count stays 2; RED pre-fix: Started with take to 0"
    );
}

/// JEF-582 ARM 1 take-side reagent bump: cast-item entry equals the reagent
/// with negative proto charges must consume the bumped count on take
/// (`Spell.cpp:5275-5294` `TakeReagents` mirrors the `:7327-7342` gate bump,
/// then nulls the cast item so `TakeCastItem` is skipped). Staging: spell
/// 91812 reagents 91803 x2, proto 91803 charges -1, inventory total 4 split
/// across two destroyable rows (cast guid 6003 count 1 slot 23 charges
/// `"1 0 0 0 0 "` so `abs<2`, plus stock guid 6004 count 3 slot 24) so the
/// destroy walk removes the cast row before any cast-item take could run.
/// Gate needs 3 (2->3 bump), passes with 4; take must destroy 3 leaving 1.
/// Unit assertion on count, outcome Started in both. RED pre-fix: `Started`
/// with take to 2 (unbumped destroy 2, cast row gone so no extra take).
#[test]
fn probe_582a_take_side_reagent_bump_consumes_bumped_count() {
    let mut stores = trace_stores();
    let mut row = gate_spell(91812);
    row.reagents[0] = 91803;
    row.reagent_counts[0] = 2;
    row.effects[0] = fx1(2, 6, 0);
    stores.spells.spells.insert(row.id, row);
    let mut spells = [ItemSpell::default(); MAX_ITEM_PROTO_SPELLS];
    spells[0] = ItemSpell {
        spell_id: 91812,
        charges: -1,
        ..Default::default()
    };
    stores.item_prototypes.insert_for_tests(ItemPrototype {
        item_id: 91803,
        spells,
        ..Default::default()
    });
    let mut fix = setup_with_stores(stores, 58201);
    let p1 = fix.p1;
    let hum = fix.hum;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, hum);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, hum, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91812);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let inv = &mut fix
        .map
        .player_mut(p1)
        .expect("caster player")
        .deferred
        .inventory;
    inv.clear();
    inv.push(gat16_row(6003, 91803, 1, 23, "1 0 0 0 0 "));
    inv.push(gat16_row(6004, 91803, 3, 24, "1 0 0 0 0 "));
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91812,
        CastTarget::Unit(hum),
        CastOptions {
            cast_item: Some(CastItemCtx {
                item_guid: 6003,
                item_entry: 91803,
            }),
            ..Default::default()
        },
    );
    eprintln!("582a take-side reagent-bump => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "gate passes with 4>=3 (bumped 2->3); RED pre-fix: still Started"
    );
    let left = fix
        .map
        .player(p1)
        .expect("caster player")
        .quest_item_count(91803);
    assert_eq!(
        left, 1,
        "take must consume bumped count (4-3=1); RED pre-fix: Started with left 2"
    );
}

/// JEF-410 GAT-16b: heal-effect consumable at full HP must fail
/// `ALREADY_AT_FULL_HEALTH` (1, first-hand `SpellDefines.h:353` at 1.12.1) —
/// C++ consumable loop (`Spell.cpp:7215-7227`). Staging: spell 91813
/// (`HEAL` 10), proto 91804 class 0 (CONSUMABLE), inventory 1, cast-item
/// 6004/91804, p2 100/100. Schema has no item-class golden field, so the
/// fixture class is synthetic per harness convention (`ItemPrototype.class`).
/// RED pre-fix: `Started`.
#[test]
fn probe_410_gat16b_consumable_heal_full_fails_1() {
    let mut stores = trace_stores();
    let mut row = gate_spell(91813);
    row.effects[0] = fx1(effect::HEAL, 21, 0);
    stores.spells.spells.insert(row.id, row);
    stores.item_prototypes.insert_for_tests(ItemPrototype {
        item_id: 91804,
        class: 0,
        ..Default::default()
    });
    let mut fix = setup_with_stores(stores, 41063);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim full");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91813);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let inv = &mut fix
        .map
        .player_mut(p1)
        .expect("caster player")
        .deferred
        .inventory;
    inv.clear();
    inv.push(gat16_row(6004, 91804, 1, 0, ""));
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91813,
        CastTarget::Unit(p2),
        CastOptions {
            cast_item: Some(CastItemCtx {
                item_guid: 6004,
                item_entry: 91804,
            }),
            ..Default::default()
        },
    );
    eprintln!("GAT-16b heal-full consumable => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(1),
        "heal consumable at full HP must fail 1; RED pre-fix: Started"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][5], 1, "wire byte must be 1");
}

/// JEF-410 GAT-16b: energize-effect consumable at full power must fail
/// `ALREADY_AT_FULL_POWER` (2, first-hand `SpellDefines.h:354`) — C++
/// (`Spell.cpp:7230-7248`). Staging: spell 91814 (`ENERGIZE` 30, misc 0=MANA),
/// same consumable proto, p2 mana 100/100. RED pre-fix: `Started`.
#[test]
fn probe_410_gat16b_consumable_energize_full_fails_2() {
    let mut stores = trace_stores();
    let mut row = gate_spell(91814);
    row.effects[0] = fx1(effect::ENERGIZE, 21, 0);
    stores.spells.spells.insert(row.id, row);
    stores.item_prototypes.insert_for_tests(ItemPrototype {
        item_id: 91804,
        class: 0,
        ..Default::default()
    });
    let mut fix = setup_with_stores(stores, 41064);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91814);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    set_pools(&mut fix.map, p2, 0, 100, 100, 100, 100).expect("victim full mana");
    let inv = &mut fix
        .map
        .player_mut(p1)
        .expect("caster player")
        .deferred
        .inventory;
    inv.clear();
    inv.push(gat16_row(6005, 91804, 1, 0, ""));
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91814,
        CastTarget::Unit(p2),
        CastOptions {
            cast_item: Some(CastItemCtx {
                item_guid: 6005,
                item_entry: 91804,
            }),
            ..Default::default()
        },
    );
    eprintln!("GAT-16b energize-full consumable => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(2),
        "energize consumable at full power must fail 2; RED pre-fix: Started"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][5], 2, "wire byte must be 2");
}

/// JEF-410 GAT-16b guard: heal+energize consumable with one pool not full must
/// allow (`Started`) — C++ breaks on the first non-full effect
/// (`Spell.cpp:7222-7226,7242-7246`). Staging: spell 91815 (HEAL+ENERGIZE),
/// p2 health full but mana 50/100. GREEN both by design; pins the allow.
#[test]
fn probe_410_gat16b_consumable_one_not_full_allows() {
    let mut stores = trace_stores();
    let mut row = gate_spell(91815);
    row.effects[0] = fx1(effect::HEAL, 21, 0);
    row.effects[1] = fx1(effect::ENERGIZE, 21, 0);
    stores.spells.spells.insert(row.id, row);
    stores.item_prototypes.insert_for_tests(ItemPrototype {
        item_id: 91804,
        class: 0,
        ..Default::default()
    });
    let mut fix = setup_with_stores(stores, 41065);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim full hp");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91815);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    set_pools(&mut fix.map, p2, 0, 50, 100, 100, 100).expect("victim half mana");
    let inv = &mut fix
        .map
        .player_mut(p1)
        .expect("caster player")
        .deferred
        .inventory;
    inv.clear();
    inv.push(gat16_row(6006, 91804, 1, 0, ""));
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91815,
        CastTarget::Unit(p2),
        CastOptions {
            cast_item: Some(CastItemCtx {
                item_guid: 6006,
                item_entry: 91804,
            }),
            ..Default::default()
        },
    );
    eprintln!("GAT-16b one-not-full consumable => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "one non-full pool must allow (guard, green both)"
    );
    let packets = cast_result_packets(&mut fix);
    eprintln!("GAT-16b guard wire: {} packets", packets.len());
}

/// JEF-410 GAT-16b target-item: wrong-class item target must fail
/// `EQUIPPED_ITEM_CLASS` (25) — C++ `!IsFitToSpellRequirements`
/// (`Spell.cpp:7266-7267`). Staging: spell 91816 (`EquippedItemClass` 2=WEAPON,
/// FRIEND mode at the non-hostile player so the verdict isolates
/// the `CheckItems` arm), item proto 91806 class 0, row guid 7001
/// slot 5, `CastTarget::Item(7001)`.
/// RED pre-fix: `Failed(10)` (explicit-unit null-item arm, no fit check).
#[test]
fn probe_410_gat16b_target_item_wrong_class_fails_25() {
    let mut stores = trace_stores();
    let mut row = gate_spell(91816);
    row.equipped_item_class = 2;
    row.effects[0] = fx1(2, 21, 0);
    stores.spells.spells.insert(row.id, row);
    stores.item_prototypes.insert_for_tests(ItemPrototype {
        item_id: 91806,
        class: 0,
        ..Default::default()
    });
    let mut fix = setup_with_stores(stores, 41066);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91816);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let inv = &mut fix
        .map
        .player_mut(p1)
        .expect("caster player")
        .deferred
        .inventory;
    inv.clear();
    inv.push(gat16_row(7001, 91806, 1, 5, ""));
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91816,
        CastTarget::Item(gat16_item_guid(7001)),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("GAT-16b wrong-class item-target => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(25),
        "wrong-class item target must fail 25; RED pre-fix: Failed(10)"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][5], 25, "wire byte must be 25");
}

/// JEF-410 GAT-16b target-item triggered twin: same wrong-class target with
/// `triggered:true` must fail silent `DONT_REPORT` (23) — C++
/// `m_IsTriggeredSpell && !(mask&TRADE) ? DONT_REPORT` (`Spell.cpp:7266-7267`).
/// Staging mirrors the 25 leg (FRIEND mode, non-hostile victim).
/// RED pre-fix: `Started` (triggered null-item skip).
#[test]
fn probe_410_gat16b_target_item_wrong_class_triggered_fails_23() {
    let mut stores = trace_stores();
    let mut row = gate_spell(91816);
    row.equipped_item_class = 2;
    row.effects[0] = fx1(2, 21, 0);
    stores.spells.spells.insert(row.id, row);
    stores.item_prototypes.insert_for_tests(ItemPrototype {
        item_id: 91806,
        class: 0,
        ..Default::default()
    });
    let mut fix = setup_with_stores(stores, 41067);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91816);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let inv = &mut fix
        .map
        .player_mut(p1)
        .expect("caster player")
        .deferred
        .inventory;
    inv.clear();
    inv.push(gat16_row(7001, 91806, 1, 5, ""));
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91816,
        CastTarget::Item(gat16_item_guid(7001)),
        CastOptions {
            triggered: true,
            ..Default::default()
        },
    );
    eprintln!("GAT-16b triggered wrong-class item => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_DONT_REPORT),
        "triggered wrong-class item must fail 23; RED pre-fix: Started"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(
        packets.len(),
        1,
        "triggered failures send (414-suppression)"
    );
    assert_eq!(packets[0][5], 23, "wire byte must be 23");
}

/// JEF-410 GAT-16b target-item: unresolvable item guid must fail `ITEM_GONE`
/// (38) — C++ `!getItemTarget()` (`Spell.cpp:7263-7264`). Staging: same spell
/// 91816 (FRIEND mode, non-hostile victim), no inventory row for guid 7999.
/// RED pre-fix: `Failed(10)`.
#[test]
fn probe_410_gat16b_target_item_missing_fails_38() {
    let mut stores = trace_stores();
    let mut row = gate_spell(91816);
    row.equipped_item_class = 2;
    row.effects[0] = fx1(2, 21, 0);
    stores.spells.spells.insert(row.id, row);
    let mut fix = setup_with_stores(stores, 41068);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91816);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    fix.map
        .player_mut(p1)
        .expect("caster player")
        .deferred
        .inventory
        .clear();
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91816,
        CastTarget::Item(gat16_item_guid(7999)),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("GAT-16b missing item guid => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_ITEM_GONE),
        "unresolvable item guid must fail 38; RED pre-fix: Failed(10)"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][5], 38, "wire byte must be 38");
}

/// JEF-410 GAT-16b target-item guard: non-player caster with an item target
/// must fail `BAD_TARGETS` (10) — the oracle's `!IsPlayer()` arm
/// (`Spell.cpp:7260-7261`) is unreachable behind `:7176-7178`, so the
/// explicit arm keeps the mask failure here. Staging: hum (creature) +
/// 91816 (FRIEND mode) at `Item(7001)` with `skip_known`.
/// GREEN both (Rust explicit-unit arm already returns 10); pins the non-player
/// half.
#[test]
fn probe_410_gat16b_target_item_nonplayer_fails_10() {
    let mut stores = trace_stores();
    let mut row = gate_spell(91816);
    row.equipped_item_class = 2;
    row.effects[0] = fx1(2, 21, 0);
    stores.spells.spells.insert(row.id, row);
    stores.item_prototypes.insert_for_tests(ItemPrototype {
        item_id: 91806,
        class: 0,
        ..Default::default()
    });
    let mut fix = setup_with_stores(stores, 41069);
    let hum = fix.hum;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, hum, p2);
    set_unit_life(&mut fix.map, hum, true, 10, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_pools(&mut fix.map, hum, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        hum,
        91816,
        CastTarget::Item(gat16_item_guid(7001)),
        CastOptions {
            skip_known: true,
            ..Default::default()
        },
    );
    eprintln!("GAT-16b creature item-target => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_BAD_TARGETS),
        "non-player caster item target must stay 10 (guard)"
    );
    let packets = cast_result_packets(&mut fix);
    assert!(
        packets.is_empty(),
        "creature caster sends no cast-result packet"
    );
}

/// JEF-410 GAT-16b equipped: `EquippedItemClass` spell with nothing equipped
/// must fail `EQUIPPED_ITEM_CLASS` (25) — C++ `!HasItemFitToSpellRequirements`
/// (`Spell.cpp:7281-7296`). Staging: spell 91817 (`EquippedItemClass` 2,
/// FRIEND mode at the non-hostile player so the verdict isolates the
/// `CheckItems` arm), inventory cleared, `Unit(p2)`.
/// RED pre-fix: `Started` (no equipped arm).
#[test]
fn probe_410_gat16b_equipped_missing_fails_25() {
    let mut stores = trace_stores();
    let mut row = gate_spell(91817);
    row.equipped_item_class = 2;
    row.effects[0] = fx1(2, 21, 0);
    stores.spells.spells.insert(row.id, row);
    let mut fix = setup_with_stores(stores, 41070);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91817);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    fix.map
        .player_mut(p1)
        .expect("caster player")
        .deferred
        .inventory
        .clear();
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91817,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("GAT-16b nothing-equipped => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(25),
        "nothing equipped must fail 25; RED pre-fix: Started"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][5], 25, "wire byte must be 25");
}

/// JEF-410 GAT-16b equipped `HELD_ITEM_ONLY`: item target not in mainhand must
/// fail `MAINHAND_EMPTY` (45) — C++ `HELD_ITEM_ONLY && slot!=MAINHAND`
/// (`Spell.cpp:7269-7270`, `SPELL_ATTR_HELD_ITEM_ONLY` 0x200). Staging: spell
/// 91818 (HELD bit + class 2, FRIEND mode at the non-hostile player),
/// item 91806 slot 5, `Item(7001)`. RED pre-fix: `Failed(10)`.
#[test]
fn probe_410_gat16b_held_only_off_main_fails_45() {
    let mut stores = trace_stores();
    let mut row = gate_spell(91818);
    row.attributes = 0x200;
    row.equipped_item_class = 2;
    row.effects[0] = fx1(2, 21, 0);
    stores.spells.spells.insert(row.id, row);
    stores.item_prototypes.insert_for_tests(ItemPrototype {
        item_id: 91806,
        class: 2,
        ..Default::default()
    });
    let mut fix = setup_with_stores(stores, 41071);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91818);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let inv = &mut fix
        .map
        .player_mut(p1)
        .expect("caster player")
        .deferred
        .inventory;
    inv.clear();
    inv.push(gat16_row(7001, 91806, 1, 5, ""));
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91818,
        CastTarget::Item(gat16_item_guid(7001)),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("GAT-16b held-only off-main => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(45),
        "held-only non-mainhand must fail 45; RED pre-fix: Failed(10)"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][5], 45, "wire byte must be 45");
}

/// JEF-410 GAT-16b equipped EX3 mainhand (1.12.1 live): `EX3_REQUIRES_MAIN_HAND`
/// (0x400, `SpellDefines.h:902`) with no fitting item must fail
/// `EQUIPPED_ITEM_CLASS_MAINHAND` (26). Staging: spell 91819 (EX3 0x400 +
/// class 2 — the oracle only enters the EX3 arms when the fit fails, and
/// class -1 always fits — FRIEND mode at the non-hostile player so the
/// verdict isolates the `CheckItems` arm), inventory cleared.
/// RED pre-fix: `Started`.
#[test]
fn probe_410_gat16b_ex3_mainhand_fails_26() {
    let mut stores = trace_stores();
    let mut row = gate_spell(91819);
    row.attributes_ex3 = 0x400;
    row.equipped_item_class = 2;
    row.effects[0] = fx1(2, 21, 0);
    stores.spells.spells.insert(row.id, row);
    let mut fix = setup_with_stores(stores, 41072);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91819);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    fix.map
        .player_mut(p1)
        .expect("caster player")
        .deferred
        .inventory
        .clear();
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91819,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("GAT-16b EX3-mainhand => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(26),
        "EX3 mainhand with no fit must fail 26; RED pre-fix: Started"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][5], 26, "wire byte must be 26");
}

/// JEF-410 GAT-16b equipped EX3 offhand (1.12.1 live): `EX3_REQUIRES_OFFHAND`
/// (0x1000000, `SpellDefines.h:919`) with no fitting item must fail
/// `EQUIPPED_ITEM_CLASS_OFFHAND` (27). Staging mirrors the 26 leg (spell
/// 91820 + class 2, FRIEND mode, non-hostile victim). RED pre-fix: `Started`.
#[test]
fn probe_410_gat16b_ex3_offhand_fails_27() {
    let mut stores = trace_stores();
    let mut row = gate_spell(91820);
    row.attributes_ex3 = 0x0100_0000;
    row.equipped_item_class = 2;
    row.effects[0] = fx1(2, 21, 0);
    stores.spells.spells.insert(row.id, row);
    let mut fix = setup_with_stores(stores, 41073);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91820);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    fix.map
        .player_mut(p1)
        .expect("caster player")
        .deferred
        .inventory
        .clear();
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91820,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("GAT-16b EX3-offhand => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(27),
        "EX3 offhand with no fit must fail 27; RED pre-fix: Started"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][5], 27, "wire byte must be 27");
}

/// JEF-410 GAT-16c focus helper: spawns a spell-focus GO
/// (`TYPE_SPELL_FOCUS`, data0 = focus id, data1 = range) at the
/// caster's park spot (0,0,10) and files it on the map, via the
/// fixture-store convention (`spawn_from_db` + direct insert;
/// no rig fixtures).
fn stage_focus_go(fix: &mut Fixture, entry: u32, focus_id: u32, dist: f32) {
    let mut data = [0i32; 24];
    data[0] = focus_id as i32;
    data[1] = dist as i32;
    let info = GameObjectInfo {
        id: entry,
        go_type: TYPE_SPELL_FOCUS,
        data,
        ..Default::default()
    };
    let templates = GameObjectTemplates::from_entries_for_tests(vec![info]);
    let spawn = GameObjectSpawn {
        id: entry,
        position: WorldLocation {
            map_id: 0,
            x: 0.0,
            y: 0.0,
            z: 10.0,
            o: 0.0,
        },
        ..Default::default()
    };
    let go = GameObject::spawn_from_db(
        entry,
        &spawn,
        &templates,
        0,
        fix.map.now_unix,
        false,
        false,
        &mut fix.map.rng,
    )
    .expect("spawn focus GO");
    let guid = go.world.object.object_guid();
    fix.map.gameobjects.insert(guid, go);
}

/// JEF-410 GAT-16c focus: `RequiresSpellFocus` spell with no GO in range must
/// fail `REQUIRES_SPELL_FOCUS` (94, first-hand `SpellDefines.h:460`) — C++
/// `GameObjectFocusCheck` (`Spell.cpp:7301-7311`). Staging: custom 91821
/// with `requires_spell_focus = 1`. GO absent.
/// RED pre-fix: `Started`.
#[test]
fn probe_410_gat16c_focus_absent_fails_94() {
    let mut stores = trace_stores();
    let mut row = gate_spell(91821);
    row.effects[0] = fx1(2, 6, 0);
    row.requires_spell_focus = 1;
    stores.spells.spells.insert(row.id, row);
    let mut fix = setup_with_stores(stores, 41074);
    let p1 = fix.p1;
    let hum = fix.hum;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, hum);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, hum, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91821);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91821,
        CastTarget::Unit(hum),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("GAT-16c focus-absent => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(94),
        "focus GO absent in 10yd must fail 94; RED pre-fix: Started"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][5], 94, "wire byte must be 94");
}

/// JEF-410 GAT-16c focus guard: focus GO present must allow (`Started`).
/// Staging mirrors the 94 leg (same 91821 with `requires_spell_focus = 1`)
/// plus a spawned spell-focus GO (focus 1, dist 10) at the caster's feet.
/// GREEN by design; pins the allow.
#[test]
fn probe_410_gat16c_focus_present_allows() {
    let mut stores = trace_stores();
    let mut row = gate_spell(91821);
    row.effects[0] = fx1(2, 6, 0);
    row.requires_spell_focus = 1;
    stores.spells.spells.insert(row.id, row);
    let mut fix = setup_with_stores(stores, 41075);
    let p1 = fix.p1;
    let hum = fix.hum;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, hum);
    stage_focus_go(&mut fix, 918_210, 1, 10.0);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, hum, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91821);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91821,
        CastTarget::Unit(hum),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("GAT-16c focus-present => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "focus GO present must allow (guard, green both)"
    );
    let packets = cast_result_packets(&mut fix);
    eprintln!("GAT-16c guard wire: {} packets", packets.len());
}

/// JEF-410 GAT-16c create-item: idx0 non-triggered create spell with target
/// bag full must fail silent `DONT_REPORT` (23, no `SMSG_CAST_RESULT`) — C++
/// `CanStoreNewItem` gate + `SendEquipError` (`Spell.cpp:7381-7389`). Staging:
/// spell 91822 (`CREATE_ITEM` 24, `EffectItemType` 91807), 16 main-bag rows
/// (slots 23..38) to fill. RED pre-fix: `Started` (no create-item arm).
#[test]
fn probe_410_gat16c_create_item_full_fails_silent_23() {
    let mut stores = trace_stores();
    let mut row = gate_spell(91822);
    let mut fx = fx1(24, 1, 0);
    fx.item_type = 91807;
    row.effects[0] = fx;
    stores.spells.spells.insert(row.id, row);
    stores.item_prototypes.insert_for_tests(ItemPrototype {
        item_id: 91807,
        max_count: 1,
        stackable: 1,
        ..Default::default()
    });
    let mut fix = setup_with_stores(stores, 41076);
    let p1 = fix.p1;
    fix.map.now_ms = 0;
    fix.map
        .teleport_unit_within_map(p1, Position::new(0.0, 0.0, 10.0, orient(false)));
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91822);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let inv = &mut fix
        .map
        .player_mut(p1)
        .expect("caster player")
        .deferred
        .inventory;
    inv.clear();
    for (i, slot) in (23u8..39).enumerate() {
        inv.push(gat16_row(8000 + i as u32, 91807, 1, slot, ""));
    }
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91822,
        CastTarget::SelfCast,
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("GAT-16c create-full => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_DONT_REPORT),
        "bag-full create must fail silent 23; RED pre-fix: Started"
    );
    let packets = cast_result_packets(&mut fix);
    assert!(
        packets.is_empty(),
        "silent DONT_REPORT carries no cast-result packet"
    );
}

/// JEF-410 GAT-16c create-item guard: same spell with space must `Started`.
/// Staging: 91822 with empty bags, `SelfCast`. GREEN both; pins the allow.
#[test]
fn probe_410_gat16c_create_item_space_allows() {
    let mut stores = trace_stores();
    let mut row = gate_spell(91822);
    let mut fx = fx1(24, 1, 0);
    fx.item_type = 91807;
    row.effects[0] = fx;
    stores.spells.spells.insert(row.id, row);
    stores.item_prototypes.insert_for_tests(ItemPrototype {
        item_id: 91807,
        max_count: 1,
        stackable: 1,
        ..Default::default()
    });
    let mut fix = setup_with_stores(stores, 41077);
    let p1 = fix.p1;
    fix.map.now_ms = 0;
    fix.map
        .teleport_unit_within_map(p1, Position::new(0.0, 0.0, 10.0, orient(false)));
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91822);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    fix.map
        .player_mut(p1)
        .expect("caster player")
        .deferred
        .inventory
        .clear();
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91822,
        CastTarget::SelfCast,
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("GAT-16c create-space => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "create with space must start (guard, green both)"
    );
    let packets = cast_result_packets(&mut fix);
    eprintln!("GAT-16c guard wire: {} packets", packets.len());
}

/// JEF-410 GAT-16c enchant: missing item target must fail `ITEM_GONE` (38) —
/// C++ `!targetItem` (`Spell.cpp:7397-7399`, effect 53 `ENCHANT_ITEM`). The
/// Rust `effect` enum lacks 53/92/99, so the raw ids are used with the
/// `SpellDefines.h:264,303,310` cite. Staging: spell 91823 (effect 53),
/// no row for guid 7999. RED pre-fix: `Failed(10)`.
#[test]
fn probe_410_gat16c_enchant_missing_fails_38() {
    let mut stores = trace_stores();
    let mut row = gate_spell(91823);
    row.effects[0] = fx1(53, 6, 0);
    stores.spells.spells.insert(row.id, row);
    let mut fix = setup_with_stores(stores, 41078);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91823);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    fix.map
        .player_mut(p1)
        .expect("caster player")
        .deferred
        .inventory
        .clear();
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91823,
        CastTarget::Item(gat16_item_guid(7999)),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("GAT-16c enchant-missing => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_ITEM_GONE),
        "missing enchant item must fail 38; RED pre-fix: Failed(10)"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][5], 38, "wire byte must be 38");
}

/// JEF-410 GAT-16c enchant: under-level item must fail `LOWLEVEL` (43,
/// first-hand `SpellDefines.h:403` at 1.12.1) — C++
/// `ItemLevel < baseLevel` (`Spell.cpp:7401-7402`). Staging: spell 91823
/// (`base_level` 10), proto 91808 (`item_level` 1), row guid 7002.
/// RED pre-fix: `Failed(10)`.
#[test]
fn probe_410_gat16c_enchant_underlevel_fails_43() {
    let mut stores = trace_stores();
    let mut row = gate_spell(91823);
    row.base_level = 10;
    row.effects[0] = fx1(53, 6, 0);
    stores.spells.spells.insert(row.id, row);
    stores.item_prototypes.insert_for_tests(ItemPrototype {
        item_id: 91808,
        item_level: 1,
        ..Default::default()
    });
    let mut fix = setup_with_stores(stores, 41079);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91823);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let inv = &mut fix
        .map
        .player_mut(p1)
        .expect("caster player")
        .deferred
        .inventory;
    inv.clear();
    inv.push(gat16_row(7002, 91808, 1, 5, ""));
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91823,
        CastTarget::Item(gat16_item_guid(7002)),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("GAT-16c enchant-underlevel => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_LOWLEVEL),
        "under-level enchant item must fail 43; RED pre-fix: Failed(10)"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][5], 43, "wire byte must be 43");
}

/// JEF-410 GAT-16c enchant: trade-slot soulbound must fail `NOT_TRADEABLE`
/// (63, first-hand `SpellDefines.h:423`) — C++ `GetOwner()!=m_caster` with
/// `EX2_ENCHANT_OWN_ITEM_ONLY` (0x2000) or soulbound slot
/// (`Spell.cpp:7404-7416`). Staging: spell 91824 (effect 53 + EX2 0x2000),
/// item present guid 7003 (owner tracking unmodeled pre-fix, so any present
/// item stands in for the trade slot). RED pre-fix: `Failed(10)` or `Started`.
#[test]
fn probe_410_gat16c_enchant_not_tradeable_fails_63() {
    let mut stores = trace_stores();
    let mut row = gate_spell(91824);
    row.attributes_ex2 = 0x2000;
    row.effects[0] = fx1(53, 6, 0);
    stores.spells.spells.insert(row.id, row);
    stores.item_prototypes.insert_for_tests(ItemPrototype {
        item_id: 91808,
        item_level: 20,
        ..Default::default()
    });
    let mut fix = setup_with_stores(stores, 41080);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91824);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let inv = &mut fix
        .map
        .player_mut(p1)
        .expect("caster player")
        .deferred
        .inventory;
    inv.clear();
    inv.push(gat16_row(7003, 91808, 1, 5, ""));
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91824,
        CastTarget::Item(gat16_item_guid(7003)),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("GAT-16c enchant-trade => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(63),
        "trade-slot soulbound must fail 63; RED pre-fix: Failed(10) or Started"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][5], 63, "wire byte must be 63");
}

/// JEF-582 ARM 4 soulbound-slot gate: a trade-marked item with a KNOWN
/// misc-selected enchant id whose `m_flags` slot carries
/// `ENCHANTMENT_CAN_SOULBOUND` (0x01, `ItemDefines.h:173`) must fail
/// `NOT_TRADEABLE` (63, first-hand `SpellDefines.h:423`) — C++
/// `pEnchant->slot & ENCHANTMENT_CAN_SOULBOUND`
/// (`Spell.cpp:7414-7415`, temporary arm `:7435-7436`). Staging mirrors
/// the temporary ARM-4 RED probe exactly (spell 91831, effect 53 +
/// misc 91732, EX2 clear, `base_level` 1, proto 91810 `item_level` 20,
/// row guid 7010, seed 41083, guid marked in `in_trade_items`), plus
/// the staged soulbound slot row (`slot: 0x01`) the store previously
/// lacked. RED pre-fix: `Started` (quoted `/tmp/arm4_red.log`).
#[test]
fn probe_582_arm4_enchant_soulbound_trade_fails_63() {
    let mut stores = trace_stores();
    let mut row = gate_spell(91831);
    row.attributes_ex2 = 0;
    row.base_level = 1;
    let mut fx = fx1(53, 6, 0);
    fx.misc_value = 91732;
    row.effects[0] = fx;
    stores.spells.spells.insert(row.id, row);
    stores.item_prototypes.insert_for_tests(ItemPrototype {
        item_id: 91810,
        item_level: 20,
        ..Default::default()
    });
    stores.item_prototypes.insert_enchantment_for_tests(
        mangos_world_data::item_enchantment::ItemEnchantmentEntry {
            id: 91732,
            slot: 0x01,
            effects: [mangos_world_data::item_enchantment::ItemEnchantmentEffect::default(); 3],
        },
    );
    let mut fix = setup_with_stores(stores, 41083);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91831);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let inv = &mut fix
        .map
        .player_mut(p1)
        .expect("caster player")
        .deferred
        .inventory;
    inv.clear();
    inv.push(gat16_row(7010, 91810, 1, 5, ""));
    fix.map
        .in_trade_items
        .insert(gat16_item_guid(7010).counter());
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91831,
        CastTarget::Item(gat16_item_guid(7010)),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("ARM-4 soulbound-slot-trade => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(63),
        "soulbound-slot trade enchant must fail 63"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][5], 63, "wire byte must be 63");
}

/// JEF-410 GAT-16c enchant held-item pin: `ENCHANT_HELD_ITEM` (92) explicitly
/// skips the item-existence errors (`Spell.cpp:7440-7442`). Staging: spell
/// 91825 (effect 92, caster-centered mode 1) at `SelfCast` — Rust mode-1 arm
/// starts without touching items. GREEN both; pins the no-gate shape.
#[test]
fn probe_410_gat16c_enchant_held_starts() {
    let mut stores = trace_stores();
    let mut row = gate_spell(91825);
    row.effects[0] = fx1(92, 1, 0);
    stores.spells.spells.insert(row.id, row);
    let mut fix = setup_with_stores(stores, 41081);
    let p1 = fix.p1;
    fix.map.now_ms = 0;
    fix.map
        .teleport_unit_within_map(p1, Position::new(0.0, 0.0, 10.0, orient(false)));
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91825);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91825,
        CastTarget::SelfCast,
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("GAT-16c held-item => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "held-item effect must start (guard, green both)"
    );
    let packets = cast_result_packets(&mut fix);
    eprintln!("GAT-16c guard wire: {} packets", packets.len());
}

/// JEF-410 GAT-16c disenchant gate: item with no `DisenchantID` must fail
/// `CANT_BE_DISENCHANTED` (12, first-hand `SpellDefines.h:364`) — C++
/// `!DisenchantID || NO_DISENCHANT` (`Spell.cpp:7456-7458`). Staging: spell
/// 91826 (effect 99 `DISENCHANT`), proto 91809 (`disenchant_id` 0), row guid
/// 7004. RED pre-fix: `Failed(10)`.
#[test]
fn probe_410_gat16c_disenchant_no_id_fails_12() {
    let mut stores = trace_stores();
    let mut row = gate_spell(91826);
    row.effects[0] = fx1(99, 6, 0);
    stores.spells.spells.insert(row.id, row);
    stores.item_prototypes.insert_for_tests(ItemPrototype {
        item_id: 91809,
        disenchant_id: 0,
        ..Default::default()
    });
    let mut fix = setup_with_stores(stores, 41082);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91826);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let inv = &mut fix
        .map
        .player_mut(p1)
        .expect("caster player")
        .deferred
        .inventory;
    inv.clear();
    inv.push(gat16_row(7004, 91809, 1, 5, ""));
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91826,
        CastTarget::Item(gat16_item_guid(7004)),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("GAT-16c disenchant-no-id => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(12),
        "no-DisenchantID item must fail 12; RED pre-fix: Failed(10)"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][5], 12, "wire byte must be 12");
}

/// JEF-410 GAT-16c disenchant trade slot: trade-slot item must fail the same
/// 12 — C++ `GetOwnerGuid()!=caster` (`Spell.cpp:7448-7450`). Staging mirrors
/// the no-id leg (guid 7005 present; owner unmodeled pre-fix). RED pre-fix:
/// `Failed(10)`.
#[test]
fn probe_410_gat16c_disenchant_trade_fails_12() {
    let mut stores = trace_stores();
    let mut row = gate_spell(91826);
    row.effects[0] = fx1(99, 6, 0);
    stores.spells.spells.insert(row.id, row);
    stores.item_prototypes.insert_for_tests(ItemPrototype {
        item_id: 91809,
        disenchant_id: 0,
        ..Default::default()
    });
    let mut fix = setup_with_stores(stores, 41083);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91826);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let inv = &mut fix
        .map
        .player_mut(p1)
        .expect("caster player")
        .deferred
        .inventory;
    inv.clear();
    inv.push(gat16_row(7005, 91809, 1, 5, ""));
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91826,
        CastTarget::Item(gat16_item_guid(7005)),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("GAT-16c disenchant-trade => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(12),
        "trade-slot item must fail 12; RED pre-fix: Failed(10)"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][5], 12, "wire byte must be 12");
}

/// JEF-410 GAT-16c ammo: ranged weapon-damage with no ammo must fail `NO_AMMO`
/// (67, first-hand `SpellDefines.h:427`) — C++ bow/gun/crossbow `!ammo` and
/// compatibility gates (`Spell.cpp:7482-7517`). Staging: spell 91827
/// (`WEAPON_DAMAGE` 58, `dmg_class` 3=RANGED), weapon proto 91810
/// (class 2/SUB 2 bow) equipped slot 17, `PLAYER_AMMO_ID` 0. RED pre-fix:
/// `Started` (no ammo arm in `cast.rs`).
#[test]
fn probe_410_gat16c_ammo_missing_fails_67() {
    let mut stores = trace_stores();
    let mut row = gate_spell(91827);
    row.dmg_class = 3;
    row.effects[0] = fx1(58, 6, 0);
    stores.spells.spells.insert(row.id, row);
    stores.item_prototypes.insert_for_tests(ItemPrototype {
        item_id: 91810,
        class: 2,
        subclass: 2,
        inventory_type: 15,
        ..Default::default()
    });
    let mut fix = setup_with_stores(stores, 41084);
    let p1 = fix.p1;
    let hum = fix.hum;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, hum);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, hum, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91827);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let inv = &mut fix
        .map
        .player_mut(p1)
        .expect("caster player")
        .deferred
        .inventory;
    inv.clear();
    inv.push(gat16_row(7010, 91810, 1, 17, ""));
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91827,
        CastTarget::Unit(hum),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("GAT-16c ammo-missing => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(67),
        "ranged with no ammo must fail 67; RED pre-fix: Started"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][5], 67, "wire byte must be 67");
}

/// JEF-410 GAT-16c ammo wrong-projectile: ammo present but class != PROJECTILE
/// must fail the same 67 (`Spell.cpp:7497-7498`). Staging mirrors the no-ammo
/// leg with `PLAYER_AMMO_ID` 91811 (class 0). RED pre-fix: `Started`.
#[test]
fn probe_410_gat16c_ammo_wrong_class_fails_67() {
    let mut stores = trace_stores();
    let mut row = gate_spell(91827);
    row.dmg_class = 3;
    row.effects[0] = fx1(58, 6, 0);
    stores.spells.spells.insert(row.id, row);
    stores.item_prototypes.insert_for_tests(ItemPrototype {
        item_id: 91810,
        class: 2,
        subclass: 2,
        inventory_type: 15,
        ..Default::default()
    });
    stores.item_prototypes.insert_for_tests(ItemPrototype {
        item_id: 91811,
        class: 0,
        ..Default::default()
    });
    let mut fix = setup_with_stores(stores, 41085);
    let p1 = fix.p1;
    let hum = fix.hum;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, hum);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, hum, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91827);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let inv = &mut fix
        .map
        .player_mut(p1)
        .expect("caster player")
        .deferred
        .inventory;
    inv.clear();
    inv.push(gat16_row(7010, 91810, 1, 17, ""));
    fix.map
        .unit_base_mut(p1)
        .expect("caster base")
        .values()
        .set_u32(offsets::PLAYER_AMMO_ID, 91811);
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91827,
        CastTarget::Unit(hum),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("GAT-16c ammo-wrong-class => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(67),
        "wrong projectile class must fail 67; RED pre-fix: Started"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][5], 67, "wire byte must be 67");
}

/// JEF-410 GAT-16c ammo wand control: wand `WEAPON_DAMAGE` skips the ammo
/// gates entirely (`Spell.cpp:7520-7521`). Staging: spell 91827 at a wand
/// proto (class 2/SUB 19) slot 17, no ammo. GREEN both; pins the exempt shape.
#[test]
fn probe_410_gat16c_ammo_wand_allows() {
    let mut stores = trace_stores();
    let mut row = gate_spell(91827);
    row.dmg_class = 3;
    row.effects[0] = fx1(58, 6, 0);
    stores.spells.spells.insert(row.id, row);
    stores.item_prototypes.insert_for_tests(ItemPrototype {
        item_id: 91812,
        class: 2,
        subclass: 19,
        inventory_type: 15,
        ..Default::default()
    });
    let mut fix = setup_with_stores(stores, 41086);
    let p1 = fix.p1;
    let hum = fix.hum;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, hum);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, hum, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91827);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let inv = &mut fix
        .map
        .player_mut(p1)
        .expect("caster player")
        .deferred
        .inventory;
    inv.clear();
    inv.push(gat16_row(7012, 91812, 1, 17, ""));
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91827,
        CastTarget::Unit(hum),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("GAT-16c wand => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "wand weapon-damage must start (guard, green both)"
    );
    let packets = cast_result_packets(&mut fix);
    eprintln!("GAT-16c guard wire: {} packets", packets.len());
}

/// JEF-410 GAT-16c creature disarm: a disarmed creature casting weapon-damage
/// must fail `EQUIPPED_ITEM` (24) — C++ `HasWeapon && !CanUseEquippedWeapon`
/// (`Spell.cpp:7163-7173`). Staging: hum with `UNIT_FLAG_DISARMED`
/// (0x200000) + 91828 (`WEAPON_DAMAGE` 58), `skip_known`. RED pre-fix:
/// `Started` (no creature-weapon arm in `cast.rs`).
#[test]
fn probe_410_gat16c_creature_disarmed_fails_24() {
    const UNIT_FLAG_DISARMED: u32 = 0x0020_0000;
    let mut stores = trace_stores();
    let mut row = gate_spell(91828);
    row.effects[0] = fx1(58, 6, 0);
    stores.spells.spells.insert(row.id, row);
    let mut fix = setup_with_stores(stores, 41087);
    let hum = fix.hum;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, hum, p2);
    set_unit_life(
        &mut fix.map,
        hum,
        true,
        10,
        100,
        100,
        UNIT_FLAG_DISARMED,
        false,
    )
    .expect("caster disarmed");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_pools(&mut fix.map, hum, 0, 100, 100, 100, 100).expect("pools");
    // BASE virtual weapon, as in the disarmed twin: the
    // effect gate (not the weapon) decides here, so the
    // armed control must still start.
    fix.map
        .creatures
        .get_mut(&hum)
        .expect("caster creature")
        .unit
        .world
        .object
        .values_mut()
        .set_u32(offsets::UNIT_VIRTUAL_ITEM_INFO, 2);
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        hum,
        91828,
        CastTarget::Unit(p2),
        CastOptions {
            skip_known: true,
            ..Default::default()
        },
    );
    eprintln!("GAT-16c disarmed-creature => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(24),
        "disarmed creature weapon-damage must fail 24; RED pre-fix: Started"
    );
    let packets = cast_result_packets(&mut fix);
    assert!(
        packets.is_empty(),
        "creature caster sends no cast-result packet"
    );
}

/// JEF-410 GAT-16c creature non-weapon control: same disarmed hum casting a
/// non-weapon spell must `Started` — the arm only fires for `WEAPON_DAMAGE`
/// (58) and `WEAPON_DAMAGE_NOSCHOOL` (17). Staging: hum disarmed + 91001.
/// GREEN both; pins the effect gate.
#[test]
fn probe_410_gat16c_creature_nonweapon_allows() {
    const UNIT_FLAG_DISARMED: u32 = 0x0020_0000;
    let mut fix = setup(41088);
    let hum = fix.hum;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, hum, p2);
    set_unit_life(
        &mut fix.map,
        hum,
        true,
        10,
        100,
        100,
        UNIT_FLAG_DISARMED,
        false,
    )
    .expect("caster disarmed");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_pools(&mut fix.map, hum, 0, 100, 100, 100, 100).expect("pools");
    // BASE virtual weapon (`Creature::HasWeapon`,
    // `Creature.cpp:4081`): the INFO word's class byte reads
    // weapon (DRV-20 plant precedent; per ruling (a) the gate
    // checks all three conjuncts).
    fix.map
        .creatures
        .get_mut(&hum)
        .expect("caster creature")
        .unit
        .world
        .object
        .values_mut()
        .set_u32(offsets::UNIT_VIRTUAL_ITEM_INFO, 2);
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        hum,
        91001,
        CastTarget::Unit(p2),
        CastOptions {
            skip_known: true,
            ..Default::default()
        },
    );
    eprintln!("GAT-16c disarmed non-weapon => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "non-weapon spell must start even disarmed (guard, green both)"
    );
    let packets = cast_result_packets(&mut fix);
    assert!(
        packets.is_empty(),
        "creature caster sends no cast-result packet"
    );
}

// ===== Run-1 (t1mj) RUNTIME RED LEGS: gating tail, 7 legs (triage-ordered) =====
// HOLDOUT RULE: append-only. No existing line above was touched; every probe
// below is new in this section. Each asserts the NOW-expect (RED) outcome from
// the leg table; fixers flip the asserts to WANT post-fix. Seeds are unique
// per probe (41xxx). Custom rows use ids 91941-91943 (free: banked customs
// occupy 91990-91999). Geometry mirrors the golden stances: caster at
// (0,0,10), x-axis victims, wall plane at x=10 (wall spot (20,0,10) blocked,
// x<=0 rays clear).
//
// Leg map:
//  411-char: 91065 (effect-116 insignia mirror of 8877) Unit+dead => Started.
//  411-real: 91065 at Corpse(...) => Failed(10) (Rust Unit-only arm; record).
//  415: DBC-max-30 cast-time custom (91004-clone + 3s) at 35yd => deny:89.
//  416a: 13278-shape custom (e=(6,3,0) ta=(1,6,0)) at 35yd clear => deny:89.
//  416b: same shape wall-blocked (20,0,10) => deny:42.
//  559: 91061 (COOLDOWN_ON_EVENT, verified first-hand) + live GCD => 60+10B.
//  560a: creature + live 91059 CD => Failed(60) (clean: 91059 empty/STD).
//  560b: player + live CD + autorepeat custom (USES_RANGED_SLOT+AUTO_REPEAT).
// Control: 91004 at 5yd duel => Started (harness sanity, not a leg).

/// JEF-411 char (keep-exception lock): effect-116 insignia mirror (91065,
/// same shape as fixture 8877) cast at a UNIT target with a DEAD victim
/// must START — the Rust insignia arm accepts any unit target outright
/// (`check_insignia_target`, `cast.rs`), never reading alive. Staging:
/// p1 alive 60 + p2 dead + knows 91065 + pools + 5yd duel. NOW: Started
/// (locks current behavior). WANT (keep): Started (no fix; exception).
#[test]
fn probe_t1mj_411_insignia_dead_unit_starts() {
    let mut fix = setup(41101);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, false, 10, 0, 100, 0, false).expect("victim dead");
    fix.map.unit_base_mut(p2).expect("victim").death_state = DeathState::Dead;
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91065);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91065,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("411-char insignia dead-unit => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "insignia at dead unit target must start (keep-exception lock); NOW-expect Started"
    );
}

/// JEF-411 real-22027 corpse shape (characterization, NOT a discriminator):
/// the same effect-116 spell (91065) cast at a CORPSE target records the
/// Rust Unit-only arm outcome. Staging: p1 alive + corpse fixture + knows
/// 91065. NOW-expect: Failed(10) via `check_insignia_target` non-Unit arm
/// (C++ has no such arm — nuance record). WANT: unchanged (record only).
#[test]
fn probe_t1mj_411_real22027_corpse_records() {
    let mut fix = setup(41102);
    let p1 = fix.p1;
    let corpse = fix.corpse;
    fix.map.now_ms = 0;
    fix.map
        .teleport_unit_within_map(p1, Position::new(0.0, 0.0, 10.0, orient(false)));
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91065);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91065,
        CastTarget::Corpse(corpse),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("411-real corpse-shape => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_BAD_TARGETS),
        "corpse-shape record: Rust Unit-only arm fails 10; C++ has no arm"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][4], 2, "status byte must be 2");
    assert_eq!(packets[0][5], 10, "wire byte must be 10");
}

/// JEF-415 landing re-check (RED): a DBC-max-30 CAST-TIME spell, stationary
/// caster, target at 35yd (center) must NOW deny 89 — Rust applies only the
/// strict bonus (+1.25 player => 31.25). The prepare-time deny stands in
/// both engines (C++ `Spell::prepare`, `Spell.cpp:3503` → `CheckCast(true)`
/// denies past 31.25 too); the landing give (+5.0 player-only, max 36.25
/// player / 32.25 creature, `Spell.cpp:6983`) applies to casts that were
/// in range at prepare and drift out mid-cast. Staging: custom 91941
/// (91004 clone + 3s cast time via table row 91, STD max 30) at hum -35yd
/// clear ray, stationary both ends (leeway 0). Stays deny-89 post-fix
/// (prepare pin); the landing window is pinned by the moved-target legs
/// below (`..._landing_window_..._starts`).
#[test]
fn probe_t1mj_415_casttime_dbc30_at35_denies89() {
    let mut stores = trace_stores();
    let mut row = stores.spells.spells[&91004].clone();
    row.id = 91941;
    row.casting_time_index = 91;
    stores.spells.spells.insert(row.id, row);
    stores.spells.tables.cast_times.insert(
        91,
        mangos_spells::entry::CastTimeEntry {
            cast_time: 3_000,
            cast_time_per_level: 0,
            min_cast_time: 3_000,
        },
    );
    let mut fix = setup_with_stores(stores, 41501);
    let p1 = fix.p1;
    let hum = fix.hum;
    fix.map.now_ms = 0;
    fix.map
        .teleport_unit_within_map(p1, Position::new(0.0, 0.0, 10.0, orient(false)));
    fix.map
        .teleport_unit_within_map(hum, Position::new(-35.0, 0.0, 10.0, orient(true)));
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, hum, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91941);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91941,
        CastTarget::Unit(hum),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("415 cast-time DBC30 at 35yd => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_OUT_OF_RANGE),
        "DBC-30 cast-time at 35yd must NOW deny 89 (RED); WANT Started (36.25 landing)"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][4], 2, "status byte must be 2");
    assert_eq!(packets[0][5], 89, "wire byte must be 89");
}

/// JEF-415 landing row shared by the moved-target legs: 91004 clone + 3s
/// cast time (table row 91, STD max 30) + 50 mana cost so the power take
/// observes landing success (100 -> 50) vs landing interrupt (stays 100).
fn landing_91941_stores() -> WorldStores {
    let mut stores = trace_stores();
    let mut row = stores.spells.spells[&91004].clone();
    row.id = 91941;
    row.casting_time_index = 91;
    row.mana_cost = 50;
    stores.spells.spells.insert(row.id, row);
    stores.spells.tables.cast_times.insert(
        91,
        mangos_spells::entry::CastTimeEntry {
            cast_time: 3_000,
            cast_time_per_level: 0,
            min_cast_time: 3_000,
        },
    );
    stores
}

/// JEF-415 landing window, player caster (GREEN-after guard): a cast started
/// in strict range (25yd) whose target drifts to 35yd mid-cast (combat
/// dist past the 31.25 strict max, inside the 36.25 landing max) must LAND:
/// success cast-result, power taken. Pre-fix this also starts (no landing
/// gate at all); post-fix it guards a strict-bonus landing regression
/// (a landing check with +1.25 would deny here). Staging mirrors the 415
/// probe (stationary both ends, leeway 0); only the victim moves, so no
/// caster-movement cancel fires.
#[test]
fn probe_t1mj_415_landing_window_player_starts() {
    let mut fix = setup_with_stores(landing_91941_stores(), 41502);
    let p1 = fix.p1;
    let hum = fix.hum;
    fix.map.now_ms = 0;
    fix.map
        .teleport_unit_within_map(p1, Position::new(0.0, 0.0, 10.0, orient(false)));
    fix.map
        .teleport_unit_within_map(hum, Position::new(-25.0, 0.0, 10.0, orient(true)));
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, hum, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91941);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91941,
        CastTarget::Unit(hum),
        CastOptions {
            ..Default::default()
        },
    );
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "25yd prepare must start (strict max 31.25)"
    );
    let _ = fix.map.drain_events();
    fix.map
        .teleport_unit_within_map(hum, Position::new(-35.0, 0.0, 10.0, orient(true)));
    let dist = fix.map.combat_distance(p1, hum);
    eprintln!("415 landing window player at 35yd center (dist {dist})");
    fix.map.update_cast(p1, 3_000);
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0].len(), 5, "success shape is bare id + 0");
    assert_eq!(packets[0][4], 0, "landing inside 36.25 must succeed");
    assert_eq!(
        fix.map.unit_value_u32(p1, offsets::UNIT_FIELD_POWER1),
        50,
        "power take runs on a landed cast"
    );
}

/// JEF-415 landing trip, player caster (must-trip RED-before): a cast
/// started in strict range (25yd) whose target drifts to 41yd mid-cast
/// (combat dist past the 36.25 landing max) must INTERRUPT at landing with
/// 89 + the `SendInterrupted(2)` broadcast, taking no power. RED pre-fix:
/// no landing gate, so the cast lands (success packet). Staging mirrors the
/// window leg; only the drift distance differs.
#[test]
fn probe_t1mj_415_landing_beyond_max_player_denies() {
    let mut fix = setup_with_stores(landing_91941_stores(), 41503);
    let p1 = fix.p1;
    let hum = fix.hum;
    fix.map.now_ms = 0;
    fix.map
        .teleport_unit_within_map(p1, Position::new(0.0, 0.0, 10.0, orient(false)));
    fix.map
        .teleport_unit_within_map(hum, Position::new(-25.0, 0.0, 10.0, orient(true)));
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, hum, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91941);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91941,
        CastTarget::Unit(hum),
        CastOptions {
            ..Default::default()
        },
    );
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "25yd prepare must start (strict max 31.25)"
    );
    let _ = fix.map.drain_events();
    fix.map
        .teleport_unit_within_map(hum, Position::new(-41.0, 0.0, 10.0, orient(true)));
    let dist = fix.map.combat_distance(p1, hum);
    eprintln!("415 landing trip player at 41yd center (dist {dist})");
    fix.map.update_cast(p1, 3_000);
    let mut packets = Vec::new();
    let mut failed_other = 0;
    for event in fix.map.drain_events() {
        if let crate::map::MapEvent::Packet { packet, .. } = event {
            if packet.opcode() == op::SMSG_CAST_RESULT {
                packets.push(packet.body().to_vec());
            }
            if packet.opcode() == op::SMSG_SPELL_FAILED_OTHER {
                failed_other += 1;
            }
        }
    }
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][4], 2, "status byte must be 2");
    assert_eq!(packets[0][5], 89, "landing past 36.25 must deny 89");
    assert!(
        failed_other >= 1,
        "failed landing must broadcast FAILED_OTHER (SendInterrupted(2))"
    );
    assert_eq!(
        fix.map.unit_value_u32(p1, offsets::UNIT_FIELD_POWER1),
        100,
        "failed landing takes no power"
    );
}

/// JEF-415 landing window, creature caster (GREEN-after guard, split pin):
/// start 25yd, land 34yd (combat dist 31 — past the 30 strict creature
/// max, inside the 32.25 creature landing max) must LAND for a creature
/// caster, taking power. Creature casters send no cast-result packet, so
/// the power take (100 -> 50) is the success signal. Pre-fix this also
/// lands (no gate); post-fix it pins the creature half of the split
/// against a strict port (max 30 would deny dist 31).
#[test]
fn probe_t1mj_415_landing_window_creature_starts() {
    let mut fix = setup_with_stores(landing_91941_stores(), 41504);
    let beast = fix.beast;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    fix.map
        .teleport_unit_within_map(beast, Position::new(0.0, 0.0, 10.0, orient(false)));
    fix.map
        .teleport_unit_within_map(p2, Position::new(-25.0, 0.0, 10.0, orient(true)));
    set_unit_life(&mut fix.map, beast, true, 10, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_pools(&mut fix.map, beast, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        beast,
        91941,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "25yd creature prepare must start (strict max 30)"
    );
    let _ = fix.map.drain_events();
    fix.map
        .teleport_unit_within_map(p2, Position::new(-34.0, 0.0, 10.0, orient(true)));
    let dist = fix.map.combat_distance(beast, p2);
    eprintln!("415 landing window creature at 34yd center (dist {dist})");
    fix.map.update_cast(beast, 3_000);
    let packets = cast_result_packets(&mut fix);
    assert!(
        packets.is_empty(),
        "creature caster sends no cast-result packet"
    );
    assert_eq!(
        fix.map.unit_value_u32(beast, offsets::UNIT_FIELD_POWER1),
        50,
        "creature landing inside 32.25 takes power"
    );
}

/// JEF-415 landing trip, creature caster (must-trip RED-before, split
/// pin): start 25yd, drift to 37yd (combat dist 34 — past the 32.25
/// creature landing max while inside the 36.25 player max) must
/// INTERRUPT at landing, taking no power. RED pre-fix: the cast lands
/// (no gate). This discriminates the split against a player-bonus port
/// (max 36.25 would land dist 34); the window leg above discriminates
/// it against a strict port.
#[test]
fn probe_t1mj_415_landing_beyond_max_creature_denies() {
    let mut fix = setup_with_stores(landing_91941_stores(), 41505);
    let beast = fix.beast;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    fix.map
        .teleport_unit_within_map(beast, Position::new(0.0, 0.0, 10.0, orient(false)));
    fix.map
        .teleport_unit_within_map(p2, Position::new(-25.0, 0.0, 10.0, orient(true)));
    set_unit_life(&mut fix.map, beast, true, 10, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_pools(&mut fix.map, beast, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        beast,
        91941,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "25yd creature prepare must start (strict max 30)"
    );
    let _ = fix.map.drain_events();
    fix.map
        .teleport_unit_within_map(p2, Position::new(-37.0, 0.0, 10.0, orient(true)));
    let dist = fix.map.combat_distance(beast, p2);
    eprintln!("415 landing trip creature at 37yd center (dist {dist})");
    fix.map.update_cast(beast, 3_000);
    let packets = cast_result_packets(&mut fix);
    assert!(
        packets.is_empty(),
        "creature caster sends no cast-result packet"
    );
    assert_eq!(
        fix.map.unit_value_u32(beast, offsets::UNIT_FIELD_POWER1),
        100,
        "creature landing past 32.25 takes no power"
    );
}

/// JEF-416a mode-collapse RANGE (EXC-GAT-34 CLOSED): 13278-shape staging
/// (self-aura effect plus enemy dummy effect, e=(6,3,0) ta=(1,6,0) — cf.
/// Gnomish Death Ray; repo fixture reproduced as custom 91942) with a UNIT
/// target at 35yd stationary must deny 89 — the per-effect dispatch routes
/// the non-caster unit target to the explicit-unit arm (first explicit mode
/// 6) and `CheckRange` denies past the strict max. Staging: -35yd clear ray.
/// Pre-fix this Started (first-non-NONE collapse to `UNIT_CASTER`).
#[test]
fn probe_t1mj_416a_collapse_range_starts() {
    let mut stores = trace_stores();
    let mut row = gate_spell(91942);
    row.effects[0] = fx1(6, 1, 0);
    row.effects[1] = fx1(3, 6, 0);
    stores.spells.spells.insert(row.id, row);
    let mut fix = setup_with_stores(stores, 41601);
    let p1 = fix.p1;
    let hum = fix.hum;
    fix.map.now_ms = 0;
    fix.map
        .teleport_unit_within_map(p1, Position::new(0.0, 0.0, 10.0, orient(false)));
    fix.map
        .teleport_unit_within_map(hum, Position::new(-35.0, 0.0, 10.0, orient(true)));
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, hum, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91942);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91942,
        CastTarget::Unit(hum),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("416a collapse-shape at 35yd => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_OUT_OF_RANGE),
        "collapse shape at 35yd must deny 89 (per-effect explicit dispatch + CheckRange)"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][4], 2, "status byte must be 2");
    assert_eq!(packets[0][5], 89, "wire byte must be 89");
}

/// JEF-416b mode-collapse LOS (EXC-GAT-34 CLOSED): same 13278-shape
/// (custom 91942, e=(6,3,0) ta=(1,6,0)), wall-blocked UNIT target at the
/// (20,0,10) wall spot (proven-blocked ray per 414-L1: crosses the x=10 wall
/// plane). Range passes here (20yd < 31.25) so LOS is the isolated arm.
/// Post-fix: deny:42 (C++ `:5621` unit-LOS block via the explicit-unit arm).
/// Pre-fix this Started (collapse skipped LOS).
#[test]
fn probe_t1mj_416b_collapse_los_starts() {
    let mut stores = trace_stores();
    let mut row = gate_spell(91942);
    row.effects[0] = fx1(6, 1, 0);
    row.effects[1] = fx1(3, 6, 0);
    stores.spells.spells.insert(row.id, row);
    let mut fix = setup_with_stores(stores, 41602);
    // Wall vmaps (`setup_with_stores` stages none, unlike
    // `setup`; the 414-L1 proven-blocked ray needs the wall
    // dir or LOS reads clear and the leg cannot trip).
    fix.map.set_vmaps_dir(Some(wall_dir("gate")), true, false);
    let p1 = fix.p1;
    let hum = fix.hum;
    fix.map.now_ms = 0;
    fix.map
        .teleport_unit_within_map(p1, Position::new(0.0, 0.0, 10.0, orient(false)));
    fix.map
        .teleport_unit_within_map(hum, Position::new(20.0, 0.0, 10.0, orient(true)));
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, hum, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91942);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91942,
        CastTarget::Unit(hum),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("416b collapse-shape wall-blocked => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_LINE_OF_SIGHT),
        "collapse shape wall-blocked must deny 42 (per-effect explicit dispatch + unit LOS)"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0][4], 2, "status byte must be 2");
    assert_eq!(packets[0][5], 42, "wire byte must be 42");
}

/// JEF-559 on-event `DONT_REPORT` (GREEN post-fix): a `COOLDOWN_ON_EVENT`
/// spell (91061 — attr verified first-hand below:
/// `attributes & 0x0200_0000 != 0`, the `ATTR_COOLDOWN_ON_EVENT` bit per
/// `spells.rs:271` and the `trace_stores` row) with a LIVE GCD fails
/// silent 23 (EXC-GATE-7 CLOSED: `Spell.cpp:5502`) with the 6-byte shape
/// (`u32 id + 02 + 17`, no `u32` tail — the tail keys on `NOT_READY`
/// only, `Spell.cpp:4546-4549`). Pre-fix: Failed(60) + 10B.
#[test]
fn probe_t1mj_559_onevent_gcd_fails60() {
    let mut fix = setup(55901);
    let p1 = fix.p1;
    let p2 = fix.p2;
    // First-hand attr check: the 91061 row really carries COOLDOWN_ON_EVENT.
    assert!(
        fix.stores
            .spells
            .get(91061)
            .is_some_and(|e| e.attributes & 0x0200_0000 != 0),
        "91061 must carry COOLDOWN_ON_EVENT (0x0200_0000) first-hand"
    );
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91061);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    fix.map.unit_base_mut(p1).expect("caster").gcd_until_ms = 1500;
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91061,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("559 on-event + live GCD => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_DONT_REPORT),
        "on-event with live GCD must fail silent 23 (EXC-GATE-7 CLOSED)"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    eprintln!("559 wire bytes: {:02x?}", packets[0]);
    assert_eq!(packets[0].len(), 6, "silent-23 shape must be 6 bytes");
    assert_eq!(packets[0][4], 2, "status byte must be 2");
    assert_eq!(packets[0][5], 23, "reason byte must be 23");
}

/// JEF-560a creature CD scoping (GREEN post-fix): a CREATURE caster with a
/// LIVE spell CD on an otherwise-clean spell PASSES the spell-CD arm —
/// the arm is player-only (`cast.rs:308-315`, EXC-GATE-11 CLOSED by
/// JEF-560) while C++ skips the gate for non-players
/// (`Spell.cpp:5482`). RED-before: the arm ran for every caster and this
/// cast failed 60. Clean-fixture note
/// (resolved first-hand): 91059 (empty effects, STD range, recovery 8000,
/// no cost/GCD) starts for a creature with no CD (mode `UNIT_CASTER` =>
/// caster-centered Started), so the ONLY failing gate here was the planted
/// CD; post-fix no later gate fires either (full-lib flip enumeration in
/// the fix report). Staging: hum alive + p2 alive + forced-free production
/// plant (`add_cooldowns` `None` path, recovery 8000, now 0) +
/// `skip_known` creature cast. NOW: `Started`.
#[test]
fn probe_t1mj_560a_creature_cd_fails60() {
    let mut fix = setup(56001);
    let hum = fix.hum;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, hum, p2);
    set_unit_life(&mut fix.map, hum, true, 10, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_pools(&mut fix.map, hum, 0, 100, 100, 100, 100).expect("pools");
    let entry = fix.stores.spells.get(91059).cloned().expect("91059 row");
    fix.map.add_cooldowns(hum, &entry, &mut Vec::new(), None);
    assert!(
        fix.map.has_cooldown(hum, &entry, None),
        "plant must take: 91059 rec 8000 live at now 0"
    );
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        hum,
        91059,
        CastTarget::Unit(p2),
        CastOptions {
            skip_known: true,
            ..Default::default()
        },
    );
    eprintln!("560a creature + live spell CD => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "creature with live spell CD must now pass the player-only arm (RED-before: Failed(60))"
    );
    let packets = cast_result_packets(&mut fix);
    assert!(
        packets.is_empty(),
        "creature caster sends no cast-result packet"
    );
}

/// JEF-560b autorepeat exempt (GREEN post-fix): a PLAYER with a live CD
/// casting an autorepeat spell (`USES_RANGED_SLOT` 0x2 + `AUTO_REPEAT`
/// Ex2 0x20 — the wand Shoot shape) PASSES the spell-CD arm — Rust now
/// exempts autorepeat (`cast.rs:294-315`, EXC-GATE-11 CLOSED by JEF-560).
/// C++
/// skips the gate for autorepeat (`SpellEntry.h:952`; wands keep firing
/// while the CD shows). RED-before: no exemption, this cast failed 60.
/// Staging: custom 91943 (91059 clone: recovery 8000 + both bits) +
/// production plant + player cast. NOW: `Started`, no failure packet.
#[test]
fn probe_t1mj_560b_autorepeat_cd_fails60() {
    let mut stores = trace_stores();
    let mut row = stores.spells.spells[&91059].clone();
    row.id = 91943;
    row.attributes |= 0x0000_0002;
    row.attributes_ex2 |= 0x0000_0020;
    stores.spells.spells.insert(row.id, row);
    let mut fix = setup_with_stores(stores, 56002);
    let p1 = fix.p1;
    let p2 = fix.p2;
    // First-hand bit check: both autorepeat bits really set on the row.
    assert!(
        fix.stores.spells.get(91943).is_some_and(|e| e.attributes & 0x0000_0002 != 0
            && e.attributes_ex2 & 0x0000_0020 != 0),
        "91943 must carry USES_RANGED_SLOT + AUTO_REPEAT first-hand"
    );
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91943);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let entry = fix.stores.spells.get(91943).cloned().expect("91943 row");
    fix.map.add_cooldowns(p1, &entry, &mut Vec::new(), None);
    assert!(
        fix.map.has_cooldown(p1, &entry, None),
        "plant must take: 91943 rec 8000 live at now 0"
    );
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91943,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("560b autorepeat + live CD => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "autorepeat with live CD must now pass the exempt arm (RED-before: Failed(60))"
    );
    let packets = cast_result_packets(&mut fix);
    assert_eq!(packets.len(), 1, "one cast-result packet");
    assert_eq!(packets[0].len(), 5, "OK shape stays 5 bytes");
    assert_eq!(
        packets[0][4], 0,
        "status byte must be 0: Started casts send the success result (`Spell.cpp:3823`)"
    );
}

/// Control (harness sanity, NOT a leg): the same DBC-30 damage shape
/// (91004) at 5yd duel distance must START — proves a broken harness or
/// aura/stance/level gate is not masquerading as the range/CD verdicts
/// above. Staging mirrors the legs exactly (alive + known + pools).
#[test]
fn probe_t1mj_control_91004_at5_starts() {
    let mut fix = setup(40001);
    let p1 = fix.p1;
    let hum = fix.hum;
    fix.map.now_ms = 0;
    // Hostile pair (player vs creature): 91004 is ENEMY-implicit damage, so
    // p1-vs-p2 (player-player) would fail the hostile-pair gate 10. Park at
    // 5yd on the clear -x ray instead of `park_duel`.
    fix.map
        .teleport_unit_within_map(p1, Position::new(0.0, 0.0, 10.0, orient(false)));
    fix.map
        .teleport_unit_within_map(hum, Position::new(5.0, 0.0, 10.0, orient(true)));
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, hum, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91004);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91004,
        CastTarget::Unit(hum),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("control 91004 at 5yd => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "control: in-range clean cast must start (else harness broken)"
    );
}

// ============================================================================
// T1KH parity-burndown runtime RED legs 557 (GCD), 558 (cooldown), 561
// (swing reset), 562 (weapon-change throttle): appended probe section,
// single writer, no commits. Each probe stages the smallest repeatable
// scenario through the real product path (`Map::cast_spell` /
// `Map::auto_equip_item` / `Map::remove_aura_at`) and asserts the post-fix
// WANT, so each is RED now; the NOW behavior is recorded in the assert
// message plus the `eprintln!` line. Run-1's block above (through the
// 560b/control probes) is untouched. Synthetic-only fixtures use the
// 91750-91759 spell / 91780-91785 item bands, free in `trace_stores`
// (spells 91001+ / 91810+ / 91996+, templates 91701-91706). Open-data
// lineage note: no real spell rows carry both nonzero recovery and
// category-recovery, so the CD-8 fixtures are synthetic-only by
// necessity, named honestly as such.
// ============================================================================

/// T1KH helper: minimal cast-ready caster (alive 60, mage, one known
/// spell, full pools), mirroring the 91004 control staging.
fn t1kh_stage_caster(fix: &mut Fixture, spell: u32) {
    let p1 = fix.p1;
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_class(&mut *fix, p1, 8);
    teach_only(&mut *fix, p1, spell);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
}

/// T1KH helper: in-combat caster (flag 0x00080000, `is_in_combat`).
fn t1kh_stage_combat(fix: &mut Fixture) {
    let p1 = fix.p1;
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0x0008_0000, false).expect("caster life");
}

/// T1KH helper: teach one extra skill at 300 (direct row push, the
/// skinning-probe precedent).
fn t1kh_skill(fix: &mut Fixture, skill: u32) {
    fix.map
        .player_mut(fix.p1)
        .expect("caster")
        .deferred
        .skills
        .push(SkillRow {
            skill,
            value: 300,
            max: 300,
        });
}

/// T1KH helper: backpack row (bag 0) for auto-equip staging.
fn t1kh_bag_row(item_guid: u32, item_id: u32, slot: u8) -> InventoryRow {
    InventoryRow {
        item: ItemInstanceRow {
            creator_guid: 0,
            gift_creator_guid: 0,
            count: 1,
            duration: 0,
            charges: String::new(),
            flags: 0,
            enchantments: String::new(),
            random_property_id: 0,
            durability: 0,
            text: 0,
            item_guid,
            item_id,
            generated_loot: 0,
        },
        bag: 0,
        slot,
    }
}

/// T1KH helper: weapon proto (masks open, no requirements).
fn t1kh_weapon(item_id: u32, subclass: u32, inventory_type: u32, delay: u32) -> ItemPrototype {
    ItemPrototype {
        item_id,
        class: 2,
        subclass,
        inventory_type,
        delay,
        allowable_class: 0xffff_ffff,
        allowable_race: 0xffff_ffff,
        stackable: 1,
        ..Default::default()
    }
}

/// T1KH helper: low-guid occupant of one equipment slot, if any.
fn t1kh_slot_occupant(fix: &Fixture, slot: u8) -> Option<u32> {
    fix.map
        .snapshot(fix.p1)
        .iter()
        .find(|r| r.bag == 0 && r.slot == slot)
        .map(|r| r.item.item_guid)
}

/// 557 GCD-2 per-category (EXC-GCD-2 CLOSED): two spells of DIFFERENT
/// `StartRecoveryCategory` cast back-to-back with the first on GCD.
/// C++ oracle: `SpellCaster::AddGCD` keys `m_GCDCatMap` by category
/// (`SpellCaster.cpp:2111-2118`) and `HasGCD(spell)` checks only the
/// spell's own category (`:2120-2129`), so the different-category cast
/// starts. Rust now arms/gates per category (`cast.rs` map + gate).
/// WANT post-fix: second `Started` (gated iff same category).
/// RED-before: `Failed(60)` via the single `gcd_until_ms`.
#[test]
fn probe_t1kh_557_gcd2_per_category() {
    let mut stores = trace_stores();
    let mut a = gate_spell(91750);
    a.start_recovery_time = 1500;
    a.start_recovery_category = 1;
    let mut b = gate_spell(91751);
    b.start_recovery_time = 1500;
    b.start_recovery_category = 2;
    stores.spells.spells.insert(a.id, a);
    stores.spells.spells.insert(b.id, b);
    let mut fix = setup_with_stores(stores, 55721);
    fix.map.now_ms = 0;
    t1kh_stage_caster(&mut fix, 91750);
    fix.map
        .player_mut(fix.p1)
        .expect("caster")
        .deferred
        .spells
        .push(SpellRow {
            spell: 91751,
            active: 1,
            disabled: 0,
        });
    let _ = fix.map.drain_events();
    let p1 = fix.p1;
    let first = fix.map.cast_spell(
        p1,
        91750,
        CastTarget::SelfCast,
        CastOptions {
            ..Default::default()
        },
    );
    assert_eq!(first, CastOutcome::Started, "first cast must arm the GCD");
    assert_eq!(
        fix.map.unit_base(p1).expect("base").gcd_until_ms,
        1400,
        "GCD armed to 1400 (1500 - 100 map-update subtraction, EXC-GCD-4)"
    );
    let second = fix.map.cast_spell(
        p1,
        91751,
        CastTarget::SelfCast,
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("557 GCD-2 different-category second => {second:?}");
    assert_eq!(
        second,
        CastOutcome::Started,
        "different StartRecoveryCategory is not gated (EXC-GCD-2 CLOSED); RED-before: Failed(60) via the single gcd_until_ms"
    );
}

/// 557 GCD-3 clamp: 1500-base global-category non-melee/ranged spell GCD
/// under haste. C++ oracle `Player::AddGCD` (`Player.cpp:21832-21851`):
/// spellmod, then haste-scale, then clamp to [1000, 1500] (category 133
/// = `SPELLCATEGORY_GLOBAL`, `SpellDefines.h:1153`; `dmg_class` 0 is
/// neither melee nor ranged). EXC-GCD-3 CLOSED (JEF-557 GCD-3);
/// EXC-GCD-4 CLOSED (JEF-558 GCD-4) rides on top: the clamped value
/// loses the 100 ms map-update tick (`Player.cpp:21856-21860`), so
/// haste-2.0 arms 1400 and haste-0.5 arms 900 (until 2900 at
/// now 2000). RED-before: haste ignored outright, unclamped 1500
/// (until 3500).
#[test]
fn probe_t1kh_557_gcd3_clamp() {
    let mut stores = trace_stores();
    let mut s = gate_spell(91753);
    s.start_recovery_time = 1500;
    s.start_recovery_category = 133;
    stores.spells.spells.insert(s.id, s);
    let mut fix = setup_with_stores(stores, 55731);
    fix.map.now_ms = 0;
    t1kh_stage_caster(&mut fix, 91753);
    let p1 = fix.p1;
    fix.map
        .unit_base_mut(p1)
        .expect("base")
        .values()
        .set_f32(offsets::UNIT_MOD_CAST_SPEED, 2.0);
    let slow = fix.map.cast_spell(
        p1,
        91753,
        CastTarget::SelfCast,
        CastOptions {
            ..Default::default()
        },
    );
    assert_eq!(slow, CastOutcome::Started, "slow-haste cast must start");
    assert_eq!(
        fix.map.unit_base(p1).expect("base").gcd_until_ms,
        1400,
        "haste 2.0 clamps 3000 -> 1500, minus 100 map-update tick"
    );
    fix.map.now_ms = 2000;
    fix.map
        .unit_base_mut(p1)
        .expect("base")
        .values()
        .set_f32(offsets::UNIT_MOD_CAST_SPEED, 0.5);
    let fast = fix.map.cast_spell(
        p1,
        91753,
        CastTarget::SelfCast,
        CastOptions {
            ..Default::default()
        },
    );
    assert_eq!(fast, CastOutcome::Started, "fast-haste cast must start");
    let gcd = fix.map.unit_base(p1).expect("base").gcd_until_ms;
    eprintln!("557 GCD-3 haste-0.5 gcd_until => {gcd}");
    assert_eq!(
        gcd, 2900,
        "haste 0.5 scales 1500 -> 750, clamped to 1000, minus 100 map-update tick (until 2900)"
    );
}

/// 557 GCD-4 re-arm subtraction: re-arm while a same-category GCD is
/// partially elapsed. C++ `SpellCaster::AddGCD` emplaces keyed by
/// category (`SpellCaster.cpp:2111-2116`): re-arming an ACTIVE
/// same-category GCD keeps the original (earlier) expiry. Rust
/// preserves likewise (the `cast.rs` map arm, EXC-GCD-2 CLOSED).
/// This probe attempts the real-path re-arm (cast, advance 500,
/// recast same category) and pins the gate-block plus preserved
/// expiry (1400: the 1500 arm minus the 100 ms map-update tick,
/// EXC-GCD-4). The overwrite path is UNREACHABLE on the clean
/// path: the cast gate blocks every same-category re-arm while
/// active; the un-gated CD-5 category route preserves an active
/// 133 expiry the same way (pinned by the CD-5 probe). NOT
/// REPRODUCED via public path; kept as the regression pin.
#[test]
fn probe_t1kh_557_gcd4_rearm_subtraction() {
    let mut stores = trace_stores();
    let mut a = gate_spell(91754);
    a.start_recovery_time = 1500;
    a.start_recovery_category = 1;
    stores.spells.spells.insert(a.id, a);
    let mut fix = setup_with_stores(stores, 55741);
    fix.map.now_ms = 0;
    t1kh_stage_caster(&mut fix, 91754);
    let p1 = fix.p1;
    let first = fix.map.cast_spell(
        p1,
        91754,
        CastTarget::SelfCast,
        CastOptions {
            ..Default::default()
        },
    );
    assert_eq!(first, CastOutcome::Started, "first cast must arm");
    fix.map.now_ms = 500;
    let second = fix.map.cast_spell(
        p1,
        91754,
        CastTarget::SelfCast,
        CastOptions {
            ..Default::default()
        },
    );
    let gcd = fix.map.unit_base(p1).expect("base").gcd_until_ms;
    eprintln!("557 GCD-4 same-category recast at 500 => {second:?}, gcd_until {gcd}");
    assert_eq!(
        second,
        CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_NOT_READY),
        "same-category recast while GCD active must fail 60 (now and post-fix)"
    );
    assert_eq!(
        gcd, 1400,
        "no re-arm happened (gate blocked): expiry preserved (1500 - 100 map-update tick)"
    );
}

/// 557 GCD-6 zero-base (CLOSED not-a-bug inside 557-GCD2): zero-time
/// spell with nonzero category records nothing on both sides.
/// C++ `SpellCaster::AddGCD` returns on `!gcdRecTime`
/// (`SpellCaster.cpp:2111-2115`) and `Player::AddGCD` returns on
/// `gcdDuration < 1` (`Player.cpp:21853-21854`) pre-record; Rust
/// (`cast.rs` arm gate `start_recovery_time > 0`) agrees. The filed
/// WANT (record until == now) was FALSE vs the oracle; this probe
/// pins agreement (stays 0). Disposition recorded on JEF-557 at
/// landing per parent ruling (retires GCD-6, subsumes GCD-3/4 as
/// legged duration lines).
#[test]
fn probe_t1kh_557_gcd6_zero_base() {
    let mut stores = trace_stores();
    let mut e = gate_spell(91755);
    e.start_recovery_time = 0;
    e.start_recovery_category = 5;
    stores.spells.spells.insert(e.id, e);
    let mut fix = setup_with_stores(stores, 55761);
    fix.map.now_ms = 100;
    t1kh_stage_caster(&mut fix, 91755);
    let p1 = fix.p1;
    let outcome = fix.map.cast_spell(
        p1,
        91755,
        CastTarget::SelfCast,
        CastOptions {
            ..Default::default()
        },
    );
    assert_eq!(outcome, CastOutcome::Started, "zero-base cast must start");
    let gcd = fix.map.unit_base(p1).expect("base").gcd_until_ms;
    eprintln!("557 GCD-6 zero-time nonzero-category gcd_until => {gcd}");
    assert_eq!(
        gcd, 0,
        "agreement pin (CLOSED not-a-bug): zero-time nonzero-category records nothing on both sides; RED-before filed WANT 100 was FALSE vs oracle"
    );
}

/// 558 CD-5 re-arm route: category-cooldown spell whose category entry
/// carries `SCF_COOLDOWN_IS_GLOBAL` (0x2, `SpellDefines.h:1235`,
/// verified first-hand). C++ `Player::AddCooldown` tail
/// (`Player.cpp:21974-21981`): `spellCategory && recTime` re-arms the
/// GCD with `recTime`. EXC-CD-5 CLOSED: Rust `add_cooldowns`
/// (`cooldown.rs`) arms the GLOBAL GCD the same way. Staging
/// isolates the re-arm (`start_recovery_time` 0, so no start GCD):
/// recovery 2000, category 351, catRec 3000. Category 351 is the
/// sole globally-flagged category in the 1.12.1 `SpellCategory.dbc`
/// (166 rows read first-hand; Shoot 1485/5019/19881 are all
/// zero-recovery, so the route is unreachable on real data and is
/// pinned synthetically here). Rust has no spell-category store;
/// the observed set is named at the arm (`cooldown.rs`).
/// `gcd_until_ms` == 2000. RED-before: 0 (no GCD touch in
/// `add_cooldowns`, verified first-hand over `cooldown.rs`).
#[test]
fn probe_t1kh_558_cd5_category_rearm() {
    // The flagged category (sole 1.12.1 carrier of
    // `SCF_COOLDOWN_IS_GLOBAL`); named so the key expression
    // below carries no decimal literal.
    const CD5_CATEGORY: u32 = 351;
    let mut stores = trace_stores();
    let mut f = gate_spell(91756);
    f.recovery_time = 2000;
    f.category = 351;
    f.category_recovery_time = 3000;
    stores.spells.spells.insert(f.id, f);
    let mut fix = setup_with_stores(stores, 55851);
    fix.map.now_ms = 0;
    t1kh_stage_caster(&mut fix, 91756);
    let p1 = fix.p1;
    let outcome = fix.map.cast_spell(
        p1,
        91756,
        CastTarget::SelfCast,
        CastOptions {
            ..Default::default()
        },
    );
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "category-cooldown cast must start"
    );
    assert_eq!(
        fix.map.cooldowns.get(&(p1, 91756)).map(|e| e.expiry_ms),
        Some(2000),
        "execution added the spell cooldown (staging pin)"
    );
    assert_eq!(
        fix.map
            .cooldowns
            .get(&(p1, CD5_CATEGORY | 0x8000_0000))
            .map(|e| e.expiry_ms),
        Some(3000),
        "execution added the category cooldown (staging pin)"
    );
    let gcd = fix.map.unit_base(p1).expect("base").gcd_until_ms;
    eprintln!("558 CD-5 category-cooldown cast gcd_until => {gcd}");
    assert_eq!(
        gcd, 2000,
        "EXC-CD-5 CLOSED: category cooldown re-arms GCD with recTime (no map-update subtraction on this path)"
    );
}

/// 558 CD-8 double-mod (execution): synthetic-only spell with BOTH
/// `recovery_time` and `category_recovery_time` nonzero (no real spell
/// rows carry both; named honestly as synthetic-only). C++
/// (`Player.cpp:21929-21937`, "blizzlike code for choosing"): the
/// `SPELLMOD_COOLDOWN` mod applies to `recTime`, ELSE to the category
/// time — exactly one. Rust `add_cooldowns` (`cooldown.rs:334-368`)
/// mods BOTH. Staging: G (rec 7000 / cat 9 / catRec 8000, rogue family
/// 8 mask 1) plus a persistent flat -1000 `COOLDOWN` holder from source
/// M (family 8, affect mask 1). WANT: spell-key 6000, category-key raw
/// 8000. NOW (RED): 6000/7000, both modded (verified live on the
/// pre-fix tree: spell-key `Some(6000)`, category-key `Some(7000)`).
#[test]
fn probe_t1kh_558_cd8_double_mod() {
    let mut stores = trace_stores();
    let mut g = gate_spell(91757);
    g.recovery_time = 7000;
    g.category = 9;
    g.category_recovery_time = 8000;
    g.spell_family_name = 8;
    g.spell_family_flags = 1;
    stores.spells.spells.insert(g.id, g);
    let mut m = gate_spell(91758);
    m.spell_family_name = 8;
    m.effects[0].item_type = 1;
    stores.spells.spells.insert(m.id, m);
    let mut fix = setup_with_stores(stores, 55881);
    fix.map.now_ms = 0;
    t1kh_stage_caster(&mut fix, 91757);
    let p1 = fix.p1;
    let mut holder = AuraHolder::new(91758, p1, 60, -1, true, false);
    holder.effects[0] = Some(AuraEffectState {
        aura_type: aura_type::ADD_FLAT_MODIFIER,
        amount: -1000,
        base_points: 0,
        period_ms: 0,
        periodic_timer: 0,
        periodic_ticks: 0,
        misc_value: spellmod::COOLDOWN as i32,
        mod_charges: 0,
    });
    fix.map.unit_base_mut(p1).expect("base").auras.push(holder);
    let outcome = fix.map.cast_spell(
        p1,
        91757,
        CastTarget::SelfCast,
        CastOptions {
            ..Default::default()
        },
    );
    assert_eq!(outcome, CastOutcome::Started, "double-mod cast must start");
    let spell_cd = fix.map.cooldowns.get(&(p1, 91757)).map(|e| e.expiry_ms);
    let cat_cd = fix
        .map
        .cooldowns
        .get(&(p1, 9 | 0x8000_0000))
        .map(|e| e.expiry_ms);
    eprintln!("558 CD-8 exec spell-key => {spell_cd:?}, category-key => {cat_cd:?}");
    assert_eq!(spell_cd, Some(6000), "spell recovery takes the mod");
    assert_eq!(
        cat_cd,
        Some(8000),
        "WANT post-fix: category recovery stays raw (exactly-one rule); NOW (RED): modded too"
    );
}

/// 558 CD-8 fade path (adjacent double-mod finding):
/// `start_event_cooldown` (`cooldown.rs:490-514`) mods BOTH the spell
/// and the category recovery on aura fade; C++ applies the mod to
/// exactly one (same "blizzlike choosing" rule). Staging: H
/// (`COOLDOWN_ON_EVENT` `0x0200_0000`, rec 7000 / cat 9 / catRec 8000,
/// family 8 mask 1) cast at 0 lays the permanent hold; a persistent
/// flat -1000 `COOLDOWN` holder plus a fabricated H aura (standing in
/// for the event aura the real cast would apply) are installed, then
/// `remove_aura_at` drives the `aura.rs:3935` conversion. WANT:
/// spell-key 6000, category-key raw 8000. NOW (RED): both modded
/// (6000 / 7000).
#[test]
fn probe_t1kh_558_cd8_fade_double_mod() {
    let mut stores = trace_stores();
    let mut h = gate_spell(91759);
    h.attributes = 0x0200_0000;
    h.recovery_time = 7000;
    h.category = 9;
    h.category_recovery_time = 8000;
    h.spell_family_name = 8;
    h.spell_family_flags = 1;
    stores.spells.spells.insert(h.id, h);
    let mut m = gate_spell(91758);
    m.spell_family_name = 8;
    m.effects[0].item_type = 1;
    stores.spells.spells.insert(m.id, m);
    let mut fix = setup_with_stores(stores, 55882);
    fix.map.now_ms = 0;
    t1kh_stage_caster(&mut fix, 91759);
    let p1 = fix.p1;
    let outcome = fix.map.cast_spell(
        p1,
        91759,
        CastTarget::SelfCast,
        CastOptions {
            ..Default::default()
        },
    );
    assert_eq!(outcome, CastOutcome::Started, "on-event cast must start");
    assert!(
        fix.map
            .cooldowns
            .get(&(p1, 91759))
            .is_some_and(|e| e.permanent),
        "permanent hold laid (staging pin)"
    );
    let mut mods = AuraHolder::new(91758, p1, 60, -1, true, false);
    mods.effects[0] = Some(AuraEffectState {
        aura_type: aura_type::ADD_FLAT_MODIFIER,
        amount: -1000,
        base_points: 0,
        period_ms: 0,
        periodic_timer: 0,
        periodic_ticks: 0,
        misc_value: spellmod::COOLDOWN as i32,
        mod_charges: 0,
    });
    let mut event_aura = AuraHolder::new(91759, p1, 60, -1, true, false);
    event_aura.effects[0] = Some(AuraEffectState {
        aura_type: aura_type::MOD_STEALTH,
        amount: 1,
        base_points: 0,
        period_ms: 0,
        periodic_timer: 0,
        periodic_ticks: 0,
        misc_value: 0,
        mod_charges: 0,
    });
    fix.map.unit_base_mut(p1).expect("base").auras.push(mods);
    fix.map
        .unit_base_mut(p1)
        .expect("base")
        .auras
        .push(event_aura);
    fix.map.remove_aura_at(p1, 1);
    let spell_cd = fix
        .map
        .cooldowns
        .get(&(p1, 91759))
        .map(|e| (e.expiry_ms, e.permanent));
    let cat_cd = fix
        .map
        .cooldowns
        .get(&(p1, 9 | 0x8000_0000))
        .map(|e| e.expiry_ms);
    eprintln!("558 CD-8 fade spell-key => {spell_cd:?}, category-key => {cat_cd:?}");
    assert_eq!(
        spell_cd,
        Some((6000, false)),
        "fade converts the hold to a modded timed spell cooldown"
    );
    assert_eq!(
        cat_cd,
        Some(8000),
        "WANT post-fix: fade category recovery stays raw (exactly-one rule); NOW (RED): modded too"
    );
}

/// 558 CD-10 ranged arm: `USES_RANGED_SLOT` spell. C++
/// `Player::AddCooldown` (`Player.cpp:21929-21931`): without
/// `EX2_DO_NOT_RESET_COMBAT_TIMERS`, `recTime +=
/// UNIT_FIELD_RANGEDATTACKTIME`. EXC-CD-10 CLOSED: Rust `add_cooldowns`
/// (`cooldown.rs`) adds the ranged time the same way. Staging: R
/// (recovery 1000, attributes 0x2), ranged attack time 2000. WANT:
/// spell-key expiry 3000. Was RED pre-fix (1000, no ranged addition).
#[test]
fn probe_t1kh_558_cd10_ranged_arm() {
    let mut stores = trace_stores();
    let mut r = gate_spell(91755);
    r.recovery_time = 1000;
    r.attributes = 0x0000_0002;
    stores.spells.spells.insert(r.id, r);
    let mut fix = setup_with_stores(stores, 55811);
    fix.map.now_ms = 0;
    t1kh_stage_caster(&mut fix, 91755);
    let p1 = fix.p1;
    fix.map
        .unit_base_mut(p1)
        .expect("base")
        .values()
        .set_f32(offsets::UNIT_FIELD_RANGEDATTACKTIME, 2000.0);
    let outcome = fix.map.cast_spell(
        p1,
        91755,
        CastTarget::SelfCast,
        CastOptions {
            ..Default::default()
        },
    );
    assert_eq!(outcome, CastOutcome::Started, "ranged-slot cast must start");
    let spell_cd = fix.map.cooldowns.get(&(p1, 91755)).map(|e| e.expiry_ms);
    eprintln!("558 CD-10 ranged-slot spell-key => {spell_cd:?}");
    assert_eq!(
        spell_cd,
        Some(3000),
        "EXC-CD-10 CLOSED: recovery + RANGEDATTACKTIME"
    );
}

/// 558 CD-5 item tail: item-path category re-arm. C++
/// `Player::AddCooldown` is ONE function (`Player.cpp:21871-21984`):
/// the `spellCategory && recTime` GCD tail (`:21974-21981`) runs for
/// item casts too (the `pickCooldowns` lambda only swaps the
/// durations). EXC-CD-5 CLOSED for the plain path only in the CD-5
/// landing; the item path never armed the GCD (named residual).
/// EXC-CD-5 item tail LANDS in the CD-10 commit: Rust
/// `add_cooldowns_item` (`cooldown.rs`) emplaces the GLOBAL GCD the
/// same way, over the PICKED durations. Staging mirrors the plain
/// CD-5 probe through the item path (category 351, recovery 2000,
/// matching item row): WANT `gcd_until_ms` 2000. Was RED pre-fix
/// (0, no item-path tail).
#[test]
fn probe_t1kh_558_cd5_item_tail_rearm() {
    // The flagged category (sole 1.12.1 carrier of
    // `SCF_COOLDOWN_IS_GLOBAL`); named so the key expression
    // below carries no decimal literal.
    const CD5_CATEGORY: u32 = 351;
    let mut stores = trace_stores();
    let mut f = gate_spell(91757);
    f.recovery_time = 2000;
    f.category = 351;
    f.category_recovery_time = 3000;
    let spell = f.clone();
    stores.spells.spells.insert(f.id, f);
    let mut spells = [ItemSpell::default(); MAX_ITEM_PROTO_SPELLS];
    spells[0] = ItemSpell {
        spell_id: 91757,
        cooldown: 2000,
        category: 351,
        category_cooldown: 3000,
        ..Default::default()
    };
    stores.item_prototypes.insert_for_tests(ItemPrototype {
        item_id: 91803,
        spells,
        ..Default::default()
    });
    let mut fix = setup_with_stores(stores, 55852);
    fix.map.now_ms = 0;
    let p1 = fix.p1;
    fix.map.add_cooldowns_item(
        p1,
        &spell,
        CastItemCtx {
            item_guid: 6003,
            item_entry: 91803,
        },
        &mut Vec::new(),
    );
    assert_eq!(
        fix.map.cooldowns.get(&(p1, 91757)).map(|e| e.expiry_ms),
        Some(2000),
        "item path records the spell cooldown (staging pin)"
    );
    assert_eq!(
        fix.map
            .cooldowns
            .get(&(p1, CD5_CATEGORY | 0x8000_0000))
            .map(|e| e.expiry_ms),
        Some(3000),
        "item path records the category cooldown (staging pin)"
    );
    let gcd = fix.map.unit_base(p1).expect("base").gcd_until_ms;
    eprintln!("558 CD-5 item-tail gcd_until => {gcd}");
    assert_eq!(
        gcd, 2000,
        "EXC-CD-5 item tail LANDS: flagged item-category cooldown re-arms GCD with recTime"
    );
}

/// 561 swing reset, mainhand: in-combat weapon equip. C++
/// (`Player.cpp:7086-7091`): equipping MAINHAND calls
/// `SetAttackTime` (`BASE_ATTACK`, `proto->Delay`,
/// `RESET_ATTACK_TIME=true` in combat). Rust resets the countdown
/// the same way (`apply_weapon_swap_reset`, `inventory.rs`).
/// Staging: combat mage, 2H sword (forced slot 15), mid-swing timer
/// 1500. WANT: timer == Delay (2000). Was RED pre-fix (1500,
/// untouched).
#[test]
fn probe_t1kh_561_swing_reset_mainhand() {
    use crate::inventory::{BAG_MAIN, INVENTORY_SLOT_ITEM_START, InvPos, SLOT_MAIN_HAND};
    let mut stores = trace_stores();
    stores
        .item_prototypes
        .insert_for_tests(t1kh_weapon(91780, 8, 17, 2000));
    let mut fix = setup_with_stores(stores, 56111);
    t1kh_stage_combat(&mut fix);
    let p1 = fix.p1;
    set_class(&mut fix, p1, 8);
    t1kh_skill(&mut fix, 55);
    fix.map
        .player_mut(p1)
        .expect("caster")
        .deferred
        .inventory
        .push(t1kh_bag_row(7151, 91780, INVENTORY_SLOT_ITEM_START));
    fix.map.unit_base_mut(p1).expect("base").attack_timers[0] = 1500;
    let _ = fix.map.drain_events();
    fix.map
        .auto_equip_item(p1, InvPos::new(BAG_MAIN, INVENTORY_SLOT_ITEM_START));
    assert_eq!(
        t1kh_slot_occupant(&fix, SLOT_MAIN_HAND),
        Some(7151),
        "weapon landed in mainhand (staging pin)"
    );
    let timer = fix.map.unit_base(p1).expect("base").attack_timers[0];
    eprintln!("561 swing mainhand timer => {timer}");
    assert_eq!(
        timer, 2000,
        "mainhand swing reset to Delay on in-combat swap (was RED pre-fix: untouched)"
    );
}

/// 561 swing reset, offhand: same oracle arm for the OFFHAND slot.
/// Staging: combat, dual-wield enabled, offhand-only 1H sword
/// (inventory type 22 forces slot 16), off-hand timer 1200. WANT:
/// timer == Delay (1500). Was RED pre-fix (1200, untouched).
/// Ranged is unstageable (documented JEF-561 residual):
/// Rust models only two swing timers (`unit.rs:438` `[u32; 2]`
/// base/off); there is no ranged swing countdown to reset.
#[test]
fn probe_t1kh_561_swing_reset_offhand() {
    use crate::inventory::{BAG_MAIN, INVENTORY_SLOT_ITEM_START, InvPos, SLOT_OFF_HAND};
    let mut stores = trace_stores();
    stores
        .item_prototypes
        .insert_for_tests(t1kh_weapon(91781, 7, 22, 1500));
    let mut fix = setup_with_stores(stores, 56112);
    t1kh_stage_combat(&mut fix);
    let p1 = fix.p1;
    set_class(&mut fix, p1, 8);
    t1kh_skill(&mut fix, 43);
    fix.map.player_mut(p1).expect("caster").can_dual_wield = true;
    fix.map
        .player_mut(p1)
        .expect("caster")
        .deferred
        .inventory
        .push(t1kh_bag_row(7152, 91781, INVENTORY_SLOT_ITEM_START));
    fix.map.unit_base_mut(p1).expect("base").attack_timers[1] = 1200;
    let _ = fix.map.drain_events();
    fix.map
        .auto_equip_item(p1, InvPos::new(BAG_MAIN, INVENTORY_SLOT_ITEM_START));
    assert_eq!(
        t1kh_slot_occupant(&fix, SLOT_OFF_HAND),
        Some(7152),
        "weapon landed in offhand (staging pin)"
    );
    let timer = fix.map.unit_base(p1).expect("base").attack_timers[1];
    eprintln!("561 swing offhand timer => {timer}");
    assert_eq!(
        timer, 1500,
        "offhand swing reset to Delay on in-combat swap (was RED pre-fix: untouched)"
    );
}

/// 562 weapon-change throttle: in-combat weapon-class equip while the
/// throttle should run. C++ `CanEquipItem` (`Player.cpp:9658`):
/// `IsInCombat() && Class == WEAPON && m_weaponChangeTimer != 0`
/// refuses with `EQUIP_ERR_CANT_DO_RIGHT_NOW`; the timer starts on
/// every in-combat weapon swap (`Player.cpp:10286-10307`). Rust has no
/// `m_weaponChangeTimer` gate (`inventory.rs:906-908` refuses only
/// non-weapon classes, a different arm that must keep passing — pinned
/// by the control probe below). Staging: combat, two 2H swords; first
/// swap starts the would-be throttle, second swap must refuse. WANT:
/// second swap refused, W1 still equipped. NOW (RED): allowed.
/// JEF-562 LANDED: banked `#[ignore]` removed in the fix commit;
/// the throttle arm below now holds and this probe runs green.
#[test]
fn probe_t1kh_562_throttle() {
    use crate::inventory::{BAG_MAIN, INVENTORY_SLOT_ITEM_START, InvPos, SLOT_MAIN_HAND};
    let mut stores = trace_stores();
    stores
        .item_prototypes
        .insert_for_tests(t1kh_weapon(91780, 8, 17, 2000));
    stores
        .item_prototypes
        .insert_for_tests(t1kh_weapon(91782, 8, 17, 2200));
    let mut fix = setup_with_stores(stores, 56211);
    t1kh_stage_combat(&mut fix);
    let p1 = fix.p1;
    set_class(&mut fix, p1, 8);
    t1kh_skill(&mut fix, 55);
    fix.map
        .player_mut(p1)
        .expect("caster")
        .deferred
        .inventory
        .push(t1kh_bag_row(7153, 91780, INVENTORY_SLOT_ITEM_START));
    fix.map
        .player_mut(p1)
        .expect("caster")
        .deferred
        .inventory
        .push(t1kh_bag_row(7154, 91782, INVENTORY_SLOT_ITEM_START + 1));
    let _ = fix.map.drain_events();
    fix.map
        .auto_equip_item(p1, InvPos::new(BAG_MAIN, INVENTORY_SLOT_ITEM_START));
    assert_eq!(
        t1kh_slot_occupant(&fix, SLOT_MAIN_HAND),
        Some(7153),
        "first in-combat swap lands (staging pin: throttle starts here post-fix)"
    );
    fix.map
        .auto_equip_item(p1, InvPos::new(BAG_MAIN, INVENTORY_SLOT_ITEM_START + 1));
    let failures: Vec<u8> = fix
        .map
        .drain_events()
        .into_iter()
        .filter_map(|e| match e {
            crate::map::MapEvent::Packet { packet, .. } => (packet.opcode()
                == op::SMSG_INVENTORY_CHANGE_FAILURE)
                .then(|| packet.body().first().copied().unwrap_or(255)),
            _ => None,
        })
        .collect();
    eprintln!("562 throttle failures after second swap => {failures:?}");
    let occupant = t1kh_slot_occupant(&fix, SLOT_MAIN_HAND);
    eprintln!("562 throttle second-swap occupant => {occupant:?}");
    assert_eq!(
        occupant,
        Some(7153),
        "WANT post-fix: second in-combat weapon swap refused (CANT_DO_RIGHT_NOW), W1 stays; NOW (RED): allowed"
    );
}

/// 562 control (kept passing): the non-weapon in-combat refusal
/// (`inventory.rs:906-908`) is a different arm from the missing weapon
/// throttle. Chest (class 4, subclass 0, inventory type 5 -> slot 4,
/// no proficiency skill) equips fine out of combat (staging validity)
/// and is refused in combat (control, passes now and post-fix).
#[test]
fn probe_t1kh_562_control_nonweapon() {
    use crate::inventory::{BAG_MAIN, INVENTORY_SLOT_ITEM_START, InvPos};
    let gear = |seed: u64, combat: bool| {
        let mut stores = trace_stores();
        stores.item_prototypes.insert_for_tests(ItemPrototype {
            item_id: 91783,
            class: 4,
            subclass: 0,
            inventory_type: 5,
            allowable_class: 0xffff_ffff,
            allowable_race: 0xffff_ffff,
            ..Default::default()
        });
        let mut fix = setup_with_stores(stores, seed);
        if combat {
            t1kh_stage_combat(&mut fix);
        } else {
            let p0 = fix.p1;
            set_unit_life(&mut fix.map, p0, true, 60, 100, 100, 0, false).expect("caster life");
        }
        let p1 = fix.p1;
        set_class(&mut fix, p1, 8);
        fix.map
            .player_mut(p1)
            .expect("caster")
            .deferred
            .inventory
            .push(t1kh_bag_row(7155, 91783, INVENTORY_SLOT_ITEM_START));
        let _ = fix.map.drain_events();
        fix.map
            .auto_equip_item(p1, InvPos::new(BAG_MAIN, INVENTORY_SLOT_ITEM_START));
        fix
    };
    let calm = gear(56212, false);
    assert_eq!(
        t1kh_slot_occupant(&calm, 4),
        Some(7155),
        "armor equips out of combat (staging validity)"
    );
    let hot = gear(56213, true);
    let occupant = t1kh_slot_occupant(&hot, 4);
    eprintln!("562 control in-combat armor occupant => {occupant:?}");
    assert!(
        occupant != Some(7155),
        "non-weapon in-combat equip stays refused (control, passes now and post-fix)"
    );
}

// ===== JEF-472 edge-send legs (fixer-owned hunk). Each stages the
// smallest repeatable path through the real product code and asserts
// the exact wire bytes of one missing send (opcode + recipient +
// body), so each is RED pre-fix (no such packet queued). The T1-banked
// `probe_tmr_472_eventstart` (309 on a fresh cast) was dropped at
// landing: oracle-false expectation (no entry → no send,
// `Player.cpp:21903-21915`); replace-path 309 is covered by the
// recast/fade legs below.
// =====

/// JEF-472 helper: drain only the cooldown-edge packets (309/308/176),
/// keeping `(opcode, recipient, body)` for wire-byte asserts.
fn cooldown_edge_packets(fix: &mut Fixture) -> Vec<(u16, ObjectGuid, Vec<u8>)> {
    let mut out = Vec::new();
    for event in fix.map.drain_events() {
        if let crate::map::MapEvent::Packet { to, packet } = event {
            let opcode = packet.opcode();
            if opcode == op::SMSG_COOLDOWN_EVENT
                || opcode == op::SMSG_SPELL_COOLDOWN
                || opcode == op::SMSG_ITEM_COOLDOWN
            {
                out.push((opcode, to, packet.body().to_vec()));
            }
        }
    }
    out
}

/// JEF-472 309 edge, plain replace path: recasting after expiry erases
/// the expired entry and re-adds (`Player.cpp:21899-21915` erase +
/// `haveToSendEvent`), so the re-add emits `SMSG_COOLDOWN_EVENT`
/// (`:21949-21971`). Staging: live 91059 (rec 8000) non-triggered cast
/// at 0, `now` past expiry, cast again. WANT post-fix: one spell-309
/// `[91059 LE][p1 guid LE]` to p1. NOW (RED): nothing queued.
#[test]
fn probe_t1kh_472_recast_309() {
    let mut fix = setup(47211);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91059);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let first = fix
        .map
        .cast_spell(p1, 91059, CastTarget::Unit(p2), CastOptions::default());
    assert_eq!(
        first,
        CastOutcome::Started,
        "first cast plants the 8000 entry (staging pin)"
    );
    fix.map.now_ms = 8001;
    let _ = fix.map.drain_events();
    let second = fix
        .map
        .cast_spell(p1, 91059, CastTarget::Unit(p2), CastOptions::default());
    assert_eq!(
        second,
        CastOutcome::Started,
        "recast past expiry must start (staging pin)"
    );
    let edges = cooldown_edge_packets(&mut fix);
    eprintln!("472 recast edges => {edges:02x?}");
    let mut want = 91059u32.to_le_bytes().to_vec();
    want.extend_from_slice(&p1.raw().to_le_bytes());
    assert_eq!(
        edges,
        vec![(op::SMSG_COOLDOWN_EVENT, p1, want)],
        "WANT post-fix: recast-after-expiry queues one spell-309; NOW (RED): nothing queued"
    );
}

/// JEF-472 309 edge, fade conversion path: the aura-fade re-add
/// (`SpellAuras.cpp:6752-6758` via `Player::AddCooldown`) replaces the
/// permanent on-event hold, so it emits `SMSG_COOLDOWN_EVENT`
/// (`Player.cpp:21949-21971`). Staging: custom on-event 91944 (91059
/// clone + `COOLDOWN_ON_EVENT`) cast at 0 plants the permanent hold,
/// then the real removal funnel (`remove_aura_at` over a fabricated
/// holder) converts it. WANT post-fix: one spell-309 `[91944 LE][p1
/// guid LE]` to p1 (category 0, so no holder-309 arm). NOW (RED):
/// nothing queued.
#[test]
fn probe_t1kh_472_fade_309() {
    let mut stores = trace_stores();
    let mut row = stores.spells.spells[&91059].clone();
    row.id = 91944;
    // `SPELL_ATTR_COOLDOWN_ON_EVENT` (cooldown_trace_tests.rs:130).
    row.attributes |= 0x0200_0000;
    stores.spells.spells.insert(row.id, row);
    let mut fix = setup_with_stores(stores, 47212);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91944);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix
        .map
        .cast_spell(p1, 91944, CastTarget::Unit(p2), CastOptions::default());
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "on-event cast plants the permanent hold (staging pin)"
    );
    let entry = fix.stores.spells.get(91944).cloned().expect("91944 row");
    assert!(
        fix.map.has_cooldown(p1, &entry, None),
        "permanent hold must read active (staging pin)"
    );
    let idx = fix.map.unit_base(p1).map_or(usize::MAX, |u| u.auras.len());
    let holder = AuraHolder::new(91944, p1, 60, -1, true, false);
    fix.map
        .unit_base_mut(p1)
        .expect("caster base")
        .auras
        .push(holder);
    let _ = fix.map.drain_events();
    fix.map.remove_aura_at(p1, idx);
    let edges = cooldown_edge_packets(&mut fix);
    eprintln!("472 fade edges => {edges:02x?}");
    let mut want = 91944u32.to_le_bytes().to_vec();
    want.extend_from_slice(&p1.raw().to_le_bytes());
    assert_eq!(
        edges,
        vec![(op::SMSG_COOLDOWN_EVENT, p1, want)],
        "WANT post-fix: fade conversion queues one spell-309; NOW (RED): nothing queued"
    );
}

/// JEF-472 176 edge: equipping an on-use item seeds the 30 s lockout
/// AND sends `SMSG_ITEM_COOLDOWN` (`Player.cpp:19024-19050`, send at
/// `:19045-19048`, unconditional after the per-row add). Staging:
/// out-of-combat trinket equip (keeps the 308 switch arm and the 561
/// swing reset out of the picture) with one on-use 91059 row. WANT
/// post-fix: one 176 `[item guid LE][91059 LE]` to p1 alongside the
/// live 30 s entry. NOW (RED): lockout seeds, nothing queued.
#[test]
fn probe_t1kh_472_equip_176() {
    use crate::inventory::{BAG_MAIN, INVENTORY_SLOT_ITEM_START, InvPos};
    let mut stores = trace_stores();
    let mut spells = [ItemSpell::default(); MAX_ITEM_PROTO_SPELLS];
    spells[0] = ItemSpell {
        spell_id: 91059,
        trigger: 0,
        ..Default::default()
    };
    stores.item_prototypes.insert_for_tests(ItemPrototype {
        item_id: 91783,
        class: 4,
        subclass: 0,
        inventory_type: 12,
        allowable_class: 0xffff_ffff,
        allowable_race: 0xffff_ffff,
        stackable: 1,
        flags: 0,
        spells,
        ..Default::default()
    });
    let mut fix = setup_with_stores(stores, 47213);
    let p1 = fix.p1;
    fix.map.now_ms = 0;
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_class(&mut fix, p1, 8);
    fix.map
        .player_mut(p1)
        .expect("caster")
        .deferred
        .inventory
        .push(t1kh_bag_row(7161, 91783, INVENTORY_SLOT_ITEM_START));
    let _ = fix.map.drain_events();
    fix.map
        .auto_equip_item(p1, InvPos::new(BAG_MAIN, INVENTORY_SLOT_ITEM_START));
    let entry = fix.stores.spells.get(91059).cloned().expect("91059 row");
    assert!(
        fix.map.has_cooldown(p1, &entry, None),
        "equip must seed the 30 s lockout (staging pin)"
    );
    let edges = cooldown_edge_packets(&mut fix);
    eprintln!("472 equip edges => {edges:02x?}");
    let mut want = gat16_item_guid(7161).raw().to_le_bytes().to_vec();
    want.extend_from_slice(&91059u32.to_le_bytes());
    assert_eq!(
        edges,
        vec![(op::SMSG_ITEM_COOLDOWN, p1, want)],
        "WANT post-fix: on-use equip queues one 176; NOW (RED): nothing queued"
    );
}

/// JEF-472 308 edge, weapon-switch path: the in-combat swap restarts
/// the throttle (`apply_weapon_throttle`, `Player.cpp:10286-10307`)
/// and the oracle arms the switch spell's GCD with the client flag
/// (`AddGCD(*spellProto, 0, true)`, `:10307`), whose send half is
/// `SendSpellCooldown(spell, 0, player)` (`Player.cpp:20743-20750`).
/// The GCD arm itself stays a named residual (no first-hand category
/// in-tree); this leg pins only the send. Staging: combat mage, 2H
/// sword, timer clear (mirrors the 561 mainhand leg). WANT post-fix:
/// timer 1500 + one 308 `[p1 guid LE][6119 LE][0]` to p1. NOW (RED):
/// timer restarts, nothing queued.
#[test]
fn probe_t1kh_472_switch_308() {
    use crate::inventory::{BAG_MAIN, INVENTORY_SLOT_ITEM_START, InvPos, SLOT_MAIN_HAND};
    let mut stores = trace_stores();
    stores
        .item_prototypes
        .insert_for_tests(t1kh_weapon(91784, 8, 17, 2000));
    let mut fix = setup_with_stores(stores, 47214);
    t1kh_stage_combat(&mut fix);
    let p1 = fix.p1;
    set_class(&mut fix, p1, 8);
    t1kh_skill(&mut fix, 55);
    fix.map
        .player_mut(p1)
        .expect("caster")
        .deferred
        .inventory
        .push(t1kh_bag_row(7162, 91784, INVENTORY_SLOT_ITEM_START));
    let _ = fix.map.drain_events();
    fix.map
        .auto_equip_item(p1, InvPos::new(BAG_MAIN, INVENTORY_SLOT_ITEM_START));
    assert_eq!(
        t1kh_slot_occupant(&fix, SLOT_MAIN_HAND),
        Some(7162),
        "weapon landed in mainhand (staging pin)"
    );
    assert_eq!(
        fix.map
            .players
            .get(&p1)
            .expect("player")
            .player
            .weapon_change_timer_ms,
        1500,
        "throttle restarts on in-combat swap (staging pin)"
    );
    let edges = cooldown_edge_packets(&mut fix);
    eprintln!("472 switch edges => {edges:02x?}");
    let mut want = p1.raw().to_le_bytes().to_vec();
    want.extend_from_slice(&6119u32.to_le_bytes());
    want.extend_from_slice(&0u32.to_le_bytes());
    assert_eq!(
        edges,
        vec![(op::SMSG_SPELL_COOLDOWN, p1, want)],
        "WANT post-fix: weapon swap queues one switch-308; NOW (RED): nothing queued"
    );
}

/// JEF-472 308 edge, mind-control path: a player-charmed non-pet
/// creature casting an instant zero-recovery spell takes the forced
/// 10 s cooldown AND the 308 to its charmer (`Creature::AddCooldown`,
/// `Creature.cpp:3147-3154`, target = the creature). Normal creature
/// cooldowns stay silent. Staging: CHARMEDBY = p1 on hum (not a pet),
/// direct production-path `add_cooldowns` with zero-recovery 91017.
/// WANT post-fix: live 10 s entry on hum + one 308 `[hum guid
/// LE][91017 LE][10000]` to p1. NOW (RED): no entry, nothing queued.
#[test]
fn probe_t1kh_472_charm_308() {
    let mut fix = setup(47215);
    let p1 = fix.p1;
    let hum = fix.hum;
    fix.map.now_ms = 0;
    assert!(!fix.map.is_pet(hum), "hum is not a pet (staging pin)");
    fix.map
        .unit_base_mut(hum)
        .expect("creature base")
        .values()
        .set_guid(offsets::UNIT_FIELD_CHARMEDBY, p1);
    let entry = fix.stores.spells.get(91017).cloned().expect("91017 row");
    let _ = fix.map.drain_events();
    fix.map.add_cooldowns(hum, &entry, &mut Vec::new(), None);
    let live = fix.map.has_cooldown(hum, &entry, None);
    eprintln!("472 charm store-live => {live}");
    assert!(
        live,
        "WANT post-fix: charm arm seeds the forced 10 s entry; NOW (RED): no entry"
    );
    let edges = cooldown_edge_packets(&mut fix);
    eprintln!("472 charm edges => {edges:02x?}");
    let mut want = hum.raw().to_le_bytes().to_vec();
    want.extend_from_slice(&91017u32.to_le_bytes());
    want.extend_from_slice(&10_000u32.to_le_bytes());
    assert_eq!(
        edges,
        vec![(op::SMSG_SPELL_COOLDOWN, p1, want)],
        "WANT post-fix: charmed instant queues one charm-308 to the charmer; NOW (RED): nothing queued"
    );
}

/// JEF-473: a slotted TRIGGERED cast survives movement-flagged motion.
/// Staging: fabricated triggered slot + flagged motion (`MASK_MOVING`
/// via `apply_movement`). WANT: the slot survives. NOW (RED):
/// cancelled.
#[test]
fn probe_tmr_473_triggered_motion() {
    let mut fix = setup(47301);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    let mut cast = fabricated_cast(91001, p1);
    cast.triggered = true;
    fix.map.casts.insert(p1, cast);
    // Flagged-motion path (not teleport: `relocate_unit` never
    // touches the cast slot, so it cannot discriminate the
    // any-cancel gate in `apply_movement_impl`).
    let mut info = fix
        .map
        .unit_base(p1)
        .expect("caster base")
        .world
        .movement_info;
    info.flags
        .add(mangos_movement::movement_info::MovementFlags::FORWARD);
    info.pos = mangos_movement::movement_info::Position::new(1.0, 0.0, 10.0, orient(false));
    let respawns = mangos_world_data::spawn_support::RespawnTimes::default();
    fix.map
        .apply_movement(p1, op::MSG_MOVE_START_FORWARD, info, &respawns);
    let survives = fix.map.casts.contains_key(&p1);
    eprintln!("473 triggered slot survives motion => {survives}");
    assert!(
        survives,
        "WANT post-fix: slotted TRIGGERED cast survives movement-flagged motion; NOW (RED): cancelled"
    );
}

/// JEF-476: killing the caster mid-PREPARING-cast clears the slot +
/// resets GCD, and a triggered corpse cast does not execute. Staging:
/// fabricated slot + armed GCD, then caster death. WANT: slot gone,
/// `gcd_until_ms` reset, triggered cast at the corpse not started.
/// NOW (RED): slot persists / GCD stays armed / corpse cast executes.
#[test]
fn probe_tmr_476_kill_preparing() {
    let mut fix = setup(47601);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91061);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    // Faithful GCD-arming: 91061 carries a real GCD base
    // (`start_recovery_time` 1500, category 1), armed in both
    // the per-category map and the legacy scalar the way
    // `cast_spell` arms them at start.
    fix.map.casts.insert(p1, fabricated_cast(91061, p1));
    let base = fix.map.unit_base_mut(p1).expect("base");
    base.gcd_map.insert(1, 1500);
    base.gcd_until_ms = 1500;
    // Kill through the real kill path (the bug: the kill path
    // left the PREPARING slot + armed GCD behind).
    fix.map.kill_unit(p1, Some(p2));
    fix.map.tick(100, 100, 0);
    let slot_gone = !fix.map.casts.contains_key(&p1);
    let gcd = fix.map.unit_base(p1).map_or(9999, |u| u.gcd_until_ms);
    eprintln!("476 post-kill slot_gone => {slot_gone}, gcd => {gcd}");
    assert!(
        slot_gone,
        "WANT post-fix: kill clears the PREPARING slot; NOW (RED): persists"
    );
    assert_eq!(
        gcd, 0,
        "WANT post-fix: kill resets GCD; NOW (RED): stays armed"
    );
    // Unit-targeted shape: bare 91001 carries no effects, so it
    // routes caster-mode and can never discriminate the alive
    // gate; 91004 (explicit `UNIT_ENEMY` effect) does.
    let outcome = fix.map.cast_spell(
        p2,
        91004,
        CastTarget::Unit(p1),
        CastOptions {
            triggered: true,
            ..Default::default()
        },
    );
    eprintln!("476 triggered corpse cast => {outcome:?}");
    assert_ne!(
        outcome,
        CastOutcome::Started,
        "WANT post-fix: triggered corpse cast does not execute; NOW (RED): executes"
    );
}

/// JEF-477: spellmod charges survive until the take site, and cancel
/// restores charges. Staging: family-8 cast-time target 91957 (3s) +
/// family-8 `ADD_FLAT_MODIFIER`/`COOLDOWN` source 91758 (mask 1) with
/// 2 charges; non-triggered cast (take site not reached at start).
/// WANT: charges still 2 after cast start and no lingering -1
/// zombies. NOW (RED): dropped at cast start, -1 zombies linger.
#[test]
fn probe_tmr_477_spellmod_charges() {
    use mangos_spells::entry::CastTimeEntry;
    let mut stores = trace_stores();
    let mut t = gate_spell(91957);
    t.spell_family_name = 8;
    t.spell_family_flags = 1;
    t.casting_time_index = 91711;
    t.recovery_time = 8000;
    stores.spells.spells.insert(t.id, t);
    let mut m = gate_spell(91758);
    m.spell_family_name = 8;
    m.effects[0].item_type = 1;
    stores.spells.spells.insert(m.id, m);
    stores.spells.tables.cast_times.insert(
        91711,
        CastTimeEntry {
            cast_time: 3000,
            cast_time_per_level: 0,
            min_cast_time: 0,
        },
    );
    let mut fix = setup_with_stores(stores, 47701);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91957);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let mut holder = AuraHolder::new(91758, p1, 60, -1, true, false);
    holder.effects[0] = Some(AuraEffectState {
        aura_type: aura_type::ADD_FLAT_MODIFIER,
        amount: -1000,
        base_points: 0,
        period_ms: 0,
        periodic_timer: 0,
        periodic_ticks: 0,
        misc_value: spellmod::COOLDOWN as i32,
        mod_charges: 2,
    });
    fix.map.unit_base_mut(p1).expect("base").auras.push(holder);
    let _ = fix.map.drain_events();
    let outcome = fix
        .map
        .cast_spell(p1, 91957, CastTarget::Unit(p2), CastOptions::default());
    eprintln!("477 cast => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "precondition: cast-time cast starts"
    );
    let charges: Vec<i32> = fix
        .map
        .aura_holders(p1)
        .iter()
        .flat_map(|h| h.effects.iter().flatten().map(|e| e.mod_charges))
        .collect();
    eprintln!("477 post-start charges => {charges:?}");
    assert!(
        charges.iter().all(|&c| c == 2),
        "WANT post-fix: charges survive until the take site; NOW (RED): dropped at cast start"
    );
    assert!(
        charges.iter().all(|&c| c != -1),
        "WANT post-fix: no lingering -1 zombies; NOW (RED): -1 zombies linger"
    );
}

/// JEF-474: a queued next-swing spell fires on the next main-hand
/// non-extra swing with white-damage suppression; off-hand and
/// extra-attack swings leave it queued; death cancels it. Staging:
/// custom 91971 (`attributes` 0x400 `ON_NEXT_SWING`, combat range)
/// cast at p2. Legs: queue (hp unchanged, no instant execution),
/// (b) off-hand leaves queued (no GO, slot occupied), (c) extra
/// leaves queued, (a) main-hand fires (hp drops, one GO, no white
/// swing, slot empty), (d) re-queue then death cancels (slot
/// empty, hp unchanged).
#[test]
fn probe_tmr_474_next_swing() {
    use mangos_spells::defines::effect;
    let mut stores = trace_stores();
    let mut row = gate_spell(91971);
    row.attributes = 0x0000_0400;
    row.range_index = RANGE_COMBAT;
    let fx = fx1(effect::WEAPON_DAMAGE, 25, 0);
    row.effects[0] = fx;
    stores.spells.spells.insert(row.id, row);
    let mut fix = setup_with_stores(stores, 47401);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 60, 500, 500, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91971);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix
        .map
        .cast_spell(p1, 91971, CastTarget::Unit(p2), CastOptions::default());
    eprintln!("474 next-swing cast => {outcome:?}");
    let hp_after = fix.map.unit_value_u32(p2, offsets::UNIT_FIELD_HEALTH);
    eprintln!("474 victim hp after cast => {hp_after}");
    assert_eq!(
        hp_after, 500,
        "WANT post-fix: next-swing spell queues without instant execution; NOW (RED): executes immediately"
    );
    // Leg (b): an off-hand swing leaves the queued spell queued.
    fix.map
        .player_mut(p1)
        .expect("caster player")
        .has_offhand_weapon = true;
    fix.map.attack_start(p1, p2);
    fix.map
        .teleport_unit_within_map(p2, Position::new(2.0, 0.0, 10.0, orient(true)));
    let _ = fix.map.drain_events();
    fix.map.unit_base_mut(p1).expect("base").attack_timers = [2000, 0];
    fix.map.update_melee_attacking(p1);
    let ops_b: Vec<u16> = fix
        .map
        .drain_events()
        .into_iter()
        .filter_map(|e| match e {
            crate::map::MapEvent::Packet { packet, .. } => Some(packet.opcode()),
            _ => None,
        })
        .collect();
    let go_b = ops_b.iter().filter(|o| **o == op::SMSG_SPELL_GO).count();
    eprintln!("474 off-hand swing SPELL_GO count => {go_b}");
    assert_eq!(
        go_b, 0,
        "WANT: off-hand swing leaves the queued spell queued"
    );
    assert!(
        fix.map.melee_spells.contains_key(&p1),
        "WANT: slot still occupied after off-hand swing"
    );
    // Leg (c): an extra-attack drain swing leaves it queued too.
    fix.map.queue_extra_attack(p1, 1);
    fix.map.unit_base_mut(p1).expect("base").attack_timers = [0, 2000];
    fix.map.update_melee_attacking(p1);
    let ops_c: Vec<u16> = fix
        .map
        .drain_events()
        .into_iter()
        .filter_map(|e| match e {
            crate::map::MapEvent::Packet { packet, .. } => Some(packet.opcode()),
            _ => None,
        })
        .collect();
    let go_c = ops_c.iter().filter(|o| **o == op::SMSG_SPELL_GO).count();
    eprintln!("474 extra swing SPELL_GO count => {go_c}");
    assert_eq!(go_c, 0, "WANT: extra swing leaves the queued spell queued");
    assert!(
        fix.map.melee_spells.contains_key(&p1),
        "WANT: slot still occupied after extra swing"
    );
    // Leg (a): the next main-hand non-extra swing fires the queued
    // spell and suppresses the white swing.
    let hp_before_fire = fix.map.unit_value_u32(p2, offsets::UNIT_FIELD_HEALTH);
    fix.map.unit_base_mut(p1).expect("base").attack_timers = [0, 2000];
    fix.map.update_melee_attacking(p1);
    let hp_fired = fix.map.unit_value_u32(p2, offsets::UNIT_FIELD_HEALTH);
    eprintln!("474 victim hp after fire swing => {hp_fired} (was {hp_before_fire})");
    // Broadcast fans one GO out per recipient (both duelists see
    // it), so distinct bodies — not raw packets — count the send.
    let pkts_a: Vec<(u16, Vec<u8>)> = fix
        .map
        .drain_events()
        .into_iter()
        .filter_map(|e| match e {
            crate::map::MapEvent::Packet { packet, .. } => {
                Some((packet.opcode(), packet.body().to_vec()))
            }
            _ => None,
        })
        .filter(|(opcode, _)| {
            *opcode == op::SMSG_SPELL_GO || *opcode == op::SMSG_ATTACKERSTATEUPDATE
        })
        .collect();
    let go_bodies: std::collections::HashSet<Vec<u8>> = pkts_a
        .iter()
        .filter(|(opcode, _)| *opcode == op::SMSG_SPELL_GO)
        .map(|(_, body)| body.clone())
        .collect();
    let white_a = pkts_a
        .iter()
        .filter(|(opcode, _)| *opcode == op::SMSG_ATTACKERSTATEUPDATE)
        .count();
    eprintln!(
        "474 fire swing: distinct GOs={} WHITE packets={white_a}",
        go_bodies.len()
    );
    assert!(
        hp_fired < hp_before_fire,
        "WANT: queued spell fires on the main-hand swing"
    );
    assert_eq!(
        go_bodies.len(),
        1,
        "WANT: fire swing sends exactly one SPELL_GO"
    );
    assert_eq!(white_a, 0, "WANT: fired spell suppresses the white swing");
    assert!(
        !fix.map.melee_spells.contains_key(&p1),
        "WANT: slot empty after firing"
    );
    // Leg (d): re-queue, then death cancels the occupied slot.
    let outcome_re = fix
        .map
        .cast_spell(p1, 91971, CastTarget::Unit(p2), CastOptions::default());
    eprintln!("474 re-queue cast => {outcome_re:?}");
    let hp_queued = fix.map.unit_value_u32(p2, offsets::UNIT_FIELD_HEALTH);
    eprintln!("474 victim hp after re-queue => {hp_queued}");
    assert_eq!(
        hp_queued, hp_fired,
        "WANT: re-queue does not execute immediately"
    );
    set_unit_life(&mut fix.map, p1, false, 60, 0, 100, 0, false).expect("caster dead");
    fix.map.tick(100, 100, 0);
    let hp_dead = fix.map.unit_value_u32(p2, offsets::UNIT_FIELD_HEALTH);
    eprintln!("474 victim hp after caster death => {hp_dead}");
    assert_eq!(
        hp_dead, hp_queued,
        "WANT post-fix: death cancels the queued next-swing spell; NOW (RED): fires anyway"
    );
    assert!(
        !fix.map.melee_spells.contains_key(&p1),
        "WANT: death clears the melee slot"
    );
}

/// JEF-585 fix 1 (SWEEP LEFTOVERS): creature despawn clears the
/// next-swing slot. Staging: custom 91971 (`attributes` 0x400
/// `ON_NEXT_SWING`, combat range) cast by summoned creature `beast`
/// at p2. WANT: queues without instant execution (slot occupied),
/// then `despawn_creature_now` empties the slot. NOW (RED): the slot
/// stays occupied after despawn (stale entry keyed by a gone guid;
/// a same-guid respawn would inherit it).
#[test]
fn probe_tmr_585_despawn_clears_melee_slot() {
    use mangos_spells::defines::effect;
    let mut stores = trace_stores();
    let mut row = gate_spell(91971);
    row.attributes = 0x0000_0400;
    row.range_index = RANGE_COMBAT;
    let fx = fx1(effect::WEAPON_DAMAGE, 25, 0);
    row.effects[0] = fx;
    stores.spells.spells.insert(row.id, row);
    let mut fix = setup_with_stores(stores, 58501);
    let beast = fix.beast;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, beast, p2);
    set_unit_life(&mut fix.map, beast, true, 60, 500, 500, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 60, 500, 500, 0, false).expect("victim life");
    set_pools(&mut fix.map, beast, 0, 100, 100, 100, 100).expect("pools");
    let _ = fix.map.drain_events();
    let outcome = fix
        .map
        .cast_spell(beast, 91971, CastTarget::Unit(p2), CastOptions::default());
    eprintln!("585 next-swing cast => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "precondition: creature next-swing cast queues"
    );
    let hp_after = fix.map.unit_value_u32(p2, offsets::UNIT_FIELD_HEALTH);
    eprintln!("585 victim hp after cast => {hp_after}");
    assert_eq!(
        hp_after, 500,
        "WANT: next-swing spell queues without instant execution; NOW (RED): executes immediately"
    );
    assert!(
        fix.map.melee_spells.contains_key(&beast),
        "precondition: slot occupied after queue"
    );
    fix.map.despawn_creature_now(beast, u32::MAX);
    eprintln!(
        "585 slot after despawn => {}",
        fix.map.melee_spells.contains_key(&beast)
    );
    assert!(
        !fix.map.melee_spells.contains_key(&beast),
        "WANT post-fix: despawn clears the next-swing slot; NOW (RED): stale slot survives despawn"
    );
}

/// JEF-584 fix 2 (SWEEP LEFTOVERS): the dual-wield +19% white-miss
/// penalty is suppressed while a next-swing spell is queued
/// (`Unit::MeleeMissChanceCalc`, `Unit.cpp:2633`
/// `if (!isNormal && !m_currentSpells[CURRENT_MELEE_SPELL])`; the
/// `isNormal` arm is vacuous in Rust — casting units never swing,
/// `ai.rs` early-returns on `casts`). Staging: dual-wield p1 vs p2,
/// custom 91971 (`attributes` 0x400 `ON_NEXT_SWING`, combat range).
/// WANT: off-hand `melee_miss_chance` 19 lower while queued than
/// unqueued. NOW (RED): identical — the fire path adds +19 whenever
/// `have_offhand_weapon`, ignoring the slot.
#[test]
fn probe_tmr_584_dw_penalty_queued_exempt() {
    use mangos_spells::defines::effect;
    let mut stores = trace_stores();
    let mut row = gate_spell(91971);
    row.attributes = 0x0000_0400;
    row.range_index = RANGE_COMBAT;
    let fx = fx1(effect::WEAPON_DAMAGE, 25, 0);
    row.effects[0] = fx;
    stores.spells.spells.insert(row.id, row);
    let mut fix = setup_with_stores(stores, 58401);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 60, 500, 500, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91971);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    fix.map
        .player_mut(p1)
        .expect("caster player")
        .has_offhand_weapon = true;
    let _ = fix.map.drain_events();
    let miss_free = fix.map.melee_miss_chance(p1, p2, true);
    eprintln!("584 off-hand miss unqueued => {miss_free}");
    let outcome = fix
        .map
        .cast_spell(p1, 91971, CastTarget::Unit(p2), CastOptions::default());
    eprintln!("584 next-swing cast => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "precondition: next-swing cast queues"
    );
    assert!(
        fix.map.melee_spells.contains_key(&p1),
        "precondition: slot occupied after queue"
    );
    let miss_queued = fix.map.melee_miss_chance(p1, p2, true);
    eprintln!("584 off-hand miss queued => {miss_queued}");
    assert!(
        (miss_free - miss_queued - 19.0).abs() < 0.001,
        "WANT post-fix: queued off-hand miss 19 lower (DW penalty suppressed while next-swing queued, Unit.cpp:2633); NOW (RED): penalty identical queued vs unqueued (free={miss_free}, queued={miss_queued})"
    );
}

/// JEF-493: parry with victim main timer 1500/2000 base expects 700
/// post-fix. Staging: player victim with `PLAYER_PARRY_PERCENTAGE`
/// 100 (every non-miss/dodge swing parries), main timer 1500.
/// Attacker swings until the parry-haste arm fires (seeded RNG, so
/// deterministic). WANT: victim timer 700. NOW (RED): stays 1500.
#[test]
fn probe_tmr_493_parry_timer() {
    let mut fix = setup(49301);
    let p1 = fix.p1;
    let beast = fix.p2;
    fix.map.now_ms = 0;
    fix.map
        .teleport_unit_within_map(p1, Position::new(0.0, 0.0, 10.0, orient(false)));
    fix.map
        .teleport_unit_within_map(beast, Position::new(2.0, 0.0, 10.0, orient(true)));
    set_unit_life(&mut fix.map, p1, true, 60, 500, 500, 0, false).expect("attacker life");
    set_unit_life(&mut fix.map, beast, true, 60, 50000, 50000, 0, false).expect("victim life");
    fix.map
        .unit_base_mut(beast)
        .expect("base")
        .values()
        .set_f32(offsets::PLAYER_PARRY_PERCENTAGE, 100.0);
    fix.map.attack_start(p1, beast);
    fix.map.unit_base_mut(beast).expect("base").attack_timers = [1500, 1500];
    let _ = fix.map.drain_events();
    let mut fired = false;
    let mut swings = 0;
    for i in 0..300 {
        fix.map.unit_base_mut(p1).expect("base").attack_timers[0] = 0;
        fix.map.update_melee_attacking(p1);
        swings += fix
            .map
            .drain_events()
            .iter()
            .filter(|e| {
                matches!(&e, crate::map::MapEvent::Packet { packet, .. } if packet.opcode() == op::SMSG_ATTACKERSTATEUPDATE)
            })
            .count();
        set_unit_life(&mut fix.map, beast, true, 60, 50000, 50000, 0, false)
            .expect("victim topped");
        let t = fix.map.unit_base(beast).expect("base").attack_timers[0];
        if t != 1500 {
            eprintln!("493 parry-haste fired at swing {i}: victim timer => {t}");
            fired = true;
            assert_eq!(
                t, 700,
                "WANT post-fix: parry leaves victim main timer at 700; got {t}"
            );
            break;
        }
        fix.map.unit_base_mut(beast).expect("base").attack_timers[0] = 1500;
    }
    eprintln!("493 swings => {swings}, parry-haste fired => {fired}");
    assert!(
        swings >= 1,
        "precondition: at least one swing landed (parry 100 forces parries)"
    );
    assert!(
        fired,
        "WANT post-fix: parry reduces victim main timer to 700; NOW (RED): stays 1500"
    );
}

/// JEF-495: `attack_start` keeps the main timer, off-hand resets to
/// full. Staging: p1 timers [1500, 1500], fresh victim. WANT: main
/// still 1500 after `attack_start`. NOW (RED): inverted (main zeroed).
#[test]
fn probe_tmr_495_attack_start() {
    let mut fix = setup(49501);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    fix.map.unit_base_mut(p1).expect("base").attack_timers = [1500, 1500];
    fix.map.attack_start(p1, p2);
    let timers = fix.map.unit_base(p1).expect("base").attack_timers;
    eprintln!("495 post-attack-start timers => {timers:?}");
    assert_eq!(
        timers[0], 1500,
        "WANT post-fix: attack_start keeps the main timer; NOW (RED): inverted"
    );
}

/// JEF-496: a swing attempt vs an out-of-reach victim with ready
/// timers pushes timers to >=100. Staging: victim 30yd out, timers
/// [0, 0]. WANT: no swing event, timers >= 100. NOW (RED): stays 0.
#[test]
fn probe_tmr_496_swing_range() {
    let mut fix = setup(49601);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    fix.map
        .teleport_unit_within_map(p1, Position::new(0.0, 0.0, 10.0, orient(false)));
    fix.map
        .teleport_unit_within_map(p2, Position::new(30.0, 0.0, 10.0, orient(true)));
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    fix.map.attack_start(p1, p2);
    fix.map.unit_base_mut(p1).expect("base").attack_timers = [0, 0];
    fix.map.update_melee_attacking(p1);
    let events = fix.map.drain_events();
    let swings = events
        .iter()
        .filter(|e| {
            matches!(&e, crate::map::MapEvent::Packet { packet, .. } if packet.opcode() == op::SMSG_ATTACKERSTATEUPDATE)
        })
        .count();
    let timers = fix.map.unit_base(p1).expect("base").attack_timers;
    eprintln!("496 swings => {swings}, timers => {timers:?}");
    assert_eq!(swings, 0, "out-of-reach must not swing");
    assert!(
        timers[0] >= 100,
        "WANT post-fix: out-of-reach swing pushes timers to >=100; NOW (RED): stays 0"
    );
}

/// JEF-497a: a non-permanent holder sitting at duration 0 is swept
/// on its next update (`Unit.cpp:2929-2932`). INVALIDATED + restaged
/// (JEF-548 ruling): the banked 0-row-via-apply staging no longer
/// reaches the sweep — the 548b ctor clamp
/// (`SpellAuras.cpp:6539-6543`) turns a 0-row into 300/300 at
/// construction, so a 0-row now persists (see the fresh-0-row leg
/// below and `probe_tmr_548b_periodic_clamp`). Restage: positive-max
/// aura (12s row) applied via `apply_spell_aura`, then diminished to
/// the modded-to-0 state (duration 0 of positive max 12000).
/// Apply-time modded-to-0 would suppress at the gate (549a
/// precedent), so construction is bypassed for the diminish step —
/// exactly as C++ diminish does (`Spell.cpp:3953`: aura diminished
/// to duration 0 mid-life). One tick must sweep the 0-holder.
#[test]
fn probe_tmr_497a_zero_duration() {
    use mangos_spells::defines::effect;
    let mut stores = trace_stores();
    let mut row = gate_spell(91970);
    row.duration_index = 91701;
    let mut fx = fx1(effect::APPLY_AURA, 6, 0);
    fx.apply_aura_name = aura_type::PERIODIC_HEAL;
    fx.base_points = 10;
    fx.amplitude = 3000;
    row.effects[0] = fx;
    stores.spells.spells.insert(row.id, row);
    stores.spells.tables.durations.insert(
        91701,
        mangos_spells::entry::DurationEntry {
            duration: 12000,
            duration_per_level: 0,
            max_duration: 12000,
        },
    );
    let mut fix = setup_with_stores(stores, 49701);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    let entry = fix.stores.spells.get(91970).cloned().expect("91970 row");
    fix.map.apply_spell_aura(
        p1,
        &entry,
        p2,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    assert_eq!(
        fix.map.aura_holders(p2).len(),
        1,
        "precondition: positive-max aura applied"
    );
    // Diminish to the modded-to-0 state (positive max survives).
    fix.map.unit_base_mut(p2).expect("base").auras[0].duration_ms = 0;
    fix.map.tick(100, 100, 0);
    let held = fix.map.aura_holders(p2);
    eprintln!("497a holders after tick => {}", held.len());
    assert!(
        held.is_empty(),
        "WANT: diminished-to-0 holder swept same tick (Unit.cpp:2929-2932); NOW (RED): persists"
    );
}

/// JEF-497a correction record (JEF-548 ruling, bar b): a fresh 0-row
/// apply now yields 300/300 per the ctor clamp
/// (`SpellAuras.cpp:6539-6543`) and persists past its tick — the old
/// 0/0-swept expectation is invalidated by the clamp, not by the
/// sweep gate (which the diminished leg above still pins).
#[test]
fn probe_tmr_497a_zero_row_clamps() {
    use mangos_spells::defines::effect;
    let mut stores = trace_stores();
    let mut row = gate_spell(91977);
    row.duration_index = 91767;
    let mut fx = fx1(effect::APPLY_AURA, 6, 0);
    fx.apply_aura_name = aura_type::PERIODIC_HEAL;
    fx.base_points = 10;
    fx.amplitude = 3000;
    row.effects[0] = fx;
    stores.spells.spells.insert(row.id, row);
    stores.spells.tables.durations.insert(
        91767,
        mangos_spells::entry::DurationEntry {
            duration: 0,
            duration_per_level: 0,
            max_duration: 0,
        },
    );
    let mut fix = setup_with_stores(stores, 49704);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    let entry = fix.stores.spells.get(91977).cloned().expect("91977 row");
    fix.map.apply_spell_aura(
        p1,
        &entry,
        p2,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    let (dur, max) = fix
        .map
        .aura_holders(p2)
        .first()
        .map_or((-999, -999), |h| (h.duration_ms, h.max_duration_ms));
    eprintln!("497a fresh-0-row apply => duration {dur} max {max}");
    assert_eq!(
        (dur, max),
        (300, 300),
        "WANT post-clamp: fresh 0-row applies as 300/300 (SpellAuras.cpp:6539-6543); NOW (RED): 0/0"
    );
    fix.map.tick(100, 100, 0);
    let held = fix.map.aura_holders(p2).len();
    eprintln!("497a fresh-0-row holders after tick => {held}");
    assert_eq!(
        held, 1,
        "WANT post-clamp: clamped 0-row persists (no sweep); NOW (RED): swept"
    );
}

/// JEF-497b: a 5-combo finisher duration is scaled by combo points.
/// Staging: 5 combo points on p2 + custom finisher 91969
/// (`attributes_ex` `0x0010_0000`, 12s base / 20s max row — the
/// oracle scales only when `duration != maxduration`, so an
/// equal row cannot discriminate in either engine). WANT: the
/// applied holder duration reflects 5-combo scaling (i.e.
/// differs from the unscaled 12s base). NOW (RED): unscaled base.
#[test]
fn probe_tmr_497b_combo_duration() {
    use mangos_spells::defines::effect;
    let mut stores = trace_stores();
    let mut row = gate_spell(91969);
    row.attributes_ex = 0x0010_0000;
    row.duration_index = 91702;
    let mut fx = fx1(effect::APPLY_AURA, 6, 0);
    fx.apply_aura_name = aura_type::PERIODIC_HEAL;
    row.effects[0] = fx;
    stores.spells.spells.insert(row.id, row);
    stores.spells.tables.durations.insert(
        91702,
        mangos_spells::entry::DurationEntry {
            duration: 12000,
            duration_per_level: 0,
            max_duration: 20000,
        },
    );
    let mut fix = setup_with_stores(stores, 49702);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 4);
    fix.map.add_combo_points(p1, p2, 5);
    assert_eq!(fix.map.combo_points(p1), 5, "precondition: 5 combo points");
    let entry = fix.stores.spells.get(91969).cloned().expect("91969 row");
    fix.map.apply_spell_aura(
        p1,
        &entry,
        p2,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    let held = fix.map.aura_holders(p2);
    eprintln!("497b holder count => {}", held.len());
    assert_eq!(held.len(), 1, "precondition: finisher holder applied");
    let dur = held[0].duration_ms;
    eprintln!("497b holder duration => {dur}");
    assert_ne!(
        dur, 12000,
        "WANT post-fix: 5-combo finisher duration scaled; NOW (RED): unscaled base"
    );
}

/// JEF-498: a periodic aura refreshed mid-period restarts the
/// periodic phase. Staging: custom 91968 `HoT` (3s period) applied,
/// one tick, re-applied, then check `periodic_ticks` reset to 0 and
/// the timer back at full period. NOW (RED): stale phase continues.
/// Restage (verify, 549b precedent): explicit amplitude 3000
/// (real-HoT shape) + 4000ms pre-tick so one tick elapses; the
/// banked amplitude-0 staging never builds a periodic holder and
/// passes vacuously.
#[test]
fn probe_tmr_498_periodic_refresh() {
    use mangos_spells::defines::effect;
    let mut stores = trace_stores();
    let mut row = gate_spell(91968);
    row.duration_index = 91703;
    let mut fx = fx1(effect::APPLY_AURA, 6, 0);
    fx.apply_aura_name = aura_type::PERIODIC_HEAL;
    fx.base_points = 10;
    fx.amplitude = 3000;
    row.effects[0] = fx;
    stores.spells.spells.insert(row.id, row);
    stores.spells.tables.durations.insert(
        91703,
        mangos_spells::entry::DurationEntry {
            duration: 15000,
            duration_per_level: 0,
            max_duration: 15000,
        },
    );
    let mut fix = setup_with_stores(stores, 49801);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    let entry = fix.stores.spells.get(91968).cloned().expect("91968 row");
    fix.map.apply_spell_aura(
        p1,
        &entry,
        p2,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    fix.map.tick(4000, 4000, 0);
    let mid_ticks = fix
        .map
        .aura_holders(p2)
        .first()
        .and_then(|h| h.effects[0].as_ref().map(|e| e.periodic_ticks));
    let mid_phase = fix.map.aura_holders(p2).first().and_then(|h| {
        h.effects[0]
            .as_ref()
            .map(|e| (e.period_ms, e.periodic_timer))
    });
    assert_eq!(
        mid_ticks,
        Some(1),
        "precondition: one tick elapsed before refresh (real periodic path)"
    );
    fix.map.apply_spell_aura(
        p1,
        &entry,
        p2,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    let holders = fix.map.aura_holders(p2);
    assert_eq!(holders.len(), 1, "precondition: one refreshed holder");
    let ticks = holders[0].effects[0]
        .as_ref()
        .map_or(999, |e| e.periodic_ticks);
    let post_phase = holders[0].effects[0]
        .as_ref()
        .map(|e| (e.period_ms, e.periodic_timer));
    eprintln!(
        "498 mid_ticks => {mid_ticks:?} mid_phase => {mid_phase:?}, post-refresh ticks => {ticks} post_phase => {post_phase:?}"
    );
    assert_eq!(
        ticks, 0,
        "WANT post-fix: refresh restarts the periodic phase; NOW (RED): stale phase"
    );
}

/// JEF-499a: a death-persistent aura survives its owner's kill.
/// Staging: custom 91967 persistent `HoT` held on p2, then p2 killed.
/// WANT: the holder survives. NOW (RED): removed.
#[test]
fn probe_tmr_499a_death_persistent() {
    use mangos_spells::defines::effect;
    let mut stores = trace_stores();
    let mut row = gate_spell(91967);
    row.duration_index = 91704;
    row.attributes |= 0x0000_0040;
    let mut fx = fx1(effect::APPLY_AURA, 6, 0);
    fx.apply_aura_name = aura_type::PERIODIC_HEAL;
    row.effects[0] = fx;
    stores.spells.spells.insert(row.id, row);
    stores.spells.tables.durations.insert(
        91704,
        mangos_spells::entry::DurationEntry {
            duration: 15000,
            duration_per_level: 0,
            max_duration: 15000,
        },
    );
    let mut fix = setup_with_stores(stores, 49901);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    let entry = fix.stores.spells.get(91967).cloned().expect("91967 row");
    fix.map.apply_spell_aura(
        p1,
        &entry,
        p2,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    assert_eq!(
        fix.map.aura_holders(p2).len(),
        1,
        "precondition: holder applied"
    );
    set_unit_life(&mut fix.map, p2, false, 10, 0, 100, 0, false).expect("victim dead");
    fix.map.tick(100, 100, 0);
    let held = fix.map.aura_holders(p2).len();
    eprintln!("499a holders after kill => {held}");
    assert_eq!(
        held, 1,
        "WANT post-fix: death-persistent aura survives kill; NOW (RED): removed"
    );
}

/// JEF-499b: corpse periodic holders keep ticking. Staging: `HoT` held
/// on p2, p2 killed, one tick. WANT: `periodic_ticks` advances past
/// the pre-kill count. NOW (RED): frozen.
/// Restage (fixer, ruling-authorized, 549b precedent): explicit
/// amplitude 3000 (real-HoT shape — what load normalization
/// guarantees). The banked amplitude-0 staging never builds a
/// periodic holder at all, so it cannot discriminate the corpse arm.
#[test]
fn probe_tmr_499b_corpse_tick() {
    use mangos_spells::defines::effect;
    let mut stores = trace_stores();
    let mut row = gate_spell(91966);
    row.duration_index = 91705;
    let mut fx = fx1(effect::APPLY_AURA, 6, 0);
    fx.apply_aura_name = aura_type::PERIODIC_HEAL;
    fx.base_points = 10;
    fx.amplitude = 3000;
    row.effects[0] = fx;
    stores.spells.spells.insert(row.id, row);
    stores.spells.tables.durations.insert(
        91705,
        mangos_spells::entry::DurationEntry {
            duration: 30000,
            duration_per_level: 0,
            max_duration: 30000,
        },
    );
    let mut fix = setup_with_stores(stores, 49902);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    let entry = fix.stores.spells.get(91966).cloned().expect("91966 row");
    fix.map.apply_spell_aura(
        p1,
        &entry,
        p2,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    fix.map.tick(100, 100, 0);
    let before = fix
        .map
        .aura_holders(p2)
        .first()
        .and_then(|h| h.effects[0].as_ref().map(|e| e.periodic_ticks))
        .unwrap_or(0);
    set_unit_life(&mut fix.map, p2, false, 10, 0, 100, 0, false).expect("victim dead");
    fix.map.tick(4000, 4100, 0);
    let after = fix
        .map
        .aura_holders(p2)
        .first()
        .and_then(|h| h.effects[0].as_ref().map(|e| e.periodic_ticks));
    eprintln!("499b ticks before => {before}, after => {after:?}");
    assert!(
        after.is_some_and(|t| t > before),
        "WANT post-fix: corpse periodic holders tick; NOW (RED): frozen"
    );
}

/// JEF-499a kill-path (fixer-staged per triage directive): the real
/// kill path spares death-persistent holders. Staging: passive-bit
/// `HoT` (91967), EX3 death-persistent-bit `HoT` (91974), and a plain
/// `HoT` control (91966) all held on p2, then p2 killed via
/// `kill_unit`. The staged `set_unit_life` probe cannot discriminate
/// (that bypass never enters the strip).
/// WANT: both spared holders survive, the control is stripped.
/// NOW (RED): all removed.
#[test]
fn probe_tmr_499a_kill_path() {
    use mangos_spells::defines::effect;
    let mut stores = trace_stores();
    // Passive-bit HoT: spared arm 1 (C++ spares passive).
    let mut passive = gate_spell(91967);
    passive.duration_index = 91704;
    passive.attributes |= 0x0000_0040;
    let mut fx = fx1(effect::APPLY_AURA, 6, 0);
    fx.apply_aura_name = aura_type::PERIODIC_HEAL;
    fx.base_points = 10;
    passive.effects[0] = fx;
    stores.spells.spells.insert(passive.id, passive);
    // EX3 death-persistent-bit HoT: spared arm 2
    // (`SpellEntry.h:891-897`, `SPELL_ATTR_EX3_ALLOW_AURA_WHILE_DEAD`).
    let mut persist = gate_spell(91974);
    persist.duration_index = 91704;
    persist.attributes_ex3 |= 0x0010_0000;
    let mut fx = fx1(effect::APPLY_AURA, 6, 0);
    fx.apply_aura_name = aura_type::PERIODIC_HEAL;
    fx.base_points = 10;
    persist.effects[0] = fx;
    stores.spells.spells.insert(persist.id, persist);
    // Plain HoT control: stripped.
    let mut plain = gate_spell(91966);
    plain.duration_index = 91704;
    let mut fx = fx1(effect::APPLY_AURA, 6, 0);
    fx.apply_aura_name = aura_type::PERIODIC_HEAL;
    fx.base_points = 10;
    plain.effects[0] = fx;
    stores.spells.spells.insert(plain.id, plain);
    stores.spells.tables.durations.insert(
        91704,
        mangos_spells::entry::DurationEntry {
            duration: 15000,
            duration_per_level: 0,
            max_duration: 15000,
        },
    );
    let mut fix = setup_with_stores(stores, 49903);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    for id in [91967, 91974, 91966] {
        let entry = fix.stores.spells.get(id).cloned().expect("hot row");
        fix.map.apply_spell_aura(
            p1,
            &entry,
            p2,
            None,
            [None, None, None],
            false,
            false,
            [false; 3],
        );
    }
    assert_eq!(
        fix.map.aura_holders(p2).len(),
        3,
        "precondition: all three holders applied"
    );
    fix.map.kill_unit(p2, Some(p1));
    fix.map.tick(100, 100, 0);
    let mut ids: Vec<u32> = fix
        .map
        .aura_holders(p2)
        .iter()
        .map(|h| h.spell_id)
        .collect();
    ids.sort_unstable();
    eprintln!("499a kill-path survivors => {ids:?}");
    assert_eq!(
        ids,
        vec![91967, 91974],
        "WANT post-fix: death-persistent holders survive kill, control stripped; NOW (RED): all removed"
    );
}

/// JEF-542: dual-wield both timers 0, step once, expect exactly one
/// swing event and the other timer == 200. Staging: no offhand
/// equipped (single weapon), timers [0, 0]. WANT: one swing, off
/// timer 200. NOW (RED): both swing.
#[test]
fn probe_tmr_542_dual_wield() {
    use crate::inventory::{BAG_MAIN, INVENTORY_SLOT_ITEM_START, InvPos, SLOT_OFF_HAND};
    let mut stores = trace_stores();
    stores
        .item_prototypes
        .insert_for_tests(t1kh_weapon(91781, 7, 22, 1500));
    let mut fix = setup_with_stores(stores, 54201);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    fix.map
        .teleport_unit_within_map(p1, Position::new(0.0, 0.0, 10.0, orient(false)));
    fix.map
        .teleport_unit_within_map(p2, Position::new(2.0, 0.0, 10.0, orient(true)));
    set_unit_life(&mut fix.map, p1, true, 60, 500, 500, 0, false).expect("attacker life");
    set_unit_life(&mut fix.map, p2, true, 60, 5000, 5000, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    t1kh_skill(&mut fix, 43);
    fix.map.player_mut(p1).expect("caster").can_dual_wield = true;
    fix.map
        .player_mut(p1)
        .expect("caster")
        .deferred
        .inventory
        .push(t1kh_bag_row(7152, 91781, INVENTORY_SLOT_ITEM_START));
    let _ = fix.map.drain_events();
    fix.map
        .auto_equip_item(p1, InvPos::new(BAG_MAIN, INVENTORY_SLOT_ITEM_START));
    assert_eq!(
        t1kh_slot_occupant(&fix, SLOT_OFF_HAND),
        Some(7152),
        "weapon landed in offhand (staging pin)"
    );
    assert!(
        fix.map.have_offhand_weapon(p1),
        "staging: p1 dual-wields (push-out is offhand-gated)"
    );
    fix.map.attack_start(p1, p2);
    fix.map.unit_base_mut(p1).expect("base").attack_timers = [0, 0];
    fix.map.update_melee_attacking(p1);
    let events = fix.map.drain_events();
    // Broadcast delivers one packet per recipient: count the
    // attacker's own deliveries so one swing counts once.
    let swings = events
        .iter()
        .filter(|e| {
            matches!(&e, crate::map::MapEvent::Packet { to, packet }
                if *to == p1 && packet.opcode() == op::SMSG_ATTACKERSTATEUPDATE)
        })
        .count();
    let timers = fix.map.unit_base(p1).expect("base").attack_timers;
    eprintln!("542 swings => {swings}, timers => {timers:?}");
    assert_eq!(
        swings, 1,
        "WANT post-fix: exactly one swing event; NOW (RED): both swing"
    );
    assert_eq!(
        timers,
        [2000, 200],
        "WANT post-fix: main reset, other timer == 200; got {timers:?}"
    );
}

/// JEF-542 switch arm (closes 495 residual (1)): a victim switch
/// delays the off-hand to the full interval too (the
/// `Unit.cpp:4741-4744` tail is unconditional). Staging:
/// dual-wield p1 on p2, off timer zeroed (mid-countdown shape),
/// switch to p3. WANT: off == full off-hand interval (1500),
/// main untouched. Timers-only asserts (no swing counting).
#[test]
fn probe_tmr_542_switch_offhand() {
    use crate::inventory::{BAG_MAIN, INVENTORY_SLOT_ITEM_START, InvPos, SLOT_OFF_HAND};
    let mut stores = trace_stores();
    stores
        .item_prototypes
        .insert_for_tests(t1kh_weapon(91781, 7, 22, 1500));
    let mut fix = setup_with_stores(stores, 54202);
    let p1 = fix.p1;
    let p2 = fix.p2;
    let p3 = fix.beast;
    fix.map.now_ms = 0;
    fix.map
        .teleport_unit_within_map(p1, Position::new(0.0, 0.0, 10.0, orient(false)));
    fix.map
        .teleport_unit_within_map(p2, Position::new(2.0, 0.0, 10.0, orient(true)));
    fix.map
        .teleport_unit_within_map(p3, Position::new(2.0, 2.0, 10.0, orient(true)));
    set_unit_life(&mut fix.map, p1, true, 60, 500, 500, 0, false).expect("attacker life");
    set_unit_life(&mut fix.map, p2, true, 60, 5000, 5000, 0, false).expect("victim life");
    set_unit_life(&mut fix.map, p3, true, 60, 5000, 5000, 0, false).expect("switch life");
    set_class(&mut fix, p1, 8);
    t1kh_skill(&mut fix, 43);
    fix.map.player_mut(p1).expect("caster").can_dual_wield = true;
    fix.map
        .player_mut(p1)
        .expect("caster")
        .deferred
        .inventory
        .push(t1kh_bag_row(7152, 91781, INVENTORY_SLOT_ITEM_START));
    let _ = fix.map.drain_events();
    fix.map
        .auto_equip_item(p1, InvPos::new(BAG_MAIN, INVENTORY_SLOT_ITEM_START));
    assert_eq!(
        t1kh_slot_occupant(&fix, SLOT_OFF_HAND),
        Some(7152),
        "weapon landed in offhand (staging pin)"
    );
    fix.map.attack_start(p1, p2);
    let main_before = fix.map.unit_base(p1).expect("base").attack_timers[0];
    fix.map.unit_base_mut(p1).expect("base").attack_timers[1] = 0;
    fix.map.attack_start(p1, p3);
    let timers = fix.map.unit_base(p1).expect("base").attack_timers;
    eprintln!("542 switch timers => {timers:?}");
    assert_eq!(
        timers[0], main_before,
        "WANT post-fix: switch leaves main untouched; got {}",
        timers[0]
    );
    assert_eq!(
        timers[1], 1500,
        "WANT post-fix: switch delays off-hand to full interval; got {}",
        timers[1]
    );
}

/// JEF-543a: victim in reach but behind the attacker arc — no swing,
/// both ready timers pushed out. Staging: victim 2yd behind attacker
/// (attacker faces +x, victim at -x). WANT: no swing, timers > 0.
/// Adopted at landing (47ef7b2f7): GREEN — gate suppresses, timers
/// pushed to [100,0] (was RED pre-gate: swung).
#[test]
fn probe_tmr_543a_behind_arc() {
    let mut fix = setup(54301);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    fix.map
        .teleport_unit_within_map(p1, Position::new(0.0, 0.0, 10.0, orient(false)));
    fix.map
        .teleport_unit_within_map(p2, Position::new(-2.0, 0.0, 10.0, orient(false)));
    set_unit_life(&mut fix.map, p1, true, 60, 500, 500, 0, false).expect("attacker life");
    set_unit_life(&mut fix.map, p2, true, 60, 5000, 5000, 0, false).expect("victim life");
    fix.map.attack_start(p1, p2);
    fix.map.unit_base_mut(p1).expect("base").attack_timers = [0, 0];
    fix.map.update_melee_attacking(p1);
    let events = fix.map.drain_events();
    let swings = events
        .iter()
        .filter(|e| {
            matches!(&e, crate::map::MapEvent::Packet { packet, .. } if packet.opcode() == op::SMSG_ATTACKERSTATEUPDATE)
        })
        .count();
    let timers = fix.map.unit_base(p1).expect("base").attack_timers;
    eprintln!("543a swings => {swings}, timers => {timers:?}");
    assert_eq!(
        swings, 0,
        "WANT post-fix: behind-arc victim takes no swing; NOW (RED): swings"
    );
    assert!(
        timers[0] > 0,
        "WANT post-fix: ready timers pushed out; NOW (RED): stays 0"
    );
}

/// JEF-544: four oracle-DRT vectors against the `GetCastTime` formula
/// (`SpellEntry.cpp:454-512`):
/// `castTime = CastTime + PerLevel * (rank/5 - baseLevel)`,
/// clamped to `MinCastTime`; then (non-ability) `* UNIT_MOD_CAST_SPEED`
/// else (ability+ranged) `* m_modAttackSpeedPct[RANGED]`; then
/// `+500` for `USES_RANGED_SLOT` non-autorepeat.
/// Row: `CastTime` 3000, `PerLevel` -200, Min 1500, baseLevel 10, chain
/// rank 5. Oracle vector values: v1 `3000 + -200*(5/5-10) = 4800`;
/// v2 `5000 * 0.5 = 2500` (rank-0 table 5000, haste 0.5); v3
/// `5000 * 1.5 + 500 = 8000` (ability+ranged, pct 1.5); v4
/// `5000 * 1.0 + 500 = 5500` (ranged non-ability, no haste).
/// WANT: scaled values. NOW (RED): engine `cast_time_ms` is rank-0
/// only and the cast path applies no haste, no ranged pct, no +500.
#[test]
fn probe_tmr_544_cast_time() {
    use mangos_spells::entry::CastTimeEntry;
    let mut stores = trace_stores();
    stores.spells.tables.cast_times.insert(
        91710,
        CastTimeEntry {
            cast_time: 3000,
            cast_time_per_level: -200,
            min_cast_time: 1500,
        },
    );
    let mut row = gate_spell(91965);
    row.casting_time_index = 91710;
    row.base_level = 10;
    stores.spells.spells.insert(row.id, row);
    stores.spells.spell_chains.insert(
        91965,
        SpellChainNode {
            prev: 0,
            first: 91965,
            rank: 5,
            req: 0,
        },
    );
    let mut row_r = gate_spell(91964);
    row_r.casting_time_index = 91710;
    row_r.base_level = 10;
    row_r.attributes = 0x0000_0012;
    stores.spells.spells.insert(row_r.id, row_r);
    let mut row_a = gate_spell(91963);
    row_a.casting_time_index = 91710;
    row_a.base_level = 10;
    row_a.attributes = 0x0000_0002;
    stores.spells.spells.insert(row_a.id, row_a);
    let entry = stores.spells.get(91965).cloned().expect("91965 row");
    // Rank rides an explicit oracle-rank argument (JEF-544 restage:
    // the chain node stages `spellRank` 5; the rank-0 `cast_time_ms`
    // stays the bonus-path shape).
    let base = entry.cast_time_ms_for_rank(&stores.spells.tables, stores.spells.spell_rank(91965));
    eprintln!("544 vector1 rank/per-level row => {base}");
    assert_eq!(
        base, 4800,
        "vector1 oracle 3000 + -200*(5/5-10) = 4800; NOW (RED): rank-0 5000"
    );
    let mut fix = setup_with_stores(stores, 54401);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91965);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    fix.map
        .unit_base_mut(p1)
        .expect("base")
        .values()
        .set_f32(offsets::UNIT_MOD_CAST_SPEED, 0.5);
    let _ = fix.map.drain_events();
    let outcome = fix
        .map
        .cast_spell(p1, 91965, CastTarget::Unit(p2), CastOptions::default());
    eprintln!("544 vector2 hasted cast => {outcome:?}");
    let remaining = fix.map.casts.get(&p1).map_or(-999, |c| c.remaining_ms);
    eprintln!("544 vector2 remaining => {remaining}");
    assert_eq!(
        remaining, 2500,
        "vector2 oracle 5000 * 0.5 = 2500; NOW (RED): unscaled"
    );
    fix.map.casts.clear();
    fix.map.unit_base_mut(p1).expect("base").gcd_until_ms = 0;
    fix.map
        .unit_base_mut(p1)
        .expect("base")
        .values()
        .set_f32(offsets::UNIT_MOD_CAST_SPEED, 1.0);
    fix.map
        .unit_base_mut(p1)
        .expect("base")
        .mod_attack_speed_pct[2] = 1.5;
    teach_only(&mut fix, p1, 91964);
    let outcome3 = fix
        .map
        .cast_spell(p1, 91964, CastTarget::Unit(p2), CastOptions::default());
    eprintln!("544 vector3 ranged-ability cast => {outcome3:?}");
    let remaining3 = fix.map.casts.get(&p1).map_or(-999, |c| c.remaining_ms);
    eprintln!("544 vector3 remaining => {remaining3}");
    assert_eq!(
        remaining3, 8000,
        "vector3 oracle 5000 * 1.5 + 500 = 8000; NOW (RED): unscaled"
    );
    fix.map.casts.clear();
    fix.map.unit_base_mut(p1).expect("base").gcd_until_ms = 0;
    fix.map
        .unit_base_mut(p1)
        .expect("base")
        .mod_attack_speed_pct = [1.0, 1.0, 1.0];
    teach_only(&mut fix, p1, 91963);
    let outcome4 = fix
        .map
        .cast_spell(p1, 91963, CastTarget::Unit(p2), CastOptions::default());
    eprintln!("544 vector4 ranged non-ability cast => {outcome4:?}");
    let remaining4 = fix.map.casts.get(&p1).map_or(-999, |c| c.remaining_ms);
    eprintln!("544 vector4 remaining => {remaining4}");
    assert_eq!(
        remaining4, 5500,
        "vector4 oracle 5000 * 1.0 + 500 = 5500; NOW (RED): unscaled"
    );
}

/// JEF-545: zero-base cast-time with flat `CASTING_TIME` spellmod
/// charges present — charge count unchanged after cast-time
/// computation. The `apply_spell_mod` body lives at
/// `vmangos-rs/crates/mangos-map/src/spells/cooldown.rs:857`
/// (`pub(crate) fn apply_spell_mod`); the cast path calls it with
/// `drop_charge = true` (`cast.rs`, cast-time arm), while the oracle
/// (`SpellEntry.cpp:485-487`) skips consumption when `castTime == 0`.
/// Staging: family-8 zero-base target 91956 + family-8 flat
/// `CASTING_TIME` source with 3 charges, `drop_charge = true`.
/// WANT: charges still 3. NOW (RED): consumed.
#[test]
fn probe_tmr_545_casting_time_mod() {
    let mut stores = trace_stores();
    let mut t = gate_spell(91956);
    t.spell_family_name = 8;
    t.spell_family_flags = 1;
    stores.spells.spells.insert(t.id, t);
    let mut m = gate_spell(91758);
    m.spell_family_name = 8;
    m.effects[0].item_type = 1;
    stores.spells.spells.insert(m.id, m);
    let mut fix = setup_with_stores(stores, 54501);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    let mut holder = AuraHolder::new(91758, p1, 60, -1, true, false);
    holder.effects[0] = Some(AuraEffectState {
        aura_type: aura_type::ADD_FLAT_MODIFIER,
        amount: -500,
        base_points: 0,
        period_ms: 0,
        periodic_timer: 0,
        periodic_ticks: 0,
        misc_value: spellmod::CASTING_TIME as i32,
        mod_charges: 3,
    });
    fix.map.unit_base_mut(p1).expect("base").auras.push(holder);
    let entry = fix.stores.spells.get(91956).cloned().expect("91956 row");
    let mut applied = Vec::new();
    let out = fix.map.apply_spell_mod(
        p1,
        &entry,
        spellmod::CASTING_TIME,
        0.0,
        true,
        Some(&mut applied),
    );
    eprintln!("545 modded zero-base cast time => {out}, applied => {applied:?}");
    let charges: Vec<i32> = fix
        .map
        .aura_holders(p1)
        .iter()
        .flat_map(|h| h.effects.iter().flatten().map(|e| e.mod_charges))
        .collect();
    eprintln!("545 charges after computation => {charges:?}");
    assert!(
        charges.iter().all(|&c| c == 3),
        "WANT post-fix: charge count unchanged after cast-time computation (READ the apply_spell_mod body first); NOW (RED): consumed"
    );
}

/// JEF-546: apply the ranged attack-speed pct mod — expect
/// `UNIT_FIELD_RANGEDATTACKTIME` scaled by pct. Staging: live ranged
/// base 2000 + custom `MOD_RANGED_HASTE` (140) amount-20 aura on self
/// (`refresh_attack_speed` factor `100/(100+v)` → 1666.67).
/// WANT: field scaled. NOW (RED): unchanged.
#[test]
fn probe_tmr_546_ranged_haste() {
    use mangos_spells::defines::effect;
    let mut stores = trace_stores();
    let mut row = gate_spell(91958);
    row.duration_index = 91708;
    let mut fx = fx1(effect::APPLY_AURA, 6, 0);
    fx.apply_aura_name = aura_type::MOD_RANGED_HASTE;
    fx.base_points = 20;
    row.effects[0] = fx;
    stores.spells.spells.insert(row.id, row);
    stores.spells.tables.durations.insert(
        91708,
        mangos_spells::entry::DurationEntry {
            duration: 30000,
            duration_per_level: 0,
            max_duration: 30000,
        },
    );
    let mut fix = setup_with_stores(stores, 54601);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    fix.map
        .unit_base_mut(p1)
        .expect("base")
        .values()
        .set_f32(offsets::UNIT_FIELD_RANGEDATTACKTIME, 2000.0);
    let entry = fix.stores.spells.get(91958).cloned().expect("91958 row");
    fix.map.apply_spell_aura(
        p1,
        &entry,
        p1,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    let after = fix
        .map
        .unit_value_u32(p1, offsets::UNIT_FIELD_RANGEDATTACKTIME);
    eprintln!(
        "546 ranged attack time after haste aura => {}",
        f32::from_bits(after)
    );
    assert!(
        (f32::from_bits(after) - 1666.67).abs() < 1.0,
        "WANT post-fix: ranged attack-speed pct mod scales RANGEDATTACKTIME (2000 * 100/120 = 1666.67); NOW (RED): unchanged"
    );
}

/// JEF-547a: channel pushback is single-target + creates no dynobj.
/// Restaged (Phase 1): REAL channeled cast via `cast_spell` (custom
/// 91971: `attributes_ex` 0x4 channeled per `SpellDefines.h:819` + 3s
/// duration row), then tick. WANT: channel survives, no dynobject.
/// NOTE: no pushback stimulus is stageable in the gate harness, so
/// this asserts survival only.
#[test]
fn probe_tmr_547a_channel_pushback() {
    let mut stores = trace_stores();
    let mut row = gate_spell(91971);
    row.attributes_ex = 0x4;
    row.duration_index = 91771;
    stores.spells.spells.insert(row.id, row);
    stores.spells.tables.durations.insert(
        91771,
        mangos_spells::entry::DurationEntry {
            duration: 3000,
            duration_per_level: 0,
            max_duration: 3000,
        },
    );
    let mut fix = setup_with_stores(stores, 54701);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91971);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let outcome = fix.map.cast_spell(
        p1,
        91971,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("547a real-cast outcome => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "WANT restage: real channeled cast starts; NOW: gated"
    );
    fix.map.tick(100, 100, 0);
    let dyn_count = fix.map.aura_holders(p2).len();
    let still_channeled = fix.map.casts.get(&p1).is_some_and(|c| c.channeling);
    eprintln!("547a holders => {dyn_count}, still channeling => {still_channeled}");
    assert!(
        still_channeled,
        "WANT post-fix: single-target channel pushback keeps the channel; NOW (RED): absent"
    );
}

/// JEF-547b: immediate channel-field reset per `Spell.cpp:5038-5042`.
/// Staging: fabricated channeling cast, then interrupt via kill.
/// WANT: the slot no longer reports channeling right after the
/// interrupt. NOW (RED): not reset.
#[test]
fn probe_tmr_547b_channel_reset() {
    let mut fix = setup(54702);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    let mut cast = fabricated_cast(91001, p1);
    cast.channeled = true;
    cast.channeling = true;
    fix.map.casts.insert(p1, cast);
    // Pin the immediate field reset too (EXC-TMR-16 letter):
    // preset the channel fields nonzero BEFORE the kill so the
    // post-kill zeros discriminate the kill_unit quiet-close arm.
    if let Some(u) = fix.map.unit_base_mut(p1) {
        let values = u.values();
        values.set_u64(offsets::UNIT_FIELD_CHANNEL_OBJECT, 0xABCD);
        values.set_u32(offsets::UNIT_CHANNEL_SPELL, 91001);
    }
    // Faithful death path: kill_unit (not set_unit_life) so the
    // kill-path interrupt arms run; the 476 arm skips channeling
    // slots, so the channeling quiet-close arm must fire here.
    fix.map.kill_unit(p1, Some(p2));
    fix.map.tick(100, 100, 0);
    let slot_gone = !fix.map.casts.contains_key(&p1);
    let channeling = fix.map.casts.get(&p1).is_some_and(|c| c.channeling);
    let chan_obj = fix.map.unit_base_mut(p1).map_or(u64::MAX, |u| {
        u.values().get_u64(offsets::UNIT_FIELD_CHANNEL_OBJECT)
    });
    let chan_spell = fix.map.unit_base_mut(p1).map_or(u32::MAX, |u| {
        u.values().get_u32(offsets::UNIT_CHANNEL_SPELL)
    });
    eprintln!("547b channeling after interrupt => {channeling}");
    assert!(
        !channeling,
        "WANT post-fix: immediate channel-field reset (Spell.cpp:5038-5042); NOW (RED): not reset"
    );
    assert!(
        slot_gone,
        "WANT post-fix: kill removes the channeling slot (quiet close); NOW (RED): persists"
    );
    assert_eq!(
        chan_obj, 0,
        "WANT: immediate channel-object reset on kill (EXC-TMR-16 letter)"
    );
    assert_eq!(
        chan_spell, 0,
        "WANT: immediate channel-spell reset on kill (EXC-TMR-16 letter)"
    );
}

/// JEF-547c: channel duration is read at execute, not at prepare, per
/// `Spell.cpp:5093`. Restaged (Phase 1): REAL channeled cast via
/// `cast_spell` with differing prepare/execute times (custom 91972:
/// 1s cast time + 3s duration, channeled per `SpellDefines.h:819`).
/// WANT: after prepare, remaining == 3000 (execute-time duration,
/// not the 1s prepare cast time); after a 1s channel tick,
/// remaining < total and still channeling.
#[test]
fn probe_tmr_547c_channel_duration() {
    use mangos_spells::entry::CastTimeEntry;
    let mut stores = trace_stores();
    let mut row = gate_spell(91972);
    row.attributes_ex = 0x4;
    row.casting_time_index = 91772;
    row.duration_index = 91773;
    stores.spells.spells.insert(row.id, row);
    stores.spells.tables.cast_times.insert(
        91772,
        CastTimeEntry {
            cast_time: 1000,
            cast_time_per_level: 0,
            min_cast_time: 0,
        },
    );
    stores.spells.tables.durations.insert(
        91773,
        mangos_spells::entry::DurationEntry {
            duration: 3000,
            duration_per_level: 0,
            max_duration: 3000,
        },
    );
    let mut fix = setup_with_stores(stores, 54703);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91972);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let outcome = fix.map.cast_spell(
        p1,
        91972,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("547c real-cast outcome => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "WANT restage: real channeled cast starts; NOW: gated"
    );
    fix.map.tick(1000, 1000, 0);
    let slot = fix.map.casts.get(&p1);
    let remaining = slot.map_or(-999, |c| c.remaining_ms);
    let total = slot.map_or(0, |c| c.total_ms);
    let channeling = slot.is_some_and(|c| c.channeling);
    eprintln!("547c after prepare => remaining {remaining} total {total} channeling {channeling}");
    assert_eq!(
        remaining, 3000,
        "WANT post-fix: channel duration read at execute (Spell.cpp:5093); NOW (RED): prepare-time read"
    );
    fix.map.tick(1000, 1000, 0);
    let (remaining2, channeling2) = fix
        .map
        .casts
        .get(&p1)
        .map_or((-999, false), |c| (c.remaining_ms, c.channeling));
    eprintln!("547c after 1s channel => remaining {remaining2} channeling {channeling2}");
    assert!(
        remaining2 < 3000 && channeling2,
        "WANT post-fix: channel ticks down from execute-time duration; NOW (RED): stuck"
    );
}

/// JEF-548a: channeled holders tick in the general pass per
/// `Unit.cpp:2909-2936`. Restaged: REAL channeled cast (custom 91964:
/// `attributes_ex` 0x4 channeled + 15s duration + 3s-period `HoT`
/// effect) via `cast_spell` on self, then 4s tick. WANT:
/// `periodic_ticks` advances while still channeling. NOTE: the Rust
/// channel update leaves holder ticking to `update_auras`, so this
/// count matches either engine once per tick and cannot discriminate
/// the C++ general-pass skip (channel-update ticks instead) —
/// indiscriminable, verify-pin only (547 precedent), no fix.
#[test]
fn probe_tmr_548a_channeled_tick() {
    use mangos_spells::defines::effect;
    let mut stores = trace_stores();
    let mut row = gate_spell(91964);
    row.attributes_ex = 0x4;
    row.duration_index = 91764;
    let mut fx = fx1(effect::APPLY_AURA, 1, 0);
    fx.apply_aura_name = aura_type::PERIODIC_HEAL;
    fx.base_points = 10;
    fx.amplitude = 3000;
    row.effects[0] = fx;
    stores.spells.spells.insert(row.id, row);
    stores.spells.tables.durations.insert(
        91764,
        mangos_spells::entry::DurationEntry {
            duration: 15000,
            duration_per_level: 0,
            max_duration: 15000,
        },
    );
    let mut fix = setup_with_stores(stores, 54801);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91964);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let outcome = fix.map.cast_spell(
        p1,
        91964,
        CastTarget::Unit(p1),
        CastOptions {
            ..Default::default()
        },
    );
    eprintln!("548a real-cast outcome => {outcome:?}");
    assert_eq!(
        outcome,
        CastOutcome::Started,
        "WANT restage: real channeled cast starts; NOW: gated"
    );
    fix.map.tick(4000, 4000, 0);
    let still_channeled = fix.map.casts.get(&p1).is_some_and(|c| c.channeling);
    let ticks = fix
        .map
        .aura_holders(p1)
        .first()
        .and_then(|h| h.effects[0].as_ref().map(|e| e.periodic_ticks));
    eprintln!("548a ticks after 4s => {ticks:?}, still channeling => {still_channeled}");
    assert!(
        still_channeled,
        "WANT restage: channel survives the 4s tick; NOW: channel dropped"
    );
    assert!(
        ticks.is_some_and(|t| t >= 1),
        "WANT restage: channeled holder ticks with a live channeling caster; NOW: no tick"
    );
}

/// JEF-548b: sub-200ms-to-300ms duration clamp per the holder
/// ctor (`SpellAuras.cpp:6539-6543`, unconditional `else` arm after
/// the 497a permanence gate: non-permanent max < 200, INCLUDING the
/// 0-row, yields 300/300 at construction). Restaged (ruling):
/// duration via the REAL apply path — the banked periodic_timer-150
/// staging tested `Aura::Update`, which carries no such clamp
/// (C++ gives 50 there), so it could never go green. Leg 1:
/// 150ms-max aura applies as 300/300. Leg 2 (fresh-0-row,
/// documents the 497a correction): 0-row applies as 300/300 and
/// persists past a tick (no sweep).
#[test]
fn probe_tmr_548b_periodic_clamp() {
    use mangos_spells::defines::effect;
    let mut stores = trace_stores();
    let mut short = gate_spell(91975);
    short.duration_index = 91765;
    let mut sfx = fx1(effect::APPLY_AURA, 1, 0);
    sfx.apply_aura_name = aura_type::PERIODIC_HEAL;
    sfx.base_points = 10;
    sfx.amplitude = 3000;
    short.effects[0] = sfx;
    stores.spells.spells.insert(short.id, short);
    stores.spells.tables.durations.insert(
        91765,
        mangos_spells::entry::DurationEntry {
            duration: 150,
            duration_per_level: 0,
            max_duration: 150,
        },
    );
    let mut zero = gate_spell(91976);
    zero.duration_index = 91766;
    let mut zfx = fx1(effect::APPLY_AURA, 1, 0);
    zfx.apply_aura_name = aura_type::PERIODIC_HEAL;
    zfx.base_points = 10;
    zfx.amplitude = 3000;
    zero.effects[0] = zfx;
    stores.spells.spells.insert(zero.id, zero);
    stores.spells.tables.durations.insert(
        91766,
        mangos_spells::entry::DurationEntry {
            duration: 0,
            duration_per_level: 0,
            max_duration: 0,
        },
    );
    let mut fix = setup_with_stores(stores, 54802);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    let short_entry = fix.stores.spells.get(91975).cloned().expect("91975 row");
    fix.map.apply_spell_aura(
        p1,
        &short_entry,
        p1,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    let (dur, max) = fix
        .map
        .aura_holders(p1)
        .first()
        .map_or((-999, -999), |h| (h.duration_ms, h.max_duration_ms));
    eprintln!("548b sub-200 apply => duration {dur} max {max}");
    assert_eq!(
        (dur, max),
        (300, 300),
        "WANT post-fix: sub-200ms max clamps to 300/300 at construction (SpellAuras.cpp:6539-6543); NOW (RED): unclamped"
    );
    let zero_entry = fix.stores.spells.get(91976).cloned().expect("91976 row");
    fix.map.apply_spell_aura(
        p1,
        &zero_entry,
        p2,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    let (zdur, zmax) = fix
        .map
        .aura_holders(p2)
        .first()
        .map_or((-999, -999), |h| (h.duration_ms, h.max_duration_ms));
    eprintln!("548b fresh-0-row apply => duration {zdur} max {zmax}");
    assert_eq!(
        (zdur, zmax),
        (300, 300),
        "WANT post-fix: 0-row applies as 300/300 (497a invalidated by the clamp); NOW (RED): 0/0"
    );
    fix.map.tick(100, 100, 0);
    let held = fix.map.aura_holders(p2).len();
    eprintln!("548b 0-row holders after tick => {held}");
    assert_eq!(
        held, 1,
        "WANT post-fix: clamped 0-row persists past its tick (no sweep); NOW (RED): swept"
    );
}

/// JEF-548c: heartbeat break — a heartbeat event breaks the holder.
/// Staging: `HoT` holder on p2, heartbeat tick. WANT: holder gone or
/// ticks frozen at break. NOW (RED): absent (keeps ticking).
#[test]
#[ignore = "T1-banked (495 landing): JEF-548c staged RED; adopted by its fixer."]
fn probe_tmr_548c_heartbeat() {
    let mut fix = setup(54803);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    let mut holder = AuraHolder::new(91962, p1, 60, 30000, true, false);
    holder.effects[0] = Some(AuraEffectState {
        aura_type: aura_type::PERIODIC_HEAL,
        amount: 10,
        base_points: 0,
        period_ms: 3000,
        periodic_timer: 3000,
        periodic_ticks: 0,
        misc_value: 0,
        mod_charges: 0,
    });
    fix.map.unit_base_mut(p2).expect("base").auras.push(holder);
    fix.map.tick(4000, 4000, 0);
    let after = fix
        .map
        .aura_holders(p2)
        .first()
        .and_then(|h| h.effects[0].as_ref().map(|e| e.periodic_ticks))
        .unwrap_or(0);
    eprintln!("548c ticks after heartbeat window => {after}");
    assert_eq!(
        after, 0,
        "WANT post-fix: heartbeat break stops the holder; NOW (RED): absent (keeps ticking)"
    );
}

/// JEF-549a: modded-down duration at <=0 suppresses the apply per
/// `SpellAuras.cpp:7909-7914`. Staging: 12s custom `HoT` + flat -20000
/// duration mod holder. WANT: no holder applied. NOW (RED): applies.
#[test]
fn probe_tmr_549a_modded_duration() {
    use mangos_spells::defines::effect;
    let mut stores = trace_stores();
    let mut row = gate_spell(91961);
    row.duration_index = 91706;
    row.spell_family_name = 8;
    row.spell_family_flags = 1;
    let mut fx = fx1(effect::APPLY_AURA, 6, 0);
    fx.apply_aura_name = aura_type::PERIODIC_HEAL;
    row.effects[0] = fx;
    stores.spells.spells.insert(row.id, row);
    let mut m = gate_spell(91758);
    m.spell_family_name = 8;
    m.effects[0].item_type = 1;
    stores.spells.spells.insert(m.id, m);
    stores.spells.tables.durations.insert(
        91706,
        mangos_spells::entry::DurationEntry {
            duration: 12000,
            duration_per_level: 0,
            max_duration: 12000,
        },
    );
    let mut fix = setup_with_stores(stores, 54901);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    let mut holder = AuraHolder::new(91758, p1, 60, -1, true, false);
    holder.effects[0] = Some(AuraEffectState {
        aura_type: aura_type::ADD_FLAT_MODIFIER,
        amount: -20000,
        base_points: 0,
        period_ms: 0,
        periodic_timer: 0,
        periodic_ticks: 0,
        misc_value: spellmod::DURATION as i32,
        mod_charges: 0,
    });
    fix.map.unit_base_mut(p1).expect("base").auras.push(holder);
    let entry = fix.stores.spells.get(91961).cloned().expect("91961 row");
    fix.map.apply_spell_aura(
        p1,
        &entry,
        p2,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    let held = fix.map.aura_holders(p2).len();
    eprintln!("549a holders after modded-down apply => {held}");
    assert_eq!(
        held, 0,
        "WANT post-fix: modded-down duration <=0 suppresses (SpellAuras.cpp:7909-7914); NOW (RED): applies"
    );
}

/// JEF-549b: totem/trap passive timer-0 exception — a passive
/// timer-0 aura on a totem creature applies via the real totem path.
/// Staging: custom passive (0x40) zero-duration totem spell 91960 on
/// totem template 91709, summoned by custom 91973 `SUMMON_TOTEM_SLOT1`
/// from p1; the summon auto-casts the passive on the totem
/// (triggered), then one tick. WANT: holder present on the totem
/// (exception holds). NOW (RED): missing (swept like a normal
/// zero-duration).
#[test]
fn probe_tmr_549b_totem_passive() {
    use mangos_spells::defines::effect;
    let mut stores = trace_stores();
    let mut row = gate_spell(91960);
    row.attributes |= 0x0000_0040;
    row.duration_index = 91701;
    let mut fx = fx1(effect::APPLY_AURA, 6, 0);
    fx.apply_aura_name = aura_type::PERIODIC_HEAL;
    row.effects[0] = fx;
    stores.spells.spells.insert(row.id, row);
    stores.spells.tables.durations.insert(
        91701,
        mangos_spells::entry::DurationEntry {
            duration: 0,
            duration_per_level: 0,
            max_duration: 0,
        },
    );
    let mut summon = gate_spell(91973);
    let mut sfx = fx1(effect::SUMMON_TOTEM_SLOT1, 6, 0);
    sfx.misc_value = 91709;
    summon.effects[0] = sfx;
    stores.spells.spells.insert(summon.id, summon);
    let mut tot_info = CreatureInfo {
        entry: 91709,
        creature_type: CREATURE_TYPE_BEAST,
        display_id: [100, 0, 0, 0],
        display_probability: [100, 0, 0, 0],
        display_total_probability: 100,
        ..Default::default()
    };
    tot_info.spells[0] = 91960;
    let mut templates: Vec<CreatureInfo> = stores
        .creature_templates
        .iter()
        .map(|(_, info)| info.clone())
        .collect();
    templates.push(tot_info);
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(templates);
    let mut fix = setup_with_stores(stores, 54902);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    let summon_entry = fix.stores.spells.get(91973).cloned().expect("91973 row");
    fix.map.summon_totem_effect(p1, 60, &summon_entry, 0, None);
    let totem = fix.map.unit_base(p1).expect("caster base").totem_slots[0];
    assert!(!totem.is_empty(), "precondition: totem summoned");
    set_unit_life(&mut fix.map, totem, true, 10, 100, 100, 0, false).expect("totem life");
    fix.map.tick(100, 100, 0);
    let held = fix.map.aura_holders(totem).len();
    eprintln!("549b totem passive holders after tick => {held}");
    assert_eq!(
        held, 1,
        "WANT post-fix: totem passive timer-0 exception holds on the real totem path; NOW (RED): missing"
    );
}

/// JEF-550: expire-mode retain-combo-points removal — ONLY aura 148
/// (`Aura::HandleAuraRetainComboPoints`, `SpellAuras.cpp:5530-5546`)
/// subtracts its own amount when the holder expires by time
/// (`AURA_REMOVE_BY_EXPIRE`), Real + player target + combo target
/// set. The banked HoT-full-clear premise was oracle-false and is
/// rejected: no generic HoT-expiry clear exists (C++ clears combo
/// points only on death/duel/finish paths). Staging: 5 combo points
/// plus a short 148 holder (amount 2) on the combo holder, tick past
/// expiry — WANT combo points 5-2=3 (partial, never a full clear);
/// NOW (RED) it never runs (points stay 5).
#[test]
fn probe_tmr_550_expire_combo() {
    use mangos_spells::defines::effect;
    let mut stores = trace_stores();
    let mut row = gate_spell(91959);
    row.duration_index = 91707;
    let mut fx = fx1(effect::APPLY_AURA, 6, 0);
    // 148 = retain-combo-points (no Rust aura id yet; `combo.rs:20`
    // records the removal gate written with the literal).
    fx.apply_aura_name = 148;
    row.effects[0] = fx;
    stores.spells.spells.insert(row.id, row);
    stores.spells.tables.durations.insert(
        91707,
        mangos_spells::entry::DurationEntry {
            duration: 1000,
            duration_per_level: 0,
            max_duration: 1000,
        },
    );
    let mut fix = setup_with_stores(stores, 55001);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 5000, 5000, 0, false).expect("victim life");
    fix.map.add_combo_points(p1, p2, 5);
    assert_eq!(fix.map.combo_points(p1), 5, "precondition: 5 combo points");
    let entry = fix.stores.spells.get(91959).cloned().expect("91959 row");
    fix.map.apply_spell_aura(
        p1,
        &entry,
        p1,
        None,
        [Some(2), None, None],
        false,
        false,
        [false; 3],
    );
    assert_eq!(
        fix.map.aura_holders(p1).len(),
        1,
        "precondition: 148 holder applied"
    );
    fix.map.tick(2000, 2000, 0);
    let held = fix.map.aura_holders(p1).len();
    let points = fix.map.combo_points(p1);
    eprintln!("550 holders after expiry => {held}, combo points => {points}");
    assert_eq!(held, 0, "precondition: holder expired");
    assert_eq!(
        points, 3,
        "WANT post-fix: expire-mode 148 removal subtracts its own amount (5-2); NOW (RED): never runs"
    );
}

// ===== COMPILE-FAIL legs (staged LAST per run order). Both reference
// missing runtime APIs; the compiler errors are the RED evidence. =====

/// JEF-492 Opt-3 scalar (RED-before was the E0599 below, kept quoted;
/// the `tick_attack_timers` name is retired — decrement rides the
/// existing melee-tick path `update_ai`, `Unit.cpp:303-310`): the ranged
/// slot counts down in the same tick and resets from the ranged
/// attack-time field (`Unit.h:421` + `Unit.cpp:501` net to the field).
#[test]
fn probe_tmr_492_ranged_tick() {
    // RED-before evidence (captured pre-fix, not re-captured):
    // error[E0599]: no method named `tick_attack_timers` found for
    // struct `map::Map` in the current scope.
    // Opt-3 resolution: no `tick_attack_timers` API — the ranged slot
    // decrements inline in `update_ai` with the melee pair.
    let mut fix = setup(49201);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    fix.map
        .unit_base_mut(p1)
        .expect("base")
        .values()
        .set_f32(offsets::UNIT_FIELD_RANGEDATTACKTIME, 2000.0);
    fix.map.unit_base_mut(p1).expect("base").attack_timers = [0, 1000];
    fix.map.unit_base_mut(p1).expect("base").ranged_attack_timer = 2000;
    assert!(
        !fix.map.is_ranged_attack_ready(p1),
        "precondition: ranged slot unready at 2000"
    );
    fix.map.update_ai(2);
    assert_eq!(
        fix.map.unit_base(p1).expect("base").ranged_attack_timer,
        1998,
        "unhasted: ranged 2000 ticks to 1998 in the melee tick"
    );
    assert_eq!(
        fix.map.unit_base(p1).expect("base").attack_timers,
        [0, 998],
        "same tick still decrements the melee pair"
    );
    fix.map
        .unit_base_mut(p1)
        .expect("base")
        .values()
        .set_f32(offsets::UNIT_FIELD_RANGEDATTACKTIME, 1500.0);
    fix.map.reset_ranged_attack_timer(p1);
    assert_eq!(
        fix.map.unit_base(p1).expect("base").ranged_attack_timer,
        1500,
        "hasted: reset reads the ranged attack-time field"
    );
    assert!(
        !fix.map.is_ranged_attack_ready(p1),
        "hasted reset leaves the slot unready"
    );
    fix.map.unit_base_mut(p1).expect("base").ranged_attack_timer = 0;
    assert!(
        fix.map.is_ranged_attack_ready(p1),
        "zero ranged slot reads ready"
    );
    eprintln!("492 ranged tick GREEN: 2000->1998 same-tick, reset 1500, ready gate");
}

/// JEF-494: extra-attack queue + drain (`Unit.cpp:284-301`,
/// `Unit.h:902` + `:1023-1026`). Staging: p1 on p2 (parked
/// duel). WANT: (a) one queued extra attack drains as exactly
/// one extra BASE swing, then the queue resets to 0 and the
/// main timer resets (the normal swing for this tick is
/// preempted, as the oracle's `ResetAttackTimer` sizing
/// preempts it); (b) an off-hand-only tick never drains the
/// queue (one LEFTSWING, queue still 1); (c) a queued pair
/// drains as exactly two extra BASE swings with no recursive
/// drain, then resets. NOW (RED pre-fix): no `queue_extra_attack`
/// API — error[E0599], evidence preserved in the comments below.
#[test]
fn probe_tmr_494_extra_attack() {
    // RED evidence (captured pre-fix):
    // error[E0599]: no method named `queue_extra_attack` found for
    // struct `map::Map` in the current scope
    //  --> crates/mangos-map/src/gate_trace_tests.rs:13881:13
    //  fix.map.queue_extra_attack(p1, 1);
    // WANT post-fix: the queue API exists and the queued extras drain.
    use crate::inventory::{BAG_MAIN, INVENTORY_SLOT_ITEM_START, InvPos, SLOT_OFF_HAND};
    let mut stores = trace_stores();
    stores
        .item_prototypes
        .insert_for_tests(t1kh_weapon(91781, 7, 22, 1500));
    let mut fix = setup_with_stores(stores, 49401);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 500, 500, 0, false).expect("attacker life");
    set_unit_life(&mut fix.map, p2, true, 60, 5000, 5000, 0, false).expect("victim life");
    fix.map.attack_start(p1, p2);
    let _ = fix.map.drain_events();
    let count_swings = |fix: &mut Fixture, to: ObjectGuid| {
        fix.map
            .drain_events()
            .iter()
            .filter(|e| {
                matches!(&e, crate::map::MapEvent::Packet { to: dest, packet }
                    if *dest == to && packet.opcode() == op::SMSG_ATTACKERSTATEUPDATE)
            })
            .count()
    };
    // (a) queue one: exactly one extra BASE swing, then reset.
    fix.map.queue_extra_attack(p1, 1);
    fix.map.unit_base_mut(p1).expect("base").attack_timers = [0, 9999];
    fix.map.update_melee_attacking(p1);
    let swings = count_swings(&mut fix, p1);
    eprintln!("494 leg-a swings => {swings}");
    assert_eq!(
        swings, 1,
        "WANT post-fix: drain fires exactly one extra BASE swing"
    );
    assert_eq!(
        fix.map.unit_base(p1).expect("base").extra_attacks,
        0,
        "WANT post-fix: queue resets after the drain"
    );
    assert_eq!(
        fix.map.unit_base(p1).expect("base").attack_timers[0],
        2000,
        "WANT post-fix: BASE timer resets (normal swing preempted)"
    );
    // (b) off-hand-only tick never drains: equip the offhand, queue
    // one, leave the main timer unready.
    set_class(&mut fix, p1, 8);
    t1kh_skill(&mut fix, 43);
    fix.map.player_mut(p1).expect("caster").can_dual_wield = true;
    fix.map
        .player_mut(p1)
        .expect("caster")
        .deferred
        .inventory
        .push(t1kh_bag_row(7152, 91781, INVENTORY_SLOT_ITEM_START));
    let _ = fix.map.drain_events();
    fix.map
        .auto_equip_item(p1, InvPos::new(BAG_MAIN, INVENTORY_SLOT_ITEM_START));
    assert_eq!(
        t1kh_slot_occupant(&fix, SLOT_OFF_HAND),
        Some(7152),
        "weapon landed in offhand (staging pin)"
    );
    assert!(fix.map.have_offhand_weapon(p1), "staging: p1 dual-wields");
    let _ = fix.map.drain_events();
    fix.map.queue_extra_attack(p1, 1);
    fix.map.unit_base_mut(p1).expect("base").attack_timers = [9999, 0];
    fix.map.update_melee_attacking(p1);
    let swings = count_swings(&mut fix, p1);
    eprintln!("494 leg-b swings => {swings}");
    assert_eq!(
        swings, 1,
        "WANT post-fix: off-hand tick swings once without draining"
    );
    assert_eq!(
        fix.map.unit_base(p1).expect("base").extra_attacks,
        1,
        "WANT post-fix: off-hand swing leaves the queue queued"
    );
    // (c) queued pair drains as exactly two extras, no recursion.
    fix.map.queue_extra_attack(p1, 1);
    fix.map.unit_base_mut(p1).expect("base").attack_timers = [0, 1500];
    fix.map.update_melee_attacking(p1);
    let swings = count_swings(&mut fix, p1);
    eprintln!("494 leg-c swings => {swings}");
    assert_eq!(
        swings, 2,
        "WANT post-fix: queued pair drains as exactly two extra BASE swings"
    );
    assert_eq!(
        fix.map.unit_base(p1).expect("base").extra_attacks,
        0,
        "WANT post-fix: queue resets after the pair drain"
    );
}

/// JEF-543 arm 1 (EXC-TMR-7): a swing attempt at an unfaced victim
/// with ready timers is denied/suppressed. Staging: duel park
/// (attacker (0,0,10) facing +x toward victim (5,0,10)), timers
/// [0,0], no off-hand. Faced control must swing once; turned away
/// (attacker o=PI, same positions, 2D distance 5.0 > 1.4 with the
/// victim outside the 2*PI/3 front arc, `Unit.cpp:369-373`) must
/// not swing and must push the ready timer out (`DelayAutoAttacks`,
/// `:378-386` + `BAD_FACING` arm `:438-444`), mirroring the JEF-496
/// reach arm. WANT post-fix: 0 swings, timer >= 100. NOW (RED):
/// swings land regardless of facing.
#[test]
fn probe_543a_facing_gate() {
    let mut fix = setup(54301);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("attacker life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    fix.map.attack_start(p1, p2);
    fix.map.unit_base_mut(p1).expect("base").attack_timers = [0, 0];
    let _ = fix.map.drain_events();
    // Faced control: attacker faces +x toward the victim.
    // Broadcast fans one packet out per recipient, so count the
    // attacker-directed packet only (494 precedent).
    fix.map.update_melee_attacking(p1);
    let faced_swings = fix
        .map
        .drain_events()
        .iter()
        .filter(|e| {
            matches!(&e, crate::map::MapEvent::Packet { to: dest, packet }
                if *dest == p1 && packet.opcode() == op::SMSG_ATTACKERSTATEUPDATE)
        })
        .count();
    eprintln!("543a faced swings => {faced_swings}");
    assert_eq!(faced_swings, 1, "precondition: faced in-reach swing lands");
    // Unfaced: same positions, attacker turned to PI (away).
    fix.map
        .teleport_unit_within_map(p1, Position::new(0.0, 0.0, 10.0, orient(true)));
    fix.map
        .teleport_unit_within_map(p2, Position::new(5.0, 0.0, 10.0, orient(true)));
    fix.map.unit_base_mut(p1).expect("base").attack_timers = [0, 0];
    let _ = fix.map.drain_events();
    fix.map.update_melee_attacking(p1);
    let events = fix.map.drain_events();
    let swings = events
        .iter()
        .filter(|e| {
            matches!(&e, crate::map::MapEvent::Packet { to: dest, packet }
                if *dest == p1 && packet.opcode() == op::SMSG_ATTACKERSTATEUPDATE)
        })
        .count();
    let timers = fix.map.unit_base(p1).expect("base").attack_timers;
    eprintln!("543a unfaced swings => {swings}, timers => {timers:?}");
    assert_eq!(
        swings, 0,
        "WANT post-fix: unfaced swing suppressed (Unit.cpp:369-373 BAD_FACING); NOW (RED): swings land regardless of facing"
    );
    assert!(
        timers[0] >= 100,
        "WANT post-fix: unfaced swing pushes timers to >=100 (DelayAutoAttacks :378-386); got {timers:?}"
    );
}

// ---------------------------------------------------------------------------
// Aura II triage legs (uncommitted, coordinator-scheduled). Ignored banked
// probes; RED = gap live in this tree. Fixers adopt.
// ---------------------------------------------------------------------------

/// Shared staging: negative `MAGIC` `DoT` victim aura (dispellable on a
/// friendly victim: positive(false) != friendly(true)).
fn a2_dot_aura(id: u32) -> SpellEntry {
    let mut va = gate_spell(id);
    va.effects[0] = fx1(effect::APPLY_AURA, 6, 1);
    va.effects[0].apply_aura_name = aura_type::PERIODIC_DAMAGE;
    va.effects[0].base_points = 10;
    va.dispel = 1; // MAGIC
    va
}

/// Shared staging: DISPEL cast (mirrors 91989: school 1, UNIT pair).
fn a2_dispel_spell(id: u32, misc: i32, base_points: i32) -> SpellEntry {
    let mut row = gate_spell(id);
    row.school = 1;
    row.mechanic = 1;
    row.effects[0] = fx1(effect::DISPEL, 25, 0);
    row.effects[0].misc_value = misc;
    row.effects[0].base_points = base_points;
    row
}

/// AURA2-TRIAGE 482 arm 1: zero-count clamp. Oracle clamps 0->1
/// (SpellEffects.cpp:2443-2444). Staging: count-0 MAGIC dispel over one
/// dispellable holder; oracle removes it.
#[test]
fn probe_a2_482_dispel_zero_clamps() {
    let mut stores = trace_stores();
    stores.spells.spells.insert(91811, a2_dot_aura(91811));
    stores
        .spells
        .spells
        .insert(91901, a2_dispel_spell(91901, 1, 0));
    let mut fix = setup_with_stores(stores, 48201);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91901);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let va = fix
        .map
        .stores
        .spells
        .get(91811)
        .cloned()
        .expect("victim aura");
    fix.map.apply_spell_aura(
        p1,
        &va,
        p2,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    assert_eq!(
        fix.map.aura_holders(p2).len(),
        1,
        "precondition: victim holds one dispellable aura"
    );
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91901,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    assert_eq!(outcome, CastOutcome::Started, "count-0 dispel must start");
    let _ = fix.map.drain_events();
    // NOTE: cast is instant-ish in harness; the dispel executes on completion.
    // If the harness defers execution, this leg needs a tick before asserting.
    eprintln!("482-clamp holders-after={}", fix.map.aura_holders(p2).len());
    assert_eq!(
        fix.map.aura_holders(p2).len(),
        0,
        "count-0 dispel must clamp to 1 and strip the holder"
    );
}

/// 482 arms 2-3 staging: negative dispellable aura with an
/// explicit dispel type, aura kind, and spell family.
fn a2_fam_aura(
    id: u32,
    dispel: u32,
    aura_name: u32,
    base_points: i32,
    fam: u32,
    fam_flags: u64,
) -> SpellEntry {
    let mut va = a2_dot_aura(id);
    va.dispel = dispel;
    va.effects[0].apply_aura_name = aura_name;
    va.effects[0].base_points = base_points;
    va.spell_family_name = fam;
    va.spell_family_flags = fam_flags;
    va
}

/// AURA2-TRIAGE 482 arm 2: resist consumes the loop attempt.
/// Oracle (`SpellEffects.cpp:2445-2469`) decrements the pick
/// before the roll, so a resisted first pick spends the single
/// attempt and the second candidate survives. Staging: two
/// MAGIC candidates, the first resisted by a 200-point
/// `RESIST_DISPEL_CHANCE` mod, dispel count 1 — both holders
/// must survive.
#[test]
fn probe_a2_482_dispel_resist_consumes_attempt() {
    let mut stores = trace_stores();
    stores.spells.spells.insert(
        91815,
        a2_fam_aura(91815, 1, aura_type::PERIODIC_DAMAGE, 10, 7, 0x1),
    );
    stores.spells.spells.insert(
        91816,
        a2_fam_aura(91816, 1, aura_type::MOD_DECREASE_SPEED, -30, 7, 0x2),
    );
    let mut modsrc = gate_spell(91818);
    modsrc.spell_family_name = 7;
    modsrc.effects[0] = fx1(effect::APPLY_AURA, 6, 1);
    modsrc.effects[0].item_type = 0x1;
    stores.spells.spells.insert(91818, modsrc);
    stores
        .spells
        .spells
        .insert(91904, a2_dispel_spell(91904, 1, 1));
    let mut fix = setup_with_stores(stores, 48204);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91904);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    // 200-point resist-dispel mod on the aura caster, matching
    // the first dot's family only (flags 0x1 vs 0x2).
    {
        let mut holder = AuraHolder::new(91818, p1, 60, -1, true, false);
        holder.effects[0] = Some(AuraEffectState {
            aura_type: aura_type::ADD_FLAT_MODIFIER,
            amount: 200,
            base_points: 0,
            period_ms: 0,
            periodic_timer: 0,
            periodic_ticks: 0,
            misc_value: spellmod::RESIST_DISPEL_CHANCE as i32,
            mod_charges: 0,
        });
        fix.map.unit_base_mut(p1).expect("unit").auras.push(holder);
    }
    let first = fix
        .map
        .stores
        .spells
        .get(91815)
        .cloned()
        .expect("first aura");
    fix.map.apply_spell_aura(
        p1,
        &first,
        p2,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    let second = fix
        .map
        .stores
        .spells
        .get(91816)
        .cloned()
        .expect("second aura");
    fix.map.apply_spell_aura(
        p1,
        &second,
        p2,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    assert_eq!(
        fix.map.aura_holders(p2).len(),
        2,
        "precondition: victim holds two dispellable auras"
    );
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91904,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    assert_eq!(outcome, CastOutcome::Started, "count-1 dispel must start");
    let _ = fix.map.drain_events();
    eprintln!(
        "482-resist holders-after={}",
        fix.map.aura_holders(p2).len()
    );
    let ids: Vec<u32> = fix
        .map
        .aura_holders(p2)
        .iter()
        .map(|h| h.spell_id)
        .collect();
    assert_eq!(
        ids,
        vec![91815, 91816],
        "resisted first pick must consume the attempt; both holders survive"
    );
}

/// AURA2-TRIAGE 482 arm 3: `DISPEL_ALL` covers MAGIC/CURSE/
/// DISEASE/POISON only (`DISPEL_ALL_MASK`, SpellDefines.h:687).
/// Staging: one MAGIC + one STEALTH (type 5) holder, ALL dispel
/// count 5 — MAGIC lands, STEALTH survives.
#[test]
fn probe_a2_482_dispel_all_mask_narrow() {
    let mut stores = trace_stores();
    stores.spells.spells.insert(
        91819,
        a2_fam_aura(91819, 1, aura_type::PERIODIC_DAMAGE, 10, 0, 0),
    );
    stores.spells.spells.insert(
        91820,
        a2_fam_aura(91820, 5, aura_type::MOD_DECREASE_SPEED, -30, 0, 0),
    );
    stores
        .spells
        .spells
        .insert(91905, a2_dispel_spell(91905, -1, 5));
    let mut fix = setup_with_stores(stores, 48205);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91905);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let magic = fix
        .map
        .stores
        .spells
        .get(91819)
        .cloned()
        .expect("magic aura");
    fix.map.apply_spell_aura(
        p1,
        &magic,
        p2,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    let stealth = fix
        .map
        .stores
        .spells
        .get(91820)
        .cloned()
        .expect("stealth aura");
    fix.map.apply_spell_aura(
        p1,
        &stealth,
        p2,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    assert_eq!(
        fix.map.aura_holders(p2).len(),
        2,
        "precondition: victim holds two auras"
    );
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91905,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    assert_eq!(outcome, CastOutcome::Started, "all-dispel must start");
    let _ = fix.map.drain_events();
    eprintln!("482-mask holders-after={}", fix.map.aura_holders(p2).len());
    let ids: Vec<u32> = fix
        .map
        .aura_holders(p2)
        .iter()
        .map(|h| h.spell_id)
        .collect();
    assert_eq!(
        ids,
        vec![91820],
        "ALL mask must strip MAGIC but keep the STEALTH holder"
    );
}

/// AURA2-TRIAGE 537 arm 2: dispel stack narrowness. Oracle removes one
/// stack via `RemoveAuraHolderDueToSpellByDispel` (stack 3 -> 2, holder
/// survives). Staging: stacking `DoT` dosed to 3, dispel count 1.
#[test]
fn probe_a2_537_dispel_stack_narrow() {
    let mut stores = trace_stores();
    let mut st = a2_dot_aura(91812);
    st.stack_amount = 5;
    stores.spells.spells.insert(91812, st);
    stores
        .spells
        .spells
        .insert(91902, a2_dispel_spell(91902, 1, 1));
    let mut fix = setup_with_stores(stores, 48202);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91902);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    let st_spell = fix
        .map
        .stores
        .spells
        .get(91812)
        .cloned()
        .expect("stacking aura");
    for _ in 0..3 {
        fix.map.apply_spell_aura(
            p1,
            &st_spell,
            p2,
            None,
            [None, None, None],
            false,
            false,
            [false; 3],
        );
    }
    assert_eq!(
        fix.map.aura_holders(p2).len(),
        1,
        "precondition: one holder"
    );
    assert_eq!(
        fix.map.aura_holders(p2)[0].stack,
        3,
        "precondition: dosed to 3"
    );
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91902,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    assert_eq!(outcome, CastOutcome::Started, "count-1 dispel must start");
    let _ = fix.map.drain_events();
    let holders = fix.map.aura_holders(p2);
    eprintln!(
        "537-narrow holders-after={} stack-after={}",
        holders.len(),
        holders.first().map_or(0, |h| h.stack)
    );
    assert_eq!(
        holders.len(),
        1,
        "count-1 dispel must spare the holder (stack 3 -> 2)"
    );
    assert_eq!(
        holders.first().map_or(0, |h| h.stack),
        2,
        "count-1 dispel removes one stack (3 -> 2)"
    );
}

/// AURA2-TRIAGE 541: dispel selection order. Oracle picks urand (+ charm
/// priority); Rust walks stored order. Staging: two dispellable holders,
/// count 1 — documents which strips.
#[test]
#[ignore = "aura2-triage: 541 dispel order"]
fn probe_a2_541_dispel_order_documents() {
    let mut stores = trace_stores();
    stores.spells.spells.insert(91813, a2_dot_aura(91813));
    stores.spells.spells.insert(91814, a2_dot_aura(91814));
    stores
        .spells
        .spells
        .insert(91903, a2_dispel_spell(91903, 1, 1));
    let mut fix = setup_with_stores(stores, 48203);
    let p1 = fix.p1;
    let p2 = fix.p2;
    fix.map.now_ms = 0;
    park_duel(&mut fix, p1, p2);
    set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
    set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
    set_class(&mut fix, p1, 8);
    teach_only(&mut fix, p1, 91903);
    set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
    for id in [91813, 91814] {
        let va = fix.map.stores.spells.get(id).cloned().expect("victim aura");
        fix.map.apply_spell_aura(
            p1,
            &va,
            p2,
            None,
            [None, None, None],
            false,
            false,
            [false; 3],
        );
    }
    assert_eq!(
        fix.map.aura_holders(p2).len(),
        2,
        "precondition: two holders"
    );
    let _ = fix.map.drain_events();
    let outcome = fix.map.cast_spell(
        p1,
        91903,
        CastTarget::Unit(p2),
        CastOptions {
            ..Default::default()
        },
    );
    assert_eq!(outcome, CastOutcome::Started, "count-1 dispel must start");
    let _ = fix.map.drain_events();
    let holders = fix.map.aura_holders(p2);
    eprintln!(
        "541-order survivors={:?}",
        holders.iter().map(|h| h.spell_id).collect::<Vec<_>>()
    );
    assert_eq!(
        holders.len(),
        1,
        "count-1 dispel must strip exactly one holder"
    );
}

// ---------------------------------------------------------------------------
// 482 TAIL legs (fix-482tail, own hunk). RED-first: both fail pre-fix.
// Banked a2_480/533/534/536/537/541 stay ignored for their fixers.
// ---------------------------------------------------------------------------

/// Shared staging: positive `MAGIC` buff victim aura (skipped on a
/// friendly victim by the faction rule: positive(true) == friendly(true)).
fn tail_pos_aura(id: u32) -> SpellEntry {
    let mut va = gate_spell(id);
    va.effects[0] = fx1(effect::APPLY_AURA, 1, 0);
    va.effects[0].apply_aura_name = aura_type::MOD_STAT;
    va.effects[0].base_points = 10;
    va.dispel = 1; // MAGIC
    va
}

/// 482 TAIL arm 4: Shield Slam 50% gate (`SpellEffects.cpp:2391-2393`).
/// Staging: one dispellable `MAGIC` holder + a Shield-Slam-family dispel
/// (family 4, `CF_WARRIOR_SHIELD_SLAM` bit 32), count 1, over 20 seeded
/// fixtures. Pre-fix the gate is absent so all 20 strip; post-fix the
/// oracle coin skips some (survivors > 0).
#[test]
fn probe_482tail_shield_slam_gate() {
    let mut stripped = 0usize;
    let mut survived = 0usize;
    for n in 0..20u32 {
        let mut stores = trace_stores();
        stores.spells.spells.insert(91831, a2_dot_aura(91831));
        let mut dsp = a2_dispel_spell(91931, 1, 1);
        dsp.spell_family_name = 4; // SPELLFAMILY_WARRIOR
        dsp.spell_family_flags = 1u64 << 32; // CF_WARRIOR_SHIELD_SLAM
        stores.spells.spells.insert(91931, dsp);
        let mut fix = setup_with_stores(stores, 48231 + u64::from(n));
        let p1 = fix.p1;
        let p2 = fix.p2;
        fix.map.now_ms = 0;
        park_duel(&mut fix, p1, p2);
        set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
        set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
        set_class(&mut fix, p1, 8);
        teach_only(&mut fix, p1, 91931);
        set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
        let va = fix
            .map
            .stores
            .spells
            .get(91831)
            .cloned()
            .expect("victim aura");
        fix.map.apply_spell_aura(
            p1,
            &va,
            p2,
            None,
            [None, None, None],
            false,
            false,
            [false; 3],
        );
        let _ = fix.map.drain_events();
        let outcome = fix.map.cast_spell(
            p1,
            91931,
            CastTarget::Unit(p2),
            CastOptions {
                ..Default::default()
            },
        );
        assert_eq!(outcome, CastOutcome::Started, "shield-slam dispel starts");
        let _ = fix.map.drain_events();
        if fix.map.aura_holders(p2).is_empty() {
            stripped += 1;
        } else {
            survived += 1;
        }
    }
    eprintln!("482tail-slam stripped={stripped} survived={survived}");
    assert!(
        survived > 0,
        "Shield Slam gate must skip some dispels (oracle 50% at :2391-2393); stripped all 20"
    );
}

/// 482 TAIL arm 5: spellstone bypasses the faction rule
/// (`SpellEffects.cpp:2400-2403`: `WARLOCK`/`SPELLSTONE` sets
/// `checkFaction = false`, so the positive==friendly skip is gone).
/// Staging: friendly victim (both players) with a POSITIVE `MAGIC` holder;
/// a plain dispel skips it while the spellstone dispel strips it.
#[test]
fn probe_482tail_spellstone_bypasses_faction() {
    // Control leg: plain dispel must leave the positive holder alone.
    {
        let mut stores = trace_stores();
        stores.spells.spells.insert(91832, tail_pos_aura(91832));
        stores
            .spells
            .spells
            .insert(91932, a2_dispel_spell(91932, 1, 1));
        let mut fix = setup_with_stores(stores, 48232);
        let p1 = fix.p1;
        let p2 = fix.p2;
        fix.map.now_ms = 0;
        park_duel(&mut fix, p1, p2);
        set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
        set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
        set_class(&mut fix, p1, 8);
        teach_only(&mut fix, p1, 91932);
        set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
        let va = fix
            .map
            .stores
            .spells
            .get(91832)
            .cloned()
            .expect("victim aura");
        fix.map.apply_spell_aura(
            p1,
            &va,
            p2,
            None,
            [None, None, None],
            false,
            false,
            [false; 3],
        );
        assert_eq!(
            fix.map.aura_holders(p2).len(),
            1,
            "precondition: positive holder lands"
        );
        let _ = fix.map.drain_events();
        let outcome = fix.map.cast_spell(
            p1,
            91932,
            CastTarget::Unit(p2),
            CastOptions {
                ..Default::default()
            },
        );
        assert_eq!(outcome, CastOutcome::Started, "plain dispel starts");
        let _ = fix.map.drain_events();
        assert_eq!(
            fix.map.aura_holders(p2).len(),
            1,
            "plain dispel must spare a positive holder on a friendly victim"
        );
    }
    // Spellstone leg: the same holder must go.
    {
        let mut stores = trace_stores();
        stores.spells.spells.insert(91832, tail_pos_aura(91832));
        let mut stone = a2_dispel_spell(91933, 1, 1);
        stone.spell_family_name = 5; // SPELLFAMILY_WARLOCK
        stone.spell_family_flags = 1u64 << 17; // CF_WARLOCK_SPELLSTONE
        stores.spells.spells.insert(91933, stone);
        let mut fix = setup_with_stores(stores, 48233);
        let p1 = fix.p1;
        let p2 = fix.p2;
        fix.map.now_ms = 0;
        park_duel(&mut fix, p1, p2);
        set_unit_life(&mut fix.map, p1, true, 60, 100, 100, 0, false).expect("caster life");
        set_unit_life(&mut fix.map, p2, true, 10, 100, 100, 0, false).expect("victim life");
        set_class(&mut fix, p1, 8);
        teach_only(&mut fix, p1, 91933);
        set_pools(&mut fix.map, p1, 0, 100, 100, 100, 100).expect("pools");
        let va = fix
            .map
            .stores
            .spells
            .get(91832)
            .cloned()
            .expect("victim aura");
        fix.map.apply_spell_aura(
            p1,
            &va,
            p2,
            None,
            [None, None, None],
            false,
            false,
            [false; 3],
        );
        assert_eq!(
            fix.map.aura_holders(p2).len(),
            1,
            "precondition: positive holder lands"
        );
        let _ = fix.map.drain_events();
        let outcome = fix.map.cast_spell(
            p1,
            91933,
            CastTarget::Unit(p2),
            CastOptions {
                ..Default::default()
            },
        );
        assert_eq!(outcome, CastOutcome::Started, "spellstone dispel starts");
        let _ = fix.map.drain_events();
        eprintln!(
            "482tail-stone holders-after={}",
            fix.map.aura_holders(p2).len()
        );
        assert_eq!(
            fix.map.aura_holders(p2).len(),
            0,
            "spellstone must strip a positive holder on a friendly victim (:2400-2403)"
        );
    }
}
