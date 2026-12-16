/-
Golden-vector generator over the coefficient model (JEF-332, slice JEF-428).

`lake exe oracle coeff` prints one JSON object per line (JSONL) to stdout.
Each line pins one coefficient-formula input to the model's output:

  {"id":0,"side":"spells","fn":"cast_time_ms","in":{...},"lean":{"u32":3000}}

Schema notes (the Rust DRTs parse exactly this shape; keep them in sync):

* `"side"` routes the vector: `"spells"` lines are diffed by
  `vmangos-rs/crates/mangos-spells/tests/coeff_lean_oracle.rs`
  (integration test over the public entry fns), `"map"` lines by
  `vmangos-rs/crates/mangos-map/src/coeff_oracle_tests.rs` (in-crate
  test over the `pub(crate)` combine fns and the raise-path
  proc-chance behavior). Each test skips the other side's lines and
  asserts its own count plus the total (the honor `side` precedent).
* Spells-side `"fn"`: `cast_time_ms`, `duration_ms`, `is_area_target`,
  `is_channeled`, `cast_time_for_bonus`, `aura_max_ticks`,
  `level_penalty`, `default_coefficient`, `custom_coefficient`,
  `spell_mod_apply`.
* Map-side `"fn"`: `apply_spell_mod`, `damage_done`, `damage_taken`,
  `melee_taken`, `heal_done`, `heal_taken`, `route_direct`,
  `route_snapshot_damage`, `route_snapshot_heal`, `route_tick`,
  `proc_ladder`, `proc_wrath`, `proc_omen`, `proc_modded`.
* `Nat` outputs use `{"u32": N}` with a JSON number; signed `Int`
  outputs are raw JSON ints; `Rat` outputs use `{"num": "I",
  "den": "D"}` with DECIMAL STRINGS.
* Every `f32` INPUT is an object `{"bits": N, "num": "I", "den":
  "D", "label": "..."}` (the `Gen.jFloat` shape): `bits` is the
  IEEE-754 binary32 pattern, `num`/`den` the exact value of those bits
  (cross-checked by the tests), `label` the canonical decimal
  (re-parsed by the tests, so a wrong constant fails loudly).
* Integer-valued float inputs (amounts, benefits, stack counts)
  travel as RAW JSON INTEGERS (the combat precedent): every value
  used is below 2^24, hence exactly representable, and the tests
  assert the `as f32` conversion round-trips before running.
* Spell fixtures always carry exactly 3 effect slots (the Rust
  `[SpellEffectData; 3]` shape); the tests reject any other count.
  Table rows travel inline (`cast_row`, `dur`): `{"some": false}`
  means the row is missing, `{"some": true, "v": ...}` carries it.
  Cast-time and duration table indices travel as `cast_idx`/`dur_idx`
  (the tests install the inline rows at those indices).
* Aura-holder fixtures travel as flat effect lists per unit; the
  generator models the holder scans (spell-mod sums, override pairs,
  benefit sums) and emits them as echoes that the map test
  cross-checks against the real scans before verdicts compare
  (the combat echo precedent). Scans the model leaves to extraction
  (stat-percent truncation, weapon-fit equipment arms) take no
  vectors: fixtures never plant the triggering shapes.
* Proc vectors carry the planted fixture plus a seed interval
  `{"lo": {"num","den"}, "hi": {"num","den"}}` on ONE side of the
  Lean chance with margin at least 0.05: the map test searches a Map
  seed whose predicted first draw lands inside, raises through the
  real raise path, and diffs the observed 3-way verdict (`ok` =
  trigger fired, `rollFailed` = proc cooldown inserted without a
  trigger, `failed` = neither). Threshold logic is a step function,
  so same-side draws pin it exactly.
* No other JSON shapes appear: objects, arrays, strings, integers,
  and booleans only. Strings need no escaping.

Excluded by predicate (Rust-unrepresentable or dead, named here):

* PTOT-ZERO: the `pt_ot >= 1.0` zero arm of the PtOT split
  (`entry.rs:455-457`). The exact share is below 1 for every
  positive over-time and original cast time (proven:
  `ptOt_lt_one`), and the `f32` quotient cannot round up to 1.0:
  `1 - pt = b / (a + b)` is at least `3e-6` over the `i32`/`u32`
  input ranges while `f32` division noise stays below `1e-6`.
  Dead on both sides; no vector can reach it.
* PTOT-KNIFE / PENALTY-KNIFE: split shares and `0.95` steps whose
  exact product sits within `f32` noise of an integer truncation
  boundary are screened out of the enumerations below (every kept
  share/step was checked against an exact-`f32` simulation before
  landing; the Rust test re-checks exact-against-`f32` on every
  included vector and fails loudly if a knife-edge ever slips in).
* EXC-COE-7: the item and enchant proc ladders have model
  definitions but no Rust runtime until JEF-436 lands, so no
  vector covers them (fenced, theorems-only pins).
* Loader columns (P-COE-26/28 `bonusCoefficientColumn`,
  `ppmRateColumn`, `customChanceColumn`): DB loader shapes,
  untested by design (the DBC-1/DBC-2 precedent).

Branch intent: the enumerations below hit every feasible branch of
the diffed fns — cast-time sources and floors, the bonus clamp both
ways, channeled/instant boundaries, the non-channeled 3500 arm, the
PtOT split both ways with exact and lossy share sums, area and leech
halvings, penalty weights 1 and 2, direct and periodic shares with
tick counts 0/1/5/6 and the infinite-duration signs, template
vs default coefficient selection, Seal of Command both parts, chain
scaling with the slot-0 multiplier quirk, every combine gate, the
dampen clamp with its strict boundary, override folds incl. the
zero-divisor skip, totem delegation, happiness bands, flat proc
selection (custom vs DBC vs PPM overwrite, dealer vs victim), the
PPM formula over raw speeds, and Wrath/Omen pre-sections.
-/

import AzerothSpec.CoeffCore
import AzerothSpec.BonusCombine
import AzerothSpec.ProcChance
import AzerothSpec.Gen

namespace AzerothSpec.CoeffGen

open AzerothSpec.CoeffCore
open AzerothSpec.BonusCombine
open AzerothSpec.ProcChance
open AzerothSpec.Gen

/-! ## JSON helpers (arrays + options over `Gen`) -/

def jArr (xs : List String) : String :=
  "[" ++ joinWith "," xs ++ "]"

def jMaybe (v : Option String) : String :=
  match v with
  | none => jObj [("some", jBool false)]
  | some s => jObj [("some", jBool true), ("v", s)]

/-! ## Exact `f32` input values (labels re-parsed by the tests) -/

def c0_0 : F32Input := ⟨0, "0.0"⟩
def c0_5 : F32Input := ⟨1056964608, "0.5"⟩
def c0_75 : F32Input := ⟨1061158912, "0.75"⟩
def c1_0 : F32Input := ⟨1065353216, "1.0"⟩
def c1_4 : F32Input := ⟨1068708659, "1.4"⟩
def c1_5 : F32Input := ⟨1069547520, "1.5"⟩
def c2_0 : F32Input := ⟨1073741824, "2.0"⟩
def c2_5 : F32Input := ⟨1075838976, "2.5"⟩
def c3_0 : F32Input := ⟨1077936128, "3.0"⟩
def c3_5 : F32Input := ⟨1080033280, "3.5"⟩
def c4_0 : F32Input := ⟨1082130432, "4.0"⟩
def c5_0 : F32Input := ⟨1084227584, "5.0"⟩
def c8_0 : F32Input := ⟨1090519040, "8.0"⟩
def c10_0 : F32Input := ⟨1092616192, "10.0"⟩
def c20_0 : F32Input := ⟨1101004800, "20.0"⟩
def c25_0 : F32Input := ⟨1103626240, "25.0"⟩
def c29_0 : F32Input := ⟨1105723392, "29.0"⟩
def c50_0 : F32Input := ⟨1112014848, "50.0"⟩
def c100_0 : F32Input := ⟨1120403456, "100.0"⟩
def c150_0 : F32Input := ⟨1125515264, "150.0"⟩
def c200_0 : F32Input := ⟨1128792064, "200.0"⟩
def c350_0 : F32Input := ⟨1135542272, "350.0"⟩
def c1000_0 : F32Input := ⟨1148846080, "1000.0"⟩
def c0_1 : F32Input := ⟨1036831949, "0.1"⟩
def c0_2 : F32Input := ⟨1045220557, "0.2"⟩
def c0_29 : F32Input := ⟨1049918177, "0.29"⟩
def c1_25 : F32Input := ⟨1067450368, "1.25"⟩
def cneg1_0 : F32Input := ⟨3212836864, "-1.0"⟩
def cneg5_0 : F32Input := ⟨3231711232, "-5.0"⟩
def cneg100_0 : F32Input := ⟨3267887104, "-100.0"⟩

/-- Attack-time field words: realistic `f32` bit patterns
(`c0_0` covers the zero word). -/
def t1500 : F32Input := ⟨1153138688, "1500.0"⟩
def t2000 : F32Input := ⟨1157234688, "2000.0"⟩
def t3000 : F32Input := ⟨1161527296, "3000.0"⟩
def t3500 : F32Input := ⟨1163575296, "3500.0"⟩
def t9999 : F32Input := ⟨1176255488, "9999.0"⟩

/-! ## Spell fixtures (exactly 3 effect slots, the Rust array shape) -/

/-- One effect slot from fixture parts. -/
def mkEff (effect : Nat) (bonus : F32Input) (ta tb aura amp : Nat)
    (dmg : F32Input) : SpellEffectLite :=
  { effect := effect, bonusCoefficient := f32ToRat bonus.bits,
    implicitTargetA := ta, implicitTargetB := tb,
    applyAuraName := aura, amplitude := amp,
    dmgMultiplier := f32ToRat dmg.bits }

/-- The default (zero) effect slot, as JSON. -/
def jEffZero : String :=
  jObj [("effect", "0"), ("bonus", jFloat c0_0), ("ta", "0"),
    ("tb", "0"), ("aura", "0"), ("amp", "0"), ("dmg", jFloat c0_0)]

def jEff (bonus dmg : F32Input) (e : SpellEffectLite) : String :=
  jObj [("effect", toString e.effect), ("bonus", jFloat bonus),
    ("ta", toString e.implicitTargetA), ("tb", toString e.implicitTargetB),
    ("aura", toString e.applyAuraName), ("amp", toString e.amplitude),
    ("dmg", jFloat dmg)]

/-- One effect slot plus the `F32Input`s backing its float fields,
so the JSON carries honest bits. -/
structure EffFx where
  fx : SpellEffectLite
  bonus : F32Input
  dmg : F32Input

def jEffFx (e : EffFx) : String := jEff e.bonus e.dmg e.fx

def mkEffFx (effect : Nat) (bonus : F32Input) (ta tb aura amp : Nat)
    (dmg : F32Input) : EffFx :=
  ⟨mkEff effect bonus ta tb aura amp dmg, bonus, dmg⟩

/-- Zero effect fixture (padding slots). -/
def effZero : EffFx := ⟨zeroEffect, c0_0, c0_0⟩

/-- A spell fixture: the entry fields the seam reads, the table
indices the rows install at, and the inline row contents. -/
structure SpellFx where
  spell : CoeffSpell
  castIdx : Nat
  durIdx : Nat
  castRow : Option CastTimeRow
  dur : Option Int
  effs : EffFx × EffFx × EffFx

def jCastRow (r : CastTimeRow) : String :=
  jObj [("cast", toString r.castTime),
    ("per_level", toString r.castTimePerLevel),
    ("min", toString r.minCastTime)]

def jSpellFx (s : SpellFx) : String :=
  let e := s.spell
  let (a, b, c) := s.effs
  jObj [("id", toString e.id), ("school", toString e.school),
    ("attr", toString e.attributes),
    ("ex", toString e.attributesEx),
    ("ex3", toString e.attributesEx3),
    ("ex4", toString e.attributesEx4),
    ("base", toString e.baseLevel),
    ("level", toString e.spellLevel),
    ("proc", toString e.procChance),
    ("icon", toString e.spellIconId),
    ("family", toString e.spellFamilyName),
    ("flags", toString e.spellFamilyFlags),
    ("dmg", toString e.dmgClass),
    ("custom", toString e.custom),
    ("cast_idx", toString s.castIdx),
    ("dur_idx", toString s.durIdx),
    ("cast_row", jMaybe (s.castRow.map jCastRow)),
    ("dur", jMaybe (s.dur.map toString)),
    ("effects", jArr [jEffFx a, jEffFx b, jEffFx c])]

/-- Build the `CoeffSpell` from fixture parts (effects in slot
order). -/
def mkSpell (id school attr ex ex3 ex4 base level proc icon family
    flags dmg custom : Nat) (effs : EffFx × EffFx × EffFx) :
    CoeffSpell :=
  let (a, b, c) := effs
  { id := id, school := school, attributes := attr,
    attributesEx := ex, attributesEx3 := ex3, attributesEx4 := ex4,
    baseLevel := base, spellLevel := level, procChance := proc,
    spellIconId := icon, spellFamilyName := family,
    spellFamilyFlags := flags, dmgClass := dmg, custom := custom,
    effects := [a.fx, b.fx, c.fx] }

def mkSpellFx (id school attr ex ex3 ex4 base level proc icon family
    flags dmg custom castIdx durIdx : Nat)
    (castRow : Option CastTimeRow) (dur : Option Int)
    (effs : EffFx × EffFx × EffFx) : SpellFx :=
  ⟨mkSpell id school attr ex ex3 ex4 base level proc icon family
    flags dmg custom effs, castIdx, durIdx, castRow, dur, effs⟩

/-- Plain single-target direct spell (one SCHOOL_DAMAGE effect,
magic class, template -1 so the default coefficient runs). -/
def fxPlain (castRow : Option CastTimeRow) (dur : Option Int) :
    SpellFx :=
  mkSpellFx 1 2 0 0 0 0 1 60 0 0 0 0 dmgClassMagic 0 7 9
    castRow dur
    (mkEffFx effectSchoolDamage cneg1_0 25 0 0 0 c1_0,
      effZero, effZero)

/-- Pure periodic spell (one PERIODIC_DAMAGE apply-aura effect,
3000 ms amplitude). -/
def fxDot (castRow : Option CastTimeRow) (dur : Option Int) :
    SpellFx :=
  mkSpellFx 2 2 0 0 0 0 1 60 0 0 0 0 dmgClassMagic 0 7 9
    castRow dur
    (mkEffFx effectApplyAura cneg1_0 25 0 auraPeriodicDamage 3000
      c1_0,
      effZero, effZero)

/-- Combined direct + periodic spell. -/
def fxCombined (castRow : Option CastTimeRow) (dur : Option Int) :
    SpellFx :=
  mkSpellFx 3 2 0 0 0 0 1 60 0 0 0 0 dmgClassMagic 0 7 9
    castRow dur
    (mkEffFx effectSchoolDamage cneg1_0 25 0 0 0 c1_0,
      mkEffFx effectApplyAura cneg1_0 25 0 auraPeriodicDamage 3000
        c1_0,
      effZero)

/-- Cast-time rows by shape. -/
def rowMissing : Option CastTimeRow := none
def rowInstant : Option CastTimeRow := some ⟨0, 0, 0⟩
def row3000 : Option CastTimeRow := some ⟨3000, 0, 0⟩
def row3500 : Option CastTimeRow := some ⟨3500, 0, 0⟩
def row7000 : Option CastTimeRow := some ⟨7000, 0, 0⟩
def row8000 : Option CastTimeRow := some ⟨8000, 0, 0⟩
def row1000 : Option CastTimeRow := some ⟨1000, 0, 0⟩
def rowPerLevel : Option CastTimeRow := some ⟨2000, 100, 0⟩
def rowPerLevelMin : Option CastTimeRow := some ⟨2000, 100, 1500⟩
def rowMinFloor : Option CastTimeRow := some ⟨1000, 0, 1500⟩

/-- Duration columns by shape. -/
def durMissing : Option Int := none
def dur0 : Option Int := some 0
def durNeg1 : Option Int := some (-1)
def dur1000 : Option Int := some 1000
def dur2000 : Option Int := some 2000
def dur3500 : Option Int := some 3500
def dur8000 : Option Int := some 8000
def dur12000 : Option Int := some 12000
def dur15000 : Option Int := some 15000
def dur18000 : Option Int := some 18000
def durNeg5000 : Option Int := some (-5000)
def dur60000 : Option Int := some 60000

/-! ## Spells-side vectors: sources and atoms -/

def ctmPayload (fx : SpellFx) : (String × String × String × String) :=
  ("spells", "cast_time_ms", jSpellFx fx,
    jNatOut (castTimeMs fx.castRow fx.spell.baseLevel))

/-- `cast_time_ms`: missing row, instant, plain, per-level term both
ways, min floor, and the unclamped 8000 (the clamp is bonus-layer). -/
def ctmPayloads : List (String × String × String × String) :=
  [ctmPayload (fxPlain rowMissing dur0),
    ctmPayload (fxPlain rowInstant dur0),
    ctmPayload (fxPlain row3000 dur0),
    ctmPayload (fxPlain rowPerLevel dur0),
    ctmPayload (mkSpellFx 1 2 0 0 0 0 60 60 0 0 0 0 dmgClassMagic
      0 7 9 rowPerLevel dur0
      (mkEffFx effectSchoolDamage cneg1_0 25 0 0 0 c1_0, effZero,
        effZero)),
    ctmPayload (mkSpellFx 1 2 0 0 0 0 60 60 0 0 0 0 dmgClassMagic
      0 7 9 rowPerLevelMin dur0
      (mkEffFx effectSchoolDamage cneg1_0 25 0 0 0 c1_0, effZero,
        effZero)),
    ctmPayload (fxPlain rowMinFloor dur0),
    ctmPayload (fxPlain row8000 dur0)]

def durPayload (fx : SpellFx) : (String × String × String × String) :=
  ("spells", "duration_ms", jSpellFx fx,
    jObj [("i32", toString (durationMsOf fx.dur))])

/-- `duration_ms`: missing, infinite, zero, plain, negative abs. -/
def durPayloads : List (String × String × String × String) :=
  [durPayload (fxPlain row3000 durMissing),
    durPayload (fxPlain row3000 durNeg1),
    durPayload (fxPlain row3000 dur0),
    durPayload (fxPlain row3000 dur15000),
    durPayload (fxPlain row3000 durNeg5000)]

/-- `is_area_effect_target`: all 15 true ids plus false samples. -/
def areaPayloads : List (String × String × String × String) :=
  ([7, 8, 15, 16, 20, 24, 28, 30, 31, 33, 34, 37, 52, 56, 61,
    0, 1, 6, 9, 25, 27, 32, 100, 255] : List Nat).map fun t =>
    ("spells", "is_area_target", jObj [("target", toString t)],
      jObj [("area", jBool (isAreaEffectTarget t))])

