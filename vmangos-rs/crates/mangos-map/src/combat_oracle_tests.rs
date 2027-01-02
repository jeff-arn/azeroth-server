//! Differential test: Lean combat golden vectors vs the real chance formulas.
//!
//! Lean pilot combat seam, slice 4 (JEF-324/JEF-339). The Lean oracle
//! (`lean/AzerothSpec/CombatGen.lean`, driven as `lake exe oracle
//! combat`) emits one JSON object per line pinning a combat-formula
//! input to the model's output; this test replays every vector through
//! the real Rust code and diffs. The checked-in copy lives at
//! `lean/goldens/combat.jsonl`.
//!
//! No production code is touched: this file (plus its one `#[cfg(test)]`
//! `mod` line) is the whole Rust side, and the oracle is driven
//! exe-over-pipes/JSON only (no `@[extern]` FFI anywhere on this
//! path). The test lives in-crate (not in `tests/`) because most
//! formulas under test are `pub(crate)` with no public getters, and
//! several are private behind `pub(crate)` entries (pinned end-to-end
//! through composed outputs, never reimplemented).
//!
//! Comparison rules, per golden `fn`:
//!
//! * Pure entries (`area_target`, `standing`, `mod_apply`) compare
//!   exactly (bools) or with absolute tolerance `1e-5` (`mod_apply`
//!   `f32` composition; worst screened `f32` error is `3.1e-6`).
//! * `f32`-valued entries (`melee_miss`, `melee_spell_hit`,
//!   `spell_crit_pct`, `spell_mod` scan outputs) compare with absolute
//!   tolerance `1e-4`; their BRANCHES key on integers and are pinned
//!   exactly by boundary fixtures.
//! * Hundredths entries (`magic_hit`) compare by bit-equality against
//!   `hit100 as f32 / 100.0` recomputed in Rust: the golden hundredths
//!   must be exactly what Rust truncated.
//! * Roll entries (`white_outcome`, `melee_spell_outcome`, `dispatch`,
//!   `resist_damage`, `damage_crit`, `heal_crit`, `pushback`) compare
//!   verdicts exactly. Integer rolls (`urand`/`irand`) are matched
//!   exactly by deterministic seed search; `frand01` coins are matched
//!   into golden same-side intervals (margin `>= 0.05pp` from the
//!   threshold). Threshold logic is a step function, so same-side
//!   coins pin it exactly.
//! * Packet-decoded outcomes (`SMSG_ATTACKERSTATEUPDATE`,
//!   `SMSG_SPELL_GO`, damage/heal logs, `SMSG_SPELL_DELAYED`) decode
//!   only the verdict fields the formulas write; every other byte is
//!   ignored.
//!
//! Fixture honesty: spell/aura fixtures travel by table id plus a full
//! field echo; the test rebuilds from its own mirrored tables and
//! asserts the echo matches field-for-field before running. Lean-side
//! precomputed inputs (aura sums, mod sums, binary/AoE verdicts,
//! facing) travel as echoes and are cross-checked against Rust's own
//! sums/observations before verdicts compare. A fixture mismatch fails
//! loudly; it can never silently pass.
//!
//! Named idealizations (model-vs-Rust, all within modeled EXC-CBT-*):
//! * `IDEAL-CBT-BLOCK`: the spell-block player arm
//!   (`(diff * 0.04 * 100.0) as i32` vs `4 * diff`) provably diverges
//!   at 30/121 diffs — but is UNREACHABLE in Rust (player block chance
//!   is a gated read and DRT victims carry no shield or `can_block`
//!   latch, so `can_block` is false and the width is never computed).
//!   Strict vectors use agreeing diffs only; no allowlist vector can
//!   reach the coin.
//! * Excluded by predicate (Rust-unrepresentable, the UNDERFLOW-1
//!   precedent): level-0 casters (U7). Nonzero penetration left this
//!   list when EXC-CBT-6 closed: `resist_damage` vectors carry the
//!   caster 123 holders end to end (`rd-pen*`); `magic_hit` still
//!   fixes penetration at 0 (no pen input on that path yet).
//!
//! Layout: `AZEROTH_GOLDENS` overrides the golden file (default:
//! `lean/goldens/combat.jsonl` beside the workspace root, located via
//! `CARGO_MANIFEST_DIR`). When the oracle binary is present
//! (`AZEROTH_ORACLE_BIN`, default `lean/.lake/build/bin/oracle`) the
//! test additionally re-emits fresh vectors over pipes and requires
//! byte-identical output (emitter stability); otherwise that leg is
//! skipped with a warning unless `AZEROTH_ORACLE_REQUIRED=1`, in
//! which case absence fails.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;

/// Expected golden-vector count. Bump together with the generator.
const EXPECTED_VECTORS: u32 = 989;

/// Absolute tolerance for `f32`-composition outputs.
const ABS_TOL: f64 = 1e-5;

/// Absolute tolerance for `f32` chance outputs.
const CHANCE_TOL: f64 = 1e-4;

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
// missing key or mistyped value fails the vector, never panics.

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

/// Exact rational `{"num": "I", "den": "D"}` (decimal strings).
fn as_rat(val: &Json, what: &str) -> Result<(i128, i128), String> {
    let obj = as_obj(val, what)?;
    let num = as_str(get(obj, "num")?, &format!("{what}.num"))?
        .parse::<i128>()
        .map_err(|err| format!("{what}.num bad integer: {err}"))?;
    let den = as_str(get(obj, "den")?, &format!("{what}.den"))?
        .parse::<i128>()
        .map_err(|err| format!("{what}.den bad integer: {err}"))?;
    if den <= 0 {
        return Err(format!("{what}.den not positive: {den}"));
    }
    Ok((num, den))
}

/// Exact rational to `f32`, asserting exact representability: the
/// golden percent inputs are restricted to `f32`-exact values, so an
/// inexact conversion is emitter drift and fails loudly.
#[allow(clippy::cast_precision_loss)]
fn rat_to_f32_exact((num, den): (i128, i128), what: &str) -> Result<f32, String> {
    let approx = (num as f64) / (den as f64);
    let f = approx as f32;
    // Exactness check in f64 (exact for small ints and halves).
    let back = (f as f64) * (den as f64);
    if (back - num as f64).abs() > 0.0 {
        return Err(format!(
            "{what}={num}/{den} not f32-exact (got {f}); emitter drift"
        ));
    }
    Ok(f)
}

/// `|rust_f32 - lean_rat| <= tol`, with values rendered on failure.
#[allow(clippy::cast_precision_loss)]
fn check_rat_close(ctx: &mut Ctx, id: u32, what: &str, rust: f32, lean: (i128, i128), tol: f64) {
    let exact = (lean.0 as f64) / (lean.1 as f64);
    let err = ((rust as f64) - exact).abs();
    // NaN error must fail (a NaN chance is never "close").
    #[allow(clippy::neg_cmp_op_on_partial_ord)]
    if !(err <= tol) {
        ctx.fail(format!(
            "#{id} {what}: rust {rust} vs lean {}/{}(={exact}) err {err} > {tol}",
            lean.0, lean.1
        ));
    }
}

// Vector context: failures plus pin hits.

struct Ctx {
    failures: Vec<String>,
    pins: BTreeMap<String, u32>,
    /// Seed cache: roll -> seed (search is deterministic; rolls repeat).
    seeds: HashMap<u32, u64>,
    /// Joint cache: (roll, lo bits, hi bits) -> seed.
    joint_seeds: HashMap<(u32, u32, u32), u64>,
    /// Coin cache: (lo bits, hi bits) -> seed with first
    /// `frand01() * 100` in `[lo, hi)`.
    coin_seeds: HashMap<(u32, u32), u64>,
    /// Resist cache: roll -> seed with `frand01()` skipped once then
    /// `irand(0, 99) == roll` (the `school_damage` resist stream).
    resist_seeds: HashMap<u32, u64>,
}

impl Ctx {
    fn fail(&mut self, msg: String) {
        if self.failures.len() < 40 {
            self.failures.push(msg);
        }
    }

    fn hit(&mut self, pin: &str) {
        *self.pins.entry(pin.to_owned()).or_insert(0) += 1;
    }
}

fn vec_tag(id: u32, err: &str) -> String {
    format!("#{id}: {err}")
}

// Fixtures: players, creatures, stores (fresh Map per vector; no
// cross-talk between vectors).

use mangos_db::character_load::{CharacterLoad, CharacterRow};
use mangos_entities::player::{MAX_MONEY_AMOUNT, MaterializeInputs, Player, RestRates};
use mangos_guid::ObjectGuid;
use std::collections::HashMap;
use std::sync::Arc;

use crate::WorldRng;
use crate::map::{Map, MapConfig};
use crate::stores::WorldStores;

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

