//! Differential trace test: Lean CD golden traces vs the real cooldown machine.
//!
//! Lean pilot CD seam, slice CD4. The Lean oracle
//! (`lean/AzerothSpec/CooldownGen.lean`, driven as `lake exe oracle
//! trace`) emits one JSON object per line pinning a scripted cast
//! attempt to the model's verdict plus the FULL post-step machine
//! state (`gcd_until` per caster + the whole cooldown store); this
//! test replays every step through the real `Map` machine and diffs.
//! The checked-in copy lives at `lean/goldens/cd.jsonl`.
//!
//! No production code is touched: this file (plus its one `#[cfg(test)]`
//! `mod` line) is the whole Rust side, and the oracle is driven
//! exe-over-pipes/JSON only (no `@[extern]` FFI anywhere on this
//! path). The test lives in-crate (not in `tests/`) because the
//! machine state under test (`cooldowns`, `gcd_until_ms`, `now_ms`)
//! is `pub(crate)` with no public getters by design.
//!
//! Replay rules, per step with scripted `now_ms`:
//!
//! * `cast` steps call the real [`Map::cast_spell`] (gate +
//!   synchronous execution for the instant stand-ins) and require
//!   the exact outcome (`Started` vs `Failed(code)`, code parsed
//!   from the golden `deny:NN` verdict).
//! * `start` steps call the real [`Map::cast_spell`] and require the
//!   exact outcome; a timed start must leave the cast preparing in
//!   the slot (arm only — the post-state diff requires an empty
//!   store), while an instant start on a cooldown-free probe
//!   executes synchronously and adds nothing, so its post-state
//!   coincides with arm-only.
//! * `finish` steps tick the real slot cast to completion at the
//!   scripted finish `now_ms` (the pending cast must exist) and
//!   require the GCD untouched; `interrupt` steps call the real
//!   [`Map::cancel_cast`] (the pending cast must exist).
//! * `proc` steps call the real [`Map::add_cooldowns`] with the
//!   golden forced recovery (the proc/gameobject forced-add path,
//!   which no cast reaches).
//! * `fade` steps push a fabricated holder for the held spell and
//!   call the real [`Map::remove_aura_at`], whose removal funnel
//!   invokes the real `start_event_cooldown` conversion.
//! * `equip` steps stage one count of the golden entry at a free
//!   bag slot and call the real [`Map::auto_equip_item`] (JEF-475);
//!   a failed equip fails loudly so the lockout assertions are
//!   never vacuous.
//! * After EVERY step the test diffs the full Rust state against the
//!   golden post-state: both casters' `gcd_until_ms` and the whole
//!   `cooldowns` map as a set (any leaked entry or extra write —
//!   e.g. a ranged-slot write, EXC-CD-10 — fails).
//! * Fixture drift fails loudly: the golden spell fields, item rows,
//!   and mod sums are cross-checked against the installed fixture
//!   before each step runs.
//!
//! Named divergence pins (one exact predicate each, hit lists
//! asserted non-empty at the end; the Lean model matches the Rust
//! side of every EXC, so these pin behavior, not divergence):
//! EXC-GCD-1 is CLOSED (W2b): the GCD arms at cast start, pinned by
//! `gcd-start-arm` (unmodded allows stamp start-`now` + base − tick),
//! `gcd-window-deny`, `gcd-finish-split`, and `gcd-interrupt-reset`.
//! EXC-GCD-2 (shared counter across start categories), EXC-GCD-3 CLOSED
//! (haste-scale plus [1000, 1500] clamp, start stamp minus the tick),
//! EXC-GCD-4 CLOSED (map-update tick: the armed `until` is base - 100;
//! deny changes nothing), EXC-CD-5 CLOSED (a flagged category
//! cooldown re-arms the GCD; unflagged categories arm nothing),
//! EXC-GCD-6 (zero-base +flat never arms), EXC-GATE-7 CLOSED by
//! JEF-559 (on-event denies carry the golden code — 23 post-fix),
//! EXC-CD-8 CLOSED (blizzlike choosing: exactly one of (rec, catRec)
//! takes the mod on every path; the plain path used to mod both),
//! EXC-CD-9 NARROWED (a recovery floored to 0 inserts no SPELL entry;
//! the category entry still records the raw recovery — the mod went
//! to the floored spell side), EXC-CD-10 (no keys outside the
//! spell/category shapes), EXC-GATE-11 CLOSED by JEF-560 (the gate is
//! player-only + autorepeat-exempt; the creature pin now asserts `allow`).
//! Required slice behaviors get the same treatment: triggered GCD
//! skip, guard no-refresh, overwrite, and the expiry-1/expiry
//! boundaries for spell entries, category entries, and `gcd_until`.
//! The equip-lockout traces (JEF-475) add `equip-lockout-seeded`
//! (a seeding equip grows the store), `equip-exempt` (a
//! flagged/skipped equip leaves it untouched), and
//! `equip-guard-kept` (the re-equip keeps the original expiry).
//!
//! Layout: `AZEROTH_GOLDENS` overrides the golden file (default:
//! `lean/goldens/cd.jsonl` beside the workspace root, located via
//! `CARGO_MANIFEST_DIR`). When the oracle binary is present
//! (`AZEROTH_ORACLE_BIN`, default
//! `lean/.lake/build/bin/oracle`) the test additionally re-emits
//! fresh traces over pipes and requires byte-identical output
//! (emitter stability); otherwise that leg is skipped with a warning
//! unless `AZEROTH_ORACLE_REQUIRED=1`, in which case absence fails.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;

use mangos_db::character_load::{CharacterLoad, CharacterRow, InventoryRow, ItemInstanceRow};
use mangos_entities::aura::{AuraEffectState, AuraHolder};
use mangos_entities::player::{MAX_MONEY_AMOUNT, MaterializeInputs, Player, RestRates};
use mangos_guid::ObjectGuid;
use mangos_spells::defines::{aura as aura_type, spellmod};
use mangos_spells::entry::{CastTimeEntry, SpellEntry};
use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
use mangos_world_data::item_prototype::{ItemPrototype, ItemSpell, MAX_ITEM_PROTO_SPELLS};
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons};

use crate::WorldRng;
use crate::inventory::{
    BAG_MAIN, EQUIPMENT_SLOT_END, INVENTORY_SLOT_ITEM_END, INVENTORY_SLOT_ITEM_START, InvPos,
};
use crate::map::{Map, MapConfig};
use crate::spells::{CastItemCtx, CastOptions, CastOutcome, CastTarget};
use crate::stores::WorldStores;

/// Expected golden-step count. Bump together with the generator.
const EXPECTED_STEPS: u32 = 98;

/// Category-key high-bit tag (`cooldown.rs`, `categoryKeyTag`).
const CATEGORY_TAG: u32 = 0x8000_0000;

/// Category key in the shared map: `category | CATEGORY_TAG`.
fn cat_key(category: u32) -> u32 {
    category | CATEGORY_TAG
}

/// One store row: (caster idx, key, expiry, item, perm, cat, spell).
type StoreRow = (usize, u32, u32, u32, bool, u32, u32);

/// Machine snapshot: both casters' `gcd_until_ms` + full store.
type MachineState = (u32, u32, Vec<StoreRow>);

/// Cooldown-on-event attribute bit (matches `attrCooldownOnEvent`).
const ATTR_COOLDOWN_ON_EVENT: u32 = 0x0200_0000;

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

// Fixture: spell/item stand-ins shared with the Lean spell table by
// id (see `CooldownGen.lean`). All stand-ins are effectless
// (`check_target` defaults an effectless spell to the
// caster-targeted arm and passes `SelfCast`), costless, and instant.

