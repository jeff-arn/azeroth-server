//! Differential test: Lean coefficient golden vectors vs the real combines/procs.
//!
//! Lean pilot coefficient seam, vector slice (JEF-428). The Lean oracle
//! (`lean/AzerothSpec/CoeffGen.lean`, driven as `lake exe oracle
//! coeff`) emits one JSON object per line pinning a coefficient input to
//! the model's output; this test replays every `side = "map"` vector
//! through the real Rust code and diffs. (The `side = "spells"` vectors
//! replay in `mangos-spells/tests/coeff_lean_oracle.rs`.) The checked-in
//! copy lives at `lean/goldens/coeff.jsonl`.
//!
//! No production code is touched: this file (plus its one `#[cfg(test)]`
//! `mod` line) is the whole Rust side, and the oracle is driven
//! exe-over-pipes/JSON only (no `@[extern]` FFI anywhere on this
//! path). The test lives in-crate (not in `tests/`) because the
//! combines are `pub(crate)` with no public getters.
//!
//! Comparison rules, per golden `fn`:
//!
//! * Combines (`damage_done`, `damage_taken`, `melee_taken`,
//!   `heal_done`, `heal_taken`) and routes (`route_direct`,
//!   `route_snapshot_damage`, `route_snapshot_heal`, `route_tick`)
//!   compare the composed `out` against the real call with
//!   absolute error at most 2 `f32` ulps of the golden value
//!   (fail-closed: anything wider, or any `NaN`, fails; fixtures
//!   were screened for knife-edges, so every vector lands far
//!   inside).
//! * `apply_spell_mod` compares `out` the same way, plus the
//!   charge ledger: exactly the golden `drops` burn one charge
//!   each (with the `0 -> -1` exhausted marker), every other mod
//!   holder is untouched.
//! * `apply_spell_mod_subject` is the owner-resolution twin:
//!   the subject kind (pet/totem/summon/...) reads the owner's
//!   holders through `spell_mod_owner`, drops land on the owner,
//!   and non-resolving subjects pin `out` at base.
//! * Proc families (`proc_ladder`, `proc_wrath`, `proc_omen`,
//!   `proc_modded`) compare the observed 3-way verdict exactly:
//!   `ok` = the positive instant trigger lands on the owner and
//!   puts the trigger spell on cooldown; `rollFailed` = no
//!   trigger and the aura spell on cooldown; `failed` = neither.
//!   Every proc vector carries a cooldown-only spe row so the
//!   failure cooldown keeps `rollFailed` distinct from `failed`.
//!
//! Echo policy: echoes Rust exposes through `pub(crate)` reads or
//! calls (aura sums, multipliers, extrema, mod sums via direct
//! `apply_spell_mod` probes, tick counts, the route predicate)
//! are cross-checked before `out` compares. Intermediates behind
//! private helpers (`school_pct`, override/blessing/Healing-Way
//! terms, heal benefit) ride on `out`: they feed it in the
//! generator, so a wrong one shifts `out` and fails loudly.
//!
//! Fixture honesty: units, fields, holders, sources, and spe rows
//! are rebuilt from the golden inputs; the oracle never feeds the
//! test a precomputed Rust-side value. Proc seeds are swept for a
//! first draw inside the golden `[lo, hi]` interval (percent
//! units, margin `0.05` from the threshold); the map RNG is reset
//! to the winning seed right before the raise, so setup draws
//! cannot pollute the prediction, and a calibration pre-pass pins
//! the first-draw assumption on a fixed fixture before any vector
//! runs.
//!
//! Layout: `AZEROTH_GOLDENS` overrides the golden file (default:
//! `lean/goldens/coeff.jsonl` beside the workspace root, located via
//! `CARGO_MANIFEST_DIR`). A missing file skips unless
//! `AZEROTH_ORACLE_REQUIRED=1`, in which case absence fails.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::Arc;

use mangos_db::character_load::{CharacterLoad, CharacterRow};
use mangos_db::pet::{PET_TYPE_HUNTER, PET_TYPE_SUMMON};
use mangos_entities::aura::{AuraEffectState, AuraHolder};
use mangos_entities::creature::CreatureRates;
use mangos_entities::player::{MAX_MONEY_AMOUNT, MaterializeInputs, Player, RestRates};
use mangos_guid::ObjectGuid;
use mangos_protocol::update_field_table::offsets;
use mangos_spells::defines::{aura as aura_type, dmg_class, effect, proc_ex, proc_flag, spellmod};
use mangos_spells::entry::{
    CastTimeEntry, DurationEntry, ProcEventEntry, SpellEffectData, SpellEntry, spell_mod_apply,
};
use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons, RespawnTimes};

use crate::WorldRng;
use crate::map::{Map, MapConfig, TotemState};
use crate::pets::PetState;
use crate::procs::ProcRaiseCtx;
use crate::stores::WorldStores;

/// Expected map-side golden-vector count. Bump together with the generator.
const EXPECTED_VECTORS: usize = 244;

/// Fixture spell ids (all outside golden id space).
const TRIGGER_ID: u32 = 20001;
const PROC_MAGIC_ID: u32 = 30001;
const PROC_HEAL_ID: u32 = 30002;
const PROC_MAGIC_AURA_ID: u32 = 30003;
const PROC_MELEE_ID: u32 = 30004;
/// Creature entries per role (templates vary per vector).
const CREATURE_CASTER: u32 = 1001;
const CREATURE_VICTIM: u32 = 1002;
const CREATURE_OWNER: u32 = 1003;
const CREATURE_OTHER: u32 = 1004;

/// Player guids per role (creature summons take map-assigned guids).
const GUID_BYSTANDER: u32 = 7;
const GUID_CASTER: u32 = 8;
const GUID_VICTIM: u32 = 9;
const GUID_OWNER: u32 = 10;
const GUID_OTHER: u32 = 11;
const GUID_PET_OWNER: u32 = 12;
/// Well-formed but never added (absent-owner subject vectors).
const GUID_ABSENT_OWNER: u32 = 13;

/// `TARGET_UNIT` implicit target.
const TARGET_UNIT: u32 = 25;

/// Map clock for fixture holders (`apply_time_ms = 0` sorts before it).
const NOW_MS: u32 = 60_000;

/// Seed-sweep budget per proc vector (predictions are nanoseconds).
const SEED_BUDGET: u64 = 200_000;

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
            other => Err(format!("unexpected byte {other:?} at {}", self.pos)),
        }
    }

    fn parse_obj(&mut self) -> Result<BTreeMap<String, Json>, String> {
        self.pos += 1;
        let mut map = BTreeMap::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(map);
        }
        loop {
            self.skip_ws();
            let key = self.parse_str()?;
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err(format!("expected ':' at {}", self.pos));
            }
            self.pos += 1;
            let value = self.parse_value()?;
            map.insert(key, value);
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(map);
                }
                _ => return Err(format!("expected ',' or '}}' at {}", self.pos)),
            }
        }
    }

    fn parse_arr(&mut self) -> Result<Vec<Json>, String> {
        self.pos += 1;
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(items);
        }
        loop {
            items.push(self.parse_value()?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b']') => {
                    self.pos += 1;
                    return Ok(items);
                }
                _ => return Err(format!("expected ',' or ']' at {}", self.pos)),
            }
        }
    }

    fn parse_str(&mut self) -> Result<String, String> {
        self.pos += 1;
        let mut out = String::new();
        loop {
            match self.peek() {
                None => return Err("unterminated string".to_owned()),
                Some(b'"') => {
                    self.pos += 1;
                    return Ok(out);
                }
                Some(b'\\') => {
                    self.pos += 1;
                    match self.peek() {
                        Some(b'"') => out.push('"'),
                        Some(b'\\') => out.push('\\'),
                        Some(b'n') => out.push('\n'),
                        Some(b't') => out.push('\t'),
                        other => {
                            return Err(format!("bad escape {other:?} at {}", self.pos));
                        }
                    }
                    self.pos += 1;
                }
                Some(byte) => {
                    out.push(byte as char);
                    self.pos += 1;
                }
            }
        }
    }

    fn parse_bool(&mut self) -> Result<bool, String> {
        if self.bytes[self.pos..].starts_with(b"true") {
            self.pos += 4;
            Ok(true)
        } else if self.bytes[self.pos..].starts_with(b"false") {
            self.pos += 5;
            Ok(false)
        } else {
            Err(format!("bad bool at {}", self.pos))
        }
    }

    fn parse_num(&mut self) -> Result<i128, String> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.pos += 1;
        }
        if matches!(self.peek(), Some(b'.' | b'e' | b'E')) {
            return Err(format!("float rejected at {start}"));
        }
        std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|err| err.to_string())?
            .parse::<i128>()
            .map_err(|err| err.to_string())
    }
}

fn parse_line(line: &str) -> Json {
    let mut parser = Parser {
        bytes: line.as_bytes(),
        pos: 0,
    };
    let value = parser
        .parse_value()
        .unwrap_or_else(|err| panic!("bad JSON: {err}"));
    parser.skip_ws();
    assert_eq!(parser.pos, parser.bytes.len(), "trailing bytes");
    value
}

fn as_map<'a>(value: &'a Json, what: &str) -> &'a BTreeMap<String, Json> {
    match value {
        Json::Obj(map) => map,
        _ => panic!("expected object for {what}"),
    }
}

fn obj<'a>(map: &'a BTreeMap<String, Json>, key: &str) -> &'a BTreeMap<String, Json> {
    match map
        .get(key)
        .unwrap_or_else(|| panic!("missing key {key:?}"))
    {
        Json::Obj(inner) => inner,
        _ => panic!("expected object at {key:?}"),
    }
}

fn arr<'a>(map: &'a BTreeMap<String, Json>, key: &str) -> &'a Vec<Json> {
    match map
        .get(key)
        .unwrap_or_else(|| panic!("missing key {key:?}"))
    {
        Json::Arr(items) => items,
        _ => panic!("expected array at {key:?}"),
    }
}

fn get_int(map: &BTreeMap<String, Json>, key: &str) -> i128 {
    match map
        .get(key)
        .unwrap_or_else(|| panic!("missing key {key:?}"))
    {
        Json::Int(n) => *n,
        _ => panic!("expected int at {key:?}"),
    }
}

fn get_str<'a>(map: &'a BTreeMap<String, Json>, key: &str) -> &'a str {
    match map
        .get(key)
        .unwrap_or_else(|| panic!("missing key {key:?}"))
    {
        Json::Str(s) => s,
        _ => panic!("expected string at {key:?}"),
    }
}

fn get_bool(map: &BTreeMap<String, Json>, key: &str) -> bool {
    match map
        .get(key)
        .unwrap_or_else(|| panic!("missing key {key:?}"))
    {
        Json::Bool(b) => *b,
        _ => panic!("expected bool at {key:?}"),
    }
}

fn as_u32(value: i128, what: &str) -> u32 {
    u32::try_from(value).unwrap_or_else(|_| panic!("{what} out of u32 range: {value}"))
}

fn as_i32(value: i128, what: &str) -> i32 {
    i32::try_from(value).unwrap_or_else(|_| panic!("{what} out of i32 range: {value}"))
}

fn as_usize(value: i128, what: &str) -> usize {
    usize::try_from(value).unwrap_or_else(|_| panic!("{what} out of usize range: {value}"))
}

/// Exact `num/den` rational from a golden float/rat object.
fn parse_rat(value: &BTreeMap<String, Json>) -> (i128, i128) {
    let num = get_str(value, "num")
        .parse::<i128>()
        .expect("bad rat numerator");
    let den = get_str(value, "den")
        .parse::<i128>()
        .expect("bad rat denominator");
    assert_ne!(den, 0, "zero denominator");
    (num, den)
}

/// Golden float input: installed from exact bits (the decimal
/// label is documentation; `0.1`-shaped values are not exact).
fn parse_float(value: &BTreeMap<String, Json>, what: &str) -> f32 {
    let bits = as_u32(get_int(value, "bits"), &format!("{what} bits"));
    let float = f32::from_bits(bits);
    assert!(
        float.is_finite(),
        "{what}: non-finite fixture {float:?} (bits {bits})"
    );
    float
}

