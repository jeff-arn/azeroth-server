//! Loot trace DRT (JEF-353 slice t17w): replays `lean/goldens/loot.jsonl`
//! through the real `Map` loot handlers and diffs every verdict, state
//! projection, and loot packet against the Lean fold.
//!
//! Conventions (mirror the emitter contract):
//! - Guids are trace-local tags (`cidx`/`gidx`/`bidx`/player `idx`); the
//!   harness maps each tag to a real guid created at fixture setup.
//! - Every random roll is an explicit golden input. Gen-bearing steps
//!   seed-search `WorldRng` (combat-oracle pattern): the test rebuilds
//!   the draw program from the fixture rows plus the golden outcome
//!   (unique itemids per template make attribution exact), finds the
//!   first seed whose mirror draws match (same-side chances, exact
//!   picks, same-bucket group walks), reseeds the map, runs the real
//!   handler, and diffs. Golden `used_*` counts must equal the rebuilt
//!   program length (consumption canary).
//! - Hash-ordered Rust collections (`allowed_looters`, money `near`
//!   sets, broadcast targets) compare as sorted sets.
//! - `copen` kind 0 routes through the real `handle_loot` (dispatch
//!   pin); kinds 1/2 call `open_creature_loot_window` directly (the
//!   spell-effect pre-gates are seam, out of scope).
//! - View packets compare field-wise (wire, gold, slots with display
//!   ids and slot types); error/echo/countdown packets compare bytes.
//!
//! Honest gaps (see also the slice handoff):
//! - Multi-corpse timeouts: `update_loot_rolls` iterates a `HashMap`, so
//!   dice order across corpses is nondeterministic. Traces sweep one
//!   corpse per timeout step.
//! - Mixed-threshold windows: the allowed[0] threshold read is
//!   hash-order dependent. Traces use uniform thresholds.
//! - Item-container loot (U1): the `take`/`money` item arms and
//!   remainder-autostore are not traced.
//! - Count draws at no-draw `urand` slots (max<=min): Rust consumes no
//!   draw while Lean consumes one scripted pick; the golden value there
//!   is unwitnessed (the outcome count still diffs).
//! - The insignia level factor is libm `powf`; the golden hardcodes
//!   nautilus bits and the test cross-checks within 1e-6 relative.
//! - Skill-up rolls, decay timers, event scripts, chest close
//!   animations: outside loot state, never invoked.

// Single-letter bindings (`t` trace, `e` error closure, `p`/`c`/`g`
// fixture tags) mirror the golden JSON keys across every dispatch
// arm; renaming them per function would obscure the mapping.
#![allow(clippy::many_single_char_names)]

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

use mangos_db::character_load::{CharacterLoad, CharacterRow};
use mangos_entities::player::{MAX_MONEY_AMOUNT, MaterializeInputs, Player, RestRates};
use mangos_entities::unit::DeathState;
use mangos_guid::{HighGuid, ObjectGuid};
use mangos_world_data::loot::{LootRng, LootStore, LootStoreItem};

use crate::WorldRng;
use crate::map::{Map, MapConfig, MapEvent};
use crate::stores::WorldStores;

const EXPECTED_TRACES: usize = 112;
const EXPECTED_STEPS: usize = 609;

// --- Minimal JSON (schema has no floats; f32 travels as bits) ---

#[derive(Clone, Debug)]
enum Json {
    Null,
    Bool(bool),
    Num(i64),
    Str(String),
    Arr(Vec<Json>),
    Obj(BTreeMap<String, Json>),
}

fn parse_line(line: &str) -> Result<Json, String> {
    let bytes = line.as_bytes();
    let mut pos = 0usize;
    let val = parse_value(bytes, &mut pos)?;
    skip_ws(bytes, &mut pos);
    if pos != bytes.len() {
        return Err(format!("trailing bytes at {pos}"));
    }
    Ok(val)
}

fn skip_ws(bytes: &[u8], pos: &mut usize) {
    while *pos < bytes.len() && matches!(bytes[*pos], b' ' | b'\t' | b'\n' | b'\r') {
        *pos += 1;
    }
}

#[allow(clippy::too_many_lines)]
fn parse_value(bytes: &[u8], pos: &mut usize) -> Result<Json, String> {
    skip_ws(bytes, pos);
    if *pos >= bytes.len() {
        return Err("unexpected end".to_owned());
    }
    match bytes[*pos] {
        b'{' => {
            *pos += 1;
            let mut obj = BTreeMap::new();
            skip_ws(bytes, pos);
            if *pos < bytes.len() && bytes[*pos] == b'}' {
                *pos += 1;
                return Ok(Json::Obj(obj));
            }
            loop {
                skip_ws(bytes, pos);
                let Json::Str(key) = parse_value(bytes, pos)? else {
                    return Err("non-string key".to_owned());
                };
                skip_ws(bytes, pos);
                if *pos >= bytes.len() || bytes[*pos] != b':' {
                    return Err("expected :".to_owned());
                }
                *pos += 1;
                let val = parse_value(bytes, pos)?;
                obj.insert(key, val);
                skip_ws(bytes, pos);
                if *pos >= bytes.len() {
                    return Err("unterminated object".to_owned());
                }
                if bytes[*pos] == b'}' {
                    *pos += 1;
                    return Ok(Json::Obj(obj));
                }
                if bytes[*pos] != b',' {
                    return Err("expected ,".to_owned());
                }
                *pos += 1;
            }
        }
        b'[' => {
            *pos += 1;
            let mut arr = Vec::new();
            skip_ws(bytes, pos);
            if *pos < bytes.len() && bytes[*pos] == b']' {
                *pos += 1;
                return Ok(Json::Arr(arr));
            }
            loop {
                arr.push(parse_value(bytes, pos)?);
                skip_ws(bytes, pos);
                if *pos >= bytes.len() {
                    return Err("unterminated array".to_owned());
                }
                if bytes[*pos] == b']' {
                    *pos += 1;
                    return Ok(Json::Arr(arr));
                }
                if bytes[*pos] != b',' {
                    return Err("expected ,".to_owned());
                }
                *pos += 1;
            }
        }
        b'"' => {
            *pos += 1;
            let mut out = String::new();
            loop {
                if *pos >= bytes.len() {
                    return Err("unterminated string".to_owned());
                }
                match bytes[*pos] {
                    b'"' => {
                        *pos += 1;
                        return Ok(Json::Str(out));
                    }
                    b'\\' => {
                        *pos += 1;
                        if *pos >= bytes.len() {
                            return Err("bad escape".to_owned());
                        }
                        let e = bytes[*pos];
                        *pos += 1;
                        match e {
                            b'"' => out.push('"'),
                            b'\\' => out.push('\\'),
                            b'n' => out.push('\n'),
                            b't' => out.push('\t'),
                            b'r' => out.push('\r'),
                            _ => return Err(format!("bad escape \\{e}")),
                        }
                    }
                    c => {
                        out.push(c as char);
                        *pos += 1;
                    }
                }
            }
        }
        b't' if bytes[*pos..].starts_with(b"true") => {
            *pos += 4;
            Ok(Json::Bool(true))
        }
        b'f' if bytes[*pos..].starts_with(b"false") => {
            *pos += 5;
            Ok(Json::Bool(false))
        }
        b'n' if bytes[*pos..].starts_with(b"null") => {
            *pos += 4;
            Ok(Json::Null)
        }
        b'-' | b'0'..=b'9' => {
            let start = *pos;
            if bytes[*pos] == b'-' {
                *pos += 1;
            }
            while *pos < bytes.len() && bytes[*pos].is_ascii_digit() {
                *pos += 1;
            }
            if *pos < bytes.len()
                && (bytes[*pos] == b'.' || bytes[*pos] == b'e' || bytes[*pos] == b'E')
            {
                return Err("float in schema".to_owned());
            }
            let s = std::str::from_utf8(&bytes[start..*pos]).map_err(|e| e.to_string())?;
            s.parse::<i64>()
                .map(Json::Num)
                .map_err(|e| format!("bad num {s}: {e}"))
        }
        c => Err(format!("unexpected byte {c}")),
    }
}

type Obj = BTreeMap<String, Json>;
/// Swept windows by guid: (slot, golden window, holder label).
type SweptWin = Vec<(ObjectGuid, Vec<(u32, Obj, String)>)>;
/// Roll-update frames by (guid, slot): (voter, count, choice).
type RollFrames = HashMap<(u64, u32), Vec<(u32, u8, u8)>>;
/// Roll-won packets by (guid, slot): (winner, count, choice, dests).
type WonByKey = HashMap<(u64, u32), (u32, u8, u8, Vec<u32>)>;

fn get<'a>(obj: &'a Obj, key: &str) -> Result<&'a Json, String> {
    obj.get(key).ok_or_else(|| format!("missing {key}"))
}

fn as_obj<'a>(v: &'a Json, what: &str) -> Result<&'a Obj, String> {
    match v {
        Json::Obj(o) => Ok(o),
        _ => Err(format!("{what} not an object")),
    }
}

fn as_arr<'a>(v: &'a Json, what: &str) -> Result<&'a Vec<Json>, String> {
    match v {
        Json::Arr(a) => Ok(a),
        _ => Err(format!("{what} not an array")),
    }
}

fn as_u32(v: &Json, what: &str) -> Result<u32, String> {
    match v {
        Json::Num(n) if *n >= 0 => u32::try_from(*n).map_err(|_| format!("{what} out of range")),
        _ => Err(format!("{what} not a u32")),
    }
}

fn as_i64(v: &Json, what: &str) -> Result<i64, String> {
    match v {
        Json::Num(n) => Ok(*n),
        _ => Err(format!("{what} not a number")),
    }
}

fn as_usize(v: &Json, what: &str) -> Result<usize, String> {
    Ok(as_u32(v, what)? as usize)
}

fn as_bool(v: &Json, what: &str) -> Result<bool, String> {
    match v {
        Json::Bool(b) => Ok(*b),
        _ => Err(format!("{what} not a bool")),
    }
}

fn as_str<'a>(v: &'a Json, what: &str) -> Result<&'a str, String> {
    match v {
        Json::Str(s) => Ok(s),
        _ => Err(format!("{what} not a string")),
    }
}

fn as_u32_list(v: &Json, what: &str) -> Result<Vec<u32>, String> {
    as_arr(v, what)?.iter().map(|e| as_u32(e, what)).collect()
}

fn as_bool_list(v: &Json, what: &str) -> Result<Vec<bool>, String> {
    as_arr(v, what)?.iter().map(|e| as_bool(e, what)).collect()
}

fn as_f32_bits(v: &Json, what: &str) -> Result<u32, String> {
    let o = as_obj(v, what)?;
    as_u32(get(o, "bits")?, what)
}

fn f32_of(v: &Json, what: &str) -> Result<f32, String> {
    Ok(f32::from_bits(as_f32_bits(v, what)?))
}

// --- Golden loading ---

fn oracle_path() -> PathBuf {
    if let Ok(path) = std::env::var("AZEROTH_ORACLE_BIN") {
        return PathBuf::from(path);
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../lean/.lake/build/bin/oracle")
}

// --- Fixture ---

#[derive(Clone, Debug)]
struct FxPlayer {
    idx: usize,
    low: u32,
    race: u32,
    cls: u32,
    level: u32,
    group: Option<u32>,
    method: u8,
    threshold: u8,
    master: u32,
    pos: (f32, f32, f32),
    money: u32,
}

#[derive(Clone, Debug)]
struct FxSpawn {
    idx: usize,
    _spawn: u32,
    entry: u32,
    loot: u32,
    gold_min: u32,
    gold_max: u32,
    pick: u32,
    skin: u32,
    ctype: u32,
    level: u32,
    rank: u32,
    static1: u32,
    pos: (f32, f32, f32),
}

#[derive(Clone, Debug)]
struct FxGo {
    idx: usize,
    entry: u32,
    gotype: u32,
    data: Vec<u32>,
    min_money: u32,
    max_money: u32,
    pos: (f32, f32, f32),
    spawned_default: bool,
    respawn_delay: u32,
    loot_state: u8,
    owner: u32,
}

#[derive(Clone, Debug)]
struct FxBones {
    idx: usize,
    low: u32,
    owner: u32,
    pos: (f32, f32, f32),
}

#[derive(Clone, Debug)]
struct FxProto {
    id: u32,
    quality: u32,
    flags: u32,
    start_quest: u32,
    cls_mask: u32,
    race_mask: u32,
    max_count: u32,
    stackable: u32,
    display: u32,
    extra: u32,
}

#[derive(Clone, Debug)]
struct FxTemplate {
    store: u32,
    loot: u32,
    item: u32,
    chance: f32,
    minref: i32,
    group: u32,
    quest: bool,
    max: u32,
    cond: u32,
}

#[derive(Clone, Debug)]
struct FxQuest {
    id: u32,
    req: [u32; 4],
    count: [u32; 4],
}

#[derive(Clone, Debug, Default)]
struct Fx {
    players: Vec<FxPlayer>,
    spawns: Vec<FxSpawn>,
    gos: Vec<FxGo>,
    bones: Vec<FxBones>,
    protos: Vec<FxProto>,
    quests: Vec<FxQuest>,
    qstatus: Vec<(usize, u32, u32)>,
    conds: Vec<(u32, u32, u32)>,
    templates: Vec<FxTemplate>,
    pets: Vec<(u32, u32)>,
    maps: Vec<(u32, u32)>,
    disabled: Vec<u32>,
}

fn parse_pos(v: &Json, what: &str) -> Result<(f32, f32, f32), String> {
    let o = as_obj(v, what)?;
    Ok((
        f32_of(get(o, "x")?, what)?,
        f32_of(get(o, "y")?, what)?,
        f32_of(get(o, "z")?, what)?,
    ))
}

#[allow(clippy::too_many_lines)]
fn parse_fx(fx: &Obj) -> Result<Fx, String> {
    let mut out = Fx::default();
    for p in as_arr(get(fx, "players")?, "players")? {
        let o = as_obj(p, "player")?;
        let group = as_i64(get(o, "group")?, "group")?;
        out.players.push(FxPlayer {
            idx: as_usize(get(o, "idx")?, "idx")?,
            low: as_u32(get(o, "low")?, "low")?,
            race: as_u32(get(o, "race")?, "race")?,
            cls: as_u32(get(o, "cls")?, "cls")?,
            level: as_u32(get(o, "level")?, "level")?,
            group: if group < 0 { None } else { Some(group as u32) },
            method: as_u32(get(o, "method")?, "method")? as u8,
            threshold: as_u32(get(o, "threshold")?, "threshold")? as u8,
            master: as_u32(get(o, "master")?, "master")?,
            pos: parse_pos(get(o, "pos")?, "pos")?,
            money: as_u32(get(o, "money")?, "money")?,
        });
    }
    for s in as_arr(get(fx, "spawns")?, "spawns")? {
        let o = as_obj(s, "spawn")?;
        out.spawns.push(FxSpawn {
            idx: as_usize(get(o, "idx")?, "idx")?,
            _spawn: as_u32(get(o, "spawn")?, "spawn")?,
            entry: as_u32(get(o, "entry")?, "entry")?,
            loot: as_u32(get(o, "loot")?, "loot")?,
            gold_min: as_u32(get(o, "gold_min")?, "gold_min")?,
            gold_max: as_u32(get(o, "gold_max")?, "gold_max")?,
            pick: as_u32(get(o, "pick")?, "pick")?,
            skin: as_u32(get(o, "skin")?, "skin")?,
            ctype: as_u32(get(o, "ctype")?, "ctype")?,
            level: as_u32(get(o, "level")?, "level")?,
            rank: as_u32(get(o, "rank")?, "rank")?,
            static1: as_u32(get(o, "static1")?, "static1")?,
            pos: parse_pos(get(o, "pos")?, "pos")?,
        });
    }
    for g in as_arr(get(fx, "gos")?, "gos")? {
        let o = as_obj(g, "go")?;
        out.gos.push(FxGo {
            idx: as_usize(get(o, "idx")?, "idx")?,
            entry: as_u32(get(o, "entry")?, "entry")?,
            gotype: as_u32(get(o, "gotype")?, "gotype")?,
            data: as_u32_list(get(o, "data")?, "data")?,
            min_money: as_u32(get(o, "min_money")?, "min_money")?,
            max_money: as_u32(get(o, "max_money")?, "max_money")?,
            pos: parse_pos(get(o, "pos")?, "pos")?,
            spawned_default: as_bool(get(o, "spawned_default")?, "spawned_default")?,
            respawn_delay: as_u32(get(o, "respawn_delay")?, "respawn_delay")?,
            loot_state: as_u32(get(o, "loot_state")?, "loot_state")? as u8,
            owner: as_u32(get(o, "owner")?, "owner")?,
        });
    }
    for b in as_arr(get(fx, "bones")?, "bones")? {
        let o = as_obj(b, "bones")?;
        out.bones.push(FxBones {
            idx: as_usize(get(o, "idx")?, "idx")?,
            low: as_u32(get(o, "low")?, "low")?,
            owner: as_u32(get(o, "owner")?, "owner")?,
            pos: parse_pos(get(o, "pos")?, "pos")?,
        });
    }
    for p in as_arr(get(fx, "protos")?, "protos")? {
        let o = as_obj(p, "proto")?;
        out.protos.push(FxProto {
            id: as_u32(get(o, "id")?, "id")?,
            quality: as_u32(get(o, "quality")?, "quality")?,
            flags: as_u32(get(o, "flags")?, "flags")?,
            start_quest: as_u32(get(o, "start_quest")?, "start_quest")?,
            cls_mask: as_u32(get(o, "cls_mask")?, "cls_mask")?,
            race_mask: as_u32(get(o, "race_mask")?, "race_mask")?,
            max_count: as_u32(get(o, "max_count")?, "max_count")?,
            extra: as_u32(get(o, "extra")?, "extra")?,
            stackable: as_u32(get(o, "stackable")?, "stackable")?,
            display: as_u32(get(o, "display")?, "display")?,
        });
    }
    for q in as_arr(get(fx, "quests")?, "quests")? {
        let o = as_obj(q, "quest")?;
        let mut req = [0u32; 4];
        let mut count = [0u32; 4];
        for (i, (r, c)) in [("r1", "c1"), ("r2", "c2"), ("r3", "c3"), ("r4", "c4")]
            .iter()
            .enumerate()
        {
            req[i] = as_u32(get(o, r)?, r)?;
            count[i] = as_u32(get(o, c)?, c)?;
        }
        out.quests.push(FxQuest {
            id: as_u32(get(o, "id")?, "id")?,
            req,
            count,
        });
    }
    for q in as_arr(get(fx, "qstatus")?, "qstatus")? {
        let o = as_obj(q, "qstatus")?;
        out.qstatus.push((
            as_usize(get(o, "player")?, "player")?,
            as_u32(get(o, "quest")?, "quest")?,
            as_u32(get(o, "status")?, "status")?,
        ));
    }
    for c in as_arr(get(fx, "conds")?, "conds")? {
        let o = as_obj(c, "cond")?;
        out.conds.push((
            as_u32(get(o, "id")?, "id")?,
            as_u32(get(o, "ctype")?, "ctype")?,
            as_u32(get(o, "team")?, "team")?,
        ));
    }
    for t in as_arr(get(fx, "templates")?, "templates")? {
        let o = as_obj(t, "template")?;
        out.templates.push(FxTemplate {
            store: as_u32(get(o, "store")?, "store")?,
            loot: as_u32(get(o, "loot")?, "loot")?,
            item: as_u32(get(o, "item")?, "item")?,
            chance: f32_of(get(o, "chance")?, "chance")?,
            minref: as_i64(get(o, "minref")?, "minref")? as i32,
            group: as_u32(get(o, "group")?, "group")?,
            quest: as_bool(get(o, "quest")?, "quest")?,
            max: as_u32(get(o, "max")?, "max")?,
            cond: as_u32(get(o, "cond")?, "cond")?,
        });
    }
    for p in as_arr(get(fx, "pets")?, "pets")? {
        let o = as_obj(p, "pet")?;
        out.pets.push((
            as_u32(get(o, "low")?, "low")?,
            as_u32(get(o, "owner")?, "owner")?,
        ));
    }
    for m in as_arr(get(fx, "maps")?, "maps")? {
        let o = as_obj(m, "map")?;
        out.maps.push((
            as_u32(get(o, "id")?, "id")?,
            as_u32(get(o, "mtype")?, "mtype")?,
        ));
    }
    out.disabled = as_u32_list(get(fx, "disabled")?, "disabled")?;
    // Index sanity: tags address rows positionally.
    for (i, p) in out.players.iter().enumerate() {
        if p.idx != i {
            return Err(format!("player idx {} at position {i}", p.idx));
        }
    }
    for (i, s) in out.spawns.iter().enumerate() {
        if s.idx != i {
            return Err(format!("spawn idx {} at position {i}", s.idx));
        }
    }
    for (i, g) in out.gos.iter().enumerate() {
        if g.idx != i {
            return Err(format!("go idx {} at position {i}", g.idx));
        }
    }
    // Unique itemids per template keep golden attribution exact.
    let mut seen = HashSet::new();
    for t in &out.templates {
        if t.item != 0 && !seen.insert((t.store, t.loot, t.item)) {
            return Err(format!(
                "duplicate item {} in store {} loot {}",
                t.item, t.store, t.loot
            ));
        }
    }
    Ok(out)
}

// --- Harness context ---

struct Ctx {
    map: Map,
    fx: Fx,
    players: Vec<ObjectGuid>,
    creatures: Vec<ObjectGuid>,
    gos: Vec<ObjectGuid>,
    bones: Vec<ObjectGuid>,
    pins: HashMap<String, u32>,
    seeds: HashMap<String, u64>,
    left: HashMap<usize, Player>,
    /// One-step fence: ((win kind, win id), model `loot_id`,
    /// rust `loot_id`) for the fish zone-fallback `loot_id`
    /// divergence (JEF-361): Rust records the subzone while
    /// the model records the chosen (zone) template. Armed
    /// by `do_fishopen`, consumed by `do_step`.
    loot_id_fence: Option<((u32, usize), u32, u32)>,
}

fn pin(ctx: &mut Ctx, name: &str) {
    *ctx.pins.entry(name.to_owned()).or_insert(0) += 1;
}

fn as_u64(v: &Json, what: &str) -> Result<u64, String> {
    match v {
        Json::Num(n) => u64::try_from(*n).map_err(|_| format!("{what} not u64: {n}")),
        _ => Err(format!("{what} not num")),
    }
}

fn player_guid(ctx: &Ctx, idx: usize, what: &str) -> Result<ObjectGuid, String> {
    ctx.players
        .get(idx)
        .copied()
        .ok_or_else(|| format!("{what}: no player {idx}"))
}

fn creature_guid(ctx: &Ctx, idx: usize, what: &str) -> Result<ObjectGuid, String> {
    ctx.creatures
        .get(idx)
        .copied()
        .ok_or_else(|| format!("{what}: no creature {idx}"))
}

fn go_guid(ctx: &Ctx, idx: usize, what: &str) -> Result<ObjectGuid, String> {
    ctx.gos
        .get(idx)
        .copied()
        .ok_or_else(|| format!("{what}: no go {idx}"))
}

fn bones_guid(ctx: &Ctx, idx: usize, what: &str) -> Result<ObjectGuid, String> {
    ctx.bones
        .get(idx)
        .copied()
        .ok_or_else(|| format!("{what}: no bones {idx}"))
}

// --- Stores ---

fn test_infos() -> mangos_world_data::player_info::PlayerInfos {
    use mangos_world_data::player_info::{
        PlayerClassLevelInfo, PlayerCreateInfo, PlayerInfos, PlayerLevelInfo,
    };
    let mk_create = || PlayerCreateInfo {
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
        60,
        HashMap::from([
            ((1, 1), mk_create()),
            ((2, 1), mk_create()),
            ((1, 2), mk_create()),
        ]),
        HashMap::from([
            (
                1,
                vec![
                    PlayerClassLevelInfo {
                        basehealth: 100,
                        basemana: 100
                    };
                    60
                ],
            ),
            (
                2,
                vec![
                    PlayerClassLevelInfo {
                        basehealth: 100,
                        basemana: 100
                    };
                    60
                ],
            ),
        ]),
        HashMap::from([
            ((1, 1), vec![PlayerLevelInfo { stats: [20; 5] }; 60]),
            ((2, 1), vec![PlayerLevelInfo { stats: [20; 5] }; 60]),
            ((1, 2), vec![PlayerLevelInfo { stats: [20; 5] }; 60]),
        ]),
        vec![400; 61],
    )
}

// Fixture ids/teams are small by construction; the stores take `i32`.
#[allow(clippy::too_many_lines)]
#[allow(clippy::cast_possible_wrap)]
fn build_stores(fx: &Fx, t: &str) -> Result<WorldStores, String> {
    use mangos_world_data::areas::AreaStore;
    use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
    use mangos_world_data::gameobject_template::{GameObjectInfo, GameObjectTemplates};
    use mangos_world_data::item_prototype::ItemPrototype;
    use mangos_world_data::quest_template::{QuestTemplate, QuestTemplates};
    let mut stores = WorldStores::empty();
    stores.player_infos = test_infos();
    // Loot stores (reference disables rates, matching the emitter).
    let mut by_store: HashMap<u32, Vec<(u32, LootStoreItem)>> = HashMap::new();
    for row in &fx.templates {
        by_store.entry(row.store).or_default().push((
            row.loot,
            LootStoreItem {
                itemid: row.item,
                chance: row.chance,
                mincount_or_ref: row.minref,
                group: row.group as u8,
                needs_quest: row.quest,
                maxcount: row.max as u8,
                condition_id: row.cond as u16,
            },
        ));
    }
    for (id, rows) in by_store {
        let store = LootStore::from_fixtures_for_tests(rows, id != 3);
        match id {
            0 => stores.loot.creature = store,
            1 => stores.loot.gameobject = store,
            2 => stores.loot.fishing = store,
            3 => stores.loot.reference = store,
            4 => stores.loot.disenchant = store,
            5 => stores.loot.skinning = store,
            6 => stores.loot.pickpocketing = store,
            7 => stores.loot.mail = store,
            other => return Err(format!("{t}: bad store {other}")),
        }
    }
    for m in &fx.disabled {
        stores.loot.disabled_maps.insert(*m);
    }
    for p in &fx.protos {
        stores.item_prototypes.insert_for_tests(ItemPrototype {
            item_id: p.id,
            quality: p.quality,
            flags: p.flags,
            start_quest: p.start_quest,
            allowable_class: p.cls_mask,
            allowable_race: p.race_mask,
            max_count: p.max_count,
            stackable: p.stackable,
            display_id: p.display,
            extra_flags: p.extra,
            ..Default::default()
        });
    }
    // Creature templates, one per distinct entry (same-entry spawns
    // must agree; the emitter reads per-spawn, Rust per-template).
    let mut entries: HashMap<u32, &FxSpawn> = HashMap::new();
    for s in &fx.spawns {
        if let Some(prev) = entries.insert(s.entry, s) {
            if prev.loot != s.loot
                || prev.pick != s.pick
                || prev.skin != s.skin
                || prev.ctype != s.ctype
                || prev.gold_min != s.gold_min
                || prev.gold_max != s.gold_max
                || prev.rank != s.rank
                || prev.static1 != s.static1
            {
                return Err(format!("{t}: entry {} differs across spawns", s.entry));
            }
        }
    }
    let mut cinfos = Vec::new();
    for s in entries.values() {
        cinfos.push(CreatureInfo {
            entry: s.entry,
            name: format!("Trace{}", s.entry),
            faction: 35,
            creature_type: s.ctype,
            unit_class: 1,
            display_id: [49, 0, 0, 0],
            display_probability: [100, 0, 0, 0],
            display_total_probability: 100,
            loot_id: s.loot,
            pickpocket_loot_id: s.pick,
            skinning_loot_id: s.skin,
            gold_min: s.gold_min,
            gold_max: s.gold_max,
            rank: s.rank,
            static_flags1: s.static1,
            ..Default::default()
        });
    }
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(cinfos);
    let mut gentries: HashMap<u32, &FxGo> = HashMap::new();
    for g in &fx.gos {
        if let Some(prev) = gentries.insert(g.entry, g) {
            if prev.gotype != g.gotype
                || prev.data != g.data
                || prev.min_money != g.min_money
                || prev.max_money != g.max_money
            {
                return Err(format!("{t}: go entry {} differs across rows", g.entry));
            }
        }
    }
    let mut ginfos = Vec::new();
    for g in gentries.values() {
        let mut data = [0i32; 24];
        for (i, w) in g.data.iter().enumerate().take(24) {
            data[i] = *w as i32;
        }
        ginfos.push(GameObjectInfo {
            id: g.entry,
            go_type: g.gotype,
            display_id: 49,
            name: format!("TraceGo{}", g.entry),
            data,
            min_money_loot: g.min_money,
            max_money_loot: g.max_money,
            ..Default::default()
        });
    }
    stores.gameobject_templates = GameObjectTemplates::from_entries_for_tests(ginfos);
    // Creature spawn rows (spawn ids 4200+ are trace-local).
    {
        use mangos_world_data::spawns::{CreatureSpawn, SpawnData};
        let mut rows = Vec::new();
        for s in &fx.spawns {
            let mut row = CreatureSpawn::default();
            row.creature_id[0] = s.entry;
            row.position = mangos_world_data::spawns::WorldLocation {
                map_id: 0,
                x: s.pos.0,
                y: s.pos.1,
                z: s.pos.2,
                o: 0.0,
            };
            row.spawntimesecsmin = 30;
            row.spawntimesecsmax = 30;
            rows.push((4200 + s.idx as u32, row));
        }
        stores.spawns = SpawnData::from_creatures_for_tests(rows);
    }
    // Display addon for the trace creature display (reach reads).
    {
        use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons};
        stores.display_addons =
            DisplayInfoAddons::from_creature_addons_for_tests(vec![CreatureDisplayInfoAddon {
                display_id: 49,
                bounding_radius: 0.5,
                combat_reach: 1.5,
                speed_walk: 2.5,
                speed_run: 7.0,
                gender: 0,
                display_id_other_gender: 0,
            }]);
    }
    stores.quest_templates =
        QuestTemplates::from_entries(fx.quests.iter().map(|q| QuestTemplate {
            entry: q.id,
            req_item_ids: q.req,
            req_item_counts: q.count,
            ..Default::default()
        }));
    for (id, ctype, team) in &fx.conds {
        stores.scripts.conditions.insert(
            *id,
            mangos_scripts_engine::Condition {
                entry: *id,
                cond_type: *ctype as i32,
                values: [*team as i32, 0, 0, 0],
                flags: 0,
            },
        );
    }
    if !fx.maps.is_empty() {
        return Err(format!("{t}: non-default maps out of scope"));
    }
    // Areas install separately (see build_areas).
    stores.areas = AreaStore::from_entries_for_tests(vec![]);
    Ok(stores)
}

fn build_areas(fx: &Obj) -> Result<Vec<mangos_world_data::areas::AreaEntry>, String> {
    use mangos_world_data::areas::AreaEntry;
    let mut out = Vec::new();
    for a in as_arr(get(fx, "areas")?, "areas")? {
        let o = as_obj(a, "area")?;
        out.push(AreaEntry {
            id: as_u32(get(o, "id")?, "id")?,
            map_id: 0,
            zone_id: as_u32(get(o, "zone")?, "zone")?,
            explore_flag: as_u32(get(o, "flag")?, "flag")?,
            flags: 0,
            area_level: 10,
            team: 7,
            liquid_type: 0,
        });
    }
    Ok(out)
}

// --- Map + entities ---