/-- `is_channeled`: neither bit, each bit alone, both, neighbors. -/
def chanPayloads : List (String × String × String × String) :=
  ([0, 0x04, 0x40, 0x44, 0x01, 0x80, 0x45] : List Nat).map fun x =>
    ("spells", "is_channeled", jObj [("ex", toString x)],
      jObj [("channeled", jBool (bitTest x channeledMask))])

def ticksPayload (fx : SpellFx) : (String × String × String × String) :=
  ("spells", "aura_max_ticks", jSpellFx fx,
    jNatOut (auraMaxTicks fx.spell fx.dur))

/-- Periodic effect with the given aura name and amplitude. -/
def perEff (aura amp : Nat) : EffFx :=
  mkEffFx effectApplyAura cneg1_0 25 0 aura amp c1_0

/-- `aura_max_ticks`: zero/missing duration, plain division, the
30000 clamp, infinite-duration signed quotients (0 and the `u16`
wrap 65535), scan stop at zero amplitude, first-match wins, and
the no-periodic default 6. -/
def ticksPayloads : List (String × String × String × String) :=
  [ticksPayload (fxDot row3000 dur0),
    ticksPayload (fxDot row3000 durMissing),
    ticksPayload (fxDot row3000 dur15000),
    ticksPayload (fxDot row3000 dur60000),
    ticksPayload (fxDot row3000 durNeg1),
    ticksPayload (mkSpellFx 2 2 0 0 0 0 1 60 0 0 0 0 dmgClassMagic
      0 7 9 row3000 durNeg1 (perEff auraPeriodicDamage 1, effZero,
      effZero)),
    ticksPayload (fxPlain row3000 dur15000),
    ticksPayload (mkSpellFx 2 2 0 0 0 0 1 60 0 0 0 0 dmgClassMagic
      0 7 9 row3000 dur15000 (perEff auraPeriodicDamage 0, effZero,
      effZero)),
    ticksPayload (mkSpellFx 2 2 0 0 0 0 1 60 0 0 0 0 dmgClassMagic
      0 7 9 row3000 dur15000
      (perEff auraPeriodicDamage 3000, perEff auraPeriodicHeal 5000,
        effZero)),
    ticksPayload (mkSpellFx 2 2 0 0 0 0 1 60 0 0 0 0 dmgClassMagic
      0 7 9 row3000 dur15000
      (mkEffFx effectSchoolDamage cneg1_0 25 0 0 0 c1_0,
        perEff auraPeriodicLeech 5000, effZero))]

/-- `level_penalty`: 0, low levels, the 20/21 boundary, high. -/
def penaltyPayloads : List (String × String × String × String) :=
  ([0, 1, 2, 10, 19, 20, 21, 22, 60] : List Nat).map fun l =>
    ("spells", "level_penalty", jObj [("level", toString l)],
      jRat (levelPenalty l))

/-- One `spell_mod_apply` case: exact base plus int sums. -/
structure ModApplyCase where
  base : F32Input
  flat : Int
  pct : Int

def modApplyPayload (c : ModApplyCase) :
    (String × String × String × String) :=
  ("spells", "spell_mod_apply",
    jObj [("base", jFloat c.base), ("flat", toString c.flat),
      ("pct", toString c.pct)],
    jRat (spellModApply (f32ToRat c.base.bits) c.flat c.pct))

/-- `spell_mod_apply`: identity, flat-only, pct-only, composed,
negatives, and the zero-base pct arm (pct still scales the flat:
`(0, 5, 50)` gives `15/2`). -/
def modApplyCases : List ModApplyCase :=
  [⟨c100_0, 0, 0⟩, ⟨c100_0, 10, 0⟩, ⟨c100_0, 0, 50⟩,
    ⟨c100_0, 10, 50⟩, ⟨c100_0, -10, 0⟩, ⟨c100_0, 0, -50⟩,
    ⟨c100_0, -10, -50⟩, ⟨c0_0, 0, 0⟩, ⟨c0_0, 5, 50⟩,
    ⟨c1_0, 3, -25⟩, ⟨c350_0, 40, 10⟩, ⟨c0_5, -1, 200⟩]

def modApplyPayloads : List (String × String × String × String) :=
  modApplyCases.map modApplyPayload

def dur6000 : Option Int := some 6000
def dur21000 : Option Int := some 21000
def dur30000 : Option Int := some 30000
def row1500 : Option CastTimeRow := some ⟨1500, 0, 0⟩

/-! ## Spells-side vectors: bonus cast time -/

/-- Direct-damage effect slot by effect id. -/
def dirEff (e : Nat) : EffFx := mkEffFx e cneg1_0 25 0 0 0 c1_0

def areaEffA : EffFx := mkEffFx effectSchoolDamage cneg1_0 7 0 0 0 c1_0
def areaEffB : EffFx := mkEffFx effectSchoolDamage cneg1_0 25 30 0 0 c1_0
def leechEff : EffFx := mkEffFx effectHealthLeech cneg1_0 25 0 0 0 c1_0

/-- Penalty-weight effect slot by aura name. -/
def penEff (aura : Nat) : EffFx :=
  mkEffFx effectApplyAura cneg1_0 25 0 aura 1000 c1_0

def fxEx (fx : SpellFx) (ex : Nat) : SpellFx :=
  { fx with spell := { fx.spell with attributesEx := ex } }

def fxEffs (fx : SpellFx) (a b c : EffFx) : SpellFx :=
  let sp := { fx.spell with effects := [a.fx, b.fx, c.fx] }
  { fx with spell := sp, effs := (a, b, c) }

def ctbPayload (fx : SpellFx) (dot : Bool) :
    (String × String × String × String) :=
  let s := fx.spell
  let dur := durationMsOf fx.dur
  let over := overTimeMs s dur
  let raw := castTimeMs fx.castRow s.baseLevel
  let orig := clampBonusCastTime raw
  let p := ptOt over orig
  ("spells", "cast_time_for_bonus",
    jObj [("spell", jSpellFx fx), ("dot", jBool dot)],
    jObj [("u32",
      toString (castTimeForBonus s fx.castRow fx.dur dot)),
      ("over", toString over), ("orig", toString orig),
      ("pt_num", jStr (toString p.num)),
      ("pt_den", jStr (toString p.den)),
      ("pen", toString (penaltyEffectCount s)),
      ("area", jBool (areaEffect s)),
      ("leech", jBool (hasLeechEffect s)),
      ("direct", jBool (hasDirectDamageEffect s)),
      ("channeled", jBool (isChanneled s))])

/-- `cast_time_for_bonus` A: plain non-channeled, no split. -/
def ctbPlain : List (String × String × String × String) :=
  [ctbPayload (fxPlain rowInstant dur0) false,
    ctbPayload (fxPlain row3000 dur0) false,
    ctbPayload (fxPlain row7000 dur0) false,
    ctbPayload (fxPlain row8000 dur0) false,
    ctbPayload (fxPlain rowMissing dur0) false,
    ctbPayload (fxPlain row1000 dur0) false]

/-- `cast_time_for_bonus` B/C/D: channeled bases (incl. the
EXC-COE-1 infinite-duration Rust side 1500), the non-channeled
3500 arm, and the channeled-DoT exclusion. -/
def ctbChanDot : List (String × String × String × String) :=
  [ctbPayload (fxEx (fxPlain row3000 dur1000) 0x04) false,
    ctbPayload (fxEx (fxPlain row3000 dur3500) 0x04) false,
    ctbPayload (fxEx (fxPlain row3000 dur8000) 0x04) false,
    ctbPayload (fxEx (fxPlain row3000 dur0) 0x04) false,
    ctbPayload (fxEx (fxPlain row3000 durNeg1) 0x04) false,
    ctbPayload (fxEx (fxPlain row3000 durMissing) 0x04) false,
    ctbPayload (fxPlain rowInstant dur0) true,
    ctbPayload (fxPlain row8000 dur0) true,
    ctbPayload (fxEx (fxPlain row3000 dur2000) 0x04) true,
    ctbPayload (fxEx (fxPlain row3000 dur8000) 0x04) true]

/-- `cast_time_for_bonus` E/F/G: PtOT splits (all shares
pre-screened exact-vs-`f32`), dot and direct arms, channeled
splits against the re-clamped raw cast time. -/
def ctbSplits : List (String × String × String × String) :=
  [ctbPayload (fxCombined row3000 dur12000) true,
    ctbPayload (fxCombined row3500 dur15000) true,
    ctbPayload (fxCombined row3000 dur18000) true,
    ctbPayload (fxCombined row7000 dur6000) true,
    ctbPayload (fxCombined row1500 dur15000) true,
    ctbPayload (fxCombined row3000 dur12000) false,
    ctbPayload (fxCombined row3500 dur15000) false,
    ctbPayload (fxCombined row3000 dur18000) false,
    ctbPayload (fxCombined row7000 dur6000) false,
    ctbPayload (fxEx (fxCombined rowInstant dur12000) 0x04) true,
    ctbPayload (fxEx (fxCombined rowInstant dur21000) 0x04) true,
    ctbPayload (fxEx (fxCombined rowInstant dur30000) 0x04) false]

/-- `cast_time_for_bonus` H: split guards (zero/negative over-time,
missing direct arm, missing periodic arm). -/
def ctbGuards : List (String × String × String × String) :=
  [ctbPayload (fxCombined row3000 dur0) false,
    ctbPayload (fxCombined row3000 durNeg1) false,
    ctbPayload (fxDot row3000 dur12000) false,
    ctbPayload (fxPlain row3000 dur12000) true]

/-- `cast_time_for_bonus` I: each direct-damage effect id runs the
split (HEALTH_LEECH additionally halves: 775 vs 1551). -/
def ctbDirectSet : List (String × String × String × String) :=
  ([effectSchoolDamage, effectPowerDrain, effectHealthLeech,
    effectEnvironmentalDamage, effectPowerBurn,
    effectHeal] : List Nat).map fun e =>
    ctbPayload
      (fxEffs (fxCombined row3000 dur12000) (dirEff e)
        (perEff auraPeriodicDamage 3000) effZero)
      false

/-- `cast_time_for_bonus` J/K: non-direct effects skip the split;
each periodic aura name feeds over-time (the leech aura halves). -/
def ctbNames : List (String × String × String × String) :=
  [ctbPayload
    (fxEffs (fxCombined row3000 dur12000) (penEff auraDummy)
      (perEff auraPeriodicDamage 3000) effZero)
    false,
    ctbPayload
      (fxEffs (fxCombined row3000 dur12000)
        (mkEffFx 0 cneg1_0 25 0 0 0 c1_0)
        (perEff auraPeriodicDamage 3000) effZero)
      false,
    ctbPayload
      (fxEffs (fxCombined row3000 dur12000) (penEff auraDummy)
        (penEff auraModStun) effZero)
      false,
    ctbPayload
      (fxEffs (fxCombined row3000 dur12000) (dirEff 2)
        (perEff auraPeriodicHeal 3000) effZero)
      false,
    ctbPayload
      (fxEffs (fxCombined row3000 dur12000) (dirEff 2)
        (perEff auraPeriodicLeech 3000) effZero)
      false]

/-- `cast_time_for_bonus` L/M/N: area and leech halvings, alone,
combined (750), and under the split (775, 422). -/
def ctbHalvings : List (String × String × String × String) :=
  [ctbPayload (fxEffs (fxPlain row3000 dur0) areaEffA effZero
      effZero) false,
    ctbPayload (fxEffs (fxPlain row3000 dur0) areaEffB effZero
      effZero) false,
    ctbPayload
      (fxEffs (fxCombined row3000 dur12000) areaEffA
        (perEff auraPeriodicDamage 3000) effZero)
      false,
    ctbPayload (fxEffs (fxPlain row3000 dur0) leechEff effZero
      effZero) false,
    ctbPayload
      (fxEffs (fxDot row3000 dur12000)
        (perEff auraPeriodicLeech 3000) effZero effZero)
      false,
    ctbPayload
      (fxEffs (fxPlain row3000 dur0)
        (mkEffFx effectHealthLeech cneg1_0 7 0 0 0 c1_0) effZero
        effZero)
      false,
    ctbPayload
      (fxEffs (fxCombined row3000 dur12000)
        (mkEffFx effectHealthLeech cneg1_0 7 0 0 0 c1_0)
        (perEff auraPeriodicDamage 3000) effZero)
      true]

/-- `cast_time_for_bonus` O/P: penalty counts 1-4, the zero-weight
arms (unknown aura, non-APPLY_AURA slot), and full pipelines
(split then halvings then penalty: 736, 2165, 1578). -/
def ctbPenalty : List (String × String × String × String) :=
  [ctbPayload
    (fxEffs (fxPlain row3000 dur0) (dirEff 2) (penEff auraDummy)
      effZero)
    false,
    ctbPayload
      (fxEffs (fxPlain row3000 dur0) (dirEff 2)
        (penEff auraModStun) effZero)
      false,
    ctbPayload
      (fxEffs (fxPlain row3000 dur0) (dirEff 2) (penEff auraDummy)
        (penEff auraModStun))
      false,
    ctbPayload
      (fxEffs (fxPlain row3000 dur0) (penEff auraDummy)
        (penEff auraModStun) (penEff auraModDecreaseSpeed))
      false,
    ctbPayload
      (fxEffs (fxPlain row3000 dur0) (dirEff 2)
        (mkEffFx effectApplyAura cneg1_0 25 0 0 1000 c1_0) effZero)
      false,
    ctbPayload
      (fxEffs (fxPlain row3000 dur0)
        (mkEffFx effectSchoolDamage cneg1_0 25 0 auraModStun 0
          c1_0)
        effZero effZero)
      false,
    ctbPayload
      (fxEffs (fxCombined row3000 dur12000) areaEffA
        (perEff auraPeriodicDamage 3000) (penEff auraDummy))
      false,
    ctbPayload
      (fxEx (fxEffs (fxCombined rowInstant dur12000) areaEffA
        (perEff auraPeriodicDamage 3000) (penEff auraDummy)) 0x04)
      true,
    ctbPayload
      (fxEffs (fxCombined row3500 dur15000) (dirEff 2)
        (perEff auraPeriodicDamage 3000) (penEff auraModStun))
      true]

def ctbPayloads : List (String × String × String × String) :=
  ctbPlain ++ ctbChanDot ++ ctbSplits ++ ctbGuards ++ ctbDirectSet
    ++ ctbNames ++ ctbHalvings ++ ctbPenalty

/-! ## Spells-side vectors: default and custom coefficients -/

def dfltPayload (fx : SpellFx) (dot : Bool) :
    (String × String × String × String) :=
  let s := fx.spell
  ("spells", "default_coefficient",
    jObj [("spell", jSpellFx fx), ("dot", jBool dot)],
    jObj [("num",
        jStr (toString (defaultCoefficient s fx.castRow fx.dur dot).num)),
      ("den",
        jStr (toString (defaultCoefficient s fx.castRow fx.dur dot).den)),
      ("ctb",
        toString (castTimeForBonus s fx.castRow fx.dur dot)),
      ("ticks", toString (auraMaxTicks s fx.dur)),
      ("factor",
        jRat (dotFactor s fx.dur dot))])

/-- `default_coefficient`: instant/ceiling direct pins, per-tick
DoT shares (1/5, 1/3, 1/15), the channeled skip, the ticks-0
no-division arm with its negative non-channeled factor, and
split shares under the coefficient. -/
def dfltPayloads : List (String × String × String × String) :=
  [dfltPayload (fxPlain rowInstant dur0) false,
    dfltPayload (fxPlain row3000 dur0) false,
    dfltPayload (fxPlain row7000 dur0) false,
    dfltPayload (fxPlain row8000 dur0) false,
    dfltPayload (fxDot row3000 dur15000) true,
    dfltPayload
      (fxEffs (fxDot row3000 dur15000) (perEff auraPeriodicDamage 5000)
        effZero effZero)
      true,
    dfltPayload
      (fxEffs (fxDot row3000 dur15000) (perEff auraPeriodicDamage 1000)
        effZero effZero)
      true,
    dfltPayload (fxEx (fxDot row3000 dur12000) 0x04) true,
    dfltPayload (fxDot row3000 durNeg1) true,
    dfltPayload (fxEx (fxDot row3000 durNeg1) 0x04) true,
    dfltPayload (fxCombined row3000 dur12000) true,
    dfltPayload (fxCombined row3000 dur12000) false]

/-- Seal of Command spell fixture (paladin family, id 20424). -/
def fxSeal : SpellFx :=
  mkSpellFx 20424 2 0 0 0 0 1 60 0 0 familyPaladin 0 dmgClassMelee
    0 7 9 row3000 dur0
    (mkEffFx effectSchoolDamage cneg1_0 25 0 0 0 c1_0, effZero,
      effZero)

/-- Shaman chain-spell fixture (family flags meet `0x142`). -/
def fxChain (dmg : F32Input) : SpellFx :=
  mkSpellFx 1064 2 0 0 0 0 1 60 0 0 familyShaman 0x142 dmgClassMagic
    0 7 9 row3000 dur0
    (mkEffFx effectHeal cneg1_0 25 0 0 0 dmg, effZero, effZero)

def custPayload (fx : SpellFx) (coeff : F32Input) (done : Bool)
    (targets : Nat) (mult : Option F32Input) :
    (String × String × String × String) :=
  let m := mult.map fun x => f32ToRat x.bits
  ("spells", "custom_coefficient",
    jObj [("spell", jSpellFx fx), ("coeff", jFloat coeff),
      ("done", jBool done), ("targets", toString targets),
      ("mult", jMaybe (mult.map jFloat))],
    jRat (customCoefficient fx.spell (f32ToRat coeff.bits) done
      targets m))

/-- `custom_coefficient`: Seal of Command both parts with
wrong-id/wrong-family passthroughs, chain scaling with an
explicit multiplier and with the slot-0 quirk, single-target
passthrough (the EXC-COE-3 wired shape), mask misses, and the
paladin no-fallthrough pin (EXC-COE-10). -/
def custPayloads : List (String × String × String × String) :=
  [custPayload fxSeal c1_0 true 1 none,
    custPayload fxSeal c1_0 false 1 none,
    custPayload
      (mkSpellFx 1 2 0 0 0 0 1 60 0 0 familyPaladin 0 dmgClassMelee
        0 7 9 row3000 dur0
        (mkEffFx effectSchoolDamage cneg1_0 25 0 0 0 c1_0, effZero,
          effZero))
      c1_5 true 1 none,
    custPayload
      (mkSpellFx 20424 2 0 0 0 0 1 60 0 0 0 0 dmgClassMelee 0 7 9
        row3000 dur0
        (mkEffFx effectSchoolDamage cneg1_0 25 0 0 0 c1_0, effZero,
          effZero))
      c1_5 false 1 none,
    custPayload (fxChain c1_0) c1_0 true 3 (some c0_5),
    custPayload (fxChain c2_0) c1_0 true 3 none,
    custPayload (fxChain c1_0) c1_5 true 1 (some c0_5),
    custPayload (fxChain c1_0) c1_5 true 0 (some c0_5),
    custPayload (fxChain c1_0) c1_0 true 5 (some c0_5),
    custPayload
      (mkSpellFx 1064 2 0 0 0 0 1 60 0 0 familyShaman 0
        dmgClassMagic 0 7 9 row3000 dur0
        (mkEffFx effectHeal cneg1_0 25 0 0 0 c1_0, effZero,
          effZero))
      c1_0 true 3 (some c0_5),
    custPayload
      (mkSpellFx 1064 2 0 0 0 0 1 60 0 0 familyPaladin 0x142
        dmgClassMagic 0 7 9 row3000 dur0
        (mkEffFx effectHeal cneg1_0 25 0 0 0 c1_0, effZero,
          effZero))
      c1_0 true 3 (some c0_5),
    custPayload (fxPlain row3000 dur0) c1_5 true 3 (some c0_5)]

