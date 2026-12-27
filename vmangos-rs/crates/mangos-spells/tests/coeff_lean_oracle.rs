//! Coefficient golden-vector DRT, `side = spells` (JEF-428).
//!
//! Diffs every `side = spells` line of `lean/goldens/coeff.jsonl`
//! against the real entry math in
//! `vmangos-rs/crates/mangos-spells/src/entry.rs`
//! (`cast_time_ms`, `duration_ms`, `cast_time_for_bonus`,
//! `aura_max_ticks`, `level_penalty`, `default_coefficient`,
//! `custom_coefficient`, `is_area_effect_target`, `is_channeled`,
//! `spell_mod_apply`). The `side = map` lines are diffed by
//! `vmangos-rs/crates/mangos-map/src/coeff_oracle_tests.rs`;
//! this file skips them and asserts both its own count and the
//! total (the honor `side` precedent).
//!
//! Contract obligations:
//!
//! * Every `f32` input travels as bits + exact value + label; the
//!   test rebuilds the float from bits, re-parses the label, and
//!   asserts all three agree before running (a wrong constant
//!   fails loudly, never silently).
//! * `cast_time_for_bonus` runs through an exact-arithmetic
//!   (`i128`) mirror that is validated against the Lean echoes
//!   (`over`/`orig`/`pt_num`/`pt_den`/`pen`/predicate flags) and
//!   output on EVERY vector before the real `f32` fn is compared
//!   (the XP mirror precedent). The mirror failing means the
//!   mirror or the model is wrong; the real fn failing against a
//!   validated mirror means a knife-edge slipped through
//!   screening (PTOT-KNIFE / PENALTY-KNIFE — remove from the
//!   generator, never widen the comparison).
//! * Float outputs compare with relative tolerance `2e-6`
//!   (absolute floor `1e-9`): the longest chain under test is
//!   ~5 `f32` ops (`default_coefficient`), whose worst-case
//!   rounding stays two orders of magnitude below the gate.
//! * `spell_mod_apply` uses the same gate; its fixtures are
//!   exactly representable, so it passes far inside it.
//! * Integer/bool outputs compare exactly.
//!
//! Oracle legs (the JEF-429 gate wires the stability leg via
//! `ci.sh`; this test supports required-oracle mode now):
//! `AZEROTH_ORACLE_REQUIRED=1` turns a missing goldens file
//! into a failure instead of a skip.
//!
//! Zero manifest churn: `std` only plus the crate under test.

use mangos_spells::entry::{
    CastTimeEntry, DurationEntry, SpellDbcTables, SpellEffectData, SpellEntry, spell_mod_apply,
};
use std::collections::HashMap;