fn test_load(
    guid: u32,
    race: u32,
    class: u32,
    level: u32,
    money: u32,
    pos: (f32, f32, f32),
) -> CharacterLoad {
    let mut load = CharacterLoad {
        row: CharacterRow {
            guid,
            account: 42,
            name: format!("Trace{guid}"),
            race: race as u8,
            class: class as u8,
            gender: 0,
            level: level as u8,
            xp: 0,
            money,
            rest_bonus: 0.0,
            skin: 1,
            face: 2,
            hair_style: 3,
            hair_color: 4,
            facial_hair: 5,
            bank_bag_slots: 0,
            character_flags: 0,
            position_x: pos.0,
            position_y: pos.1,
            position_z: pos.2,
            map: 0,
            orientation: 0.0,
            known_taxi_mask: String::new(),
            played_time_total: 60,
            played_time_level: 60,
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
            world_phase_mask: 0,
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
    };
    let _ = &mut load;
    load
}

fn materialize_fx(p: &FxPlayer, infos: &mangos_world_data::player_info::PlayerInfos) -> Player {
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
    Player::materialize(
        test_load(p.low, p.race, p.cls, p.level, p.money, p.pos),
        &inputs,
    )
    .expect("materialize")
}

// Fixture delays/statuses are small; the engine fields are `i32`.
#[allow(clippy::too_many_lines)]
#[allow(clippy::cast_possible_wrap)]
fn setup_trace(
    fx: &Fx,
    areas: Vec<mangos_world_data::areas::AreaEntry>,
    t: &str,
) -> Result<Ctx, String> {
    let mut stores = build_stores(fx, t)?;
    stores.areas = mangos_world_data::areas::AreaStore::from_entries_for_tests(areas);
    let stores = Arc::new(stores);
    let infos = test_infos();
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(7),
    );
    map.now_ms = 0;
    map.now_unix = 1_800_000_000;
    let respawns = mangos_world_data::spawn_support::RespawnTimes::default();
    let mut ctx = Ctx {
        map,
        fx: fx.clone(),
        players: Vec::new(),
        creatures: Vec::new(),
        gos: Vec::new(),
        bones: Vec::new(),
        pins: HashMap::new(),
        left: HashMap::new(),
        seeds: HashMap::new(),
        loot_id_fence: None,
    };
    for p in &fx.players {
        let guid = ObjectGuid::new(HighGuid::PLAYER, p.low);
        ctx.map
            .add_player(materialize_fx(p, &infos), &respawns, 1_800_000_000, 0);
        {
            let e = ctx
                .map
                .players
                .get_mut(&guid)
                .ok_or("add_player lost player")?;
            e.player.group_id = p.group;
            e.player.group_loot_method = p.method;
            e.player.group_loot_threshold = p.threshold;
            e.player.group_loot_master_low = p.master;
            e.player.unit.world.position =
                mangos_movement::movement_info::Position::new(p.pos.0, p.pos.1, p.pos.2, 0.0);
        }
        ctx.players.push(guid);
    }
    for s in &fx.spawns {
        let guid = ctx
            .map
            .spawn_creature(4200 + s.idx as u32, &respawns)
            .ok_or_else(|| format!("{t}: spawn {} failed", s.idx))?;
        {
            use mangos_protocol::update_field_table::offsets;
            let c = ctx
                .map
                .creatures
                .get_mut(&guid)
                .ok_or("spawn lost creature")?;
            c.info.creature_type = s.ctype;
            c.unit.world.position =
                mangos_movement::movement_info::Position::new(s.pos.0, s.pos.1, s.pos.2, 0.0);
            c.unit
                .world
                .object
                .values_mut()
                .set_u32(offsets::UNIT_FIELD_LEVEL, s.level);
        }
        ctx.creatures.push(guid);
    }
    for g in &fx.gos {
        let pos = mangos_movement::movement_info::Position::new(g.pos.0, g.pos.1, g.pos.2, 0.0);
        let guid = ctx
            .map
            .create_dynamic_gameobject(g.entry, pos, [0.0; 4])
            .ok_or_else(|| format!("{t}: go entry {} create failed", g.entry))?;
        {
            let go = ctx.map.gameobjects.get_mut(&guid).ok_or("go lost")?;
            go.spawned_by_default = g.spawned_default;
            go.respawn_delay_time = g.respawn_delay as i32;
            if g.owner != 0 {
                use mangos_protocol::update_field_table::offsets;
                let owner = ctx
                    .players
                    .iter()
                    .find(|p| p.counter() == g.owner)
                    .copied()
                    .ok_or_else(|| format!("{t}: go owner low {} missing", g.owner))?;
                go.world
                    .object
                    .values_mut()
                    .set_guid(offsets::OBJECT_FIELD_CREATED_BY, owner);
            }
        }
        ctx.map.go_runtime.insert(
            guid,
            crate::gameobjects::GoRuntime {
                loot_state: g.loot_state,
                ..crate::gameobjects::GoRuntime::default()
            },
        );
        ctx.gos.push(guid);
    }
    for b in &fx.bones {
        use mangos_entities::corpse::{Corpse, CorpseAppearance, CorpseType};
        let owner = if b.owner == 0 {
            ObjectGuid::EMPTY
        } else {
            ctx.players
                .iter()
                .find(|p| p.counter() == b.owner)
                .copied()
                .ok_or_else(|| format!("{t}: bones owner low {} missing", b.owner))?
        };
        let pos = mangos_movement::movement_info::Position::new(b.pos.0, b.pos.1, b.pos.2, 0.0);
        let corpse = Corpse::create(
            b.low,
            0,
            0,
            owner,
            CorpseType::Bones,
            pos,
            &CorpseAppearance::default(),
            0,
        );
        let guid = corpse.guid();
        ctx.map.add_corpse(corpse);
        ctx.bones.push(guid);
    }
    for (low, owner) in &fx.pets {
        use mangos_guid::HighGuid as H;
        let pet = ObjectGuid::new(H::PET, *low);
        let owner_guid = ctx
            .players
            .iter()
            .find(|p| p.counter() == *owner)
            .copied()
            .ok_or_else(|| format!("{t}: pet owner low {owner} missing"))?;
        ctx.map.pets.insert(
            pet,
            crate::pets::PetState {
                owner: owner_guid,
                pet_number: *low,
                pet_type: 1,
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
                enabled: true,
            },
        );
    }
    // Fixture quest statuses (foldInit loads them too).
    for (pidx, quest, status) in &fx.qstatus {
        let guid = player_guid(&ctx, *pidx, t)?;
        let e = ctx.map.players.get_mut(&guid).ok_or("qstatus player")?;
        e.player.set_quest_status(*quest, *status as i32);
    }
    Ok(ctx)
}

#[test]
fn loot_trace_stub() {
    let _ = EXPECTED_TRACES + EXPECTED_STEPS;
}

// --- Guid resolution (fixture idx -> live guid) ---

fn win_guid(ctx: &Ctx, kind: u32, id: usize, t: &str) -> Result<ObjectGuid, String> {
    match kind {
        0 => creature_guid(ctx, id, t),
        1 => go_guid(ctx, id, t),
        2 => bones_guid(ctx, id, t),
        k => Err(format!("{t}: bad window kind {k}")),
    }
}

fn win_id_of(ctx: &Ctx, guid: ObjectGuid) -> Option<(u32, usize)> {
    if let Some(i) = ctx.creatures.iter().position(|g| *g == guid) {
        return Some((0, i));
    }
    if let Some(i) = ctx.gos.iter().position(|g| *g == guid) {
        return Some((1, i));
    }
    if let Some(i) = ctx.bones.iter().position(|g| *g == guid) {
        return Some((2, i));
    }
    None
}

// Owned `msg`: 200+ call sites pass `format!(...)` temporaries; borrowing
// would sprinkle `&` at every site for no test-harness gain.
#[allow(clippy::needless_pass_by_value)]
fn err(t: &str, step: usize, msg: String) -> String {
    format!("{t} s{step}: {msg}")
}

// --- Projection compare: golden `lean` state block vs live `Map` ---

fn check_slot_item(exp: &Obj, got: &crate::loot::LootSlotItem, what: &str) -> Result<(), String> {
    let id = as_u32(get(exp, "id")?, "id")?;
    if id != got.itemid {
        return Err(format!("{what}: id {id} != {}", got.itemid));
    }
    let count = as_u32(get(exp, "count")?, "count")?;
    if count != u32::from(got.count) {
        return Err(format!("{what}: count {count} != {}", got.count));
    }
    let cond = as_u32(get(exp, "cond")?, "cond")?;
    if cond != u32::from(got.condition_id) {
        return Err(format!("{what}: cond {cond} != {}", got.condition_id));
    }
    for (k, g) in [
        ("quest", got.needs_quest),
        ("ffa", got.freeforall),
        ("looted", got.is_looted),
        ("blocked", got.is_blocked),
        ("counted", got.is_counted),
        ("under", got.is_underthreshold),
    ] {
        let e = as_bool(get(exp, k)?, k)?;
        if e != g {
            return Err(format!("{what}: {k} {e} != {g}"));
        }
    }
    let owner = as_u32(get(exp, "owner")?, "owner")?;
    let got_owner = if got.loot_owner.is_empty() {
        0
    } else {
        got.loot_owner.counter()
    };
    if owner != got_owner {
        return Err(format!("{what}: owner {owner} != {got_owner}"));
    }
    Ok(())
}

fn check_marks(
    exp: &Vec<Json>,
    got: &HashMap<u32, Vec<crate::loot::LootQuestMark>>,
    what: &str,
) -> Result<(), String> {
    let mut exp_map: HashMap<u32, Vec<(u32, bool)>> = HashMap::new();
    for m in exp {
        let o = as_obj(m, "markrow")?;
        let p = as_u32(get(o, "player")?, "player")?;
        let mut v = Vec::new();
        for q in as_arr(get(o, "marks")?, "marks")? {
            let qo = as_obj(q, "mark")?;
            v.push((
                as_u32(get(qo, "idx")?, "idx")?,
                as_bool(get(qo, "looted")?, "looted")?,
            ));
        }
        exp_map.insert(p, v);
    }
    if exp_map.len() != got.len() {
        return Err(format!(
            "{what}: {} players != {}",
            exp_map.len(),
            got.len()
        ));
    }
    for (p, marks) in got {
        let e = exp_map
            .get(p)
            .ok_or_else(|| format!("{what}: extra player {p}"))?;
        if e.len() != marks.len() {
            return Err(format!(
                "{what}: player {p} {} marks != {}",
                e.len(),
                marks.len()
            ));
        }
        for (i, (m, g)) in e.iter().zip(marks.iter()).enumerate() {
            if m.0 != u32::from(g.index) || m.1 != g.is_looted {
                return Err(format!(
                    "{what}: player {p} mark {i} {m:?} != ({},{})",
                    g.index, g.is_looted
                ));
            }
        }
    }
    Ok(())
}

fn check_rolls(exp: &[Json], got: &[crate::loot::LootRoll], what: &str) -> Result<(), String> {
    if exp.len() != got.len() {
        return Err(format!("{what}: {} rolls != {}", exp.len(), got.len()));
    }
    for (i, (e, g)) in exp.iter().zip(got.iter()).enumerate() {
        let o = as_obj(e, "roll")?;
        let w = format!("{what} roll {i}");
        if as_u32(get(o, "slot")?, "slot")? != u32::from(g.item_slot) {
            return Err(format!("{w}: slot"));
        }
        if as_u32(get(o, "item")?, "item")? != g.itemid {
            return Err(format!("{w}: item"));
        }
        if as_u32(get(o, "count")?, "count")? != u32::from(g.count) {
            return Err(format!("{w}: count"));
        }
        let votes = as_arr(get(o, "votes")?, "votes")?;
        let gv: Vec<(u32, u8)> = g.votes.iter().map(|(k, v)| (*k, *v)).collect();
        if votes.len() != gv.len() {
            return Err(format!("{w}: {} votes != {}", votes.len(), gv.len()));
        }
        for (ve, (low, ch)) in votes.iter().zip(gv.iter()) {
            let vo = as_obj(ve, "vote")?;
            if as_u32(get(vo, "voter")?, "voter")? != *low
                || as_u32(get(vo, "choice")?, "choice")? != u32::from(*ch)
            {
                return Err(format!("{w}: vote {ve:?} != ({low},{ch})"));
            }
        }
        for (k, g) in [
            ("need", g.total_need),
            ("greed", g.total_greed),
            ("pass", g.total_pass),
        ] {
            if as_u32(get(o, k)?, k)? != g {
                return Err(format!("{w}: {k}"));
            }
        }
        if as_u64(get(o, "deadline")?, "deadline")? != g.deadline_ms {
            return Err(format!("{w}: deadline"));
        }
    }
    Ok(())
}

#[allow(clippy::too_many_lines)]
fn check_loot_state(
    exp: &Obj,
    got: &crate::loot::LootState,
    what: &str,
    fence_loot_id: Option<(u32, u32)>,
) -> Result<(), String> {
    if as_u32(get(exp, "gold")?, "gold")? != got.gold {
        return Err(format!("{what}: gold"));
    }
    let items = as_arr(get(exp, "items")?, "items")?;
    if items.len() != got.items.len() {
        return Err(format!(
            "{what}: {} items != {}",
            items.len(),
            got.items.len()
        ));
    }
    for (i, (e, g)) in items.iter().zip(got.items.iter()).enumerate() {
        check_slot_item(as_obj(e, "item")?, g, &format!("{what} item {i}"))?;
    }
    let quest = as_arr(get(exp, "quest")?, "quest")?;
    if quest.len() != got.quest_items.len() {
        return Err(format!(
            "{what}: {} quest != {}",
            quest.len(),
            got.quest_items.len()
        ));
    }
    for (i, (e, g)) in quest.iter().zip(got.quest_items.iter()).enumerate() {
        check_slot_item(as_obj(e, "qitem")?, g, &format!("{what} quest {i}"))?;
    }
    if as_u32(get(exp, "unlooted")?, "unlooted")? != got.unlooted_count {
        return Err(format!("{what}: unlooted"));
    }
    if as_u32(get(exp, "team")?, "team")? != got.team {
        return Err(format!("{what}: team"));
    }
    let rr = as_u64(get(exp, "rr")?, "rr")?;
    let got_rr = if got.round_robin_player == 0 {
        0
    } else {
        u64::from(ObjectGuid::from_raw(got.round_robin_player).counter())
    };
    if rr != got_rr {
        return Err(format!("{what}: rr {rr} != {got_rr}"));
    }
    // Hash-ordered sets: compare sorted.
    let mut exp_allowed: Vec<u32> = Vec::new();
    for a in as_arr(get(exp, "allowed")?, "allowed")? {
        exp_allowed.push(as_u32(a, "al")?);
    }
    let mut got_allowed: Vec<u32> = got.allowed_looters.iter().map(|g| g.counter()).collect();
    exp_allowed.sort_unstable();
    got_allowed.sort_unstable();
    if exp_allowed != got_allowed {
        return Err(format!(
            "{what}: allowed {exp_allowed:?} != {got_allowed:?}"
        ));
    }
    let mut exp_looting: Vec<u32> = Vec::new();
    for a in as_arr(get(exp, "looting")?, "looting")? {
        exp_looting.push(as_u32(a, "lo")?);
    }
    let mut got_looting: Vec<u32> = got.players_looting.iter().map(|g| g.counter()).collect();
    exp_looting.sort_unstable();
    got_looting.sort_unstable();
    if exp_looting != got_looting {
        return Err(format!(
            "{what}: looting {exp_looting:?} != {got_looting:?}"
        ));
    }
    for (k, g) in [
        ("ffa_flag", got.has_ffa_quest_items),
        ("body", got.body_processed),
        ("skin", got.loot_for_skin),
        ("personal", got.personal),
    ] {
        if as_bool(get(exp, k)?, k)? != g {
            return Err(format!("{what}: {k}"));
        }
    }
    match fence_loot_id {
        // Fenced divergence, both sides pinned: the model
        // must record the chosen (zone) template and Rust
        // the subzone. Anything else fails loudly.
        Some((model_id, rust_id)) => {
            if as_u32(get(exp, "loot_id")?, "loot_id")? != model_id {
                return Err(format!("{what}: fence model loot_id"));
            }
            if got.loot_id != rust_id {
                return Err(format!("{what}: fence rust loot_id {}", got.loot_id));
            }
        }
        None => {
            if as_u32(get(exp, "loot_id")?, "loot_id")? != got.loot_id {
                return Err(format!("{what}: loot_id"));
            }
        }
    }
    check_rolls(as_arr(get(exp, "rolls")?, "rolls")?, &got.rolls, what)?;
    check_marks(
        as_arr(get(exp, "qmarks")?, "qmarks")?,
        &got.player_quest_items,
        &format!("{what} qmarks"),
    )?;
    check_marks(
        as_arr(get(exp, "fmarks")?, "fmarks")?,
        &got.player_ffa_items,
        &format!("{what} fmarks"),
    )?;
    check_marks(
        as_arr(get(exp, "cmarks")?, "cmarks")?,
        &got.player_cond_items,
        &format!("{what} cmarks"),
    )?;
    Ok(())
}

#[allow(clippy::too_many_lines)]
fn check_projection(
    ctx: &Ctx,
    t: &str,
    step: usize,
    lean: &Obj,
    fence: Option<((u32, usize), u32, u32)>,
) -> Result<(), String> {
    let e = |m: String| err(t, step, m);
    // loots
    let loots = as_arr(get(lean, "loots").map_err(&e)?, "loots").map_err(&e)?;
    let mut seen_wins: HashSet<(u32, usize)> = HashSet::new();
    for l in loots {
        let o = as_obj(l, "loot").map_err(&e)?;
        let w = as_obj(get(o, "win").map_err(&e)?, "win").map_err(&e)?;
        let kind = as_u32(get(w, "kind").map_err(&e)?, "kind").map_err(&e)?;
        let id = as_usize(get(w, "id").map_err(&e)?, "id").map_err(&e)?;
        let guid = win_guid(ctx, kind, id, t).map_err(&e)?;
        let st = ctx
            .map
            .loots
            .get(&guid)
            .ok_or_else(|| e(format!("win ({kind},{id}) missing")))?;
        let so = as_obj(get(o, "state").map_err(&e)?, "state").map_err(&e)?;
        let wfence = match fence {
            Some(((fk, fi), model_id, rust_id)) if fk == kind && fi == id => {
                Some((model_id, rust_id))
            }
            _ => None,
        };
        check_loot_state(so, st, &format!("win ({kind},{id})"), wfence).map_err(&e)?;
        seen_wins.insert((kind, id));
    }
    for g in ctx.map.loots.keys() {
        match win_id_of(ctx, *g) {
            Some(w) if seen_wins.contains(&w) => {}
            Some(w) => return Err(e(format!("extra loot win {w:?}"))),
            None => return Err(e(format!("loot key {g:?} outside rosters"))),
        }
    }
    // taps
    let taps = as_arr(get(lean, "taps").map_err(&e)?, "taps").map_err(&e)?;
    let mut seen_taps: HashSet<usize> = HashSet::new();
    for x in taps {
        let o = as_obj(x, "taprow").map_err(&e)?;
        let victim = as_usize(get(o, "victim").map_err(&e)?, "victim").map_err(&e)?;
        let guid = creature_guid(ctx, victim, t).map_err(&e)?;
        let tap = ctx
            .map
            .loot_taps
            .get(&guid)
            .ok_or_else(|| e(format!("tap {victim} missing")))?;
        let to = as_obj(get(o, "tap").map_err(&e)?, "tap").map_err(&e)?;
        let recip = as_u32(get(to, "recipient").map_err(&e)?, "recipient").map_err(&e)?;
        if recip != tap.recipient.counter() {
            return Err(e(format!(
                "tap {victim} recip {recip} != {}",
                tap.recipient.counter()
            )));
        }
        let group = as_i64(get(to, "group").map_err(&e)?, "group").map_err(&e)?;
        let got_group = tap.group_id.map_or(-1, i64::from);
        if group != got_group {
            return Err(e(format!("tap {victim} group {group} != {got_group}")));
        }
        seen_taps.insert(victim);
    }
    for (i, g) in ctx.creatures.iter().enumerate() {
        if ctx.map.loot_taps.contains_key(g) && !seen_taps.contains(&i) {
            return Err(e(format!("extra tap {i}")));
        }
    }
    if ctx.map.loot_taps.len() != seen_taps.len() {
        return Err(e(format!(
            "taps {} != {}",
            ctx.map.loot_taps.len(),
            seen_taps.len()
        )));
    }
    // windows
    let windows = as_arr(get(lean, "windows").map_err(&e)?, "windows").map_err(&e)?;
    let mut seen_win: HashSet<usize> = HashSet::new();
    for x in windows {
        let o = as_obj(x, "winrow").map_err(&e)?;
        let p = as_usize(get(o, "player").map_err(&e)?, "player").map_err(&e)?;
        let pg = player_guid(ctx, p, t).map_err(&e)?;
        let w = as_obj(get(o, "win").map_err(&e)?, "win").map_err(&e)?;
        let kind = as_u32(get(w, "kind").map_err(&e)?, "kind").map_err(&e)?;
        let id = as_usize(get(w, "id").map_err(&e)?, "id").map_err(&e)?;
        let guid = win_guid(ctx, kind, id, t).map_err(&e)?;
        match ctx.map.player_loot_guid.get(&pg) {
            Some(g) if *g == guid => {}
            Some(g) => return Err(e(format!("player {p} window {g:?} != {guid:?}"))),
            None => return Err(e(format!("player {p} window missing"))),
        }
        seen_win.insert(p);
    }
    for (i, g) in ctx.players.iter().enumerate() {
        if ctx.map.player_loot_guid.contains_key(g) && !seen_win.contains(&i) {
            return Err(e(format!("extra window player {i}")));
        }
    }
    // deadlines
    let dls = as_arr(get(lean, "deadlines").map_err(&e)?, "deadlines").map_err(&e)?;
    let mut seen_dl: HashSet<usize> = HashSet::new();
    for x in dls {
        let o = as_obj(x, "dl").map_err(&e)?;
        let victim = as_usize(get(o, "victim").map_err(&e)?, "victim").map_err(&e)?;
        let guid = creature_guid(ctx, victim, t).map_err(&e)?;
        let ms = as_u64(get(o, "ms").map_err(&e)?, "ms").map_err(&e)?;
        match ctx.map.skinning_for_others.get(&guid) {
            Some(g) if *g == ms => {}
            Some(g) => return Err(e(format!("deadline {victim} {g} != {ms}"))),
            None => return Err(e(format!("deadline {victim} missing"))),
        }
        seen_dl.insert(victim);
    }
    if ctx.map.skinning_for_others.len() != seen_dl.len() {
        return Err(e("deadline count".to_owned()));
    }
    // marks (sorted set)
    let mut exp_marks: Vec<usize> = Vec::new();
    for m in as_arr(get(lean, "marks").map_err(&e)?, "marks").map_err(&e)? {
        exp_marks.push(as_usize(m, "mark").map_err(&e)?);
    }
    let mut got_marks: Vec<usize> = Vec::new();
    for (i, g) in ctx.creatures.iter().enumerate() {
        if ctx.map.pickpocketed.contains(g) {
            got_marks.push(i);
        }
    }
    exp_marks.sort_unstable();
    got_marks.sort_unstable();
    if exp_marks != got_marks {
        return Err(e(format!("marks {exp_marks:?} != {got_marks:?}")));
    }
    // go_rt
    let gort = as_arr(get(lean, "go_rt").map_err(&e)?, "go_rt").map_err(&e)?;
    let mut seen_go: HashSet<usize> = HashSet::new();
    for x in gort {
        let o = as_obj(x, "gort").map_err(&e)?;
        let g = as_usize(get(o, "go").map_err(&e)?, "go").map_err(&e)?;
        let guid = go_guid(ctx, g, t).map_err(&e)?;
        let rt = ctx
            .map
            .go_runtime
            .get(&guid)
            .ok_or_else(|| e(format!("go_rt {g} missing")))?;
        let ro = as_obj(get(o, "rt").map_err(&e)?, "rt").map_err(&e)?;
        if as_u32(get(ro, "loot_state").map_err(&e)?, "loot_state").map_err(&e)?
            != u32::from(rt.loot_state)
        {
            return Err(e(format!("go {g} loot_state")));
        }
        if as_u32(get(ro, "uses").map_err(&e)?, "uses").map_err(&e)? != rt.uses {
            return Err(e(format!("go {g} uses")));
        }
        if as_u64(get(ro, "cooldown").map_err(&e)?, "cooldown").map_err(&e)? != rt.cooldown_until {
            return Err(e(format!("go {g} cooldown")));
        }
        if as_bool(get(ro, "just_deact").map_err(&e)?, "just_deact").map_err(&e)?
            != rt.just_deactivated
        {
            return Err(e(format!("go {g} just_deact")));
        }
        seen_go.insert(g);
    }
    if ctx.map.go_runtime.len() != seen_go.len() {
        return Err(e(format!(
            "go_runtime {} != {}",
            ctx.map.go_runtime.len(),
            seen_go.len()
        )));
    }
    check_players(ctx, t, step, lean).map_err(&e)?;
    check_creatures(ctx, t, step, lean).map_err(&e)?;
    if as_u32(get(lean, "now_ms").map_err(&e)?, "now_ms").map_err(&e)? != ctx.map.now_ms {
        return Err(e("now_ms".to_owned()));
    }
    if as_u64(get(lean, "now_unix").map_err(&e)?, "now_unix").map_err(&e)? != ctx.map.now_unix {
        return Err(e("now_unix".to_owned()));
    }
    Ok(())
}

fn pos_bits(o: &Obj) -> Result<(u32, u32, u32), String> {
    let mut out = [0u32; 3];
    for (i, k) in ["x", "y", "z"].iter().enumerate() {
        let c = as_obj(get(o, k)?, k)?;
        out[i] = as_u32(get(c, "bits")?, "bits")?;
    }
    Ok((out[0], out[1], out[2]))
}

#[allow(clippy::too_many_lines)]
fn check_players(ctx: &Ctx, t: &str, step: usize, lean: &Obj) -> Result<(), String> {
    use mangos_protocol::update_field_table::offsets;
    let e = |m: String| err(t, step, m);
    // money
    for m in as_arr(get(lean, "money").map_err(&e)?, "money").map_err(&e)? {
        let o = as_obj(m, "moneyrow").map_err(&e)?;
        let p = as_usize(get(o, "player").map_err(&e)?, "player").map_err(&e)?;
        let copper = as_u32(get(o, "copper").map_err(&e)?, "copper").map_err(&e)?;
        let guid = player_guid(ctx, p, t).map_err(&e)?;
        let got = match ctx.map.players.get(&guid) {
            Some(en) => en
                .player
                .unit
                .world
                .object
                .values()
                .get_u32(offsets::PLAYER_FIELD_COINAGE),
            None => ctx
                .left
                .get(&p)
                .map(|pl| {
                    pl.unit
                        .world
                        .object
                        .values()
                        .get_u32(offsets::PLAYER_FIELD_COINAGE)
                })
                .ok_or_else(|| e(format!("player {p} neither live nor stashed")))?,
        };
        if copper != got {
            return Err(e(format!("player {p} copper {copper} != {got}")));
        }
    }
    // held (inventory sums, keyed sets)
    for h in as_arr(get(lean, "held").map_err(&e)?, "held").map_err(&e)? {
        let o = as_obj(h, "heldrow").map_err(&e)?;
        let p = as_usize(get(o, "player").map_err(&e)?, "player").map_err(&e)?;
        let guid = player_guid(ctx, p, t).map_err(&e)?;
        let mut exp_map: HashMap<u32, u32> = HashMap::new();
        for it in as_arr(get(o, "items").map_err(&e)?, "items").map_err(&e)? {
            let io = as_obj(it, "helditem").map_err(&e)?;
            exp_map.insert(
                as_u32(get(io, "id").map_err(&e)?, "id").map_err(&e)?,
                as_u32(get(io, "count").map_err(&e)?, "count").map_err(&e)?,
            );
        }
        let rows: Vec<(u32, u32)> = match ctx.map.players.get(&guid) {
            Some(en) => en
                .player
                .deferred
                .inventory
                .iter()
                .map(|r| (r.item.item_id, r.item.count))
                .collect(),
            None => ctx
                .left
                .get(&p)
                .map(|pl| {
                    pl.deferred
                        .inventory
                        .iter()
                        .map(|r| (r.item.item_id, r.item.count))
                        .collect()
                })
                .ok_or_else(|| e(format!("player {p} neither live nor stashed")))?,
        };
        let mut got_map: HashMap<u32, u32> = HashMap::new();
        for (id, c) in rows {
            *got_map.entry(id).or_insert(0) += c;
        }
        if exp_map != got_map {
            return Err(e(format!("player {p} held {exp_map:?} != {got_map:?}")));
        }
    }
    // ppos (exact bits)
    for r in as_arr(get(lean, "ppos").map_err(&e)?, "ppos").map_err(&e)? {
        let o = as_obj(r, "ppos").map_err(&e)?;
        let p = as_usize(get(o, "player").map_err(&e)?, "player").map_err(&e)?;
        let po = as_obj(get(o, "pos").map_err(&e)?, "pos").map_err(&e)?;
        let exp = pos_bits(po).map_err(&e)?;
        let guid = player_guid(ctx, p, t).map_err(&e)?;
        let pos = match ctx.map.players.get(&guid) {
            Some(en) => en.player.unit.world.position(),
            None => ctx
                .left
                .get(&p)
                .map(|pl| pl.unit.world.position())
                .ok_or_else(|| e(format!("player {p} neither live nor stashed")))?,
        };
        let got = (pos.x.to_bits(), pos.y.to_bits(), pos.z.to_bits());
        if exp != got {
            return Err(e(format!("player {p} pos {exp:?} != {got:?}")));
        }
    }
    // rows
    for r in as_arr(get(lean, "rows").map_err(&e)?, "rows").map_err(&e)? {
        let o = as_obj(r, "prow").map_err(&e)?;
        let p = as_usize(get(o, "idx").map_err(&e)?, "idx").map_err(&e)?;
        let guid = player_guid(ctx, p, t).map_err(&e)?;
        let exp_off = as_bool(get(o, "offmap").map_err(&e)?, "offmap").map_err(&e)?;
        let live = ctx.map.players.get(&guid);
        if exp_off != live.is_none() {
            return Err(e(format!("player {p} offmap")));
        }
        let pl: &Player = match live {
            Some(en) => &en.player,
            None => ctx
                .left
                .get(&p)
                .ok_or_else(|| e(format!("player {p} stash")))?,
        };
        if as_u32(get(o, "low").map_err(&e)?, "low").map_err(&e)? != guid.counter() {
            return Err(e(format!("player {p} low")));
        }
        let exp_group = as_i64(get(o, "group").map_err(&e)?, "group").map_err(&e)?;
        if exp_group != pl.group_id.map_or(-1, i64::from) {
            return Err(e(format!("player {p} group")));
        }
        if as_u32(get(o, "method").map_err(&e)?, "method").map_err(&e)?
            != u32::from(pl.group_loot_method)
        {
            return Err(e(format!("player {p} method")));
        }
        if as_u32(get(o, "threshold").map_err(&e)?, "threshold").map_err(&e)?
            != u32::from(pl.group_loot_threshold)
        {
            return Err(e(format!("player {p} threshold")));
        }
        if as_u32(get(o, "master").map_err(&e)?, "master").map_err(&e)? != pl.group_loot_master_low
        {
            return Err(e(format!("player {p} master")));
        }
        if as_bool(get(o, "dead").map_err(&e)?, "dead").map_err(&e)? == pl.unit.is_alive() {
            return Err(e(format!("player {p} dead")));
        }
        if as_u32(get(o, "stand").map_err(&e)?, "stand").map_err(&e)?
            != u32::from(pl.unit.stand_state())
        {
            return Err(e(format!("player {p} stand")));
        }
        if as_bool(get(o, "stun").map_err(&e)?, "stun").map_err(&e)?
            != pl
                .unit
                .has_unit_state(mangos_entities::unit::UNIT_STATE_STUNNED)
        {
            return Err(e(format!("player {p} stun")));
        }
    }
    // skills + qstatus (keyed sets)
    for s in as_arr(get(lean, "skills").map_err(&e)?, "skills").map_err(&e)? {
        let o = as_obj(s, "skillrow").map_err(&e)?;
        let p = as_usize(get(o, "player").map_err(&e)?, "player").map_err(&e)?;
        let guid = player_guid(ctx, p, t).map_err(&e)?;
        let mut exp_map: HashMap<u32, u32> = HashMap::new();
        for r in as_arr(get(o, "rows").map_err(&e)?, "rows").map_err(&e)? {
            let ro = as_obj(r, "skill").map_err(&e)?;
            exp_map.insert(
                as_u32(get(ro, "skill").map_err(&e)?, "skill").map_err(&e)?,
                as_u32(get(ro, "val").map_err(&e)?, "val").map_err(&e)?,
            );
        }
        let got_map: HashMap<u32, u32> = match ctx.map.players.get(&guid) {
            Some(en) => en
                .player
                .deferred
                .skills
                .iter()
                .map(|s| (s.skill, s.value))
                .collect(),
            None => ctx
                .left
                .get(&p)
                .map(|pl| {
                    pl.deferred
                        .skills
                        .iter()
                        .map(|s| (s.skill, s.value))
                        .collect()
                })
                .ok_or_else(|| e(format!("player {p} stash")))?,
        };
        if exp_map != got_map {
            return Err(e(format!("player {p} skills")));
        }
    }
    for s in as_arr(get(lean, "qstatus").map_err(&e)?, "qstatus").map_err(&e)? {
        let o = as_obj(s, "qrow").map_err(&e)?;
        let p = as_usize(get(o, "player").map_err(&e)?, "player").map_err(&e)?;
        let guid = player_guid(ctx, p, t).map_err(&e)?;
        let mut exp_map: HashMap<u32, i64> = HashMap::new();
        for r in as_arr(get(o, "rows").map_err(&e)?, "rows").map_err(&e)? {
            let ro = as_obj(r, "qs").map_err(&e)?;
            exp_map.insert(
                as_u32(get(ro, "quest").map_err(&e)?, "quest").map_err(&e)?,
                as_i64(get(ro, "status").map_err(&e)?, "status").map_err(&e)?,
            );
        }
        let got_map: HashMap<u32, i64> = match ctx.map.players.get(&guid) {
            Some(en) => en
                .player
                .deferred
                .quest_status
                .iter()
                .map(|q| (q.quest, i64::from(q.status)))
                .collect(),
            None => ctx
                .left
                .get(&p)
                .map(|pl| {
                    pl.deferred
                        .quest_status
                        .iter()
                        .map(|q| (q.quest, i64::from(q.status)))
                        .collect()
                })
                .ok_or_else(|| e(format!("player {p} stash")))?,
        };
        if exp_map != got_map {
            return Err(e(format!("player {p} qstatus {exp_map:?} != {got_map:?}")));
        }
    }
    // looting flags (stashed for leavers)
    for l in as_arr(get(lean, "looting").map_err(&e)?, "looting").map_err(&e)? {
        let o = as_obj(l, "looting").map_err(&e)?;
        let p = as_usize(get(o, "player").map_err(&e)?, "player").map_err(&e)?;
        let flag = as_bool(get(o, "flag").map_err(&e)?, "flag").map_err(&e)?;
        let guid = player_guid(ctx, p, t).map_err(&e)?;
        let bits = match ctx.map.players.get(&guid) {
            Some(en) => en
                .player
                .unit
                .world
                .object
                .values()
                .get_u32(offsets::UNIT_FIELD_FLAGS),
            None => ctx
                .left
                .get(&p)
                .map(|pl| {
                    pl.unit
                        .world
                        .object
                        .values()
                        .get_u32(offsets::UNIT_FIELD_FLAGS)
                })
                .ok_or_else(|| e(format!("player {p} stash")))?,
        };
        let got = bits & crate::loot::UNIT_FLAG_LOOTING != 0;
        if flag != got {
            return Err(e(format!("player {p} looting")));
        }
    }
    Ok(())
}

