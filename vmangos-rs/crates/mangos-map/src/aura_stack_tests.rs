//! Aura stacking differential test (DRT): the Lean stacking model
//! (`lean/AzerothSpec/StackGate.lean`,
//! `lean/AzerothSpec/RemovalFunnel.lean`, emitted by
//! `lean/AzerothSpec/AuraStackGen.lean` as `aura-stack`) replays
//! holder-set transitions through the real `Map` apply/remove paths,
//! and every verdict plus the full post-step holder list must agree.
//!
//! What is reconstructed, and from what:
//! * `sync` steps carry the full fixture spell table plus the
//!   rank-chain table. Every row is cross-checked field-by-field
//!   against the installed `SpellEntry` (plus `duration_ms` against
//!   the real DBC read and the chain map for exact equality), so
//!   fixture drift fails loudly instead of silently.
//! * `apply` steps run the real [`Map::apply_spell_aura`] (which
//!   returns `()`), so the verdict is INFERRED from before/after
//!   holder lists plus pure helpers: the computed duration
//!   (`calculate_duration_ms` + the real `apply_spell_mod` DURATION
//!   scan), the real [`Map::chain_rank_compare`] (buff-block arm),
//!   and the entry's buildable-effect shape (construct guard). Block
//!   REASONS for scan-level arms ride single-candidate fixtures:
//!   the exact post-holder match plus a `chain_rank_compare` false
//!   cross-check pins the scripted arm.
//! * Removal steps run the real funnel paths (`remove_aura_at_mode`
//!   per mode, `remove_auras_due_to_spell`, `remove_all_auras`,
//!   `cancel_aura`, the dispel effect via `apply_effects`,
//!   `remove_auras_with_interrupt_flags`,
//!   `remove_spells_causing_aura`, `set_aura_stack_amount`, the
//!   expiry sweep via `update_auras`, death via `kill_unit`, and
//!   the channel-end twin `remove_auras_by_caster_spell`).
//!   Survivors, removed holders (funnel order), CD-9 conversions,
//!   and the full cooldown store are all diffed.
//! * `save` steps diff [`Map::player_savable_auras`] rows.
//!
//! Diff surface (deliberately integral — the golden carries no
//! floats): holder `(spell, caster, slot, positive, cancelable,
//! stack, duration, max)` plus per-slot presence/`(aura, misc)`.
//! Computed amounts, periods, and periodic timers are AU-seam
//! state (timer DRT scope), not stacking state. Float-touching
//! paths stay deterministic by construction: dispel counts via
//! `bp` override with zeroed die fields, durations exact for small
//! ints, resist thresholds at 0/200 far from any edge.
//!
//! Failing policy: named exclusions (EXC-AUR-*) stay named — a
//! mismatch panics with the trace/step identity, like the
//! cooldown/timer/combat DRTs.

use crate::WorldRng;
use crate::map::{Map, MapConfig};
use crate::spells::{AuraRemoveMode, CastOptions, CastOutcome, CastTarget};
use crate::stores::WorldStores;
use mangos_db::character_load::{AuraRow, CharacterLoad, CharacterRow};
use mangos_entities::aura::{AuraEffectState, AuraHolder};
use mangos_entities::player::{MAX_MONEY_AMOUNT, MaterializeInputs, Player, RestRates};
use mangos_entities::unit::{DeathState, STAT_SPIRIT, UnitBase};
use mangos_guid::ObjectGuid;
use mangos_spells::defines::{aura as aura_type, effect, group_stack_rule, spellmod, target};
use mangos_spells::entry::{DurationEntry, SpellChainNode, SpellEffectData, SpellEntry};
use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
use mangos_world_data::player_info::{
    PlayerClassLevelInfo, PlayerCreateInfo, PlayerInfos, PlayerLevelInfo,
};
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;

// ---------------------------------------------------------------------------
// Minimal JSON parser (JSONL goldens; mirrors the cooldown DRT).
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
enum Json {
    Null,
    Bool(bool),
    Int(i128),
    Str(String),
    Arr(Vec<Json>),
    Obj(BTreeMap<String, Json>),
}

fn parse_json(text: &str) -> Result<Json, String> {
    let bytes = text.as_bytes();
    let mut pos = 0usize;
    skip_ws(bytes, &mut pos);
    let value = parse_value(bytes, &mut pos)?;
    skip_ws(bytes, &mut pos);
    if pos != bytes.len() {
        return Err(format!("trailing bytes at {pos}"));
    }
    Ok(value)
}

fn skip_ws(bytes: &[u8], pos: &mut usize) {
    while *pos < bytes.len() && bytes[*pos].is_ascii_whitespace() {
        *pos += 1;
    }
}

fn parse_value(bytes: &[u8], pos: &mut usize) -> Result<Json, String> {
    skip_ws(bytes, pos);
    if *pos >= bytes.len() {
        return Err("unexpected end".to_string());
    }
    match bytes[*pos] {
        b'{' => parse_obj(bytes, pos),
        b'[' => parse_arr(bytes, pos),
        b'"' => Ok(Json::Str(parse_string(bytes, pos)?)),
        b't' => {
            expect(bytes, pos, "true")?;
            Ok(Json::Bool(true))
        }
        b'f' => {
            expect(bytes, pos, "false")?;
            Ok(Json::Bool(false))
        }
        b'n' => {
            expect(bytes, pos, "null")?;
            Ok(Json::Null)
        }
        b'-' | b'0'..=b'9' => parse_int(bytes, pos).map(Json::Int),
        other => Err(format!("unexpected byte {other} at {pos}")),
    }
}

fn expect(bytes: &[u8], pos: &mut usize, word: &str) -> Result<(), String> {
    if bytes[*pos..].starts_with(word.as_bytes()) {
        *pos += word.len();
        Ok(())
    } else {
        Err(format!("expected {word} at {pos}"))
    }
}

fn parse_obj(bytes: &[u8], pos: &mut usize) -> Result<Json, String> {
    *pos += 1;
    let mut map = BTreeMap::new();
    skip_ws(bytes, pos);
    if *pos < bytes.len() && bytes[*pos] == b'}' {
        *pos += 1;
        return Ok(Json::Obj(map));
    }
    loop {
        skip_ws(bytes, pos);
        let key = parse_string(bytes, pos)?;
        skip_ws(bytes, pos);
        if *pos >= bytes.len() || bytes[*pos] != b':' {
            return Err(format!("expected ':' at {pos}"));
        }
        *pos += 1;
        let value = parse_value(bytes, pos)?;
        map.insert(key, value);
        skip_ws(bytes, pos);
        if *pos >= bytes.len() {
            return Err("unterminated object".to_string());
        }
        match bytes[*pos] {
            b',' => *pos += 1,
            b'}' => {
                *pos += 1;
                return Ok(Json::Obj(map));
            }
            other => return Err(format!("unexpected byte {other} at {pos}")),
        }
    }
}

fn parse_arr(bytes: &[u8], pos: &mut usize) -> Result<Json, String> {
    *pos += 1;
    let mut items = Vec::new();
    skip_ws(bytes, pos);
    if *pos < bytes.len() && bytes[*pos] == b']' {
        *pos += 1;
        return Ok(Json::Arr(items));
    }
    loop {
        items.push(parse_value(bytes, pos)?);
        skip_ws(bytes, pos);
        if *pos >= bytes.len() {
            return Err("unterminated array".to_string());
        }
        match bytes[*pos] {
            b',' => *pos += 1,
            b']' => {
                *pos += 1;
                return Ok(Json::Arr(items));
            }
            other => return Err(format!("unexpected byte {other} at {pos}")),
        }
    }
}

fn parse_string(bytes: &[u8], pos: &mut usize) -> Result<String, String> {
    *pos += 1;
    let mut out = String::new();
    loop {
        if *pos >= bytes.len() {
            return Err("unterminated string".to_string());
        }
        match bytes[*pos] {
            b'"' => {
                *pos += 1;
                return Ok(out);
            }
            b'\\' => {
                *pos += 1;
                if *pos >= bytes.len() {
                    return Err("unterminated escape".to_string());
                }
                let escaped = match bytes[*pos] {
                    b'"' => '"',
                    b'\\' => '\\',
                    b'/' => '/',
                    b'n' => '\n',
                    b't' => '\t',
                    b'r' => '\r',
                    other => return Err(format!("bad escape {other} at {pos}")),
                };
                out.push(escaped);
                *pos += 1;
            }
            other => {
                out.push(other as char);
                *pos += 1;
            }
        }
    }
}

fn parse_int(bytes: &[u8], pos: &mut usize) -> Result<i128, String> {
    let start = *pos;
    if bytes[*pos] == b'-' {
        *pos += 1;
    }
    while *pos < bytes.len() && bytes[*pos].is_ascii_digit() {
        *pos += 1;
    }
    std::str::from_utf8(&bytes[start..*pos])
        .map_err(|err| err.to_string())?
        .parse::<i128>()
        .map_err(|err| err.to_string())
}

fn parse_lines(text: &str) -> Result<Vec<Json>, String> {
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .map(parse_json)
        .collect()
}

// ---------------------------------------------------------------------------
// Golden shapes.
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct EffectRow {
    effect: u32,
    aura: u32,
    bp: i32,
    dice: u32,
    ta: u32,
    tb: u32,
    trig: u32,
}

#[derive(Debug, Clone)]
struct SpellRow {
    id: u32,
    dispel: u32,
    attr: u32,
    ex: u32,
    ex2: u32,
    ex3: u32,
    intr: u32,
    auraintr: u32,
    proc_charges: u32,
    base: u32,
    stackamt: u32,
    fx: Vec<EffectRow>,
    visual: u32,
    icon: u32,
    activeicon: u32,
    fam: u32,
    famflags: u64,
    prev: u32,
    custom: u32,
    durms: i32,
}

#[derive(Debug, Clone, Copy)]
struct ChainRow {
    spell: u32,
    first: u32,
    rank: u32,
}

#[derive(Debug, Clone)]
struct GroupRow {
    group: u32,
    rule: u8,
    members: Vec<i32>,
}

#[derive(Debug, Clone)]
struct HolderExp {
    spell: u32,
    caster: usize,
    slot: u8,
    pos: bool,
    can: bool,
    stack: u32,
    dur: i32,
    max: i32,
    fx: [Option<(u32, i32)>; 3],
}

#[derive(Debug, Clone, Copy)]
struct SaveExp {
    caster: usize,
    spell: u32,
    stack: i32,
    mask: u8,
    dur: i32,
    max: i32,
}

#[derive(Debug, Clone, Copy)]
struct StoreExp {
    caster: usize,
    key: u32,
    expiry: u32,
    item: u32,
    perm: bool,
    cat: u32,
    spell: u32,
}

#[derive(Debug, Clone)]
#[allow(clippy::struct_excessive_bools)]
struct Step {
    id: usize,
    trace: String,
    idx: usize,
    victim: usize,
    action: String,
    caster: usize,
    spell: u32,
    dur: i32,
    maxdur: i32,
    supp: bool,
    slot: u8,
    pos: bool,
    can: bool,
    stack: u32,
    fx: Vec<Option<(u32, i32)>>,
    index: usize,
    mode: String,
    misc: i32,
    count: u32,
    friendly: bool,
    resisted: Vec<bool>,
    flags: u32,
    except: u32,
    kind: u32,
    diff: u32,
    now: u32,
    moddur: i32,
    modop: u32,
    modamt: i32,
    modflat: bool,
    spells: Vec<SpellRow>,
    chains: Vec<ChainRow>,
    groups: Vec<GroupRow>,
    verdict: String,
    landed: bool,
    holders: Vec<HolderExp>,
    removed: Vec<HolderExp>,
    conversions: Vec<(usize, u32)>,
    save: Vec<SaveExp>,
    store: Vec<StoreExp>,
    chain_higher: bool,
    chain_lowers: Vec<u32>,
}

fn get<'a>(obj: &'a BTreeMap<String, Json>, key: &str) -> Result<&'a Json, String> {
    obj.get(key).ok_or_else(|| format!("missing key {key}"))
}

fn as_int(value: &Json) -> Result<i128, String> {
    match value {
        Json::Int(n) => Ok(*n),
        other => Err(format!("expected int, got {other:?}")),
    }
}

fn as_bool(value: &Json) -> Result<bool, String> {
    match value {
        Json::Bool(b) => Ok(*b),
        other => Err(format!("expected bool, got {other:?}")),
    }
}

fn as_str(value: &Json) -> Result<String, String> {
    match value {
        Json::Str(s) => Ok(s.clone()),
        other => Err(format!("expected string, got {other:?}")),
    }
}

fn as_arr(value: &Json) -> Result<&Vec<Json>, String> {
    match value {
        Json::Arr(items) => Ok(items),
        other => Err(format!("expected array, got {other:?}")),
    }
}

fn as_obj(value: &Json) -> Result<&BTreeMap<String, Json>, String> {
    match value {
        Json::Obj(map) => Ok(map),
        other => Err(format!("expected object, got {other:?}")),
    }
}

fn parse_fx_slot(value: &Json) -> Result<Option<(u32, i32)>, String> {
    match value {
        Json::Null => Ok(None),
        Json::Obj(map) => {
            let aura = as_int(get(map, "aura")?)? as u32;
            let misc = as_int(get(map, "misc")?)? as i32;
            Ok(Some((aura, misc)))
        }
        other => Err(format!("expected fx slot, got {other:?}")),
    }
}

fn parse_holder(value: &Json) -> Result<HolderExp, String> {
    let map = as_obj(value)?;
    let fx_items = as_arr(get(map, "fx")?)?;
    if fx_items.len() != 3 {
        return Err(format!(
            "holder fx must have 3 slots, got {}",
            fx_items.len()
        ));
    }
    let mut fx = [None; 3];
    for (slot, item) in fx_items.iter().enumerate() {
        fx[slot] = parse_fx_slot(item)?;
    }
    Ok(HolderExp {
        spell: as_int(get(map, "spell")?)? as u32,
        caster: as_int(get(map, "caster")?)? as usize,
        slot: as_int(get(map, "slot")?)? as u8,
        pos: as_bool(get(map, "pos")?)?,
        can: as_bool(get(map, "can")?)?,
        stack: as_int(get(map, "stack")?)? as u32,
        dur: as_int(get(map, "dur")?)? as i32,
        max: as_int(get(map, "max")?)? as i32,
        fx,
    })
}

#[allow(clippy::too_many_lines)]
fn parse_step(value: &Json) -> Result<Step, String> {
    let top = as_obj(value)?;
    let id = as_int(get(top, "id")?)? as usize;
    let fun = as_str(get(top, "fn")?)?;
    if fun != "aura_stack_step" {
        return Err(format!("bad fn {fun}"));
    }
    let inj = as_obj(get(top, "in")?)?;
    let outj = as_obj(get(top, "lean")?)?;
    let mut spells = Vec::new();
    if let Ok(raw) = get(inj, "spells") {
        for item in as_arr(raw)? {
            let m = as_obj(item)?;
            let mut fx = Vec::new();
            for slot in as_arr(get(m, "fx")?)? {
                let e = as_obj(slot)?;
                fx.push(EffectRow {
                    effect: as_int(get(e, "effect")?)? as u32,
                    aura: as_int(get(e, "aura")?)? as u32,
                    bp: as_int(get(e, "bp")?)? as i32,
                    dice: as_int(get(e, "dice")?)? as u32,
                    ta: as_int(get(e, "ta")?)? as u32,
                    tb: as_int(get(e, "tb")?)? as u32,
                    trig: as_int(get(e, "trig")?)? as u32,
                });
            }
            spells.push(SpellRow {
                id: as_int(get(m, "id")?)? as u32,
                dispel: as_int(get(m, "dispel")?)? as u32,
                attr: as_int(get(m, "attr")?)? as u32,
                ex: as_int(get(m, "ex")?)? as u32,
                ex2: as_int(get(m, "ex2")?)? as u32,
                ex3: as_int(get(m, "ex3")?)? as u32,
                intr: as_int(get(m, "intr")?)? as u32,
                auraintr: as_int(get(m, "auraintr")?)? as u32,
                proc_charges: as_int(get(m, "proc")?)? as u32,
                base: as_int(get(m, "base")?)? as u32,
                stackamt: as_int(get(m, "stackamt")?)? as u32,
                fx,
                visual: as_int(get(m, "visual")?)? as u32,
                icon: as_int(get(m, "icon")?)? as u32,
                activeicon: as_int(get(m, "activeicon")?)? as u32,
                fam: as_int(get(m, "fam")?)? as u32,
                famflags: as_int(get(m, "famflags")?)? as u64,
                prev: as_int(get(m, "prev")?)? as u32,
                custom: as_int(get(m, "custom")?)? as u32,
                durms: as_int(get(m, "durms")?)? as i32,
            });
        }
    }
    let mut chains = Vec::new();
    if let Ok(raw) = get(inj, "chains") {
        for item in as_arr(raw)? {
            let m = as_obj(item)?;
            chains.push(ChainRow {
                spell: as_int(get(m, "spell")?)? as u32,
                first: as_int(get(m, "first")?)? as u32,
                rank: as_int(get(m, "rank")?)? as u32,
            });
        }
    }
    let mut groups = Vec::new();
    if let Ok(raw) = get(inj, "groups") {
        for item in as_arr(raw)? {
            let m = as_obj(item)?;
            let mut members = Vec::new();
            for member in as_arr(get(m, "members")?)? {
                members.push(as_int(member)? as i32);
            }
            groups.push(GroupRow {
                group: as_int(get(m, "group")?)? as u32,
                rule: as_int(get(m, "rule")?)? as u8,
                members,
            });
        }
    }
    let mut fx_in = Vec::new();
    for item in as_arr(get(inj, "fx")?)? {
        fx_in.push(parse_fx_slot(item)?);
    }
    let mut resisted = Vec::new();
    for item in as_arr(get(inj, "resisted")?)? {
        resisted.push(as_bool(item)?);
    }
    let mut holders = Vec::new();
    for item in as_arr(get(outj, "holders")?)? {
        holders.push(parse_holder(item)?);
    }
    let mut removed = Vec::new();
    for item in as_arr(get(outj, "removed")?)? {
        removed.push(parse_holder(item)?);
    }
    let mut conversions = Vec::new();
    for item in as_arr(get(outj, "conversions")?)? {
        let m = as_obj(item)?;
        conversions.push((
            as_int(get(m, "caster")?)? as usize,
            as_int(get(m, "spell")?)? as u32,
        ));
    }
    let mut save = Vec::new();
    for item in as_arr(get(outj, "save")?)? {
        let m = as_obj(item)?;
        save.push(SaveExp {
            caster: as_int(get(m, "caster")?)? as usize,
            spell: as_int(get(m, "spell")?)? as u32,
            stack: as_int(get(m, "stack")?)? as i32,
            mask: as_int(get(m, "mask")?)? as u8,
            dur: as_int(get(m, "dur")?)? as i32,
            max: as_int(get(m, "max")?)? as i32,
        });
    }
    let mut store = Vec::new();
    for item in as_arr(get(outj, "store")?)? {
        let m = as_obj(item)?;
        store.push(StoreExp {
            caster: as_int(get(m, "caster")?)? as usize,
            key: as_int(get(m, "key")?)? as u32,
            expiry: as_int(get(m, "expiry")?)? as u32,
            item: as_int(get(m, "item")?)? as u32,
            perm: as_bool(get(m, "perm")?)?,
            cat: as_int(get(m, "cat")?)? as u32,
            spell: as_int(get(m, "spell")?)? as u32,
        });
    }
    let chain = as_obj(get(outj, "chain")?)?;
    let mut lowers = Vec::new();
    for item in as_arr(get(chain, "lowers")?)? {
        lowers.push(as_int(item)? as u32);
    }
    Ok(Step {
        id,
        trace: as_str(get(inj, "trace")?)?,
        idx: as_int(get(inj, "step")?)? as usize,
        victim: as_int(get(inj, "victim")?)? as usize,
        action: as_str(get(inj, "action")?)?,
        caster: as_int(get(inj, "caster")?)? as usize,
        spell: as_int(get(inj, "spell")?)? as u32,
        dur: as_int(get(inj, "dur")?)? as i32,
        maxdur: as_int(get(inj, "maxdur")?)? as i32,
        supp: as_bool(get(inj, "supp")?)?,
        slot: as_int(get(inj, "slot")?)? as u8,
        pos: as_bool(get(inj, "pos")?)?,
        can: as_bool(get(inj, "can")?)?,
        stack: as_int(get(inj, "stack")?)? as u32,
        fx: fx_in,
        index: as_int(get(inj, "index")?)? as usize,
        mode: as_str(get(inj, "mode")?)?,
        misc: as_int(get(inj, "misc")?)? as i32,
        count: as_int(get(inj, "count")?)? as u32,
        friendly: as_bool(get(inj, "friendly")?)?,
        resisted,
        flags: as_int(get(inj, "flags")?)? as u32,
        except: as_int(get(inj, "except")?)? as u32,
        kind: as_int(get(inj, "kind")?)? as u32,
        diff: as_int(get(inj, "diff")?)? as u32,
        now: as_int(get(inj, "now")?)? as u32,
        moddur: as_int(get(inj, "moddur")?)? as i32,
        modop: as_int(get(inj, "modop")?)? as u32,
        modamt: as_int(get(inj, "modamt")?)? as i32,
        modflat: as_bool(get(inj, "modflat")?)?,
        spells,
        chains,
        groups,
        verdict: as_str(get(outj, "verdict")?)?,
        landed: as_bool(get(outj, "landed")?)?,
        holders,
        removed,
        conversions,
        save,
        store,
        chain_higher: as_bool(get(chain, "higher")?)?,
        chain_lowers: lowers,
    })
}

// ---------------------------------------------------------------------------
// Fixture: ids mirror `AuraStackGen` exactly (cross-checked by `sync`).
// ---------------------------------------------------------------------------

const B1: u32 = 9301;
const B2: u32 = 9302;
const B3: u32 = 9303;
const D1: u32 = 9310;
const D2: u32 = 9311;
const H1: u32 = 9320;
const H2: u32 = 9321;
const H3: u32 = 9322;
const SN_W: u32 = 9330;
const SN_S: u32 = 9331;
const SN_E1: u32 = 9332;
const SN_E2: u32 = 9333;
const CSN_LO: u32 = 9334;
const CSN_NEW: u32 = 9335;
const SEAL1: u32 = 9340;
const SEAL2: u32 = 9341;
const BL1: u32 = 9350;
const BL2: u32 = 9351;
const BLH: u32 = 9352;
const CU_LO: u32 = 9354;
const CU_HI: u32 = 9355;
const CH1: u32 = 9360;
const SP1: u32 = 9361;
const AS1: u32 = 9362;
const EN1: u32 = 9363;
const EN2: u32 = 9364;
const TR1: u32 = 9370;
const TR2: u32 = 9371;
const PA_HI: u32 = 9380;
const PA_LO: u32 = 9382;
const PA_DND: u32 = 9383;
const PA_DOT: u32 = 9384;
const FOOD: u32 = 9390;
const DRINK: u32 = 9391;
const FD: u32 = 9392;
const WELLFED: u32 = 9393;
const EL1: u32 = 9394;
const EL2: u32 = 9395;
const DI1: u32 = 9396;
const ST1: u32 = 9397;
const ST2: u32 = 9398;
const CU1: u32 = 9399;
const ASP1: u32 = 9400;
const SH1: u32 = 9401;
const JU1: u32 = 9402;
const AURA1: u32 = 9403;
const TRK1: u32 = 9404;
const TRK2: u32 = 9405;
const WA1: u32 = 9406;
const WA2: u32 = 9407;
const MA1: u32 = 9408;
const MA2: u32 = 9409;
const ES1: u32 = 9410;
const ES2: u32 = 9411;
const PO1: u32 = 9412;
const PO2: u32 = 9413;
const NH_W: u32 = 9414;
const NH_S: u32 = 9415;
const SEAL_NB: u32 = 9416;
const DIS_ALL: u32 = 9420;
const DIS_MAGIC: u32 = 9421;
const DIS_POI: u32 = 9422;
const DIS_7: u32 = 9423;
const DIS_31: u32 = 9424;
const DIS_30: u32 = 9425;
const DSP32: u32 = 9426;
const RMOD: u32 = 9430;
const DMOD: u32 = 9431;
const SUPP: u32 = 9432;
const WF2: u32 = 9433;
const CE_SPELL: u32 = 9440;
const CE_CAT: u32 = 9441;
const IF1: u32 = 9442;
const IF2: u32 = 9443;
const IF_NONE: u32 = 9444;
const SIGHT: u32 = 9445;
const TG1: u32 = 9446;
const AA1: u32 = 9447;
// JEF-535 arm1 (re-targeted): unchained Normal-spec IsNoStack tail pair.
const NS1: u32 = 9448;
const NS2: u32 = 9449;
// JEF-535 arm2: unchained generic-family (predicate-false)
// pairs for the spell-group arms. GP1/GP2 share a
// POWERFULL_CHAIN group (GP2 stronger); EX1/EX2 share an
// EXCLUSIVE group; NT2 triggers NT1 and they share a
// POWERFULL_CHAIN group (strip isolation: the in-loop scan
// skips trigger-linked pairs, the post-loop strip does not).
const GP1: u32 = 9450;
const GP2: u32 = 9451;
const EX1: u32 = 9452;
const EX2: u32 = 9453;
const NT1: u32 = 9454;
const NT2: u32 = 9455;
const GROUP_GP: u32 = 9001;
const GROUP_EX: u32 = 9002;
const GROUP_NT: u32 = 9003;
// Synthetic HoT rank group (JEF-408 GAT-21): the live-DB
// rank pairing for H1/H2 is unverified (standing residual),
// so the fixture stands in with the 535 group shape.
const GROUP_H: u32 = 9004;
const CHCAST: u32 = 9460;
const POS_BASE: u32 = 9470;
const POS_X: u32 = 9502;
const NEG_BASE: u32 = 9510;
const NEG_X: u32 = 9526;
// NOTE: unknown spell id 9999 appears only in golden inputs (never
// installed); no fixture constant needed.

const ATTR_PASSIVE: u32 = 0x40;
const ATTR_DND: u32 = 0x80;
const ATTR_COOLDOWN_ON_EVENT: u32 = 0x0200_0000;
const ATTR_EX_CHANNELED: u32 = 0x0000_0004;
const ATTR_EX_NO_AUTOCAST_AI: u32 = 0x0002_0000;
const ATTR_EX2_RETAIN_ITEM_CAST: u32 = 0x8000_0000;
const ATTR_EX3_DOT_STACKING: u32 = 0x0000_0080;
const CUSTOM_SEPARATE_PER_CASTER: u32 = 0x1000;
const CUSTOM_ALLOW_STACK: u32 = 0x1;
const AURA_INTR_STANDING_CANCELS: u32 = 0x0004_0000;
const FAMILY_WARRIOR: u32 = 4;
const FAMILY_WARLOCK: u32 = 5;
const FAMILY_HUNTER: u32 = 9;
const FAMILY_PALADIN: u32 = 10;
const FAMILY_SHAMAN: u32 = 11;
const FAMILY_MAGE: u32 = 3;
// DBCEnums.h: family 2 is unused: no `spell_specific` arm and no C++
// IsNoStack family-switch arm key on it, so the NS pair below reaches
// the shape tail with no other arm engaged.
const FAMILY_UNUSED: u32 = 2;