// ---------------------------------------------------------------------------
// Minimal JSON parser (objects, arrays, strings, integers, booleans only)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
enum Json {
    Obj(HashMap<String, Json>),
    Arr(Vec<Json>),
    Str(String),
    Int(i128),
    Bool(bool),
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

fn parse_json(text: &str) -> Json {
    let mut parser = Parser {
        bytes: text.as_bytes(),
        pos: 0,
    };
    parser.skip_ws();
    let value = parser.parse_value();
    parser.skip_ws();
    assert_eq!(
        parser.pos,
        parser.bytes.len(),
        "trailing bytes after JSON value: {text:?}"
    );
    value
}

impl Parser<'_> {
    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len()
            && matches!(self.bytes[self.pos], b' ' | b'\t' | b'\n' | b'\r')
        {
            self.pos += 1;
        }
    }

    fn expect(&mut self, byte: u8) {
        assert_eq!(
            self.bytes.get(self.pos),
            Some(&byte),
            "expected byte {byte} at {}",
            self.pos
        );
        self.pos += 1;
    }

    fn parse_value(&mut self) -> Json {
        match self.bytes[self.pos] {
            b'{' => self.parse_obj(),
            b'[' => self.parse_arr(),
            b'"' => Json::Str(self.parse_str()),
            b't' => {
                self.expect_word("true");
                Json::Bool(true)
            }
            b'f' => {
                self.expect_word("false");
                Json::Bool(false)
            }
            b'n' => panic!("null is not part of the golden schema"),
            _ => Json::Int(self.parse_int()),
        }
    }

    fn expect_word(&mut self, word: &str) {
        let end = self.pos + word.len();
        assert_eq!(&self.bytes[self.pos..end], word.as_bytes());
        self.pos = end;
    }

    fn parse_obj(&mut self) -> Json {
        self.expect(b'{');
        self.skip_ws();
        let mut map = HashMap::new();
        if self.bytes.get(self.pos) == Some(&b'}') {
            self.pos += 1;
            return Json::Obj(map);
        }
        loop {
            self.skip_ws();
            let key = self.parse_str();
            self.skip_ws();
            self.expect(b':');
            self.skip_ws();
            let value = self.parse_value();
            assert!(map.insert(key, value).is_none(), "duplicate key");
            self.skip_ws();
            match self.bytes[self.pos] {
                b',' => {
                    self.pos += 1;
                }
                b'}' => {
                    self.pos += 1;
                    break;
                }
                other => panic!("unexpected object byte {other}"),
            }
        }
        Json::Obj(map)
    }

    fn parse_arr(&mut self) -> Json {
        self.expect(b'[');
        self.skip_ws();
        let mut items = Vec::new();
        if self.bytes.get(self.pos) == Some(&b']') {
            self.pos += 1;
            return Json::Arr(items);
        }
        loop {
            self.skip_ws();
            items.push(self.parse_value());
            self.skip_ws();
            match self.bytes[self.pos] {
                b',' => {
                    self.pos += 1;
                }
                b']' => {
                    self.pos += 1;
                    break;
                }
                other => panic!("unexpected array byte {other}"),
            }
        }
        Json::Arr(items)
    }

    fn parse_str(&mut self) -> String {
        self.expect(b'"');
        let mut out = String::new();
        loop {
            let byte = self.bytes[self.pos];
            self.pos += 1;
            match byte {
                b'"' => break,
                b'\\' => panic!("escapes are not part of the golden schema"),
                _ => out.push(byte as char),
            }
        }
        out
    }

    fn parse_int(&mut self) -> i128 {
        let start = self.pos;
        if self.bytes.get(self.pos) == Some(&b'-') {
            self.pos += 1;
        }
        assert!(
            self.bytes.get(self.pos).is_some_and(u8::is_ascii_digit),
            "expected digit at {}",
            self.pos
        );
        while self.bytes.get(self.pos).is_some_and(u8::is_ascii_digit) {
            self.pos += 1;
        }
        std::str::from_utf8(&self.bytes[start..self.pos])
            .unwrap()
            .parse::<i128>()
            .unwrap()
    }
}

// ---------------------------------------------------------------------------
// Golden accessors
// ---------------------------------------------------------------------------

fn obj<'a>(value: &'a Json, key: &str) -> &'a Json {
    match value {
        Json::Obj(map) => map
            .get(key)
            .unwrap_or_else(|| panic!("missing key {key:?}")),
        other => panic!("expected object for {key:?}, got {other:?}"),
    }
}

fn get_int(value: &Json, key: &str) -> i128 {
    match obj(value, key) {
        Json::Int(n) => *n,
        other => panic!("expected int for {key:?}, got {other:?}"),
    }
}

fn get_bool(value: &Json, key: &str) -> bool {
    match obj(value, key) {
        Json::Bool(b) => *b,
        other => panic!("expected bool for {key:?}, got {other:?}"),
    }
}

fn get_str<'a>(value: &'a Json, key: &str) -> &'a str {
    match obj(value, key) {
        Json::Str(s) => s,
        other => panic!("expected string for {key:?}, got {other:?}"),
    }
}

fn get_arr<'a>(value: &'a Json, key: &str) -> &'a [Json] {
    match obj(value, key) {
        Json::Arr(items) => items,
        other => panic!("expected array for {key:?}, got {other:?}"),
    }
}