// Exact float compares: these assert default-config constants, where any
// epsilon would hide drift.
#[allow(clippy::float_cmp)]
fn assert_setup_assumptions(ctx: &Ctx, t: &str) -> Result<(), String> {
    let r = &ctx.map.config.loot_rates;
    if r.by_quality != [1.0; 7] || r.referenced != 1.0 || r.money != 1.0 {
        return Err(format!("{t}: loot rates not all 1.0"));
    }
    if ctx.map.config.corpse_decay_looted_rate != 0.0 {
        return Err(format!("{t}: decay rate nonzero"));
    }
    if ctx.map.config.max_group_xp_distance != 74.0 {
        return Err(format!("{t}: xp dist != 74"));
    }
    for (i, s) in ctx.fx.spawns.iter().enumerate() {
        if s.idx != i {
            return Err(format!("{t}: spawn idx {} != pos {i}", s.idx));
        }
    }
    for (i, g) in ctx.fx.gos.iter().enumerate() {
        if g.idx != i {
            return Err(format!("{t}: go idx {} != pos {i}", g.idx));
        }
        if g.data.get(6).copied().unwrap_or(0) != 0 {
            return Err(format!("{t}: go {i} event_scripts nonzero"));
        }
    }
    for (i, b) in ctx.fx.bones.iter().enumerate() {
        if b.idx != i {
            return Err(format!("{t}: bones idx {} != pos {i}", b.idx));
        }
    }
    for (i, p) in ctx.fx.players.iter().enumerate() {
        if p.idx != i {
            return Err(format!("{t}: player idx {} != pos {i}", p.idx));
        }
    }
    Ok(())
}

// --- Step input readers ---

fn in_u32(inp: &Obj, k: &str) -> Result<u32, String> {
    as_u32(get(inp, k)?, k)
}

fn in_usize(inp: &Obj, k: &str) -> Result<usize, String> {
    as_usize(get(inp, k)?, k)
}

fn in_bool(inp: &Obj, k: &str) -> Result<bool, String> {
    as_bool(get(inp, k)?, k)
}

fn in_i64(inp: &Obj, k: &str) -> Result<i64, String> {
    as_i64(get(inp, k)?, k)
}

fn in_str<'a>(inp: &'a Obj, k: &str) -> Result<&'a str, String> {
    as_str(get(inp, k)?, k)
}

fn in_pos(inp: &Obj) -> Result<(f32, f32, f32), String> {
    parse_pos(get(inp, "pos")?, "pos")
}

fn drain_clean(ctx: &mut Ctx, t: &str, step: usize, what: &str) -> Result<Vec<MapEvent>, String> {
    let ev = ctx.map.drain_events();
    if !ev.is_empty() {
        return Err(err(t, step, format!("{what}: {} stray events", ev.len())));
    }
    Ok(ev)
}

fn check_creatures(ctx: &Ctx, t: &str, step: usize, lean: &Obj) -> Result<(), String> {
    use mangos_protocol::update_field_table::offsets;
    let e = |m: String| err(t, step, m);
    for r in as_arr(get(lean, "cpos").map_err(&e)?, "cpos").map_err(&e)? {
        let o = as_obj(r, "cpos").map_err(&e)?;
        let c = as_usize(get(o, "spawn").map_err(&e)?, "spawn").map_err(&e)?;
        let po = as_obj(get(o, "pos").map_err(&e)?, "pos").map_err(&e)?;
        let exp = pos_bits(po).map_err(&e)?;
        let guid = creature_guid(ctx, c, t).map_err(&e)?;
        let pos = ctx
            .map
            .creatures
            .get(&guid)
            .ok_or_else(|| e(format!("spawn {c} gone")))?
            .unit
            .world
            .position();
        let got = (pos.x.to_bits(), pos.y.to_bits(), pos.z.to_bits());
        if exp != got {
            return Err(e(format!("spawn {c} pos {exp:?} != {got:?}")));
        }
    }
    for r in as_arr(get(lean, "cdead").map_err(&e)?, "cdead").map_err(&e)? {
        let o = as_obj(r, "cdead").map_err(&e)?;
        let c = as_usize(get(o, "spawn").map_err(&e)?, "spawn").map_err(&e)?;
        let dead = as_bool(get(o, "dead").map_err(&e)?, "dead").map_err(&e)?;
        let guid = creature_guid(ctx, c, t).map_err(&e)?;
        let alive = ctx
            .map
            .creatures
            .get(&guid)
            .ok_or_else(|| e(format!("spawn {c} gone")))?
            .unit
            .is_alive();
        if dead == alive {
            return Err(e(format!("spawn {c} dead")));
        }
    }
    for r in as_arr(get(lean, "cflag").map_err(&e)?, "cflag").map_err(&e)? {
        let o = as_obj(r, "cflag").map_err(&e)?;
        let c = as_usize(get(o, "spawn").map_err(&e)?, "spawn").map_err(&e)?;
        let lootable = as_bool(get(o, "lootable").map_err(&e)?, "lootable").map_err(&e)?;
        let guid = creature_guid(ctx, c, t).map_err(&e)?;
        let bits = ctx
            .map
            .creatures
            .get(&guid)
            .ok_or_else(|| e(format!("spawn {c} gone")))?
            .unit
            .world
            .object
            .values()
            .get_u32(offsets::UNIT_DYNAMIC_FLAGS);
        let got = bits & mangos_entities::update::UNIT_DYNFLAG_LOOTABLE != 0;
        if lootable != got {
            return Err(e(format!("spawn {c} lootable")));
        }
    }
    for r in as_arr(get(lean, "bflag").map_err(&e)?, "bflag").map_err(&e)? {
        let o = as_obj(r, "bflag").map_err(&e)?;
        let b = as_usize(get(o, "bones").map_err(&e)?, "bones").map_err(&e)?;
        let lootable = as_bool(get(o, "lootable").map_err(&e)?, "lootable").map_err(&e)?;
        let guid = bones_guid(ctx, b, t).map_err(&e)?;
        let bits = ctx
            .map
            .corpses
            .get(&guid)
            .ok_or_else(|| e(format!("bones {b} gone")))?
            .world
            .object
            .values()
            .get_u32(offsets::CORPSE_FIELD_DYNAMIC_FLAGS);
        let got = bits & mangos_entities::update::CORPSE_DYNFLAG_LOOTABLE != 0;
        if lootable != got {
            return Err(e(format!("bones {b} lootable")));
        }
    }
    Ok(())
}

// --- Sync + setters + rights probes ---

fn do_sync(ctx: &mut Ctx, t: &str, lean: &Obj) -> Result<(), String> {
    assert_setup_assumptions(ctx, t)?;
    if !as_bool(get(lean, "sync_ok")?, "sync_ok")? {
        return Err(format!("{t}: sync_ok false"));
    }
    pin(ctx, "sync");
    check_projection(ctx, t, 0, lean, None)
}

fn do_move(ctx: &mut Ctx, t: &str, step: usize, inp: &Obj, lean: &Obj) -> Result<(), String> {
    let p = in_usize(inp, "player").map_err(|m| err(t, step, m))?;
    let pos = in_pos(inp).map_err(|m| err(t, step, m))?;
    let guid = player_guid(ctx, p, t).map_err(|m| err(t, step, m))?;
    let en = ctx
        .map
        .players
        .get_mut(&guid)
        .ok_or_else(|| err(t, step, format!("player {p} offmap on move")))?;
    en.player.unit.world.position =
        mangos_movement::movement_info::Position::new(pos.0, pos.1, pos.2, 0.0);
    drain_clean(ctx, t, step, "move")?;
    if !as_bool(get(lean, "ok")?, "ok").map_err(|m| err(t, step, m))? {
        return Err(err(t, step, "ok false".to_owned()));
    }
    pin(ctx, "move");
    Ok(())
}

fn do_set_radius(ctx: &mut Ctx, t: &str, step: usize, inp: &Obj, lean: &Obj) -> Result<(), String> {
    use mangos_protocol::update_field_table::offsets;
    let p = in_usize(inp, "player").map_err(|m| err(t, step, m))?;
    let r = f32_list(inp, "chance")
        .map_err(|m| err(t, step, m))?
        .first()
        .copied()
        .ok_or_else(|| err(t, step, "set_radius missing chance[0]".to_owned()))?;
    let guid = player_guid(ctx, p, t).map_err(|m| err(t, step, m))?;
    ctx.map
        .players
        .get_mut(&guid)
        .ok_or_else(|| err(t, step, format!("player {p} offmap on set_radius")))?
        .player
        .unit
        .world
        .object
        .values_mut()
        .set_f32(offsets::UNIT_FIELD_BOUNDINGRADIUS, r);
    drain_clean(ctx, t, step, "set_radius")?;
    if !as_bool(get(lean, "ok")?, "ok").map_err(|m| err(t, step, m))? {
        return Err(err(t, step, "ok false".to_owned()));
    }
    pin(ctx, "set_radius");
    Ok(())
}

fn do_set_radius_spawn(
    ctx: &mut Ctx,
    t: &str,
    step: usize,
    inp: &Obj,
    lean: &Obj,
) -> Result<(), String> {
    use mangos_protocol::update_field_table::offsets;
    let c = in_usize(inp, "cidx").map_err(|m| err(t, step, m))?;
    let r = f32_list(inp, "chance")
        .map_err(|m| err(t, step, m))?
        .first()
        .copied()
        .ok_or_else(|| err(t, step, "set_radius_spawn missing chance[0]".to_owned()))?;
    let guid = creature_guid(ctx, c, t).map_err(|m| err(t, step, m))?;
    ctx.map
        .creatures
        .get_mut(&guid)
        .ok_or_else(|| err(t, step, format!("creature {c} missing on set_radius_spawn")))?
        .unit
        .world
        .object
        .values_mut()
        .set_f32(offsets::UNIT_FIELD_BOUNDINGRADIUS, r);
    drain_clean(ctx, t, step, "set_radius_spawn")?;
    if !as_bool(get(lean, "ok")?, "ok").map_err(|m| err(t, step, m))? {
        return Err(err(t, step, "ok false".to_owned()));
    }
    pin(ctx, "set_radius_spawn");
    Ok(())
}

fn do_kill(ctx: &mut Ctx, t: &str, step: usize, inp: &Obj, lean: &Obj) -> Result<(), String> {
    let c = in_usize(inp, "cidx").map_err(|m| err(t, step, m))?;
    let dead = in_bool(inp, "dead").map_err(|m| err(t, step, m))?;
    let guid = creature_guid(ctx, c, t).map_err(|m| err(t, step, m))?;
    let cr = ctx
        .map
        .creatures
        .get_mut(&guid)
        .ok_or_else(|| err(t, step, format!("spawn {c} gone")))?;
    cr.unit.death_state = if dead {
        DeathState::Dead
    } else {
        DeathState::Alive
    };
    drain_clean(ctx, t, step, "kill")?;
    if !as_bool(get(lean, "ok")?, "ok").map_err(|m| err(t, step, m))? {
        return Err(err(t, step, "ok false".to_owned()));
    }
    pin(ctx, if dead { "kill-dead" } else { "kill-alive" });
    Ok(())
}

fn do_stand(ctx: &mut Ctx, t: &str, step: usize, inp: &Obj, lean: &Obj) -> Result<(), String> {
    use mangos_protocol::update_field_table::offsets;
    let p = in_usize(inp, "player").map_err(|m| err(t, step, m))?;
    let stand = in_u32(inp, "stand").map_err(|m| err(t, step, m))?;
    let stun = in_bool(inp, "stun").map_err(|m| err(t, step, m))?;
    let guid = player_guid(ctx, p, t).map_err(|m| err(t, step, m))?;
    let u = ctx
        .map
        .unit_base_mut(guid)
        .ok_or_else(|| err(t, step, format!("player {p} unit")))?;
    u.values().set_byte(
        offsets::UNIT_FIELD_BYTES_1,
        0,
        u8::try_from(stand).map_err(|_| err(t, step, "stand range".to_owned()))?,
    );
    if stun {
        u.add_unit_state(mangos_entities::unit::UNIT_STATE_STUNNED);
    } else {
        u.clear_unit_state(mangos_entities::unit::UNIT_STATE_STUNNED);
    }
    drain_clean(ctx, t, step, "stand")?;
    if !as_bool(get(lean, "ok")?, "ok").map_err(|m| err(t, step, m))? {
        return Err(err(t, step, "ok false".to_owned()));
    }
    pin(ctx, "stand");
    Ok(())
}

fn do_skill(ctx: &mut Ctx, t: &str, step: usize, inp: &Obj, lean: &Obj) -> Result<(), String> {
    let p = in_usize(inp, "player").map_err(|m| err(t, step, m))?;
    let skill = in_u32(inp, "skill").map_err(|m| err(t, step, m))?;
    let val = in_u32(inp, "skill_val").map_err(|m| err(t, step, m))?;
    let guid = player_guid(ctx, p, t).map_err(|m| err(t, step, m))?;
    let pl = ctx
        .map
        .player_mut(guid)
        .ok_or_else(|| err(t, step, format!("player {p} offmap on skill")))?;
    pl.deferred.skills.retain(|s| s.skill != skill);
    pl.deferred
        .skills
        .push(mangos_db::character_load::SkillRow {
            skill,
            value: val,
            max: val.max(300),
        });
    // Read back: the setter took effect.
    let got = pl
        .deferred
        .skills
        .iter()
        .find(|s| s.skill == skill)
        .map_or(0, |s| s.value);
    if got != val {
        return Err(err(t, step, format!("skill readback {got} != {val}")));
    }
    drain_clean(ctx, t, step, "skill")?;
    if !as_bool(get(lean, "ok")?, "ok").map_err(|m| err(t, step, m))? {
        return Err(err(t, step, "ok false".to_owned()));
    }
    pin(ctx, "skill");
    Ok(())
}

// Quest statuses are small; the engine field is `i32`.
#[allow(clippy::cast_possible_wrap)]
fn do_quest_status(
    ctx: &mut Ctx,
    t: &str,
    step: usize,
    inp: &Obj,
    lean: &Obj,
) -> Result<(), String> {
    let p = in_usize(inp, "player").map_err(|m| err(t, step, m))?;
    let quest = in_u32(inp, "quest").map_err(|m| err(t, step, m))?;
    let status = in_u32(inp, "qstatus").map_err(|m| err(t, step, m))?;
    let guid = player_guid(ctx, p, t).map_err(|m| err(t, step, m))?;
    let pl = ctx
        .map
        .player_mut(guid)
        .ok_or_else(|| err(t, step, format!("player {p} offmap on qstatus")))?;
    pl.set_quest_status(quest, status as i32);
    if pl.quest_status(quest) != status as i32 {
        return Err(err(t, step, "qstatus readback".to_owned()));
    }
    drain_clean(ctx, t, step, "quest_status")?;
    if !as_bool(get(lean, "ok")?, "ok").map_err(|m| err(t, step, m))? {
        return Err(err(t, step, "ok false".to_owned()));
    }
    pin(ctx, "quest_status");
    Ok(())
}

fn do_leave(ctx: &mut Ctx, t: &str, step: usize, inp: &Obj, lean: &Obj) -> Result<(), String> {
    let p = in_usize(inp, "player").map_err(|m| err(t, step, m))?;
    let guid = player_guid(ctx, p, t).map_err(|m| err(t, step, m))?;
    let removed = ctx
        .map
        .remove_player(guid)
        .ok_or_else(|| err(t, step, format!("player {p} already gone")))?;
    ctx.left.insert(p, removed);
    // Leave emits visibility updates; not loot packets. Drain all.
    let _ = ctx.map.drain_events();
    if !as_bool(get(lean, "ok")?, "ok").map_err(|m| err(t, step, m))? {
        return Err(err(t, step, "ok false".to_owned()));
    }
    pin(ctx, "leave");
    Ok(())
}

fn do_set_group(ctx: &mut Ctx, t: &str, step: usize, inp: &Obj, lean: &Obj) -> Result<(), String> {
    let p = in_usize(inp, "player").map_err(|m| err(t, step, m))?;
    let group = in_i64(inp, "group").map_err(|m| err(t, step, m))?;
    let method = in_u32(inp, "method").map_err(|m| err(t, step, m))?;
    let threshold = in_u32(inp, "threshold").map_err(|m| err(t, step, m))?;
    let master = in_u32(inp, "master").map_err(|m| err(t, step, m))?;
    let guid = player_guid(ctx, p, t).map_err(|m| err(t, step, m))?;
    let set = |pl: &mut Player| {
        pl.group_id = if group < 0 { None } else { Some(group as u32) };
        pl.group_loot_method = method as u8;
        pl.group_loot_threshold = threshold as u8;
        pl.group_loot_master_low = master;
    };
    if let Some(pl) = ctx.map.player_mut(guid) {
        set(pl);
    } else if let Some(stashed) = ctx.left.get_mut(&p) {
        set(stashed);
    } else {
        return Err(err(t, step, format!("player {p} missing on set_group")));
    }
    drain_clean(ctx, t, step, "set_group")?;
    if !as_bool(get(lean, "ok")?, "ok").map_err(|m| err(t, step, m))? {
        return Err(err(t, step, "ok false".to_owned()));
    }
    pin(ctx, "set_group");
    Ok(())
}

fn do_set_time(ctx: &mut Ctx, t: &str, step: usize, inp: &Obj, lean: &Obj) -> Result<(), String> {
    let ms = in_u32(inp, "now_ms").map_err(|m| err(t, step, m))?;
    let ux = in_u64(inp, "now_unix").map_err(|m| err(t, step, m))?;
    ctx.map.now_ms = ms;
    ctx.map.now_unix = ux;
    drain_clean(ctx, t, step, "set_time")?;
    if !as_bool(get(lean, "ok")?, "ok").map_err(|m| err(t, step, m))? {
        return Err(err(t, step, "ok false".to_owned()));
    }
    pin(ctx, "set_time");
    Ok(())
}

fn in_u64(inp: &Obj, k: &str) -> Result<u64, String> {
    as_u64(get(inp, k)?, k)
}

fn tap_attacker(ctx: &Ctx, t: &str, step: usize, inp: &Obj) -> Result<ObjectGuid, String> {
    let kind = in_u32(inp, "attacker_kind").map_err(|m| err(t, step, m))?;
    let id = in_usize(inp, "attacker_id").map_err(|m| err(t, step, m))?;
    match kind {
        1 => {
            let (low, _) = ctx
                .fx
                .pets
                .get(id)
                .ok_or_else(|| err(t, step, format!("pet {id} missing")))?;
            Ok(ObjectGuid::new(HighGuid::PET, *low))
        }
        2 => Err(err(t, step, "summon attacker unimplemented".to_owned())),
        3 => Ok(ObjectGuid::new(HighGuid::PLAYER, id as u32)),
        _ => player_guid(ctx, id, t).map_err(|m| err(t, step, m)),
    }
}

fn tap_victim(ctx: &Ctx, t: &str, step: usize, inp: &Obj) -> Result<ObjectGuid, String> {
    let kind = in_u32(inp, "victim_kind").map_err(|m| err(t, step, m))?;
    let id = in_usize(inp, "victim_id").map_err(|m| err(t, step, m))?;
    match kind {
        1 => player_guid(ctx, id, t).map_err(|m| err(t, step, m)),
        2 => Ok(ObjectGuid::new(HighGuid::PET, id as u32)),
        _ => creature_guid(ctx, id, t).map_err(|m| err(t, step, m)),
    }
}

fn do_tap(ctx: &mut Ctx, t: &str, step: usize, inp: &Obj, lean: &Obj) -> Result<(), String> {
    let attacker = tap_attacker(ctx, t, step, inp)?;
    let victim = tap_victim(ctx, t, step, inp)?;
    ctx.map.tap_creature(victim, attacker);
    drain_clean(ctx, t, step, "tap")?;
    let exp = get(lean, "tap").map_err(|m| err(t, step, m))?;
    match exp {
        Json::Null => {
            if ctx.map.loot_taps.contains_key(&victim) {
                // A pre-existing tap may stand; the verdict is about the
                // step outcome. Re-taps no-op: verify nothing changed by
                // comparing against... (handled: if the tap predates this
                // step the golden still shows it; null means no tap now.)
                return Err(err(t, step, "tap recorded, golden null".to_owned()));
            }
            pin(ctx, "tap-null");
        }
        Json::Obj(o) => {
            let tap = ctx
                .map
                .loot_taps
                .get(&victim)
                .ok_or_else(|| err(t, step, "tap missing".to_owned()))?;
            let recip = as_u32(get(o, "recipient")?, "recipient").map_err(|m| err(t, step, m))?;
            if recip != tap.recipient.counter() {
                return Err(err(
                    t,
                    step,
                    format!("tap recip {recip} != {}", tap.recipient.counter()),
                ));
            }
            let group = as_i64(get(o, "group")?, "group").map_err(|m| err(t, step, m))?;
            if group != tap.group_id.map_or(-1, i64::from) {
                return Err(err(t, step, "tap group".to_owned()));
            }
            pin(ctx, "tap-hit");
        }
        _ => return Err(err(t, step, "tap shape".to_owned())),
    }
    Ok(())
}

fn perm_label(p: crate::loot::LootPermission) -> &'static str {
    match p {
        crate::loot::LootPermission::All => "all",
        crate::loot::LootPermission::Group => "group",
        crate::loot::LootPermission::Master => "master",
        crate::loot::LootPermission::RoundRobin => "rr",
        crate::loot::LootPermission::Owner => "owner",
        crate::loot::LootPermission::None => "none",
    }
}

fn do_permission(ctx: &mut Ctx, t: &str, step: usize, inp: &Obj, lean: &Obj) -> Result<(), String> {
    let p = in_usize(inp, "player").map_err(|m| err(t, step, m))?;
    let c = in_usize(inp, "cidx").map_err(|m| err(t, step, m))?;
    let pg = player_guid(ctx, p, t).map_err(|m| err(t, step, m))?;
    let cg = creature_guid(ctx, c, t).map_err(|m| err(t, step, m))?;
    let got = perm_label(ctx.map.loot_permission(pg, cg));
    let exp = in_str(lean, "perm").map_err(|m| err(t, step, m))?;
    if got != exp {
        return Err(err(t, step, format!("perm {got} != {exp}")));
    }
    drain_clean(ctx, t, step, "permission")?;
    pin(ctx, "permission");
    Ok(())
}

fn do_may_loot(ctx: &mut Ctx, t: &str, step: usize, inp: &Obj, lean: &Obj) -> Result<(), String> {
    let p = in_usize(inp, "player").map_err(|m| err(t, step, m))?;
    let c = in_usize(inp, "cidx").map_err(|m| err(t, step, m))?;
    let pg = player_guid(ctx, p, t).map_err(|m| err(t, step, m))?;
    let cg = creature_guid(ctx, c, t).map_err(|m| err(t, step, m))?;
    let got = ctx.map.is_allowed_to_loot(pg, cg);
    let exp = as_bool(get(lean, "allowed")?, "allowed").map_err(|m| err(t, step, m))?;
    if got != exp {
        return Err(err(t, step, format!("may_loot {got} != {exp}")));
    }
    drain_clean(ctx, t, step, "may_loot")?;
    pin(ctx, "may_loot");
    Ok(())
}

fn do_dynflags(ctx: &mut Ctx, t: &str, step: usize, inp: &Obj, lean: &Obj) -> Result<(), String> {
    let p = in_usize(inp, "player").map_err(|m| err(t, step, m))?;
    let c = in_usize(inp, "cidx").map_err(|m| err(t, step, m))?;
    let stored = in_u32(inp, "stored").map_err(|m| err(t, step, m))?;
    let pg = player_guid(ctx, p, t).map_err(|m| err(t, step, m))?;
    let cg = creature_guid(ctx, c, t).map_err(|m| err(t, step, m))?;
    let flags = ctx.map.creature_dynamic_flags(pg, cg, stored);
    let exp_flags = as_u32(get(lean, "flags")?, "flags").map_err(|m| err(t, step, m))?;
    if flags != exp_flags {
        return Err(err(t, step, format!("flags {flags} != {exp_flags}")));
    }
    // tapped replica (is_tapped_by is module-private; the flags word
    // above is the authoritative real-code check).
    let tapped = match ctx.map.loot_taps.get(&cg) {
        None => false,
        Some(tap) => {
            pg == tap.recipient
                || (!tap.recipient.is_empty() && ctx.map.pet_owner(tap.recipient) == Some(pg))
                || match tap.group_id {
                    None => false,
                    Some(g) => ctx
                        .map
                        .players
                        .get(&pg)
                        .is_some_and(|e| e.player.group_id == Some(g)),
                }
        }
    };
    let exp_tapped = as_bool(get(lean, "tapped")?, "tapped").map_err(|m| err(t, step, m))?;
    if tapped != exp_tapped {
        return Err(err(t, step, "tapped".to_owned()));
    }
    let allowed = ctx.map.is_allowed_to_loot(pg, cg);
    let exp_allowed = as_bool(get(lean, "allowed")?, "allowed").map_err(|m| err(t, step, m))?;
    if allowed != exp_allowed {
        return Err(err(t, step, "allowed".to_owned()));
    }
    drain_clean(ctx, t, step, "dynflags")?;
    pin(ctx, "dynflags");
    Ok(())
}

fn do_has_quest(ctx: &mut Ctx, t: &str, step: usize, inp: &Obj, lean: &Obj) -> Result<(), String> {
    let p = in_usize(inp, "player").map_err(|m| err(t, step, m))?;
    let item = in_u32(inp, "slot").map_err(|m| err(t, step, m))?;
    let pg = player_guid(ctx, p, t).map_err(|m| err(t, step, m))?;
    let got = ctx.map.has_quest_for_item(pg, item);
    let exp = as_bool(get(lean, "has")?, "has").map_err(|m| err(t, step, m))?;
    if got != exp {
        return Err(err(t, step, format!("has_quest {got} != {exp}")));
    }
    // (Held counts are covered by the projection `held` block.)
    drain_clean(ctx, t, step, "has_quest")?;
    pin(ctx, "has_quest");
    Ok(())
}

fn do_xp_dist(ctx: &mut Ctx, t: &str, step: usize, inp: &Obj, lean: &Obj) -> Result<(), String> {
    let a = in_usize(inp, "player").map_err(|m| err(t, step, m))?;
    let b = in_usize(inp, "player2").map_err(|m| err(t, step, m))?;
    let ga = player_guid(ctx, a, t).map_err(|m| err(t, step, m))?;
    let gb = player_guid(ctx, b, t).map_err(|m| err(t, step, m))?;
    let got = ctx.map.within_loot_xp_dist_players(ga, gb);
    let exp = as_bool(get(lean, "within")?, "within").map_err(|m| err(t, step, m))?;
    if got != exp {
        return Err(err(t, step, format!("xp_dist {got} != {exp}")));
    }
    drain_clean(ctx, t, step, "xp_dist")?;
    pin(ctx, "xp_dist");
    Ok(())
}

fn do_master_block(
    ctx: &mut Ctx,
    t: &str,
    step: usize,
    inp: &Obj,
    lean: &Obj,
) -> Result<(), String> {
    let c = in_usize(inp, "cidx").map_err(|m| err(t, step, m))?;
    let wkind = in_u32(inp, "wkind").map_err(|m| err(t, step, m))?;
    let slot = in_usize(inp, "slot").map_err(|m| err(t, step, m))?;
    let kind = in_u32(inp, "kind").map_err(|m| err(t, step, m))?;
    let p = in_usize(inp, "player").map_err(|m| err(t, step, m))?;
    let pg = player_guid(ctx, p, t).map_err(|m| err(t, step, m))?;
    let cg = creature_guid(ctx, c, t).map_err(|m| err(t, step, m))?;
    let item = ctx.map.loots.get(&cg).and_then(|s| {
        if wkind == 1 {
            s.quest_items.get(slot).copied()
        } else {
            s.items.get(slot).copied()
        }
    });
    let exp_missing = as_bool(get(lean, "missing")?, "missing").map_err(|m| err(t, step, m))?;
    if item.is_none() != exp_missing {
        return Err(err(t, step, "missing".to_owned()));
    }
    let got = match item {
        None => false,
        Some(it) => {
            let k = match kind {
                1 => crate::loot::SlotKind::Quest(slot as u8),
                2 => crate::loot::SlotKind::Ffa(slot as u8),
                3 => crate::loot::SlotKind::Cond(slot as u8),
                _ => crate::loot::SlotKind::Plain,
            };
            ctx.map.autostore_master_blocked(pg, &it, k)
        }
    };
    let exp = as_bool(get(lean, "blocked")?, "blocked").map_err(|m| err(t, step, m))?;
    if got != exp {
        return Err(err(t, step, format!("blocked {got} != {exp}")));
    }
    drain_clean(ctx, t, step, "master_block")?;
    pin(ctx, "master_block");
    Ok(())
}