fn aura_slot(aura: u32, bp: i32, target: u32) -> SpellEffectData {
    SpellEffectData {
        effect: effect::APPLY_AURA,
        apply_aura_name: aura,
        base_points: bp,
        implicit_target_a: target,
        ..Default::default()
    }
}

fn base_entry(id: u32, dur_idx: u32) -> SpellEntry {
    SpellEntry {
        id,
        dispel: 1,
        duration_index: dur_idx,
        ..Default::default()
    }
}

/// Duration-index assignment (mirrors the golden `durms`).
fn dur_idx(durms: i32) -> u32 {
    match durms {
        0 => 0,
        1000 => 1,
        2000 => 2,
        3000 => 3,
        30000 => 4,
        60000 => 5,
        other => panic!("no duration row for {other}"),
    }
}

fn buff_entry(id: u32, bp: i32, durms: i32) -> SpellEntry {
    let mut entry = base_entry(id, dur_idx(durms));
    entry.effects[0] = aura_slot(aura_type::MOD_STAT, bp, target::UNIT_CASTER);
    entry
}

fn dot_entry(id: u32, aura: u32, bp: i32, durms: i32) -> SpellEntry {
    let mut entry = base_entry(id, dur_idx(durms));
    entry.effects[0] = aura_slot(aura, bp, target::UNIT_ENEMY);
    entry
}

#[allow(clippy::too_many_lines)]
fn fixture_spells() -> Vec<SpellEntry> {
    let mut spells = Vec::new();
    let mut push = |entry: SpellEntry| spells.push(entry);

    push(buff_entry(B1, 10, 1000));
    push(buff_entry(B2, 20, 1000));
    let mut b3 = buff_entry(B3, 10, 1000);
    b3.proc_charges = 3;
    b3.stack_amount = 5;
    push(b3);
    let mut d1 = dot_entry(D1, aura_type::PERIODIC_DAMAGE, 10, 3000);
    d1.spell_family_flags = 0x1;
    push(d1);
    push(dot_entry(D2, aura_type::PERIODIC_DAMAGE, 20, 3000));
    let mut h1 = buff_entry(H1, 10, 3000);
    h1.effects[0].apply_aura_name = aura_type::PERIODIC_HEAL;
    push(h1);
    let mut h2 = buff_entry(H2, 20, 3000);
    h2.effects[0].apply_aura_name = aura_type::PERIODIC_HEAL;
    push(h2);
    let mut h3 = buff_entry(H3, 15, 3000);
    h3.effects[0].apply_aura_name = aura_type::PERIODIC_HEAL;
    push(h3);
    let mut sn_w = dot_entry(SN_W, aura_type::MOD_DECREASE_SPEED, -30, 1000);
    sn_w.dispel = 4;
    // Family mask plumbing for the dispel-resist pin (RMOD match);
    // generic classification ignores family flags.
    sn_w.spell_family_flags = 0x1;
    push(sn_w);
    let mut sn_s = dot_entry(SN_S, aura_type::MOD_DECREASE_SPEED, -50, 1000);
    sn_s.dispel = 4;
    push(sn_s);
    push(dot_entry(SN_E1, aura_type::MOD_DECREASE_SPEED, -30, 1000));
    push(dot_entry(SN_E2, aura_type::MOD_DECREASE_SPEED, -30, 2000));
    let mut csn_lo = buff_entry(CSN_LO, -30, 1000);
    csn_lo.effects[0].apply_aura_name = aura_type::MOD_DECREASE_SPEED;
    push(csn_lo);
    let mut csn_new = buff_entry(CSN_NEW, -10, 1000);
    csn_new.effects[0].apply_aura_name = aura_type::MOD_DECREASE_SPEED;
    push(csn_new);
    for id in [SEAL1, SEAL2] {
        let mut seal = buff_entry(id, 0, 30000);
        seal.effects[0].apply_aura_name = aura_type::DUMMY;
        seal.spell_family_name = FAMILY_PALADIN;
        seal.spell_family_flags = 0x200;
        push(seal);
    }
    for (id, bp) in [(BL1, 10), (BL2, 10), (BLH, 20)] {
        let mut blessing = buff_entry(id, bp, 60000);
        blessing.spell_family_name = FAMILY_PALADIN;
        blessing.spell_family_flags = 0x1000_0100;
        push(blessing);
    }
    let mut cu_lo = dot_entry(CU_LO, aura_type::PERIODIC_DAMAGE, 10, 3000);
    cu_lo.spell_family_name = FAMILY_WARLOCK;
    cu_lo.dispel = 2;
    push(cu_lo);
    let mut cu_hi = dot_entry(CU_HI, aura_type::PERIODIC_DAMAGE, 20, 3000);
    cu_hi.spell_family_name = FAMILY_WARLOCK;
    cu_hi.dispel = 2;
    push(cu_hi);
    let mut ch1 = dot_entry(CH1, aura_type::PERIODIC_DAMAGE, 10, 3000);
    ch1.attributes_ex = ATTR_EX_CHANNELED;
    push(ch1);
    let mut sp1 = buff_entry(SP1, 10, 60000);
    sp1.custom = CUSTOM_SEPARATE_PER_CASTER;
    push(sp1);
    let mut allow_stack = buff_entry(AS1, 10, 60000);
    allow_stack.custom = CUSTOM_ALLOW_STACK;
    push(allow_stack);
    push(dot_entry(EN1, aura_type::PERIODIC_ENERGIZE, 10, 3000));
    let mut en2 = dot_entry(EN2, aura_type::PERIODIC_ENERGIZE, 10, 3000);
    en2.attributes_ex3 = ATTR_EX3_DOT_STACKING;
    push(en2);
    let mut tr1 = buff_entry(TR1, 10, 60000);
    tr1.effects[0].trigger_spell = TR2;
    push(tr1);
    push(buff_entry(TR2, 10, 60000));
    let mut pa_lo = buff_entry(PA_LO, 10, 60000);
    pa_lo.attributes = ATTR_PASSIVE;
    push(pa_lo);
    let mut pa_hi = buff_entry(PA_HI, 20, 60000);
    pa_hi.attributes = ATTR_PASSIVE;
    push(pa_hi);
    let mut pa_dnd = buff_entry(PA_DND, 10, 60000);
    pa_dnd.attributes = ATTR_DND;
    push(pa_dnd);
    let mut pa_dot = dot_entry(PA_DOT, aura_type::PERIODIC_DAMAGE, 10, 3000);
    pa_dot.attributes = ATTR_PASSIVE;
    push(pa_dot);
    let mut food = buff_entry(FOOD, 0, 60000);
    food.effects[0].apply_aura_name = aura_type::MOD_REGEN;
    food.aura_interrupt_flags = AURA_INTR_STANDING_CANCELS;
    push(food);
    let mut drink = buff_entry(DRINK, 0, 60000);
    drink.effects[0].apply_aura_name = aura_type::MOD_POWER_REGEN;
    drink.aura_interrupt_flags = AURA_INTR_STANDING_CANCELS;
    push(drink);
    let mut fd = base_entry(FD, dur_idx(60000));
    fd.effects[0] = aura_slot(aura_type::MOD_REGEN, 0, target::UNIT_CASTER);
    fd.effects[1] = aura_slot(aura_type::MOD_POWER_REGEN, 0, target::UNIT_CASTER);
    fd.aura_interrupt_flags = AURA_INTR_STANDING_CANCELS;
    push(fd);
    let mut wellfed = buff_entry(WELLFED, 10, 60000);
    wellfed.attributes_ex2 = ATTR_EX2_RETAIN_ITEM_CAST;
    push(wellfed);
    let mut wf2 = buff_entry(WF2, 10, 60000);
    wf2.attributes_ex2 = ATTR_EX2_RETAIN_ITEM_CAST;
    push(wf2);
    push(buff_entry(EL1, 10, 60000));
    push(buff_entry(EL2, 10, 60000));
    push(dot_entry(DI1, 86, 10, 3000));
    for id in [ST1, ST2] {
        let mut sting = dot_entry(id, aura_type::MOD_STAT, 10, 30000);
        sting.spell_family_name = FAMILY_HUNTER;
        sting.dispel = 4;
        push(sting);
    }
    let mut cu1 = dot_entry(CU1, aura_type::MOD_STAT, 10, 30000);
    cu1.spell_family_name = FAMILY_WARLOCK;
    cu1.dispel = 2;
    push(cu1);
    let mut asp1 = buff_entry(ASP1, 10, 60000);
    asp1.spell_family_name = FAMILY_HUNTER;
    asp1.active_icon_id = 122;
    push(asp1);
    let mut sh1 = buff_entry(SH1, 10, 60000);
    sh1.spell_family_name = FAMILY_WARRIOR;
    sh1.spell_family_flags = 0x80_0001_0000;
    push(sh1);
    let mut ju1 = buff_entry(JU1, 10, 60000);
    ju1.spell_family_name = FAMILY_PALADIN;
    ju1.spell_family_flags = 0x2018_0400;
    ju1.base_level = 1;
    push(ju1);
    let mut aura1 = base_entry(AURA1, dur_idx(60000));
    aura1.effects[0] = SpellEffectData {
        effect: effect::APPLY_AREA_AURA_PARTY,
        apply_aura_name: aura_type::DUMMY,
        implicit_target_a: target::UNIT_CASTER,
        ..Default::default()
    };
    aura1.spell_family_name = FAMILY_PALADIN;
    push(aura1);
    let mut aa1 = base_entry(AA1, dur_idx(60000));
    aa1.effects[0] = SpellEffectData {
        effect: effect::APPLY_AREA_AURA_PARTY,
        apply_aura_name: aura_type::MOD_STAT,
        implicit_target_a: target::UNIT_CASTER,
        ..Default::default()
    };
    aa1.spell_family_name = FAMILY_PALADIN;
    push(aa1);
    // JEF-535 arm1 (re-targeted): same nonzero family, identical
    // per-index (effect, item, misc, aura) shapes, same positivity,
    // Normal spec, unchained. The IsNoStack shape tail
    // (`SpellMgr.cpp:1209-1240`) returns TRUE for this pair and no
    // earlier Rust arm engages (the per-caster-spec exclusion keeps
    // Blessing/Sting-style pairs out, mirroring C++ `Unit.cpp:3769`).
    for id in [NS1, NS2] {
        let mut nstack = buff_entry(id, 10, 60000);
        nstack.spell_family_name = FAMILY_UNUSED;
        push(nstack);
    }
    // JEF-535 arm2 group pairs: generic family (the
    // `IsNoStack` tail bails at `:1209`, so the pairs
    // coexist pre-fix and only the group arms move them),
    // unchained (no rank interplay), Normal spec.
    push(buff_entry(GP1, 10, 60000));
    push(buff_entry(GP2, 20, 60000));
    push(buff_entry(EX1, 10, 60000));
    push(buff_entry(EX2, 25, 60000));
    push(buff_entry(NT1, 10, 60000));
    let mut nt2 = buff_entry(NT2, 20, 60000);
    nt2.effects[0].trigger_spell = NT1;
    push(nt2);
    for id in [TRK1, TRK2] {
        let mut tracker = buff_entry(id, 0, 60000);
        tracker.effects[0].apply_aura_name = 44;
        tracker.spell_family_name = 1;
        tracker.attributes_ex = ATTR_EX_NO_AUTOCAST_AI;
        push(tracker);
    }
    for id in [WA1, WA2] {
        let mut armor = buff_entry(id, 10, 60000);
        armor.spell_family_name = 1;
        armor.spell_visual = 130;
        armor.spell_icon_id = 89;
        push(armor);
    }
    for id in [MA1, MA2] {
        let mut armor = buff_entry(id, 10, 60000);
        armor.spell_family_name = FAMILY_MAGE;
        armor.spell_family_flags = 0x1200_0000;
        push(armor);
    }
    for id in [ES1, ES2] {
        let mut shield = buff_entry(id, 10, 60000);
        shield.spell_family_name = FAMILY_SHAMAN;
        shield.spell_family_flags = 0x400;
        push(shield);
    }
    for id in [PO1, PO2] {
        let mut poly = buff_entry(id, 0, 60000);
        poly.effects[0].apply_aura_name = aura_type::MOD_CONFUSE;
        poly.spell_family_name = FAMILY_MAGE;
        poly.prevention_type = 1;
        push(poly);
    }
    push(dot_entry(NH_W, aura_type::MOD_MELEE_HASTE, -10, 30000));
    push(dot_entry(NH_S, aura_type::MOD_MELEE_HASTE, -20, 30000));
    let mut seal_nb = base_entry(SEAL_NB, dur_idx(30000));
    seal_nb.effects[0] = SpellEffectData {
        effect: effect::HEAL,
        implicit_target_a: target::UNIT_CASTER,
        ..Default::default()
    };
    seal_nb.spell_family_name = FAMILY_PALADIN;
    seal_nb.spell_family_flags = 0x200;
    push(seal_nb);
    // Dispel spells: misc/count pinned per dispel step (count via
    // the `bp` override, so `base_points` stays 0 here).
    for (id, misc) in [
        (DIS_ALL, -1),
        (DIS_MAGIC, 1),
        (DIS_POI, 4),
        (DIS_7, 7),
        (DIS_31, 31),
        (DIS_30, 30),
    ] {
        let mut dispel = base_entry(id, dur_idx(0));
        dispel.effects[0] = SpellEffectData {
            effect: effect::DISPEL,
            misc_value: misc,
            // Non-caster mode: `apply_effects` retargets
            // caster-mode effects to the caster, which would
            // dispel the wrong unit's holders.
            implicit_target_a: target::UNIT_ENEMY,
            ..Default::default()
        };
        push(dispel);
    }
    let mut dsp32 = buff_entry(DSP32, 10, 60000);
    dsp32.dispel = 33;
    push(dsp32);
    let mut rmod = base_entry(RMOD, dur_idx(0));
    rmod.effects[0] = aura_slot(aura_type::MOD_STAT, 0, target::UNIT_CASTER);
    rmod.effects[0].item_type = 0x1;
    rmod.spell_family_flags = 0x1;
    push(rmod);
    let mut dmod = base_entry(DMOD, dur_idx(0));
    dmod.effects[0] = aura_slot(aura_type::MOD_STAT, 0, target::UNIT_CASTER);
    dmod.effects[0].item_type = 0x1;
    dmod.spell_family_name = 8;
    dmod.spell_family_flags = 0x1;
    push(dmod);
    let mut supp = buff_entry(SUPP, 10, 1000);
    supp.spell_family_name = 8;
    supp.spell_family_flags = 0x1;
    push(supp);
    let mut ce_spell = buff_entry(CE_SPELL, 10, 60000);
    ce_spell.attributes = ATTR_COOLDOWN_ON_EVENT;
    ce_spell.recovery_time = 6000;
    push(ce_spell);
    let mut ce_cat = buff_entry(CE_CAT, 10, 60000);
    ce_cat.attributes = ATTR_COOLDOWN_ON_EVENT;
    ce_cat.category = 38;
    ce_cat.category_recovery_time = 10000;
    push(ce_cat);
    let mut if1 = buff_entry(IF1, 10, 60000);
    if1.aura_interrupt_flags = 0x4;
    push(if1);
    let mut if2 = buff_entry(IF2, 10, 60000);
    if2.aura_interrupt_flags = 0x4;
    push(if2);
    push(buff_entry(IF_NONE, 10, 60000));
    let mut sight = buff_entry(SIGHT, 0, 60000);
    sight.effects[0].apply_aura_name = 6;
    push(sight);
    let mut chcast = dot_entry(CHCAST, aura_type::PERIODIC_DAMAGE, 10, 3000);
    chcast.attributes_ex = ATTR_EX_CHANNELED;
    chcast.channel_interrupt_flags = 0xFFFF;
    push(chcast);
    push(dot_entry(TG1, aura_type::PERIODIC_TRIGGER_SPELL, 10, 3000));
    for k in 0..32 {
        push(buff_entry(POS_BASE + k, 10, 60000));
    }
    push(buff_entry(POS_X, 10, 60000));
    for k in 0..16 {
        let mut neg = base_entry(NEG_BASE + k, dur_idx(60000));
        neg.effects[0] = aura_slot(aura_type::MOD_STAT, 10, target::UNIT_ENEMY);
        push(neg);
    }
    let mut neg_x = base_entry(NEG_X, dur_idx(60000));
    neg_x.effects[0] = aura_slot(aura_type::MOD_STAT, 10, target::UNIT_ENEMY);
    push(neg_x);
    spells
}

fn fixture_chains() -> Vec<(u32, SpellChainNode)> {
    let mut chains = Vec::new();
    let mut row = |spell: u32, first: u32, rank: u32| {
        chains.push((
            spell,
            SpellChainNode {
                prev: 0,
                first,
                rank,
                req: 0,
            },
        ));
    };
    row(B1, B1, 1);
    row(B2, B1, 2);
    row(D1, D1, 1);
    row(D2, D1, 2);
    row(H1, H1, 1);
    row(H2, H1, 2);
    row(BL1, BL1, 1);
    row(BLH, BL1, 2);
    row(PA_LO, PA_LO, 1);
    row(PA_HI, PA_LO, 2);
    row(CSN_LO, CSN_LO, 1);
    row(CSN_NEW, CSN_LO, 2);
    row(PA_DOT, PA_LO, 1);
    row(CU_LO, CU_LO, 1);
    row(CU_HI, CU_LO, 2);
    chains
}

// ---------------------------------------------------------------------------
// Stores, units, harness.
// ---------------------------------------------------------------------------

const CREATURE_ENTRY: u32 = 9100;