#[allow(clippy::too_many_arguments)]
fn test_load(guid: u32, level: u8, x: f32, y: f32, z: f32, o: f32) -> CharacterLoad {
    CharacterLoad {
        row: CharacterRow {
            guid,
            account: 42,
            name: format!("Cbt{guid}"),
            race: 1,
            class: 1,
            gender: 0,
            level,
            xp: 0,
            money: 0,
            skin: 1,
            face: 2,
            hair_style: 3,
            hair_color: 4,
            facial_hair: 5,
            bank_bag_slots: 0,
            character_flags: 0,
            position_x: x,
            position_y: y,
            position_z: z,
            map: 0,
            orientation: o,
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
    level: u8,
    x: f32,
    y: f32,
    z: f32,
    o: f32,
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
    Player::materialize(test_load(guid, level, x, y, z, o), &inputs).expect("materialize")
}

/// Empty combat stores; vectors install their own spell/item/creature
/// rows before spawning.
fn empty_stores() -> WorldStores {
    WorldStores::empty()
}

struct Fixture {
    map: Map,
    #[allow(dead_code)]
    infos: mangos_world_data::player_info::PlayerInfos,
}

fn test_map(seed: u64, stores: WorldStores) -> Fixture {
    let infos = test_infos();
    let map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::new(stores),
        WorldRng::from_seed(seed),
    );
    Fixture { map, infos }
}

fn spawn_player(
    fix: &mut Fixture,
    guid: u32,
    level: u8,
    x: f32,
    y: f32,
    z: f32,
    o: f32,
) -> ObjectGuid {
    let player = materialize(guid, level, x, y, z, o, &fix.infos);
    let guid = player.unit.guid();
    let respawns = mangos_world_data::spawn_support::RespawnTimes::default();
    fix.map.add_player(player, &respawns, 0, 0);
    let _ = fix.map.drain_events();
    guid
}

// Pure entries (smoke): direct calls, no fixtures.

fn check_area_target(
    ctx: &mut Ctx,
    id: u32,
    inj: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) {
    let target = match as_u32(get(inj, "target").unwrap(), "target") {
        Ok(t) => t,
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want = match as_bool(get(lean, "area").unwrap(), "area") {
        Ok(b) => b,
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let got = mangos_spells::entry::SpellEntry::is_area_effect_target(target);
    if got != want {
        ctx.fail(vec_tag(
            id,
            &format!("is_area_effect_target({target}): rust {got} vs lean {want}"),
        ));
    }
}

fn check_standing(
    ctx: &mut Ctx,
    id: u32,
    inj: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) {
    let state = match get(inj, "stand_state") {
        Ok(v) => match as_int(v, "stand_state") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    if !(0..=255).contains(&state) {
        return ctx.fail(vec_tag(id, &format!("stand_state {state} out of u8 range")));
    }
    let want = match get(lean, "up") {
        Ok(v) => match as_bool(v, "up") {
            Ok(b) => b,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    // Through a real spawned unit: the same read path
    // `melee_spell_hit_chance` uses.
    let mut fix = test_map(1, empty_stores());
    let guid = spawn_player(&mut fix, 7, 60, -8948.0, -130.0, 83.5, 0.0);
    let entry = fix.map.players.get_mut(&guid).expect("spawned player");
    entry.player.unit.values().set_u32(
        mangos_protocol::update_field_table::offsets::UNIT_FIELD_BYTES_1,
        state as u32,
    );
    let got = fix
        .map
        .unit_base(guid)
        .expect("player base")
        .is_standing_up();
    if got != want {
        ctx.fail(vec_tag(
            id,
            &format!("is_standing_up({state}): rust {got} vs lean {want}"),
        ));
    }
}

fn check_mod_apply(ctx: &mut Ctx, id: u32, inj: &BTreeMap<String, Json>, lean: &Json) {
    let base = match get(inj, "base") {
        Ok(v) => match as_rat(v, "base") {
            Ok(r) => match rat_to_f32_exact(r, "base") {
                Ok(f) => f,
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            },
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let flat = match get(inj, "flat") {
        Ok(v) => match as_i32(v, "flat") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let pct = match get(inj, "pct") {
        Ok(v) => match as_i32(v, "pct") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want = match as_rat(lean, "lean") {
        Ok(r) => r,
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    #[allow(clippy::cast_precision_loss)]
    let got = mangos_spells::spell_mod_apply(base, flat as f32, pct as f32);
    check_rat_close(ctx, id, "spell_mod_apply", got, want, ABS_TOL);
}

// Fixture installation: sources, holders, items, creatures.

use mangos_db::character_load::{InventoryRow, ItemInstanceRow, SkillRow};
use mangos_entities::aura::{AuraEffectState, AuraHolder};
use mangos_movement::movement_info::Position;
use mangos_protocol::update_field_table::offsets;
use mangos_spells::entry::SpellEntry;
use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
use mangos_world_data::item_prototype::ItemPrototype;
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons};

/// Bystander player guid (summoner + broadcast observer).
const BYSTANDER: u32 = 7;
/// Default actor guids.
const CASTER_GUID: u32 = 8;
const VICTIM_GUID: u32 = 9;
/// Test item entry (one per vector; fresh stores each time).
const ITEM_ENTRY: u32 = 80001;
/// Test creature entry.
const CREATURE_ENTRY: u32 = 90001;

/// Creature template entries for the attacker/victim actors.
const ATT_ENTRY: u32 = CREATURE_ENTRY;
const VIC_ENTRY: u32 = CREATURE_ENTRY + 1;
/// Spawn point (shared; melee reach is distance 0).
const PX: f32 = -8948.0;
const PY: f32 = -130.0;
const PZ: f32 = 83.5;

/// Parsed holder spec: (source id, aura, amount, misc).
type HolderSpec = (u32, u32, i32, i32);

fn parse_holders(arr: &[Json], what: &str) -> Result<Vec<HolderSpec>, String> {
    let mut out = Vec::new();
    for (i, item) in arr.iter().enumerate() {
        let obj = as_obj(item, &format!("{what}[{i}]"))?;
        out.push((
            as_u32(get(obj, "src")?, &format!("{what}[{i}].src"))?,
            as_u32(get(obj, "aura")?, &format!("{what}[{i}].aura"))?,
            as_i32(get(obj, "amount")?, &format!("{what}[{i}].amount"))?,
            as_i32(get(obj, "misc")?, &format!("{what}[{i}].misc"))?,
        ));
    }
    Ok(out)
}

/// Parsed aura-source row: (`id`, `eq_class`, `sub_mask`, `inv_mask`, `targets`).
type SourceRow = (u32, i32, u32, u32, u32);

fn parse_sources(arr: &[Json]) -> Result<Vec<SourceRow>, String> {
    let mut out = Vec::new();
    for (i, item) in arr.iter().enumerate() {
        let obj = as_obj(item, &format!("sources[{i}]"))?;
        out.push((
            as_u32(get(obj, "id")?, &format!("sources[{i}].id"))?,
            as_i32(get(obj, "eq_class")?, &format!("sources[{i}].eq_class"))?,
            as_u32(get(obj, "sub_mask")?, &format!("sources[{i}].sub_mask"))?,
            as_u32(get(obj, "inv_mask")?, &format!("sources[{i}].inv_mask"))?,
            as_u32(get(obj, "targets")?, &format!("sources[{i}].targets"))?,
        ));
    }
    Ok(out)
}

/// Install aura-source rows as minimal `SpellEntry`s (fit fields only).
fn install_sources(stores: &mut WorldStores, sources: &[SourceRow]) {
    for (id, eq_class, sub_mask, inv_mask, targets) in sources {
        let spell = SpellEntry {
            id: *id,
            equipped_item_class: *eq_class,
            equipped_item_subclass_mask: *sub_mask,
            equipped_item_inventory_mask: *inv_mask,
            targets: *targets,
            ..Default::default()
        };
        stores.spells.spells.insert(*id, spell);
    }
}

/// Production-shape stat word for a golden intellect: stats are int
/// words (`GetStat` u32->float, `Unit.h:390`); negatives clamp to 0
/// at write like production `set_stat` (goldens integral, den 1).
fn stat_word(intellect: f32) -> u32 {
    #[allow(clippy::cast_possible_truncation)]
    {
        intellect.max(0.0) as u32
    }
}

/// Refresh the maintained spell-crit store after direct plants (the
/// production refresh equivalent: DRT words/holders bypass the aura
/// dispatch, so the store recomputes explicitly before the roll).
fn refresh_spell_crit(map: &mut Map, guid: ObjectGuid) {
    if let Some(unit) = map.unit_base_mut(guid) {
        unit.update_all_spell_crit_chances();
    }
}

/// Install one holder per spec on `guid` (each spec is one effect).
fn install_holders(map: &mut Map, guid: ObjectGuid, specs: &[HolderSpec]) {
    for (src, aura, amount, misc) in specs {
        let mut holder = AuraHolder::new(*src, guid, 60, -1, true, false);
        holder.effects[0] = Some(AuraEffectState {
            aura_type: *aura,
            amount: *amount,
            base_points: 0,
            period_ms: 0,
            periodic_timer: 0,
            periodic_ticks: 0,
            misc_value: *misc,
            mod_charges: 0,
        });
        if guid.is_player() {
            map.unit_base_mut(guid)
                .expect("player base")
                .auras
                .push(holder);
        } else {
            map.creature_mut(guid)
                .expect("creature")
                .unit
                .auras
                .push(holder);
        }
    }
}

/// Install an item prototype and equip it at `slot` (bag 0).
fn install_item(stores: &mut WorldStores, entry: u32, class: u32, sub: u32, inv: u32) {
    let proto = ItemPrototype {
        item_id: entry,
        class,
        subclass: sub,
        inventory_type: inv,
        ..Default::default()
    };
    stores.item_prototypes.insert_for_tests(proto);
}

/// Plant a virtual item on a creature fixture for an equipment
/// slot (15/16/17 → virtual slot 0/1/2): display plus the packed
/// INFO word (class | sub << 8 | inv << 24), mirroring
/// `Creature::SetVirtualItem` (`Creature.cpp:4007-4032`).
/// Unknown slots plant nothing (the Rust gate reads no virtual
/// slot there either).
fn plant_virtual_item(
    fix: &mut Fixture,
    caster: ObjectGuid,
    slot: u32,
    display: u32,
    class: u32,
    sub: u32,
    inv: u32,
) {
    let vs: u16 = match slot {
        15 => 0,
        16 => 1,
        17 => 2,
        _ => return,
    };
    if display > 0 || class > 0 || sub > 0 || inv > 0 {
        fix.map
            .creature_mut(caster)
            .expect("creature for virtual plant")
            .unit
            .values()
            .set_u32(offsets::UNIT_VIRTUAL_ITEM_SLOT_DISPLAY + vs, display);
        fix.map
            .creature_mut(caster)
            .expect("creature for virtual plant")
            .unit
            .values()
            .set_u32(
                offsets::UNIT_VIRTUAL_ITEM_INFO + vs * 2,
                class | (sub << 8) | (inv << 24),
            );
    }
}

fn equip(fix: &mut Fixture, player: ObjectGuid, slot: u8, entry: u32) {
    let row = InventoryRow {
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
            item_guid: 1000 + u32::from(slot),
            item_id: entry,
            generated_loot: 0,
        },
        bag: 0,
        slot,
    };
    fix.map
        .players
        .get_mut(&player)
        .expect("player for equip")
        .player
        .deferred
        .inventory
        .push(row);
}

/// One creature template row: (`entry`, `level`, `type`, `flags_extra`).
type TemplateRow = (u32, u32, u32, u32);

/// Stores with creature template rows (one entry per distinct creature
/// actor; levels are exact since min == max).
fn stores_with_creatures(rows: &[TemplateRow]) -> WorldStores {
    let mut stores = WorldStores::empty();
    let infos: Vec<CreatureInfo> = rows
        .iter()
        .map(|(entry, level, ctype, flags_extra)| CreatureInfo {
            entry: *entry,
            level_min: *level,
            level_max: *level,
            creature_type: *ctype,
            flags_extra: *flags_extra,
            display_id: [100, 0, 0, 0],
            display_probability: [100, 0, 0, 0],
            display_total_probability: 100,
            ..Default::default()
        })
        .collect();
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(infos);
    stores.display_addons =
        DisplayInfoAddons::from_creature_addons_for_tests(vec![CreatureDisplayInfoAddon {
            display_id: 100,
            ..Default::default()
        }]);
    stores
}

/// Stores with the single default creature row (level 60 beast).
fn stores_with_creature(level: u32, ctype: u32, flags_extra: u32) -> WorldStores {
    stores_with_creatures(&[(CREATURE_ENTRY, level, ctype, flags_extra)])
}

/// Immune template row: (`entry`, `level`, `school_mask`, `mech_mask`).
/// Dispatch-only: every other chunk uses immunity-free templates.
fn stores_with_immune(rows: &[(u32, u32, u32, u32)]) -> WorldStores {
    let mut stores = WorldStores::empty();
    let infos: Vec<CreatureInfo> = rows
        .iter()
        .map(|(entry, level, school_mask, mech_mask)| CreatureInfo {
            entry: *entry,
            level_min: *level,
            level_max: *level,
            creature_type: 1,
            display_id: [100, 0, 0, 0],
            display_probability: [100, 0, 0, 0],
            display_total_probability: 100,
            school_immune_mask: *school_mask,
            mechanic_immune_mask: *mech_mask,
            ..Default::default()
        })
        .collect();
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(infos);
    stores.display_addons =
        DisplayInfoAddons::from_creature_addons_for_tests(vec![CreatureDisplayInfoAddon {
            display_id: 100,
            ..Default::default()
        }]);
    stores
}

fn spawn_creature(
    fix: &mut Fixture,
    entry: u32,
    summoner: ObjectGuid,
    x: f32,
    y: f32,
    z: f32,
    o: f32,
) -> ObjectGuid {
    let pos = Position { x, y, z, o };
    fix.map
        .summon_creature(entry, pos, summoner, 0, 0)
        .expect("summon creature")
}

/// Spawn one actor of the golden kind at the shared spawn point.
/// Creature actors summon from `entry` (installed by the caller).
#[allow(clippy::too_many_arguments)]
fn spawn_actor(
    fix: &mut Fixture,
    summoner: ObjectGuid,
    guid: u32,
    level: u8,
    is_player: bool,
    entry: u32,
    x: f32,
    y: f32,
    z: f32,
    o: f32,
) -> ObjectGuid {
    if is_player {
        spawn_player(fix, guid, level, x, y, z, o)
    } else {
        spawn_creature(fix, entry, summoner, x, y, z, o)
    }
}

fn aura_sum(map: &Map, guid: ObjectGuid, aura: u32, mask: Option<i32>) -> i32 {
    map.total_aura_modifier(guid, aura, mask)
}

/// Unarmed skill id (`SKILL_UNARMED`, `SharedDefines.h:986`): the
/// JEF-519 plant target — probe/fixture attackers equip no weapon,
/// so the main-hand read falls back here.
const UNARMED_SKILL: u32 = 162;

/// Swords skill id (subclass 7 proficiency): the JEF-519 off-hand
/// plant target for the dual-wield miss fixture.
const SWORDS_SKILL: u32 = 43;

/// Defense skill id (`SKILL_DEFENSE`, `SharedDefines.h:960`): the
/// JEF-502 plant target — victim defense for player victims.
const DEFENSE_SKILL: u32 = 95;

/// `CREATURE_STATIC_FLAG_NO_DEFENSE` (`CreatureDefines.h:113`):
/// JEF-502 — victim defense reads zero.
const STATIC_FLAG_NO_DEFENSE: u32 = 0x0000_4000;

/// JEF-519: read the golden attacker weapon skill (`att_skill`),
/// defaulting to the level maxima on every old vector (the key is
/// absent there — old vectors stay byte-identical).
macro_rules! req_att_skill {
    ($ctx:expr, $id:expr, $inj:expr, $att_lvl:expr) => {
        match get($inj, "att_skill") {
            Ok(v) => match as_u32(v, "att_skill") {
                Ok(n) => n,
                Err(err) => return $ctx.fail(vec_tag($id, &err)),
            },
            Err(_) => $att_lvl * 5,
        }
    };
}

/// JEF-519: plant the golden attacker weapon skill on a player
/// attacker with no weapon equipped (main-hand unarmed fallback).
/// Creature attackers read the level maxima and plant nothing.
fn plant_attacker_skill(fix: &mut Fixture, attacker: ObjectGuid, att_skill: u32, att_lvl: u32) {
    if !attacker.is_player() {
        return;
    }
    fix.map
        .players
        .get_mut(&attacker)
        .expect("attacker player")
        .player
        .deferred
        .skills
        .push(SkillRow {
            skill: UNARMED_SKILL,
            value: att_skill,
            max: att_lvl * 5,
        });
}

/// JEF-502: preserve the pre-defense collapse in older probe
/// scenes — plant level-max defense (value = max = level * 5) on
/// a player victim. Golden drivers use `plant_victim_defense`
/// instead.
fn plant_max_defense(fix: &mut Fixture, victim: ObjectGuid, vic_lvl: u32) {
    fix.map
        .players
        .get_mut(&victim)
        .expect("victim player")
        .player
        .deferred
        .skills
        .push(SkillRow {
            skill: DEFENSE_SKILL,
            value: vic_lvl * 5,
            max: vic_lvl * 5,
        });
}

/// JEF-502: plant the golden victim defense (`vic_def`, defaulting
/// to the level maxima on every old vector — the key is absent
/// there, old vectors stay byte-identical). Player victims get a
/// defense row (value = `vic_def`, max = level maxima, so the `PvP`
/// arm keeps reading max); creature victims plant nothing (level
/// maxima, boss-aware) unless `vic_no_defense` sets the
/// `NO_DEFENSE` static flag. Returns true when the vector fails.
/// A `vic_def` value on a creature victim, or the flag on a player
/// victim, is an extraction breach.
fn plant_victim_defense(
    ctx: &mut Ctx,
    id: u32,
    fix: &mut Fixture,
    inj: &BTreeMap<String, Json>,
    victim: ObjectGuid,
    vic_lvl: u32,
    vic_player: bool,
) -> bool {
    let vic_def = match get(inj, "vic_def") {
        Ok(v) => match as_u32(v, "vic_def") {
            Ok(n) => Some(n),
            Err(err) => {
                ctx.fail(vec_tag(id, &err));
                return true;
            }
        },
        Err(_) => None,
    };
    let vic_no_defense = match get(inj, "vic_no_defense") {
        Ok(v) => match as_bool(v, "vic_no_defense") {
            Ok(b) => b,
            Err(err) => {
                ctx.fail(vec_tag(id, &err));
                return true;
            }
        },
        Err(_) => false,
    };
    if vic_def.is_some() && !vic_player && !vic_no_defense {
        ctx.fail(vec_tag(
            id,
            "vic_def on creature victim (extraction breach)",
        ));
        return true;
    }
    if vic_no_defense && vic_player {
        ctx.fail(vec_tag(
            id,
            "vic_no_defense on player victim (extraction breach)",
        ));
        return true;
    }
    if vic_player {
        fix.map
            .players
            .get_mut(&victim)
            .expect("victim player")
            .player
            .deferred
            .skills
            .push(SkillRow {
                skill: DEFENSE_SKILL,
                value: vic_def.unwrap_or(vic_lvl * 5),
                max: vic_lvl * 5,
            });
    } else if vic_no_defense {
        fix.map
            .creature_mut(victim)
            .expect("victim creature")
            .info
            .static_flags1 = STATIC_FLAG_NO_DEFENSE;
    }
    false
}

// Entries: weapon fit, swing hit, resist read, melee miss.

#[allow(clippy::too_many_lines)]
fn check_weapon_fit(
    ctx: &mut Ctx,
    id: u32,
    inj: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) {
    macro_rules! req {
        ($key:expr, $conv:ident) => {
            match get(inj, $key) {
                Ok(v) => match $conv(v, $key) {
                    Ok(x) => x,
                    Err(err) => return ctx.fail(vec_tag(id, &err)),
                },
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            }
        };
    }
    let caster_player: bool = match get(inj, "caster_player") {
        Ok(v) => match as_bool(v, "caster_player") {
            Ok(b) => b,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let eq_class: i32 = req!("eq_class", as_i32);
    let sub_mask: u32 = req!("sub_mask", as_u32);
    let inv_mask: u32 = req!("inv_mask", as_u32);
    let targets: u32 = req!("targets", as_u32);
    let slot: u32 = req!("slot", as_u32);
    let has_item = match get(inj, "has_item") {
        Ok(v) => match as_bool(v, "has_item") {
            Ok(b) => b,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let item_class: i32 = req!("item_class", as_i32);
    let item_sub: u32 = req!("item_sub", as_u32);
    let item_inv: u32 = req!("item_inv", as_u32);
    let virt_display: u32 = req!("virt_display", as_u32);
    let virt_class: u32 = req!("virt_class", as_u32);
    let virt_sub: u32 = req!("virt_sub", as_u32);
    let virt_inv: u32 = req!("virt_inv", as_u32);
    let want = match get(lean, "fits") {
        Ok(v) => match as_bool(v, "fits") {
            Ok(b) => b,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    if slot > 255 {
        return ctx.fail(vec_tag(id, &format!("slot {slot} out of u8 range")));
    }
    let mut stores = stores_with_creature(60, 1, 0);
    if has_item {
        if item_class < 0 || item_sub > 255 || item_inv > 255 {
            return ctx.fail(vec_tag(id, "item fields out of range"));
        }
        install_item(
            &mut stores,
            ITEM_ENTRY,
            item_class as u32,
            item_sub,
            item_inv,
        );
    }
    let mut fix = test_map(u64::from(id) + 1, stores);
    let bystander = spawn_player(&mut fix, BYSTANDER, 60, PX, PY, PZ, 0.0);
    let caster = spawn_actor(
        &mut fix,
        bystander,
        CASTER_GUID,
        60,
        caster_player,
        CREATURE_ENTRY,
        PX,
        PY,
        PZ,
        0.0,
    );
    if has_item {
        if !caster_player {
            return ctx.fail(vec_tag(id, "creature caster with item (extraction breach)"));
        }
        equip(&mut fix, caster, slot as u8, ITEM_ENTRY);
    }
    if !caster_player {
        plant_virtual_item(
            &mut fix,
            caster,
            slot,
            virt_display,
            virt_class,
            virt_sub,
            virt_inv,
        );
    }
    let source = SpellEntry {
        id: 71001,
        equipped_item_class: eq_class,
        equipped_item_subclass_mask: sub_mask,
        equipped_item_inventory_mask: inv_mask,
        targets,
        ..Default::default()
    };
    let got = fix.map.equipped_weapon_fits(caster, &source, slot as u8);
    if got != want {
        ctx.fail(vec_tag(
            id,
            &format!("equipped_weapon_fits: rust {got} vs lean {want}"),
        ));
    }
}

#[allow(clippy::too_many_lines)]
fn check_swing_hit(
    ctx: &mut Ctx,
    id: u32,
    inj: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) {
    let caster_player = match get(inj, "caster_player") {
        Ok(v) => match as_bool(v, "caster_player") {
            Ok(b) => b,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let slot = match get(inj, "slot") {
        Ok(v) => match as_u32(v, "slot") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let holders = match get(inj, "holders") {
        Ok(v) => match as_arr(v, "holders") {
            Ok(items) => match parse_holders(items, "holders") {
                Ok(h) => h,
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            },
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let sources = match get(inj, "sources") {
        Ok(v) => match as_arr(v, "sources") {
            Ok(items) => match parse_sources(items) {
                Ok(s) => s,
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            },
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let has_item = match get(inj, "has_item") {
        Ok(v) => match as_bool(v, "has_item") {
            Ok(b) => b,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let item_class = match get(inj, "item_class") {
        Ok(v) => match as_i32(v, "item_class") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let item_sub = match get(inj, "item_sub") {
        Ok(v) => match as_u32(v, "item_sub") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let item_inv = match get(inj, "item_inv") {
        Ok(v) => match as_u32(v, "item_inv") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let virt_display = match get(inj, "virt_display") {
        Ok(v) => match as_u32(v, "virt_display") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let virt_class = match get(inj, "virt_class") {
        Ok(v) => match as_u32(v, "virt_class") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let virt_sub = match get(inj, "virt_sub") {
        Ok(v) => match as_u32(v, "virt_sub") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let virt_inv = match get(inj, "virt_inv") {
        Ok(v) => match as_u32(v, "virt_inv") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_auras = match get(lean, "auras") {
        Ok(v) => match as_arr(v, "auras") {
            Ok(items) => items.clone(),
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_bonus = match get(lean, "bonus") {
        Ok(v) => match as_i32(v, "bonus") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    if slot != 15 && slot != 16 {
        return ctx.fail(vec_tag(
            id,
            &format!("slot {slot} not white-swing reachable"),
        ));
    }
    let mut stores = stores_with_creature(60, 1, 0);
    install_sources(&mut stores, &sources);
    if has_item {
        install_item(
            &mut stores,
            ITEM_ENTRY,
            item_class as u32,
            item_sub,
            item_inv,
        );
    }
    let mut fix = test_map(u64::from(id) + 1, stores);
    let bystander = spawn_player(&mut fix, BYSTANDER, 60, PX, PY, PZ, 0.0);
    let caster = spawn_actor(
        &mut fix,
        bystander,
        CASTER_GUID,
        60,
        caster_player,
        CREATURE_ENTRY,
        PX,
        PY,
        PZ,
        0.0,
    );
    install_holders(&mut fix.map, caster, &holders);
    if has_item {
        if !caster_player {
            return ctx.fail(vec_tag(id, "creature caster with item (extraction breach)"));
        }
        equip(&mut fix, caster, slot as u8, ITEM_ENTRY);
    }
    if !caster_player {
        plant_virtual_item(
            &mut fix,
            caster,
            slot,
            virt_display,
            virt_class,
            virt_sub,
            virt_inv,
        );
    }
    // Per-holder fit cross-check: the golden verdicts must match Rust's
    // own gate before the sums compare.
    let hit_holders: Vec<&HolderSpec> = holders.iter().filter(|h| h.1 == 54).collect();
    if hit_holders.len() != want_auras.len() {
        return ctx.fail(vec_tag(
            id,
            &format!(
                "aura-54 holder count {} != golden auras {}",
                hit_holders.len(),
                want_auras.len()
            ),
        ));
    }
    for (i, holder) in hit_holders.iter().enumerate() {
        let want_obj = match as_obj(&want_auras[i], "auras[i]") {
            Ok(o) => o,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        };
        let want_fits = match get(want_obj, "fits") {
            Ok(v) => match as_bool(v, "fits") {
                Ok(b) => b,
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            },
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        };
        let source = fix
            .map
            .stores
            .spells
            .get(holder.0)
            .unwrap_or_else(|| panic!("source {} installed", holder.0))
            .clone();
        let got_fits = fix.map.equipped_weapon_fits(caster, &source, slot as u8);
        if got_fits != want_fits {
            ctx.fail(vec_tag(
                id,
                &format!("holder {i} fits: rust {got_fits} vs lean {want_fits}"),
            ));
        }
    }
    let offhand = slot == 16;
    let got_bonus = fix.map.white_swing_hit_chance(caster, offhand);
    if got_bonus != want_bonus {
        ctx.fail(vec_tag(
            id,
            &format!("white_swing_hit_chance: rust {got_bonus} vs lean {want_bonus}"),
        ));
    }
}

fn check_resist_read(
    ctx: &mut Ctx,
    id: u32,
    inj: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) {
    let school = match get(inj, "school") {
        Ok(v) => match as_u32(v, "school") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let field = match get(inj, "field") {
        Ok(v) => match as_i32(v, "field") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let holders = match get(inj, "holders") {
        Ok(v) => match as_arr(v, "holders") {
            Ok(items) => match parse_holders(items, "holders") {
                Ok(h) => h,
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            },
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_sum = match get(lean, "aura_sum") {
        Ok(v) => match as_i32(v, "aura_sum") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_res = match get(lean, "res") {
        Ok(v) => match as_i32(v, "res") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    if school > 6 {
        return ctx.fail(vec_tag(id, &format!("school {school} out of range")));
    }
    let mut fix = test_map(u64::from(id) + 1, stores_with_creature(60, 1, 0));
    let guid = spawn_player(&mut fix, BYSTANDER, 60, PX, PY, PZ, 0.0);
    install_holders(&mut fix.map, guid, &holders);
    let entry = fix.map.players.get_mut(&guid).expect("spawned player");
    entry.player.unit.values().set_u32(
        offsets::UNIT_FIELD_RESISTANCES + school as u16,
        field as u32,
    );
    let got_sum = aura_sum(
        &fix.map,
        guid,
        mangos_spells::defines::aura::MOD_RESISTANCE,
        Some(1i32 << school),
    );
    if got_sum != want_sum {
        ctx.fail(vec_tag(
            id,
            &format!("aura-22 masked sum: rust {got_sum} vs lean {want_sum}"),
        ));
    }
    let got_res = fix.map.unit_resistance(guid, school);
    if got_res != want_res {
        ctx.fail(vec_tag(
            id,
            &format!("unit_resistance: rust {got_res} vs lean {want_res}"),
        ));
    }
}

#[allow(clippy::too_many_lines)]
fn check_melee_miss(
    ctx: &mut Ctx,
    id: u32,
    inj: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) {
    let att_lvl = match get(inj, "att_lvl") {
        Ok(v) => match as_u32(v, "att_lvl") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let vic_lvl = match get(inj, "vic_lvl") {
        Ok(v) => match as_u32(v, "vic_lvl") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let vic_player = match get(inj, "vic_player") {
        Ok(v) => match as_bool(v, "vic_player") {
            Ok(b) => b,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let att_player = match get(inj, "att_player") {
        Ok(v) => match as_bool(v, "att_player") {
            Ok(b) => b,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let dual = match get(inj, "dual") {
        Ok(v) => match as_bool(v, "dual") {
            Ok(b) => b,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let offhand = match get(inj, "offhand") {
        Ok(v) => match as_bool(v, "offhand") {
            Ok(b) => b,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let vic_boss = match get(inj, "vic_boss") {
        Ok(v) => match as_bool(v, "vic_boss") {
            Ok(b) => b,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let hit_holders = match get(inj, "hit_holders") {
        Ok(v) => match as_arr(v, "hit_holders") {
            Ok(items) => match parse_holders(items, "hit_holders") {
                Ok(h) => h,
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            },
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let sources = match get(inj, "sources") {
        Ok(v) => match as_arr(v, "sources") {
            Ok(items) => match parse_sources(items) {
                Ok(s) => s,
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            },
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let vic184_holders = match get(inj, "vic184_holders") {
        Ok(v) => match as_arr(v, "vic184_holders") {
            Ok(items) => match parse_holders(items, "vic184_holders") {
                Ok(h) => h,
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            },
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_miss = match get(lean, "miss") {
        Ok(v) => match as_rat(v, "miss") {
            Ok(r) => r,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_bonus = match get(lean, "weapon_bonus") {
        Ok(v) => match as_i32(v, "weapon_bonus") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_184 = match get(lean, "vic184") {
        Ok(v) => match as_i32(v, "vic184") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    if !(1..=60).contains(&att_lvl) || !(1..=60).contains(&vic_lvl) {
        return ctx.fail(vec_tag(id, "level out of 1..60 range"));
    }
    if dual && !att_player {
        return ctx.fail(vec_tag(
            id,
            "dual with creature attacker (extraction breach)",
        ));
    }
    if vic_boss && vic_player {
        return ctx.fail(vec_tag(
            id,
            "boss victim must be a creature (extraction breach)",
        ));
    }
    // One template entry per creature actor (exact levels; JEF-503:
    // world-boss victims carry rank 3 so `is_world_boss` fires).
    // Rank 3 = `CREATURE_ELITE_WORLDBOSS` (`CreatureDefines.h:93`).
    let mut infos: Vec<CreatureInfo> = Vec::new();
    if !att_player {
        infos.push(CreatureInfo {
            entry: ATT_ENTRY,
            level_min: att_lvl,
            level_max: att_lvl,
            creature_type: 1,
            flags_extra: 0,
            display_id: [100, 0, 0, 0],
            display_probability: [100, 0, 0, 0],
            display_total_probability: 100,
            ..Default::default()
        });
    }
    if !vic_player {
        infos.push(CreatureInfo {
            entry: VIC_ENTRY,
            level_min: vic_lvl,
            level_max: vic_lvl,
            creature_type: 1,
            flags_extra: 0,
            rank: if vic_boss { 3 } else { 0 },
            display_id: [100, 0, 0, 0],
            display_probability: [100, 0, 0, 0],
            display_total_probability: 100,
            ..Default::default()
        });
    }
    let mut stores = WorldStores::empty();
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(infos);
    stores.display_addons =
        DisplayInfoAddons::from_creature_addons_for_tests(vec![CreatureDisplayInfoAddon {
            display_id: 100,
            ..Default::default()
        }]);
    install_sources(&mut stores, &sources);
    if att_player && offhand {
        // Dual-wield off-hand fixture: equip a real sword so the
        // off-hand read has a proficiency skill (JEF-519); the
        // vector keeps testing the +19 penalty at maxima.
        install_item(&mut stores, ITEM_ENTRY, 2, 7, 13);
    }
    let mut fix = test_map(u64::from(id) + 1, stores);
    let bystander = spawn_player(&mut fix, BYSTANDER, 60, PX, PY, PZ, 0.0);
    let attacker = spawn_actor(
        &mut fix,
        bystander,
        CASTER_GUID,
        att_lvl as u8,
        att_player,
        ATT_ENTRY,
        PX,
        PY,
        PZ,
        0.0,
    );
    let victim = spawn_actor(
        &mut fix,
        bystander,
        VICTIM_GUID,
        vic_lvl as u8,
        vic_player,
        VIC_ENTRY,
        PX,
        PY,
        PZ,
        0.0,
    );
    let att_skill = req_att_skill!(ctx, id, inj, att_lvl);
    if att_player && offhand {
        equip(&mut fix, attacker, 16, ITEM_ENTRY);
        let stores = fix.map.stores.clone();
        fix.map
            .players
            .get_mut(&attacker)
            .expect("attacker")
            .player
            .refresh_equipped_bonuses(Some(&stores.item_prototypes));
        fix.map
            .players
            .get_mut(&attacker)
            .expect("attacker")
            .player
            .deferred
            .skills
            .push(SkillRow {
                skill: SWORDS_SKILL,
                value: att_skill,
                max: att_lvl * 5,
            });
    } else {
        plant_attacker_skill(&mut fix, attacker, att_skill, att_lvl);
    }
    install_holders(&mut fix.map, attacker, &hit_holders);
    install_holders(&mut fix.map, victim, &vic184_holders);
    if dual {
        fix.map
            .players
            .get_mut(&attacker)
            .expect("dual attacker is a player")
            .player
            .has_offhand_weapon = true;
    }
    // JEF-502: victim defense (default maxima keep old vectors).
    if plant_victim_defense(ctx, id, &mut fix, inj, victim, vic_lvl, vic_player) {
        return;
    }
    let got_bonus = fix.map.white_swing_hit_chance(attacker, offhand);
    if got_bonus != want_bonus {
        ctx.fail(vec_tag(
            id,
            &format!("weapon hit bonus: rust {got_bonus} vs lean {want_bonus}"),
        ));
    }
    let got_184 = aura_sum(
        &fix.map,
        victim,
        mangos_spells::defines::aura::MOD_ATTACKER_MELEE_HIT_CHANCE,
        None,
    );
    if got_184 != want_184 {
        ctx.fail(vec_tag(
            id,
            &format!("victim 184 sum: rust {got_184} vs lean {want_184}"),
        ));
    }
    let got_miss = fix.map.melee_miss_chance(attacker, victim, offhand);
    check_rat_close(
        ctx,
        id,
        "melee_miss_chance",
        got_miss,
        want_miss,
        CHANCE_TOL,
    );
}

// Roll control: deterministic seed search over `WorldRng`.
// Golden integer rolls are matched EXACTLY (urand/irand domains are
// small); `frand01` coins are matched into golden same-side intervals.
// Search order is fixed (0 upward), so the first match wins and the
// test is deterministic.

use mangos_entities::creature::SpawnRng;

/// Find a seed whose first `urand(0, 9999)` draw equals `roll`
/// (cached: the search is deterministic and rolls repeat across
/// vectors sharing a fixture family).
fn find_seed_for_urand(ctx: &mut Ctx, roll: u32) -> Result<u64, String> {
    if let Some(seed) = ctx.seeds.get(&roll) {
        return Ok(*seed);
    }
    for seed in 0..2_000_000u64 {
        let mut mirror = WorldRng::from_seed(seed);
        if mirror.urand(0, 9999) == roll {
            ctx.seeds.insert(roll, seed);
            return Ok(seed);
        }
    }
    Err(format!("no urand seed for roll {roll} within cap"))
}

// Packet decoding: `SMSG_ATTACKERSTATEUPDATE` verdict fields.

use mangos_protocol::opcode_table::opcode_id as op;

fn skip_packed_guid(body: &[u8], mut at: usize) -> Result<usize, String> {
    if at >= body.len() {
        return Err("packet truncated at guid mask".to_owned());
    }
    let mask = body[at];
    at += 1;
    at += mask.count_ones() as usize;
    if at > body.len() {
        return Err("packet truncated in guid bytes".to_owned());
    }
    Ok(at)
}

fn read_u32_le(body: &[u8], at: usize, what: &str) -> Result<u32, String> {
    body.get(at..at + 4)
        .and_then(|w| <[u8; 4]>::try_from(w).ok())
        .map(u32::from_le_bytes)
        .ok_or_else(|| format!("packet truncated at {what}"))
}

fn read_u16_le(body: &[u8], at: usize, what: &str) -> Result<u16, String> {
    body.get(at..at + 2)
        .and_then(|w| <[u8; 2]>::try_from(w).ok())
        .map(u16::from_le_bytes)
        .ok_or_else(|| format!("packet truncated at {what}"))
}

fn read_u64_le(body: &[u8], at: usize, what: &str) -> Result<u64, String> {
    body.get(at..at + 8)
        .and_then(|w| <[u8; 8]>::try_from(w).ok())
        .map(u64::from_le_bytes)
        .ok_or_else(|| format!("packet truncated at {what}"))
}

/// Decode `(spell_id, hit guids, (guid, miss, reflect?))` from a
/// `SMSG_SPELL_GO` body (target bytes and ammo tail ignored).
/// `(spell id, hit guids, (guid, miss, reflect?))`.
type GoDecoded = (u32, Vec<u64>, Vec<(u64, u8, Option<u8>)>);

fn decode_spell_go(body: &[u8]) -> Result<GoDecoded, String> {
    let mut at = 0;
    at = skip_packed_guid(body, at)?;
    at = skip_packed_guid(body, at)?;
    let spell_id = read_u32_le(body, at, "go spell")?;
    at += 4;
    let _flags = read_u16_le(body, at, "go flags")?;
    at += 2;
    let hit_count = *body
        .get(at)
        .ok_or_else(|| "packet truncated at go hitcount".to_owned())?;
    at += 1;
    let mut hits = Vec::new();
    for _ in 0..hit_count {
        hits.push(read_u64_le(body, at, "go hit")?);
        at += 8;
    }
    let miss_count = *body
        .get(at)
        .ok_or_else(|| "packet truncated at go misscount".to_owned())?;
    at += 1;
    let mut misses = Vec::new();
    for _ in 0..miss_count {
        let guid = read_u64_le(body, at, "go miss guid")?;
        at += 8;
        let miss = *body
            .get(at)
            .ok_or_else(|| "packet truncated at go miss byte".to_owned())?;
        at += 1;
        let reflect = if miss == crate::spells::SPELL_MISS_REFLECT {
            let byte = *body
                .get(at)
                .ok_or_else(|| "packet truncated at go reflect byte".to_owned())?;
            at += 1;
            Some(byte)
        } else {
            None
        };
        misses.push((guid, miss, reflect));
    }
    Ok((spell_id, hits, misses))
}

/// Decode `(spell_id, amount, crit)` from an `SMSG_SPELLHEALLOG`
/// body (victim/caster guids skipped).
type HealLogDecoded = (u32, u32, bool);

fn decode_spell_heal_log(body: &[u8]) -> Result<HealLogDecoded, String> {
    let mut at = 0;
    at = skip_packed_guid(body, at)?;
    at = skip_packed_guid(body, at)?;
    let spell_id = read_u32_le(body, at, "heal spell")?;
    at += 4;
    let amount = read_u32_le(body, at, "heal amount")?;
    at += 4;
    let crit = *body
        .get(at)
        .ok_or_else(|| "packet truncated at heal crit".to_owned())?;
    if crit > 1 {
        return Err(format!("heal crit byte {crit} not 0/1"));
    }
    Ok((spell_id, amount, crit == 1))
}

/// Decode `(hit_info, victim_state, blocked_amount)` from an
/// attacker-state body (all other bytes ignored).
fn decode_attacker_state(body: &[u8]) -> Result<(u32, u32, u32), String> {
    let hit_info = read_u32_le(body, 0, "hit_info")?;
    let mut at = 4;
    at = skip_packed_guid(body, at)?;
    at = skip_packed_guid(body, at)?;
    // u32 damage, u8 count, u32 school, f32 damage, u32 damage,
    // u32 absorb, u32 resist, then victim_state.
    let state_at = at + 4 + 1 + 4 + 4 + 4 + 4 + 4;
    let victim_state = read_u32_le(body, state_at, "victim_state")?;
    let blocked = read_u32_le(body, state_at + 12, "blocked")?;
    Ok((hit_info, victim_state, blocked))
}

const HITINFO_MISS: u32 = 0x10;
const HITINFO_CRITICALHIT: u32 = 0x80;
const HITINFO_GLANCING: u32 = 0x4000;
const HITINFO_CRUSHING: u32 = 0x8000;
const VICTIMSTATE_UNAFFECTED: u32 = 0;
const VICTIMSTATE_NORMAL: u32 = 1;
const VICTIMSTATE_DODGE: u32 = 2;
const VICTIMSTATE_PARRY: u32 = 3;
const VICTIMSTATE_BLOCKS: u32 = 5;
const VICTIMSTATE_EVADES: u32 = 6;

fn outcome_from_packet(
    hit_info: u32,
    victim_state: u32,
    blocked: u32,
) -> Result<&'static str, String> {
    if victim_state == VICTIMSTATE_EVADES && hit_info & HITINFO_MISS != 0 {
        return Ok("evade");
    }
    if victim_state == VICTIMSTATE_UNAFFECTED && hit_info & HITINFO_MISS != 0 {
        return Ok("miss");
    }
    if victim_state == VICTIMSTATE_DODGE {
        return Ok("dodge");
    }
    if victim_state == VICTIMSTATE_PARRY {
        return Ok("parry");
    }
    if hit_info & HITINFO_GLANCING != 0 {
        return Ok("glancing");
    }
    if hit_info & HITINFO_CRUSHING != 0 {
        return Ok("crushing");
    }
    if hit_info & HITINFO_CRITICALHIT != 0 {
        return Ok("crit");
    }
    if victim_state == VICTIMSTATE_BLOCKS {
        return Ok("block");
    }
    if victim_state == VICTIMSTATE_NORMAL && blocked == 0 {
        return Ok("normal");
    }
    Err(format!(
        "undecodable attacker-state: hit_info {hit_info:#x} state {victim_state} blocked {blocked}"
    ))
}

// Entry: white outcome (end-to-end through `update_melee_attacking`).

use crate::map::MapEvent;
use crate::spells::{ActiveCast, CastTarget};

/// Fabricated in-flight cast (marks the victim "casting" for the
/// avoidance zeroes; timers/effects never run).
fn fabricated_cast(spell_id: u32, caster: ObjectGuid) -> ActiveCast {
    ActiveCast {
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
        position: Position {
            x: PX,
            y: PY,
            z: PZ,
            o: 0.0,
        },
        original_caster: None,
    }
}

#[allow(clippy::too_many_lines)]
fn check_white_outcome(
    ctx: &mut Ctx,
    id: u32,
    inj: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) {
    macro_rules! req_bool {
        ($key:expr) => {
            match get(inj, $key) {
                Ok(v) => match as_bool(v, $key) {
                    Ok(b) => b,
                    Err(err) => return ctx.fail(vec_tag(id, &err)),
                },
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            }
        };
    }
    macro_rules! req_u32 {
        ($key:expr) => {
            match get(inj, $key) {
                Ok(v) => match as_u32(v, $key) {
                    Ok(n) => n,
                    Err(err) => return ctx.fail(vec_tag(id, &err)),
                },
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            }
        };
    }
    macro_rules! req_rat {
        ($key:expr) => {
            match get(inj, $key) {
                Ok(v) => match as_rat(v, $key) {
                    Ok(r) => r,
                    Err(err) => return ctx.fail(vec_tag(id, &err)),
                },
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            }
        };
    }
    let att_player: bool = req_bool!("att_player");
    let att_lvl = req_u32!("att_lvl");
    let att_school = req_u32!("att_school");
    let att_pet: bool = req_bool!("att_pet");
    // JEF-513: attacker crushing flags (template bits; players
    // never carry them, pets only via the managed-pet path).
    let att_always_crush: bool = req_bool!("att_always_crush");
    let att_no_crushing: bool = req_bool!("att_no_crushing");
    let vic_player: bool = req_bool!("vic_player");
    let vic_lvl = req_u32!("vic_lvl");
    let vic_flags = req_u32!("vic_flags");
    let vic_ctype = req_u32!("vic_ctype");
    let vic_pet: bool = req_bool!("vic_pet");
    let vic_sitting: bool = req_bool!("vic_sitting");
    let vic_behind: bool = req_bool!("vic_behind");
    let evading: bool = req_bool!("evading");
    let casting: bool = req_bool!("casting");
    // JEF-510: stunned victims read 0 on every avoidance
    // (`Unit.cpp:2691-2775`); the stun bit rides the shared
    // unit state (`UNIT_STATE_STUNNED`), planted below.
    // `UNIT_STATE_PENDING_STUNNED` has no Rust counterpart
    // (named residual, not staged).
    let vic_stunned: bool = req_bool!("vic_stunned");
    let dual: bool = req_bool!("dual");
    let dodge = req_rat!("dodge");
    let parry = req_rat!("parry");
    let crit = req_rat!("crit");
    let vic_str = req_u32!("vic_str");
    let roll = req_u32!("roll");
    let hit_holders = match get(inj, "hit_holders") {
        Ok(v) => match as_arr(v, "hit_holders") {
            Ok(items) => match parse_holders(items, "hit_holders") {
                Ok(h) => h,
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            },
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let sources = match get(inj, "sources") {
        Ok(v) => match as_arr(v, "sources") {
            Ok(items) => match parse_sources(items) {
                Ok(s) => s,
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            },
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let vic184_holders = match get(inj, "vic184_holders") {
        Ok(v) => match as_arr(v, "vic184_holders") {
            Ok(items) => match parse_holders(items, "vic184_holders") {
                Ok(h) => h,
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            },
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    // JEF-510: creature avoidance auras (`MOD_DODGE/PARRY/BLOCK_PERCENT`,
    // auras 49/47/51; `Unit.cpp:2691-2775`). Installed on the victim
    // like the 184 holders; the DRT cross-check is self-pinning (a
    // wrong aura id would not move the band the Lean side predicts).
    let dodge_holders = match get(inj, "dodge_holders") {
        Ok(v) => match as_arr(v, "dodge_holders") {
            Ok(items) => match parse_holders(items, "dodge_holders") {
                Ok(h) => h,
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            },
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let parry_holders = match get(inj, "parry_holders") {
        Ok(v) => match as_arr(v, "parry_holders") {
            Ok(items) => match parse_holders(items, "parry_holders") {
                Ok(h) => h,
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            },
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let block_holders = match get(inj, "block_holders") {
        Ok(v) => match as_arr(v, "block_holders") {
            Ok(items) => match parse_holders(items, "block_holders") {
                Ok(h) => h,
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            },
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_miss = match get(lean, "miss") {
        Ok(v) => match as_rat(v, "miss") {
            Ok(r) => r,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_outcome = match get(lean, "outcome") {
        Ok(v) => match as_str(v, "outcome") {
            Ok(s) => s.to_owned(),
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    if roll > 9999 {
        return ctx.fail(vec_tag(id, &format!("roll {roll} out of range")));
    }
    if dual && !att_player {
        return ctx.fail(vec_tag(
            id,
            "dual with creature attacker (extraction breach)",
        ));
    }
    let dodge_f = match rat_to_f32_exact(dodge, "dodge") {
        Ok(f) => f,
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let parry_f = match rat_to_f32_exact(parry, "parry") {
        Ok(f) => f,
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let crit_f = match rat_to_f32_exact(crit, "crit") {
        Ok(f) => f,
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let mut templates = Vec::new();
    if !att_player {
        templates.push((ATT_ENTRY, att_lvl, 1, 0));
    }
    if !vic_player {
        templates.push((VIC_ENTRY, vic_lvl, vic_ctype, vic_flags));
    }
    let mut stores = stores_with_creatures(&templates);
    install_sources(&mut stores, &sources);
    let mut fix = test_map(u64::from(id) + 1, stores);
    let bystander = spawn_player(&mut fix, BYSTANDER, 60, PX, PY, PZ, 0.0);
    // JEF-504b behind plant: victim faces east at PX; the attacker
    // stands 2yd behind (PX-2, facing east) or 2yd ahead (PX+2,
    // facing west), mirroring the melee-spell harness geometry.
    let (ax, ao) = if vic_behind {
        (PX - 2.0, 0.0)
    } else {
        (PX + 2.0, std::f32::consts::PI)
    };
    let attacker = spawn_actor(
        &mut fix,
        bystander,
        CASTER_GUID,
        att_lvl as u8,
        att_player,
        ATT_ENTRY,
        ax,
        PY,
        PZ,
        ao,
    );
    let victim = spawn_actor(
        &mut fix,
        bystander,
        VICTIM_GUID,
        vic_lvl as u8,
        vic_player,
        VIC_ENTRY,
        PX,
        PY,
        PZ,
        0.0,
    );
    // JEF-519: plant the golden attacker weapon skill on player
    // attackers (main-hand unarmed fallback; off-hand never
    // swings in white vectors).
    let att_skill = req_att_skill!(ctx, id, inj, att_lvl);
    plant_attacker_skill(&mut fix, attacker, att_skill, att_lvl);
    // JEF-344: pet sides. A pet with a player flag (or vice versa)
    // is an extraction breach; pets swing NORMAL on the shared
    // thread (`melee_damage_school`), so a nonzero school plant
    // with a pet attacker is a breach too.
    if att_pet && att_player {
        return ctx.fail(vec_tag(
            id,
            "att_pet with player attacker (extraction breach)",
        ));
    }
    if vic_pet && vic_player {
        return ctx.fail(vec_tag(
            id,
            "vic_pet with player victim (extraction breach)",
        ));
    }
    // JEF-504a: sitting is a player-victim arm of the oracle gate
    // (`Unit.cpp:2262`); a sitting creature victim is an extraction
    // breach, not a silent no-force golden.
    if vic_sitting && !vic_player {
        return ctx.fail(vec_tag(
            id,
            "vic_sitting with creature victim (extraction breach)",
        ));
    }
    if att_pet {
        probe_344_make_pet(&mut fix, bystander, attacker);
    }
    if vic_pet {
        probe_344_make_pet(&mut fix, bystander, victim);
    }
    // EXC-CBT-12: attacker template school. Creatures swing
    // it; players are weapon-driven (always NORMAL on the
    // shared thread), so a nonzero plant with a player
    // attacker is an extraction breach.
    if att_school > 6 {
        return ctx.fail(vec_tag(
            id,
            &format!("att_school {att_school} out of range"),
        ));
    }
    if att_pet && att_school != 0 {
        return ctx.fail(vec_tag(
            id,
            "att_school with pet attacker (extraction breach)",
        ));
    }
    if att_player {
        if att_school != 0 {
            return ctx.fail(vec_tag(
                id,
                "att_school with player attacker (extraction breach)",
            ));
        }
    } else {
        fix.map
            .creature_mut(attacker)
            .expect("attacker creature")
            .info
            .damage_school = att_school;
    }
    // JEF-513: plant the attacker crushing-flag bits on the
    // creature template (players never carry creature flags).
    if att_player && (att_always_crush || att_no_crushing) {
        return ctx.fail(vec_tag(
            id,
            "crushing flags with player attacker (extraction breach)",
        ));
    }
    if !att_player {
        let info = &mut fix
            .map
            .creature_mut(attacker)
            .expect("attacker creature")
            .info;
        if att_always_crush {
            // `CREATURE_FLAG_EXTRA_ALWAYS_CRUSH`
            // (`CreatureDefines.h:171`).
            info.flags_extra |= 0x0000_2000;
        }
        if att_no_crushing {
            // `CREATURE_STATIC_FLAG_2_NO_CRUSHING_BLOWS`
            // (`CreatureDefines.h:139`).
            info.static_flags2 |= 0x0000_0010;
        }
    }
    // JEF-502: victim defense (default maxima keep old vectors).
    if plant_victim_defense(ctx, id, &mut fix, inj, victim, vic_lvl, vic_player) {
        return;
    }
    install_holders(&mut fix.map, attacker, &hit_holders);
    install_holders(&mut fix.map, victim, &vic184_holders);
    // JEF-510: creature avoidance auras ride the same holder store
    // the fixed `unit_*_chance` fns sum over.
    install_holders(&mut fix.map, victim, &dodge_holders);
    install_holders(&mut fix.map, victim, &parry_holders);
    install_holders(&mut fix.map, victim, &block_holders);
    // Chance fields (players only; creatures use fixed rules).
    if vic_player {
        let entry = fix.map.players.get_mut(&victim).expect("victim player");
        entry
            .player
            .unit
            .values()
            .set_f32(offsets::PLAYER_DODGE_PERCENTAGE, dodge_f);
        entry
            .player
            .unit
            .values()
            .set_f32(offsets::PLAYER_PARRY_PERCENTAGE, parry_f);
        entry
            .player
            .unit
            .values()
            .set_u32(offsets::UNIT_FIELD_STAT0, vic_str);
    }
    if att_player {
        let entry = fix.map.players.get_mut(&attacker).expect("attacker player");
        entry
            .player
            .unit
            .values()
            .set_f32(offsets::PLAYER_CRIT_PERCENTAGE, crit_f);
    }
    // Deterministic tiny damage: full-block decode never goes partial.
    for guid in [attacker, victim] {
        if guid.is_player() {
            let entry = fix.map.players.get_mut(&guid).expect("player");
            entry
                .player
                .unit
                .values()
                .set_f32(offsets::UNIT_FIELD_MINDAMAGE, 1.0);
            entry
                .player
                .unit
                .values()
                .set_f32(offsets::UNIT_FIELD_MAXDAMAGE, 1.0);
        } else {
            let creature = fix.map.creature_mut(guid).expect("creature");
            creature
                .unit
                .values()
                .set_f32(offsets::UNIT_FIELD_MINDAMAGE, 1.0);
            creature
                .unit
                .values()
                .set_f32(offsets::UNIT_FIELD_MAXDAMAGE, 1.0);
        }
    }
    if dual {
        fix.map
            .players
            .get_mut(&attacker)
            .expect("dual attacker is a player")
            .player
            .has_offhand_weapon = true;
    }
    // Main hand ready, off hand suppressed (single packet per vector).
    {
        let base = fix.map.unit_base_mut(attacker).expect("attacker base");
        base.attack_timers[0] = 0;
        base.attack_timers[1] = 999;
        base.melee_victim = Some(victim);
    }
    if evading {
        if vic_player {
            return ctx.fail(vec_tag(id, "evading player victim (unreachable)"));
        }
        fix.map.ai.get_mut(&victim).expect("victim ai").evading = true;
    }
    // JEF-504a sitting plant: stand state 1 (sit) in byte 0 of
    // UNIT_FIELD_BYTES_1 (`!is_standing_up`, same whole-field write
    // as the `standing` golden arm; spawn defaults keep the other
    // bytes 0).
    if vic_sitting {
        fix.map
            .players
            .get_mut(&victim)
            .expect("sitting victim player")
            .player
            .unit
            .values()
            .set_u32(offsets::UNIT_FIELD_BYTES_1, 1);
    }
    if casting {
        fix.map.casts.insert(victim, fabricated_cast(70001, victim));
    }
    // JEF-510: stunned victims read 0 on every avoidance
    // (`Unit.cpp:2691-2775`). The bit rides the shared unit
    // state both paths read through `victim_avoidance_zeroed`.
    if vic_stunned {
        fix.map
            .unit_base_mut(victim)
            .expect("victim base")
            .add_unit_state(mangos_entities::unit::UNIT_STATE_STUNNED);
    }
    // Observer sees creature attackers (broadcast delivery).
    fix.map
        .players
        .get_mut(&bystander)
        .expect("bystander")
        .visible
        .insert(attacker);
    // Facing fixture check: the golden `vic_behind` must match
    // Rust's own arc verdict (same PI read as `melee_swing`).
    let in_arc = fix.map.has_in_arc(victim, attacker, std::f32::consts::PI);
    if in_arc == vic_behind {
        return ctx.fail(vec_tag(
            id,
            &format!("facing fixture broken: vic_behind={vic_behind} but has_in_arc={in_arc}"),
        ));
    }
    // Miss cross-check through the direct entry before swinging.
    let got_miss = fix.map.melee_miss_chance(attacker, victim, false);
    check_rat_close(
        ctx,
        id,
        "white miss cross-check",
        got_miss,
        want_miss,
        CHANCE_TOL,
    );
    // Roll control, then exactly one swing.
    let seed = match find_seed_for_urand(ctx, roll) {
        Ok(s) => s,
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    fix.map.rng = WorldRng::from_seed(seed);
    fix.map.update_melee_attacking(attacker);
    // One swing, possibly several recipients: no recipient may see
    // the packet twice (guards timer suppression even when two swings
    // would produce identical bodies), and every body must match.
    let mut bodies: Vec<Vec<u8>> = Vec::new();
    let mut seen_to: Vec<ObjectGuid> = Vec::new();
    for event in fix.map.drain_events() {
        if let MapEvent::Packet { to, packet } = event {
            if packet.opcode() == op::SMSG_ATTACKERSTATEUPDATE {
                if seen_to.contains(&to) {
                    return ctx.fail(vec_tag(
                        id,
                        &format!("recipient {to:?} got 2 attacker-state packets (double swing?)"),
                    ));
                }
                seen_to.push(to);
                bodies.push(packet.body().to_vec());
            }
        }
    }
    if bodies.is_empty() {
        return ctx.fail(vec_tag(id, "no attacker-state packet"));
    }
    for body in &bodies {
        if *body != bodies[0] {
            return ctx.fail(vec_tag(
                id,
                "attacker-state bodies differ across recipients",
            ));
        }
    }
    let decoded = match decode_attacker_state(&bodies[0]) {
        Ok(d) => d,
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let got_outcome = match outcome_from_packet(decoded.0, decoded.1, decoded.2) {
        Ok(o) => o,
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    if got_outcome != want_outcome {
        ctx.fail(vec_tag(
            id,
            &format!(
                "white outcome: rust {got_outcome} vs lean {want_outcome} (hit {:#x} state {} blocked {})",
                decoded.0, decoded.1, decoded.2
            ),
        ));
    }
}

// Entries: melee spell hit + outcome.

use mangos_spells::SpellRng;
use mangos_spells::defines::spellmod;

/// Build a combat `SpellEntry` from a golden echo (fields the chance
/// formulas consume; everything else default).
#[allow(clippy::cast_possible_wrap)]
fn spell_from_echo(obj: &BTreeMap<String, Json>) -> Result<SpellEntry, String> {
    let num = |key: &str| -> Result<u32, String> { get(obj, key).and_then(|v| as_u32(v, key)) };
    let famflags = get(obj, "famflags")
        .and_then(|v| as_int(v, "famflags"))
        .and_then(|n| u64::try_from(n).map_err(|_| format!("famflags out of u64 range: {n}")))?;
    let mut entry = SpellEntry {
        id: num("id")?,
        dmg_class: num("dmg")?,
        school: num("school")?,
        attributes: num("attr")?,
        attributes_ex: num("ex")?,
        attributes_ex2: num("ex2")?,
        attributes_ex3: num("ex3")?,
        attributes_ex4: num("ex4")?,
        mechanic: num("mechanic")?,
        dispel: num("dispel")?,
        spell_family_name: num("family")?,
        spell_family_flags: famflags,
        custom: num("custom")?,
        ..Default::default()
    };
    // Full echo rebuild: effects drive binary detection and the AoE gate,
    // so they must be real (earlier chunks echoed empty arrays, which
    // rebuild to the same default effects as before).
    entry.effects[0].base_points = num("base0")? as i32;
    let effects = get(obj, "effects").and_then(|v| as_arr(v, "effects"))?;
    if effects.len() > 3 {
        return Err(format!("effects len {} > 3", effects.len()));
    }
    for (i, item) in effects.iter().enumerate() {
        let eff = as_obj(item, &format!("effects[{i}]"))?;
        let en = |key: &str| get(eff, key).and_then(|v| as_u32(v, key));
        entry.effects[i].effect = en("effect")?;
        entry.effects[i].apply_aura_name = en("aura")?;
        entry.effects[i].implicit_target_a = en("target_a")?;
        entry.effects[i].implicit_target_b = en("target_b")?;
    }
    Ok(entry)
}

/// Parsed mod source: (id, family, affect).
type ModSourceRow = (u32, u32, u64);

fn parse_mod_sources(arr: &[Json]) -> Result<Vec<ModSourceRow>, String> {
    let mut out = Vec::new();
    for (i, item) in arr.iter().enumerate() {
        let obj = as_obj(item, &format!("mod_sources[{i}]"))?;
        let affect =
            as_int(get(obj, "affect")?, &format!("mod_sources[{i}].affect")).and_then(|n| {
                u64::try_from(n).map_err(|_| format!("mod_sources[{i}].affect out of u64 range"))
            })?;
        out.push((
            as_u32(get(obj, "id")?, &format!("mod_sources[{i}].id"))?,
            as_u32(get(obj, "family")?, &format!("mod_sources[{i}].family"))?,
            affect,
        ));
    }
    Ok(out)
}

fn install_mod_sources(stores: &mut WorldStores, sources: &[ModSourceRow]) {
    for (id, family, affect) in sources {
        let mut entry = SpellEntry {
            id: *id,
            spell_family_name: *family,
            ..Default::default()
        };
        entry.effects[0].item_type = *affect;
        stores.spells.spells.insert(*id, entry);
    }
}

/// Minimal spell entries for frozen holder sources (JEF-505):
/// frozen sources are Frost school (frozen = frost stun/root,
/// `SpellAuras.cpp:3456/3697`). Shatter script sources need no
/// entry here: they ride the golden mod-source lists (family set,
/// affect 0), installed by `install_mod_sources`, and the family
/// match (`Unit.cpp:5427`) reads them. The golden holder lists
/// carry (src, aura, amount, misc); school rides these entries
/// because holder specs have no room for it.
fn install_frozen_source_entries(stores: &mut WorldStores, frozen: &[HolderSpec]) {
    use mangos_spells::defines::school;
    for (src, _, _, _) in frozen {
        stores.spells.spells.insert(
            *src,
            SpellEntry {
                id: *src,
                school: school::FROST,
                ..Default::default()
            },
        );
    }
}

/// Mod-scan cross-check through the real composer: `apply_spell_mod`
/// over the installed holders must equal `spell_mod_apply` over the
/// golden sums, bit for bit (or the identity base when gated out).
#[allow(clippy::too_many_arguments)]
fn check_mod_scan(
    ctx: &mut Ctx,
    id: u32,
    what: &str,
    fix: &mut Fixture,
    caster: ObjectGuid,
    spell: &SpellEntry,
    op: u32,
    want_flat: i32,
    want_pct: i32,
) {
    let base = 10.0f32;
    let got = fix.map.apply_spell_mod(caster, spell, op, base, true, None);
    #[allow(clippy::cast_precision_loss)]
    let composed = if caster.is_player() && spell.attributes_ex3 & ATTR_EX3_IGNORE_MODS == 0 {
        mangos_spells::spell_mod_apply(base, want_flat as f32, want_pct as f32)
    } else {
        base
    };
    if got.to_bits() != composed.to_bits() {
        ctx.fail(vec_tag(
            id,
            &format!("{what} mod scan: rust {got} vs composed {composed}"),
        ));
    }
}

const ATTR_EX3_IGNORE_MODS: u32 = 0x2000_0000;

#[allow(clippy::too_many_lines)]
fn check_melee_spell_hit(
    ctx: &mut Ctx,
    id: u32,
    inj: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) {
    let mut spell = match get(inj, "spell") {
        Ok(v) => match as_obj(v, "spell") {
            Ok(o) => match spell_from_echo(o) {
                Ok(s) => s,
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            },
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    macro_rules! req_u32 {
        ($key:expr) => {
            match get(inj, $key) {
                Ok(v) => match as_u32(v, $key) {
                    Ok(n) => n,
                    Err(err) => return ctx.fail(vec_tag(id, &err)),
                },
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            }
        };
    }
    macro_rules! req_bool {
        ($key:expr) => {
            match get(inj, $key) {
                Ok(v) => match as_bool(v, $key) {
                    Ok(b) => b,
                    Err(err) => return ctx.fail(vec_tag(id, &err)),
                },
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            }
        };
    }
    let att_lvl = req_u32!("att_lvl");
    let vic_lvl = req_u32!("vic_lvl");
    let att_player: bool = req_bool!("att_player");
    let vic_player: bool = req_bool!("vic_player");
    let stand = req_u32!("stand");
    let has_item: bool = req_bool!("has_item");
    let item_class = match get(inj, "item_class") {
        Ok(v) => match as_i32(v, "item_class") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let item_sub = req_u32!("item_sub");
    let item_inv = req_u32!("item_inv");
    let mod_holders = match get(inj, "mod_holders") {
        Ok(v) => match as_arr(v, "mod_holders") {
            Ok(items) => match parse_holders(items, "mod_holders") {
                Ok(h) => h,
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            },
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let mod_sources = match get(inj, "mod_sources") {
        Ok(v) => match as_arr(v, "mod_sources") {
            Ok(items) => match parse_mod_sources(items) {
                Ok(s) => s,
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            },
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let hit_holders = match get(inj, "hit_holders") {
        Ok(v) => match as_arr(v, "hit_holders") {
            Ok(items) => match parse_holders(items, "hit_holders") {
                Ok(h) => h,
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            },
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let hit_sources = match get(inj, "hit_sources") {
        Ok(v) => match as_arr(v, "hit_sources") {
            Ok(items) => match parse_sources(items) {
                Ok(s) => s,
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            },
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let vic_holders = match get(inj, "vic_holders") {
        Ok(v) => match as_arr(v, "vic_holders") {
            Ok(items) => match parse_holders(items, "vic_holders") {
                Ok(h) => h,
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            },
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_hit = match get(lean, "hit") {
        Ok(v) => match as_rat(v, "hit") {
            Ok(r) => r,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_flat = match get(lean, "mod_flat") {
        Ok(v) => match as_i32(v, "mod_flat") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_pct = match get(lean, "mod_pct") {
        Ok(v) => match as_i32(v, "mod_pct") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_bonus = match get(lean, "weapon_bonus") {
        Ok(v) => match as_i32(v, "weapon_bonus") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_vic = match get(lean, "vic_sum") {
        Ok(v) => match as_i32(v, "vic_sum") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    if stand > 255 {
        return ctx.fail(vec_tag(id, "stand out of u8 range"));
    }
    let is_ranged = spell.dmg_class == mangos_spells::defines::dmg_class::RANGED;
    let kind_aura = if is_ranged {
        mangos_spells::defines::aura::MOD_ATTACKER_RANGED_HIT_CHANCE
    } else {
        mangos_spells::defines::aura::MOD_ATTACKER_MELEE_HIT_CHANCE
    };
    let mut templates = Vec::new();
    if !att_player {
        templates.push((ATT_ENTRY, att_lvl, 1, 0));
    }
    if !vic_player {
        templates.push((VIC_ENTRY, vic_lvl, 1, 0));
    }
    let mut stores = stores_with_creatures(&templates);
    install_sources(&mut stores, &hit_sources);
    install_mod_sources(&mut stores, &mod_sources);
    if has_item {
        install_item(
            &mut stores,
            ITEM_ENTRY,
            item_class as u32,
            item_sub,
            item_inv,
        );
    }
    let mut fix = test_map(u64::from(id) + 1, stores);
    let bystander = spawn_player(&mut fix, BYSTANDER, 60, PX, PY, PZ, 0.0);
    let caster = spawn_actor(
        &mut fix,
        bystander,
        CASTER_GUID,
        att_lvl as u8,
        att_player,
        ATT_ENTRY,
        PX,
        PY,
        PZ,
        0.0,
    );
    let victim = spawn_actor(
        &mut fix,
        bystander,
        VICTIM_GUID,
        vic_lvl as u8,
        vic_player,
        VIC_ENTRY,
        PX,
        PY,
        PZ,
        0.0,
    );
    // JEF-519: plant the golden attacker weapon skill (main-hand
    // unarmed fallback) and route weapon-path spells through the
    // `SpellCaster.cpp:381` gate.
    let att_skill = req_att_skill!(ctx, id, inj, att_lvl);
    let weapon_path = match get(inj, "weapon_path") {
        Ok(v) => match as_bool(v, "weapon_path") {
            Ok(b) => b,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(_) => false,
    };
    if weapon_path {
        spell.range_index = 2;
        spell.equipped_item_class = 2;
    }
    plant_attacker_skill(&mut fix, caster, att_skill, att_lvl);
    // JEF-502: victim defense (default maxima keep old vectors).
    if plant_victim_defense(ctx, id, &mut fix, inj, victim, vic_lvl, vic_player) {
        return;
    }
    install_holders(&mut fix.map, caster, &mod_holders);
    install_holders(&mut fix.map, caster, &hit_holders);
    install_holders(&mut fix.map, victim, &vic_holders);
    if has_item {
        if !att_player {
            return ctx.fail(vec_tag(id, "creature caster with item (extraction breach)"));
        }
        let slot = if is_ranged { 17 } else { 15 };
        equip(&mut fix, caster, slot, ITEM_ENTRY);
    }
    if victim.is_player() {
        fix.map
            .players
            .get_mut(&victim)
            .expect("victim player")
            .player
            .unit
            .values()
            .set_u32(offsets::UNIT_FIELD_BYTES_1, stand);
    } else {
        fix.map
            .creature_mut(victim)
            .expect("victim creature")
            .unit
            .values()
            .set_u32(offsets::UNIT_FIELD_BYTES_1, stand);
    }
    check_mod_scan(
        ctx,
        id,
        "melee hit",
        &mut fix,
        caster,
        &spell,
        spellmod::RESIST_MISS_CHANCE,
        want_flat,
        want_pct,
    );
    // Slot-17 sums have no direct entry (private); ranged vectors pin
    // the sum end-to-end through the hit output instead.
    if !is_ranged {
        let got_bonus = fix.map.white_swing_hit_chance(caster, false);
        if got_bonus != want_bonus {
            ctx.fail(vec_tag(
                id,
                &format!("weapon hit bonus: rust {got_bonus} vs lean {want_bonus}"),
            ));
        }
    }
    let got_vic = aura_sum(&fix.map, victim, kind_aura, None);
    if got_vic != want_vic {
        ctx.fail(vec_tag(
            id,
            &format!("victim hit-aura sum: rust {got_vic} vs lean {want_vic}"),
        ));
    }
    let got_hit = fix.map.melee_spell_hit_chance(caster, victim, &spell, None);
    check_rat_close(
        ctx,
        id,
        "melee_spell_hit_chance",
        got_hit,
        want_hit,
        CHANCE_TOL,
    );
}

#[allow(clippy::too_many_lines)]
#[allow(clippy::cast_possible_wrap)]
#[allow(clippy::cast_possible_truncation)]
#[allow(clippy::cast_precision_loss)]
fn check_magic_hit(
    ctx: &mut Ctx,
    id: u32,
    inj: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) {
    let spell = match get(inj, "spell") {
        Ok(v) => match as_obj(v, "spell") {
            Ok(o) => match spell_from_echo(o) {
                Ok(s) => s,
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            },
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    macro_rules! req_u32 {
        ($key:expr) => {
            match get(inj, $key) {
                Ok(v) => match as_u32(v, $key) {
                    Ok(n) => n,
                    Err(err) => return ctx.fail(vec_tag(id, &err)),
                },
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            }
        };
    }
    macro_rules! req_bool {
        ($key:expr) => {
            match get(inj, $key) {
                Ok(v) => match as_bool(v, $key) {
                    Ok(b) => b,
                    Err(err) => return ctx.fail(vec_tag(id, &err)),
                },
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            }
        };
    }
    macro_rules! req_holders {
        ($key:expr) => {
            match get(inj, $key) {
                Ok(v) => match as_arr(v, $key) {
                    Ok(items) => match parse_holders(items, $key) {
                        Ok(h) => h,
                        Err(err) => return ctx.fail(vec_tag(id, &err)),
                    },
                    Err(err) => return ctx.fail(vec_tag(id, &err)),
                },
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            }
        };
    }
    macro_rules! req_lean {
        ($key:expr) => {
            match get(lean, $key) {
                Ok(v) => match as_i32(v, $key) {
                    Ok(n) => n,
                    Err(err) => return ctx.fail(vec_tag(id, &err)),
                },
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            }
        };
    }
    let att_lvl = req_u32!("att_lvl");
    let vic_lvl = req_u32!("vic_lvl");
    let att_player: bool = req_bool!("att_player");
    let vic_player: bool = req_bool!("vic_player");
    let mod_holders = req_holders!("mod_holders");
    let vic186_holders = req_holders!("vic186_holders");
    let aoe_holders = req_holders!("aoe_holders");
    let mech_holders = req_holders!("mech_holders");
    let debuff_holders = req_holders!("debuff_holders");
    let att55_holders = req_holders!("att55_holders");
    let res22_holders = req_holders!("res22_holders");
    let mod_sources = match get(inj, "mod_sources") {
        Ok(v) => match as_arr(v, "mod_sources") {
            Ok(items) => match parse_mod_sources(items) {
                Ok(s) => s,
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            },
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let res_field = match get(inj, "res_field") {
        Ok(v) => match as_i32(v, "res_field") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_hit = req_lean!("hit100");
    let want_flat = req_lean!("mod_flat");
    let want_pct = req_lean!("mod_pct");
    let want_186 = req_lean!("vic186");
    let want_aoe = req_lean!("aoe");
    let want_mech = req_lean!("mech");
    let want_debuff = req_lean!("debuff");
    let want_55 = req_lean!("att55");
    let want_vic_res = req_lean!("victim_res");
    let want_diff = req_lean!("level_diff");
    let school = spell.school;
    if school > 6 {
        return ctx.fail(vec_tag(id, &format!("school {school} out of range")));
    }
    if att_lvl > 255 || vic_lvl > 255 {
        return ctx.fail(vec_tag(id, "level out of u8 range"));
    }
    let diff = vic_lvl as i32 - att_lvl as i32;
    if diff != want_diff {
        return ctx.fail(vec_tag(
            id,
            &format!("level_diff echo {want_diff} != vic {vic_lvl} - att {att_lvl}"),
        ));
    }
    let mut templates = Vec::new();
    if !att_player {
        templates.push((ATT_ENTRY, att_lvl, 1, 0));
    }
    if !vic_player {
        templates.push((VIC_ENTRY, vic_lvl, 1, 0));
    }
    let mut stores = stores_with_creatures(&templates);
    install_mod_sources(&mut stores, &mod_sources);
    let mut fix = test_map(u64::from(id) + 1, stores);
    let bystander = spawn_player(&mut fix, BYSTANDER, 60, PX, PY, PZ, 0.0);
    let caster = spawn_actor(
        &mut fix,
        bystander,
        CASTER_GUID,
        att_lvl as u8,
        att_player,
        ATT_ENTRY,
        PX,
        PY,
        PZ,
        0.0,
    );
    let victim = spawn_actor(
        &mut fix,
        bystander,
        VICTIM_GUID,
        vic_lvl as u8,
        vic_player,
        VIC_ENTRY,
        PX,
        PY,
        PZ,
        0.0,
    );
    install_holders(&mut fix.map, caster, &mod_holders);
    install_holders(&mut fix.map, caster, &att55_holders);
    install_holders(&mut fix.map, victim, &vic186_holders);
    install_holders(&mut fix.map, victim, &aoe_holders);
    install_holders(&mut fix.map, victim, &mech_holders);
    install_holders(&mut fix.map, victim, &debuff_holders);
    install_holders(&mut fix.map, victim, &res22_holders);
    // Raw resistance field; `unit_resistance` adds the masked aura-22 sum.
    if victim.is_player() {
        fix.map
            .players
            .get_mut(&victim)
            .expect("victim player")
            .player
            .unit
            .values()
            .set_u32(
                offsets::UNIT_FIELD_RESISTANCES + school as u16,
                res_field as u32,
            );
    } else {
        fix.map
            .creature_mut(victim)
            .expect("victim creature")
            .unit
            .values()
            .set_u32(
                offsets::UNIT_FIELD_RESISTANCES + school as u16,
                res_field as u32,
            );
    }
    check_mod_scan(
        ctx,
        id,
        "magic hit",
        &mut fix,
        caster,
        &spell,
        spellmod::RESIST_MISS_CHANCE,
        want_flat,
        want_pct,
    );
    let got_186 = aura_sum(
        &fix.map,
        victim,
        mangos_spells::defines::aura::MOD_ATTACKER_SPELL_HIT_CHANCE,
        Some(1i32 << school),
    );
    if got_186 != want_186 {
        ctx.fail(vec_tag(
            id,
            &format!("victim 186 sum: rust {got_186} vs lean {want_186}"),
        ));
    }
    let got_aoe = aura_sum(
        &fix.map,
        victim,
        mangos_spells::defines::aura::MOD_AOE_AVOIDANCE,
        None,
    );
    if got_aoe != want_aoe {
        ctx.fail(vec_tag(
            id,
            &format!("victim 160 sum: rust {got_aoe} vs lean {want_aoe}"),
        ));
    }
    let got_mech = fix.map.total_aura_modifier_exact(
        victim,
        mangos_spells::defines::aura::MOD_MECHANIC_RESISTANCE,
        spell.mechanic as i32,
    );
    if got_mech != want_mech {
        ctx.fail(vec_tag(
            id,
            &format!("victim 117 sum: rust {got_mech} vs lean {want_mech}"),
        ));
    }
    let got_debuff = fix.map.total_aura_modifier_exact(
        victim,
        mangos_spells::defines::aura::MOD_DEBUFF_RESISTANCE,
        spell.dispel as i32,
    );
    if got_debuff != want_debuff {
        ctx.fail(vec_tag(
            id,
            &format!("victim 178 sum: rust {got_debuff} vs lean {want_debuff}"),
        ));
    }
    let got_55 = aura_sum(
        &fix.map,
        caster,
        mangos_spells::defines::aura::MOD_SPELL_HIT_CHANCE,
        None,
    );
    if got_55 != want_55 {
        ctx.fail(vec_tag(
            id,
            &format!("attacker 55 sum: rust {got_55} vs lean {want_55}"),
        ));
    }
    let got_vic_res = fix.map.unit_resistance(victim, school);
    if got_vic_res != want_vic_res {
        ctx.fail(vec_tag(
            id,
            &format!("unit_resistance: rust {got_vic_res} vs lean {want_vic_res}"),
        ));
    }
    // Hundredths verdict by bit-equality: Rust returns
    // `hundredths as f32 / 100.0`, so recomputing that quotient from the
    // golden hundredths must reproduce Rust's bits exactly.
    let got_hit = fix.map.magic_hit_chance(caster, victim, &spell, None);
    let expected = want_hit as f32 / 100.0;
    if got_hit.to_bits() != expected.to_bits() {
        ctx.fail(vec_tag(
            id,
            &format!(
                "magic_hit_chance: rust {got_hit} (bits {:08x}) vs lean {want_hit}/100 = {expected} (bits {:08x})",
                got_hit.to_bits(),
                expected.to_bits(),
            ),
        ));
    }
}

#[allow(clippy::too_many_lines)]
#[allow(clippy::cast_possible_truncation)]
fn check_spell_crit_pct(
    ctx: &mut Ctx,
    id: u32,
    inj: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) {
    macro_rules! req_u32 {
        ($key:expr) => {
            match get(inj, $key) {
                Ok(v) => match as_u32(v, $key) {
                    Ok(n) => n,
                    Err(err) => return ctx.fail(vec_tag(id, &err)),
                },
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            }
        };
    }
    let spell = match get(inj, "spell") {
        Ok(v) => match as_obj(v, "spell") {
            Ok(o) => match spell_from_echo(o) {
                Ok(s) => s,
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            },
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let caster_player = match get(inj, "caster_player") {
        Ok(v) => match as_bool(v, "caster_player") {
            Ok(b) => b,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let class_id = req_u32!("class_id");
    let level = req_u32!("level");
    let intellect = match get(inj, "intellect") {
        Ok(v) => match as_rat(v, "intellect") {
            Ok(r) => match rat_to_f32_exact(r, "intellect") {
                Ok(f) => f,
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            },
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let mod_holders = match get(inj, "mod_holders") {
        Ok(v) => match as_arr(v, "mod_holders") {
            Ok(items) => match parse_holders(items, "mod_holders") {
                Ok(h) => h,
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            },
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let mod_sources = match get(inj, "mod_sources") {
        Ok(v) => match as_arr(v, "mod_sources") {
            Ok(items) => match parse_mod_sources(items) {
                Ok(s) => s,
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            },
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    macro_rules! req_holders {
        ($key:expr) => {
            match get(inj, $key) {
                Ok(v) => match as_arr(v, $key) {
                    Ok(items) => match parse_holders(items, $key) {
                        Ok(h) => h,
                        Err(err) => return ctx.fail(vec_tag(id, &err)),
                    },
                    Err(err) => return ctx.fail(vec_tag(id, &err)),
                },
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            }
        };
    }
    let crit57_holders = req_holders!("crit57_holders");
    let crit71_holders = req_holders!("crit71_holders");
    let victim179_holders = req_holders!("victim179_holders");
    let shatter_holders = req_holders!("shatter_holders");
    let frozen_holders = req_holders!("frozen_holders");
    let want_crit = match get(lean, "crit") {
        Ok(v) => match as_rat(v, "crit") {
            Ok(r) => r,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_flat = match get(lean, "mod_flat") {
        Ok(v) => match as_i32(v, "mod_flat") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_pct = match get(lean, "mod_pct") {
        Ok(v) => match as_i32(v, "mod_pct") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_57 = match get(lean, "aura57") {
        Ok(v) => match as_i32(v, "aura57") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_71 = match get(lean, "aura71") {
        Ok(v) => match as_i32(v, "aura71") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_179 = match get(lean, "victim179") {
        Ok(v) => match as_i32(v, "victim179") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    if class_id > 255 || !(1..=255).contains(&level) {
        return ctx.fail(vec_tag(id, "class/level out of range"));
    }
    let mut stores = WorldStores::empty();
    if !caster_player {
        stores = stores_with_creatures(&[(ATT_ENTRY, level, 1, 0)]);
    }
    install_mod_sources(&mut stores, &mod_sources);
    install_frozen_source_entries(&mut stores, &frozen_holders);
    let mut fix = test_map(u64::from(id) + 1, stores);
    let bystander = spawn_player(&mut fix, BYSTANDER, 60, PX, PY, PZ, 0.0);
    let caster = spawn_actor(
        &mut fix,
        bystander,
        CASTER_GUID,
        level as u8,
        caster_player,
        ATT_ENTRY,
        PX,
        PY,
        PZ,
        0.0,
    );
    let victim = spawn_player(&mut fix, VICTIM_GUID, 60, PX, PY, PZ, 0.0);
    // Class byte (byte 1 of `UNIT_FIELD_BYTES_0`) and intellect
    // (`UNIT_FIELD_STAT3`, production int word) install the golden inputs.
    if caster_player {
        let cur = fix.map.unit_value_u32(caster, offsets::UNIT_FIELD_BYTES_0);
        fix.map
            .players
            .get_mut(&caster)
            .expect("caster player")
            .player
            .unit
            .values()
            .set_u32(
                offsets::UNIT_FIELD_BYTES_0,
                (cur & !(0xFF << 8)) | (class_id << 8),
            );
        fix.map
            .players
            .get_mut(&caster)
            .expect("caster player")
            .player
            .unit
            .values()
            .set_u32(offsets::UNIT_FIELD_STAT0 + 3, stat_word(intellect));
        let got_class = fix.map.unit_value_u32(caster, offsets::UNIT_FIELD_BYTES_0) >> 8 & 0xFF;
        if got_class != class_id {
            ctx.fail(vec_tag(
                id,
                &format!("class byte: rust {got_class} vs lean {class_id}"),
            ));
        }
    }
    install_holders(&mut fix.map, caster, &mod_holders);
    install_holders(&mut fix.map, caster, &crit57_holders);
    install_holders(&mut fix.map, caster, &crit71_holders);
    install_holders(&mut fix.map, caster, &shatter_holders);
    install_holders(&mut fix.map, victim, &victim179_holders);
    install_holders(&mut fix.map, victim, &frozen_holders);
    refresh_spell_crit(&mut fix.map, caster);
    check_mod_scan(
        ctx,
        id,
        "spell crit",
        &mut fix,
        caster,
        &spell,
        spellmod::CRITICAL_CHANCE,
        want_flat,
        want_pct,
    );
    let got_57 = aura_sum(
        &fix.map,
        caster,
        mangos_spells::defines::aura::MOD_SPELL_CRIT_CHANCE,
        None,
    );
    if got_57 != want_57 {
        ctx.fail(vec_tag(
            id,
            &format!("caster 57 sum: rust {got_57} vs lean {want_57}"),
        ));
    }
    #[allow(clippy::cast_possible_wrap)]
    let school_mask = 1i32 << spell.school;
    let got_71 = aura_sum(
        &fix.map,
        caster,
        mangos_spells::defines::aura::MOD_SPELL_CRIT_CHANCE_SCHOOL,
        Some(school_mask),
    );
    if got_71 != want_71 {
        ctx.fail(vec_tag(
            id,
            &format!("caster 71 sum: rust {got_71} vs lean {want_71}"),
        ));
    }
    let got_179 = aura_sum(
        &fix.map,
        victim,
        mangos_spells::defines::aura::MOD_ATTACKER_SPELL_CRIT_CHANCE,
        Some(school_mask),
    );
    if got_179 != want_179 {
        ctx.fail(vec_tag(
            id,
            &format!("victim 179 sum: rust {got_179} vs lean {want_179}"),
        ));
    }
    let got = fix.map.spell_crit_percent(caster, victim, &spell, None);
    check_rat_close(ctx, id, "spell_crit_percent", got, want_crit, CHANCE_TOL);
}

#[allow(clippy::too_many_lines)]
#[allow(clippy::cast_possible_truncation)]
#[allow(clippy::cast_possible_wrap)]
#[allow(clippy::cast_sign_loss)]
fn check_resist_damage(
    ctx: &mut Ctx,
    id: u32,
    inj: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) {
    macro_rules! req_u32 {
        ($key:expr) => {
            match get(inj, $key) {
                Ok(v) => match as_u32(v, $key) {
                    Ok(n) => n,
                    Err(err) => return ctx.fail(vec_tag(id, &err)),
                },
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            }
        };
    }
    let spell = match get(inj, "spell") {
        Ok(v) => match as_obj(v, "spell") {
            Ok(o) => match spell_from_echo(o) {
                Ok(s) => s,
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            },
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let vict_player = match get(inj, "vict_player") {
        Ok(v) => match as_bool(v, "vict_player") {
            Ok(b) => b,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let is_dot = match get(inj, "is_dot") {
        Ok(v) => match as_bool(v, "is_dot") {
            Ok(b) => b,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let caster_lvl = req_u32!("caster_lvl");
    let vict_lvl = req_u32!("vict_lvl");
    let roll = req_u32!("roll");
    let base_damage = match get(inj, "base_damage") {
        Ok(v) => match as_i32(v, "base_damage") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let res_field = match get(inj, "res_field") {
        Ok(v) => match as_i32(v, "res_field") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let res22 = match get(inj, "res22_holders") {
        Ok(v) => match as_arr(v, "res22_holders") {
            Ok(items) => match parse_holders(items, "res22_holders") {
                Ok(h) => h,
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            },
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let pen123 = match get(inj, "pen123_holders") {
        Ok(v) => match as_arr(v, "pen123_holders") {
            Ok(items) => match parse_holders(items, "pen123_holders") {
                Ok(h) => h,
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            },
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_resisted = match get(lean, "resisted") {
        Ok(v) => match as_rat(v, "resisted") {
            Ok((num, den)) => {
                if den != 1 || num < i32::MIN as i128 || num > i32::MAX as i128 {
                    return ctx.fail(vec_tag(id, &format!("resisted {num}/{den} not i32")));
                }
                num as i32
            }
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_delta = match get(lean, "delta") {
        Ok(v) => match as_rat(v, "delta") {
            Ok((num, den)) => {
                if den != 1 || num < 0 || num > u32::MAX as i128 {
                    return ctx.fail(vec_tag(id, &format!("delta {num}/{den} not a u32")));
                }
                num as u32
            }
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_vic_res = match get(lean, "victim_res") {
        Ok(v) => match as_i32(v, "victim_res") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    if !(1..=255).contains(&caster_lvl)
        || !(1..=255).contains(&vict_lvl)
        || base_damage < 0
        || roll > 99
    {
        return ctx.fail(vec_tag(id, "levels/base/roll out of range"));
    }
    let school = spell.school;
    if school > 6 {
        return ctx.fail(vec_tag(id, &format!("school {school} out of range")));
    }
    let seed = match find_seed_resist_roll(ctx, roll) {
        Ok(s) => s,
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let mut templates = Vec::new();
    if !vict_player {
        templates.push((VIC_ENTRY, vict_lvl, 1, 0));
    }
    let stores = stores_with_creatures(&templates);
    let mut fix = test_map(seed, stores);
    let bystander = spawn_player(&mut fix, BYSTANDER, 60, PX, PY, PZ, 0.0);
    let caster = spawn_player(&mut fix, CASTER_GUID, caster_lvl as u8, PX, PY, PZ, 0.0);
    let victim = spawn_actor(
        &mut fix,
        bystander,
        VICTIM_GUID,
        vict_lvl as u8,
        vict_player,
        VIC_ENTRY,
        PX,
        PY,
        PZ,
        0.0,
    );
    if vict_player {
        let entry = fix.map.players.get_mut(&victim).expect("victim player");
        entry
            .player
            .unit
            .values()
            .set_u32(offsets::UNIT_FIELD_MAXHEALTH, 100_000);
        entry
            .player
            .unit
            .values()
            .set_u32(offsets::UNIT_FIELD_HEALTH, 100_000);
        entry.player.unit.values().set_u32(
            offsets::UNIT_FIELD_RESISTANCES + school as u16,
            res_field as u32,
        );
    } else {
        let creature = fix.map.creature_mut(victim).expect("victim creature");
        creature
            .unit
            .values()
            .set_u32(offsets::UNIT_FIELD_MAXHEALTH, 100_000);
        creature
            .unit
            .values()
            .set_u32(offsets::UNIT_FIELD_HEALTH, 100_000);
        creature.unit.values().set_u32(
            offsets::UNIT_FIELD_RESISTANCES + school as u16,
            res_field as u32,
        );
    }
    install_holders(&mut fix.map, victim, &res22);
    install_holders(&mut fix.map, caster, &pen123);
    // Input cross-checks: the private resist factor reads these three.
    let got_caster_lvl = fix.map.unit_level(caster);
    let got_vict_lvl = fix.map.unit_level(victim);
    if got_caster_lvl != caster_lvl || got_vict_lvl != vict_lvl {
        ctx.fail(vec_tag(
            id,
            &format!(
                "levels: rust {got_caster_lvl}/{got_vict_lvl} vs lean {caster_lvl}/{vict_lvl}"
            ),
        ));
    }
    let got_vic_res = fix.map.unit_resistance(victim, school);
    if got_vic_res != want_vic_res {
        ctx.fail(vec_tag(
            id,
            &format!("unit_resistance: rust {got_vic_res} vs lean {want_vic_res}"),
        ));
    }
    // Reseed after fixture setup (creature summons draw the map RNG).
    fix.map.rng = WorldRng::from_seed(seed);
    let hp_before = fix.map.unit_value_u32(victim, offsets::UNIT_FIELD_HEALTH);
    let holder = if is_dot { Some(spell.id) } else { None };
    fix.map
        .school_damage(caster, &spell, victim, base_damage, 0, holder, None, None);
    let hp_after = fix.map.unit_value_u32(victim, offsets::UNIT_FIELD_HEALTH);
    let _ = fix.map.drain_events();
    let got_delta = hp_before.saturating_sub(hp_after);
    if got_delta != want_delta {
        ctx.fail(vec_tag(
            id,
            &format!("HP delta: rust {got_delta} vs lean {want_delta}"),
        ));
    }
    // No crit coin on CANT_CRIT spells (JEF-341 restage), so pre-resist
    // damage is exactly `base_damage` and the resisted slice is arithmetic.
    let got_resisted = base_damage - got_delta as i32;
    if got_resisted != want_resisted {
        ctx.fail(vec_tag(
            id,
            &format!("resisted: rust {got_resisted} vs lean {want_resisted}"),
        ));
    }
}

#[allow(clippy::too_many_lines)]
#[allow(clippy::cast_possible_truncation)]
fn check_pushback(
    ctx: &mut Ctx,
    id: u32,
    inj: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) {
    // In-flight cast's spell: id, mod-matching family/flags, ignores
    // bit, interrupt flags (the interference path reads only these).
    let (cast_id, cast_ex3, cast_family, cast_famflags, cast_intr) = match get(inj, "cast_spell") {
        Ok(v) => match as_obj(v, "cast_spell") {
            Ok(o) => {
                let num = |key: &str| get(o, key).and_then(|v| as_u32(v, key));
                match (
                    num("id"),
                    num("ex3"),
                    num("family"),
                    num("famflags"),
                    num("intr"),
                ) {
                    (Ok(cid), Ok(cex3), Ok(cfam), Ok(cflags), Ok(cintr)) => {
                        (cid, cex3, cfam, cflags, cintr)
                    }
                    _ => {
                        return ctx.fail(vec_tag(id, "cast_spell fields"));
                    }
                }
            }
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let vict_player = match get(inj, "vict_player") {
        Ok(v) => match as_bool(v, "vict_player") {
            Ok(b) => b,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let roll = match get(inj, "roll") {
        Ok(v) => match as_u32(v, "roll") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let mod_holders = match get(inj, "mod_holders") {
        Ok(v) => match as_arr(v, "mod_holders") {
            Ok(items) => match parse_holders(items, "mod_holders") {
                Ok(h) => h,
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            },
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let mod_sources = match get(inj, "mod_sources") {
        Ok(v) => match as_arr(v, "mod_sources") {
            Ok(items) => match parse_mod_sources(items) {
                Ok(s) => s,
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            },
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let pb149 = match get(inj, "pb149_holders") {
        Ok(v) => match as_arr(v, "pb149_holders") {
            Ok(items) => match parse_holders(items, "pb149_holders") {
                Ok(h) => h,
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            },
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_delayed = match get(lean, "delayed") {
        Ok(v) => match as_bool(v, "delayed") {
            Ok(b) => b,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_present = match get(lean, "cast_present") {
        Ok(v) => match as_bool(v, "cast_present") {
            Ok(b) => b,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_flat = match get(lean, "mod_flat") {
        Ok(v) => match as_i32(v, "mod_flat") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_pct = match get(lean, "mod_pct") {
        Ok(v) => match as_i32(v, "mod_pct") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_149 = match get(lean, "aura149") {
        Ok(v) => match as_i32(v, "aura149") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    if roll > 99 {
        return ctx.fail(vec_tag(id, "roll out of range"));
    }
    let seed = match find_seed_resist_roll(ctx, roll) {
        Ok(s) => s,
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let mut templates = Vec::new();
    if !vict_player {
        templates.push((VIC_ENTRY, 60, 1, 0));
    }
    let mut stores = stores_with_creatures(&templates);
    stores.spells.spells.insert(
        cast_id,
        SpellEntry {
            id: cast_id,
            attributes_ex3: cast_ex3,
            spell_family_name: cast_family,
            spell_family_flags: u64::from(cast_famflags),
            interrupt_flags: cast_intr,
            ..Default::default()
        },
    );
    install_mod_sources(&mut stores, &mod_sources);
    let mut fix = test_map(seed, stores);
    let bystander = spawn_player(&mut fix, BYSTANDER, 60, PX, PY, PZ, 0.0);
    let victim = spawn_actor(
        &mut fix,
        bystander,
        VICTIM_GUID,
        60,
        vict_player,
        VIC_ENTRY,
        PX,
        PY,
        PZ,
        0.0,
    );
    if vict_player {
        let entry = fix.map.players.get_mut(&victim).expect("victim player");
        entry
            .player
            .unit
            .values()
            .set_u32(offsets::UNIT_FIELD_MAXHEALTH, 100_000);
        entry
            .player
            .unit
            .values()
            .set_u32(offsets::UNIT_FIELD_HEALTH, 100_000);
    } else {
        let creature = fix.map.creature_mut(victim).expect("victim creature");
        creature
            .unit
            .values()
            .set_u32(offsets::UNIT_FIELD_MAXHEALTH, 100_000);
        creature
            .unit
            .values()
            .set_u32(offsets::UNIT_FIELD_HEALTH, 100_000);
    }
    // The damage driver must see zero resistance (binary fear, no bump
    // at even levels / player victim); fail loudly on fixture pollution.
    let vic_res = fix
        .map
        .unit_resistance(victim, mangos_spells::defines::school::FIRE);
    if vic_res != 0 {
        return ctx.fail(vec_tag(
            id,
            &format!("victim fire resistance polluted: {vic_res}"),
        ));
    }
    install_holders(&mut fix.map, victim, &mod_holders);
    install_holders(&mut fix.map, victim, &pb149);
    let cast_spell = fix
        .map
        .stores
        .spells
        .get(cast_id)
        .expect("installed cast spell")
        .clone();
    check_mod_scan(
        ctx,
        id,
        "pushback",
        &mut fix,
        victim,
        &cast_spell,
        spellmod::NOT_LOSE_CASTING_TIME,
        want_flat,
        want_pct,
    );
    let got_149 = aura_sum(
        &fix.map,
        victim,
        mangos_spells::defines::aura::RESIST_PUSHBACK,
        None,
    );
    if got_149 != want_149 {
        ctx.fail(vec_tag(
            id,
            &format!("victim 149 sum: rust {got_149} vs lean {want_149}"),
        ));
    }
    // In-flight preparing cast with headroom (no delay clamp).
    fix.map.casts.insert(
        victim,
        ActiveCast {
            spell_id: cast_id,
            target: CastTarget::SelfCast,
            remaining_ms: 1000,
            total_ms: 3000,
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
            custom_base_points: [None; 3],
            triggered_by_aura_spell: 0,
            triggered_by_spell: 0,
            script_effect_pick: None,
            position: Position {
                x: PX,
                y: PY,
                z: PZ,
                o: 0.0,
            },
            original_caster: None,
        },
    );
    // Damage driver (invariant): binary CANT_CRIT fear, base 100
    // (JEF-341: CANT_CRIT suppresses the crit roll with no RNG draw;
    // IGNORE_MODS still rolls and would shift the stream).
    // Stream is `[ditheru frand, interference irand]`; the resist
    // finder matches the second draw exactly.
    let mut dmg_spell = SpellEntry {
        id: 71230,
        dmg_class: mangos_spells::defines::dmg_class::MAGIC,
        school: mangos_spells::defines::school::FIRE,
        attributes_ex2: 0x2000_0000,
        ..Default::default()
    };
    dmg_spell.effects[0].effect = mangos_spells::defines::effect::APPLY_AURA;
    dmg_spell.effects[0].apply_aura_name = 7;
    fix.map.rng = WorldRng::from_seed(seed);
    let hp_before = fix.map.unit_value_u32(victim, offsets::UNIT_FIELD_HEALTH);
    fix.map
        .school_damage(bystander, &dmg_spell, victim, 100, 0, None, None, None);
    let hp_after = fix.map.unit_value_u32(victim, offsets::UNIT_FIELD_HEALTH);
    let got_delta = hp_before.saturating_sub(hp_after);
    if got_delta != 100 {
        ctx.fail(vec_tag(
            id,
            &format!("driver HP delta: rust {got_delta} vs 100"),
        ));
    }
    let mut delayed_packets = 0u32;
    for event in fix.map.drain_events() {
        if let crate::map::MapEvent::Packet { to, packet } = event {
            if to == victim && packet.opcode() == op::SMSG_SPELL_DELAYED {
                delayed_packets += 1;
            }
        }
    }
    let got_delayed = delayed_packets == 1;
    if !got_delayed && delayed_packets > 1 {
        ctx.fail(vec_tag(
            id,
            &format!("{delayed_packets} DELAYED packets (double interference?)"),
        ));
    }
    if got_delayed != want_delayed {
        ctx.fail(vec_tag(
            id,
            &format!("delayed: rust {got_delayed} vs lean {want_delayed}"),
        ));
    }
    let got_present = fix.map.casts.contains_key(&victim);
    if got_present != want_present {
        ctx.fail(vec_tag(
            id,
            &format!("cast present: rust {got_present} vs lean {want_present}"),
        ));
    }
}

/// Find a seed whose post-`ditheru` stream draws `irand(0, 99) == roll`:
/// one `frand01()` skipped, then the integer roll must match exactly.
#[allow(clippy::cast_possible_wrap)]
fn find_seed_resist_roll(ctx: &mut Ctx, roll: u32) -> Result<u64, String> {
    if let Some(seed) = ctx.resist_seeds.get(&roll) {
        return Ok(*seed);
    }
    for seed in 0..20_000_000u64 {
        let mut mirror = WorldRng::from_seed(seed);
        let _ = mirror.frand01();
        if mirror.irand(0, 99) == roll as i32 {
            ctx.resist_seeds.insert(roll, seed);
            return Ok(seed);
        }
    }
    Err(format!("no resist seed for roll {roll} within cap"))
}

#[allow(clippy::too_many_lines)]
#[allow(clippy::cast_possible_truncation)]
#[allow(clippy::cast_possible_wrap)]
#[allow(clippy::cast_sign_loss)]
fn check_dispatch(
    ctx: &mut Ctx,
    id: u32,
    inj: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) {
    let spell = match get(inj, "spell") {
        Ok(v) => match as_obj(v, "spell") {
            Ok(o) => match spell_from_echo(o) {
                Ok(s) => s,
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            },
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let flag = |key: &str| -> Result<bool, String> {
        match get(inj, key) {
            Ok(v) => as_bool(v, key),
            Err(err) => Err(err),
        }
    };
    let same_unit = match flag("same_unit") {
        Ok(b) => b,
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let cast_player = match flag("cast_player") {
        Ok(b) => b,
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let vict_player = match flag("vict_player") {
        Ok(b) => b,
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let evading = match flag("evading") {
        Ok(b) => b,
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let school_imm = match flag("school_imm") {
        Ok(b) => b,
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let mech_imm = match flag("mech_imm") {
        Ok(b) => b,
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let victim_alive = match flag("victim_alive") {
        Ok(b) => b,
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let no_defense = match flag("no_defense") {
        Ok(b) => b,
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let refl28 = match get(inj, "refl28_holders") {
        Ok(v) => match as_arr(v, "refl28_holders") {
            Ok(items) => match parse_holders(items, "refl28_holders") {
                Ok(h) => h,
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            },
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let refl74 = match get(inj, "refl74_holders") {
        Ok(v) => match as_arr(v, "refl74_holders") {
            Ok(items) => match parse_holders(items, "refl74_holders") {
                Ok(h) => h,
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            },
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let coin = |key: &str| -> Result<f32, String> {
        match get(inj, key) {
            Ok(v) => match as_rat(v, key) {
                Ok(r) => rat_to_f32_exact(r, key),
                Err(err) => Err(err),
            },
            Err(err) => Err(err),
        }
    };
    let first_lo = match coin("coinA_lo") {
        Ok(f) => f,
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let first_hi = match coin("coinA_hi") {
        Ok(f) => f,
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let second_lo = match coin("coinB_lo") {
        Ok(f) => f,
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let second_hi = match coin("coinB_hi") {
        Ok(f) => f,
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let num = |obj: &BTreeMap<String, Json>, key: &str| -> Result<u32, String> {
        match get(obj, key) {
            Ok(v) => as_u32(v, key),
            Err(err) => Err(err),
        }
    };
    let roll_kind = match num(lean, "roll_kind") {
        Ok(n) => n,
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_hit = match get(lean, "expect_hit") {
        Ok(v) => match as_bool(v, "expect_hit") {
            Ok(b) => b,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_miss = match num(lean, "miss_byte") {
        Ok(n) => n,
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_reflect = match num(lean, "reflect_byte") {
        Ok(n) => n,
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_dmg_imm = match get(lean, "dmg_imm") {
        Ok(v) => match as_bool(v, "dmg_imm") {
            Ok(b) => b,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_spell_imm = match get(lean, "spell_imm") {
        Ok(v) => match as_bool(v, "spell_imm") {
            Ok(b) => b,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_evade = match get(lean, "evade") {
        Ok(v) => match as_bool(v, "evade") {
            Ok(b) => b,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_positive = match get(lean, "positive") {
        Ok(v) => match as_bool(v, "positive") {
            Ok(b) => b,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_flat28 = match get(lean, "refl_flat28") {
        Ok(v) => match as_i32(v, "refl_flat28") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_mask74 = match get(lean, "refl_mask74") {
        Ok(v) => match as_i32(v, "refl_mask74") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_hit100 = match get(lean, "hit100") {
        Ok(v) => match as_i32(v, "hit100") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let school = spell.school;
    if school > 6 {
        return ctx.fail(vec_tag(id, &format!("school {school} out of range")));
    }
    if roll_kind > 3 || want_miss > 255 || want_reflect > 255 {
        return ctx.fail(vec_tag(id, "kind/bytes out of range"));
    }
    // Nested melee sub-case (kind 2 only): canonical bare inputs,
    // asserted field-for-field (the outcome chunk owns the formula;
    // dispatch owns the routing of its verdict).
    let mut melee_roll = 0u32;
    let mut melee_hit = (0i128, 1i128);
    if roll_kind == 2 {
        let (minj, mlean) = match (get(inj, "melee"), get(lean, "melee_lean")) {
            (Ok(v), Ok(w)) => match (as_obj(v, "melee"), as_obj(w, "melee_lean")) {
                (Ok(a), Ok(b)) => (a.clone(), b.clone()),
                _ => return ctx.fail(vec_tag(id, "nested melee not objects")),
            },
            _ => return ctx.fail(vec_tag(id, "nested melee missing")),
        };
        let mnum = |key: &str| num(&minj, key);
        let check = |ok: bool, what: &str| {
            if !ok {
                return Err(vec_tag(id, &format!("melee not canonical: {what}")));
            }
            Ok(())
        };
        let mut fail: Option<String> = None;
        let mut run = |ok: bool, what: &str| {
            if fail.is_none() {
                if let Err(err) = check(ok, what) {
                    fail = Some(err);
                }
            }
        };
        run(mnum("att_lvl") == Ok(60), "att_lvl");
        run(mnum("vic_lvl") == Ok(60), "vic_lvl");
        run(
            get(&minj, "att_player").and_then(|v| as_bool(v, "att_player")) == Ok(true),
            "att_player",
        );
        run(
            get(&minj, "vic_player").and_then(|v| as_bool(v, "vic_player")) == Ok(true),
            "vic_player",
        );
        run(
            get(&minj, "behind").and_then(|v| as_bool(v, "behind")) == Ok(false),
            "behind",
        );
        run(mnum("stand") == Ok(0), "stand");
        let rat_eq = |key: &str, want: i128| {
            get(&minj, key)
                .and_then(|v| as_rat(v, key))
                .is_ok_and(|(n, d)| n == want * d)
        };
        run(rat_eq("dodge", 5), "dodge");
        run(rat_eq("parry", 5), "parry");
        run(rat_eq("block", 0), "block");
        run(mnum("vic_flags") == Ok(0), "vic_flags");
        for key in [
            "mech_holders",
            "mod_holders",
            "mod_sources",
            "hit_holders",
            "hit_sources",
            "vic_holders",
        ] {
            run(
                get(&minj, key)
                    .and_then(|v| as_arr(v, key))
                    .is_ok_and(std::vec::Vec::is_empty),
                key,
            );
        }
        run(
            get(&minj, "has_item").and_then(|v| as_bool(v, "has_item")) == Ok(false),
            "has_item",
        );
        run(
            get(&mlean, "expects_coin").and_then(|v| as_bool(v, "expects_coin")) == Ok(false),
            "expects_coin",
        );
        if let Some(err) = fail {
            return ctx.fail(err);
        }
        melee_roll = match mnum("roll") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        };
        melee_hit = match get(&mlean, "hit") {
            Ok(v) => match as_rat(v, "hit") {
                Ok(r) => r,
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            },
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        };
        let nested_verdict = match get(&mlean, "verdict") {
            Ok(v) => match as_obj(v, "verdict") {
                Ok(o) => match num(o, "u8") {
                    Ok(n) => n,
                    Err(err) => return ctx.fail(vec_tag(id, &err)),
                },
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            },
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        };
        let top_verdict = match num(lean, "melee_verdict") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        };
        if nested_verdict != top_verdict {
            return ctx.fail(vec_tag(id, "nested verdict != top verdict"));
        }
    }
    // Immunity-template stores (masks from the golden inputs).
    let school_mask = if school_imm { 1u32 << school } else { 0 };
    let mech_mask = if mech_imm {
        if spell.mechanic < 1 {
            return ctx.fail(vec_tag(id, "mech immunity with mechanic 0"));
        }
        1u32 << (spell.mechanic - 1)
    } else {
        0
    };
    let mut immune_rows = Vec::new();
    if !cast_player {
        immune_rows.push((ATT_ENTRY, 60, school_mask, mech_mask));
    }
    if !vict_player && !same_unit {
        immune_rows.push((VIC_ENTRY, 60, school_mask, mech_mask));
    }
    let mut stores = stores_with_immune(&immune_rows);
    stores.spells.spells.insert(spell.id, spell.clone());
    let mut fix = test_map(u64::from(id) + 1, stores);
    let bystander = spawn_player(&mut fix, BYSTANDER, 60, PX, PY, PZ, 0.0);
    let caster = spawn_actor(
        &mut fix,
        bystander,
        CASTER_GUID,
        60,
        cast_player,
        ATT_ENTRY,
        PX + 2.0,
        PY,
        PZ,
        std::f32::consts::PI,
    );
    let victim = if same_unit {
        caster
    } else {
        spawn_actor(
            &mut fix,
            bystander,
            VICTIM_GUID,
            60,
            vict_player,
            VIC_ENTRY,
            PX,
            PY,
            PZ,
            0.0,
        )
    };
    // JEF-502: victim defense at level maxima (all dispatch victims
    // are level 60; nested melee sub-cases never carry `vic_def`,
    // so the default plant keeps every old vector identical).
    // `same_unit` victims plant on the caster (players only; a
    // creature caster plants nothing, matching the maxima read).
    if plant_victim_defense(ctx, id, &mut fix, inj, victim, 60, victim.is_player()) {
        return;
    }
    if vict_player || (same_unit && cast_player) {
        let entry = fix.map.players.get_mut(&victim).expect("victim player");
        entry
            .player
            .unit
            .values()
            .set_u32(offsets::UNIT_FIELD_MAXHEALTH, 100_000);
        entry
            .player
            .unit
            .values()
            .set_u32(offsets::UNIT_FIELD_HEALTH, 100_000);
        entry
            .player
            .unit
            .values()
            .set_u32(offsets::UNIT_FIELD_BYTES_1, 0);
        entry
            .player
            .unit
            .values()
            .set_f32(offsets::PLAYER_DODGE_PERCENTAGE, 5.0);
        entry
            .player
            .unit
            .values()
            .set_f32(offsets::PLAYER_PARRY_PERCENTAGE, 5.0);
    } else {
        let creature = fix.map.creature_mut(victim).expect("victim creature");
        creature
            .unit
            .values()
            .set_u32(offsets::UNIT_FIELD_MAXHEALTH, 100_000);
        creature
            .unit
            .values()
            .set_u32(offsets::UNIT_FIELD_HEALTH, 100_000);
    }
    install_holders(&mut fix.map, victim, &refl28);
    install_holders(&mut fix.map, victim, &refl74);
    // Evade plant: creature victims take the script flag (player
    // victims have no AI record, so the plant is a no-op there —
    // matching the model's creature-only gate either way).
    if evading {
        if let Some(ai) = fix.map.ai.get_mut(&victim) {
            ai.evading = true;
        }
    }
    // EXC-CBT-8 plants (after the health pin so death lands on
    // the pinned pools): dead victims via the production kill
    // path, `NO_SPELL_DEFENSE` via the creature static flags.
    // `IGNORE_RESISTANCES` rides the spell echo's ex4 bit.
    if !victim_alive {
        fix.map.kill_unit(victim, Some(caster));
    }
    if no_defense {
        fix.map
            .creature_mut(victim)
            .expect("no-defense victim is a creature")
            .info
            .static_flags1 = crate::spells::STATIC_FLAG_NO_SPELL_DEFENSE;
    }
    if roll_kind == 2 {
        let in_arc = fix.map.has_in_arc(victim, caster, std::f32::consts::PI);
        if !in_arc {
            return ctx.fail(vec_tag(id, "facing fixture broken (front)"));
        }
    }
    // Input cross-checks: the real immunity/positive/reflect/hit paths.
    #[allow(clippy::cast_possible_wrap)]
    let mask_i32 = 1i32 << school;
    let got_dmg_imm = fix.map.is_immune_to_damage(victim, mask_i32, Some(&spell));
    if got_dmg_imm != want_dmg_imm {
        ctx.fail(vec_tag(
            id,
            &format!("dmg immune: rust {got_dmg_imm} vs lean {want_dmg_imm}"),
        ));
    }
    let got_spell_imm = fix.map.is_immune_to_spell(victim, &spell, false);
    if got_spell_imm != want_spell_imm {
        ctx.fail(vec_tag(
            id,
            &format!("spell immune: rust {got_spell_imm} vs lean {want_spell_imm}"),
        ));
    }
    let got_evade = victim.is_creature() && fix.map.is_in_evade_mode(victim);
    if got_evade != want_evade {
        ctx.fail(vec_tag(
            id,
            &format!("evade: rust {got_evade} vs lean {want_evade}"),
        ));
    }
    let got_alive = fix.map.unit_is_alive(victim);
    if got_alive != victim_alive {
        ctx.fail(vec_tag(
            id,
            &format!("victim alive: rust {got_alive} vs lean {victim_alive}"),
        ));
    }
    let got_no_defense = fix
        .map
        .creature(victim)
        .is_some_and(|c| c.info.static_flags1 & crate::spells::STATIC_FLAG_NO_SPELL_DEFENSE != 0);
    if got_no_defense != no_defense {
        ctx.fail(vec_tag(
            id,
            &format!("no defense: rust {got_no_defense} vs lean {no_defense}"),
        ));
    }
    let got_positive = spell.is_positive_spell();
    if got_positive != want_positive {
        ctx.fail(vec_tag(
            id,
            &format!("positive: rust {got_positive} vs lean {want_positive}"),
        ));
    }
    let got_28 = aura_sum(
        &fix.map,
        victim,
        mangos_spells::defines::aura::REFLECT_SPELLS,
        None,
    );
    if got_28 != want_flat28 {
        ctx.fail(vec_tag(
            id,
            &format!("reflect 28 sum: rust {got_28} vs lean {want_flat28}"),
        ));
    }
    let got_74 = aura_sum(
        &fix.map,
        victim,
        mangos_spells::defines::aura::REFLECT_SPELLS_SCHOOL,
        Some(mask_i32),
    );
    if got_74 != want_mask74 {
        ctx.fail(vec_tag(
            id,
            &format!("reflect 74 sum: rust {got_74} vs lean {want_mask74}"),
        ));
    }
    let got_hit = fix.map.magic_hit_chance(caster, victim, &spell, None);
    #[allow(clippy::cast_precision_loss)]
    let expected_hit = want_hit100 as f32 / 100.0;
    if got_hit.to_bits() != expected_hit.to_bits() {
        ctx.fail(vec_tag(
            id,
            &format!("magic hit cross-check: rust {got_hit} vs lean {want_hit100}/100"),
        ));
    }
    if roll_kind == 2 {
        let got_melee_hit = fix.map.melee_spell_hit_chance(caster, victim, &spell, None);
        check_rat_close(
            ctx,
            id,
            "dispatch melee hit cross-check",
            got_melee_hit,
            melee_hit,
            CHANCE_TOL,
        );
    }
    // Seed plan by roll kind.
    let seed = match roll_kind {
        0 => u64::from(id) + 1,
        1 => match find_seed_coin(ctx, first_lo, first_hi) {
            Ok(s) => s,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        2 => match find_seed_for_urand(ctx, melee_roll) {
            Ok(s) => s,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        3 => match find_seed_two_coins(first_lo, first_hi, second_lo, second_hi) {
            Ok(s) => s,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        _ => return ctx.fail(vec_tag(id, "bad roll_kind")),
    };
    fix.map.rng = WorldRng::from_seed(seed);
    let cast = ActiveCast {
        spell_id: spell.id,
        target: CastTarget::Unit(victim),
        remaining_ms: 0,
        total_ms: 0,
        triggered: true,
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
        custom_base_points: [None; 3],
        triggered_by_aura_spell: 0,
        triggered_by_spell: 0,
        script_effect_pick: None,
        position: Position {
            x: PX + 2.0,
            y: PY,
            z: PZ,
            o: 0.0,
        },
        original_caster: None,
    };
    fix.map.execute_cast(caster, cast);
    let mut go_bodies: Vec<Vec<u8>> = Vec::new();
    for event in fix.map.drain_events() {
        if let crate::map::MapEvent::Packet { packet, .. } = event {
            if packet.opcode() == op::SMSG_SPELL_GO {
                go_bodies.push(packet.body().to_vec());
            }
        }
    }
    if go_bodies.is_empty() {
        return ctx.fail(vec_tag(id, "no GO packet sent"));
    }
    for body in &go_bodies[1..] {
        if body != &go_bodies[0] {
            return ctx.fail(vec_tag(id, "GO bodies differ across recipients"));
        }
    }
    let (go_spell, go_hits, go_misses) = match decode_spell_go(&go_bodies[0]) {
        Ok(t) => t,
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    if go_spell != spell.id {
        ctx.fail(vec_tag(
            id,
            &format!("GO spell: rust {go_spell} vs lean {}", spell.id),
        ));
    }
    let vraw = victim.raw();
    if want_hit {
        if go_hits != vec![vraw] || !go_misses.is_empty() {
            ctx.fail(vec_tag(
                id,
                &format!("GO hit: rust hits {go_hits:?} misses {go_misses:?}"),
            ));
        }
    } else {
        let want_refl = if want_miss == u32::from(crate::spells::SPELL_MISS_REFLECT) {
            Some(want_reflect as u8)
        } else {
            None
        };
        if !go_hits.is_empty() || go_misses != vec![(vraw, want_miss as u8, want_refl)] {
            ctx.fail(vec_tag(
                id,
                &format!("GO miss: rust hits {go_hits:?} misses {go_misses:?}"),
            ));
        }
    }
}

/// Find a seed whose first two `frand01() * 100` draws land in
/// `[lo1, hi1)` and `[lo2, hi2)` (reflect-no-then-magic dispatch).
fn find_seed_two_coins(lo1: f32, hi1: f32, lo2: f32, hi2: f32) -> Result<u64, String> {
    for seed in 0..20_000_000u64 {
        let mut mirror = WorldRng::from_seed(seed);
        let first = mirror.frand01() * 100.0;
        let second = mirror.frand01() * 100.0;
        if lo1 <= first && first < hi1 && lo2 <= second && second < hi2 {
            return Ok(seed);
        }
    }
    Err(format!(
        "no two-coin seed for [{lo1}, {hi1}) x [{lo2}, {hi2}) within cap"
    ))
}

/// Find a seed whose first `frand01() * 100` draw lands in `[lo, hi)`.
fn find_seed_coin(ctx: &mut Ctx, lo: f32, hi: f32) -> Result<u64, String> {
    let key = (lo.to_bits(), hi.to_bits());
    if let Some(seed) = ctx.coin_seeds.get(&key) {
        return Ok(*seed);
    }
    for seed in 0..20_000_000u64 {
        let mut mirror = WorldRng::from_seed(seed);
        let coin = mirror.frand01() * 100.0;
        if lo <= coin && coin < hi {
            ctx.coin_seeds.insert(key, seed);
            return Ok(seed);
        }
    }
    Err(format!("no coin seed for [{lo}, {hi}) within cap"))
}

#[allow(clippy::too_many_lines)]
#[allow(clippy::cast_possible_truncation)]
#[allow(clippy::cast_possible_wrap)]
#[allow(clippy::cast_sign_loss)]
fn check_damage_crit(
    ctx: &mut Ctx,
    id: u32,
    inj: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) {
    macro_rules! req_u32 {
        ($key:expr) => {
            match get(inj, $key) {
                Ok(v) => match as_u32(v, $key) {
                    Ok(n) => n,
                    Err(err) => return ctx.fail(vec_tag(id, &err)),
                },
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            }
        };
    }
    macro_rules! req_holders {
        ($key:expr) => {
            match get(inj, $key) {
                Ok(v) => match as_arr(v, $key) {
                    Ok(items) => match parse_holders(items, $key) {
                        Ok(h) => h,
                        Err(err) => return ctx.fail(vec_tag(id, &err)),
                    },
                    Err(err) => return ctx.fail(vec_tag(id, &err)),
                },
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            }
        };
    }
    let spell = match get(inj, "spell") {
        Ok(v) => match as_obj(v, "spell") {
            Ok(o) => match spell_from_echo(o) {
                Ok(s) => s,
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            },
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let caster_player = match get(inj, "caster_player") {
        Ok(v) => match as_bool(v, "caster_player") {
            Ok(b) => b,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let is_dot = match get(inj, "is_dot") {
        Ok(v) => match as_bool(v, "is_dot") {
            Ok(b) => b,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let class_id = req_u32!("class_id");
    let level = req_u32!("level");
    let base_damage = match get(inj, "base_damage") {
        Ok(v) => match as_i32(v, "base_damage") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let rat_f32 = |key: &str, obj: &BTreeMap<String, Json>| -> Result<f32, String> {
        match get(obj, key) {
            Ok(v) => match as_rat(v, key) {
                Ok(r) => rat_to_f32_exact(r, key),
                Err(err) => Err(err),
            },
            Err(err) => Err(err),
        }
    };
    let intellect = match rat_f32("intellect", inj) {
        Ok(f) => f,
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let coin_lo = match rat_f32("coin_lo", inj) {
        Ok(f) => f,
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let coin_hi = match rat_f32("coin_hi", inj) {
        Ok(f) => f,
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let mod7 = req_holders!("mod7_holders");
    let mod15 = req_holders!("mod15_holders");
    let crit57_holders = req_holders!("crit57_holders");
    let crit71_holders = req_holders!("crit71_holders");
    let victim179_holders = req_holders!("victim179_holders");
    let shatter_holders = req_holders!("shatter_holders");
    let frozen_holders = req_holders!("frozen_holders");
    let mod7src = match get(inj, "mod7_sources") {
        Ok(v) => match as_arr(v, "mod7_sources") {
            Ok(items) => match parse_mod_sources(items) {
                Ok(s) => s,
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            },
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let mod15src = match get(inj, "mod15_sources") {
        Ok(v) => match as_arr(v, "mod15_sources") {
            Ok(items) => match parse_mod_sources(items) {
                Ok(s) => s,
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            },
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_crit = match get(lean, "crit") {
        Ok(v) => match as_bool(v, "crit") {
            Ok(b) => b,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_delta = match get(lean, "delta") {
        Ok(v) => match as_rat(v, "delta") {
            Ok((num, den)) => {
                if den != 1 || num < 0 || num > u32::MAX as i128 {
                    return ctx.fail(vec_tag(id, &format!("delta {num}/{den} not a u32")));
                }
                num as u32
            }
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_chance = match get(lean, "chance") {
        Ok(v) => match as_rat(v, "chance") {
            Ok(r) => r,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_flat7 = match get(lean, "mod7_flat") {
        Ok(v) => match as_i32(v, "mod7_flat") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_pct7 = match get(lean, "mod7_pct") {
        Ok(v) => match as_i32(v, "mod7_pct") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_flat15 = match get(lean, "mod15_flat") {
        Ok(v) => match as_i32(v, "mod15_flat") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_pct15 = match get(lean, "mod15_pct") {
        Ok(v) => match as_i32(v, "mod15_pct") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_57 = match get(lean, "aura57") {
        Ok(v) => match as_i32(v, "aura57") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_71 = match get(lean, "aura71") {
        Ok(v) => match as_i32(v, "aura71") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_179 = match get(lean, "victim179") {
        Ok(v) => match as_i32(v, "victim179") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    if class_id > 255 || !(1..=255).contains(&level) || base_damage < 0 {
        return ctx.fail(vec_tag(id, "class/level/base out of range"));
    }
    let gates_pass = !is_dot
        && spell.dmg_class == mangos_spells::defines::dmg_class::MAGIC
        && spell.attributes_ex2 & 0x2000_0000 == 0
        && base_damage > 0;
    let seed = if gates_pass {
        match find_seed_coin(ctx, coin_lo, coin_hi) {
            Ok(s) => s,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        }
    } else {
        u64::from(id) + 1
    };
    let mut templates = Vec::new();
    if !caster_player {
        templates.push((ATT_ENTRY, level, 1, 0));
    }
    let mut stores = stores_with_creatures(&templates);
    let mut all_sources = mod7src;
    all_sources.extend(mod15src);
    install_mod_sources(&mut stores, &all_sources);
    install_frozen_source_entries(&mut stores, &frozen_holders);
    let mut fix = test_map(seed, stores);
    let bystander = spawn_player(&mut fix, BYSTANDER, 60, PX, PY, PZ, 0.0);
    let caster = spawn_actor(
        &mut fix,
        bystander,
        CASTER_GUID,
        level as u8,
        caster_player,
        ATT_ENTRY,
        PX,
        PY,
        PZ,
        0.0,
    );
    // Player victim with a deep health pool; the HP delta is the verdict.
    let victim = spawn_player(&mut fix, VICTIM_GUID, 60, PX, PY, PZ, 0.0);
    fix.map
        .players
        .get_mut(&victim)
        .expect("victim player")
        .player
        .unit
        .values()
        .set_u32(offsets::UNIT_FIELD_MAXHEALTH, 100_000);
    fix.map
        .players
        .get_mut(&victim)
        .expect("victim player")
        .player
        .unit
        .values()
        .set_u32(offsets::UNIT_FIELD_HEALTH, 100_000);
    if caster_player {
        let cur = fix.map.unit_value_u32(caster, offsets::UNIT_FIELD_BYTES_0);
        fix.map
            .players
            .get_mut(&caster)
            .expect("caster player")
            .player
            .unit
            .values()
            .set_u32(
                offsets::UNIT_FIELD_BYTES_0,
                (cur & !(0xFF << 8)) | (class_id << 8),
            );
        fix.map
            .players
            .get_mut(&caster)
            .expect("caster player")
            .player
            .unit
            .values()
            .set_u32(offsets::UNIT_FIELD_STAT0 + 3, stat_word(intellect));
        let got_class = fix.map.unit_value_u32(caster, offsets::UNIT_FIELD_BYTES_0) >> 8 & 0xFF;
        if got_class != class_id {
            ctx.fail(vec_tag(
                id,
                &format!("class byte: rust {got_class} vs lean {class_id}"),
            ));
        }
    }
    install_holders(&mut fix.map, caster, &mod7);
    install_holders(&mut fix.map, caster, &mod15);
    install_holders(&mut fix.map, caster, &crit57_holders);
    install_holders(&mut fix.map, caster, &crit71_holders);
    install_holders(&mut fix.map, caster, &shatter_holders);
    install_holders(&mut fix.map, victim, &victim179_holders);
    install_holders(&mut fix.map, victim, &frozen_holders);
    refresh_spell_crit(&mut fix.map, caster);
    check_mod_scan(
        ctx,
        id,
        "damage crit chance",
        &mut fix,
        caster,
        &spell,
        spellmod::CRITICAL_CHANCE,
        want_flat7,
        want_pct7,
    );
    check_mod_scan(
        ctx,
        id,
        "damage crit bonus",
        &mut fix,
        caster,
        &spell,
        spellmod::CRIT_DAMAGE_BONUS,
        want_flat15,
        want_pct15,
    );
    let got_57 = aura_sum(
        &fix.map,
        caster,
        mangos_spells::defines::aura::MOD_SPELL_CRIT_CHANCE,
        None,
    );
    if got_57 != want_57 {
        ctx.fail(vec_tag(
            id,
            &format!("caster 57 sum: rust {got_57} vs lean {want_57}"),
        ));
    }
    #[allow(clippy::cast_possible_wrap)]
    let school_mask = 1i32 << spell.school;
    let got_71 = aura_sum(
        &fix.map,
        caster,
        mangos_spells::defines::aura::MOD_SPELL_CRIT_CHANCE_SCHOOL,
        Some(school_mask),
    );
    if got_71 != want_71 {
        ctx.fail(vec_tag(
            id,
            &format!("caster 71 sum: rust {got_71} vs lean {want_71}"),
        ));
    }
    let got_179 = aura_sum(
        &fix.map,
        victim,
        mangos_spells::defines::aura::MOD_ATTACKER_SPELL_CRIT_CHANCE,
        Some(school_mask),
    );
    if got_179 != want_179 {
        ctx.fail(vec_tag(
            id,
            &format!("victim 179 sum: rust {got_179} vs lean {want_179}"),
        ));
    }
    let got_chance = fix.map.spell_crit_percent(caster, victim, &spell, None);
    check_rat_close(
        ctx,
        id,
        "damage crit chance",
        got_chance,
        want_chance,
        CHANCE_TOL,
    );
    // Reseed after fixture setup: creature summons draw the map RNG
    // (display/level rolls), which would shift the crit coin off the
    // searched first draw. The seed stays the test's RNG input; setup
    // draws are incidental fixture construction, not combat behavior.
    fix.map.rng = WorldRng::from_seed(seed);
    let hp_before = fix.map.unit_value_u32(victim, offsets::UNIT_FIELD_HEALTH);
    let holder = if is_dot { Some(spell.id) } else { None };
    fix.map
        .school_damage(caster, &spell, victim, base_damage, 0, holder, None, None);
    let hp_after = fix.map.unit_value_u32(victim, offsets::UNIT_FIELD_HEALTH);
    let _ = fix.map.drain_events();
    let got_delta = hp_before.saturating_sub(hp_after);
    if got_delta != want_delta {
        ctx.fail(vec_tag(
            id,
            &format!("HP delta: rust {got_delta} vs lean {want_delta}"),
        ));
    }
    let got_crit = base_damage > 0 && got_delta > base_damage as u32;
    if got_crit != want_crit {
        ctx.fail(vec_tag(
            id,
            &format!("crit verdict: rust {got_crit} vs lean {want_crit}"),
        ));
    }
}

/// Heal crit: self-cast (or friendly-cast for the melee-class
/// vector) through the real `execute_cast`; the heal-log
/// `(amount, crit)` is the verdict, with an HP-delta second witness
/// where the victim has room (the creature vector has no log at
/// all, so HP is its only witness).
#[allow(clippy::too_many_lines)]
fn check_heal_crit(
    ctx: &mut Ctx,
    id: u32,
    inj: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) {
    macro_rules! req_u32 {
        ($key:expr) => {
            match get(inj, $key) {
                Ok(v) => match as_u32(v, $key) {
                    Ok(n) => n,
                    Err(err) => return ctx.fail(vec_tag(id, &err)),
                },
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            }
        };
    }
    macro_rules! req_holders {
        ($key:expr) => {
            match get(inj, $key) {
                Ok(v) => match as_arr(v, $key) {
                    Ok(items) => match parse_holders(items, $key) {
                        Ok(h) => h,
                        Err(err) => return ctx.fail(vec_tag(id, &err)),
                    },
                    Err(err) => return ctx.fail(vec_tag(id, &err)),
                },
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            }
        };
    }
    let spell = match get(inj, "spell") {
        Ok(v) => match as_obj(v, "spell") {
            Ok(o) => match spell_from_echo(o) {
                Ok(s) => s,
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            },
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let caster_player = match get(inj, "caster_player") {
        Ok(v) => match as_bool(v, "caster_player") {
            Ok(b) => b,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let class_id = req_u32!("class_id");
    let level = req_u32!("level");
    let rat_f32 = |key: &str, obj: &BTreeMap<String, Json>| -> Result<f32, String> {
        match get(obj, key) {
            Ok(v) => match as_rat(v, key) {
                Ok(r) => rat_to_f32_exact(r, key),
                Err(err) => Err(err),
            },
            Err(err) => Err(err),
        }
    };
    let intellect = match rat_f32("intellect", inj) {
        Ok(f) => f,
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let coin_lo = match rat_f32("coin_lo", inj) {
        Ok(f) => f,
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let coin_hi = match rat_f32("coin_hi", inj) {
        Ok(f) => f,
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let mod7 = req_holders!("mod7_holders");
    let crit57_holders = req_holders!("crit57_holders");
    let crit71_holders = req_holders!("crit71_holders");
    let victim179_holders = req_holders!("victim179_holders");
    let shatter_holders = req_holders!("shatter_holders");
    let frozen_holders = req_holders!("frozen_holders");
    let mod7src = match get(inj, "mod7_sources") {
        Ok(v) => match as_arr(v, "mod7_sources") {
            Ok(items) => match parse_mod_sources(items) {
                Ok(s) => s,
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            },
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_crit = match get(lean, "crit") {
        Ok(v) => match as_bool(v, "crit") {
            Ok(b) => b,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_delta = match get(lean, "delta") {
        Ok(v) => match as_rat(v, "delta") {
            Ok((num, den)) => {
                if den != 1 || num < 0 || num > u32::MAX as i128 {
                    return ctx.fail(vec_tag(id, &format!("delta {num}/{den} not a u32")));
                }
                num as u32
            }
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_chance = match get(lean, "chance") {
        Ok(v) => match as_rat(v, "chance") {
            Ok(r) => r,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_flat7 = match get(lean, "mod7_flat") {
        Ok(v) => match as_i32(v, "mod7_flat") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_pct7 = match get(lean, "mod7_pct") {
        Ok(v) => match as_i32(v, "mod7_pct") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_57 = match get(lean, "aura57") {
        Ok(v) => match as_i32(v, "aura57") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_71 = match get(lean, "aura71") {
        Ok(v) => match as_i32(v, "aura71") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_179 = match get(lean, "victim179") {
        Ok(v) => match as_i32(v, "victim179") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    if class_id > 255 || !(1..=255).contains(&level) {
        return ctx.fail(vec_tag(id, "class/level out of range"));
    }
    let base0 = spell.effects.first().map_or(0, |e| e.base_points);
    // No damage-class gate on the heal path (unlike damage): CANT_CRIT
    // plus a positive base are the whole gate (IGNORE_MODS still
    // rolls, only the mod is skipped).
    let gates_pass = spell.attributes_ex2 & 0x2000_0000 == 0 && base0 > 0;
    // Nested melee sub-case (melee-class heal only): canonical bare
    // inputs asserted field-for-field; the roll must land a hit or
    // the heal never fires. Positive melee heals take the dispatch
    // positivity gate (JEF-514, EXC-CBT-14 NARROWED) with no roll
    // consumed — the nested sub-case still pins the would-be inputs
    // and the separate-victim scene, and the seed plan below goes
    // coin-only for them.
    let has_melee =
        get(inj, "melee").is_ok_and(|v| as_obj(v, "melee").is_ok_and(|o| !o.is_empty()));
    let mut melee_roll = 0u32;
    let mut melee_hit = (0i128, 1i128);
    if has_melee {
        let num = |obj: &BTreeMap<String, Json>, key: &str| -> Result<u32, String> {
            match get(obj, key) {
                Ok(v) => as_u32(v, key),
                Err(err) => Err(err),
            }
        };
        let (minj, mlean) = match (get(inj, "melee"), get(lean, "melee_lean")) {
            (Ok(v), Ok(w)) => match (as_obj(v, "melee"), as_obj(w, "melee_lean")) {
                (Ok(a), Ok(b)) => (a.clone(), b.clone()),
                _ => return ctx.fail(vec_tag(id, "nested melee not objects")),
            },
            _ => return ctx.fail(vec_tag(id, "nested melee missing")),
        };
        let mnum = |key: &str| num(&minj, key);
        let mut bad: Option<String> = None;
        let mut run = |ok: bool, what: &str| {
            if !ok && bad.is_none() {
                bad = Some(what.to_owned());
            }
        };
        run(mnum("att_lvl") == Ok(60), "att_lvl");
        run(mnum("vic_lvl") == Ok(60), "vic_lvl");
        run(
            get(&minj, "att_player").and_then(|v| as_bool(v, "att_player")) == Ok(true),
            "att_player",
        );
        run(
            get(&minj, "vic_player").and_then(|v| as_bool(v, "vic_player")) == Ok(true),
            "vic_player",
        );
        run(
            get(&minj, "behind").and_then(|v| as_bool(v, "behind")) == Ok(false),
            "behind",
        );
        run(mnum("stand") == Ok(0), "stand");
        let rat_eq = |key: &str, want: i128| {
            get(&minj, key)
                .and_then(|v| as_rat(v, key))
                .is_ok_and(|(n, d)| n == want * d)
        };
        run(rat_eq("dodge", 5), "dodge");
        run(rat_eq("parry", 5), "parry");
        run(rat_eq("block", 0), "block");
        for key in [
            "mech_holders",
            "mod_holders",
            "mod_sources",
            "hit_holders",
            "hit_sources",
            "vic_holders",
        ] {
            run(
                get(&minj, key)
                    .and_then(|v| as_arr(v, key))
                    .is_ok_and(std::vec::Vec::is_empty),
                key,
            );
        }
        run(
            get(&mlean, "expects_coin").and_then(|v| as_bool(v, "expects_coin")) == Ok(false),
            "expects_coin",
        );
        if let Some(what) = bad {
            return ctx.fail(vec_tag(id, &format!("melee not canonical: {what}")));
        }
        melee_roll = match mnum("roll") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        };
        melee_hit = match get(&mlean, "hit") {
            Ok(v) => match as_rat(v, "hit") {
                Ok(r) => r,
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            },
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        };
        let nested_verdict = match get(&mlean, "verdict") {
            Ok(v) => match as_obj(v, "verdict") {
                Ok(o) => match num(o, "u8") {
                    Ok(n) => n,
                    Err(err) => return ctx.fail(vec_tag(id, &err)),
                },
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            },
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        };
        if nested_verdict != 0 {
            return ctx.fail(vec_tag(id, "nested melee must hit"));
        }
    }
    // JEF-514 (EXC-CBT-14 NARROWED): the port's dispatch
    // positivity gate consumes no melee draw, so a positive melee
    // heal seeds the crit coin alone. The separate victim here is
    // always a player, so pair friendliness is `caster_player`
    // itself — the same verdict the gate reads. Non-positive
    // melee heals still roll and keep the joint plan.
    let gate_skips_melee = has_melee && spell.is_positive_spell_for(caster_player);
    let seed = if has_melee && !gate_skips_melee {
        match find_seed_urand_coin(ctx, melee_roll, coin_lo, coin_hi) {
            Ok(s) => s,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        }
    } else if gates_pass {
        match find_seed_coin(ctx, coin_lo, coin_hi) {
            Ok(s) => s,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        }
    } else {
        u64::from(id) + 1
    };
    let mut templates = Vec::new();
    if !caster_player {
        templates.push((ATT_ENTRY, level, 1, 0));
    }
    let mut stores = stores_with_creatures(&templates);
    install_mod_sources(&mut stores, &mod7src);
    install_frozen_source_entries(&mut stores, &frozen_holders);
    stores.spells.spells.insert(spell.id, spell.clone());
    let mut fix = test_map(seed, stores);
    let bystander = spawn_player(&mut fix, BYSTANDER, 60, PX, PY, PZ, 0.0);
    let caster = spawn_actor(
        &mut fix,
        bystander,
        CASTER_GUID,
        level as u8,
        caster_player,
        ATT_ENTRY,
        PX,
        PY,
        PZ,
        0.0,
    );
    // Melee-class heal: a separate friendly player carries both the
    // melee fixtures and the heal target. Otherwise the caster heals
    // itself.
    let victim = if has_melee {
        spawn_player(&mut fix, VICTIM_GUID, 60, PX, PY, PZ, 0.0)
    } else {
        caster
    };
    if has_melee {
        // JEF-502: victim defense at level maxima (the heal
        // goldens never carry `vic_def`; the melee cross-check
        // pins maxed defense).
        if plant_victim_defense(ctx, id, &mut fix, inj, victim, 60, true) {
            return;
        }
    }
    if has_melee || !caster_player {
        // Deep damaged pool: the HP delta is the verdict (703) or the
        // only witness (709, creature self-cast, no log packet).
        if caster_player {
            let entry = fix.map.players.get_mut(&victim).expect("victim player");
            entry
                .player
                .unit
                .values()
                .set_u32(offsets::UNIT_FIELD_MAXHEALTH, 100_000);
            entry
                .player
                .unit
                .values()
                .set_u32(offsets::UNIT_FIELD_HEALTH, 99_000);
            entry
                .player
                .unit
                .values()
                .set_f32(offsets::PLAYER_DODGE_PERCENTAGE, 5.0);
            entry
                .player
                .unit
                .values()
                .set_f32(offsets::PLAYER_PARRY_PERCENTAGE, 5.0);
        } else {
            let creature = fix.map.creature_mut(victim).expect("victim creature");
            creature
                .unit
                .values()
                .set_u32(offsets::UNIT_FIELD_MAXHEALTH, 100_000);
            creature
                .unit
                .values()
                .set_u32(offsets::UNIT_FIELD_HEALTH, 99_000);
        }
    }
    if caster_player {
        let cur = fix.map.unit_value_u32(caster, offsets::UNIT_FIELD_BYTES_0);
        fix.map
            .players
            .get_mut(&caster)
            .expect("caster player")
            .player
            .unit
            .values()
            .set_u32(
                offsets::UNIT_FIELD_BYTES_0,
                (cur & !(0xFF << 8)) | (class_id << 8),
            );
        fix.map
            .players
            .get_mut(&caster)
            .expect("caster player")
            .player
            .unit
            .values()
            .set_u32(offsets::UNIT_FIELD_STAT0 + 3, stat_word(intellect));
        let got_class = fix.map.unit_value_u32(caster, offsets::UNIT_FIELD_BYTES_0) >> 8 & 0xFF;
        if got_class != class_id {
            ctx.fail(vec_tag(
                id,
                &format!("class byte: rust {got_class} vs lean {class_id}"),
            ));
        }
    }
    install_holders(&mut fix.map, caster, &mod7);
    install_holders(&mut fix.map, caster, &crit57_holders);
    install_holders(&mut fix.map, caster, &crit71_holders);
    install_holders(&mut fix.map, caster, &shatter_holders);
    install_holders(&mut fix.map, victim, &victim179_holders);
    install_holders(&mut fix.map, victim, &frozen_holders);
    refresh_spell_crit(&mut fix.map, caster);
    check_mod_scan(
        ctx,
        id,
        "heal crit chance",
        &mut fix,
        caster,
        &spell,
        spellmod::CRITICAL_CHANCE,
        want_flat7,
        want_pct7,
    );
    let got_57 = aura_sum(
        &fix.map,
        caster,
        mangos_spells::defines::aura::MOD_SPELL_CRIT_CHANCE,
        None,
    );
    if got_57 != want_57 {
        ctx.fail(vec_tag(
            id,
            &format!("caster 57 sum: rust {got_57} vs lean {want_57}"),
        ));
    }
    #[allow(clippy::cast_possible_wrap)]
    let school_mask = 1i32 << spell.school;
    let got_71 = aura_sum(
        &fix.map,
        caster,
        mangos_spells::defines::aura::MOD_SPELL_CRIT_CHANCE_SCHOOL,
        Some(school_mask),
    );
    if got_71 != want_71 {
        ctx.fail(vec_tag(
            id,
            &format!("caster 71 sum: rust {got_71} vs lean {want_71}"),
        ));
    }
    let got_179 = aura_sum(
        &fix.map,
        victim,
        mangos_spells::defines::aura::MOD_ATTACKER_SPELL_CRIT_CHANCE,
        Some(school_mask),
    );
    if got_179 != want_179 {
        ctx.fail(vec_tag(
            id,
            &format!("victim 179 sum: rust {got_179} vs lean {want_179}"),
        ));
    }
    let got_chance = fix.map.spell_crit_percent(caster, victim, &spell, None);
    check_rat_close(
        ctx,
        id,
        "heal crit chance",
        got_chance,
        want_chance,
        CHANCE_TOL,
    );
    if has_melee {
        let in_arc = fix.map.has_in_arc(victim, caster, std::f32::consts::PI);
        if !in_arc {
            return ctx.fail(vec_tag(id, "facing fixture broken (front)"));
        }
        let got_melee_hit = fix.map.melee_spell_hit_chance(caster, victim, &spell, None);
        check_rat_close(
            ctx,
            id,
            "heal melee hit cross-check",
            got_melee_hit,
            melee_hit,
            CHANCE_TOL,
        );
    }
    // Reseed after fixture setup: creature summons draw the map RNG,
    // which would shift the searched first draw off its interval.
    fix.map.rng = WorldRng::from_seed(seed);
    let hp_before = fix.map.unit_value_u32(victim, offsets::UNIT_FIELD_HEALTH);
    let cast = ActiveCast {
        spell_id: spell.id,
        target: CastTarget::Unit(victim),
        remaining_ms: 0,
        total_ms: 0,
        triggered: true,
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
        custom_base_points: [None; 3],
        triggered_by_aura_spell: 0,
        triggered_by_spell: 0,
        script_effect_pick: None,
        position: Position {
            x: PX + 2.0,
            y: PY,
            z: PZ,
            o: 0.0,
        },
        original_caster: None,
    };
    fix.map.execute_cast(caster, cast);
    let mut heal_logs: Vec<Vec<u8>> = Vec::new();
    let mut go_bodies: Vec<Vec<u8>> = Vec::new();
    for event in fix.map.drain_events() {
        if let crate::map::MapEvent::Packet { packet, .. } = event {
            if packet.opcode() == op::SMSG_SPELLHEALLOG {
                heal_logs.push(packet.body().to_vec());
            }
            if has_melee && packet.opcode() == op::SMSG_SPELL_GO {
                go_bodies.push(packet.body().to_vec());
            }
        }
    }
    let hp_after = fix.map.unit_value_u32(victim, offsets::UNIT_FIELD_HEALTH);
    // The log broadcasts once per nearby player (caster + bystander,
    // plus the separate victim for the melee-class heal); all copies
    // must decode identical.
    let expect_logs = if want_delta > 0 && caster_player {
        usize::from(has_melee) + 2
    } else {
        0
    };
    if heal_logs.len() != expect_logs {
        ctx.fail(vec_tag(
            id,
            &format!(
                "heal log count: rust {} vs lean {expect_logs}",
                heal_logs.len()
            ),
        ));
    }
    if expect_logs > 0 && !heal_logs.is_empty() {
        for (n, body) in heal_logs.iter().enumerate() {
            if *body != heal_logs[0] {
                ctx.fail(vec_tag(id, &format!("heal log {n} differs by recipient")));
            }
        }
        match decode_spell_heal_log(&heal_logs[0]) {
            Ok((got_spell, got_amount, got_crit)) => {
                if got_spell != spell.id {
                    ctx.fail(vec_tag(
                        id,
                        &format!("heal log spell: rust {got_spell} vs lean {}", spell.id),
                    ));
                }
                if got_amount != want_delta {
                    ctx.fail(vec_tag(
                        id,
                        &format!("heal log amount: rust {got_amount} vs lean {want_delta}"),
                    ));
                }
                if got_crit != want_crit {
                    ctx.fail(vec_tag(
                        id,
                        &format!("heal log crit: rust {got_crit} vs lean {want_crit}"),
                    ));
                }
            }
            Err(err) => ctx.fail(vec_tag(id, &err)),
        }
    }
    // HP second witness where the pool has room (703) or the log is
    // absent entirely (709 creature, 705 base-0 self-cast at full HP
    // shows no movement either way).
    let hp_delta = hp_after.saturating_sub(hp_before);
    if (has_melee || !caster_player) && hp_delta != want_delta {
        ctx.fail(vec_tag(
            id,
            &format!("HP delta: rust {hp_delta} vs lean {want_delta}"),
        ));
    }
    if !caster_player {
        let got_crit = base0 > 0 && hp_delta > base0 as u32;
        if got_crit != want_crit {
            ctx.fail(vec_tag(
                id,
                &format!("crit verdict: rust {got_crit} vs lean {want_crit}"),
            ));
        }
    }
    if has_melee {
        if go_bodies.is_empty() {
            ctx.fail(vec_tag(id, "melee heal sent no GO"));
        }
        for body in &go_bodies {
            match decode_spell_go(body) {
                Ok((got_spell, hits, misses)) => {
                    if got_spell != spell.id {
                        ctx.fail(vec_tag(
                            id,
                            &format!("GO spell: rust {got_spell} vs lean {}", spell.id),
                        ));
                    }
                    if !misses.is_empty() {
                        ctx.fail(vec_tag(id, &format!("GO misses {misses:?}, want hit")));
                    }
                    if hits.is_empty() {
                        ctx.fail(vec_tag(id, "GO has no hits, want victim hit"));
                    }
                }
                Err(err) => ctx.fail(vec_tag(id, &err)),
            }
        }
    }
}

/// Dedicated spell-mod scan vectors: no cast, no RNG. The real
/// `apply_spell_mod` scan over the installed holders must equal the
/// composer over the golden sums bit for bit (missing sources skip,
/// same-op amounts accumulate).
fn check_spell_mod(
    ctx: &mut Ctx,
    id: u32,
    inj: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) {
    let spell = match get(inj, "spell") {
        Ok(v) => match as_obj(v, "spell") {
            Ok(o) => match spell_from_echo(o) {
                Ok(s) => s,
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            },
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let op = match get(inj, "op") {
        Ok(v) => match as_u32(v, "op") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let holders = match get(inj, "holders") {
        Ok(v) => match as_arr(v, "holders") {
            Ok(items) => match parse_holders(items, "holders") {
                Ok(h) => h,
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            },
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let sources = match get(inj, "sources") {
        Ok(v) => match as_arr(v, "sources") {
            Ok(items) => match parse_mod_sources(items) {
                Ok(s) => s,
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            },
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_flat = match get(lean, "flat") {
        Ok(v) => match as_i32(v, "flat") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_pct = match get(lean, "pct") {
        Ok(v) => match as_i32(v, "pct") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let mut stores = stores_with_creatures(&[]);
    install_mod_sources(&mut stores, &sources);
    let mut fix = test_map(u64::from(id) + 1, stores);
    let bystander = spawn_player(&mut fix, BYSTANDER, 60, PX, PY, PZ, 0.0);
    let caster = spawn_actor(
        &mut fix,
        bystander,
        CASTER_GUID,
        60,
        true,
        ATT_ENTRY,
        PX,
        PY,
        PZ,
        0.0,
    );
    install_holders(&mut fix.map, caster, &holders);
    check_mod_scan(
        ctx,
        id,
        "spell mod",
        &mut fix,
        caster,
        &spell,
        op,
        want_flat,
        want_pct,
    );
}

/// Find a seed whose first draws are `urand(0, 9999) == roll` and
/// `frand01() * 100` in `[lo, hi)` (joint block-coin search).
fn find_seed_urand_coin(ctx: &mut Ctx, roll: u32, lo: f32, hi: f32) -> Result<u64, String> {
    let key = (roll, lo.to_bits(), hi.to_bits());
    if let Some(seed) = ctx.joint_seeds.get(&key) {
        return Ok(*seed);
    }
    for seed in 0..20_000_000u64 {
        let mut mirror = WorldRng::from_seed(seed);
        if mirror.urand(0, 9999) != roll {
            continue;
        }
        let coin = mirror.frand01() * 100.0;
        if lo <= coin && coin < hi {
            ctx.joint_seeds.insert(key, seed);
            return Ok(seed);
        }
    }
    Err(format!(
        "no joint seed for roll {roll} coin [{lo}, {hi}) within cap"
    ))
}

fn miss_name(byte: u8) -> &'static str {
    match byte {
        0 => "none",
        1 => "miss",
        2 => "resist",
        3 => "dodge",
        4 => "parry",
        5 => "block",
        7 => "immune",
        11 => "reflect",
        _ => "?",
    }
}

#[allow(clippy::too_many_lines)]
fn check_melee_spell_outcome(
    ctx: &mut Ctx,
    id: u32,
    inj: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) {
    let mut spell = match get(inj, "spell") {
        Ok(v) => match as_obj(v, "spell") {
            Ok(o) => match spell_from_echo(o) {
                Ok(s) => s,
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            },
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    macro_rules! req_u32 {
        ($key:expr) => {
            match get(inj, $key) {
                Ok(v) => match as_u32(v, $key) {
                    Ok(n) => n,
                    Err(err) => return ctx.fail(vec_tag(id, &err)),
                },
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            }
        };
    }
    macro_rules! req_bool {
        ($key:expr) => {
            match get(inj, $key) {
                Ok(v) => match as_bool(v, $key) {
                    Ok(b) => b,
                    Err(err) => return ctx.fail(vec_tag(id, &err)),
                },
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            }
        };
    }
    macro_rules! req_rat {
        ($key:expr) => {
            match get(inj, $key) {
                Ok(v) => match as_rat(v, $key) {
                    Ok(r) => r,
                    Err(err) => return ctx.fail(vec_tag(id, &err)),
                },
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            }
        };
    }
    macro_rules! req_holders {
        ($key:expr) => {
            match get(inj, $key) {
                Ok(v) => match as_arr(v, $key) {
                    Ok(items) => match parse_holders(items, $key) {
                        Ok(h) => h,
                        Err(err) => return ctx.fail(vec_tag(id, &err)),
                    },
                    Err(err) => return ctx.fail(vec_tag(id, &err)),
                },
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            }
        };
    }
    let att_lvl = req_u32!("att_lvl");
    let vic_lvl = req_u32!("vic_lvl");
    let att_player: bool = req_bool!("att_player");
    let vic_player: bool = req_bool!("vic_player");
    let behind: bool = req_bool!("behind");
    let stand = req_u32!("stand");
    let dodge = req_rat!("dodge");
    let parry = req_rat!("parry");
    let vic_flags = req_u32!("vic_flags");
    let roll = req_u32!("roll");
    let coin_lo = req_rat!("coin_lo");
    let coin_hi = req_rat!("coin_hi");
    let mech_holders = req_holders!("mech_holders");
    let mod_holders = req_holders!("mod_holders");
    let hit_holders = req_holders!("hit_holders");
    let vic_holders = req_holders!("vic_holders");
    let mod_sources = match get(inj, "mod_sources") {
        Ok(v) => match as_arr(v, "mod_sources") {
            Ok(items) => match parse_mod_sources(items) {
                Ok(s) => s,
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            },
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let hit_sources = match get(inj, "hit_sources") {
        Ok(v) => match as_arr(v, "hit_sources") {
            Ok(items) => match parse_sources(items) {
                Ok(s) => s,
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            },
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let has_item: bool = req_bool!("has_item");
    let item_class = match get(inj, "item_class") {
        Ok(v) => match as_i32(v, "item_class") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let item_sub = req_u32!("item_sub");
    let item_inv = req_u32!("item_inv");
    let want_hit = match get(lean, "hit") {
        Ok(v) => match as_rat(v, "hit") {
            Ok(r) => r,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_mech = match get(lean, "mech_resist") {
        Ok(v) => match as_i32(v, "mech_resist") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_flat = match get(lean, "mod_flat") {
        Ok(v) => match as_i32(v, "mod_flat") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_pct = match get(lean, "mod_pct") {
        Ok(v) => match as_i32(v, "mod_pct") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_bonus = match get(lean, "weapon_bonus") {
        Ok(v) => match as_i32(v, "weapon_bonus") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_vic = match get(lean, "vic_sum") {
        Ok(v) => match as_i32(v, "vic_sum") {
            Ok(n) => n,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let expects_coin = match get(lean, "expects_coin") {
        Ok(v) => match as_bool(v, "expects_coin") {
            Ok(b) => b,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let want_byte = match get(lean, "verdict") {
        Ok(v) => match as_obj(v, "verdict") {
            Ok(o) => match get(o, "u8") {
                Ok(b) => match as_u32(b, "u8") {
                    Ok(n) => n,
                    Err(err) => return ctx.fail(vec_tag(id, &err)),
                },
                Err(err) => return ctx.fail(vec_tag(id, &err)),
            },
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    if want_byte > 255 {
        return ctx.fail(vec_tag(id, "verdict byte out of range"));
    }
    let dodge_f = match rat_to_f32_exact(dodge, "dodge") {
        Ok(f) => f,
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let parry_f = match rat_to_f32_exact(parry, "parry") {
        Ok(f) => f,
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    #[allow(clippy::cast_precision_loss)]
    let (coin_lo_f, coin_hi_f) = (
        (coin_lo.0 as f64 / coin_lo.1 as f64) as f32,
        (coin_hi.0 as f64 / coin_hi.1 as f64) as f32,
    );
    let is_ranged = spell.dmg_class == mangos_spells::defines::dmg_class::RANGED;
    let kind_aura = if is_ranged {
        mangos_spells::defines::aura::MOD_ATTACKER_RANGED_HIT_CHANCE
    } else {
        mangos_spells::defines::aura::MOD_ATTACKER_MELEE_HIT_CHANCE
    };
    let mut templates = Vec::new();
    if !att_player {
        templates.push((ATT_ENTRY, att_lvl, 1, 0));
    }
    if !vic_player {
        templates.push((VIC_ENTRY, vic_lvl, 1, vic_flags));
    }
    let mut stores = stores_with_creatures(&templates);
    install_sources(&mut stores, &hit_sources);
    install_mod_sources(&mut stores, &mod_sources);
    if has_item {
        install_item(
            &mut stores,
            ITEM_ENTRY,
            item_class as u32,
            item_sub,
            item_inv,
        );
    }
    let mut fix = test_map(u64::from(id) + 1, stores);
    let bystander = spawn_player(&mut fix, BYSTANDER, 60, PX, PY, PZ, 0.0);
    let (cx, co) = if behind {
        (PX - 2.0, 0.0)
    } else {
        (PX + 2.0, std::f32::consts::PI)
    };
    let caster = spawn_actor(
        &mut fix,
        bystander,
        CASTER_GUID,
        att_lvl as u8,
        att_player,
        ATT_ENTRY,
        cx,
        PY,
        PZ,
        co,
    );
    let victim = spawn_actor(
        &mut fix,
        bystander,
        VICTIM_GUID,
        vic_lvl as u8,
        vic_player,
        VIC_ENTRY,
        PX,
        PY,
        PZ,
        0.0,
    );
    // JEF-519: plant the golden attacker weapon skill (main-hand
    // unarmed fallback) and route weapon-path spells through the
    // `SpellCaster.cpp:381` gate.
    let att_skill = req_att_skill!(ctx, id, inj, att_lvl);
    let weapon_path = match get(inj, "weapon_path") {
        Ok(v) => match as_bool(v, "weapon_path") {
            Ok(b) => b,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(_) => false,
    };
    if weapon_path {
        spell.range_index = 2;
        spell.equipped_item_class = 2;
    }
    plant_attacker_skill(&mut fix, caster, att_skill, att_lvl);
    // JEF-502: victim defense (default maxima keep old vectors).
    if plant_victim_defense(ctx, id, &mut fix, inj, victim, vic_lvl, vic_player) {
        return;
    }
    install_holders(&mut fix.map, caster, &mod_holders);
    install_holders(&mut fix.map, caster, &hit_holders);
    install_holders(&mut fix.map, victim, &mech_holders);
    install_holders(&mut fix.map, victim, &vic_holders);
    if has_item {
        let slot = if is_ranged { 17 } else { 15 };
        equip(&mut fix, caster, slot, ITEM_ENTRY);
    }
    if victim.is_player() {
        let entry = fix.map.players.get_mut(&victim).expect("victim player");
        entry
            .player
            .unit
            .values()
            .set_u32(offsets::UNIT_FIELD_BYTES_1, stand);
        entry
            .player
            .unit
            .values()
            .set_f32(offsets::PLAYER_DODGE_PERCENTAGE, dodge_f);
        entry
            .player
            .unit
            .values()
            .set_f32(offsets::PLAYER_PARRY_PERCENTAGE, parry_f);
    } else {
        fix.map
            .creature_mut(victim)
            .expect("victim creature")
            .unit
            .values()
            .set_u32(offsets::UNIT_FIELD_BYTES_1, stand);
    }
    // Facing fixture check: the golden `behind` must match Rust's own
    // arc verdict (melee arc PI; ranged never consults facing but the
    // geometry still holds).
    let in_arc = fix.map.has_in_arc(victim, caster, std::f32::consts::PI);
    if in_arc == behind {
        return ctx.fail(vec_tag(
            id,
            &format!("facing fixture broken: behind={behind} but has_in_arc={in_arc}"),
        ));
    }
    // Mechanic-117 presence check (NOT a sum cross-check: the melee
    // scan uses exact-misc equality while `total_aura_modifier` uses
    // mask semantics, so no public scan reproduces it; the mech BAND
    // pins the real sum end-to-end through verdicts instead).
    let want_mech_count = mech_holders.len() + vic_holders.len();
    let got_mech_count = fix.map.aura_holders(victim).len();
    if got_mech_count != want_mech_count {
        ctx.fail(vec_tag(
            id,
            &format!("victim holder count: rust {got_mech_count} vs golden {want_mech_count}"),
        ));
    }
    if spell.mechanic == 0 && want_mech != 0 {
        ctx.fail(vec_tag(id, "mechanic-0 spell with nonzero mech echo"));
    }
    let want_caster_count = mod_holders.len() + hit_holders.len();
    let got_caster_count = fix.map.aura_holders(caster).len();
    if got_caster_count != want_caster_count {
        ctx.fail(vec_tag(
            id,
            &format!("caster holder count: rust {got_caster_count} vs golden {want_caster_count}"),
        ));
    }
    check_mod_scan(
        ctx,
        id,
        "melee outcome",
        &mut fix,
        caster,
        &spell,
        spellmod::RESIST_MISS_CHANCE,
        want_flat,
        want_pct,
    );
    if !is_ranged {
        let got_bonus = fix.map.white_swing_hit_chance(caster, false);
        if got_bonus != want_bonus {
            ctx.fail(vec_tag(
                id,
                &format!("weapon hit bonus: rust {got_bonus} vs lean {want_bonus}"),
            ));
        }
    }
    let got_vic = aura_sum(&fix.map, victim, kind_aura, None);
    if got_vic != want_vic {
        ctx.fail(vec_tag(
            id,
            &format!("victim hit-aura sum: rust {got_vic} vs lean {want_vic}"),
        ));
    }
    let got_hit = fix.map.melee_spell_hit_chance(caster, victim, &spell, None);
    check_rat_close(
        ctx,
        id,
        "melee outcome hit cross-check",
        got_hit,
        want_hit,
        CHANCE_TOL,
    );
    // Roll control: joint seed when the coin is drawn, else urand only.
    // (Mirror alignment mirrors Rust's draw order exactly.)
    let seed = if expects_coin {
        match find_seed_urand_coin(ctx, roll, coin_lo_f, coin_hi_f) {
            Ok(s) => s,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        }
    } else {
        match find_seed_for_urand(ctx, roll) {
            Ok(s) => s,
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        }
    };
    fix.map.rng = WorldRng::from_seed(seed);
    let got_byte = fix.map.melee_spell_hit_result(caster, victim, &spell, None);
    if u32::from(got_byte) != want_byte {
        ctx.fail(vec_tag(
            id,
            &format!(
                "melee outcome: rust {} ({}) vs lean {}",
                got_byte,
                miss_name(got_byte),
                want_byte,
            ),
        ));
    }
}

// Vector dispatch.

#[allow(clippy::too_many_lines)]
fn check_vector(ctx: &mut Ctx, id: u32, val: &Json) {
    let obj = match as_obj(val, "vector") {
        Ok(o) => o,
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let fname = match get(obj, "fn") {
        Ok(v) => match as_str(v, "fn") {
            Ok(s) => s.to_owned(),
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let inj = match get(obj, "in") {
        Ok(v) => match as_obj(v, "in") {
            Ok(o) => o.clone(),
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let lean = match get(obj, "lean") {
        Ok(v) => v.clone(),
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    let pins = match get(obj, "pins") {
        Ok(v) => match as_arr(v, "pins") {
            Ok(items) => items.clone(),
            Err(err) => return ctx.fail(vec_tag(id, &err)),
        },
        Err(err) => return ctx.fail(vec_tag(id, &err)),
    };
    match fname.as_str() {
        "area_target" => match as_obj(&lean, "lean") {
            Ok(lean_obj) => check_area_target(ctx, id, &inj, lean_obj),
            Err(err) => ctx.fail(vec_tag(id, &err)),
        },
        "standing" => match as_obj(&lean, "lean") {
            Ok(lean_obj) => check_standing(ctx, id, &inj, lean_obj),
            Err(err) => ctx.fail(vec_tag(id, &err)),
        },
        "mod_apply" => check_mod_apply(ctx, id, &inj, &lean),
        "weapon_fit" => match as_obj(&lean, "lean") {
            Ok(lean_obj) => check_weapon_fit(ctx, id, &inj, lean_obj),
            Err(err) => ctx.fail(vec_tag(id, &err)),
        },
        "swing_hit" => match as_obj(&lean, "lean") {
            Ok(lean_obj) => check_swing_hit(ctx, id, &inj, lean_obj),
            Err(err) => ctx.fail(vec_tag(id, &err)),
        },
        "resist_read" => match as_obj(&lean, "lean") {
            Ok(lean_obj) => check_resist_read(ctx, id, &inj, lean_obj),
            Err(err) => ctx.fail(vec_tag(id, &err)),
        },
        "melee_miss" => match as_obj(&lean, "lean") {
            Ok(lean_obj) => check_melee_miss(ctx, id, &inj, lean_obj),
            Err(err) => ctx.fail(vec_tag(id, &err)),
        },
        "white_outcome" => match as_obj(&lean, "lean") {
            Ok(lean_obj) => check_white_outcome(ctx, id, &inj, lean_obj),
            Err(err) => ctx.fail(vec_tag(id, &err)),
        },
        "melee_spell_hit" => match as_obj(&lean, "lean") {
            Ok(lean_obj) => check_melee_spell_hit(ctx, id, &inj, lean_obj),
            Err(err) => ctx.fail(vec_tag(id, &err)),
        },
        "melee_spell_outcome" => match as_obj(&lean, "lean") {
            Ok(lean_obj) => check_melee_spell_outcome(ctx, id, &inj, lean_obj),
            Err(err) => ctx.fail(vec_tag(id, &err)),
        },
        "magic_hit" => match as_obj(&lean, "lean") {
            Ok(lean_obj) => check_magic_hit(ctx, id, &inj, lean_obj),
            Err(err) => ctx.fail(vec_tag(id, &err)),
        },
        "spell_crit_pct" => match as_obj(&lean, "lean") {
            Ok(lean_obj) => check_spell_crit_pct(ctx, id, &inj, lean_obj),
            Err(err) => ctx.fail(vec_tag(id, &err)),
        },
        "damage_crit" => match as_obj(&lean, "lean") {
            Ok(lean_obj) => check_damage_crit(ctx, id, &inj, lean_obj),
            Err(err) => ctx.fail(vec_tag(id, &err)),
        },
        "resist_damage" => match as_obj(&lean, "lean") {
            Ok(lean_obj) => check_resist_damage(ctx, id, &inj, lean_obj),
            Err(err) => ctx.fail(vec_tag(id, &err)),
        },
        "pushback" => match as_obj(&lean, "lean") {
            Ok(lean_obj) => check_pushback(ctx, id, &inj, lean_obj),
            Err(err) => ctx.fail(vec_tag(id, &err)),
        },
        "dispatch" => match as_obj(&lean, "lean") {
            Ok(lean_obj) => check_dispatch(ctx, id, &inj, lean_obj),
            Err(err) => ctx.fail(vec_tag(id, &err)),
        },
        "heal_crit" => match as_obj(&lean, "lean") {
            Ok(lean_obj) => check_heal_crit(ctx, id, &inj, lean_obj),
            Err(err) => ctx.fail(vec_tag(id, &err)),
        },
        "spell_mod" => match as_obj(&lean, "lean") {
            Ok(lean_obj) => check_spell_mod(ctx, id, &inj, lean_obj),
            Err(err) => ctx.fail(vec_tag(id, &err)),
        },
        other => ctx.fail(vec_tag(id, &format!("unknown fn '{other}'"))),
    }
    for pin in &pins {
        match as_str(pin, "pin") {
            Ok(name) => ctx.hit(name),
            Err(err) => ctx.fail(vec_tag(id, &err)),
        }
    }
}

// Required pins: every inventoried branch must be hit at least once.
// (Smoke subset; combat entries extend this list.)

#[allow(clippy::too_many_lines)]
fn check_pins(ctx: &mut Ctx) {
    let mut required: Vec<String> = vec!["area-false".to_owned()];
    for t in [7, 8, 15, 16, 20, 24, 28, 30, 31, 33, 34, 37, 52, 56, 61] {
        required.push(format!("area-true-{t}"));
    }
    for pin in [
        "standing-up-0",
        "standing-down",
        "standing-up-7",
        "modapply",
        "modapply-zero",
        "modapply-flat",
        "modapply-pct",
        "modapply-composed",
        "fit-unrestricted",
        "fit-inv-noitemtarget-pass",
        "fit-inv-needs-item",
        "fit-noitem",
        "fit-all-pass",
        "fit-class-mismatch",
        "fit-sub-miss",
        "fit-submask-restricts",
        "fit-inv-hit",
        "fit-inv-miss",
        "fit-slot16",
        "fit-sub-hit",
        "fit-slot17",
        "fit-creature",
        "swing-empty",
        "swing-unrestricted",
        "swing-fits",
        "swing-unfits",
        "swing-submask-unchecked",
        "swing-decoy",
        "swing-multi",
        "swing-offhand-slot",
        "swing-wrong-slot",
        "swing-creature-free",
        "swing-creature-zero",
        "swing-negative",
        "res-field-only",
        "res-masked",
        "res-unmasked",
        "res-multi",
        "res-negative",
        "res-armor",
        "res-decoy",
        "res-holy-masked",
        "res-holy-field",
        "res-holy-unmasked",
        "miss-even",
        "miss-player-arm",
        "miss-uphill",
        "miss-deep",
        "miss-deep-boundary-10",
        "miss-deep-boundary-15",
        "miss-shallow",
        "miss-deep-player-att",
        "miss-dual",
        "miss-dual-player-vic",
        "miss-lowlevel",
        "miss-lowlevel-9",
        "miss-adult-10",
        "miss-lowlevel-player",
        "miss-first-point",
        "miss-first-point-neg",
        "miss-deep-nobonus",
        "miss-bonus-aura",
        "miss-bonus-neg184",
        "miss-clamp-hi",
        "miss-clamp-lo",
        "miss-player-deep",
        "miss-viclvl1",
        "miss-creature-att-bonus",
        "white-even",
        "white-zero",
        "white-casting",
        "white-totem",
        "white-player-vic",
        "white-glance",
        "white-glance-cap",
        "white-glance-zero",
        "white-glance-pvp",
        "white-crush-edge",
        "white-crush",
        "white-crush-zero",
        "white-no-parry",
        "white-no-block",
        "white-evade",
        "white-lowlevel",
        "white-dual",
        "white-crit-field",
        "white-miss-clamp",
        "white-parry-deep",
        "white-block-small",
        "white-block-player",
        "white-casting-player",
        "white-miss-zero",
        "white-elemblock",
        "hit-even",
        "hit-always",
        "hit-sitting",
        "hit-stand7",
        "hit-player-arm",
        "hit-deep",
        "hit-shallow",
        "hit-deep-boundary-10",
        "hit-deep-boundary-15",
        "hit-lowlevel",
        "hit-adult10",
        "hit-mods-flat",
        "hit-mods-pct",
        "hit-mods-composed",
        "hit-mods-decoy-op",
        "hit-mods-nomatch-fam",
        "hit-mods-nomatch-mask",
        "hit-ignore-mods",
        "hit-creature-unmodded",
        "hit-weapon-melee",
        "hit-weapon-ranged-fit",
        "hit-weapon-ranged-nofit",
        "hit-aura184",
        "hit-aura185-ignored",
        "hit-aura185",
        "hit-aura184-ignored",
        "hit-first-point",
        "hit-clamp-lo",
        "hit-clamp-hi",
        "hit-decoy",
        "out-even",
        "out-mech",
        "out-mech-mismatch",
        "out-noad",
        "out-ranged",
        "out-ranged-behind",
        "out-cb-edges",
        "out-nocanparry",
        "out-nocanblock",
        "out-pvp-behind",
        "out-pve-behind",
        "out-behind-creature",
        "out-flag-noparry",
        "out-flag-noblock",
        "out-lowlevel",
        "out-canparry",
        "out-parry-deep",
        "out-sitting",
        "out-composed",
        "out-coin-block",
        "out-coin-none",
        "out-coin-zero",
        "out-coin-always",
        "out-coin-scaled",
        "out-coin-scaled-nz",
        "out-coin-scaled-block",
        "out-coin-scaled-none",
        "mag-even",
        "mag-diff0-player",
        "mag-diff1",
        "mag-diff2",
        "mag-kink3-player",
        "mag-kink3-creature",
        "mag-steep",
        "mag-floor22",
        "mag-floor22-creature",
        "mag-mods-flat",
        "mag-mods-pct",
        "mag-mods-neg",
        "mag-mods-decoy",
        "mag-ignore-mods",
        "mag-creature-unmodded",
        "mag-vic186",
        "mag-vic186-unmasked",
        "mag-aoe-avoid",
        "mag-aoe-zero",
        "mag-aoe-ignored",
        "mag-aoe-targetb",
        "mag-aoe-multi",
        "mag-aoe-multi-non",
        "mag-mech",
        "mag-mech-mismatch",
        "mag-mech-zero-spell",
        "mag-debuff",
        "mag-debuff-mismatch",
        "mag-att55",
        "mag-att55-neg",
        "mag-always",
        "mag-clamp-lo",
        "mag-clamp-hi",
        "mag-floor22-player",
        "mag-binary-33",
        "mag-binary-12",
        "mag-binary-26",
        "mag-binary-7",
        "mag-binary-25",
        "mag-binary-27",
        "mag-binary-67",
        "mag-binary-22",
        "mag-binary-14",
        "mag-binary-interrupt",
        "mag-binary-knockback",
        "mag-binary-id",
        "mag-binary-id2",
        "mag-binary-phys",
        "mag-binary-melee",
        "mag-binary-control",
        "mag-binary-scale60",
        "mag-binary-scale20",
        "mag-binary-scale1",
        "mag-binary-pvp",
        "mag-binary-vuln",
        "mag-binary-clamphi",
        "mag-binary-clamplo",
        "mag-binary-zerores",
        "mag-binary-r50-mods",
        "crit-class-0",
        "crit-class-1",
        "crit-class-2",
        "crit-class-3",
        "crit-class-4",
        "crit-class-5",
        "crit-class-6",
        "crit-class-7",
        "crit-class-8",
        "crit-class-9",
        "crit-class-10",
        "crit-class-11",
        "crit-class-clamp12",
        "crit-class-clamp255",
        "crit-creature",
        "crit-creature-modsskip",
        "crit-floor-neg",
        "crit-floor-pos",
        "crit-level1",
        "crit-level60",
        "crit-mods-flat",
        "crit-mods-pct",
        "crit-mods-ignore",
        "crit-mods-decoy-op",
        "crit-aura57",
        "crit-ignores-52",
        "crit-aura71",
        "crit-victim179",
        "crit-positive-drops-179",
        "crit-shatter",
        "crit-shatter-unfrozen",
        "crit-shatter-mismatch",
        "crit-shatter-decoy",
        "crit-negfinal",
        "dc-gates-dot",
        "dc-gates-melee",
        "dc-gates-ignores",
        "dc-gates-base0",
        "dc-roll-yes",
        "dc-roll-no",
        "dc-bonus-flat",
        "dc-bonus-pct",
        "dc-chance-57",
        "dc-chance-71",
        "dc-victim179",
        "dc-shatter",
        "dc-creature",
        "dc-cantcrit-unchecked",
        "dc-chance-neg",
        "dc-mods7-flat-yes",
        "dc-level1",
        "rd-zero",
        "rd-innate-hi",
        "rd-innate-zero",
        "rd-innate-neg",
        "rd-player-noinnate",
        "rd-vuln",
        "rd-vuln-clamp",
        "rd-clamp-hi",
        "rd-dot-tenth",
        "rd-dot-exempt",
        "rd-bucket-75",
        "rd-bucket-50",
        "rd-bucket-25",
        "rd-bucket-0",
        "rd-interp-75",
        "rd-interp-0",
        "rd-binary-skip",
        "rd-ex4-skip",
        "rd-binary-vuln",
        "rd-masked22",
        "rd-pen",
        "rd-pen-masked",
        "rd-pen-zero",
        "rd-pen-vuln",
        "pb-base",
        "pb-149-resist",
        "pb-149-delay",
        "pb-flat-resist",
        "pb-flat-delay",
        "pb-pct-resist",
        "pb-pct-delay",
        "pb-trunc",
        "pb-always",
        "pb-ignore",
        "pb-creature",
        "pb-cancel",
        "pb-nopush",
        "pb-cancel-order",
        "disp-melee-miss",
        "disp-melee-dodge",
        "disp-melee-parry",
        "disp-melee-hit",
        "disp-melee-positive",
        "disp-ranged-miss",
        "disp-magic-hit",
        "disp-magic-resist",
        "disp-magic-positive",
        "disp-none-hostile",
        "disp-none-positive",
        "disp-reflect-yes",
        "disp-reflect-no",
        "disp-self",
        "disp-immune-school",
        "disp-immune-mech",
        "disp-immune-positive",
        "disp-immune-noimm",
        "disp-melee-noreflect",
        "disp-evade-magic",
        "disp-evade-positive",
        "disp-evade-melee",
        "disp-evade-beats-immune",
        "disp-evade-beats-reflect",
        "disp-evade-player",
        "disp-dead-victim",
        "disp-ignore-resist",
        "disp-no-defense",
        "disp-none-missband",
        "disp-self-missband",
        "hc-gates-cantcrit",
        "hc-noclassgate",
        "hc-gates-ignores",
        "hc-gates-base0",
        "hc-roll-yes",
        "hc-roll-no",
        "hc-chance-57",
        "hc-chance-71",
        "hc-179-positive-drops",
        "hc-shatter",
        "hc-creature",
        "hc-mods7-flat-yes",
        "hc-chance-neg",
        "hc-level1",
        "sm-nosource",
        "sm-twoflat",
        "sm-twopct",
        "sm-combined",
    ] {
        required.push(pin.to_owned());
    }
    for pin in &required {
        if ctx.pins.get(pin).copied().unwrap_or(0) == 0 {
            ctx.fail(format!("required pin '{pin}' never hit"));
        }
    }
}

fn print_report(ctx: &Ctx, count: u32) {
    eprintln!(
        "combat oracle: {count} vectors, {} pins hit",
        ctx.pins.len()
    );
    let mut pins: Vec<(&String, &u32)> = ctx.pins.iter().collect();
    pins.sort();
    for (pin, hits) in pins {
        eprintln!("  pin {pin}: {hits}");
    }
    for failure in &ctx.failures {
        eprintln!("FAIL {failure}");
    }
}

fn golden_path() -> PathBuf {
    if let Ok(path) = std::env::var("AZEROTH_GOLDENS") {
        return PathBuf::from(path);
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../lean/goldens/combat.jsonl")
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
            eprintln!("combat oracle: binary absent, stability leg skipped");
        }
        return;
    }
    let output = match Command::new(&path).arg("combat").output() {
        Ok(output) => output,
        Err(err) => {
            return ctx.fail(format!("oracle combat failed: {err}"));
        }
    };
    if !output.status.success() {
        return ctx.fail(format!(
            "oracle combat exit {}: {}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    if output.stdout.as_slice() != golden_bytes {
        ctx.fail(format!(
            "oracle combat output differs from goldens ({} vs {} bytes)",
            output.stdout.len(),
            golden_bytes.len()
        ));
    }
}

#[test]
fn lean_combat_vectors_match_rust() {
    let path = golden_path();
    let bytes = std::fs::read(&path).unwrap_or_else(|err| panic!("read {}: {err}", path.display()));
    let text =
        String::from_utf8(bytes.clone()).unwrap_or_else(|err| panic!("goldens not UTF-8: {err}"));
    let mut ctx = Ctx {
        failures: Vec::new(),
        pins: BTreeMap::new(),
        seeds: HashMap::new(),
        joint_seeds: HashMap::new(),
        coin_seeds: HashMap::new(),
        resist_seeds: HashMap::new(),
    };
    let mut count: u32 = 0;
    for (idx, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let id = idx as u32;
        match parse_line(line) {
            Ok(val) => check_vector(&mut ctx, id, &val),
            Err(err) => ctx.fail(vec_tag(id, &err)),
        }
        count += 1;
    }
    if count != EXPECTED_VECTORS {
        ctx.fail(format!(
            "vector count {count} != EXPECTED_VECTORS {EXPECTED_VECTORS}"
        ));
    }
    check_stability(&mut ctx, &bytes);
    check_pins(&mut ctx);
    print_report(&ctx, count);
    assert!(
        ctx.failures.is_empty(),
        "{} combat oracle failures",
        ctx.failures.len()
    );
}

// ===== Batch-6 runtime RED legs (coordinator-written, #[ignore]d for fixer
// adoption). All assert FIXED behavior. =====

/// Ctx-free seed search: first `urand(0, 9999)` draw equals `roll`.
/// Mirrors `find_seed_for_urand` for standalone probes.
fn seed_for_urand_roll(roll: u32) -> u64 {
    for seed in 0..2_000_000u64 {
        let mut mirror = WorldRng::from_seed(seed);
        if mirror.urand(0, 9999) == roll {
            return seed;
        }
    }
    panic!("no urand seed for roll {roll} within cap");
}

/// Ctx-free coin search: first `frand01() * 100` draw lands in `[lo, hi)`.
/// Mirrors `find_seed_coin` for standalone probes.
fn seed_for_coin(lo: f32, hi: f32) -> u64 {
    for seed in 0..20_000_000u64 {
        let mut mirror = WorldRng::from_seed(seed);
        let coin = mirror.frand01() * 100.0;
        if lo <= coin && coin < hi {
            return seed;
        }
    }
    panic!("no coin seed for [{lo}, {hi}) within cap");
}

/// Offhand shield proto for the block gate (DRV-6 shape): armor-class
/// shield-subclass item with a Block value.
const PROBE_SHIELD: u32 = 8021;

fn insert_probe_shield(stores: &mut WorldStores) {
    stores.item_prototypes.insert_for_tests(ItemPrototype {
        item_id: PROBE_SHIELD,
        class: 4,
        subclass: 6,
        inventory_type: 14,
        allowable_class: 1,
        allowable_race: 1,
        block: 30,
        ..Default::default()
    });
}

/// Shield-bearing block setup for a player victim: offhand row + the
/// production equip-refresh latch, then the 5% chance field.
fn latch_block_5(fix: &mut Fixture, victim: ObjectGuid) {
    equip(fix, victim, 16, PROBE_SHIELD);
    let stores = fix.map.stores.clone();
    fix.map
        .players
        .get_mut(&victim)
        .expect("victim")
        .player
        .refresh_equipped_bonuses(Some(&stores.item_prototypes));
    fix.map
        .players
        .get_mut(&victim)
        .expect("victim")
        .player
        .unit
        .values()
        .set_f32(offsets::PLAYER_BLOCK_PERCENTAGE, 5.0);
}

// PARITY-PROBE JEF-512 (adopted): elemental melee cannot be
// blocked (CBT-12 elemblock gate, `Unit.cpp:2343`).
// Fire-template creature attacker, player victim block 5%,
// white-even roll 1500 (first in the block band).
#[test]
fn probe_512_elemental_melee_unblockable() {
    let (mut fix, attacker, _victim) = probe_512_scene(512, Probe512Attacker::Creature(2));
    let (outcome, blocked) = probe_512_swing(&mut fix, attacker, 1500);
    assert_ne!(
        outcome, "block",
        "elemental melee must be unblockable, got {outcome} blocked={blocked}"
    );
    assert_eq!(blocked, 0, "no blocked amount on an elemental swing");
}

// PARITY-PROBE JEF-512 control arm: a NORMAL-school creature
// attacker still blocks in the block band — the gate fires on
// the school, not on creature-ness.
#[test]
fn probe_512_normal_melee_still_blockable() {
    let (mut fix, attacker, _victim) = probe_512_scene(512, Probe512Attacker::Creature(0));
    let (outcome, blocked) = probe_512_swing(&mut fix, attacker, 1500);
    assert_eq!(outcome, "block", "normal mob melee must stay blockable");
    assert_eq!(blocked, 1, "block eats the pinned 1.0 row");
}

// PARITY-PROBE JEF-512 pet arm: pets swing NORMAL post-1.9
// (`Pet.cpp:1292`) whatever the template says, so a
// fire-template pet still blocks (DRV-23 carve-out pin).
#[test]
fn probe_512_pet_melee_still_blockable() {
    let (mut fix, attacker, _victim) = probe_512_scene(512, Probe512Attacker::Pet(2));
    let (outcome, blocked) = probe_512_swing(&mut fix, attacker, 1500);
    assert_eq!(outcome, "block", "pet melee must stay blockable");
    assert!(blocked > 0, "block writes a blocked amount");
}

// PARITY-PROBE JEF-512 player arm: player attackers swing
// NORMAL on the shared thread, so the block band stays live.
#[test]
fn probe_512_player_melee_unaffected() {
    let (mut fix, attacker, _victim) = probe_512_scene(512, Probe512Attacker::Player);
    let (outcome, blocked) = probe_512_swing(&mut fix, attacker, 1500);
    assert_eq!(outcome, "block", "player melee must stay blockable");
    assert_eq!(blocked, 1, "block eats the pinned 1.0 row");
}

/// Attacker kind for the JEF-512 elemblock scenes.
#[derive(Clone, Copy)]
enum Probe512Attacker {
    /// Plain creature with the given template `damage_school`.
    Creature(u32),
    /// Bystander-owned pet with the given template
    /// `damage_school` (the thread still reads NORMAL).
    Pet(u32),
    /// Player attacker (weapon-driven school; NORMAL on the
    /// shared thread).
    Player,
}

/// JEF-512 scene: white-even bands (dodge/parry 5, block 5 via
/// the shield latch) against a player victim, one pending swing
/// from the caller-chosen attacker. Returns the fixture plus
/// attacker and victim.
// Long scene body (one linear setup shared by the four 512
// arms); splitting it further would scatter the preconditions.
#[allow(clippy::too_many_lines)]
fn probe_512_scene(
    seed: u64,
    attacker_kind: Probe512Attacker,
) -> (Fixture, ObjectGuid, ObjectGuid) {
    let mut stores = stores_with_creatures(&[(ATT_ENTRY, 60, 1, 0)]);
    insert_probe_shield(&mut stores);
    let mut fix = test_map(seed, stores);
    let bystander = spawn_player(&mut fix, BYSTANDER, 60, PX, PY, PZ, 0.0);
    let attacker_is_player = matches!(attacker_kind, Probe512Attacker::Player);
    let attacker = spawn_actor(
        &mut fix,
        bystander,
        CASTER_GUID,
        60,
        attacker_is_player,
        ATT_ENTRY,
        PX,
        PY,
        PZ,
        0.0,
    );
    let victim = spawn_actor(
        &mut fix,
        bystander,
        VICTIM_GUID,
        60,
        true,
        VIC_ENTRY,
        PX,
        PY,
        PZ,
        0.0,
    );
    match attacker_kind {
        Probe512Attacker::Creature(school) | Probe512Attacker::Pet(school) => {
            fix.map
                .creature_mut(attacker)
                .expect("attacker")
                .info
                .damage_school = school;
        }
        Probe512Attacker::Player => {
            // JEF-519: maxed weapon skill, preserving the pre-skill
            // collapse the fixture was written under.
            plant_attacker_skill(&mut fix, attacker, 300, 60);
        }
    }
    if matches!(attacker_kind, Probe512Attacker::Pet(_)) {
        use crate::pets::PetState;
        use mangos_db::pet::PET_TYPE_SUMMON;
        fix.map.pets.insert(
            attacker,
            PetState {
                owner: bystander,
                pet_number: 1,
                pet_type: PET_TYPE_SUMMON,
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
    // White-even bands: dodge/parry 5, block 5 via the shield latch.
    latch_block_5(&mut fix, victim);
    // JEF-502: maxed victim defense (300), preserving the
    // pre-defense collapse the fixture was written under (the
    // 512 victim is always a player).
    plant_max_defense(&mut fix, victim, 60);
    let entry = fix.map.players.get_mut(&victim).expect("victim");
    entry
        .player
        .unit
        .values()
        .set_f32(offsets::PLAYER_DODGE_PERCENTAGE, 5.0);
    entry
        .player
        .unit
        .values()
        .set_f32(offsets::PLAYER_PARRY_PERCENTAGE, 5.0);
    // Victim armor 0 so the pinned 1.0 roll dithers to exactly 1.
    entry
        .player
        .unit
        .values()
        .set_u32(offsets::UNIT_FIELD_RESISTANCES, 0);
    for guid in [attacker, victim] {
        fix.map
            .unit_base_mut(guid)
            .expect("unit")
            .values()
            .set_f32(offsets::UNIT_FIELD_MINDAMAGE, 1.0);
        fix.map
            .unit_base_mut(guid)
            .expect("unit")
            .values()
            .set_f32(offsets::UNIT_FIELD_MAXDAMAGE, 1.0);
    }
    {
        let base = fix.map.unit_base_mut(attacker).expect("attacker base");
        base.attack_timers[0] = 0;
        base.attack_timers[1] = 999;
        base.melee_victim = Some(victim);
    }
    fix.map
        .players
        .get_mut(&bystander)
        .expect("bystander")
        .visible
        .insert(attacker);
    assert!(
        fix.map
            .players
            .get(&victim)
            .expect("victim")
            .player
            .can_block,
        "precondition: block latch live"
    );
    assert!(
        fix.map.unit_block_value(victim) > 0,
        "precondition: shield block value live"
    );
    (fix, attacker, victim)
}

/// Drive exactly one main-hand swing at `roll` and decode
/// (outcome, blocked) from the attacker-state packet.
fn probe_512_swing(fix: &mut Fixture, attacker: ObjectGuid, roll: u32) -> (&'static str, u32) {
    // Roll control, then exactly one swing.
    fix.map.rng = WorldRng::from_seed(seed_for_urand_roll(roll));
    fix.map.update_melee_attacking(attacker);
    let mut bodies: Vec<Vec<u8>> = Vec::new();
    for event in fix.map.drain_events() {
        if let MapEvent::Packet { packet, .. } = event {
            if packet.opcode() == op::SMSG_ATTACKERSTATEUPDATE {
                bodies.push(packet.body().to_vec());
            }
        }
    }
    assert!(!bodies.is_empty(), "precondition: swing packet sent");
    let (hit_info, victim_state, blocked) =
        decode_attacker_state(&bodies[0]).expect("attacker state decodes");
    let outcome = outcome_from_packet(hit_info, victim_state, blocked).expect("outcome decodes");
    (outcome, blocked)
}

/// Hostile instant magic spell (fire school-damage, enemy-targeted) with
/// a caller-chosen id and ex4 row.
fn hostile_magic_spell(id: u32, ex4: u32) -> SpellEntry {
    use mangos_spells::defines::{dmg_class, effect, school, target};
    SpellEntry {
        id,
        school: school::FIRE,
        dmg_class: dmg_class::MAGIC,
        attributes_ex4: ex4,
        effects: [
            mangos_spells::entry::SpellEffectData {
                effect: effect::SCHOOL_DAMAGE,
                implicit_target_a: target::UNIT_ENEMY,
                base_points: 100,
                die_sides: 1,
                ..Default::default()
            },
            mangos_spells::entry::SpellEffectData::default(),
            mangos_spells::entry::SpellEffectData::default(),
        ],
        ..Default::default()
    }
}

/// Batch-6 cast-probe scene: player caster + creature victim at the shared
/// spawn point, victim health pinned high. `spell` is installed into the
/// stores before the map builds.
fn cast_probe_scene(seed: u64, spell: SpellEntry) -> (Fixture, ObjectGuid, ObjectGuid) {
    let mut stores = stores_with_creatures(&[(VIC_ENTRY, 60, 1, 0)]);
    stores.spells.spells.insert(spell.id, spell);
    let mut fix = test_map(seed, stores);
    let bystander = spawn_player(&mut fix, BYSTANDER, 60, PX, PY, PZ, 0.0);
    let caster = spawn_player(
        &mut fix,
        CASTER_GUID,
        60,
        PX + 2.0,
        PY,
        PZ,
        std::f32::consts::PI,
    );
    let victim = spawn_creature(&mut fix, VIC_ENTRY, bystander, PX, PY, PZ, 0.0);
    let creature = fix.map.creature_mut(victim).expect("victim creature");
    creature
        .unit
        .values()
        .set_u32(offsets::UNIT_FIELD_MAXHEALTH, 100_000);
    creature
        .unit
        .values()
        .set_u32(offsets::UNIT_FIELD_HEALTH, 100_000);
    let _ = fix.map.drain_events();
    (fix, caster, victim)
}

/// Drive one instant cast at `victim` and decode the GO verdict lists.
#[allow(clippy::type_complexity)]
fn run_cast_go(
    fix: &mut Fixture,
    caster: ObjectGuid,
    victim: ObjectGuid,
    spell_id: u32,
) -> (Vec<u64>, Vec<(u64, u8, Option<u8>)>) {
    run_cast_go_at(fix, caster, CastTarget::Unit(victim), spell_id)
}

/// Drive one instant cast at an explicit `CastTarget` and decode the GO
/// verdict lists (the `SelfCast` shape pins self-cast dispatch).
// Shared 509/508 helper; the verdict-tuple shape is intentional.
#[allow(clippy::type_complexity)]
fn run_cast_go_at(
    fix: &mut Fixture,
    caster: ObjectGuid,
    target: CastTarget,
    spell_id: u32,
) -> (Vec<u64>, Vec<(u64, u8, Option<u8>)>) {
    let cast = ActiveCast {
        spell_id,
        target,
        remaining_ms: 0,
        total_ms: 0,
        triggered: true,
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
        custom_base_points: [None; 3],
        triggered_by_aura_spell: 0,
        triggered_by_spell: 0,
        script_effect_pick: None,
        position: Position {
            x: PX + 2.0,
            y: PY,
            z: PZ,
            o: 0.0,
        },
        original_caster: None,
    };
    fix.map.execute_cast(caster, cast);
    let mut bodies: Vec<Vec<u8>> = Vec::new();
    for event in fix.map.drain_events() {
        if let MapEvent::Packet { packet, .. } = event {
            if packet.opcode() == op::SMSG_SPELL_GO {
                bodies.push(packet.body().to_vec());
            }
        }
    }
    assert!(!bodies.is_empty(), "precondition: GO packet sent");
    let (_, hits, misses) = decode_spell_go(&bodies[0]).expect("GO decodes");
    (hits, misses)
}

// PARITY-PROBE JEF-509 (adopted): evading creatures miss every spell
// at launch with byte 6 (`SpellHitResult`, `SpellCaster.cpp:169-171` —
// the evade arm runs before immunity, reflect, and the hit rolls).
#[test]
fn probe_509_evade_misses_at_launch() {
    let spell = hostile_magic_spell(70901, 0);
    assert!(!spell.is_positive_spell(), "precondition: hostile spell");
    let (mut fix, caster, victim) = cast_probe_scene(50901, spell.clone());
    fix.map.ai.get_mut(&victim).expect("victim ai").evading = true;
    let before = fix.map.unit_value_u32(victim, offsets::UNIT_FIELD_HEALTH);
    let (hits, misses) = run_cast_go(&mut fix, caster, victim, spell.id);
    assert!(
        hits.is_empty(),
        "evading victim must not be hit, got hits {hits:?}"
    );
    assert_eq!(
        misses,
        vec![(victim.raw(), crate::spells::SPELL_MISS_EVADE, None)],
        "evading victim must miss with byte 6"
    );
    assert_eq!(
        fix.map.unit_value_u32(victim, offsets::UNIT_FIELD_HEALTH),
        before,
        "no damage writes on evade"
    );
}

// PARITY-PROBE JEF-509 positive leg: the evade arm precedes the
// positive auto-hit, so an instant buff on an evading creature misses
// with byte 6 and applies no aura.
#[test]
fn probe_509_evade_positive_misses() {
    use mangos_spells::defines::{aura, dmg_class, effect, school, target};
    let spell = SpellEntry {
        id: 70902,
        school: school::HOLY,
        dmg_class: dmg_class::MAGIC,
        effects: [
            mangos_spells::entry::SpellEffectData {
                effect: effect::APPLY_AURA,
                apply_aura_name: aura::MOD_INCREASE_HEALTH,
                implicit_target_a: target::UNIT_FRIEND,
                base_points: 100,
                die_sides: 1,
                ..Default::default()
            },
            mangos_spells::entry::SpellEffectData::default(),
            mangos_spells::entry::SpellEffectData::default(),
        ],
        ..Default::default()
    };
    assert!(spell.is_positive_spell(), "precondition: positive spell");
    let (mut fix, caster, victim) = cast_probe_scene(50902, spell.clone());
    fix.map.ai.get_mut(&victim).expect("victim ai").evading = true;
    let (hits, misses) = run_cast_go(&mut fix, caster, victim, spell.id);
    assert!(
        hits.is_empty(),
        "evading victim must not be hit, got hits {hits:?}"
    );
    assert_eq!(
        misses,
        vec![(victim.raw(), crate::spells::SPELL_MISS_EVADE, None)],
        "evading victim must miss with byte 6"
    );
    assert!(
        fix.map
            .aura_holders(victim)
            .iter()
            .all(|h| h.spell_id != spell.id),
        "no aura lands on evade"
    );
}

// PARITY-PROBE JEF-508 (coordinator pre-fix red leg; fixer adopts/extends):
// dead victims auto-hit (`MagicSpellHitResult`, `SpellCaster.cpp:493-497`).
// The coin is seeded into the would-be-miss band (frand01 ~0.99 vs 96%
// hit), so pre-fix the GO carries a RESIST miss.
#[test]
fn probe_508_dead_victim_autohit() {
    let spell = hostile_magic_spell(70801, 0);
    let (mut fix, caster, victim) = cast_probe_scene(50801, spell.clone());
    fix.map.kill_unit(victim, Some(caster));
    assert!(!fix.map.unit_is_alive(victim), "precondition: victim dead");
    assert_eq!(
        fix.map
            .magic_hit_chance(caster, victim, &spell, None)
            .to_bits(),
        96.0f32.to_bits(),
        "precondition: 96% hit pins the trap"
    );
    fix.map.rng = WorldRng::from_seed(seed_for_coin(97.0, 100.0));
    let (hits, misses) = run_cast_go(&mut fix, caster, victim, spell.id);
    assert_eq!(
        hits,
        vec![victim.raw()],
        "dead victim must auto-hit, got hits {hits:?} misses {misses:?}"
    );
    assert!(misses.is_empty(), "no miss on a dead victim");
}

// PARITY-PROBE JEF-508 ex4 leg: `IGNORE_RESISTANCES` spells auto-hit
// (same oracle site). Same would-be-miss coin.
#[test]
fn probe_508_ignore_resist_autohit() {
    let spell = hostile_magic_spell(70802, 1);
    let (mut fix, caster, victim) = cast_probe_scene(50802, spell.clone());
    assert_eq!(
        fix.map
            .magic_hit_chance(caster, victim, &spell, None)
            .to_bits(),
        96.0f32.to_bits(),
        "precondition: 96% hit pins the trap"
    );
    fix.map.rng = WorldRng::from_seed(seed_for_coin(97.0, 100.0));
    let (hits, misses) = run_cast_go(&mut fix, caster, victim, spell.id);
    assert_eq!(
        hits,
        vec![victim.raw()],
        "ex4 victim must auto-hit, got hits {hits:?} misses {misses:?}"
    );
    assert!(misses.is_empty(), "no miss on an ex4 cast");
}

// PARITY-PROBE JEF-508 static-flag leg: `NO_SPELL_DEFENSE` (0x8000)
// creatures auto-hit (same oracle site). Same would-be-miss coin.
#[test]
fn probe_508_no_defense_autohit() {
    let spell = hostile_magic_spell(70803, 0);
    let (mut fix, caster, victim) = cast_probe_scene(50803, spell.clone());
    fix.map
        .creature_mut(victim)
        .expect("victim")
        .info
        .static_flags1 = 0x8000;
    assert_eq!(
        fix.map
            .magic_hit_chance(caster, victim, &spell, None)
            .to_bits(),
        96.0f32.to_bits(),
        "precondition: 96% hit pins the trap"
    );
    fix.map.rng = WorldRng::from_seed(seed_for_coin(97.0, 100.0));
    let (hits, misses) = run_cast_go(&mut fix, caster, victim, spell.id);
    assert_eq!(
        hits,
        vec![victim.raw()],
        "no-defense victim must auto-hit, got hits {hits:?} misses {misses:?}"
    );
    assert!(misses.is_empty(), "no miss on a no-defense victim");
}

// PARITY-PROBE JEF-508 sub-item A (NONE-class non-positive): C++
// auto-hits `SPELL_DAMAGE_CLASS_NONE` at dispatch
// (`SpellCaster.cpp:215-216`) without consulting the magic roll.
// Same would-be-miss coin as the 508 legs.
#[test]
fn probe_508_none_class_autohit() {
    use mangos_spells::defines::dmg_class;
    let mut spell = hostile_magic_spell(70804, 0);
    spell.dmg_class = dmg_class::NONE;
    assert!(
        !spell.is_positive_spell(),
        "precondition: hostile NONE-class spell"
    );
    let (mut fix, caster, victim) = cast_probe_scene(50804, spell.clone());
    assert_eq!(
        fix.map
            .magic_hit_chance(caster, victim, &spell, None)
            .to_bits(),
        96.0f32.to_bits(),
        "precondition: 96% hit pins the trap"
    );
    fix.map.rng = WorldRng::from_seed(seed_for_coin(97.0, 100.0));
    let (hits, misses) = run_cast_go(&mut fix, caster, victim, spell.id);
    assert_eq!(
        hits,
        vec![victim.raw()],
        "NONE-class victim must auto-hit, got hits {hits:?} misses {misses:?}"
    );
    assert!(misses.is_empty(), "no miss on a NONE-class cast");
}

/// Sub-item B shape: magic-class periodic-damage aura applied to the
/// caster (Hellfire self-tick shape): non-positive via the
/// `UNIT_CASTER` arm, self-targeted through `SelfCast`.
fn self_harm_magic_spell(id: u32) -> SpellEntry {
    use mangos_spells::defines::{aura, dmg_class, effect, school, target};
    SpellEntry {
        id,
        school: school::FIRE,
        dmg_class: dmg_class::MAGIC,
        effects: [
            mangos_spells::entry::SpellEffectData {
                effect: effect::APPLY_AURA,
                apply_aura_name: aura::PERIODIC_DAMAGE,
                implicit_target_a: target::UNIT_CASTER,
                base_points: 100,
                die_sides: 1,
                ..Default::default()
            },
            mangos_spells::entry::SpellEffectData::default(),
            mangos_spells::entry::SpellEffectData::default(),
        ],
        ..Default::default()
    }
}

// PARITY-PROBE JEF-508 sub-item B (self-cast non-positive magic):
// C++ auto-hits `pVictim == this` at dispatch
// (`SpellCaster.cpp:179-180`) before any roll. The UNIT_CASTER
// target routes the caster into the victim loop; the same
// would-be-miss coin must never be consulted.
#[test]
fn probe_508_self_cast_autohit() {
    let spell = self_harm_magic_spell(70805);
    assert!(
        !spell.is_positive_spell(),
        "precondition: non-positive self-harm spell"
    );
    let (mut fix, caster, _victim) = cast_probe_scene(50805, spell.clone());
    assert_eq!(
        fix.map
            .magic_hit_chance(caster, caster, &spell, None)
            .to_bits(),
        96.0f32.to_bits(),
        "precondition: 96% hit pins the trap"
    );
    fix.map.rng = WorldRng::from_seed(seed_for_coin(97.0, 100.0));
    let (hits, misses) = run_cast_go_at(&mut fix, caster, CastTarget::SelfCast, spell.id);
    assert_eq!(
        hits,
        vec![caster.raw()],
        "self cast must auto-hit, got hits {hits:?} misses {misses:?}"
    );
    assert!(misses.is_empty(), "no miss on a self cast");
}

// PARITY-PROBE JEF-508 control: an alive victim against an
// ex4-clean spell still rolls — the would-be-miss coin resists
// both before and after the fix (guards against over-gating).
#[test]
fn probe_508_alive_victim_still_rolls() {
    let spell = hostile_magic_spell(70806, 0);
    let (mut fix, caster, victim) = cast_probe_scene(50806, spell.clone());
    assert!(fix.map.unit_is_alive(victim), "precondition: victim alive");
    assert_eq!(
        fix.map
            .magic_hit_chance(caster, victim, &spell, None)
            .to_bits(),
        96.0f32.to_bits(),
        "precondition: 96% hit pins the trap"
    );
    fix.map.rng = WorldRng::from_seed(seed_for_coin(97.0, 100.0));
    let (hits, misses) = run_cast_go(&mut fix, caster, victim, spell.id);
    assert!(hits.is_empty(), "control must not hit, got {hits:?}");
    assert_eq!(
        misses,
        vec![(victim.raw(), 2, None)],
        "control must resist, got {misses:?}"
    );
}

/// Positive melee spell for the JEF-514 scene: melee damage class
/// with the `CUSTOM_POSITIVE` bit (`SpellDefines.h:951`), the
/// `dispMeleePos` golden shape (id 71406 family).
fn positive_melee_spell_514(id: u32) -> SpellEntry {
    use mangos_spells::defines::{dmg_class, effect, school, target};
    SpellEntry {
        id,
        school: school::FIRE,
        dmg_class: dmg_class::MELEE,
        custom: 4,
        effects: [
            mangos_spells::entry::SpellEffectData {
                effect: effect::SCHOOL_DAMAGE,
                implicit_target_a: target::UNIT_ENEMY,
                base_points: 100,
                die_sides: 1,
                ..Default::default()
            },
            mangos_spells::entry::SpellEffectData::default(),
            mangos_spells::entry::SpellEffectData::default(),
        ],
        ..Default::default()
    }
}

/// Ctx-free urand search: first `urand(0, 9999)` draw lands below
/// `bound`. Mirrors `find_seed_for_urand` for standalone probes.
fn seed_for_urand_below(bound: u32) -> u64 {
    for seed in 0..2_000_000u64 {
        let mut mirror = WorldRng::from_seed(seed);
        if mirror.urand(0, 9999) < bound {
            return seed;
        }
    }
    panic!("no urand seed below {bound} within cap");
}

// PARITY-PROBE JEF-514 (staged RED, EXC-CBT-14): a positive melee
// spell cast at another unit must auto-hit — C++ `SpellHitResult`
// returns `SPELL_MISS_NONE` at the target-aware positivity gate
// (`SpellEntry::IsPositiveSpell(this, pVictim)`,
// `SpellCaster.cpp:184`) before damage immunity, reflection, and
// the class switch — instead of rolling `meleeResult`.
#[allow(clippy::cast_possible_truncation)]
#[test]
fn probe_514_positive_melee_autohit() {
    let spell = positive_melee_spell_514(71406);
    assert!(
        spell.is_positive_spell(),
        "precondition: custom-positive spell"
    );
    assert!(
        spell.is_positive_spell_for(false),
        "precondition: positive even for a hostile victim"
    );
    let (mut fix, caster, victim) = cast_probe_scene(51406, spell.clone());
    let hit = fix.map.melee_spell_hit_chance(caster, victim, &spell, None);
    let miss_band = 10_000 - (hit * 100.0) as i32;
    assert!(
        miss_band > 0,
        "precondition: nonzero miss band, got hit {hit}"
    );
    #[allow(clippy::cast_sign_loss)]
    let bound = miss_band as u32;
    fix.map.rng = WorldRng::from_seed(seed_for_urand_below(bound));
    let (hits, misses) = run_cast_go(&mut fix, caster, victim, spell.id);
    assert_eq!(
        hits,
        vec![victim.raw()],
        "positive melee must auto-hit, got hits {hits:?} misses {misses:?}"
    );
    assert!(misses.is_empty(), "no miss roll on a positive melee cast");
}

// PARITY-PROBE JEF-514 self guard: a positive melee spell cast at
// the caster hits via the self arm (`SpellCaster.cpp:179-180`),
// before any roll — unchanged by the positivity-gate fix.
#[test]
fn probe_514_self_melee_autohit() {
    let spell = positive_melee_spell_514(71416);
    let (mut fix, caster, _victim) = cast_probe_scene(51416, spell.clone());
    let (hits, misses) = run_cast_go_at(&mut fix, caster, CastTarget::SelfCast, spell.id);
    assert_eq!(
        hits,
        vec![caster.raw()],
        "self melee must auto-hit, got hits {hits:?} misses {misses:?}"
    );
    assert!(misses.is_empty(), "no miss roll on a self cast");
}

// PARITY-PROBE JEF-518 (staged RED, EXC-CBT-18): per-effect
// mechanic resist (`Unit::IsEffectResist`, `Unit.cpp:2600-2611`,
// stripped per effect in `DoSpellHitOnUnit`, `Spell.cpp:1714-1721`).
// Two-aura spell, effect 0 carrying fear (7) which the victim fully
// resists (117/7 = 100), effect 1 mechanic-free. RED pre-fix: both
// effects land; want effect 0 stripped, effect 1 applied.
#[test]
fn probe_518_per_effect_mechanic_resist_strips_one_effect() {
    use mangos_spells::defines::{aura as aura_type, effect, target as tgt};
    use mangos_spells::entry::SpellEffectData;
    let mut fix = test_map(518, empty_stores());
    let caster = spawn_player(&mut fix, 7, 60, -8948.0, -130.0, 83.5, 0.0);
    let victim = spawn_player(&mut fix, 8, 60, -8940.0, -130.0, 83.5, 0.0);
    install_holders(
        &mut fix.map,
        victim,
        &[(90_518, aura_type::MOD_MECHANIC_RESISTANCE, 100, 7)],
    );
    let mut spell = SpellEntry {
        id: 71_518,
        ..Default::default()
    };
    spell.effects[0] = SpellEffectData {
        effect: effect::APPLY_AURA,
        apply_aura_name: aura_type::MOD_DAMAGE_DONE,
        implicit_target_a: tgt::UNIT_ENEMY,
        mechanic: 7,
        ..Default::default()
    };
    spell.effects[1] = SpellEffectData {
        effect: effect::APPLY_AURA,
        apply_aura_name: aura_type::MOD_DAMAGE_TAKEN,
        implicit_target_a: tgt::UNIT_ENEMY,
        ..Default::default()
    };
    let ok = fix.map.apply_effects(
        caster,
        caster,
        60,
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
    assert!(ok, "effect pass completes");
    let holder = fix
        .map
        .aura_holders(victim)
        .into_iter()
        .find(|h| h.spell_id == 71_518)
        .expect("surviving effect still lands its holder");
    assert!(
        holder.effects[0].is_none(),
        "feared effect 0 must be resisted away"
    );
    assert!(
        holder.effects[1].is_some(),
        "mechanic-free effect 1 must land"
    );
}

// PARITY-PROBE JEF-518 all-resisted arm (staged RED): both effects
// carry resisted mechanics, so no holder lands at all. RED pre-fix:
// the holder lands with both effects.
#[test]
fn probe_518_all_effects_resisted_applies_nothing() {
    use mangos_spells::defines::{aura as aura_type, effect, target as tgt};
    use mangos_spells::entry::SpellEffectData;
    let mut fix = test_map(519, empty_stores());
    let caster = spawn_player(&mut fix, 7, 60, -8948.0, -130.0, 83.5, 0.0);
    let victim = spawn_player(&mut fix, 8, 60, -8940.0, -130.0, 83.5, 0.0);
    install_holders(
        &mut fix.map,
        victim,
        &[
            (90_519, aura_type::MOD_MECHANIC_RESISTANCE, 100, 7),
            (90_520, aura_type::MOD_MECHANIC_RESISTANCE, 100, 11),
        ],
    );
    let mut spell = SpellEntry {
        id: 71_519,
        ..Default::default()
    };
    spell.effects[0] = SpellEffectData {
        effect: effect::APPLY_AURA,
        apply_aura_name: aura_type::MOD_DAMAGE_DONE,
        implicit_target_a: tgt::UNIT_ENEMY,
        mechanic: 7,
        ..Default::default()
    };
    spell.effects[1] = SpellEffectData {
        effect: effect::APPLY_AURA,
        apply_aura_name: aura_type::MOD_DAMAGE_TAKEN,
        implicit_target_a: tgt::UNIT_ENEMY,
        mechanic: 11,
        ..Default::default()
    };
    let ok = fix.map.apply_effects(
        caster,
        caster,
        60,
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
    assert!(ok, "effect pass completes");
    assert!(
        fix.map
            .aura_holders(victim)
            .iter()
            .all(|h| h.spell_id != 71_519),
        "fully resisted spell lands no holder"
    );
}

// PARITY-PROBE JEF-518 same-mechanic guard (GREEN both sides): an
// effect carrying the spell's own mechanic is never per-effect
// rolled (`effectMechanic != spell->Mechanic`, `Unit.cpp:2604`) —
// the whole-spell band owns it. Pins the `!=` conjunct.
#[test]
fn probe_518_same_mechanic_effect_survives() {
    use mangos_spells::defines::{aura as aura_type, effect, target as tgt};
    use mangos_spells::entry::SpellEffectData;
    let mut fix = test_map(520, empty_stores());
    let caster = spawn_player(&mut fix, 7, 60, -8948.0, -130.0, 83.5, 0.0);
    let victim = spawn_player(&mut fix, 8, 60, -8940.0, -130.0, 83.5, 0.0);
    install_holders(
        &mut fix.map,
        victim,
        &[(90_521, aura_type::MOD_MECHANIC_RESISTANCE, 100, 7)],
    );
    let mut spell = SpellEntry {
        id: 71_520,
        mechanic: 7,
        ..Default::default()
    };
    spell.effects[0] = SpellEffectData {
        effect: effect::APPLY_AURA,
        apply_aura_name: aura_type::MOD_DAMAGE_DONE,
        implicit_target_a: tgt::UNIT_ENEMY,
        mechanic: 7,
        ..Default::default()
    };
    let ok = fix.map.apply_effects(
        caster,
        caster,
        60,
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
    assert!(ok, "effect pass completes");
    assert!(
        fix.map
            .aura_holders(victim)
            .iter()
            .any(|h| h.spell_id == 71_520),
        "same-mechanic effect is never per-effect resisted"
    );
}

// PARITY-PROBE JEF-518 zero-resist guard (GREEN both sides): with
// no mechanic-resistance aura the roll `irand(0, 99) < 0` never
// fires (`Unit.cpp:2606-2608`), so a foreign-mechanic effect lands.
// Pins the strict-`<` boundary at zero.
#[test]
fn probe_518_zero_resist_effect_lands() {
    use mangos_spells::defines::{effect, target as tgt};
    use mangos_spells::entry::SpellEffectData;
    let mut fix = test_map(521, empty_stores());
    let caster = spawn_player(&mut fix, 7, 60, -8948.0, -130.0, 83.5, 0.0);
    let victim = spawn_player(&mut fix, 8, 60, -8940.0, -130.0, 83.5, 0.0);
    let mut spell = SpellEntry {
        id: 71_521,
        ..Default::default()
    };
    spell.effects[0] = SpellEffectData {
        effect: effect::APPLY_AURA,
        apply_aura_name: mangos_spells::defines::aura::MOD_DAMAGE_DONE,
        implicit_target_a: tgt::UNIT_ENEMY,
        mechanic: 7,
        ..Default::default()
    };
    let ok = fix.map.apply_effects(
        caster,
        caster,
        60,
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
    assert!(ok, "effect pass completes");
    assert!(
        fix.map
            .aura_holders(victim)
            .iter()
            .any(|h| h.spell_id == 71_521),
        "unresisted foreign-mechanic effect lands"
    );
}

/// Ctx-free joint search for the melee-spell block coin: first
/// `urand(0, 9999)` draw equals `roll` and the following
/// `frand01() * 100` draw lands in `[lo, hi)`. Mirrors
/// `find_seed_urand_coin` for standalone probes (draw order matches
/// `melee_spell_hit_result`: roll first, block coin second).
fn seed_for_urand_coin_joint(roll: u32, lo: f32, hi: f32) -> u64 {
    for seed in 0..20_000_000u64 {
        let mut mirror = WorldRng::from_seed(seed);
        if mirror.urand(0, 9999) != roll {
            continue;
        }
        let coin = mirror.frand01() * 100.0;
        if lo <= coin && coin < hi {
            return seed;
        }
    }
    panic!("no joint seed for roll {roll} coin [{lo}, {hi}) within cap");
}

fn block_coin_spell_516(id: u32) -> SpellEntry {
    use mangos_spells::defines::{dmg_class, effect, target};
    SpellEntry {
        id,
        dmg_class: dmg_class::MELEE,
        attributes_ex3: 0x8,
        effects: [
            mangos_spells::entry::SpellEffectData {
                effect: effect::SCHOOL_DAMAGE,
                implicit_target_a: target::UNIT_ENEMY,
                base_points: 100,
                die_sides: 1,
                ..Default::default()
            },
            mangos_spells::entry::SpellEffectData::default(),
            mangos_spells::entry::SpellEffectData::default(),
        ],
        ..Default::default()
    }
}

// PARITY-PROBE JEF-516 block-coin domain (staged RED, EXC-CBT-16):
// `melee_spell_hit_result` compares the percent coin
// (`frand01() * 100`, in `[0, 100)`) against the block width in
// hundredths (even-level creature victim: 500 for 5%), so any width
// of 100 or more always blocks. The C++ oracle
// (`RollSpellBlockChanceOutcome`, `Unit.cpp:2515-2533`) rolls the
// percent chance itself (`roll_chance_f`, 0-100 domain). A coin at 49
// must miss the 5% block (49 >= 5); the old code blocks (49 < 500).
// RED pre-fix: BLOCK (5); want NONE (0).
#[test]
fn probe_516_block_coin_domain_percent() {
    let spell = block_coin_spell_516(71_516);
    let (mut fix, caster, victim) = cast_probe_scene(51601, spell.clone());
    fix.map.rng = WorldRng::from_seed(seed_for_urand_coin_joint(9999, 48.0, 50.0));
    let got = fix.map.melee_spell_hit_result(caster, victim, &spell, None);
    assert_eq!(
        got,
        crate::spells::SPELL_MISS_NONE,
        "coin 49 vs 5% block must not block (domain: percent vs percent)"
    );
}

// PARITY-PROBE JEF-516 block-coin guard (GREEN both sides): a coin at
// 3 sits under the 5% block threshold in both domains (3 < 500 and
// 3 < 5), so the block must land before and after the fix. Pins
// against overcorrection.
#[test]
fn probe_516_block_coin_below_threshold_still_blocks() {
    let spell = block_coin_spell_516(71_517);
    let (mut fix, caster, victim) = cast_probe_scene(51602, spell.clone());
    fix.map.rng = WorldRng::from_seed(seed_for_urand_coin_joint(9999, 2.0, 4.0));
    let got = fix.map.melee_spell_hit_result(caster, victim, &spell, None);
    assert_eq!(
        got,
        crate::spells::SPELL_MISS_BLOCK,
        "coin 3 vs 5% block must block in both domains"
    );
}

fn probe_341_damage_spell(id: u32, ex2: u32, ex3: u32) -> SpellEntry {
    use mangos_spells::defines::{dmg_class, effect, target};
    SpellEntry {
        id,
        dmg_class: dmg_class::MAGIC,
        school: 2,
        attributes_ex2: ex2,
        attributes_ex3: ex3,
        spell_family_name: 8,
        effects: [
            mangos_spells::entry::SpellEffectData {
                effect: effect::SCHOOL_DAMAGE,
                implicit_target_a: target::UNIT_ENEMY,
                base_points: 100,
                die_sides: 1,
                ..Default::default()
            },
            mangos_spells::entry::SpellEffectData::default(),
            mangos_spells::entry::SpellEffectData::default(),
        ],
        ..Default::default()
    }
}

fn probe_341_damage_scene(seed: u64, spell: &SpellEntry) -> (Fixture, ObjectGuid, ObjectGuid) {
    let stores = stores_with_creatures(&[]);
    let mut fix = test_map(seed, stores);
    let bystander = spawn_player(&mut fix, BYSTANDER, 60, PX, PY, PZ, 0.0);
    let caster = spawn_player(&mut fix, CASTER_GUID, 60, PX + 2.0, PY, PZ, 0.0);
    let victim = spawn_player(&mut fix, VICTIM_GUID, 60, PX, PY, PZ, 0.0);
    let _ = bystander;
    let cur = fix.map.unit_value_u32(caster, offsets::UNIT_FIELD_BYTES_0);
    fix.map
        .players
        .get_mut(&caster)
        .expect("caster player")
        .player
        .unit
        .values()
        .set_u32(offsets::UNIT_FIELD_BYTES_0, (cur & !(0xFF << 8)) | (8 << 8));
    fix.map
        .players
        .get_mut(&caster)
        .expect("caster player")
        .player
        .unit
        .values()
        .set_u32(offsets::UNIT_FIELD_STAT0 + 3, stat_word(200.0));
    fix.map
        .players
        .get_mut(&victim)
        .expect("victim player")
        .player
        .unit
        .values()
        .set_u32(offsets::UNIT_FIELD_MAXHEALTH, 100_000);
    fix.map
        .players
        .get_mut(&victim)
        .expect("victim player")
        .player
        .unit
        .values()
        .set_u32(offsets::UNIT_FIELD_HEALTH, 100_000);
    refresh_spell_crit(&mut fix.map, caster);
    let _ = fix.map.drain_events();
    let _ = spell;
    (fix, caster, victim)
}

// PARITY-PROBE JEF-341 damage CANT_CRIT (staged RED, EXC-CBT-5 family):
// C++ `Unit::IsSpellCrit` returns false for CANT_CRIT spells
// (`Unit.cpp:5391-5393`). Coin in [0,7) sits under the ~7.4 mage
// chance, so the fixed code must not crit (delta 100); the old
// damage path ignores ex2 and crits (delta 150).
// RED pre-fix: delta 150; want 100.
#[test]
fn probe_341_damage_cantcrit_no_crit() {
    let spell = probe_341_damage_spell(71_341, 0x2000_0000, 0);
    let seed = seed_for_coin(0.0, 7.0);
    let (mut fix, caster, victim) = probe_341_damage_scene(seed, &spell);
    fix.map.rng = WorldRng::from_seed(seed);
    let hp_before = fix.map.unit_value_u32(victim, offsets::UNIT_FIELD_HEALTH);
    fix.map
        .school_damage(caster, &spell, victim, 100, 0, None, None, None);
    let hp_after = fix.map.unit_value_u32(victim, offsets::UNIT_FIELD_HEALTH);
    let delta = hp_before.saturating_sub(hp_after);
    assert_eq!(
        delta, 100,
        "CANT_CRIT damage must not crit, got delta {delta}"
    );
}

// PARITY-PROBE JEF-341 damage ignore-mods (staged RED):
// C++ still rolls under IGNORE_CASTER_MODIFIERS, only the spell-mod
// is skipped (`Player::ApplySpellMod`, `Player.cpp:22149-22203` +
// `roll_chance_f`, `Unit.cpp:5479-5484`). Coin in [0,7) sits under
// the unmodded ~7.4 chance, so the fixed code must crit (delta
// 150); the old damage path skips the roll entirely (delta 100).
// RED pre-fix: delta 100; want 150.
#[test]
fn probe_341_damage_ignores_still_crits() {
    let spell = probe_341_damage_spell(71_342, 0, 0x2000_0000);
    let seed = seed_for_coin(0.0, 7.0);
    let (mut fix, caster, victim) = probe_341_damage_scene(seed, &spell);
    fix.map.rng = WorldRng::from_seed(seed);
    let hp_before = fix.map.unit_value_u32(victim, offsets::UNIT_FIELD_HEALTH);
    fix.map
        .school_damage(caster, &spell, victim, 100, 0, None, None, None);
    let hp_after = fix.map.unit_value_u32(victim, offsets::UNIT_FIELD_HEALTH);
    let delta = hp_before.saturating_sub(hp_after);
    assert_eq!(
        delta, 150,
        "IGNORE_MODS damage must still crit, got delta {delta}"
    );
}

fn probe_341_heal_spell(id: u32, ex2: u32, ex3: u32) -> SpellEntry {
    use mangos_spells::defines::{dmg_class, effect, target};
    SpellEntry {
        id,
        dmg_class: dmg_class::MAGIC,
        school: 2,
        attributes_ex2: ex2,
        attributes_ex3: ex3,
        spell_family_name: 8,
        effects: [
            mangos_spells::entry::SpellEffectData {
                effect: effect::HEAL,
                implicit_target_a: target::UNIT,
                base_points: 100,
                die_sides: 1,
                ..Default::default()
            },
            mangos_spells::entry::SpellEffectData::default(),
            mangos_spells::entry::SpellEffectData::default(),
        ],
        ..Default::default()
    }
}

// PARITY-PROBE JEF-341 heal ignore-mods (staged RED):
// same oracle as the damage ignore arm — the heal roll still fires,
// only the mod is skipped. Self-heal base 100, coin in [0,7) under
// the ~7.4 chance: fixed code crits (heal log 150, crit 1); the old
// heal path skips the roll (log 100, crit 0).
// RED pre-fix: (100, 0); want (150, 1).
#[test]
fn probe_341_heal_ignores_still_crits() {
    let spell = probe_341_heal_spell(71_343, 0, 0x2000_0000);
    let seed = seed_for_coin(0.0, 7.0);
    let mut stores2 = stores_with_creatures(&[]);
    stores2.spells.spells.insert(spell.id, spell.clone());
    let mut fix = test_map(seed, stores2);
    let bystander = spawn_player(&mut fix, BYSTANDER, 60, PX, PY, PZ, 0.0);
    let caster = spawn_player(&mut fix, CASTER_GUID, 60, PX + 2.0, PY, PZ, 0.0);
    let _ = bystander;
    let cur = fix.map.unit_value_u32(caster, offsets::UNIT_FIELD_BYTES_0);
    fix.map
        .players
        .get_mut(&caster)
        .expect("caster player")
        .player
        .unit
        .values()
        .set_u32(offsets::UNIT_FIELD_BYTES_0, (cur & !(0xFF << 8)) | (8 << 8));
    fix.map
        .players
        .get_mut(&caster)
        .expect("caster player")
        .player
        .unit
        .values()
        .set_u32(offsets::UNIT_FIELD_STAT0 + 3, stat_word(200.0));
    fix.map
        .players
        .get_mut(&caster)
        .expect("caster player")
        .player
        .unit
        .values()
        .set_u32(offsets::UNIT_FIELD_MAXHEALTH, 100_000);
    fix.map
        .players
        .get_mut(&caster)
        .expect("caster player")
        .player
        .unit
        .values()
        .set_u32(offsets::UNIT_FIELD_HEALTH, 99_000);
    refresh_spell_crit(&mut fix.map, caster);
    let _ = fix.map.drain_events();
    fix.map.rng = WorldRng::from_seed(seed);
    let cast = ActiveCast {
        spell_id: spell.id,
        target: CastTarget::Unit(caster),
        remaining_ms: 0,
        total_ms: 0,
        triggered: true,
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
        custom_base_points: [None; 3],
        triggered_by_aura_spell: 0,
        triggered_by_spell: 0,
        script_effect_pick: None,
        position: Position {
            x: PX + 2.0,
            y: PY,
            z: PZ,
            o: 0.0,
        },
        original_caster: None,
    };
    fix.map.execute_cast(caster, cast);
    let mut heal_amount = 0u32;
    let mut heal_crit = false;
    for event in fix.map.drain_events() {
        if let crate::map::MapEvent::Packet { packet, .. } = event {
            if packet.opcode() == op::SMSG_SPELLHEALLOG {
                if let Ok((_, amount, crit)) = decode_spell_heal_log(packet.body()) {
                    heal_amount = amount;
                    heal_crit = crit;
                }
            }
        }
    }
    assert_eq!(
        (heal_amount, heal_crit),
        (150, true),
        "IGNORE_MODS heal must still crit (150, true), got ({heal_amount}, {heal_crit})"
    );
}

fn probe_505_spell(id: u32, family: u32) -> SpellEntry {
    use mangos_spells::defines::{dmg_class, effect, target};
    SpellEntry {
        id,
        dmg_class: dmg_class::MAGIC,
        school: 2,
        spell_family_name: family,
        effects: [
            mangos_spells::entry::SpellEffectData {
                effect: effect::SCHOOL_DAMAGE,
                implicit_target_a: target::UNIT_ENEMY,
                base_points: 100,
                die_sides: 1,
                ..Default::default()
            },
            mangos_spells::entry::SpellEffectData::default(),
            mangos_spells::entry::SpellEffectData::default(),
        ],
        ..Default::default()
    }
}

fn probe_505_scene(seed: u64, extra_spells: &[SpellEntry]) -> (Fixture, ObjectGuid, ObjectGuid) {
    let mut stores = stores_with_creatures(&[]);
    for spell in extra_spells {
        stores.spells.spells.insert(spell.id, spell.clone());
    }
    let mut fix = test_map(seed, stores);
    let bystander = spawn_player(&mut fix, BYSTANDER, 60, PX, PY, PZ, 0.0);
    let caster = spawn_player(&mut fix, CASTER_GUID, 60, PX + 2.0, PY, PZ, 0.0);
    let victim = spawn_player(&mut fix, VICTIM_GUID, 60, PX, PY, PZ, 0.0);
    let _ = bystander;
    let cur = fix.map.unit_value_u32(caster, offsets::UNIT_FIELD_BYTES_0);
    fix.map
        .players
        .get_mut(&caster)
        .expect("caster player")
        .player
        .unit
        .values()
        .set_u32(offsets::UNIT_FIELD_BYTES_0, (cur & !(0xFF << 8)) | (8 << 8));
    fix.map
        .players
        .get_mut(&caster)
        .expect("caster player")
        .player
        .unit
        .values()
        .set_u32(offsets::UNIT_FIELD_STAT0 + 3, stat_word(200.0));
    fix.map
        .players
        .get_mut(&victim)
        .expect("victim player")
        .player
        .unit
        .values()
        .set_u32(offsets::UNIT_FIELD_MAXHEALTH, 100_000);
    fix.map
        .players
        .get_mut(&victim)
        .expect("victim player")
        .player
        .unit
        .values()
        .set_u32(offsets::UNIT_FIELD_HEALTH, 100_000);
    refresh_spell_crit(&mut fix.map, caster);
    let _ = fix.map.drain_events();
    (fix, caster, victim)
}

fn probe_505_delta(
    seed: u64,
    spell: &SpellEntry,
    extra_spells: &[SpellEntry],
    caster_holders: &[(u32, u32, i32, i32)],
    victim_holders: &[(u32, u32, i32, i32)],
) -> u32 {
    let (mut fix, caster, victim) = probe_505_scene(seed, extra_spells);
    install_holders(&mut fix.map, caster, caster_holders);
    install_holders(&mut fix.map, victim, victim_holders);
    refresh_spell_crit(&mut fix.map, caster);
    let _ = fix.map.drain_events();
    fix.map.rng = WorldRng::from_seed(seed);
    let hp_before = fix.map.unit_value_u32(victim, offsets::UNIT_FIELD_HEALTH);
    fix.map
        .school_damage(caster, spell, victim, 100, 0, None, None, None);
    let hp_after = fix.map.unit_value_u32(victim, offsets::UNIT_FIELD_HEALTH);
    hp_before.saturating_sub(hp_after)
}

// PARITY-PROBE JEF-505 store aura 57 (staged RED): C++
// `UpdateSpellCritChance` sums `MOD_SPELL_CRIT_CHANCE` (57,
// `Unit.cpp:2878-2879`); Rust sums melee-crit aura 52 instead.
// Mage int-200 chance ~7.42, +9 => ~16.42; coin in [8,16) misses
// pre-fix (delta 100), crits post-fix (delta 150).
// RED pre-fix: delta 100; want 150.
#[test]
fn probe_505_store57_moves_chance() {
    use mangos_spells::defines::aura;
    let spell = probe_505_spell(71_501, 8);
    let seed = seed_for_coin(8.0, 16.0);
    let delta = probe_505_delta(
        seed,
        &spell,
        &[],
        &[(72_501, aura::MOD_SPELL_CRIT_CHANCE, 9, 0)],
        &[],
    );
    assert_eq!(delta, 150, "aura-57 +9 must crit, got delta {delta}");
}

// PARITY-PROBE JEF-505 store aura 71 school-masked (staged RED):
// C++ adds `MOD_SPELL_CRIT_CHANCE_SCHOOL` (71) masked by school
// (`Unit.cpp:2880-2881`); Rust reads nothing school-masked. +6 on
// the fire mask lands, +100 on the frost mask must not; coin in
// [8,13): pre-fix delta 100, post-fix 150.
// RED pre-fix: delta 100; want 150.
#[test]
fn probe_505_store71_school_mask() {
    let spell = probe_505_spell(71_502, 8);
    let seed = seed_for_coin(8.0, 13.0);
    let delta = probe_505_delta(
        seed,
        &spell,
        &[],
        &[(72_502, 71, 6, 1 << 2), (72_503, 71, 100, 1 << 4)],
        &[],
    );
    assert_eq!(
        delta, 150,
        "aura-71 fire-masked +6 must crit, got delta {delta}"
    );
}

// PARITY-PROBE JEF-505 victim aura 179 (staged RED): C++ adds the
// victim `MOD_ATTACKER_SPELL_CRIT_CHANCE` school-masked sum on
// non-positive spells (`Unit.cpp:5417-5421`); Rust has no victim
// term. +7 on the fire mask, coin in [8,14): pre-fix delta 100,
// post-fix 150.
// RED pre-fix: delta 100; want 150.
#[test]
fn probe_505_victim179_moves_chance() {
    use mangos_spells::defines::aura;
    let spell = probe_505_spell(71_504, 8);
    let seed = seed_for_coin(8.0, 14.0);
    let delta = probe_505_delta(
        seed,
        &spell,
        &[],
        &[],
        &[(72_504, aura::MOD_ATTACKER_SPELL_CRIT_CHANCE, 7, 1 << 2)],
    );
    assert_eq!(
        delta, 150,
        "victim aura-179 +7 must crit, got delta {delta}"
    );
}

// PARITY-PROBE JEF-505 Shatter rank 2 (staged RED): C++ adds +20
// for override-script misc 910 on a frozen victim
// (`Unit.cpp:5435-5445`, family-match only at 1.12.1); Rust has no
// script term. Frost-stun holder freezes the victim
// (`SpellAuras.cpp:3456`, `Unit.h:812`). Coin in [8,27):
// pre-fix delta 100, post-fix 150.
// RED pre-fix: delta 100; want 150.
#[test]
fn probe_505_shatter_frozen_bonus() {
    use mangos_spells::defines::aura;
    let spell = probe_505_spell(71_505, 3);
    let shatter_src = SpellEntry {
        id: 73_001,
        spell_family_name: 3,
        ..Default::default()
    };
    let frost_stun = SpellEntry {
        id: 73_002,
        school: 4,
        ..Default::default()
    };
    let seed = seed_for_coin(8.0, 27.0);
    let delta = probe_505_delta(
        seed,
        &spell,
        &[shatter_src, frost_stun],
        &[(73_001, aura::OVERRIDE_CLASS_SCRIPTS, 0, 910)],
        &[(73_002, aura::MOD_STUN, 0, 0)],
    );
    assert_eq!(
        delta, 150,
        "shatter +20 on frozen victim must crit, got delta {delta}"
    );
}

fn probe_507_spell(id: u32, dmg_class: u32, school: u32) -> SpellEntry {
    use mangos_spells::defines::{effect, target};
    SpellEntry {
        id,
        dmg_class,
        school,
        spell_family_name: 8,
        effects: [
            mangos_spells::entry::SpellEffectData {
                effect: effect::SCHOOL_DAMAGE,
                implicit_target_a: target::UNIT_ENEMY,
                base_points: 100,
                die_sides: 1,
                ..Default::default()
            },
            mangos_spells::entry::SpellEffectData::default(),
            mangos_spells::entry::SpellEffectData::default(),
        ],
        ..Default::default()
    }
}

#[allow(clippy::too_many_arguments)]
fn probe_507_delta(
    seed: u64,
    spell: &SpellEntry,
    extra_spells: &[SpellEntry],
    caster_crit: f32,
    caster_ranged_crit: f32,
    caster_holders: &[(u32, u32, i32, i32)],
    victim_holders: &[(u32, u32, i32, i32)],
    victim_sitting: bool,
) -> u32 {
    let mut stores = stores_with_creatures(&[]);
    for spell in extra_spells {
        stores.spells.spells.insert(spell.id, spell.clone());
    }
    // JEF-519: a ranged caster needs a real ranged weapon for the
    // ranged-arm skill read (`GetWeaponSkillValue` returns 0 with
    // no ranged weapon); melee casters read the unarmed fallback.
    let ranged_caster = spell.dmg_class == mangos_spells::defines::dmg_class::RANGED;
    if ranged_caster {
        install_item(&mut stores, ITEM_ENTRY, 2, 15, 15);
    }
    let mut fix = test_map(seed, stores);
    let _bystander = spawn_player(&mut fix, BYSTANDER, 60, PX, PY, PZ, 0.0);
    let caster = spawn_player(&mut fix, CASTER_GUID, 60, PX + 2.0, PY, PZ, 0.0);
    if ranged_caster {
        equip(&mut fix, caster, 17, ITEM_ENTRY);
        let stores = fix.map.stores.clone();
        fix.map
            .players
            .get_mut(&caster)
            .expect("caster")
            .player
            .refresh_equipped_bonuses(Some(&stores.item_prototypes));
        fix.map
            .players
            .get_mut(&caster)
            .expect("caster")
            .player
            .deferred
            .skills
            .push(SkillRow {
                skill: 173,
                value: 300,
                max: 300,
            });
    } else {
        plant_attacker_skill(&mut fix, caster, 300, 60);
    }
    let victim = spawn_player(&mut fix, VICTIM_GUID, 60, PX, PY, PZ, 0.0);
    let cur = fix.map.unit_value_u32(caster, offsets::UNIT_FIELD_BYTES_0);
    fix.map
        .players
        .get_mut(&caster)
        .expect("caster player")
        .player
        .unit
        .values()
        .set_u32(offsets::UNIT_FIELD_BYTES_0, (cur & !(0xFF << 8)) | (8 << 8));
    fix.map
        .players
        .get_mut(&caster)
        .expect("caster player")
        .player
        .unit
        .values()
        .set_f32(offsets::PLAYER_CRIT_PERCENTAGE, caster_crit);
    fix.map
        .players
        .get_mut(&caster)
        .expect("caster player")
        .player
        .unit
        .values()
        .set_f32(offsets::PLAYER_RANGED_CRIT_PERCENTAGE, caster_ranged_crit);
    fix.map
        .players
        .get_mut(&victim)
        .expect("victim player")
        .player
        .unit
        .values()
        .set_u32(offsets::UNIT_FIELD_MAXHEALTH, 100_000);
    fix.map
        .players
        .get_mut(&victim)
        .expect("victim player")
        .player
        .unit
        .values()
        .set_u32(offsets::UNIT_FIELD_HEALTH, 100_000);
    if victim_sitting {
        fix.map
            .players
            .get_mut(&victim)
            .expect("victim player")
            .player
            .unit
            .values()
            .set_u32(offsets::UNIT_FIELD_BYTES_1, 1);
    }
    install_holders(&mut fix.map, caster, caster_holders);
    install_holders(&mut fix.map, victim, victim_holders);
    let _ = fix.map.drain_events();
    fix.map.rng = WorldRng::from_seed(seed);
    let hp_before = fix.map.unit_value_u32(victim, offsets::UNIT_FIELD_HEALTH);
    fix.map
        .school_damage(caster, spell, victim, 100, 0, None, None, None);
    let hp_after = fix.map.unit_value_u32(victim, offsets::UNIT_FIELD_HEALTH);
    hp_before.saturating_sub(hp_after)
}

// PARITY-PROBE JEF-507 melee spell crit (staged RED): C++
// `Unit::IsSpellCrit` melee/ranged arm (`Unit.cpp:5465-5475`) rolls
// `GetUnitCriticalChance` + the school-71 sum through the
// crit-chance spellmod; Rust `school_damage` only crits MAGIC
// (`damage.rs:1167`). MELEE spell, caster PLAYER_CRIT 20, coin in
// [15,19): pre-fix delta 100, post-fix 200 (x2 melee bonus).
// RED pre-fix: delta 100; want 200.
#[test]
fn probe_507_melee_spell_crits() {
    use mangos_spells::defines::dmg_class;
    let spell = probe_507_spell(71_507, dmg_class::MELEE, 2);
    let seed = seed_for_coin(15.0, 19.0);
    let delta = probe_507_delta(seed, &spell, &[], 20.0, 0.0, &[], &[], false);
    assert_eq!(
        delta, 200,
        "melee spell with 20% crit must crit x2, got delta {delta}"
    );
}

// PARITY-PROBE JEF-507 ranged spell crit field (staged RED): C++
// `GetUnitCriticalChance` reads `PLAYER_RANGED_CRIT_PERCENTAGE` for
// `RANGED_ATTACK` (`Unit.cpp:2786-2793`); Rust `unit_crit_chance`
// always reads the melee field. RANGED spell, melee field 0,
// ranged field 20, coin in [15,19).
// RED pre-fix: delta 100; want 200.
#[test]
fn probe_507_ranged_spell_uses_ranged_field() {
    use mangos_spells::defines::dmg_class;
    let spell = probe_507_spell(71_508, dmg_class::RANGED, 2);
    let seed = seed_for_coin(15.0, 19.0);
    let delta = probe_507_delta(seed, &spell, &[], 0.0, 20.0, &[], &[], false);
    assert_eq!(
        delta, 200,
        "ranged spell must read the ranged crit field, got delta {delta}"
    );
}

// PARITY-PROBE JEF-507 sitting always-crit (staged RED): C++ returns
// true before any roll for a sitting player victim
// (`Unit.cpp:5467-5468`); Rust has no sitting input. Zero chance
// everywhere, coin near 100 (seed pins [99,100)).
// RED pre-fix: delta 100; want 200.
#[test]
fn probe_507_sitting_victim_always_crits() {
    use mangos_spells::defines::dmg_class;
    let spell = probe_507_spell(71_509, dmg_class::MELEE, 2);
    let seed = seed_for_coin(99.0, 100.0);
    let delta = probe_507_delta(seed, &spell, &[], 0.0, 0.0, &[], &[], true);
    assert_eq!(
        delta, 200,
        "sitting player victim must always eat the melee-spell crit, got delta {delta}"
    );
}

// PARITY-PROBE JEF-507 victim 187 (staged RED, carried for JEF-511
// reuse — first-consumer rule): C++ `GetUnitCriticalChance` adds the
// victim `MOD_ATTACKER_MELEE_CRIT_CHANCE` sum (187,
// `Unit.cpp:2808`); Rust reads no victim aura. Named constant
// (carried by this slice; JEF-511 reuses). Field 5, coin in [10,14):
// pre-fix chance 5 misses, post-fix 5 + 10 = 15 hits.
// RED pre-fix: delta 100; want 200.
#[test]
fn probe_507_victim187_moves_melee_crit() {
    use mangos_spells::defines::{aura, dmg_class};
    let spell = probe_507_spell(71_510, dmg_class::MELEE, 2);
    let seed = seed_for_coin(10.0, 14.0);
    let delta = probe_507_delta(
        seed,
        &spell,
        &[],
        5.0,
        0.0,
        &[],
        &[(72_510, aura::MOD_ATTACKER_MELEE_CRIT_CHANCE, 10, 0)],
        false,
    );
    assert_eq!(
        delta, 200,
        "victim aura 187 +10 must move melee crit, got delta {delta}"
    );
}

// PARITY-PROBE JEF-342 (staged RED): creature melee crit reads attacker
// MOD_CRIT_PERCENT (52). C++ `Unit::GetUnitCriticalChance`
// (`Unit.cpp:2800-2802`): creature crit = 5 + aura52.
// White-even creature-vs-creature (miss/dodge/parry/block 500 each,
// crit 500, crush 0): roll 3000 is normal pre-fix, crit post-fix
// (+10 aura => crit width 1500, band ends 3500).
// RED pre-fix: normal; want crit.
// Golden flips pre-enumerated: 0 (no existing combat.jsonl vector plants
// attacker aura 52; 745 rows byte-identical expected on re-emit).
#[test]
fn probe_342_creature_crit_reads_attacker_aura() {
    let roll = 3000u32;
    let seed = seed_for_urand_roll(roll);
    let stores = stores_with_creatures(&[(ATT_ENTRY, 60, 1, 0), (VIC_ENTRY, 60, 1, 0)]);
    let mut fix = test_map(seed, stores);
    let bystander = spawn_player(&mut fix, BYSTANDER, 60, PX, PY, PZ, 0.0);
    let attacker = spawn_creature(&mut fix, ATT_ENTRY, bystander, PX, PY, PZ, 0.0);
    let victim = spawn_creature(&mut fix, VIC_ENTRY, bystander, PX, PY, PZ, 0.0);
    install_holders(
        &mut fix.map,
        attacker,
        &[(
            72_001,
            mangos_spells::defines::aura::MOD_CRIT_PERCENT,
            10,
            0,
        )],
    );
    for guid in [attacker, victim] {
        fix.map
            .unit_base_mut(guid)
            .expect("unit")
            .values()
            .set_f32(offsets::UNIT_FIELD_MINDAMAGE, 1.0);
        fix.map
            .unit_base_mut(guid)
            .expect("unit")
            .values()
            .set_f32(offsets::UNIT_FIELD_MAXDAMAGE, 1.0);
    }
    {
        let base = fix.map.unit_base_mut(attacker).expect("attacker base");
        base.attack_timers[0] = 0;
        base.attack_timers[1] = 999;
        base.melee_victim = Some(victim);
    }
    fix.map
        .players
        .get_mut(&bystander)
        .expect("bystander")
        .visible
        .insert(attacker);
    let (outcome, _) = probe_512_swing(&mut fix, attacker, roll);
    assert_eq!(
        outcome, "crit",
        "creature +10 aura52 at roll 3000 must crit, got {outcome}"
    );
}

// PARITY-PROBE JEF-511 (staged RED): white-swing crit reads victim
// `MOD_ATTACKER_MELEE_CRIT_CHANCE` (187). C++ `GetUnitCriticalChance`
// (`Unit.cpp:2808`): white BASE/OFF adds the victim 187 flat; Rust
// `unit_crit_chance` (`ai.rs:2988`) reads no victim aura. White-even
// creature-vs-creature (miss/dodge/parry/block 500 each, crit 500,
// crush 0): roll 3000 is normal pre-fix, crit post-fix (+10 victim
// 187 => crit width 1500, band ends 3500).
// RED pre-fix: normal; want crit.
// Golden flips pre-enumerated: 0 (no existing combat.jsonl vector plants
// victim aura 187/188; 759 rows byte-identical expected on re-emit).
#[test]
fn probe_511_white_crit_reads_victim187() {
    let roll = 3000u32;
    let seed = seed_for_urand_roll(roll);
    let stores = stores_with_creatures(&[(ATT_ENTRY, 60, 1, 0), (VIC_ENTRY, 60, 1, 0)]);
    let mut fix = test_map(seed, stores);
    let bystander = spawn_player(&mut fix, BYSTANDER, 60, PX, PY, PZ, 0.0);
    let attacker = spawn_creature(&mut fix, ATT_ENTRY, bystander, PX, PY, PZ, 0.0);
    let victim = spawn_creature(&mut fix, VIC_ENTRY, bystander, PX, PY, PZ, 0.0);
    install_holders(
        &mut fix.map,
        victim,
        &[(
            72_511,
            mangos_spells::defines::aura::MOD_ATTACKER_MELEE_CRIT_CHANCE,
            10,
            0,
        )],
    );
    for guid in [attacker, victim] {
        fix.map
            .unit_base_mut(guid)
            .expect("unit")
            .values()
            .set_f32(offsets::UNIT_FIELD_MINDAMAGE, 1.0);
        fix.map
            .unit_base_mut(guid)
            .expect("unit")
            .values()
            .set_f32(offsets::UNIT_FIELD_MAXDAMAGE, 1.0);
    }
    {
        let base = fix.map.unit_base_mut(attacker).expect("attacker base");
        base.attack_timers[0] = 0;
        base.attack_timers[1] = 999;
        base.melee_victim = Some(victim);
    }
    fix.map
        .players
        .get_mut(&bystander)
        .expect("bystander")
        .visible
        .insert(attacker);
    let (outcome, _) = probe_512_swing(&mut fix, attacker, roll);
    assert_eq!(
        outcome, "crit",
        "victim +10 aura187 at roll 3000 must crit, got {outcome}"
    );
}

// PARITY-PROBE JEF-343 (staged RED): white-swing parry/block
// pre-adjustment positivity gates. C++ `RollMeleeOutcomeAgainst`
// (`Unit.cpp:2294` parry, `:2341` block) requires the base chance
// to be positive before the skill adjustment; Rust `melee_swing`
// (`ai.rs:3532-3548`) checks only the adjusted width, so a zero
// base boosted by a downhill difference parries/blocks in Rust
// only. Parry leg: player-vs-player downhill (attacker 50 vs
// victim 60, skillDiff -50): miss 700, dodge 200 (base 0, no gate),
// parry 200 pre-fix from the 0 base, 0 post-fix; roll 950 parry
// pre-fix, normal post-fix. Block leg: casting creature victim
// (bases 0) downhill 50 vs 60: miss 1500, dodge 500, parry 3000
// pre-fix, block 500 pre-fix (capped) / 0 post-fix; roll 5200 block
// pre-fix, normal post-fix (creature block value keeps it observable).
// RED pre-fix: parry at 950 / block at 5200; want normal.
// Golden flips pre-enumerated: 2 fixtures move on re-emit
// (`white-player-vic`, `white-block-player` block bands drop out;
// 759 -> 755 rows: 8 block-band edge rolls removed, 4 post-collapse
// edges added, 2 verdict flips block->crit inputs-identical, 14
// width-only flips same verdict).
fn probe_343_scene(roll: u32) -> (Fixture, ObjectGuid, u32) {
    let seed = seed_for_urand_roll(roll);
    let mut fix = test_map(seed, empty_stores());
    let bystander = spawn_player(&mut fix, BYSTANDER, 60, PX, PY, PZ, 0.0);
    let attacker = spawn_player(&mut fix, CASTER_GUID, 50, PX, PY, PZ, 0.0);
    let victim = spawn_player(&mut fix, VICTIM_GUID, 60, PX, PY, PZ, 0.0);
    // JEF-519: maxed weapon skill for the level-50 attacker (250),
    // preserving the downhill intent under current-skill reads.
    plant_attacker_skill(&mut fix, attacker, 250, 50);
    // JEF-502: maxed victim defense (300), preserving the
    // pre-defense collapse the fixture was written under.
    plant_max_defense(&mut fix, victim, 60);
    for (guid, dodge, parry, crit) in [(attacker, 0.0, 0.0, 0.0), (victim, 0.0, 0.0, 0.0)] {
        let entry = fix.map.players.get_mut(&guid).expect("player");
        entry
            .player
            .unit
            .values()
            .set_f32(offsets::PLAYER_DODGE_PERCENTAGE, dodge);
        entry
            .player
            .unit
            .values()
            .set_f32(offsets::PLAYER_PARRY_PERCENTAGE, parry);
        entry
            .player
            .unit
            .values()
            .set_f32(offsets::PLAYER_CRIT_PERCENTAGE, crit);
        entry
            .player
            .unit
            .values()
            .set_f32(offsets::UNIT_FIELD_MINDAMAGE, 1.0);
        entry
            .player
            .unit
            .values()
            .set_f32(offsets::UNIT_FIELD_MAXDAMAGE, 1.0);
    }
    {
        let base = fix.map.unit_base_mut(attacker).expect("attacker base");
        base.attack_timers[0] = 0;
        base.attack_timers[1] = 999;
        base.melee_victim = Some(victim);
    }
    fix.map
        .players
        .get_mut(&bystander)
        .expect("bystander")
        .visible
        .insert(attacker);
    (fix, attacker, roll)
}

#[test]
fn probe_343_white_parry_needs_positive_base() {
    let (mut fix, attacker, roll) = probe_343_scene(950);
    let (outcome, _) = probe_512_swing(&mut fix, attacker, roll);
    assert_eq!(
        outcome, "normal",
        "zero-base parry at roll 950 must not parry, got {outcome}"
    );
}

#[test]
fn probe_343_white_block_needs_positive_base() {
    // Casting creature victim: bases 0 (casting zeroes dodge/parry/block),
    // downhill attacker 50 vs victim 60 (skillDiff -50): miss 1500,
    // dodge 500, parry 3000 pre-fix, block 500 pre-fix (capped), 0 post-fix.
    // Roll 5200 sits in the block band pre-fix, normal post-fix. The
    // creature block value (level/2 + str/20) keeps the band observable,
    // unlike the player no-shield 0-value mask.
    let roll = 5200u32;
    let seed = seed_for_urand_roll(roll);
    let stores = stores_with_creatures(&[(ATT_ENTRY, 50, 1, 0), (VIC_ENTRY, 60, 1, 0)]);
    let mut fix = test_map(seed, stores);
    let bystander = spawn_player(&mut fix, BYSTANDER, 60, PX, PY, PZ, 0.0);
    let attacker = spawn_creature(&mut fix, ATT_ENTRY, bystander, PX, PY, PZ, 0.0);
    let victim = spawn_creature(&mut fix, VIC_ENTRY, bystander, PX, PY, PZ, 0.0);
    for guid in [attacker, victim] {
        fix.map
            .unit_base_mut(guid)
            .expect("unit")
            .values()
            .set_f32(offsets::UNIT_FIELD_MINDAMAGE, 1.0);
        fix.map
            .unit_base_mut(guid)
            .expect("unit")
            .values()
            .set_f32(offsets::UNIT_FIELD_MAXDAMAGE, 1.0);
    }
    fix.map.casts.insert(victim, fabricated_cast(70001, victim));
    {
        let base = fix.map.unit_base_mut(attacker).expect("attacker base");
        base.attack_timers[0] = 0;
        base.attack_timers[1] = 999;
        base.melee_victim = Some(victim);
    }
    fix.map
        .players
        .get_mut(&bystander)
        .expect("bystander")
        .visible
        .insert(attacker);
    let (outcome, blocked) = probe_512_swing(&mut fix, attacker, roll);
    assert_eq!(
        outcome, "normal",
        "zero-base block at roll 5200 must not block, got {outcome}"
    );
    assert_eq!(blocked, 0, "no blocked amount when the band is shut");
}

// PARITY-PROBE JEF-344 (staged RED): white-swing glancing pet/totem
// eligibility gates. C++ `RollMeleeOutcomeAgainst`
// (`Unit.cpp:2313-2337`) glances only for (player || pet) attackers
// against non-player, non-pet, non-totem victims; Rust `melee_swing`
// (`ai.rs:3556`) checks `attacker.is_player()` only, so pet attackers
// never glance while pet/totem victims can be glanced. All three legs
// run at level 60 even skill (skillDiff 0, glance width 1000).
// Pet-attacker leg: pet vs creature: miss 500, dodge 500, parry 500,
// glance 1000 post-fix at [1500,2500), block 500, crit 500. Roll 1600
// blocks pre-fix, glances post-fix.
// Pet-victim leg: player (crit field 5) vs pet: same bands; roll 1600
// glances pre-fix, blocks post-fix.
// Totem-victim leg: player (crit field 5) vs totem: miss 500, glance
// 1000 pre-fix at [500,1500), crit 500; roll 600 glances pre-fix,
// crits post-fix.
// RED pre-fix: block / glancing / glancing; want glancing / block / crit.
// Golden flips pre-enumerated: 0 moves on old vectors (all plant
// att_pet/vic_pet false; the lone totem-victim fixture has a creature
// attacker so its glance band is 0 both sides). 3 new fixtures pin the
// gates (pet-attacker glance, pet-victim skip, totem-victim skip).
fn probe_344_make_pet(fix: &mut Fixture, owner: ObjectGuid, guid: ObjectGuid) {
    use crate::pets::PetState;
    use mangos_db::pet::PET_TYPE_SUMMON;
    fix.map.pets.insert(
        guid,
        PetState {
            owner,
            pet_number: 1,
            pet_type: PET_TYPE_SUMMON,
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

/// JEF-344 scene: single main-hand swing wired at `roll`. `att_player`
/// selects a player attacker (crit field pinned 5.0) or a pet attacker
/// (creature + `PetState`); `vic_pet` registers the creature victim as
/// a pet; `vic_ctype` plants the victim template kind (11 = totem).
#[allow(clippy::too_many_lines)]
fn probe_344_scene(
    att_player: bool,
    vic_pet: bool,
    vic_ctype: u32,
    roll: u32,
) -> (Fixture, ObjectGuid) {
    let seed = seed_for_urand_roll(roll);
    let stores = stores_with_creatures(&[(ATT_ENTRY, 60, 1, 0), (VIC_ENTRY, 60, vic_ctype, 0)]);
    let mut fix = test_map(seed, stores);
    let bystander = spawn_player(&mut fix, BYSTANDER, 60, PX, PY, PZ, 0.0);
    let attacker = if att_player {
        spawn_player(&mut fix, CASTER_GUID, 60, PX, PY, PZ, 0.0)
    } else {
        spawn_creature(&mut fix, ATT_ENTRY, bystander, PX, PY, PZ, 0.0)
    };
    let victim = spawn_creature(&mut fix, VIC_ENTRY, bystander, PX, PY, PZ, 0.0);
    if !att_player {
        probe_344_make_pet(&mut fix, bystander, attacker);
    }
    if vic_pet {
        probe_344_make_pet(&mut fix, bystander, victim);
    }
    if att_player {
        let entry = fix.map.players.get_mut(&attacker).expect("attacker");
        entry
            .player
            .unit
            .values()
            .set_f32(offsets::PLAYER_CRIT_PERCENTAGE, 5.0);
        // JEF-519: maxed weapon skill, preserving the pre-skill
        // collapse the fixture was written under.
        plant_attacker_skill(&mut fix, attacker, 300, 60);
    }
    for guid in [attacker, victim] {
        fix.map
            .unit_base_mut(guid)
            .expect("unit")
            .values()
            .set_f32(offsets::UNIT_FIELD_MINDAMAGE, 1.0);
        fix.map
            .unit_base_mut(guid)
            .expect("unit")
            .values()
            .set_f32(offsets::UNIT_FIELD_MAXDAMAGE, 1.0);
    }
    {
        let base = fix.map.unit_base_mut(attacker).expect("attacker base");
        base.attack_timers[0] = 0;
        base.attack_timers[1] = 999;
        base.melee_victim = Some(victim);
    }
    fix.map
        .players
        .get_mut(&bystander)
        .expect("bystander")
        .visible
        .insert(attacker);
    (fix, attacker)
}

#[test]
fn probe_344_pet_attacker_glances() {
    let (mut fix, attacker) = probe_344_scene(false, false, 1, 1600);
    let (outcome, _) = probe_512_swing(&mut fix, attacker, 1600);
    assert_eq!(
        outcome, "glancing",
        "pet attacker at roll 1600 must glance, got {outcome}"
    );
}

#[test]
fn probe_344_pet_victim_no_glance() {
    let (mut fix, attacker) = probe_344_scene(true, true, 1, 1600);
    let (outcome, _) = probe_512_swing(&mut fix, attacker, 1600);
    assert_eq!(
        outcome, "block",
        "pet victim at roll 1600 must not glance (block band), got {outcome}"
    );
}

#[test]
fn probe_344_totem_victim_no_glance() {
    let (mut fix, attacker) = probe_344_scene(true, false, 11, 600);
    let (outcome, _) = probe_512_swing(&mut fix, attacker, 600);
    assert_eq!(
        outcome, "crit",
        "totem victim at roll 600 must not glance (crit band), got {outcome}"
    );
}

// PARITY-PROBE JEF-504a (staged RED): white-swing sitting
// always-crit. C++ `RollMeleeOutcomeAgainst`
// (`Unit.cpp:2261-2266`) returns MELEE_HIT_CRIT right after the
// miss band when the victim is a sitting player with positive
// crit chance (or any creature attacker); Rust `melee_swing`
// (`ai.rs`) has no sitting input, so sitting player victims roll
// the normal bands. Rear-arc rules (EXC-CBT-4) are explicitly out
// of this slice. Scene: player 60 vs player 60, victim
// dodge/parry 5, attacker crit 5, no shield (player-victim block
// 0): miss [0,500), dodge [500,1000), parry [1000,1500), crit
// [1500,2000), normal past 2000. Sitting main leg at roll 500:
// dodge pre-fix, crit post-fix. Miss-order leg at roll 0: miss
// both sides (the sitting gate runs after miss). Zero-crit edge
// leg (attacker crit 0.0) at roll 500: dodge both sides — the
// (crit>0 || creature) conjunct, guarding an unconditional port.
// RED pre-fix: dodge / miss / dodge; want crit / miss / dodge.
// Golden flips pre-enumerated: 0 moves on old vectors (all plant
// vic_sitting false). 3 new fixtures pin the gate (sitting force,
// zero-crit player-attacker skip, creature zero-crit force).
fn probe_504a_scene(roll: u32, attacker_crit: f32, sitting: bool) -> (Fixture, ObjectGuid) {
    let seed = seed_for_urand_roll(roll);
    let mut fix = test_map(seed, empty_stores());
    let bystander = spawn_player(&mut fix, BYSTANDER, 60, PX, PY, PZ, 0.0);
    let attacker = spawn_player(&mut fix, CASTER_GUID, 60, PX, PY, PZ, 0.0);
    let victim = spawn_player(&mut fix, VICTIM_GUID, 60, PX, PY, PZ, 0.0);
    // JEF-519: maxed weapon skill, preserving the pre-skill
    // collapse the fixture was written under.
    plant_attacker_skill(&mut fix, attacker, 300, 60);
    // JEF-502: maxed victim defense (300), preserving the
    // pre-defense collapse the fixture was written under.
    plant_max_defense(&mut fix, victim, 60);
    for (guid, dodge, parry, crit) in [(attacker, 0.0, 0.0, attacker_crit), (victim, 5.0, 5.0, 0.0)]
    {
        let entry = fix.map.players.get_mut(&guid).expect("player");
        entry
            .player
            .unit
            .values()
            .set_f32(offsets::PLAYER_DODGE_PERCENTAGE, dodge);
        entry
            .player
            .unit
            .values()
            .set_f32(offsets::PLAYER_PARRY_PERCENTAGE, parry);
        entry
            .player
            .unit
            .values()
            .set_f32(offsets::PLAYER_CRIT_PERCENTAGE, crit);
        entry
            .player
            .unit
            .values()
            .set_f32(offsets::UNIT_FIELD_MINDAMAGE, 1.0);
        entry
            .player
            .unit
            .values()
            .set_f32(offsets::UNIT_FIELD_MAXDAMAGE, 1.0);
    }
    if sitting {
        fix.map
            .players
            .get_mut(&victim)
            .expect("victim player")
            .player
            .unit
            .values()
            .set_u32(offsets::UNIT_FIELD_BYTES_1, 1);
    }
    {
        let base = fix.map.unit_base_mut(attacker).expect("attacker base");
        base.attack_timers[0] = 0;
        base.attack_timers[1] = 999;
        base.melee_victim = Some(victim);
    }
    fix.map
        .players
        .get_mut(&bystander)
        .expect("bystander")
        .visible
        .insert(attacker);
    (fix, attacker)
}

#[test]
fn probe_504a_sitting_victim_always_crits() {
    let (mut fix, attacker) = probe_504a_scene(500, 5.0, true);
    let (outcome, _) = probe_512_swing(&mut fix, attacker, 500);
    assert_eq!(
        outcome, "crit",
        "sitting player victim at roll 500 must crit, got {outcome}"
    );
}

#[test]
fn probe_504a_sitting_still_misses() {
    let (mut fix, attacker) = probe_504a_scene(0, 5.0, true);
    let (outcome, _) = probe_512_swing(&mut fix, attacker, 0);
    assert_eq!(
        outcome, "miss",
        "sitting player victim at roll 0 must still miss, got {outcome}"
    );
}

#[test]
fn probe_504a_sitting_zero_crit_player_attacker_skips() {
    let (mut fix, attacker) = probe_504a_scene(500, 0.0, true);
    let (outcome, _) = probe_512_swing(&mut fix, attacker, 500);
    assert_eq!(
        outcome, "dodge",
        "zero-crit player attacker vs sitting victim must not force crit, got {outcome}"
    );
}

#[test]
fn probe_504a_sitting_creature_zero_crit_forces() {
    // Creature attacker level 35 vs player victim 60: skillDiff -125
    // floors the 5.0 creature crit to exactly 0 (f32-verified), but
    // the IsCreature arm of the oracle gate still forces the crit.
    // Bands: miss 1000, dodge 1000, parry 1000, crit 0; roll 9999 is
    // normal pre-fix, crit post-fix.
    let roll = 9999u32;
    let seed = seed_for_urand_roll(roll);
    let stores = stores_with_creatures(&[(ATT_ENTRY, 35, 1, 0)]);
    let mut fix = test_map(seed, stores);
    let bystander = spawn_player(&mut fix, BYSTANDER, 60, PX, PY, PZ, 0.0);
    let attacker = spawn_creature(&mut fix, ATT_ENTRY, bystander, PX, PY, PZ, 0.0);
    let victim = spawn_player(&mut fix, VICTIM_GUID, 60, PX, PY, PZ, 0.0);
    for guid in [attacker, victim] {
        fix.map
            .unit_base_mut(guid)
            .expect("unit")
            .values()
            .set_f32(offsets::UNIT_FIELD_MINDAMAGE, 1.0);
        fix.map
            .unit_base_mut(guid)
            .expect("unit")
            .values()
            .set_f32(offsets::UNIT_FIELD_MAXDAMAGE, 1.0);
    }
    {
        let entry = fix.map.players.get_mut(&victim).expect("victim player");
        entry
            .player
            .unit
            .values()
            .set_f32(offsets::PLAYER_DODGE_PERCENTAGE, 5.0);
        entry
            .player
            .unit
            .values()
            .set_f32(offsets::PLAYER_PARRY_PERCENTAGE, 5.0);
        entry
            .player
            .unit
            .values()
            .set_u32(offsets::UNIT_FIELD_BYTES_1, 1);
    }
    {
        let base = fix.map.unit_base_mut(attacker).expect("attacker base");
        base.attack_timers[0] = 0;
        base.attack_timers[1] = 999;
        base.melee_victim = Some(victim);
    }
    fix.map
        .players
        .get_mut(&bystander)
        .expect("bystander")
        .visible
        .insert(attacker);
    let (outcome, _) = probe_512_swing(&mut fix, attacker, roll);
    assert_eq!(
        outcome, "crit",
        "creature attacker vs sitting victim at roll 9999 must crit, got {outcome}"
    );
}

// PARITY-PROBE JEF-504b (staged RED): white-swing rear-arc rules.
// C++ `RollMeleeOutcomeAgainst` (`Unit.cpp:2268-2290`,
// `fromBehind = !pVictim.HasInArc(this)`, default PI arc) suppresses
// dodge for player victims, and parry + block for every victim, when
// the attacker stands behind the victim. Rust `melee_swing`
// (`ai.rs`) never tests facing, so behind victims still roll the
// normal bands. Scene: attacker 60 (player, crit 5) vs victim 60;
// player victims read dodge/parry 5 (no shield, block 0), creature
// victims read the fixed 5.0 dodge/parry/block. Miss is 500 both
// sides (even levels, no bonuses). Player-victim bands pre-fix:
// miss [0,500), dodge [500,1000), parry [1000,1500), crit
// [1500,2000), normal. Creature-victim bands pre-fix: miss
// [0,500), dodge [500,1000), parry [1000,1500), glance
// [1500,2500), block [2500,3000), crit [3000,3500), normal.
// Behind geometry mirrors the melee-spell harness: victim at
// (PX, facing east 0.0), attacker 2yd behind at (PX-2, facing east).
// RED pre-fix: dodge / parry / dodge / block. Want post-fix:
// crit / normal / dodge / normal.
fn probe_504b_scene(
    roll: u32,
    attacker_crit: f32,
    victim_creature: bool,
    behind: bool,
) -> (Fixture, ObjectGuid) {
    let seed = seed_for_urand_roll(roll);
    let stores = if victim_creature {
        stores_with_creatures(&[(VIC_ENTRY, 60, 1, 0)])
    } else {
        empty_stores()
    };
    let mut fix = test_map(seed, stores);
    let bystander = spawn_player(&mut fix, BYSTANDER, 60, PX, PY, PZ, 0.0);
    let (ax, ao) = if behind {
        (PX - 2.0, 0.0)
    } else {
        (PX + 2.0, std::f32::consts::PI)
    };
    let attacker = spawn_player(&mut fix, CASTER_GUID, 60, ax, PY, PZ, ao);
    // JEF-519: maxed weapon skill, preserving the pre-skill
    // collapse the fixture was written under.
    plant_attacker_skill(&mut fix, attacker, 300, 60);
    let victim = if victim_creature {
        spawn_creature(&mut fix, VIC_ENTRY, bystander, PX, PY, PZ, 0.0)
    } else {
        spawn_player(&mut fix, VICTIM_GUID, 60, PX, PY, PZ, 0.0)
    };
    if !victim_creature {
        // JEF-502: maxed victim defense (300), preserving the
        // pre-defense collapse the fixture was written under
        // (creature victims read maxima automatically).
        plant_max_defense(&mut fix, victim, 60);
    }
    for (guid, dodge, parry, crit) in [(attacker, 0.0, 0.0, attacker_crit), (victim, 5.0, 5.0, 0.0)]
    {
        if guid.is_player() {
            let entry = fix.map.players.get_mut(&guid).expect("player");
            entry
                .player
                .unit
                .values()
                .set_f32(offsets::PLAYER_DODGE_PERCENTAGE, dodge);
            entry
                .player
                .unit
                .values()
                .set_f32(offsets::PLAYER_PARRY_PERCENTAGE, parry);
            entry
                .player
                .unit
                .values()
                .set_f32(offsets::PLAYER_CRIT_PERCENTAGE, crit);
            entry
                .player
                .unit
                .values()
                .set_f32(offsets::UNIT_FIELD_MINDAMAGE, 1.0);
            entry
                .player
                .unit
                .values()
                .set_f32(offsets::UNIT_FIELD_MAXDAMAGE, 1.0);
        } else {
            fix.map
                .unit_base_mut(guid)
                .expect("unit")
                .values()
                .set_f32(offsets::UNIT_FIELD_MINDAMAGE, 1.0);
            fix.map
                .unit_base_mut(guid)
                .expect("unit")
                .values()
                .set_f32(offsets::UNIT_FIELD_MAXDAMAGE, 1.0);
        }
    }
    {
        let base = fix.map.unit_base_mut(attacker).expect("attacker base");
        base.attack_timers[0] = 0;
        base.attack_timers[1] = 999;
        base.melee_victim = Some(victim);
    }
    fix.map
        .players
        .get_mut(&bystander)
        .expect("bystander")
        .visible
        .insert(attacker);
    (fix, attacker)
}

#[test]
fn probe_504b_player_victim_dodge_suppressed() {
    let (mut fix, attacker) = probe_504b_scene(750, 5.0, false, true);
    let (outcome, _) = probe_512_swing(&mut fix, attacker, 750);
    assert_eq!(
        outcome, "crit",
        "player victim attacked from behind at roll 750 must crit (dodge suppressed), got {outcome}"
    );
}

#[test]
fn probe_504b_player_victim_parry_suppressed() {
    let (mut fix, attacker) = probe_504b_scene(1250, 5.0, false, true);
    let (outcome, _) = probe_512_swing(&mut fix, attacker, 1250);
    assert_eq!(
        outcome, "normal",
        "player victim attacked from behind at roll 1250 must be normal (parry suppressed), got {outcome}"
    );
}

#[test]
fn probe_504b_creature_victim_dodge_preserved() {
    let (mut fix, attacker) = probe_504b_scene(750, 5.0, true, true);
    let (outcome, _) = probe_512_swing(&mut fix, attacker, 750);
    assert_eq!(
        outcome, "dodge",
        "creature victim attacked from behind at roll 750 must still dodge, got {outcome}"
    );
}

#[test]
fn probe_504b_creature_victim_block_suppressed() {
    let (mut fix, attacker) = probe_504b_scene(2500, 5.0, true, true);
    let (outcome, _) = probe_512_swing(&mut fix, attacker, 2500);
    assert_eq!(
        outcome, "normal",
        "creature victim attacked from behind at roll 2500 must be normal (block suppressed), got {outcome}"
    );
}

// ===== JEF-519 runtime RED legs (fixer-written, #[ignore]d for adoption).
// All assert FIXED behavior: the attacker weapon skill reads the
// player's current skill (`GetWeaponSkillValue`, `SpellCaster.cpp:116-140`),
// not the level maxima. Victim defense stays maxed (JEF-502 owns it).

/// Level-60 player attacker (no weapon: unarmed fallback) vs a
/// level-60 beast, face-to-face, one main-hand swing armed.
fn probe_519_scene(seed: u64, unarmed_value: u32) -> (Fixture, ObjectGuid, ObjectGuid) {
    let stores = stores_with_creatures(&[(VIC_ENTRY, 60, 1, 0)]);
    let mut fix = test_map(seed, stores);
    let bystander = spawn_player(&mut fix, BYSTANDER, 60, PX, PY, PZ, 0.0);
    let attacker = spawn_player(
        &mut fix,
        CASTER_GUID,
        60,
        PX + 2.0,
        PY,
        PZ,
        std::f32::consts::PI,
    );
    let victim = spawn_creature(&mut fix, VIC_ENTRY, bystander, PX, PY, PZ, 0.0);
    fix.map
        .players
        .get_mut(&attacker)
        .expect("attacker")
        .player
        .deferred
        .skills
        .push(SkillRow {
            skill: UNARMED_SKILL,
            value: unarmed_value,
            max: 300,
        });
    fix.map
        .unit_base_mut(attacker)
        .expect("attacker base")
        .values()
        .set_f32(offsets::UNIT_FIELD_MINDAMAGE, 1.0);
    fix.map
        .unit_base_mut(attacker)
        .expect("attacker base")
        .values()
        .set_f32(offsets::UNIT_FIELD_MAXDAMAGE, 1.0);
    {
        let base = fix.map.unit_base_mut(attacker).expect("attacker base");
        base.attack_timers[0] = 0;
        base.attack_timers[1] = 999;
        base.melee_victim = Some(victim);
    }
    fix.map
        .players
        .get_mut(&bystander)
        .expect("bystander")
        .visible
        .insert(attacker);
    (fix, attacker, victim)
}

/// Weapon-path melee spell (`rangeIndex == COMBAT`): reads the
/// caster weapon skill. Non-weapon spells (`range_index` 0) read
/// the level maxima (`SpellCaster.cpp:381`).
fn probe_519_weapon_spell() -> SpellEntry {
    SpellEntry {
        id: 71901,
        dmg_class: mangos_spells::defines::dmg_class::MELEE,
        range_index: 2,
        equipped_item_class: 2,
        ..Default::default()
    }
}

fn probe_519_nonweapon_spell() -> SpellEntry {
    SpellEntry {
        id: 71902,
        dmg_class: mangos_spells::defines::dmg_class::MELEE,
        ..Default::default()
    }
}

// PARITY-PROBE JEF-519 miss arm: below-max unarmed skill (150 vs
// max 300, diff -150 deep-red) misses at 5 + 150 * 0.2 = 35.0,
// not the maxed 5.0.
#[test]
#[allow(clippy::float_cmp)] // exact: maxima-derived whole values pin the current-skill read
fn probe_519_white_miss_below_max() {
    let (fix, attacker, victim) = probe_519_scene(5190, 150);
    assert_eq!(
        fix.map.melee_miss_chance(attacker, victim, false),
        35.0,
        "below-max weapon skill must raise white miss (JEF-519)"
    );
}

// PARITY-PROBE JEF-519 swing arm: roll 1000 sits past the maxed
// miss band (500) but inside the below-max one (3500).
#[test]
fn probe_519_white_swing_flip() {
    let (mut fix, attacker, _victim) = probe_519_scene(5191, 150);
    let (outcome, _) = probe_512_swing(&mut fix, attacker, 1000);
    assert_eq!(
        outcome, "miss",
        "below-max weapon skill must flip roll 1000 to miss, got {outcome}"
    );
}

// PARITY-PROBE JEF-519 melee-spell miss arm: the weapon-path
// spell reads current skill (hit 65.0), not the maxima (95.0).
#[test]
#[allow(clippy::float_cmp)] // exact: maxima-derived whole values pin the current-skill read
fn probe_519_melee_spell_miss_below_max() {
    let (mut fix, caster, victim) = probe_519_scene(5192, 150);
    let spell = probe_519_weapon_spell();
    assert_eq!(
        fix.map.melee_spell_hit_chance(caster, victim, &spell, None),
        65.0,
        "weapon-path melee spell must read current skill (JEF-519)"
    );
}

// PARITY-PROBE JEF-519 gate arm: a non-weapon melee spell keeps
// the maxima (95.0) whatever the weapon rows say. Green before
// and after; guards the `SpellCaster.cpp:381` gate.
#[test]
#[allow(clippy::float_cmp)] // exact: maxima-derived whole values pin the current-skill read
fn probe_519_melee_spell_gate_nonweapon() {
    let (mut fix, caster, victim) = probe_519_scene(5193, 150);
    let spell = probe_519_nonweapon_spell();
    assert_eq!(
        fix.map.melee_spell_hit_chance(caster, victim, &spell, None),
        95.0,
        "non-weapon melee spell must keep maxima (JEF-519 gate)"
    );
}

// PARITY-PROBE JEF-519 melee-spell roll arm: roll 1000 misses
// below-max (band 3500) but parries maxed (bands 500/500/500).
#[test]
fn probe_519_melee_spell_roll_flip() {
    let (mut fix, caster, victim) = probe_519_scene(5194, 150);
    let spell = probe_519_weapon_spell();
    fix.map.rng = WorldRng::from_seed(seed_for_urand_roll(1000));
    assert_eq!(
        fix.map.melee_spell_hit_result(caster, victim, &spell, None),
        crate::spells::SPELL_MISS_MISS,
        "below-max weapon skill must flip roll 1000 to miss (JEF-519)"
    );
}

// PARITY-PROBE JEF-519 melee-spell crit arm: crit field 35.0 with
// diff -150 reads 35 - 30 = 5.0, not the maxed 35.0.
#[test]
#[allow(clippy::float_cmp)] // exact: maxima-derived whole values pin the current-skill read
fn probe_519_melee_spell_crit_below_max() {
    let (mut fix, caster, victim) = probe_519_scene(5195, 150);
    let spell = probe_519_weapon_spell();
    fix.map
        .players
        .get_mut(&caster)
        .expect("caster")
        .player
        .unit
        .values()
        .set_f32(offsets::PLAYER_CRIT_PERCENTAGE, 35.0);
    assert_eq!(
        fix.map
            .melee_spell_crit_chance(caster, victim, &spell, None),
        5.0,
        "weapon-path melee crit must read current skill (JEF-519)"
    );
}

// ===== JEF-502 runtime RED legs: victim defense reads the current
// value (`GetDefenseSkillValue`, `SpellCaster.cpp:143-157`), not the
// level maxima. Player victims read max in PvP (attacker is a
// player) else current; `NO_DEFENSE` creatures read zero; every other
// victim reads the boss-aware level maxima (`GetUnitMeleeSkill`).

/// Level-60 creature attacker vs a level-60 player victim with
/// planted defense (value, max 300).
fn probe_502_scene(seed: u64, def_value: u32) -> (Fixture, ObjectGuid, ObjectGuid, ObjectGuid) {
    let stores = stores_with_creatures(&[(VIC_ENTRY, 60, 1, 0)]);
    let mut fix = test_map(seed, stores);
    let bystander = spawn_player(&mut fix, BYSTANDER, 60, PX, PY, PZ, 0.0);
    let attacker = spawn_creature(&mut fix, VIC_ENTRY, bystander, PX + 2.0, PY, PZ, 0.0);
    let victim = spawn_player(&mut fix, VICTIM_GUID, 60, PX, PY, PZ, 0.0);
    fix.map
        .players
        .get_mut(&victim)
        .expect("victim")
        .player
        .deferred
        .skills
        .push(SkillRow {
            skill: DEFENSE_SKILL,
            value: def_value,
            max: 300,
        });
    (fix, attacker, victim, bystander)
}

// PARITY-PROBE JEF-502 white-miss arm: creature attacker (maxima
// 300) vs player victim with below-max defense (150, non-PvP):
// diff +150, miss 5 - 6 clamps 0, not the maxed 5.0.
#[test]
#[allow(clippy::float_cmp)] // exact: maxima-derived whole values pin the current-defense read
fn probe_502_miss_below_max() {
    let (fix, attacker, victim, _) = probe_502_scene(5021, 150);
    assert_eq!(
        fix.map.melee_miss_chance(attacker, victim, false),
        0.0,
        "below-max victim defense must flip white miss to 0 (JEF-502)"
    );
}

// PARITY-PROBE JEF-502 `NO_DEFENSE` arm: creature attacker (maxima
// 300) vs a `NO_DEFENSE` creature victim: defense 0, diff +300,
// miss 5 - 30 clamps 0, not the maxed 5.0.
#[test]
#[allow(clippy::float_cmp)] // exact: level maxima pin the zero-defense read
fn probe_502_miss_nodefense() {
    let stores = stores_with_creatures(&[(VIC_ENTRY, 60, 1, 0)]);
    let mut fix = test_map(5022, stores);
    let bystander = spawn_player(&mut fix, BYSTANDER, 60, PX, PY, PZ, 0.0);
    let attacker = spawn_creature(&mut fix, VIC_ENTRY, bystander, PX + 2.0, PY, PZ, 0.0);
    let victim = spawn_creature(&mut fix, VIC_ENTRY, bystander, PX, PY, PZ, 0.0);
    fix.map
        .creature_mut(victim)
        .expect("victim")
        .info
        .static_flags1 = STATIC_FLAG_NO_DEFENSE;
    assert_eq!(
        fix.map.melee_miss_chance(attacker, victim, false),
        0.0,
        "NO_DEFENSE victim must defend at 0 (JEF-502)"
    );
}

// PARITY-PROBE JEF-502 PvP arm (guard, green both sides): player
// attacker (unarmed 300) vs player victim with below-max defense
// (150) reads max (300), so miss stays 5.0.
#[test]
#[allow(clippy::float_cmp)] // exact: maxima pin the PvP max read
fn probe_502_miss_pvp_max() {
    let (mut fix, _, victim, _) = probe_502_scene(5023, 150);
    let attacker = spawn_player(&mut fix, CASTER_GUID, 60, PX + 2.0, PY, PZ, 0.0);
    fix.map
        .players
        .get_mut(&attacker)
        .expect("attacker")
        .player
        .deferred
        .skills
        .push(SkillRow {
            skill: UNARMED_SKILL,
            value: 300,
            max: 300,
        });
    assert_eq!(
        fix.map.melee_miss_chance(attacker, victim, false),
        5.0,
        "PvP victim defense must read max (JEF-502)"
    );
}

// PARITY-PROBE JEF-502 melee-spell hit arm: creature caster
// (maxima 300), weapon-path spell, player victim with below-max
// defense (150): full diff +150, miss 0, hit 100, not 95.
#[test]
#[allow(clippy::float_cmp)] // exact: maxima-derived whole values pin the current-defense read
fn probe_502_melee_spell_hit_below_max() {
    let (mut fix, caster, victim, _) = probe_502_scene(5024, 150);
    let spell = probe_519_weapon_spell();
    assert_eq!(
        fix.map.melee_spell_hit_chance(caster, victim, &spell, None),
        100.0,
        "below-max victim defense must flip melee-spell hit to 100 (JEF-502)"
    );
}

// PARITY-PROBE JEF-502 melee-spell crit arm: creature caster, base
// crit 5.0, player victim with below-max defense (150): diff +150
// on the player arm reads 5 + 6 = 11.0, not the maxed 5.0.
#[test]
#[allow(clippy::float_cmp)] // exact: maxima-derived whole values pin the current-defense read
fn probe_502_melee_spell_crit_below_max() {
    let (mut fix, caster, victim, _) = probe_502_scene(5025, 150);
    let spell = probe_519_weapon_spell();
    assert_eq!(
        fix.map
            .melee_spell_crit_chance(caster, victim, &spell, None),
        11.0,
        "below-max victim defense must lift melee-spell crit to 11 (JEF-502)"
    );
}

// PARITY-PROBE JEF-502 read split: the defense helper itself —
// PvP max, current, `NO_DEFENSE` zero, creature maxima.
#[test]
fn probe_502_defense_read_split() {
    let (mut fix, creature, player_victim, bystander) = probe_502_scene(5026, 150);
    let player_attacker = spawn_player(&mut fix, CASTER_GUID, 60, PX + 2.0, PY, PZ, 0.0);
    let normal_creature = spawn_creature(&mut fix, VIC_ENTRY, bystander, PX, PY, PZ, 0.0);
    let nodef_creature = spawn_creature(&mut fix, VIC_ENTRY, bystander, PX + 4.0, PY, PZ, 0.0);
    fix.map
        .creature_mut(nodef_creature)
        .expect("nodef victim")
        .info
        .static_flags1 = STATIC_FLAG_NO_DEFENSE;
    // PvP (attacker is a player) reads max.
    assert_eq!(
        fix.map.victim_defense_skill(player_victim, player_attacker),
        300,
        "PvP victim defense must read max (JEF-502)"
    );
    // Non-PvP reads current.
    assert_eq!(
        fix.map.victim_defense_skill(player_victim, creature),
        150,
        "non-PvP victim defense must read current (JEF-502)"
    );
    // `NO_DEFENSE` creatures read zero.
    assert_eq!(
        fix.map.victim_defense_skill(nodef_creature, creature),
        0,
        "NO_DEFENSE victim must defend at 0 (JEF-502)"
    );
    // Other creatures read the boss-aware level maxima.
    assert_eq!(
        fix.map.victim_defense_skill(normal_creature, creature),
        300,
        "creature victim must defend at level maxima (JEF-502)"
    );
}

/// JEF-520 scene: creature attacker holding a +5 `MOD_HIT_CHANCE`
/// aura from an axe-restricted source, with an optional virtual
/// main-hand item (display, class, subclass, invtype). The planted
/// bytes mirror `Creature::SetVirtualItem`
/// (`Creature.cpp:4007-4032`): class/sub/material/invtype packed in
/// the INFO word, display in the DISPLAY word.
fn probe_520_creature_scene(
    seed: u64,
    virt: Option<(u32, u32, u32, u32)>,
) -> (Fixture, ObjectGuid) {
    use mangos_spells::defines::aura as aura_type;
    let mut stores = stores_with_creature(60, 1, 0);
    install_sources(&mut stores, &[(71_520, 2, 1, 0, 0)]);
    let mut fix = test_map(seed, stores);
    let bystander = spawn_player(&mut fix, BYSTANDER, 60, PX, PY, PZ, 0.0);
    let caster = spawn_creature(&mut fix, CREATURE_ENTRY, bystander, PX + 2.0, PY, PZ, 0.0);
    install_holders(
        &mut fix.map,
        caster,
        &[(71_520, aura_type::MOD_HIT_CHANCE, 5, 0)],
    );
    if let Some((display, class, sub, inv)) = virt {
        fix.map
            .creature_mut(caster)
            .expect("caster")
            .unit
            .values()
            .set_u32(offsets::UNIT_VIRTUAL_ITEM_SLOT_DISPLAY, display);
        fix.map
            .creature_mut(caster)
            .expect("caster")
            .unit
            .values()
            .set_u32(
                offsets::UNIT_VIRTUAL_ITEM_INFO,
                class | (sub << 8) | (inv << 24),
            );
    }
    (fix, caster)
}

fn probe_520_axe_source() -> SpellEntry {
    SpellEntry {
        id: 71_520,
        equipped_item_class: 2,
        equipped_item_subclass_mask: 1,
        ..Default::default()
    }
}

// PARITY-PROBE JEF-520 (staged RED): creature virtual-item weapon
// fit (`Creature::GetWeaponBasedAuraModifier`,
// `StatSystem.cpp:949-968`, via `Item::IsFitToSpellRequirements`,
// `Item.cpp:939-967`). An axe-restricted MOD_HIT_CHANCE source
// fits a virtual axe in the swinging hand, so the white-swing
// bonus includes it. Pre-fix the creature arm always misses
// (Rust `equipped_weapon_item` is player-only).
// RED pre-fix: fits=false, bonus=0; want fits=true, bonus=5.
#[test]
fn probe_520_creature_virtual_axe_fits() {
    let (fix, caster) = probe_520_creature_scene(5200, Some((4242, 2, 0, 13)));
    let source = probe_520_axe_source();
    assert!(
        fix.map.equipped_weapon_fits(caster, &source, 15),
        "virtual axe must fit the axe-restricted source (JEF-520)"
    );
    assert_eq!(
        fix.map.white_swing_hit_chance(caster, false),
        5,
        "virtual-axe MOD_HIT_CHANCE must land in the swing bonus (JEF-520)"
    );
}

// PARITY-PROBE JEF-520 display gate: a restricted source on a
// creature with no virtual display stays out, matching the C++
// `!GetVirtualItemDisplayId(attType)` skip. Green before and
// after; guards the gate arm.
#[test]
fn probe_520_creature_virtual_display_zero_skips() {
    let (fix, caster) = probe_520_creature_scene(5201, Some((0, 2, 0, 13)));
    let source = probe_520_axe_source();
    assert!(
        !fix.map.equipped_weapon_fits(caster, &source, 15),
        "display-zero virtual item must not fit (JEF-520 gate)"
    );
    assert_eq!(
        fix.map.white_swing_hit_chance(caster, false),
        0,
        "display-zero MOD_HIT_CHANCE must stay out (JEF-520 gate)"
    );
}

// PARITY-PROBE JEF-520 subclass arm: a virtual sword does not fit
// the axe-restricted source. Green before and after; pins the
// predicate side of the mechanism.
#[test]
fn probe_520_creature_virtual_sub_mismatch_skips() {
    let (fix, caster) = probe_520_creature_scene(5202, Some((4242, 2, 1, 13)));
    let source = probe_520_axe_source();
    assert!(
        !fix.map.equipped_weapon_fits(caster, &source, 15),
        "virtual sword must not fit the axe-restricted source (JEF-520)"
    );
    assert_eq!(
        fix.map.white_swing_hit_chance(caster, false),
        0,
        "mismatched MOD_HIT_CHANCE must stay out (JEF-520)"
    );
}