fn do_state_preds(
    ctx: &mut Ctx,
    t: &str,
    step: usize,
    inp: &Obj,
    lean: &Obj,
) -> Result<(), String> {
    let c = in_usize(inp, "cidx").map_err(|m| err(t, step, m))?;
    let p = in_usize(inp, "player").map_err(|m| err(t, step, m))?;
    let pg = player_guid(ctx, p, t).map_err(|m| err(t, step, m))?;
    let cg = creature_guid(ctx, c, t).map_err(|m| err(t, step, m))?;
    let exp_present = as_bool(get(lean, "present")?, "present").map_err(|m| err(t, step, m))?;
    match ctx.map.loots.get(&cg) {
        None => {
            if exp_present {
                return Err(err(t, step, "present".to_owned()));
            }
        }
        Some(s) => {
            if !exp_present {
                return Err(err(t, step, "present".to_owned()));
            }
            for (k, g) in [
                ("is_looted", s.is_looted()),
                ("is_empty", s.is_empty_loot()),
                ("allowed", s.is_allowed_looter(pg)),
            ] {
                let e = as_bool(get(lean, k)?, k).map_err(|m| err(t, step, m))?;
                if e != g {
                    return Err(err(t, step, format!("{k} {e} != {g}")));
                }
            }
            if as_u32(get(lean, "gold")?, "gold").map_err(|m| err(t, step, m))? != s.gold {
                return Err(err(t, step, "gold".to_owned()));
            }
            if as_u32(get(lean, "unlooted")?, "unlooted").map_err(|m| err(t, step, m))?
                != s.unlooted_count
            {
                return Err(err(t, step, "unlooted".to_owned()));
            }
        }
    }
    drain_clean(ctx, t, step, "state_preds")?;
    pin(ctx, "state_preds");
    Ok(())
}

fn do_cloot(ctx: &mut Ctx, t: &str, step: usize, inp: &Obj, lean: &Obj) -> Result<(), String> {
    // Pure route predicate over real alive/stand/stun reads. No state
    // change: the window-dispatch arms are covered by copen-kind-0,
    // goopen and bonesopen routing through the real `handle_loot`.
    let p = in_usize(inp, "player").map_err(|m| err(t, step, m))?;
    let tk = in_u32(inp, "target_kind").map_err(|m| err(t, step, m))?;
    let pg = player_guid(ctx, p, t).map_err(|m| err(t, step, m))?;
    let got = match tk {
        0 => "go",
        9 => "didntkill",
        _ => {
            let alive = ctx.map.unit_is_alive(pg);
            let (stand, stunned) = ctx.map.players.get(&pg).map_or((1, true), |e| {
                (
                    e.player.unit.stand_state(),
                    e.player
                        .unit
                        .has_unit_state(mangos_entities::unit::UNIT_STATE_STUNNED),
                )
            });
            if !alive {
                "notfound"
            } else if stand != 0 {
                "notstanding"
            } else if stunned {
                "stunned"
            } else if tk == 3 {
                "bones"
            } else {
                "creature"
            }
        }
    };
    // tk != 0/9 with other kinds: model maps _ to creatureWindow only
    // for creature/playerGuid; `other` never reaches here (kind 9).
    let exp = in_str(lean, "route").map_err(|m| err(t, step, m))?;
    if got != exp {
        return Err(err(t, step, format!("route {got} != {exp}")));
    }
    drain_clean(ctx, t, step, "cloot")?;
    pin(ctx, "cloot");
    Ok(())
}

// --- Driver ---

fn golden_path() -> PathBuf {
    if let Ok(path) = std::env::var("AZEROTH_GOLDENS") {
        return PathBuf::from(path);
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../lean/goldens/loot.jsonl")
}

fn run_step(ctx: &mut Ctx, t: &str, step: usize, inp: &Obj, lean: &Obj) -> Result<(), String> {
    let action = in_str(inp, "action").map_err(|m| err(t, step, m))?;
    match action {
        "sync" => return do_sync(ctx, t, lean),
        "move" => do_move(ctx, t, step, inp, lean)?,
        "set_radius" => do_set_radius(ctx, t, step, inp, lean)?,
        "set_radius_spawn" => do_set_radius_spawn(ctx, t, step, inp, lean)?,
        "kill" => do_kill(ctx, t, step, inp, lean)?,
        "stand" => do_stand(ctx, t, step, inp, lean)?,
        "skill" => do_skill(ctx, t, step, inp, lean)?,
        "quest_status" => do_quest_status(ctx, t, step, inp, lean)?,
        "leave" => do_leave(ctx, t, step, inp, lean)?,
        "set_group" => do_set_group(ctx, t, step, inp, lean)?,
        "set_time" => do_set_time(ctx, t, step, inp, lean)?,
        "tap" => do_tap(ctx, t, step, inp, lean)?,
        "permission" => do_permission(ctx, t, step, inp, lean)?,
        "may_loot" => do_may_loot(ctx, t, step, inp, lean)?,
        "dynflags" => do_dynflags(ctx, t, step, inp, lean)?,
        "has_quest" => do_has_quest(ctx, t, step, inp, lean)?,
        "xp_dist" => do_xp_dist(ctx, t, step, inp, lean)?,
        "master_block" => do_master_block(ctx, t, step, inp, lean)?,
        "state_preds" => do_state_preds(ctx, t, step, inp, lean)?,
        "cloot" => do_cloot(ctx, t, step, inp, lean)?,
        "gen_money" => do_gen_money(ctx, t, step, inp, lean)?,
        "gen_questdrop" => do_gen_questdrop(ctx, t, step, inp, lean)?,
        "gen_loot" => do_gen_loot(ctx, t, step, inp, lean)?,
        "gen_creature" => do_gen_creature(ctx, t, step, inp, lean)?,
        "copen" => do_copen(ctx, t, step, inp, lean)?,
        "goopen" => do_goopen(ctx, t, step, inp, lean)?,
        "fishopen" => do_fishopen(ctx, t, step, inp, lean)?,
        "bonesopen" => do_bonesopen(ctx, t, step, inp, lean)?,
        "take" => do_take(ctx, t, step, inp, lean)?,
        "money" => do_money(ctx, t, step, inp, lean)?,
        "vote" => do_vote(ctx, t, step, inp, lean)?,
        "timeout" => do_timeout(ctx, t, step, inp, lean)?,
        "resend" => do_resend(ctx, t, step, inp, lean)?,
        "master" => do_master(ctx, t, step, inp, lean)?,
        "release" => do_release(ctx, t, step, inp, lean)?,
        "castcheck" => do_castcheck(ctx, t, step, inp, lean)?,
        other => return Err(err(t, step, format!("todo: {other}"))),
    }
    if lean.contains_key("loots") {
        let fence = ctx.loot_id_fence.take();
        check_projection(ctx, t, step, lean, fence)?;
    }
    Ok(())
}

struct Step {
    t: String,
    idx: usize,
    inp: Obj,
    lean: Obj,
}

fn load_steps(text: &str) -> Result<Vec<Step>, String> {
    let mut out = Vec::new();
    for (idx, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let v = parse_line(line).map_err(|m| format!("line {idx}: {m}"))?;
        let o = as_obj(&v, "line")?;
        let inp = as_obj(get(o, "in")?, "in")?.clone();
        let lean = as_obj(get(o, "lean")?, "lean")?.clone();
        let t = as_str(get(&inp, "trace")?, "trace")?.to_owned();
        let step = as_usize(get(&inp, "step")?, "step")?;
        out.push(Step {
            t,
            idx: step,
            inp,
            lean,
        });
    }
    Ok(out)
}

fn check_stability(failures: &mut Vec<String>, golden_bytes: &[u8]) {
    use std::process::Command;
    let bin = oracle_path();
    if !bin.exists() {
        if std::env::var("AZEROTH_ORACLE_REQUIRED").as_deref() == Ok("1") {
            failures.push(format!("oracle binary missing at {}", bin.display()));
        } else {
            println!(
                "oracle binary absent ({}): stability leg skipped",
                bin.display()
            );
        }
        return;
    }
    match Command::new(&bin).arg("loot").output() {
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
            failures.push(format!(
                "oracle stability mismatch ({detail}); status {}; stderr: {stderr}",
                out.status
            ));
        }
        Err(err) => failures.push(format!("run oracle {}: {err}", bin.display())),
    }
}

/// One pin per dispatch action plus the named fence pins: if a trace
/// arm stops running, this fails instead of silently shrinking.
const REQUIRED_PINS: &[&str] = &[
    "sync",
    "move",
    "set_radius",
    "kill-dead",
    "stand",
    "skill",
    "quest_status",
    "leave",
    "set_group",
    "set_time",
    "tap-hit",
    "tap-null",
    "permission",
    "may_loot",
    "dynflags",
    "has_quest",
    "xp_dist",
    "master_block",
    "state_preds",
    "cloot",
    "gen_money",
    "gen_questdrop",
    "gen_loot",
    "gen_creature",
    "gate-proceed",
    "gate-didntkill",
    "gate-toofar",
    "gate-release",
    "copen-via-handle_loot",
    "copen-direct",
    "goopen-via-handle_loot",
    "fishopen-direct",
    "fish-fresh",
    "bones-via-handle_loot",
    "bones-direct",
    "skin",
    "pp-first",
    "take-creature",
    "take-go",
    "take-bones",
    "money-solo",
    "money-split",
    "money-denied",
    "vote-routed",
    "vote-recorded",
    "vote-complete",
    "vote-ignored",
    "timeout-swept",
    "resend-routed",
    "resend-ok",
    "master-routed",
    "master-given",
    "release-creature",
    "release-go",
    "release-bones",
    "release-nowindow",
    "cast-pp",
    "cast-skin",
    "fish-zone-loot-id-fence",
    "master-regive-fence",
];

#[test]
fn lean_loot_traces_match_rust() {
    let path = golden_path();
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    let text =
        String::from_utf8(bytes.clone()).unwrap_or_else(|e| panic!("goldens not UTF-8: {e}"));
    let steps = load_steps(&text).unwrap_or_else(|e| panic!("load: {e}"));
    assert_eq!(steps.len(), EXPECTED_STEPS, "step count");
    // Group consecutive steps by trace.
    let mut traces: Vec<Vec<&Step>> = Vec::new();
    for s in &steps {
        match traces.last_mut() {
            Some(cur) if cur[0].t == s.t => cur.push(s),
            _ => traces.push(vec![s]),
        }
    }
    assert_eq!(traces.len(), EXPECTED_TRACES, "trace count");
    let mut pins: HashMap<String, u32> = HashMap::new();
    let mut failures: Vec<String> = Vec::new();
    for tr in &traces {
        match run_trace_ref(tr, &mut pins) {
            Ok(()) => {}
            Err(m) => {
                if failures.len() < 40 {
                    failures.push(m);
                }
            }
        }
    }
    eprintln!("loot DRT: {} traces, {} pins hit", traces.len(), pins.len());
    let mut ps: Vec<(&String, &u32)> = pins.iter().collect();
    ps.sort();
    for (p, n) in ps {
        eprintln!("  pin {p}: {n}");
    }
    for pin in REQUIRED_PINS {
        if pins.get(*pin).copied().unwrap_or(0) == 0 {
            failures.push(format!("pin {pin} never hit"));
        }
    }
    check_stability(&mut failures, &bytes);
    for f in &failures {
        eprintln!("FAIL {f}");
    }
    assert!(failures.is_empty(), "{} loot DRT failures", failures.len());
}

// --- Draw programs + seed search (JEF-360 fenced) ---
//
// The Lean model consumes one scripted `pick` per generated count and
// never clamps it to `[min, max]`; Rust draws `urand(min, max)` (no
// draw when `min == max`). Every scripted count pick must therefore
// be Rust-realizable: in-range for wide rows, exactly `min` for fixed
// rows. The walk below consumes scripted draws in Lean order (aligned
// against golden `used_*`) and emits `DrawReq`s only for draws Rust
// really performs. Out-of-range witnesses fail loudly (JEF-360).

#[derive(Clone, Debug)]
enum DrawReq {
    Chance {
        threshold: f32,
        pass: bool,
    },
    Group {
        chances: Vec<(f32, bool)>,
        target: Option<usize>,
    },
    Pick {
        min: u32,
        max: u32,
        value: u32,
    },
    Irand {
        min: i32,
        max: i32,
        value: i32,
    },
    Die {
        value: u32,
    },
}

fn check_draw(mirror: &mut WorldRng, req: &DrawReq) -> bool {
    match req {
        DrawReq::Chance { threshold, pass } => (mirror.chance100() < *threshold) == *pass,
        DrawReq::Group { chances, target } => {
            let mut roll = mirror.chance100();
            let mut hit = None;
            for (i, (ch, ok)) in chances.iter().enumerate() {
                if !ok {
                    continue;
                }
                if *ch >= 100.0 {
                    hit = Some(i);
                    break;
                }
                roll -= *ch;
                if roll < 0.0 {
                    hit = Some(i);
                    break;
                }
            }
            hit == *target
        }
        DrawReq::Pick { min, max, value } => LootRng::urand(mirror, *min, *max) == *value,
        DrawReq::Irand { min, max, value } => {
            use mangos_spells::SpellRng;
            mirror.irand(*min, *max) == *value
        }
        // Roll dice (`resolve_roll`): `urand(1, 100)` per
        // roller in ascending-voter order.
        DrawReq::Die { value } => LootRng::urand(mirror, 1, 100) == *value,
    }
}

fn find_seed(ctx: &mut Ctx, prog: &[DrawReq], tag: &str) -> Result<u64, String> {
    const CAP: u64 = 20_000_000;
    let key = format!("{tag}:{prog:?}");
    if let Some(s) = ctx.seeds.get(&key) {
        return Ok(*s);
    }
    let mut seed = 0u64;
    while seed < CAP {
        let mut mirror = WorldRng::from_seed(seed);
        if prog.iter().all(|r| check_draw(&mut mirror, r)) {
            ctx.seeds.insert(key, seed);
            return Ok(seed);
        }
        seed += 1;
    }
    Err(format!("seed search exhausted for {tag} ({prog:?})"))
}

/// Exact `Rat` walk for explicit groups: every f32 is an exact
/// `mantissa * 2^exp`; align to the smallest exponent and walk with
/// integer math. Returns `Err` when the spread is too wide for i128
/// (fail loudly at the call site; traces stay tame).
fn rat_walk(scripted: f32, chances: &[(f32, bool)]) -> Result<Option<usize>, ()> {
    fn split(f: f32) -> (i128, i32) {
        let b = f.to_bits();
        let exp = i32::from(((b >> 23) & 0xff) as u8);
        let mant = (b & 0x7f_ffff) as i128;
        if exp == 0 {
            (mant, -149)
        } else {
            (mant | 0x80_0000, exp - 150)
        }
    }
    let mut exps = vec![split(scripted).1];
    for (ch, _) in chances {
        exps.push(split(*ch).1);
    }
    let emin = *exps.iter().min().unwrap_or(&0);
    let mut vals: Vec<i128> = Vec::new();
    for (m, e) in std::iter::once(split(scripted)).chain(chances.iter().map(|(ch, _)| split(*ch))) {
        let shift = e - emin;
        if shift > 100 {
            return Err(());
        }
        vals.push(m << shift);
    }
    let mut roll = vals[0];
    for (i, (chf, ok)) in chances.iter().enumerate() {
        if !ok {
            continue;
        }
        // At/over 100 wins at once (exact f32 compare, both sides).
        if *chf >= 100.0 {
            return Ok(Some(i));
        }
        roll -= vals[i + 1];
        if roll < 0 {
            return Ok(Some(i));
        }
    }
    Ok(None)
}

struct Walk {
    templates: Vec<FxTemplate>,
    conds: Vec<(u32, u32, u32)>,
    chances: Vec<f32>,
    picks: Vec<u32>,
    ci: usize,
    pi: usize,
    prog: Vec<DrawReq>,
}

impl Walk {
    fn next_chance(&mut self, what: &str) -> Result<f32, String> {
        let v = *self
            .chances
            .get(self.ci)
            .ok_or_else(|| format!("chance draws exhausted at {what}"))?;
        self.ci += 1;
        Ok(v)
    }

    fn next_pick(&mut self, what: &str) -> Result<u32, String> {
        let v = *self
            .picks
            .get(self.pi)
            .ok_or_else(|| format!("pick draws exhausted at {what}"))?;
        self.pi += 1;
        Ok(v)
    }

    fn team_ok(&self, cond: u32, team: u32) -> bool {
        if cond == 0 {
            return true;
        }
        match self.conds.iter().find(|(id, _, _)| *id == cond) {
            None => false,
            Some((_, ctype, cteam)) => {
                if *ctype != 6 {
                    return true;
                }
                team == 0 || team == *cteam
            }
        }
    }

    fn roll_entry(&mut self, row: &FxTemplate, what: &str) -> Result<bool, String> {
        if row.chance >= 100.0 {
            return Ok(true);
        }
        // Rates are all 1.0 in every fill (asserted at dispatch); the
        // f32 product still mirrors Rust's `chance * mult` exactly.
        let threshold = row.chance * 1.0;
        if threshold >= 100.0 {
            return Ok(true);
        }
        let draw = self.next_chance(what)?;
        let pass = draw < threshold;
        self.prog.push(DrawReq::Chance { threshold, pass });
        Ok(pass)
    }

    fn count_draw(&mut self, row: &FxTemplate, what: &str) -> Result<(), String> {
        let v = self.next_pick(what)?;
        let max1 = row.max.max(1);
        let min = row.minref as u32;
        if min < max1 {
            if v < min || v > max1 {
                return Err(format!(
                    "JEF-360: witness {v} outside [{min},{max1}] at {what}"
                ));
            }
            self.prog.push(DrawReq::Pick {
                min,
                max: max1,
                value: v,
            });
        } else if v != min {
            return Err(format!(
                "JEF-360: fixed-count witness {v} != {min} at {what}"
            ));
        }
        Ok(())
    }

    fn walk_group(
        &mut self,
        rows: &[&FxTemplate],
        team: u32,
        what: &str,
    ) -> Result<Option<FxTemplate>, String> {
        let explicit: Vec<&&FxTemplate> = rows.iter().filter(|r| r.chance != 0.0).collect();
        let equal: Vec<&&FxTemplate> = rows.iter().filter(|r| r.chance == 0.0).collect();
        if !explicit.is_empty() {
            let draw = self.next_chance(what)?;
            let chances: Vec<(f32, bool)> = explicit
                .iter()
                .map(|r| (r.chance * 1.0, self.team_ok(r.cond, team)))
                .collect();
            let target = rat_walk(draw, &chances)
                .map_err(|()| format!("rat walk spread too wide at {what}"))?;
            self.prog.push(DrawReq::Group { chances, target });
            if let Some(i) = target {
                return Ok(Some((*explicit[i]).clone()));
            }
        }
        if equal.is_empty() {
            return Ok(None);
        }
        let conditional = equal.iter().any(|r| r.cond != 0);
        let pool: Vec<usize> = if !conditional || team == 0 {
            (0..equal.len()).collect()
        } else {
            equal
                .iter()
                .enumerate()
                .filter(|(_, r)| self.team_ok(r.cond, team))
                .map(|(i, _)| i)
                .collect()
        };
        if pool.is_empty() {
            return Ok(None);
        }
        let pick = self.next_pick(what)?;
        if pool.len() == 1 {
            // Latent model/code quirk: Lean consumes a pick, Rust
            // `urand(0, 0)` draws nothing. Pinned when hit.
            return Ok(Some((*equal[pool[0]]).clone()));
        }
        let idx = pool[(pick as usize) % pool.len()];
        self.prog.push(DrawReq::Pick {
            min: 0,
            max: (pool.len() - 1) as u32,
            value: (pick as usize % pool.len()) as u32,
        });
        Ok(Some((*equal[idx]).clone()))
    }

    fn walk_template(
        &mut self,
        store: u32,
        loot: u32,
        group_only: u32,
        team: u32,
        what: &str,
    ) -> Result<(), String> {
        let rows: Vec<FxTemplate> = self
            .templates
            .iter()
            .filter(|r| r.store == store && r.loot == loot)
            .cloned()
            .collect();
        if group_only > 0 {
            let grows: Vec<&FxTemplate> = rows
                .iter()
                .filter(|r| r.group == group_only && r.minref > 0)
                .collect();
            if let Some(hit) = self.walk_group(&grows, team, what)? {
                self.count_draw(&hit, what)?;
            }
            return Ok(());
        }
        for row in &rows {
            if row.group > 0 && row.minref > 0 {
                continue;
            }
            if !self.roll_entry(row, what)? {
                continue;
            }
            if row.minref < 0 {
                for _ in 0..row.max {
                    self.walk_template(3, (-row.minref) as u32, row.group, team, what)?;
                }
            } else {
                self.count_draw(row, what)?;
            }
        }
        let mut groups: Vec<u32> = rows
            .iter()
            .filter(|r| r.group > 0 && r.minref > 0)
            .map(|r| r.group)
            .collect();
        groups.sort_unstable();
        groups.dedup();
        for g in groups {
            let grows: Vec<&FxTemplate> = rows
                .iter()
                .filter(|r| r.group == g && r.minref > 0)
                .collect();
            if let Some(hit) = self.walk_group(&grows, team, what)? {
                self.count_draw(&hit, what)?;
            }
        }
        Ok(())
    }
}

fn f32_list(inp: &Obj, k: &str) -> Result<Vec<f32>, String> {
    let mut out = Vec::new();
    for v in as_arr(get(inp, k)?, k)? {
        out.push(f32_of(v, k)?);
    }
    Ok(out)
}

fn u32_list(inp: &Obj, k: &str) -> Result<Vec<u32>, String> {
    as_u32_list(get(inp, k)?, k)
}

// Exact `rate != 1.0`: the wide-money arm only supports the unrated case.
#[allow(clippy::float_cmp)]
fn money_walk(min: u32, max: u32, rate: f32, w: &mut Walk, what: &str) -> Result<(), String> {
    if max == 0 || max <= min {
        return Ok(());
    }
    let v = w.next_pick(what)?;
    if max - min < 32700 {
        if v < min || v > max {
            return Err(format!("JEF-360: money witness {v} outside [{min},{max}]"));
        }
        w.prog.push(DrawReq::Pick { min, max, value: v });
    } else {
        if rate != 1.0 {
            return Err(format!("wide money arm with rate {rate}"));
        }
        if v < min >> 8 || v > max >> 8 {
            return Err(format!("JEF-360: wide money witness {v}"));
        }
        w.prog.push(DrawReq::Pick {
            min: min >> 8,
            max: max >> 8,
            value: v,
        });
    }
    Ok(())
}

fn check_used(w: &Walk, lean: &Obj, t: &str, step: usize, what: &str) -> Result<(), String> {
    // Early-return verdicts carry no consumption keys (nothing consumed).
    let uc = match get(lean, "used_chance") {
        Ok(v) => as_u32(v, "used_chance").map_err(|m| err(t, step, m))?,
        Err(_) => 0,
    };
    let up = match get(lean, "used_pick") {
        Ok(v) => as_u32(v, "used_pick").map_err(|m| err(t, step, m))?,
        Err(_) => 0,
    };
    if uc as usize != w.ci || up as usize != w.pi {
        return Err(err(
            t,
            step,
            format!("{what}: used {uc}/{up} != walked {}/{}", w.ci, w.pi),
        ));
    }
    Ok(())
}

fn new_walk(ctx: &Ctx, inp: &Obj) -> Result<Walk, String> {
    Ok(Walk {
        templates: ctx.fx.templates.clone(),
        conds: ctx.fx.conds.clone(),
        chances: f32_list(inp, "chance")?,
        picks: u32_list(inp, "pick")?,
        ci: 0,
        pi: 0,
        prog: Vec::new(),
    })
}

fn set_searched_rng(
    ctx: &mut Ctx,
    t: &str,
    step: usize,
    prog: &[DrawReq],
    tag: &str,
) -> Result<(), String> {
    if prog.is_empty() {
        return Ok(());
    }
    let seed = find_seed(ctx, prog, tag).map_err(|m| err(t, step, m))?;
    ctx.map.rng = WorldRng::from_seed(seed);
    Ok(())
}

fn do_gen_money(ctx: &mut Ctx, t: &str, step: usize, inp: &Obj, lean: &Obj) -> Result<(), String> {
    use mangos_world_data::loot::{LootRates, LootRollCtx};
    let min = in_u32(inp, "min_amount").map_err(|m| err(t, step, m))?;
    let max = in_u32(inp, "max_amount").map_err(|m| err(t, step, m))?;
    let rate = f32_of(
        get(inp, "money_rate").map_err(|m| err(t, step, m))?,
        "money_rate",
    )
    .map_err(|m| err(t, step, m))?;
    let mut w = new_walk(ctx, inp).map_err(|m| err(t, step, m))?;
    money_walk(min, max, rate, &mut w, "gen_money").map_err(|m| err(t, step, m))?;
    check_used(&w, lean, t, step, "gen_money")?;
    set_searched_rng(ctx, t, step, &w.prog, "gen_money")?;
    let map = &mut ctx.map;
    let mut rctx = LootRollCtx {
        rng: &mut map.rng,
        prototypes: &map.stores.item_prototypes,
        rates: LootRates {
            money: rate,
            ..LootRates::default()
        },
        team: 469,
        condition_team: &|_| None,
    };
    let gold = mangos_world_data::loot::generate_money_loot(&mut rctx, min, max);
    let exp = as_u32(get(lean, "gold")?, "gold").map_err(|m| err(t, step, m))?;
    if gold != exp {
        return Err(err(t, step, format!("gold {gold} != {exp}")));
    }
    drain_clean(ctx, t, step, "gen_money")?;
    pin(ctx, "gen_money");
    Ok(())
}

fn do_gen_questdrop(
    ctx: &mut Ctx,
    t: &str,
    step: usize,
    inp: &Obj,
    lean: &Obj,
) -> Result<(), String> {
    let store_id = in_u32(inp, "store").map_err(|m| err(t, step, m))?;
    let loot = in_u32(inp, "loot").map_err(|m| err(t, step, m))?;
    let group = in_u32(inp, "gen_group").map_err(|m| err(t, step, m))?;
    let store_rows: Vec<(u32, LootStoreItem)> = ctx
        .fx
        .templates
        .iter()
        .filter(|r| r.store == store_id)
        .map(|r| (r.loot, fx_row_to_store_item(r)))
        .collect();
    let ref_rows: Vec<(u32, LootStoreItem)> = ctx
        .fx
        .templates
        .iter()
        .filter(|r| r.store == 3)
        .map(|r| (r.loot, fx_row_to_store_item(r)))
        .collect();
    let store = LootStore::from_fixtures_for_tests(store_rows, store_id != 3);
    let refs = LootStore::from_fixtures_for_tests(ref_rows, false);
    let got = store
        .get(loot)
        .is_some_and(|tp| tp.has_quest_drop(&refs, group as u8));
    let exp = as_bool(get(lean, "has")?, "has").map_err(|m| err(t, step, m))?;
    if got != exp {
        return Err(err(t, step, format!("has_quest_drop {got} != {exp}")));
    }
    drain_clean(ctx, t, step, "gen_questdrop")?;
    pin(ctx, "gen_questdrop");
    Ok(())
}

fn fx_row_to_store_item(r: &FxTemplate) -> LootStoreItem {
    LootStoreItem {
        itemid: r.item,
        chance: r.chance,
        group: r.group as u8,
        condition_id: r.cond as u16,
        mincount_or_ref: r.minref,
        maxcount: r.max as u8,
        needs_quest: r.quest,
    }
}

// Exact `rr != 1.0`: traces only cover the unrated reference arm.
#[allow(clippy::float_cmp)]
fn do_gen_loot(ctx: &mut Ctx, t: &str, step: usize, inp: &Obj, lean: &Obj) -> Result<(), String> {
    use mangos_world_data::loot::{LootRates, LootRollCtx, LootStores};
    let store_id = in_u32(inp, "store").map_err(|m| err(t, step, m))?;
    let loot = in_u32(inp, "loot").map_err(|m| err(t, step, m))?;
    let team = in_u32(inp, "team").map_err(|m| err(t, step, m))?;
    // Rate envelope: every scripted rate is 1.0 (the one rate-2 case is
    // a gen_money step, handled there).
    if !u32_list(inp, "qrates")
        .map_err(|m| err(t, step, m))?
        .is_empty()
    {
        return Err(err(t, step, "qrates nonempty".to_owned()));
    }
    let rr = f32_of(
        get(inp, "ref_rate").map_err(|m| err(t, step, m))?,
        "ref_rate",
    )
    .map_err(|m| err(t, step, m))?;
    if rr != 1.0 {
        return Err(err(t, step, "ref_rate != 1".to_owned()));
    }
    let mut w = new_walk(ctx, inp).map_err(|m| err(t, step, m))?;
    w.walk_template(store_id, loot, 0, team, "gen_loot")
        .map_err(|m| err(t, step, m))?;
    check_used(&w, lean, t, step, "gen_loot")?;
    set_searched_rng(ctx, t, step, &w.prog, "gen_loot")?;
    let store_rows: Vec<(u32, LootStoreItem)> = ctx
        .fx
        .templates
        .iter()
        .filter(|r| r.store == store_id)
        .map(|r| (r.loot, fx_row_to_store_item(r)))
        .collect();
    let ref_rows: Vec<(u32, LootStoreItem)> = ctx
        .fx
        .templates
        .iter()
        .filter(|r| r.store == 3)
        .map(|r| (r.loot, fx_row_to_store_item(r)))
        .collect();
    let store = LootStore::from_fixtures_for_tests(store_rows, store_id != 3);
    let refs = LootStore::from_fixtures_for_tests(ref_rows, false);
    let stores = LootStores {
        reference: refs,
        ..LootStores::default()
    };
    let conds = ctx.fx.conds.clone();
    let map = &mut ctx.map;
    let mut rctx = LootRollCtx {
        rng: &mut map.rng,
        prototypes: &map.stores.item_prototypes,
        rates: LootRates::default(),
        team,
        condition_team: &|id| {
            conds
                .iter()
                .find(|(cid, _, _)| *cid == u32::from(id))
                .map(|(_, ctype, cteam)| if *ctype == 6 { *cteam } else { 0 })
        },
    };
    let got = mangos_world_data::loot::generate_loot(&mut rctx, &stores, &store, loot);
    let exp = get(lean, "generated").map_err(|m| err(t, step, m))?;
    match (got, exp) {
        (None, Json::Null) => {}
        (Some(g), Json::Obj(o)) => check_generated(o, &g).map_err(|m| err(t, step, m))?,
        (None, _) => return Err(err(t, step, "generated some, golden null".to_owned())),
        (Some(_), _) => return Err(err(t, step, "generated null, golden some".to_owned())),
    }
    drain_clean(ctx, t, step, "gen_loot")?;
    pin(ctx, "gen_loot");
    Ok(())
}

fn check_generated(exp: &Obj, got: &mangos_world_data::loot::GeneratedLoot) -> Result<(), String> {
    for (k, items) in [("items", &got.items), ("quest", &got.quest_items)] {
        let arr = as_arr(get(exp, k)?, k)?;
        if arr.len() != items.len() {
            return Err(format!("{k}: {} != {}", arr.len(), items.len()));
        }
        for (e, g) in arr.iter().zip(items.iter()) {
            let o = as_obj(e, "genitem")?;
            if as_u32(get(o, "id")?, "id")? != g.itemid {
                return Err(format!("{k} id"));
            }
            if as_u32(get(o, "count")?, "count")? != u32::from(g.count) {
                return Err(format!("{k} count"));
            }
            if as_u32(get(o, "cond")?, "cond")? != u32::from(g.condition_id) {
                return Err(format!("{k} cond"));
            }
            if as_bool(get(o, "quest")?, "quest")? != g.needs_quest {
                return Err(format!("{k} quest"));
            }
            if as_bool(get(o, "ffa")?, "ffa")? != g.freeforall {
                return Err(format!("{k} ffa"));
            }
        }
    }
    if as_bool(get(exp, "ffa_flag")?, "ffa_flag")? != got.has_ffa_quest_items {
        return Err("ffa_flag".to_owned());
    }
    Ok(())
}