fn trace_stores() -> WorldStores {
    let mut stores = WorldStores::empty();
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(vec![CreatureInfo {
        entry: CREATURE_ENTRY,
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
    for (idx, dur) in [
        (1u32, 1000i32),
        (2, 2000),
        (3, 3000),
        (4, 30000),
        (5, 60000),
    ] {
        stores.spells.tables.durations.insert(
            idx,
            DurationEntry {
                duration: dur,
                duration_per_level: 0,
                max_duration: dur,
            },
        );
    }
    for entry in fixture_spells() {
        stores.spells.spells.insert(entry.id, entry);
    }
    for (spell, node) in fixture_chains() {
        stores.spells.spell_chains.insert(spell, node);
    }
    // Fixture ids are small by construction; the `u32 -> i32`
    // member encoding mirrors the C++ `int32` column.
    #[allow(clippy::cast_possible_wrap)]
    stores.spells.install_spell_groups(
        &[
            (GROUP_GP, GP1 as i32),
            (GROUP_GP, GP2 as i32),
            (GROUP_EX, EX1 as i32),
            (GROUP_EX, EX2 as i32),
            (GROUP_NT, NT1 as i32),
            (GROUP_NT, NT2 as i32),
            (GROUP_H, H1 as i32),
            (GROUP_H, H2 as i32),
        ],
        &[
            (GROUP_GP, u32::from(group_stack_rule::POWERFULL_CHAIN)),
            (GROUP_EX, u32::from(group_stack_rule::EXCLUSIVE)),
            (GROUP_NT, u32::from(group_stack_rule::POWERFULL_CHAIN)),
            (GROUP_H, u32::from(group_stack_rule::POWERFULL_CHAIN)),
        ],
    );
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

#[allow(clippy::too_many_lines)]
fn test_load(guid: u32) -> CharacterLoad {
    CharacterLoad {
        row: CharacterRow {
            guid,
            account: 42,
            name: format!("Au{guid}"),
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
    /// Unit index: 0 = victim player, 1 = creature, 2 = caster B,
    /// 3 = caster C, 4 = dead player victim (U-AUR-2).
    guids: Vec<ObjectGuid>,
}

/// Fresh map per trace: all players co-located (distance 0).
fn setup() -> Fixture {
    let infos = test_infos();
    let stores = Arc::new(trace_stores());
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(7),
    );
    let respawns = mangos_world_data::spawn_support::RespawnTimes::default();
    map.add_player(materialize(7, &infos), &respawns, 0, 0);
    map.add_player(materialize(8, &infos), &respawns, 0, 0);
    map.add_player(materialize(9, &infos), &respawns, 0, 0);
    map.add_player(materialize(10, &infos), &respawns, 0, 0);
    let p0 = materialize(7, &infos).unit.guid();
    let p1 = materialize(8, &infos).unit.guid();
    let p2 = materialize(9, &infos).unit.guid();
    let pdead = materialize(10, &infos).unit.guid();
    assert!(p0.is_player() && p1.is_player() && p2.is_player() && pdead.is_player());
    let base = map.unit_position(p0).expect("victim positioned");
    for guid in [p1, p2, pdead] {
        map.teleport_unit_within_map(
            guid,
            mangos_movement::movement_info::Position::new(base.x, base.y, base.z, 0.0),
        );
    }
    // U-AUR-2: unit 4 is the dead victim (probe_486's
    // JustDied shape); nothing resurrects it mid-trace.
    map.player_mut(pdead).expect("dead victim").unit.death_state = DeathState::JustDied;
    assert!(!map.unit_is_alive(pdead), "fixture victim 4 must be dead");
    let creature = map
        .summon_creature(CREATURE_ENTRY, base, p0, 0, 0)
        .expect("summon creature");
    let _ = map.drain_events();
    Fixture {
        map,
        guids: vec![p0, creature, p1, p2, pdead],
    }
}

/// Failure collector: records every mismatch with trace/step
/// identity, then panics once with the full list.
struct Ctx {
    failures: Vec<String>,
    pins: BTreeMap<&'static str, Vec<String>>,
}

impl Ctx {
    fn new() -> Self {
        Self {
            failures: Vec::new(),
            pins: BTreeMap::new(),
        }
    }

    fn fail(&mut self, message: String) {
        self.failures.push(message);
    }

    fn pin(&mut self, name: &'static str, step: &Step) {
        let here = format!("{}:{} (id {})", step.trace, step.idx, step.id);
        self.pins.entry(name).or_default().push(here);
    }

    fn finish(self) {
        assert!(
            self.failures.is_empty(),
            "aura stacking DRT failures:\n{}",
            self.failures.join("\n")
        );
    }
}

/// Stacking projection of one live holder (the diff surface).
#[derive(Debug, Clone, PartialEq, Eq)]
struct HolderSeen {
    spell: u32,
    caster: usize,
    slot: u8,
    pos: bool,
    can: bool,
    stack: u32,
    dur: i32,
    max: i32,
    fx: [Option<(u32, i32)>; 3],
}

fn project_holder(
    ctx: &mut Ctx,
    fix: &Fixture,
    here: &str,
    holder: &AuraHolder,
) -> Option<HolderSeen> {
    let Some(caster) = fix.guids.iter().position(|g| *g == holder.caster) else {
        ctx.fail(format!(
            "{here}: holder of unknown caster {:?}",
            holder.caster
        ));
        return None;
    };
    let mut fx = [None; 3];
    for (slot, state) in holder.effects.iter().enumerate() {
        fx[slot] = state.as_ref().map(|s| (s.aura_type, s.misc_value));
    }
    Some(HolderSeen {
        spell: holder.spell_id,
        caster,
        slot: holder.slot,
        pos: holder.positive,
        can: holder.cancelable,
        stack: holder.stack,
        dur: holder.duration_ms,
        max: holder.max_duration_ms,
        fx,
    })
}

fn holders_of(fix: &Fixture, victim: ObjectGuid) -> Vec<AuraHolder> {
    fix.map
        .unit_base(victim)
        .map(|unit| unit.auras.clone())
        .unwrap_or_default()
}

fn check_holder_list(
    ctx: &mut Ctx,
    fix: &Fixture,
    step: &Step,
    seen: &[AuraHolder],
    expected: &[HolderExp],
    label: &str,
) {
    let here = format!("{}:{} (id {})", step.trace, step.idx, step.id);
    if seen.len() != expected.len() {
        ctx.fail(format!(
            "{here}: {label} count {} != golden {}",
            seen.len(),
            expected.len()
        ));
        return;
    }
    for (pos, (live, exp)) in seen.iter().zip(expected.iter()).enumerate() {
        let Some(proj) = project_holder(ctx, fix, &format!("{here}:{label}[{pos}]"), live) else {
            continue;
        };
        let want = HolderSeen {
            spell: exp.spell,
            caster: exp.caster,
            slot: exp.slot,
            pos: exp.pos,
            can: exp.can,
            stack: exp.stack,
            dur: exp.dur,
            max: exp.max,
            fx: exp.fx,
        };
        if proj != want {
            ctx.fail(format!(
                "{here}: {label}[{pos}] mismatch:\n  seen {proj:?}\n  want {want:?}"
            ));
        }
    }
}

fn check_store(ctx: &mut Ctx, fix: &Fixture, step: &Step) {
    let here = format!("{}:{} (id {})", step.trace, step.idx, step.id);
    let mut seen = Vec::new();
    let mut leaked = false;
    for ((guid, key), entry) in &fix.map.cooldowns {
        let Some(caster) = fix.guids.iter().position(|g| g == guid) else {
            ctx.fail(format!(
                "{here}: cooldown entry leaked to unknown guid {guid:?}"
            ));
            leaked = true;
            continue;
        };
        seen.push(StoreExp {
            caster,
            key: *key,
            expiry: entry.expiry_ms,
            item: entry.item_id,
            perm: entry.permanent,
            cat: entry.category,
            spell: entry.spell_id,
        });
    }
    if leaked {
        return;
    }
    let mut want: Vec<StoreExp> = step.store.clone();
    seen.sort_by_key(|e| (e.caster, e.key));
    want.sort_by_key(|e| (e.caster, e.key));
    if seen.len() != want.len() {
        ctx.fail(format!(
            "{here}: cooldown store count {} != golden {} (seen {seen:?}, want {want:?})",
            seen.len(),
            want.len()
        ));
        return;
    }
    for (pos, (got, exp)) in seen.iter().zip(want.iter()).enumerate() {
        if got.caster != exp.caster
            || got.key != exp.key
            || got.expiry != exp.expiry
            || got.item != exp.item
            || got.perm != exp.perm
            || got.cat != exp.cat
            || got.spell != exp.spell
        {
            ctx.fail(format!(
                "{here}: cooldown store[{pos}] mismatch: seen {got:?}, want {exp:?}"
            ));
        }
    }
}

#[allow(clippy::too_many_lines)]
fn check_sync(ctx: &mut Ctx, fix: &Fixture, step: &Step) {
    let here = format!("{}:{} (id {})", step.trace, step.idx, step.id);
    let stores = &fix.map.stores;
    for row in &step.spells {
        let Some(entry) = stores.spells.get(row.id) else {
            ctx.fail(format!("{here}: spell {} missing from fixture", row.id));
            continue;
        };
        let mut field = |name: &str, seen: u64, want: u64| {
            if seen != want {
                ctx.fail(format!(
                    "{here}: spell {} field {name}: fixture {seen} != golden {want}",
                    row.id
                ));
            }
        };
        field("dispel", u64::from(entry.dispel), u64::from(row.dispel));
        field("attr", u64::from(entry.attributes), u64::from(row.attr));
        field("ex", u64::from(entry.attributes_ex), u64::from(row.ex));
        field("ex2", u64::from(entry.attributes_ex2), u64::from(row.ex2));
        field("ex3", u64::from(entry.attributes_ex3), u64::from(row.ex3));
        field(
            "intr",
            u64::from(entry.interrupt_flags),
            u64::from(row.intr),
        );
        field(
            "auraintr",
            u64::from(entry.aura_interrupt_flags),
            u64::from(row.auraintr),
        );
        field(
            "proc",
            u64::from(entry.proc_charges),
            u64::from(row.proc_charges),
        );
        field("base", u64::from(entry.base_level), u64::from(row.base));
        field(
            "stackamt",
            u64::from(entry.stack_amount),
            u64::from(row.stackamt),
        );
        field(
            "visual",
            u64::from(entry.spell_visual),
            u64::from(row.visual),
        );
        field("icon", u64::from(entry.spell_icon_id), u64::from(row.icon));
        field(
            "activeicon",
            u64::from(entry.active_icon_id),
            u64::from(row.activeicon),
        );
        field(
            "fam",
            u64::from(entry.spell_family_name),
            u64::from(row.fam),
        );
        field("famflags", entry.spell_family_flags, row.famflags);
        field(
            "prev",
            u64::from(entry.prevention_type),
            u64::from(row.prev),
        );
        field("custom", u64::from(entry.custom), u64::from(row.custom));
        for (slot, fx) in row.fx.iter().enumerate() {
            let eff = &entry.effects[slot];
            field(
                &format!("fx{slot}.effect"),
                u64::from(eff.effect),
                u64::from(fx.effect),
            );
            field(
                &format!("fx{slot}.aura"),
                u64::from(eff.apply_aura_name),
                u64::from(fx.aura),
            );
            field(
                &format!("fx{slot}.bp"),
                eff.base_points as u64,
                fx.bp as u64,
            );
            field(
                &format!("fx{slot}.dice"),
                u64::from(eff.base_dice),
                u64::from(fx.dice),
            );
            field(
                &format!("fx{slot}.ta"),
                u64::from(eff.implicit_target_a),
                u64::from(fx.ta),
            );
            field(
                &format!("fx{slot}.tb"),
                u64::from(eff.implicit_target_b),
                u64::from(fx.tb),
            );
            field(
                &format!("fx{slot}.trig"),
                u64::from(eff.trigger_spell),
                u64::from(fx.trig),
            );
        }
        // Trailing slots are the zero slot on both sides.
        for (slot, eff) in entry.effects.iter().enumerate().skip(row.fx.len()) {
            if *eff != SpellEffectData::default() {
                ctx.fail(format!(
                    "{here}: spell {} trailing slot {slot} is not the zero slot",
                    row.id
                ));
            }
        }
        let durms = entry.duration_ms(&stores.spells.tables);
        if durms != row.durms {
            ctx.fail(format!(
                "{here}: spell {} duration_ms {durms} != golden {}",
                row.id, row.durms
            ));
        }
        // U-AUR-2 seam: the Lean dead-target predicate
        // omits the Targets-mask arm, so every fixture
        // spell must carry a zero mask (the full Rust
        // predicate is entry-unit-tested).
        if entry.targets != 0 {
            ctx.fail(format!(
                "{here}: spell {} targets mask {} != 0 (Lean seam)",
                row.id, entry.targets
            ));
        }
    }
    // Chain table: exact equality both directions.
    let mut want_chains = BTreeSet::new();
    for chain in &step.chains {
        want_chains.insert((chain.spell, chain.first, chain.rank));
        match stores.spells.spell_chains.get(&chain.spell) {
            Some(node) if node.first == chain.first && node.rank == chain.rank => {}
            other => ctx.fail(format!(
                "{here}: chain row {:?} != fixture {other:?}",
                (chain.spell, chain.first, chain.rank)
            )),
        }
    }
    for (spell, node) in &stores.spells.spell_chains {
        if !want_chains.contains(&(*spell, node.first, node.rank)) {
            ctx.fail(format!(
                "{here}: fixture has extra chain row for spell {spell}"
            ));
        }
    }
    let mut want_groups = BTreeSet::new();
    for group in &step.groups {
        want_groups.insert(group.group);
        match stores.spells.spell_group_members.get(&group.group) {
            Some(members) if *members == group.members => {}
            other => ctx.fail(format!(
                "{here}: group {} members {:?} != fixture {other:?}",
                group.group, group.members
            )),
        }
        match stores.spells.spell_group_stack.get(&group.group) {
            Some(rule) if *rule == group.rule => {}
            other => ctx.fail(format!(
                "{here}: group {} rule {} != fixture {other:?}",
                group.group, group.rule
            )),
        }
    }
    for group in stores.spells.spell_group_members.keys() {
        if !want_groups.contains(group) {
            ctx.fail(format!("{here}: fixture has extra spell group {group}"));
        }
    }
}

/// The apply-pipeline duration head, recomputed through the real
/// DBC read plus the real spellmod scan (mirrors
/// `apply_spell_aura`'s own decision; any divergence there fails
/// the verdict inference below just as loudly).
fn computed_duration(fix: &mut Fixture, caster: ObjectGuid, entry: &SpellEntry) -> Option<i32> {
    let raw = entry.calculate_duration_ms(&fix.map.stores.spells.tables);
    match raw {
        0 => Some(-1),
        raw if raw < 0 => Some(raw),
        _ => {
            // Small fixture durations are exactly representable;
            // the modded cast mirrors the apply path.
            #[allow(clippy::cast_possible_wrap, clippy::cast_precision_loss)]
            let modded =
                fix.map
                    .apply_spell_mod(caster, entry, spellmod::DURATION, raw as f32, true, None)
                    as i32;
            if modded <= 0 { None } else { Some(modded) }
        }
    }
}

fn has_buildable_effect(entry: &SpellEntry) -> bool {
    entry.effects.iter().any(|eff| {
        matches!(
            eff.effect,
            x if x == effect::APPLY_AURA
                || x == effect::APPLY_AREA_AURA_PARTY
                || x == effect::PERSISTENT_AREA_AURA
        ) && eff.apply_aura_name != 0
    })
}

fn push_fabricated(ctx: &mut Ctx, fix: &mut Fixture, step: &Step, victim: ObjectGuid) {
    let here = format!("{}:{} (id {})", step.trace, step.idx, step.id);
    if step.caster > 3 {
        ctx.fail(format!("{here}: caster index {} out of range", step.caster));
        return;
    }
    if step.fx.len() != 3 {
        ctx.fail(format!(
            "{here}: fab fx must have 3 slots, got {}",
            step.fx.len()
        ));
        return;
    }
    let caster = fix.guids[step.caster];
    let level = fix.map.unit_level(caster);
    let mut holder = AuraHolder::new(step.spell, caster, level, step.dur, step.pos, step.can);
    holder.max_duration_ms = step.maxdur;
    holder.slot = step.slot;
    holder.stack = step.stack;
    for (slot, fx) in step.fx.iter().enumerate() {
        holder.effects[slot] = fx.map(|(aura, misc)| AuraEffectState {
            aura_type: aura,
            amount: 0,
            base_points: 0,
            period_ms: 0,
            periodic_timer: 0,
            periodic_ticks: 0,
            misc_value: misc,
            mod_charges: 0,
        });
    }
    let Some(unit) = fix.map.unit_base_mut(victim) else {
        ctx.fail(format!("{here}: victim missing"));
        return;
    };
    // A fabricated holder occupies its slot like a landed one:
    // the post-limit slot scan reads update-values (C++
    // `_AddSpellAuraHolder`, `SpellAuras.cpp:6607-6631`), so a
    // fab that skips this write leaves its slot allocatable.
    Map::write_aura_slot(&mut *unit, &holder, false);
    unit.auras.push(holder);
}

/// Multiset difference of holder pairs: pre minus post (in pre
/// order), used to reconstruct removals through the `()`-returning
/// apply path and to verify golden `removed` lists.
fn removed_pairs(pre: &[AuraHolder], post: &[AuraHolder]) -> Vec<(u32, ObjectGuid)> {
    let mut pool: Vec<(u32, ObjectGuid)> = post.iter().map(|h| (h.spell_id, h.caster)).collect();
    let mut removed = Vec::new();
    for holder in pre {
        let pair = (holder.spell_id, holder.caster);
        if let Some(pos) = pool.iter().position(|p| *p == pair) {
            pool.remove(pos);
        } else {
            removed.push(pair);
        }
    }
    removed
}

/// Verdict inference for `apply` steps. `apply_spell_aura` returns
/// `()`, so the verdict is derived from (a) the computed duration,
/// (b) before/after holder lists, (c) the real `chain_rank_compare`,
/// and (d) the entry's buildable-effect shape. The golden reason is
/// trusted ONLY for which scan-level arm fired, on
/// single-candidate fixtures whose exact post-holder match plus a
/// chain-compare-false cross-check pins the arm.
#[allow(clippy::too_many_lines)]
fn check_apply(ctx: &mut Ctx, fix: &mut Fixture, step: &Step, victim: ObjectGuid, via_cast: bool) {
    let here = format!("{}:{} (id {})", step.trace, step.idx, step.id);
    if step.caster > 3 {
        ctx.fail(format!("{here}: caster index {} out of range", step.caster));
        return;
    }
    let caster_guid = fix.guids[step.caster];
    let stores = Arc::clone(&fix.map.stores);
    let Some(entry) = stores.spells.get(step.spell).cloned() else {
        ctx.fail(format!("{here}: spell {} missing from fixture", step.spell));
        return;
    };
    // Extraction cross-checks: the computed duration must equal the
    // scripted one, and applied effects use misc 0 (Lean dummy).
    let dur_opt = computed_duration(fix, caster_guid, &entry);
    if dur_opt.is_none() != step.supp {
        ctx.fail(format!(
            "{here}: computed duration {dur_opt:?} disagrees with scripted supp={}",
            step.supp
        ));
        return;
    }
    if let Some(dur) = dur_opt {
        if dur != step.dur {
            ctx.fail(format!(
                "{here}: computed duration {dur} != scripted {}",
                step.dur
            ));
            return;
        }
    } else if step.moddur > 0 {
        ctx.fail(format!(
            "{here}: scripted modded duration {} must be <= 0",
            step.moddur
        ));
        return;
    }
    if !via_cast {
        for (slot, eff) in entry.effects.iter().enumerate() {
            let buildable = matches!(
                eff.effect,
                x if x == effect::APPLY_AURA
                    || x == effect::APPLY_AREA_AURA_PARTY
                    || x == effect::PERSISTENT_AREA_AURA
            ) && eff.apply_aura_name != 0;
            if buildable && eff.misc_value != 0 {
                ctx.fail(format!(
                    "{here}: applied effect slot {slot} has misc {} != 0",
                    eff.misc_value
                ));
                return;
            }
        }
    }
    let pre = holders_of(fix, victim);
    // IsNoStack Lean-(ii) seam: DMOD/SUPP is the only fixture pair
    // the Lean (effect,aura) tail reads differently from Rust (item
    // 0x1 vs 0), so the pair must never meet in one scan. The
    // closed-enumeration test covers the fixture table; this covers
    // the executed traces.
    let scanned = |id: u32| step.spell == id || pre.iter().any(|h| h.spell_id == id);
    if scanned(DMOD) && scanned(SUPP) {
        ctx.fail(format!(
            "{here}: DMOD+SUPP co-scanned (IsNoStack seam breach)"
        ));
        return;
    }
    let pair_held = pre
        .iter()
        .any(|h| h.spell_id == step.spell && h.caster == caster_guid);
    let (chain_higher, chain_lowers) = fix.map.chain_rank_compare(victim, &entry);
    if via_cast {
        // Instant channeled cast: executes synchronously and
        // leaves the channel open (slot stays, channeling set).
        let outcome = fix.map.cast_spell(
            caster_guid,
            step.spell,
            CastTarget::Unit(victim),
            CastOptions {
                skip_known: true,
                ..Default::default()
            },
        );
        if outcome != CastOutcome::Started {
            ctx.fail(format!("{here}: channel cast did not start: {outcome:?}"));
            return;
        }
        let channeling = fix
            .map
            .casts
            .get(&caster_guid)
            .is_some_and(|cast| cast.channeling);
        if !channeling {
            ctx.fail(format!("{here}: channel cast left no open channel"));
            return;
        }
    } else {
        fix.map.apply_spell_aura(
            caster_guid,
            &entry,
            victim,
            None,
            [None, None, None],
            false,
            false,
            [false; 3],
        );
    }
    let post = holders_of(fix, victim);
    // Landed: the new pair count grew by exactly one.
    let pre_count = pre
        .iter()
        .filter(|h| h.spell_id == step.spell && h.caster == caster_guid)
        .count();
    let post_count = post
        .iter()
        .filter(|h| h.spell_id == step.spell && h.caster == caster_guid)
        .count();
    let landed = post_count == pre_count + 1;
    if landed != step.landed {
        ctx.fail(format!(
            "{here}: inferred landed={landed} != golden {} (pre {pre_count}, post {post_count})",
            step.landed
        ));
    }
    // Refresh: pair held, count unchanged, duration restored.
    let refreshed = !landed
        && pair_held
        && post.len() == pre.len()
        && post.iter().any(|h| {
            h.spell_id == step.spell
                && h.caster == caster_guid
                && h.duration_ms == h.max_duration_ms
        });
    let removed = removed_pairs(&pre, &post);
    // Chain lowers are exactly the pre holders whose spell is a
    // reported lower; anything beyond them means the exclusivity
    // pairs ran (construct suppression, since nothing landed).
    let lower_spells: BTreeSet<u32> = chain_lowers.iter().copied().collect();
    let lower_pairs: Vec<(u32, ObjectGuid)> = pre
        .iter()
        .filter(|h| lower_spells.contains(&h.spell_id))
        .map(|h| (h.spell_id, h.caster))
        .collect();
    let golden = step.verdict.as_str();
    // U-AUR-2 liveness contract: victim 4 is the dead
    // player; every other apply victim is alive (death
    // steps are trace-terminal, so no apply ever lands
    // on a mid-trace corpse).
    let alive = fix.map.unit_is_alive(victim);
    if alive == (step.victim == 4) {
        ctx.fail(format!(
            "{here}: victim {} liveness {alive} breaks the dead-victim contract",
            step.victim
        ));
        return;
    }
    // The dead-victim backstop suppresses like a
    // missing duration: a full no-op before the gate.
    let backstopped = !(fix.map.unit_is_alive(victim)
        || entry.can_target_dead_target()
        || entry.is_death_persistent_spell());
    let verdict_ok = if dur_opt.is_none() || backstopped {
        golden == "suppressed" && !landed && !refreshed && removed.is_empty()
    } else if refreshed {
        golden == "refresh"
    } else if landed {
        golden == "fresh"
            && (removed.is_empty()
                // Limit eviction (EXC-AUR-23 closed): one holder
                // leaves while one lands, so the list length is
                // unchanged; the golden pins the exact pair below.
                || (removed.len() == 1 && post.len() == pre.len()))
            || golden == "displace" && !removed.is_empty()
    } else if pair_held {
        // A held pair with a computed duration always refreshes;
        // anything else here is impossible.
        ctx.fail(format!(
            "{here}: pair held but neither refreshed nor landed"
        ));
        false
    } else if chain_higher {
        golden == "block:buffRank" && removed == lower_pairs
    } else if removed == lower_pairs {
        // Scan block (golden names the arm; the chain-false
        // cross-check plus the exact holder diff pins it) or
        // construct suppression with no exclusivity removals.
        golden.starts_with("block:") && golden != "block:buffRank"
            || (golden == "fresh" || golden == "displace")
                && !step.landed
                && !has_buildable_effect(&entry)
    } else {
        // Exclusivity ran but nothing landed: unlanded displace.
        golden == "displace" && !step.landed && !has_buildable_effect(&entry)
    };
    if !verdict_ok {
        ctx.fail(format!(
            "{here}: observation disagrees with golden {golden} (landed={landed} refreshed={refreshed} removed={removed:?} chain higher={chain_higher} lowers={chain_lowers:?})"
        ));
    }
    // Suppression is a full no-op; blocks keep chain lowers only.
    if step.verdict == "suppressed" && (landed || refreshed || !removed.is_empty()) {
        ctx.fail(format!("{here}: suppressed step mutated holders"));
    }
    check_holder_list(ctx, fix, step, &post, &step.holders, "holders");
    // Golden `removed` must match the reconstructed pairs in order.
    let mut want_pairs = Vec::new();
    for exp in &step.removed {
        if exp.caster > 3 {
            ctx.fail(format!("{here}: removed caster index out of range"));
            return;
        }
        want_pairs.push((exp.spell, fix.guids[exp.caster]));
    }
    if removed != want_pairs {
        ctx.fail(format!(
            "{here}: reconstructed removed {removed:?} != golden {want_pairs:?}"
        ));
    }
    // New holders land with stack 1 (fresh lands at 1; the dose
    // only fires on reapply).
    if step.landed {
        let fresh = post.iter().find(|h| {
            h.spell_id == step.spell
                && h.caster == caster_guid
                && !pre
                    .iter()
                    .any(|p| p.spell_id == h.spell_id && p.caster == h.caster && p.slot == h.slot)
        });
        match fresh {
            Some(holder) if holder.stack == 1 => {}
            Some(holder) => ctx.fail(format!("{here}: fresh holder stack {} != 1", holder.stack)),
            None => ctx.fail(format!("{here}: landed but no fresh holder found")),
        }
    }
}

fn parse_mode(ctx: &mut Ctx, step: &Step) -> Option<AuraRemoveMode> {
    let here = format!("{}:{} (id {})", step.trace, step.idx, step.id);
    match step.mode.as_str() {
        "default" => Some(AuraRemoveMode::Default),
        "stack" => Some(AuraRemoveMode::Stack),
        "cancel" => Some(AuraRemoveMode::Cancel),
        "dispel" => Some(AuraRemoveMode::Dispel),
        "death" => Some(AuraRemoveMode::Death),
        "delete" => Some(AuraRemoveMode::Delete),
        "shield_break" => Some(AuraRemoveMode::ShieldBreak),
        "expire" => Some(AuraRemoveMode::Expire),
        "channel" => Some(AuraRemoveMode::Channel),
        "range" => Some(AuraRemoveMode::Range),
        "group" => Some(AuraRemoveMode::Group),
        other => {
            ctx.fail(format!("{here}: unknown remove mode {other}"));
            None
        }
    }
}

/// Diff one funnel step: survivors in order, removed pre-images in
/// funnel order, conversions in order, then the full store.
fn check_removal_outcome(
    ctx: &mut Ctx,
    fix: &Fixture,
    step: &Step,
    victim: ObjectGuid,
    pre: &[AuraHolder],
    removed_seen: &[AuraHolder],
) {
    let post = holders_of(fix, victim);
    check_holder_list(ctx, fix, step, &post, &step.holders, "holders");
    check_holder_list(ctx, fix, step, removed_seen, &step.removed, "removed");
    // Removed pre-images must come from the pre-step list.
    let mut pool: Vec<(u32, ObjectGuid, u8)> =
        pre.iter().map(|h| (h.spell_id, h.caster, h.slot)).collect();
    for holder in removed_seen {
        let key = (holder.spell_id, holder.caster, holder.slot);
        if let Some(pos) = pool.iter().position(|p| *p == key) {
            pool.remove(pos);
        } else {
            let here = format!("{}:{} (id {})", step.trace, step.idx, step.id);
            ctx.fail(format!("{here}: removed holder {key:?} was not held"));
        }
    }
    check_store(ctx, fix, step);
}

/// Conversions are observed through the cooldown store diff (the
/// golden `conversions` list is cross-checked against the store
/// transition instead of re-derived): every conversion pair must
/// name a removed holder, and the full store must match.
fn check_conversions(ctx: &mut Ctx, fix: &Fixture, step: &Step, removed_seen: &[AuraHolder]) {
    let here = format!("{}:{} (id {})", step.trace, step.idx, step.id);
    for (caster, spell) in &step.conversions {
        if *caster > 3 {
            ctx.fail(format!("{here}: conversion caster index out of range"));
            continue;
        }
        let guid = fix.guids[*caster];
        if !removed_seen
            .iter()
            .any(|h| h.spell_id == *spell && h.caster == guid)
        {
            ctx.fail(format!(
                "{here}: conversion ({caster}, {spell}) names no removed holder"
            ));
        }
        // The faded spell is cooldown-on-event in the store.
        let on_event = fix
            .map
            .stores
            .spells
            .get(*spell)
            .is_some_and(|entry| entry.attributes & ATTR_COOLDOWN_ON_EVENT != 0);
        if !on_event {
            ctx.fail(format!(
                "{here}: conversion spell {spell} lacks the on-event bit"
            ));
        }
    }
    // No conversion may name a SURVIVING holder (fades fire for
    // removals only).
    let victim = fix.guids[step.victim];
    let post = holders_of(fix, victim);
    for (caster, spell) in &step.conversions {
        if *caster > 3 {
            continue;
        }
        let guid = fix.guids[*caster];
        if post
            .iter()
            .any(|h| h.spell_id == *spell && h.caster == guid)
        {
            ctx.fail(format!(
                "{here}: conversion ({caster}, {spell}) names a surviving holder"
            ));
        }
    }
}

fn snapshot_at(fix: &Fixture, victim: ObjectGuid, index: usize) -> Option<AuraHolder> {
    holders_of(fix, victim).get(index).cloned()
}

fn check_remove_at(ctx: &mut Ctx, fix: &mut Fixture, step: &Step, victim: ObjectGuid) {
    let Some(mode) = parse_mode(ctx, step) else {
        return;
    };
    fix.map.now_ms = step.now;
    let pre = holders_of(fix, victim);
    let removed_seen = snapshot_at(fix, victim, step.index)
        .into_iter()
        .collect::<Vec<_>>();
    fix.map.remove_aura_at_mode(victim, step.index, mode);
    check_removal_outcome(ctx, fix, step, victim, &pre, &removed_seen);
    check_conversions(ctx, fix, step, &removed_seen);
}

fn check_remove_spell(ctx: &mut Ctx, fix: &mut Fixture, step: &Step, victim: ObjectGuid) {
    fix.map.now_ms = step.now;
    let pre = holders_of(fix, victim);
    let removed_seen: Vec<AuraHolder> = pre
        .iter()
        .filter(|h| h.spell_id == step.spell)
        .cloned()
        .collect();
    fix.map.remove_auras_due_to_spell(victim, step.spell);
    check_removal_outcome(ctx, fix, step, victim, &pre, &removed_seen);
    check_conversions(ctx, fix, step, &removed_seen);
}

fn check_remove_all(ctx: &mut Ctx, fix: &mut Fixture, step: &Step, victim: ObjectGuid) {
    fix.map.now_ms = step.now;
    let pre = holders_of(fix, victim);
    let mut removed_seen = pre.clone();
    removed_seen.reverse();
    fix.map.remove_all_auras(victim);
    check_removal_outcome(ctx, fix, step, victim, &pre, &removed_seen);
    check_conversions(ctx, fix, step, &removed_seen);
}

fn check_remove_pair_twin(ctx: &mut Ctx, fix: &mut Fixture, step: &Step, victim: ObjectGuid) {
    let here = format!("{}:{} (id {})", step.trace, step.idx, step.id);
    if step.caster > 3 {
        ctx.fail(format!("{here}: caster index {} out of range", step.caster));
        return;
    }
    fix.map.now_ms = step.now;
    let caster = fix.guids[step.caster];
    let pre = holders_of(fix, victim);
    // The cast.rs twin removes back-to-front via `rposition`.
    let mut removed_seen: Vec<AuraHolder> = pre
        .iter()
        .filter(|h| h.spell_id == step.spell && h.caster == caster)
        .cloned()
        .collect();
    removed_seen.reverse();
    fix.map
        .remove_auras_by_caster_spell(victim, step.spell, caster);
    check_removal_outcome(ctx, fix, step, victim, &pre, &removed_seen);
    check_conversions(ctx, fix, step, &removed_seen);
}

fn check_cancel(ctx: &mut Ctx, fix: &mut Fixture, step: &Step, victim: ObjectGuid) {
    fix.map.now_ms = step.now;
    let pre = holders_of(fix, victim);
    let removed_seen: Vec<AuraHolder> = pre
        .iter()
        .filter(|h| h.spell_id == step.spell && h.cancelable)
        .cloned()
        .collect();
    fix.map.cancel_aura(victim, step.spell);
    check_removal_outcome(ctx, fix, step, victim, &pre, &removed_seen);
    check_conversions(ctx, fix, step, &removed_seen);
}

#[allow(clippy::too_many_lines, clippy::float_cmp)]
fn check_dispel(ctx: &mut Ctx, fix: &mut Fixture, step: &Step, victim: ObjectGuid) {
    let here = format!("{}:{} (id {})", step.trace, step.idx, step.id);
    if step.caster > 3 {
        ctx.fail(format!("{here}: caster index {} out of range", step.caster));
        return;
    }
    let caster_guid = fix.guids[step.caster];
    let stores = Arc::clone(&fix.map.stores);
    let Some(entry) = stores.spells.get(step.spell).cloned() else {
        ctx.fail(format!("{here}: spell {} missing from fixture", step.spell));
        return;
    };
    // Extraction cross-checks: misc/count/friendly, plus the
    // zeroed die fields that make the `bp` count exact.
    let eff = &entry.effects[0];
    if eff.effect != effect::DISPEL {
        ctx.fail(format!("{here}: spell {} is not a dispel", step.spell));
        return;
    }
    if eff.misc_value != step.misc {
        ctx.fail(format!(
            "{here}: dispel misc {} != scripted {}",
            eff.misc_value, step.misc
        ));
        return;
    }
    if eff.base_dice != 0
        || eff.die_sides != 0
        || eff.dice_per_level != 0.0
        || eff.real_points_per_level != 0.0
        || eff.points_per_combo_point != 0.0
    {
        ctx.fail(format!("{here}: dispel die fields not zeroed"));
        return;
    }
    if entry.attributes & 0x0008_0000 != 0 {
        ctx.fail(format!("{here}: dispel spell scales with creature level"));
        return;
    }
    #[allow(clippy::cast_possible_wrap)]
    if step.count as i64 > i32::MAX as i64 {
        ctx.fail(format!("{here}: dispel count out of range"));
        return;
    }
    let hostile = Map::is_hostile_pair(caster_guid, victim);
    if hostile == step.friendly {
        ctx.fail(format!(
            "{here}: hostile={hostile} disagrees with scripted friendly={}",
            step.friendly
        ));
        return;
    }
    let pre = holders_of(fix, victim);
    if step.resisted.len() != pre.len() {
        ctx.fail(format!(
            "{here}: resisted list {} != holder count {}",
            step.resisted.len(),
            pre.len()
        ));
        return;
    }
    // Resist mechanism cross-check: scripted-resisted candidates
    // must compute chance 200, removed candidates chance 0. Only
    // candidates roll; non-candidates are never consulted.
    let mut want_removed_pairs = BTreeSet::new();
    for exp in &step.removed {
        want_removed_pairs.insert((exp.spell, exp.caster));
    }
    for (pos, holder) in pre.iter().enumerate() {
        let Some(caster_idx) = fix.guids.iter().position(|g| *g == holder.caster) else {
            continue;
        };
        let is_removed = want_removed_pairs.contains(&(holder.spell_id, caster_idx));
        if step.resisted[pos] || is_removed {
            let Some(held_entry) = stores.spells.get(holder.spell_id).cloned() else {
                ctx.fail(format!("{here}: held spell {} missing", holder.spell_id));
                return;
            };
            let chance = fix.map.apply_spell_mod(
                holder.caster,
                &held_entry,
                spellmod::RESIST_DISPEL_CHANCE,
                0.0,
                false,
                None,
            );
            let want = if step.resisted[pos] { 200.0 } else { 0.0 };
            // Exact by construction: flat sums of 0/200 over no
            // other modifiers (fn-level float_cmp allow).
            if chance != want {
                ctx.fail(format!(
                    "{here}: holder[{pos}] resist chance {chance} != scripted {want}"
                ));
                return;
            }
        }
    }
    fix.map.now_ms = step.now;
    let level = fix.map.unit_level(caster_guid);
    #[allow(clippy::cast_possible_wrap)]
    let bp = [Some(step.count as i32), None, None];
    let _ = fix.map.apply_effects(
        caster_guid,
        caster_guid,
        level,
        &entry,
        victim,
        None,
        None,
        None,
        None,
        bp,
        None,
        false,
        0,
        0,
        None,
        1.0,
    );
    let post = holders_of(fix, victim);
    check_holder_list(ctx, fix, step, &post, &step.holders, "holders");
    // Removed = pre minus post as a MULTISET in pre order; the
    // golden order is back-to-front, so compare sorted-by-position
    // reversed: reconstruct funnel order from pre positions.
    let removed_pairs_seen = removed_pairs(&pre, &post);
    let mut want_pairs = Vec::new();
    for exp in &step.removed {
        if exp.caster > 3 {
            ctx.fail(format!("{here}: removed caster index out of range"));
            return;
        }
        want_pairs.push((exp.spell, fix.guids[exp.caster]));
    }
    let mut want_sorted = want_pairs.clone();
    let mut seen_sorted = removed_pairs_seen.clone();
    want_sorted.sort();
    seen_sorted.sort();
    if seen_sorted != want_sorted {
        ctx.fail(format!(
            "{here}: dispel removed multiset {seen_sorted:?} != golden {want_sorted:?}"
        ));
    }
    // Funnel order: golden `removed` must be a subsequence of pre
    // in REVERSE pre order (back-to-front removal).
    let mut positions = Vec::new();
    for pair in &want_pairs {
        if let Some(pos) = pre.iter().position(|h| (h.spell_id, h.caster) == *pair) {
            positions.push(pos);
        } else {
            ctx.fail(format!("{here}: golden removed {pair:?} was not held"));
            return;
        }
    }
    let mut ordered = positions.clone();
    ordered.sort_unstable_by(|a, b| b.cmp(a));
    if positions != ordered {
        ctx.fail(format!("{here}: golden removed not in back-to-front order"));
    }
    // Full removed snapshots in funnel order.
    let mut removed_seen = Vec::new();
    for pair in &want_pairs {
        if let Some(holder) = pre.iter().find(|h| (h.spell_id, h.caster) == *pair) {
            removed_seen.push(holder.clone());
        }
    }
    check_holder_list(ctx, fix, step, &removed_seen, &step.removed, "removed");
    check_conversions(ctx, fix, step, &removed_seen);
    check_store(ctx, fix, step);
}

fn check_interrupt_strip(ctx: &mut Ctx, fix: &mut Fixture, step: &Step, victim: ObjectGuid) {
    fix.map.now_ms = step.now;
    let pre = holders_of(fix, victim);
    let mut removed_seen: Vec<AuraHolder> = pre
        .iter()
        .filter(|h| {
            h.spell_id != step.except
                && fix
                    .map
                    .stores
                    .spells
                    .get(h.spell_id)
                    .is_some_and(|entry| entry.aura_interrupt_flags & step.flags != 0)
        })
        .cloned()
        .collect();
    removed_seen.reverse();
    fix.map
        .remove_auras_with_interrupt_flags(victim, step.flags, step.except);
    check_removal_outcome(ctx, fix, step, victim, &pre, &removed_seen);
    check_conversions(ctx, fix, step, &removed_seen);
}

fn check_causing_aura(ctx: &mut Ctx, fix: &mut Fixture, step: &Step, victim: ObjectGuid) {
    fix.map.now_ms = step.now;
    let pre = holders_of(fix, victim);
    let mut removed_seen: Vec<AuraHolder> = pre
        .iter()
        .filter(|h| {
            h.effects
                .iter()
                .flatten()
                .any(|state| state.aura_type == step.kind)
        })
        .cloned()
        .collect();
    removed_seen.reverse();
    fix.map.remove_spells_causing_aura(victim, step.kind);
    check_removal_outcome(ctx, fix, step, victim, &pre, &removed_seen);
    check_conversions(ctx, fix, step, &removed_seen);
}

fn check_set_stack(ctx: &mut Ctx, fix: &mut Fixture, step: &Step, victim: ObjectGuid) {
    fix.map
        .set_aura_stack_amount(victim, step.spell, step.stack);
    let post = holders_of(fix, victim);
    check_holder_list(ctx, fix, step, &post, &step.holders, "holders");
    check_store(ctx, fix, step);
}

fn check_save(ctx: &mut Ctx, fix: &Fixture, step: &Step, victim: ObjectGuid) {
    let here = format!("{}:{} (id {})", step.trace, step.idx, step.id);
    let rows = fix.map.player_savable_auras(victim);
    if rows.len() != step.save.len() {
        ctx.fail(format!(
            "{here}: save row count {} != golden {}",
            rows.len(),
            step.save.len()
        ));
        return;
    }
    for (pos, (row, exp)) in rows.iter().zip(step.save.iter()).enumerate() {
        if exp.caster > 3 {
            ctx.fail(format!("{here}: save caster index out of range"));
            return;
        }
        let want_guid = fix.guids[exp.caster];
        if row.caster_guid != want_guid.raw() {
            ctx.fail(format!(
                "{here}: save[{pos}] caster {} != golden unit {}",
                row.caster_guid, exp.caster
            ));
        }
        if row.spell != exp.spell
            || row.stacks != exp.stack
            || row.effect_index_mask != exp.mask
            || row.duration != exp.dur
            || row.max_duration != exp.max
        {
            ctx.fail(format!(
                "{here}: save[{pos}] mismatch: seen (spell {} stack {} mask {} dur {} max {}) != golden {exp:?}",
                row.spell, row.stacks, row.effect_index_mask, row.duration, row.max_duration
            ));
        }
        // EXC-AUR-19: weapon-buff item links and charges never
        // persist (constant 0 on the save path).
        if row.item_guid != 0 || row.charges != 0 {
            ctx.fail(format!(
                "{here}: save[{pos}] item {} charges {} != 0",
                row.item_guid, row.charges
            ));
        }
    }
}

fn check_chain_cmp(ctx: &mut Ctx, fix: &mut Fixture, step: &Step, victim: ObjectGuid) {
    let here = format!("{}:{} (id {})", step.trace, step.idx, step.id);
    let stores = Arc::clone(&fix.map.stores);
    let Some(entry) = stores.spells.get(step.spell).cloned() else {
        ctx.fail(format!("{here}: spell {} missing from fixture", step.spell));
        return;
    };
    let (higher, lowers) = fix.map.chain_rank_compare(victim, &entry);
    if higher != step.chain_higher || lowers != step.chain_lowers {
        ctx.fail(format!(
            "{here}: chain compare ({higher}, {lowers:?}) != golden ({}, {:?})",
            step.chain_higher, step.chain_lowers
        ));
    }
}

fn check_seed_hold(ctx: &mut Ctx, fix: &mut Fixture, step: &Step) {
    let here = format!("{}:{} (id {})", step.trace, step.idx, step.id);
    if step.caster > 3 {
        ctx.fail(format!("{here}: caster index {} out of range", step.caster));
        return;
    }
    let caster = fix.guids[step.caster];
    let stores = Arc::clone(&fix.map.stores);
    let Some(entry) = stores.spells.get(step.spell).cloned() else {
        ctx.fail(format!("{here}: spell {} missing from fixture", step.spell));
        return;
    };
    // The seed twins the Lean `seedInfo` recovery fields; drift
    // fails here with the field named, not in the store diff.
    let (rec, catrec, cat) = match step.spell {
        CE_SPELL => (6000, 0, 0),
        CE_CAT => (0, 10000, 38),
        other => {
            ctx.fail(format!("{here}: seed_hold for non-seed spell {other}"));
            return;
        }
    };
    if entry.recovery_time != rec
        || entry.category_recovery_time != catrec
        || entry.category != cat
        || entry.attributes & ATTR_COOLDOWN_ON_EVENT == 0
    {
        ctx.fail(format!("{here}: seed entry recovery fields drifted"));
        return;
    }
    fix.map.now_ms = step.now;
    fix.map.add_cooldowns(caster, &entry, &mut Vec::new(), None);
    check_store(ctx, fix, step);
}

fn check_expire_tick(ctx: &mut Ctx, fix: &mut Fixture, step: &Step, victim: ObjectGuid) {
    let here = format!("{}:{} (id {})", step.trace, step.idx, step.id);
    let alive = fix.map.unit_base(victim).is_some_and(UnitBase::is_alive);
    if !alive {
        ctx.fail(format!("{here}: expire tick on a dead victim"));
        return;
    }
    fix.map.now_ms = step.now;
    let pre = holders_of(fix, victim);
    fix.map.update_auras(step.diff);
    let post = holders_of(fix, victim);
    check_holder_list(ctx, fix, step, &post, &step.holders, "holders");
    // Removed pre-images in funnel (back-to-front) order.
    let removed_pairs_seen = removed_pairs(&pre, &post);
    let mut want_pairs = Vec::new();
    for exp in &step.removed {
        if exp.caster > 3 {
            ctx.fail(format!("{here}: removed caster index out of range"));
            return;
        }
        want_pairs.push((exp.spell, fix.guids[exp.caster]));
    }
    let mut want_sorted = want_pairs.clone();
    let mut seen_sorted = removed_pairs_seen.clone();
    want_sorted.sort();
    seen_sorted.sort();
    if seen_sorted != want_sorted {
        ctx.fail(format!(
            "{here}: expire removed multiset {seen_sorted:?} != golden {want_sorted:?}"
        ));
    }
    check_conversions(
        ctx,
        fix,
        step,
        &want_pairs
            .iter()
            .filter_map(|pair| {
                pre.iter()
                    .find(|h| (h.spell_id, h.caster) == *pair)
                    .cloned()
            })
            .collect::<Vec<_>>(),
    );
    check_store(ctx, fix, step);
}

fn check_death(ctx: &mut Ctx, fix: &mut Fixture, step: &Step, victim: ObjectGuid) {
    let here = format!("{}:{} (id {})", step.trace, step.idx, step.id);
    let alive = fix.map.unit_base(victim).is_some_and(UnitBase::is_alive);
    if !alive {
        ctx.fail(format!("{here}: death step on a dead victim"));
        return;
    }
    fix.map.now_ms = step.now;
    let pre = holders_of(fix, victim);
    let mut removed_seen = pre.clone();
    removed_seen.reverse();
    fix.map.kill_unit(victim, None);
    check_removal_outcome(ctx, fix, step, victim, &pre, &removed_seen);
    check_conversions(ctx, fix, step, &removed_seen);
}

fn check_mod_on(ctx: &mut Ctx, fix: &mut Fixture, step: &Step) {
    let here = format!("{}:{} (id {})", step.trace, step.idx, step.id);
    if step.caster > 3 {
        ctx.fail(format!("{here}: caster index {} out of range", step.caster));
        return;
    }
    let caster = fix.guids[step.caster];
    if !caster.is_player() {
        ctx.fail(format!("{here}: mod holders only scan on players"));
        return;
    }
    let stores = Arc::clone(&fix.map.stores);
    let Some(source) = stores.spells.get(step.spell).cloned() else {
        ctx.fail(format!("{here}: mod source {} missing", step.spell));
        return;
    };
    if source.effects[0].item_type == 0 {
        ctx.fail(format!(
            "{here}: mod source {} has no family mask",
            step.spell
        ));
        return;
    }
    let level = fix.map.unit_level(caster);
    let mut holder = AuraHolder::new(step.spell, caster, level, -1, true, false);
    let aura = if step.modflat {
        aura_type::ADD_FLAT_MODIFIER
    } else {
        aura_type::ADD_PCT_MODIFIER
    };
    let misc = i32::try_from(step.modop).unwrap_or(0);
    holder.effects[0] = Some(AuraEffectState {
        aura_type: aura,
        amount: step.modamt,
        base_points: step.modamt,
        period_ms: 0,
        periodic_timer: 0,
        periodic_ticks: 0,
        misc_value: misc,
        mod_charges: 0,
    });
    let Some(unit) = fix.map.unit_base_mut(caster) else {
        ctx.fail(format!("{here}: caster unit missing"));
        return;
    };
    unit.auras.push(holder);
}

/// `spellmod::DURATION` as the holder misc value (small const fits).
#[allow(clippy::cast_possible_wrap)]
fn duration_op() -> i32 {
    spellmod::DURATION as i32
}

fn check_mod_off(ctx: &mut Ctx, fix: &mut Fixture, step: &Step) {
    let here = format!("{}:{} (id {})", step.trace, step.idx, step.id);
    if step.caster > 3 {
        ctx.fail(format!("{here}: caster index {} out of range", step.caster));
        return;
    }
    let caster = fix.guids[step.caster];
    let Some(unit) = fix.map.unit_base_mut(caster) else {
        ctx.fail(format!("{here}: caster unit missing"));
        return;
    };
    unit.auras.retain(|holder| holder.spell_id != step.spell);
}

// ---------------------------------------------------------------------------
// Pins: every P-AUR resolution and every EXC-AUR divergence needs a
// non-empty hit list, or the test fails naming the gap.
// ---------------------------------------------------------------------------

// One explicit arm per pinned step (grep-able pin table); shared
// bodies are intentional, not mergeable (cross-trace OR patterns
// would pin wrong steps).
#[allow(clippy::too_many_lines, clippy::match_same_arms)]
fn record_pins(ctx: &mut Ctx, step: &Step) {
    let t = step.trace.as_str();
    let s = step.idx;
    let v = step.verdict.as_str();
    // Every apply verdict lands in the closed modeled set (absence
    // pins for EXC-AUR-11/12/16/18: no NoStack, group, reentrancy,
    // or exclusive-aura branch exists to produce anything else).
    if step.action == "apply" || step.action == "channel_cast" {
        for pin in ["EXC-AUR-11", "EXC-AUR-12", "EXC-AUR-16", "EXC-AUR-18"] {
            ctx.pin(pin, step);
        }
    }
    match (t, s) {
        ("apply-channeled", 2) => ctx.pin("P-AUR-1", step),
        ("apply-separate", 2) => ctx.pin("P-AUR-2", step),
        ("apply-separate", 4) => ctx.pin("EXC-AUR-3", step),
        ("apply-samespell-replace", 2) => {
            ctx.pin("P-AUR-3", step);
            ctx.pin("P-AUR-11", step);
        }
        ("apply-dot-coexist", 3) => {
            ctx.pin("P-AUR-3", step);
            ctx.pin("P-AUR-10", step);
        }
        ("apply-energize", 2) => ctx.pin("P-AUR-3", step),
        ("apply-energize", 4) => ctx.pin("P-AUR-3", step),
        ("apply-trigger-displace", 2) => ctx.pin("P-AUR-3", step),
        ("apply-area-displace", 2) => ctx.pin("P-AUR-3", step),
        ("apply-trigger", 2) => ctx.pin("P-AUR-4", step),
        ("apply-trigger", 3) => ctx.pin("P-AUR-4", step),
        ("apply-passive", 2) => ctx.pin("P-AUR-5", step),
        ("apply-passive", 4) => ctx.pin("P-AUR-5", step),
        ("apply-passive", 5) => ctx.pin("EXC-AUR-14", step),
        ("apply-seal", 2) => ctx.pin("P-AUR-6", step),
        ("apply-seal", 4) => ctx.pin("P-AUR-6", step),
        ("apply-snare", 2) => ctx.pin("P-AUR-6", step),
        ("apply-snare", 4) => ctx.pin("P-AUR-6", step),
        ("apply-snare-tiebreak", 2) => ctx.pin("P-AUR-6", step),
        ("apply-snare-tiebreak", 3) => ctx.pin("P-AUR-6", step),
        ("apply-blessing", 2) => {
            ctx.pin("P-AUR-6", step);
            ctx.pin("EXC-AUR-10", step);
        }
        ("apply-blessing", 3) => ctx.pin("EXC-AUR-8", step),
        ("apply-specranks", 5) => ctx.pin("P-AUR-7", step),
        ("apply-specranks", 6) => ctx.pin("P-AUR-7", step),
        ("apply-specranks", 7) => ctx.pin("P-AUR-7", step),
        ("apply-buffrank-block", 2) => ctx.pin("P-AUR-8", step),
        ("apply-buffrank-displace", 2) => ctx.pin("P-AUR-8", step),
        ("apply-strip-block", 3) => ctx.pin("P-AUR-8", step),
        ("chain-cmp", 2) => ctx.pin("P-AUR-8", step),
        ("chain-cmp", 4) => ctx.pin("P-AUR-8", step),
        ("apply-hot", 2) => ctx.pin("P-AUR-9", step),
        ("apply-hot", 3) => ctx.pin("P-AUR-9", step),
        ("apply-hot-samespell", 2) => ctx.pin("EXC-AUR-9", step),
        ("apply-single-target", 2) => ctx.pin("EXC-AUR-25", step),
        ("apply-single-target", 4) => ctx.pin("EXC-AUR-17", step),
        ("apply-dot-coexist", 2) => ctx.pin("P-AUR-10", step),
        ("remove-pair-twin", 4) => ctx.pin("P-AUR-11", step),
        ("remove-spell", 4) => ctx.pin("P-AUR-12", step),
        ("remove-all", 3) => ctx.pin("P-AUR-13", step),
        ("remove-modes", 3) => {
            ctx.pin("P-AUR-13", step);
            ctx.pin("EXC-AUR-20", step);
        }
        ("remove-modes", 5) => ctx.pin("P-AUR-13", step),
        ("remove-modes", 7) => ctx.pin("P-AUR-13", step),
        ("remove-modes", 10) => ctx.pin("P-AUR-13", step),
        ("expire-tick", 4) => ctx.pin("P-AUR-13", step),
        ("death", 3) => ctx.pin("P-AUR-13", step),
        ("cd9-default", 6) => ctx.pin("P-AUR-13", step),
        ("cd9-modes", 3) => ctx.pin("P-AUR-13", step),
        ("cd9-modes", 6) => ctx.pin("P-AUR-13", step),
        ("cd9-modes", 9) => ctx.pin("P-AUR-13", step),
        ("remove-cancel", 4) => ctx.pin("P-AUR-13", step),
        ("dispel-order", 3) => {
            ctx.pin("P-AUR-13", step);
            ctx.pin("EXC-AUR-21", step);
        }
        ("apply-slots-pos", 33) => {
            // EXC-AUR-23 closed: the 33rd buff evicts the
            // least-important holder (JEF-539).
            ctx.pin("P-AUR-14", step);
        }
        ("apply-slots-neg", 17) => ctx.pin("P-AUR-14", step),
        ("apply-slots-neg", 18) => ctx.pin("P-AUR-14", step),
        ("apply-classes", 2) => ctx.pin("P-AUR-15", step),
        ("apply-classes", 12) => ctx.pin("P-AUR-15", step),
        ("apply-classes", 18) => ctx.pin("P-AUR-15", step),
        ("save-rows", 10) => {
            ctx.pin("P-AUR-16", step);
            ctx.pin("EXC-AUR-19", step);
            ctx.pin("EXC-AUR-25", step);
        }
        // EXC-AUR-1 + EXC-AUR-2 stack half closed by the
        // dose fix (was pinned at `apply-refresh` s1/s3 +
        // `apply-refresh-fab` s2/s4): plain reapplies still
        // refresh in place with the stack riding, and the
        // fab-s4 both-shape reapply now doses 1->2 under
        // the refresh verdict.
        // EXC-AUR-5 closed by the JEF-532 refresh fix
        // (recompute through unapply/reapply): the odd
        // stack still rides on a non-stacking reapply.
        ("apply-refresh-fab", 4) => ctx.pin("dose-shape", step),
        ("apply-partial", 2) => {
            // EXC-AUR-4 closed: the effect-less held holder
            // coexists (JEF-576).
            ctx.pin("P-AUR-3", step);
        }
        ("apply-food", 5) => ctx.pin("EXC-AUR-6", step),
        ("apply-food", 8) => ctx.pin("EXC-AUR-13", step),
        ("apply-nonbuff-ranks", 2) => ctx.pin("EXC-AUR-7", step),
        ("apply-area-refresh", 3) => ctx.pin("EXC-AUR-15", step),
        ("remove-modes", 9) => ctx.pin("EXC-AUR-22", step),
        ("channel-funnel", 2) => ctx.pin("EXC-AUR-24", step),
        ("interrupt-strip", 4) => ctx.pin("EXC-AUR-26", step),
        ("interrupt-strip", 5) => ctx.pin("EXC-AUR-26", step),
        _ => {}
    }
    // Verdict-shape pins that hold wherever they appear.
    if v == "refresh" {
        ctx.pin("refresh-shape", step);
    }
    if v == "suppressed" {
        ctx.pin("suppressed-shape", step);
    }
    if v == "displace" {
        ctx.pin("displace-shape", step);
    }
    if v == "fresh" {
        ctx.pin("fresh-shape", step);
    }
    if v.starts_with("block:") {
        ctx.pin("block-shape", step);
    }
}

fn check_step(ctx: &mut Ctx, fix: &mut Fixture, step: &Step) {
    let here = format!("{}:{} (id {})", step.trace, step.idx, step.id);
    if step.victim > 1 && step.victim != 4 {
        ctx.fail(format!("{here}: victim index {} out of range", step.victim));
        return;
    }
    let victim = fix.guids[step.victim];
    match step.action.as_str() {
        "sync" => check_sync(ctx, fix, step),
        "apply" => check_apply(ctx, fix, step, victim, false),
        "channel_cast" => check_apply(ctx, fix, step, victim, true),
        "fab" => {
            push_fabricated(ctx, fix, step, victim);
            let post = holders_of(fix, victim);
            check_holder_list(ctx, fix, step, &post, &step.holders, "holders");
            check_store(ctx, fix, step);
        }
        "remove_at" => check_remove_at(ctx, fix, step, victim),
        "remove_spell" => check_remove_spell(ctx, fix, step, victim),
        "remove_all" => check_remove_all(ctx, fix, step, victim),
        "remove_pair_twin" => check_remove_pair_twin(ctx, fix, step, victim),
        "cancel" => check_cancel(ctx, fix, step, victim),
        "dispel" => check_dispel(ctx, fix, step, victim),
        "interrupt_strip" => check_interrupt_strip(ctx, fix, step, victim),
        "causing_aura" => check_causing_aura(ctx, fix, step, victim),
        "set_stack" => check_set_stack(ctx, fix, step, victim),
        "save" => {
            check_save(ctx, fix, step, victim);
            check_store(ctx, fix, step);
        }
        "chain_cmp" => {
            check_chain_cmp(ctx, fix, step, victim);
            check_store(ctx, fix, step);
        }
        "seed_hold" => check_seed_hold(ctx, fix, step),
        "expire_tick" => check_expire_tick(ctx, fix, step, victim),
        "death" => check_death(ctx, fix, step, victim),
        "mod_on" => {
            check_mod_on(ctx, fix, step);
            let post = holders_of(fix, victim);
            check_holder_list(ctx, fix, step, &post, &step.holders, "holders");
        }
        "mod_off" => {
            check_mod_off(ctx, fix, step);
            let post = holders_of(fix, victim);
            check_holder_list(ctx, fix, step, &post, &step.holders, "holders");
        }
        other => ctx.fail(format!("{here}: unknown action {other}")),
    }
    record_pins(ctx, step);
}

fn golden_path() -> PathBuf {
    if let Ok(path) = std::env::var("AZEROTH_GOLDENS") {
        return PathBuf::from(path);
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../lean/goldens/aura_stack.jsonl")
}

fn oracle_path() -> PathBuf {
    if let Ok(path) = std::env::var("AZEROTH_ORACLE_BIN") {
        return PathBuf::from(path);
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../lean/.lake/build/bin/oracle")
}

fn load_steps() -> Vec<Step> {
    let text = std::fs::read_to_string(golden_path()).expect("read aura_stack.jsonl");
    let lines = parse_lines(&text).expect("parse aura_stack.jsonl");
    lines
        .iter()
        .map(|line| parse_step(line).expect("step shape"))
        .collect()
}

const EXPECTED_STEPS: usize = 348;

#[test]
fn aura_stacking_trace_diff() {
    let steps = load_steps();
    assert_eq!(steps.len(), EXPECTED_STEPS, "golden step count drifted");
    let mut ctx = Ctx::new();
    let mut current_trace = String::new();
    let mut fix = setup();
    for step in &steps {
        if step.trace != current_trace {
            current_trace = step.trace.clone();
            fix = setup();
            if current_trace == "apply-suppressed" {
                // DURATION mod (-200%) on both casters for the
                // whole trace: every apply suppresses.
                for caster in [2usize, 3usize] {
                    let guid = fix.guids[caster];
                    let level = fix.map.unit_level(guid);
                    let mut holder = AuraHolder::new(DMOD, guid, level, -1, true, false);
                    holder.effects[0] = Some(AuraEffectState {
                        aura_type: aura_type::ADD_PCT_MODIFIER,
                        amount: -200,
                        base_points: -200,
                        period_ms: 0,
                        periodic_timer: 0,
                        periodic_ticks: 0,
                        misc_value: duration_op(),
                        mod_charges: 0,
                    });
                    fix.map
                        .unit_base_mut(guid)
                        .expect("caster unit")
                        .auras
                        .push(holder);
                }
            }
        }
        check_step(&mut ctx, &mut fix, step);
    }
    // Every pin must have fired at least once.
    for pin in [
        "P-AUR-1",
        "P-AUR-2",
        "P-AUR-3",
        "P-AUR-4",
        "P-AUR-5",
        "P-AUR-6",
        "P-AUR-7",
        "P-AUR-8",
        "P-AUR-9",
        "P-AUR-10",
        "P-AUR-11",
        "P-AUR-12",
        "P-AUR-13",
        "P-AUR-14",
        "P-AUR-15",
        "P-AUR-16",
        // EXC-AUR-1 closed by the dose fix (stacking reapplies dose).
        // EXC-AUR-2 closed (charges half by the JEF-532 fix, stack half by the dose fix).
        "EXC-AUR-3",
        // EXC-AUR-4 closed by the JEF-576 fix (area-family new-side presence).
        // EXC-AUR-5 closed by the JEF-532 refresh fix (recompute).
        "EXC-AUR-6",
        "EXC-AUR-7",
        "EXC-AUR-8",
        "EXC-AUR-9",
        "EXC-AUR-10",
        "EXC-AUR-11",
        "EXC-AUR-12",
        "EXC-AUR-13",
        "EXC-AUR-14",
        "EXC-AUR-15",
        "EXC-AUR-16",
        "EXC-AUR-17",
        "EXC-AUR-18",
        "EXC-AUR-19",
        "EXC-AUR-20",
        "EXC-AUR-21",
        "EXC-AUR-22",
        // EXC-AUR-23 closed by the JEF-539 fix (eviction).
        "EXC-AUR-24",
        "EXC-AUR-25",
        "EXC-AUR-26",
        // EXC-AUR-28 closed by the JEF-575 fix (trigger allow-set).
        "refresh-shape",
        "suppressed-shape",
        "displace-shape",
        "fresh-shape",
        "block-shape",
        "dose-shape",
    ] {
        let hits = ctx.pins.get(pin).map_or(0, Vec::len);
        if hits == 0 {
            ctx.fail(format!("pin {pin} never fired"));
        }
    }
    ctx.finish();
}

#[test]
fn aura_stacking_golden_byte_stable() {
    let bin = oracle_path();
    if !bin.exists() {
        assert!(
            std::env::var("AZEROTH_ORACLE_REQUIRED").as_deref() != Ok("1"),
            "oracle binary absent at {}",
            bin.display()
        );
        eprintln!("aura-stack oracle: binary absent, stability leg skipped");
        return;
    }
    let output = Command::new(&bin)
        .arg("aura-stack")
        .output()
        .expect("re-emit aura-stack goldens");
    assert!(output.status.success(), "oracle aura-stack failed");
    let checked_in = std::fs::read(golden_path()).expect("read checked-in golden");
    assert_eq!(
        output.stdout, checked_in,
        "aura_stack.jsonl is not byte-stable"
    );
}

// PARITY-PROBE JEF-463 (coordinator pre-fix red leg; fixer adopts/extends):
// fresh food (MOD_REGEN) must seed a 5000ms period like C++
// HandleModRegen (SpellAuras.cpp:4682-4683), not period 0 (which the
// regen.rs:316 guard skips, killing all fresh food regen).
#[test]
fn probe_463_fresh_food_period_seeded() {
    let Fixture { mut map, guids } = setup();
    let eater = guids[0];
    map.apply_aura_by_id(eater, FOOD, eater);
    let holders = map.aura_holders(eater);
    let food = holders
        .iter()
        .find(|h| h.spell_id == FOOD)
        .expect("food holder applied");
    let period = food.effects[0].expect("food effect").period_ms;
    assert_eq!(period, 5000, "fresh food must seed 5000ms period");
}

// JEF-463 end-to-end: fresh food (amount 100) feeds 40/tick through
// the real players-gate regen. Spirit is zeroed so the spirit arm
// contributes exactly 0 and the food term stands alone.
#[test]
fn fix_463_food_regen_end_to_end() {
    let Fixture { mut map, guids } = setup();
    let eater = guids[0];
    {
        let player = map.player_mut(eater).expect("eater present");
        assert!(!player.unit.is_in_combat(), "fixture must start OOC");
        player.unit.set_stat(STAT_SPIRIT, 0);
        let max = player.unit.max_health();
        assert!(max > 60, "fixture needs regen headroom");
        player.unit.set_health(max - 50);
        player.carry_health_regen = 0.0;
    }
    let base_hp = map.player(eater).expect("eater present").unit.health();
    map.update_players(2000);
    let naked_hp = map.player(eater).expect("eater present").unit.health();
    assert_eq!(naked_hp, base_hp, "zeroed spirit must regen nothing");
    let spell = map.stores.spells.get(FOOD).cloned().expect("food entry");
    map.apply_spell_aura(
        eater,
        &spell,
        eater,
        None,
        [Some(100), None, None],
        false,
        false,
        [false; 3],
    );
    let food = map
        .aura_holders(eater)
        .into_iter()
        .find(|h| h.spell_id == FOOD)
        .expect("food holder applied");
    assert_eq!(
        food.effects[0].expect("food effect").period_ms,
        5000,
        "fresh food must seed 5000ms period"
    );
    map.update_players(2000);
    let fed_hp = map.player(eater).expect("eater present").unit.health();
    assert_eq!(
        fed_hp - naked_hp,
        40,
        "fresh food amount 100 must feed 40/tick"
    );
}

// JEF-463 reload disposition: a pre-fix save carrying period 0 for
// MOD_REGEN re-applies the 5000 default at load, matching C++
// (`LoadAura` restores the saved period, then `HandleModRegen`
// defaults it via `ApplyAuraModifiers`).
#[test]
fn fix_463_reload_reapplies_food_default() {
    let Fixture { mut map, guids } = setup();
    let eater = guids[0];
    map.player_mut(eater)
        .expect("eater present")
        .deferred
        .auras
        .push(AuraRow {
            caster_guid: eater.raw(),
            item_guid: 0,
            spell: FOOD,
            stacks: 1,
            charges: 0,
            base_points: [100.0, 0.0, 0.0],
            periodic_time: [0, 0, 0],
            max_duration: 60000,
            duration: 60000,
            effect_index_mask: 1,
        });
    map.apply_saved_auras(eater);
    let food = map
        .aura_holders(eater)
        .into_iter()
        .find(|h| h.spell_id == FOOD)
        .expect("reloaded food holder");
    let effect = food.effects[0].expect("food effect");
    assert_eq!(effect.amount, 100, "reload restores the saved amount");
    assert_eq!(
        effect.period_ms, 5000,
        "reloaded food must re-apply the 5000ms default"
    );
}

// JEF-463 tick-side pin: live food is periodic (C++
// `HandleModRegen` sets `m_isPeriodic`), while a zero period or a
// non-listed type stays non-periodic.
#[test]
fn fix_463_mod_regen_is_periodic() {
    let live = AuraEffectState {
        aura_type: aura_type::MOD_REGEN,
        amount: 100,
        base_points: 100,
        period_ms: 5000,
        periodic_timer: 5000,
        periodic_ticks: 0,
        misc_value: 0,
        mod_charges: 0,
    };
    assert!(live.is_periodic(), "live food must be periodic");
    let zero = AuraEffectState {
        period_ms: 0,
        periodic_timer: 0,
        ..live
    };
    assert!(!zero.is_periodic(), "zero-period food stays non-periodic");
    let other = AuraEffectState {
        aura_type: aura_type::MOD_STAT,
        ..live
    };
    assert!(!other.is_periodic(), "non-listed types stay non-periodic");
}

// ===== Batch-7 runtime RED legs: JEF-532 aura refresh (coordinator-triaged,
// #[ignore]d for fixer adoption). Leg (a) SPLIT by parent ruling 5:
// the CHARGES half (`probe_532_refresh_charges_reseed`, adopted green
// by the arm-1 fix) pins the charged-only remove+re-add; the STACK half
// (`probe_532_refresh_stack_doses`, adopted green by the dose fix)
// pins the dose path. The split is oracle-shaped, not just
// organizational: C++ routes a both-shape reapply (B3) down the dose
// branch (`Unit.cpp:3361-3367`), where charges ride along untouched
// (`SetStackAmount` never writes `m_procCharges`), so reseeding is
// only asserted on the charged-only shape. =====

/// JEF-532 refresh (a/charges): recasting a charged-only spell from the
/// same caster reseeds spent charges. C++ refuses charged holders at
/// `CanBeRefreshedBy` (`SpellAuras.cpp:390`) and, with no
/// `StackAmount` for the dose branch, removes the held holder and
/// lands the reapply fresh (`Unit.cpp:3373-3375`) — the construct
/// seeds charges from the proto value through the charges spellmod
/// (`SpellAuras.cpp:6524` and `:6548`). The charged-only shape is a
/// local B3 clone with the stack shape zeroed (the apply path reads
/// shape from the passed entry; no new fixture row, so the golden
/// sync table is untouched). Adopted green by the arm-1 fix. RED
/// pre-fix: charges stay 0.
#[test]
fn probe_532_refresh_charges_reseed() {
    let mut fix = setup();
    let victim = fix.guids[0];
    let caster = fix.guids[2];
    let mut spell = fix.map.stores.spells.get(B3).cloned().expect("B3 fixture");
    spell.stack_amount = 0;
    assert_eq!(spell.stack_amount, 0, "precondition: charged-only shape");
    assert_eq!(spell.proc_charges, 3, "precondition: B3 charged");
    fix.map.apply_spell_aura(
        caster,
        &spell,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    {
        let holders = fix.map.aura_holders(victim);
        assert_eq!(holders.len(), 1, "precondition: one holder lands");
        assert_eq!(
            holders[0].stack, 1,
            "precondition: first apply seats stack 1"
        );
        assert_eq!(
            holders[0].proc_charges, 3,
            "precondition: first apply seeds charges"
        );
    }
    // Spend the charges (simulated state setup: the defect is recast
    // behavior, not the spend path).
    fix.map.unit_base_mut(victim).expect("victim base").auras[0].proc_charges = 0;
    fix.map.apply_spell_aura(
        caster,
        &spell,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    let holders = fix.map.aura_holders(victim);
    assert_eq!(holders.len(), 1, "reapply must not duplicate the holder");
    assert_eq!(
        holders[0].stack, 1,
        "charged-only reapply rebuilds at stack 1 (no dose shape)"
    );
    assert_eq!(
        holders[0].proc_charges, 3,
        "recast must reseed spent charges; RED pre-fix: stays 0"
    );
}

/// JEF-532 refresh (a/stack): reapplying a stacking spell from the same
/// caster doses the stack (C++ `ModStackAmount`, `Unit.cpp:3361-3367`).
/// B3 carries both shapes (`stack_amount` 5, `proc_charges` 3): the dose
/// caps at 5, rescales each effect to `new_stack x per-dose` from the
/// held base points, restores the clock from max, and leaves charges
/// untouched (`SetStackAmount` never writes `m_procCharges` — charges
/// ride the dose by oracle design, and reseeding stays pinned by the
/// charges leg above). Adopted green by the dose fix (EXC-AUR-1 +
/// EXC-AUR-2 stack half closed). RED pre-fix: stack stays 1.
// One scenario, three legs (dose + cap + charges-ride):
// splitting it would triple the B3 setup, not the coverage.
#[test]
#[allow(clippy::too_many_lines)]
fn probe_532_refresh_stack_doses() {
    let mut fix = setup();
    let victim = fix.guids[0];
    let caster = fix.guids[2];
    let spell = fix.map.stores.spells.get(B3).cloned().expect("B3 fixture");
    assert_eq!(spell.stack_amount, 5, "precondition: B3 stacks");
    assert_eq!(spell.proc_charges, 3, "precondition: B3 charged");
    fix.map.apply_spell_aura(
        caster,
        &spell,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    let per_dose = {
        let holders = fix.map.aura_holders(victim);
        assert_eq!(holders.len(), 1, "precondition: one holder lands");
        assert_eq!(
            holders[0].stack, 1,
            "precondition: first apply seats stack 1"
        );
        assert_eq!(
            holders[0].proc_charges, 3,
            "precondition: first apply seeds charges"
        );
        let amount = holders[0].effects[0].as_ref().expect("effect").amount;
        assert_eq!(amount, 10, "precondition: B3 per-dose 10 (bp 10, no mods)");
        amount
    };
    fix.map.apply_spell_aura(
        caster,
        &spell,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    {
        let holders = fix.map.aura_holders(victim);
        assert_eq!(holders.len(), 1, "reapply must not duplicate the holder");
        assert_eq!(
            holders[0].stack, 2,
            "reapply of a stacking spell must dose to 2; RED pre-fix: stays 1"
        );
        let eff = holders[0].effects[0].as_ref().expect("effect");
        assert_eq!(eff.amount, per_dose * 2, "dose must rescale to 2x per-dose");
        assert_eq!(
            eff.base_points, per_dose,
            "dose must not rewrite held base points"
        );
        assert_eq!(
            holders[0].proc_charges, 3,
            "charges ride the dose untouched"
        );
        assert_eq!(
            holders[0].duration_ms, holders[0].max_duration_ms,
            "dose restores the clock from max"
        );
    }
    // Drive to cap: each reapply doses one more stack and rescales.
    for (stack, mult) in [(3u32, 3i32), (4, 4), (5, 5)] {
        fix.map.apply_spell_aura(
            caster,
            &spell,
            victim,
            None,
            [None, None, None],
            false,
            false,
            [false; 3],
        );
        let holders = fix.map.aura_holders(victim);
        assert_eq!(holders[0].stack, stack, "reapply must dose to {stack}");
        assert_eq!(
            holders[0].effects[0].as_ref().expect("effect").amount,
            per_dose * mult,
            "dose to {stack} must rescale to {stack}x per-dose"
        );
    }
    // Spend the clock and a charge (simulated state setup); the
    // at-cap dose restores the clock but touches neither stack
    // nor charges.
    fix.map.unit_base_mut(victim).expect("victim base").auras[0].duration_ms = 1;
    fix.map.unit_base_mut(victim).expect("victim base").auras[0].proc_charges = 1;
    fix.map.apply_spell_aura(
        caster,
        &spell,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    let holders = fix.map.aura_holders(victim);
    assert_eq!(
        holders.len(),
        1,
        "at-cap reapply must not duplicate the holder"
    );
    assert_eq!(holders[0].stack, 5, "at-cap dose must hold the stack at 5");
    assert_eq!(
        holders[0].effects[0].as_ref().expect("effect").amount,
        per_dose * 5,
        "at-cap dose must leave amounts untouched"
    );
    assert_eq!(
        holders[0].duration_ms, holders[0].max_duration_ms,
        "at-cap dose must still restore the clock"
    );
    assert_eq!(
        holders[0].proc_charges, 1,
        "at-cap dose must leave spent charges alone"
    );
}

/// JEF-532 refresh (c): reapplying under a changed duration mod or changed
/// base points takes the fresh max duration and fresh amounts (the
/// triage-refuted `JEF-498-keeps-amounts` comment claims otherwise).
/// SUPP (family 8) with a fabricated +50% DURATION mod from DMOD.
/// RED pre-fix: max stays 1000 and amounts stay 10. Adopted
/// green by the arm-3 fix (refresh recompute through
/// unapply/reapply).
#[test]
fn probe_532_refresh_takes_fresh_values() {
    let mut fix = setup();
    let victim = fix.guids[0];
    let caster = fix.guids[2];
    let spell = fix
        .map
        .stores
        .spells
        .get(SUPP)
        .cloned()
        .expect("SUPP fixture");
    fix.map.apply_spell_aura(
        caster,
        &spell,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    {
        let holders = fix.map.aura_holders(victim);
        assert_eq!(holders.len(), 1, "precondition: one holder lands");
        assert_eq!(
            holders[0].max_duration_ms, 1000,
            "precondition: unmodded max 1000"
        );
        assert_eq!(
            holders[0].effects[0].as_ref().expect("effect").amount,
            10,
            "precondition: base amount 10"
        );
    }
    // Changed duration mod: +50% DURATION pct mod on the caster (fabricated
    // holder, mirroring the DRT's mod-on step: DMOD family 8 mask 0x1).
    {
        let level = fix.map.unit_level(caster);
        let mut holder = AuraHolder::new(DMOD, caster, level, -1, true, false);
        holder.effects[0] = Some(AuraEffectState {
            aura_type: aura_type::ADD_PCT_MODIFIER,
            amount: 50,
            base_points: 50,
            period_ms: 0,
            periodic_timer: 0,
            periodic_ticks: 0,
            misc_value: duration_op(),
            mod_charges: 0,
        });
        fix.map
            .unit_base_mut(caster)
            .expect("caster base")
            .auras
            .push(holder);
    }
    fix.map.apply_spell_aura(
        caster,
        &spell,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    {
        let holders = fix.map.aura_holders(victim);
        assert_eq!(holders.len(), 1, "reapply must not duplicate the holder");
        assert_eq!(
            holders[0].max_duration_ms, 1500,
            "reapply under a changed duration mod must take the fresh max; \
             RED pre-fix: keeps 1000"
        );
        assert_eq!(
            holders[0].duration_ms, 1500,
            "fresh max must also reset the clock full"
        );
    }
    // Changed base points: recast with bp 99 must refresh amounts too.
    fix.map.apply_spell_aura(
        caster,
        &spell,
        victim,
        None,
        [Some(99), None, None],
        false,
        false,
        [false; 3],
    );
    let holders = fix.map.aura_holders(victim);
    assert_eq!(
        holders[0].effects[0].as_ref().expect("effect").amount,
        99,
        "reapply with changed bp must take fresh amounts; RED pre-fix: keeps 10"
    );
}

/// JEF-532 refresh (b): a cross-caster same-spell buff coexists with an
/// effect-less held holder instead of displacing it. The held holder is
/// built effect-less by direct construction + push (the DRT's
/// fabricated-holder precedent: the apply path's construct guard never
/// builds one, so this bypasses apply by design). RED pre-fix: 1 holder
/// (the held one is displaced). Adopted green by the arm-2 fix
/// (held-effect presence in the same-spell scan).
#[test]
fn probe_532_refresh_cross_caster_coexists() {
    let mut fix = setup();
    let victim = fix.guids[0];
    let caster_a = fix.guids[2];
    let caster_b = fix.guids[3];
    let spell = fix.map.stores.spells.get(B1).cloned().expect("B1 fixture");
    {
        let level = fix.map.unit_level(caster_a);
        let holder = AuraHolder::new(B1, caster_a, level, -1, true, false);
        assert!(
            holder.effects.iter().all(Option::is_none),
            "precondition: held holder is effect-less"
        );
        fix.map
            .unit_base_mut(victim)
            .expect("victim base")
            .auras
            .push(holder);
    }
    fix.map.apply_spell_aura(
        caster_b,
        &spell,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    let holders = fix.map.aura_holders(victim);
    let same: Vec<ObjectGuid> = holders
        .iter()
        .filter(|h| h.spell_id == B1)
        .map(|h| h.caster)
        .collect();
    assert_eq!(
        same.len(),
        2,
        "cross-caster same-spell buff must coexist with an effect-less held holder; RED pre-fix: 1 (displaced)"
    );
    assert!(
        same.contains(&caster_a) && same.contains(&caster_b),
        "both casters' holders must survive"
    );
}

/// JEF-532 arm 2 edge: a presence-holding same-spell buff still
/// displaces cross-caster (the C++ switch arms run once presence
/// holds on both sides). Guard leg: green before and after.
#[test]
fn fix_532_presence_holding_samespell_displaces() {
    let mut fix = setup();
    let victim = fix.guids[0];
    let caster_a = fix.guids[2];
    let caster_b = fix.guids[3];
    let spell = fix.map.stores.spells.get(B1).cloned().expect("B1 fixture");
    for caster in [caster_a, caster_b] {
        fix.map.apply_spell_aura(
            caster,
            &spell,
            victim,
            None,
            [None, None, None],
            false,
            false,
            [false; 3],
        );
    }
    let holders = fix.map.aura_holders(victim);
    assert_eq!(holders.len(), 1, "second caster must displace the first");
    assert_eq!(
        holders[0].caster, caster_b,
        "the newcomer's holder must survive"
    );
}

/// JEF-532 arm 2 edge: a new same-spell application whose only
/// aura effect is `NONE` coexists (the new holder builds nothing
/// there, so the C++ presence test skips the index and the held
/// holder stands). RED pre-fix: the held holder is displaced and
/// nothing lands, leaving 0 holders.
#[test]
fn fix_532_none_aura_new_spell_coexists() {
    let mut fix = setup();
    let victim = fix.guids[0];
    let caster_a = fix.guids[2];
    let caster_b = fix.guids[3];
    let spell = fix.map.stores.spells.get(B1).cloned().expect("B1 fixture");
    fix.map.apply_spell_aura(
        caster_a,
        &spell,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    assert_eq!(
        fix.map.aura_holders(victim).len(),
        1,
        "precondition: held holder lands with presence"
    );
    let mut none_spell = spell;
    none_spell.effects[0].apply_aura_name = aura_type::NONE;
    fix.map.apply_spell_aura(
        caster_b,
        &none_spell,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    let holders = fix.map.aura_holders(victim);
    assert_eq!(
        holders.len(),
        1,
        "NONE-aura newcomer must leave the held holder standing"
    );
    assert_eq!(
        holders[0].caster, caster_a,
        "the held caster's holder must survive"
    );
}

/// JEF-532 arm 2 edge: the same-caster same-spell path still
/// refreshes in place (it returns before the exclusivity scan,
/// so the presence change cannot touch it). Guard leg: green
/// before and after.
#[test]
fn fix_532_same_caster_refresh_unchanged() {
    let mut fix = setup();
    let victim = fix.guids[0];
    let caster = fix.guids[2];
    let spell = fix.map.stores.spells.get(B1).cloned().expect("B1 fixture");
    fix.map.apply_spell_aura(
        caster,
        &spell,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    fix.map.unit_base_mut(victim).expect("victim base").auras[0].duration_ms = 100;
    fix.map.apply_spell_aura(
        caster,
        &spell,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    let holders = fix.map.aura_holders(victim);
    assert_eq!(holders.len(), 1, "reapply must not duplicate the holder");
    assert_eq!(
        holders[0].duration_ms, holders[0].max_duration_ms,
        "reapply must reset the clock full"
    );
}

// ===== Batch-8a runtime RED legs (coordinator-triaged, #[ignore]d for fixer
// adoption). Each asserts FIXED behavior; RED pre-fix matches the predicted
// buggy observation quoted in its message. Fabricated shapes clone fixture
// rows at runtime (the 532 precedent): no fixture edits, the golden sync
// table is untouched. =====

/// JEF-575 trigger pair: a cross-caster same-spell pair with effect
/// `APPLY_AURA` (6) + `PERIODIC_TRIGGER_SPELL` (23) must DISPLACE. The C++
/// same-spell switch (`Unit.cpp:3396-3414`) allow-lists DUMMY, the
/// periodics, the obs-mods, leech/burn and the death-item aura — trigger
/// is absent, so it falls to default (stop). D2-clone with only the aura
/// name changed. Control first: the D1 (`PERIODIC_DAMAGE`, allow-listed
/// both sides) pair coexists at 2 holders. RED pre-fix: the trigger pair
/// coexists (2 holders).
#[test]
fn probe_575_trigger_pair_displaces() {
    // Control: D1 aura-3 pair coexists (allow-listed).
    {
        let mut fix = setup();
        let victim = fix.guids[0];
        let cast_b = fix.guids[2];
        let cast_c = fix.guids[3];
        let d1 = fix.map.stores.spells.get(D1).cloned().expect("D1 fixture");
        assert_eq!(
            d1.effects[0].apply_aura_name,
            aura_type::PERIODIC_DAMAGE,
            "precondition: D1 is aura 3"
        );
        for caster in [cast_b, cast_c] {
            fix.map.apply_spell_aura(
                caster,
                &d1,
                victim,
                None,
                [None, None, None],
                false,
                false,
                [false; 3],
            );
        }
        let holders = fix.map.aura_holders(victim);
        eprintln!("575 control: D1 pair holders={}", holders.len());
        assert_eq!(
            holders.len(),
            2,
            "control: D1 aura-3 cross-caster pair must coexist (harness fault if not)"
        );
    }
    // RED leg: the trigger pair must displace to one holder.
    {
        let mut fix = setup();
        let victim = fix.guids[0];
        let cast_b = fix.guids[2];
        let cast_c = fix.guids[3];
        let mut trig = fix.map.stores.spells.get(D2).cloned().expect("D2 fixture");
        assert_eq!(
            trig.effects[0].effect,
            effect::APPLY_AURA,
            "precondition: effect 6"
        );
        trig.effects[0].apply_aura_name = aura_type::PERIODIC_TRIGGER_SPELL;
        for caster in [cast_b, cast_c] {
            fix.map.apply_spell_aura(
                caster,
                &trig,
                victim,
                None,
                [None, None, None],
                false,
                false,
                [false; 3],
            );
        }
        let holders = fix.map.aura_holders(victim);
        eprintln!(
            "575 trigger pair: holders={} {:?}",
            holders.len(),
            holders
                .iter()
                .map(|h| (h.spell_id, h.caster))
                .collect::<Vec<_>>()
        );
        assert_eq!(
            holders.len(),
            1,
            "trigger pair must displace to 1 holder; RED pre-fix: coexists at 2"
        );
        assert_eq!(
            holders[0].caster, cast_c,
            "the second caster's holder must survive"
        );
    }
}

/// JEF-575 U3 residual sub-pin (GREEN characterization, not a RED
/// leg): a cross-caster same-spell pair whose default-arm aura
/// (`MOD_STAT`, outside the allow-list) carries the `AttributesEx3`
/// dot-stacking bit still DISPLACES on the modeled side: the Rust
/// `_` arm replaces unconditionally. C++ would let this pair
/// coexist (`Unit.cpp:3410-3413`: the energize/default arm sets
/// `stop = !DOT_STACKING_RULE`). Pinned, not fixed: with no DBC
/// census of Ex3-carrying default-arm spells the behavior fix
/// would be speculative. B1-clone with only the ex3 bit changed.
#[test]
fn pin_575_u3_ex3_default_displaces() {
    let mut fix = setup();
    let victim = fix.guids[0];
    let cast_b = fix.guids[2];
    let cast_c = fix.guids[3];
    let mut ex3 = fix.map.stores.spells.get(B1).cloned().expect("B1 fixture");
    ex3.attributes_ex3 = ATTR_EX3_DOT_STACKING;
    for caster in [cast_b, cast_c] {
        fix.map.apply_spell_aura(
            caster,
            &ex3,
            victim,
            None,
            [None, None, None],
            false,
            false,
            [false; 3],
        );
    }
    let holders = fix.map.aura_holders(victim);
    eprintln!(
        "575-U3 ex3 default pair: holders={} {:?}",
        holders.len(),
        holders
            .iter()
            .map(|h| (h.spell_id, h.caster))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        holders.len(),
        1,
        "ex3-set default-arm pair must displace to 1 holder (U3 residual: C++ would coexist)"
    );
    assert_eq!(
        holders[0].caster, cast_c,
        "the second caster's holder must survive"
    );
}

/// JEF-576 area pair: a cross-caster same-spell pair with effect
/// `APPLY_AREA_AURA_PARTY` (35) + a nonperiodic aura must DISPLACE. C++
/// scans every present index regardless of effect (`Unit.cpp:3386-3414`;
/// the persistent skip at `:3339` is the only effect gate). AURA1-clone
/// with DUMMY => `MOD_STAT` (DUMMY is allow-listed, so the fixture row
/// itself cannot discriminate). RED pre-fix: coexists (2 holders).
#[test]
fn probe_576_party_nonperiodic_displaces() {
    let mut fix = setup();
    let victim = fix.guids[0];
    let cast_b = fix.guids[2];
    let cast_c = fix.guids[3];
    let mut party = fix
        .map
        .stores
        .spells
        .get(AURA1)
        .cloned()
        .expect("AURA1 fixture");
    assert_eq!(
        party.effects[0].effect,
        effect::APPLY_AREA_AURA_PARTY,
        "precondition: effect 35"
    );
    party.effects[0].apply_aura_name = aura_type::MOD_STAT;
    party.effects[0].base_points = 10;
    for caster in [cast_b, cast_c] {
        fix.map.apply_spell_aura(
            caster,
            &party,
            victim,
            None,
            [None, None, None],
            false,
            false,
            [false; 3],
        );
    }
    let holders = fix.map.aura_holders(victim);
    eprintln!(
        "576 party pair: holders={} {:?}",
        holders.len(),
        holders
            .iter()
            .map(|h| (h.spell_id, h.caster))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        holders.len(),
        1,
        "PARTY+nonperiodic pair must displace to 1 holder; RED pre-fix: coexists at 2"
    );
    assert_eq!(
        holders[0].caster, cast_c,
        "the second caster's holder must survive"
    );
}

/// JEF-573 swim id (a): aura 58 (`SPELL_AURA_MOD_INCREASE_SWIM_SPEED`,
/// `SpellAuraDefines.h:196`) +50 must multiply swim (`speed_rate[3]`).
/// B1-clone with only the aura name + bp changed, seated through
/// `apply_spell_aura` => `add_aura_holder` => `refresh_speed`
/// (`aura.rs:2227`). Creature victim: `set_speed_rate` writes
/// `speed_rate` directly only for non-players (players stage a
/// FORCE/ACK pending change, `motion.rs:3284`), so a player victim
/// would read a vacuous unchanged rate. RED pre-fix: swim unchanged
/// (Rust matches 107).
#[test]
fn probe_573_swim_aura58_multiplies() {
    let mut fix = setup();
    let victim = fix.guids[1];
    let caster = fix.guids[2];
    let base =
        fix.map.unit_base(victim).expect("victim").speed_rate[mangos_entities::unit::MOVE_SWIM];
    let mut swim = fix.map.stores.spells.get(B1).cloned().expect("B1 fixture");
    swim.effects[0].apply_aura_name = 58;
    swim.effects[0].base_points = 50;
    fix.map.apply_spell_aura(
        caster,
        &swim,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    let holders = fix.map.aura_holders(victim);
    assert_eq!(holders.len(), 1, "precondition: holder lands");
    let amount = holders[0].effects[0]
        .as_ref()
        .expect("effect state built")
        .amount;
    let got =
        fix.map.unit_base(victim).expect("victim").speed_rate[mangos_entities::unit::MOVE_SWIM];
    eprintln!("573a aura58: amount={amount} base={base} swim={got}");
    assert_eq!(amount, 50, "precondition: bp 50 seats amount 50");
    assert!(
        (got - base * 1.5).abs() < 1e-4,
        "aura 58 +50 must multiply swim x1.5 (base {base}); RED pre-fix: unchanged at {got}"
    );
}

/// JEF-573 swim id (b): aura 107 (`SPELL_AURA_ADD_FLAT_MODIFIER`,
/// `SpellAuraDefines.h:245`) is not swim and must leave `speed_rate[3]`
/// unchanged. Creature victim (see the (a) leg: players stage speed via
/// the pending queue). RED pre-fix: swim multiplied (Rust matches 107
/// as swim).
#[test]
fn probe_573_swim_aura107_ignores() {
    let mut fix = setup();
    let victim = fix.guids[1];
    let caster = fix.guids[2];
    let base =
        fix.map.unit_base(victim).expect("victim").speed_rate[mangos_entities::unit::MOVE_SWIM];
    let mut other = fix.map.stores.spells.get(B1).cloned().expect("B1 fixture");
    other.effects[0].apply_aura_name = 107;
    other.effects[0].base_points = 50;
    fix.map.apply_spell_aura(
        caster,
        &other,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    let holders = fix.map.aura_holders(victim);
    assert_eq!(holders.len(), 1, "precondition: holder lands");
    let got =
        fix.map.unit_base(victim).expect("victim").speed_rate[mangos_entities::unit::MOVE_SWIM];
    eprintln!("573b aura107: base={base} swim={got}");
    assert!(
        (got - base).abs() < 1e-6,
        "aura 107 must not touch swim (base {base}); RED pre-fix: multiplied to {got}"
    );
}

/// Batch-8a helper: `setup()` over caller-built stores (the 535-arm2
/// probe overwrites fixture rows in a store copy; the shared fixtures
/// and goldens stay untouched).
fn setup_with_stores(stores: WorldStores) -> Fixture {
    let infos = test_infos();
    let stores = Arc::new(stores);
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(7),
    );
    let respawns = mangos_world_data::spawn_support::RespawnTimes::default();
    map.add_player(materialize(7, &infos), &respawns, 0, 0);
    map.add_player(materialize(8, &infos), &respawns, 0, 0);
    map.add_player(materialize(9, &infos), &respawns, 0, 0);
    map.add_player(materialize(10, &infos), &respawns, 0, 0);
    let p0 = materialize(7, &infos).unit.guid();
    let p1 = materialize(8, &infos).unit.guid();
    let p2 = materialize(9, &infos).unit.guid();
    let pdead = materialize(10, &infos).unit.guid();
    assert!(p0.is_player() && p1.is_player() && p2.is_player() && pdead.is_player());
    let base = map.unit_position(p0).expect("victim positioned");
    for guid in [p1, p2, pdead] {
        map.teleport_unit_within_map(
            guid,
            mangos_movement::movement_info::Position::new(base.x, base.y, base.z, 0.0),
        );
    }
    map.player_mut(pdead).expect("dead victim").unit.death_state = DeathState::JustDied;
    assert!(!map.unit_is_alive(pdead), "fixture victim 4 must be dead");
    let creature = map
        .summon_creature(CREATURE_ENTRY, base, p0, 0, 0)
        .expect("summon creature");
    let _ = map.drain_events();
    Fixture {
        map,
        guids: vec![p0, creature, p1, p2, pdead],
    }
}

/// JEF-535 arm2 (adopted): spell-group stacking — the
/// `Unit.cpp:3688-3700` scan arm, the `:3792-3795` post-loop
/// strip, and the `:868` pre-check. Store-local row overwrite
/// (H/B implicit => `UNIT_FRIEND`): the fixture `UNIT_CASTER`
/// implicit would take the caster arm and never reach the
/// unit-target rank gate.
/// B-control (green throughout): the B1/B2 buff chain
/// bounces at the cast gate (`Failed(7)`), proving the
/// harness gate fires for shaped spells. The chain-rank
/// gate is untouched by this slice. H characterization:
/// H1 bounces at the cast gate (`Failed(7)` since JEF-408
/// GAT-21 consumed the shared lookup via the synthetic
/// `GROUP_H` rank group) and H2 stands alone. Same-chain
/// pairs never consult the group tables in the scan
/// (first-in-chain collapse); the cast gate reads the
/// group list directly (no collapse there).
/// Group veto + strip + exclusive + trigger-strip legs
/// (RED pre-fix, green post-fix): the different-chain
/// group pairs that carry this slice's RED-then-green.
/// The H cast-outcome assert rides separately as the
/// `probe_535_arm2_hot_cast_held_for_408` handoff (408's
/// arm, adopted by the GAT-21 slice).
#[allow(clippy::too_many_lines)] // one adopted probe, a leg per group arm
#[test]
fn probe_535_arm2_hot_rank_bounces() {
    let friend_stores = || {
        let mut stores = trace_stores();
        for id in [H1, H2, B1, B2] {
            stores
                .spells
                .spells
                .get_mut(&id)
                .expect("fixture row")
                .effects[0]
                .implicit_target_a = target::UNIT_FRIEND;
        }
        stores
    };
    let cast_unit = |fix: &mut Fixture, caster: ObjectGuid, spell: u32, victim: ObjectGuid| {
        fix.map.cast_spell(
            caster,
            spell,
            CastTarget::Unit(victim),
            CastOptions {
                skip_known: true,
                ..Default::default()
            },
        )
    };
    // Control: B1 cast under held B2 bounces.
    {
        let mut fix = setup_with_stores(friend_stores());
        let victim = fix.guids[0];
        let caster = fix.guids[2];
        let held = fix.map.stores.spells.get(B2).cloned().expect("B2 row");
        fix.map.apply_spell_aura(
            caster,
            &held,
            victim,
            None,
            [None, None, None],
            false,
            false,
            [false; 3],
        );
        assert_eq!(
            fix.map.aura_holders(victim).len(),
            1,
            "control precondition: B2 held"
        );
        let outcome = cast_unit(&mut fix, caster, B1, victim);
        eprintln!("535-arm2 control: B1 under B2 => {outcome:?}");
        assert_eq!(
            outcome,
            CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_AURA_BOUNCED),
            "control: buff-chain cast under a greater rank must bounce (harness fault if not)"
        );
    }
    // H characterization: H1 bounces at the cast gate
    // (JEF-408 GAT-21 consumer via `GROUP_H`) so H2 stands
    // alone; the scan would reject the weaker rank anyway.
    // Same-chain pairs never consult the group tables in
    // the scan (first-in-chain collapse).
    {
        let mut fix = setup_with_stores(friend_stores());
        let victim = fix.guids[0];
        let caster = fix.guids[2];
        let held = fix.map.stores.spells.get(H2).cloned().expect("H2 row");
        fix.map.apply_spell_aura(
            caster,
            &held,
            victim,
            None,
            [None, None, None],
            false,
            false,
            [false; 3],
        );
        assert_eq!(
            fix.map.aura_holders(victim).len(),
            1,
            "precondition: H2 held"
        );
        let outcome = cast_unit(&mut fix, caster, H1, victim);
        eprintln!("535-arm2: H1 under H2 => {outcome:?}");
        assert_eq!(
            outcome,
            CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_AURA_BOUNCED),
            "H1 cast bounces at the gate (408 GAT-21 consumer via GROUP_H)"
        );
        let holders = fix.map.aura_holders(victim);
        assert_eq!(
            holders.len(),
            1,
            "denied cast applies nothing (the scan would reject the weaker rank too)"
        );
        assert_eq!(holders[0].spell_id, H2, "H2 stands alone");
    }
    // Group veto (RED pre-fix): GP1-newcomer under held GP2
    // bounces at the scan (`POWERFULL_CHAIN`, held stronger).
    {
        let mut fix = setup();
        let victim = fix.guids[0];
        let cast_b = fix.guids[2];
        let cast_c = fix.guids[3];
        let gp1 = fix.map.stores.spells.get(GP1).cloned().expect("GP1 row");
        let gp2 = fix.map.stores.spells.get(GP2).cloned().expect("GP2 row");
        assert_eq!(
            gp1.spell_specific(),
            mangos_spells::entry::SpellSpecific::Normal,
            "precondition: GP1 is Normal spec (no spec arm engages)"
        );
        assert_eq!(
            gp2.spell_specific(),
            mangos_spells::entry::SpellSpecific::Normal,
            "precondition: GP2 is Normal spec"
        );
        assert!(
            fix.map.stores.spells.chain_node(GP1).is_none()
                && fix.map.stores.spells.chain_node(GP2).is_none(),
            "precondition: GP pair unchained (no rank interplay)"
        );
        assert!(
            !gp1.is_no_stack_spell_due_to_spell(&gp2, &fix.map.stores.spells),
            "precondition: GP pair is predicate-false (generic family bails the tail)"
        );
        fix.map.apply_spell_aura(
            cast_b,
            &gp2,
            victim,
            None,
            [None, None, None],
            false,
            false,
            [false; 3],
        );
        assert_eq!(
            fix.map.aura_holders(victim).len(),
            1,
            "precondition: GP2 held"
        );
        fix.map.apply_spell_aura(
            cast_c,
            &gp1,
            victim,
            None,
            [None, None, None],
            false,
            false,
            [false; 3],
        );
        let holders = fix.map.aura_holders(victim);
        eprintln!(
            "535-arm2 veto: holders={} {:?}",
            holders.len(),
            holders
                .iter()
                .map(|h| (h.spell_id, h.caster))
                .collect::<Vec<_>>()
        );
        assert_eq!(
            holders.len(),
            1,
            "weaker group newcomer must bounce; RED pre-fix: coexists at 2"
        );
        assert_eq!(holders[0].spell_id, GP2, "the held stronger rank survives");
    }
    // Group strip (RED pre-fix): GP2-newcomer under held GP1
    // lands and strips GP1.
    {
        let mut fix = setup();
        let victim = fix.guids[0];
        let cast_b = fix.guids[2];
        let cast_c = fix.guids[3];
        let gp1 = fix.map.stores.spells.get(GP1).cloned().expect("GP1 row");
        let gp2 = fix.map.stores.spells.get(GP2).cloned().expect("GP2 row");
        fix.map.apply_spell_aura(
            cast_b,
            &gp1,
            victim,
            None,
            [None, None, None],
            false,
            false,
            [false; 3],
        );
        assert_eq!(
            fix.map.aura_holders(victim).len(),
            1,
            "precondition: GP1 held"
        );
        fix.map.apply_spell_aura(
            cast_c,
            &gp2,
            victim,
            None,
            [None, None, None],
            false,
            false,
            [false; 3],
        );
        let holders = fix.map.aura_holders(victim);
        eprintln!(
            "535-arm2 strip: holders={} {:?}",
            holders.len(),
            holders
                .iter()
                .map(|h| (h.spell_id, h.caster))
                .collect::<Vec<_>>()
        );
        assert_eq!(
            holders.len(),
            1,
            "stronger group newcomer must strip; RED pre-fix: coexists at 2"
        );
        assert_eq!(holders[0].spell_id, GP2, "the newcomer must survive");
        assert_eq!(
            holders[0].caster, cast_c,
            "the second caster's holder must survive"
        );
    }
    // Exclusive (RED pre-fix): EX2-newcomer under held EX1
    // displaces (order-blind).
    {
        let mut fix = setup();
        let victim = fix.guids[0];
        let cast_b = fix.guids[2];
        let cast_c = fix.guids[3];
        let ex1 = fix.map.stores.spells.get(EX1).cloned().expect("EX1 row");
        let ex2 = fix.map.stores.spells.get(EX2).cloned().expect("EX2 row");
        assert!(
            !ex1.is_no_stack_spell_due_to_spell(&ex2, &fix.map.stores.spells),
            "precondition: EX pair is predicate-false (only the group rule moves it)"
        );
        fix.map.apply_spell_aura(
            cast_b,
            &ex1,
            victim,
            None,
            [None, None, None],
            false,
            false,
            [false; 3],
        );
        assert_eq!(
            fix.map.aura_holders(victim).len(),
            1,
            "precondition: EX1 held"
        );
        fix.map.apply_spell_aura(
            cast_c,
            &ex2,
            victim,
            None,
            [None, None, None],
            false,
            false,
            [false; 3],
        );
        let holders = fix.map.aura_holders(victim);
        eprintln!(
            "535-arm2 exclusive: holders={} {:?}",
            holders.len(),
            holders
                .iter()
                .map(|h| (h.spell_id, h.caster))
                .collect::<Vec<_>>()
        );
        assert_eq!(
            holders.len(),
            1,
            "exclusive group newcomer must displace; RED pre-fix: coexists at 2"
        );
        assert_eq!(holders[0].spell_id, EX2, "the newcomer must survive");
    }
    // Trigger strip (RED pre-fix): NT2-newcomer (triggers
    // NT1) under held NT1 lands; the in-loop scan skips the
    // trigger-linked pair but the post-loop strip removes
    // NT1. Isolates the strip from the in-loop arm.
    {
        let mut fix = setup();
        let victim = fix.guids[0];
        let cast_b = fix.guids[2];
        let cast_c = fix.guids[3];
        let nt1 = fix.map.stores.spells.get(NT1).cloned().expect("NT1 row");
        let nt2 = fix.map.stores.spells.get(NT2).cloned().expect("NT2 row");
        assert_eq!(
            nt2.effects[0].trigger_spell, NT1,
            "precondition: NT2 triggers NT1 (in-loop skip engages)"
        );
        fix.map.apply_spell_aura(
            cast_b,
            &nt1,
            victim,
            None,
            [None, None, None],
            false,
            false,
            [false; 3],
        );
        assert_eq!(
            fix.map.aura_holders(victim).len(),
            1,
            "precondition: NT1 held"
        );
        fix.map.apply_spell_aura(
            cast_c,
            &nt2,
            victim,
            None,
            [None, None, None],
            false,
            false,
            [false; 3],
        );
        let holders = fix.map.aura_holders(victim);
        eprintln!(
            "535-arm2 trigger-strip: holders={} {:?}",
            holders.len(),
            holders
                .iter()
                .map(|h| (h.spell_id, h.caster))
                .collect::<Vec<_>>()
        );
        assert_eq!(
            holders.len(),
            1,
            "post-loop strip must remove the trigger-linked less-powerful held aura; RED pre-fix: coexists at 2"
        );
        assert_eq!(holders[0].spell_id, NT2, "the newcomer must survive");
    }
    // Shared lookup the JEF-408 GAT-21 consumer will call:
    // rule + order + lists over the installed groups.
    {
        let mut fix = setup();
        let store = &fix.map.stores.spells;
        assert_eq!(
            store.check_spell_group_stack_rules(GP2, GP1),
            Some((group_stack_rule::POWERFULL_CHAIN, GROUP_GP)),
            "GP pair shares the powerful-chain group"
        );
        assert_eq!(
            store.check_spell_group_stack_rules(GP1, GP2),
            Some((group_stack_rule::POWERFULL_CHAIN, GROUP_GP)),
            "rule lookup is order-blind"
        );
        assert_eq!(
            store.check_spell_group_stack_rules(EX1, EX2),
            Some((group_stack_rule::EXCLUSIVE, GROUP_EX)),
            "EX pair shares the exclusive group"
        );
        assert_eq!(
            store.check_spell_group_stack_rules(H2, H1),
            None,
            "same-chain pairs collapse to DEFAULT (never consult groups)"
        );
        assert_eq!(
            store.check_spell_group_stack_rules(GP1, EX1),
            None,
            "pairs with no common group read DEFAULT"
        );
        assert!(
            store.is_more_powerful_spell(GP2, GP1, GROUP_GP),
            "GP2 outranks GP1 (later in the list)"
        );
        assert!(
            !store.is_more_powerful_spell(GP1, GP2, GROUP_GP),
            "GP1 does not outrank GP2"
        );
        assert_eq!(
            store.list_more_powerful_spells(GP1),
            vec![GP2],
            "ListMore(GP1) names GP2"
        );
        assert!(
            store.list_more_powerful_spells(GP2).is_empty(),
            "nothing outranks the list head"
        );
        assert_eq!(
            store.list_less_powerful_spells(GP2),
            vec![GP1],
            "ListLess(GP2) names GP1"
        );
        assert!(
            store.list_less_powerful_spells(GP1).is_empty(),
            "nothing underranks the list tail"
        );
        assert!(
            store.list_more_powerful_spells(EX1).is_empty()
                && store.list_less_powerful_spells(EX2).is_empty(),
            "exclusive groups never list (rule != POWERFULL_CHAIN)"
        );
        // The shared holder-scan wrapper 408 will call.
        let victim = fix.guids[0];
        let cast_b = fix.guids[2];
        let gp2 = fix.map.stores.spells.get(GP2).cloned().expect("GP2 row");
        fix.map.apply_spell_aura(
            cast_b,
            &gp2,
            victim,
            None,
            [None, None, None],
            false,
            false,
            [false; 3],
        );
        assert_eq!(
            fix.map.aura_holders(victim).len(),
            1,
            "precondition: GP2 held"
        );
        assert!(
            fix.map.has_more_powerful_spell_active(victim, GP1),
            "GP1 names held GP2 as more powerful"
        );
        assert!(
            !fix.map.has_more_powerful_spell_active(victim, GP2),
            "nothing outranks the list head"
        );
        assert!(
            !fix.map.has_more_powerful_spell_active(victim, EX1),
            "exclusive groups never report (rule != POWERFULL_CHAIN)"
        );
    }
}

/// JEF-408 GAT-21 handoff (adopted): H1 cast under held H2
/// fails `AURA_BOUNCED` now that 408's cast consumer reads the
/// shared group lookup (`probe_535_arm2_hot_rank_bounces`
/// pins the arm2 half: scan rejection plus the group arms).
#[test]
fn probe_535_arm2_hot_cast_held_for_408() {
    let friend_stores = || {
        let mut stores = trace_stores();
        for id in [H1, H2, B1, B2] {
            stores
                .spells
                .spells
                .get_mut(&id)
                .expect("fixture row")
                .effects[0]
                .implicit_target_a = target::UNIT_FRIEND;
        }
        stores
    };
    let cast_unit = |fix: &mut Fixture, caster: ObjectGuid, spell: u32, victim: ObjectGuid| {
        fix.map.cast_spell(
            caster,
            spell,
            CastTarget::Unit(victim),
            CastOptions {
                skip_known: true,
                ..Default::default()
            },
        )
    };
    // Control: B1 cast under held B2 bounces.
    {
        let mut fix = setup_with_stores(friend_stores());
        let victim = fix.guids[0];
        let caster = fix.guids[2];
        let held = fix.map.stores.spells.get(B2).cloned().expect("B2 row");
        fix.map.apply_spell_aura(
            caster,
            &held,
            victim,
            None,
            [None, None, None],
            false,
            false,
            [false; 3],
        );
        assert_eq!(
            fix.map.aura_holders(victim).len(),
            1,
            "control precondition: B2 held"
        );
        let outcome = cast_unit(&mut fix, caster, B1, victim);
        eprintln!("535-arm2 control: B1 under B2 => {outcome:?}");
        assert_eq!(
            outcome,
            CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_AURA_BOUNCED),
            "control: buff-chain cast under a greater rank must bounce (harness fault if not)"
        );
    }
    // Held leg: H1 cast under held H2 must bounce (408's arm).
    {
        let mut fix = setup_with_stores(friend_stores());
        let victim = fix.guids[0];
        let caster = fix.guids[2];
        let held = fix.map.stores.spells.get(H2).cloned().expect("H2 row");
        fix.map.apply_spell_aura(
            caster,
            &held,
            victim,
            None,
            [None, None, None],
            false,
            false,
            [false; 3],
        );
        assert_eq!(
            fix.map.aura_holders(victim).len(),
            1,
            "precondition: H2 held"
        );
        let outcome = cast_unit(&mut fix, caster, H1, victim);
        eprintln!("535-arm2 held-408: H1 under H2 => {outcome:?}");
        assert_eq!(
            outcome,
            CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_AURA_BOUNCED),
            "HoT cast under a greater rank must bounce (7); held for JEF-408 GAT-21"
        );
    }
}

/// JEF-535 arm3: a dual same-category `MOD_STAT` exclusive pair aggregates
/// the max only (`CheckExclusiveWith`, `SpellAuras.cpp:8179-8198`: same
/// aura + misc + item-type + sign; the larger wins, the loser is
/// suppressed but still held). B2 (+20) + EL1 (+10): different chains
/// (no rank interplay), generic family, non-passive, non-food, effect 6,
/// so both are exclusive-eligible in the same category (misc 0).
/// RED pre-fix: the aggregated stat shows BOTH (+30).
/// GREEN post-fix (JEF-535 arm3 adopted): max only (+20).
#[test]
fn probe_535_arm3_exclusive_stat_suppresses() {
    let mut fix = setup();
    let victim = fix.guids[0];
    let caster = fix.guids[2];
    let before = fix.map.unit_base(victim).expect("victim").stat_mods[0].total_value;
    let big = fix.map.stores.spells.get(B2).cloned().expect("B2 fixture");
    let small = fix
        .map
        .stores
        .spells
        .get(EL1)
        .cloned()
        .expect("EL1 fixture");
    assert_eq!(
        (big.effects[0].misc_value, small.effects[0].misc_value),
        (0, 0),
        "precondition: same misc (stat 0)"
    );
    fix.map.apply_spell_aura(
        caster,
        &big,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    fix.map.apply_spell_aura(
        caster,
        &small,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    let holders = fix.map.aura_holders(victim);
    assert_eq!(
        holders.len(),
        2,
        "precondition: both holders land (exclusion suppresses modifiers, not holders)"
    );
    let total = fix.map.unit_base(victim).expect("victim").stat_mods[0].total_value - before;
    eprintln!("535-arm3: stat0 total_value delta={total}");
    assert!(
        (total - 20.0).abs() < 1e-6,
        "exclusive pair must aggregate max only (+20); RED pre-fix: BOTH (+30), got {total}"
    );
}

/// JEF-535 arm3: order flip — the small exclusive lands first and
/// the big newcomer displaces its modifier (`ExclusiveAuraCanApply`
/// returns 1, `SpellAuras.cpp:8217-8223`: the held winner unapplies,
/// the newcomer applies). Both holders persist; the stat shows the
/// max only.
#[test]
fn probe_535_arm3_small_first_displaces() {
    let mut fix = setup();
    let victim = fix.guids[0];
    let caster = fix.guids[2];
    let before = fix.map.unit_base(victim).expect("victim").stat_mods[0].total_value;
    let big = fix.map.stores.spells.get(B2).cloned().expect("B2 fixture");
    let small = fix
        .map
        .stores
        .spells
        .get(EL1)
        .cloned()
        .expect("EL1 fixture");
    fix.map.apply_spell_aura(
        caster,
        &small,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    fix.map.apply_spell_aura(
        caster,
        &big,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    let holders = fix.map.aura_holders(victim);
    assert_eq!(
        holders.len(),
        2,
        "both holders land (exclusion suppresses modifiers, not holders)"
    );
    let total = fix.map.unit_base(victim).expect("victim").stat_mods[0].total_value - before;
    eprintln!("535-arm3-small-first: stat0 total_value delta={total}");
    assert!(
        (total - 20.0).abs() < 1e-6,
        "small-first pair must aggregate max only (+20), got {total}"
    );
}

/// JEF-535 arm3: removing the applied winner restores the suppressed
/// loser (`ExclusiveAuraUnapply`, `SpellAuras.cpp:8240-8261`), and
/// removing the loser afterward drops the stat to base.
#[test]
fn probe_535_arm3_unapply_restores() {
    let mut fix = setup();
    let victim = fix.guids[0];
    let caster = fix.guids[2];
    let before = fix.map.unit_base(victim).expect("victim").stat_mods[0].total_value;
    let big = fix.map.stores.spells.get(B2).cloned().expect("B2 fixture");
    let small = fix
        .map
        .stores
        .spells
        .get(EL1)
        .cloned()
        .expect("EL1 fixture");
    fix.map.apply_spell_aura(
        caster,
        &big,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    fix.map.apply_spell_aura(
        caster,
        &small,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    fix.map.remove_auras_due_to_spell(victim, B2);
    let holders = fix.map.aura_holders(victim);
    assert_eq!(holders.len(), 1, "only the loser remains");
    assert_eq!(holders[0].spell_id, EL1, "the loser must survive");
    let total = fix.map.unit_base(victim).expect("victim").stat_mods[0].total_value - before;
    eprintln!("535-arm3-unapply: stat0 total_value delta after winner removal={total}");
    assert!(
        (total - 10.0).abs() < 1e-6,
        "loser must restore on winner removal (+10), got {total}"
    );
    fix.map.remove_auras_due_to_spell(victim, EL1);
    assert_eq!(fix.map.aura_holders(victim).len(), 0, "no holders remain");
    let total = fix.map.unit_base(victim).expect("victim").stat_mods[0].total_value - before;
    assert!(
        total.abs() < 1e-6,
        "stat must return to base after loser removal, got {total}"
    );
}

/// JEF-535 arm3: a suppressed exclusive sits refresh out entirely —
/// amounts included (`Aura::Refresh`, `SpellAuras.cpp:319`, skips
/// when neither applied nor non-exclusive) — while the applied
/// winner refreshes normally.
#[test]
fn probe_535_arm3_refresh_suppressed_skips() {
    let mut fix = setup();
    let victim = fix.guids[0];
    let caster = fix.guids[2];
    let before = fix.map.unit_base(victim).expect("victim").stat_mods[0].total_value;
    let big = fix.map.stores.spells.get(B2).cloned().expect("B2 fixture");
    let small = fix
        .map
        .stores
        .spells
        .get(EL1)
        .cloned()
        .expect("EL1 fixture");
    fix.map.apply_spell_aura(
        caster,
        &big,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    fix.map.apply_spell_aura(
        caster,
        &small,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    // Leg 1: refresh the suppressed loser with a bigger bp — the
    // holder keeps its stale amount and the stat does not move.
    fix.map.apply_spell_aura(
        caster,
        &small,
        victim,
        None,
        [Some(15), None, None],
        false,
        false,
        [false; 3],
    );
    let holders = fix.map.aura_holders(victim);
    let loser = holders
        .iter()
        .find(|h| h.spell_id == EL1)
        .expect("loser held");
    assert_eq!(
        loser.effects[0].expect("loser effect").amount,
        10,
        "suppressed loser must keep its stale amount on refresh"
    );
    let total = fix.map.unit_base(victim).expect("victim").stat_mods[0].total_value - before;
    eprintln!("535-arm3-refresh: stat0 total_value delta after loser refresh={total}");
    assert!(
        (total - 20.0).abs() < 1e-6,
        "stat must not move on suppressed refresh (+20), got {total}"
    );
    // Leg 2: refresh the applied winner — amount and stat follow.
    fix.map.apply_spell_aura(
        caster,
        &big,
        victim,
        None,
        [Some(25), None, None],
        false,
        false,
        [false; 3],
    );
    let holders = fix.map.aura_holders(victim);
    let winner = holders
        .iter()
        .find(|h| h.spell_id == B2)
        .expect("winner held");
    assert_eq!(
        winner.effects[0].expect("winner effect").amount,
        25,
        "applied winner must take the fresh amount on refresh"
    );
    let total = fix.map.unit_base(victim).expect("victim").stat_mods[0].total_value - before;
    assert!(
        (total - 25.0).abs() < 1e-6,
        "stat must follow the winner refresh (+25), got {total}"
    );
}

/// JEF-535 arm3: negative exclusives race downward
/// (`CheckExclusiveWith`, `SpellAuras.cpp:8196-8197`): the
/// most-negative wins, the milder loser suppresses.
#[test]
fn probe_535_arm3_negative_max_wins() {
    let mut stores = trace_stores();
    stores.spells.spells.get_mut(&B2).expect("B2 row").effects[0].base_points = -20;
    stores.spells.spells.get_mut(&EL1).expect("EL1 row").effects[0].base_points = -10;
    let mut fix = setup_with_stores(stores);
    let victim = fix.guids[0];
    let caster = fix.guids[2];
    let before = fix.map.unit_base(victim).expect("victim").stat_mods[0].total_value;
    let worse = fix.map.stores.spells.get(B2).cloned().expect("B2 row");
    let milder = fix.map.stores.spells.get(EL1).cloned().expect("EL1 row");
    assert!(
        !worse.is_positive_spell() && !milder.is_positive_spell(),
        "precondition: same negativity"
    );
    fix.map.apply_spell_aura(
        caster,
        &worse,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    fix.map.apply_spell_aura(
        caster,
        &milder,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    assert_eq!(
        fix.map.aura_holders(victim).len(),
        2,
        "both holders land (exclusion suppresses modifiers, not holders)"
    );
    let total = fix.map.unit_base(victim).expect("victim").stat_mods[0].total_value - before;
    eprintln!("535-arm3-negative: stat0 total_value delta={total}");
    assert!(
        (total + 20.0).abs() < 1e-6,
        "negative pair must aggregate the most-negative only (-20), got {total}"
    );
}

/// JEF-535 arm3 (restated by the JEF-534 arm-1 ruling): food rows
/// never flag (`_IsExclusiveSpellAura`, `SpellAuras.cpp:8117-8119`),
/// so no modifier-layer suppression fires here — but the pair no
/// longer co-applies at the holder layer. `WellFed` rides the
/// per-target gate (`SpellEntry.h:153`, `Unit.cpp:3706-3714`; the
/// `IsRank` veto stays silent for unchained icon-0 pairs), so the
/// second well-fed holder displaces the first (1 holder, +10).
/// The 535-era 2-holder/+20 expectation misread the pre-534 table
/// omission as oracle behavior; the table arm gates same-class
/// pairs only, never food-vs-well-fed.
#[test]
fn probe_535_arm3_food_coapplies() {
    let mut fix = setup();
    let victim = fix.guids[0];
    let caster = fix.guids[2];
    let before = fix.map.unit_base(victim).expect("victim").stat_mods[0].total_value;
    let first = fix
        .map
        .stores
        .spells
        .get(WELLFED)
        .cloned()
        .expect("WELLFED fixture");
    let second = fix
        .map
        .stores
        .spells
        .get(WF2)
        .cloned()
        .expect("WF2 fixture");
    assert!(
        !first.compute_exclusive(0, aura_type::MOD_STAT)
            && !second.compute_exclusive(0, aura_type::MOD_STAT),
        "precondition: food rows never flag"
    );
    fix.map.apply_spell_aura(
        caster,
        &first,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    fix.map.apply_spell_aura(
        caster,
        &second,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    let holders = fix.map.aura_holders(victim);
    eprintln!(
        "535-arm3-food: holders={} {:?}",
        holders.len(),
        holders
            .iter()
            .map(|h| (h.spell_id, h.caster))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        holders.len(),
        1,
        "well-fed pair displaces to 1 holder (per-target table)"
    );
    assert_eq!(
        holders[0].spell_id, WF2,
        "the second well-fed holder must survive"
    );
    let total = fix.map.unit_base(victim).expect("victim").stat_mods[0].total_value - before;
    eprintln!("535-arm3-food: stat0 total_value delta={total}");
    assert!(
        (total - 10.0).abs() < 1e-6,
        "surviving well-fed holder applies alone (+10), got {total}"
    );
}

/// JEF-535 arm3: one holder's same-category siblings apply
/// sequentially in slot order (C++ `m_modAuras` insertion
/// order) — the stronger sibling's modifier wins whether it
/// sits first or second.
#[test]
fn probe_535_arm3_sibling_sequential() {
    let stores_with = |lo: i32, hi: i32| {
        let mut stores = trace_stores();
        let row = stores.spells.spells.get_mut(&B2).expect("B2 row");
        row.effects[0].base_points = lo;
        row.effects[1] = aura_slot(aura_type::MOD_STAT, hi, target::UNIT_CASTER);
        stores
    };
    // Leg 1: strong first (20, 5).
    {
        let mut fix = setup_with_stores(stores_with(20, 5));
        let victim = fix.guids[0];
        let caster = fix.guids[2];
        let before = fix.map.unit_base(victim).expect("victim").stat_mods[0].total_value;
        let both = fix.map.stores.spells.get(B2).cloned().expect("B2 row");
        fix.map.apply_spell_aura(
            caster,
            &both,
            victim,
            None,
            [None, None, None],
            false,
            false,
            [false; 3],
        );
        assert_eq!(fix.map.aura_holders(victim).len(), 1, "one holder lands");
        let total = fix.map.unit_base(victim).expect("victim").stat_mods[0].total_value - before;
        eprintln!("535-arm3-sibling: strong-first delta={total}");
        assert!(
            (total - 20.0).abs() < 1e-6,
            "strong-first siblings must aggregate max only (+20), got {total}"
        );
    }
    // Leg 2: strong second (5, 20) displaces its sibling.
    {
        let mut fix = setup_with_stores(stores_with(5, 20));
        let victim = fix.guids[0];
        let caster = fix.guids[2];
        let before = fix.map.unit_base(victim).expect("victim").stat_mods[0].total_value;
        let both = fix.map.stores.spells.get(B2).cloned().expect("B2 row");
        fix.map.apply_spell_aura(
            caster,
            &both,
            victim,
            None,
            [None, None, None],
            false,
            false,
            [false; 3],
        );
        assert_eq!(fix.map.aura_holders(victim).len(), 1, "one holder lands");
        let total = fix.map.unit_base(victim).expect("victim").stat_mods[0].total_value - before;
        eprintln!("535-arm3-sibling: strong-second delta={total}");
        assert!(
            (total - 20.0).abs() < 1e-6,
            "strong-second siblings must aggregate max only (+20), got {total}"
        );
    }
}

/// JEF-535 arm3 Lean-overlay seams (closed over fixtures): the
/// Lean suppression overlay reads amounts from spell base
/// points with item type 0 and flags passivity from the
/// attribute bit only. (a) The suppression-trace pair
/// (B2/EL1) carries item 0 and its live amounts equal proto
/// base points on a plain apply. (b) No fixture row takes
/// the `DO_NOT_DISPLAY` + duration-21 passive shape the
/// overlay omits. Outside the suppression trace the item-1
/// mod-source rows (DMOD/RMOD) are a documented model gap.
#[test]
fn exclusive_overlay_seam_closed() {
    // (b) No DND + duration-21 rows anywhere.
    for entry in fixture_spells() {
        assert!(
            !(entry.attributes == 0x80 && entry.duration_index == 21),
            "seam: fixture {} takes the unmodeled passive shape",
            entry.id
        );
    }
    // (a) The suppression pair carries item 0 with live == base.
    let mut fix = setup();
    let victim = fix.guids[0];
    let caster = fix.guids[2];
    let big = fix.map.stores.spells.get(B2).cloned().expect("B2 fixture");
    let small = fix
        .map
        .stores
        .spells
        .get(EL1)
        .cloned()
        .expect("EL1 fixture");
    for row in [&big, &small] {
        assert_eq!(
            row.effects[0].item_type, 0,
            "seam: fixture {} carries item 0",
            row.id
        );
    }
    fix.map.apply_spell_aura(
        caster,
        &big,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    fix.map.apply_spell_aura(
        caster,
        &small,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    for holder in fix.map.aura_holders(victim) {
        let row = fix
            .map
            .stores
            .spells
            .get(holder.spell_id)
            .cloned()
            .expect("held row");
        assert_eq!(
            holder.effects[0].expect("held effect").amount,
            row.effects[0].base_points,
            "seam: live amount equals base points for {}",
            row.id
        );
    }
}

/// JEF-535 arm1 (re-targeted per parent ruling): a cross-caster
/// different-spell `IsNoStack` tail pair must DISPLACE. NS1 + NS2
/// (Normal spec, unchained, same nonzero family, identical
/// per-index shapes, same positivity): C++
/// `IsNoStackSpellDueToSpell`'s shape tail
/// (`SpellMgr.cpp:1209-1240`) returns TRUE, the `Unit.cpp:3769`
/// spec guards pass (Normal is neither per-target nor
/// per-caster-single), and the rank sub-veto (`:3772-3775`) stays
/// silent (unchained) — so `Unit.cpp:3784` removes the held
/// holder. The retired BL1+BL2 leg stays RED by oracle law: C++
/// never consults the predicate for Blessing/Blessing pairs
/// (`!is_spellSpecPerTargetPerCaster` fails), and golden id=59
/// pins that coexistence. RED pre-fix: coexists (2 holders; Rust
/// has no `IsNoStack` branch, EXC-AUR-11).
#[allow(clippy::too_many_lines)] // one added resist-mask arg per apply
#[test]
fn probe_535_arm1_nspair_displaces() {
    let mut fix = setup();
    let victim = fix.guids[0];
    let cast_b = fix.guids[2];
    let cast_c = fix.guids[3];
    let ns1 = fix
        .map
        .stores
        .spells
        .get(NS1)
        .cloned()
        .expect("NS1 fixture");
    let ns2 = fix
        .map
        .stores
        .spells
        .get(NS2)
        .cloned()
        .expect("NS2 fixture");
    assert_eq!(
        ns1.spell_specific(),
        mangos_spells::entry::SpellSpecific::Normal,
        "precondition: NS1 is Normal spec (reaches the IsNoStack arm)"
    );
    assert_eq!(
        ns2.spell_specific(),
        mangos_spells::entry::SpellSpecific::Normal,
        "precondition: NS2 is Normal spec"
    );
    assert!(
        fix.map.stores.spells.chain_node(NS1).is_none()
            && fix.map.stores.spells.chain_node(NS2).is_none(),
        "precondition: NS pair unchained (no rank interplay)"
    );
    assert_eq!(
        ns1.spell_family_name, ns2.spell_family_name,
        "precondition: same family"
    );
    assert_ne!(
        ns1.spell_family_name, 0,
        "precondition: family is nonzero (the tail rejects family 0)"
    );
    for i in 0..3 {
        assert_eq!(
            (
                ns1.effects[i].effect,
                ns1.effects[i].item_type,
                ns1.effects[i].misc_value,
                ns1.effects[i].apply_aura_name
            ),
            (
                ns2.effects[i].effect,
                ns2.effects[i].item_type,
                ns2.effects[i].misc_value,
                ns2.effects[i].apply_aura_name
            ),
            "precondition: identical per-index tail shapes at slot {i}"
        );
    }
    assert_eq!(
        ns1.is_positive_spell(),
        ns2.is_positive_spell(),
        "precondition: same positivity"
    );
    fix.map.apply_spell_aura(
        cast_b,
        &ns1,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    fix.map.apply_spell_aura(
        cast_c,
        &ns2,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    let holders = fix.map.aura_holders(victim);
    eprintln!(
        "535-arm1-ns: holders={} {:?}",
        holders.len(),
        holders
            .iter()
            .map(|h| (h.spell_id, h.caster))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        holders.len(),
        1,
        "IsNoStack tail pair must displace to 1 holder; RED pre-fix: coexists at 2"
    );
    assert_eq!(holders[0].spell_id, NS2, "the newcomer must survive");
    assert_eq!(
        holders[0].caster, cast_c,
        "the second caster's holder must survive"
    );
}

/// JEF-535 arm1: per-caster-spec pairs still coexist cross-caster.
/// C++ `Unit.cpp:3769` requires `!is_spellSpecPerTargetPerCaster`
/// (spec-only, `:3706`), so the predicate is never consulted for
/// Blessing/Blessing pairs; golden id=59 (`apply-blessing:3`) pins
/// the same coexistence through the DRT. This is the in-test twin.
#[test]
fn probe_535_arm1_percaster_spec_coexists() {
    let mut fix = setup();
    let victim = fix.guids[0];
    let cast_b = fix.guids[2];
    let cast_c = fix.guids[3];
    let bl1 = fix
        .map
        .stores
        .spells
        .get(BL1)
        .cloned()
        .expect("BL1 fixture");
    let bl2 = fix
        .map
        .stores
        .spells
        .get(BL2)
        .cloned()
        .expect("BL2 fixture");
    fix.map.apply_spell_aura(
        cast_b,
        &bl1,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    fix.map.apply_spell_aura(
        cast_c,
        &bl2,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    let holders = fix.map.aura_holders(victim);
    assert_eq!(
        holders.len(),
        2,
        "per-caster-spec cross-caster pair must coexist (spec-only guard)"
    );
}

/// JEF-535 arm1: the `IsNoStack` rank sub-veto
/// (`Unit.cpp:3772-3775`). A chained tail-true pair with a weaker
/// newcomer BLOCKS (holders unchanged); a stronger newcomer
/// displaces. Custom stores re-home the `D1`/`D2` `DoT` chain to family
/// 2: the periodic shape slips past `chain_rank_compare` (which
/// would otherwise block first), the tail fires (identical shapes,
/// same negativity), and base points split the veto (10 vs 20).
#[allow(clippy::too_many_lines)] // one added resist-mask arg per apply
#[test]
fn probe_535_arm1_nostack_rank_veto() {
    let stores = || {
        let mut stores = trace_stores();
        for id in [D1, D2] {
            stores
                .spells
                .spells
                .get_mut(&id)
                .expect("DoT row")
                .spell_family_name = 2;
        }
        stores
    };
    // Weaker chained newcomer blocks: D2 held, D1 applies.
    {
        let mut fix = setup_with_stores(stores());
        let victim = fix.guids[0];
        let caster = fix.guids[2];
        let hi = fix.map.stores.spells.get(D2).cloned().expect("D2 row");
        let lo = fix.map.stores.spells.get(D1).cloned().expect("D1 row");
        assert!(
            !hi.is_positive_spell() && !lo.is_positive_spell(),
            "precondition: same negativity"
        );
        assert!(
            lo.is_no_stack_spell_due_to_spell(&hi, &fix.map.stores.spells),
            "precondition: tail fires for the re-homed chain"
        );
        fix.map.apply_spell_aura(
            caster,
            &hi,
            victim,
            None,
            [None, None, None],
            false,
            false,
            [false; 3],
        );
        assert_eq!(
            fix.map.aura_holders(victim).len(),
            1,
            "precondition: D2 held"
        );
        fix.map.apply_spell_aura(
            caster,
            &lo,
            victim,
            None,
            [None, None, None],
            false,
            false,
            [false; 3],
        );
        let holders = fix.map.aura_holders(victim);
        eprintln!(
            "535-arm1-veto: holders={} {:?}",
            holders.len(),
            holders
                .iter()
                .map(|h| (h.spell_id, h.caster))
                .collect::<Vec<_>>()
        );
        assert_eq!(
            holders.len(),
            1,
            "weaker chained newcomer must block (rank sub-veto)"
        );
        assert_eq!(
            holders[0].spell_id, D2,
            "the held stronger rank must survive"
        );
    }
    // Stronger chained newcomer displaces: D1 held, D2 applies.
    {
        let mut fix = setup_with_stores(stores());
        let victim = fix.guids[0];
        let caster = fix.guids[2];
        let hi = fix.map.stores.spells.get(D2).cloned().expect("D2 row");
        let lo = fix.map.stores.spells.get(D1).cloned().expect("D1 row");
        fix.map.apply_spell_aura(
            caster,
            &lo,
            victim,
            None,
            [None, None, None],
            false,
            false,
            [false; 3],
        );
        fix.map.apply_spell_aura(
            caster,
            &hi,
            victim,
            None,
            [None, None, None],
            false,
            false,
            [false; 3],
        );
        let holders = fix.map.aura_holders(victim);
        assert_eq!(
            holders.len(),
            1,
            "stronger chained newcomer must displace (veto silent)"
        );
        assert_eq!(holders[0].spell_id, D2, "the newcomer must survive");
    }
}

/// `IsNoStack` Lean-(ii) seam: the Lean tail compares (effect,aura)
/// per index while Rust compares (effect,item,misc,aura). Every
/// fixture pair the Lean tail could fire on must agree on
/// (item,misc) — except the allowlisted DMOD/SUPP pair, which the
/// DRT proves never meets in one scan (see `check_apply`). New
/// fixtures (NS1/NS2 included) are covered automatically.
#[test]
fn isnostack_item_misc_seam_closed() {
    let spells = fixture_spells();
    let row = |id: u32| {
        spells
            .iter()
            .find(|entry| entry.id == id)
            .unwrap_or_else(|| panic!("fixture row {id}"))
    };
    // The allowlist is live: DMOD/SUPP still triggers the Lean tail
    // conditions while differing on item.
    let (dmod, supp) = (row(DMOD), row(SUPP));
    assert_eq!(
        dmod.spell_family_name, supp.spell_family_name,
        "seam allowlist precondition: same family"
    );
    assert_ne!(
        dmod.spell_family_name, 0,
        "seam allowlist precondition: nonzero family"
    );
    assert_eq!(
        dmod.is_positive_spell(),
        supp.is_positive_spell(),
        "seam allowlist precondition: same positivity"
    );
    for i in 0..3 {
        assert_eq!(
            (dmod.effects[i].effect, dmod.effects[i].apply_aura_name),
            (supp.effects[i].effect, supp.effects[i].apply_aura_name),
            "seam allowlist precondition: (effect,aura) agree at slot {i}"
        );
    }
    assert_ne!(
        dmod.effects[0].item_type, supp.effects[0].item_type,
        "seam allowlist precondition: item differs (else drop the allowlist)"
    );
    // Closed enumeration over every unordered fixture pair.
    for (i, a) in spells.iter().enumerate() {
        for b in &spells[i + 1..] {
            let lean_fires = a.spell_family_name != 0
                && a.spell_family_name == b.spell_family_name
                && a.is_positive_spell() == b.is_positive_spell()
                && (0..3).all(|k| {
                    a.effects[k].effect == b.effects[k].effect
                        && a.effects[k].apply_aura_name == b.effects[k].apply_aura_name
                });
            if !lean_fires {
                continue;
            }
            let io_equal = (0..3).all(|k| {
                a.effects[k].item_type == b.effects[k].item_type
                    && a.effects[k].misc_value == b.effects[k].misc_value
            });
            let allowlisted = (a.id == DMOD && b.id == SUPP) || (a.id == SUPP && b.id == DMOD);
            assert!(
                io_equal || allowlisted,
                "IsNoStack seam: fixture pair {}+{} agrees on (effect,aura) but differs on (item,misc)",
                a.id,
                b.id
            );
        }
    }
}

// ---------------------------------------------------------------------------
// Aura II triage legs (uncommitted, coordinator-scheduled). One ignored
// probe per head arm; RED = gap live in this tree. Fixers adopt.
// ---------------------------------------------------------------------------

/// AURA2 480 (adopted): cancel-aura display gate. Oracle denies cancel for
/// `DO_NOT_DISPLAY` auras (`SpellHandler.cpp:384`). Staging: the
/// stores-resident `B3` row carries the display bit — the handler gates
/// read the stores row by id, so a fresh-id clone would deny as an
/// unknown spell instead of exercising the gate. (The banked triage
/// probe staged a 91801 clone; restaged resident at adoption.)
#[test]
fn probe_a2_480_cancel_display_gate() {
    let mut stores = trace_stores();
    stores
        .spells
        .spells
        .get_mut(&B3)
        .expect("B3 row")
        .attributes |= 0x80; // DO_NOT_DISPLAY
    let mut fix = setup_with_stores(stores);
    let victim = fix.guids[0];
    let caster = fix.guids[2];
    let s = fix.map.stores.spells.get(B3).cloned().expect("B3 row");
    fix.map.apply_spell_aura(
        caster,
        &s,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    assert_eq!(
        fix.map.aura_holders(victim).len(),
        1,
        "precondition: holder lands"
    );
    fix.map.cancel_aura(victim, B3);
    assert_eq!(
        fix.map.aura_holders(victim).len(),
        1,
        "DO_NOT_DISPLAY aura must survive cancel (oracle denies at :384)"
    );
}

/// AURA2 480 gate 2: `NO_AURA_ICON` without an active icon denies cancel
/// (`SpellHandler.cpp:387`); the same bit WITH an active icon proceeds
/// to removal. Staging: stores-resident `B3` (iconless) and `B2`
/// (icon set) rows.
#[test]
fn probe_a2_480_cancel_icon_gate() {
    let mut stores = trace_stores();
    stores
        .spells
        .spells
        .get_mut(&B3)
        .expect("B3 row")
        .attributes_ex |= 0x1000_0000; // EX_NO_AURA_ICON
    let b2 = stores.spells.spells.get_mut(&B2).expect("B2 row");
    b2.attributes_ex |= 0x1000_0000;
    b2.active_icon_id = 122;
    let mut fix = setup_with_stores(stores);
    let victim = fix.guids[0];
    let caster = fix.guids[2];
    let iconless = fix.map.stores.spells.get(B3).cloned().expect("B3 row");
    let iconed = fix.map.stores.spells.get(B2).cloned().expect("B2 row");
    fix.map.apply_spell_aura(
        caster,
        &iconless,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    fix.map.apply_spell_aura(
        caster,
        &iconed,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    assert_eq!(
        fix.map.aura_holders(victim).len(),
        2,
        "precondition: both holders land"
    );
    fix.map.cancel_aura(victim, B3);
    fix.map.cancel_aura(victim, B2);
    let held: Vec<u32> = fix
        .map
        .aura_holders(victim)
        .iter()
        .map(|holder| holder.spell_id)
        .collect();
    assert_eq!(
        held,
        vec![B3],
        "iconless NO_AURA_ICON holder survives, iconed cancels"
    );
}

/// AURA2 480 gate 3: non-positive denial with the channeled arm ordered
/// after it (`SpellHandler.cpp:393-415` self-mover arm, `:427-434`):
/// cancelling a non-positive channeled aura must neither remove the
/// holder nor interrupt the channel. Staging: stores-resident
/// channeled-DoT `CH1` with a planted channel.
#[test]
fn probe_a2_480_cancel_nonpositive_keeps_channel() {
    let mut fix = setup();
    let victim = fix.guids[0];
    let caster = fix.guids[2];
    let ch = fix.map.stores.spells.get(CH1).cloned().expect("CH1 row");
    assert!(!ch.is_positive_spell(), "precondition: CH1 is hostile");
    fix.map.apply_spell_aura(
        caster,
        &ch,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    assert_eq!(
        fix.map.aura_holders(victim).len(),
        1,
        "precondition: holder lands"
    );
    fix.map.casts.insert(
        victim,
        crate::spells::ActiveCast {
            spell_id: CH1,
            target: CastTarget::Unit(victim),
            remaining_ms: 5000,
            total_ms: 5000,
            triggered: false,
            triggered_by_aura: false,
            delay_count: 0,
            channeled: true,
            channeling: true,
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
            position: mangos_movement::movement_info::Position::new(0.0, 0.0, 0.0, 0.0),
            original_caster: None,
        },
    );
    fix.map.cancel_aura(victim, CH1);
    assert!(
        fix.map.casts.contains_key(&victim),
        "non-positive cancel must not interrupt the channel"
    );
    assert_eq!(
        fix.map.aura_holders(victim).len(),
        1,
        "non-positive holder must survive cancel"
    );
}

/// AURA2 480 gate 4: possessed victims refuse cancel
/// (`SpellHandler.cpp:422-425`). Staging: the `B3` holder lands, then
/// the victim's `UNIT_FLAG_POSSESSED` bit is set directly (no
/// possess-control stack stages it in the sim).
#[test]
fn probe_a2_480_cancel_possessed_refusal() {
    use mangos_protocol::update_field_table::offsets;
    let mut fix = setup();
    let victim = fix.guids[0];
    let caster = fix.guids[2];
    let s = fix.map.stores.spells.get(B3).cloned().expect("B3 row");
    fix.map.apply_spell_aura(
        caster,
        &s,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    assert_eq!(
        fix.map.aura_holders(victim).len(),
        1,
        "precondition: holder lands"
    );
    if let Some(unit) = fix.map.unit_base_mut(victim) {
        let values = unit.world.object.values_mut();
        let cur = values.get_u32(offsets::UNIT_FIELD_FLAGS);
        values.set_u32(offsets::UNIT_FIELD_FLAGS, cur | 0x0100_0000);
    }
    fix.map.cancel_aura(victim, B3);
    assert_eq!(
        fix.map.aura_holders(victim).len(),
        1,
        "possessed victim must refuse cancel (oracle :422-425)"
    );
}

/// AURA2 480 gate 5: non-own area-aura refusal
/// (`SpellHandler.cpp:439-440`). Staging: the stores-resident `B3`
/// row with an area-aura effect, applied by another caster.
#[test]
fn probe_a2_480_cancel_foreign_area_aura() {
    let mut stores = trace_stores();
    stores.spells.spells.get_mut(&B3).expect("B3 row").effects[0].effect =
        effect::APPLY_AREA_AURA_PARTY;
    let mut fix = setup_with_stores(stores);
    let victim = fix.guids[0];
    let caster = fix.guids[2];
    assert_ne!(caster, victim, "precondition: foreign caster");
    let s = fix.map.stores.spells.get(B3).cloned().expect("B3 row");
    fix.map.apply_spell_aura(
        caster,
        &s,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    assert_eq!(
        fix.map.aura_holders(victim).len(),
        1,
        "precondition: holder lands"
    );
    fix.map.cancel_aura(victim, B3);
    assert_eq!(
        fix.map.aura_holders(victim).len(),
        1,
        "foreign-caster area aura must survive cancel (oracle :439-440)"
    );
}

/// AURA2 480 pet path: the pet-handler removal is ungated
/// (`SpellHandler.cpp:476`) — the primitive it rides must drop even
/// non-cancelable holders. Staging: hostile `D1` (never cancelable)
/// removed by the ungated primitive.
#[test]
fn probe_a2_480_pet_ungated_removal() {
    let mut fix = setup();
    let victim = fix.guids[0];
    let caster = fix.guids[2];
    let s = fix.map.stores.spells.get(D1).cloned().expect("D1 row");
    assert!(!s.is_positive_spell(), "precondition: D1 is hostile");
    fix.map.apply_spell_aura(
        caster,
        &s,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    assert_eq!(
        fix.map.aura_holders(victim).len(),
        1,
        "precondition: holder lands"
    );
    fix.map.remove_auras_due_to_spell(victim, D1);
    assert!(
        fix.map.aura_holders(victim).is_empty(),
        "ungated removal must drop the hostile holder (pet path)"
    );
}

/// AURA2-TRIAGE 533 arm 1: `ALLOW_STACK` cross-caster separate holders
/// (Unit.cpp:3382-3383). Staging: B3-clone with the custom between-caster
/// bit, no stacks/charges; two casters.
#[test]
#[ignore = "aura2-triage: 533 ALLOW_STACK holders"]
fn probe_a2_533_allow_stack_holders() {
    let mut fix = setup();
    let victim = fix.guids[0];
    let caster_a = fix.guids[2];
    let caster_b = fix.guids[3];
    let mut s = fix.map.stores.spells.get(B3).cloned().expect("B3 fixture");
    s.id = 91802;
    s.stack_amount = 0;
    s.proc_charges = 0;
    s.custom |= 0x001; // CUSTOM_ALLOW_STACK_BETWEEN_CASTER
    fix.map.apply_spell_aura(
        caster_a,
        &s,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    fix.map.apply_spell_aura(
        caster_b,
        &s,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    assert_eq!(
        fix.map.aura_holders(victim).len(),
        2,
        "ALLOW_STACK cross-caster applies must land separate holders"
    );
}

/// JEF-534 arm 1 (converted per coordinator ruling): `WellFed`
/// rides the per-target gate as a same-class arm only
/// (`SpellEntry.h:153-168`): FOOD and WELLFED never gate each
/// other, so the pair coexists (2 holders). The triage
/// expectation (FOOD-displaces-WELLFED) misread table
/// membership as cross-class displacement; the oracle table
/// gates same-class pairs only. Same-class displacement
/// (WELLFED-over-WELLFED) is pinned by
/// `predicates_match_fork_lists` + golden `apply-food` s5.
#[test]
fn probe_534_arm1_food_wellfed_coexist() {
    let mut fix = setup();
    let victim = fix.guids[0];
    let caster = fix.guids[2];
    let wellfed = fix
        .map
        .stores
        .spells
        .get(WELLFED)
        .cloned()
        .expect("WELLFED fixture");
    let food = fix
        .map
        .stores
        .spells
        .get(FOOD)
        .cloned()
        .expect("FOOD fixture");
    fix.map.apply_spell_aura(
        caster,
        &wellfed,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    assert_eq!(
        fix.map.aura_holders(victim).len(),
        1,
        "precondition: WellFed lands"
    );
    fix.map.apply_spell_aura(
        caster,
        &food,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    let holders = fix.map.aura_holders(victim);
    eprintln!(
        "534-arm1-food-wellfed: holders={} {:?}",
        holders.len(),
        holders
            .iter()
            .map(|h| (h.spell_id, h.caster))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        holders.len(),
        2,
        "FOOD and WellFed coexist (the table has no cross arm)"
    );
}

/// JEF-534 arm 3 (EXC-AUR-10): Blessing-of-Light ranks never
/// stack between casters. A same-spell cross-caster pair with
/// one of the `Unit.cpp:3676-3680` ids and a DUMMY aura must
/// DISPLACE (C++ removes the held holder); any other DUMMY
/// same-spell pair coexists (allow-listed at
/// `Unit.cpp:3396-3415`). RED pre-fix: coexists (2 holders).
#[test]
fn probe_534_arm3_blessing_of_light_displaces() {
    let mut fix = setup();
    let victim = fix.guids[0];
    let cast_b = fix.guids[2];
    let cast_c = fix.guids[3];
    let mut bol = buff_entry(19977, 10, 60000);
    bol.effects[0].apply_aura_name = aura_type::DUMMY;
    for caster in [cast_b, cast_c] {
        fix.map.apply_spell_aura(
            caster,
            &bol,
            victim,
            None,
            [None, None, None],
            false,
            false,
            [false; 3],
        );
    }
    let holders = fix.map.aura_holders(victim);
    eprintln!(
        "534-arm3-bol: holders={} {:?}",
        holders.len(),
        holders
            .iter()
            .map(|h| (h.spell_id, h.caster))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        holders.len(),
        1,
        "Blessing-of-Light same-spell cross-caster pair must displace; RED pre-fix: coexists at 2"
    );
    assert_eq!(holders[0].spell_id, 19977, "the newcomer must survive");
    assert_eq!(
        holders[0].caster, cast_c,
        "the second caster's holder must survive"
    );
    // Control: a non-list DUMMY same-spell pair still coexists.
    let mut dummy = buff_entry(90901, 10, 60000);
    dummy.effects[0].apply_aura_name = aura_type::DUMMY;
    for caster in [cast_b, cast_c] {
        fix.map.apply_spell_aura(
            caster,
            &dummy,
            victim,
            None,
            [None, None, None],
            false,
            false,
            [false; 3],
        );
    }
    assert_eq!(
        fix.map
            .aura_holders(victim)
            .iter()
            .filter(|h| h.spell_id == 90901)
            .count(),
        2,
        "non-list DUMMY same-spell pairs coexist by the allow-list"
    );
}

/// JEF-536 arm 1 (adopted): passive self-stack exception
/// (`Unit.cpp:3338-3339` entry skip; `RemoveNoStack` `:3647-3666` allows).
/// Staging: B3-clone flagged passive, same caster twice.
#[test]
fn probe_a2_536_passive_self_stack() {
    let mut fix = setup();
    let victim = fix.guids[0];
    let caster = fix.guids[2];
    let mut s = fix.map.stores.spells.get(B3).cloned().expect("B3 fixture");
    s.id = 91803;
    s.attributes |= 0x40; // ATTR_PASSIVE
    s.stack_amount = 0;
    s.proc_charges = 0;
    fix.map.apply_spell_aura(
        caster,
        &s,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    fix.map.apply_spell_aura(
        caster,
        &s,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    let holders = fix.map.aura_holders(victim);
    eprintln!("536-passive-self-stack holders={}", holders.len());
    assert_eq!(
        holders.len(),
        2,
        "passive self-stack exception must coexist (oracle :3647-3666)"
    );
}

/// JEF-536 arm 2: passive cross-caster pass
/// (`Unit::RemoveNoStackAurasDueToAuraHolder`, `Unit.cpp:3646-3666`):
/// a held passive/DND holder from another caster coexists when
/// neither side carries `APPLY_AREA_AURA_PARTY` (`:3618` new-side,
/// `:3651` held-side). The rank fallthrough (`:3653-3661`) rides
/// JEF-533, so PARTY-involved pairs are NOT pinned here — only
/// the PARTY-free pass.
#[test]
fn probe_a2_536_passive_cross_caster() {
    let mut stores = trace_stores();
    let mut s = stores.spells.get(B3).cloned().expect("B3 fixture");
    s.id = 91807;
    s.attributes |= 0x40; // ATTR_PASSIVE, PARTY-free (aura 29)
    s.stack_amount = 0;
    s.proc_charges = 0;
    stores.spells.spells.insert(s.id, s.clone());
    let mut fix = setup_with_stores(stores);
    let victim = fix.guids[0];
    let caster_a = fix.guids[1];
    let caster_b = fix.guids[2];
    fix.map.apply_spell_aura(
        caster_a,
        &s,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    fix.map.apply_spell_aura(
        caster_b,
        &s,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    let holders = fix.map.aura_holders(victim);
    eprintln!("536-passive-cross-caster holders={}", holders.len());
    assert_eq!(
        holders.len(),
        2,
        "passive cross-caster pair must coexist (oracle :3646-3666)"
    );
}

/// JEF-536 arm 4: held death-item skip
/// (`Unit::RemoveNoStackAurasDueToAuraHolder`, `Unit.cpp:3702`):
/// a held spell carrying `CHANNEL_DEATH_ITEM` is never displaced
/// by the specificity loop. Staging: DI1-clone flagged Seal and
/// installed in the stores (held; the holder resolves its proto
/// from the stores at apply), displaced by a second Seal (the
/// single-per-target Seal arm fires the displacement pre-fix).
#[test]
fn probe_a2_536_death_item_held_survives() {
    let mut stores = trace_stores();
    let mut h = stores.spells.get(DI1).cloned().expect("DI1 fixture");
    h.id = 91810;
    h.spell_family_name = 10;
    h.spell_family_flags |= 0x200; // Crusader seal bit: spec Seal
    stores.spells.spells.insert(h.id, h.clone());
    let mut n = stores.spells.get(B3).cloned().expect("B3 fixture");
    n.id = 91811;
    n.spell_family_name = 10;
    n.spell_family_flags |= 0x200; // Seal: displaces held Seals pre-fix
    let mut fix = setup_with_stores(stores);
    let victim = fix.guids[0];
    let caster = fix.guids[1];
    fix.map.apply_spell_aura(
        caster,
        &h,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    fix.map.apply_spell_aura(
        caster,
        &n,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    let holders = fix.map.aura_holders(victim);
    let ids: Vec<u32> = holders.iter().map(|h| h.spell_id).collect();
    eprintln!("536-death-item-held holders={} ids={ids:?}", holders.len());
    assert_eq!(
        holders.len(),
        2,
        "held death-item aura must survive displacement (oracle :3702)"
    );
}

/// AURA2-TRIAGE 540 (restaged per parent ruling): per-caster
/// single-target tracking is same-caster/two-victim, NOT
/// cross-caster/same-victim. The apply block
/// (`Unit.cpp:3437-3466`) strips only the caster's own
/// pairing auras on OTHER victims; `RemoveNotOwnSingleTargetAuras`
/// (`Unit.cpp:3974-3988`) runs only at `RemoveFromWorld`
/// (`Unit.cpp:8382`). The banked cross-caster/same-victim
/// expectation was oracle-false (both holders stay in C++);
/// the tail of this probe pins that coexistence so the false
/// premise cannot regress.
///
/// Adopted by the JEF-540 fix (was banked `#[ignore]`d):
/// same-caster/two-victim displacement, unregister, and
/// the cross-caster coexistence pin all run green.
#[allow(clippy::too_many_lines)] // one added resist-mask arg per apply
#[test]
fn probe_a2_540_single_target_displaces() {
    // Staged spells are installed in the stores (the
    // holder resolves its proto from the stores at
    // apply, like production; `setup_with_stores`
    // precedent: `probe_535_arm2_hot_rank_bounces`).
    let mut stores = trace_stores();
    let mut sa = stores.spells.get(B3).cloned().expect("B3 fixture");
    sa.id = 91804;
    sa.stack_amount = 0;
    sa.proc_charges = 0;
    sa.spell_family_name = 10;
    sa.spell_icon_id = 7;
    sa.custom = 0x100; // SPELL_CUSTOM_SINGLE_TARGET_AURA
    let mut sb = sa.clone();
    sb.id = 91805;
    // `sc` for the false-premise pin: pairs under the
    // single-target rule (equal family/icon) but dodges
    // the IsNoStack arms (different visual defeats
    // `:1195`, different misc defeats the identical-shape
    // `:1224` arm).
    let mut sc = sa.clone();
    sc.id = 91806;
    sc.spell_visual = 1;
    sc.effects[0].misc_value = 1;
    stores.spells.spells.insert(sa.id, sa);
    stores.spells.spells.insert(sb.id, sb);
    stores.spells.spells.insert(sc.id, sc);
    let mut fix = setup_with_stores(stores);
    let caster = fix.guids[2];
    let other_caster = fix.guids[3];
    let v1 = fix.guids[0];
    let v2 = fix.guids[1];
    assert!(v2.is_creature(), "second victim is the summoned creature");
    let sa = fix
        .map
        .stores
        .spells
        .get(91804)
        .cloned()
        .expect("staged sa");
    let sb = fix
        .map
        .stores
        .spells
        .get(91805)
        .cloned()
        .expect("staged sb");
    // Same caster, first victim: lands and tracks.
    fix.map.apply_spell_aura(
        caster,
        &sa,
        v1,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    assert_eq!(
        fix.map.aura_holders(v1).len(),
        1,
        "precondition: first lands"
    );
    // Same caster, pairing spell, second victim: the old
    // victim's holder is stripped, the new one lands.
    fix.map.apply_spell_aura(
        caster,
        &sb,
        v2,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    assert!(
        fix.map.aura_holders(v1).is_empty(),
        "old victim loses the pairing single-target holder"
    );
    assert_eq!(
        fix.map.aura_holders(v2).len(),
        1,
        "new victim keeps the holder"
    );
    // Unregister leg: removing the new holder drops the
    // tracking entry, so a later apply strips nothing.
    fix.map.remove_auras_due_to_spell(v2, sb.id);
    assert!(
        !fix.map.single_cast_targets.contains_key(&(caster, sb.id)),
        "holder removal unregisters the single-cast entry"
    );
    fix.map.apply_spell_aura(
        caster,
        &sa,
        v1,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    assert_eq!(
        fix.map.aura_holders(v1).len(),
        1,
        "re-apply lands after unregister"
    );
    // False-premise pin: cross-caster same-victim pairing
    // spells coexist when no exclusivity arm fires (no
    // victim-side other-caster removal exists in the
    // oracle).
    let sc = fix
        .map
        .stores
        .spells
        .get(91806)
        .cloned()
        .expect("staged sc");
    fix.map.apply_spell_aura(
        other_caster,
        &sc,
        v1,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    assert_eq!(
        fix.map.aura_holders(v1).len(),
        2,
        "cross-caster same-victim pairs coexist absent an exclusivity arm (banked premise was oracle-false)"
    );
}

/// JEF-537 arm 1 (EXC-AUR-20): orphan narrowness. C++ prunes only the
/// persistent-area aura out of an orphaned holder
/// (`PersistentAreaAura::Update` ->
/// `RemoveSingleAuraFromSpellAuraHolder(holder, effIndex)`,
/// `SpellAuras.cpp:879`): sibling effects survive, and the holder
/// drops only when its last effect goes. Staging: a two-effect
/// holder (persistent-area periodic + plain stat sibling) and a
/// lone-persistent control, both with gone dynobjects.
#[allow(clippy::too_many_lines)] // two staged spells + preconditions + both assertions
#[test]
fn probe_537_arm1_orphan_keeps_sibling_effect() {
    const PERSIST_MIXED: u32 = 9461;
    const PERSIST_LONE: u32 = 9462;
    let mut stores = trace_stores();
    let mut mixed = base_entry(PERSIST_MIXED, dur_idx(30000));
    mixed.spell_family_name = FAMILY_UNUSED;
    mixed.effects[0] = SpellEffectData {
        effect: effect::PERSISTENT_AREA_AURA,
        apply_aura_name: aura_type::PERIODIC_DAMAGE,
        base_points: 10,
        amplitude: 5000,
        implicit_target_a: target::UNIT_ENEMY,
        ..Default::default()
    };
    mixed.effects[1] = aura_slot(aura_type::MOD_STAT, 5, target::UNIT_CASTER);
    stores.spells.spells.insert(PERSIST_MIXED, mixed);
    let mut lone = base_entry(PERSIST_LONE, dur_idx(30000));
    lone.spell_family_name = FAMILY_UNUSED;
    lone.effects[0] = SpellEffectData {
        effect: effect::PERSISTENT_AREA_AURA,
        apply_aura_name: aura_type::PERIODIC_DAMAGE,
        base_points: 10,
        amplitude: 5000,
        implicit_target_a: target::UNIT_ENEMY,
        ..Default::default()
    };
    stores.spells.spells.insert(PERSIST_LONE, lone);
    let mut fix = setup_with_stores(stores);
    let victim = fix.guids[0];
    let caster = fix.guids[2];
    let mixed_spell = fix
        .map
        .stores
        .spells
        .get(PERSIST_MIXED)
        .cloned()
        .expect("mixed staged");
    let lone_spell = fix
        .map
        .stores
        .spells
        .get(PERSIST_LONE)
        .cloned()
        .expect("lone staged");
    fix.map.apply_spell_aura(
        caster,
        &mixed_spell,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    fix.map.apply_spell_aura(
        caster,
        &lone_spell,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    let holders = fix.map.aura_holders(victim);
    assert_eq!(holders.len(), 2, "precondition: both holders land");
    assert!(
        holders
            .iter()
            .find(|h| h.spell_id == PERSIST_MIXED)
            .is_some_and(|h| h.effects[0].is_some() && h.effects[1].is_some()),
        "precondition: mixed holder builds both slots"
    );
    // Gone-dynobject arm: stamp guids absent from the dynobject map.
    let gone_mixed = ObjectGuid::from_raw(0x00F0_5371);
    let gone_lone = ObjectGuid::from_raw(0x00F0_5372);
    assert!(
        !fix.map.dynobjects.contains_key(&gone_mixed)
            && !fix.map.dynobjects.contains_key(&gone_lone),
        "precondition: staged dynobjects are gone"
    );
    {
        let unit = fix.map.unit_base_mut(victim).expect("victim");
        for holder in &mut unit.auras {
            if holder.spell_id == PERSIST_MIXED {
                holder.dynobj = gone_mixed;
            } else if holder.spell_id == PERSIST_LONE {
                holder.dynobj = gone_lone;
            }
        }
    }
    fix.map.update_auras(100);
    let holders = fix.map.aura_holders(victim);
    eprintln!(
        "537a1-narrow holders-after={} {:?}",
        holders.len(),
        holders
            .iter()
            .map(|h| (
                h.spell_id,
                [
                    h.effects[0].is_some(),
                    h.effects[1].is_some(),
                    h.effects[2].is_some()
                ]
            ))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        holders.len(),
        1,
        "WANT post-fix: lone-persistent holder drops, mixed survives; NOW (RED): whole-holder strip takes both"
    );
    let kept = &holders[0];
    assert_eq!(
        kept.spell_id, PERSIST_MIXED,
        "the mixed holder must survive"
    );
    assert!(
        kept.effects[0].is_none(),
        "WANT post-fix: persistent slot pruned; NOW (RED): whole holder gone"
    );
    assert!(
        kept.effects[1].is_some(),
        "sibling effect must survive the orphan prune"
    );
}

/// JEF-533 arm 2 (EXC-AUR-7): same-caster non-buff rank chain must
/// DISPLACE when the newcomer is stronger (`Unit.cpp:3769-3786`
/// via the `IsRank` disjunct). D2 after D1, same caster.
/// RED pre-fix: coexists (2 holders).
#[test]
fn probe_533_samecaster_rank_displaces() {
    let mut fix = setup();
    let victim = fix.guids[0];
    let caster = fix.guids[2];
    let d1 = fix.map.stores.spells.get(D1).cloned().expect("D1 fixture");
    let d2 = fix.map.stores.spells.get(D2).cloned().expect("D2 fixture");
    fix.map.apply_spell_aura(
        caster,
        &d1,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    fix.map.apply_spell_aura(
        caster,
        &d2,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    let holders = fix.map.aura_holders(victim);
    eprintln!(
        "533-samecaster-rank holders={:?}",
        holders
            .iter()
            .map(|h| (h.spell_id, h.caster))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        holders
            .iter()
            .map(|h| (h.spell_id, h.caster))
            .collect::<Vec<_>>(),
        vec![(D2, caster)],
        "stronger same-caster rank must displace (oracle :3769-3786); RED pre-fix: 2 holders"
    );
}

/// JEF-533 arm 2 (EXC-AUR-7): a weaker same-caster rank newcomer
/// must be BLOCKED (`Unit.cpp:3772-3775` rank sub-veto). D1 after
/// D2, same caster. RED pre-fix: coexists (2 holders).
#[test]
fn probe_533_samecaster_weaker_rank_blocked() {
    let mut fix = setup();
    let victim = fix.guids[0];
    let caster = fix.guids[2];
    let d1 = fix.map.stores.spells.get(D1).cloned().expect("D1 fixture");
    let d2 = fix.map.stores.spells.get(D2).cloned().expect("D2 fixture");
    fix.map.apply_spell_aura(
        caster,
        &d2,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    fix.map.apply_spell_aura(
        caster,
        &d1,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    let holders = fix.map.aura_holders(victim);
    eprintln!(
        "533-samecaster-weaker holders={:?}",
        holders
            .iter()
            .map(|h| (h.spell_id, h.caster))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        holders
            .iter()
            .map(|h| (h.spell_id, h.caster))
            .collect::<Vec<_>>(),
        vec![(D2, caster)],
        "weaker same-caster rank must be blocked (oracle :3772-3775); RED pre-fix: 2 holders"
    );
}

/// JEF-533 carve-out guard (`Unit.cpp:3762-3766`): periodic-damage
/// ranks from different casters coexist even after the `IsRank`
/// port. D2 (caster B) after D1 (caster A). GREEN before and
/// after; it REDs if the carve-out is dropped.
#[test]
fn probe_533_crosscaster_dot_ranks_coexist() {
    let mut fix = setup();
    let victim = fix.guids[0];
    let caster_a = fix.guids[2];
    let caster_b = fix.guids[3];
    let d1 = fix.map.stores.spells.get(D1).cloned().expect("D1 fixture");
    let d2 = fix.map.stores.spells.get(D2).cloned().expect("D2 fixture");
    fix.map.apply_spell_aura(
        caster_a,
        &d1,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    fix.map.apply_spell_aura(
        caster_b,
        &d2,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    let holders = fix.map.aura_holders(victim);
    eprintln!(
        "533-crosscaster-dot holders={:?}",
        holders
            .iter()
            .map(|h| (h.spell_id, h.caster))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        holders.len(),
        2,
        "cross-caster periodic-damage ranks must coexist (oracle :3762-3766)"
    );
}

/// JEF-533 arm 3 (rank fallthrough, `Unit.cpp:3653-3661`): a
/// PARTY-involved cross-caster passive pair consults ranks.
/// `PA_LO` (same chain as `PA_DOT`, equal base points, so the
/// fallthrough — not the weaker-newcomer block) applied after
/// a PARTY-carrying `PA_DOT` holder must displace via the
/// fallthrough + `NoStack` arm.
/// RED pre-fix: coexists (blanket cross-caster continue).
#[test]
fn probe_533_passive_party_rank_displaces() {
    let mut stores = trace_stores();
    let mut held = stores.spells.get(PA_DOT).cloned().expect("PA_DOT fixture");
    held.effects[1].effect = effect::APPLY_AREA_AURA_PARTY;
    held.effects[1].apply_aura_name = aura_type::NONE;
    stores.spells.spells.insert(held.id, held);
    let mut fix = setup_with_stores(stores);
    let victim = fix.guids[0];
    let caster_a = fix.guids[2];
    let caster_b = fix.guids[3];
    let pa_lo = fix
        .map
        .stores
        .spells
        .get(PA_LO)
        .cloned()
        .expect("PA_LO fixture");
    let dot = fix
        .map
        .stores
        .spells
        .get(PA_DOT)
        .cloned()
        .expect("PA_DOT fixture");
    fix.map.apply_spell_aura(
        caster_a,
        &dot,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    fix.map.apply_spell_aura(
        caster_b,
        &pa_lo,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    let holders = fix.map.aura_holders(victim);
    eprintln!(
        "533-passive-party holders={:?}",
        holders
            .iter()
            .map(|h| (h.spell_id, h.caster))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        holders
            .iter()
            .map(|h| (h.spell_id, h.caster))
            .collect::<Vec<_>>(),
        vec![(PA_LO, caster_b)],
        "PARTY-involved passive rank pair must fall through to displace (oracle :3653-3661); RED pre-fix: 2 holders"
    );
}

/// JEF-533 arm 3 (rank fallthrough, `Unit.cpp:3664` else arm):
/// same-spell passive PARTY-involved cross-caster pairs coexist
/// (`IsRank` is vacuous for identical ids). Staged passive row
/// carrying a PARTY effect. RED pre-fix: replaces (1 holder).
#[test]
fn probe_533_same_spell_passive_party_coexists() {
    let mut stores = trace_stores();
    let mut passive_party = base_entry(91825, dur_idx(60000));
    passive_party.attributes |= ATTR_PASSIVE;
    passive_party.effects[0] = aura_slot(aura_type::MOD_STAT, 10, target::UNIT_CASTER);
    passive_party.effects[1].effect = effect::APPLY_AREA_AURA_PARTY;
    passive_party.effects[1].apply_aura_name = aura_type::NONE;
    stores.spells.spells.insert(passive_party.id, passive_party);
    let mut fix = setup_with_stores(stores);
    let victim = fix.guids[0];
    let caster_a = fix.guids[2];
    let caster_b = fix.guids[3];
    let staged = fix
        .map
        .stores
        .spells
        .get(91825)
        .cloned()
        .expect("staged fixture");
    for caster in [caster_a, caster_b] {
        fix.map.apply_spell_aura(
            caster,
            &staged,
            victim,
            None,
            [None, None, None],
            false,
            false,
            [false; 3],
        );
    }
    let holders = fix.map.aura_holders(victim);
    eprintln!(
        "533-samespell-passive-party holders={:?}",
        holders
            .iter()
            .map(|h| (h.spell_id, h.caster))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        holders.len(),
        2,
        "same-spell passive PARTY-involved cross-caster must coexist (oracle :3664); RED pre-fix: 1 holder"
    );
}

/// JEF-533 arm 2 (generic-shape clause, `Unit.cpp:3772-3775`):
/// the rank sub-veto fires on the generic `IsRank` shape, not
/// just chained pairs. Unchained same-family/same-icon pair,
/// weaker newcomer must be BLOCKED. RED pre-fix: displaces.
#[test]
fn probe_533_nostack_veto_generic_shape() {
    let mut stores = trace_stores();
    for (id, bp) in [(91826u32, 10i32), (91827u32, 20i32)] {
        let mut row = base_entry(id, dur_idx(60000));
        row.spell_family_name = 3;
        row.spell_family_flags = 0x1;
        row.spell_icon_id = 999;
        row.spell_visual = 5;
        row.effects[0] = aura_slot(aura_type::MOD_STAT, bp, target::UNIT_CASTER);
        stores.spells.spells.insert(id, row);
    }
    let mut fix = setup_with_stores(stores);
    let victim = fix.guids[0];
    let caster = fix.guids[2];
    let held = fix
        .map
        .stores
        .spells
        .get(91827)
        .cloned()
        .expect("staged held");
    let new = fix
        .map
        .stores
        .spells
        .get(91826)
        .cloned()
        .expect("staged new");
    fix.map.apply_spell_aura(
        caster,
        &held,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    fix.map.apply_spell_aura(
        caster,
        &new,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    let holders = fix.map.aura_holders(victim);
    eprintln!(
        "533-generic-veto holders={:?}",
        holders
            .iter()
            .map(|h| (h.spell_id, h.caster))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        holders
            .iter()
            .map(|h| (h.spell_id, h.caster))
            .collect::<Vec<_>>(),
        vec![(91827, caster)],
        "generic-shape weaker rank must be blocked (oracle :3772-3775); RED pre-fix: displaces"
    );
}