/// GCD-only probe (start category 1).
const S1: u32 = 9501;
/// Pure spell-cooldown probe.
const S2: u32 = 9502;
/// Category-only probe.
const S3: u32 = 9503;
/// Both keys + GCD (start category 2).
const S4: u32 = 9504;
/// Cooldown-on-event hold (timed shape).
const S5: u32 = 9505;
/// Cooldown-on-event category-only hold.
const S6: u32 = 9506;
/// Passive probe.
const S7: u32 = 9507;
/// Double-mod probe.
const S8: u32 = 9508;
/// GCD-mod probe.
const S9: u32 = 9509;
/// Zero-GCD-base probe.
const S10: u32 = 9510;
/// Ignore-caster-mods probe.
const S11: u32 = 9511;
/// Item-path probe.
const S12: u32 = 9512;
/// Timed probe (W2b): S4's 8 cooldown fields with a 500 ms cast
/// time, so GCD start time and execution time differ while the GCD
/// outlives the cast.
const S13: u32 = 9513;
/// `SpellCastTimes` index for the 500 ms fixture cast time.
const CAST_500MS: u32 = 501;

/// Full-override item. Row: S12 -> (3000, cat 6, 12000).
const I1: u32 = 9601;
/// No-matching-row item (fall-through).
const I2: u32 = 9602;
/// Sentinel-row item (spell values kept, item id recorded).
const I3: u32 = 9603;

/// Equip-lockout trinket: one on-use row (S10).
const EQ_LOCKOUT: u32 = 9611;
/// Flagged equip trinket: `0x80`, one on-use row (S10).
const EQ_FLAG: u32 = 9612;
/// Skip-pinning trinket: empty + trigger-1 + trigger-2 + unknown rows.
const EQ_ROWS: u32 = 9613;
/// Multi-row equip trinket: on-use S10 + on-use S2.
const EQ_MULTI: u32 = 9614;
/// Guard-pair trinket A: on-use S10.
const EQ_GUARD_A: u32 = 9615;
/// Guard-pair trinket B: on-use S10.
const EQ_GUARD_B: u32 = 9616;

/// Rogue-family mod source (matches S8/S9/S10/S11).
const MODSRC_CD: u32 = 9701;
/// Second rogue-family mod source (GCD mods live here).
const MODSRC_GCD: u32 = 9702;
/// Wrong-family mod source (decoy).
const MODSRC_WRONGFAM: u32 = 9703;
/// Rogue-family wrong-op source (decoy).
const MODSRC_DMG: u32 = 9704;

/// Creature template entry for the creature caster.
const VICTIM_ENTRY: u32 = 9402;

/// Rogue family id + mask bit shared by the modded stand-ins and
/// their sources.
const ROGUE_FAMILY: u32 = 8;
const ROGUE_MASK: u64 = 0x1;

#[allow(clippy::too_many_arguments)]
fn cd_spell(
    id: u32,
    category: u32,
    attributes: u32,
    attributes_ex3: u32,
    recovery_time: u32,
    category_recovery_time: u32,
    start_recovery_category: u32,
    start_recovery_time: u32,
) -> SpellEntry {
    SpellEntry {
        id,
        category,
        attributes,
        attributes_ex3,
        recovery_time,
        category_recovery_time,
        start_recovery_category,
        start_recovery_time,
        ..Default::default()
    }
}

fn mod_source(id: u32, family: u32) -> SpellEntry {
    let mut entry = SpellEntry {
        id,
        spell_family_name: family,
        ..Default::default()
    };
    entry.effects[0].item_type = ROGUE_MASK;
    entry
}

fn item_with_row(entry: u32, row: ItemSpell) -> ItemPrototype {
    let mut rows = [ItemSpell::default(); MAX_ITEM_PROTO_SPELLS];
    rows[0] = row;
    ItemPrototype {
        item_id: entry,
        spells: rows,
        ..Default::default()
    }
}