fn mirror_body_looter(
    ctx: &Ctx,
    victim: ObjectGuid,
    killer: Option<ObjectGuid>,
) -> Option<ObjectGuid> {
    match ctx.map.loot_taps.get(&victim).copied() {
        Some(tap) if tap.recipient.is_player() && ctx.map.players.contains_key(&tap.recipient) => {
            Some(tap.recipient)
        }
        Some(tap) if !tap.recipient.is_player() => None,
        _ => killer.and_then(|k| ctx.map.affecting_player(k)),
    }
}

fn do_gen_creature(
    ctx: &mut Ctx,
    t: &str,
    step: usize,
    inp: &Obj,
    lean: &Obj,
) -> Result<(), String> {
    use mangos_protocol::update_field_table::offsets;
    let c = in_usize(inp, "cidx").map_err(|m| err(t, step, m))?;
    let victim_sel = in_i64(inp, "victim").map_err(|m| err(t, step, m))?;
    let pet_victim = in_bool(inp, "victim_is_pet").map_err(|m| err(t, step, m))?;
    let guid = creature_guid(ctx, c, t).map_err(|m| err(t, step, m))?;
    let killer = if victim_sel < 0 {
        None
    } else {
        Some(player_guid(ctx, victim_sel as usize, t).map_err(|m| err(t, step, m))?)
    };
    // Pet-victim overlay (per-step; the pets map is not projected).
    let mut pet_guard = false;
    if pet_victim {
        let owner = player_guid(ctx, 0, t).map_err(|m| err(t, step, m))?;
        ctx.map.pets.insert(
            guid,
            crate::pets::PetState {
                owner,
                pet_number: 0,
                pet_type: 1,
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
                enabled: true,
            },
        );
        pet_guard = true;
    }
    let looter = mirror_body_looter(ctx, guid, killer);
    let mut w = new_walk(ctx, inp).map_err(|m| err(t, step, m))?;
    let disabled = ctx.map.stores.loot.disabled_maps.contains(&ctx.map.map_id);
    let is_pet = ctx.map.is_pet(guid);
    if !disabled && !is_pet {
        if let Some(looter) = looter {
            let team = ctx.map.player_team_id(looter);
            let loot_id = ctx
                .map
                .creatures
                .get(&guid)
                .and_then(|cr| ctx.map.stores.creature_templates.get(cr.info.entry))
                .map_or(0, |tp| tp.loot_id);
            w.walk_template(0, loot_id, 0, team, "gen_creature")
                .map_err(|m| err(t, step, m))?;
            let (gmin, gmax) = ctx
                .map
                .creatures
                .get(&guid)
                .and_then(|cr| ctx.map.stores.creature_templates.get(cr.info.entry))
                .map_or((0, 0), |tp| (tp.gold_min, tp.gold_max));
            money_walk(gmin, gmax, 1.0, &mut w, "gen_creature").map_err(|m| err(t, step, m))?;
        }
    }
    check_used(&w, lean, t, step, "gen_creature")?;
    set_searched_rng(ctx, t, step, &w.prog, "gen_creature")?;
    ctx.map.generate_creature_loot(guid, killer);
    if pet_guard {
        ctx.map.pets.remove(&guid);
    }
    drain_clean(ctx, t, step, "gen_creature")?;
    let generated = ctx.map.loots.contains_key(&guid);
    let exp_gen = as_bool(get(lean, "generated")?, "generated").map_err(|m| err(t, step, m))?;
    if generated != exp_gen {
        return Err(err(t, step, format!("generated {generated} != {exp_gen}")));
    }
    let flag = ctx.map.creatures.get(&guid).is_some_and(|cr| {
        cr.unit
            .world
            .object
            .values()
            .get_u32(offsets::UNIT_DYNAMIC_FLAGS)
            & mangos_entities::update::UNIT_DYNFLAG_LOOTABLE
            != 0
    });
    let exp_flag = as_bool(get(lean, "flag")?, "flag").map_err(|m| err(t, step, m))?;
    if flag != exp_flag {
        return Err(err(t, step, format!("flag {flag} != {exp_flag}")));
    }
    let exp_state = get(lean, "state").map_err(|m| err(t, step, m))?;
    match (ctx.map.loots.get(&guid), exp_state) {
        (None, Json::Null) => {}
        (Some(s), Json::Obj(o)) => {
            check_loot_state(o, s, "gen state", None).map_err(|m| err(t, step, m))?;
        }
        (None, _) => return Err(err(t, step, "state some, golden null".to_owned())),
        (Some(_), _) => return Err(err(t, step, "state null, golden some".to_owned())),
    }
    pin(ctx, "gen_creature");
    Ok(())
}

// --- Packet decode + view/starts compare ---

struct Pkt {
    to: u32,
    op: u16,
    body: Vec<u8>,
}

fn drain_pkts(ctx: &mut Ctx, t: &str, step: usize, what: &str) -> Result<Vec<Pkt>, String> {
    let mut out = Vec::new();
    for e in ctx.map.drain_events() {
        match e {
            MapEvent::Packet { to, packet } => out.push(Pkt {
                to: to.counter(),
                op: packet.opcode(),
                body: packet.body().to_vec(),
            }),
            other => {
                return Err(err(t, step, format!("{what}: non-packet event {other:?}")));
            }
        }
    }
    Ok(out)
}

fn rd_u8(b: &[u8], o: &mut usize) -> Result<u8, String> {
    b.get(*o)
        .copied()
        .ok_or_else(|| "short packet".to_owned())
        .inspect(|_| *o += 1)
}

fn rd_u32(b: &[u8], o: &mut usize) -> Result<u32, String> {
    let w = b.get(*o..*o + 4).ok_or_else(|| "short packet".to_owned())?;
    *o += 4;
    Ok(u32::from_le_bytes([w[0], w[1], w[2], w[3]]))
}

fn rd_u64(b: &[u8], o: &mut usize) -> Result<u64, String> {
    let w = b.get(*o..*o + 8).ok_or_else(|| "short packet".to_owned())?;
    *o += 8;
    Ok(u64::from_le_bytes([
        w[0], w[1], w[2], w[3], w[4], w[5], w[6], w[7],
    ]))
}

fn check_view(exp: &Obj, body: &[u8], what: &str) -> Result<(), String> {
    let mut o = 0;
    let _guid = rd_u64(body, &mut o)?;
    let wire = rd_u8(body, &mut o)?;
    if as_u32(get(exp, "wire")?, "wire")? != u32::from(wire) {
        return Err(format!("{what}: view wire"));
    }
    let gold = rd_u32(body, &mut o)?;
    if as_u32(get(exp, "gold")?, "gold")? != gold {
        return Err(format!("{what}: view gold {gold}"));
    }
    let count = rd_u8(body, &mut o)?;
    let slots = as_arr(get(exp, "slots")?, "slots")?;
    if slots.len() != count as usize {
        return Err(format!("{what}: view {} slots != {count}", slots.len()));
    }
    for (i, s) in slots.iter().enumerate() {
        let so = as_obj(s, "slot")?;
        let w = format!("{what} slot {i}");
        if as_u32(get(so, "wire")?, "wire")? != u32::from(rd_u8(body, &mut o)?) {
            return Err(format!("{w}: wire"));
        }
        if as_u32(get(so, "item")?, "item")? != rd_u32(body, &mut o)? {
            return Err(format!("{w}: item"));
        }
        if as_u32(get(so, "count")?, "count")? != rd_u32(body, &mut o)? {
            return Err(format!("{w}: count"));
        }
        if as_u32(get(so, "display")?, "display")? != rd_u32(body, &mut o)? {
            return Err(format!("{w}: display"));
        }
        if rd_u32(body, &mut o)? != 0 || rd_u32(body, &mut o)? != 0 {
            return Err(format!("{w}: pad"));
        }
        if as_u32(get(so, "slot_type")?, "slot_type")? != u32::from(rd_u8(body, &mut o)?) {
            return Err(format!("{w}: slot_type"));
        }
    }
    if o != body.len() {
        return Err(format!("{what}: view trailing bytes"));
    }
    Ok(())
}

fn loot_response_kind(body: &[u8]) -> Result<(u64, u8, Option<u8>), String> {
    // (guid, wire-or-0, error-or-None). Errors: guid + 0 + err.
    let mut o = 0;
    let guid = rd_u64(body, &mut o)?;
    let wire = rd_u8(body, &mut o)?;
    if wire == 0 {
        let code = rd_u8(body, &mut o)?;
        return Ok((guid, 0, Some(code)));
    }
    Ok((guid, wire, None))
}

#[allow(clippy::too_many_lines)]
fn check_starts(
    ctx: &Ctx,
    t: &str,
    step: usize,
    guid: ObjectGuid,
    pkts: &[Pkt],
    exp: &Vec<Json>,
    what: &str,
) -> Result<(), String> {
    use mangos_protocol::opcode_table::opcode_id;
    let e = |m: String| err(t, step, format!("{what}: {m}"));
    let state = ctx.map.loots.get(&guid);
    // Collect START_ROLL packets keyed by slot.
    let mut starts: HashMap<u8, Vec<u32>> = HashMap::new();
    let mut won: HashMap<u8, (u32, u8)> = HashMap::new();
    for p in pkts {
        if p.op == opcode_id::SMSG_LOOT_START_ROLL {
            let mut o = 0;
            let _g = rd_u64(&p.body, &mut o).map_err(&e)?;
            let slot = rd_u32(&p.body, &mut o).map_err(&e)? as u8;
            let _item = rd_u32(&p.body, &mut o).map_err(&e)?;
            let _z1 = rd_u32(&p.body, &mut o).map_err(&e)?;
            let _z2 = rd_u32(&p.body, &mut o).map_err(&e)?;
            let cd = rd_u32(&p.body, &mut o).map_err(&e)?;
            if cd != 60_000 {
                return Err(e(format!("start countdown {cd}")));
            }
            starts.entry(slot).or_default().push(p.to);
        } else if p.op == opcode_id::SMSG_LOOT_ROLL_WON {
            let mut o = 0;
            let _g = rd_u64(&p.body, &mut o).map_err(&e)?;
            let slot = rd_u32(&p.body, &mut o).map_err(&e)? as u8;
            let _item = rd_u32(&p.body, &mut o).map_err(&e)?;
            let _z1 = rd_u32(&p.body, &mut o).map_err(&e)?;
            let _z2 = rd_u32(&p.body, &mut o).map_err(&e)?;
            let winner = rd_u64(&p.body, &mut o).map_err(&e)?;
            let die = rd_u8(&p.body, &mut o).map_err(&e)?;
            let _kind = rd_u8(&p.body, &mut o).map_err(&e)?;
            won.insert(slot, (ObjectGuid::from_raw(winner).counter(), die));
        }
    }
    let mut seen_slots: HashSet<u8> = HashSet::new();
    for s in exp {
        let o = as_obj(s, "start").map_err(&e)?;
        let slot = as_u32(get(o, "slot").map_err(&e)?, "slot").map_err(&e)? as u8;
        let mut exp_voters: Vec<u32> = Vec::new();
        for v in as_arr(get(o, "voters").map_err(&e)?, "voters").map_err(&e)? {
            exp_voters.push(as_u32(v, "voter").map_err(&e)?);
        }
        exp_voters.sort_unstable();
        let outcome = get(o, "outcome").map_err(&e)?;
        match outcome {
            Json::Str(s) if s == "started" => {
                let roll = state
                    .and_then(|st| st.rolls.iter().find(|r| r.item_slot == slot))
                    .ok_or_else(|| e(format!("slot {slot} roll missing")))?;
                let mut got_voters: Vec<u32> = roll.votes.keys().copied().collect();
                got_voters.sort_unstable();
                if got_voters != exp_voters {
                    return Err(e(format!(
                        "slot {slot} voters {got_voters:?} != {exp_voters:?}"
                    )));
                }
                let mut got_to: Vec<u32> = starts.get(&slot).cloned().unwrap_or_default();
                got_to.sort_unstable();
                if got_to != exp_voters {
                    return Err(e(format!(
                        "slot {slot} start-to {got_to:?} != {exp_voters:?}"
                    )));
                }
            }
            Json::Str(s) if s == "novoters" => {
                if state.is_some_and(|st| st.rolls.iter().any(|r| r.item_slot == slot)) {
                    return Err(e(format!("slot {slot} unexpected roll")));
                }
                if starts.contains_key(&slot) || won.contains_key(&slot) {
                    return Err(e(format!("slot {slot} unexpected start packets")));
                }
            }
            Json::Obj(oo) => {
                let kind = as_str(get(oo, "kind").map_err(&e)?, "kind").map_err(&e)?;
                if kind != "single" {
                    return Err(e(format!("start outcome {kind}")));
                }
                let winner = as_u32(get(oo, "winner").map_err(&e)?, "winner").map_err(&e)?;
                let (w, _) = won
                    .get(&slot)
                    .ok_or_else(|| e(format!("slot {slot} won packet missing")))?;
                if *w != winner {
                    return Err(e(format!("slot {slot} winner {w} != {winner}")));
                }
                if exp_voters != vec![winner] {
                    return Err(e(format!("slot {slot} single voters")));
                }
            }
            _ => return Err(e("start outcome shape".to_owned())),
        }
        seen_slots.insert(slot);
    }
    // No extra rolls or start packets.
    if let Some(st) = state {
        for r in &st.rolls {
            if !seen_slots.contains(&r.item_slot) {
                return Err(e(format!("extra roll slot {}", r.item_slot)));
            }
        }
    }
    for slot in starts.keys().chain(won.keys()) {
        if !seen_slots.contains(slot) {
            return Err(e(format!("extra start packets slot {slot}")));
        }
    }
    Ok(())
}

fn mirror_recipient(ctx: &Ctx, guid: ObjectGuid) -> Result<Option<ObjectGuid>, String> {
    let tap = match ctx.map.loot_taps.get(&guid) {
        None => return Ok(None),
        Some(t) => *t,
    };
    if tap.recipient.is_player() && ctx.map.players.contains_key(&tap.recipient) {
        let still_grouped = match tap.group_id {
            None => true,
            Some(g) => ctx
                .map
                .players
                .get(&tap.recipient)
                .is_some_and(|e| e.player.group_id == Some(g)),
        };
        if still_grouped {
            return Ok(Some(tap.recipient));
        }
    }
    let Some(g) = tap.group_id else {
        return Ok(None);
    };
    let cands: Vec<ObjectGuid> = ctx
        .map
        .players
        .iter()
        .filter(|(_, e)| e.player.group_id == Some(g))
        .map(|(k, _)| *k)
        .collect();
    match cands.len() {
        0 => Ok(None),
        1 => Ok(Some(cands[0])),
        _ => Err("honest gap: multi-member recipient fallback".to_owned()),
    }
}