/// Assert `actual` is within 2 ulps of the golden rational (fail-closed).
#[allow(clippy::cast_precision_loss)] // golden rats are screened small
fn assert_close(actual: f32, expected: (i128, i128), what: &str) {
    assert!(
        actual.is_finite(),
        "{what}: Rust produced non-finite {actual:?}"
    );
    let (num, den) = expected;
    let approx = num as f64 / den as f64;
    assert!(
        approx.is_finite(),
        "{what}: golden out of f64 range ({num}/{den})"
    );
    let diff = (f64::from(actual) - approx).abs();
    let tol = if approx == 0.0 {
        f64::from(f32::MIN_POSITIVE) * 2.0
    } else {
        let ulp = 2.0f64.powi(approx.abs().log2().floor() as i32 - 23);
        ulp * 2.0 + 1e-12
    };
    assert!(
        diff <= tol,
        "{what}: Rust {actual:?} vs golden {num}/{den} (diff {diff:.3e}, tol {tol:.3e})"
    );
}

// Fixture builders (spawn/materialize mirror s9a).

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

#[allow(clippy::too_many_lines)] // one CharacterRow stand-in
fn test_load(guid: u32) -> CharacterLoad {
    CharacterLoad {
        row: CharacterRow {
            guid,
            account: 42,
            name: format!("Coe{guid}"),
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

/// Test-wide config: zero proc delay (gates, not the timer) and the
/// distinctive rank table the goldens assume
/// (`fxSpellDamageRates`: 1, 3/2, 5/2, 7/2, 9/2).
fn test_config() -> MapConfig {
    MapConfig {
        proc_delay_ms: 0,
        creature_rates: CreatureRates {
            spell_damage: [1.0, 1.5, 2.5, 3.5, 4.5],
            ..Default::default()
        },
        ..MapConfig::default()
    }
}

/// One golden spell effect (`SpellFx`).
fn parse_effect(map: &BTreeMap<String, Json>, what: &str) -> SpellEffectData {
    SpellEffectData {
        effect: as_u32(get_int(map, "effect"), &format!("{what} effect")),
        bonus_coefficient: parse_float(obj(map, "bonus"), &format!("{what} bonus")),
        implicit_target_a: as_u32(get_int(map, "ta"), &format!("{what} ta")),
        implicit_target_b: as_u32(get_int(map, "tb"), &format!("{what} tb")),
        apply_aura_name: as_u32(get_int(map, "aura"), &format!("{what} aura")),
        amplitude: as_u32(get_int(map, "amp"), &format!("{what} amp")),
        dmg_multiplier: parse_float(obj(map, "dmg"), &format!("{what} dmg")),
        ..Default::default()
    }
}

/// One golden cast spell (`SpellFx` + sibling `equip`/`equip_mask`).
fn parse_spell(
    map: &BTreeMap<String, Json>,
    equip: i128,
    equip_mask: i128,
    what: &str,
) -> SpellEntry {
    let effects = arr(map, "effects");
    assert_eq!(effects.len(), 3, "{what}: effects");
    let eff = |i: usize| parse_effect(as_map(&effects[i], &format!("{what} eff{i}")), what);
    SpellEntry {
        id: as_u32(get_int(map, "id"), &format!("{what} id")),
        school: as_u32(get_int(map, "school"), &format!("{what} school")),
        attributes: as_u32(get_int(map, "attr"), &format!("{what} attr")),
        attributes_ex: as_u32(get_int(map, "ex"), &format!("{what} ex")),
        attributes_ex3: as_u32(get_int(map, "ex3"), &format!("{what} ex3")),
        attributes_ex4: as_u32(get_int(map, "ex4"), &format!("{what} ex4")),
        base_level: as_u32(get_int(map, "base"), &format!("{what} base")),
        spell_level: as_u32(get_int(map, "level"), &format!("{what} level")),
        proc_chance: as_u32(get_int(map, "proc"), &format!("{what} proc")),
        spell_icon_id: as_u32(get_int(map, "icon"), &format!("{what} icon")),
        spell_family_name: as_u32(get_int(map, "family"), &format!("{what} family")),
        spell_family_flags: as_u32(get_int(map, "flags"), &format!("{what} flags")) as u64,
        dmg_class: as_u32(get_int(map, "dmg"), &format!("{what} dmg")),
        custom: as_u32(get_int(map, "custom"), &format!("{what} custom")),
        casting_time_index: as_u32(get_int(map, "cast_idx"), &format!("{what} cast_idx")),
        duration_index: as_u32(get_int(map, "dur_idx"), &format!("{what} dur_idx")),
        equipped_item_class: i32::try_from(equip).expect("equip range"),
        equipped_item_subclass_mask: as_u32(equip_mask, &format!("{what} equip_mask")),
        effects: [eff(0), eff(1), eff(2)],
        ..Default::default()
    }
}

/// Install the golden cast/duration rows (when `some`) into the tables.
fn install_dbc_rows(stores: &mut WorldStores, spell_map: &BTreeMap<String, Json>, what: &str) {
    let cast_idx = as_u32(get_int(spell_map, "cast_idx"), &format!("{what} cast_idx"));
    let cast_row = obj(spell_map, "cast_row");
    if get_bool(cast_row, "some") {
        let row = obj(cast_row, "v");
        stores.spells.tables.cast_times.insert(
            cast_idx,
            CastTimeEntry {
                cast_time: as_i32(get_int(row, "cast"), &format!("{what} cast")),
                cast_time_per_level: as_i32(
                    get_int(row, "per_level"),
                    &format!("{what} per_level"),
                ),
                min_cast_time: as_i32(get_int(row, "min"), &format!("{what} min")),
            },
        );
    }
    let dur_idx = as_u32(get_int(spell_map, "dur_idx"), &format!("{what} dur_idx"));
    let dur = obj(spell_map, "dur");
    if get_bool(dur, "some") {
        stores.spells.tables.durations.insert(
            dur_idx,
            DurationEntry {
                duration: as_i32(get_int(dur, "v"), &format!("{what} dur")),
                duration_per_level: 0,
                max_duration: 0,
            },
        );
    }
}

/// Install one source-spell store row (the fields the scans read).
fn install_source(stores: &mut WorldStores, map: &BTreeMap<String, Json>, what: &str) {
    let items = arr(map, "items");
    let item_at = |i: usize| {
        items.get(i).map_or(0, |v| match v {
            Json::Int(n) => u64::from(as_u32(*n, &format!("{what} item{i}"))),
            _ => panic!("{what}: non-int item"),
        })
    };
    let mut effects = [SpellEffectData::default(); 3];
    for (i, eff) in effects.iter_mut().enumerate() {
        eff.item_type = item_at(i);
    }
    stores.spells.spells.insert(
        as_u32(get_int(map, "id"), &format!("{what} id")),
        SpellEntry {
            id: as_u32(get_int(map, "id"), &format!("{what} id")),
            spell_family_name: as_u32(get_int(map, "family"), &format!("{what} family")),
            attributes_ex3: as_u32(get_int(map, "ex3"), &format!("{what} ex3")),
            equipped_item_class: as_i32(get_int(map, "equip"), &format!("{what} equip")),
            equipped_item_subclass_mask: as_u32(get_int(map, "mask"), &format!("{what} mask")),
            spell_visual: as_u32(get_int(map, "visual"), &format!("{what} visual")),
            spell_family_flags: as_u32(get_int(map, "flags"), &format!("{what} flags")) as u64,
            effects,
            ..Default::default()
        },
    );
}

/// Push one golden holder onto a unit (golden order).
fn push_holder(
    map: &mut Map,
    owner: ObjectGuid,
    caster: ObjectGuid,
    holder_map: &BTreeMap<String, Json>,
    what: &str,
) {
    let spell_id = as_u32(get_int(holder_map, "spell"), &format!("{what} spell"));
    let mut holder = AuraHolder::new(spell_id, caster, 60, -1, true, false);
    let effs = arr(holder_map, "effs");
    assert!(effs.len() <= 3, "{what}: too many effs");
    for (i, eff_json) in effs.iter().enumerate() {
        let eff_map = as_map(eff_json, &format!("{what} eff{i}"));
        holder.effects[i] = Some(AuraEffectState {
            aura_type: as_u32(get_int(eff_map, "aura"), &format!("{what} aura")),
            amount: as_i32(get_int(eff_map, "amount"), &format!("{what} amount")),
            base_points: as_i32(get_int(eff_map, "amount"), &format!("{what} amount")),
            period_ms: 0,
            periodic_timer: 0,
            periodic_ticks: 0,
            misc_value: as_i32(get_int(eff_map, "misc"), &format!("{what} misc")),
            mod_charges: as_i32(get_int(eff_map, "charges"), &format!("{what} charges")),
        });
    }
    map.unit_base_mut(owner)
        .expect("holder owner base")
        .auras
        .push(holder);
}

/// Spawn one golden unit (player or creature) with its field words.
fn spawn_unit(
    map: &mut Map,
    infos: &mangos_world_data::player_info::PlayerInfos,
    unit_map: &BTreeMap<String, Json>,
    guid: u32,
    entry: u32,
    summoner: ObjectGuid,
    what: &str,
) -> ObjectGuid {
    let is_player = get_bool(unit_map, "player");
    let unit = if is_player {
        let player = materialize(guid, infos);
        let unit = player.unit.guid();
        map.add_player(player, &RespawnTimes::default(), 1_800_000_000, NOW_MS);
        unit
    } else {
        let pos = map.unit_position(summoner).expect("summoner positioned");
        map.summon_creature(entry, pos, summoner, 0, 0)
            .expect("summon unit")
    };
    let set = |map: &mut Map, index: u16, value: u32| {
        if is_player {
            map.players
                .get_mut(&unit)
                .expect("spawned player")
                .player
                .unit
                .values()
                .set_u32(index, value);
        } else {
            map.creatures
                .get_mut(&unit)
                .expect("spawned creature")
                .unit
                .values()
                .set_u32(index, value);
        }
    };
    set(
        map,
        offsets::UNIT_FIELD_BASEATTACKTIME,
        parse_float(obj(unit_map, "base_time"), &format!("{what} base_time")).to_bits(),
    );
    set(
        map,
        offsets::UNIT_FIELD_BASEATTACKTIME + 1,
        parse_float(obj(unit_map, "off_time"), &format!("{what} off_time")).to_bits(),
    );
    set(
        map,
        offsets::UNIT_FIELD_RANGEDATTACKTIME,
        parse_float(obj(unit_map, "ranged_time"), &format!("{what} ranged_time")).to_bits(),
    );
    let pct = parse_float(obj(unit_map, "pct"), &format!("{what} pct"));
    map.unit_base_mut(unit)
        .expect("spawned unit base")
        .mod_attack_speed_pct = [pct; 3];
    let health = as_u32(get_int(unit_map, "health"), &format!("{what} health"));
    set(map, offsets::UNIT_FIELD_HEALTH, health);
    set(map, offsets::UNIT_FIELD_MAXHEALTH, health);
    set(
        map,
        offsets::UNIT_FIELD_POWER5,
        as_u32(get_int(unit_map, "happy"), &format!("{what} happy")),
    );
    unit
}

/// Install the golden holders on a unit (`self` = own caster).
fn install_holders(
    map: &mut Map,
    unit: ObjectGuid,
    other: ObjectGuid,
    unit_map: &BTreeMap<String, Json>,
    what: &str,
) {
    for (i, holder_json) in arr(unit_map, "auras").iter().enumerate() {
        let holder_map = as_map(holder_json, &format!("{what} holder{i}"));
        let caster = if get_bool(holder_map, "self") {
            unit
        } else {
            other
        };
        push_holder(map, unit, caster, holder_map, &format!("{what} holder{i}"));
    }
}

/// One role template (rank/ctype from the golden unit).
fn role_template(entry: u32, unit_map: &BTreeMap<String, Json>, what: &str) -> CreatureInfo {
    CreatureInfo {
        entry,
        display_id: [100, 0, 0, 0],
        display_probability: [100, 0, 0, 0],
        display_total_probability: 100,
        level_min: 60,
        level_max: 60,
        creature_type: as_u32(get_int(unit_map, "ctype"), &format!("{what} ctype")),
        rank: as_u32(get_int(unit_map, "rank"), &format!("{what} rank")),
        ..Default::default()
    }
}

/// Creature template install for one vector (per-role rank/ctype).
fn install_creature_templates(
    stores: &mut WorldStores,
    roles: &[(u32, &BTreeMap<String, Json>, &str)],
) {
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(
        roles
            .iter()
            .map(|(entry, unit_map, what)| role_template(*entry, unit_map, what))
            .collect(),
    );
    stores.display_addons =
        DisplayInfoAddons::from_creature_addons_for_tests(vec![CreatureDisplayInfoAddon {
            display_id: 100,
            ..Default::default()
        }]);
}

/// A built combine/route scene.
struct CombineScene {
    map: Map,
    caster: ObjectGuid,
    victim: ObjectGuid,
    spell: SpellEntry,
}

/// Spawn a bare bystander player (summon anchor only; never read).
fn spawn_bystander(
    map: &mut Map,
    infos: &mangos_world_data::player_info::PlayerInfos,
) -> ObjectGuid {
    let player = materialize(GUID_BYSTANDER, infos);
    let guid = player.unit.guid();
    map.add_player(player, &RespawnTimes::default(), 1_800_000_000, NOW_MS);
    guid
}

/// Build stores + map + units + holders + pets/totems for one combine.
#[allow(clippy::too_many_lines)] // one scene builder per vector
fn build_combine(
    input: &BTreeMap<String, Json>,
    infos: &mangos_world_data::player_info::PlayerInfos,
    id: u32,
    what: &str,
) -> CombineScene {
    let spell_map = obj(input, "spell");
    let spell = parse_spell(
        spell_map,
        get_int(input, "equip"),
        get_int(input, "equip_mask"),
        &format!("{what} spell"),
    );
    let caster_map = obj(input, "caster");
    let victim_map = obj(input, "victim");
    let owner_map = obj(input, "owner");
    let owner_some = get_bool(owner_map, "some");
    let mut stores = WorldStores::empty();
    install_dbc_rows(&mut stores, spell_map, &format!("{what} spell"));
    for (i, source_json) in arr(input, "sources").iter().enumerate() {
        install_source(
            &mut stores,
            as_map(source_json, &format!("{what} src{i}")),
            &format!("{what} src{i}"),
        );
    }
    let mut roles = vec![
        (CREATURE_CASTER, caster_map, "caster"),
        (CREATURE_VICTIM, victim_map, "victim"),
    ];
    if owner_some {
        roles.push((CREATURE_OWNER, obj(owner_map, "v"), "owner"));
    }
    install_creature_templates(&mut stores, &roles);
    let mut map = Map::new(
        0,
        0,
        test_config(),
        Arc::new(stores),
        WorldRng::from_seed(u64::from(id) + 1),
    );
    let bystander = spawn_bystander(&mut map, infos);
    let caster = spawn_unit(
        &mut map,
        infos,
        caster_map,
        GUID_CASTER,
        CREATURE_CASTER,
        bystander,
        &format!("{what} caster"),
    );
    let victim = spawn_unit(
        &mut map,
        infos,
        victim_map,
        GUID_VICTIM,
        CREATURE_VICTIM,
        bystander,
        &format!("{what} victim"),
    );
    let owner = if owner_some {
        Some(spawn_unit(
            &mut map,
            infos,
            obj(owner_map, "v"),
            GUID_OWNER,
            CREATURE_OWNER,
            bystander,
            &format!("{what} owner"),
        ))
    } else {
        None
    };
    install_holders(
        &mut map,
        caster,
        victim,
        caster_map,
        &format!("{what} caster"),
    );
    install_holders(
        &mut map,
        victim,
        caster,
        victim_map,
        &format!("{what} victim"),
    );
    if let Some(owner_guid) = owner {
        install_holders(
            &mut map,
            owner_guid,
            caster,
            obj(owner_map, "v"),
            &format!("{what} owner"),
        );
    }
    // Victim/owner pet flags are unobserved on the combine path
    // (only the caster's pet facts are read); fail closed if a
    // fixture ever sets them.
    assert!(
        !get_bool(victim_map, "hunter") && !get_bool(victim_map, "pet"),
        "{what}: victim pet flags need test support"
    );
    if owner_some {
        let owner_unit = obj(owner_map, "v");
        assert!(
            !get_bool(owner_unit, "hunter") && !get_bool(owner_unit, "pet"),
            "{what}: owner pet flags need test support"
        );
    }
    if get_bool(caster_map, "hunter") || get_bool(caster_map, "pet") {
        assert!(
            !get_bool(caster_map, "player"),
            "{what}: pet caster must be a creature"
        );
        let player = materialize(GUID_PET_OWNER, infos);
        let pet_owner = player.unit.guid();
        map.add_player(player, &RespawnTimes::default(), 1_800_000_000, NOW_MS);
        map.pets.insert(
            caster,
            PetState {
                owner: pet_owner,
                pet_number: 1,
                pet_type: if get_bool(caster_map, "hunter") {
                    PET_TYPE_HUNTER
                } else {
                    PET_TYPE_SUMMON
                },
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
    if get_bool(caster_map, "totem") {
        // Ownerless totems stay out of the map (equivalent to a
        // missing/dead owner: no delegation, the caster's own
        // holders apply).
        if let Some(owner_guid) = owner {
            assert_ne!(owner_guid, caster, "{what}: totem owns itself");
            map.totems.insert(
                caster,
                TotemState {
                    owner: owner_guid,
                    slot: None,
                    totem_spell_id: 0,
                    active: true,
                    duration_ms: None,
                    victim,
                },
            );
        }
    }
    let _ = map.drain_events();
    CombineScene {
        map,
        caster,
        victim,
        spell,
    }
}

/// The Done-side subject: totem casters delegate to a living
/// distinct owner (`totem_bonus_owner`, `damage.rs:751-756`).
fn done_subject(map: &Map, caster: ObjectGuid) -> ObjectGuid {
    if let Some(state) = map.totems.get(&caster) {
        let owner = state.owner;
        if owner != caster && map.unit_is_alive(owner) {
            return owner;
        }
    }
    caster
}

/// Assert two `f32` values agree within 2 ulps (probe-vs-probe).
fn assert_close_f32(actual: f32, expected: f32, what: &str) {
    assert!(
        actual.is_finite() && expected.is_finite(),
        "{what}: non-finite ({actual:?} vs {expected:?})"
    );
    let diff = (f64::from(actual) - f64::from(expected)).abs();
    let mag = f64::from(expected).abs();
    let tol = if mag == 0.0 {
        f64::from(f32::MIN_POSITIVE) * 2.0
    } else {
        let ulp = 2.0f64.powi(mag.log2().floor() as i32 - 23);
        ulp * 2.0 + 1e-12
    };
    assert!(
        diff <= tol,
        "{what}: {actual:?} vs {expected:?} (diff {diff:.3e}, tol {tol:.3e})"
    );
}

/// Cross-check one golden mod-sums echo: probe the real scan and
/// compare against the pure composition over the echo sums.
/// Creature subjects never scan (`apply_spell_mod` is
/// player-gated; the model gates the echo sums off via
/// `casterIsPlayer`): pin the gate by requiring base back
/// untouched.
#[allow(clippy::cast_precision_loss)] // echo sums are screened small
fn check_mod_sums(
    map: &mut Map,
    subject: ObjectGuid,
    spell: &SpellEntry,
    op: u32,
    sums: &BTreeMap<String, Json>,
    base: f32,
    what: &str,
) {
    if !map.players.contains_key(&subject) {
        let actual = map.apply_spell_mod(subject, spell, op, base, false, None);
        assert_close_f32(actual, base, &format!("{what}: player gate"));
        return;
    }
    let flat = as_i32(get_int(sums, "flat"), &format!("{what} flat")) as f32;
    let pct = as_i32(get_int(sums, "pct"), &format!("{what} pct")) as f32;
    let expected = spell_mod_apply(base, flat, pct);
    let actual = map.apply_spell_mod(subject, spell, op, base, false, None);
    assert_close_f32(actual, expected, what);
}

/// The op-24 scan base (`coeff1 * 100`) through the real entry
/// fns (template wins, else default; then the custom dispatch).
fn coeff1_base(spell: &SpellEntry, map: &Map, eff: usize, dot: bool, done_part: bool) -> f32 {
    let template = spell.effects[eff].bonus_coefficient;
    let coeff0 = if template >= 0.0 {
        template
    } else {
        spell.default_coefficient(&map.stores.spells.tables, dot)
    };
    spell.custom_coefficient(coeff0, done_part, 1, None) * 100.0
}

/// Cross-check one damage-Done echo (shared by `damage_done` and
/// the `route_direct` intermediate).
#[allow(clippy::too_many_lines)]
fn check_done_echo(
    scene: &mut CombineScene,
    input: &BTreeMap<String, Json>,
    echo: &BTreeMap<String, Json>,
    amount: f32,
    what: &str,
) {
    let school_mask = 1i32 << scene.spell.school;
    let ctype_mask = scene.map.creature_type_mask(scene.victim);
    let subject = done_subject(&scene.map, scene.caster);
    let benefit = scene
        .map
        .spell_base_damage_bonus_done(subject, school_mask, ctype_mask);
    assert_eq!(
        benefit,
        as_i32(get_int(echo, "benefit"), &format!("{what} benefit")),
        "{what}: benefit"
    );
    let versus = scene.map.total_aura_multiplier(
        subject,
        aura_type::MOD_DAMAGE_DONE_VERSUS,
        Some(ctype_mask),
    );
    assert_close(
        versus,
        parse_rat(obj(echo, "versus")),
        &format!("{what}: versus"),
    );
    let done_flat = scene.map.total_aura_modifier(
        subject,
        aura_type::MOD_DAMAGE_DONE_CREATURE,
        Some(ctype_mask),
    );
    assert_eq!(
        done_flat,
        as_i32(get_int(echo, "done_flat"), &format!("{what} done_flat")),
        "{what}: done_flat"
    );
    let rank = as_u32(get_int(echo, "rank"), &format!("{what} rank"));
    assert_close(
        scene.map.config.creature_rates.spell_damage_by_rank(rank),
        parse_rat(obj(echo, "rank_mod")),
        &format!("{what}: rank_mod"),
    );
    let applies = scene.map.creatures.contains_key(&subject)
        && !scene
            .map
            .pet_owner(subject)
            .is_some_and(|owner| scene.map.players.contains_key(&owner));
    assert_eq!(
        applies,
        get_bool(echo, "rank_applies"),
        "{what}: rank_applies"
    );
    let eff = as_usize(get_int(input, "eff"), &format!("{what} eff"));
    let dot = get_bool(input, "dot");
    // The op-24 probe base tracks the golden `bonusZero`
    // (`coeff1 == 0`); the tail probes use the golden amount
    // (every nonzero-mod fixture has a nonzero pre-mod base —
    // audited — so the pct-skip arm agrees).
    let bonus_base = coeff1_base(&scene.spell, &scene.map, eff, dot, true);
    let spell = scene.spell.clone();
    check_mod_sums(
        &mut scene.map,
        subject,
        &spell,
        spellmod::SPELL_BONUS_DAMAGE,
        obj(echo, "bonus_mods"),
        bonus_base,
        &format!("{what}: bonus_mods"),
    );
    check_mod_sums(
        &mut scene.map,
        subject,
        &spell,
        spellmod::DAMAGE,
        obj(echo, "damage_mods"),
        amount,
        &format!("{what}: damage_mods"),
    );
    check_mod_sums(
        &mut scene.map,
        subject,
        &spell,
        spellmod::DOT,
        obj(echo, "dot_mods"),
        amount,
        &format!("{what}: dot_mods"),
    );
    let ticks = scene.spell.aura_max_ticks(&scene.map.stores.spells.tables);
    assert_eq!(
        u32::from(ticks),
        as_u32(get_int(echo, "ticks"), &format!("{what} ticks")),
        "{what}: ticks"
    );
}

fn check_damage_done(
    input: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
    infos: &mangos_world_data::player_info::PlayerInfos,
    id: u32,
    what: &str,
) {
    let mut scene = build_combine(input, infos, id, what);
    let eff = as_usize(get_int(input, "eff"), &format!("{what} eff"));
    let amount = parse_float(obj(input, "amount"), &format!("{what} amount"));
    let dot = get_bool(input, "dot");
    let stack = as_u32(get_int(input, "stack"), &format!("{what} stack"));
    let echo = obj(lean, "echo");
    check_done_echo(&mut scene, input, echo, amount, what);
    let spell = scene.spell.clone();
    let out = scene.map.spell_damage_bonus_done(
        scene.caster,
        scene.victim,
        &spell,
        eff,
        amount,
        dot,
        stack,
        None,
    );
    assert_close(out, parse_rat(obj(lean, "out")), &format!("{what}: out"));
}

fn check_damage_taken(
    input: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
    infos: &mangos_world_data::player_info::PlayerInfos,
    id: u32,
    what: &str,
) {
    let mut scene = build_combine(input, infos, id, what);
    let eff = as_usize(get_int(input, "eff"), &format!("{what} eff"));
    let amount = parse_float(obj(input, "amount"), &format!("{what} amount"));
    let dot = get_bool(input, "dot");
    let stack = as_u32(get_int(input, "stack"), &format!("{what} stack"));
    let echo = obj(lean, "echo");
    let school_mask = 1i32 << scene.spell.school;
    let flat =
        scene
            .map
            .total_aura_modifier(scene.victim, aura_type::MOD_DAMAGE_TAKEN, Some(school_mask));
    assert_eq!(
        flat,
        as_i32(get_int(echo, "flat"), &format!("{what} flat")),
        "{what}: flat"
    );
    let mult = scene.map.total_aura_multiplier(
        scene.victim,
        aura_type::MOD_DAMAGE_PERCENT_TAKEN,
        Some(school_mask),
    );
    assert_close(mult, parse_rat(obj(echo, "mult")), &format!("{what}: mult"));
    let bonus_base = coeff1_base(&scene.spell, &scene.map, eff, dot, false);
    let spell = scene.spell.clone();
    check_mod_sums(
        &mut scene.map,
        scene.victim,
        &spell,
        spellmod::SPELL_BONUS_DAMAGE,
        obj(echo, "bonus_mods"),
        bonus_base,
        &format!("{what}: bonus_mods"),
    );
    let out =
        scene
            .map
            .spell_damage_bonus_taken(scene.victim, &spell, eff, amount, dot, stack, None);
    assert_close(out, parse_rat(obj(lean, "out")), &format!("{what}: out"));
}

fn check_melee_taken(
    input: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
    infos: &mangos_world_data::player_info::PlayerInfos,
    id: u32,
    what: &str,
) {
    let mut scene = build_combine(input, infos, id, what);
    let eff = as_usize(get_int(input, "eff"), &format!("{what} eff"));
    let amount = parse_float(obj(input, "amount"), &format!("{what} amount"));
    let dot = get_bool(input, "dot");
    let stack = as_u32(get_int(input, "stack"), &format!("{what} stack"));
    let echo = obj(lean, "echo");
    let school_mask = 1i32 << scene.spell.school;
    let mflat =
        scene
            .map
            .total_aura_modifier(scene.victim, aura_type::MOD_MELEE_DAMAGE_TAKEN, None);
    assert_eq!(
        mflat,
        as_i32(get_int(echo, "mflat"), &format!("{what} mflat")),
        "{what}: mflat"
    );
    let school_flat =
        scene
            .map
            .total_aura_modifier(scene.victim, aura_type::MOD_DAMAGE_TAKEN, Some(school_mask));
    assert_eq!(
        school_flat,
        as_i32(get_int(echo, "school_flat"), &format!("{what} school_flat")),
        "{what}: school_flat"
    );
    let spell = scene.spell.clone();
    let out =
        scene
            .map
            .melee_damage_bonus_taken(scene.victim, &spell, eff, amount, dot, stack, None);
    assert_close(out, parse_rat(obj(lean, "out")), &format!("{what}: out"));
}

fn check_heal_done(
    input: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
    infos: &mangos_world_data::player_info::PlayerInfos,
    id: u32,
    what: &str,
) {
    let mut scene = build_combine(input, infos, id, what);
    let eff = as_usize(get_int(input, "eff"), &format!("{what} eff"));
    let amount = parse_float(obj(input, "amount"), &format!("{what} amount"));
    let dot = get_bool(input, "dot");
    let stack = as_u32(get_int(input, "stack"), &format!("{what} stack"));
    let echo = obj(lean, "echo");
    let subject = done_subject(&scene.map, scene.caster);
    let pct = scene
        .map
        .total_aura_multiplier(subject, aura_type::MOD_HEALING_DONE_PERCENT, None);
    assert_close(pct, parse_rat(obj(echo, "pct")), &format!("{what}: pct"));
    let bonus_base = coeff1_base(&scene.spell, &scene.map, eff, dot, true);
    let spell = scene.spell.clone();
    check_mod_sums(
        &mut scene.map,
        subject,
        &spell,
        spellmod::SPELL_BONUS_DAMAGE,
        obj(echo, "bonus_mods"),
        bonus_base,
        &format!("{what}: bonus_mods"),
    );
    check_mod_sums(
        &mut scene.map,
        subject,
        &spell,
        spellmod::DAMAGE,
        obj(echo, "damage_mods"),
        amount,
        &format!("{what}: damage_mods"),
    );
    check_mod_sums(
        &mut scene.map,
        subject,
        &spell,
        spellmod::DOT,
        obj(echo, "dot_mods"),
        amount,
        &format!("{what}: dot_mods"),
    );
    let ticks = scene.spell.aura_max_ticks(&scene.map.stores.spells.tables);
    assert_eq!(
        u32::from(ticks),
        as_u32(get_int(echo, "ticks"), &format!("{what} ticks")),
        "{what}: ticks"
    );
    let out =
        scene
            .map
            .spell_healing_bonus_done(scene.caster, &spell, eff, amount, dot, stack, None);
    assert_close(out, parse_rat(obj(lean, "out")), &format!("{what}: out"));
}

fn check_heal_taken(
    input: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
    infos: &mangos_world_data::player_info::PlayerInfos,
    id: u32,
    what: &str,
) {
    let mut scene = build_combine(input, infos, id, what);
    let eff = as_usize(get_int(input, "eff"), &format!("{what} eff"));
    let amount = parse_float(obj(input, "amount"), &format!("{what} amount"));
    let dot = get_bool(input, "dot");
    let stack = as_u32(get_int(input, "stack"), &format!("{what} stack"));
    let echo = obj(lean, "echo");
    let min = scene
        .map
        .max_aura_modifier(scene.victim, aura_type::MOD_HEALING_PCT, false);
    assert_eq!(
        min,
        as_i32(get_int(echo, "min"), &format!("{what} min")),
        "{what}: min"
    );
    let max = scene
        .map
        .max_aura_modifier(scene.victim, aura_type::MOD_HEALING_PCT, true);
    assert_eq!(
        max,
        as_i32(get_int(echo, "max"), &format!("{what} max")),
        "{what}: max"
    );
    let school_mask = 1i32 << scene.spell.school;
    let flat =
        scene
            .map
            .total_aura_modifier(scene.victim, aura_type::MOD_HEALING, Some(school_mask));
    assert_eq!(
        flat,
        as_i32(get_int(echo, "flat"), &format!("{what} flat")),
        "{what}: flat"
    );
    let bonus_base = coeff1_base(&scene.spell, &scene.map, eff, dot, false);
    let spell = scene.spell.clone();
    check_mod_sums(
        &mut scene.map,
        scene.victim,
        &spell,
        spellmod::SPELL_BONUS_DAMAGE,
        obj(echo, "bonus_mods"),
        bonus_base,
        &format!("{what}: bonus_mods"),
    );
    let out =
        scene
            .map
            .spell_healing_bonus_taken(scene.victim, &spell, eff, amount, dot, stack, None);
    assert_close(out, parse_rat(obj(lean, "out")), &format!("{what}: out"));
}

fn check_route_direct(
    input: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
    infos: &mangos_world_data::player_info::PlayerInfos,
    id: u32,
    what: &str,
) {
    let mut scene = build_combine(input, infos, id, what);
    let eff = as_usize(get_int(input, "eff"), &format!("{what} eff"));
    let amount = parse_float(obj(input, "amount"), &format!("{what} amount"));
    let echo = obj(lean, "echo");
    // The route forces `dot = false`, `stack = 1` on both arms.
    check_done_echo(&mut scene, input, obj(echo, "done_echo"), amount, what);
    let spell = scene.spell.clone();
    let done = scene.map.spell_damage_bonus_done(
        scene.caster,
        scene.victim,
        &spell,
        eff,
        amount,
        false,
        1,
        None,
    );
    assert_close(done, parse_rat(obj(echo, "done")), &format!("{what}: done"));
    let school_mask = 1i32 << scene.spell.school;
    let taken_flat =
        scene
            .map
            .total_aura_modifier(scene.victim, aura_type::MOD_DAMAGE_TAKEN, Some(school_mask));
    assert_eq!(
        taken_flat,
        as_i32(get_int(echo, "taken_flat"), &format!("{what} taken_flat")),
        "{what}: taken_flat"
    );
    let taken_mult = scene.map.total_aura_multiplier(
        scene.victim,
        aura_type::MOD_DAMAGE_PERCENT_TAKEN,
        Some(school_mask),
    );
    assert_close(
        taken_mult,
        parse_rat(obj(echo, "taken_mult")),
        &format!("{what}: taken_mult"),
    );
    let out = scene
        .map
        .spell_damage_bonus_taken(scene.victim, &spell, eff, done, false, 1, None);
    assert_close(out, parse_rat(obj(lean, "out")), &format!("{what}: out"));
}

fn check_route_snapshot_damage(
    input: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
    infos: &mangos_world_data::player_info::PlayerInfos,
    id: u32,
    what: &str,
) {
    let mut scene = build_combine(input, infos, id, what);
    let eff = as_usize(get_int(input, "eff"), &format!("{what} eff"));
    let amount = parse_float(obj(input, "amount"), &format!("{what} amount"));
    let echo = obj(lean, "echo");
    // The snapshot route forces `dot = true`, `stack = 1`.
    let spell = scene.spell.clone();
    let out = scene.map.spell_damage_bonus_done(
        scene.caster,
        scene.victim,
        &spell,
        eff,
        amount,
        true,
        1,
        None,
    );
    assert_close(out, parse_rat(obj(lean, "out")), &format!("{what}: out"));
    assert_close(out, parse_rat(obj(echo, "done")), &format!("{what}: done"));
    let ticks = scene.spell.aura_max_ticks(&scene.map.stores.spells.tables);
    assert_eq!(
        u32::from(ticks),
        as_u32(get_int(echo, "ticks"), &format!("{what} ticks")),
        "{what}: ticks"
    );
}

fn check_route_snapshot_heal(
    input: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
    infos: &mangos_world_data::player_info::PlayerInfos,
    id: u32,
    what: &str,
) {
    let mut scene = build_combine(input, infos, id, what);
    let eff = as_usize(get_int(input, "eff"), &format!("{what} eff"));
    let amount = parse_float(obj(input, "amount"), &format!("{what} amount"));
    let echo = obj(lean, "echo");
    let spell = scene.spell.clone();
    let out = scene
        .map
        .spell_healing_bonus_done(scene.caster, &spell, eff, amount, true, 1, None);
    assert_close(out, parse_rat(obj(lean, "out")), &format!("{what}: out"));
    assert_close(out, parse_rat(obj(echo, "done")), &format!("{what}: done"));
    let ticks = scene.spell.aura_max_ticks(&scene.map.stores.spells.tables);
    assert_eq!(
        u32::from(ticks),
        as_u32(get_int(echo, "ticks"), &format!("{what} ticks")),
        "{what}: ticks"
    );
}

fn check_route_tick(
    input: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
    infos: &mangos_world_data::player_info::PlayerInfos,
    id: u32,
    what: &str,
) {
    let mut scene = build_combine(input, infos, id, what);
    let eff = as_usize(get_int(input, "eff"), &format!("{what} eff"));
    let amount = parse_float(obj(input, "amount"), &format!("{what} amount"));
    let echo = obj(lean, "echo");
    // The tick route selects the arm from the damage class and
    // forces `dot = true`, `stack = 1`.
    let melee =
        scene.spell.dmg_class == dmg_class::MELEE || scene.spell.dmg_class == dmg_class::RANGED;
    assert_eq!(melee, get_bool(echo, "melee"), "{what}: melee");
    let school_mask = 1i32 << scene.spell.school;
    let mflat =
        scene
            .map
            .total_aura_modifier(scene.victim, aura_type::MOD_MELEE_DAMAGE_TAKEN, None);
    assert_eq!(
        mflat,
        as_i32(get_int(echo, "mflat"), &format!("{what} mflat")),
        "{what}: mflat"
    );
    let school_flat =
        scene
            .map
            .total_aura_modifier(scene.victim, aura_type::MOD_DAMAGE_TAKEN, Some(school_mask));
    assert_eq!(
        school_flat,
        as_i32(get_int(echo, "school_flat"), &format!("{what} school_flat")),
        "{what}: school_flat"
    );
    let taken_flat =
        scene
            .map
            .total_aura_modifier(scene.victim, aura_type::MOD_DAMAGE_TAKEN, Some(school_mask));
    assert_eq!(
        taken_flat,
        as_i32(get_int(echo, "taken_flat"), &format!("{what} taken_flat")),
        "{what}: taken_flat"
    );
    let spell = scene.spell.clone();
    let out = if melee {
        scene
            .map
            .melee_damage_bonus_taken(scene.victim, &spell, eff, amount, true, 1, None)
    } else {
        scene
            .map
            .spell_damage_bonus_taken(scene.victim, &spell, eff, amount, true, 1, None)
    };
    assert_close(out, parse_rat(obj(lean, "out")), &format!("{what}: out"));
}

#[allow(clippy::cast_precision_loss)] // echo sums are screened small
#[allow(clippy::too_many_lines)] // one mod vector per call shape
fn check_apply_spell_mod(
    input: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
    infos: &mangos_world_data::player_info::PlayerInfos,
    id: u32,
    what: &str,
) {
    let spell_map = obj(input, "spell");
    let spell = parse_spell(spell_map, -1, 0, &format!("{what} spell"));
    let op = as_u32(get_int(input, "op"), &format!("{what} op"));
    let base = parse_float(obj(input, "base"), &format!("{what} base"));
    let drop = get_bool(input, "drop");
    let applied_map = obj(input, "applied");
    let mut stores = WorldStores::empty();
    install_dbc_rows(&mut stores, spell_map, &format!("{what} spell"));
    for (i, source_json) in arr(input, "sources").iter().enumerate() {
        install_source(
            &mut stores,
            as_map(source_json, &format!("{what} src{i}")),
            &format!("{what} src{i}"),
        );
    }
    // Creature subjects summon from a default template (rank and
    // type are unobserved on this path).
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(vec![CreatureInfo {
        entry: CREATURE_CASTER,
        display_id: [100, 0, 0, 0],
        display_probability: [100, 0, 0, 0],
        display_total_probability: 100,
        level_min: 60,
        level_max: 60,
        creature_type: 7,
        rank: 0,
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
        test_config(),
        Arc::new(stores),
        WorldRng::from_seed(u64::from(id) + 1),
    );
    let bystander = spawn_bystander(&mut map, infos);
    let subject = if get_bool(input, "player") {
        let player = materialize(GUID_CASTER, infos);
        let guid = player.unit.guid();
        map.add_player(player, &RespawnTimes::default(), 1_800_000_000, NOW_MS);
        guid
    } else {
        let pos = map.unit_position(bystander).expect("positioned");
        map.summon_creature(CREATURE_CASTER, pos, bystander, 0, 0)
            .expect("summon subject")
    };
    for (i, holder_json) in arr(input, "auras").iter().enumerate() {
        push_holder(
            &mut map,
            subject,
            subject,
            as_map(holder_json, &format!("{what} holder{i}")),
            &format!("{what} holder{i}"),
        );
    }
    let _ = map.drain_events();
    // Snapshot every mod charge before the call.
    let before: Vec<(u32, u8, i32)> = map
        .aura_holders(subject)
        .iter()
        .flat_map(|holder| {
            holder.effects.iter().enumerate().filter_map(|(i, eff)| {
                eff.filter(|state| {
                    state.aura_type == aura_type::ADD_FLAT_MODIFIER
                        || state.aura_type == aura_type::ADD_PCT_MODIFIER
                })
                .map(|state| {
                    (
                        holder.spell_id,
                        u8::try_from(i).expect("eff idx"),
                        state.mod_charges,
                    )
                })
            })
        })
        .collect();
    let echo = obj(lean, "echo");
    let sums = obj(echo, "sums");
    let flat = as_i32(get_int(sums, "flat"), &format!("{what} flat")) as f32;
    let pct = as_i32(get_int(sums, "pct"), &format!("{what} pct")) as f32;
    let expected = spell_mod_apply(base, flat, pct);
    let mut ledger: Vec<(u32, u8)> = if get_bool(applied_map, "some") {
        arr(applied_map, "v")
            .iter()
            .map(|entry| {
                let entry_map = as_map(entry, &format!("{what} applied"));
                (
                    as_u32(get_int(entry_map, "spell"), &format!("{what} spell")),
                    as_u32(get_int(entry_map, "eff"), &format!("{what} eff")) as u8,
                )
            })
            .collect()
    } else {
        Vec::new()
    };
    let has_ledger = get_bool(applied_map, "some");
    let out = if has_ledger {
        map.apply_spell_mod(subject, &spell, op, base, drop, Some(&mut ledger))
    } else {
        map.apply_spell_mod(subject, &spell, op, base, drop, None)
    };
    // Creature subjects never scan (player gate), and ex3
    // spells never scan (`IGNORE_CASTER_MODIFIERS`): the echo
    // sums are unscanned inputs, pinned only via `out` (which
    // must equal base — if a gate vanished, `out` would move).
    if get_bool(input, "player") && spell.attributes_ex3 & 0x2000_0000 == 0 {
        assert_close_f32(out, expected, &format!("{what}: sums"));
    }
    assert_close(out, parse_rat(obj(lean, "out")), &format!("{what}: out"));
    // Exactly the golden drops burn one charge each.
    let drops = arr(echo, "drops");
    let after: Vec<(u32, u8, i32)> = map
        .aura_holders(subject)
        .iter()
        .flat_map(|holder| {
            holder.effects.iter().enumerate().filter_map(|(i, eff)| {
                eff.filter(|state| {
                    state.aura_type == aura_type::ADD_FLAT_MODIFIER
                        || state.aura_type == aura_type::ADD_PCT_MODIFIER
                })
                .map(|state| {
                    (
                        holder.spell_id,
                        u8::try_from(i).expect("eff idx"),
                        state.mod_charges,
                    )
                })
            })
        })
        .collect();
    assert_eq!(before.len(), after.len(), "{what}: holder count");
    let mut dropped: Vec<(u32, u8)> = Vec::new();
    for ((spell_id, eff_idx, old), (_, _, new)) in before.iter().zip(after.iter()) {
        if old == new {
            continue;
        }
        let want = if *old == 1 { -1 } else { old - 1 };
        assert_eq!(*new, want, "{what}: drop ({spell_id}, {eff_idx})");
        dropped.push((*spell_id, *eff_idx));
    }
    let mut golden_drops: Vec<(u32, u8)> = drops
        .iter()
        .map(|entry| {
            let entry_map = as_map(entry, &format!("{what} drop"));
            (
                as_u32(get_int(entry_map, "spell"), &format!("{what} spell")),
                as_u32(get_int(entry_map, "eff"), &format!("{what} eff")) as u8,
            )
        })
        .collect();
    dropped.sort_unstable();
    golden_drops.sort_unstable();
    assert_eq!(dropped, golden_drops, "{what}: drops");
}

#[allow(clippy::cast_precision_loss)] // echo sums are screened small
#[allow(clippy::too_many_lines)] // one subject vector per call shape
fn check_apply_spell_mod_subject(
    input: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
    infos: &mangos_world_data::player_info::PlayerInfos,
    id: u32,
    what: &str,
) {
    let spell_map = obj(input, "spell");
    let spell = parse_spell(spell_map, -1, 0, &format!("{what} spell"));
    let op = as_u32(get_int(input, "op"), &format!("{what} op"));
    let base = parse_float(obj(input, "base"), &format!("{what} base"));
    let drop = get_bool(input, "drop");
    let applied_map = obj(input, "applied");
    let kind = get_str(input, "subject").to_owned();
    let owner_present = get_bool(input, "owner_present");
    let mut stores = WorldStores::empty();
    install_dbc_rows(&mut stores, spell_map, &format!("{what} spell"));
    for (i, source_json) in arr(input, "sources").iter().enumerate() {
        install_source(
            &mut stores,
            as_map(source_json, &format!("{what} src{i}")),
            &format!("{what} src{i}"),
        );
    }
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(vec![CreatureInfo {
        entry: CREATURE_CASTER,
        display_id: [100, 0, 0, 0],
        display_probability: [100, 0, 0, 0],
        display_total_probability: 100,
        level_min: 60,
        level_max: 60,
        creature_type: 7,
        rank: 0,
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
        test_config(),
        Arc::new(stores),
        WorldRng::from_seed(u64::from(id) + 1),
    );
    let bystander = spawn_bystander(&mut map, infos);
    let owner_guid = if owner_present {
        let player = materialize(GUID_OWNER, infos);
        let guid = player.unit.guid();
        map.add_player(player, &RespawnTimes::default(), 1_800_000_000, NOW_MS);
        guid
    } else {
        materialize(GUID_ABSENT_OWNER, infos).unit.guid()
    };
    let pos = map.unit_position(bystander).expect("positioned");
    let subject = match kind.as_str() {
        "player" => owner_guid,
        "pet" => {
            let pet = map
                .summon_creature(CREATURE_CASTER, pos, bystander, 0, 0)
                .expect("summon subject");
            map.pets.insert(
                pet,
                PetState {
                    owner: owner_guid,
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
            pet
        }
        "totem" => {
            let totem = map
                .summon_creature(CREATURE_CASTER, pos, bystander, 0, 0)
                .expect("summon subject");
            map.totems.insert(
                totem,
                TotemState {
                    owner: owner_guid,
                    slot: None,
                    totem_spell_id: 0,
                    active: true,
                    duration_ms: None,
                    victim: ObjectGuid::EMPTY,
                },
            );
            totem
        }
        "summon" => map
            .summon_creature(CREATURE_CASTER, pos, owner_guid, 0, 0)
            .expect("summon subject"),
        "creature" => map
            .summon_creature(CREATURE_CASTER, pos, bystander, 0, 0)
            .expect("summon subject"),
        unknown => panic!("{what}: unknown subject {unknown:?}"),
    };
    // Owner holders install on the owner unit when present; an
    // absent owner's holders exist only as unscanned echo inputs
    // (pinned via `out`, which must equal base).
    if owner_present {
        for (i, holder_json) in arr(input, "owner_auras").iter().enumerate() {
            push_holder(
                &mut map,
                owner_guid,
                owner_guid,
                as_map(holder_json, &format!("{what} holder{i}")),
                &format!("{what} holder{i}"),
            );
        }
    }
    let _ = map.drain_events();
    // Drops land on the holder unit (the owner when present).
    let holder_unit = if owner_present { owner_guid } else { subject };
    let before: Vec<(u32, u8, i32)> = map
        .aura_holders(holder_unit)
        .iter()
        .flat_map(|holder| {
            holder.effects.iter().enumerate().filter_map(|(i, eff)| {
                eff.filter(|state| {
                    state.aura_type == aura_type::ADD_FLAT_MODIFIER
                        || state.aura_type == aura_type::ADD_PCT_MODIFIER
                })
                .map(|state| {
                    (
                        holder.spell_id,
                        u8::try_from(i).expect("eff idx"),
                        state.mod_charges,
                    )
                })
            })
        })
        .collect();
    let echo = obj(lean, "echo");
    let sums = obj(echo, "sums");
    let flat = as_i32(get_int(sums, "flat"), &format!("{what} flat")) as f32;
    let pct = as_i32(get_int(sums, "pct"), &format!("{what} pct")) as f32;
    let expected = spell_mod_apply(base, flat, pct);
    let mut ledger: Vec<(u32, u8)> = if get_bool(applied_map, "some") {
        arr(applied_map, "v")
            .iter()
            .map(|entry| {
                let entry_map = as_map(entry, &format!("{what} applied"));
                (
                    as_u32(get_int(entry_map, "spell"), &format!("{what} spell")),
                    as_u32(get_int(entry_map, "eff"), &format!("{what} eff")) as u8,
                )
            })
            .collect()
    } else {
        Vec::new()
    };
    let has_ledger = get_bool(applied_map, "some");
    let out = if has_ledger {
        map.apply_spell_mod(subject, &spell, op, base, drop, Some(&mut ledger))
    } else {
        map.apply_spell_mod(subject, &spell, op, base, drop, None)
    };
    // Non-resolving subjects never scan, and ex3 spells never
    // scan: the echo sums are unscanned inputs there, pinned
    // only via `out` (which must equal base — if a gate
    // vanished, `out` would move).
    let resolves = get_bool(echo, "resolves");
    if resolves && spell.attributes_ex3 & 0x2000_0000 == 0 {
        assert_close_f32(out, expected, &format!("{what}: sums"));
    }
    assert_close(out, parse_rat(obj(lean, "out")), &format!("{what}: out"));
    // Exactly the golden drops burn one charge each.
    let drops = arr(echo, "drops");
    let after: Vec<(u32, u8, i32)> = map
        .aura_holders(holder_unit)
        .iter()
        .flat_map(|holder| {
            holder.effects.iter().enumerate().filter_map(|(i, eff)| {
                eff.filter(|state| {
                    state.aura_type == aura_type::ADD_FLAT_MODIFIER
                        || state.aura_type == aura_type::ADD_PCT_MODIFIER
                })
                .map(|state| {
                    (
                        holder.spell_id,
                        u8::try_from(i).expect("eff idx"),
                        state.mod_charges,
                    )
                })
            })
        })
        .collect();
    assert_eq!(before.len(), after.len(), "{what}: holder count");
    let mut dropped: Vec<(u32, u8)> = Vec::new();
    for ((spell_id, eff_idx, old), (_, _, new)) in before.iter().zip(after.iter()) {
        if old == new {
            continue;
        }
        let want = if *old == 1 { -1 } else { old - 1 };
        assert_eq!(*new, want, "{what}: drop ({spell_id}, {eff_idx})");
        dropped.push((*spell_id, *eff_idx));
    }
    let mut golden_drops: Vec<(u32, u8)> = drops
        .iter()
        .map(|entry| {
            let entry_map = as_map(entry, &format!("{what} drop"));
            (
                as_u32(get_int(entry_map, "spell"), &format!("{what} spell")),
                as_u32(get_int(entry_map, "eff"), &format!("{what} eff")) as u8,
            )
        })
        .collect();
    dropped.sort_unstable();
    golden_drops.sort_unstable();
    assert_eq!(dropped, golden_drops, "{what}: drops");
}

// Proc scenes.

/// Proc-spell kind (golden `proc`).
#[derive(Clone, Copy, PartialEq, Eq)]
enum ProcKind {
    None,
    Magic,
    Heal,
    MagicAura,
    Melee,
}

impl ProcKind {
    fn parse(kind: &str, what: &str) -> Self {
        match kind {
            "none" => Self::None,
            "magic" => Self::Magic,
            "heal" => Self::Heal,
            "magic_aura" => Self::MagicAura,
            "melee" => Self::Melee,
            _ => panic!("{what}: unknown proc kind {kind:?}"),
        }
    }

    fn spell_id(self) -> Option<u32> {
        match self {
            Self::None => None,
            Self::Magic => Some(PROC_MAGIC_ID),
            Self::Heal => Some(PROC_HEAL_ID),
            Self::MagicAura => Some(PROC_MAGIC_AURA_ID),
            Self::Melee => Some(PROC_MELEE_ID),
        }
    }
}

/// The trigger spell every proc aura fires (DUMMY aura applier).
fn trigger_spell() -> SpellEntry {
    SpellEntry {
        id: TRIGGER_ID,
        effects: [
            SpellEffectData {
                effect: effect::APPLY_AURA,
                implicit_target_a: TARGET_UNIT,
                apply_aura_name: aura_type::DUMMY,
                ..Default::default()
            },
            SpellEffectData::default(),
            SpellEffectData::default(),
        ],
        ..Default::default()
    }
}

fn enemy_effect(effect_id: u32) -> SpellEffectData {
    SpellEffectData {
        effect: effect_id,
        implicit_target_a: mangos_spells::defines::target::UNIT_ENEMY,
        ..Default::default()
    }
}

/// The fixed proc spell for a kind (s9a shapes: harmful magic,
/// positive heal, aura-applying magic, melee hit).
fn proc_spell_for(kind: ProcKind) -> Option<SpellEntry> {
    match kind {
        ProcKind::None => None,
        ProcKind::Magic => Some(SpellEntry {
            id: PROC_MAGIC_ID,
            dmg_class: dmg_class::MAGIC,
            school: 2,
            effects: [
                enemy_effect(effect::SCHOOL_DAMAGE),
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        }),
        ProcKind::Heal => Some(SpellEntry {
            id: PROC_HEAL_ID,
            dmg_class: dmg_class::MAGIC,
            school: 1,
            effects: [
                SpellEffectData {
                    effect: effect::HEAL,
                    implicit_target_a: TARGET_UNIT,
                    ..Default::default()
                },
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        }),
        ProcKind::MagicAura => Some(SpellEntry {
            id: PROC_MAGIC_AURA_ID,
            dmg_class: dmg_class::MAGIC,
            school: 2,
            effects: [
                SpellEffectData {
                    effect: effect::APPLY_AURA,
                    implicit_target_a: mangos_spells::defines::target::UNIT_ENEMY,
                    apply_aura_name: aura_type::DUMMY,
                    ..Default::default()
                },
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        }),
        ProcKind::Melee => Some(SpellEntry {
            id: PROC_MELEE_ID,
            dmg_class: dmg_class::MELEE,
            school: 0,
            effects: [
                enemy_effect(effect::SCHOOL_DAMAGE),
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        }),
    }
}

/// Install the golden aura source (trigger holder shape + fields).
fn install_aura_source(
    stores: &mut WorldStores,
    aura_map: &BTreeMap<String, Json>,
    what: &str,
) -> u32 {
    let id = as_u32(get_int(aura_map, "id"), &format!("{what} id"));
    stores.spells.spells.insert(
        id,
        SpellEntry {
            id,
            proc_chance: as_u32(get_int(aura_map, "proc"), &format!("{what} proc")),
            proc_flags: as_u32(get_int(aura_map, "proc_flags"), &format!("{what} flags")),
            attributes_ex2: as_u32(get_int(aura_map, "ex2"), &format!("{what} ex2")),
            spell_family_name: as_u32(get_int(aura_map, "family"), &format!("{what} family")),
            spell_family_flags: as_u32(get_int(aura_map, "fam_flags"), &format!("{what} fam_flags"))
                as u64,
            attributes_ex3: as_u32(get_int(aura_map, "ex3"), &format!("{what} ex3")),
            effects: [
                SpellEffectData {
                    effect: effect::APPLY_AURA,
                    implicit_target_a: TARGET_UNIT,
                    apply_aura_name: aura_type::PROC_TRIGGER_SPELL,
                    trigger_spell: TRIGGER_ID,
                    ..Default::default()
                },
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    id
}

/// Install the golden spe row for an aura.
fn install_spe(
    stores: &mut WorldStores,
    aura_id: u32,
    spe_map: &BTreeMap<String, Json>,
    what: &str,
) {
    let masks = arr(spe_map, "mask");
    assert_eq!(masks.len(), 3, "{what}: spe mask");
    let mask_at = |i: usize| match &masks[i] {
        Json::Int(n) => as_u32(*n, &format!("{what} mask{i}")) as u64,
        _ => panic!("{what}: non-int spe mask"),
    };
    stores.spells.proc_events.insert(
        aura_id,
        ProcEventEntry {
            school_mask: as_u32(get_int(spe_map, "school"), &format!("{what} school")),
            spell_family_name: as_u32(get_int(spe_map, "family"), &format!("{what} family")),
            spell_family_mask: [mask_at(0), mask_at(1), mask_at(2)],
            proc_flags: as_u32(get_int(spe_map, "flags"), &format!("{what} flags")),
            proc_ex: as_u32(get_int(spe_map, "ex"), &format!("{what} ex")),
            ppm_rate: parse_float(obj(spe_map, "ppm"), &format!("{what} ppm")),
            custom_chance: parse_float(obj(spe_map, "custom"), &format!("{what} custom")),
            cooldown: as_u32(get_int(spe_map, "cooldown"), &format!("{what} cooldown")),
        },
    );
}

/// A built proc scene.
struct ProcScene {
    map: Map,
    owner: ObjectGuid,
    other: ObjectGuid,
}

/// One raise (everything the verdict depends on).
struct ProcRaise {
    aura_id: u32,
    kind: ProcKind,
    victim_side: bool,
    raised: u32,
    att: u32,
}

fn build_proc(
    input: &BTreeMap<String, Json>,
    infos: &mangos_world_data::player_info::PlayerInfos,
    id: u32,
    what: &str,
) -> (ProcScene, ProcRaise) {
    let aura_map = obj(input, "aura");
    let kind = ProcKind::parse(get_str(input, "proc"), what);
    let victim_side = get_bool(input, "victim");
    let raised = as_u32(get_int(input, "raised"), &format!("{what} raised"));
    let att = as_u32(get_int(input, "att"), &format!("{what} att"));
    let owner_map = obj(input, "owner");
    let other_map = obj(input, "other");
    let mut stores = WorldStores::empty();
    let aura_id = install_aura_source(&mut stores, aura_map, &format!("{what} aura"));
    stores.spells.spells.insert(TRIGGER_ID, trigger_spell());
    if let Some(proc_spell) = proc_spell_for(kind) {
        stores.spells.spells.insert(proc_spell.id, proc_spell);
    }
    let spe_map = obj(input, "spe");
    assert!(
        get_bool(spe_map, "some"),
        "{what}: spe-less proc vectors are retired"
    );
    install_spe(
        &mut stores,
        aura_id,
        obj(spe_map, "v"),
        &format!("{what} spe"),
    );
    for (i, source_json) in arr(input, "sources").iter().enumerate() {
        install_source(
            &mut stores,
            as_map(source_json, &format!("{what} src{i}")),
            &format!("{what} src{i}"),
        );
    }
    install_creature_templates(
        &mut stores,
        &[
            (CREATURE_OWNER, owner_map, "owner"),
            (CREATURE_OTHER, other_map, "other"),
        ],
    );
    let mut map = Map::new(
        0,
        0,
        test_config(),
        Arc::new(stores),
        WorldRng::from_seed(u64::from(id) + 1),
    );
    let bystander = spawn_bystander(&mut map, infos);
    let owner = spawn_unit(
        &mut map,
        infos,
        owner_map,
        GUID_OWNER,
        CREATURE_OWNER,
        bystander,
        &format!("{what} owner"),
    );
    let other = spawn_unit(
        &mut map,
        infos,
        other_map,
        GUID_OTHER,
        CREATURE_OTHER,
        bystander,
        &format!("{what} other"),
    );
    install_holders(&mut map, owner, other, owner_map, &format!("{what} owner"));
    install_holders(&mut map, other, owner, other_map, &format!("{what} other"));
    // Pet/totem flags are unset on every proc fixture; fail closed
    // if one ever appears.
    for (unit_map, role) in [(owner_map, "owner"), (other_map, "other")] {
        assert!(
            !get_bool(unit_map, "hunter")
                && !get_bool(unit_map, "pet")
                && !get_bool(unit_map, "totem"),
            "{what}: {role} pet/totem flags need test support"
        );
    }
    let _ = map.drain_events();
    (
        ProcScene { map, owner, other },
        ProcRaise {
            aura_id,
            kind,
            victim_side,
            raised,
            att,
        },
    )
}

/// Run one raise under a fixed seed; report (landed,
/// aura-cooldown, trigger-cooldown). The trigger is a positive
/// instant, so it executes inline (never queues) and retargets
/// to the owner (`procs.rs:1820-1827`) on both sides.
fn run_proc_raise(
    scene: &mut ProcScene,
    raise: &ProcRaise,
    seed: u64,
    what: &str,
) -> (bool, bool, bool) {
    scene.map.rng = WorldRng::from_seed(seed);
    // Spell-event raises carry amount 1 (execution-active on every
    // side); swing raises carry 0 (`can_proc_from` is unreached
    // without a proc spell).
    let amount = u32::from(raise.kind != ProcKind::None);
    let ctx = ProcRaiseCtx {
        attacker_flags: if raise.victim_side {
            proc_flag::NONE
        } else {
            raise.raised
        },
        victim_flags: if raise.victim_side {
            raise.raised
        } else {
            proc_flag::NONE
        },
        can_trigger: true,
        triggered_by_aura: false,
        att_type: raise.att,
        applied_mods: Vec::new(),
    };
    let (dealer, victim) = if raise.victim_side {
        (scene.other, scene.owner)
    } else {
        (scene.owner, scene.other)
    };
    scene.map.raise_damage_procs(
        dealer,
        victim,
        raise.kind.spell_id(),
        &ctx,
        proc_ex::NORMAL_HIT,
        amount,
        amount,
    );
    // Instant triggers execute inline: nothing may queue.
    assert!(
        scene.map.pending_triggered.is_empty(),
        "{what}: unexpected queued cast"
    );
    let landed = scene
        .map
        .aura_holders(scene.owner)
        .iter()
        .any(|holder| holder.spell_id == TRIGGER_ID);
    let aura_cd = scene
        .map
        .cooldowns
        .contains_key(&(scene.owner, raise.aura_id));
    let trig_cd = scene.map.cooldowns.contains_key(&(scene.owner, TRIGGER_ID));
    (landed, aura_cd, trig_cd)
}

/// Sweep seeds from `start` for a first draw inside `[lo, hi]`
/// (percent units).
#[allow(clippy::cast_precision_loss)] // screened interval rats
fn sweep_seed(lo: (i128, i128), hi: (i128, i128), start: u64, what: &str) -> u64 {
    let lo_f = lo.0 as f64 / lo.1 as f64;
    let hi_f = hi.0 as f64 / hi.1 as f64;
    for seed in start..start.saturating_add(SEED_BUDGET) {
        let draw = WorldRng::from_seed(seed).rand_norm();
        let pct = f64::from(draw * 100.0);
        if pct >= lo_f && pct <= hi_f {
            return seed;
        }
    }
    panic!("{what}: no seed in [{lo_f}, {hi_f}] within {SEED_BUDGET}");
}

fn check_gate_echo(
    scene: &ProcScene,
    raise: &ProcRaise,
    gate: &BTreeMap<String, Json>,
    what: &str,
) {
    let present = get_bool(gate, "present");
    assert_eq!(
        present,
        raise.kind.spell_id().is_some(),
        "{what}: gate present"
    );
    if let Some(id) = raise.kind.spell_id() {
        let installed = scene
            .map
            .stores
            .spells
            .get(id)
            .unwrap_or_else(|| panic!("{what}: proc spell missing"));
        assert_eq!(
            installed.dmg_class,
            as_u32(get_int(gate, "dmg_class"), &format!("{what} dmg_class")),
            "{what}: gate dmg_class"
        );
        assert_eq!(
            installed.is_positive_spell(),
            get_bool(gate, "positive"),
            "{what}: gate positive"
        );
        let applies = installed
            .effects
            .iter()
            .any(|eff| eff.effect == effect::APPLY_AURA);
        assert_eq!(applies, get_bool(gate, "aura"), "{what}: gate aura");
    }
}

#[allow(clippy::cast_precision_loss)] // screened small sums
fn check_proc(
    input: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
    infos: &mangos_world_data::player_info::PlayerInfos,
    id: u32,
    what: &str,
    family: &str,
) {
    let (mut scene, raise) = build_proc(input, infos, id, what);
    let gate = obj(lean, "gate");
    if family == "proc_modded" {
        // The CHANCE_OF_SUCCESS sums over the owner's holders,
        // probed against the pure composition at the pre-mod base.
        let sums = obj(gate, "sums");
        let aura_proc = as_u32(get_int(obj(input, "aura"), "proc"), &format!("{what} proc")) as f32;
        let aura_spell = scene
            .map
            .stores
            .spells
            .get(raise.aura_id)
            .unwrap_or_else(|| panic!("{what}: aura missing"))
            .clone();
        let flat = as_i32(get_int(sums, "flat"), &format!("{what} flat")) as f32;
        let pct = as_i32(get_int(sums, "pct"), &format!("{what} pct")) as f32;
        let expected = spell_mod_apply(aura_proc, flat, pct);
        let actual = scene.map.apply_spell_mod(
            scene.owner,
            &aura_spell,
            spellmod::CHANCE_OF_SUCCESS,
            aura_proc,
            false,
            None,
        );
        // Creature owners never scan (player gate), and ex3
        // auras never scan (`IGNORE_CASTER_MODIFIERS`): the echo
        // sums are unscanned inputs there, pinned via the verdict.
        if scene.map.players.contains_key(&scene.owner)
            && aura_spell.attributes_ex3 & 0x2000_0000 == 0
        {
            assert_close_f32(actual, expected, &format!("{what}: modded sums"));
        } else {
            assert_close_f32(actual, aura_proc, &format!("{what}: scan gate"));
        }
    } else if family == "proc_ladder" {
        assert!(gate.is_empty(), "{what}: ladder gate drift");
    } else {
        check_gate_echo(&scene, &raise, gate, what);
    }
    let seed = sweep_seed(
        parse_rat(obj(input, "lo")),
        parse_rat(obj(input, "hi")),
        0,
        what,
    );
    let (landed, aura_cd, trig_cd) = run_proc_raise(&mut scene, &raise, seed, what);
    match get_str(lean, "verdict") {
        "ok" => {
            assert!(landed, "{what}: trigger never landed (seed {seed})");
            assert!(trig_cd, "{what}: trigger cooldown missing (seed {seed})");
            assert!(!aura_cd, "{what}: stray aura cooldown (seed {seed})");
        }
        "rollFailed" => {
            assert!(!landed, "{what}: stray trigger (seed {seed})");
            assert!(aura_cd, "{what}: failure cooldown missing (seed {seed})");
            assert!(!trig_cd, "{what}: stray trigger cooldown (seed {seed})");
        }
        "failed" => {
            assert!(!landed, "{what}: stray trigger (seed {seed})");
            assert!(!aura_cd && !trig_cd, "{what}: stray cooldown (seed {seed})");
        }
        verdict => panic!("{what}: unknown verdict {verdict:?}"),
    }
}

// Driver.

fn goldens_path() -> PathBuf {
    if let Ok(path) = std::env::var("AZEROTH_GOLDENS") {
        return PathBuf::from(path);
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../lean/goldens/coeff.jsonl")
}

fn load_goldens() -> Option<Vec<String>> {
    let path = goldens_path();
    match std::fs::read_to_string(&path) {
        Ok(text) => Some(text.lines().map(str::to_owned).collect()),
        Err(err) => {
            assert!(
                std::env::var("AZEROTH_ORACLE_REQUIRED").as_deref() != Ok("1"),
                "missing goldens file {} ({err})",
                path.display()
            );
            None
        }
    }
}

/// Calibration pre-pass: on a fixed chance-50 ladder scene, swept
/// fire-side seeds must fire and swept fail-side seeds must fail.
/// This pins the first-draw assumption before any vector runs.
#[test]
fn coeff_proc_calibration() {
    let Some(lines) = load_goldens() else {
        eprintln!("skipping calibration: goldens file missing and oracle not required");
        return;
    };
    let infos = test_infos();
    // Vector 331: dealer, chance 50, fire interval.
    let line = lines
        .iter()
        .map(|line| parse_line(line))
        .find(|value| {
            let map = as_map(value, "line");
            as_u32(get_int(map, "id"), "id") == 331
        })
        .expect("calibration vector 331");
    let line_map = as_map(&line, "line");
    let input = obj(line_map, "in");
    for (side, lo, hi, want_ok) in [
        ("fire", (45, 1), (999, 20), true),
        ("fail", (1001, 20), (55, 1), false),
    ] {
        let mut start = 0;
        for rep in 0..4 {
            let (mut scene, raise) = build_proc(input, &infos, 10_000 + rep, "calibration");
            let seed = sweep_seed(lo, hi, start, "calibration");
            start = seed + 1;
            let (landed, aura_cd, trig_cd) =
                run_proc_raise(&mut scene, &raise, seed, "calibration");
            if want_ok {
                assert!(
                    landed && trig_cd && !aura_cd,
                    "calibration {side} rep {rep}: expected fire, got ({landed}, {aura_cd}, {trig_cd})"
                );
            } else {
                assert!(
                    !landed && aura_cd && !trig_cd,
                    "calibration {side} rep {rep}: expected fail, got ({landed}, {aura_cd}, {trig_cd})"
                );
            }
        }
    }
}

#[test]
fn coeff_oracle_vectors_map() {
    let Some(lines) = load_goldens() else {
        eprintln!("skipping: goldens file missing and oracle not required");
        return;
    };
    let infos = test_infos();
    let mut count = 0;
    for line in &lines {
        let value = parse_line(line);
        let map = as_map(&value, "line");
        if get_str(map, "side") != "map" {
            continue;
        }
        count += 1;
        let id = as_u32(get_int(map, "id"), "id");
        let family = get_str(map, "fn").to_owned();
        let input = obj(map, "in").clone();
        let lean = obj(map, "lean").clone();
        let what = format!("vec{id} {family}");
        match family.as_str() {
            "damage_done" => check_damage_done(&input, &lean, &infos, id, &what),
            "damage_taken" => check_damage_taken(&input, &lean, &infos, id, &what),
            "melee_taken" => check_melee_taken(&input, &lean, &infos, id, &what),
            "heal_done" => check_heal_done(&input, &lean, &infos, id, &what),
            "heal_taken" => check_heal_taken(&input, &lean, &infos, id, &what),
            "apply_spell_mod" => check_apply_spell_mod(&input, &lean, &infos, id, &what),
            "apply_spell_mod_subject" => {
                check_apply_spell_mod_subject(&input, &lean, &infos, id, &what);
            }
            "route_direct" => check_route_direct(&input, &lean, &infos, id, &what),
            "route_snapshot_damage" => {
                check_route_snapshot_damage(&input, &lean, &infos, id, &what);
            }
            "route_snapshot_heal" => {
                check_route_snapshot_heal(&input, &lean, &infos, id, &what);
            }
            "route_tick" => check_route_tick(&input, &lean, &infos, id, &what),
            "proc_ladder" | "proc_wrath" | "proc_omen" | "proc_modded" => {
                check_proc(&input, &lean, &infos, id, &what, &family);
            }
            unknown => panic!("{what}: unknown family {unknown:?}"),
        }
    }
    assert_eq!(count, EXPECTED_VECTORS, "map vector count");
}

// ===== Batch-6 runtime RED legs (coordinator-written, #[ignore]d for fixer
// adoption). All assert FIXED behavior. =====

/// Batch-6 mod-owner scene: owner player P holding one flat spellmod
/// holder, pet creature E owned by P, and plain creature C. Returns the
/// map, (P, E, C), and the cast spell.
// Small spellmod-op enum values cast to i32 for holder fields; no wrap possible.
#[allow(clippy::cast_possible_wrap)]
fn mod_owner_scene(charges: i32) -> (Map, (ObjectGuid, ObjectGuid, ObjectGuid), SpellEntry) {
    const SOURCE_ID: u32 = 71001;
    const SPELL_ID: u32 = 71002;
    const PET_ENTRY: u32 = 71003;
    const GUID_P: u32 = 20;
    let infos = test_infos();
    let mut stores = WorldStores::empty();
    let mut source = SpellEntry {
        id: SOURCE_ID,
        spell_family_name: 0,
        ..Default::default()
    };
    source.effects[0].item_type = 1;
    stores.spells.spells.insert(SOURCE_ID, source);
    let spell = SpellEntry {
        id: SPELL_ID,
        spell_family_name: 0,
        spell_family_flags: 1,
        ..Default::default()
    };
    stores.spells.spells.insert(SPELL_ID, spell.clone());
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(vec![CreatureInfo {
        entry: PET_ENTRY,
        display_id: [100, 0, 0, 0],
        display_probability: [100, 0, 0, 0],
        display_total_probability: 100,
        level_min: 60,
        level_max: 60,
        creature_type: 1,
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
        test_config(),
        Arc::new(stores),
        WorldRng::from_seed(571),
    );
    let bystander = spawn_bystander(&mut map, &infos);
    let player = materialize(GUID_P, &infos);
    let p = player.unit.guid();
    map.add_player(player, &RespawnTimes::default(), 1_800_000_000, NOW_MS);
    let pos = map.unit_position(bystander).expect("positioned");
    let e = map
        .summon_creature(PET_ENTRY, pos, bystander, 0, 0)
        .expect("summon pet");
    let c = map
        .summon_creature(PET_ENTRY, pos, bystander, 0, 0)
        .expect("summon plain");
    map.pets.insert(
        e,
        PetState {
            owner: p,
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
    let mut holder = AuraHolder::new(SOURCE_ID, p, 60, -1, true, false);
    holder.effects[0] = Some(AuraEffectState {
        aura_type: aura_type::ADD_FLAT_MODIFIER,
        amount: 10,
        base_points: 0,
        period_ms: 0,
        periodic_timer: 0,
        periodic_ticks: 0,
        misc_value: spellmod::DAMAGE as i32,
        mod_charges: charges,
    });
    map.unit_base_mut(p).expect("owner base").auras.push(holder);
    let _ = map.drain_events();
    (map, (p, e, c), spell)
}

// PARITY-PROBE JEF-571 (adopted): pets use their owner's
// spellmods (`GetSpellModOwner`). Owner P holds a +10 flat
// `SPELLMOD_DAMAGE` mod (family 0, mask 1); pet E must read it.
#[test]
fn probe_571_pet_uses_owner_mods() {
    let (mut map, (p, e, c), spell) = mod_owner_scene(0);
    let owner = map.apply_spell_mod(p, &spell, spellmod::DAMAGE, 100.0, false, None);
    assert_close_f32(owner, 110.0, "control: owner reads own mod");
    let plain = map.apply_spell_mod(c, &spell, spellmod::DAMAGE, 100.0, false, None);
    assert_close_f32(plain, 100.0, "control: plain creature unmodded");
    let pet = map.apply_spell_mod(e, &spell, spellmod::DAMAGE, 100.0, false, None);
    assert_close_f32(pet, 110.0, "pet must read owner mods");
}

// PARITY-PROBE JEF-571 charge leg (adopted): a charge-dropping
// pet-subject call burns the OWNER's mod charge (1 -> -1
// exhausted marker).
#[test]
fn probe_571_charge_drop_on_owner() {
    let (mut map, (p, e, _c), spell) = mod_owner_scene(1);
    let mut ledger: Vec<(u32, u8)> = Vec::new();
    let _ = map.apply_spell_mod(e, &spell, spellmod::DAMAGE, 100.0, true, Some(&mut ledger));
    let charges = map
        .aura_holders(p)
        .iter()
        .flat_map(|h| h.effects.iter().flatten())
        .filter(|state| state.aura_type == aura_type::ADD_FLAT_MODIFIER)
        .map(|state| state.mod_charges)
        .collect::<Vec<_>>();
    assert_eq!(charges, vec![-1], "owner charge must drop to -1");
}

// JEF-571 fix: per-op owner-resolution pins across subject kinds.

/// All 26 spellmod ops wired at the `apply_spell_mod` call sites.
const MOD_571_OPS: [u32; 26] = [
    spellmod::DAMAGE,
    spellmod::DURATION,
    spellmod::THREAT,
    spellmod::ATTACK_POWER,
    spellmod::CHARGES,
    spellmod::RANGE,
    spellmod::RADIUS,
    spellmod::CRITICAL_CHANCE,
    spellmod::ALL_EFFECTS,
    spellmod::NOT_LOSE_CASTING_TIME,
    spellmod::CASTING_TIME,
    spellmod::COOLDOWN,
    spellmod::SPEED,
    spellmod::COST,
    spellmod::CRIT_DAMAGE_BONUS,
    spellmod::RESIST_MISS_CHANCE,
    spellmod::JUMP_TARGETS,
    spellmod::CHANCE_OF_SUCCESS,
    spellmod::ACTIVATION_TIME,
    spellmod::EFFECT_PAST_FIRST,
    spellmod::GLOBAL_COOLDOWN,
    spellmod::DOT,
    spellmod::HASTE,
    spellmod::SPELL_BONUS_DAMAGE,
    spellmod::MULTIPLE_VALUE,
    spellmod::RESIST_DISPEL_CHANCE,
];

/// Subject kinds for the 571 all-ops scene.
struct ModSubjects571 {
    owner: ObjectGuid,
    pet: ObjectGuid,
    totem: ObjectGuid,
    plain: ObjectGuid,
    summon: ObjectGuid,
    stray_pet: ObjectGuid,
}

// Small spellmod-op enum values cast to i32 for holder fields; no wrap possible.
#[allow(clippy::cast_possible_wrap)]
#[allow(clippy::too_many_lines)] // one scene for all six subject kinds
fn mod_owner_scene_kinds() -> (Map, ModSubjects571, SpellEntry) {
    const SOURCE_ID: u32 = 71001;
    const SPELL_ID: u32 = 71002;
    const PET_ENTRY: u32 = 71003;
    const GUID_P: u32 = 20;
    const GUID_ABSENT: u32 = 21;
    let infos = test_infos();
    let mut stores = WorldStores::empty();
    let mut source = SpellEntry {
        id: SOURCE_ID,
        spell_family_name: 0,
        ..Default::default()
    };
    source.effects[0].item_type = 1;
    stores.spells.spells.insert(SOURCE_ID, source);
    let spell = SpellEntry {
        id: SPELL_ID,
        spell_family_name: 0,
        spell_family_flags: 1,
        ..Default::default()
    };
    stores.spells.spells.insert(SPELL_ID, spell.clone());
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(vec![CreatureInfo {
        entry: PET_ENTRY,
        display_id: [100, 0, 0, 0],
        display_probability: [100, 0, 0, 0],
        display_total_probability: 100,
        level_min: 60,
        level_max: 60,
        creature_type: 1,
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
        test_config(),
        Arc::new(stores),
        WorldRng::from_seed(571),
    );
    let bystander = spawn_bystander(&mut map, &infos);
    let player = materialize(GUID_P, &infos);
    let owner_guid = player.unit.guid();
    map.add_player(player, &RespawnTimes::default(), 1_800_000_000, NOW_MS);
    // Well-formed but never added: the stray pet's absent owner.
    let absent = materialize(GUID_ABSENT, &infos).unit.guid();
    let pos = map.unit_position(bystander).expect("positioned");
    let pet = map
        .summon_creature(PET_ENTRY, pos, bystander, 0, 0)
        .expect("summon pet");
    let totem = map
        .summon_creature(PET_ENTRY, pos, bystander, 0, 0)
        .expect("summon totem base");
    let plain = map
        .summon_creature(PET_ENTRY, pos, bystander, 0, 0)
        .expect("summon plain");
    // Player-summoned temp summon: summoner holds mods, but
    // summons never redirect.
    let summon = map
        .summon_creature(PET_ENTRY, pos, owner_guid, 0, 0)
        .expect("summon summon");
    let stray = map
        .summon_creature(PET_ENTRY, pos, bystander, 0, 0)
        .expect("summon stray");
    for (guid, owner) in [(pet, owner_guid), (stray, absent)] {
        map.pets.insert(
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
    map.totems.insert(
        totem,
        TotemState {
            owner: owner_guid,
            slot: None,
            totem_spell_id: 0,
            active: true,
            duration_ms: None,
            victim: ObjectGuid::EMPTY,
        },
    );
    // One flat +10 holder per op on the owner (family 0, mask 1).
    for op in MOD_571_OPS {
        let mut holder = AuraHolder::new(SOURCE_ID, owner_guid, 60, -1, true, false);
        holder.effects[0] = Some(AuraEffectState {
            aura_type: aura_type::ADD_FLAT_MODIFIER,
            amount: 10,
            base_points: 0,
            period_ms: 0,
            periodic_timer: 0,
            periodic_ticks: 0,
            misc_value: op as i32,
            mod_charges: 0,
        });
        map.unit_base_mut(owner_guid)
            .expect("owner base")
            .auras
            .push(holder);
    }
    let _ = map.drain_events();
    (
        map,
        ModSubjects571 {
            owner: owner_guid,
            pet,
            totem,
            plain,
            summon,
            stray_pet: stray,
        },
        spell,
    )
}

#[test]
fn spellmod_571_pet_subject_all_ops() {
    let (mut map, subjects, spell) = mod_owner_scene_kinds();
    for op in MOD_571_OPS {
        let owner = map.apply_spell_mod(subjects.owner, &spell, op, 100.0, false, None);
        assert_close_f32(
            owner,
            110.0,
            &format!("control op {op}: owner reads own mod"),
        );
        let pet = map.apply_spell_mod(subjects.pet, &spell, op, 100.0, false, None);
        assert_close_f32(pet, 110.0, &format!("pet must read owner mod for op {op}"));
    }
}

#[test]
fn spellmod_571_totem_subject_all_ops() {
    let (mut map, subjects, spell) = mod_owner_scene_kinds();
    for op in MOD_571_OPS {
        let totem = map.apply_spell_mod(subjects.totem, &spell, op, 100.0, false, None);
        assert_close_f32(
            totem,
            110.0,
            &format!("totem must read owner mod for op {op}"),
        );
    }
}

#[test]
fn spellmod_571_creature_subject_all_ops_base() {
    let (mut map, subjects, spell) = mod_owner_scene_kinds();
    for op in MOD_571_OPS {
        let plain = map.apply_spell_mod(subjects.plain, &spell, op, 100.0, false, None);
        assert_close_f32(
            plain,
            100.0,
            &format!("plain creature unmodded for op {op}"),
        );
    }
}

#[test]
fn spellmod_571_summon_subject_all_ops_base() {
    let (mut map, subjects, spell) = mod_owner_scene_kinds();
    for op in MOD_571_OPS {
        let summon = map.apply_spell_mod(subjects.summon, &spell, op, 100.0, false, None);
        assert_close_f32(
            summon,
            100.0,
            &format!("player-summoned summon never redirects for op {op}"),
        );
    }
}

#[test]
fn spellmod_571_absent_owner_pet_all_ops_base() {
    let (mut map, subjects, spell) = mod_owner_scene_kinds();
    for op in MOD_571_OPS {
        let stray = map.apply_spell_mod(subjects.stray_pet, &spell, op, 100.0, false, None);
        assert_close_f32(
            stray,
            100.0,
            &format!("owner-absent pet falls back to base for op {op}"),
        );
    }
}

#[test]
fn spellmod_571_remove_exhausted_redirects_to_owner() {
    let (mut map, subjects, _spell) = mod_owner_scene_kinds();
    // Exhaust every owner holder (all share the scene source
    // id), then remove through the pet subject: the owner's
    // holders must go.
    let before = map.aura_holders(subjects.owner).len();
    assert_eq!(before, MOD_571_OPS.len(), "owner holder count");
    map.unit_base_mut(subjects.owner)
        .expect("owner base")
        .auras
        .iter_mut()
        .for_each(|holder| {
            // Production talent mods are cancelable
            // (`aura.rs`); the scene default is not.
            holder.cancelable = true;
            holder
                .effects
                .iter_mut()
                .flatten()
                .for_each(|state| state.mod_charges = -1);
        });
    map.remove_exhausted_spell_mods(subjects.pet, &[(71001, 0)]);
    assert!(
        map.aura_holders(subjects.owner).is_empty(),
        "exhausted owner holder removed via pet subject"
    );
}

#[test]
fn spellmod_571_dead_owner_pet_and_totem_read_mods() {
    use mangos_entities::unit::DeathState;
    let (mut map, subjects, spell) = mod_owner_scene_kinds();
    map.unit_base_mut(subjects.owner)
        .expect("owner base")
        .death_state = DeathState::Dead;
    assert!(
        !map.unit_is_alive(subjects.owner),
        "owner must read dead for the no-alive-requirement pin"
    );
    let pet = map.apply_spell_mod(subjects.pet, &spell, spellmod::DAMAGE, 100.0, false, None);
    assert_close_f32(pet, 110.0, "pet reads dead owner mods");
    let totem = map.apply_spell_mod(subjects.totem, &spell, spellmod::DAMAGE, 100.0, false, None);
    assert_close_f32(totem, 110.0, "totem reads dead owner mods");
}