def spellsPayloads : List (String × String × String × String) :=
  ctmPayloads ++ durPayloads ++ areaPayloads ++ chanPayloads
    ++ ticksPayloads ++ penaltyPayloads ++ modApplyPayloads
    ++ ctbPayloads ++ dfltPayloads ++ custPayloads

/-! ## Map-side fixtures: aura ids, holders, sources, units -/

/-- Aura ids this seam plants (`defines.rs` `aura` mod; every id is
echo-validated: the map test scans with the real consts and a wrong
id fails loudly). -/
def aModDamageDone : Nat := 13
def aModDamageTaken : Nat := 14
def aModDamagePctDone : Nat := 79
def aModDamagePctTaken : Nat := 87
def aModRangedTaken : Nat := 113
def aModRangedTakenPct : Nat := 114
def aModMeleeTaken : Nat := 125
def aModMeleeTakenPct : Nat := 126
def aModHealingDone : Nat := 135
def aModHealingDonePct : Nat := 136
def aModDoneCreature : Nat := 59
def aModDoneVersus : Nat := 168
def aModFlatVersus : Nat := 180
def aOverride : Nat := 112
def aModHealing : Nat := 115
def aModHealingPct : Nat := 118
def aProcTriggerDamage : Nat := 43
def aProcTriggerSpell : Nat := 42
def aAddFlat : Nat := 107
def aAddPct : Nat := 108

/-- Proc-flag bits (`defines.rs` `proc_flag` mod). -/
def pfDealMeleeSwing : Nat := 0x4
def pfTakeMeleeSwing : Nat := 0x8
def pfDealMeleeAbility : Nat := 0x10
def pfDealHarmfulSpell : Nat := 0x10000
def pfTakeHarmfulSpell : Nat := 0x20000
def pfDealHarmfulPeriodic : Nat := 0x40000
def pfTakeHarmfulPeriodic : Nat := 0x80000
def pfMainHand : Nat := 0x400000
def pfOffHand : Nat := 0x800000

/-- Proc-ex bits (`defines.rs` `proc_ex` mod). -/
def pxNormalHit : Nat := 0x1
def pxCritHit : Nat := 0x2

/-- One planted aura effect (fixture discipline: `misc` and `amount`
stay small; negative `misc` never planted since it only ever feeds
mismatch arms that positive mismatches already cover). -/
structure AuraFx where
  aura : Nat
  misc : Int
  amount : Int
  charges : Int

def jAuraFx (e : AuraFx) : String :=
  jObj [("aura", toString e.aura), ("misc", toString e.misc),
    ("amount", toString e.amount),
    ("charges", toString e.charges)]

def mkAuraFx (aura : Nat) (misc amount charges : Int) : AuraFx :=
  ⟨aura, misc, amount, charges⟩

/-- One planted holder: source spell id, self-cast flag, and the
positional effect list (at most 3). -/
structure HolderFx where
  spellId : Nat
  selfCast : Bool
  effs : List AuraFx

def jHolderFx (h : HolderFx) : String :=
  jObj [("spell", toString h.spellId),
    ("self", jBool h.selfCast),
    ("effs", jArr (h.effs.map jAuraFx))]

/-- One source-spell store row (the fields the scans read). -/
structure SourceFx where
  id : Nat
  family : Nat
  ex3 : Nat
  itemTypes : List Nat
  equipClass : Int
  equipMask : Nat
  visual : Nat
  flags : Nat

def jSourceFx (s : SourceFx) : String :=
  jObj [("id", toString s.id), ("family", toString s.family),
    ("ex3", toString s.ex3),
    ("items", jArr (s.itemTypes.map toString)),
    ("equip", toString s.equipClass),
    ("mask", toString s.equipMask),
    ("visual", toString s.visual),
    ("flags", toString s.flags)]

def mkSourceFx (id family : Nat) (items : List Nat) : SourceFx :=
  ⟨id, family, 0, items, -1, 0, 0, 0⟩

def sourceAt (sources : List SourceFx) (id : Nat) : Option SourceFx :=
  sources.find? fun s => s.id == id

def itemTypeAt (s : SourceFx) (i : Nat) : Nat :=
  (s.itemTypes.drop i).head?.getD 0

/-- Bit test for non-negative fixture words. -/
def fxBit (flags mask : Nat) : Bool :=
  flags &&& mask != 0

/-- The `apply_spell_mod` holder scan (`cooldown.rs:580-646`),
minus the CASTING_TIME-only arms (no vector uses that op):
family match, op match on non-negative `misc`, family-mask
match, the exhausted-charge skip, and the zero-base pct skip.
`baseIsZero` selects the pct skip; `applied` is the charge
ledger (`none` = no ledger). -/
def scanModSums (sources : List SourceFx)
    (holders : List HolderFx) (family flags op : Nat)
    (baseIsZero : Bool) (applied : Option (List (Nat × Nat))) :
    ModSums :=
  let rec go : List HolderFx → Int × Int → Int × Int
    | [], acc => acc
    | h :: rest, (flat, pct) =>
      match sourceAt sources h.spellId with
      | none => go rest (flat, pct)
      | some src =>
        if src.family != family then go rest (flat, pct)
        else
          let effs := h.effs.zipIdx
          let acc2 := effs.foldl (fun (fp : Int × Int) (e, i) =>
            let (f, p) := fp
            let isPct :=
              if e.aura == aAddFlat then some false
              else if e.aura == aAddPct then some true
              else none
            match isPct with
            | none => (f, p)
            | some isP =>
              if e.misc < 0 || e.misc != (op : Int) then (f, p)
              else if !fxBit flags (itemTypeAt src i) then (f, p)
              else
                let skipped :=
                  match applied with
                  | none => false
                  | some l =>
                    e.charges == -1 &&
                      !(l.contains (h.spellId, i))
                if skipped then (f, p)
                else if isP && baseIsZero then (f, p)
                else if isP then (f, p + e.amount)
                else (f + e.amount, p)) (flat, pct)
          go rest acc2
  let (flat, pct) := go holders (0, 0)
  ⟨flat, pct⟩

def jModSums (m : ModSums) : String :=
  jObj [("flat", toString m.totalFlat),
    ("pct", toString m.totalPct)]

/-- The override-class-script scan (`damage.rs:187-194`):
holders in order, effects in order, family plus family-mask
match. Emits `(misc, amount)` pairs for the echo. -/
def scanOverride (sources : List SourceFx)
    (holders : List HolderFx) (family flags : Nat) :
    List (Int × Int) :=
  holders.flatMap fun h =>
    match sourceAt sources h.spellId with
    | none => []
    | some src =>
      if src.family != family then []
      else
        (h.effs.zipIdx.filterMap fun (e, i) =>
          if e.aura == aOverride &&
              fxBit flags (itemTypeAt src i) then
            some (e.misc, e.amount)
          else none)

def jOverrideEcho (pairs : List (Int × Int)) : String :=
  jArr (pairs.map fun (m, a) =>
    jObj [("misc", toString m), ("amount", toString a)])

/-- Model-side override pairs (non-negative `misc` only; every
fixture `misc` here is a positive script id). -/
def toModelPairs (pairs : List (Int × Int)) : List (Nat × Int) :=
  pairs.filterMap fun (m, a) =>
    if 0 <= m then some (m.toNat, a) else none

/-- The flat-sum scan (`total_aura_modifier`): amounts of `aura`
effects whose `misc` meets `mask` (`none` = unmasked). -/
def scanFlat (holders : List HolderFx) (aura : Nat)
    (mask : Option Nat) : Int :=
  holders.foldl (fun acc h =>
    h.effs.foldl (fun a e =>
      if e.aura == aura &&
          match mask with
          | none => true
          | some m => 0 <= e.misc && fxBit e.misc.toNat m
      then a + e.amount else a) acc) 0

/-- The percent-product scan (`total_aura_multiplier`), exact. -/
def scanMult (holders : List HolderFx) (aura : Nat)
    (mask : Option Nat) : Rat :=
  holders.foldl (fun acc h =>
    h.effs.foldl (fun a e =>
      if e.aura == aura &&
          match mask with
          | none => true
          | some m => 0 <= e.misc && fxBit e.misc.toNat m
      then a * ((100 + e.amount : Rat) / 100) else a) acc) 1

/-- The extrema scan (`max_aura_modifier`): most positive or most
negative nonzero amount, else 0. -/
def scanMaxMod (holders : List HolderFx) (aura : Nat)
    (positive : Bool) : Int :=
  let amounts := holders.flatMap fun h =>
    h.effs.filterMap fun e =>
      if e.aura == aura && e.amount != 0 &&
          (0 < e.amount) == positive then some e.amount
      else none
  match positive with
  | true => amounts.max?.getD 0
  | false => amounts.min?.getD 0

/-- The magic percent-Done scan (`spell_done_pct_school`,
`damage.rs:632-671`): the general arm needs a school-matching
misc and a weapon-independent source AND cast spell (equipped
class `-1` both sides); Rust additionally requires a zero
source inventory mask, which every fixture holds (that field
is unmodeled — all sources install inventory mask 0). The
seals arm needs a melee-school misc, a paladin-seal cast, and
a weapon-independent source (all seal fixtures use
unrestricted sources, so the weapon-fit call is unreached).
Rust checks no spell-side mask: a subclass mask on a
class-less cast spell does not gate (vector 176 pins the
non-gate). -/
def scanSchoolPct (sources : List SourceFx)
    (holders : List HolderFx) (schoolMask : Nat)
    (family : Nat) (flags : Nat) (spellEquip : Int) : Rat :=
  holders.foldl (fun acc h =>
    match sourceAt sources h.spellId with
    | none => acc
    | some src =>
      h.effs.foldl (fun a e =>
        if e.aura != aModDamagePctDone then a
        else
          let general :=
            0 <= e.misc && fxBit e.misc.toNat schoolMask &&
              spellEquip == -1 && src.equipClass == -1
          let sealArm :=
            0 <= e.misc && fxBit e.misc.toNat 1 &&
              family == familyPaladin &&
              fxBit flags 0x0800_0000 && src.equipClass == -1
          if general || sealArm then
            a * ((e.amount : Rat) + 100) / 100
          else a) acc) 1

/-- Healing Way dummy amounts: DUMMY effects on 29203 holders. -/
def scanWayAmts (holders : List HolderFx) : List Int :=
  holders.flatMap fun h =>
    if h.spellId != 29203 then []
    else
      h.effs.filterMap fun e =>
        if e.aura == auraDummy then some e.amount else none

/-- Blessing of Light dummy pairs (`damage.rs:884-902`): source
mask plus visual 300 gate, DUMMY effects with positional index. -/
def scanBlessing (sources : List SourceFx)
    (holders : List HolderFx) : List (Nat × Int) :=
  holders.flatMap fun h =>
    match sourceAt sources h.spellId with
    | none => []
    | some src =>
      if !fxBit src.flags 0x1000_0000 || src.visual != 300 then []
      else
        (h.effs.zipIdx.filterMap fun (e, i) =>
          if e.aura == auraDummy then some (i, e.amount)
          else none)

def jBlessingEcho (pairs : List (Nat × Int)) : String :=
  jArr (pairs.map fun (i, a) =>
    jObj [("idx", toString i), ("amount", toString a)])

/-- One unit fixture: kind, combat facts, field words, holders.
`pet` = non-hunter pets-map entry (hunter entries use `hunter`). -/
structure UnitFx where
  player : Bool
  rank : Nat
  ctype : Nat
  hunter : Bool
  pet : Bool
  happiness : Nat
  totem : Bool
  baseTime : F32Input
  offTime : F32Input
  rangedTime : F32Input
  pct : F32Input
  health : Nat
  holders : List HolderFx

def jUnitFx (u : UnitFx) : String :=
  jObj [("player", jBool u.player), ("rank", toString u.rank),
    ("ctype", toString u.ctype), ("hunter", jBool u.hunter),
    ("pet", jBool u.pet), ("happy", toString u.happiness),
    ("totem", jBool u.totem),
    ("base_time", jFloat u.baseTime),
    ("off_time", jFloat u.offTime),
    ("ranged_time", jFloat u.rangedTime),
    ("pct", jFloat u.pct),
    ("health", toString u.health),
    ("auras", jArr (u.holders.map jHolderFx))]

def mkUnitFx (player : Bool) : UnitFx :=
  ⟨player, 0, 7, false, false, 0, false, t2000, t2000, t2000, c1_0,
    1000, []⟩

/-- Creature-type mask exactly as Rust computes it
(`creature_type_mask`, `damage.rs:11-27`): players read as
humanoid type 7, then `1 <<< (type - 1)`; type 0 maps to
mask 0. -/
def fxCreatureMask (u : UnitFx) : Nat :=
  let t := if u.player then 7 else u.ctype
  if t == 0 then 0 else 1 <<< (t - 1)

/-! ## Map-side vectors: bundle builders over the scans -/

/-- One combine case: the bonus spell, its spell-level siblings,
both units, an optional totem owner, the source table, and the
call scalars. (The combines hardcode `chain_targets = 1` and no
multiplier — the EXC-COE-3 wired shape — so chains ride only on
the spells-side `custom_coefficient` vectors.) -/
structure CombineCase where
  spell : SpellFx
  equip : Int
  equipMask : Nat
  caster : UnitFx
  victim : UnitFx
  owner : Option UnitFx
  sources : List SourceFx
  effIndex : Nat
  amount : F32Input
  dot : Bool
  stack : Nat

def jCombineCase (c : CombineCase) : String :=
  jObj [("spell", jSpellFx c.spell),
    ("equip", toString c.equip),
    ("equip_mask", toString c.equipMask),
    ("caster", jUnitFx c.caster), ("victim", jUnitFx c.victim),
    ("owner", jMaybe (c.owner.map jUnitFx)),
    ("sources", jArr (c.sources.map jSourceFx)),
    ("eff", toString c.effIndex),
    ("amount", jFloat c.amount), ("dot", jBool c.dot),
    ("stack", toString c.stack)]