fn check_usable_starts(
    ctx: &Ctx,
    t: &str,
    step: usize,
    guid: ObjectGuid,
    usable: &[bool],
    exp_starts: &Vec<Json>,
) -> Result<(), String> {
    let e = |m: String| err(t, step, m);
    let Some(state) = ctx.map.loots.get(&guid) else {
        return Ok(());
    };
    for s in exp_starts {
        let o = as_obj(s, "start").map_err(&e)?;
        let outcome = get(o, "outcome").map_err(&e)?;
        if !matches!(outcome, Json::Str(s) if s == "started") {
            continue;
        }
        let slot = as_u32(get(o, "slot").map_err(&e)?, "slot").map_err(&e)? as usize;
        let item = state
            .items
            .get(slot)
            .ok_or_else(|| e("start slot".to_owned()))?;
        let proto = ctx
            .map
            .stores
            .item_prototypes
            .get(item.itemid)
            .ok_or_else(|| e("start proto".to_owned()))?;
        for (i, u) in usable.iter().enumerate() {
            let pg = player_guid(ctx, i, t).map_err(&e)?;
            let Some(en) = ctx.map.players.get(&pg) else {
                continue;
            };
            if (ctx.map.can_use_item(&en.player, proto) == crate::inventory::ERR_OK) != *u {
                return Err(e(format!("usable[{i}]")));
            }
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn walk_copen_fill(
    ctx: &Ctx,
    w: &mut Walk,
    kkind: crate::loot::CreatureLootKind,
    pg: ObjectGuid,
    cg: ObjectGuid,
    lean: &Obj,
    t: &str,
    step: usize,
) -> Result<(), String> {
    use crate::loot::CreatureLootKind;
    let e = |m: String| err(t, step, m);
    let tpl_loot = |f: fn(&mangos_world_data::creature_template::CreatureInfo) -> u32| {
        ctx.map
            .creatures
            .get(&cg)
            .and_then(|cr| ctx.map.stores.creature_templates.get(cr.info.entry))
            .map_or(0, f)
    };
    match kkind {
        CreatureLootKind::Pickpocket => {
            if ctx.map.pickpocketed.contains(&cg) {
                // Refill consumes draws, serve does not; the golden used
                // counts drive the WALK SHAPE (behavior verified post-hoc).
                let up = as_u32(get(lean, "used_pick").map_err(&e)?, "used_pick").map_err(&e)?;
                let uc =
                    as_u32(get(lean, "used_chance").map_err(&e)?, "used_chance").map_err(&e)?;
                if up > 0 || uc > 0 {
                    let team = ctx.map.player_team_id(pg);
                    w.walk_template(
                        6,
                        tpl_loot(|tp| tp.pickpocket_loot_id),
                        0,
                        team,
                        "pp refill",
                    )
                    .map_err(&e)?;
                }
            } else {
                let team = ctx.map.player_team_id(pg);
                w.walk_template(6, tpl_loot(|tp| tp.pickpocket_loot_id), 0, team, "pp fill")
                    .map_err(&e)?;
                let vh = ctx.map.unit_level(cg) / 2;
                let ch = ctx.map.unit_level(pg) / 2;
                let a = w.next_pick("pp extra").map_err(&e)?;
                let b = w.next_pick("pp extra").map_err(&e)?;
                if a > vh || b > ch {
                    return Err(e(format!("JEF-360: pp extra witness {a},{b} vs {vh},{ch}")));
                }
                if vh > 0 {
                    w.prog.push(DrawReq::Pick {
                        min: 0,
                        max: vh,
                        value: a,
                    });
                } else if a != 0 {
                    return Err(e("JEF-360: pp extra fixed nonzero".to_owned()));
                }
                if ch > 0 {
                    w.prog.push(DrawReq::Pick {
                        min: 0,
                        max: ch,
                        value: b,
                    });
                } else if b != 0 {
                    return Err(e("JEF-360: pp extra fixed nonzero".to_owned()));
                }
            }
        }
        CreatureLootKind::Skinning => {
            if ctx.map.loots.get(&cg).is_none_or(|s| !s.loot_for_skin) {
                let team = match mirror_recipient(ctx, cg).map_err(&e)? {
                    Some(r) => ctx.map.player_team_id(r),
                    None => ctx.map.player_team_id(pg),
                };
                w.walk_template(5, tpl_loot(|tp| tp.skinning_loot_id), 0, team, "skin fill")
                    .map_err(&e)?;
            }
        }
        CreatureLootKind::Corpse => {}
    }
    Ok(())
}

/// True when releasing this GO window draws rng (vein
/// chests on the vein arm, holes). Mirrors
/// `LootWindow.goRelease` gating: FFA temp chests and
/// partial (unlooted) chest/hole releases draw nothing.
fn go_release_uses_rng(ctx: &Ctx, guid: ObjectGuid) -> bool {
    let Some(go) = ctx.map.gameobjects.get(&guid) else {
        return false;
    };
    let st = ctx.map.loots.get(&guid);
    if go.info.go_type == 25 {
        // Holes draw unless the release takes the
        // partial (unlooted) arm.
        let looted = st.is_none_or(|s| s.gold == 0 && s.unlooted_count == 0);
        return looted;
    }
    if go.info.go_type != 3 {
        return false;
    }
    let (mn, mx) = (go.info.data_u32(4), go.info.data_u32(5));
    if mn == 0 || mx <= mn {
        return false;
    }
    let has_ffa = st.is_some_and(|s| s.has_ffa_quest_items);
    if has_ffa && !go.spawned_by_default {
        return false;
    }
    st.is_none_or(|s| s.gold == 0 && s.unlooted_count == 0)
}

#[allow(clippy::too_many_lines)]
fn do_copen(ctx: &mut Ctx, t: &str, step: usize, inp: &Obj, lean: &Obj) -> Result<(), String> {
    use crate::loot::CreatureLootKind;
    use mangos_protocol::opcode_table::opcode_id;
    let e = |m: String| err(t, step, m);
    let p = in_usize(inp, "player").map_err(&e)?;
    let c = in_usize(inp, "cidx").map_err(&e)?;
    let kind = in_u32(inp, "kind").map_err(&e)?;
    let pg = player_guid(ctx, p, t).map_err(&e)?;
    let cg = creature_guid(ctx, c, t).map_err(&e)?;
    // Hostile cross-check (real faction read vs scripted gate input).
    let hostile = crate::map::Map::is_hostile_pair(pg, cg);
    if hostile != in_bool(inp, "hostile").map_err(&e)? {
        return Err(e("hostile cross-check".to_owned()));
    }
    // No RNG-consuming GO release may hide inside an open:
    // vein chests and holes draw on release, which would
    // escape the scripted program. Plain releases ride
    // along (the model releases prior windows too).
    if let Some(w) = ctx.map.player_loot_guid.get(&pg) {
        if w.is_game_object() {
            if go_release_uses_rng(ctx, *w) {
                return Err(e("rng GO release across open".to_owned()));
            }
            pin(ctx, "copen-after-go-release");
        }
    }
    let marked_pre = ctx.map.pickpocketed.contains(&cg);
    // Content-only snapshot (see the pp_action serve
    // compare below): session bookkeeping churns across
    // release/reopen.
    let stored_pre = ctx.map.loots.get(&cg).map(|s| {
        let mut c = s.clone();
        c.players_looting.clear();
        format!("{c:?}")
    });
    let ckind = match kind {
        1 => CreatureLootKind::Pickpocket,
        2 => CreatureLootKind::Skinning,
        _ => CreatureLootKind::Corpse,
    };
    // Draw program for fills. An empty script means no fill runs on
    // this path (release/didntkill/serve arms); a non-empty script
    // that runs dry is an authoring bug and fails in the walk.
    let mut w = new_walk(ctx, inp).map_err(&e)?;
    let scripted = !w.chances.is_empty() || !w.picks.is_empty();
    if scripted {
        walk_copen_fill(ctx, &mut w, ckind, pg, cg, lean, t, step)?;
        check_used(&w, lean, t, step, "copen")?;
    } else {
        check_used(&w, lean, t, step, "copen")?;
    }
    set_searched_rng(ctx, t, step, &w.prog, "copen")?;
    let cflag_pre = ctx.map.creatures.get(&cg).is_some_and(|cr| {
        cr.unit
            .world
            .object
            .values()
            .get_u32(mangos_protocol::update_field_table::offsets::UNIT_DYNAMIC_FLAGS)
            & mangos_entities::update::UNIT_DYNFLAG_LOOTABLE
            != 0
    });
    if kind == 0 {
        ctx.map.handle_loot(pg, cg);
        pin(ctx, "copen-via-handle_loot");
    } else {
        ctx.map.open_creature_loot_window(pg, cg, ckind);
        pin(ctx, "copen-direct");
    }
    let pkts = drain_pkts(ctx, t, step, "copen").map_err(&e)?;
    // Gate from packets referencing the new window.
    let mut gate = String::new();
    let mut view_body: Option<Vec<u8>> = None;
    for pk in &pkts {
        if pk.op == opcode_id::SMSG_LOOT_RELEASE_RESPONSE {
            let mut o = 0;
            let g = rd_u64(&pk.body, &mut o).map_err(&e)?;
            if g == cg.raw() {
                gate = "release".to_owned();
            }
        } else if pk.op == opcode_id::SMSG_LOOT_RESPONSE {
            let (g, _wire, errc) = loot_response_kind(&pk.body).map_err(&e)?;
            if g != cg.raw() {
                continue;
            }
            match errc {
                Some(0) => gate = "didntkill".to_owned(),
                Some(4) => gate = "toofar".to_owned(),
                Some(c) => return Err(e(format!("unexpected loot error {c}"))),
                None => {
                    gate = "proceed".to_owned();
                    view_body = Some(pk.body.clone());
                }
            }
        }
    }
    if gate.is_empty() {
        return Err(e("no gate packets".to_owned()));
    }
    let exp_gate = in_str(lean, "gate").map_err(&e)?;
    if gate != exp_gate {
        return Err(e(format!("gate {gate} != {exp_gate}")));
    }
    pin(ctx, &format!("gate-{gate}"));
    if gate == "proceed" {
        if let Ok(vj) = get(lean, "view") {
            let vo = as_obj(vj, "view").map_err(&e)?;
            let body = view_body
                .as_ref()
                .ok_or_else(|| e("view packet missing".to_owned()))?;
            check_view(vo, body, "copen").map_err(&e)?;
        }
        if kind == 0 && get(lean, "perm").is_ok() {
            let perm = perm_label(ctx.map.loot_permission(pg, cg));
            let exp_perm = in_str(lean, "perm").map_err(&e)?;
            if perm != exp_perm {
                return Err(e(format!("perm {perm} != {exp_perm}")));
            }
        }
    }
    // Starts.
    if let Ok(sj) = get(lean, "starts") {
        let arr = as_arr(sj, "starts").map_err(&e)?;
        check_starts(ctx, t, step, cg, &pkts, arr, "copen").map_err(&e)?;
        let usable = as_bool_list(get(inp, "usable").map_err(&e)?, "usable").map_err(&e)?;
        check_usable_starts(ctx, t, step, cg, &usable, arr).map_err(&e)?;
    } else {
        for pk in &pkts {
            if pk.op == opcode_id::SMSG_LOOT_START_ROLL || pk.op == opcode_id::SMSG_LOOT_ROLL_WON {
                return Err(e("unexpected start packets".to_owned()));
            }
        }
    }
    // Kind-specific verdicts (proceed arms only carry them).
    if kind == 1 && lean.contains_key("pp_action") {
        let marked_post = ctx.map.pickpocketed.contains(&cg);
        // Serve ⟺ loot content kept: session bookkeeping
        // (`players_looting`) churns across release/reopen
        // and must not read as a refill.
        let content = |s: &crate::loot::LootState| {
            let mut c = s.clone();
            c.players_looting.clear();
            format!("{c:?}")
        };
        let stored_post = ctx.map.loots.get(&cg).map(content);
        let action = if !marked_pre {
            if !marked_post {
                return Err(e("pp mark not set".to_owned()));
            }
            "first"
        } else if stored_post.is_none() {
            "serve-none"
        } else if stored_post.as_deref() == stored_pre.as_deref() {
            "serve"
        } else {
            "refill"
        };
        let exp_action = in_str(lean, "pp_action").map_err(&e)?;
        if action != exp_action {
            return Err(e(format!("pp_action {action} != {exp_action}")));
        }
        // The golden carries `extra` (fresh-fill gold)
        // on first touches only.
        if action == "first" {
            let extra = ctx.map.loots.get(&cg).map_or(0, |s| s.gold);
            let exp_extra = as_u32(get(lean, "extra").map_err(&e)?, "extra").map_err(&e)?;
            if extra != exp_extra {
                return Err(e(format!("extra {extra} != {exp_extra}")));
            }
        } else if lean.contains_key("extra") {
            return Err(e("extra on non-first".to_owned()));
        }
        pin(ctx, &format!("pp-{action}"));
    }
    if kind == 2 && lean.contains_key("skin_fill") {
        // Fill ⟺ draws consumed (walk shape already aligned above).
        let exp_fill = as_bool(get(lean, "skin_fill").map_err(&e)?, "skin_fill").map_err(&e)?;
        let uc = as_u32(get(lean, "used_chance").map_err(&e)?, "used_chance").map_err(&e)?;
        let up = as_u32(get(lean, "used_pick").map_err(&e)?, "used_pick").map_err(&e)?;
        if exp_fill != (uc > 0 || up > 0) {
            return Err(e("skin_fill vs consumption".to_owned()));
        }
        // Post-condition: a fill leaves the skin flag set.
        if exp_fill && !ctx.map.loots.get(&cg).is_some_and(|s| s.loot_for_skin) {
            return Err(e("skin flag unset after fill".to_owned()));
        }
        let cflag_post = ctx.map.creatures.get(&cg).is_some_and(|cr| {
            cr.unit
                .world
                .object
                .values()
                .get_u32(mangos_protocol::update_field_table::offsets::UNIT_DYNAMIC_FLAGS)
                & mangos_entities::update::UNIT_DYNFLAG_LOOTABLE
                != 0
        });
        // `relight` is level semantics (flag lit after
        // the open), not an edge: serves keep an already-lit
        // flag without transitioning it.
        let exp_relight = as_bool(get(lean, "relight").map_err(&e)?, "relight").map_err(&e)?;
        if cflag_post != (cflag_pre || exp_relight) {
            return Err(e(format!(
                "relight post={cflag_post} pre={cflag_pre} exp={exp_relight}"
            )));
        }
        pin(ctx, "skin");
    }
    Ok(())
}

fn effective_go_range(ctx: &Ctx, pg: ObjectGuid, gg: ObjectGuid) -> bool {
    use mangos_protocol::update_field_table::offsets;
    const TYPE_FISHINGNODE: u32 = 17;
    // Mirrors `go_within_use_range` (module-private) plus the owned
    // fishing-bobber bypass, from real reads.
    let close = match (ctx.map.unit_position(pg), ctx.map.object_position(gg)) {
        (Some(pp), Some(gp)) => crate::visibility::dist2d(pp, gp) <= 10.0,
        _ => false,
    };
    if close {
        return true;
    }
    let Some(go) = ctx.map.gameobjects.get(&gg) else {
        return false;
    };
    if go.info.go_type != TYPE_FISHINGNODE {
        return false;
    }
    go.world
        .object
        .values()
        .get_guid(offsets::OBJECT_FIELD_CREATED_BY)
        == pg
}

#[allow(clippy::too_many_lines)]
fn do_goopen(ctx: &mut Ctx, t: &str, step: usize, inp: &Obj, lean: &Obj) -> Result<(), String> {
    use crate::gameobjects::{GO_LOOT_ACTIVATED, GO_LOOT_READY};
    use mangos_protocol::opcode_table::opcode_id;
    let e = |m: String| err(t, step, m);
    let p = in_usize(inp, "player").map_err(&e)?;
    let g = in_usize(inp, "gidx").map_err(&e)?;
    let pg = player_guid(ctx, p, t).map_err(&e)?;
    let gg = go_guid(ctx, g, t).map_err(&e)?;
    if let Some(w) = ctx.map.player_loot_guid.get(&pg) {
        if w.is_game_object() {
            return Err(e("GO window held across open".to_owned()));
        }
    }
    // Effective-range cross-check.
    if effective_go_range(ctx, pg, gg) != in_bool(inp, "use_range").map_err(&e)? {
        return Err(e("use_range cross-check".to_owned()));
    }
    let rt_pre = ctx.map.go_runtime.get(&gg).map_or(0, |r| r.loot_state);
    let spawned = ctx
        .map
        .gameobjects
        .get(&gg)
        .is_some_and(mangos_entities::gameobject::GameObject::is_spawned);
    // Draw program (fresh fills only consume; unspawned GOs
    // never fill).
    let mut w = new_walk(ctx, inp).map_err(&e)?;
    if (!w.chances.is_empty() || !w.picks.is_empty()) && rt_pre == GO_LOOT_READY && spawned {
        let (loot_id, gmin, gmax) = ctx.map.gameobjects.get(&gg).map_or((0, 0, 0), |go| {
            (
                go.info.data_u32(1),
                go.info.min_money_loot,
                go.info.max_money_loot,
            )
        });
        let team = ctx.map.player_team_id(pg);
        w.walk_template(1, loot_id, 0, team, "go fill")
            .map_err(&e)?;
        money_walk(gmin, gmax, 1.0, &mut w, "go money").map_err(&e)?;
    }
    check_used(&w, lean, t, step, "goopen")?;
    set_searched_rng(ctx, t, step, &w.prog, "goopen")?;
    ctx.map.handle_loot(pg, gg);
    pin(ctx, "goopen-via-handle_loot");
    let pkts = drain_pkts(ctx, t, step, "goopen").map_err(&e)?;
    let mut action = String::new();
    let mut view_body: Option<Vec<u8>> = None;
    for pk in &pkts {
        if pk.op == opcode_id::SMSG_LOOT_RELEASE_RESPONSE {
            let mut o = 0;
            let guid = rd_u64(&pk.body, &mut o).map_err(&e)?;
            if guid == gg.raw() {
                action = "release".to_owned();
            }
        } else if pk.op == opcode_id::SMSG_LOOT_RESPONSE {
            let (guid, _wire, errc) = loot_response_kind(&pk.body).map_err(&e)?;
            if guid != gg.raw() || errc.is_some() {
                continue;
            }
            action = match rt_pre {
                x if x == GO_LOOT_READY => {
                    if spawned {
                        "fresh"
                    } else {
                        "serve"
                    }
                }
                x if x == GO_LOOT_ACTIVATED => "deponly",
                _ => "serve",
            }
            .to_owned();
            view_body = Some(pk.body.clone());
        }
        if pk.op == opcode_id::SMSG_LOOT_START_ROLL || pk.op == opcode_id::SMSG_LOOT_ROLL_WON {
            return Err(e("unexpected start packets".to_owned()));
        }
    }
    if action.is_empty() {
        return Err(e("no go_action packets".to_owned()));
    }
    let exp_action = in_str(lean, "go_action").map_err(&e)?;
    if action != exp_action {
        return Err(e(format!("go_action {action} != {exp_action}")));
    }
    pin(ctx, &format!("go-{action}"));
    if action == "fresh" {
        // Post-condition: fresh fills activate the runtime.
        let rt = ctx.map.go_runtime.get(&gg).map_or(0, |r| r.loot_state);
        if rt != GO_LOOT_ACTIVATED {
            return Err(e("go runtime not activated".to_owned()));
        }
    }
    if let Ok(vj) = get(lean, "view") {
        let vo = as_obj(vj, "view").map_err(&e)?;
        let body = view_body
            .as_ref()
            .ok_or_else(|| e("view packet missing".to_owned()))?;
        check_view(vo, body, "goopen").map_err(&e)?;
    }
    Ok(())
}

#[allow(clippy::too_many_lines)]
fn do_fishopen(ctx: &mut Ctx, t: &str, step: usize, inp: &Obj, lean: &Obj) -> Result<(), String> {
    use crate::gameobjects::{GO_LOOT_ACTIVATED, GO_LOOT_READY};
    use crate::loot::{LOOT_FISHING, LOOT_FISHING_FAIL, LOOT_FISHINGHOLE};
    use mangos_protocol::opcode_table::opcode_id;
    let e = |m: String| err(t, step, m);
    let p = in_usize(inp, "player").map_err(&e)?;
    let g = in_usize(inp, "gidx").map_err(&e)?;
    let kind = in_u32(inp, "kind").map_err(&e)?;
    let pg = player_guid(ctx, p, t).map_err(&e)?;
    let gg = go_guid(ctx, g, t).map_err(&e)?;
    if let Some(w) = ctx.map.player_loot_guid.get(&pg) {
        if w.is_game_object() {
            return Err(e("GO window held across open".to_owned()));
        }
    }
    let rkind = match kind {
        1 => LOOT_FISHINGHOLE,
        2 => LOOT_FISHING_FAIL,
        _ => LOOT_FISHING,
    };
    let rt_pre = ctx.map.go_runtime.get(&gg).map_or(0, |r| r.loot_state);
    let mut w = new_walk(ctx, inp).map_err(&e)?;
    if !w.chances.is_empty() || !w.picks.is_empty() {
        let team = ctx.map.player_team_id(pg);
        match kind {
            0 => {
                // Zone cross-checks (real geography vs scripted inputs).
                let pos = ctx
                    .map
                    .object_position(gg)
                    .ok_or_else(|| e("go position".to_owned()))?;
                let (zone, sub) = ctx.map.zone_and_area_id(pos);
                if zone != in_u32(inp, "zone").map_err(&e)?
                    || sub != in_u32(inp, "subzone").map_err(&e)?
                {
                    return Err(e(format!("zone cross-check ({zone},{sub})")));
                }
                let lake_real = sub == 11
                    && ((pos.x - -4074.74).powi(2) + (pos.y - -1315.79).powi(2)).sqrt() <= 100.0;
                if lake_real != in_bool(inp, "lake").map_err(&e)? {
                    return Err(e("lake cross-check".to_owned()));
                }
                if ctx.map.stores.loot.fishing.have_loot_for(sub)
                    != in_bool(inp, "sub_has").map_err(&e)?
                {
                    return Err(e("sub_has cross-check".to_owned()));
                }
                if ctx.map.stores.loot.fishing.have_loot_for(zone)
                    != in_bool(inp, "zone_has").map_err(&e)?
                {
                    return Err(e("zone_has cross-check".to_owned()));
                }
                if !lake_real {
                    let sub_has = in_bool(inp, "sub_has").map_err(&e)?;
                    let zone_has = in_bool(inp, "zone_has").map_err(&e)?;
                    if !sub_has && zone_has && sub != zone {
                        // Zone-fallback divergence fence
                        // (JEF-361): Rust records the subzone,
                        // the model the chosen zone template.
                        // Both sides are pinned at comparison.
                        ctx.loot_id_fence = Some(((1, g), zone, sub));
                        pin(ctx, "fish-zone-loot-id-fence");
                    }
                    let pick = if sub_has {
                        sub
                    } else if sub != zone && zone_has {
                        zone
                    } else {
                        0
                    };
                    if pick != 0 {
                        w.walk_template(2, pick, 0, team, "fish fill").map_err(&e)?;
                    }
                }
            }
            1 => {
                // Hole: GO-store template + money, no zone reads.
                let (hole_id, gmin, gmax) = ctx.map.gameobjects.get(&gg).map_or((0, 0, 0), |go| {
                    (
                        go.info.data_u32(1),
                        go.info.min_money_loot,
                        go.info.max_money_loot,
                    )
                });
                if hole_id != 0 {
                    w.walk_template(1, hole_id, 0, team, "fish hole")
                        .map_err(&e)?;
                    money_walk(gmin, gmax, 1.0, &mut w, "fish hole money").map_err(&e)?;
                }
            }
            _ => {
                // Junk: fishing/0 template, no zone reads.
                w.walk_template(2, 0, 0, team, "fish junk").map_err(&e)?;
            }
        }
    }
    check_used(&w, lean, t, step, "fishopen")?;
    set_searched_rng(ctx, t, step, &w.prog, "fishopen")?;
    ctx.map.open_fishing_loot_window(pg, gg, rkind);
    pin(ctx, "fishopen-direct");
    let pkts = drain_pkts(ctx, t, step, "fishopen").map_err(&e)?;
    let mut action = String::new();
    let mut view_body: Option<Vec<u8>> = None;
    for pk in &pkts {
        if pk.op == opcode_id::SMSG_LOOT_RELEASE_RESPONSE {
            let mut o = 0;
            let guid = rd_u64(&pk.body, &mut o).map_err(&e)?;
            if guid == gg.raw() {
                action = "release".to_owned();
            }
        } else if pk.op == opcode_id::SMSG_LOOT_RESPONSE {
            let (guid, _wire, errc) = loot_response_kind(&pk.body).map_err(&e)?;
            if guid != gg.raw() || errc.is_some() {
                continue;
            }
            action = match rt_pre {
                x if x == GO_LOOT_READY => "fresh",
                x if x == GO_LOOT_ACTIVATED => "deponly",
                _ => "serve",
            }
            .to_owned();
            view_body = Some(pk.body.clone());
        }
        if pk.op == opcode_id::SMSG_LOOT_START_ROLL || pk.op == opcode_id::SMSG_LOOT_ROLL_WON {
            return Err(e("unexpected start packets".to_owned()));
        }
    }
    if action.is_empty() {
        return Err(e("no go_action packets".to_owned()));
    }
    let exp_action = in_str(lean, "go_action").map_err(&e)?;
    if action != exp_action {
        return Err(e(format!("go_action {action} != {exp_action}")));
    }
    pin(ctx, &format!("fish-{action}"));
    if let Ok(vj) = get(lean, "view") {
        let vo = as_obj(vj, "view").map_err(&e)?;
        let body = view_body
            .as_ref()
            .ok_or_else(|| e("view packet missing".to_owned()))?;
        check_view(vo, body, "fishopen").map_err(&e)?;
    }
    Ok(())
}

// The insignia cross-check works in `f32` like production; levels < 2^23.
#[allow(clippy::too_many_lines)]
#[allow(clippy::cast_precision_loss)]
fn do_bonesopen(ctx: &mut Ctx, t: &str, step: usize, inp: &Obj, lean: &Obj) -> Result<(), String> {
    use mangos_protocol::opcode_table::opcode_id;
    let e = |m: String| err(t, step, m);
    let p = in_usize(inp, "player").map_err(&e)?;
    let b = in_usize(inp, "bidx").map_err(&e)?;
    let victim_sel = in_i64(inp, "victim").map_err(&e)?;
    let insig = in_bool(inp, "insignia").map_err(&e)?;
    let ref_loot = in_u32(inp, "ref_loot").map_err(&e)?;
    let pg = player_guid(ctx, p, t).map_err(&e)?;
    let bg = bones_guid(ctx, b, t).map_err(&e)?;
    if let Some(w) = ctx.map.player_loot_guid.get(&pg) {
        if w.is_game_object() {
            return Err(e("GO window held across open".to_owned()));
        }
    }
    // BG ref-loot plumbing (real read echoes the scripted input).
    // Always synced: a zero input resets a stale ref.
    if let Some(b) = ctx.map.bg.as_mut() {
        b.player_skin_ref_loot_id = ref_loot;
    }
    if ref_loot != 0 && ctx.map.bg.is_none() {
        use mangos_world_data::battlegrounds::WorldSafeLoc;
        let loc = WorldSafeLoc {
            id: 0,
            map_id: 0,
            x: 0.0,
            y: 0.0,
            z: 0.0,
            orientation: 0.0,
        };
        let init = crate::battlegrounds::BgInit {
            bg_type_id: 0,
            bracket_id: 0,
            client_instance_id: 0,
            name: String::new(),
            level_min: 0,
            level_max: 0,
            min_players_per_team: 0,
            max_players_per_team: 0,
            alliance_win_spell: 0,
            alliance_lose_spell: 0,
            horde_win_spell: 0,
            horde_lose_spell: 0,
            alliance_start: loc,
            horde_start: loc,
            player_skin_ref_loot_id: ref_loot,
        };
        ctx.map.bg = Some(Box::new(crate::battlegrounds::BgState::new(init, 0)));
    }
    if ctx.map.bg.as_ref().map_or(0, |b| b.player_skin_ref_loot_id) != ref_loot {
        return Err(e("bg ref_loot echo".to_owned()));
    }
    let have_ref = ref_loot != 0 && ctx.map.stores.loot.reference.have_loot_for(ref_loot);
    let victim = if victim_sel < 0 {
        None
    } else {
        Some(player_guid(ctx, victim_sel as usize, t).map_err(&e)?)
    };
    let mut w = new_walk(ctx, inp).map_err(&e)?;
    if !w.chances.is_empty() || !w.picks.is_empty() {
        if !insig {
            return Err(e("non-insignia bones with draws".to_owned()));
        }
        let Some(v) = victim else {
            return Err(e("insignia without victim but draws".to_owned()));
        };
        let lvl = ctx.map.unit_level(v);
        if lvl == 0 {
            return Err(e("insignia victim level 0".to_owned()));
        }
        // Level-factor transcription check (author-computed f32 bits).
        let scripted = f32_of(get(inp, "level_factor").map_err(&e)?, "level_factor").map_err(&e)?;
        let recomputed = 0.016f32 * (lvl as f32 / 5.76f32).powf(2.5);
        if scripted.to_bits() != recomputed.to_bits() {
            return Err(e(format!(
                "level_factor bits {} != {}",
                scripted.to_bits(),
                recomputed.to_bits()
            )));
        }
        let pick = w.next_pick("insignia").map_err(&e)?;
        if !(50..=150).contains(&pick) {
            return Err(e(format!("JEF-360: insignia witness {pick}")));
        }
        w.prog.push(DrawReq::Pick {
            min: 50,
            max: 150,
            value: pick,
        });
        if have_ref {
            let team = ctx.map.player_team_id(pg);
            w.walk_template(3, ref_loot, 0, team, "insignia ref")
                .map_err(&e)?;
        }
    }
    check_used(&w, lean, t, step, "bonesopen")?;
    set_searched_rng(ctx, t, step, &w.prog, "bonesopen")?;
    if victim.is_none() && !insig {
        ctx.map.handle_loot(pg, bg);
        pin(ctx, "bones-via-handle_loot");
    } else {
        ctx.map.open_corpse_loot_window(pg, bg, victim, insig);
        pin(ctx, "bones-direct");
    }
    let _ = (t, step);
    let pkts = drain_pkts(ctx, t, step, "bonesopen").map_err(&e)?;
    let opened = pkts.iter().any(|pk| {
        if pk.op != opcode_id::SMSG_LOOT_RESPONSE {
            return false;
        }
        loot_response_kind(&pk.body).is_ok_and(|(g, _, errc)| g == bg.raw() && errc.is_none())
    });
    let exp_open = as_bool(get(lean, "bones_open").map_err(&e)?, "bones_open").map_err(&e)?;
    if opened != exp_open {
        return Err(e(format!("bones_open {opened} != {exp_open}")));
    }
    if let Ok(vj) = get(lean, "view") {
        let body = pkts
            .iter()
            .find(|pk| {
                pk.op == opcode_id::SMSG_LOOT_RESPONSE
                    && loot_response_kind(&pk.body)
                        .is_ok_and(|(g, _, errc)| g == bg.raw() && errc.is_none())
            })
            .ok_or_else(|| e("view packet missing".to_owned()))?;
        let vo = as_obj(vj, "view").map_err(&e)?;
        check_view(vo, &body.body, "bonesopen").map_err(&e)?;
    }
    for pk in &pkts {
        if pk.op == opcode_id::SMSG_LOOT_START_ROLL || pk.op == opcode_id::SMSG_LOOT_ROLL_WON {
            return Err(e("unexpected start packets".to_owned()));
        }
    }
    Ok(())
}

fn held_snapshot(ctx: &Ctx, pg: ObjectGuid) -> HashMap<u32, u32> {
    let mut m: HashMap<u32, u32> = HashMap::new();
    if let Some(en) = ctx.map.players.get(&pg) {
        for r in &en.player.deferred.inventory {
            *m.entry(r.item.item_id).or_insert(0) += r.item.count;
        }
    }
    m
}

/// Realize a failing grant as genuinely full bags; the junk
/// rows come back out before the projection. Returns the
/// pre-fill inventory length for `restore_bags`. With
/// `keyring`, the keyring fills too (hard `BAG_FULL`); without
/// it the empty keyring yields `DOESNT_GO_INTO_BAG` for
/// non-key items (the master-give `other` arm).
fn fill_bags(ctx: &mut Ctx, pg: ObjectGuid, keyring: bool) -> Result<usize, String> {
    use crate::inventory::{
        INVENTORY_SLOT_ITEM_END, INVENTORY_SLOT_ITEM_START, KEYRING_SLOT_END, KEYRING_SLOT_START,
    };
    let pid = ctx
        .fx
        .protos
        .first()
        .map(|p| p.id)
        .ok_or("no proto for bag fill")?;
    let proto = ctx
        .map
        .stores
        .item_prototypes
        .get(pid)
        .cloned()
        .ok_or("bag fill proto missing")?;
    let mut slots: Vec<u8> = (INVENTORY_SLOT_ITEM_START..INVENTORY_SLOT_ITEM_END).collect();
    if keyring {
        slots.extend(KEYRING_SLOT_START..KEYRING_SLOT_END);
    }
    let rows: Vec<_> = slots
        .iter()
        .map(|s| {
            let mut r = ctx.map.new_item_row(&proto, 1);
            let off = if *s < KEYRING_SLOT_START {
                u32::from(s - INVENTORY_SLOT_ITEM_START)
            } else {
                16 + u32::from(s - KEYRING_SLOT_START)
            };
            r.item.item_id = 999_000 + off;
            r.slot = *s;
            r
        })
        .collect();
    let inv = &mut ctx
        .map
        .players
        .get_mut(&pg)
        .ok_or("player missing")?
        .player
        .deferred
        .inventory;
    let n = inv.len();
    inv.extend(rows);
    Ok(n)
}

fn restore_bags(ctx: &mut Ctx, pg: ObjectGuid, n: usize) -> Result<(), String> {
    let inv = &mut ctx
        .map
        .players
        .get_mut(&pg)
        .ok_or("player missing")?
        .player
        .deferred
        .inventory;
    inv.truncate(n);
    Ok(())
}

#[allow(clippy::too_many_lines)]
fn do_take(ctx: &mut Ctx, t: &str, step: usize, inp: &Obj, lean: &Obj) -> Result<(), String> {
    use crate::inventory::ERR_ALREADY_LOOTED;
    use crate::loot::loot_error;
    use mangos_protocol::opcode_table::opcode_id;
    let e = |m: String| err(t, step, m);
    let p = in_usize(inp, "player").map_err(&e)?;
    let slot = in_u32(inp, "slot").map_err(&e)?;
    let pg = player_guid(ctx, p, t).map_err(&e)?;
    let exp = in_str(lean, "take").map_err(&e)?;
    match exp {
        "nowindow" => {
            if ctx.map.player_loot_guid.contains_key(&pg) {
                return Err(e("window unexpectedly held".to_owned()));
            }
            return Ok(());
        }
        "nostate" => {
            let guid = ctx
                .map
                .player_loot_guid
                .get(&pg)
                .copied()
                .ok_or_else(|| e("window missing".to_owned()))?;
            if ctx.map.loots.contains_key(&guid) {
                return Err(e("state unexpectedly present".to_owned()));
            }
            return Ok(());
        }
        "taken" | "didntkill" | "toofar" | "already" | "grant" | "release" => {}
        other => return Err(e(format!("unknown take verdict {other}"))),
    }
    let guid = ctx
        .map
        .player_loot_guid
        .get(&pg)
        .copied()
        .ok_or_else(|| e("take without window".to_owned()))?;
    // `protoKnown=false` is unrealizable: every take arm runs
    // the proto-needing allowed gate before the proto lookup,
    // so the silent no-op arm is unreachable. Loud guard.
    if !in_bool(inp, "proto_known").map_err(&e)? {
        return Err(e("phantom take protoKnown=false".to_owned()));
    }
    // `grantOk=false` realized as genuinely full bags; the
    // junk rows come back out before the projection.
    let saved_len = if in_bool(inp, "grant_ok").map_err(&e)? {
        None
    } else {
        let n = fill_bags(ctx, pg, false).map_err(&e)?;
        pin(ctx, "take-bagfill");
        Some(n)
    };
    let before = held_snapshot(ctx, pg);
    let slot8 = u8::try_from(slot).map_err(|_| e("slot range".to_owned()))?;
    ctx.map.handle_autostore_loot_item(pg, slot8);
    if guid.is_game_object() {
        pin(ctx, "take-go");
    } else if guid.is_corpse() {
        pin(ctx, "take-bones");
    } else {
        pin(ctx, "take-creature");
    }
    let pkts = drain_pkts(ctx, t, step, "take").map_err(&e)?;
    let mut got: Option<&str> = None;
    for pk in &pkts {
        let v = if pk.op == opcode_id::SMSG_LOOT_RESPONSE {
            let (_, _, errc) = loot_response_kind(&pk.body).map_err(&e)?;
            match errc {
                None => continue,
                Some(c) if c == loot_error::DIDNT_KILL => "didntkill",
                Some(c) if c == loot_error::TOO_FAR => "toofar",
                Some(c) => return Err(e(format!("unknown loot error {c}"))),
            }
        } else if pk.op == opcode_id::SMSG_INVENTORY_CHANGE_FAILURE {
            let mut o = 0;
            let msg = rd_u8(&pk.body, &mut o).map_err(&e)?;
            if msg == ERR_ALREADY_LOOTED {
                "already"
            } else {
                pin(ctx, "take-grant-fail");
                "grant"
            }
        } else if pk.op == opcode_id::SMSG_LOOT_RELEASE_RESPONSE {
            "release"
        } else {
            continue;
        };
        if let Some(g) = got {
            if g != v {
                return Err(e(format!("two take verdicts {g} {v}")));
            }
        }
        got = Some(v);
    }
    let got = got.unwrap_or("taken");
    if got != exp {
        return Err(e(format!("take {got} != {exp}")));
    }
    if exp == "taken" {
        let item = as_u32(get(lean, "item").map_err(&e)?, "item").map_err(&e)?;
        let count = as_u32(get(lean, "count").map_err(&e)?, "count").map_err(&e)?;
        let after = held_snapshot(ctx, pg);
        let mut delta: HashMap<u32, u32> = HashMap::new();
        for (id, c) in &after {
            let d = c.saturating_sub(before.get(id).copied().unwrap_or(0));
            if d > 0 {
                delta.insert(*id, d);
            }
        }
        let mut want: HashMap<u32, u32> = HashMap::new();
        want.insert(item, count);
        if delta != want {
            return Err(e(format!("take delta {delta:?} != {want:?}")));
        }
    }
    if let Some(n) = saved_len {
        restore_bags(ctx, pg, n).map_err(&e)?;
    }
    Ok(())
}

fn player_copper(ctx: &Ctx, p: usize, guid: ObjectGuid) -> Result<u32, String> {
    use mangos_protocol::update_field_table::offsets;
    match ctx.map.players.get(&guid) {
        Some(en) => Ok(en
            .player
            .unit
            .world
            .object
            .values()
            .get_u32(offsets::PLAYER_FIELD_COINAGE)),
        None => ctx
            .left
            .get(&p)
            .map(|pl| {
                pl.unit
                    .world
                    .object
                    .values()
                    .get_u32(offsets::PLAYER_FIELD_COINAGE)
            })
            .ok_or_else(|| format!("player {p} neither live nor stashed")),
    }
}

#[allow(clippy::too_many_lines)]
fn do_money(ctx: &mut Ctx, t: &str, step: usize, inp: &Obj, lean: &Obj) -> Result<(), String> {
    use mangos_protocol::opcode_table::opcode_id;
    let e = |m: String| err(t, step, m);
    let p = in_usize(inp, "player").map_err(&e)?;
    let pg = player_guid(ctx, p, t).map_err(&e)?;
    let mode = in_str(lean, "mode").map_err(&e)?;
    match mode {
        "nowindow" => {
            if ctx.map.player_loot_guid.contains_key(&pg) {
                return Err(e("window unexpectedly held".to_owned()));
            }
            drain_clean(ctx, t, step, "money").map_err(&e)?;
            return Ok(());
        }
        "nostate" => {
            let guid = ctx
                .map
                .player_loot_guid
                .get(&pg)
                .copied()
                .ok_or_else(|| e("window missing".to_owned()))?;
            if ctx.map.loots.contains_key(&guid) {
                return Err(e("state unexpectedly present".to_owned()));
            }
            drain_clean(ctx, t, step, "money").map_err(&e)?;
            return Ok(());
        }
        "denied" | "solo" | "split" => {}
        other => return Err(e(format!("unknown money mode {other}"))),
    }
    let guid = ctx
        .map
        .player_loot_guid
        .get(&pg)
        .copied()
        .ok_or_else(|| e("money without window".to_owned()))?;
    // Near-set cross-check: scripted `usable` must match the
    // real xp-distance predicate for every live member; a
    // scripted-near left member is phantom (Rust only splits
    // among live players).
    let usable = as_bool_list(get(inp, "usable").map_err(&e)?, "usable").map_err(&e)?;
    for (i, mg) in ctx.players.iter().enumerate() {
        let scripted = usable.get(i).copied().unwrap_or(true);
        if ctx.map.players.contains_key(mg) {
            let real = ctx.map.within_loot_xp_dist_players(pg, *mg);
            if real != scripted {
                return Err(e(format!("usable[{i}] {scripted} != real {real}")));
            }
        } else if scripted {
            return Err(e(format!("phantom usable[{i}] on left member")));
        }
    }
    let mut before: HashMap<u32, u32> = HashMap::new();
    for (i, mg) in ctx.players.iter().enumerate() {
        before.insert(mg.counter(), player_copper(ctx, i, *mg).map_err(&e)?);
    }
    let looters: Vec<u32> = ctx
        .map
        .loots
        .get(&guid)
        .map(|s| s.players_looting.iter().map(|g| g.counter()).collect())
        .unwrap_or_default();
    ctx.map.handle_loot_money(pg);
    let pkts = drain_pkts(ctx, t, step, "money").map_err(&e)?;
    let mut notifies: Vec<(u32, u32)> = Vec::new();
    for pk in &pkts {
        if pk.op == opcode_id::SMSG_LOOT_MONEY_NOTIFY {
            let mut o = 0;
            let per = rd_u32(&pk.body, &mut o).map_err(&e)?;
            notifies.push((pk.to, per));
        } else if pk.op == opcode_id::SMSG_LOOT_CLEAR_MONEY {
            if !looters.contains(&pk.to) {
                return Err(e(format!("clear money to non-looter {}", pk.to)));
            }
        } else {
            return Err(e(format!("unexpected money packet {}", pk.op)));
        }
    }
    let mut after: HashMap<u32, u32> = HashMap::new();
    for (i, mg) in ctx.players.iter().enumerate() {
        after.insert(mg.counter(), player_copper(ctx, i, *mg).map_err(&e)?);
    }
    let mut deltas: HashMap<u32, u32> = HashMap::new();
    for (low, c) in &after {
        let d = c.saturating_sub(before.get(low).copied().unwrap_or(0));
        if d > 0 {
            deltas.insert(*low, d);
        }
    }
    match get(lean, "payouts") {
        Err(_) => {
            // Denied: silent, no deltas.
            if mode != "denied" {
                return Err(e(format!("mode {mode} without payouts")));
            }
            if !notifies.is_empty() || !deltas.is_empty() {
                return Err(e(format!("denied paid {notifies:?} {deltas:?}")));
            }
            pin(ctx, "money-denied");
        }
        Ok(pv) => {
            if mode == "denied" {
                return Err(e("denied with payouts".to_owned()));
            }
            let mut exp: HashMap<u32, u32> = HashMap::new();
            let mut exp_notify: Vec<(u32, u32)> = Vec::new();
            for pay in as_arr(pv, "payouts").map_err(&e)? {
                let po = as_obj(pay, "payout").map_err(&e)?;
                let low = as_u32(get(po, "low").map_err(&e)?, "low").map_err(&e)?;
                let copper = as_u32(get(po, "copper").map_err(&e)?, "copper").map_err(&e)?;
                if copper > 0 {
                    exp.insert(low, copper);
                }
                exp_notify.push((low, copper));
            }
            if deltas != exp {
                return Err(e(format!("money deltas {deltas:?} != {exp:?}")));
            }
            if mode == "split" {
                notifies.sort_unstable();
                exp_notify.sort_unstable();
                if notifies != exp_notify {
                    return Err(e(format!("notifies {notifies:?} != {exp_notify:?}")));
                }
                if notifies.is_empty() {
                    return Err(e("split without notifies".to_owned()));
                }
                pin(ctx, "money-split");
            } else {
                if !notifies.is_empty() {
                    return Err(e(format!("solo with notifies {notifies:?}")));
                }
                pin(ctx, "money-solo");
            }
        }
    }
    Ok(())
}

fn decode_roll(body: &[u8]) -> Result<(u64, u32, u64, u32, u8, u8), String> {
    let mut o = 0;
    let guid = rd_u64(body, &mut o)?;
    let slot = rd_u32(body, &mut o)?;
    let voter = rd_u64(body, &mut o)?;
    let item = rd_u32(body, &mut o)?;
    let _ = rd_u32(body, &mut o)?;
    let _ = rd_u32(body, &mut o)?;
    let number = rd_u8(body, &mut o)?;
    let kind = rd_u8(body, &mut o)?;
    Ok((guid, slot, voter, item, number, kind))
}

fn decode_won(body: &[u8]) -> Result<(u64, u32, u32, u64, u8, u8), String> {
    let mut o = 0;
    let guid = rd_u64(body, &mut o)?;
    let slot = rd_u32(body, &mut o)?;
    let item = rd_u32(body, &mut o)?;
    let _ = rd_u32(body, &mut o)?;
    let _ = rd_u32(body, &mut o)?;
    let winner = rd_u64(body, &mut o)?;
    let number = rd_u8(body, &mut o)?;
    let kind = rd_u8(body, &mut o)?;
    Ok((guid, slot, item, winner, number, kind))
}

#[allow(clippy::too_many_lines)]
fn do_vote(ctx: &mut Ctx, t: &str, step: usize, inp: &Obj, lean: &Obj) -> Result<(), String> {
    use mangos_protocol::opcode_table::opcode_id;
    let e = |m: String| err(t, step, m);
    let p = in_usize(inp, "player").map_err(&e)?;
    let c = in_usize(inp, "cidx").map_err(&e)?;
    let slot = in_u32(inp, "slot").map_err(&e)?;
    let choice = in_u32(inp, "choice").map_err(&e)?;
    let pg = player_guid(ctx, p, t).map_err(&e)?;
    let cg = creature_guid(ctx, c, t).map_err(&e)?;
    let exp = in_str(lean, "vote").map_err(&e)?;
    let state_missing = !ctx.map.loots.contains_key(&cg);
    if exp == "nostate" {
        if !state_missing {
            return Err(e("state unexpectedly present".to_owned()));
        }
        drain_clean(ctx, t, step, "vote").map_err(&e)?;
        return Ok(());
    }
    let pre_roll = ctx.map.loots.get(&cg).and_then(|s| {
        s.rolls
            .iter()
            .find(|r| u32::from(r.item_slot) == slot)
            .cloned()
    });
    if exp == "noroll" {
        if pre_roll.is_some() {
            return Err(e("roll unexpectedly present".to_owned()));
        }
        drain_clean(ctx, t, step, "vote").map_err(&e)?;
        return Ok(());
    }
    match exp {
        "ignored" | "recorded" | "complete" => {}
        other => return Err(e(format!("unknown vote verdict {other}"))),
    }
    let roll = pre_roll.ok_or_else(|| e("roll missing".to_owned()))?;
    let wom = in_bool(inp, "winner_on_map").map_err(&e)?;
    let pk = in_bool(inp, "proto_known").map_err(&e)?;
    let go = in_bool(inp, "grant_ok").map_err(&e)?;
    if exp != "complete" && (!wom || !pk || !go) {
        return Err(e("award inputs on non-completing vote".to_owned()));
    }
    // Award-condition realization (completing votes only).
    // Winner bags for `grantOk=false`; the golden resolve
    // names the winner up front.
    let saved_bags = if exp == "complete" && !go {
        let ro = as_obj(get(lean, "resolve").map_err(&e)?, "resolve").map_err(&e)?;
        let wlow = as_u32(get(ro, "winner").map_err(&e)?, "winner").map_err(&e)?;
        let wguid = ObjectGuid::new(mangos_guid::HighGuid::PLAYER, wlow);
        let n = fill_bags(ctx, wguid, false).map_err(&e)?;
        pin(ctx, "vote-bagfill");
        Some((wguid, n))
    } else {
        None
    };
    // `protoKnown=false` realized by swapping in a rebuilt
    // store minus the rolled proto (areas preserved);
    // restored before the projection.
    let saved_stores = if exp == "complete" && !pk {
        let saved = Arc::clone(&ctx.map.stores);
        let mut fx2 = ctx.fx.clone();
        fx2.protos.retain(|pr| pr.id != roll.itemid);
        let mut s2 = build_stores(&fx2, t).map_err(&e)?;
        s2.areas = ctx.map.stores.areas.clone();
        ctx.map.stores = Arc::new(s2);
        pin(ctx, "vote-store-swap");
        Some(saved)
    } else {
        None
    };
    // Dice program (completing wins only): scripted dice in
    // golden rolled order must match Rust's ascending-voter
    // order, then the seed search rigs the exact sequence.
    if exp == "complete" {
        let ro = as_obj(get(lean, "resolve").map_err(&e)?, "resolve").map_err(&e)?;
        let kind = in_str(ro, "kind").map_err(&e)?;
        if kind == "need" || kind == "greed" {
            let class: u8 = if kind == "need" { 1 } else { 2 };
            let dice = u32_list(inp, "dice").map_err(&e)?;
            let mut exp_rolled: Vec<(u32, u32)> = Vec::new();
            for r in as_arr(get(ro, "rolled").map_err(&e)?, "rolled").map_err(&e)? {
                let vo = as_obj(r, "rolled").map_err(&e)?;
                exp_rolled.push((
                    as_u32(get(vo, "voter").map_err(&e)?, "voter").map_err(&e)?,
                    as_u32(get(vo, "die").map_err(&e)?, "die").map_err(&e)?,
                ));
            }
            // Post-vote rollers in Rust (BTreeMap) order.
            let mut rollers: Vec<u32> = roll
                .votes
                .iter()
                .filter(|(low, v)| **low != pg.counter() && **v == class)
                .map(|(low, _)| *low)
                .collect();
            if choice == u32::from(class) {
                rollers.push(pg.counter());
            }
            rollers.sort_unstable();
            let exp_voters: Vec<u32> = exp_rolled.iter().map(|(v, _)| *v).collect();
            if rollers != exp_voters {
                return Err(e(format!("rollers {rollers:?} != {exp_voters:?}")));
            }
            if dice.len() < rollers.len() {
                return Err(e("fewer dice than rollers".to_owned()));
            }
            let prog: Vec<DrawReq> = dice
                .iter()
                .take(rollers.len())
                .map(|d| DrawReq::Die { value: *d })
                .collect();
            set_searched_rng(ctx, t, step, &prog, "vote")?;
            let used =
                as_u32(get(lean, "used_dice").map_err(&e)?, "used_dice").map_err(&e)? as usize;
            if used != rollers.len() {
                return Err(e(format!("used_dice {used} != {}", rollers.len())));
            }
        }
    }
    let mut held_before: HashMap<u32, HashMap<u32, u32>> = HashMap::new();
    for mg in &ctx.players {
        held_before.insert(mg.counter(), held_snapshot(ctx, *mg));
    }
    let live_voters: Vec<u32> = roll
        .votes
        .keys()
        .filter(|low| {
            ctx.map
                .players
                .contains_key(&ObjectGuid::new(mangos_guid::HighGuid::PLAYER, **low))
        })
        .copied()
        .collect();
    let mut pruned_looters: Vec<u32> = ctx
        .map
        .loots
        .get(&cg)
        .map(|s| {
            s.players_looting
                .iter()
                .filter(|g| ctx.map.players.contains_key(g))
                .map(|g| g.counter())
                .collect()
        })
        .unwrap_or_default();
    pruned_looters.sort_unstable();
    let choice8 = u8::try_from(choice).map_err(|_| e("choice range".to_owned()))?;
    ctx.map.handle_loot_roll(pg, cg, slot, choice8);
    pin(ctx, "vote-routed");
    let pkts = drain_pkts(ctx, t, step, "vote").map_err(&e)?;
    // Classify packets.
    let mut echo_bodies: Vec<Vec<u8>> = Vec::new();
    let mut echo_to: Vec<u32> = Vec::new();
    let mut resolve_bodies: Vec<(u32, u8, u8)> = Vec::new();
    let mut resolve_to: Vec<Vec<u32>> = Vec::new();
    let mut won: Option<(u32, u8, u8, Vec<u32>)> = None;
    let mut allpass: Vec<u32> = Vec::new();
    let mut removed: Vec<(u32, u8)> = Vec::new();
    let mut grantfail_to: Vec<u32> = Vec::new();
    let mut updates: u32 = 0;
    let (echo_n, echo_k) = match get(lean, "echo") {
        Ok(ev) => {
            let eo = as_obj(ev, "echo").map_err(&e)?;
            (
                as_u32(get(eo, "n").map_err(&e)?, "n").map_err(&e)?,
                as_u32(get(eo, "k").map_err(&e)?, "k").map_err(&e)?,
            )
        }
        Err(_) => (u32::MAX, u32::MAX),
    };
    for pkt in &pkts {
        if pkt.op == opcode_id::SMSG_LOOT_ROLL {
            let (g, s, voter, item, num, kind) = decode_roll(&pkt.body).map_err(&e)?;
            if g != cg.raw() || s != slot || item != roll.itemid {
                return Err(e("roll packet mistargeted".to_owned()));
            }
            let voter_low = ObjectGuid::from_raw(voter).counter();
            if voter_low == pg.counter() && u32::from(num) == echo_n && u32::from(kind) == echo_k {
                echo_bodies.push(pkt.body.clone());
                echo_to.push(pkt.to);
            } else if let Some(i) = resolve_bodies
                .iter()
                .position(|b| *b == (voter_low, num, kind))
            {
                resolve_to[i].push(pkt.to);
            } else {
                resolve_bodies.push((voter_low, num, kind));
                resolve_to.push(vec![pkt.to]);
            }
        } else if pkt.op == opcode_id::SMSG_LOOT_ROLL_WON {
            let (g, s, item, winner, num, kind) = decode_won(&pkt.body).map_err(&e)?;
            if g != cg.raw() || s != slot || item != roll.itemid {
                return Err(e("won packet mistargeted".to_owned()));
            }
            let winner_low = ObjectGuid::from_raw(winner).counter();
            match &mut won {
                Some((w, n, k, to)) => {
                    if *w != winner_low || *n != num || *k != kind {
                        return Err(e("two won bodies".to_owned()));
                    }
                    to.push(pkt.to);
                }
                None => won = Some((winner_low, num, kind, vec![pkt.to])),
            }
        } else if pkt.op == opcode_id::SMSG_LOOT_ALL_PASSED {
            allpass.push(pkt.to);
        } else if pkt.op == opcode_id::SMSG_LOOT_REMOVED {
            let mut o = 0;
            let s = rd_u8(&pkt.body, &mut o).map_err(&e)?;
            removed.push((pkt.to, s));
        } else if pkt.op == opcode_id::SMSG_INVENTORY_CHANGE_FAILURE {
            grantfail_to.push(pkt.to);
        } else if pkt.op == opcode_id::SMSG_UPDATE_OBJECT {
            // Inventory side effect of the grant itself.
            updates += 1;
        } else {
            return Err(e(format!("unexpected vote packet {}", pkt.op)));
        }
    }
    let got = if echo_bodies.is_empty() {
        "ignored"
    } else if won.is_some() || !allpass.is_empty() {
        "complete"
    } else {
        "recorded"
    };
    if got != exp {
        return Err(e(format!("vote {got} != {exp}")));
    }
    pin(ctx, &format!("vote-{got}"));
    if exp == "ignored" {
        if !pkts.is_empty() {
            return Err(e("ignored vote sent packets".to_owned()));
        }
        return Ok(());
    }
    // Echo: identical body to every live voter.
    if echo_bodies.is_empty() {
        return Err(e("recorded vote without echo".to_owned()));
    }
    for b in &echo_bodies {
        if *b != echo_bodies[0] {
            return Err(e("echo bodies differ".to_owned()));
        }
    }
    echo_to.sort_unstable();
    let mut live_sorted = live_voters.clone();
    live_sorted.sort_unstable();
    if echo_to != live_sorted {
        return Err(e(format!("echo to {echo_to:?} != live {live_sorted:?}")));
    }
    if exp == "recorded" {
        if !resolve_bodies.is_empty() || won.is_some() || !allpass.is_empty() {
            return Err(e("recorded vote resolved".to_owned()));
        }
        if updates > 0 || !removed.is_empty() || !grantfail_to.is_empty() {
            return Err(e("recorded vote side effects".to_owned()));
        }
        return Ok(());
    }
    // Complete: resolve + award.
    let ro = as_obj(get(lean, "resolve").map_err(&e)?, "resolve").map_err(&e)?;
    let kind = in_str(ro, "kind").map_err(&e)?;
    let exp_award = in_str(lean, "award").map_err(&e)?;
    let mut held_after: HashMap<u32, HashMap<u32, u32>> = HashMap::new();
    for mg in &ctx.players {
        held_after.insert(mg.counter(), held_snapshot(ctx, *mg));
    }
    // Removal notices: granted awards notify looters at
    // the rolled slot; every other arm stays silent.
    let mut removed_to: Vec<u32> = Vec::new();
    for (to, s) in &removed {
        if *s != roll.item_slot {
            return Err(e(format!("removed slot {s} != {}", roll.item_slot)));
        }
        removed_to.push(*to);
    }
    let got_award: &str = if kind == "pass" {
        allpass.sort_unstable();
        if resolve_bodies.is_empty()
            && won.is_none()
            && allpass == live_sorted
            && removed.is_empty()
        {
            if exp_award != "granted" {
                return Err(e(format!("allpass award {exp_award}")));
            }
            "granted"
        } else {
            return Err(e("allpass packets wrong".to_owned()));
        }
    } else {
        let winner = as_u32(get(ro, "winner").map_err(&e)?, "winner").map_err(&e)?;
        let die = as_u32(get(ro, "die").map_err(&e)?, "die").map_err(&e)?;
        let mut exp_rolled: Vec<(u32, u32)> = Vec::new();
        for r in as_arr(get(ro, "rolled").map_err(&e)?, "rolled").map_err(&e)? {
            let vo = as_obj(r, "rolled").map_err(&e)?;
            exp_rolled.push((
                as_u32(get(vo, "voter").map_err(&e)?, "voter").map_err(&e)?,
                as_u32(get(vo, "die").map_err(&e)?, "die").map_err(&e)?,
            ));
        }
        let got_rolled: Vec<(u32, u32)> = resolve_bodies
            .iter()
            .map(|(v, n, _)| (*v, u32::from(*n)))
            .collect();
        if got_rolled != exp_rolled {
            return Err(e(format!("rolled {got_rolled:?} != {exp_rolled:?}")));
        }
        let class: u8 = if kind == "need" { 1 } else { 2 };
        for (_, _, k) in &resolve_bodies {
            if *k != class {
                return Err(e(format!("resolve kind {k} != {class}")));
            }
        }
        for to in &resolve_to {
            let mut t = to.clone();
            t.sort_unstable();
            if t != live_sorted {
                return Err(e(format!("resolve to {t:?} != live {live_sorted:?}")));
            }
        }
        let (wlow, best, wkind, wto) = won.ok_or_else(|| e("win without won packet".to_owned()))?;
        if wlow != winner || u32::from(best) != die || wkind != class {
            return Err(e(format!(
                "won ({wlow},{best},{wkind}) != ({winner},{die},{class})"
            )));
        }
        let mut t = wto.clone();
        t.sort_unstable();
        if t != live_sorted {
            return Err(e(format!("won to {t:?} != live {live_sorted:?}")));
        }
        // Award arm from observations.
        let wguid = ObjectGuid::new(mangos_guid::HighGuid::PLAYER, winner);
        let winner_live = ctx.map.players.contains_key(&wguid);
        if wom != winner_live {
            return Err(e(format!("winner_on_map {wom} != live {winner_live}")));
        }
        let proto_present = ctx.map.stores.item_prototypes.get(roll.itemid).is_some();
        if pk != proto_present {
            return Err(e(format!("proto_known {pk} != present {proto_present}")));
        }
        let wb = held_before.get(&winner).cloned().unwrap_or_default();
        let wa = held_after.get(&winner).cloned().unwrap_or_default();
        let mut delta: HashMap<u32, u32> = HashMap::new();
        for (id, c) in &wa {
            let d = c.saturating_sub(wb.get(id).copied().unwrap_or(0));
            if d > 0 {
                delta.insert(*id, d);
            }
        }
        let mut want: HashMap<u32, u32> = HashMap::new();
        want.insert(roll.itemid, u32::from(roll.count));
        let granted = delta == want;
        let grant_failed = grantfail_to.contains(&winner);
        if !winner_live && kind == "need" {
            if granted || grant_failed || !removed.is_empty() {
                return Err(e("offline need winner effects".to_owned()));
            }
            "offneed"
        } else if !winner_live {
            if granted || grant_failed || !removed.is_empty() {
                return Err(e("offline greed winner effects".to_owned()));
            }
            "offnoop"
        } else if !proto_present {
            if granted || grant_failed || !removed.is_empty() {
                return Err(e("missing-proto award effects".to_owned()));
            }
            "noprot"
        } else if grant_failed {
            if granted || !removed.is_empty() {
                return Err(e("grantfail effects wrong".to_owned()));
            }
            "grantfail"
        } else if granted {
            removed_to.sort_unstable();
            if removed_to != pruned_looters {
                return Err(e(format!(
                    "removed to {removed_to:?} != {pruned_looters:?}"
                )));
            }
            "granted"
        } else {
            return Err(e(format!(
                "unclassified award live={winner_live} delta={delta:?}"
            )));
        }
    };
    if got_award != exp_award {
        return Err(e(format!("award {got_award} != {exp_award}")));
    }
    // Update-object side effects ride granted awards only.
    if got_award == "granted" {
        pin(ctx, "award-update-obj");
    } else if updates > 0 {
        return Err(e(format!("{updates} update packets on {got_award}")));
    }
    pin(ctx, &format!("award-{got_award}"));
    // Restore realizations before the projection.
    if let Some((wguid, n)) = saved_bags {
        restore_bags(ctx, wguid, n).map_err(&e)?;
    }
    if let Some(saved) = saved_stores {
        ctx.map.stores = saved;
    }
    Ok(())
}

fn decode_start_roll(body: &[u8]) -> Result<(u64, u32, u32, u32), String> {
    let mut o = 0;
    let guid = rd_u64(body, &mut o)?;
    let slot = rd_u32(body, &mut o)?;
    let item = rd_u32(body, &mut o)?;
    let _ = rd_u32(body, &mut o)?;
    let _ = rd_u32(body, &mut o)?;
    let countdown = rd_u32(body, &mut o)?;
    Ok((guid, slot, item, countdown))
}

struct TimeoutSnap {
    guid: ObjectGuid,
    slot: u32,
    itemid: u32,
    count: u8,
    live_voters: Vec<u32>,
    kind: String,
    winner: u32,
    rolled: Vec<(u32, u32)>,
}

#[allow(clippy::too_many_lines)]
fn do_timeout(ctx: &mut Ctx, t: &str, step: usize, inp: &Obj, lean: &Obj) -> Result<(), String> {
    use mangos_protocol::opcode_table::opcode_id;
    let e = |m: String| err(t, step, m);
    // Golden swept set: (guid, [(slot, resolve, award)]).
    let mut swept: SweptWin = Vec::new();
    for w in as_arr(get(lean, "swept").map_err(&e)?, "swept").map_err(&e)? {
        let wo = as_obj(w, "sweptwin").map_err(&e)?;
        let wid = as_obj(get(wo, "win").map_err(&e)?, "win").map_err(&e)?;
        let guid = win_guid(
            ctx,
            as_u32(get(wid, "kind").map_err(&e)?, "kind").map_err(&e)?,
            as_usize(get(wid, "id").map_err(&e)?, "id").map_err(&e)?,
            t,
        )
        .map_err(&e)?;
        let mut rolls = Vec::new();
        for r in as_arr(get(wo, "rolls").map_err(&e)?, "rolls").map_err(&e)? {
            let ro = as_obj(r, "sweptroll").map_err(&e)?;
            rolls.push((
                as_u32(get(ro, "slot").map_err(&e)?, "slot").map_err(&e)?,
                as_obj(get(ro, "resolve").map_err(&e)?, "resolve")
                    .map_err(&e)?
                    .clone(),
                in_str(ro, "award").map_err(&e)?.to_owned(),
            ));
        }
        swept.push((guid, rolls));
    }
    // Sweep completeness: Rust due-corpses must equal the
    // swept set exactly (due = any roll at/past now).
    let now = u64::from(ctx.map.now_ms);
    let mut rust_due: Vec<ObjectGuid> = ctx
        .map
        .loots
        .iter()
        .filter(|(_, s)| s.rolls.iter().any(|r| now >= r.deadline_ms))
        .map(|(g, _)| *g)
        .collect();
    rust_due.sort();
    let mut exp_due: Vec<ObjectGuid> = swept.iter().map(|(g, _)| *g).collect();
    exp_due.sort();
    if rust_due != exp_due {
        return Err(e(format!("due {rust_due:?} != {exp_due:?}")));
    }
    if swept.is_empty() {
        ctx.map.update_loot_rolls();
        pin(ctx, "timeout-empty");
        drain_clean(ctx, t, step, "timeout").map_err(&e)?;
        return Ok(());
    }
    // Per-roll snapshots + award inputs (n=0 plain, n=1 `*2`,
    // else true) + dice program in swept order.
    let woms = [
        in_bool(inp, "winner_on_map").map_err(&e)?,
        in_bool(inp, "winner_on_map2").map_err(&e)?,
    ];
    let known = [
        in_bool(inp, "proto_known").map_err(&e)?,
        in_bool(inp, "proto_known2").map_err(&e)?,
    ];
    let gos = [
        in_bool(inp, "grant_ok").map_err(&e)?,
        in_bool(inp, "grant_ok2").map_err(&e)?,
    ];
    let dice = u32_list(inp, "dice").map_err(&e)?;
    let mut di = 0usize;
    let mut prog: Vec<DrawReq> = Vec::new();
    let mut snap: Vec<TimeoutSnap> = Vec::new();
    let mut unproted: Vec<u32> = Vec::new();
    let mut n = 0usize;
    for (guid, rolls) in &swept {
        for (slot, res, award) in rolls {
            let kind = in_str(res, "kind").map_err(&e)?.to_owned();
            let r = ctx
                .map
                .loots
                .get(guid)
                .and_then(|s| {
                    s.rolls
                        .iter()
                        .find(|x| u32::from(x.item_slot) == *slot)
                        .cloned()
                })
                .ok_or_else(|| e(format!("swept roll {slot} missing")))?;
            let live_voters: Vec<u32> = r
                .votes
                .keys()
                .filter(|low| {
                    ctx.map
                        .players
                        .contains_key(&ObjectGuid::new(mangos_guid::HighGuid::PLAYER, **low))
                })
                .copied()
                .collect();
            let (wom, pk, go) = if n < 2 {
                (woms[n], known[n], gos[n])
            } else {
                (true, true, true)
            };
            if kind == "pass" {
                if !wom || !pk || !go {
                    return Err(e("award inputs on pass roll".to_owned()));
                }
                if award != "granted" {
                    return Err(e(format!("pass award {award}")));
                }
                snap.push(TimeoutSnap {
                    guid: *guid,
                    slot: *slot,
                    itemid: r.itemid,
                    count: r.count,
                    live_voters,
                    kind,
                    winner: 0,
                    rolled: Vec::new(),
                });
            } else {
                let class: u8 = if kind == "need" { 1 } else { 2 };
                let winner = as_u32(get(res, "winner").map_err(&e)?, "winner").map_err(&e)?;
                let mut exp_rolled: Vec<(u32, u32)> = Vec::new();
                for x in as_arr(get(res, "rolled").map_err(&e)?, "rolled").map_err(&e)? {
                    let vo = as_obj(x, "rolled").map_err(&e)?;
                    exp_rolled.push((
                        as_u32(get(vo, "voter").map_err(&e)?, "voter").map_err(&e)?,
                        as_u32(get(vo, "die").map_err(&e)?, "die").map_err(&e)?,
                    ));
                }
                // Timeout rollers: RECORDED class votes only
                // (un-emitted neither roll nor count).
                let rollers: Vec<u32> = r
                    .votes
                    .iter()
                    .filter(|(_, v)| **v == class)
                    .map(|(low, _)| *low)
                    .collect();
                let exp_voters: Vec<u32> = exp_rolled.iter().map(|(v, _)| *v).collect();
                if rollers != exp_voters {
                    return Err(e(format!("rollers {rollers:?} != {exp_voters:?}")));
                }
                if dice.len() < di + rollers.len() {
                    return Err(e("fewer dice than rollers".to_owned()));
                }
                for d in dice.iter().skip(di).take(rollers.len()) {
                    prog.push(DrawReq::Die { value: *d });
                }
                di += rollers.len();
                let _ = (wom, go);
                if !pk {
                    unproted.push(r.itemid);
                }
                snap.push(TimeoutSnap {
                    guid: *guid,
                    slot: *slot,
                    itemid: r.itemid,
                    count: r.count,
                    live_voters,
                    kind,
                    winner,
                    rolled: exp_rolled,
                });
            }
            n += 1;
        }
    }
    if di != dice.len() {
        return Err(e(format!("dice leftover {} != {di}", dice.len())));
    }
    set_searched_rng(ctx, t, step, &prog, "timeout")?;
    // Realize failing grants (winners named up front).
    let mut bag_n = 0usize;
    let mut saved_bags: Vec<(ObjectGuid, usize)> = Vec::new();
    for (i, s) in snap.iter().enumerate() {
        if s.kind == "pass" {
            continue;
        }
        let go = if i < 2 { gos[i] } else { true };
        if !go {
            let wguid = ObjectGuid::new(mangos_guid::HighGuid::PLAYER, s.winner);
            let ln = fill_bags(ctx, wguid, false).map_err(&e)?;
            saved_bags.push((wguid, ln));
            bag_n += 1;
        }
    }
    if bag_n > 0 {
        pin(ctx, "timeout-bagfill");
    }
    let saved_stores = if unproted.is_empty() {
        None
    } else {
        let saved = Arc::clone(&ctx.map.stores);
        let mut fx2 = ctx.fx.clone();
        fx2.protos.retain(|pr| !unproted.contains(&pr.id));
        let mut s2 = build_stores(&fx2, t).map_err(&e)?;
        s2.areas = ctx.map.stores.areas.clone();
        ctx.map.stores = Arc::new(s2);
        pin(ctx, "timeout-store-swap");
        Some(saved)
    };
    let mut held_before: HashMap<u32, HashMap<u32, u32>> = HashMap::new();
    for mg in &ctx.players {
        held_before.insert(mg.counter(), held_snapshot(ctx, *mg));
    }
    // Pruned looters per due corpse (removal attribution).
    let mut looters_of: HashMap<ObjectGuid, Vec<u32>> = HashMap::new();
    for (guid, _) in &swept {
        let mut v: Vec<u32> = ctx
            .map
            .loots
            .get(guid)
            .map(|s| {
                s.players_looting
                    .iter()
                    .filter(|g| ctx.map.players.contains_key(g))
                    .map(|g| g.counter())
                    .collect()
            })
            .unwrap_or_default();
        v.sort_unstable();
        looters_of.insert(*guid, v);
    }
    ctx.map.update_loot_rolls();
    pin(ctx, "timeout-swept");
    let pkts = drain_pkts(ctx, t, step, "timeout").map_err(&e)?;
    // Group resolve packets by (creature, slot).
    let mut bodies: RollFrames = HashMap::new();
    let mut dests: HashMap<(u64, u32), Vec<Vec<u32>>> = HashMap::new();
    let mut won_of: WonByKey = HashMap::new();
    let mut pass_of: HashMap<(u64, u32), Vec<u32>> = HashMap::new();
    let mut removed: Vec<(u32, u8)> = Vec::new();
    let mut grantfail_to: Vec<u32> = Vec::new();
    let mut updates: u32 = 0;
    for pkt in &pkts {
        if pkt.op == opcode_id::SMSG_LOOT_ROLL {
            let (g, s, voter, item, num, knd) = decode_roll(&pkt.body).map_err(&e)?;
            let _ = item;
            let voter_low = ObjectGuid::from_raw(voter).counter();
            let key = (g, s);
            let pos = bodies
                .get(&key)
                .and_then(|v| v.iter().position(|b| *b == (voter_low, num, knd)));
            if let Some(i) = pos {
                if let Some(t) = dests.get_mut(&key) {
                    t[i].push(pkt.to);
                }
            } else {
                bodies.entry(key).or_default().push((voter_low, num, knd));
                dests.entry(key).or_default().push(vec![pkt.to]);
            }
        } else if pkt.op == opcode_id::SMSG_LOOT_ROLL_WON {
            let (g, s, _item, winner, num, knd) = decode_won(&pkt.body).map_err(&e)?;
            let winner_low = ObjectGuid::from_raw(winner).counter();
            let key = (g, s);
            match won_of.get_mut(&key) {
                Some((w, x, k, to)) => {
                    if *w != winner_low || *x != num || *k != knd {
                        return Err(e("two won bodies".to_owned()));
                    }
                    to.push(pkt.to);
                }
                None => {
                    won_of.insert(key, (winner_low, num, knd, vec![pkt.to]));
                }
            }
        } else if pkt.op == opcode_id::SMSG_LOOT_ALL_PASSED {
            let mut o = 0;
            let g = rd_u64(&pkt.body, &mut o).map_err(&e)?;
            let s = rd_u32(&pkt.body, &mut o).map_err(&e)?;
            pass_of.entry((g, s)).or_default().push(pkt.to);
        } else if pkt.op == opcode_id::SMSG_LOOT_REMOVED {
            let mut o = 0;
            let s = rd_u8(&pkt.body, &mut o).map_err(&e)?;
            removed.push((pkt.to, s));
        } else if pkt.op == opcode_id::SMSG_INVENTORY_CHANGE_FAILURE {
            grantfail_to.push(pkt.to);
        } else if pkt.op == opcode_id::SMSG_UPDATE_OBJECT {
            updates += 1;
        } else {
            return Err(e(format!("unexpected timeout packet {}", pkt.op)));
        }
    }
    let mut held_after: HashMap<u32, HashMap<u32, u32>> = HashMap::new();
    for mg in &ctx.players {
        held_after.insert(mg.counter(), held_snapshot(ctx, *mg));
    }
    if swept.len() > 1 && !removed.is_empty() {
        return Err(e("multi-corpse removal attribution gap".to_owned()));
    }
    let mut ri = 0usize;
    for (guid, rolls) in &swept {
        for (slot, res, award) in rolls {
            let key = (guid.raw(), *slot);
            let s = snap
                .iter()
                .find(|x| x.guid == *guid && x.slot == *slot)
                .ok_or_else(|| e("snapshot missing".to_owned()))?;
            let mut live_sorted = s.live_voters.clone();
            live_sorted.sort_unstable();
            if s.kind == "pass" {
                let mut got = pass_of.remove(&key).unwrap_or_default();
                got.sort_unstable();
                let slot8 = u8::try_from(*slot).unwrap_or(0xff);
                if got != live_sorted
                    || bodies.contains_key(&key)
                    || won_of.contains_key(&key)
                    || removed.iter().any(|(_, x)| *x == slot8)
                {
                    return Err(e(format!("pass {slot} packets wrong")));
                }
                if award != "granted" {
                    return Err(e(format!("pass award {award}")));
                }
            } else {
                let win_die = as_u32(get(res, "die").map_err(&e)?, "die").map_err(&e)?;
                let got_frames = bodies.remove(&key).unwrap_or_default();
                let got_rolled: Vec<(u32, u32)> = got_frames
                    .iter()
                    .map(|(v, x, _)| (*v, u32::from(*x)))
                    .collect();
                if got_rolled != s.rolled {
                    return Err(e(format!("rolled {got_rolled:?} != {:?}", s.rolled)));
                }
                let class: u8 = if s.kind == "need" { 1 } else { 2 };
                for (_, _, k) in &got_frames {
                    if *k != class {
                        return Err(e(format!("resolve kind {k} != {class}")));
                    }
                }
                for to in dests.remove(&key).unwrap_or_default() {
                    let mut x = to.clone();
                    x.sort_unstable();
                    if x != live_sorted {
                        return Err(e(format!("resolve to {x:?} != live {live_sorted:?}")));
                    }
                }
                let (wlow, best, wkind, wto) = won_of
                    .remove(&key)
                    .ok_or_else(|| e("win without won".to_owned()))?;
                if wlow != s.winner || u32::from(best) != win_die || wkind != class {
                    return Err(e("won mismatch".to_owned()));
                }
                let mut x = wto.clone();
                x.sort_unstable();
                if x != live_sorted {
                    return Err(e(format!("won to {x:?} != live {live_sorted:?}")));
                }
                // Award arm.
                let (wom, pk, _) = if ri < 2 {
                    (woms[ri], known[ri], gos[ri])
                } else {
                    (true, true, true)
                };
                let wguid = ObjectGuid::new(mangos_guid::HighGuid::PLAYER, s.winner);
                let winner_live = ctx.map.players.contains_key(&wguid);
                if wom != winner_live {
                    return Err(e("winner_on_map mismatch".to_owned()));
                }
                let proto_present = ctx.map.stores.item_prototypes.get(s.itemid).is_some();
                if pk != proto_present {
                    return Err(e("proto_known mismatch".to_owned()));
                }
                let wb = held_before.get(&s.winner).cloned().unwrap_or_default();
                let wa = held_after.get(&s.winner).cloned().unwrap_or_default();
                let mut delta: HashMap<u32, u32> = HashMap::new();
                for (id, c) in &wa {
                    let d = c.saturating_sub(wb.get(id).copied().unwrap_or(0));
                    if d > 0 {
                        delta.insert(*id, d);
                    }
                }
                let mut want: HashMap<u32, u32> = HashMap::new();
                want.insert(s.itemid, u32::from(s.count));
                let granted = delta == want;
                let grant_failed = grantfail_to.contains(&s.winner);
                let got_award = if !winner_live && s.kind == "need" {
                    if granted || grant_failed {
                        return Err(e("offline need effects".to_owned()));
                    }
                    "offneed"
                } else if !winner_live {
                    if granted || grant_failed {
                        return Err(e("offline greed effects".to_owned()));
                    }
                    "offnoop"
                } else if !proto_present {
                    if granted || grant_failed {
                        return Err(e("noprot effects".to_owned()));
                    }
                    "noprot"
                } else if grant_failed {
                    if granted {
                        return Err(e("grant failed but held".to_owned()));
                    }
                    "grantfail"
                } else if granted {
                    "granted"
                } else {
                    return Err(e("unclassified timeout award".to_owned()));
                };
                if got_award != award {
                    return Err(e(format!("award {got_award} != {award}")));
                }
                pin(ctx, &format!("timeout-award-{got_award}"));
                // Granted removals land on this corpse's looters.
                if got_award == "granted" {
                    let looters = looters_of.get(guid).cloned().unwrap_or_default();
                    let mut mine: Vec<u32> = removed
                        .iter()
                        .filter(|(_, x)| *x == u8::try_from(*slot).unwrap_or(0xff))
                        .map(|(to, _)| *to)
                        .collect();
                    mine.sort_unstable();
                    if mine != looters {
                        return Err(e(format!("removed {mine:?} != {looters:?}")));
                    }
                }
            }
            ri += 1;
        }
    }
    if !bodies.is_empty() || !won_of.is_empty() || !pass_of.is_empty() {
        return Err(e("extra resolve packets".to_owned()));
    }
    // Removal/update side effects ride granted awards only.
    let any_granted = swept
        .iter()
        .flat_map(|(_, r)| r.iter())
        .any(|(_, _, a)| a == "granted");
    if !any_granted && (!removed.is_empty() || updates > 0) {
        return Err(e("side effects without granted award".to_owned()));
    }
    for (wguid, n) in saved_bags {
        restore_bags(ctx, wguid, n).map_err(&e)?;
    }
    if let Some(saved) = saved_stores {
        ctx.map.stores = saved;
    }
    Ok(())
}

fn do_resend(ctx: &mut Ctx, t: &str, step: usize, inp: &Obj, lean: &Obj) -> Result<(), String> {
    use mangos_protocol::opcode_table::opcode_id;
    let e = |m: String| err(t, step, m);
    let p = in_usize(inp, "player").map_err(&e)?;
    let pg = player_guid(ctx, p, t).map_err(&e)?;
    // Golden pending set: (guid, slot, left, itemid).
    let mut exp: Vec<(u64, u32, u32, u32)> = Vec::new();
    for w in as_arr(get(lean, "resend").map_err(&e)?, "resend").map_err(&e)? {
        let wo = as_obj(w, "resendwin").map_err(&e)?;
        let wid = as_obj(get(wo, "win").map_err(&e)?, "win").map_err(&e)?;
        let guid = win_guid(
            ctx,
            as_u32(get(wid, "kind").map_err(&e)?, "kind").map_err(&e)?,
            as_usize(get(wid, "id").map_err(&e)?, "id").map_err(&e)?,
            t,
        )
        .map_err(&e)?;
        for r in as_arr(get(wo, "pending").map_err(&e)?, "pending").map_err(&e)? {
            let ro = as_obj(r, "pend").map_err(&e)?;
            let slot = as_u32(get(ro, "slot").map_err(&e)?, "slot").map_err(&e)?;
            let left = as_u32(get(ro, "left").map_err(&e)?, "left").map_err(&e)?;
            let item = ctx
                .map
                .loots
                .get(&guid)
                .and_then(|s| s.rolls.iter().find(|x| u32::from(x.item_slot) == slot))
                .map(|r| r.itemid)
                .ok_or_else(|| e(format!("pending roll {slot} missing")))?;
            exp.push((guid.raw(), slot, left, item));
        }
    }
    ctx.map.send_pending_rolls(pg);
    pin(ctx, "resend-routed");
    let pkts = drain_pkts(ctx, t, step, "resend").map_err(&e)?;
    let mut got: Vec<(u64, u32, u32, u32)> = Vec::new();
    for pkt in &pkts {
        if pkt.op != opcode_id::SMSG_LOOT_START_ROLL {
            return Err(e(format!("unexpected resend packet {}", pkt.op)));
        }
        if pkt.to != pg.counter() {
            return Err(e(format!("resend to {} != {}", pkt.to, pg.counter())));
        }
        let (g, s, item, cd) = decode_start_roll(&pkt.body).map_err(&e)?;
        got.push((g, s, cd, item));
    }
    exp.sort_unstable();
    got.sort_unstable();
    if got != exp {
        return Err(e(format!("resend {got:?} != {exp:?}")));
    }
    pin(ctx, "resend-ok");
    Ok(())
}

#[allow(clippy::too_many_lines)]
fn do_master(ctx: &mut Ctx, t: &str, step: usize, inp: &Obj, lean: &Obj) -> Result<(), String> {
    use crate::inventory::{
        ERR_BAG_FULL, ERR_CANT_CARRY_MORE_OF_THIS, ERR_INVENTORY_FULL, ERR_ITEM_DOESNT_GO_INTO_BAG,
        ERR_ITEM_NOT_FOUND, INVENTORY_SLOT_ITEM_END, INVENTORY_SLOT_ITEM_START,
    };
    use crate::loot::loot_error;
    use mangos_protocol::opcode_table::opcode_id;
    let e = |m: String| err(t, step, m);
    let g = in_usize(inp, "player").map_err(&e)?;
    let target = in_usize(inp, "player2").map_err(&e)?;
    let slot = in_u32(inp, "slot").map_err(&e)?;
    let gg = player_guid(ctx, g, t).map_err(&e)?;
    let tg = player_guid(ctx, target, t).map_err(&e)?;
    let exp = in_str(lean, "master").map_err(&e)?;
    match exp {
        "nowindow" | "given" | "didntkill" | "notfound" | "other" | "toofar"
        | "releasenotfound" | "invfull" | "unique" => {}
        other => return Err(e(format!("unknown master verdict {other}"))),
    }
    let win = ctx.map.player_loot_guid.get(&gg).copied();
    let loot_guid = match win {
        Some(w) => w,
        None => ctx
            .creatures
            .first()
            .copied()
            .ok_or_else(|| e("no creature guid".to_owned()))?,
    };
    if exp == "nowindow" && win.is_some() {
        return Err(e("window unexpectedly held".to_owned()));
    }
    let grant = in_u32(inp, "grant").map_err(&e)?;
    let pk = in_bool(inp, "proto_known").map_err(&e)?;
    if grant != 0 && !matches!(exp, "given" | "invfull" | "unique" | "other") {
        return Err(e(format!("grant {grant} ignored by {exp}")));
    }
    // Slot item snapshot (given delta + pre-hold proto).
    let slot_item = win.and_then(|w| {
        ctx.map
            .loots
            .get(&w)
            .and_then(|s| s.items.get(slot as usize).copied())
    });
    // Re-give fence (JEF-362): the model re-gives an
    // emptied slot as `given` (+0 held); Rust fails the
    // count-0 grant (empty dests) with MASTER_OTHER. Both
    // sides pinned below; C++ sends no error here either.
    let regive = exp == "given" && slot_item.is_some_and(|it| it.count == 0);
    // Grant-condition realization (target side).
    let mut saved_bags: Option<(ObjectGuid, usize)> = None;
    let mut saved_hold: Option<(ObjectGuid, usize)> = None;
    if grant == 1 {
        // Hard full (backpack + keyring) for BAG_FULL.
        let n = fill_bags(ctx, tg, true).map_err(&e)?;
        saved_bags = Some((tg, n));
        pin(ctx, "master-bagfill");
    } else if grant == 3 {
        // Backpack-only fill: the empty keyring yields
        // DOESNT_GO_INTO_BAG for the non-key item.
        let n = fill_bags(ctx, tg, false).map_err(&e)?;
        saved_bags = Some((tg, n));
        pin(ctx, "master-bagfill-partial");
    } else if grant == 2 {
        // Unique: ephemeral pre-held copy of the slot item.
        let it = slot_item.ok_or_else(|| e("unique without slot item".to_owned()))?;
        let proto = ctx
            .map
            .stores
            .item_prototypes
            .get(it.itemid)
            .cloned()
            .ok_or_else(|| e("pre-hold proto missing".to_owned()))?;
        if proto.max_count == 0 {
            return Err(e("pre-hold proto not unique".to_owned()));
        }
        let (free, n) = {
            let inv = &ctx
                .map
                .players
                .get(&tg)
                .ok_or_else(|| e("target missing".to_owned()))?
                .player
                .deferred
                .inventory;
            let used: Vec<u8> = inv.iter().filter(|r| r.bag == 0).map(|r| r.slot).collect();
            let free = (INVENTORY_SLOT_ITEM_START..INVENTORY_SLOT_ITEM_END)
                .find(|s| !used.contains(s))
                .ok_or_else(|| e("no free slot for pre-hold".to_owned()))?;
            (free, inv.len())
        };
        let mut row = ctx.map.new_item_row(&proto, 1);
        row.slot = free;
        ctx.map
            .players
            .get_mut(&tg)
            .ok_or_else(|| e("target missing".to_owned()))?
            .player
            .deferred
            .inventory
            .push(row);
        saved_hold = Some((tg, n));
        pin(ctx, "master-prehold");
    }
    let saved_stores = if pk {
        None
    } else {
        let saved = Arc::clone(&ctx.map.stores);
        let it = slot_item.ok_or_else(|| e("noprot without slot item".to_owned()))?;
        let mut fx2 = ctx.fx.clone();
        fx2.protos.retain(|pr| pr.id != it.itemid);
        let mut s2 = build_stores(&fx2, t).map_err(&e)?;
        s2.areas = ctx.map.stores.areas.clone();
        ctx.map.stores = Arc::new(s2);
        pin(ctx, "master-store-swap");
        Some(saved)
    };
    let before = held_snapshot(ctx, tg);
    let mut pruned_looters: Vec<u32> = win
        .and_then(|w| ctx.map.loots.get(&w))
        .map(|s| {
            s.players_looting
                .iter()
                .filter(|x| ctx.map.players.contains_key(x))
                .map(|x| x.counter())
                .collect()
        })
        .unwrap_or_default();
    pruned_looters.sort_unstable();
    let slot8 = u8::try_from(slot).map_err(|_| e("slot range".to_owned()))?;
    ctx.map.handle_loot_master_give(gg, loot_guid, slot8, tg);
    pin(ctx, "master-routed");
    let pkts = drain_pkts(ctx, t, step, "master").map_err(&e)?;
    let mut errc: Option<u8> = None;
    let mut released = false;
    let mut invfails: Vec<(u32, u8)> = Vec::new();
    let mut removed: Vec<(u32, u8)> = Vec::new();
    let mut updates: u32 = 0;
    for pkt in &pkts {
        if pkt.op == opcode_id::SMSG_LOOT_RESPONSE {
            let (_, _, code) = loot_response_kind(&pkt.body).map_err(&e)?;
            match code {
                Some(c) => {
                    if errc.replace(c).is_some() {
                        return Err(e("two loot errors".to_owned()));
                    }
                }
                None => return Err(e("unexpected master view".to_owned())),
            }
        } else if pkt.op == opcode_id::SMSG_LOOT_RELEASE_RESPONSE {
            released = true;
        } else if pkt.op == opcode_id::SMSG_INVENTORY_CHANGE_FAILURE {
            let mut o = 0;
            let msg = rd_u8(&pkt.body, &mut o).map_err(&e)?;
            invfails.push((pkt.to, msg));
        } else if pkt.op == opcode_id::SMSG_LOOT_REMOVED {
            let mut o = 0;
            let s = rd_u8(&pkt.body, &mut o).map_err(&e)?;
            removed.push((pkt.to, s));
        } else if pkt.op == opcode_id::SMSG_UPDATE_OBJECT {
            updates += 1;
        } else if pkt.op == opcode_id::SMSG_ITEM_PUSH_RESULT {
            // Grant notify (notify=true on this path).
            if pkt.to != tg.counter() {
                return Err(e(format!("push to {} != target", pkt.to)));
            }
            updates += 1;
        } else {
            return Err(e(format!("unexpected master packet {}", pkt.op)));
        }
    }
    // Verdict from observations.
    let pv = if released {
        if errc.is_some() {
            return Err(e("release with loot error".to_owned()));
        }
        if invfails != vec![(gg.counter(), ERR_ITEM_NOT_FOUND)] {
            return Err(e(format!("release invfails {invfails:?}")));
        }
        "releasenotfound"
    } else {
        match errc {
            None => "given",
            Some(c) if c == loot_error::DIDNT_KILL => "didntkill",
            Some(c) if c == loot_error::TOO_FAR => "toofar",
            Some(c) if c == loot_error::PLAYER_NOT_FOUND => "notfound",
            Some(c) if c == loot_error::MASTER_INV_FULL => "invfull",
            Some(c) if c == loot_error::MASTER_UNIQUE_ITEM => "unique",
            Some(c) if c == loot_error::MASTER_OTHER => "other",
            Some(c) => return Err(e(format!("unknown loot error {c}"))),
        }
    };
    if regive {
        if pv != "other" {
            return Err(e(format!("regive rust {pv} != other")));
        }
        if invfails != vec![(tg.counter(), ERR_ITEM_NOT_FOUND)] {
            return Err(e(format!("regive invfails {invfails:?}")));
        }
        if !removed.is_empty() || updates > 0 {
            return Err(e("regive side effects".to_owned()));
        }
        let after = held_snapshot(ctx, tg);
        if after != before {
            return Err(e("regive held delta".to_owned()));
        }
        pin(ctx, "master-regive-fence");
        return Ok(());
    }
    let got = if pv == "didntkill" && win.is_none() {
        "nowindow"
    } else {
        pv
    };
    if got != exp {
        return Err(e(format!("master {got} != {exp}")));
    }
    pin(ctx, &format!("master-{got}"));
    // Grant-path exactness.
    if got == "invfull" {
        if invfails.len() != 1
            || invfails[0].0 != tg.counter()
            || (invfails[0].1 != ERR_BAG_FULL && invfails[0].1 != ERR_INVENTORY_FULL)
        {
            return Err(e(format!("invfull invfails {invfails:?}")));
        }
    } else if got == "unique" {
        if invfails != vec![(tg.counter(), ERR_CANT_CARRY_MORE_OF_THIS)] {
            return Err(e(format!("unique invfails {invfails:?}")));
        }
    } else if got == "other" {
        if grant == 3 {
            if invfails != vec![(tg.counter(), ERR_ITEM_DOESNT_GO_INTO_BAG)] {
                return Err(e(format!("grant3 invfails {invfails:?}")));
            }
        } else if !invfails.is_empty() {
            return Err(e(format!("gate other invfails {invfails:?}")));
        }
    } else if got != "releasenotfound" && !invfails.is_empty() {
        return Err(e(format!("{got} invfails {invfails:?}")));
    }
    if got == "given" {
        let it = slot_item.ok_or_else(|| e("given without slot item".to_owned()))?;
        let after = held_snapshot(ctx, tg);
        let mut delta: HashMap<u32, u32> = HashMap::new();
        for (id, c) in &after {
            let d = c.saturating_sub(before.get(id).copied().unwrap_or(0));
            if d > 0 {
                delta.insert(*id, d);
            }
        }
        let mut want: HashMap<u32, u32> = HashMap::new();
        if it.count > 0 {
            want.insert(it.itemid, u32::from(it.count));
        }
        if delta != want {
            return Err(e(format!("give delta {delta:?} != {want:?}")));
        }
        let mut rto: Vec<u32> = removed.iter().map(|(to, _)| *to).collect();
        rto.sort_unstable();
        if rto != pruned_looters {
            return Err(e(format!("removed {rto:?} != {pruned_looters:?}")));
        }
        for (_, s) in &removed {
            if *s != slot8 {
                return Err(e(format!("removed slot {s}")));
            }
        }
    } else {
        if !removed.is_empty() {
            return Err(e(format!("{got} removals {removed:?}")));
        }
        if updates > 0 {
            return Err(e(format!("{got} updates {updates}")));
        }
    }
    if let Some((w, n)) = saved_bags {
        restore_bags(ctx, w, n).map_err(&e)?;
    }
    if let Some((w, n)) = saved_hold {
        restore_bags(ctx, w, n).map_err(&e)?;
    }
    if let Some(saved) = saved_stores {
        ctx.map.stores = saved;
    }
    Ok(())
}

#[allow(clippy::too_many_lines)]
fn do_castcheck(ctx: &mut Ctx, t: &str, step: usize, inp: &Obj, lean: &Obj) -> Result<(), String> {
    use mangos_protocol::update_field_table::offsets;
    use mangos_world_data::creature_template::{CREATURE_TYPE_HUMANOID, CREATURE_TYPE_UNDEAD};
    let e = |m: String| err(t, step, m);
    let p = in_usize(inp, "player").map_err(&e)?;
    let c = in_usize(inp, "cidx").map_err(&e)?;
    let which = in_u32(inp, "which").map_err(&e)?;
    let pg = player_guid(ctx, p, t).map_err(&e)?;
    // Missing-spawn victim: a creature-kind guid with no map entry.
    #[allow(clippy::cast_possible_truncation)]
    let vg = ctx
        .creatures
        .get(c)
        .copied()
        .unwrap_or_else(|| ObjectGuid::new(HighGuid::UNIT, 4200 + c as u32));
    // Pet-victim overlay (per-step; the pets map is not projected).
    let pet_victim = in_bool(inp, "victim_is_pet").map_err(&e)?;
    if pet_victim {
        ctx.map.pets.insert(
            vg,
            crate::pets::PetState {
                owner: pg,
                pet_number: 0,
                pet_type: 1,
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
                enabled: true,
            },
        );
    }
    let code = if which == 1 {
        let pockets = match ctx.map.creatures.get(&vg) {
            None => false,
            Some(cr) => {
                let id = ctx
                    .map
                    .stores
                    .creature_templates
                    .get(cr.info.entry)
                    .map_or(0, |tp| tp.pickpocket_loot_id);
                id != 0
                    || cr.info.creature_type == CREATURE_TYPE_HUMANOID
                    || cr.info.creature_type == CREATURE_TYPE_UNDEAD
            }
        };
        if as_bool(get(lean, "pockets").map_err(&e)?, "pockets").map_err(&e)? != pockets {
            return Err(e(format!("pockets {pockets} mismatches golden")));
        }
        ctx.map.pickpocket_cast_error(pg, vg).unwrap_or(0)
    } else if which == 0 || which == 2 {
        // The kill arm never sets `UNIT_FLAG_SKINNABLE` in the harness,
        // so the `skin_flag` input drives the flag bit directly.
        let skin_flag = in_bool(inp, "skin_flag").map_err(&e)?;
        if ctx.map.creatures.contains_key(&vg) {
            // `UNIT_FLAG_SKINNABLE` (`loot.rs`, private there).
            const SKINNABLE: u32 = 0x0400_0000;
            let u = ctx
                .map
                .unit_base_mut(vg)
                .ok_or_else(|| e("victim has no unit base".to_owned()))?;
            let cur = u.values().get_u32(offsets::UNIT_FIELD_FLAGS);
            u.values().set_u32(
                offsets::UNIT_FIELD_FLAGS,
                if skin_flag {
                    cur | SKINNABLE
                } else {
                    cur & !SKINNABLE
                },
            );
        }
        let skill = ctx
            .map
            .players
            .get(&pg)
            .map_or(0, |pl| Map::skill_value(&pl.player, 393));
        if as_u32(get(lean, "skill").map_err(&e)?, "skill").map_err(&e)? != skill {
            return Err(e(format!("skill {skill} mismatches golden")));
        }
        let level = ctx.map.unit_level(vg);
        #[allow(clippy::cast_possible_wrap)]
        let req = if skill < 100 {
            (level as i32 - 10) * 10
        } else {
            level as i32 * 5
        };
        if as_i64(get(lean, "req").map_err(&e)?, "req").map_err(&e)? != i64::from(req) {
            return Err(e(format!("req {req} mismatches golden")));
        }
        let cap = ctx.map.stores.player_infos.max_player_level();
        let max_skill = if cap > 60 {
            300 + ((cap - 60) * 75) / 10
        } else {
            cap * 5
        };
        if as_u32(get(lean, "max_skill").map_err(&e)?, "max_skill").map_err(&e)? != max_skill {
            return Err(e(format!("max_skill {max_skill} mismatches golden")));
        }
        if which == 0 {
            let dice = u32_list(inp, "dice").map_err(&e)?;
            let roll = dice.first().copied().unwrap_or(0);
            if as_u32(get(lean, "roll").map_err(&e)?, "roll").map_err(&e)? != roll {
                return Err(e(format!("roll {roll} mismatches golden")));
            }
            #[allow(clippy::cast_possible_wrap)]
            set_searched_rng(
                ctx,
                t,
                step,
                &[DrawReq::Irand {
                    min: skill as i32 - 25,
                    max: skill as i32 + 37,
                    #[allow(clippy::cast_possible_wrap)]
                    value: roll as i32,
                }],
                "cast-orange",
            )?;
            ctx.map.skinning_cast_error(pg, vg, false).unwrap_or(0)
        } else {
            ctx.map.skinning_cast_error(pg, vg, true).unwrap_or(0)
        }
    } else {
        return Err(e(format!("unknown castcheck which={which}")));
    };
    if pet_victim {
        ctx.map.pets.remove(&vg);
    }
    drain_clean(ctx, t, step, "castcheck")?;
    let exp_code = as_u32(get(lean, "code").map_err(&e)?, "code").map_err(&e)?;
    #[allow(clippy::cast_possible_truncation)]
    if code != exp_code as u8 {
        return Err(e(format!("code {code} != {exp_code}")));
    }
    pin(ctx, if which == 1 { "cast-pp" } else { "cast-skin" });
    Ok(())
}

// The vein-formula cross-check mirrors production `f32` math; values < 2^23.
#[allow(clippy::too_many_lines)]
#[allow(clippy::cast_possible_wrap, clippy::cast_precision_loss)]
fn do_release(ctx: &mut Ctx, t: &str, step: usize, inp: &Obj, lean: &Obj) -> Result<(), String> {
    use crate::gameobjects::GO_LOOT_READY;
    use mangos_protocol::opcode_table::opcode_id;
    use mangos_world_data::gameobject_template::{TYPE_CHEST, TYPE_FISHINGHOLE};
    let e = |m: String| err(t, step, m);
    let p = in_usize(inp, "player").map_err(&e)?;
    let pg = player_guid(ctx, p, t).map_err(&e)?;
    let win = ctx.map.player_loot_guid.get(&pg).copied();
    let exp = if let Ok(v) = get(lean, "release") {
        as_str(v, "release").map_err(&e)?.to_owned()
    } else {
        // Model `gone` arm (GO row missing).
        if in_str(lean, "kind").map_err(&e)? != "gone" {
            return Err(e("release without verdict".to_owned()));
        }
        if win.is_some() {
            return Err(e("window held on gone".to_owned()));
        }
        drain_clean(ctx, t, step, "release").map_err(&e)?;
        return Ok(());
    };
    if exp == "nowindow" {
        if win.is_some() {
            return Err(e("window unexpectedly held".to_owned()));
        }
        ctx.map.handle_loot_release(pg);
        pin(ctx, "release-nowindow");
        drain_clean(ctx, t, step, "release").map_err(&e)?;
        return Ok(());
    }
    if exp != "ok" {
        return Err(e(format!("unknown release verdict {exp}")));
    }
    let guid = win.ok_or_else(|| e("release without window".to_owned()))?;
    let pre_rr = ctx.map.loots.get(&guid).map_or(0, |s| {
        if s.round_robin_player == 0 {
            0
        } else {
            ObjectGuid::from_raw(s.round_robin_player).counter()
        }
    });
    if ctx.map.area_loot_merges.contains_key(&pg) {
        return Err(e("merged release unhandled".to_owned()));
    }
    let kind = in_str(lean, "kind").map_err(&e)?;
    let pre_state = ctx.map.loots.get(&guid).cloned();
    let pre_looted = pre_state
        .as_ref()
        .is_none_or(|s| s.gold == 0 && s.unlooted_count == 0);
    // Rig release-time draws (vein roll, hole threshold).
    if guid.is_game_object() {
        let go = ctx
            .map
            .gameobjects
            .get(&guid)
            .ok_or_else(|| e("go missing".to_owned()))?;
        let gt = go.info.go_type;
        let st = pre_state.clone();
        let has_ffa = st.as_ref().is_some_and(|s| s.has_ffa_quest_items);
        let looted_arm = pre_looted || (gt != TYPE_CHEST && gt != TYPE_FISHINGHOLE);
        if looted_arm && !(has_ffa && !go.spawned_by_default && gt == TYPE_CHEST) {
            if gt == TYPE_CHEST {
                let (mn, mx) = (go.info.data_u32(4), go.info.data_u32(5));
                if mn != 0 && mx > mn {
                    let uses = ctx.map.go_runtime.get(&guid).map_or(0, |r| r.uses) + 1;
                    if uses < mx && uses >= mn {
                        // Vein roll: transcribe Rust's chance
                        // bit-exactly, then rig same-side.
                        let req_u = ctx
                            .map
                            .stores
                            .locks
                            .get(go.info.data_u32(0))
                            .map_or(175, |lock| lock.skill[0]);
                        if req_u > i32::MAX as u32 {
                            return Err(e("vein req out of i32".to_owned()));
                        }
                        let req = req_u as i32;
                        let skill = ctx
                            .map
                            .players
                            .get(&pg)
                            .map_or(0, |en| crate::map::Map::skill_value(&en.player, 186));
                        let max_f = mx as f32;
                        let uses_f = uses as f32;
                        let req_f = req as f32;
                        let skill_f = skill as f32;
                        let chance = 100.0 * (0.8f32).powf(4.0 * (1.0 / max_f) * uses_f)
                            + skill_f / (req_f + 25.0);
                        let scripted = f32_of(get(inp, "vein_chance").map_err(&e)?, "vein_chance")
                            .map_err(&e)?;
                        if chance.to_bits() != scripted.to_bits() {
                            return Err(e(format!(
                                "vein_chance bits {} != {}",
                                chance.to_bits(),
                                scripted.to_bits()
                            )));
                        }
                        let golden_ready =
                            as_u32(get(lean, "loot_state").map_err(&e)?, "loot_state")
                                .map_err(&e)?;
                        let prog = vec![DrawReq::Chance {
                            threshold: chance,
                            pass: golden_ready == u32::from(GO_LOOT_READY),
                        }];
                        set_searched_rng(ctx, t, step, &prog, "release")?;
                        pin(ctx, "release-vein-rigged");
                    }
                }
            } else if gt == TYPE_FISHINGHOLE {
                let (mn, mx) = (go.info.data_u32(2), go.info.data_u32(3));
                let threshold = in_u32(inp, "hole_draw").map_err(&e)?;
                if mn == mx {
                    // Degenerate draw: the forced value must
                    // be scripted exactly (JEF-360 style).
                    if threshold != mn {
                        return Err(e(format!("hole_draw {threshold} != forced {mn}")));
                    }
                } else {
                    if threshold < mn || threshold > mx {
                        return Err(e(format!("hole_draw {threshold} out of [{mn},{mx}]")));
                    }
                    let prog = vec![DrawReq::Pick {
                        min: mn,
                        max: mx,
                        value: threshold,
                    }];
                    set_searched_rng(ctx, t, step, &prog, "release")?;
                    pin(ctx, "release-hole-rigged");
                }
            }
        }
    }
    let gidx = if guid.is_game_object() {
        ctx.gos.iter().position(|x| *x == guid)
    } else {
        None
    };
    ctx.map.handle_loot_release(pg);
    pin(ctx, &format!("release-{kind}"));
    let pkts = drain_pkts(ctx, t, step, "release").map_err(&e)?;
    let mut saw_release = false;
    for pkt in &pkts {
        if pkt.op == opcode_id::SMSG_LOOT_RELEASE_RESPONSE {
            let mut o = 0;
            let g = rd_u64(&pkt.body, &mut o).map_err(&e)?;
            if g != guid.raw() || pkt.to != pg.counter() {
                return Err(e("release mistargeted".to_owned()));
            }
            if saw_release {
                return Err(e("two releases".to_owned()));
            }
            saw_release = true;
        } else if pkt.op == opcode_id::SMSG_UPDATE_OBJECT {
            // Flag/animation side effects.
        } else {
            return Err(e(format!("unexpected release packet {}", pkt.op)));
        }
    }
    if !saw_release {
        return Err(e("release packet missing".to_owned()));
    }
    if ctx.map.player_loot_guid.contains_key(&pg) {
        return Err(e("window held after release".to_owned()));
    }
    match kind {
        "creature" => {
            if !guid.is_unit() || guid.is_player() {
                return Err(e("creature kind mistargeted".to_owned()));
            }
            let full = as_bool(get(lean, "full").map_err(&e)?, "full").map_err(&e)?;
            if full != pre_looted {
                return Err(e(format!("full {full} != pre {pre_looted}")));
            }
            let removed =
                as_bool(get(lean, "entry_removed").map_err(&e)?, "entry_removed").map_err(&e)?;
            if removed == ctx.map.loots.contains_key(&guid) {
                return Err(e("creature entry_removed".to_owned()));
            }
            let rr = as_u32(get(lean, "rr_out").map_err(&e)?, "rr_out").map_err(&e)?;
            match ctx.map.loots.get(&guid) {
                Some(s) => {
                    let got_rr = if s.round_robin_player == 0 {
                        0
                    } else {
                        ObjectGuid::from_raw(s.round_robin_player).counter()
                    };
                    if rr != got_rr {
                        return Err(e(format!("rr_out {rr} != {got_rr}")));
                    }
                }
                // Removed entries report the RR holder at
                // removal (the model's `rr` comes from the
                // pre-release state).
                None => {
                    if rr != pre_rr {
                        return Err(e(format!("rr_out {rr} != pre {pre_rr}")));
                    }
                }
            }
        }
        "bones" => {
            if !guid.is_corpse() {
                return Err(e("bones kind mistargeted".to_owned()));
            }
            let full = as_bool(get(lean, "full").map_err(&e)?, "full").map_err(&e)?;
            if full != pre_looted {
                return Err(e(format!("full {full} != pre {pre_looted}")));
            }
            // Cleared-state body is projection-covered.
        }
        "go" => {
            if !guid.is_game_object() {
                return Err(e("go kind mistargeted".to_owned()));
            }
            gidx.ok_or_else(|| e("go idx".to_owned()))?;
            let removed =
                as_bool(get(lean, "entry_removed").map_err(&e)?, "entry_removed").map_err(&e)?;
            if removed == ctx.map.loots.contains_key(&guid) {
                return Err(e("go entry_removed".to_owned()));
            }
            let golden_ls =
                as_u32(get(lean, "loot_state").map_err(&e)?, "loot_state").map_err(&e)?;
            let rt = ctx
                .map
                .go_runtime
                .get(&guid)
                .ok_or_else(|| e("go rt".to_owned()))?;
            if golden_ls != u32::from(rt.loot_state) {
                return Err(e(format!(
                    "summary loot_state {golden_ls} != {}",
                    rt.loot_state
                )));
            }
            let golden_uses = as_u32(get(lean, "uses").map_err(&e)?, "uses").map_err(&e)?;
            if golden_uses != rt.uses {
                return Err(e(format!("summary uses {golden_uses} != {}", rt.uses)));
            }
            let golden_cd = as_u64(get(lean, "cooldown").map_err(&e)?, "cooldown").map_err(&e)?;
            if golden_cd != rt.cooldown_until {
                return Err(e("summary cooldown".to_owned()));
            }
            // Despawn schedule observables.
            let golden_des = as_bool(get(lean, "despawn").map_err(&e)?, "despawn").map_err(&e)?;
            let go = ctx
                .map
                .gameobjects
                .get(&guid)
                .ok_or_else(|| e("go".to_owned()))?;
            // Despawn correlates: the scheduled flag (data-less
            // GOs, all fixtures) or a set respawn clock.
            let observed = go.respawn_time != 0 || rt.just_deactivated;
            if golden_des != observed {
                return Err(e(format!("despawn {golden_des} != observed")));
            }
            // Vein requirement/skill echoes.
            let (exp_req, exp_skill) = (
                as_u32(get(lean, "vein_req").map_err(&e)?, "vein_req").map_err(&e)?,
                as_u32(get(lean, "vein_skill").map_err(&e)?, "vein_skill").map_err(&e)?,
            );
            let real_req = ctx
                .map
                .stores
                .locks
                .get(go.info.data_u32(0))
                .map_or(175, |lock| lock.skill[0]);
            let real_skill = ctx
                .map
                .players
                .get(&pg)
                .map_or(0, |en| crate::map::Map::skill_value(&en.player, 186));
            if exp_req != real_req || exp_skill != real_skill {
                return Err(e(format!(
                    "vein echoes ({exp_req},{exp_skill}) != ({real_req},{real_skill})"
                )));
            }
        }
        other => return Err(e(format!("unknown release kind {other}"))),
    }
    Ok(())
}

fn run_trace_ref(tr: &[&Step], pins: &mut HashMap<String, u32>) -> Result<(), String> {
    let t = &tr[0].t;
    if tr[0].idx != 0 || as_str(get(&tr[0].inp, "action")?, "action")? != "sync" {
        return Err(format!("{t}: first step not sync"));
    }
    let fxo = as_obj(get(&tr[0].inp, "fixture")?, "fixture")?;
    let fx = parse_fx(fxo)?;
    let areas = build_areas(fxo)?;
    let mut ctx = setup_trace(&fx, areas, t)?;
    let _ = ctx.map.drain_events();
    std::mem::swap(&mut ctx.pins, pins);
    let mut result = Ok(());
    for s in tr {
        if let Err(m) = run_step(&mut ctx, t, s.idx, &s.inp, &s.lean) {
            result = Err(m);
            break;
        }
    }
    std::mem::swap(&mut ctx.pins, pins);
    result
}