fn as_u32(value: i128, what: &str) -> u32 {
    u32::try_from(value).unwrap_or_else(|_| panic!("{what} out of u32 range"))
}

fn as_u64(value: i128, what: &str) -> u64 {
    u64::try_from(value).unwrap_or_else(|_| panic!("{what} out of u64 range"))
}

fn as_i32(value: i128, what: &str) -> i32 {
    i32::try_from(value).unwrap_or_else(|_| panic!("{what} out of i32 range"))
}

// ---------------------------------------------------------------------------
// Exact `f32` inputs (bits + exact value + re-parsed label)
// ---------------------------------------------------------------------------

/// Rebuild an `f32` input from its golden object, cross-checking
/// bits, exact value, and label three ways.
fn parse_f32(value: &Json, what: &str) -> f32 {
    let bits = as_u32(get_int(value, "bits"), &format!("{what} bits"));
    let num: i128 = get_str(value, "num").parse().unwrap();
    let den: i128 = get_str(value, "den").parse().unwrap();
    let label = get_str(value, "label");
    let parsed: f32 = label.parse().unwrap();
    assert_eq!(
        parsed.to_bits(),
        bits,
        "{what}: label {label:?} does not re-parse to bits {bits}"
    );
    let from_bits = f32::from_bits(bits);
    assert!(
        !from_bits.is_nan() && !from_bits.is_infinite(),
        "{what}: non-finite fixture"
    );
    // Exact value of the bits must match num/den.
    let exact = f32_exact_value(bits);
    assert_eq!(
        exact,
        (num, den),
        "{what}: bits {bits} exact value mismatch"
    );
    from_bits
}

/// Exact (num, den) value of `f32` bits, normalized to den > 0.
fn f32_exact_value(bits: u32) -> (i128, i128) {
    let value = f32::from_bits(bits);
    assert!(value.is_finite());
    // Reconstruct via integer decomposition.
    let sign: i128 = if bits & 0x8000_0000 == 0 { 1 } else { -1 };
    let exp = i32::from(((bits >> 23) & 0xff) as u8);
    let mant = (bits & 0x7f_ffff) as i128;
    let (num, den) = if exp == 0 {
        // No subnormal fixtures exist (and none may: the exact
        // value needs 2^149, past i128).
        assert_eq!(mant, 0, "unexpected subnormal fixture");
        (0, 1)
    } else {
        let mant_full = mant + (1 << 23);
        let shift = exp - 127 - 23;
        if shift >= 0 {
            (sign * mant_full * (1i128 << shift), 1)
        } else {
            (sign * mant_full, 1i128 << (-shift))
        }
    };
    let gcd = i128::try_from(num.abs().gcd_unsigned(den as u128)).expect("gcd range");
    (num / gcd, den / gcd)
}

/// Parse a Lean exact rational (`{"num": "I", "den": "D"}`) to
/// `f64` for tolerant comparison.
#[allow(clippy::cast_precision_loss)] // screened small goldens
fn parse_rat(value: &Json) -> f64 {
    let num: i128 = get_str(value, "num").parse().unwrap();
    let den: i128 = get_str(value, "den").parse().unwrap();
    assert!(den > 0, "non-positive denominator");
    (num as f64) / (den as f64)
}

trait GcdUnsigned {
    fn gcd_unsigned(self, other: u128) -> u128;
}

impl GcdUnsigned for i128 {
    fn gcd_unsigned(self, other: u128) -> u128 {
        let mut a = self.unsigned_abs();
        let mut b = other;
        while b != 0 {
            (a, b) = (b, a % b);
        }
        a
    }
}

/// Relative-tolerance float comparison (absolute floor `1e-9`).
fn assert_close(actual: f32, expected_f64: f64, what: &str) {
    assert!(
        actual.is_finite(),
        "{what}: non-finite Rust output {actual}"
    );
    let diff = ((actual as f64) - expected_f64).abs();
    let tol = 2e-6 * expected_f64.abs().max(1.0);
    let tol = tol.max(1e-9);
    assert!(
        diff <= tol,
        "{what}: Rust {actual} vs Lean {expected_f64} (diff {diff} > tol {tol})"
    );
}