/-- The Done-side subject: the totem owner when the caster is a
delegating totem, else the caster (P-COE-24: the combines
re-run with the owner's bundle). -/
def doneSubject (c : CombineCase) : UnitFx :=
  match c.owner with
  | some o => o
  | none => c.caster

/-- The test-wide creature spell-damage rates
(`CreatureRates.spell_damage`, default all `1.0` in
`mangos-entities/src/creature.rs:74-83`): the map test builds
its config with exactly this table so every rank slot reads a
distinct exact value. -/
def fxSpellDamageRates : List Rat := [1, 3/2, 5/2, 7/2, 9/2]

/-- The rank-factor lookup (`by_rank`, same file): slots
0/2/3/4 by rank, rank 1 and 5+ read slot 1. -/
def fxRankMod (rank : Nat) : Rat :=
  match rank with
  | 0 => 1
  | 2 => 5/2
  | 3 => 7/2
  | 4 => 9/2
  | _ => 3/2

/-- Whether the creature-rank arm applies: a creature caster
that is not a player-owned pet. -/
def fxRankApplies (u : UnitFx) : Bool :=
  !u.player && !(u.hunter || u.pet)

/-- Benefit for a damage-Done call over the subject's holders
(creature casters and player-without-stat-pct fixtures: pure
int sums; the stat-percent arm takes no vectors). -/
def fxBenefit (c : CombineCase) : Int :=
  let subj := doneSubject c
  let cmask := fxCreatureMask c.victim
  scanFlat subj.holders aModDamageDone
      (some (schoolMask c.spell.spell.school)) +
    scanFlat subj.holders aModFlatVersus (some cmask)

/-- The post-custom coefficient feeding the op-24 scan
(`spellBonusWithCoeffs` internals: template wins, else
default; then the custom dispatch at the wired shape). -/
def fxCoeff1 (c : CombineCase) (donePart : Bool) : Rat :=
  let s := c.spell.spell
  let template := (effectAt s c.effIndex).bonusCoefficient
  let coeff0 :=
    if template ≥ 0 then template
    else defaultCoefficient s c.spell.castRow c.spell.dur c.dot
  customCoefficient s coeff0 donePart 1 none

/-- Damage-Done inputs over the scans. `bonusZero` (coefficient
base) and `dZero` (damage base) are decided by the caller from
the respective pre-mod bases (the scans need them). Fixture
discipline: pet casters plant no holders, so the owner-holder
scan and the caster-holder scan agree vacuously. -/
def fxDoneBundle (c : CombineCase) (bonusZero dZero : Bool) :
    DamageDoneInputs :=
  let s := c.spell.spell
  let subj := doneSubject c
  { damage := f32ToRat c.amount.bits,
    creatureRankApplies := fxRankApplies subj,
    creatureRankMod := fxRankMod subj.rank,
    schoolPctDone :=
      scanSchoolPct c.sources subj.holders
        (schoolMask s.school) s.spellFamilyName s.spellFamilyFlags
        c.equip,
    versusMultiplier :=
      scanMult subj.holders aModDoneVersus
        (some (fxCreatureMask c.victim)),
    doneCreatureFlat :=
      scanFlat subj.holders aModDoneCreature
        (some (fxCreatureMask c.victim)),
    overrideMods :=
      toModelPairs (scanOverride c.sources subj.holders
        s.spellFamilyName s.spellFamilyFlags),
    isHunterPet := subj.hunter,
    happiness := subj.happiness,
    benefit := (fxBenefit c : Rat),
    stack := c.stack, dot := c.dot,
    casterIsPlayer := subj.player,
    bonusDamageMods :=
      scanModSums c.sources subj.holders s.spellFamilyName
        s.spellFamilyFlags spellmodSpellBonusDamage bonusZero
        none,
    damageMods :=
      scanModSums c.sources subj.holders s.spellFamilyName
        s.spellFamilyFlags spellmodDamage dZero none,
    dotMods :=
      scanModSums c.sources subj.holders s.spellFamilyName
        s.spellFamilyFlags spellmodDot dZero none }

/-- The pre-mod damage base of a damage-Done call (decides the
DOT/DAMAGE pct skip), through the real
`spellBonusWithCoeffs`. -/
def fxDoneBase (c : CombineCase) : Rat :=
  let s := c.spell.spell
  let b := fxDoneBundle c false false
  let total0 : Rat :=
    (b.doneCreatureFlat : Rat) +
      overrideDamageAdds b.overrideMods (f32ToRat c.amount.bits)
        c.dot (auraMaxTicks s c.spell.dur)
  let total :=
    spellBonusWithCoeffs s c.spell.castRow c.spell.dur
      c.effIndex total0 b.benefit c.dot true b.casterIsPlayer
      b.bonusDamageMods
  (f32ToRat c.amount.bits) + total * c.stack

def doneEcho (c : CombineCase) (b : DamageDoneInputs) : String :=
  let s := c.spell.spell
  let subj := doneSubject c
  let ov := scanOverride c.sources subj.holders s.spellFamilyName
    s.spellFamilyFlags
  let happy := hunterPetHappinessFactor b.isHunterPet b.happiness
  let ticks := auraMaxTicks s c.spell.dur
  jObj [("benefit", toString b.benefit),
    ("school_pct", jRat b.schoolPctDone),
    ("versus", jRat b.versusMultiplier),
    ("done_flat", toString b.doneCreatureFlat),
    ("overrides", jOverrideEcho ov),
    ("happy", jRat happy),
    ("rank_applies", jBool b.creatureRankApplies),
    ("rank_mod", jRat b.creatureRankMod),
    ("rank", toString subj.rank),
    ("bonus_mods", jModSums b.bonusDamageMods),
    ("damage_mods", jModSums b.damageMods),
    ("dot_mods", jModSums b.dotMods),
    ("ticks", toString ticks)]

def donePayload (c : CombineCase) :
    (String × String × String × String) :=
  let b := fxDoneBundle c (fxCoeff1 c true == 0)
    (fxDoneBase c == 0)
  let s := c.spell.spell
  ("map", "damage_done", jCombineCase c,
    jObj [("out",
        jRat (spellDamageBonusDone s c.spell.castRow c.spell.dur
          c.effIndex b)),
      ("echo", doneEcho c b)])

/-- Plain combine case: player caster, creature victim, no auras,
`equip` siblings fixed to the vacuous pass. -/
def mkCombine (spell : SpellFx) (amount : F32Input) (dot : Bool) :
    CombineCase :=
  ⟨spell, -1, 0, mkUnitFx true, mkUnitFx false, none, [], 0,
    amount, dot, 1⟩

def withCaster (c : CombineCase) (u : UnitFx) : CombineCase :=
  { c with caster := u }

def withVictim (c : CombineCase) (u : UnitFx) : CombineCase :=
  { c with victim := u }

def withSources (c : CombineCase) (ss : List SourceFx) :
    CombineCase :=
  { c with sources := ss }

def withHolders (u : UnitFx) (hs : List HolderFx) : UnitFx :=
  { u with holders := hs }

def mkHolder (spellId : Nat) (effs : List AuraFx) : HolderFx :=
  ⟨spellId, true, effs⟩

/-- Mask-meeting spell (family 0, flags `0x1`) for override and
spell-mod scans. -/
def fxFlagged : SpellFx :=
  mkSpellFx 1 2 0 0 0 0 1 60 0 0 0 0x1 dmgClassMagic 0 7 9
    row3000 dur0
    (mkEffFx effectSchoolDamage cneg1_0 25 0 0 0 c1_0, effZero,
      effZero)

/-- Generic scan source (family 0, full masks, vacuous equip). -/
def srcFull (id : Nat) : SourceFx := mkSourceFx id 0 [0x1, 0x1, 0x1]

/-- Single-effect holder on the generic source. -/
def fxHolder (aura : Nat) (misc amount : Int) : HolderFx :=
  mkHolder 101 [mkAuraFx aura misc amount 0]

/-- `damage_done`: the three gates plus the neutral twin. -/
def doneGatePayloads : List (String × String × String × String) :=
  let fixed :=
    mkSpellFx 1 2 0 0 0 0 1 60 0 0 0 0 dmgClassMagic 0x10 7 9
      row3000 dur0
      (mkEffFx effectSchoolDamage cneg1_0 25 0 0 0 c1_0, effZero,
        effZero)
  let ex3 :=
    mkSpellFx 1 2 0 0 0x2000_0000 0 1 60 0 0 0 0 dmgClassMagic 0
      7 9 row3000 dur0
      (mkEffFx effectSchoolDamage cneg1_0 25 0 0 0 c1_0, effZero,
        effZero)
  let ignite :=
    mkSpellFx 1 2 0 0 0 0 1 60 0 0 familyMage 0x0800_0000
      dmgClassMagic 0 7 9 row3000 dur0
      (mkEffFx effectSchoolDamage cneg1_0 25 0 0 0 c1_0, effZero,
        effZero)
  [donePayload (mkCombine fixed c100_0 false),
    donePayload (mkCombine ex3 c100_0 false),
    donePayload (mkCombine ignite c100_0 false),
    donePayload (mkCombine (fxPlain row3000 dur0) c100_0 false)]

/-- `damage_done`: totem delegation (an aura'd owner, so a
missed delegation would read the bare totem instead; plus the
bare twin). The test calls with both the totem and the owner
and asserts both match. -/
def doneTotemPayloads : List (String × String × String × String) :=
  let totem := { mkUnitFx false with totem := true }
  let owner :=
    withHolders (mkUnitFx true) [fxHolder aModDamageDone 4 70]
  [donePayload
    ({ withCaster (mkCombine (fxPlain row3000 dur0) c100_0 false)
      totem with
      owner := some owner }),
    donePayload
      (withCaster (mkCombine (fxPlain row3000 dur0) c100_0 false)
        (mkUnitFx false))]

/-- Creature caster with rank, versus mask, and no pet entry. -/
def fxCreatureCaster (rank ctype : Nat) : UnitFx :=
  { mkUnitFx false with rank := rank, ctype := ctype }

/-- `damage_done`: the creature-rank arm (every slot plus the
rank-5+ default arm, the player twin, and the player-owned-pet
exclusion both kinds). -/
def doneRankPayloads : List (String × String × String × String) :=
  (([0, 1, 2, 3, 4, 5] : List Nat).map fun r =>
    donePayload
      (withCaster (mkCombine (fxPlain row3000 dur0) c100_0 false)
        (fxCreatureCaster r 7)))
  ++ [donePayload (mkCombine (fxPlain row3000 dur0) c100_0 false),
    donePayload
      (withCaster (mkCombine (fxPlain row3000 dur0) c100_0 false)
        ({ fxCreatureCaster 1 7 with
          hunter := true, happiness := 700000 })),
    donePayload
      (withCaster (mkCombine (fxPlain row3000 dur0) c100_0 false)
        ({ fxCreatureCaster 1 7 with pet := true }))]

/-- `damage_done`: school-pct general arm, its three negative
gates (misc mismatch, restricted cast class, restricted
source), the subclass-mask non-gate, and the paladin-seals
arm with its flag twin. -/
def doneSchoolPayloads : List (String × String × String × String) :=
  let seals :=
    mkSpellFx 1 2 0 0 0 0 1 60 0 0 familyPaladin 0x0800_0000
      dmgClassMagic 0 7 9 row3000 dur0
      (mkEffFx effectSchoolDamage cneg1_0 25 0 0 0 c1_0, effZero,
        effZero)
  let sealsNoFlag :=
    mkSpellFx 1 2 0 0 0 0 1 60 0 0 familyPaladin 0x0
      dmgClassMagic 0 7 9 row3000 dur0
      (mkEffFx effectSchoolDamage cneg1_0 25 0 0 0 c1_0, effZero,
        effZero)
  let srcBad : SourceFx :=
    { srcFull 101 with equipClass := 5 }
  [donePayload
    (withSources
      (withCaster (mkCombine (fxPlain row3000 dur0) c100_0 false)
        (withHolders (mkUnitFx true)
          [fxHolder aModDamagePctDone 4 25]))
      [srcFull 101]),
    donePayload
      (withSources
        (withCaster
          (mkCombine (fxPlain row3000 dur0) c100_0 false)
          (withHolders (mkUnitFx true)
            [fxHolder aModDamagePctDone 2 25]))
        [srcFull 101]),
    donePayload
      ({ withSources
        (withCaster
          (mkCombine (fxPlain row3000 dur0) c100_0 false)
          (withHolders (mkUnitFx true)
            [fxHolder aModDamagePctDone 4 25]))
        [srcFull 101] with equip := 2 }),
    donePayload
      ({ withSources
        (withCaster
          (mkCombine (fxPlain row3000 dur0) c100_0 false)
          (withHolders (mkUnitFx true)
            [fxHolder aModDamagePctDone 4 25]))
        [srcFull 101] with equipMask := 1 }),
    donePayload
      (withSources
        (withCaster
          (mkCombine (fxPlain row3000 dur0) c100_0 false)
          (withHolders (mkUnitFx true)
            [fxHolder aModDamagePctDone 4 25]))
        [srcBad]),
    donePayload
      (withSources
        (withCaster (mkCombine seals c100_0 false)
          (withHolders (mkUnitFx true)
            [fxHolder aModDamagePctDone 1 25]))
        [srcFull 101]),
    donePayload
      (withSources
        (withCaster (mkCombine sealsNoFlag c100_0 false)
          (withHolders (mkUnitFx true)
            [fxHolder aModDamagePctDone 1 25]))
        [srcFull 101]),
    donePayload
      (withCaster (mkCombine (fxPlain row3000 dur0) c100_0 false)
        (withHolders (mkUnitFx true)
          [fxHolder aModDamagePctDone 4 25]))]

/-- `damage_done`: versus multiplier, creature flat, and their
mask gates (mismatch and the zero-mask ctype). -/
def doneVersusPayloads : List (String × String × String × String) :=
  [donePayload
    (withCaster (mkCombine (fxPlain row3000 dur0) c100_0 false)
      (withHolders (mkUnitFx true)
        [fxHolder aModDoneVersus 64 10])),
    donePayload
      (withCaster (mkCombine (fxPlain row3000 dur0) c100_0 false)
        (withHolders (mkUnitFx true)
          [fxHolder aModDoneVersus 8 10])),
    donePayload
      (withVictim
        (withCaster
          (mkCombine (fxPlain row3000 dur0) c100_0 false)
          (withHolders (mkUnitFx true)
            [fxHolder aModDoneVersus 64 10]))
        ({ mkUnitFx false with ctype := 0 })),
    donePayload
      (withCaster (mkCombine (fxPlain row3000 dur0) c100_0 false)
        (withHolders (mkUnitFx true)
          [fxHolder aModDoneCreature 64 50])),
    donePayload
      (withCaster (mkCombine (fxPlain row3000 dur0) c100_0 false)
        (withHolders (mkUnitFx true)
          [fxHolder aModDoneCreature 8 50]))]

/-- Flagged spell with a periodic tail (ticks 5 at dur15000). -/
def fxFlaggedDot : SpellFx :=
  fxEffs
    (mkSpellFx 1 2 0 0 0 0 1 60 0 0 0 0x1 dmgClassMagic 0 7 9
      row3000 dur15000
      (mkEffFx effectSchoolDamage cneg1_0 25 0 0 0 c1_0, effZero,
        effZero))
    (dirEff 2) (perEff auraPeriodicDamage 3000) effZero

/-- Flagged spell with infinite duration (ticks 0). -/
def fxFlaggedInf : SpellFx :=
  fxEffs
    (mkSpellFx 1 2 0 0 0 0 1 60 0 0 0 0x1 dmgClassMagic 0 7 9
      row3000 durNeg1
      (mkEffFx effectSchoolDamage cneg1_0 25 0 0 0 c1_0, effZero,
        effZero))
    (dirEff 2) (perEff auraPeriodicDamage 2000) effZero

/-- `damage_done`: override folds (flat ids, the 4555 direct and
DoT quotients, the zero-divisor skip, unknown id, family and
mask misses, multi-holder accumulation). -/
def doneOverridePayloads :
    List (String × String × String × String) :=
  let ov (misc amount : Int) : CombineCase :=
    withSources
      (withCaster (mkCombine fxFlagged c100_0 false)
        (withHolders (mkUnitFx true)
          [mkHolder 101 [mkAuraFx aOverride misc amount 0]]))
      [srcFull 101]
  [donePayload (ov 4418 30),
    donePayload (ov 4554 40),
    donePayload (ov 4555 800),
    donePayload
      (withSources
        (withCaster (mkCombine fxFlaggedDot c100_0 true)
          (withHolders (mkUnitFx true)
            [mkHolder 101
              [mkAuraFx aOverride 4555 500 0]]))
        [srcFull 101]),
    donePayload
      (withSources
        (withCaster (mkCombine fxFlaggedInf c100_0 true)
          (withHolders (mkUnitFx true)
            [mkHolder 101
              [mkAuraFx aOverride 4555 500 0]]))
        [srcFull 101]),
    donePayload (ov 9999 30),
    donePayload
      (withSources
        (withCaster (mkCombine fxFlagged c100_0 false)
          (withHolders (mkUnitFx true)
            [mkHolder 102
              [mkAuraFx aOverride 4418 30 0]]))
        [mkSourceFx 102 99 [0x1, 0x1, 0x1]]),
    donePayload
      (withSources
        (withCaster (mkCombine fxFlagged c100_0 false)
          (withHolders (mkUnitFx true)
            [mkHolder 102
              [mkAuraFx aOverride 4418 30 0]]))
        [mkSourceFx 102 0 [0x2, 0x2, 0x2]]),
    donePayload
      (withSources
        (withCaster (mkCombine fxFlagged c100_0 false)
          (withHolders (mkUnitFx true)
            [mkHolder 101 [mkAuraFx aOverride 4418 10 0],
              mkHolder 101
                [mkAuraFx aOverride 4418 20 0]]))
        [srcFull 101])]

/-- `damage_done`: happiness bands on hunter pets (332999 /
333000 / 665999 / 666000) plus the non-pet twin. -/
def doneHappyPayloads : List (String × String × String × String) :=
  (([332999, 333000, 665999, 666000] : List Nat).map fun h =>
    donePayload
      (withCaster (mkCombine (fxPlain row3000 dur0) c100_0 false)
        ({ fxCreatureCaster 0 7 with
          hunter := true, happiness := h })))
  ++ [donePayload
    (withCaster (mkCombine (fxPlain row3000 dur0) c100_0 false)
      (fxCreatureCaster 0 7))]

/-- Spell with a template coefficient on slot 0. -/
def fxTemplate (tpl : F32Input) (level : Nat) : SpellFx :=
  mkSpellFx 1 2 0 0 0 0 1 level 0 0 0 0 dmgClassMagic 0 7 9
    row3000 dur0
    (mkEffFx effectSchoolDamage tpl 25 0 0 0 c1_0, effZero,
      effZero)

/-- `damage_done`: benefit scaling, the benefit school gate,
template-wins with the penalty skipped, default-plus-penalty,
and Seal of Command (the wired chain shape is `targets = 1`,
covered on the spells side). -/
def doneBenefitPayloads :
    List (String × String × String × String) :=
  let ben : HolderFx := fxHolder aModDamageDone 4 70
  [donePayload (mkCombine (fxPlain row3000 dur0) c100_0 false),
    donePayload
      (withCaster (mkCombine (fxPlain row3000 dur0) c100_0 false)
        (withHolders (mkUnitFx true) [ben])),
    -- Benefit school gate: a misc that misses the cast
    -- school contributes nothing.
    donePayload
      (withCaster (mkCombine (fxPlain row3000 dur0) c100_0 false)
        (withHolders (mkUnitFx true)
          [fxHolder aModDamageDone 0 70])),
    donePayload
      (withCaster (mkCombine (fxPlain row3000 dur0) c100_0 false)
        (withHolders (mkUnitFx true)
          [fxHolder aModFlatVersus 64 70])),
    donePayload
      (withCaster (mkCombine (fxPlain row3000 dur0) c100_0 false)
        (withHolders (mkUnitFx true)
          [fxHolder aModFlatVersus 8 70])),
    donePayload
      (withCaster
        (mkCombine (fxTemplate c1_5 1) c100_0 false)
        (withHolders (mkUnitFx true) [ben])),
    donePayload
      (withCaster
        (mkCombine (fxTemplate cneg1_0 1) c100_0 false)
        (withHolders (mkUnitFx true) [ben])),
    donePayload
      (withCaster (mkCombine fxSeal c100_0 false)
        (withHolders (mkUnitFx true) [ben]))]

/-- `damage_done`: stack scaling 0/2/5. -/
def doneStackPayloads : List (String × String × String × String) :=
  ([0, 2, 5] : List Nat).map fun n =>
    donePayload
      ({ withCaster
        (mkCombine (fxPlain row3000 dur0) c100_0 false)
        (withHolders (mkUnitFx true)
          [fxHolder aModDamageDone 4 70]) with stack := n })

/-- `damage_done`: the DOT/DAMAGE mod sandwich (flat, pct,
composed), the dot-op swap pair, op mismatch, the
plain-creature subject skip (EXC-COE-8 closed; the arm
stays a pin), and the zero-base pct skip pair. -/
def doneModPayloads : List (String × String × String × String) :=
  let modH (op : Nat) (flat pct : Int) : List HolderFx :=
    [mkHolder 101
      ([mkAuraFx aAddFlat (op : Int) flat 0,
        mkAuraFx aAddPct (op : Int) pct 0].filter
        fun e => e.amount != 0)]
  [donePayload
    (withSources
      (withCaster (mkCombine fxFlagged c100_0 false)
        (withHolders (mkUnitFx true) (modH spellmodDamage 10 0)))
      [srcFull 101]),
    donePayload
      (withSources
        (withCaster (mkCombine fxFlagged c100_0 false)
          (withHolders (mkUnitFx true)
            (modH spellmodDamage 0 50)))
        [srcFull 101]),
    donePayload
      (withSources
        (withCaster (mkCombine fxFlagged c100_0 false)
          (withHolders (mkUnitFx true)
            (modH spellmodDamage 10 50)))
        [srcFull 101]),
    donePayload
      (withSources
        (withCaster (mkCombine fxFlagged c100_0 true)
          (withHolders (mkUnitFx true)
            (modH spellmodDamage 10 0)))
        [srcFull 101]),
    donePayload
      (withSources
        (withCaster (mkCombine fxFlagged c100_0 true)
          (withHolders (mkUnitFx true) (modH spellmodDot 10 0)))
        [srcFull 101]),
    donePayload
      (withSources
        (withCaster (mkCombine fxFlagged c100_0 false)
          (withHolders (mkUnitFx true)
            [mkHolder 101
              [mkAuraFx aAddFlat 1 10 0]]))
        [srcFull 101]),
    donePayload
      (withSources
        (withCaster
          (mkCombine fxFlagged c100_0 false)
          (withHolders (fxCreatureCaster 0 7)
            (modH spellmodDamage 10 50)))
        [srcFull 101]),
    donePayload
      (withSources
        (withCaster (mkCombine fxFlagged c0_0 false)
          (withHolders (mkUnitFx true)
            (modH spellmodDamage 0 50)))
        [srcFull 101]),
    donePayload
      (withSources
        (withCaster (mkCombine fxFlagged c0_0 false)
          (withHolders (mkUnitFx true)
            ([fxHolder aModDoneCreature 64 10] ++
              modH spellmodDamage 0 50)))
        [srcFull 101])]

/-- `damage_done`: the positivity gate (negative, exact zero). -/
def donePositivePayloads :
    List (String × String × String × String) :=
  [donePayload
    (withCaster (mkCombine (fxPlain row3000 dur0) c100_0 false)
      (withHolders (mkUnitFx true)
        [fxHolder aModDoneCreature 64 (-1000)])),
    donePayload
      (withCaster (mkCombine (fxPlain row3000 dur0) c100_0 false)
        (withHolders (mkUnitFx true)
          [fxHolder aModDoneCreature 64 (-100)]))]

def donePayloads : List (String × String × String × String) :=
  doneGatePayloads ++ doneTotemPayloads ++ doneRankPayloads
    ++ doneSchoolPayloads ++ doneVersusPayloads
    ++ doneOverridePayloads ++ doneHappyPayloads
    ++ doneBenefitPayloads ++ doneStackPayloads ++ doneModPayloads
    ++ donePositivePayloads

/-! ## Map-side vectors: damage-Taken and melee-Taken -/

def fxTakenBundle (c : CombineCase) (baseIsZero : Bool) :
    DamageTakenInputs :=
  let s := c.spell.spell
  { damage := f32ToRat c.amount.bits,
    takenFlatSum :=
      scanFlat c.victim.holders aModDamageTaken
        (some (schoolMask s.school)),
    takenTotalMod :=
      scanMult c.victim.holders aModDamagePctTaken
        (some (schoolMask s.school)),
    stack := c.stack, dot := c.dot,
    victimIsPlayer := c.victim.player,
    bonusDamageMods :=
      scanModSums c.sources c.victim.holders s.spellFamilyName
        s.spellFamilyFlags spellmodSpellBonusDamage baseIsZero
        none }

def takenPayload (c : CombineCase) :
    (String × String × String × String) :=
  let b2 := fxTakenBundle c (fxCoeff1 c false == 0)
  let s := c.spell.spell
  ("map", "damage_taken", jCombineCase c,
    jObj [("out",
        jRat (spellDamageBonusTaken s c.spell.castRow c.spell.dur
          c.effIndex b2)),
      ("echo",
        jObj [("flat", toString b2.takenFlatSum),
          ("mult", jRat b2.takenTotalMod),
          ("bonus_mods", jModSums b2.bonusDamageMods)])])

/-- `damage_taken`: ex4 gate, flats with the dampen clamp and its
strict-boundary trio, school masks, template/default/SoC
coefficients, the DoT per-tick coefficient threading, stack
scaling, the negativity gate via a negative multiplier, and
victim op-24 mods (flat/pct on a player victim, creature
twin). -/
def takenPayloads : List (String × String × String × String) :=
  let ex4 :=
    mkSpellFx 1 2 0 0 0 0x100 1 60 0 0 0 0 dmgClassMagic 0 7 9
      row3000 dur0
      (mkEffFx effectSchoolDamage cneg1_0 25 0 0 0 c1_0, effZero,
        effZero)
  let vic (hs : List HolderFx) (c : CombineCase) : CombineCase :=
    withVictim c (withHolders (mkUnitFx false) hs)
  [takenPayload (mkCombine ex4 c100_0 false),
    takenPayload (mkCombine (fxPlain row3000 dur0) c100_0 false),
    takenPayload
      (vic [fxHolder aModDamageTaken 4 50]
        (mkCombine (fxPlain row3000 dur0) c100_0 false)),
    takenPayload
      (vic [fxHolder aModDamageTaken 4 (-30)]
        (mkCombine (fxPlain row3000 dur0) c100_0 false)),
    takenPayload
      (vic [fxHolder aModDamageTaken 4 (-60)]
        (mkCombine (fxPlain row3000 dur0) c100_0 false)),
    takenPayload
      (vic [fxHolder aModDamageTaken 4 (-49)]
        (mkCombine (fxPlain row3000 dur0) c100_0 false)),
    takenPayload
      (vic [fxHolder aModDamageTaken 4 (-50)]
        (mkCombine (fxPlain row3000 dur0) c100_0 false)),
    takenPayload
      (vic [fxHolder aModDamageTaken 4 (-51)]
        (mkCombine (fxPlain row3000 dur0) c100_0 false)),
    takenPayload
      (vic [fxHolder aModDamageTaken 2 50]
        (mkCombine (fxPlain row3000 dur0) c100_0 false)),
    takenPayload
      (vic [fxHolder aModDamagePctTaken 4 50]
        (mkCombine (fxPlain row3000 dur0) c100_0 false)),
    takenPayload
      (vic [fxHolder aModDamageTaken 4 50]
        (mkCombine (fxTemplate c2_0 60) c100_0 false)),
    takenPayload
      (vic [fxHolder aModDamageTaken 4 100]
        (mkCombine fxSeal c100_0 false)),
    takenPayload
      ({ vic [fxHolder aModDamageTaken 4 50]
        (mkCombine (fxPlain row3000 dur0) c100_0 false) with
        stack := 2 }),
    takenPayload
      (vic [fxHolder aModDamageTaken 4 50]
        (mkCombine (fxDot row3000 dur15000) c100_0 true)),
    takenPayload
      (vic [fxHolder aModDamageTaken 4 50]
        (mkCombine (fxDot row3000 dur15000) c100_0 false)),
    takenPayload
      (vic [fxHolder aModDamagePctTaken 4 (-150)]
        (mkCombine (fxPlain row3000 dur0) c100_0 false)),
    takenPayload
      (vic [fxHolder aModDamagePctTaken 4 (-100)]
        (mkCombine (fxPlain row3000 dur0) c100_0 false)),
    takenPayload
      (withSources
        (withVictim (mkCombine fxFlagged c100_0 false)
          (withHolders (mkUnitFx true)
            [fxHolder aModDamageTaken 4 50,
              mkHolder 101
                [mkAuraFx aAddFlat
                  (spellmodSpellBonusDamage : Int) 50 0]]))
        [srcFull 101]),
    takenPayload
      (withSources
        (withVictim (mkCombine fxFlagged c100_0 false)
          (withHolders (mkUnitFx true)
            [fxHolder aModDamageTaken 4 50,
              mkHolder 101
                [mkAuraFx aAddPct
                  (spellmodSpellBonusDamage : Int) 100 0]]))
        [srcFull 101]),
    takenPayload
      (withSources
        (withVictim (mkCombine fxFlagged c100_0 false)
          (withHolders (mkUnitFx false)
            [fxHolder aModDamageTaken 4 50,
              mkHolder 101
                [mkAuraFx aAddFlat
                  (spellmodSpellBonusDamage : Int) 50 0]]))
        [srcFull 101])]

def fxMeleeBundle (c : CombineCase) : MeleeTakenInputs :=
  let s := c.spell.spell
  { damage := f32ToRat c.amount.bits,
    meleeFlat := scanFlat c.victim.holders aModMeleeTaken none,
    rangedFlat :=
      scanFlat c.victim.holders aModRangedTaken none,
    schoolFlat :=
      scanFlat c.victim.holders aModDamageTaken
        (some (schoolMask s.school)),
    schoolPct :=
      scanMult c.victim.holders aModDamagePctTaken
        (some (schoolMask s.school)),
    meleePct :=
      scanMult c.victim.holders aModMeleeTakenPct none,
    rangedPct :=
      scanMult c.victim.holders aModRangedTakenPct none,
    stack := c.stack, dot := c.dot,
    victimIsPlayer := c.victim.player,
    bonusDamageMods :=
      scanModSums c.sources c.victim.holders s.spellFamilyName
        s.spellFamilyFlags spellmodSpellBonusDamage
        (fxCoeff1 c false == 0) none }

def meleePayload (c : CombineCase) :
    (String × String × String × String) :=
  let b := fxMeleeBundle c
  let s := c.spell.spell
  ("map", "melee_taken", jCombineCase c,
    jObj [("out",
        jRat (meleeDamageBonusTaken s c.spell.castRow c.spell.dur
          c.effIndex b)),
      ("echo",
        jObj [("mflat", toString b.meleeFlat),
          ("rflat", toString b.rangedFlat),
          ("school_flat", toString b.schoolFlat),
          ("school_pct", jRat b.schoolPct),
          ("mpct", jRat b.meleePct),
          ("rpct", jRat b.rangedPct),
          ("bonus_mods", jModSums b.bonusDamageMods)])])

/-- Melee or ranged physical spell (school 0). -/
def fxPhysical (dmg : Nat) : SpellFx :=
  mkSpellFx 1 0 0 0 0 0 1 60 0 0 0 0 dmg 0 7 9 row3000 dur0
    (mkEffFx effectSchoolDamage cneg1_0 25 0 0 0 c1_0, effZero,
      effZero)

/-- Physical spell without effect 2/10 (weapon-based shape). -/
def fxPhysicalPlain (dmg : Nat) : SpellFx :=
  mkSpellFx 1 0 0 0 0 0 1 60 0 0 0 0 dmg 0 7 9 row3000 dur0
    (mkEffFx effectApplyAura cneg1_0 25 0 auraDummy 0 c1_0,
      effZero, effZero)

/-- Physical heal-effect spell (stays weapon-based: only
effect 2 forces scaling). -/
def fxPhysicalHeal : SpellFx :=
  mkSpellFx 1 0 0 0 0 0 1 60 0 0 0 0 dmgClassMelee 0 7 9
    row3000 dur0
    (mkEffFx effectHeal cneg1_0 25 0 0 0 c1_0, effZero, effZero)

/-- Melee spell with a real DoT (dur15000, 3000 ms ticks). -/
def fxMeleeDot : SpellFx :=
  mkSpellFx 1 0 0 0 0 0 1 60 0 0 0 0 dmgClassMelee 0 7 9
    row3000 dur15000
    (mkEffFx effectApplyAura cneg1_0 25 0 auraPeriodicDamage 3000
      c1_0,
      effZero, effZero)

/-- `melee_taken`: ex4 gate, the Seal-of-Command id exemption,
the paladin-melee exemption with its ranged twin, weapon-based
vs scaled flats, melee/ranged sum selection, pcts, school-flat
and school-pct flow with the mask twin, the no-dampen contrast
(over-negative flats hit positivity, not the clamp), and stack
scaling. -/
def meleePayloads : List (String × String × String × String) :=
  let vic (hs : List HolderFx) (c : CombineCase) : CombineCase :=
    withVictim c (withHolders (mkUnitFx false) hs)
  let ex4 :=
    mkSpellFx 1 0 0 0 0 0x100 1 60 0 0 0 0 dmgClassMelee 0 7 9
      row3000 dur0
      (mkEffFx effectSchoolDamage cneg1_0 25 0 0 0 c1_0, effZero,
        effZero)
  let paladinMelee :=
    mkSpellFx 1 0 0 0 0 0 1 60 0 0 familyPaladin 0 dmgClassMelee
      0 7 9 row3000 dur0
      (mkEffFx effectSchoolDamage cneg1_0 25 0 0 0 c1_0, effZero,
        effZero)
  let paladinRanged :=
    mkSpellFx 1 0 0 0 0 0 1 60 0 0 familyPaladin 0
      dmgClassRanged 0 7 9 row3000 dur0
      (mkEffFx effectSchoolDamage cneg1_0 25 0 0 0 c1_0, effZero,
        effZero)
  [meleePayload (mkCombine ex4 c100_0 false),
    meleePayload (mkCombine fxSeal c100_0 false),
    meleePayload (mkCombine paladinMelee c100_0 false),
    meleePayload (mkCombine paladinRanged c100_0 false),
    meleePayload
      (vic [fxHolder aModMeleeTaken 0 30]
        (mkCombine (fxPhysicalPlain dmgClassMelee) c100_0
          false)),
    meleePayload
      (vic [fxHolder aModMeleeTaken 0 30]
        (mkCombine (fxPhysical dmgClassMelee) c100_0 false)),
    meleePayload
      (vic [fxHolder aModMeleeTaken 0 30]
        (mkCombine fxPhysicalHeal c100_0 false)),
    meleePayload
      (vic [fxHolder aModMeleeTaken 0 30]
        (mkCombine fxMeleeDot c100_0 true)),
    meleePayload
      (vic [fxHolder aModMeleeTaken 0 30]
        (mkCombine (fxPhysicalPlain dmgClassMelee) c100_0
          true)),
    meleePayload
      (vic [fxHolder aModRangedTaken 0 30]
        (mkCombine (fxPhysicalPlain dmgClassRanged) c100_0
          false)),
    meleePayload
      (vic [fxHolder aModMeleeTaken 0 30]
        (mkCombine (fxPhysicalPlain dmgClassRanged) c100_0
          false)),
    meleePayload
      (vic [fxHolder aModRangedTaken 0 30]
        (mkCombine (fxPhysicalPlain dmgClassMelee) c100_0
          false)),
    meleePayload
      (vic [fxHolder aModMeleeTakenPct 0 50]
        (mkCombine (fxPhysicalPlain dmgClassMelee) c100_0
          false)),
    meleePayload
      (vic [fxHolder aModRangedTakenPct 0 50]
        (mkCombine (fxPhysicalPlain dmgClassMelee) c100_0
          false)),
    meleePayload
      (vic [fxHolder aModRangedTakenPct 0 50]
        (mkCombine (fxPhysicalPlain dmgClassRanged) c100_0
          false)),
    meleePayload
      (vic [fxHolder aModDamageTaken 1 50]
        (mkCombine (fxPhysicalPlain dmgClassMelee) c100_0
          false)),
    meleePayload
      (vic [fxHolder aModDamagePctTaken 1 50]
        (mkCombine (fxPhysicalPlain dmgClassMelee) c100_0
          false)),
    meleePayload
      (vic [fxHolder aModDamageTaken 2 50]
        (mkCombine (fxPhysicalPlain dmgClassMelee) c100_0
          false)),
    meleePayload
      (vic [fxHolder aModMeleeTaken 0 (-300)]
        (mkCombine (fxPhysicalPlain dmgClassMelee) c100_0
          false)),
    meleePayload
      ({ vic [fxHolder aModMeleeTaken 0 30]
        (mkCombine (fxPhysicalPlain dmgClassMelee) c100_0
          false) with
        stack := 2 })]

/-! ## Map-side vectors: healing Done and Taken -/

def fxHealBenefit (c : CombineCase) : Int :=
  scanFlat (doneSubject c).holders aModHealingDone
    (some (schoolMask c.spell.spell.school))

def fxHealDoneBundle (c : CombineCase) (bonusZero dZero : Bool) :
    HealDoneInputs :=
  let s := c.spell.spell
  let subj := doneSubject c
  { heal := f32ToRat c.amount.bits,
    overrideMods :=
      toModelPairs (scanOverride c.sources subj.holders
        s.spellFamilyName s.spellFamilyFlags),
    benefit := (fxHealBenefit c : Rat),
    doneTotalMod :=
      scanMult subj.holders aModHealingDonePct none,
    stack := c.stack, dot := c.dot,
    casterIsPlayer := subj.player,
    bonusDamageMods :=
      scanModSums c.sources subj.holders s.spellFamilyName
        s.spellFamilyFlags spellmodSpellBonusDamage bonusZero
        none,
    damageMods :=
      scanModSums c.sources subj.holders s.spellFamilyName
        s.spellFamilyFlags spellmodDamage dZero none,
    dotMods :=
      scanModSums c.sources subj.holders s.spellFamilyName
        s.spellFamilyFlags spellmodDot dZero none }

def fxHealDoneBase (c : CombineCase) : Rat :=
  let s := c.spell.spell
  let b := fxHealDoneBundle c false false
  let total :=
    spellBonusWithCoeffs s c.spell.castRow c.spell.dur
      c.effIndex
      (overrideHealAdds b.overrideMods) b.benefit c.dot true
      b.casterIsPlayer b.bonusDamageMods
  (f32ToRat c.amount.bits) + total * c.stack

def healDonePayload (c : CombineCase) :
    (String × String × String × String) :=
  let b := fxHealDoneBundle c (fxCoeff1 c true == 0)
    (fxHealDoneBase c == 0)
  let s := c.spell.spell
  let subj := doneSubject c
  ("map", "heal_done", jCombineCase c,
    jObj [("out",
        jRat (spellHealingBonusDone s c.spell.castRow c.spell.dur
          c.effIndex b)),
      ("echo",
        jObj [("benefit", toString b.benefit),
          ("pct", jRat b.doneTotalMod),
          ("overrides",
            jOverrideEcho
              (scanOverride c.sources subj.holders
                s.spellFamilyName s.spellFamilyFlags)),
          ("bonus_mods", jModSums b.bonusDamageMods),
          ("damage_mods", jModSums b.damageMods),
          ("dot_mods", jModSums b.dotMods),
          ("ticks",
            toString (auraMaxTicks s c.spell.dur))])])

/-- Plain heal spell (one HEAL effect, magic class). -/
def fxHeal : SpellFx :=
  mkSpellFx 1 1 0 0 0 0 1 60 0 0 0 0 dmgClassMagic 0 7 9
    row3000 dur0
    (mkEffFx effectHeal cneg1_0 25 0 0 0 c1_0, effZero, effZero)

/-- NONE-class passive heal spell (the Lay-on-Hands gate shape). -/
def fxHealNonePassive : SpellFx :=
  mkSpellFx 1 1 0x40 0 0 0 1 60 0 0 0 0 dmgClassNone 0 7 9
    row3000 dur0
    (mkEffFx effectHeal cneg1_0 25 0 0 0 c1_0, effZero, effZero)

/-- NONE-class non-passive heal spell (gate twin). -/
def fxHealNone : SpellFx :=
  mkSpellFx 1 1 0 0 0 0 1 60 0 0 0 0 dmgClassNone 0 7 9
    row3000 dur0
    (mkEffFx effectHeal cneg1_0 25 0 0 0 c1_0, effZero, effZero)

/-- `heal_done`: totem delegation, the NONE-passive gate pair
(gated vs flowing, pinned by a nonzero benefit), fixed/ex3
gates, override folds incl. the odd-amount quarter, benefit
and its school gate, pct, the mod sandwich both ops, and the
negativity gate. -/
def healDonePayloads : List (String × String × String × String) :=
  let fixed :=
    mkSpellFx 1 1 0 0 0 0 1 60 0 0 0 0 dmgClassMagic 0x10 7 9
      row3000 dur0
      (mkEffFx effectHeal cneg1_0 25 0 0 0 c1_0, effZero,
        effZero)
  let ex3 :=
    mkSpellFx 1 1 0 0 0x2000_0000 0 1 60 0 0 0 0 dmgClassMagic 0 7 9
      row3000 dur0
      (mkEffFx effectHeal cneg1_0 25 0 0 0 c1_0, effZero,
        effZero)
  let ben : HolderFx := fxHolder aModHealingDone 2 70
  [healDonePayload
    (withCaster (mkCombine fxHeal c100_0 false)
      ({ mkUnitFx false with totem := true })),
    healDonePayload
      (withCaster (mkCombine fxHeal c100_0 false)
        (mkUnitFx false)),
    healDonePayload
      (withCaster
        (mkCombine fxHealNonePassive cneg5_0 false)
        (withHolders (mkUnitFx true) [ben])),
    healDonePayload
      (withCaster (mkCombine fxHealNone cneg5_0 false)
        (withHolders (mkUnitFx true) [ben])),
    healDonePayload (mkCombine fxHealNonePassive c100_0 false),
    healDonePayload (mkCombine fixed c100_0 false),
    healDonePayload (mkCombine ex3 c100_0 false),
    healDonePayload
      (withSources
        (withCaster (mkCombine fxFlagged c100_0 false)
          (withHolders (mkUnitFx true)
            [mkHolder 101 [mkAuraFx aOverride 4415 100 0]]))
        [srcFull 101]),
    healDonePayload
      (withSources
        (withCaster (mkCombine fxFlagged c100_0 false)
          (withHolders (mkUnitFx true)
            [mkHolder 101 [mkAuraFx aOverride 4415 101 0]]))
        [srcFull 101]),
    healDonePayload
      (withSources
        (withCaster (mkCombine fxFlagged c100_0 false)
          (withHolders (mkUnitFx true)
            [mkHolder 101 [mkAuraFx aOverride 3736 40 0]]))
        [srcFull 101]),
    healDonePayload
      (withCaster (mkCombine fxHeal c100_0 false)
        (withHolders (mkUnitFx true) [ben])),
    -- Heal-benefit school gate: a misc that misses the cast
    -- school contributes nothing.
    healDonePayload
      (withCaster (mkCombine fxHeal c100_0 false)
        (withHolders (mkUnitFx true)
          [fxHolder aModHealingDone 0 70])),
    healDonePayload
      (withCaster (mkCombine fxHeal c100_0 false)
        (withHolders (mkUnitFx true)
          [fxHolder aModHealingDonePct 0 25])),
    healDonePayload
      (withSources
        (withCaster (mkCombine fxFlagged c100_0 false)
          (withHolders (mkUnitFx true)
            [mkHolder 101
              [mkAuraFx aAddFlat (spellmodDamage : Int) 10
                0]]))
        [srcFull 101]),
    healDonePayload
      (withSources
        (withCaster (mkCombine fxFlagged c100_0 true)
          (withHolders (mkUnitFx true)
            [mkHolder 101
              [mkAuraFx aAddFlat (spellmodDot : Int) 10 0]]))
        [srcFull 101]),
    healDonePayload (mkCombine fxHeal cneg5_0 false)]

def fxHealTakenBundle (c : CombineCase) : HealTakenInputs :=
  let s := c.spell.spell
  { heal := f32ToRat c.amount.bits,
    healingPctMin :=
      scanMaxMod c.victim.holders aModHealingPct false,
    healingPctMax :=
      scanMaxMod c.victim.holders aModHealingPct true,
    healingWayAmounts := scanWayAmts c.victim.holders,
    takenFlatSum :=
      scanFlat c.victim.holders aModHealing
        (some (schoolMask s.school)),
    blessingDummies :=
      scanBlessing c.sources c.victim.holders,
    stack := c.stack, dot := c.dot,
    victimIsPlayer := c.victim.player,
    bonusDamageMods :=
      scanModSums c.sources c.victim.holders s.spellFamilyName
        s.spellFamilyFlags spellmodSpellBonusDamage
        (fxCoeff1 c false == 0) none }

def healTakenPayload (c : CombineCase) :
    (String × String × String × String) :=
  let b := fxHealTakenBundle c
  let s := c.spell.spell
  ("map", "heal_taken", jCombineCase c,
    jObj [("out",
        jRat (spellHealingBonusTaken s c.spell.castRow
          c.spell.dur c.effIndex b)),
      ("echo",
        jObj [("min", toString b.healingPctMin),
          ("max", toString b.healingPctMax),
          ("way",
            jArr ((scanWayAmts c.victim.holders).map toString)),
          ("blessing",
            jBlessingEcho
              (scanBlessing c.sources c.victim.holders)),
          ("flat", toString b.takenFlatSum),
          ("bonus_mods", jModSums b.bonusDamageMods)])])

/-- `heal_taken`: min/max pct selection, the NONE-class early
return with its way/blessing fixtures ignored, Healing Way
(shaman, twin negatives, stacked dummies), Blessing of Light
(both bit/eff arms and every gate miss), flats with the dampen
trio, the negativity gate, and victim op-24 mods. -/
def healTakenPayloads :
    List (String × String × String × String) :=
  let vic (hs : List HolderFx) (c : CombineCase) : CombineCase :=
    withVictim c (withHolders (mkUnitFx false) hs)
  let shamanFlash :=
    mkSpellFx 1 1 0 0 0 0 1 60 0 0 familyShaman 0x40
      dmgClassMagic 0 7 9 row3000 dur0
      (mkEffFx effectHeal cneg1_0 25 0 0 0 c1_0, effZero,
        effZero)
  let paladinFlash :=
    mkSpellFx 1 1 0 0 0 0 1 60 0 0 familyPaladin 0x2000
      dmgClassMagic 0 7 9 row3000 dur0
      (mkEffFx effectHeal cneg1_0 25 0 0 0 c1_0, effZero,
        effZero)
  let paladinHoly :=
    mkSpellFx 1 1 0 0 0 0 1 60 0 0 familyPaladin 0x8000_0000
      dmgClassMagic 0 7 9 row3000 dur0
      (mkEffFx effectHeal cneg1_0 25 0 0 0 c1_0, effZero,
        effZero)
  let noneSpell :=
    mkSpellFx 1 1 0 0 0 0 1 60 0 0 0 0 dmgClassNone 0 7 9
      row3000 dur0
      (mkEffFx effectHeal cneg1_0 25 0 0 0 c1_0, effZero,
        effZero)
  let blessSrc : SourceFx :=
    { srcFull 103 with visual := 300, flags := 0x1000_0000 }
  let way : HolderFx :=
    mkHolder 29203 [mkAuraFx auraDummy 0 100 0]
  [healTakenPayload
    (vic [fxHolder aModHealingPct 0 (-20)]
      (mkCombine fxHeal c100_0 false)),
    healTakenPayload
      (vic [fxHolder aModHealingPct 0 30]
        (mkCombine fxHeal c100_0 false)),
    healTakenPayload
      (vic [fxHolder aModHealingPct 0 (-20),
        fxHolder aModHealingPct 0 30]
        (mkCombine fxHeal c100_0 false)),
    healTakenPayload (mkCombine fxHeal c100_0 false),
    healTakenPayload
      (withSources
        (vic [fxHolder aModHealingPct 0 (-20), way,
          mkHolder 103 [mkAuraFx auraDummy 0 60 0]]
          (mkCombine noneSpell c100_0 false))
        [blessSrc]),
    healTakenPayload
      (withSources
        (vic [way] (mkCombine shamanFlash c100_0 false)) []),
    healTakenPayload
      (vic [way] (mkCombine fxHeal c100_0 false)),
    healTakenPayload (mkCombine shamanFlash c100_0 false),
    healTakenPayload
      (vic
        [mkHolder 29203
          [mkAuraFx auraDummy 0 50 0, mkAuraFx auraDummy 0 50 0]]
        (mkCombine shamanFlash c100_0 false)),
    healTakenPayload
      (withSources
        (vic
          [mkHolder 103
            [mkAuraFx auraDummy 0 0 0,
              mkAuraFx auraDummy 0 60 0]]
          (mkCombine paladinFlash c100_0 false))
        [blessSrc]),
    healTakenPayload
      (withSources
        (vic
          [mkHolder 103 [mkAuraFx auraDummy 0 40 0]]
          (mkCombine paladinHoly c100_0 false))
        [blessSrc]),
    healTakenPayload
      (withSources
        (vic
          [mkHolder 103 [mkAuraFx auraDummy 0 60 0]]
          (mkCombine paladinFlash c100_0 false))
        [blessSrc]),
    healTakenPayload
      (withSources
        (vic
          [mkHolder 103
            [mkAuraFx auraDummy 0 0 0,
              mkAuraFx auraDummy 0 60 0]]
          (mkCombine fxHeal c100_0 false))
        [blessSrc]),
    healTakenPayload
      (withSources
        (vic
          [mkHolder 103
            [mkAuraFx auraDummy 0 0 0,
              mkAuraFx auraDummy 0 60 0]]
          (mkCombine paladinFlash c100_0 false))
        [{ blessSrc with visual := 0 }]),
    healTakenPayload
      (vic [fxHolder aModHealing 2 50]
        (mkCombine fxHeal c100_0 false)),
    healTakenPayload
      (vic [fxHolder aModHealing 4 50]
        (mkCombine (fxTemplate c2_0 60) c100_0 false)),
    healTakenPayload
      (vic [fxHolder aModHealing 2 (-49)]
        (mkCombine fxHeal c100_0 false)),
    healTakenPayload
      (vic [fxHolder aModHealing 2 (-50)]
        (mkCombine fxHeal c100_0 false)),
    healTakenPayload
      (vic [fxHolder aModHealing 2 (-51)]
        (mkCombine fxHeal c100_0 false)),
    healTakenPayload (mkCombine fxHeal cneg5_0 false),
    healTakenPayload
      (withSources
        (withVictim (mkCombine fxFlagged c100_0 false)
          (withHolders (mkUnitFx true)
            [fxHolder aModHealing 4 50,
              mkHolder 101
                [mkAuraFx aAddFlat
                  (spellmodSpellBonusDamage : Int) 50 0]]))
        [srcFull 101])]

/-! ## Map-side vectors: `apply_spell_mod` direct -/

/-- One direct spell-mod case. -/
structure ModCase where
  spell : SpellFx
  op : Nat
  base : F32Input
  subjectPlayer : Bool
  holders : List HolderFx
  sources : List SourceFx
  dropCharge : Bool
  applied : Option (List (Nat × Nat))

def jModCase (c : ModCase) : String :=
  jObj [("spell", jSpellFx c.spell), ("op", toString c.op),
    ("base", jFloat c.base),
    ("player", jBool c.subjectPlayer),
    ("auras", jArr (c.holders.map jHolderFx)),
    ("sources", jArr (c.sources.map jSourceFx)),
    ("drop", jBool c.dropCharge),
    ("applied",
      jMaybe (c.applied.map fun l =>
        jArr (l.map fun (id, i) =>
          jObj [("spell", toString id),
            ("eff", toString i)])))]

/-- Contributing `(spellId, effIdx)` pairs with positive charges
(the charge-drop echo; the test asserts exactly these drop). -/
def scanDrops (sources : List SourceFx)
    (holders : List HolderFx) (family flags op : Nat)
    (baseIsZero : Bool) (applied : Option (List (Nat × Nat))) :
    List (Nat × Nat) :=
  -- Rust only drops against a live ledger (`applied.is_some`,
  -- `cooldown.rs:630-638`): without one, charges never burn.
  if !applied.isSome then []
  else holders.flatMap fun h =>
    match sourceAt sources h.spellId with
    | none => []
    | some src =>
      if src.family != family then []
      else
        (h.effs.zipIdx.filterMap fun (e, i) =>
          let isMod :=
            e.aura == aAddFlat || e.aura == aAddPct
          let skipPct := e.aura == aAddPct && baseIsZero
          let skipLedger :=
            match applied with
            | none => false
            | some l =>
              e.charges == -1 && !(l.contains (h.spellId, i))
          if isMod && 0 <= e.misc && e.misc == (op : Int) &&
              fxBit flags (itemTypeAt src i) && !skipPct &&
              !skipLedger && 0 < e.charges then
            some (h.spellId, i)
          else none)

def modPayload (c : ModCase) :
    (String × String × String × String) :=
  let s := c.spell.spell
  let baseZero := f32ToRat c.base.bits == 0
  let sums :=
    scanModSums c.sources c.holders s.spellFamilyName
      s.spellFamilyFlags c.op baseZero c.applied
  ("map", "apply_spell_mod", jModCase c,
    jObj [("out",
        jRat (moddedValue
          (modSubjectOfPlayer c.subjectPlayer)
          (ignoresCasterModifiers s) sums
          (f32ToRat c.base.bits))),
      ("echo",
        jObj [("sums", jModSums sums),
          ("drops",
            jArr ((scanDrops c.sources c.holders
              s.spellFamilyName s.spellFamilyFlags c.op
              baseZero c.applied).map fun (id, i) =>
              jObj [("spell", toString id),
                ("eff", toString i)]))])])

/-- `apply_spell_mod`: subject/ex3 gates, flat/pct/composed,
family/op/mask misses, the exhausted-charge ledger arms
(skip/apply/no-ledger), the zero-base pct skip, charge drops,
multi-holder accumulation, and op parameterization. -/
def modPayloads : List (String × String × String × String) :=
  let base : ModCase :=
    ⟨fxFlagged, spellmodDamage, c100_0, true, [], [srcFull 101],
      false, none⟩
  let ex3spell :=
    mkSpellFx 1 2 0 0 0x2000_0000 0 1 60 0 0 0 0x1 dmgClassMagic 0 7 9
      row3000 dur0
      (mkEffFx effectSchoolDamage cneg1_0 25 0 0 0 c1_0, effZero,
        effZero)
  let hFlat : HolderFx :=
    mkHolder 101 [mkAuraFx aAddFlat 0 10 0]
  let hPct : HolderFx := mkHolder 101 [mkAuraFx aAddPct 0 50 0]
  let hBoth : HolderFx := mkHolder 101
    [mkAuraFx aAddFlat 0 10 0, mkAuraFx aAddPct 0 50 0]
  let hSpent : HolderFx :=
    mkHolder 101 [mkAuraFx aAddFlat 0 10 (-1)]
  let hDot : HolderFx := mkHolder 101
    [mkAuraFx aAddFlat (spellmodDot : Int) 10 0]
  let hMismatch : HolderFx :=
    mkHolder 101 [mkAuraFx aAddFlat 1 10 0]
  let hOther : HolderFx :=
    mkHolder 102 [mkAuraFx aAddFlat 0 10 0]
  let hDrop2 : HolderFx :=
    mkHolder 101 [mkAuraFx aAddFlat 0 10 2]
  let hDrop1 : HolderFx :=
    mkHolder 101 [mkAuraFx aAddFlat 0 10 1]
  let hSecond : HolderFx :=
    mkHolder 101 [mkAuraFx aAddFlat 0 20 0]
  let srcOther : List SourceFx := [mkSourceFx 102 99 [0x1]]
  let srcMaskMiss : List SourceFx := [mkSourceFx 101 0 [0x2]]
  let cFlat : ModCase := { base with holders := [hFlat] }
  let cOther : ModCase := { base with holders := [hOther] }
  let cSpent : ModCase := { base with holders := [hSpent] }
  let cDot : ModCase := { base with op := spellmodDot }
  [modPayload { cFlat with subjectPlayer := false },
    modPayload { cFlat with spell := ex3spell },
    modPayload base,
    modPayload cFlat,
    modPayload { base with holders := [hPct] },
    modPayload { base with holders := [hBoth] },
    modPayload { cOther with sources := srcOther },
    modPayload { base with holders := [hMismatch] },
    modPayload { cFlat with sources := srcMaskMiss },
    modPayload { cSpent with applied := some [] },
    modPayload { cSpent with applied := some [(101, 0)] },
    modPayload cSpent,
    modPayload { base with base := c0_0, holders := [hBoth] },
    modPayload { base with dropCharge := true, holders := [hDrop2], applied := some [] },
    modPayload { base with dropCharge := true, holders := [hDrop1], applied := some [] },
    modPayload { base with holders := [hFlat, hSecond] },
    modPayload { cDot with holders := [hDot] }]

/-! ## Map-side vectors: routing compositions -/

def routeDirectPayload (c : CombineCase) :
    (String × String × String × String) :=
  let c2 := { c with dot := false, stack := 1 }
  let db := fxDoneBundle c2 (fxCoeff1 c2 true == 0)
    (fxDoneBase c2 == 0)
  let tb := fxTakenBundle c2 (fxCoeff1 c2 false == 0)
  let s := c.spell.spell
  let d1 :=
    spellDamageBonusDone s c.spell.castRow c.spell.dur
      c.effIndex db
  ("map", "route_direct", jCombineCase c,
    jObj [("out",
        jRat (directDamageBonus s c.spell.castRow c.spell.dur
          c.effIndex db tb)),
      ("echo",
        jObj [("done", jRat d1),
          ("done_echo", doneEcho c2 db),
          ("taken_flat", toString tb.takenFlatSum),
          ("taken_mult", jRat tb.takenTotalMod)])])

/-- `route_direct`: neutral, taken-flat, and done-benefit plus
taken-pct chains. -/
def routeDirectPayloads :
    List (String × String × String × String) :=
  [routeDirectPayload
    (mkCombine (fxPlain row3000 dur0) c100_0 false),
    routeDirectPayload
      (withVictim
        (mkCombine (fxPlain row3000 dur0) c100_0 false)
        (withHolders (mkUnitFx false)
          [fxHolder aModDamageTaken 4 50])),
    routeDirectPayload
      (withVictim
        (withCaster
          (mkCombine (fxPlain row3000 dur0) c100_0 false)
          (withHolders (mkUnitFx true)
            [fxHolder aModDamageDone 4 70]))
        (withHolders (mkUnitFx false)
          [fxHolder aModDamagePctTaken 4 50]))]

def routeSnapDamagePayload (c : CombineCase) :
    (String × String × String × String) :=
  let c2 := { c with dot := true, stack := 1 }
  let db := fxDoneBundle c2 (fxCoeff1 c2 true == 0)
    (fxDoneBase c2 == 0)
  let s := c.spell.spell
  ("map", "route_snapshot_damage", jCombineCase c,
    jObj [("out",
        jRat (applySnapshotDamageDone s c.spell.castRow
          c.spell.dur c.effIndex db)),
      ("echo",
        jObj [("done",
            jRat (spellDamageBonusDone s c.spell.castRow
              c.spell.dur c.effIndex db)),
          ("ticks",
            toString (auraMaxTicks s c.spell.dur))])])

def routeSnapHealPayload (c : CombineCase) :
    (String × String × String × String) :=
  let c2 := { c with dot := true, stack := 1 }
  let hb := fxHealDoneBundle c2 (fxCoeff1 c2 true == 0)
    (fxHealDoneBase c2 == 0)
  let s := c.spell.spell
  ("map", "route_snapshot_heal", jCombineCase c,
    jObj [("out",
        jRat (applySnapshotHealingDone s c.spell.castRow
          c.spell.dur c.effIndex hb)),
      ("echo",
        jObj [("done",
            jRat (spellHealingBonusDone s c.spell.castRow
              c.spell.dur c.effIndex hb)),
          ("ticks",
            toString (auraMaxTicks s c.spell.dur))])])

/-- HoT spell (periodic heal, dur15000, 3000 ms ticks). -/
def fxHot : SpellFx :=
  mkSpellFx 1 1 0 0 0 0 1 60 0 0 0 0 dmgClassMagic 0 7 9
    row3000 dur15000
    (mkEffFx effectApplyAura cneg1_0 25 0 auraPeriodicHeal 3000
      c1_0,
      effZero, effZero)

/-- Snapshots: a real DoT/HoT snapshot each, the instant-spell
zero-factor arm, and the DoT override quotient under snapshot. -/
def routeSnapPayloads : List (String × String × String × String) :=
  [routeSnapDamagePayload
    (withCaster (mkCombine (fxDot row3000 dur15000) c100_0 false)
      (withHolders (mkUnitFx true)
        [fxHolder aModDamageDone 4 70])),
    routeSnapDamagePayload
      (mkCombine (fxPlain row3000 dur0) c100_0 false),
    routeSnapDamagePayload
      (withSources
        (withCaster
          (mkCombine fxFlaggedDot c100_0 false)
          (withHolders (mkUnitFx true)
            [mkHolder 101
              [mkAuraFx aOverride 4555 500 0]]))
        [srcFull 101]),
    routeSnapHealPayload
      (withCaster (mkCombine fxHot c100_0 false)
        (withHolders (mkUnitFx true)
          [fxHolder aModHealingDone 2 70])),
    routeSnapHealPayload
      (mkCombine fxHeal c100_0 false)]

/-- Ranged spell with a real DoT (dur15000, 3000 ms ticks). -/
def fxRangedDot : SpellFx :=
  mkSpellFx 1 0 0 0 0 0 1 60 0 0 0 0 dmgClassRanged 0 7 9
    row3000 dur15000
    (mkEffFx effectApplyAura cneg1_0 25 0 auraPeriodicDamage 3000
      c1_0,
      effZero, effZero)

def routeTickPayload (c : CombineCase) :
    (String × String × String × String) :=
  let c2 := { c with dot := true, stack := 1 }
  let s := c.spell.spell
  let mb := fxMeleeBundle c2
  let tb := fxTakenBundle c2 (fxCoeff1 c2 false == 0)
  let meleeSel := isMeleeDamageClass s.dmgClass
  ("map", "route_tick", jCombineCase c,
    jObj [("out",
        jRat (periodicTickBonus s c.spell.castRow c.spell.dur
          c.effIndex tb mb)),
      ("echo",
        jObj [("melee", jBool meleeSel),
          ("mflat", toString mb.meleeFlat),
          ("school_flat", toString mb.schoolFlat),
          ("taken_flat", toString tb.takenFlatSum)])])

/-- `route_tick`: melee-to-melee-arm and magic-to-magic-arm
selection (pinned by decoy sums on the other arm), the
ranged-to-melee-arm pin, forced-dot dropping weapon-based,
and the fixed-damage gate. -/
def routeTickPayloads : List (String × String × String × String) :=
  let fixed :=
    mkSpellFx 1 2 0 0 0 0 1 60 0 0 0 0 dmgClassMagic 0x10 7 9
      row3000 dur0
      (mkEffFx effectSchoolDamage cneg1_0 25 0 0 0 c1_0, effZero,
        effZero)
  [routeTickPayload
    (withVictim (mkCombine fxMeleeDot c100_0 false)
      (withHolders (mkUnitFx false)
        [fxHolder aModMeleeTaken 0 30])),
    routeTickPayload
      (withVictim
        (mkCombine (fxDot row3000 dur15000) c100_0 false)
        (withHolders (mkUnitFx false)
          [fxHolder aModDamageTaken 4 50,
            fxHolder aModMeleeTaken 0 999])),
    routeTickPayload
      (withVictim (mkCombine fxRangedDot c100_0 false)
        (withHolders (mkUnitFx false)
          [fxHolder aModRangedTaken 0 30])),
    routeTickPayload
      (withVictim (mkCombine fxMeleeDot c100_0 false)
        (withHolders (mkUnitFx false)
          [fxHolder aModDamageTaken 1 50])),
    routeTickPayload (mkCombine fixed c100_0 false)]

def routePayloads : List (String × String × String × String) :=
  routeDirectPayloads ++ routeSnapPayloads ++ routeTickPayloads

/-! ## Map-side vectors: proc chance end-to-end -/

/-- One proc-event store row fixture. -/
structure SpeFx where
  school : Nat
  family : Nat
  mask0 : Nat
  mask1 : Nat
  mask2 : Nat
  flags : Nat
  ex : Nat
  ppm : F32Input
  custom : F32Input
  cooldown : Nat

def jSpeFx (s : SpeFx) : String :=
  jObj [("school", toString s.school),
    ("family", toString s.family),
    ("mask",
      jArr [toString s.mask0, toString s.mask1, toString s.mask2]),
    ("flags", toString s.flags), ("ex", toString s.ex),
    ("ppm", jFloat s.ppm), ("custom", jFloat s.custom),
    ("cooldown", toString s.cooldown)]

def speLite (s : SpeFx) : ProcEventLite :=
  { schoolMask := s.school, spellFamilyName := s.family,
    spellFamilyMask := (s.mask0, s.mask1, s.mask2),
    procFlags := s.flags, procEx := s.ex,
    ppmRate := f32ToRat s.ppm.bits,
    customChance := f32ToRat s.custom.bits,
    cooldown := s.cooldown }

def mkSpeFx (flags : Nat) (ppm custom : F32Input) : SpeFx :=
  ⟨0, 0, 0, 0, 0, flags, 0, ppm, custom, 1000⟩

/-- One proc case: the aura-spell chance inputs, the raise shape,
both units, and the seed interval. `fireSide` selects the
fire (`true`) or no-fire (`false`) interval around `chance`;
extremal chances use tight any-seed intervals. -/
structure ProcCase where
  fn : String
  auraId : Nat
  auraProc : Nat
  auraFlags : Nat
  auraEx2 : Nat
  auraFamily : Nat
  auraFamFlags : Nat
  auraEx3 : Nat
  procKind : String
  victimSide : Bool
  raisedFlags : Nat
  attType : Nat
  spe : Option SpeFx
  owner : UnitFx
  other : UnitFx
  sources : List SourceFx
  chance : Rat
  fireSide : Bool
  verdict : String

/-- Fire interval around `chance` (same-side, margin 0.05;
extremal chances pin at the top edge). -/
def fireInterval (c : Rat) : Rat × Rat :=
  if 100 <= c then (999/10, 9999/100)
  else (max 0 (c - 5), c - 1/20)

/-- No-fire interval around `chance` (same-side, margin 0.05;
non-positive chances pin at the bottom edge). -/
def nofireInterval (c : Rat) : Rat × Rat :=
  if c <= 0 then (0, 1/100)
  else (c + 1/20, min 100 (c + 5))

def jProcCase (c : ProcCase) : String :=
  let (lo, hi) :=
    if c.fireSide then fireInterval c.chance
    else nofireInterval c.chance
  jObj [("aura",
      jObj [("id", toString c.auraId),
        ("proc", toString c.auraProc),
        ("proc_flags", toString c.auraFlags),
        ("ex2", toString c.auraEx2),
        ("family", toString c.auraFamily),
        ("fam_flags", toString c.auraFamFlags),
        ("ex3", toString c.auraEx3)]),
    ("proc", jStr c.procKind), ("victim", jBool c.victimSide),
    ("raised", toString c.raisedFlags),
    ("att", toString c.attType),
    ("spe", jMaybe (c.spe.map jSpeFx)),
    ("owner", jUnitFx c.owner), ("other", jUnitFx c.other),
    ("sources", jArr (c.sources.map jSourceFx)),
    ("lo", jRat lo), ("hi", jRat hi)]

def jVerdict (c : ProcCase) (modded speed : Rat)
    (pre : String) (gate : String) : String :=
  jObj [("verdict", jStr c.verdict),
    ("chance", jRat c.chance), ("modded", jRat modded),
    ("speed", jRat speed), ("pre", jStr pre), ("gate", gate)]

/-- The cooldown-on-failure ex2 bit (`procs.rs:81`). -/
def ex2CooldownBit : Nat := 0x0080_0000

/-- Trigger holder on the aura spell (PROC_TRIGGER_SPELL,
mirroring the s9a observation channel). -/
def triggerHolder (auraId : Nat) : HolderFx :=
  ⟨auraId, true, [⟨aProcTriggerSpell, 0, 0, 0⟩]⟩

/-- Plain proc owner: a player with the trigger holder and
2000 ms attack-time fields. -/
def procOwner (auraId : Nat) : UnitFx :=
  withHolders (mkUnitFx true) [triggerHolder auraId]

def procPayload (c : ProcCase) (modded speed : Rat) (pre gate : String) :
    (String × String × String × String) :=
  ("map", c.fn, jProcCase c, jVerdict c modded speed pre gate)

/-- Base proc chance over the raw speed selection. -/
def procChanceOf (auraProc : Nat) (spe : Option SpeFx)
    (victimSide : Bool) (speedMs : Nat) : Rat :=
  auraProcChance (spe.map speLite) auraProc victimSide speedMs

/-- Decoded speed selection over the owner's fields
and attack-speed pct. -/
def procSpeedOf (owner : UnitFx) (att : Nat) : Rat :=
  (unitBaseAttackTimeMs owner.baseTime.bits owner.offTime.bits
    owner.rangedTime.bits att owner.pct.bits : Rat)

/-- Ladder-case constructor: chance from inputs, verdict from
the fire side (`ok` / `rollFailed`). -/
def ladderCase (auraProc : Nat) (spe : Option SpeFx)
    (victimSide : Bool) (raised att : Nat) (kind : String)
    (owner other : UnitFx) (sources : List SourceFx)
    (fireSide : Bool) : ProcCase :=
  let speed := unitBaseAttackTimeMs owner.baseTime.bits
    owner.offTime.bits owner.rangedTime.bits att owner.pct.bits
  let chance := procChanceOf auraProc spe victimSide speed
  let aflags := match spe with | some s => s.flags | none => raised
  ⟨"proc_ladder", 10001, auraProc, aflags,
    ex2CooldownBit, 0, 0x1, 0, kind, victimSide, raised, att,
    spe, owner, other, sources, chance, fireSide,
    if fireSide then "ok" else "rollFailed"⟩

def ladderPayload (c : ProcCase) :
    (String × String × String × String) :=
  let speed := procSpeedOf c.owner c.attType
  procPayload c c.chance speed "na" (jObj [])

/-- `proc_ladder`: DBC flats (0/50/100), custom selection and
fallback, negative customs, the PPM overwrite (dealer,
victim exclusion, main/off/ranged selection (EXC-COE-6
closed: ranged reads its own field), the zero-word
zero-chance pins on
both hands, the fixed realistic-word pin), ppm-0/negative
arms, pre-roll failure observability, and the PPM formula
over decoded speeds. Attack-time words are realistic
`f32` bit patterns throughout. Every vector carries a spe
row (cooldown-only where the family under test is not the
event row) so the failure cooldown keeps `rollFailed`
distinct from `failed`; the `None` row shape is
behaviorally identical (same chance arm, same event
value) and stays unpinned by decision. -/
def ladderPayloads : List (String × String × String × String) :=
  let owner := procOwner 10001
  let other := mkUnitFx false
  let barePlayer := mkUnitFx true
  let vicOwner := withHolders (mkUnitFx false)
    [triggerHolder 10001]
  let dealer (proc : Nat) (spe : Option SpeFx) (fire : Bool) :
      ProcCase :=
    ladderCase proc spe false pfDealMeleeSwing 0 "none" owner
      other [] fire
  -- Every ladder vector carries a cooldown-only spe (flags =
  -- raised, zero ppm/custom): behaviorally identical to no row
  -- (same `_` chance arm, same event value, vacuous
  -- school/family gates), but the failure cooldown it enables
  -- keeps `rollFailed` observationally distinct from `failed`.
  -- The `None` ROW shape stays unpinned by decision.
  [ladderPayload
    (dealer 0 (some (mkSpeFx pfDealMeleeSwing c0_0 c0_0))
      false),
    ladderPayload
      (dealer 100 (some (mkSpeFx pfDealMeleeSwing c0_0 c0_0))
        true),
    ladderPayload
      (dealer 50 (some (mkSpeFx pfDealMeleeSwing c0_0 c0_0))
        true),
    ladderPayload
      (dealer 50 (some (mkSpeFx pfDealMeleeSwing c0_0 c0_0))
        false),
    ladderPayload
      (dealer 50 (some (mkSpeFx pfDealMeleeSwing c0_0 c0_0))
        true),
    ladderPayload
      (dealer 50 (some (mkSpeFx pfDealMeleeSwing c0_0 c0_0))
        false),
    ladderPayload
      (dealer 10 (some (mkSpeFx pfDealMeleeSwing c0_0 c50_0))
        true),
    ladderPayload
      (dealer 10 (some (mkSpeFx pfDealMeleeSwing c0_0 c50_0))
        false),
    ladderPayload
      (dealer 30 (some (mkSpeFx pfDealMeleeSwing c0_0 c0_0))
        true),
    ladderPayload
      (dealer 30 (some (mkSpeFx pfDealMeleeSwing c0_0 c0_0))
        false),
    ladderPayload
      (dealer 50
        (some (mkSpeFx pfDealMeleeSwing c0_0 cneg5_0)) false),
    ladderPayload
      (ladderCase 50
        (some (mkSpeFx pfDealMeleeSwing c2_0 c0_0)) false
        pfDealMeleeSwing 0 "none"
        ({ owner with baseTime := t3000 }) other [] true),
    ladderPayload
      (ladderCase 50
        (some (mkSpeFx pfDealMeleeSwing c2_0 c0_0)) false
        pfDealMeleeSwing 0 "none"
        ({ owner with baseTime := t3000 }) other [] false),
    ladderPayload
      (ladderCase 50
        (some (mkSpeFx pfDealMeleeSwing c2_0 c100_0)) false
        pfDealMeleeSwing 0 "none"
        ({ owner with baseTime := t3000 }) other [] true),
    ladderPayload
      (ladderCase 50
        (some (mkSpeFx pfDealMeleeSwing c2_0 c100_0)) false
        pfDealMeleeSwing 0 "none"
        ({ owner with baseTime := t3000 }) other [] false),
    ladderPayload
      (ladderCase 50
        (some (mkSpeFx pfTakeMeleeSwing c2_0 c0_0)) true
        pfTakeMeleeSwing 0 "none" vicOwner barePlayer [] true),
    ladderPayload
      (ladderCase 50
        (some (mkSpeFx pfTakeMeleeSwing c2_0 c0_0)) true
        pfTakeMeleeSwing 0 "none" vicOwner barePlayer [] false),
    ladderPayload
      (ladderCase 50
        (some (mkSpeFx pfDealMeleeSwing c2_0 c0_0)) false
        pfDealMeleeSwing 1 "none"
        ({ owner with baseTime := t2000, offTime := t3500 }) other
        [] true),
    ladderPayload
      (ladderCase 50
        (some (mkSpeFx pfDealMeleeSwing c2_0 c0_0)) false
        pfDealMeleeSwing 1 "none"
        ({ owner with baseTime := t2000, offTime := t3500 }) other
        [] false),
    ladderPayload
      (ladderCase 50
        (some (mkSpeFx pfDealMeleeSwing c2_0 c0_0)) false
        pfDealMeleeSwing 2 "none"
        ({ owner with
          baseTime := t2000, offTime := t3500,
          rangedTime := t9999 })
        other [] true),
    ladderPayload
      (ladderCase 50
        (some (mkSpeFx pfDealMeleeSwing c2_0 c0_0)) false
        pfDealMeleeSwing 2 "none"
        ({ owner with
          baseTime := t2000, offTime := t3500,
          rangedTime := t9999 })
        other [] false),
    ladderPayload
      (ladderCase 50
        (some (mkSpeFx pfDealMeleeSwing c3_0 c0_0)) false
        pfDealMeleeSwing 0 "none"
        ({ owner with baseTime := c0_0, offTime := c0_0 }) other []
        false),
    ladderPayload
      (ladderCase 50
        (some (mkSpeFx pfDealMeleeSwing c3_0 c0_0)) false
        pfDealMeleeSwing 1 "none"
        ({ owner with baseTime := c0_0, offTime := c0_0 }) other []
        false),
    ladderPayload
      (ladderCase 50
        (some (mkSpeFx pfDealMeleeSwing c2_0 c0_0)) false
        pfDealMeleeSwing 0 "none"
        ({ owner with baseTime := t2000 }) other [] true),
    ladderPayload
      (dealer 50
        (some (mkSpeFx pfDealMeleeSwing cneg1_0 c0_0)) false),
    ladderPayload
      ({ dealer 50 (some (mkSpeFx 0 c0_0 c0_0)) true with
        auraFlags := 0, verdict := "failed" }),
    ladderPayload
      ({ ladderCase 50
        (some (mkSpeFx pfDealMeleeSwing c0_0 c0_0)) false
        pfTakeMeleeSwing 0 "none" owner other [] true with
        auraFlags := pfDealMeleeSwing, verdict := "failed" }),
    ladderPayload
      (ladderCase 50
        (some (mkSpeFx pfDealMeleeSwing c1_0 c0_0)) false
        pfDealMeleeSwing 0 "none" owner other [] true),
    ladderPayload
      (ladderCase 50
        (some (mkSpeFx pfDealMeleeSwing c1_0 c0_0)) false
        pfDealMeleeSwing 0 "none" owner other [] false),
    ladderPayload
      (ladderCase 50
        (some (mkSpeFx pfDealMeleeSwing c3_5 c0_0)) false
        pfDealMeleeSwing 0 "none"
        ({ owner with baseTime := t3500 }) other [] true),
    ladderPayload
      (ladderCase 50
        (some (mkSpeFx pfDealMeleeSwing c3_5 c0_0)) false
        pfDealMeleeSwing 0 "none"
        ({ owner with baseTime := t3500 }) other [] false),
    ladderPayload
      (ladderCase 50
        (some (mkSpeFx pfDealMeleeSwing c0_5 c0_0)) false
        pfDealMeleeSwing 0 "none"
        ({ owner with baseTime := t1500 }) other [] true),
    ladderPayload
      (ladderCase 50
        (some (mkSpeFx pfDealMeleeSwing c0_5 c0_0)) false
        pfDealMeleeSwing 0 "none"
        ({ owner with baseTime := t1500 }) other [] false),
    ladderPayload
      (ladderCase 50
        (some (mkSpeFx pfDealMeleeSwing c2_0 c50_0)) false
        pfDealMeleeSwing 0 "none"
        ({ owner with baseTime := t3000 }) other [] true),
    ladderPayload
      (ladderCase 50
        (some (mkSpeFx pfDealMeleeSwing c2_0 c50_0)) false
        pfDealMeleeSwing 0 "none"
        ({ owner with baseTime := t3000 }) other [] false),
    ladderPayload
      (ladderCase 10
        (some (mkSpeFx pfTakeMeleeSwing c0_0 c50_0)) true
        pfTakeMeleeSwing 0 "none" vicOwner barePlayer [] true),
    ladderPayload
      (ladderCase 10
        (some (mkSpeFx pfTakeMeleeSwing c0_0 c50_0)) true
        pfTakeMeleeSwing 0 "none" vicOwner barePlayer [] false)]

/-! ## Map-side vectors: Wrath, Omen, modded chance -/

/-- Gate-input facts for the fixed proc spells
(`magic`/`heal`/`melee`/`magic_aura`, built by the test). -/
def procGateEcho (kind : String) : String :=
  match kind with
  | "none" =>
    jObj [("present", jBool false),
      ("dmg_class", toString dmgClassNone),
      ("positive", jBool false), ("aura", jBool false)]
  | "magic" =>
    jObj [("present", jBool true),
      ("dmg_class", toString dmgClassMagic),
      ("positive", jBool false), ("aura", jBool false)]
  | "heal" =>
    jObj [("present", jBool true),
      ("dmg_class", toString dmgClassMagic),
      ("positive", jBool true), ("aura", jBool false)]
  | "melee" =>
    jObj [("present", jBool true),
      ("dmg_class", toString dmgClassMelee),
      ("positive", jBool false), ("aura", jBool false)]
  | _ =>
    jObj [("present", jBool true),
      ("dmg_class", toString dmgClassMagic),
      ("positive", jBool false), ("aura", jBool true)]

/-- Whether the Wrath pre-section decides, over the fixed-spell
facts and through the real `wrathGateOk` (raises always carry
`NORMAL_HIT`). The call-site guard needs a proc spell at all
(`procs.rs:991-997`); the aura conjunct needs an
aura-applying proc spell AND a periodic side
(`procs.rs:830`). -/
def wrathGatePasses (kind : String) (victimSide : Bool)
    (raised : Nat) : Bool :=
  let magic : Bool :=
    kind == "magic" || kind == "magic_aura" || kind == "heal"
  let positive : Bool := kind == "heal"
  let periodicSide : Bool :=
    raised == pfDealHarmfulPeriodic ||
      raised == pfTakeHarmfulPeriodic
  let hasAura : Bool := kind == "magic_aura" && periodicSide
  kind != "none" &&
    wrathGateOk ⟨victimSide, magic, positive, true, hasAura⟩

/-- Wrath-case constructor: the pre-section verdict echo plus the
final verdict (pre-section roll on gate pass, general-ladder
verdict on fallthrough). -/
def wrathCase (auraProc : Nat) (spe : Option SpeFx)
    (victimSide : Bool) (raised : Nat) (kind : String)
    (owner other : UnitFx) (fireSide : Bool) : ProcCase :=
  let speed := unitBaseAttackTimeMs owner.baseTime.bits
    owner.offTime.bits owner.rangedTime.bits 0 owner.pct.bits
  -- On gate pass the pre-section rolls the DBC chance (spe
  -- ignored); on fallthrough the ladder chance rules.
  let ladder := procChanceOf auraProc spe victimSide speed
  let chance :=
    if wrathGatePasses kind victimSide raised then
      (auraProc : Rat)
    else ladder
  let aflags := match spe with | some s => s.flags | none => raised
  ⟨"proc_wrath", 25906, auraProc, aflags,
    ex2CooldownBit, 0, 0x1, 0, kind, victimSide, raised, 0,
    spe, owner, other, [], chance, fireSide,
    if fireSide then "ok" else "rollFailed"⟩

def wrathPreEcho (kind : String) (victimSide : Bool)
    (raised : Nat) : String :=
  if wrathGatePasses kind victimSide raised then "some"
  else "none"

def wrathPayload (c : ProcCase) :
    (String × String × String × String) :=
  let speed := procSpeedOf c.owner c.attType
  procPayload c c.chance speed
    (wrathPreEcho c.procKind c.victimSide c.raisedFlags)
    (procGateEcho c.procKind)

/-- `proc_wrath`: the gate-pass roll pair, spe-independence (custom
and PPM ignored), and fallthrough on every gate conjunct (victim
side, positive spell, aura-applying spell, non-magic class, no
proc spell) — each pinned by a firing seed the failed arm would
reject. -/
def wrathPayloads : List (String × String × String × String) :=
  let owner := procOwner 25906
  let other := mkUnitFx false
  let barePlayer := mkUnitFx true
  let vicOwner := withHolders (mkUnitFx false)
    [triggerHolder 25906]
  [wrathPayload
    (wrathCase 30
      (some (mkSpeFx pfDealHarmfulSpell c0_0 c0_0)) false
      pfDealHarmfulSpell "magic" owner other true),
    wrathPayload
      (wrathCase 30
        (some (mkSpeFx pfDealHarmfulSpell c0_0 c0_0)) false
        pfDealHarmfulSpell "magic" owner other false),
    wrathPayload
      (wrathCase 30
        (some (mkSpeFx pfDealHarmfulSpell c2_0 c100_0)) false
        pfDealHarmfulSpell "magic" owner other true),
    wrathPayload
      (wrathCase 30
        (some (mkSpeFx pfDealHarmfulSpell c2_0 c100_0)) false
        pfDealHarmfulSpell "magic" owner other false),
    wrathPayload
      (wrathCase 30
        (some (mkSpeFx pfTakeHarmfulSpell c2_0 c50_0)) true
        pfTakeHarmfulSpell "magic" vicOwner barePlayer true),
    wrathPayload
      (wrathCase 30
        (some (mkSpeFx pfTakeHarmfulSpell c2_0 c50_0)) true
        pfTakeHarmfulSpell "magic" vicOwner barePlayer false),
    wrathPayload
      (wrathCase 30
        (some (mkSpeFx pfDealHarmfulSpell c0_0 c0_0)) false
        pfDealHarmfulSpell "heal" owner other true),
    wrathPayload
      (wrathCase 30
        (some (mkSpeFx pfDealHarmfulSpell c0_0 c0_0)) false
        pfDealHarmfulSpell "heal" owner other false),
    wrathPayload
      (wrathCase 30
        (some (mkSpeFx pfDealHarmfulPeriodic c0_0 c0_0)) false
        pfDealHarmfulPeriodic "magic_aura" owner other true),
    wrathPayload
      (wrathCase 30
        (some (mkSpeFx pfDealMeleeSwing c0_0 c0_0)) false
        pfDealMeleeSwing "melee" owner other true),
    wrathPayload
      (wrathCase 30
        (some (mkSpeFx pfDealMeleeSwing c0_0 c0_0)) false
        pfDealMeleeSwing "none" owner other true)
      ]

/-- Omen-case constructor (flat-10 roll or unrolled failure). -/
def omenCase (victimSide : Bool) (raised : Nat) (kind : String)
    (owner other : UnitFx) (fireSide : Bool) (verdict : String) :
    ProcCase :=
  ⟨"proc_omen", 16864, 10, raised, ex2CooldownBit, 0, 0x1, 0,
    kind, victimSide, raised, 0,
    some (mkSpeFx raised c0_0 c0_0), owner, other, [], 10,
    fireSide, verdict⟩

def omenPayload (c : ProcCase) :
    (String × String × String × String) :=
  let speed := procSpeedOf c.owner c.attType
  procPayload c c.chance speed "some" (procGateEcho c.procKind)

/-- `proc_omen`: spell events fail unrolled (proved by the absent
cooldown on a would-fire seed), the melee flat-10 roll pair both
sides. -/
def omenPayloads : List (String × String × String × String) :=
  let owner := procOwner 16864
  let other := mkUnitFx false
  let barePlayer := mkUnitFx true
  let vicOwner := withHolders (mkUnitFx false)
    [triggerHolder 16864]
  [omenPayload
    (omenCase false pfDealHarmfulSpell "magic" owner other true
      "failed"),
    omenPayload
      (omenCase false pfDealMeleeSwing "magic" owner other true
        "failed"),
    omenPayload
      (omenCase false pfDealMeleeSwing "none" owner other true
        "ok"),
    omenPayload
      (omenCase false pfDealMeleeSwing "none" owner other false
        "rollFailed"),
    omenPayload
      (omenCase true pfTakeMeleeSwing "none" vicOwner barePlayer
        true "ok"),
    omenPayload
      (omenCase true pfTakeMeleeSwing "none" vicOwner barePlayer
        false "rollFailed")]

/-- Modded-case constructor: the modded chance over the scanned
CHANCE_OF_SUCCESS sums, verdict from the fire side. -/
def pmodCase (auraProc : Nat) (owner other : UnitFx)
    (sources : List SourceFx) (fireSide : Bool)
    (auraEx3 : Nat) : ProcCase :=
  let speed := unitBaseAttackTimeMs owner.baseTime.bits
    owner.offTime.bits owner.rangedTime.bits 0 owner.pct.bits
  let base :=
    procChanceOf auraProc
      (some (mkSpeFx pfDealMeleeSwing c0_0 c0_0)) false speed
  let sums :=
    scanModSums sources owner.holders 0 0x1 spellmodChanceOfSuccess
      (base == 0) none
  let modded :=
    moddedValue (modSubjectOfPlayer owner.player)
      (auraEx3 &&& 0x2000_0000 != 0) sums base
  ⟨"proc_modded", 10001, auraProc, pfDealMeleeSwing,
    ex2CooldownBit, 0, 0x1, auraEx3, "none", false,
    pfDealMeleeSwing, 0,
    some (mkSpeFx pfDealMeleeSwing c0_0 c0_0), owner, other,
    sources, modded, fireSide,
    if fireSide then "ok" else "rollFailed"⟩

def pmodPayload (c : ProcCase) :
    (String × String × String × String) :=
  let speed := procSpeedOf c.owner c.attType
  let raw :=
    unitBaseAttackTimeMs c.owner.baseTime.bits
      c.owner.offTime.bits c.owner.rangedTime.bits c.attType
      c.owner.pct.bits
  let base := procChanceOf c.auraProc c.spe false raw
  let sums :=
    scanModSums c.sources c.owner.holders 0 0x1
      spellmodChanceOfSuccess (base == 0) none
  procPayload c c.chance speed "na"
    (jObj [("sums", jModSums sums)])

/-- `proc_modded`: flat and pct CHANCE_OF_SUCCESS mods move the
threshold (pinned both sides), the creature-owner skip
(EXC-COE-8 closed; the arm stays a pin), and the ex3
skip. -/
def pmodPayloads : List (String × String × String × String) :=
  let other := mkUnitFx false
  let modH (flat pct : Int) : List HolderFx :=
    [triggerHolder 10001,
      mkHolder 101
        ([mkAuraFx aAddFlat (spellmodChanceOfSuccess : Int) flat
            0,
          mkAuraFx aAddPct (spellmodChanceOfSuccess : Int) pct
            0].filter fun e => e.amount != 0)]
  [pmodPayload
    (pmodCase 10
      (withHolders (mkUnitFx true) (modH 20 0)) other
      [srcFull 101] true 0),
    pmodPayload
      (pmodCase 10
        (withHolders (mkUnitFx true) (modH 20 0)) other
        [srcFull 101] false 0),
    pmodPayload
      (pmodCase 10
        (withHolders (mkUnitFx true) (modH 0 100)) other
        [srcFull 101] true 0),
    pmodPayload
      (pmodCase 10
        (withHolders (mkUnitFx true) (modH 0 100)) other
        [srcFull 101] false 0),
    pmodPayload
      (pmodCase 10
        (withHolders (fxCreatureCaster 0 7) (modH 20 0)) other
        [srcFull 101] true 0),
    pmodPayload
      (pmodCase 10
        (withHolders (fxCreatureCaster 0 7) (modH 20 0)) other
        [srcFull 101] false 0),
    pmodPayload
      (pmodCase 10
        (withHolders (mkUnitFx true) (modH 20 0)) other
        [srcFull 101] true 0x2000_0000),
    pmodPayload
      (pmodCase 10
        (withHolders (mkUnitFx true) (modH 20 0)) other
        [srcFull 101] false 0x2000_0000)]

/-! ## Assembly -/

/-- `proc_ladder` hasted vectors (EXC-COE-5 closed):
main-hand and off-hand dealer PPM at 1.5x, both fire
sides. Quotients are exact (3000.0/1.5 is 2000,
1500.0/1.5 is 1000), so the exact-`Rat` division
agrees bit-for-bit with the `f32` read — the
rounding knife-edge 2400.0/1.2 stays a Rust-side pin
only. Appended after `pmodPayloads` so existing ids
never shift. -/
def ladderPctPayloads :
    List (String × String × String × String) :=
  let owner := procOwner 10001
  let other := mkUnitFx false
  [ladderPayload
    (ladderCase 50
      (some (mkSpeFx pfDealMeleeSwing c2_0 c0_0)) false
      pfDealMeleeSwing 0 "none"
      ({ owner with baseTime := t3000, pct := c1_5 }) other []
      true),
    ladderPayload
      (ladderCase 50
        (some (mkSpeFx pfDealMeleeSwing c2_0 c0_0)) false
        pfDealMeleeSwing 0 "none"
        ({ owner with baseTime := t3000, pct := c1_5 }) other []
        false),
    ladderPayload
      (ladderCase 50
        (some (mkSpeFx pfDealMeleeSwing c2_0 c0_0)) false
        pfDealMeleeSwing 1 "none"
        ({ owner with offTime := t1500, pct := c1_5 }) other []
        true),
    ladderPayload
      (ladderCase 50
        (some (mkSpeFx pfDealMeleeSwing c2_0 c0_0)) false
        pfDealMeleeSwing 1 "none"
        ({ owner with offTime := t1500, pct := c1_5 }) other []
        false)]

/-! ## Map-side vectors: `apply_spell_mod` subject kinds -/

/-- One direct spell-mod subject case (EXC-COE-8 close):
the subject kind, whether its owner is on the map, and
the OWNER's holders (subjects never carry scanned
holders on this path). -/
structure ModSubjectCase where
  spell : SpellFx
  op : Nat
  base : F32Input
  subject : ModSubject
  ownerPresent : Bool
  ownerHolders : List HolderFx
  sources : List SourceFx
  dropCharge : Bool
  applied : Option (List (Nat × Nat))

