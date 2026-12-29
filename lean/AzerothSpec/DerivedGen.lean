/-
Golden-vector generator over the derived-stats mitigation model
(JEF-333, slice JEF-446).

`lake exe oracle derived` prints one JSON object per line (JSONL) to
stdout. Each line pins one mitigation-formula input to the model's
output:

  {"id":0,"side":"spells","fn":"armor_reduced","in":{"dmg":{...},"armor":5000,"pen":0,"level":60},"lean":{"num":"...","den":"..."}}

Schema notes (the Rust DRTs parse exactly this shape; keep them in
sync):

* `"side"` routes the vector: `"spells"` lines are diffed by
  `vmangos-rs/crates/mangos-spells/tests/derived_lean_oracle.rs`
  (integration test over the public entry fn), `"map"` lines by
  `vmangos-rs/crates/mangos-map/src/derived_oracle_tests.rs`
  (in-crate test over the private outcome fn). Each test skips the
  other side's lines and asserts its own count and the total (the
  honor `side` precedent).
* Spells-side `"fn"`: `armor_reduced`.
* Map-side `"fn"`: `resist_chance`, `resist_outcome`,
  `resist_expectation`, `average_mitigated`.
* Every `"lean"` output is a bare exact rational
  `{"num": "I", "den": "D"}` with DECIMAL STRINGS.
* Every `f32` INPUT is an object `{"bits": N, "num": "I", "den":
  "D", "label": "..."}` (the `Gen.jFloat` shape): `bits` is the
  IEEE-754 binary32 pattern, `num`/`den` the exact value of those
  bits (cross-checked by the test), `label` the canonical decimal
  (re-parsed by the test, so a wrong constant fails loudly).
  Integer-valued floats travel as bits too (uniform shape); the
  test asserts their exactness from the bits.
* Integer inputs are raw JSON ints (signed where the model takes
  `Int`), levels/rolls/ids raw non-negative ints, flags booleans.
* No other JSON shapes appear: objects, strings, integers, and
  booleans only. Strings need no escaping.

What each family pins (see also `agent-docs/spec-mapping.md` P-DRV-22..27
DRT cells):

* `armor_reduced`: `Mitigation.armorReducedDamage` vs the public
  `mangos_spells::armor_reduced_damage` (`entry.rs:734-746`),
  relative tolerance `2e-6` (the XP precedent bound; the chain
  holds ~8 `f32` ops). Armor and pen inputs are `f32`-exact
  integers (the test asserts the `i32 as f32` round-trip);
  damage inputs are exact-valued bits or honest inexact bits.
* `resist_chance`: `Mitigation.rustResistChance` (CBT-8 BY
  REFERENCE plus the DRV extraction wiring: clamped read,
  penetration `0`, raw victim skill-max, raw innate level diff)
  vs a test-side `f64` mirror within `1e-12` (the coeff
  validated-mirror precedent). The mirror failing means the
  mirror or the model mistranscribed; formula-vs-Rust stays with
  the combat-seam CBT-8 DRT (`resist_damage`, live map), never
  re-pinned here. Level gaps sweep victim below/equal/above
  caster with innate on/off and player/creature victims.
* `resist_outcome`: `Combat.partialResistOutcome` (CBT-9 BY
  REFERENCE) with an EXPLICIT roll vs the real private
  `resist_multiplier_outcome` (`spells.rs:587-621`) driven by a
  roll-forcing RNG, three-way against a test-side exact
  (`i128`) bucket recomputation. All three must agree exactly;
  any mismatch is a knife-edge (RESIST-KNIFE) or a bug.
* `resist_expectation`: `Mitigation.expectedResistFraction`
  (E-operator, new Lean math, no Rust counterpart) vs the exact
  `i128` roll-sum (must match exactly) and vs the real outcome
  fn folded over rolls `0..99` (one `/100` rounding, `2e-6`
  gate). Every folded roll is knife-screened like `resist_outcome`.
* `average_mitigated`: `Mitigation.averageMitigatedDamage` vs
  the exact product (must match exactly) and vs
  `damage * (1 - folded_E)` through the real fns (`2e-6` gate).