// ---------------------------------------------------------------------------
// Spell fixtures
// ---------------------------------------------------------------------------

struct SpellFixture {
    entry: SpellEntry,
    tables: SpellDbcTables,
}

fn parse_effect(value: &Json, what: &str) -> SpellEffectData {
    SpellEffectData {
        effect: as_u32(get_int(value, "effect"), &format!("{what} effect")),
        bonus_coefficient: parse_f32(obj(value, "bonus"), &format!("{what} bonus")),
        implicit_target_a: as_u32(get_int(value, "ta"), &format!("{what} ta")),
        implicit_target_b: as_u32(get_int(value, "tb"), &format!("{what} tb")),
        apply_aura_name: as_u32(get_int(value, "aura"), &format!("{what} aura")),
        amplitude: as_u32(get_int(value, "amp"), &format!("{what} amp")),
        dmg_multiplier: parse_f32(obj(value, "dmg"), &format!("{what} dmg")),
        ..Default::default()
    }
}

#[allow(clippy::too_many_lines)]
fn parse_spell(value: &Json, what: &str) -> SpellFixture {
    let effects = get_arr(value, "effects");
    assert_eq!(effects.len(), 3, "{what}: expected exactly 3 effects");
    let entry = SpellEntry {
        id: as_u32(get_int(value, "id"), &format!("{what} id")),
        school: as_u32(get_int(value, "school"), &format!("{what} school")),
        category: 0,
        dispel: 0,
        mechanic: 0,
        attributes: as_u32(get_int(value, "attr"), &format!("{what} attr")),
        attributes_ex: as_u32(get_int(value, "ex"), &format!("{what} ex")),
        attributes_ex2: 0,
        attributes_ex3: as_u32(get_int(value, "ex3"), &format!("{what} ex3")),
        attributes_ex4: as_u32(get_int(value, "ex4"), &format!("{what} ex4")),
        stances: 0,
        stances_not: 0,
        targets: 0,
        target_creature_type: 0,
        requires_spell_focus: 0,
        caster_aura_state: 0,
        target_aura_state: 0,
        casting_time_index: as_u32(get_int(value, "cast_idx"), &format!("{what} cast_idx")),
        recovery_time: 0,
        category_recovery_time: 0,
        interrupt_flags: 0,
        aura_interrupt_flags: 0,
        channel_interrupt_flags: 0,
        proc_flags: 0,
        proc_chance: as_u32(get_int(value, "proc"), &format!("{what} proc")),
        proc_charges: 0,
        max_level: 0,
        base_level: as_u32(get_int(value, "base"), &format!("{what} base")),
        spell_level: as_u32(get_int(value, "level"), &format!("{what} level")),
        duration_index: as_u32(get_int(value, "dur_idx"), &format!("{what} dur_idx")),
        power_type: 0,
        mana_cost: 0,
        mana_cost_per_level: 0,
        mana_per_second: 0,
        mana_per_second_per_level: 0,
        range_index: 0,
        speed: 0.0,
        stack_amount: 0,
        totems: [0; 2],
        reagents: [0; 8],
        reagent_counts: [0; 8],
        effects: [
            parse_effect(&effects[0], &format!("{what} eff0")),
            parse_effect(&effects[1], &format!("{what} eff1")),
            parse_effect(&effects[2], &format!("{what} eff2")),
        ],
        spell_visual: 0,
        spell_icon_id: as_u32(get_int(value, "icon"), &format!("{what} icon")),
        active_icon_id: 0,
        mana_cost_percentage: 0,
        start_recovery_category: 0,
        start_recovery_time: 0,
        spell_family_name: as_u32(get_int(value, "family"), &format!("{what} family")),
        spell_family_flags: as_u64(get_int(value, "flags"), &format!("{what} flags")),
        max_affected_targets: 0,
        dmg_class: as_u32(get_int(value, "dmg"), &format!("{what} dmg")),
        prevention_type: 0,
        custom: as_u32(get_int(value, "custom"), &format!("{what} custom")),
        name: String::new(),
        script_name: String::new(),
        equipped_item_class: 0,
        equipped_item_subclass_mask: 0,
        equipped_item_inventory_mask: 0,
    };
    let mut tables = SpellDbcTables::default();
    let cast_row = obj(value, "cast_row");
    if get_bool(cast_row, "some") {
        let row = obj(cast_row, "v");
        tables.cast_times.insert(
            entry.casting_time_index,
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
    let dur = obj(value, "dur");
    if get_bool(dur, "some") {
        tables.durations.insert(
            entry.duration_index,
            DurationEntry {
                duration: as_i32(get_int(dur, "v"), &format!("{what} dur")),
                duration_per_level: 0,
                max_duration: 0,
            },
        );
    }
    SpellFixture { entry, tables }
}

// ---------------------------------------------------------------------------
// Exact `cast_time_for_bonus` mirror (validated vs Lean on every vector)
// ---------------------------------------------------------------------------

#[allow(clippy::struct_excessive_bools)] // mirror flags, one per arm
struct CtbMirror {
    out: u32,
    over: i128,
    orig: u32,
    pt_num: i128,
    pt_den: i128,
    pen: u32,
    area: bool,
    leech: bool,
    direct: bool,
    channeled: bool,
}

fn ctb_mirror(fx: &SpellFixture, dot: bool) -> CtbMirror {
    let spell = &fx.entry;
    // Channeled + base.
    let channeled = spell.attributes_ex & 0x44 != 0;
    let base: i128 = if channeled {
        i128::from(spell.duration_ms(&fx.tables).max(0))
    } else {
        i128::from(spell.cast_time_ms(&fx.tables))
    };
    // Clamp [1500, 7000].
    let mut casting = base.clamp(1500, 7000);
    if dot && !channeled {
        casting = 3500;
    }
    // Over-time + direct scans.
    let mut over: i128 = 0;
    for effect in &spell.effects {
        if effect.effect == 6 && matches!(effect.apply_aura_name, 3 | 8 | 53) {
            let candidate = spell.duration_ms(&fx.tables);
            if candidate != 0 {
                over = i128::from(candidate);
            }
        }
    }
    let direct = spell
        .effects
        .iter()
        .any(|effect| matches!(effect.effect, 2 | 7 | 8 | 9 | 10 | 62));
    // Exact split.
    let raw_cast = i128::from(spell.cast_time_ms(&fx.tables));
    let orig = raw_cast.clamp(1500, 7000) as u32;
    let pt_num = over * 3500;
    let pt_den = over * 3500 + i128::from(orig) * 15000;
    if over > 0 && casting > 0 && direct {
        if dot {
            casting = casting * pt_num / pt_den;
        } else {
            casting = casting * (i128::from(orig) * 15000) / pt_den;
        }
    }
    // Halvings.
    let area = spell.effects.iter().any(|effect| {
        matches!(
            effect.implicit_target_a,
            7 | 8 | 15 | 16 | 20 | 24 | 28 | 30 | 31 | 33 | 34 | 37 | 52 | 56 | 61
        ) || matches!(
            effect.implicit_target_b,
            7 | 8 | 15 | 16 | 20 | 24 | 28 | 30 | 31 | 33 | 34 | 37 | 52 | 56 | 61
        )
    });
    if area {
        casting /= 2;
    }
    let leech = spell
        .effects
        .iter()
        .any(|effect| effect.effect == 9 || (effect.effect == 6 && effect.apply_aura_name == 53));
    if leech {
        casting /= 2;
    }
    // Penalty loop, exact.
    let mut pen: u32 = 0;
    for effect in &spell.effects {
        if effect.effect == 6 {
            pen += match effect.apply_aura_name {
                4 | 33 => 1,
                5 | 12 | 26 => 2,
                _ => 0,
            };
        }
    }
    for _ in 0..pen {
        casting = casting * 19 / 20;
    }
    // Normalize pt to lowest terms for the echo check.
    let gcd = i128::try_from(pt_num.abs().gcd_unsigned(pt_den.unsigned_abs())).expect("gcd range");
    let (pt_num, pt_den) = match pt_den.cmp(&0) {
        std::cmp::Ordering::Equal => (0, 1),
        std::cmp::Ordering::Less => (-pt_num / gcd, -pt_den / gcd),
        std::cmp::Ordering::Greater => (pt_num / gcd, pt_den / gcd),
    };
    CtbMirror {
        out: u32::try_from(casting).unwrap(),
        over,
        orig,
        pt_num,
        pt_den,
        pen,
        area,
        leech,
        direct,
        channeled,
    }
}

// ---------------------------------------------------------------------------
// Per-`fn` checks
// ---------------------------------------------------------------------------

fn check_cast_time_ms(input: &Json, lean: &Json, what: &str) {
    let fx = parse_spell(input, what);
    let expected = as_u32(get_int(lean, "u32"), &format!("{what} lean"));
    let actual = fx.entry.cast_time_ms(&fx.tables);
    assert_eq!(actual, expected, "{what}: cast_time_ms");
}

fn check_duration_ms(input: &Json, lean: &Json, what: &str) {
    let fx = parse_spell(input, what);
    let expected = as_i32(get_int(lean, "i32"), &format!("{what} lean"));
    let actual = fx.entry.duration_ms(&fx.tables);
    assert_eq!(actual, expected, "{what}: duration_ms");
}

fn check_is_area_target(input: &Json, lean: &Json, what: &str) {
    let target = as_u32(get_int(input, "target"), &format!("{what} target"));
    let expected = get_bool(lean, "area");
    let actual = SpellEntry::is_area_effect_target(target);
    assert_eq!(actual, expected, "{what}: is_area_effect_target");
}

fn blank_entry() -> SpellEntry {
    SpellEntry {
        id: 0,
        school: 0,
        category: 0,
        dispel: 0,
        mechanic: 0,
        attributes: 0,
        attributes_ex: 0,
        attributes_ex2: 0,
        attributes_ex3: 0,
        attributes_ex4: 0,
        stances: 0,
        stances_not: 0,
        targets: 0,
        target_creature_type: 0,
        requires_spell_focus: 0,
        caster_aura_state: 0,
        target_aura_state: 0,
        casting_time_index: 0,
        recovery_time: 0,
        category_recovery_time: 0,
        interrupt_flags: 0,
        aura_interrupt_flags: 0,
        channel_interrupt_flags: 0,
        proc_flags: 0,
        proc_chance: 0,
        proc_charges: 0,
        max_level: 0,
        base_level: 0,
        spell_level: 0,
        duration_index: 0,
        power_type: 0,
        mana_cost: 0,
        mana_cost_per_level: 0,
        mana_per_second: 0,
        mana_per_second_per_level: 0,
        range_index: 0,
        speed: 0.0,
        stack_amount: 0,
        totems: [0; 2],
        reagents: [0; 8],
        reagent_counts: [0; 8],
        effects: [SpellEffectData::default(); 3],
        spell_visual: 0,
        spell_icon_id: 0,
        active_icon_id: 0,
        mana_cost_percentage: 0,
        start_recovery_category: 0,
        start_recovery_time: 0,
        spell_family_name: 0,
        spell_family_flags: 0,
        max_affected_targets: 0,
        dmg_class: 0,
        prevention_type: 0,
        custom: 0,
        name: String::new(),
        script_name: String::new(),
        equipped_item_class: 0,
        equipped_item_subclass_mask: 0,
        equipped_item_inventory_mask: 0,
    }
}

fn check_is_channeled(input: &Json, lean: &Json, what: &str) {
    let ex = as_u32(get_int(input, "ex"), &format!("{what} ex"));
    let expected = get_bool(lean, "channeled");
    let mut entry = blank_entry();
    entry.attributes_ex = ex;
    assert_eq!(entry.is_channeled(), expected, "{what}: is_channeled");
}

fn check_cast_time_for_bonus(input: &Json, lean: &Json, what: &str) {
    let fx = parse_spell(obj(input, "spell"), what);
    let dot = get_bool(input, "dot");
    // Validate the exact mirror against every Lean echo first.
    let mirror = ctb_mirror(&fx, dot);
    assert_eq!(mirror.over, get_int(lean, "over"), "{what}: over-time echo");
    assert_eq!(
        mirror.orig,
        as_u32(get_int(lean, "orig"), &format!("{what} orig")),
        "{what}: original-cast echo"
    );
    let pt_num: i128 = get_str(lean, "pt_num").parse().unwrap();
    let pt_den: i128 = get_str(lean, "pt_den").parse().unwrap();
    assert_eq!(
        (mirror.pt_num, mirror.pt_den),
        (pt_num, pt_den),
        "{what}: pt echo"
    );
    assert_eq!(
        mirror.pen,
        as_u32(get_int(lean, "pen"), &format!("{what} pen")),
        "{what}: penalty echo"
    );
    assert_eq!(mirror.area, get_bool(lean, "area"), "{what}: area echo");
    assert_eq!(mirror.leech, get_bool(lean, "leech"), "{what}: leech echo");
    assert_eq!(
        mirror.direct,
        get_bool(lean, "direct"),
        "{what}: direct echo"
    );
    assert_eq!(
        mirror.channeled,
        get_bool(lean, "channeled"),
        "{what}: channeled echo"
    );
    let expected = as_u32(get_int(lean, "u32"), &format!("{what} lean"));
    assert_eq!(mirror.out, expected, "{what}: mirror vs Lean");
    // Then diff the real `f32` fn against the validated mirror.
    let actual = fx.entry.cast_time_for_bonus(&fx.tables, dot);
    assert_eq!(
        actual, mirror.out,
        "{what}: KNIFE-EDGE — real f32 disagrees with validated exact mirror"
    );
}

fn check_aura_max_ticks(input: &Json, lean: &Json, what: &str) {
    let fx = parse_spell(input, what);
    let expected = as_u32(get_int(lean, "u32"), &format!("{what} lean"));
    let actual = u32::from(fx.entry.aura_max_ticks(&fx.tables));
    assert_eq!(actual, expected, "{what}: aura_max_ticks");
}

fn check_level_penalty(input: &Json, lean: &Json, what: &str) {
    let level = as_u32(get_int(input, "level"), &format!("{what} level"));
    let expected = parse_rat(lean);
    let mut entry = blank_entry();
    entry.spell_level = level;
    assert_close(
        entry.level_penalty(),
        expected,
        &format!("{what}: level_penalty"),
    );
}

fn check_default_coefficient(input: &Json, lean: &Json, what: &str) {
    let fx = parse_spell(obj(input, "spell"), what);
    let dot = get_bool(input, "dot");
    // Cross-check the coefficient inputs through the real fns.
    let ctb = fx.entry.cast_time_for_bonus(&fx.tables, dot);
    assert_eq!(
        ctb,
        as_u32(get_int(lean, "ctb"), &format!("{what} ctb echo")),
        "{what}: ctb echo"
    );
    let ticks = u32::from(fx.entry.aura_max_ticks(&fx.tables));
    assert_eq!(
        ticks,
        as_u32(get_int(lean, "ticks"), &format!("{what} ticks echo")),
        "{what}: ticks echo"
    );
    let expected = parse_rat(lean);
    let actual = fx.entry.default_coefficient(&fx.tables, dot);
    assert_close(actual, expected, &format!("{what}: default_coefficient"));
}

fn check_custom_coefficient(input: &Json, lean: &Json, what: &str) {
    let fx = parse_spell(obj(input, "spell"), what);
    let coeff = parse_f32(obj(input, "coeff"), &format!("{what} coeff"));
    let done = get_bool(input, "done");
    let targets = as_u32(get_int(input, "targets"), &format!("{what} targets"));
    let mult = obj(input, "mult");
    let mult = if get_bool(mult, "some") {
        Some(parse_f32(obj(mult, "v"), &format!("{what} mult")))
    } else {
        None
    };
    let expected = parse_rat(lean);
    let actual = fx.entry.custom_coefficient(coeff, done, targets, mult);
    assert_close(actual, expected, &format!("{what}: custom_coefficient"));
}

#[allow(clippy::cast_precision_loss)] // round-trip asserted below
fn check_spell_mod_apply(input: &Json, lean: &Json, what: &str) {
    let base = parse_f32(obj(input, "base"), &format!("{what} base"));
    let flat = get_int(input, "flat");
    let pct = get_int(input, "pct");
    let flat_f = flat as f32;
    let pct_f = pct as f32;
    assert_eq!(flat_f as i128, flat, "{what}: flat f32 round-trip");
    assert_eq!(pct_f as i128, pct, "{what}: pct f32 round-trip");
    let expected = parse_rat(lean);
    let actual = spell_mod_apply(base, flat_f, pct_f);
    assert_close(actual, expected, &format!("{what}: spell_mod_apply"));
}

// ---------------------------------------------------------------------------
// Driver + oracle legs
// ---------------------------------------------------------------------------

const GOLDENS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../lean/goldens/coeff.jsonl"
);

const EXPECTED_SPELLS_VECTORS: usize = 158;
const EXPECTED_TOTAL_VECTORS: usize = 402;

fn load_goldens() -> Option<Vec<String>> {
    match std::fs::read_to_string(GOLDENS) {
        Ok(text) => Some(text.lines().map(str::to_string).collect()),
        Err(err) => {
            assert!(
                std::env::var("AZEROTH_ORACLE_REQUIRED").as_deref() != Ok("1"),
                "required goldens file missing: {GOLDENS} ({err})"
            );
            None
        }
    }
}

#[test]
fn coeff_oracle_vectors_spells() {
    let Some(lines) = load_goldens() else {
        eprintln!("skipping: goldens file missing and oracle not required");
        return;
    };
    let mut spells = 0usize;
    let mut total = 0usize;
    let mut counts: HashMap<String, usize> = HashMap::new();
    for line in &lines {
        if line.trim().is_empty() {
            continue;
        }
        total += 1;
        let value = parse_json(line);
        let id = get_int(&value, "id");
        let side = get_str(&value, "side");
        if side != "spells" {
            continue;
        }
        spells += 1;
        let name = get_str(&value, "fn");
        *counts.entry(name.to_string()).or_insert(0) += 1;
        let what = format!("coeff vector {id} ({name})");
        let input = obj(&value, "in");
        let lean = obj(&value, "lean");
        match name {
            "cast_time_ms" => check_cast_time_ms(input, lean, &what),
            "duration_ms" => check_duration_ms(input, lean, &what),
            "is_area_target" => check_is_area_target(input, lean, &what),
            "is_channeled" => check_is_channeled(input, lean, &what),
            "cast_time_for_bonus" => {
                check_cast_time_for_bonus(input, lean, &what);
            }
            "aura_max_ticks" => check_aura_max_ticks(input, lean, &what),
            "level_penalty" => check_level_penalty(input, lean, &what),
            "default_coefficient" => {
                check_default_coefficient(input, lean, &what);
            }
            "custom_coefficient" => {
                check_custom_coefficient(input, lean, &what);
            }
            "spell_mod_apply" => check_spell_mod_apply(input, lean, &what),
            other => panic!("{what}: unknown spells-side fn {other:?}"),
        }
    }
    assert_eq!(spells, EXPECTED_SPELLS_VECTORS, "spells-side count");
    assert_eq!(total, EXPECTED_TOTAL_VECTORS, "total vector count");
    for (name, expected) in [
        ("cast_time_ms", 8),
        ("duration_ms", 5),
        ("is_area_target", 24),
        ("is_channeled", 7),
        ("cast_time_for_bonus", 59),
        ("aura_max_ticks", 10),
        ("level_penalty", 9),
        ("default_coefficient", 12),
        ("custom_coefficient", 12),
        ("spell_mod_apply", 12),
    ] {
        assert_eq!(
            counts.get(name).copied().unwrap_or(0),
            expected,
            "per-fn count for {name}"
        );
    }
}