def jModSubjectKind : ModSubject → String
  | .player => jStr "player"
  | .pet => jStr "pet"
  | .totem => jStr "totem"
  | .creature => jStr "creature"
  | .summon => jStr "summon"

def jModSubjectCase (c : ModSubjectCase) : String :=
  jObj [("spell", jSpellFx c.spell), ("op", toString c.op),
    ("base", jFloat c.base),
    ("subject", jModSubjectKind c.subject),
    ("owner_present", jBool c.ownerPresent),
    ("owner_auras", jArr (c.ownerHolders.map jHolderFx)),
    ("sources", jArr (c.sources.map jSourceFx)),
    ("drop", jBool c.dropCharge),
    ("applied",
      jMaybe (c.applied.map fun l =>
        jArr (l.map fun (id, i) =>
          jObj [("spell", toString id),
            ("eff", toString i)])))]

def modSubjectPayload (c : ModSubjectCase) :
    (String × String × String × String) :=
  let s := c.spell.spell
  let baseZero := f32ToRat c.base.bits == 0
  let sums :=
    scanModSums c.sources c.ownerHolders s.spellFamilyName
      s.spellFamilyFlags c.op baseZero c.applied
  -- Pets and totems resolve only to a present owner (Rust
  -- `spell_mod_owner`); an absent owner reads as a plain
  -- creature, and summons never resolve.
  let resolves : Bool :=
    match c.subject with
    | .player => true
    | .pet | .totem => c.ownerPresent
    | .creature | .summon => false
  let effSubject : ModSubject :=
    if resolves then c.subject else .creature
  let drops :=
    if resolves then
      scanDrops c.sources c.ownerHolders s.spellFamilyName
        s.spellFamilyFlags c.op baseZero c.applied
    else []
  ("map", "apply_spell_mod_subject", jModSubjectCase c,
    jObj [("out",
        jRat (moddedValue effSubject
          (ignoresCasterModifiers s) sums
          (f32ToRat c.base.bits))),
      ("echo",
        jObj [("sums", jModSums sums),
          ("resolves", jBool resolves),
          ("drops",
            jArr (drops.map fun (id, i) =>
              jObj [("spell", toString id),
                ("eff", toString i)]))])])