Excluded by predicate (RESIST-KNIFE, the ROUND1-KNIFE precedent):
`(chance, roll)` pairs where Rust's `f32` table interpolation (or
the DoT `* 0.1` rounding the model idealizes as exact `/10`)
lands on the other side of a bucket boundary than the exact
value. The test detects these per vector (exact-bucket vs real
bucket) and FAILS them, so they can never silently widen; the
generator avoids them by construction (mid-bucket rolls from the
model's own outcome runs, never boundary-hugging rolls). Vectors
that pass are provably robust: exact, model, and Rust buckets
coincide. Screened fold chances (verified with the test, not just
emulation): `0.1`-direct folds (Rust's `0.1 * 100` rounds to
`10.0`, taking row 4 with `coeff = 1` where exact takes row 5 —
roll 1 lands `0.5` vs exact `3/4`) and `0.33`-direct folds (same
disease at roll 9); the sweeps below use `0.125`/`0.375`-direct
instead, whose exact pcts (`12.5`/`37.5`) keep every boundary far
from integer rolls on both sides.

Branch intent: the enumerations below hit every feasible branch
of the diffed surface — armor floor/cap-crossings at levels
1/30/60 (`armorForCap`, exact-±1), the pen neg/zero/pos arms
with the effective-zero and effective-negative floor joints,
and the min-1 rule both ways;
the CBT-8 arms reachable under DRV extraction (vuln slope/floor,
caster `max 1`, innate on/off/player, skill-floor bind/loose,
positive clamp zero/mid/hi, the dead pen-zeroing arm excluded);
the CBT-9 row/index/bucket/fold arms with direct, DoT, and
DoT-exempt (all four ids) spells; E at zero/cap/vuln/DoT; and
averages incl. amplification. The Rust tests own the audited
branch inventories with source line pins.

Stateful/out-of-vector scope (honest NOT-diffed, named in
`agent-docs/spec-mapping.md`, never smoothed): the melee armor site
(`ai.rs:2832-2866`, live Map + range roll + dither), the spell
armor site (inline at `damage.rs:1191`, live Map), the
reconstitution divisor/amounts and Execute gate (live map + rng,
`procs.rs`), the partial-resist gate (inline at
`damage.rs:1220-1241`, live Map), the `resistedProduct`
single-expression inline, the P-DRV-27 cap-inventory data
(`armorForCap`/`resistForCap`/`skillFloor`, no Rust fn —
characterized by theorems), and all of P-DRV-1..21 (production
surfaces over live Unit/Player/Map state; JEF-446 scopes vectors
to mitigation P-DRV-22..27).
-/

import AzerothSpec.Mitigation
import AzerothSpec.Combat
import AzerothSpec.Gen

namespace AzerothSpec.DerivedGen

open AzerothSpec.Mitigation
open AzerothSpec.Combat
open AzerothSpec.Gen

/-! ## f32 inputs (honest bits; labels re-parsed by the tests) -/

/-- Resist-chance inputs across `[-1, 1]`: exact dyadics plus
interior inexact values. Bits from `f32::to_bits`, labels are the
Rust `Debug` shortest that re-parse to the same bits. -/
def c0_0 : F32Input := ⟨0, "0.0"⟩
def c0_1 : F32Input := ⟨1036831949, "0.1"⟩
def c0_125 : F32Input := ⟨1040187392, "0.125"⟩
def c0_15 : F32Input := ⟨1041865114, "0.15"⟩
def c0_25 : F32Input := ⟨1048576000, "0.25"⟩
def c0_33 : F32Input := ⟨1051260355, "0.33"⟩
def c0_375 : F32Input := ⟨1052770304, "0.375"⟩
def c0_5 : F32Input := ⟨1056964608, "0.5"⟩
def c0_6 : F32Input := ⟨1058642330, "0.6"⟩
def c0_625 : F32Input := ⟨1059061760, "0.625"⟩
def c0_7 : F32Input := ⟨1060320051, "0.7"⟩
def c0_74 : F32Input := ⟨1060991140, "0.74"⟩
def c0_75 : F32Input := ⟨1061158912, "0.75"⟩
def c0_76 : F32Input := ⟨1061326684, "0.76"⟩
def c1_0 : F32Input := ⟨1065353216, "1.0"⟩
def cneg0_0 : F32Input := ⟨2147483648, "-0.0"⟩
def cneg0_1 : F32Input := ⟨3184315597, "-0.1"⟩
def cneg0_25 : F32Input := ⟨3196059648, "-0.25"⟩
def cneg0_33 : F32Input := ⟨3198744003, "-0.33"⟩
def cneg0_5 : F32Input := ⟨3204448256, "-0.5"⟩
def cneg0_7 : F32Input := ⟨3207803699, "-0.7"⟩
def cneg0_75 : F32Input := ⟨3208642560, "-0.75"⟩
def cneg1_0 : F32Input := ⟨3212836864, "-1.0"⟩

/-- Damage inputs (exact-valued bits unless noted; `d123_45` is
the honest-inexact one). -/
def d100 : F32Input := ⟨1120403456, "100.0"⟩
def d1000 : F32Input := ⟨1148846080, "1000.0"⟩
def d100000 : F32Input := ⟨1203982336, "100000.0"⟩
def d500 : F32Input := ⟨1140457472, "500.0"⟩
def dneg5 : F32Input := ⟨3231711232, "-5.0"⟩
def d123_45 : F32Input := ⟨1123477094, "123.45"⟩

/-! ## Spells-side vectors -/

/-- One `armor_reduced` case: damage bits, armor,
penetration, attacker level. -/
structure ArmorCase where
  dmg : F32Input
  armor : Int
  pen : Int
  level : Nat

def armorPayload (c : ArmorCase) : (String × String × String × String) :=
  let out :=
    armorReducedDamage (f32ToRat c.dmg.bits) c.armor c.pen
      c.level
  ("spells", "armor_reduced",
    jObj [("dmg", jFloat c.dmg), ("armor", toString c.armor),
      ("pen", toString c.pen), ("level", toString c.level)],
    jRat out)

/-- Damage sweep off the `(5000, 60)` base: zero, the min-1
boundary pair, small/large magnitudes, negative, exact
fractions, and honest-inexact decimals. All at pen `0`
(zero-pen identity: pre-fix outputs preserved). -/
def armorDamages : List ArmorCase :=
  [f0_0, f1_0, f2_0, d100, d1000, d100000, dneg5, f0_5, f0_1,
    f2_5, d123_45].map fun d => ⟨d, 5000, 0, 60⟩

/-- Armor sweep off the `(100.0, 60)` base: the floor (negative
armor zeroes), small values, and the level-60 cap `16500`
exact ± 1 plus a way-above-cap value. All at pen `0`. -/
def armorArmors : List ArmorCase :=
  ([-100, -1, 0, 1, 100, 1000, 10000, 16499, 16500, 16501,
    30000] : List Int).map fun a => ⟨d100, a, 0, 60⟩

/-- Attacker-level sweep off the `(100.0, 5000)` base: level 0
(no `max 1` in this formula — the `+40` carries it), low /
mid / 60-boundary / above-60 / `u8`-edge levels. All at
pen `0`. -/
def armorLevels : List ArmorCase :=
  [0, 1, 5, 10, 30, 59, 61, 70, 80, 255].map fun l =>
    ⟨d100, 5000, 0, l⟩

/-- Cap crossings: `armorForCap L ∓ 1, =` at levels 1, 30, 60
(`1455`, `8850`, `16500`). All at pen `0`. -/
def armorCaps : List ArmorCase :=
  [1, 30, 60].flatMap fun l =>
    let cap : Int := (armorForCap l : Int)
    [cap - 1, cap, cap + 1].map fun a => ⟨d100, a, 0, l⟩

/-- Joints: min-1 take/keep boundaries, cap at a low level, and
cap armor from one level applied at another. All at pen
`0`. -/
def armorJoints : List ArmorCase :=
  [⟨f1_0, 0, 0, 60⟩, ⟨f2_0, 30000, 0, 60⟩,
    ⟨d100000, 30000, 0, 1⟩, ⟨d100, 16500, 0, 59⟩]

/-- Penetration sweep (EXC-DRV-1 fix, all at level 60):
the probe shape (`5000 - 2000`), the exact-zero joint,
the over-penetration floor, a positive pen (effective
armor grows), the floor from zero armor, and the
cap-wipe pin (`16500 - 16500`, the `excDrv1_pin`
shape). -/
def armorPens : List ArmorCase :=
  [⟨d100, 5000, -2000, 60⟩, ⟨d100, 5000, -5000, 60⟩,
    ⟨d100, 5000, -6000, 60⟩, ⟨d100, 5000, 1000, 60⟩,
    ⟨d100, 0, -100, 60⟩, ⟨d100, 16500, -16500, 60⟩]

def armorPayloads : List (String × String × String × String) :=
  (armorDamages ++ armorArmors ++ armorLevels ++ armorCaps
    ++ armorJoints ++ armorPens).map armorPayload

/-! ## Map-side vectors: resist chance -/

/-- One `resist_chance` case: the DRV extraction provenance. The
innate level diff is derived (`victim - caster`) and emitted so
the test can consistency-check it. -/
structure ChanceCase where
  field : Int
  aura22 : Int
  victimLvl : Nat
  casterLvl : Nat
  innate : Bool
  victimPlayer : Bool

def chancePayload (c : ChanceCase) : (String × String × String × String) :=
  let diff : Int := (c.victimLvl : Int) - (c.casterLvl : Int)
  -- The derived seam is school-less: every `resist_chance`
  -- vector evaluates the read at fire, the representative
  -- non-holy school (no holy vectors here; holy reads `0`
  -- by the gate, pinned in the combat seam instead).
  let out :=
    rustResistChance 2 c.field c.aura22 c.victimLvl c.casterLvl
      c.innate c.victimPlayer diff
  ("map", "resist_chance",
    jObj [("field", toString c.field), ("aura22", toString c.aura22),
      ("victim_lvl", toString c.victimLvl),
      ("caster_lvl", toString c.casterLvl), ("innate", jBool c.innate),
      ("victim_player", jBool c.victimPlayer),
      ("level_diff", toString diff)],
    jRat out)

/-- Resistance sweep off the `(60, 60, innate, creature)` base:
deep/mid/shallow vulnerability, zero, small positives, and the
level-60 `resistForCap` `300` exact ± 1 plus a way-above-cap
value. -/
def chanceResists : List ChanceCase :=
  ([-1000, -300, -51, -50, -1, 0, 1, 50, 100, 150, 299, 300,
    301, 500] : List Int).map fun r =>
    ⟨r, 0, 60, 60, true, false⟩

/-- Level-gap sweep off the `(field 100, innate, creature)`
base: victim below / equal / above caster, the caster-`max 1`
arm (`caster = 0`), and victim-0 corners. -/
def chanceGaps : List ChanceCase :=
  [(10, 60), (30, 60), (59, 60), (1, 1), (60, 60), (61, 60),
    (70, 60), (60, 10), (60, 1), (60, 0), (0, 60),
    (0, 0)].map fun (v, c) => ⟨100, 0, v, c, true, false⟩

/-- Innate/player matrix off `(field 100, 63, 60)`: the innate
term applies only to creature victims with the flag set. -/
def chanceInnate : List ChanceCase :=
  [(true, false), (false, false), (true, true),
    (false, true)].map fun (i, p) => ⟨100, 0, 63, 60, i, p⟩

/-- Aura-22 split sweep off `(60, 60, innate, creature)`:
field-only, aura-only, mixed, offsetting, and negative-sum
shapes. The `(0, -100)` curse-style negative now zeroes at
the patch-1.9 floor (EXC-DRV-3 closed by JEF-448); only
the `(-50, -50)` innate-vulnerability shape still reaches
the vuln arm. -/
def chanceSplits : List ChanceCase :=
  [(100, 0), (0, 100), (60, 40), (150, -50), (-50, -50),
    (0, -100)].map fun (f, a) => ⟨f, a, 60, 60, true, false⟩

/-- Skill-floor sweep on the vuln arm (`field -50`, no innate,
creature, caster 60): victim-varying at a fixed caster divisor
(`300`), kept as the divisor-constant regression shape; the
discriminating caster-varying sweep is `chanceCasterSkill`
(EXC-DRV-4 closed by JEF-449). -/
def chanceSkill : List ChanceCase :=
  [⟨-50, 0, 10, 60, false, false⟩, ⟨-50, 0, 19, 60, false, false⟩,
    ⟨-50, 0, 20, 60, false, false⟩, ⟨-100, 0, 1, 60, false, false⟩]

/-- EXC-DRV-3 fix pin (CLOSED by JEF-448): the amplify-pin
shape — a -35 curse sum on a 10 field reads 0 through the
patch-1.9 floor, so the chance is 0 instead of the old -1/4
(mirrors `excDrv3_amplify_pin`: victim 20 / caster 60, no
innate, creature). -/
def chanceAmplifyPin : List ChanceCase :=
  [⟨10, -35, 20, 60, false, false⟩]

/-- EXC-DRV-4 fix pins (CLOSED by JEF-449): caster-varying
skill-floor sweep on the vuln arm (`field -50`, no innate,
creature, victim 60) mirroring `chanceSkill` — `caster * 5`
below/at the `100` floor, plus a deep-vuln floor-bind. The
old sweep fixed caster 60, so it could not catch the
victim-vs-caster divisor swap; this one does (mirrors
`excDrv4_caster_divisor_pins`). -/
def chanceCasterSkill : List ChanceCase :=
  [⟨-50, 0, 60, 10, false, false⟩, ⟨-50, 0, 60, 19, false, false⟩,
    ⟨-50, 0, 60, 20, false, false⟩, ⟨-100, 0, 60, 1, false, false⟩]

def chancePayloads : List (String × String × String × String) :=
  (chanceResists ++ chanceGaps ++ chanceInnate ++ chanceSplits
    ++ chanceSkill ++ chanceAmplifyPin
    ++ chanceCasterSkill).map chancePayload

/-! ## Map-side vectors: resist outcome -/

/-- One outcome configuration; rolls derive from the model's own
outcome runs (see `coveringRolls`). -/
structure OutcomeCfg where
  chance : F32Input
  isDot : Bool
  spellId : Nat

/-- Rolls covering each model outcome run over `0..99`: the
midpoint roll of every contiguous same-outcome run, plus `0`
and `99`. Mid-bucket by construction (RESIST-KNIFE avoidance);
every emitted roll still goes through the test's exact-bucket
three-way check, so a knife fails loudly instead of drifting. -/
def coveringRolls (chance : Rat) (isDot : Bool)
    (spellId : Nat) : List Nat :=
  let step (st : Rat × Nat × List Nat) (r : Nat) :
      Rat × Nat × List Nat :=
    let (cur, start, acc) := st
    let o := partialResistOutcome chance isDot spellId r
    if o == cur then (cur, start, acc)
    else (o, r, ((start + r - 1) / 2) :: acc)
  let init := partialResistOutcome chance isDot spellId 0
  let (_, start, acc) := (List.range 100).foldl step (init, 0, [])
  (0 :: 99 :: ((start + 99) / 2) :: acc).eraseDups

def outcomePayloadsFor (c : OutcomeCfg) :
    List (String × String × String × String) :=
  let q := f32ToRat c.chance.bits
  (coveringRolls q c.isDot c.spellId).map fun roll =>
    let out := partialResistOutcome q c.isDot c.spellId roll
    ("map", "resist_outcome",
      jObj [("chance", jFloat c.chance), ("is_dot", jBool c.isDot),
        ("spell_id", toString c.spellId),
        ("roll", toString roll)],
      jRat out)

/-- Direct-spell outcome sweep (spell id unused off-DoT): zero,
interior values, exact row hits, cap/above-cap, and the
vulnerability mirror. -/
def outcomeDirect : List OutcomeCfg :=
  [c0_0, c0_1, c0_25, c0_33, c0_5, c0_625, c0_7, c0_75,
    cneg0_33, cneg0_75].map fun c => ⟨c, false, 0⟩

/-- DoT outcome sweep (spell 133, non-exempt): the tenth rule
against the direct arm at the same chances. -/
def outcomeDot : List OutcomeCfg :=
  [c0_1, c0_5, c0_75].map fun c => ⟨c, true, 133⟩

/-- DoT-exempt ids: all four named spells at chance `0.5`
(full table, no tenth). -/
def outcomeExempt : List OutcomeCfg :=
  [23461, 24818, 25812, 28531].map fun s => ⟨c0_5, true, s⟩

/-- Extra direct chances: more exact rows, row-interior
inexact values, above-cap extrapolation, negative zero, and
the deeper vulnerability sweep. -/
def outcomeExtra : List OutcomeCfg :=
  [c0_125, c0_15, c0_375, c0_6, c0_74, c0_76, c1_0, cneg0_0,
    cneg0_1, cneg0_25, cneg0_5, cneg0_7, cneg1_0].map fun c =>
    ⟨c, false, 0⟩

/-- Spell-id irrelevance off-DoT: an exempt id on a direct
spell behaves like id 0 at the same chance. -/
def outcomeIdIrrelevant : List OutcomeCfg := [⟨c0_5, false, 23461⟩]

def outcomePayloads : List (String × String × String × String) :=
  (outcomeDirect ++ outcomeDot ++ outcomeExempt ++ outcomeExtra
    ++ outcomeIdIrrelevant).flatMap outcomePayloadsFor

/-! ## Map-side vectors: expectation and average -/

/-- One expectation case (no rolls: the operator averages all
100). -/
structure ExpectCase where
  chance : F32Input
  isDot : Bool
  spellId : Nat

def expectPayload (c : ExpectCase) :
    (String × String × String × String) :=
  let q := f32ToRat c.chance.bits
  ("map", "resist_expectation",
    jObj [("chance", jFloat c.chance), ("is_dot", jBool c.isDot),
      ("spell_id", toString c.spellId)],
    jRat (expectedResistFraction q c.isDot c.spellId))

/-- Expectation sweep: zero, interior, cap, and vulnerability,
each direct and DoT. Direct `0.1` is RESIST-KNIFE (see the file
header) and screened to `0.125`; the DoT `0.1` fold is robust
(the tenth moves every boundary off integer rolls). -/
def expectPayloads : List (String × String × String × String) :=
  let direct : List F32Input :=
    [c0_0, c0_125, c0_25, c0_5, c0_75, cneg0_5, cneg0_75]
  let dot : List F32Input :=
    [c0_0, c0_1, c0_25, c0_5, c0_75, cneg0_5, cneg0_75]
  (direct.map fun c => expectPayload ⟨c, false, 0⟩)
    ++ dot.map fun c => expectPayload ⟨c, true, 133⟩

/-- One average-mitigation case. -/
structure AverageCase where
  dmg : F32Input
  chance : F32Input
  isDot : Bool
  spellId : Nat

def averagePayload (c : AverageCase) :
    (String × String × String × String) :=
  ("map", "average_mitigated",
    jObj [("dmg", jFloat c.dmg), ("chance", jFloat c.chance),
      ("is_dot", jBool c.isDot),
      ("spell_id", toString c.spellId)],
    jRat (averageMitigatedDamage (f32ToRat c.dmg.bits)
      (f32ToRat c.chance.bits) c.isDot c.spellId))

/-- Average sweep: several magnitudes × partial/full/vuln
chances, one DoT, one zero-chance identity, one negative
damage. -/
def averagePayloads : List (String × String × String × String) :=
  [⟨d100, c0_25, false, 0⟩, ⟨d100, c0_75, false, 0⟩,
    ⟨d100, cneg0_5, false, 0⟩, ⟨d1000, c0_5, false, 0⟩,
    ⟨d1000, cneg0_75, false, 0⟩, ⟨d123_45, c0_375, false, 0⟩,
    ⟨d123_45, c0_75, true, 133⟩, ⟨d100, c0_5, true, 133⟩,
    ⟨d100, c0_0, false, 0⟩,
    ⟨dneg5, c0_5, false, 0⟩].map averagePayload

/-! ## Assembly -/

def allPayloads : List (String × String × String × String) :=
  armorPayloads ++ chancePayloads ++ outcomePayloads
    ++ expectPayloads ++ averagePayloads

def withIds : Nat → List (String × String × String × String) → List String
  | _, [] => []
  | n, (side, fn, inj, outj) :: rest =>
    jObj [("id", toString n), ("side", jStr side), ("fn", jStr fn),
      ("in", inj), ("lean", outj)] :: withIds (n + 1) rest

/-- The golden JSONL lines, IDs assigned sequentially from 0. -/
def derivedGoldenLines : List String := withIds 0 allPayloads

end AzerothSpec.DerivedGen