/// Equippable trinket stand-in for the equip-lockout traces: the
/// fixture warrior (race 1, class 1) auto-equips it, and its first
/// rows are exactly `rows` (spell id plus trigger; the rest stay
/// default). Shared with the Lean equip table by entry.
fn equip_proto(entry: u32, flags: u32, rows: &[(u32, u32)]) -> ItemPrototype {
    let mut spells = [ItemSpell::default(); MAX_ITEM_PROTO_SPELLS];
    for (slot, &(spell_id, trigger)) in rows.iter().enumerate() {
        spells[slot] = ItemSpell {
            spell_id,
            trigger,
            ..Default::default()
        };
    }
    ItemPrototype {
        item_id: entry,
        class: 4,
        subclass: 0,
        inventory_type: 12, // trinket
        allowable_class: 1,
        allowable_race: 1,
        flags,
        stackable: 1,
        spells,
        ..Default::default()
    }
}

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
    for spell in [
        cd_spell(S1, 0, 0, 0, 0, 0, 1, 1500),
        cd_spell(S2, 0, 0, 0, 8000, 0, 0, 0),
        cd_spell(S3, 38, 0, 0, 0, 10000, 0, 0),
        cd_spell(S4, 7, 0, 0, 8000, 20000, 2, 1500),
        cd_spell(S5, 0, ATTR_COOLDOWN_ON_EVENT, 0, 6000, 0, 1, 1500),
        cd_spell(S6, 38, ATTR_COOLDOWN_ON_EVENT, 0, 0, 10000, 0, 0),
        cd_spell(S7, 0, 0x40, 0, 8000, 0, 1, 1500),
        cd_spell(S8, 9, 0, 0, 7000, 8000, 1, 1500),
        cd_spell(S9, 0, 0, 0, 0, 0, 1, 1500),
        cd_spell(S10, 0, 0, 0, 0, 0, 0, 0),
        cd_spell(S11, 0, 0, 0x2000_0000, 7000, 0, 1, 1500),
        cd_spell(S12, 5, 0, 0, 5000, 9000, 0, 0),
    ] {
        stores.spells.spells.insert(spell.id, spell);
    }
    // W2b timed probe: S4's cooldown shape with a real 500 ms cast.
    stores.spells.tables.cast_times.insert(
        CAST_500MS,
        CastTimeEntry {
            cast_time: 500,
            cast_time_per_level: 0,
            min_cast_time: 0,
        },
    );
    let mut timed = cd_spell(S13, 7, 0, 0, 8000, 20000, 2, 1500);
    timed.casting_time_index = CAST_500MS;
    stores.spells.spells.insert(timed.id, timed);
    // Every spell cast on a mod-carrying trace joins the rogue
    // family so the real `apply_spell_mod` scan matches the
    // installed holders (family matching is caller-side input to
    // the Lean model, but the Rust scan enforces it).
    for id in [S2, S3, S8, S9, S10, S11, S12] {
        if let Some(entry) = stores.spells.spells.get_mut(&id) {
            entry.spell_family_name = ROGUE_FAMILY;
            entry.spell_family_flags = ROGUE_MASK;
        }
    }
    for source in [
        mod_source(MODSRC_CD, ROGUE_FAMILY),
        mod_source(MODSRC_GCD, ROGUE_FAMILY),
        mod_source(MODSRC_WRONGFAM, 3),
        mod_source(MODSRC_DMG, ROGUE_FAMILY),
    ] {
        stores.spells.spells.insert(source.id, source);
    }
    for proto in [
        item_with_row(
            I1,
            ItemSpell {
                spell_id: S12,
                cooldown: 3000,
                category: 6,
                category_cooldown: 12000,
                ..Default::default()
            },
        ),
        item_with_row(
            I2,
            ItemSpell {
                spell_id: 9999,
                cooldown: 1111,
                category: 22,
                category_cooldown: 2222,
                ..Default::default()
            },
        ),
        item_with_row(
            I3,
            ItemSpell {
                spell_id: S12,
                cooldown: -1,
                category: 0,
                category_cooldown: -1,
                ..Default::default()
            },
        ),
    ] {
        stores.item_prototypes.insert_for_tests(proto);
    }
    for proto in [
        equip_proto(EQ_LOCKOUT, 0, &[(S10, 0)]),
        equip_proto(EQ_FLAG, 0x80, &[(S10, 0)]),
        equip_proto(EQ_ROWS, 0, &[(0, 0), (S10, 1), (S2, 2), (9999, 0)]),
        equip_proto(EQ_MULTI, 0, &[(S10, 0), (S2, 0)]),
        equip_proto(EQ_GUARD_A, 0, &[(S10, 0)]),
        equip_proto(EQ_GUARD_B, 0, &[(S10, 0)]),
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

fn test_load(guid: u32) -> CharacterLoad {
    CharacterLoad {
        row: CharacterRow {
            guid,
            account: 42,
            name: format!("Cd{guid}"),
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

/// One installed mod holder: (source spell, op, `is_pct`, amount,
/// counts toward the golden sums). Decoys (`counts == false`) must be
/// ignored by the real scan; the expiry diff proves it.
type HolderSpec = (u32, u32, bool, i32, bool);

/// Installed holders per trace: (caster index, specs). The golden
/// `gcd_mods`/`cd_mods` must equal the sums over the counting specs.
fn holder_plan(trace: &str) -> (usize, &'static [HolderSpec]) {
    match trace {
        "double-mod" | "item-single" => (0, &[(MODSRC_CD, spellmod::COOLDOWN, false, 100, true)]),
        "gcd-mod" => (
            0,
            &[(MODSRC_GCD, spellmod::GLOBAL_COOLDOWN, false, -600, true)],
        ),
        "gcd-zero" => (
            0,
            &[(MODSRC_GCD, spellmod::GLOBAL_COOLDOWN, false, 500, true)],
        ),
        "ignore-mods" => (
            0,
            &[
                (MODSRC_GCD, spellmod::GLOBAL_COOLDOWN, false, -600, true),
                (MODSRC_CD, spellmod::COOLDOWN, false, 100, true),
            ],
        ),
        "creature" => (
            1,
            &[
                (MODSRC_GCD, spellmod::GLOBAL_COOLDOWN, false, -600, true),
                (MODSRC_CD, spellmod::COOLDOWN, false, 100, true),
            ],
        ),
        // The wrong-family and wrong-op decoys must not leak into the
        // collected sums (op DAMAGE is never queried on this path, so
        // the decoy is inert everywhere except the op filter itself).
        "decoy" => (
            0,
            &[
                (MODSRC_CD, spellmod::COOLDOWN, false, 100, true),
                (MODSRC_WRONGFAM, spellmod::COOLDOWN, false, 9999, false),
                (MODSRC_DMG, spellmod::DAMAGE, false, 9999, false),
            ],
        ),
        "pct" => (0, &[(MODSRC_CD, spellmod::COOLDOWN, true, 50, true)]),
        "cdfloor" => (0, &[(MODSRC_CD, spellmod::COOLDOWN, false, -8000, true)]),
        _ => (0, &[]),
    }
}

fn mod_holder(source: u32, caster: ObjectGuid, op: u32, is_pct: bool, amount: i32) -> AuraHolder {
    let mut holder = AuraHolder::new(source, caster, 60, -1, true, false);
    holder.effects[0] = Some(AuraEffectState {
        aura_type: if is_pct {
            aura_type::ADD_PCT_MODIFIER
        } else {
            aura_type::ADD_FLAT_MODIFIER
        },
        amount,
        base_points: 0,
        period_ms: 0,
        periodic_timer: 0,
        periodic_ticks: 0,
        misc_value: i32::try_from(op).unwrap_or(i32::MAX),
        // 0 = infinite: sums stay stable across steps, so the golden
        // sums hold for the whole trace with no charge bookkeeping.
        mod_charges: 0,
    });
    holder
}

struct Fixture {
    map: Map,
    stores: Arc<WorldStores>,
    guids: [ObjectGuid; 2],
}

fn setup(trace: &str, seed: u64) -> Fixture {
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
    let player = materialize(7, &infos).unit.guid();
    assert!(player.is_player());
    map.add_player(materialize(7, &infos), &respawns, 0, 0);
    let pos = map.unit_position(player).expect("caster positioned");
    let creature = map
        .summon_creature(VICTIM_ENTRY, pos, player, 0, 0)
        .expect("summon creature");
    assert!(!creature.is_player());
    let (caster_idx, specs) = holder_plan(trace);
    let guids = [player, creature];
    for &(source, op, is_pct, amount, _) in specs {
        let holder = mod_holder(source, guids[caster_idx], op, is_pct, amount);
        if caster_idx == 0 {
            map.unit_base_mut(player)
                .expect("player base")
                .auras
                .push(holder);
        } else {
            map.creature_mut(creature)
                .expect("creature")
                .unit
                .auras
                .push(holder);
        }
    }
    let _ = map.drain_events();
    // GAT-16a gate precondition: the item-single trace casts with
    // items I1/I2/I3, so the entries must be present in inventory
    // (production item use always has the used stack). The fixture
    // protos carry no charged slots, so presence alone passes.
    let mut fix = Fixture { map, stores, guids };
    for entry in [I1, I2, I3] {
        stage_equip_row(&mut fix, player, entry);
    }
    fix
}

// Step parsing.

struct ItemRow {
    spell: u32,
    cd: i32,
    cat: u32,
    catcd: i32,
}

struct EquipRow {
    spell: u32,
    trig: u32,
}

struct StoreEntry {
    caster: usize,
    key: u32,
    expiry: u32,
    item: u32,
    perm: bool,
    cat: u32,
    spell: u32,
}

struct Step {
    id: u32,
    trace: String,
    idx: u32,
    now: u32,
    caster: usize,
    isplayer: bool,
    action: String,
    spell: u32,
    fields: [u32; 8],
    triggered: bool,
    item_entry: u32,
    rows: Vec<ItemRow>,
    equip_entry: u32,
    equip_flags: u32,
    equip_rows: Vec<EquipRow>,
    forced: u32,
    gcd_flat: i32,
    gcd_pct: i32,
    cd_flat: i32,
    cd_pct: i32,
    gate: String,
    gcd: Vec<(usize, u32)>,
    store: Vec<StoreEntry>,
}

fn step_tag(id: u32, err: &str) -> String {
    format!("step id {id}: {err}")
}

fn parse_step(id: u32, val: &Json) -> Result<Step, String> {
    let obj = as_obj(val, "step").map_err(|err| step_tag(id, &err))?;
    let fname = get(obj, "fn")
        .and_then(|v| as_str(v, "fn"))
        .map_err(|err| step_tag(id, &err))?;
    if fname != "cd_step" {
        return Err(step_tag(id, &format!("fn is '{fname}'")));
    }
    let inputs = get(obj, "in")
        .and_then(|v| as_obj(v, "in"))
        .map_err(|err| step_tag(id, &err))?;
    let lean = get(obj, "lean")
        .and_then(|v| as_obj(v, "lean"))
        .map_err(|err| step_tag(id, &err))?;
    let tag = |err: String| step_tag(id, &err);
    let fields = get(inputs, "fields").and_then(|v| as_obj(v, "fields"))?;
    let item = get(inputs, "item").and_then(|v| as_obj(v, "item"))?;
    let rows = get(item, "rows").and_then(|v| as_arr(v, "rows"))?;
    let gcd_mods = get(inputs, "gcd_mods").and_then(|v| as_obj(v, "gcd_mods"))?;
    let cd_mods = get(inputs, "cd_mods").and_then(|v| as_obj(v, "cd_mods"))?;
    let mut parsed_rows = Vec::new();
    for (n, row) in rows.iter().enumerate() {
        let row = as_obj(row, &format!("rows[{n}]"))?;
        parsed_rows.push(ItemRow {
            spell: as_u32(get(row, "spell")?, "rows.spell").map_err(tag)?,
            cd: as_i32(get(row, "cd")?, "rows.cd").map_err(tag)?,
            cat: as_u32(get(row, "cat")?, "rows.cat").map_err(tag)?,
            catcd: as_i32(get(row, "catcd")?, "rows.catcd").map_err(tag)?,
        });
    }
    let (equip_entry, equip_flags, equip_rows) = parse_equip(inputs, id).map_err(tag)?;
    let gcd_obj = get(lean, "gcd").and_then(|v| as_obj(v, "gcd"))?;
    let mut gcd = Vec::new();
    for (key, val) in gcd_obj {
        let idx: usize = key
            .parse()
            .map_err(|_| step_tag(id, &format!("bad gcd key '{key}'")))?;
        gcd.push((idx, as_u32(val, "gcd val").map_err(tag)?));
    }
    let store_arr = get(lean, "store").and_then(|v| as_arr(v, "store"))?;
    let mut store = Vec::new();
    for (n, entry) in store_arr.iter().enumerate() {
        let entry = as_obj(entry, &format!("store[{n}]")).map_err(tag)?;
        let caster = as_u32(get(entry, "caster").map_err(tag)?, "caster").map_err(tag)?;
        let caster = usize::try_from(caster).map_err(|_| step_tag(id, "caster index huge"))?;
        store.push(StoreEntry {
            caster,
            key: as_u32(get(entry, "key").map_err(tag)?, "key").map_err(tag)?,
            expiry: as_u32(get(entry, "expiry").map_err(tag)?, "expiry").map_err(tag)?,
            item: as_u32(get(entry, "item").map_err(tag)?, "item").map_err(tag)?,
            perm: as_bool(get(entry, "perm").map_err(tag)?, "perm").map_err(tag)?,
            cat: as_u32(get(entry, "cat").map_err(tag)?, "cat").map_err(tag)?,
            spell: as_u32(get(entry, "spell").map_err(tag)?, "spell").map_err(tag)?,
        });
    }
    let caster = as_u32(get(inputs, "caster").map_err(tag)?, "caster").map_err(tag)?;
    let caster = usize::try_from(caster).map_err(|_| step_tag(id, "caster huge"))?;
    Ok(Step {
        id,
        trace: as_str(get(inputs, "trace").map_err(tag)?, "trace")
            .map_err(tag)?
            .to_owned(),
        idx: as_u32(get(inputs, "step").map_err(tag)?, "step").map_err(tag)?,
        now: as_u32(get(inputs, "now").map_err(tag)?, "now").map_err(tag)?,
        caster,
        isplayer: as_bool(get(inputs, "isplayer").map_err(tag)?, "isplayer").map_err(tag)?,
        action: as_str(get(inputs, "action").map_err(tag)?, "action")
            .map_err(tag)?
            .to_owned(),
        spell: as_u32(get(inputs, "spell").map_err(tag)?, "spell").map_err(tag)?,
        fields: [
            as_u32(get(fields, "id").map_err(tag)?, "fields.id").map_err(tag)?,
            as_u32(get(fields, "cat").map_err(tag)?, "fields.cat").map_err(tag)?,
            as_u32(get(fields, "attr").map_err(tag)?, "fields.attr").map_err(tag)?,
            as_u32(get(fields, "ex3").map_err(tag)?, "fields.ex3").map_err(tag)?,
            as_u32(get(fields, "rec").map_err(tag)?, "fields.rec").map_err(tag)?,
            as_u32(get(fields, "catrec").map_err(tag)?, "fields.catrec").map_err(tag)?,
            as_u32(get(fields, "startcat").map_err(tag)?, "fields.startcat").map_err(tag)?,
            as_u32(get(fields, "startrec").map_err(tag)?, "fields.startrec").map_err(tag)?,
        ],
        triggered: as_bool(get(inputs, "triggered").map_err(tag)?, "triggered").map_err(tag)?,
        item_entry: as_u32(get(item, "entry").map_err(tag)?, "item.entry").map_err(tag)?,
        rows: parsed_rows,
        equip_entry,
        equip_flags,
        equip_rows,
        forced: as_u32(get(inputs, "forced").map_err(tag)?, "forced").map_err(tag)?,
        gcd_flat: as_i32(get(gcd_mods, "flat").map_err(tag)?, "gcd.flat").map_err(tag)?,
        gcd_pct: as_i32(get(gcd_mods, "pct").map_err(tag)?, "gcd.pct").map_err(tag)?,
        cd_flat: as_i32(get(cd_mods, "flat").map_err(tag)?, "cd.flat").map_err(tag)?,
        cd_pct: as_i32(get(cd_mods, "pct").map_err(tag)?, "cd.pct").map_err(tag)?,
        gate: as_str(get(lean, "gate").map_err(tag)?, "gate")
            .map_err(tag)?
            .to_owned(),
        gcd,
        store,
    })
}

/// Parse the `equip` object (entry, flags, spell/trigger rows).
/// The key rides only on equip steps; every other action omits it.
fn parse_equip(
    inputs: &BTreeMap<String, Json>,
    id: u32,
) -> Result<(u32, u32, Vec<EquipRow>), String> {
    let tag = |err: String| step_tag(id, &err);
    match get(inputs, "equip") {
        Ok(val) => {
            let equip = as_obj(val, "equip").map_err(tag)?;
            let erows = get(equip, "rows")
                .and_then(|v| as_arr(v, "equip.rows"))
                .map_err(tag)?;
            let mut parsed = Vec::new();
            for (n, row) in erows.iter().enumerate() {
                let row = as_obj(row, &format!("equip.rows[{n}]")).map_err(tag)?;
                parsed.push(EquipRow {
                    spell: as_u32(get(row, "spell").map_err(tag)?, "equip.spell").map_err(tag)?,
                    trig: as_u32(get(row, "trig").map_err(tag)?, "equip.trig").map_err(tag)?,
                });
            }
            Ok((
                as_u32(get(equip, "entry").map_err(tag)?, "equip.entry").map_err(tag)?,
                as_u32(get(equip, "flags").map_err(tag)?, "equip.flags").map_err(tag)?,
                parsed,
            ))
        }
        Err(_) => Ok((0, 0, Vec::new())),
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

fn entry_key(e: &StoreEntry) -> StoreRow {
    (e.caster, e.key, e.expiry, e.item, e.perm, e.cat, e.spell)
}

/// Snapshot the Rust machine state: per-guid `gcd_until_ms` plus the
/// whole cooldown map as `(caster idx, key, expiry, item, perm, cat,
/// spell)` with `caster idx` resolved through the fixture guids (an
/// unknown guid fails: entries must never leak to another caster).
fn snapshot(fix: &Fixture) -> Result<MachineState, String> {
    let mut gcd = [0u32; 2];
    for (n, guid) in fix.guids.iter().enumerate() {
        gcd[n] = fix
            .map
            .unit_base(*guid)
            .ok_or_else(|| format!("unit base missing for caster {n}"))?
            .gcd_until_ms;
    }
    let mut store = Vec::new();
    for ((guid, key), entry) in &fix.map.cooldowns {
        let caster = fix
            .guids
            .iter()
            .position(|g| g == guid)
            .ok_or_else(|| format!("cooldown entry leaked to unknown guid {guid:?}"))?;
        store.push((
            caster,
            *key,
            entry.expiry_ms,
            entry.item_id,
            entry.permanent,
            entry.category,
            entry.spell_id,
        ));
    }
    store.sort_unstable();
    Ok((gcd[0], gcd[1], store))
}

#[allow(clippy::too_many_lines)]
fn check_fixture(ctx: &mut Ctx, fix: &Fixture, step: &Step) {
    let here = format!("{}:{} (id {})", step.trace, step.idx, step.id);
    if step.caster > 1 {
        return ctx.fail(format!("{here}: caster index {} out of range", step.caster));
    }
    let guid = fix.guids[step.caster];
    if guid.is_player() != step.isplayer {
        ctx.fail(format!("{here}: isplayer drift"));
    }
    // Spell drift: the 8 cooldown fields must match the golden inputs.
    match fix.stores.spells.get(step.spell) {
        None => ctx.fail(format!(
            "{}: spell {} missing from fixture",
            here, step.spell
        )),
        Some(entry) => {
            let got = [
                entry.id,
                entry.category,
                entry.attributes,
                entry.attributes_ex3,
                entry.recovery_time,
                entry.category_recovery_time,
                entry.start_recovery_category,
                entry.start_recovery_time,
            ];
            if got != step.fields {
                ctx.fail(format!(
                    "{here}: spell {} fields drift: fixture {got:?}, golden {:?}",
                    step.spell, step.fields
                ));
            }
        }
    }
    // Item drift: nonzero fixture rows must equal the golden rows.
    if step.item_entry == 0 {
        if !step.rows.is_empty() {
            ctx.fail(format!("{here}: entry 0 with golden rows"));
        }
    } else {
        match fix.stores.item_prototypes.get(step.item_entry) {
            None => ctx.fail(format!(
                "{}: item {} missing from fixture",
                here, step.item_entry
            )),
            Some(proto) => {
                let fixture: Vec<(u32, i32, u32, i32)> = proto
                    .spells
                    .iter()
                    .filter(|row| row.spell_id != 0)
                    .map(|row| {
                        (
                            row.spell_id,
                            row.cooldown,
                            row.category,
                            row.category_cooldown,
                        )
                    })
                    .collect();
                let golden: Vec<(u32, i32, u32, i32)> = step
                    .rows
                    .iter()
                    .map(|row| (row.spell, row.cd, row.cat, row.catcd))
                    .collect();
                if fixture != golden {
                    ctx.fail(format!(
                        "{here}: item {} rows drift: fixture {fixture:?}, golden {golden:?}",
                        step.item_entry
                    ));
                }
            }
        }
    }
    // Equip drift: the `equip` object rides only on equip steps;
    // its flags plus leading rows must equal the fixture proto's,
    // and the proto's remaining rows must be default (the golden
    // rows are the proto's first N rows by construction).
    if step.action == "equip" {
        if step.equip_entry == 0 {
            ctx.fail(format!("{here}: equip step with entry 0"));
        } else {
            match fix.stores.item_prototypes.get(step.equip_entry) {
                None => ctx.fail(format!(
                    "{}: equip item {} missing from fixture",
                    here, step.equip_entry
                )),
                Some(proto) => {
                    if proto.flags != step.equip_flags {
                        ctx.fail(format!(
                            "{here}: equip {} flags drift: fixture {}, golden {}",
                            step.equip_entry, proto.flags, step.equip_flags
                        ));
                    }
                    let fixture: Vec<(u32, u32)> = proto
                        .spells
                        .iter()
                        .take(step.equip_rows.len())
                        .map(|row| (row.spell_id, row.trigger))
                        .collect();
                    let golden: Vec<(u32, u32)> = step
                        .equip_rows
                        .iter()
                        .map(|row| (row.spell, row.trig))
                        .collect();
                    if fixture != golden {
                        ctx.fail(format!(
                            "{here}: equip {} rows drift: fixture {fixture:?}, golden {golden:?}",
                            step.equip_entry
                        ));
                    }
                    let tail_clean = proto
                        .spells
                        .iter()
                        .skip(step.equip_rows.len())
                        .all(|row| row.spell_id == 0 && row.trigger == 0);
                    if !tail_clean {
                        ctx.fail(format!(
                            "{here}: equip {} has meaningful rows past the golden prefix",
                            step.equip_entry
                        ));
                    }
                }
            }
        }
    } else if step.equip_entry != 0 || !step.equip_rows.is_empty() {
        ctx.fail(format!("{here}: non-equip step carries equip inputs"));
    }
    // Mod drift: the installed holders must equal the trace plan, and
    // the golden sums must equal the sums over the counting specs.
    let (plan_caster, specs) = holder_plan(&step.trace);
    for (n, guid) in fix.guids.iter().enumerate() {
        let holders = fix.map.aura_holders(*guid);
        if n == plan_caster {
            if holders.len() != specs.len() {
                ctx.fail(format!(
                    "{here}: caster {n} holds {} holders, plan has {}",
                    holders.len(),
                    specs.len()
                ));
                continue;
            }
            for (holder, spec) in holders.iter().zip(specs.iter()) {
                let effect = holder.effects[0].as_ref();
                let got = (
                    holder.spell_id,
                    effect.map(|e| e.misc_value),
                    effect.map(|e| e.aura_type),
                    effect.map(|e| e.amount),
                );
                let want_type = if spec.2 {
                    aura_type::ADD_PCT_MODIFIER
                } else {
                    aura_type::ADD_FLAT_MODIFIER
                };
                if got.0 != spec.0
                    || got.1 != i32::try_from(spec.1).ok()
                    || got.2 != Some(want_type)
                    || got.3 != Some(spec.3)
                {
                    ctx.fail(format!("{here}: holder drift: got {got:?}"));
                }
            }
        } else if !holders.is_empty() {
            ctx.fail(format!(
                "{here}: caster {n} holds {} stray holders",
                holders.len()
            ));
        }
    }
    let mut sums = [0i32; 4];
    for &(_, op, is_pct, amount, counts) in specs {
        if !counts {
            continue;
        }
        let base = if op == spellmod::GLOBAL_COOLDOWN {
            0
        } else if op == spellmod::COOLDOWN {
            2
        } else {
            ctx.fail(format!("{here}: counting spec on op {op}"));
            continue;
        };
        sums[base + usize::from(is_pct)] = sums[base + usize::from(is_pct)].saturating_add(amount);
    }
    if [step.gcd_flat, step.gcd_pct, step.cd_flat, step.cd_pct] != sums {
        ctx.fail(format!(
            "{here}: golden sums [{}, {}, {}, {}] != plan {sums:?}",
            step.gcd_flat, step.gcd_pct, step.cd_flat, step.cd_pct
        ));
    }
}

/// Stage one count of `entry` at a free main-bag slot for an
/// equip replay step. Returns the source position for
/// `auto_equip_item`, or `None` when the bag is full.
fn stage_equip_row(fix: &mut Fixture, guid: ObjectGuid, entry: u32) -> Option<InvPos> {
    let slot = (INVENTORY_SLOT_ITEM_START..INVENTORY_SLOT_ITEM_END).find(|slot| {
        !fix.map.players.get(&guid).is_some_and(|e| {
            e.player
                .deferred
                .inventory
                .iter()
                .any(|r| r.bag == 0 && r.slot == *slot)
        })
    })?;
    let item_guid = fix.map.stores.generate_item_guid();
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
            item_guid,
            item_id: entry,
            generated_loot: 0,
        },
        bag: 0,
        slot,
    };
    fix.map
        .players
        .get_mut(&guid)?
        .player
        .deferred
        .inventory
        .push(row);
    Some(InvPos::new(BAG_MAIN, slot))
}

#[allow(clippy::too_many_lines)]
fn check_step(ctx: &mut Ctx, fix: &mut Fixture, step: &Step) {
    let here = format!("{}:{} (id {})", step.trace, step.idx, step.id);
    *ctx.per_trace.entry(step.trace.clone()).or_insert(0) += 1;
    check_fixture(ctx, fix, step);
    if step.caster > 1 {
        return;
    }
    fix.map.now_ms = step.now;
    let guid = fix.guids[step.caster];
    let pre = match snapshot(fix) {
        Ok(state) => state,
        Err(err) => return ctx.fail(format!("{here}: pre snapshot: {err}")),
    };
    let Some(spell) = fix.stores.spells.get(step.spell).cloned() else {
        return ctx.fail(format!("{}: spell {} missing", here, step.spell));
    };
    match step.action.as_str() {
        "cast" | "start" => {
            let options = CastOptions {
                triggered: step.triggered,
                skip_known: true,
                cast_item: if step.item_entry == 0 {
                    None
                } else {
                    Some(CastItemCtx {
                        item_guid: 0,
                        item_entry: step.item_entry,
                    })
                },
                ..Default::default()
            };
            let outcome = fix
                .map
                .cast_spell(guid, step.spell, CastTarget::SelfCast, options);
            if step.gate == "allow" {
                if outcome != CastOutcome::Started {
                    ctx.fail(format!("{here}: golden allow, rust {outcome:?}"));
                }
            } else if let Some(code) = step.gate.strip_prefix("deny:") {
                let Ok(want) = code.parse::<u8>() else {
                    ctx.fail(format!("{here}: bad deny gate '{}'", step.gate));
                    return;
                };
                if outcome != CastOutcome::Failed(want) {
                    ctx.fail(format!("{here}: golden deny:{want}, rust {outcome:?}"));
                }
            } else {
                ctx.fail(format!(
                    "{here}: bad gate '{}' for {}",
                    step.gate, step.action
                ));
            }
            // Slot shape on allow: a timed `start` stays preparing
            // (arm only — the post-state diff proves no execution);
            // every `cast` step and every instant `start` executes
            // synchronously and leaves no slot.
            if step.gate == "allow" {
                let timed =
                    step.action == "start" && spell.cast_time_ms(&fix.stores.spells.tables) > 0;
                let pending = fix.map.casts.contains_key(&guid);
                if timed != pending {
                    ctx.fail(format!("{here}: start timed={timed} pending={pending}"));
                }
            }
            // Triggered casts skip the GCD arm (GCD-1): the counter
            // is unchanged no matter what the adds did.
            if step.triggered {
                let post_gcd = fix.map.unit_base(guid).map_or(u32::MAX, |u| u.gcd_until_ms);
                let pre_gcd = if step.caster == 0 { pre.0 } else { pre.1 };
                if post_gcd != pre_gcd {
                    ctx.fail(format!(
                        "{here}: triggered cast moved gcd {pre_gcd} -> {post_gcd}"
                    ));
                }
                ctx.hit("triggered-gcd-skip", step);
            }
            // GCD start-time arm (EXC-GCD-1 closed, EXC-GCD-4 CLOSED):
            // unmodded allows stamp start-`now` + base − the 100 ms
            // map-update tick (floored at 1, mirroring `gcdDuration`),
            // for full `cast` steps (start == execution) and `start`
            // steps alike.
            if step.gate == "allow"
                && !step.triggered
                && step.fields[7] > 0
                && step.gcd_flat == 0
                && step.gcd_pct == 0
            {
                let post_gcd = fix.map.unit_base(guid).map_or(u32::MAX, |u| u.gcd_until_ms);
                if post_gcd != step.now + step.fields[7].saturating_sub(100).max(1) {
                    ctx.fail(format!(
                        "{here}: gcd-start-arm: gcd {post_gcd} != start {} + {}",
                        step.now, step.fields[7]
                    ));
                }
                ctx.hit("gcd-start-arm", step);
            }
            // EXC-GATE-7 CLOSED (JEF-559): on-event denies carry
            // the golden code (23 post-fix; Rust agrees with Lean).
            if step.gate.starts_with("deny:") && step.fields[2] & ATTR_COOLDOWN_ON_EVENT != 0 {
                let want: u8 = step
                    .gate
                    .strip_prefix("deny:")
                    .unwrap_or("?")
                    .parse()
                    .unwrap_or(255);
                if outcome != CastOutcome::Failed(want) {
                    ctx.fail(format!("{here}: EXC-GATE-7: rust {outcome:?}"));
                }
                ctx.hit("exc-gate-7", step);
            }
            // Denied attempts change nothing (EXC-GCD-4: the absolute
            // `until` never ticks down on a no-op step).
            if step.gate.starts_with("deny:") {
                match snapshot(fix) {
                    Ok(post) if post == pre => ctx.hit("exc-gcd-4", step),
                    Ok(_) => ctx.fail(format!("{here}: deny step mutated state")),
                    Err(err) => ctx.fail(format!("{here}: post snapshot: {err}")),
                }
            }
        }
        "finish" => {
            if step.gate != "na" {
                ctx.fail(format!("{here}: finish gate '{}'", step.gate));
            }
            // The pending cast must exist: a mispaired script fails
            // here instead of ticking nothing into a confusing diff.
            let Some(cast) = fix.map.casts.get(&guid) else {
                ctx.fail(format!("{here}: finish with no pending cast"));
                return;
            };
            if cast.spell_id != step.spell {
                ctx.fail(format!(
                    "{here}: finish spell {} != pending {}",
                    step.spell, cast.spell_id
                ));
            }
            let pre_gcd = fix.map.unit_base(guid).map_or(u32::MAX, |u| u.gcd_until_ms);
            // Tick exactly the remaining cast time: the scripted
            // `now_ms` (set above) stamps the cooldowns, the tick
            // only runs the real execution.
            let tick = u32::try_from(cast.remaining_ms).unwrap_or(0);
            fix.map.update_casts(tick);
            if fix.map.casts.contains_key(&guid) {
                ctx.fail(format!("{here}: finish left a pending cast"));
            }
            // Execution never re-arms (EXC-GCD-1 closed).
            let post_gcd = fix.map.unit_base(guid).map_or(u32::MAX, |u| u.gcd_until_ms);
            if post_gcd != pre_gcd {
                ctx.fail(format!("{here}: finish moved gcd {pre_gcd} -> {post_gcd}"));
            }
            ctx.hit("gcd-finish-split", step);
        }
        "interrupt" => {
            if step.gate != "na" {
                ctx.fail(format!("{here}: interrupt gate '{}'", step.gate));
            }
            if !fix.map.casts.contains_key(&guid) {
                ctx.fail(format!("{here}: interrupt with no pending cast"));
                return;
            }
            fix.map.cancel_cast(guid, true);
            if fix.map.casts.contains_key(&guid) {
                ctx.fail(format!("{here}: interrupt left a pending cast"));
            }
        }
        "proc" => {
            if step.gate != "na" {
                ctx.fail(format!("{here}: proc gate '{}'", step.gate));
            }
            fix.map
                .add_cooldowns(guid, &spell, &mut Vec::new(), Some(step.forced));
        }
        "fade" => {
            if step.gate != "na" {
                ctx.fail(format!("{here}: fade gate '{}'", step.gate));
            }
            let idx = fix
                .map
                .unit_base(guid)
                .map_or(usize::MAX, |u| u.auras.len());
            let holder = AuraHolder::new(step.spell, guid, 60, -1, true, false);
            match fix.map.unit_base_mut(guid) {
                Some(base) => base.auras.push(holder),
                None => return ctx.fail(format!("{here}: unit base missing for fade")),
            }
            fix.map.remove_aura_at(guid, idx);
        }
        "equip" => {
            if step.gate != "na" {
                ctx.fail(format!("{here}: equip gate '{}'", step.gate));
            }
            let Some(src) = stage_equip_row(fix, guid, step.equip_entry) else {
                return ctx.fail(format!("{here}: no free bag slot for equip replay"));
            };
            fix.map.auto_equip_item(guid, src);
            let equipped = fix.map.players.get(&guid).is_some_and(|e| {
                e.player.deferred.inventory.iter().any(|r| {
                    r.bag == 0 && r.slot < EQUIPMENT_SLOT_END && r.item.item_id == step.equip_entry
                })
            });
            if !equipped {
                ctx.fail(format!(
                    "{here}: equip replay failed to equip {}",
                    step.equip_entry
                ));
            }
        }
        other => return ctx.fail(format!("{here}: unknown action '{other}'")),
    }
    // Post-state diff: full gcd + store agreement at every step.
    let post = match snapshot(fix) {
        Ok(state) => state,
        Err(err) => return ctx.fail(format!("{here}: post snapshot: {err}")),
    };
    let mut golden_gcd = [None; 2];
    for &(idx, val) in &step.gcd {
        if idx > 1 {
            ctx.fail(format!("{here}: golden gcd caster {idx} out of range"));
            continue;
        }
        golden_gcd[idx] = Some(val);
    }
    for (n, want) in golden_gcd.iter().enumerate() {
        let got = if n == 0 { post.0 } else { post.1 };
        match want {
            Some(val) if got == *val => {}
            Some(val) => ctx.fail(format!("{here}: gcd[{n}] golden {val}, rust {got}")),
            // Casters outside the trace are never touched.
            None if got == 0 => {}
            None => ctx.fail(format!("{here}: idle caster {n} gcd {got}")),
        }
    }
    let mut golden_store: Vec<StoreRow> = step.store.iter().map(entry_key).collect();
    golden_store.sort_unstable();
    if post.2 != golden_store {
        ctx.fail(format!(
            "{here}: store drift:\n  golden {golden_store:?}\n  rust   {:?}",
            post.2
        ));
    }
    check_pins(ctx, step, &pre, &post);
}

/// Named exact-predicate pins over the post-step state.
#[allow(clippy::too_many_lines)]
fn check_pins(ctx: &mut Ctx, step: &Step, pre: &MachineState, post: &MachineState) {
    let here = format!("{}:{} (id {})", step.trace, step.idx, step.id);
    let post_gcd = if step.caster == 0 { post.0 } else { post.1 };
    // EXC-GCD-2 CLOSED (557-GCD2): per-category map, different
    // categories do not share (S4/startcat 2 allowed past
    // S1/startcat 1's GCD); same-category denial is pinned by
    // `gcd-twocat:2` deny:60 through the gate.
    if step.trace == "gcd-twocat" && step.idx == 1 {
        if step.gate != "allow" {
            ctx.fail(format!("{here}: EXC-GCD-2: gate {}", step.gate));
        }
        ctx.hit("exc-gcd-2", step);
    }
    // EXC-GCD-3 + EXC-GCD-4: no haste clamp (1500 - 600 = 900),
    // minus the 100 ms map-update tick.
    if step.trace == "gcd-mod" && step.idx == 0 {
        if post_gcd != 800 {
            ctx.fail(format!("{here}: EXC-GCD-3: gcd {post_gcd}"));
        }
        ctx.hit("exc-gcd-3", step);
    }
    // EXC-CD-5 CLOSED: an unflagged (or zero-recovery) category
    // cooldown arms no GCD (the flagged re-arm is pinned by the
    // CD-5 probe in gate_trace_tests).
    if step.trace == "cat-boundary" && step.idx == 0 {
        let has_cat = post.2.iter().any(|e| e.1 == cat_key(38));
        if !has_cat || post_gcd != 0 {
            ctx.fail(format!(
                "{here}: EXC-CD-5: gcd {post_gcd}, store {:?}",
                post.2
            ));
        }
        ctx.hit("exc-cd-5", step);
    }
    // EXC-GCD-6: a +flat GCD mod on a zero-time spell arms nothing.
    if step.trace == "gcd-zero" && step.idx == 0 {
        if post_gcd != 0 {
            ctx.fail(format!("{here}: EXC-GCD-6: gcd {post_gcd}"));
        }
        ctx.hit("exc-gcd-6", step);
    }
    // EXC-CD-8 CLOSED: the plain path mods exactly one recovery —
    // the spell side here (7100), the category stays raw (8000);
    // the item path mods the spell recovery only (3100/12000).
    if step.trace == "double-mod" && step.idx == 0 {
        let spell_ok = post.2.iter().any(|e| e.1 == S8 && e.2 == 7100);
        let cat_ok = post.2.iter().any(|e| e.1 == cat_key(9) && e.2 == 8000);
        if !spell_ok || !cat_ok {
            ctx.fail(format!("{here}: EXC-CD-8 plain: {:?}", post.2));
        }
        ctx.hit("exc-cd-8", step);
    }
    if step.trace == "item-single" && step.idx == 0 {
        let spell_ok = post.2.iter().any(|e| e.1 == S12 && e.2 == 3100);
        let cat_ok = post.2.iter().any(|e| e.1 == cat_key(6) && e.2 == 12000);
        if !spell_ok || !cat_ok {
            ctx.fail(format!("{here}: EXC-CD-8 item: {:?}", post.2));
        }
        ctx.hit("exc-cd-8", step);
    }
    // EXC-CD-9 NARROWED: a recovery floored to 0 inserts no SPELL
    // entry (saturation precedent, kept), but the category entry
    // still records the raw recovery — the single mod went to the
    // floored spell side (`Player.cpp:21933-21937` choosing).
    if step.trace == "cdfloor" && step.idx == 0 {
        let spell_absent = !post.2.iter().any(|e| e.1 == S8);
        let cat_ok = post.2.iter().any(|e| e.1 == cat_key(9) && e.2 == 8000);
        if !spell_absent || !cat_ok {
            ctx.fail(format!("{here}: EXC-CD-9: {:?}", post.2));
        }
        ctx.hit("exc-cd-9", step);
    }
    // EXC-CD-10: no keys outside the spell/category shapes (the full
    // store diff already pins absence of stray writes; this names it).
    let known_cats = [38u32, 7, 9, 5, 6];
    let known_spells = [S1, S2, S3, S4, S5, S6, S7, S8, S9, S10, S11, S12, S13];
    for entry in &post.2 {
        if entry.1 < CATEGORY_TAG {
            if !known_spells.contains(&entry.1) {
                ctx.fail(format!("{here}: EXC-CD-10: stray spell key {}", entry.1));
            }
        } else if !known_cats.contains(&(entry.1 & !CATEGORY_TAG)) {
            ctx.fail(format!("{here}: EXC-CD-10: stray category key {}", entry.1));
        }
    }
    ctx.hit("exc-cd-10", step);
    // EXC-GATE-11 CLOSED by JEF-560: the gate is player-only, so the
    // creature with a live CD passes (oracle-true `allow` at bodies:
    // `Spell.cpp:5482` gates `IsPlayer` casters only).
    if step.trace == "creature" && step.idx == 1 {
        if step.gate != "allow" {
            ctx.fail(format!("{here}: EXC-GATE-11: gate {}", step.gate));
        }
        ctx.hit("exc-gate-11", step);
    }
    // Guard no-refresh (CD-5): the triggered recast executes but
    // leaves the running cooldown untouched.
    if step.trace == "triggered-guard" && step.idx == 1 {
        if post.2 != pre.2 {
            ctx.fail(format!("{here}: guard refreshed: {:?}", post.2));
        }
        ctx.hit("guard-no-refresh", step);
    }
    // Timed start (EXC-GCD-1 closed): the start stamps start-`now`
    // + base minus the 100 ms tick, with an empty store — nothing
    // executed yet.
    if step.trace == "gcd-timed-start" && step.idx == 0 {
        if post_gcd != 1400 || !post.2.is_empty() {
            ctx.fail(format!(
                "{here}: gcd-timed-start arm: gcd {post_gcd}, store {:?}",
                post.2
            ));
        }
        ctx.hit("gcd-timed-start-arm", step);
    }
    // Finish stamps cooldowns at finish-`now` while the GCD keeps
    // its start stamp (execution-arming would stamp 2000).
    if step.trace == "gcd-timed-start" && step.idx == 1 {
        let spell_ok = post.2.iter().any(|e| e.1 == S13 && e.2 == 8500);
        let cat_ok = post.2.iter().any(|e| e.1 == cat_key(7) && e.2 == 20500);
        if post_gcd != 1400 || !spell_ok || !cat_ok {
            ctx.fail(format!(
                "{here}: gcd-finish-split: gcd {post_gcd}, store {:?}",
                post.2
            ));
        }
        ctx.hit("gcd-finish-split", step);
    }
    // The in-window deny reads the START stamp through the modeled
    // gate (EXC-GCD-2 CLOSED: same-category window; stamp 2400 denies
    // at 1500; the window runs from start; different-category idx2
    // allows, pinned by the gate).
    if step.trace == "gcd-timed-start" && step.idx == 3 {
        if step.gate != "deny:60" || post_gcd != 2400 {
            ctx.fail(format!(
                "{here}: gcd-window-deny: gate {} gcd {post_gcd}",
                step.gate
            ));
        }
        ctx.hit("gcd-window-deny", step);
    }
    // Interrupt clears the armed GCD; the store stays empty.
    if step.trace == "gcd-interrupt" && step.idx == 1 {
        if post_gcd != 0 || !post.2.is_empty() {
            ctx.fail(format!(
                "{here}: gcd-interrupt-reset: gcd {post_gcd}, store {:?}",
                post.2
            ));
        }
        ctx.hit("gcd-interrupt-reset", step);
    }
    // Equip lockout (JEF-475): a seeding equip grows the store.
    if step.action == "equip" && post.2.len() > pre.2.len() {
        ctx.hit("equip-lockout-seeded", step);
    }
    // Equip exemption: a flagged/skipped equip leaves the store
    // untouched (the guard re-fire on equip-guard:1 hits here too).
    if step.action == "equip" && post.2 == pre.2 {
        ctx.hit("equip-exempt", step);
    }
    // Equip guard: re-equipping the same on-use spell while its
    // lockout runs keeps the original expiry (30000, not 31000).
    if step.trace == "equip-guard" && step.idx == 1 {
        let kept = post.2.iter().any(|e| e.1 == S10 && e.2 == 30000);
        if post.2 != pre.2 || !kept {
            ctx.fail(format!("{here}: equip-guard-kept: {:?}", post.2));
        }
        ctx.hit("equip-guard-kept", step);
    }
}

fn print_report(ctx: &Ctx, count: u32) {
    println!("steps: {count}");
    for (trace, n) in &ctx.per_trace {
        println!("  {trace}: {n}");
    }
    for pin in [
        "gcd-start-arm",
        "gcd-timed-start-arm",
        "gcd-window-deny",
        "gcd-finish-split",
        "gcd-interrupt-reset",
        "exc-gcd-2",
        "exc-gcd-3",
        "exc-gcd-4",
        "exc-cd-5",
        "exc-gcd-6",
        "exc-gate-7",
        "exc-cd-8",
        "exc-cd-9",
        "exc-cd-10",
        "exc-gate-11",
        "triggered-gcd-skip",
        "guard-no-refresh",
        "equip-lockout-seeded",
        "equip-exempt",
        "equip-guard-kept",
    ] {
        let hits = ctx.pins.get(pin).map_or(0, Vec::len);
        println!("  pin {pin}: {hits}");
    }
}

fn golden_path() -> PathBuf {
    if let Ok(path) = std::env::var("AZEROTH_GOLDENS") {
        return PathBuf::from(path);
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../lean/goldens/cd.jsonl")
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
    match Command::new(&bin).arg("trace").output() {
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
fn lean_cooldown_traces_match_rust() {
    let path = golden_path();
    let bytes = match std::fs::read(&path) {
        Ok(found) => found,
        Err(err) => panic!("read {}: {err}", path.display()),
    };
    let text = match String::from_utf8(bytes.clone()) {
        Ok(found) => found,
        Err(err) => panic!("goldens not UTF-8: {err}"),
    };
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
        let mut fix = setup(trace, u64::try_from(n).unwrap_or(0) + 1);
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
    if steps.len() as u32 != EXPECTED_STEPS {
        ctx.fail(format!(
            "expected {EXPECTED_STEPS} steps, got {}",
            steps.len()
        ));
    }
    for pin in [
        "gcd-start-arm",
        "gcd-timed-start-arm",
        "gcd-window-deny",
        "gcd-finish-split",
        "gcd-interrupt-reset",
        "exc-gcd-2",
        "exc-gcd-3",
        "exc-gcd-4",
        "exc-cd-5",
        "exc-gcd-6",
        "exc-gate-7",
        "exc-cd-8",
        "exc-cd-9",
        "exc-cd-10",
        "exc-gate-11",
        "triggered-gcd-skip",
        "guard-no-refresh",
        "equip-lockout-seeded",
        "equip-exempt",
        "equip-guard-kept",
    ] {
        if ctx.pins.get(pin).is_none_or(Vec::is_empty) {
            ctx.fail(format!("pin {pin} never hit"));
        }
    }
    print_report(&ctx, steps.len() as u32);
    check_stability(&mut ctx, &bytes);
    assert!(
        ctx.fails.is_empty(),
        "{} failure(s):\n{}",
        ctx.fails.len(),
        ctx.fails.join("\n")
    );
}

/// W2b EXC-GCD-1 discrimination: the GCD arms at cast START, not at
/// execution (C++ `Spell::prepare`, `Spell.cpp:3593`). A 500 ms cast
/// stamps `start_now + gcd` the moment `cast_spell` returns
/// `Started`; finishing the cast later leaves the stamp untouched
/// while spell/category cooldowns stamp finish time. Fails on the
/// execution-arming code (start-time GCD reads 0, finish re-stamps).
#[test]
fn gcd_arms_at_cast_start_not_execution() {
    let mut fix = setup("gcd-timed-start", 999);
    let caster = fix.guids[0];
    fix.map.now_ms = 0;
    let outcome = fix.map.cast_spell(
        caster,
        S13,
        CastTarget::SelfCast,
        CastOptions {
            skip_known: true,
            ..Default::default()
        },
    );
    assert_eq!(outcome, CastOutcome::Started);
    // Still preparing: the slot holds the cast, nothing executed yet.
    assert!(fix.map.casts.contains_key(&caster));
    assert!(fix.map.cooldowns.is_empty());
    let gcd = fix.map.unit_base(caster).expect("caster base").gcd_until_ms;
    assert_eq!(gcd, 1400, "gcd stamps start time, not finish time");
    // Finish the 500 ms cast: cooldowns stamp finish now, gcd untouched.
    fix.map.now_ms = 500;
    fix.map.update_casts(500);
    assert!(!fix.map.casts.contains_key(&caster));
    let gcd = fix.map.unit_base(caster).expect("caster base").gcd_until_ms;
    assert_eq!(gcd, 1400, "execution must not re-arm the gcd");
    let spell_cd = fix
        .map
        .cooldowns
        .get(&(caster, S13))
        .expect("spell cooldown stamped at finish");
    assert_eq!(spell_cd.expiry_ms, 500 + 8000);
    let cat_cd = fix
        .map
        .cooldowns
        .get(&(caster, cat_key(7)))
        .expect("category cooldown stamped at finish");
    assert_eq!(cat_cd.expiry_ms, 500 + 20000);
    // The GCD window runs from start (EXC-GCD-2 CLOSED): S13 armed
    // category 2 at start; S1 is category 1, so a different-category
    // cast is NOT gated (C++ `HasGCD` checks only its own category).
    // Same-category window denial is pinned by `gcd-twocat:2`.
    let outcome = fix.map.cast_spell(
        caster,
        S1,
        CastTarget::SelfCast,
        CastOptions {
            skip_known: true,
            ..Default::default()
        },
    );
    assert_eq!(outcome, CastOutcome::Started);
}

/// W2b interrupt half: canceling a preparing cast clears the GCD it
/// armed at start (C++ `cancel()` in `PREPARING`,
/// `Spell.cpp:3632`), and the gate reads ready immediately after.
#[test]
fn gcd_resets_when_preparing_cast_interrupted() {
    let mut fix = setup("gcd-interrupt", 1000);
    let caster = fix.guids[0];
    fix.map.now_ms = 0;
    let outcome = fix.map.cast_spell(
        caster,
        S13,
        CastTarget::SelfCast,
        CastOptions {
            skip_known: true,
            ..Default::default()
        },
    );
    assert_eq!(outcome, CastOutcome::Started);
    assert_eq!(
        fix.map.unit_base(caster).expect("caster base").gcd_until_ms,
        1400
    );
    fix.map.now_ms = 250;
    fix.map.cancel_cast(caster, true);
    assert!(!fix.map.casts.contains_key(&caster));
    assert_eq!(
        fix.map.unit_base(caster).expect("caster base").gcd_until_ms,
        0,
        "interrupted preparing cast clears its gcd"
    );
    assert!(fix.map.cooldowns.is_empty());
    // The gate reads ready: an instant cast starts into the freed GCD.
    let outcome = fix.map.cast_spell(
        caster,
        S1,
        CastTarget::SelfCast,
        CastOptions {
            skip_known: true,
            ..Default::default()
        },
    );
    assert_eq!(outcome, CastOutcome::Started);
}