/-- `apply_spell_mod_subject`: pet flat/pct/drop arms, the
pet ex3 gate-order arm, the totem flat arm, the
never-redirecting summon arm, and the absent-owner
fallback arm. Appended after `ladderPctPayloads` so
existing ids never shift. -/
def modSubjectPayloads :
    List (String × String × String × String) :=
  let base : ModSubjectCase :=
    ⟨fxFlagged, spellmodDamage, c100_0, .pet, true, [],
      [srcFull 101], false, none⟩
  let ex3spell :=
    mkSpellFx 1 2 0 0 0x2000_0000 0 1 60 0 0 0 0x1 dmgClassMagic 0 7 9
      row3000 dur0
      (mkEffFx effectSchoolDamage cneg1_0 25 0 0 0 c1_0, effZero,
        effZero)
  let hFlat : List HolderFx :=
    [mkHolder 101 [mkAuraFx aAddFlat 0 10 0]]
  let hPct : List HolderFx :=
    [mkHolder 101 [mkAuraFx aAddPct 0 50 0]]
  let hDrop : List HolderFx :=
    [mkHolder 101 [mkAuraFx aAddFlat 0 10 1]]
  [modSubjectPayload { base with ownerHolders := hFlat },
    modSubjectPayload { base with ownerHolders := hPct },
    modSubjectPayload
      { base with ownerHolders := hDrop, dropCharge := true, applied := some [] },
    modSubjectPayload { base with ownerHolders := hFlat, spell := ex3spell },
    modSubjectPayload { base with subject := .totem, ownerHolders := hFlat },
    modSubjectPayload { base with subject := .summon, ownerHolders := hFlat },
    modSubjectPayload
      { base with ownerHolders := hFlat, ownerPresent := false }]

def mapPayloads : List (String × String × String × String) :=
  donePayloads ++ takenPayloads ++ meleePayloads
    ++ healDonePayloads ++ healTakenPayloads ++ modPayloads
    ++ routePayloads ++ ladderPayloads ++ wrathPayloads
    ++ omenPayloads ++ pmodPayloads ++ ladderPctPayloads
    ++ modSubjectPayloads

def allPayloads : List (String × String × String × String) :=
  spellsPayloads ++ mapPayloads

/-- Number the payloads (the honor envelope shape). -/
def withCoeffIds :
    List (String × String × String × String) → Nat → List String
  | [], _ => []
  | (side, fn, input, lean) :: rest, n =>
    jObj [("id", toString n), ("side", jStr side),
      ("fn", jStr fn), ("in", input), ("lean", lean)]
      :: withCoeffIds rest (n + 1)

def coeffGoldenLines : List String := withCoeffIds allPayloads 0

end AzerothSpec.CoeffGen
