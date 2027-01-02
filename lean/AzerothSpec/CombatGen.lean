/-
Golden-vector generator over the combat chance model (JEF-324, slice 4).

`lake exe oracle combat` prints one JSON object per line (JSONL) to stdout.
Each line pins one combat-formula input to the model's output:

  {"id":0,"fn":"area_target","in":{"target":7},"lean":{"area":true}}

Schema notes (the Rust DRT in
`vmangos-rs/crates/mangos-map/src/combat_oracle_tests.rs` parses exactly
this shape; keep the two in sync):

* `"fn"` is one of `weapon_fit`, `swing_hit`, `melee_miss`,
  `white_outcome`, `melee_spell_hit`, `melee_spell_outcome`,
  `magic_hit`, `dispatch`, `resist_damage`, `spell_crit_pct`,
  `damage_crit`, `heal_crit`, `pushback`, `spell_mod`, `area_target`,
  `mod_apply`, `standing`, `resist_read`, `facing_pin`.
* `Nat` outputs use `{"u32": N}`; signed `Int` outputs use `{"i32": I}`;
  `Rat` outputs use `{"num": "I", "den": "D"}` with DECIMAL STRINGS;
  enums use short strings (`"miss"`, `"none"`, ...); bytes use `{"u8": N}.
* `Rat` INPUTS (percents, chances, coin bounds) also use
  `{"num", "den"}` exact rationals, restricted to values exactly
  representable as `f32` (whole and half percents, small integers).
  The Rust side converts to `f32` and asserts the conversion is exact,
  so a non-representable input fails loudly instead of drifting.
* Spell fixtures travel by table id plus a full field echo
  (`spell_echo`); aura sources likewise (`source_echo`). The Rust test
  rebuilds its fixtures from its own mirrored tables and asserts the
  echo matches field-for-field before running (fixture drift fails
  loudly, the `CooldownGen` precedent).
* Private-Rust inputs (aura sums, spell-mod sums, binary/AoE verdicts,
  facing) travel as Lean-computed echoes inside `"lean"`; the Rust test
  cross-checks each against its own `total_aura_modifier` /
  composed-output observation before comparing verdicts.
* Rolls travel as exact `Nat`s (`roll`); `frand01` coins travel as
  exact intervals (`coin_lo`, `coin_hi`, always on one side of the
  threshold with >= 0.05pp margin) plus the Lean representative
  (`coin`, the midpoint). The Rust test seed-searches its own `WorldRng`
  until its draws satisfy the golden constraints, then compares
  verdicts. Verdict equality over same-side coins pins threshold logic
  exactly (thresholds are step functions).
* `"pins"` lists branch-inventory tags; the Rust test requires every
  inventoried pin to be hit at least once.

Float discipline: the combat model (`AzerothSpec.Combat`) idealizes
`f32` as exact `Rat`. The goldens keep that idealization HONEST by
construction, screened in `/tmp/cbt_screen*.py` (not checked in):

* Hundredths truncations (`(x * 100.0) as i32` vs `trunc100`) agree on
  whole/half percents and the baked `lowLevelScale100` values; every
  baked magic-hit candidate is also verified through a full `f32`
  pipeline emulation (knife-edges like `m5 = 55.000` with inexact
  resist are excluded, not papered over).
* `f32`-valued outputs (`melee_miss_chance`, `melee_spell_hit_chance`,
  `spell_crit_percent`, `spell_mod_apply`) compare with tolerance
  (`1e-5` absolute); their BRANCHES key on integers (skill/level
  comparisons, aura-sum signs) and are pinned exactly.
* The spell-block player arm (`(diff * 0.04 * 100.0) as i32` vs
  `4 * diff`, EXC-CBT-16) provably diverges at 30/121 diffs in
  `[-60, 60]` — but is UNREACHABLE in Rust (player victims always have
  block chance `0`, so `can_block` is false and the width is never
  computed). No allowlist vector can reach it; strict vectors use
  agreeing diffs only. Verified in `rustc`, not just emulation.
* Resist row selection needs margins: baked chances are either `f32`
  bit-exact (vulnerability dyadics, zeros, clamps) or at distance
  `>= 1e-3` from every breakpoint and threshold (e.g. `R = 100, 200`
  at caster level 60 are excluded knife-edges).

Excluded by predicate (Rust-unrepresentable inputs, the UNDERFLOW-1
precedent): level-0 casters (U7; `Rat` totality vs `f32` infinity).
Nonzero penetration left this list when EXC-CBT-6 closed: Rust sums
the attacker 123 school-mask holders live, and `resist_damage`
vectors carry them end to end (`rd-pen*`). `magic_hit` still fixes
penetration at `0` (that path has no pen input yet — a generator gap,
not a Rust one).
The C++ spell-crit oracle defs (`cppSpellCritChance`, `cppIsSpellCrit`,
`shatterBonus`) have no Rust counterpart by design (EXC-CBT-5/7) and
carry no vectors; theorems cover them. CBT-18 facing geometry is
extraction-side (no Lean def): `facing_pin` vectors assert Rust
behavior as labeled pins, and every melee vector fixture-asserts
`has_in_arc` before running.

Branch intent: the enumerations below hit every feasible branch of the
CBT-1..19 formulas (each match arm, each clamp outcome, each gate
polarity, level-difference kinks at `3` and skill kinks at `-10`,
`0`, `15`, low-level `10`, always-hit, sitting, behind, and every
bucket boundary of the white/melee/magic/resist rolls). The Rust test
owns the audited pin inventory with source line pins and the
all-pins-hit gate.
-/

import AzerothSpec.Combat
import AzerothSpec.Gen

namespace AzerothSpec.CombatGen

open AzerothSpec.Combat
open AzerothSpec.Gen

/-! ## JSON helpers (arrays + signed ints over `Gen`) -/

def jArr (xs : List String) : String :=
  "[" ++ joinWith "," xs ++ "]"

def jIntOut (n : Int) : String :=
  jObj [("i32", toString n)]

def jU8Out (n : Nat) : String :=
  jObj [("u8", toString n)]

def jPins (pins : List String) : String :=
  jArr (pins.map jStr)

/-- One spell effect as JSON (effect id, aura id, targets A/B). -/
def jEffect (e : SpellEffectLite) : String :=
  jObj [("effect", toString e.effect), ("aura", toString e.auraName),
    ("target_a", toString e.targetA), ("target_b", toString e.targetB)]

def jEffects (es : List SpellEffectLite) : String :=
  jArr (es.map jEffect)

/-- DmgClass as its `dmg_class` id (none = 0, magic = 1, melee = 2,
ranged = 3). -/
def jDmg (d : DmgClass) : String :=
  match d with
  | .none => "0"
  | .magic => "1"
  | .melee => "2"
  | .ranged => "3"

/-! ## Fixture tables (mirrored by the Rust test, echo-checked) -/

/-- Combat spell fixture: the fields the chance formulas consume.
`custom` carries `CUSTOM_FIXED_DAMAGE` (`0x10`) for the damage-path
identity vectors; `base0` is the `SCHOOL_DAMAGE`/`HEAL` base for
`school_damage`/`apply_effects` vectors (`0` = silent dispatch-only). -/
structure CombatSpell where
  id : Nat
  dmg : DmgClass
  school : Nat
  attr : Nat
  ex : Nat
  ex2 : Nat
  ex3 : Nat
  ex4 : Nat
  mechanic : Nat
  dispel : Nat
  family : Nat
  famflags : Nat
  custom : Nat
  base0 : Nat
  effects : List SpellEffectLite

def jSpellEcho (s : CombatSpell) : String :=
  jObj [("id", toString s.id), ("dmg", jDmg s.dmg),
    ("school", toString s.school), ("attr", toString s.attr),
    ("ex", toString s.ex), ("ex2", toString s.ex2),
    ("ex3", toString s.ex3), ("ex4", toString s.ex4),
    ("mechanic", toString s.mechanic), ("dispel", toString s.dispel),
    ("family", toString s.family), ("famflags", toString s.famflags),
    ("custom", toString s.custom), ("base0", toString s.base0),
    ("effects", jEffects s.effects)]

/-- Aura-source fixture: the weapon-fit fields of a mod/hit source. -/
structure FitSource where
  id : Nat
  eqClass : Int
  subMask : Nat
  invMask : Nat
  targets : Nat

def jSourceEcho (s : FitSource) : String :=
  jObj [("id", toString s.id), ("eq_class", toString s.eqClass),
    ("sub_mask", toString s.subMask), ("inv_mask", toString s.invMask),
    ("targets", toString s.targets)]

/-- One holder effect as the goldens install it: source spell id,
aura type, amount, misc value. -/
structure HolderSpec where
  src : Nat
  aura : Nat
  amount : Int
  misc : Int

def jHolder (h : HolderSpec) : String :=
  jObj [("src", toString h.src), ("aura", toString h.aura),
    ("amount", toString h.amount), ("misc", toString h.misc)]

def jHolders (hs : List HolderSpec) : String :=
  jArr (hs.map jHolder)

/-! ## `area_target` (CBT-7, pure) -/

def areaPayloads : List (String × String × String × List String) :=
  (((List.range 71).map fun t =>
    let isArea := isAreaEffectTarget t
    ("area_target", jObj [("target", toString t)],
      jObj [("area", jBool isArea)],
      if isArea then ["area-true-" ++ toString t] else ["area-false"]))
  ++ [("area_target", jObj [("target", "100")],
        jObj [("area", jBool (isAreaEffectTarget 100))], ["area-false"]),
      ("area_target", jObj [("target", "255")],
        jObj [("area", jBool (isAreaEffectTarget 255))], ["area-false"]),
      ("area_target", jObj [("target", "1000")],
        jObj [("area", jBool (isAreaEffectTarget 1000))], ["area-false"])])

/-! ## `standing` (CBT-17, pure) -/

def standingPayloads : List (String × String × String × List String) :=
  ([0, 1, 2, 3, 4, 5, 6, 7, 8, 255]).map fun s =>
    let up := isStandingUp s
    ("standing", jObj [("stand_state", toString s)],
      jObj [("up", jBool up)],
      if up then ["standing-up-" ++ toString s] else ["standing-down"])

/-! ## `mod_apply` (CBT-12 composition, pure) -/

/-- `(base=num/den, flat, pct)` cases: identity, flat-only,
percent-only, the `18` pin, negatives, zero-base. All `f32`-exact. -/
def modApplyCases : List (Rat × Int × Int) :=
  [(0, 0, 0), (10, 0, 0), (10, 5, 0), (10, 0, 20), (10, 5, 20),
    (100, 10, 0), (100, 0, 50), (100, 10, 50), (100, -5, -10),
    (0, 5, 20), (22, -3, 25), (96, 7, -50), (5, -20, 100)]

def modApplyPayloads : List (String × String × String × List String) :=
  modApplyCases.map fun (b, f, p) =>
    ("mod_apply",
      jObj [("base", jRat b), ("flat", toString f), ("pct", toString p)],
      jRat (spellModApply b f p),
      ["modapply",
        if f = 0 && p = 0 then "modapply-zero"
        else if p = 0 then "modapply-flat"
        else if f = 0 then "modapply-pct" else "modapply-composed"])

/-! ## `weapon_fit` (CBT-1 fit gate) -/

/-- One fit-gate case: source restrictions, tested slot, and the item
(if any) in that slot. `misc` values everywhere in this file are
non-negative (see `resist_read`); item fields likewise. -/
structure FitCase where
  casterPlayer : Bool
  eqClass : Int
  subMask : Nat
  invMask : Nat
  targets : Nat
  slot : Nat
  hasItem : Bool
  itemClass : Int
  itemSub : Nat
  itemInv : Nat
  -- Creature virtual-item fields (`StatSystem.cpp:949-968`): display
  -- plus class/subclass/inventory bytes. Ignored on player rows;
  -- on creature rows they select the predicate inputs (a zero
  -- display reads as absent, the C++ `!GetVirtualItemDisplayId`
  -- skip). Player rows keep all four zero.
  virtDisplay : Nat
  virtClass : Int
  virtSub : Nat
  virtInv : Nat
  pins : List String

def fitCases : List FitCase :=
  [⟨true, -1, 0, 0, 0, 15, false, 0, 0, 0, 0, 0, 0, 0, ["fit-unrestricted"]⟩,
    ⟨true, -1, 0, 5, 0, 15, false, 0, 0, 0, 0, 0, 0, 0,
      ["fit-inv-noitemtarget-pass"]⟩,
    ⟨true, -1, 0, 5, 0x10, 15, false, 0, 0, 0, 0, 0, 0, 0,
      ["fit-inv-needs-item"]⟩,
    ⟨true, 2, 0, 0, 0, 15, false, 0, 0, 0, 0, 0, 0, 0, ["fit-noitem"]⟩,
    ⟨true, 2, 1, 0, 0, 15, true, 2, 0, 13, 0, 0, 0, 0, ["fit-all-pass"]⟩,
    ⟨true, 2, 1, 0, 0, 15, true, 4, 0, 13, 0, 0, 0, 0,
      ["fit-class-mismatch"]⟩,
    ⟨true, 2, 1, 0, 0, 15, true, 2, 1, 13, 0, 0, 0, 0, ["fit-sub-miss"]⟩,
    ⟨true, -1, 8, 0, 0, 15, false, 0, 0, 0, 0, 0, 0, 0,
      ["fit-submask-restricts"]⟩,
    ⟨true, -1, 0, 32, 0x10, 15, true, 2, 0, 5, 0, 0, 0, 0,
      ["fit-inv-hit"]⟩,
    ⟨true, -1, 0, 32, 0x10, 15, true, 2, 0, 13, 0, 0, 0, 0,
      ["fit-inv-miss"]⟩,
    ⟨true, 2, 1, 32, 0x10, 16, true, 2, 0, 5, 0, 0, 0, 0,
      ["fit-all-pass", "fit-slot16"]⟩,
    ⟨true, 2, 2, 0, 0, 17, true, 2, 1, 13, 0, 0, 0, 0,
      ["fit-sub-hit", "fit-slot17"]⟩,
    ⟨false, 2, 0, 0, 0, 15, false, 0, 0, 0, 0, 0, 0, 0,
      ["fit-noitem", "fit-creature"]⟩,
    ⟨false, 2, 1, 0, 0, 15, false, 0, 0, 0, 4242, 2, 0, 13,
      ["fit-creature-virt-fit"]⟩,
    ⟨false, 2, 1, 0, 0, 15, false, 0, 0, 0, 0, 2, 0, 13,
      ["fit-creature-virt-nodisplay"]⟩,
    ⟨false, 2, 1, 0, 0, 15, false, 0, 0, 0, 4242, 2, 1, 13,
      ["fit-creature-virt-submiss"]⟩,
    ⟨false, 2, 1, 0, 0, 16, false, 0, 0, 0, 4242, 2, 0, 13,
      ["fit-creature-virt-offhand", "fit-slot16"]⟩]

def fitPayload (c : FitCase) : (String × String × String × List String) :=
  -- Creature casters test the virtual item for the attack slot
  -- (`StatSystem.cpp:949-968`); player rows test the equipped item.
  let (hasItem, itemClass, itemSub, itemInv) :=
    if c.casterPlayer then (c.hasItem, c.itemClass, c.itemSub, c.itemInv)
    else (c.virtDisplay != 0, c.virtClass, c.virtSub, c.virtInv)
  let fits := equippedWeaponFits c.eqClass c.subMask c.invMask c.targets
    hasItem itemClass itemSub itemInv
  ("weapon_fit",
    jObj [("caster_player", jBool c.casterPlayer),
      ("eq_class", toString c.eqClass),
      ("sub_mask", toString c.subMask), ("inv_mask", toString c.invMask),
      ("targets", toString c.targets), ("slot", toString c.slot),
      ("has_item", jBool c.hasItem),
      ("item_class", toString c.itemClass),
      ("item_sub", toString c.itemSub), ("item_inv", toString c.itemInv),
      ("virt_display", toString c.virtDisplay),
      ("virt_class", toString c.virtClass),
      ("virt_sub", toString c.virtSub), ("virt_inv", toString c.virtInv)],
    jObj [("fits", jBool fits)], c.pins)

def fitPayloads : List (String × String × String × List String) :=
  fitCases.map fitPayload

/-! ## `swing_hit` (CBT-1 weapon-hit sum) -/

/-- Shared aura-source rows (echoed per vector; the Rust test builds
from the echo). -/
def srcUnrestricted : FitSource := ⟨72001, -1, 0, 0, 0⟩
def srcAxe : FitSource := ⟨72002, 2, 1, 0, 0⟩
def srcSword : FitSource := ⟨72004, 2, 2, 0, 0⟩
def srcMaskedFree : FitSource := ⟨72005, -1, 8, 0, 0⟩

structure SwingCase where
  casterPlayer : Bool
  slot : Nat
  holders : List HolderSpec
  sources : List FitSource
  hasItem : Bool
  itemClass : Int
  itemSub : Nat
  itemInv : Nat
  -- Creature virtual-item fields: same convention as `FitCase`.
  virtDisplay : Nat
  virtClass : Int
  virtSub : Nat
  virtInv : Nat
  pins : List String

/-- The `HitAura` list one swing case feeds `weaponHitChance`: the
aura-54 holders with their source's fit verdict. A holder whose
source id is absent resolves to the unrestricted default (the
post-generation verifier rejects such vectors, so the default never
fires on checked-in goldens). Creature rows test the virtual item
(`StatSystem.cpp:949-968`); player rows test the equipped item. -/
def swingAuras (c : SwingCase) : List HitAura :=
  (c.holders.filter (·.aura = 54)).map fun h =>
    let src := (c.sources.find? (·.id = h.src)).getD srcUnrestricted
    let (hasItem, itemClass, itemSub, itemInv) :=
      if c.casterPlayer then (c.hasItem, c.itemClass, c.itemSub, c.itemInv)
      else (c.virtDisplay != 0, c.virtClass, c.virtSub, c.virtInv)
    let fits := equippedWeaponFits src.eqClass src.subMask src.invMask
      src.targets hasItem itemClass itemSub itemInv
    ⟨h.amount, src.eqClass, fits⟩

def jHitAura (a : HitAura) : String :=
  jObj [("amount", toString a.amount),
    ("eq_class", toString a.equippedClass),
    ("fits", jBool a.weaponFits)]

def swingPayload (c : SwingCase) : (String × String × String × List String) :=
  let auras := swingAuras c
  ("swing_hit",
    jObj [("caster_player", jBool c.casterPlayer),
      ("slot", toString c.slot),
      ("holders", jHolders c.holders),
      ("sources", jArr (c.sources.map jSourceEcho)),
      ("has_item", jBool c.hasItem),
      ("item_class", toString c.itemClass),
      ("item_sub", toString c.itemSub), ("item_inv", toString c.itemInv),
      ("virt_display", toString c.virtDisplay),
      ("virt_class", toString c.virtClass),
      ("virt_sub", toString c.virtSub), ("virt_inv", toString c.virtInv)],
    jObj [("auras", jArr (auras.map jHitAura)),
      ("bonus", toString (weaponHitChance auras))],
    c.pins)

def swingCases : List SwingCase :=
  [⟨true, 15, [], [srcUnrestricted], false, 0, 0, 0, 0, 0, 0, 0,
      ["swing-empty"]⟩,
    ⟨true, 15, [⟨72001, 54, 5, 0⟩], [srcUnrestricted], false, 0, 0, 0,
      0, 0, 0, 0, ["swing-unrestricted"]⟩,
    ⟨true, 15, [⟨72002, 54, 3, 0⟩], [srcAxe], true, 2, 0, 13,
      0, 0, 0, 0, ["swing-fits"]⟩,
    ⟨true, 15, [⟨72002, 54, 3, 0⟩], [srcAxe], false, 0, 0, 0,
      0, 0, 0, 0, ["swing-unfits"]⟩,
    ⟨true, 15, [⟨72005, 54, 4, 0⟩], [srcMaskedFree], false, 0, 0, 0,
      0, 0, 0, 0, ["swing-submask-unchecked"]⟩,
    ⟨true, 15, [⟨72001, 55, 10, 0⟩], [srcUnrestricted], false, 0, 0, 0,
      0, 0, 0, 0, ["swing-decoy"]⟩,
    ⟨true, 15,
      [⟨72001, 54, 5, 0⟩, ⟨72002, 54, 3, 0⟩, ⟨72004, 54, 7, 0⟩,
        ⟨72001, 55, 2, 0⟩],
      [srcUnrestricted, srcAxe, srcSword], true, 2, 0, 13,
      0, 0, 0, 0, ["swing-multi"]⟩,
    ⟨true, 16, [⟨72002, 54, 6, 0⟩], [srcAxe], true, 2, 0, 13,
      0, 0, 0, 0, ["swing-offhand-slot"]⟩,
    ⟨true, 15, [⟨72002, 54, 6, 0⟩], [srcAxe], false, 0, 0, 0,
      0, 0, 0, 0, ["swing-wrong-slot"]⟩,
    ⟨false, 15, [⟨72001, 54, 5, 0⟩], [srcUnrestricted], false, 0, 0, 0,
      0, 0, 0, 0, ["swing-creature-free"]⟩,
    ⟨false, 15, [⟨72002, 54, 5, 0⟩], [srcAxe], false, 0, 0, 0,
      0, 0, 0, 0, ["swing-creature-zero"]⟩,
    ⟨true, 15, [⟨72001, 54, -3, 0⟩], [srcUnrestricted], false, 0, 0, 0,
      0, 0, 0, 0, ["swing-negative"]⟩,
    ⟨false, 15, [⟨72002, 54, 5, 0⟩], [srcAxe], false, 0, 0, 0,
      4242, 2, 0, 13, ["swing-creature-virt"]⟩,
    ⟨false, 15, [⟨72002, 54, 5, 0⟩], [srcAxe], false, 0, 0, 0,
      0, 2, 0, 13, ["swing-creature-virt-nodisplay"]⟩]

def swingPayloads : List (String × String × String × List String) :=
  swingCases.map swingPayload

/-! ## `resist_read` (CBT-10) -/

structure ResistReadCase where
  school : Nat
  field : Int
  holders : List HolderSpec
  pins : List String

/-- Masked aura-22 sum over non-negative misc values (all goldens
keep `misc >= 0`; the post-generation verifier enforces it, since
negative-misc masking is two's-complement in Rust and has no exact
`Nat`-bitwise form here). -/
def maskedResistSum (school : Nat) (hs : List HolderSpec) : Int :=
  hs.foldl (fun acc h =>
    if h.aura = 22 && h.misc.toNat &&& (1 <<< school) ≠ 0 then
      acc + h.amount
    else acc) 0

/-- Attacker penetration sum: aura-123 holders whose misc
school mask covers `school` (Rust `total_aura_modifier`
with `MOD_TARGET_RESISTANCE`, `damage.rs`). -/
def maskedPenSum (school : Nat) (hs : List HolderSpec) : Int :=
  hs.foldl (fun acc h =>
    if h.aura = 123 && h.misc.toNat &&& (1 <<< school) ≠ 0 then
      acc + h.amount
    else acc) 0

def resistReadPayload (c : ResistReadCase)
    : (String × String × String × List String) :=
  let sum := maskedResistSum c.school c.holders
  ("resist_read",
    jObj [("school", toString c.school), ("field", toString c.field),
      ("holders", jHolders c.holders)],
    jObj [("aura_sum", toString sum),
      ("res", toString (unitResistance c.school c.field sum))],
    c.pins)

def resistReadCases : List ResistReadCase :=
  [⟨2, 100, [], ["res-field-only"]⟩,
    ⟨2, 50, [⟨72001, 22, 50, 4⟩], ["res-masked"]⟩,
    ⟨2, 50, [⟨72001, 22, 50, 8⟩], ["res-unmasked"]⟩,
    ⟨2, 0, [⟨72001, 22, 30, 4⟩, ⟨72001, 22, -10, 5⟩],
      ["res-multi", "res-negative"]⟩,
    ⟨0, 20, [⟨72001, 22, 5, 1⟩], ["res-armor"]⟩,
    ⟨2, 60, [⟨72001, 55, 99, 4⟩], ["res-decoy"]⟩,
    -- Holy force (JEF-517): a holy-mask aura sum reads `0`
    -- through the gate, even over a nonzero field; an
    -- off-mask holder sums `0` and reads `0` too.
    ⟨1, 0, [⟨72001, 22, 50, 2⟩], ["res-holy-masked"]⟩,
    ⟨1, 100, [⟨72001, 22, 50, 2⟩], ["res-holy-field"]⟩,
    ⟨1, 0, [⟨72001, 22, 50, 4⟩], ["res-holy-unmasked"]⟩]

def resistReadPayloads : List (String × String × String × List String) :=
  resistReadCases.map resistReadPayload

/-! ## `melee_miss` (CBT-2) -/

structure MissCase where
  attLvl : Nat
  vicLvl : Nat
  vicPlayer : Bool
  attPlayer : Bool
  dual : Bool
  offhand : Bool
  hitAmounts : List Int
  vic184 : List Int
  /-- Victim is a world boss (rank 3, never a pet): its defense runs
  through `levelForTarget` at attacker level +3 (JEF-503 victim-side;
  `World.cpp:725` diff `3`). -/
  vicBoss : Bool
  pins : List String
  /-- Attacker current weapon skill (JEF-519, EXC-CBT-19):
  `none` means maxima (`attLvl * 5`, the pre-skill collapse
  every old vector pins). -/
  attSkill : Option Nat := none
  /-- Victim current defense skill (JEF-502, EXC-CBT-1
  `GetDefenseSkillValue`): `none` means level maxima (the
  pre-defense collapse every old vector pins). Only read for
  player victims outside PvP (attacker player reads max) —
  a set value on a creature victim is an extraction breach.
  Creature maxima stay automatic (boss-aware). -/
  vicDef : Option Nat := none
  /-- Victim is a `NO_DEFENSE` creature
  (`CREATURE_STATIC_FLAG_NO_DEFENSE`, JEF-502): defense reads
  zero. Creature victims only — with a player victim this is
  an extraction breach. -/
  vicNoDefense : Bool := false

def missPayload (c : MissCase) : (String × String × String × List String) :=
  let attSkill : Int := c.attSkill.getD (c.attLvl * 5)
  let vicEff := levelForTarget c.vicBoss true c.vicLvl c.attLvl 3
  let vicMax := skillMaxForLevel vicEff
  let vicDef : Int := ((c.vicDef.getD (c.vicLvl * 5) : Nat) : Int)
  let vicDefense :=
    if c.vicNoDefense then 0
    else if c.vicPlayer && c.attPlayer then vicMax
    else if c.vicPlayer then vicDef
    else vicMax
  let skillDiff := skillDif attSkill vicDefense
  let weaponBonus := c.hitAmounts.foldl (· + ·) 0
  let v184 := c.vic184.foldl (· + ·) 0
  let miss := meleeMissChance c.vicPlayer skillDiff c.dual c.vicLvl
    weaponBonus v184
  ("melee_miss",
    jObj ([("att_lvl", toString c.attLvl),
      ("vic_lvl", toString c.vicLvl),
      ("vic_player", jBool c.vicPlayer),
      ("att_player", jBool c.attPlayer), ("dual", jBool c.dual),
      ("offhand", jBool c.offhand),
      ("vic_boss", jBool c.vicBoss),
      ("hit_holders",
        jHolders (c.hitAmounts.map (⟨72001, 54, ·, 0⟩))),
      ("sources", jArr [jSourceEcho srcUnrestricted]),
      ("vic184_holders",
        jHolders (c.vic184.map (⟨72001, 184, ·, 0⟩)))]
      ++ (c.attSkill.toList.map fun s => ("att_skill", toString s))
      ++ (c.vicDef.toList.map fun s => ("vic_def", toString s))
      ++ (if c.vicNoDefense then [("vic_no_defense", jBool true)] else [])),
    jObj [("miss", jRat miss), ("skill_diff", toString skillDiff),
      ("weapon_bonus", toString weaponBonus), ("vic184", toString v184)],
    c.pins)

def missCases : List MissCase :=
  [⟨60, 60, false, false, false, false, [], [], false, ["miss-even"], none, none, false⟩,
    ⟨60, 60, true, false, false, false, [], [], false, ["miss-player-arm"], none, none, false⟩,
    ⟨60, 55, false, false, false, false, [], [], false, ["miss-uphill"], none, none, false⟩,
    ⟨55, 60, false, false, false, false, [], [], false, ["miss-deep"], none, none, false⟩,
    ⟨58, 60, false, false, false, false, [], [], false,
      ["miss-deep-boundary-10"], none, none, false⟩,
    ⟨57, 60, false, false, false, false, [], [], false,
      ["miss-deep-boundary-15"], none, none, false⟩,
    ⟨60, 50, false, true, false, false, [], [], false, ["miss-shallow"], none, none, false⟩,
    ⟨50, 60, false, true, false, false, [], [], false, ["miss-deep-player-att"], none, none, false⟩,
    ⟨60, 60, false, true, true, true, [], [], false, ["miss-dual"], none, none, false⟩,
    ⟨60, 60, true, true, true, false, [], [], false, ["miss-dual-player-vic"], none, none, false⟩,
    ⟨60, 5, false, false, false, false, [], [], false, ["miss-lowlevel"], none, none, false⟩,
    ⟨60, 9, false, false, false, false, [], [], false, ["miss-lowlevel-9"], none, none, false⟩,
    ⟨60, 10, false, false, false, false, [], [], false, ["miss-adult-10"], none, none, false⟩,
    ⟨60, 5, true, false, false, false, [], [], false, ["miss-lowlevel-player"], none, none, false⟩,
    ⟨57, 60, false, false, false, false, [5], [], false, ["miss-first-point"], none, none, false⟩,
    ⟨57, 60, false, false, false, false, [-2], [], false,
      ["miss-first-point-neg"], none, none, false⟩,
    ⟨57, 60, false, false, false, false, [], [], false, ["miss-deep-nobonus"], none, none, false⟩,
    ⟨60, 60, false, false, false, false, [3], [2], false, ["miss-bonus-aura"], none, none, false⟩,
    ⟨60, 60, false, false, false, false, [3], [-4], false,
      ["miss-bonus-neg184"], none, none, false⟩,
    ⟨1, 60, false, false, false, false, [], [], false, ["miss-clamp-hi"], none, none, false⟩,
    ⟨60, 60, false, false, false, false, [70], [], false, ["miss-clamp-lo"], none, none, false⟩,
    ⟨1, 60, true, false, false, false, [], [], false, ["miss-player-deep"], none, none, false⟩,
    ⟨60, 1, false, false, false, false, [], [], false, ["miss-viclvl1"], none, none, false⟩,
    ⟨60, 60, false, false, false, false, [5], [], false,
      ["miss-creature-att-bonus"], none, none, false⟩,
    -- JEF-503: player 60 vs world-boss victim 60 — defense
    -- (60+3)*5=315, diff -15, deep-red 5+3=8.0.
    ⟨60, 60, false, true, false, false, [], [], true, ["miss-boss-victim"], none, none, false⟩,
    -- JEF-503: creature 60 vs world-boss victim 60 — same
    -- victim-side math through the creature defense arm.
    ⟨60, 60, false, false, false, false, [], [], true,
      ["miss-boss-victim-creature-att"], none, none, false⟩,
    -- JEF-519: player attacker with below-max unarmed skill
    -- (150 vs 300, deep-red diff -150): miss 35.0, not 5.0.
    ⟨60, 60, false, true, false, false, [], [], false,
      ["miss-lowskill-150"], some 150, none, false⟩,
    -- JEF-519: near-max boundary (290 vs 300, diff -10 is not
    -- deep-red): miss 5 + 10 * 0.1 = 6.0.
    ⟨60, 60, false, true, false, false, [], [], false,
      ["miss-lowskill-290"], some 290, none, false⟩,
    -- JEF-502: player victim with below-max defense (150 vs
    -- attacker 300, non-PvP): diff +150, miss 5 - 6 clamps 0.
    ⟨60, 60, true, false, false, false, [], [], false,
      ["miss-lowdef-150"], none, some 150, false⟩,
    -- JEF-502: PvP arm — attacker player reads max defense
    -- (300), so the planted 150 is ignored: miss stays 5.0.
    ⟨60, 60, true, true, false, false, [], [], false,
      ["miss-pvp-max"], none, some 150, false⟩,
    -- JEF-502: `NO_DEFENSE` creature victim defends at 0
    -- (diff +300): miss 5 - 30 clamps 0.
    ⟨60, 60, false, false, false, false, [], [], false,
      ["miss-nodefense"], none, none, true⟩]

def missPayloads : List (String × String × String × List String) :=
  missCases.map missPayload

/-! ## `white_outcome` (CBT-15 + unit chances) -/

structure WhiteCase where
  attPlayer : Bool
  attLvl : Nat
  /-- Attacker template `damage_school` id (0 NORMAL; the
  elemblock fixture plants 2 FIRE). -/
  attSchool : Nat
  /-- Attacker is a managed pet (`World.is_pet`; JEF-344, shared
  with the JEF-513 crushing gate). -/
  attPet : Bool
  vicPlayer : Bool
  vicLvl : Nat
  vicFlags : Nat
  vicCtype : Nat
  /-- Victim is a managed pet (JEF-344 glancing exclusion). -/
  vicPet : Bool
  /-- Victim is not standing up (JEF-504a sitting arm). -/
  vicSitting : Bool
  /-- Attacker stands behind the victim (JEF-504b behind arm;
  CBT-18 extraction verdict, shared shape with the melee-spell
  `behind` case field). -/
  vicBehind : Bool
  evading : Bool
  casting : Bool
  dual : Bool
  dodge : Rat
  parry : Rat
  block : Rat
  crit : Rat
  vicStr : Nat
  hitAmounts : List Int
  vic184 : List Int
  pins : List String
  /-- Victim is stunned: every avoidance reads 0 (JEF-510,
  CBT-10 `UNIT_STATE_STUNNED` arm; pending-stun unmodeled).
  Appended last (with the aura lists) as first-consumer
  extraction input shared with the JEF-513 crushing gate. -/
  vicStunned : Bool
  /-- Victim creature dodge-aura amounts (`MOD_DODGE_PERCENT`,
  aura 49; JEF-510). Players ignore them (field arm). -/
  vicDodgeAura : List Int
  /-- Victim creature parry-aura amounts (`MOD_PARRY_PERCENT`,
  aura 47; JEF-510). -/
  vicParryAura : List Int
  /-- Victim creature block-aura amounts (`MOD_BLOCK_PERCENT`,
  aura 51; JEF-510). -/
  vicBlockAura : List Int
  /-- Attacker always crushes: template `flags_extra`
  `ALWAYS_CRUSH` bit (`0x2000`; JEF-513 crushing gate). -/
  attAlwaysCrush : Bool
  /-- Attacker never crushes: template `static_flags2`
  `NO_CRUSHING_BLOWS` bit (`0x10`; JEF-513). -/
  attNoCrushing : Bool
  /-- Attacker current weapon skill (JEF-519, EXC-CBT-19):
  `none` means maxima (`attLvl * 5`, the pre-skill collapse
  every old vector pins). Main hand only — white off-hand
  swings never fire in the DRT. -/
  attSkill : Option Nat := none
  /-- Victim current defense skill (JEF-502,
  `GetDefenseSkillValue`): `none` means level maxima. Only
  read for player victims outside PvP — a set value on a
  creature victim is an extraction breach. -/
  vicDef : Option Nat := none
  /-- Victim is a `NO_DEFENSE` creature (JEF-502): defense
  reads zero. Creature victims only. -/
  vicNoDefense : Bool := false

/-- The `WhiteInputs` one case feeds `whiteOutcome`: miss through the
real `meleeMissChance`, avoidance/crit through the real `unitDodgeChance`
et al (so creature aura sums and casting/stun zeroes come from the
model, not the golden field echoes), capped diff collapsed per
EXC-CBT-1, school bit from the template id (`attSchool == 0`;
EXC-CBT-12), pet/totem gates from `attPet`/`vicPet`/`vicCtype`
(JEF-344), sitting from `vicSitting` (JEF-504a), rear arc from
`vicBehind` (JEF-504b, CBT-18 `!has_in_arc` verdict), stun from
`vicStunned` and creature aura sums from `vicDodgeAura`/
`vicParryAura`/`vicBlockAura` (JEF-510, EXC-CBT-10), crushing
flag bits from `attAlwaysCrush`/`attNoCrushing` (JEF-513). -/
def whiteInputs (c : WhiteCase) : WhiteInputs :=
  let attSkill : Int := c.attSkill.getD (c.attLvl * 5)
  let vicMax : Int := (c.vicLvl : Int) * 5
  let skillDiff := skillDif attSkill vicMax
  let vicDef : Int := ((c.vicDef.getD (c.vicLvl * 5) : Nat) : Int)
  let vicDefense :=
    if c.vicNoDefense then 0
    else if c.vicPlayer && c.attPlayer then vicMax
    else if c.vicPlayer then vicDef
    else vicMax
  let fullSkillDiff := skillDif attSkill vicDefense
  let crushDiff := skillDif attSkill (min vicDefense vicMax)
  let weaponBonus := c.hitAmounts.foldl (· + ·) 0
  let v184 := c.vic184.foldl (· + ·) 0
  let miss := meleeMissChance c.vicPlayer fullSkillDiff c.dual c.vicLvl
    weaponBonus v184
  let isTotem := !c.vicPlayer && c.vicCtype = 11
  let dodgeBonus := c.vicDodgeAura.foldl (· + ·) 0
  let parryBonus := c.vicParryAura.foldl (· + ·) 0
  let blockBonus := c.vicBlockAura.foldl (· + ·) 0
  ⟨c.evading, c.attPlayer, c.attPet, c.attAlwaysCrush, c.attNoCrushing,
    c.attSchool == 0, c.vicPlayer,
    c.vicPet, isTotem, c.vicSitting, c.vicBehind, c.vicLvl,
    skillDiff, skillDiff, fullSkillDiff, crushDiff,
    miss,
    unitDodgeChance c.casting c.vicStunned c.vicPlayer isTotem c.dodge dodgeBonus,
    unitParryChance c.casting c.vicStunned c.vicPlayer isTotem c.parry parryBonus,
    unitBlockChance c.casting c.vicStunned c.vicPlayer isTotem blockBonus,
    unitCritChance c.attPlayer c.vicPlayer c.crit fullSkillDiff 0 0,
    c.vicFlags &&& 4 ≠ 0, c.vicFlags &&& 16 ≠ 0⟩

/-- Effective band widths exactly as `whiteOutcome` applies them
(gated, floored, in band order), rear-arc suppression included
(JEF-504b: player-victim dodge, all-victim parry/block). -/
def whiteEffWidths (inp : WhiteInputs) : List Int :=
  let wMiss := trunc100 inp.missChance
  let wDodge :=
    if inp.fromBehind && inp.victimIsPlayer then 0
    else whiteDodge100 inp
  let wParry :=
    if inp.fromBehind then 0 else whiteParry100 inp
  let wGlancing :=
    glancingChance100 inp.attackerIsPlayer inp.attackerIsPet
      inp.victimIsPlayer inp.victimIsPet inp.victimIsTotem inp.fullSkillDiff
  let wBlock :=
    if inp.fromBehind then 0 else whiteBlock100 inp
  let wCrit := trunc100 inp.critChance
  let wCrushing :=
    crushingChance100 inp.attackerIsPlayer inp.attackerIsPet
      inp.attackerAlwaysCrush inp.attackerNoCrushing inp.crushDiff
  [(if wMiss > 0 then wMiss else 0),
    (if wDodge > 0 then wDodge else 0),
    (if !inp.noParry && wParry > 0 then wParry else 0),
    wGlancing,
    (if !inp.noBlock && excCbt12CppMeleeBlockable inp.attackerIsPlayer
      inp.attackerSchoolIsNormal && wBlock > 0 then wBlock else 0),
    (if wCrit > 0 then wCrit else 0),
    wCrushing]

/-- Rolls derived from the effective widths: `0`, every cumulative
edge `±1`, and `9999` (deduped, in `0..9999`). Edge rolls are exact
only where the Rust `f32` edges agree with Lean (whole-percent fields
+ int adjustments are exact; miss/crit edges are screened per vector
by the post-generation verifier, which rejects inexact fixtures). -/
def whiteRolls (inp : WhiteInputs) : List Nat :=
  let prefs : List Int :=
    ((whiteEffWidths inp).foldl (fun (acc : List Int × Int) w =>
      let s := acc.2 + w
      (acc.1 ++ [s], s)) ([], 0)).1
  let edges := prefs.foldl (fun (acc : List Nat) s =>
    if s ≤ 0 then acc
    else if 10000 ≤ s then (if s - 1 < 10000 then acc ++ [(s - 1).toNat]
      else acc)
    else acc ++ [(s - 1).toNat, s.toNat]) [0, 9999]
  edges.eraseDups

def jWhiteOutcome : WhiteOutcome → String
  | .evade => "evade"
  | .miss => "miss"
  | .dodge => "dodge"
  | .parry => "parry"
  | .glancing => "glancing"
  | .block => "block"
  | .crit => "crit"
  | .crushing => "crushing"
  | .normal => "normal"

def whitePayload (c : WhiteCase) (roll : Nat)
    : (String × String × String × List String) :=
  let inp := whiteInputs c
  let ws := whiteEffWidths inp
  let get := fun i => ws.getD i 0
  ("white_outcome",
    jObj ([("att_player", jBool c.attPlayer),
      ("att_lvl", toString c.attLvl),
      ("att_school", toString c.attSchool),
      ("att_pet", jBool c.attPet),
      ("att_always_crush", jBool c.attAlwaysCrush),
      ("att_no_crushing", jBool c.attNoCrushing),
      ("vic_player", jBool c.vicPlayer),
      ("vic_lvl", toString c.vicLvl),
      ("vic_flags", toString c.vicFlags),
      ("vic_ctype", toString c.vicCtype),
      ("vic_pet", jBool c.vicPet),
      ("vic_sitting", jBool c.vicSitting),
      ("vic_behind", jBool c.vicBehind),
      ("evading", jBool c.evading), ("casting", jBool c.casting),
      ("vic_stunned", jBool c.vicStunned),
      ("dual", jBool c.dual),
      ("dodge", jRat c.dodge), ("parry", jRat c.parry),
      ("block", jRat c.block), ("crit", jRat c.crit),
      ("dodge_holders", jHolders (c.vicDodgeAura.map (⟨72002, 49, ·, 0⟩))),
      ("parry_holders", jHolders (c.vicParryAura.map (⟨72003, 47, ·, 0⟩))),
      ("block_holders", jHolders (c.vicBlockAura.map (⟨72004, 51, ·, 0⟩))),
      ("vic_str", toString c.vicStr),
      ("hit_holders", jHolders (c.hitAmounts.map (⟨72001, 54, ·, 0⟩))),
      ("sources", jArr [jSourceEcho srcUnrestricted]),
      ("vic184_holders", jHolders (c.vic184.map (⟨72001, 184, ·, 0⟩))),
      ("roll", toString roll)]
      ++ (c.attSkill.toList.map fun s => ("att_skill", toString s))
      ++ (c.vicDef.toList.map fun s => ("vic_def", toString s))
      ++ (if c.vicNoDefense then [("vic_no_defense", jBool true)] else [])),
    jObj [("miss", jRat inp.missChance),
      ("chances",
        jObj [("dodge", jRat inp.dodgeChance),
          ("parry", jRat inp.parryChance),
          ("block", jRat inp.blockChance), ("crit", jRat inp.critChance)]),
      ("skill_diff", toString inp.skillDiff),
      ("widths",
        jObj [("miss", toString (get 0)), ("dodge", toString (get 1)),
          ("parry", toString (get 2)), ("glance", toString (get 3)),
          ("block", toString (get 4)), ("crit", toString (get 5)),
          ("crush", toString (get 6))]),
      ("outcome", jStr (jWhiteOutcome (whiteOutcome inp roll)))],
    c.pins)

def whiteFixtures : List WhiteCase :=
  [⟨false, 60, 0, false, false, 60, 0, 1, false, false, false, false, false,
      false, 5, 5, 5, 5, 20, [], [], ["white-even"], false, [], [], [], false, false, none, none, false⟩,
    ⟨false, 60, 0, false, true, 60, 0, 1, false, false, false, false, false,
      false, 0, 0, 0, 5, 2000, [5], [], ["white-zero"], false, [], [], [], false, false, none, none, false⟩,
    ⟨false, 60, 0, false, false, 60, 0, 1, false, false, false, false, true,
      false, 0, 0, 0, 5, 20, [], [], ["white-casting"], false, [], [], [], false, false, none, none, false⟩,
    ⟨false, 60, 0, false, false, 60, 0, 11, false, false, false, false, false,
      false, 0, 0, 0, 5, 20, [], [], ["white-totem"], false, [], [], [], false, false, none, none, false⟩,
    ⟨false, 55, 0, false, true, 60, 0, 1, false, false, false, false, false,
      false, 10, 8, 0, 5, 2000, [], [], ["white-player-vic"], false, [], [], [], false, false, none, none, false⟩,
    ⟨true, 60, 0, false, false, 60, 0, 1, false, false, false, false, false,
      false, 5, 5, 5, 5, 20, [], [], ["white-glance"], false, [], [], [], false, false, none, none, false⟩,
    ⟨true, 55, 0, false, false, 60, 0, 1, false, false, false, false, false,
      false, 5, 5, 5, 5, 20, [], [], ["white-glance-cap"], false, [], [], [], false, false, none, none, false⟩,
    ⟨true, 60, 0, false, false, 55, 0, 1, false, false, false, false, false,
      false, 5, 5, 5, 5, 20, [], [], ["white-glance-zero"], false, [], [], [], false, false, none, none, false⟩,
    ⟨true, 60, 0, false, true, 60, 0, 1, false, false, false, false, false,
      false, 5, 5, 0, 5, 2000, [], [], ["white-glance-pvp"], false, [], [], [], false, false, none, none, false⟩,
    -- JEF-344: pet attacker glances like a player (even skill,
    -- same bands as `white-glance`).
    ⟨false, 60, 0, true, false, 60, 0, 1, false, false, false, false, false,
      false, 5, 5, 5, 5, 20, [], [], ["white-glance-pet"], false, [], [], [], false, false, none, none, false⟩,
    -- JEF-344: pet victim shuts the glance band (glance-band
    -- rolls fall through to block).
    ⟨true, 60, 0, false, false, 60, 0, 1, true, false, false, false, false,
      false, 5, 5, 5, 5, 20, [], [], ["white-glance-pet-victim"], false, [], [], [], false, false, none, none, false⟩,
    -- JEF-344: totem victim shuts the glance band (glance-band
    -- rolls fall through to crit).
    ⟨true, 60, 0, false, false, 60, 0, 11, false, false, false, false, false,
      false, 5, 5, 5, 5, 20, [], [], ["white-glance-totem-victim"], false, [], [], [], false, false, none, none, false⟩,
    ⟨false, 60, 0, false, false, 57, 0, 1, false, false, false, false, false,
      false, 5, 5, 5, 5, 20, [], [], ["white-crush-edge"], false, [], [], [], false, false, none, none, false⟩,
    ⟨false, 60, 0, false, false, 55, 0, 1, false, false, false, false, false,
      false, 5, 5, 5, 5, 20, [], [], ["white-crush"], false, [], [], [], false, false, none, none, false⟩,
    ⟨false, 60, 0, false, false, 58, 0, 1, false, false, false, false, false,
      false, 5, 5, 5, 5, 20, [], [], ["white-crush-zero"], false, [], [], [], false, false, none, none, false⟩,
    ⟨false, 60, 0, false, false, 60, 4, 1, false, false, false, false, false,
      false, 5, 5, 5, 5, 20, [], [], ["white-no-parry"], false, [], [], [], false, false, none, none, false⟩,
    ⟨false, 60, 0, false, false, 60, 16, 1, false, false, false, false, false,
      false, 5, 5, 5, 5, 20, [], [], ["white-no-block"], false, [], [], [], false, false, none, none, false⟩,
    ⟨false, 60, 0, false, false, 60, 0, 1, false, false, false, true, false, false,
      5, 5, 5, 5, 20, [], [], ["white-evade"], false, [], [], [], false, false, none, none, false⟩,
    ⟨false, 60, 0, false, false, 5, 0, 1, false, false, false, false, false,
      false, 5, 5, 5, 5, 20, [], [], ["white-lowlevel"], false, [], [], [], false, false, none, none, false⟩,
    ⟨true, 60, 0, false, false, 60, 0, 1, false, false, false, false, false,
      true, 5, 5, 5, 5, 20, [], [], ["white-dual"], false, [], [], [], false, false, none, none, false⟩,
    ⟨true, 60, 0, false, false, 60, 0, 1, false, false, false, false, false,
      false, 5, 5, 5, 20, 20, [], [], ["white-crit-field"], false, [], [], [], false, false, none, none, false⟩,
    ⟨false, 1, 0, false, false, 60, 0, 1, false, false, false, false, false,
      false, 5, 5, 5, 5, 20, [], [], ["white-miss-clamp"], false, [], [], [], false, false, none, none, false⟩,
    ⟨false, 55, 0, false, false, 60, 0, 1, false, false, false, false, false,
      false, 5, 5, 5, 5, 20, [], [], ["white-parry-deep"], false, [], [], [], false, false, none, none, false⟩,
    ⟨false, 60, 0, false, false, 55, 0, 1, false, false, false, false, false,
      false, 5, 5, 5, 5, 20, [], [], ["white-block-small"], false, [], [], [], false, false, none, none, false⟩,
    ⟨false, 50, 0, false, true, 60, 0, 1, false, false, false, false, false,
      false, 5, 5, 0, 5, 2000, [], [], ["white-block-player"], false, [], [], [], false, false, none, none, false⟩,
    ⟨false, 60, 0, false, true, 60, 0, 1, false, false, false, false, true,
      false, 10, 8, 0, 5, 2000, [], [], ["white-casting-player"], false, [], [], [], false, false, none, none, false⟩,
    ⟨false, 60, 0, false, false, 60, 0, 1, false, false, false, false, false,
      false, 5, 5, 5, 5, 20, [5], [], ["white-miss-zero"], false, [], [], [], false, false, none, none, false⟩,
    -- EXC-CBT-12: white-even with a FIRE-template attacker; the
    -- block band drops out and block-band rolls crit instead.
    ⟨false, 60, 2, false, false, 60, 0, 1, false, false, false, false, false,
      false, 5, 5, 5, 5, 20, [], [], ["white-elemblock"], false, [], [], [], false, false, none, none, false⟩,
    -- JEF-504a: sitting player victim is crit past the miss band
    -- (rolls 500+ would dodge/parry/crit/normal pre-fix).
    ⟨true, 60, 0, false, true, 60, 0, 1, false, true, false, false, false,
      false, 5, 5, 0, 5, 20, [], [], ["white-sitting"], false, [], [], [], false, false, none, none, false⟩,
    -- JEF-504a: zero-crit player attacker skips the sitting force
    -- (the (crit>0 || creature) conjunct); roll 500 still dodges.
    ⟨true, 60, 0, false, true, 60, 0, 1, false, true, false, false, false,
      false, 5, 5, 0, 0, 20, [], [], ["white-sitting-zero-crit"], false, [], [], [], false, false, none, none, false⟩,
    -- JEF-504a: creature attacker forces the sitting crit even with
    -- the crit width floored to exactly 0 downhill (level 35 vs 60;
    -- the 0.04 slope lands whole here, f32-verified; a 55/vs/60
    -- shape would read 400 and pin nothing).
    ⟨false, 35, 0, false, true, 60, 0, 1, false, true, false, false, false,
      false, 5, 5, 0, 0, 20, [], [], ["white-sitting-creature"], false, [], [], [], false, false, none, none, false⟩,
    -- JEF-504b: player attacker behind a player victim suppresses
    -- the dodge and parry bands (rolls 500+ fall to crit/normal).
    ⟨true, 60, 0, false, true, 60, 0, 1, false, false, true, false, false,
      false, 5, 5, 0, 5, 20, [], [], ["white-behind"], false, [], [], [], false, false, none, none, false⟩,
    -- JEF-504b: behind suppression needs no crit width (unlike the
    -- sitting force); a zero-crit attacker behind a player victim
    -- leaves only the miss band (rolls 500+ are normal).
    ⟨true, 60, 0, false, true, 60, 0, 1, false, false, true, false, false,
      false, 5, 5, 0, 0, 20, [], [], ["white-behind-zero-crit"], false, [], [], [], false, false, none, none, false⟩,
    -- JEF-504b: player attacker behind a creature victim keeps the
    -- dodge band but loses parry and block (dodge-band rolls still
    -- dodge; block-band rolls fall through to crit).
    ⟨true, 60, 0, false, false, 60, 0, 1, false, false, true, false, false,
      false, 5, 5, 5, 5, 20, [], [], ["white-behind-creature"], false, [], [], [], false, false, none, none, false⟩,
    -- JEF-510: creature victim with a +10 dodge aura reads 15
    -- (dodge-band rolls dodge instead of falling to parry).
    ⟨false, 60, 0, false, false, 60, 0, 1, false, false, false, false, false,
      false, 5, 5, 5, 5, 20, [], [], ["white-dodge-aura"], false, [10],
      [], [], false, false, none, none, false⟩,
    -- JEF-510: creature victim with a +8 parry aura reads 13.
    ⟨false, 60, 0, false, false, 60, 0, 1, false, false, false, false, false,
      false, 5, 5, 5, 5, 20, [], [], ["white-parry-aura"], false, [],
      [8], [], false, false, none, none, false⟩,
    -- JEF-510: creature victim with a +6 block aura reads 11.
    ⟨false, 60, 0, false, false, 60, 0, 1, false, false, false, false, false,
      false, 5, 5, 5, 5, 20, [], [], ["white-block-aura"], false, [],
      [], [6], false, false, none, none, false⟩,
    -- JEF-510: creature dodge floors at 0 under a -80 aura.
    ⟨false, 60, 0, false, false, 60, 0, 1, false, false, false, false, false,
      false, 5, 5, 5, 5, 20, [], [], ["white-dodge-floor"], false, [-80],
      [], [], false, false, none, none, false⟩,
    -- JEF-510: stunned creature victim reads 0 on every avoidance.
    ⟨false, 60, 0, false, false, 60, 0, 1, false, false, false, false, false,
      false, 5, 5, 5, 5, 20, [], [], ["white-stunned"], true, [],
      [], [], false, false, none, none, false⟩,
    -- JEF-510: stunned player victim with nonzero fields still reads 0.
    ⟨false, 60, 0, false, true, 60, 0, 1, false, false, false, false, false,
      false, 10, 8, 0, 5, 2000, [], [], ["white-stunned-player"], true, [],
      [], [], false, false, none, none, false⟩,
    -- JEF-513: pet attacker at +3 levels (diff 15) never crushes
    -- (C++ `!IsPet()` gate, `Unit.cpp:2383`); crush-band rolls
    -- fall through to normal.
    ⟨false, 63, 0, true, false, 60, 0, 1, false, false, false, false, false,
      false, 5, 5, 5, 5, 20, [], [], ["white-crush-pet"], false, [],
      [], [], false, false, none, none, false⟩,
    -- JEF-513: `ALWAYS_CRUSH` attacker crushes at even skill
    -- (C++ outright return, `Unit.cpp:2385-2388`); every roll past
    -- the earlier bands crushes.
    ⟨false, 60, 0, false, false, 60, 0, 1, false, false, false, false, false,
      false, 5, 5, 5, 5, 20, [], [], ["white-crush-always"], false, [],
      [], [], true, false, none, none, false⟩,
    -- JEF-513: `NO_CRUSHING_BLOWS` attacker at +5 levels (diff 25)
    -- never crushes (C++ static-2 gate, `Unit.cpp:2383`);
    -- crush-band rolls fall through to normal.
    ⟨false, 60, 0, false, false, 55, 0, 1, false, false, false, false, false,
      false, 5, 5, 5, 5, 20, [], [], ["white-crush-no-crushing"], false, [],
      [], [], false, true, none, none, false⟩,
    -- JEF-519: player attacker with below-max unarmed skill
    -- (150 vs 300, diff -150): miss 35.0, dodge/parry/block
    -- widened downhill, glance capped 4000.
    ⟨true, 60, 0, false, false, 60, 0, 1, false, false, false, false, false,
      false, 5, 5, 5, 5, 20, [], [], ["white-lowskill-150"], false, [], [],
      [], false, false, some 150, none, false⟩,
    -- JEF-502: creature attacker vs player victim with
    -- below-max defense (150 vs attacker 300): miss 0, crit
    -- 11.0 (5 + 150 * 0.04), crush 28500 wide.
    ⟨false, 60, 0, false, true, 60, 0, 1, false, false, false, false, false,
      false, 10, 8, 0, 5, 2000, [], [], ["white-crit-lowdef"], false, [], [],
      [], false, false, none, some 150, false⟩,
    -- JEF-502: player attacker vs `NO_DEFENSE` creature victim:
    -- glance collapses (10 + (0 - 300) * 2 clamps 0), miss 0.
    ⟨true, 60, 0, false, false, 60, 0, 1, false, false, false, false, false,
      false, 5, 5, 5, 5, 20, [], [], ["white-glance-nodefense"], false, [], [],
      [], false, false, none, none, true⟩,
    -- JEF-502: creature attacker vs `NO_DEFENSE` creature
    -- victim: crush 58500 wide (300 - 0 ≥ 15), miss 0.
    ⟨false, 60, 0, false, false, 60, 0, 1, false, false, false, false, false,
      false, 5, 5, 5, 5, 20, [], [], ["white-crush-nodefense"], false, [], [],
      [], false, false, none, none, true⟩]
def whitePayloads : List (String × String × String × List String) :=
  whiteFixtures.flatMap fun c =>
    (whiteRolls (whiteInputs c)).map (whitePayload c)

/-! ## Combat spells + mod sources (CBT-3/4/5/...) -/

/-- Combat spell fixtures by id (echoed per vector; the Rust test
builds from the echo). `famflags` is the family mask mod sources
match against. -/
def spellMeleePlain : CombatSpell :=
  ⟨71001, .melee, 0, 0, 0, 0, 0, 0, 0, 0, 8, 1, 0, 0, []⟩
def spellMeleeCB : CombatSpell :=
  ⟨71002, .melee, 0, 0, 0, 0, 0x8, 0, 0, 0, 8, 1, 0, 0, []⟩
def spellMeleeNoAD : CombatSpell :=
  ⟨71003, .melee, 0, 0x200000, 0, 0, 0, 0, 0, 0, 8, 1, 0, 0, []⟩
def spellMeleeMech7 : CombatSpell :=
  ⟨71004, .melee, 0, 0, 0, 0, 0, 0, 7, 0, 8, 1, 0, 0, []⟩
def spellMeleeAlways : CombatSpell :=
  ⟨71005, .melee, 0, 0, 0, 0, 0x40000, 0, 0, 0, 8, 1, 0, 0, []⟩
def spellRangedPlain : CombatSpell :=
  ⟨71006, .ranged, 0, 0, 0, 0, 0, 0, 0, 0, 8, 1, 0, 0, []⟩
def spellRangedCB : CombatSpell :=
  ⟨71007, .ranged, 0, 0, 0, 0, 0x8, 0, 0, 0, 8, 1, 0, 0, []⟩
def spellMeleeMech9 : CombatSpell :=
  ⟨71008, .melee, 0, 0, 0, 0, 0, 0, 9, 0, 8, 1, 0, 0, []⟩
def spellMeleeIgnoreMods : CombatSpell :=
  ⟨71009, .melee, 0, 0, 0, 0, 0x20000000, 0, 0, 0, 8, 1, 0, 0, []⟩

/-- Spell-mod source row: id, family, affect mask (compared against
the cast spell's family + `famflags`). -/
structure ModSource where
  id : Nat
  family : Nat
  affect : Nat

def jModSource (s : ModSource) : String :=
  jObj [("id", toString s.id), ("family", toString s.family),
    ("affect", toString s.affect)]

def modMatch : ModSource := ⟨72101, 8, 1⟩
def modNomatchFam : ModSource := ⟨72102, 9, 1⟩
def modNomatchMask : ModSource := ⟨72103, 8, 2⟩

/-- Aura ids carrying spell mods (`ADD_FLAT_MODIFIER`/`ADD_PCT_MODIFIER`). -/
def auraFlatMod : Nat := 107
def auraPctMod : Nat := 108

/-- The `ModSums` one holder set feeds an op: aura-107 amounts and
aura-108 amounts filtered by family match, affect-mask overlap, and
op equality (mirrors the `apply_spell_mod` scan gates; a holder whose
source id is absent resolves to family `0` and never matches — the
`spell_mod` chunk pins that skip with dedicated vectors). -/
def modSums (spell : CombatSpell) (op : Nat) (holders : List HolderSpec)
    (sources : List ModSource) : ModSums :=
  holders.foldl (fun acc h =>
    let src := (sources.find? (·.id = h.src)).getD ⟨0, 0, 0⟩
    if src.family = spell.family && spell.famflags &&& src.affect ≠ 0
        && h.misc.toNat = op then
      if h.aura = auraFlatMod then ⟨acc.totalFlat + h.amount, acc.totalPct⟩
      else if h.aura = auraPctMod then ⟨acc.totalFlat, acc.totalPct + h.amount⟩
      else acc
    else acc) ⟨0, 0⟩

/-! ## `melee_spell_hit` (CBT-3) -/

structure HitCase where
  spell : CombatSpell
  attLvl : Nat
  vicLvl : Nat
  attPlayer : Bool
  vicPlayer : Bool
  stand : Nat
  modHolders : List HolderSpec
  modSources : List ModSource
  hitHolders : List HolderSpec
  hitSources : List FitSource
  hasItem : Bool
  itemClass : Int
  itemSub : Nat
  itemInv : Nat
  vicHolders : List HolderSpec
  pins : List String
  /-- Attacker current weapon skill (JEF-519, EXC-CBT-19):
  `none` means maxima. Only read on the weapon path
  (`weaponPath`); non-weapon spells use maxima regardless
  (`SpellCaster.cpp:381`). -/
  attSkill : Option Nat := none
  /-- The spell takes the weapon-skill path: combat-range or
  weapon-class (`SpellCaster.cpp:381` gate). Fixture spells
  carry neither field (decoded range 0 / class -1), so every
  old vector pins `false`. -/
  weaponPath : Bool := false
  /-- Victim current defense skill (JEF-502,
  `GetDefenseSkillValue`): `none` means level maxima. Only
  read for player victims outside PvP — a set value on a
  creature victim is an extraction breach. -/
  vicDef : Option Nat := none
  /-- Victim is a `NO_DEFENSE` creature (JEF-502): defense
  reads zero. Creature victims only. -/
  vicNoDefense : Bool := false

def hitPayload (c : HitCase) : (String × String × String × List String) :=
  let attMax : Int := (c.attLvl : Int) * 5
  let attSkill : Int := c.attSkill.getD (c.attLvl * 5)
  let attackerWeapon := if c.weaponPath then attSkill else attMax
  let vicMax : Int := (c.vicLvl : Int) * 5
  let vicDef : Int := ((c.vicDef.getD (c.vicLvl * 5) : Nat) : Int)
  let vicDefense :=
    if c.vicNoDefense then 0
    else if c.vicPlayer && c.attPlayer then vicMax
    else if c.vicPlayer then vicDef
    else vicMax
  let skillDiff := skillDif attackerWeapon vicDefense
  let isRanged := c.spell.dmg = .ranged
  let kindAura := if isRanged then 185 else 184
  let hitAuras := (c.hitHolders.filter (·.aura = 54)).map fun h =>
    let src := (c.hitSources.find? (·.id = h.src)).getD srcUnrestricted
    let fits := equippedWeaponFits src.eqClass src.subMask src.invMask
      src.targets c.hasItem c.itemClass c.itemSub c.itemInv
    (⟨h.amount, src.eqClass, fits⟩ : HitAura)
  let weaponBonus := weaponHitChance hitAuras
  let mods := modSums c.spell 16 c.modHolders c.modSources
  let vicSum := (c.vicHolders.filter (·.aura = kindAura)).foldl
    (fun acc h => acc + h.amount) 0
  let alwaysHit := c.spell.ex3 &&& 0x40000 ≠ 0
  let ignoreMods := c.spell.ex3 &&& 0x20000000 ≠ 0
  let miss := meleeSpellMiss (isStandingUp c.stand) c.vicPlayer skillDiff
    c.vicLvl c.attPlayer ignoreMods mods weaponBonus vicSum
  let hit := meleeSpellHitChance alwaysHit miss
  ("melee_spell_hit",
    jObj ([("spell", jSpellEcho c.spell),
      ("att_lvl", toString c.attLvl), ("vic_lvl", toString c.vicLvl),
      ("att_player", jBool c.attPlayer),
      ("vic_player", jBool c.vicPlayer), ("stand", toString c.stand),
      ("mod_holders", jHolders c.modHolders),
      ("mod_sources", jArr (c.modSources.map jModSource)),
      ("hit_holders", jHolders c.hitHolders),
      ("hit_sources", jArr (c.hitSources.map jSourceEcho)),
      ("has_item", jBool c.hasItem),
      ("item_class", toString c.itemClass),
      ("item_sub", toString c.itemSub),
      ("item_inv", toString c.itemInv),
      ("vic_holders", jHolders c.vicHolders)]
      ++ (c.attSkill.toList.map fun s => ("att_skill", toString s))
      ++ (if c.weaponPath then [("weapon_path", jBool true)] else [])
      ++ (c.vicDef.toList.map fun s => ("vic_def", toString s))
      ++ (if c.vicNoDefense then [("vic_no_defense", jBool true)] else [])),
    jObj [("hit", jRat hit), ("miss", jRat miss),
      ("skill_diff", toString skillDiff),
      ("mod_flat", toString mods.totalFlat), ("mod_pct", toString mods.totalPct),
      ("weapon_bonus", toString weaponBonus),
      ("vic_sum", toString vicSum)],
    c.pins)

def hitCases : List HitCase :=
  let noMods : List HolderSpec := []
  let noModSrc : List ModSource := []
  let noHit : List HolderSpec := []
  let noVic : List HolderSpec := []
  [⟨spellMeleePlain, 60, 60, false, false, 0, noMods, noModSrc, noHit,
      [srcUnrestricted], false, 0, 0, 0, noVic, ["hit-even"], none, false, none, false⟩,
    ⟨spellMeleeAlways, 60, 60, false, false, 0, noMods, noModSrc, noHit,
      [srcUnrestricted], false, 0, 0, 0, noVic, ["hit-always"], none, false, none, false⟩,
    ⟨spellMeleePlain, 60, 60, false, false, 1, noMods, noModSrc, noHit,
      [srcUnrestricted], false, 0, 0, 0, noVic, ["hit-sitting"], none, false, none, false⟩,
    ⟨spellMeleePlain, 60, 60, false, false, 7, noMods, noModSrc, noHit,
      [srcUnrestricted], false, 0, 0, 0, noVic, ["hit-stand7"], none, false, none, false⟩,
    ⟨spellMeleePlain, 60, 60, true, true, 0, noMods, noModSrc, noHit,
      [srcUnrestricted], false, 0, 0, 0, noVic, ["hit-player-arm"], none, false, none, false⟩,
    ⟨spellMeleePlain, 55, 60, false, false, 0, noMods, noModSrc, noHit,
      [srcUnrestricted], false, 0, 0, 0, noVic, ["hit-deep"], none, false, none, false⟩,
    ⟨spellMeleePlain, 60, 50, true, false, 0, noMods, noModSrc, noHit,
      [srcUnrestricted], false, 0, 0, 0, noVic, ["hit-shallow"], none, false, none, false⟩,
    ⟨spellMeleePlain, 58, 60, false, false, 0, noMods, noModSrc, noHit,
      [srcUnrestricted], false, 0, 0, 0, noVic,
      ["hit-deep-boundary-10"], none, false, none, false⟩,
    ⟨spellMeleePlain, 57, 60, false, false, 0, noMods, noModSrc, noHit,
      [srcUnrestricted], false, 0, 0, 0, noVic,
      ["hit-deep-boundary-15"], none, false, none, false⟩,
    ⟨spellMeleePlain, 60, 9, false, false, 0, noMods, noModSrc, noHit,
      [srcUnrestricted], false, 0, 0, 0, noVic, ["hit-lowlevel"], none, false, none, false⟩,
    ⟨spellMeleePlain, 60, 10, false, false, 0, noMods, noModSrc, noHit,
      [srcUnrestricted], false, 0, 0, 0, noVic, ["hit-adult10"], none, false, none, false⟩,
    ⟨spellMeleePlain, 60, 60, true, false, 0,
      [⟨72101, 107, 5, 16⟩], [modMatch], noHit, [srcUnrestricted],
      false, 0, 0, 0, noVic, ["hit-mods-flat"], none, false, none, false⟩,
    ⟨spellMeleePlain, 60, 60, true, false, 0,
      [⟨72101, 108, 20, 16⟩], [modMatch], noHit, [srcUnrestricted],
      false, 0, 0, 0, noVic, ["hit-mods-pct"], none, false, none, false⟩,
    ⟨spellMeleePlain, 60, 60, true, false, 0,
      [⟨72101, 107, 5, 16⟩, ⟨72101, 108, 20, 16⟩], [modMatch], noHit,
      [srcUnrestricted], false, 0, 0, 0, noVic, ["hit-mods-composed"], none, false, none, false⟩,
    ⟨spellMeleePlain, 60, 60, true, false, 0,
      [⟨72101, 107, 5, 7⟩], [modMatch], noHit, [srcUnrestricted],
      false, 0, 0, 0, noVic, ["hit-mods-decoy-op"], none, false, none, false⟩,
    ⟨spellMeleePlain, 60, 60, true, false, 0,
      [⟨72102, 107, 5, 16⟩], [modNomatchFam], noHit, [srcUnrestricted],
      false, 0, 0, 0, noVic, ["hit-mods-nomatch-fam"], none, false, none, false⟩,
    ⟨spellMeleePlain, 60, 60, true, false, 0,
      [⟨72103, 107, 5, 16⟩], [modNomatchMask], noHit, [srcUnrestricted],
      false, 0, 0, 0, noVic, ["hit-mods-nomatch-mask"], none, false, none, false⟩,
    ⟨spellMeleeIgnoreMods, 60, 60, true, false, 0,
      [⟨72101, 107, 50, 16⟩], [modMatch], noHit, [srcUnrestricted],
      false, 0, 0, 0, noVic, ["hit-ignore-mods"], none, false, none, false⟩,
    ⟨spellMeleeIgnoreMods, 60, 60, false, false, 0,
      [⟨72101, 107, 50, 16⟩], [modMatch], noHit, [srcUnrestricted],
      false, 0, 0, 0, noVic, ["hit-creature-unmodded"], none, false, none, false⟩,
    ⟨spellMeleePlain, 60, 60, true, false, 0, noMods, noModSrc,
      [⟨72001, 54, 5, 0⟩], [srcUnrestricted], false, 0, 0, 0, noVic,
      ["hit-weapon-melee"], none, false, none, false⟩,
    ⟨spellRangedPlain, 60, 60, true, false, 0, noMods, noModSrc,
      [⟨72002, 54, 5, 0⟩], [srcAxe], true, 2, 0, 13, noVic,
      ["hit-weapon-ranged-fit"], none, false, none, false⟩,
    ⟨spellRangedPlain, 60, 60, true, false, 0, noMods, noModSrc,
      [⟨72002, 54, 5, 0⟩], [srcAxe], false, 0, 0, 0, noVic,
      ["hit-weapon-ranged-nofit"], none, false, none, false⟩,
    ⟨spellMeleePlain, 60, 60, false, false, 0, noMods, noModSrc, noHit,
      [srcUnrestricted], false, 0, 0, 0, [⟨72001, 184, 3, 0⟩],
      ["hit-aura184"], none, false, none, false⟩,
    ⟨spellMeleePlain, 60, 60, false, false, 0, noMods, noModSrc, noHit,
      [srcUnrestricted], false, 0, 0, 0, [⟨72001, 185, 9, 0⟩],
      ["hit-aura185-ignored"], none, false, none, false⟩,
    ⟨spellRangedPlain, 60, 60, false, false, 0, noMods, noModSrc, noHit,
      [srcUnrestricted], false, 0, 0, 0, [⟨72001, 185, 3, 0⟩],
      ["hit-aura185"], none, false, none, false⟩,
    ⟨spellRangedPlain, 60, 60, false, false, 0, noMods, noModSrc, noHit,
      [srcUnrestricted], false, 0, 0, 0, [⟨72001, 184, 9, 0⟩],
      ["hit-aura184-ignored"], none, false, none, false⟩,
    ⟨spellMeleePlain, 57, 60, false, false, 0, noMods, noModSrc,
      [⟨72001, 54, 5, 0⟩], [srcUnrestricted], false, 0, 0, 0, noVic,
      ["hit-first-point"], none, false, none, false⟩,
    ⟨spellMeleePlain, 60, 60, false, false, 0, noMods, noModSrc,
      [⟨72001, 54, 70, 0⟩], [srcUnrestricted], false, 0, 0, 0, noVic,
      ["hit-clamp-lo"], none, false, none, false⟩,
    ⟨spellMeleePlain, 1, 60, false, false, 0, noMods, noModSrc, noHit,
      [srcUnrestricted], false, 0, 0, 0, noVic, ["hit-clamp-hi"], none, false, none, false⟩,
    ⟨spellMeleePlain, 60, 60, true, false, 0, noMods, noModSrc,
      [⟨72001, 55, 9, 0⟩], [srcUnrestricted], false, 0, 0, 0, noVic,
      ["hit-decoy"], none, false, none, false⟩,
    -- JEF-519: weapon-path spell + below-max skill (150 vs 300):
    -- miss 35.0, hit 65.0.
    ⟨spellMeleePlain, 60, 60, true, false, 0, noMods, noModSrc, noHit,
      [srcUnrestricted], false, 0, 0, 0, noVic, ["hit-lowskill-weapon"],
      some 150, true, none, false⟩,
    -- JEF-519 gate pin: a non-weapon spell ignores the rows and
    -- stays maxed (hit 95.0) at the same below-max skill.
    ⟨spellMeleePlain, 60, 60, true, false, 0, noMods, noModSrc, noHit,
      [srcUnrestricted], false, 0, 0, 0, noVic, ["hit-lowskill-nonweapon"],
      some 150, false, none, false⟩,
    -- JEF-502: creature caster, weapon-path spell, player victim
    -- with below-max defense (150 vs 300): miss 0, hit 100.
    ⟨spellMeleePlain, 60, 60, false, true, 0, noMods, noModSrc, noHit,
      [srcUnrestricted], false, 0, 0, 0, noVic, ["hit-lowdef"],
      none, true, some 150, false⟩,
    -- JEF-502: PvP arm — player caster reads max defense (300),
    -- so the planted 150 is ignored: hit stays 95.0.
    ⟨spellMeleePlain, 60, 60, true, true, 0, noMods, noModSrc, noHit,
      [srcUnrestricted], false, 0, 0, 0, noVic, ["hit-pvp-max"],
      some 300, true, some 150, false⟩,
    -- JEF-502: `NO_DEFENSE` creature victim defends at 0
    -- (diff +300): miss 0, hit 100.
    ⟨spellMeleePlain, 60, 60, false, false, 0, noMods, noModSrc, noHit,
      [srcUnrestricted], false, 0, 0, 0, noVic, ["hit-nodefense"],
      none, true, none, true⟩]

def hitPayloads : List (String × String × String × List String) :=
  hitCases.map hitPayload

/-! ## `melee_spell_outcome` (CBT-4) -/

structure OutCase where
  spell : CombatSpell
  attLvl : Nat
  vicLvl : Nat
  attPlayer : Bool
  vicPlayer : Bool
  behind : Bool
  stand : Nat
  dodge : Rat
  parry : Rat
  block : Rat
  vicFlags : Nat
  mechHolders : List HolderSpec
  modHolders : List HolderSpec
  modSources : List ModSource
  hitHolders : List HolderSpec
  hitSources : List FitSource
  hasItem : Bool
  itemClass : Int
  itemSub : Nat
  itemInv : Nat
  vicHolders : List HolderSpec
  roll : Nat
  coinLo : Rat
  coinHi : Rat
  pins : List String
  /-- Attacker current weapon skill (JEF-519, EXC-CBT-19):
  `none` means maxima. Only read on the weapon path
  (`weaponPath`); non-weapon spells use maxima regardless
  (`SpellCaster.cpp:381`). -/
  attSkill : Option Nat := none
  /-- The spell takes the weapon-skill path: combat-range or
  weapon-class (`SpellCaster.cpp:381` gate). -/
  weaponPath : Bool := false
  /-- Victim current defense skill (JEF-502,
  `GetDefenseSkillValue`): `none` means level maxima. Only
  read for player victims outside PvP — a set value on a
  creature victim is an extraction breach. -/
  vicDef : Option Nat := none
  /-- Victim is a `NO_DEFENSE` creature (JEF-502): defense
  reads zero. Creature victims only. -/
  vicNoDefense : Bool := false

def jSpellMiss : SpellMiss → String
  | .none => "none"
  | .miss => "miss"
  | .resist => "resist"
  | .dodge => "dodge"
  | .parry => "parry"
  | .block => "block"
  | .immune => "immune"
  | .evade => "evade"
  | .reflect => "reflect"

/-- The model inputs + intermediates one outcome case feeds
`meleeSpellOutcome`: `(inp, hit, mods, weaponBonus, vicSum, mechSum,
skillDiff)`. Avoidance chances mirror the unit rules (players read
fields, creatures take `5`, block is `0` for players since Rust has no
player block). JEF-510 residual (forked, not smoothed): the creature
aura sums and the casting/stun zeroes are not threaded on this path
(no `OutCase` inputs); the Rust melee-spell roll reads the fixed
`unit_*_chance` fns, so an aura-carrying or stunned melee-spell
victim currently diverges from this model. -/
def outModel (c : OutCase)
    : MeleeSpellInputs × Rat × ModSums × Int × Int × Int × Int :=
  let attMax : Int := (c.attLvl : Int) * 5
  let attSkill : Int := c.attSkill.getD (c.attLvl * 5)
  let attackerWeapon := if c.weaponPath then attSkill else attMax
  let vicMax : Int := (c.vicLvl : Int) * 5
  let skillDiff := skillDif attackerWeapon vicMax
  let vicDef : Int := ((c.vicDef.getD (c.vicLvl * 5) : Nat) : Int)
  let vicDefense :=
    if c.vicNoDefense then 0
    else if c.vicPlayer && c.attPlayer then vicMax
    else if c.vicPlayer then vicDef
    else vicMax
  let fullSkillDiff := skillDif attackerWeapon vicDefense
  let isRanged := c.spell.dmg = .ranged
  let kindAura := if isRanged then 185 else 184
  let hitAuras := (c.hitHolders.filter (·.aura = 54)).map fun h =>
    let src := (c.hitSources.find? (·.id = h.src)).getD srcUnrestricted
    let fits := equippedWeaponFits src.eqClass src.subMask src.invMask
      src.targets c.hasItem c.itemClass c.itemSub c.itemInv
    (⟨h.amount, src.eqClass, fits⟩ : HitAura)
  let weaponBonus := weaponHitChance hitAuras
  let mods := modSums c.spell 16 c.modHolders c.modSources
  let vicSum := (c.vicHolders.filter (·.aura = kindAura)).foldl
    (fun acc h => acc + h.amount) 0
  let alwaysHit := c.spell.ex3 &&& 0x40000 ≠ 0
  let ignoreMods := c.spell.ex3 &&& 0x20000000 ≠ 0
  let miss := meleeSpellMiss (isStandingUp c.stand) c.vicPlayer fullSkillDiff
    c.vicLvl c.attPlayer ignoreMods mods weaponBonus vicSum
  let hit := meleeSpellHitChance alwaysHit miss
  let mechSum := (c.mechHolders.filter
    (fun h => h.aura = 117 && h.misc.toNat = c.spell.mechanic)).foldl
    (fun acc h => acc + h.amount) 0
  let dodgeC := if c.vicPlayer then c.dodge else 5
  let parryC := if c.vicPlayer then c.parry else 5
  let blockC := if c.vicPlayer then 0 else 5
  let inp : MeleeSpellInputs :=
    ⟨hit, c.spell.mechanic, mechSum,
      c.spell.attr &&& 0x200000 ≠ 0, isRanged,
      c.spell.ex3 &&& 0x8 ≠ 0, c.behind, c.attPlayer, c.vicPlayer,
      c.vicLvl, skillDiff, skillDiff, c.vicFlags &&& 4 ≠ 0,
      c.vicFlags &&& 16 ≠ 0, c.vicPlayer && c.parry ≠ 0,
      c.vicPlayer && c.block ≠ 0, dodgeC, parryC, blockC⟩
  (inp, hit, mods, weaponBonus, vicSum, mechSum, skillDiff)

def outPayload (c : OutCase) : (String × String × String × List String) :=
  let (inp, hit, mods, weaponBonus, vicSum, mechSum, skillDiff) :=
    outModel c
  let isRanged := c.spell.dmg = .ranged
  let dodgeC := if c.vicPlayer then c.dodge else 5
  let parryC := if c.vicPlayer then c.parry else 5
  let blockC := if c.vicPlayer then 0 else 5
  let tmp0 := 10000 - trunc100 hit
  let tmp1 := tmp0 + (if c.spell.mechanic ≠ 0 then mechSum * 100 else 0)
  let dodgeAdj := if c.vicPlayer then 4 * skillDiff else 10 * skillDiff
  let dodgeW := lowLevelScale100 c.vicPlayer c.vicLvl
    (max (trunc100 dodgeC - dodgeAdj) 0)
  let parryAdj := if c.vicPlayer then 4 * skillDiff
    else if skillDiff < -10 then 60 * skillDiff else 20 * skillDiff
  let parryW := lowLevelScale100 c.vicPlayer c.vicLvl
    (max (trunc100 parryC - parryAdj) 0)
  let blockW := spellBlockChance100 c.vicPlayer c.vicLvl skillDiff blockC
  let canDodge := !(c.behind && c.attPlayer && c.vicPlayer)
  let canParry := !c.behind
    && (if c.vicPlayer then c.parry ≠ 0 else c.vicFlags &&& 4 = 0)
  let canBlock := c.spell.ex3 &&& 0x8 ≠ 0 && !c.behind
    && (if c.vicPlayer then c.block ≠ 0 else c.vicFlags &&& 16 = 0)
  -- The coin is drawn only when the roll reaches past the parry band.
  let t3 := tmp1 + (if canDodge then dodgeW else 0)
    + (if canParry then parryW else 0)
  let reachesCoin := (c.roll : Int) ≥ t3
  let coin := (c.coinLo + c.coinHi) / 2
  let verdict := meleeSpellOutcome inp c.roll coin
  ("melee_spell_outcome",
    jObj ([("spell", jSpellEcho c.spell),
      ("att_lvl", toString c.attLvl), ("vic_lvl", toString c.vicLvl),
      ("att_player", jBool c.attPlayer),
      ("vic_player", jBool c.vicPlayer),
      ("behind", jBool c.behind), ("stand", toString c.stand),
      ("dodge", jRat c.dodge), ("parry", jRat c.parry),
      ("block", jRat c.block), ("vic_flags", toString c.vicFlags),
      ("mech_holders", jHolders c.mechHolders),
      ("mod_holders", jHolders c.modHolders),
      ("mod_sources", jArr (c.modSources.map jModSource)),
      ("hit_holders", jHolders c.hitHolders),
      ("hit_sources", jArr (c.hitSources.map jSourceEcho)),
      ("has_item", jBool c.hasItem),
      ("item_class", toString c.itemClass),
      ("item_sub", toString c.itemSub),
      ("item_inv", toString c.itemInv),
      ("vic_holders", jHolders c.vicHolders),
      ("roll", toString c.roll),
      ("coin_lo", jRat c.coinLo), ("coin_hi", jRat c.coinHi)]
      ++ (c.attSkill.toList.map fun s => ("att_skill", toString s))
      ++ (if c.weaponPath then [("weapon_path", jBool true)] else [])
      ++ (c.vicDef.toList.map fun s => ("vic_def", toString s))
      ++ (if c.vicNoDefense then [("vic_no_defense", jBool true)] else [])),
    jObj [("hit", jRat hit), ("skill_diff", toString skillDiff),
      ("mech_resist", toString mechSum),
      ("mod_flat", toString mods.totalFlat), ("mod_pct", toString mods.totalPct),
      ("weapon_bonus", toString weaponBonus),
      ("vic_sum", toString vicSum),
      ("widths",
        jObj [("miss", toString tmp0), ("mech", toString tmp1),
          ("dodge", toString dodgeW), ("parry", toString parryW),
          ("block", toString blockW)]),
      ("gates",
        jObj [("can_dodge", jBool canDodge),
          ("can_parry", jBool canParry),
          ("can_block", jBool canBlock)]),
      ("expects_coin", jBool (canBlock
        && c.spell.attr &&& 0x200000 = 0 && !isRanged && reachesCoin)),
      ("verdict", jU8Out (match verdict with
        | .none => 0 | .miss => 1 | .resist => 2 | .dodge => 3
        | .parry => 4 | .block => 5 | _ => 255)),
      ("name", jStr (jSpellMiss verdict))],
    c.pins)

/-- Edge rolls from outcome widths: `0`, each cumulative band edge
`±1`, `9999`. The block band has no `urand` edge (coin only), so
block-coverage vectors carry explicit rolls + coin intervals. -/
def outRolls (tmp0 tmp1 : Int) (dodgeW parryW : Int) (gatedD gatedP : Bool)
    : List Nat :=
  let t2 := tmp1 + (if gatedD then dodgeW else 0)
  let t3 := t2 + (if gatedP then parryW else 0)
  let edges := [tmp0, tmp1, t2, t3].foldl (fun (acc : List Nat) s =>
    if s ≤ 0 then acc
    else if 10000 ≤ s then (if s - 1 < 10000 then acc ++ [(s - 1).toNat]
      else acc)
    else acc ++ [(s - 1).toNat, s.toNat]) [0, 9999]
  edges.eraseDups

/-- Rolls for one outcome fixture, derived from its bands (stops after
the resist band for no-defense/ranged spells, mirroring
`meleeSpellOutcome`). -/
def outRollsFor (c : OutCase) : List Nat :=
  let (inp, _, _, _, _, _, _) := outModel c
  let tmp0 := 10000 - trunc100 inp.hitChance
  let tmp1 := tmp0
    + (if inp.mechanic ≠ 0 then inp.mechanicResist * 100 else 0)
  if inp.noActiveDefense || inp.isRanged then
    outRolls tmp0 tmp1 0 0 false false
  else
    let dodgeAdj := if inp.victimIsPlayer then 4 * inp.skillDiff
      else 10 * inp.skillDiff
    let dodgeW := lowLevelScale100 inp.victimIsPlayer inp.victimLevel
      (max (trunc100 inp.dodgeChance - dodgeAdj) 0)
    let parryAdj := if inp.victimIsPlayer then 4 * inp.skillDiff
      else if inp.cappedSkillDiff < -10 then 60 * inp.cappedSkillDiff
      else 20 * inp.cappedSkillDiff
    let parryW := lowLevelScale100 inp.victimIsPlayer inp.victimLevel
      (max (trunc100 inp.parryChance - parryAdj) 0)
    let gatedD := !(inp.fromBehind && inp.casterIsPlayer
      && inp.victimIsPlayer)
    let gatedP := !inp.fromBehind
      && (if inp.victimIsPlayer then inp.playerCanParry
        else !inp.noParryFlag)
    let rolls := outRolls tmp0 tmp1 dodgeW parryW gatedD gatedP
    -- Coin-expecting fixtures drop rolls past the parry band: those
    -- would draw the block coin, whose interval lives on the explicit
    -- coin cases, not here.
    let canBlock := inp.completelyBlocked && !inp.fromBehind
      && (if inp.victimIsPlayer then inp.playerCanBlock
        else !inp.noBlockFlag)
    if canBlock then
      let t3 := tmp1 + (if gatedD then dodgeW else 0)
        + (if gatedP then parryW else 0)
      rolls.filter (fun r => (r : Int) < t3)
    else rolls

def outFixtures : List OutCase :=
  let noHolders : List HolderSpec := []
  let noModSrc : List ModSource := []
  [⟨spellMeleePlain, 60, 60, false, false, false, 0, 5, 5, 5, 0,
      noHolders, noHolders, noModSrc, noHolders, [srcUnrestricted],
      false, 0, 0, 0, noHolders, 0, 0, 0, ["out-even"], none, false, none, false⟩,
    ⟨spellMeleeMech7, 60, 60, false, false, false, 0, 5, 5, 5, 0,
      [⟨72001, 117, 3, 7⟩, ⟨72001, 160, 9, 7⟩, ⟨72001, 178, 9, 0⟩],
      noHolders, noModSrc, noHolders, [srcUnrestricted],
      false, 0, 0, 0, noHolders, 0, 0, 0, ["out-mech"], none, false, none, false⟩,
    ⟨spellMeleeMech9, 60, 60, false, false, false, 0, 5, 5, 5, 0,
      [⟨72001, 117, 9, 7⟩], noHolders, noModSrc, noHolders,
      [srcUnrestricted], false, 0, 0, 0, noHolders, 0, 0, 0,
      ["out-mech-mismatch"], none, false, none, false⟩,
    ⟨spellMeleeNoAD, 60, 60, false, false, false, 0, 5, 5, 5, 0,
      noHolders, noHolders, noModSrc, noHolders, [srcUnrestricted],
      false, 0, 0, 0, noHolders, 0, 0, 0, ["out-noad"], none, false, none, false⟩,
    ⟨spellRangedPlain, 60, 60, false, false, false, 0, 5, 5, 5, 0,
      noHolders, noHolders, noModSrc, noHolders, [srcUnrestricted],
      false, 0, 0, 0, noHolders, 0, 0, 0, ["out-ranged"], none, false, none, false⟩,
    ⟨spellRangedPlain, 60, 60, false, false, true, 0, 5, 5, 5, 0,
      noHolders, noHolders, noModSrc, noHolders, [srcUnrestricted],
      false, 0, 0, 0, noHolders, 0, 0, 0, ["out-ranged-behind"], none, false, none, false⟩,
    ⟨spellMeleeCB, 60, 60, false, false, false, 0, 5, 5, 5, 0,
      noHolders, noHolders, noModSrc, noHolders, [srcUnrestricted],
      false, 0, 0, 0, noHolders, 0, 0, 0, ["out-cb-edges"], none, false, none, false⟩,
    ⟨spellMeleePlain, 55, 60, true, true, false, 0, 5, 0, 0, 0,
      noHolders, noHolders, noModSrc, noHolders, [srcUnrestricted],
      false, 0, 0, 0, noHolders, 0, 0, 0, ["out-nocanparry"], none, false, none, false⟩,
    ⟨spellMeleeCB, 60, 60, false, true, false, 0, 5, 5, 0, 0,
      noHolders, noHolders, noModSrc, noHolders, [srcUnrestricted],
      false, 0, 0, 0, noHolders, 0, 0, 0, ["out-nocanblock"], none, false, none, false⟩,
    ⟨spellMeleePlain, 60, 60, true, true, true, 0, 5, 5, 0, 0,
      noHolders, noHolders, noModSrc, noHolders, [srcUnrestricted],
      false, 0, 0, 0, noHolders, 0, 0, 0, ["out-pvp-behind"], none, false, none, false⟩,
    ⟨spellMeleePlain, 60, 60, false, true, true, 0, 5, 5, 0, 0,
      noHolders, noHolders, noModSrc, noHolders, [srcUnrestricted],
      false, 0, 0, 0, noHolders, 0, 0, 0, ["out-pve-behind"], none, false, none, false⟩,
    ⟨spellMeleePlain, 60, 60, false, false, true, 0, 5, 5, 5, 0,
      noHolders, noHolders, noModSrc, noHolders, [srcUnrestricted],
      false, 0, 0, 0, noHolders, 0, 0, 0, ["out-behind-creature"], none, false, none, false⟩,
    ⟨spellMeleeCB, 60, 60, false, false, false, 0, 5, 5, 5, 4,
      noHolders, noHolders, noModSrc, noHolders, [srcUnrestricted],
      false, 0, 0, 0, noHolders, 0, 0, 0, ["out-flag-noparry"], none, false, none, false⟩,
    ⟨spellMeleeCB, 60, 60, false, false, false, 0, 5, 5, 5, 16,
      noHolders, noHolders, noModSrc, noHolders, [srcUnrestricted],
      false, 0, 0, 0, noHolders, 0, 0, 0, ["out-flag-noblock"], none, false, none, false⟩,
    ⟨spellMeleePlain, 60, 9, false, false, false, 0, 5, 5, 5, 0,
      noHolders, noHolders, noModSrc, noHolders, [srcUnrestricted],
      false, 0, 0, 0, noHolders, 0, 0, 0, ["out-lowlevel"], none, false, none, false⟩,
    ⟨spellMeleePlain, 55, 60, true, true, false, 0, 5, 5, 0, 0,
      noHolders, noHolders, noModSrc, noHolders, [srcUnrestricted],
      false, 0, 0, 0, noHolders, 0, 0, 0, ["out-canparry"], none, false, none, false⟩,
    ⟨spellMeleePlain, 55, 60, false, false, false, 0, 5, 5, 5, 0,
      noHolders, noHolders, noModSrc, noHolders, [srcUnrestricted],
      false, 0, 0, 0, noHolders, 0, 0, 0, ["out-parry-deep"], none, false, none, false⟩,
    ⟨spellMeleePlain, 60, 60, false, true, false, 1, 5, 5, 0, 0,
      noHolders, noHolders, noModSrc, noHolders, [srcUnrestricted],
      false, 0, 0, 0, noHolders, 0, 0, 0, ["out-sitting"], none, false, none, false⟩,
    ⟨spellMeleePlain, 60, 60, true, true, false, 0, 5, 5, 0, 0,
      noHolders, [⟨72101, 107, 5, 16⟩], [modMatch],
      [⟨72001, 54, 5, 0⟩], [srcUnrestricted], false, 0, 0, 0,
      [⟨72001, 184, 3, 0⟩], 0, 0, 0, ["out-composed"], none, false, none, false⟩,
    -- JEF-519: weapon-path spell + below-max skill (150 vs 300)
    -- against a creature victim: miss band 3500, so roll 1000
    -- misses where the maxed path parries.
    ⟨spellMeleePlain, 60, 60, true, false, false, 0, 5, 5, 5, 0,
      noHolders, noHolders, noModSrc, noHolders, [srcUnrestricted],
      false, 0, 0, 0, noHolders, 0, 0, 0, ["out-lowskill-weapon"],
      some 150, true, none, false⟩,
    -- JEF-502: creature caster, non-weapon spell, player victim
    -- with below-max defense (150 vs 300): the miss band
    -- vanishes (width 0), so the outcome dodges where the
    -- maxed path misses.
    ⟨spellMeleePlain, 60, 60, false, true, false, 0, 5, 5, 0, 0,
      noHolders, noHolders, noModSrc, noHolders, [srcUnrestricted],
      false, 0, 0, 0, noHolders, 0, 0, 0, ["out-lowdef"],
      none, false, some 150, false⟩]

/-- Coin vectors: roll past every band plus an explicit same-side
coin interval (margins `>= 0.5pp` from the block width, or vacuous
`[0, 100)` one-sided pins). -/
def coinCases : List OutCase :=
  let noHolders : List HolderSpec := []
  let noModSrc : List ModSource := []
  [⟨spellMeleeCB, 60, 51, false, false, false, 0, 5, 5, 5, 0,
      noHolders, noHolders, noModSrc, noHolders, [srcUnrestricted],
      false, 0, 0, 0, noHolders, 9999, 48, 50, ["out-coin-block"], none, false, none, false⟩,
    ⟨spellMeleeCB, 60, 51, false, false, false, 0, 5, 5, 5, 0,
      noHolders, noHolders, noModSrc, noHolders, [srcUnrestricted],
      false, 0, 0, 0, noHolders, 9999, 50, 52, ["out-coin-none"], none, false, none, false⟩,
    ⟨spellMeleeCB, 60, 50, false, false, false, 0, 5, 5, 5, 0,
      noHolders, noHolders, noModSrc, noHolders, [srcUnrestricted],
      false, 0, 0, 0, noHolders, 9999, 0, 100, ["out-coin-zero"], none, false, none, false⟩,
    ⟨spellMeleeCB, 55, 60, false, false, false, 0, 5, 5, 5, 0,
      noHolders, noHolders, noModSrc, noHolders, [srcUnrestricted],
      false, 0, 0, 0, noHolders, 9999, 2, 4, ["out-coin-always"], none, false, none, false⟩,
    ⟨spellMeleeCB, 60, 9, false, false, false, 0, 5, 5, 5, 0,
      noHolders, noHolders, noModSrc, noHolders, [srcUnrestricted],
      false, 0, 0, 0, noHolders, 9999, 0, 100, ["out-coin-scaled"], none, false, none, false⟩,
    ⟨spellMeleeCB, 12, 9, false, false, false, 0, 5, 5, 5, 0,
      noHolders, noHolders, noModSrc, noHolders, [srcUnrestricted],
      false, 0, 0, 0, noHolders, 9999, 1, 2, ["out-coin-scaled-nz"], none, false, none, false⟩,
    ⟨spellMeleeCB, 18, 9, false, false, false, 0, 5, 5, 5, 0,
      noHolders, noHolders, noModSrc, noHolders, [srcUnrestricted],
      false, 0, 0, 0, noHolders, 9999, 43, 45,
      ["out-coin-scaled-block"], none, false, none, false⟩,
    ⟨spellMeleeCB, 18, 9, false, false, false, 0, 5, 5, 5, 0,
      noHolders, noHolders, noModSrc, noHolders, [srcUnrestricted],
      false, 0, 0, 0, noHolders, 9999, 45, 47,
      ["out-coin-scaled-none"], none, false, none, false⟩]

def outPayloads : List (String × String × String × List String) :=
  (outFixtures.flatMap fun c =>
    (outRollsFor c).map (fun roll => outPayload { c with roll := roll }))
  ++ coinCases.map outPayload

/-! ## Magic spells + `magic_hit` (CBT-5/6/7/8) -/

def eff (e a ta tb : Nat) : SpellEffectLite := ⟨e, a, ta, tb⟩

def mkMag (id school attr ex ex2 ex3 mech dispel : Nat)
    (effs : List SpellEffectLite) : CombatSpell :=
  ⟨id, .magic, school, attr, ex, ex2, ex3, 0, mech, dispel, 8, 1, 0, 0,
    effs⟩

def dmg6 : SpellEffectLite := eff 2 0 6 0

def magFire : CombatSpell := mkMag 71010 2 0 0 0 0 0 0 [dmg6]
def magFireMech7 : CombatSpell := mkMag 71011 2 0 0 0 0 7 0 [dmg6]
def magFireDispel1 : CombatSpell := mkMag 71012 2 0 0 0 0 0 1 [dmg6]
def magInterrupt : CombatSpell := mkMag 71013 2 0 0 0 0 0 0 [eff 68 0 6 0]
def magKnockback : CombatSpell := mkMag 71014 2 0 0 0 0 0 0 [eff 98 0 6 0]
def magId26143 : CombatSpell := mkMag 26143 2 0 0 0 0 0 0 [dmg6]
def magId26478 : CombatSpell := mkMag 26478 2 0 0 0 0 0 0 [dmg6]
def magPhysFear : CombatSpell :=
  mkMag 71015 0 0 0 0 0 0 0 [eff 6 7 6 0]
def magAoE15 : CombatSpell := mkMag 71016 2 0 0 0 0 0 0 [eff 2 0 15 0]
def magAoEB : CombatSpell := mkMag 71017 2 0 0 0 0 0 0 [eff 2 0 6 15]
def magMultiAoE : CombatSpell :=
  mkMag 71018 2 0 0 0 0 0 0 [dmg6, eff 2 0 15 0]
def magMultiNon : CombatSpell :=
  mkMag 71019 2 0 0 0 0 0 0 [dmg6, eff 2 0 7 0]
def magAlways : CombatSpell := mkMag 71020 2 0 0 0 0x40000 0 0 [dmg6]
def magIgnoreMods : CombatSpell :=
  mkMag 71021 2 0 0 0 0x20000000 0 0 [dmg6]

def mkMagBinary (id aura : Nat) : CombatSpell :=
  mkMag id 2 0 0 0 0 0 0 [eff 6 aura 6 0]

def mkMeleeFear (id : Nat) : CombatSpell :=
  ⟨id, .melee, 2, 0, 0, 0, 0, 0, 0, 0, 8, 1, 0, 0, [eff 6 7 6 0]⟩

structure MagCase where
  spell : CombatSpell
  attLvl : Nat
  vicLvl : Nat
  attPlayer : Bool
  vicPlayer : Bool
  modHolders : List HolderSpec
  modSources : List ModSource
  vic186 : List HolderSpec
  aoe : List HolderSpec
  mech : List HolderSpec
  debuff : List HolderSpec
  att55 : List HolderSpec
  resField : Int
  res22 : List HolderSpec
  pins : List String

def magPayload (c : MagCase) : (String × String × String × List String) :=
  let levelDiff := (c.vicLvl : Int) - (c.attLvl : Int)
  let mods := modSums c.spell 16 c.modHolders c.modSources
  let mask := 1 <<< c.spell.school
  let vic186Sum : Int := (c.vic186.filter
    (fun h => h.aura = 186 && h.misc.toNat &&& mask ≠ 0)).foldl
    (fun acc h => acc + h.amount) 0
  let aoeSum : Int := (c.aoe.filter (·.aura = 160)).foldl
    (fun acc h => acc + h.amount) 0
  let mechSum : Int := (c.mech.filter
    (fun h => h.aura = 117 && h.misc.toNat = c.spell.mechanic)).foldl
    (fun acc h => acc + h.amount) 0
  let debuffSum : Int := (c.debuff.filter
    (fun h => h.aura = 178 && h.misc.toNat = c.spell.dispel)).foldl
    (fun acc h => acc + h.amount) 0
  let att55Sum : Int := (c.att55.filter (·.aura = 55)).foldl
    (fun acc h => acc + h.amount) 0
  let res22Sum := maskedResistSum c.spell.school c.res22
  let casterSkillMax := Nat.max (c.attLvl * 5) 100
  -- `magic_hit_chance` passes `innate_resists = false` (damage.rs), so the
  -- innate bump never fires on this path; the victim/player and level-diff
  -- args are moot here. Penetration stays `0`: no `magic_hit` vector
  -- plants 123 (EXC-CBT-6 closed on the `resist_damage` path only).
  let resist := spellResistChance (c.resField + res22Sum) 0
    casterSkillMax c.attLvl false false 0
  -- Unrounded pre-truncation hit, mirroring `magicHitChance100`, so the
  -- verifier can prove no vector sits on an f32 truncation boundary.
  let lChance : Int := if c.vicPlayer then 7 else 11
  let base0 : Rat :=
    if levelDiff < 3 then ((96 - levelDiff : Int) : Rat)
    else (((94 - (levelDiff - 2) * lChance : Int)) : Rat)
  let base1 : Rat := if base0 < 22 then 22 else base0
  let m0 : Rat := moddedValue c.attPlayer
    (c.spell.ex3 &&& 0x20000000 ≠ 0) mods base1
  let m1 : Rat := m0 + (vic186Sum : Rat)
  let isBinary := spellIsBinary c.spell.dmg c.spell.school c.spell.id
    c.spell.effects
  let isAoe := c.spell.effects.any
    (fun e => isAreaEffectTarget e.targetA || isAreaEffectTarget e.targetB)
  let m2 : Rat := if isAoe then m1 - (aoeSum : Rat) else m1
  let m3 : Rat := m2
    - (if c.spell.mechanic ≠ 0 then (mechSum : Rat) else 0)
  let m4 : Rat := m3 - (debuffSum : Rat) + (att55Sum : Rat)
  let m5 : Rat := if isBinary then m4 * (1 - resist) else m4
  let inp : MagicHitInputs :=
    ⟨c.spell.ex3 &&& 0x40000 ≠ 0, c.vicPlayer, levelDiff, c.attPlayer,
      c.spell.ex3 &&& 0x20000000 ≠ 0, mods, vic186Sum, isAoe, aoeSum,
      c.spell.mechanic, mechSum, debuffSum, att55Sum, isBinary, resist⟩
  ("magic_hit",
    jObj [("spell", jSpellEcho c.spell),
      ("att_lvl", toString c.attLvl), ("vic_lvl", toString c.vicLvl),
      ("att_player", jBool c.attPlayer),
      ("vic_player", jBool c.vicPlayer),
      ("mod_holders", jHolders c.modHolders),
      ("mod_sources", jArr (c.modSources.map jModSource)),
      ("vic186_holders", jHolders c.vic186),
      ("aoe_holders", jHolders c.aoe),
      ("mech_holders", jHolders c.mech),
      ("debuff_holders", jHolders c.debuff),
      ("att55_holders", jHolders c.att55),
      ("res_field", toString c.resField),
      ("res22_holders", jHolders c.res22)],
    jObj [("hit100", toString (magicHitChance100 inp)),
      ("is_binary", jBool isBinary), ("is_aoe", jBool isAoe),
      ("level_diff", toString levelDiff),
      ("mod_flat", toString mods.totalFlat),
      ("mod_pct", toString mods.totalPct),
      ("vic186", toString vic186Sum), ("aoe", toString aoeSum),
      ("mech", toString mechSum), ("debuff", toString debuffSum),
      ("att55", toString att55Sum),
      ("resist", jRat resist),
      ("hit_raw", jRat m5),
      ("victim_res", toString (c.resField + res22Sum))],
    c.pins)

def magCases : List MagCase :=
  let noHolders : List HolderSpec := []
  let noModSrc : List ModSource := []
  let h186 : Int → HolderSpec := (⟨72001, 186, ·, 4⟩)
  let h160 : Int → HolderSpec := (⟨72001, 160, ·, 0⟩)
  let h117 : Int → HolderSpec := (⟨72001, 117, ·, 7⟩)
  let h178 : Int → HolderSpec := (⟨72001, 178, ·, 1⟩)
  let h55 : Int → HolderSpec := (⟨72001, 55, ·, 0⟩)
  [⟨magFire, 60, 60, false, false, noHolders, noModSrc, noHolders,
      noHolders, noHolders, noHolders, noHolders, 0, noHolders,
      ["mag-even"]⟩,
    ⟨magFire, 60, 60, true, false, noHolders, noModSrc, noHolders,
      noHolders, noHolders, noHolders, noHolders, 0, noHolders,
      ["mag-diff0-player"]⟩,
    ⟨magFire, 59, 60, true, false, noHolders, noModSrc, noHolders,
      noHolders, noHolders, noHolders, noHolders, 0, noHolders,
      ["mag-diff1"]⟩,
    ⟨magFire, 58, 60, true, false, noHolders, noModSrc, noHolders,
      noHolders, noHolders, noHolders, noHolders, 0, noHolders,
      ["mag-diff2"]⟩,
    ⟨magFire, 57, 60, true, false, noHolders, noModSrc, noHolders,
      noHolders, noHolders, noHolders, noHolders, 0, noHolders,
      ["mag-kink3-player"]⟩,
    ⟨magFire, 57, 60, false, false, noHolders, noModSrc, noHolders,
      noHolders, noHolders, noHolders, noHolders, 0, noHolders,
      ["mag-kink3-creature"]⟩,
    ⟨magFire, 55, 60, true, false, noHolders, noModSrc, noHolders,
      noHolders, noHolders, noHolders, noHolders, 0, noHolders,
      ["mag-steep"]⟩,
    ⟨magFire, 50, 60, true, false, noHolders, noModSrc, noHolders,
      noHolders, noHolders, noHolders, noHolders, 0, noHolders,
      ["mag-floor22"]⟩,
    ⟨magFire, 47, 60, false, false, noHolders, noModSrc, noHolders,
      noHolders, noHolders, noHolders, noHolders, 0, noHolders,
      ["mag-floor22-creature"]⟩,
    ⟨magFire, 60, 60, true, false, [⟨72101, 107, 5, 16⟩], [modMatch],
      noHolders, noHolders, noHolders, noHolders, noHolders, 0,
      noHolders, ["mag-mods-flat"]⟩,
    ⟨magFire, 60, 60, true, false, [⟨72101, 108, 20, 16⟩], [modMatch],
      noHolders, noHolders, noHolders, noHolders, noHolders, 0,
      noHolders, ["mag-mods-pct"]⟩,
    ⟨magFire, 60, 60, true, false,
      [⟨72101, 107, -5, 16⟩, ⟨72101, 108, -10, 16⟩], [modMatch],
      noHolders, noHolders, noHolders, noHolders, noHolders, 0,
      noHolders, ["mag-mods-neg"]⟩,
    ⟨magFire, 60, 60, true, false, [⟨72101, 107, 5, 7⟩], [modMatch],
      noHolders, noHolders, noHolders, noHolders, noHolders, 0,
      noHolders, ["mag-mods-decoy"]⟩,
    ⟨magIgnoreMods, 60, 60, true, false, [⟨72101, 107, 50, 16⟩],
      [modMatch], noHolders, noHolders, noHolders, noHolders, noHolders,
      0, noHolders, ["mag-ignore-mods"]⟩,
    ⟨magFire, 60, 60, false, false, [⟨72101, 107, 50, 16⟩], [modMatch],
      noHolders, noHolders, noHolders, noHolders, noHolders, 0,
      noHolders, ["mag-creature-unmodded"]⟩,
    ⟨magFire, 60, 60, false, false, noHolders, noModSrc, [h186 3],
      noHolders, noHolders, noHolders, noHolders, 0, noHolders,
      ["mag-vic186"]⟩,
    ⟨magFire, 60, 60, false, false, noHolders, noModSrc,
      [⟨72001, 186, 9, 8⟩], noHolders, noHolders, noHolders, noHolders,
      0, noHolders, ["mag-vic186-unmasked"]⟩,
    ⟨magAoE15, 60, 60, false, false, noHolders, noModSrc, noHolders,
      [h160 5], noHolders, noHolders, noHolders, 0, noHolders,
      ["mag-aoe-avoid"]⟩,
    ⟨magAoE15, 60, 60, false, false, noHolders, noModSrc, noHolders,
      noHolders, noHolders, noHolders, noHolders, 0, noHolders,
      ["mag-aoe-zero"]⟩,
    ⟨magFire, 60, 60, false, false, noHolders, noModSrc, noHolders,
      [h160 9], noHolders, noHolders, noHolders, 0, noHolders,
      ["mag-aoe-ignored"]⟩,
    ⟨magAoEB, 60, 60, false, false, noHolders, noModSrc, noHolders,
      [h160 5], noHolders, noHolders, noHolders, 0, noHolders,
      ["mag-aoe-targetb"]⟩,
    ⟨magMultiAoE, 60, 60, false, false, noHolders, noModSrc, noHolders,
      [h160 5], noHolders, noHolders, noHolders, 0, noHolders,
      ["mag-aoe-multi"]⟩,
    ⟨magMultiNon, 60, 60, false, false, noHolders, noModSrc, noHolders,
      [h160 9], noHolders, noHolders, noHolders, 0, noHolders,
      ["mag-aoe-multi-non"]⟩,
    ⟨magFireMech7, 60, 60, false, false, noHolders, noModSrc, noHolders,
      noHolders, [h117 4], noHolders, noHolders, 0, noHolders,
      ["mag-mech"]⟩,
    ⟨magFireMech7, 60, 60, false, false, noHolders, noModSrc, noHolders,
      noHolders, [⟨72001, 117, 9, 9⟩], noHolders, noHolders, 0,
      noHolders, ["mag-mech-mismatch"]⟩,
    ⟨magFire, 60, 60, false, false, noHolders, noModSrc, noHolders,
      noHolders, [h117 9], noHolders, noHolders, 0, noHolders,
      ["mag-mech-zero-spell"]⟩,
    ⟨magFireDispel1, 60, 60, false, false, noHolders, noModSrc, noHolders,
      noHolders, noHolders, [h178 2], noHolders, 0, noHolders,
      ["mag-debuff"]⟩,
    ⟨magFireDispel1, 60, 60, false, false, noHolders, noModSrc, noHolders,
      noHolders, noHolders, [⟨72001, 178, 9, 2⟩], noHolders, 0,
      noHolders, ["mag-debuff-mismatch"]⟩,
    ⟨magFire, 60, 60, false, false, noHolders, noModSrc, noHolders,
      noHolders, noHolders, noHolders, [h55 6], 0, noHolders,
      ["mag-att55"]⟩,
    ⟨magFire, 60, 60, false, false, noHolders, noModSrc, noHolders,
      noHolders, noHolders, noHolders, [h55 (-3)], 0, noHolders,
      ["mag-att55-neg"]⟩,
    ⟨magAlways, 60, 60, false, false, noHolders, noModSrc, noHolders,
      noHolders, noHolders, noHolders, noHolders, 0, noHolders,
      ["mag-always"]⟩,
    ⟨magFireDispel1, 60, 60, false, false, noHolders, noModSrc, noHolders,
      noHolders, noHolders, [h178 100], noHolders, 0, noHolders,
      ["mag-clamp-lo"]⟩,
    ⟨magFire, 60, 60, false, false, noHolders, noModSrc, noHolders,
      noHolders, noHolders, noHolders, [h55 10], 0, noHolders,
      ["mag-clamp-hi"]⟩,
    ⟨magFire, 47, 60, false, true, noHolders, noModSrc, noHolders,
      noHolders, noHolders, noHolders, noHolders, 0, noHolders,
      ["mag-floor22-player"]⟩]

def magBinaryCases : List MagCase :=
  let noHolders : List HolderSpec := []
  let noModSrc : List ModSource := []
  let h22 : Int → HolderSpec := (⟨72001, 22, ·, 4⟩)
  ([(33, 71201), (12, 71202), (26, 71203), (7, 71204), (25, 71205),
    (27, 71206), (67, 71207), (22, 71208), (14, 71209)]).map
    (fun (aura, id) => ⟨mkMagBinary id aura, 60, 60, false, false,
      noHolders, noModSrc, noHolders, noHolders, noHolders, noHolders,
      noHolders, 50, [h22 100], ["mag-binary-" ++ toString aura]⟩)
  ++ [⟨magInterrupt, 60, 60, false, false, noHolders, noModSrc, noHolders,
        noHolders, noHolders, noHolders, noHolders, 50, [h22 100],
        ["mag-binary-interrupt"]⟩,
      ⟨magKnockback, 60, 60, false, false, noHolders, noModSrc, noHolders,
        noHolders, noHolders, noHolders, noHolders, 50, [h22 100],
        ["mag-binary-knockback"]⟩,
      ⟨magId26143, 60, 60, false, false, noHolders, noModSrc, noHolders,
        noHolders, noHolders, noHolders, noHolders, 50, [h22 100],
        ["mag-binary-id"]⟩,
      ⟨magId26478, 60, 60, false, false, noHolders, noModSrc, noHolders,
        noHolders, noHolders, noHolders, noHolders, 50, [h22 100],
        ["mag-binary-id2"]⟩,
      ⟨magPhysFear, 60, 60, false, false, noHolders, noModSrc, noHolders,
        noHolders, noHolders, noHolders, noHolders, 50, [h22 100],
        ["mag-binary-phys"]⟩,
      ⟨mkMeleeFear 71210, 60, 60, false, false, noHolders, noModSrc,
        noHolders, noHolders, noHolders, noHolders, noHolders, 50,
        [h22 100], ["mag-binary-melee"]⟩,
      ⟨magFire, 60, 60, false, false, noHolders, noModSrc, noHolders,
        noHolders, noHolders, noHolders, noHolders, 50, [h22 100],
        ["mag-binary-control"]⟩]

def magBinaryExtra : List MagCase :=
  let noHolders : List HolderSpec := []
  let noModSrc : List ModSource := []
  let h22 : Int → HolderSpec := (⟨72001, 22, ·, 4⟩)
  [⟨mkMagBinary 71211 7, 60, 60, false, false, noHolders, noModSrc,
      noHolders, noHolders, noHolders, noHolders, noHolders, 100,
      noHolders, ["mag-binary-scale60"]⟩,
    -- NOTE: caster level 30 with res 100 is a genuine Rat-vs-f32
    -- truncation knife-edge (Lean 4800, f32 pipeline 4799: `0.15/30`
    -- rounds up, pushing `(1 - r) * 96` just below 48.0); excluded per
    -- the knife-edge policy, level 20 pins the same scaling branch.
    ⟨mkMagBinary 71212 7, 20, 20, false, false, noHolders, noModSrc,
      noHolders, noHolders, noHolders, noHolders, noHolders, 100,
      noHolders, ["mag-binary-scale20"]⟩,
    ⟨mkMagBinary 71213 7, 1, 1, false, false, noHolders, noModSrc,
      noHolders, noHolders, noHolders, noHolders, noHolders, 100,
      noHolders, ["mag-binary-scale1"]⟩,
    ⟨mkMagBinary 71214 7, 57, 60, false, true, noHolders, noModSrc,
      noHolders, noHolders, noHolders, noHolders, noHolders, 50,
      [h22 100], ["mag-binary-pvp"]⟩,
    ⟨mkMagBinary 71215 7, 52, 60, false, false, noHolders, noModSrc,
      noHolders, noHolders, noHolders, noHolders, noHolders, -75,
      noHolders, ["mag-binary-vuln"]⟩,
    ⟨mkMagBinary 71216 7, 60, 60, false, false, noHolders, noModSrc,
      noHolders, noHolders, noHolders, noHolders, noHolders, -225,
      noHolders, ["mag-binary-clamphi"]⟩,
    ⟨mkMagBinary 71217 7, 50, 60, false, false, noHolders, noModSrc,
      noHolders, noHolders, noHolders, noHolders, noHolders, 300,
      noHolders, ["mag-binary-clamplo"]⟩,
    ⟨mkMagBinary 71218 7, 60, 60, false, false, noHolders, noModSrc,
      noHolders, noHolders, noHolders, noHolders, noHolders, 0,
      noHolders, ["mag-binary-zerores"]⟩,
    ⟨mkMagBinary 71219 7, 60, 60, true, false,
      [⟨72101, 107, 5, 16⟩], [modMatch], noHolders, noHolders, noHolders,
      noHolders, noHolders, 50, noHolders, ["mag-binary-r50-mods"]⟩]

def magPayloads : List (String × String × String × List String) :=
  (magCases ++ magBinaryCases ++ magBinaryExtra).map magPayload

/-! ## `spell_crit_pct` (CBT-11) -/

def magIgnore : CombatSpell := mkMag 71020 2 0 0 0 0x20000000 0 0 [dmg6]

/-- JEF-505 shared extraction: the school bit from the spell's
school index. -/
def critSchoolBit (spell : CombatSpell) : Nat := 2 ^ spell.school

/-- JEF-505 shared extraction: unmasked 57 sum from caster holders. -/
def critAura57 (crit57 : List HolderSpec) : Int :=
  (crit57.filter (·.aura = 57)).foldl
    (fun acc h => acc + h.amount) 0

/-- JEF-505 shared extraction: school-masked 71 sum from caster
holders. -/
def critAura71 (spell : CombatSpell) (crit71 : List HolderSpec) : Int :=
  (crit71.filter (fun h => h.aura = 71
    && (h.misc.toNat &&& critSchoolBit spell) ≠ 0)).foldl
    (fun acc h => acc + h.amount) 0

/-- JEF-505 shared extraction: raw school-masked 179 victim sum.
The positivity drop lives inside `rustSpellCritPercent` (via the
`isPositive` input, custom&4 dispatch convention), so the golden
`victim179` key pins the installed sum while the chance pins the
gate. -/
def critVictim179 (spell : CombatSpell)
    (victim179 : List HolderSpec) : Int :=
  (victim179.filter (fun h => h.aura = 179
    && (h.misc.toNat &&& critSchoolBit spell) ≠ 0)).foldl
    (fun acc h => acc + h.amount) 0

/-- JEF-505 shared extraction: frozen reads frost stun/root holders
(12/26); the harness inserts Frost-school entries for those srcs so
the Rust live scan agrees. Non-stun holders never freeze on either
side. -/
def critFrozen (frozenHeld : List HolderSpec) : Bool :=
  frozenHeld.any (fun h => h.aura = 12 || h.aura == 26)

/-- JEF-505 shared extraction: Shatter total over family-matched
override-script ranks. Shatter srcs ride the case's mod-source list
(family set, affect 0 — mod sums ignore them since no mod holder
references those srcs); the harness installs the same entries, so
the Rust family match agrees. -/
def critShatter (spell : CombatSpell) (shatter : List HolderSpec)
    (sources : List ModSource) (frozen : Bool) : Rat :=
  if !frozen then (0 : Rat)
  else (shatter.filter (fun h => h.aura = 112
    && ((sources.find? (·.id == h.src)).getD ⟨0, 0, 0⟩).family
      == spell.family)).foldl
    (fun acc h => acc + shatterBonus h.misc.toNat true) (0 : Rat)

structure CritCase where
  spell : CombatSpell
  casterPlayer : Bool
  classId : Nat
  intellect : Rat
  level : Nat
  modHolders : List HolderSpec
  modSources : List ModSource
  crit57 : List HolderSpec
  crit71 : List HolderSpec
  victim179 : List HolderSpec
  shatter : List HolderSpec
  frozenHeld : List HolderSpec
  pins : List String

def critPayload (c : CritCase)
    : (String × String × String × List String) :=
  let mods := modSums c.spell 7 c.modHolders c.modSources
  let fromInt := spellCritFromIntellect c.casterPlayer c.classId
    c.intellect c.level
  let aura57 := critAura57 c.crit57
  let aura71 := critAura71 c.spell c.crit71
  let victim179 := critVictim179 c.spell c.victim179
  let frozen := critFrozen c.frozenHeld
  let shatter := critShatter c.spell c.shatter c.modSources frozen
  let isPositive := c.spell.custom &&& 4 ≠ 0
  let ignores := c.spell.ex3 &&& 0x20000000 ≠ 0
  let crit := rustSpellCritPercent c.casterPlayer ignores mods
    fromInt aura57 aura71 victim179 isPositive shatter
  ("spell_crit_pct",
    jObj [("spell", jSpellEcho c.spell),
      ("caster_player", jBool c.casterPlayer),
      ("class_id", toString c.classId),
      ("intellect", jRat c.intellect),
      ("level", toString c.level),
      ("mod_holders", jHolders c.modHolders),
      ("mod_sources", jArr (c.modSources.map jModSource)),
      ("crit57_holders", jHolders c.crit57),
      ("crit71_holders", jHolders c.crit71),
      ("victim179_holders", jHolders c.victim179),
      ("shatter_holders", jHolders c.shatter),
      ("frozen_holders", jHolders c.frozenHeld)],
    jObj [("crit", jRat crit), ("from_intellect", jRat fromInt),
      ("mod_flat", toString mods.totalFlat),
      ("mod_pct", toString mods.totalPct),
      ("aura57", toString aura57),
      ("aura71", toString aura71),
      ("victim179", toString victim179),
      ("shatter", jRat shatter),
      ("class_idx", toString (Nat.min c.classId 11))],
    c.pins)

/-- JEF-505: positive test spell (custom 4) for the 179 gate pin. -/
def magPositiveFire : CombatSpell :=
  ⟨71021, .magic, 2, 0, 0, 0, 0, 0, 0, 0, 8, 1, 4, 0, [dmg6]⟩

def critCases : List CritCase :=
  let noHolders : List HolderSpec := []
  let noModSrc : List ModSource := []
  let h57 : Int → HolderSpec := (⟨72001, 57, ·, 0⟩)
  let h71 : Int → Int → HolderSpec := fun a m => ⟨72002, 71, a, m⟩
  let h179 : Int → Int → HolderSpec := fun a m => ⟨72201, 179, a, m⟩
  let hscript : Int → HolderSpec := (⟨72301, 112, 0, ·⟩)
  let hstun : HolderSpec := ⟨72401, 12, 0, 0⟩
  let hdecoy : HolderSpec := ⟨72402, 57, 0, 0⟩
  let shatterSrc : ModSource := ⟨72301, 8, 0⟩
  let shatterSrcOff : ModSource := ⟨72302, 9, 0⟩
  let classes := [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]
  (classes.map fun cls =>
    ⟨magFire, true, cls, 300, 60, noHolders, noModSrc, noHolders,
      noHolders, noHolders, noHolders, noHolders,
      ["crit-class-" ++ toString cls]⟩)
  ++ [⟨magFire, true, 12, 300, 60, noHolders, noModSrc, noHolders,
        noHolders, noHolders, noHolders, noHolders,
        ["crit-class-clamp12"]⟩,
      ⟨magFire, true, 255, 300, 60, noHolders, noModSrc, noHolders,
        noHolders, noHolders, noHolders, noHolders,
        ["crit-class-clamp255"]⟩,
      ⟨magFire, false, 0, 0, 60, noHolders, noModSrc, noHolders,
        noHolders, noHolders, noHolders, noHolders,
        ["crit-creature"]⟩,
      ⟨magFire, false, 0, 0, 60, [⟨72101, 107, 5, 7⟩], [modMatch],
        [h57 2], noHolders, noHolders, noHolders, noHolders,
        ["crit-creature-modsskip"]⟩,
      ⟨magFire, true, 0, -5, 60, noHolders, noModSrc, noHolders,
        noHolders, noHolders, noHolders, noHolders,
        ["crit-floor-neg"]⟩,
      ⟨magFire, true, 0, 5, 60, noHolders, noModSrc, noHolders,
        noHolders, noHolders, noHolders, noHolders,
        ["crit-floor-pos"]⟩,
      ⟨magFire, true, 2, 100, 1, noHolders, noModSrc, noHolders,
        noHolders, noHolders, noHolders, noHolders,
        ["crit-level1"]⟩,
      ⟨magFire, true, 2, 100, 60, noHolders, noModSrc, noHolders,
        noHolders, noHolders, noHolders, noHolders,
        ["crit-level60"]⟩,
      ⟨magFire, true, 8, 200, 60, [⟨72101, 107, 3, 7⟩], [modMatch],
        noHolders, noHolders, noHolders, noHolders, noHolders,
        ["crit-mods-flat"]⟩,
      ⟨magFire, true, 8, 200, 60, [⟨72101, 108, 20, 7⟩], [modMatch],
        noHolders, noHolders, noHolders, noHolders, noHolders,
        ["crit-mods-pct"]⟩,
      ⟨magIgnore, true, 8, 200, 60, [⟨72101, 107, 3, 7⟩], [modMatch],
        noHolders, noHolders, noHolders, noHolders, noHolders,
        ["crit-mods-ignore"]⟩,
      ⟨magFire, true, 8, 200, 60, [⟨72101, 107, 3, 16⟩], [modMatch],
        noHolders, noHolders, noHolders, noHolders, noHolders,
        ["crit-mods-decoy-op"]⟩,
      ⟨magFire, true, 8, 200, 60, noHolders, noModSrc, [h57 4],
        noHolders, noHolders, noHolders, noHolders,
        ["crit-aura57"]⟩,
      -- JEF-505: the melee-crit aura 52 no longer feeds the store.
      ⟨magFire, true, 8, 200, 60, noHolders, noModSrc,
        [⟨72001, 52, 10, 0⟩], noHolders, noHolders, noHolders,
        noHolders, ["crit-ignores-52"]⟩,
      ⟨magFire, true, 0, 0, 60, noHolders, noModSrc, [h57 (-3)],
        noHolders, noHolders, noHolders, noHolders,
        ["crit-negfinal"]⟩,
      -- JEF-505: 71 lands on the fire mask only (frost decoy
      -- excluded).
      ⟨magFire, true, 8, 200, 60, noHolders, noModSrc, noHolders,
        [h71 6 4, h71 100 16], noHolders, noHolders, noHolders,
        ["crit-aura71"]⟩,
      -- JEF-505: 179 victim flat on a non-positive spell.
      ⟨magFire, true, 8, 200, 60, noHolders, noModSrc, noHolders,
        noHolders, [h179 7 4], noHolders, noHolders,
        ["crit-victim179"]⟩,
      -- JEF-505: positive spells drop the 179 term.
      ⟨magPositiveFire, true, 8, 200, 60, noHolders, noModSrc,
        noHolders, noHolders, [h179 7 4], noHolders, noHolders,
        ["crit-positive-drops-179"]⟩,
      -- JEF-505: Shatter rank 2 (+20) on a frozen victim.
      ⟨magFire, true, 8, 200, 60, noHolders, [shatterSrc],
        noHolders, noHolders, noHolders, [hscript 910], [hstun],
        ["crit-shatter"]⟩,
      -- JEF-505: same script with no frozen holder pays nothing.
      ⟨magFire, true, 8, 200, 60, noHolders, [shatterSrc],
        noHolders, noHolders, noHolders, [hscript 910], noHolders,
        ["crit-shatter-unfrozen"]⟩,
      -- JEF-505: family mismatch pays nothing.
      ⟨magFire, true, 8, 200, 60, noHolders, [shatterSrcOff],
        noHolders, noHolders, noHolders,
        [⟨72302, 112, 0, 910⟩], [hstun],
        ["crit-shatter-mismatch"]⟩,
      -- JEF-505: a non-stun frozen-list holder never freezes.
      ⟨magFire, true, 8, 200, 60, noHolders, [shatterSrc],
        noHolders, noHolders, noHolders, [hscript 910], [hdecoy],
        ["crit-shatter-decoy"]⟩]

def critPayloads : List (String × String × String × List String) :=
  critCases.map critPayload

/-! ## `damage_crit` (CBT-11 roll) -/

def magBinaryIgnore : CombatSpell :=
  ⟨71230, .magic, 2, 0, 0, 0x20000000, 0, 0, 0, 0, 8, 1, 0, 0,
    [eff 6 7 6 0]⟩
def magBinaryCantCrit : CombatSpell :=
  ⟨71231, .magic, 2, 0, 0, 0x20000000, 0, 0, 0, 0, 8, 1, 0, 0,
    [eff 6 7 6 0]⟩

structure DmgCritCase where
  spell : CombatSpell
  casterPlayer : Bool
  classId : Nat
  intellect : Rat
  level : Nat
  baseDamage : Int
  isDot : Bool
  mod7 : List HolderSpec
  mod7src : List ModSource
  mod15 : List HolderSpec
  mod15src : List ModSource
  crit57 : List HolderSpec
  crit71 : List HolderSpec
  victim179 : List HolderSpec
  shatter : List HolderSpec
  frozenHeld : List HolderSpec
  coinLo : Rat
  coinHi : Rat
  pins : List String

def dmgCritPayload (c : DmgCritCase)
    : (String × String × String × List String) :=
  let mods7 := modSums c.spell 7 c.mod7 c.mod7src
  let mods15 := modSums c.spell 15 c.mod15 c.mod15src
  let fromInt := spellCritFromIntellect c.casterPlayer c.classId
    c.intellect c.level
  let aura57 := critAura57 c.crit57
  let aura71 := critAura71 c.spell c.crit71
  let victim179 := critVictim179 c.spell c.victim179
  let frozen := critFrozen c.frozenHeld
  let sources := c.mod7src ++ c.mod15src
  let shatter := critShatter c.spell c.shatter sources frozen
  let isPositive := c.spell.custom &&& 4 ≠ 0
  let ignores := c.spell.ex3 &&& 0x20000000 ≠ 0
  let cantCrit := c.spell.ex2 &&& 0x20000000 ≠ 0
  let chance := rustSpellCritPercent c.casterPlayer ignores mods7
    fromInt aura57 aura71 victim179 isPositive shatter
  -- The roll is the interval ceiling: yes-vectors pin `coinHi < chance`
  -- (every coin in `[lo, hi)` crits), no-vectors `coinLo >= chance`,
  -- gate-blocked vectors false at any roll. The verifier enforces this.
  -- JEF-341: CANT_CRIT gates the roll; IGNORE_MODS still rolls.
  let crit := damageSpellCrit c.isDot c.spell.dmg cantCrit
    (c.baseDamage > 0) chance c.coinHi
  let bonus := spellModApply ((c.baseDamage : Rat) / 2)
    mods15.totalFlat mods15.totalPct
  let delta : Rat := c.baseDamage + (if crit then bonus else 0)
  ("damage_crit",
    jObj [("spell", jSpellEcho c.spell),
      ("caster_player", jBool c.casterPlayer),
      ("class_id", toString c.classId),
      ("intellect", jRat c.intellect),
      ("level", toString c.level),
      ("base_damage", toString c.baseDamage),
      ("is_dot", jBool c.isDot),
      ("mod7_holders", jHolders c.mod7),
      ("mod7_sources", jArr (c.mod7src.map jModSource)),
      ("mod15_holders", jHolders c.mod15),
      ("mod15_sources", jArr (c.mod15src.map jModSource)),
      ("crit57_holders", jHolders c.crit57),
      ("crit71_holders", jHolders c.crit71),
      ("victim179_holders", jHolders c.victim179),
      ("shatter_holders", jHolders c.shatter),
      ("frozen_holders", jHolders c.frozenHeld),
      ("coin_lo", jRat c.coinLo), ("coin_hi", jRat c.coinHi)],
    jObj [("crit", jBool crit), ("chance", jRat chance),
      ("delta", jRat delta), ("from_intellect", jRat fromInt),
      ("mod7_flat", toString mods7.totalFlat),
      ("mod7_pct", toString mods7.totalPct),
      ("mod15_flat", toString mods15.totalFlat),
      ("mod15_pct", toString mods15.totalPct),
      ("aura57", toString aura57),
      ("aura71", toString aura71),
      ("victim179", toString victim179),
      ("shatter", jRat shatter)],
    c.pins)

def dmgCritCases : List DmgCritCase :=
  let noHolders : List HolderSpec := []
  let noModSrc : List ModSource := []
  let h57 : Int → HolderSpec := (⟨72001, 57, ·, 0⟩)
  let h71 : Int → Int → HolderSpec := fun a m => ⟨72002, 71, a, m⟩
  let h179 : Int → Int → HolderSpec := fun a m => ⟨72201, 179, a, m⟩
  let hscript : Int → HolderSpec := (⟨72301, 112, 0, ·⟩)
  let hstun : HolderSpec := ⟨72401, 12, 0, 0⟩
  let shatterSrc : ModSource := ⟨72301, 8, 0⟩
  let fear := mkMagBinary 71232 7
  [⟨fear, true, 8, 200, 60, 100, true, noHolders, noModSrc,
      noHolders, noModSrc, noHolders, noHolders, noHolders,
      noHolders, noHolders, 0, 100, ["dc-gates-dot"]⟩,
    ⟨mkMeleeFear 71233, true, 8, 200, 60, 100, false, noHolders,
      noModSrc, noHolders, noModSrc, noHolders, noHolders,
      noHolders, noHolders, noHolders, 0, 100,
      ["dc-gates-melee"]⟩,
    ⟨magBinaryIgnore, true, 8, 200, 60, 100, false, noHolders,
      noModSrc, noHolders, noModSrc, noHolders, noHolders,
      noHolders, noHolders, noHolders, 0, 100,
      ["dc-gates-ignores"]⟩,
    ⟨fear, true, 8, 200, 60, 0, false, noHolders, noModSrc,
      noHolders, noModSrc, noHolders, noHolders, noHolders,
      noHolders, noHolders, 0, 100, ["dc-gates-base0"]⟩,
    ⟨fear, true, 8, 200, 60, 100, false, noHolders, noModSrc,
      noHolders, noModSrc, noHolders, noHolders, noHolders,
      noHolders, noHolders, 0, 7, ["dc-roll-yes"]⟩,
    ⟨fear, true, 8, 200, 60, 100, false, noHolders, noModSrc,
      noHolders, noModSrc, noHolders, noHolders, noHolders,
      noHolders, noHolders, 8, 100, ["dc-roll-no"]⟩,
    ⟨fear, true, 8, 200, 60, 100, false, noHolders, noModSrc,
      [⟨72101, 107, 10, 15⟩], [modMatch], noHolders, noHolders,
      noHolders, noHolders, noHolders, 0, 7,
      ["dc-bonus-flat"]⟩,
    ⟨fear, true, 8, 200, 60, 100, false, noHolders, noModSrc,
      [⟨72101, 108, 50, 15⟩], [modMatch], noHolders, noHolders,
      noHolders, noHolders, noHolders, 0, 7,
      ["dc-bonus-pct"]⟩,
    ⟨fear, true, 8, 200, 60, 100, false, noHolders, noModSrc,
      noHolders, noModSrc, [h57 10], noHolders, noHolders,
      noHolders, noHolders, 17, 69 / 4,
      ["dc-chance-57"]⟩,
    -- JEF-505: 71 lands on the fire mask only.
    ⟨fear, true, 8, 200, 60, 100, false, noHolders, noModSrc,
      noHolders, noModSrc, noHolders, [h71 6 4, h71 100 16],
      noHolders, noHolders, noHolders, 8, 13,
      ["dc-chance-71"]⟩,
    -- JEF-505: 179 victim flat on a non-positive spell.
    ⟨fear, true, 8, 200, 60, 100, false, noHolders, noModSrc,
      noHolders, noModSrc, noHolders, noHolders, [h179 7 4],
      noHolders, noHolders, 8, 14,
      ["dc-victim179"]⟩,
    -- JEF-505: Shatter rank 2 (+20) on a frozen victim.
    ⟨fear, true, 8, 200, 60, 100, false, noHolders, [shatterSrc],
      noHolders, noModSrc, noHolders, noHolders, noHolders,
      [hscript 910], [hstun], 8, 27,
      ["dc-shatter"]⟩,
    ⟨fear, false, 0, 0, 60, 100, false, noHolders, noModSrc,
      noHolders, noModSrc, noHolders, noHolders, noHolders,
      noHolders, noHolders, 0, 19 / 4,
      ["dc-creature"]⟩,
    ⟨magBinaryCantCrit, true, 8, 200, 60, 100, false, noHolders,
      noModSrc, noHolders, noModSrc, noHolders, noHolders,
      noHolders, noHolders, noHolders, 0, 7,
      ["dc-cantcrit-unchecked"]⟩,
    ⟨fear, true, 8, 200, 60, 100, false, [⟨72101, 107, -20, 7⟩],
      [modMatch], noHolders, noModSrc, noHolders, noHolders,
      noHolders, noHolders, noHolders, 0, 100,
      ["dc-chance-neg"]⟩,
    ⟨fear, true, 8, 200, 60, 100, false, [⟨72101, 107, 3, 7⟩],
      [modMatch], noHolders, noModSrc, noHolders, noHolders,
      noHolders, noHolders, noHolders, 10, 41 / 4,
      ["dc-mods7-flat-yes"]⟩,
    ⟨fear, true, 2, 100, 1, 100, false, noHolders, noModSrc,
      noHolders, noModSrc, noHolders, noHolders, noHolders,
      noHolders, noHolders, 19 / 2, 10,
      ["dc-level1"]⟩]

def dmgCritPayloads
    : List (String × String × String × List String) :=
  dmgCritCases.map dmgCritPayload

/-! ## `resist_damage` (CBT-8/9) -/

def magFireIgnore : CombatSpell :=
  mkMag 71021 2 0 0 0x20000000 0 0 0 [dmg6]
def magFireIgnoreResist : CombatSpell :=
  ⟨71022, .magic, 2, 0, 0, 0, 0x20000000, 0x1, 0, 0, 8, 1, 0, 0,
    [dmg6]⟩
def magDotExempt : CombatSpell :=
  ⟨23461, .magic, 2, 0, 0, 0, 0x20000000, 0, 0, 0, 8, 1, 0, 0,
    [dmg6]⟩

structure ResistCase where
  spell : CombatSpell
  casterLvl : Nat
  victLvl : Nat
  victPlayer : Bool
  resField : Int
  res22 : List HolderSpec
  pen123 : List HolderSpec
  baseDamage : Int
  isDot : Bool
  roll : Nat
  pins : List String

def resistPayload (c : ResistCase)
    : (String × String × String × List String) :=
  let res22Sum := maskedResistSum c.spell.school c.res22
  let penSum := maskedPenSum c.spell.school c.pen123
  let casterSkillMax := Nat.max (c.casterLvl * 5) 100
  -- The damage path passes `innate_resists = true` (damage.rs).
  let res := spellResistChance (c.resField + res22Sum) penSum
    casterSkillMax c.casterLvl true c.victPlayer
    ((c.victLvl : Int) - (c.casterLvl : Int))
  -- `school_damage` resist gates (damage.rs:1208-1215), emitter-side:
  -- the Lean model covers the roll, not the gates. Skip vectors carry
  -- a counterfactual in-nonzero-bucket roll (verifier-enforced), so a
  -- broken gate fails the delta loudly.
  let binary := spellIsBinary c.spell.dmg c.spell.school c.spell.id
    c.spell.effects
  let proceeds : Bool :=
    ((!binary && c.spell.ex4 &&& 0x1 = 0 && c.spell.school ≠ 0)
      || res < 0) && c.baseDamage > 0
  let mult := if proceeds then
    partialResistOutcome res c.isDot c.spell.id c.roll else 0
  let resisted : Rat := (c.baseDamage : Rat) * mult
  let delta : Rat := (c.baseDamage : Rat) - resisted
  let pct0 := (if res < 0 then -res else res) * 100
  let pct := if c.isDot && !isDotFullResistId c.spell.id then pct0 / 10
    else pct0
  let idx := partialResistIndex pct
  let prev := partialResistRow (idx - 1)
  let next := partialResistRow idx
  let coeff : Rat := (pct - prev.chance)
    / ((next.chance : Rat) - (prev.chance : Rat))
  let e75 := resistInterp prev.r100 next.r100 coeff
    + resistInterp prev.r75 next.r75 coeff
  let e50 := e75 + resistInterp prev.r50 next.r50 coeff
  let e25 := e50 + resistInterp prev.r25 next.r25 coeff
  ("resist_damage",
    jObj [("spell", jSpellEcho c.spell),
      ("caster_lvl", toString c.casterLvl),
      ("vict_lvl", toString c.victLvl),
      ("vict_player", jBool c.victPlayer),
      ("res_field", toString c.resField),
      ("res22_holders", jHolders c.res22),
      ("pen123_holders", jHolders c.pen123),
      ("base_damage", toString c.baseDamage),
      ("is_dot", jBool c.isDot), ("roll", toString c.roll)],
    jObj [("resist", jRat res), ("idx", toString idx),
      ("multiplier", jRat mult), ("resisted", jRat resisted),
      ("delta", jRat delta), ("proceeds", jBool proceeds),
      ("victim_res", toString (c.resField + res22Sum)),
      ("e75", jRat e75), ("e50", jRat e50), ("e25", jRat e25)],
    c.pins)

def resistCases : List ResistCase :=
  let noHolders : List HolderSpec := []
  let h22 : Int → HolderSpec := (⟨72001, 22, ·, 4⟩)
  let h123 : Int → HolderSpec := (⟨72201, 123, ·, 4⟩)
  let fire := magFireIgnore
  [⟨fire, 60, 60, false, 0, noHolders, noHolders, 100, false, 50,
      ["rd-zero"]⟩,
    ⟨fire, 57, 60, false, 0, noHolders, noHolders, 100, false, 0,
      ["rd-innate-hi"]⟩,
    ⟨fire, 57, 60, false, 0, noHolders, noHolders, 100, false, 50,
      ["rd-innate-zero"]⟩,
    -- Negative level diff: bump `trunc(-22.857) = -22` (toward zero;
    -- floor would give `-23` and a different bucket), `c2 = 23 - 22 = 1`.
    ⟨fire, 60, 57, false, 23, noHolders, noHolders, 100, false, 0,
      ["rd-innate-neg"]⟩,
    ⟨fire, 57, 60, true, 0, noHolders, noHolders, 100, false, 50,
      ["rd-player-noinnate"]⟩,
    ⟨fire, 60, 60, false, -75, noHolders, noHolders, 100, false, 10,
      ["rd-vuln"]⟩,
    ⟨fire, 60, 60, false, -225, noHolders, noHolders, 100, false, 50,
      ["rd-vuln-clamp"]⟩,
    ⟨fire, 60, 60, false, 400, noHolders, noHolders, 100, false, 90,
      ["rd-clamp-hi"]⟩,
    ⟨fire, 60, 60, false, 184, noHolders, noHolders, 100, true, 3,
      ["rd-dot-tenth"]⟩,
    ⟨magDotExempt, 60, 60, false, 184, noHolders, noHolders, 100, true,
      40, ["rd-dot-exempt"]⟩,
    ⟨fire, 60, 60, false, 184, noHolders, noHolders, 100, false, 9,
      ["rd-bucket-75"]⟩,
    ⟨fire, 60, 60, false, 184, noHolders, noHolders, 100, false, 40,
      ["rd-bucket-50"]⟩,
    ⟨fire, 60, 60, false, 184, noHolders, noHolders, 100, false, 80,
      ["rd-bucket-25"]⟩,
    ⟨fire, 60, 60, false, 184, noHolders, noHolders, 100, false, 96,
      ["rd-bucket-0"]⟩,
    ⟨fire, 60, 60, false, 196, noHolders, noHolders, 100, false, 12,
      ["rd-interp-75"]⟩,
    ⟨fire, 60, 60, false, 196, noHolders, noHolders, 100, false, 97,
      ["rd-interp-0"]⟩,
    ⟨magBinaryIgnore, 60, 60, false, 184, noHolders, noHolders, 100,
      false, 9, ["rd-binary-skip"]⟩,
    ⟨magFireIgnoreResist, 60, 60, false, 184, noHolders, noHolders, 100,
      false, 9, ["rd-ex4-skip"]⟩,
    ⟨magBinaryIgnore, 60, 60, false, -75, noHolders, noHolders, 100,
      false, 10, ["rd-binary-vuln"]⟩,
    -- Masked +22 stack on top of the field (fire mask 4).
    ⟨fire, 60, 60, false, 100, [h22 84], noHolders, 100, false, 40,
      ["rd-masked22"]⟩,
    -- Penetration -50 on a 234 field reads the screened 184 total
    -- (same outcome as `rd-masked22`).
    ⟨fire, 60, 60, false, 234, noHolders, [h123 (-50)], 100, false,
      40, ["rd-pen"]⟩,
    -- A wrong-mask 123 decoy (frost mask 16, -999) must not count:
    -- same screened 184 total as `rd-pen`.
    ⟨fire, 60, 60, false, 234, noHolders,
      [h123 (-50), ⟨72202, 123, -999, 16⟩], 100, false, 40,
      ["rd-pen-masked"]⟩,
    -- Penetration-driven negative (10 - 20) zeroes: the 1.9 floor
    -- arm, same outcome as `rd-zero`.
    ⟨fire, 60, 60, false, 10, noHolders, [h123 (-20)], 100, false,
      50, ["rd-pen-zero"]⟩,
    -- Penetration into vulnerability (-50 - 25 = -75): same -1/4
    -- amplification as `rd-vuln`.
    ⟨fire, 60, 60, false, -50, noHolders, [h123 (-25)], 100, false,
      10, ["rd-pen-vuln"]⟩]

def resistPayloads
    : List (String × String × String × List String) :=
  resistCases.map resistPayload

/-! ## `pushback` (CBT-14) -/

/-- The in-flight cast's spell, as the interference path reads it:
id (store lookup), mod-matching family/flags, the ignores bit, and
the interrupt flags. Effects/damage fields are unread there. -/
structure CastEcho where
  id : Nat
  ex3 : Nat
  family : Nat
  famflags : Nat
  intr : Nat

def jCastEcho (s : CastEcho) : String :=
  jObj [("id", toString s.id), ("ex3", toString s.ex3),
    ("family", toString s.family), ("famflags", toString s.famflags),
    ("intr", toString s.intr)]

def castPlain : CastEcho := ⟨73001, 0, 8, 1, 0x02⟩
def castIgnore : CastEcho := ⟨73002, 0x20000000, 8, 1, 0x02⟩
def castCancel : CastEcho := ⟨73003, 0, 8, 1, 0x10⟩
def castNoPush : CastEcho := ⟨73004, 0, 8, 1, 0x00⟩
def castCancelOrder : CastEcho := ⟨73005, 0, 8, 1, 0x12⟩

structure PushbackCase where
  castSpell : CastEcho
  victPlayer : Bool
  modHolders : List HolderSpec
  modSources : List ModSource
  pb149 : List HolderSpec
  roll : Nat
  pins : List String

def pushbackPayload (c : PushbackCase)
    : (String × String × String × List String) :=
  -- modSums over a phantom spell carrying the cast's match fields.
  let phantom : CombatSpell :=
    ⟨c.castSpell.id, .magic, 2, 0, 0, 0, c.castSpell.ex3, 0, 0, 0,
      c.castSpell.family, c.castSpell.famflags, 0, 0, []⟩
  let mods := modSums phantom 9 c.modHolders c.modSources
  let sum149 : Int := (c.pb149.filter (·.aura = 149)).foldl
    (fun acc h => acc + h.amount) 0
  let ignores := c.castSpell.ex3 &&& 0x20000000 ≠ 0
  let chance := pushbackResistChance c.victPlayer ignores mods sum149
  -- `delay_spell_at_damage` gates (cast.rs:1378-1410), emitter-side:
  -- the Lean model covers the resist roll, not the gates. Gate-pin
  -- vectors carry a counterfactual would-delay roll (verifier-enforced).
  let cancels := c.castSpell.intr &&& 0x10 ≠ 0
  let pushable := c.castSpell.intr &&& 0x02 ≠ 0
  let resisted := pushbackResisted chance c.roll
  let delayed : Bool :=
    c.victPlayer && !cancels && pushable && !resisted
  let castPresent : Bool := c.victPlayer && !cancels || !c.victPlayer
  ("pushback",
    jObj [("cast_spell", jCastEcho c.castSpell),
      ("vict_player", jBool c.victPlayer),
      ("mod_holders", jHolders c.modHolders),
      ("mod_sources", jArr (c.modSources.map jModSource)),
      ("pb149_holders", jHolders c.pb149),
      ("roll", toString c.roll)],
    jObj [("chance", toString chance), ("resisted", jBool resisted),
      ("delayed", jBool delayed),
      ("cast_present", jBool castPresent),
      ("mod_flat", toString mods.totalFlat),
      ("mod_pct", toString mods.totalPct),
      ("aura149", toString sum149)],
    c.pins)

def pushbackCases : List PushbackCase :=
  let noHolders : List HolderSpec := []
  let noModSrc : List ModSource := []
  let h149 : Int → HolderSpec := (⟨72001, 149, ·, 0⟩)
  [⟨castPlain, true, noHolders, noModSrc, noHolders, 0,
      ["pb-base"]⟩,
    ⟨castPlain, true, noHolders, noModSrc, [h149 30], 29,
      ["pb-149-resist"]⟩,
    ⟨castPlain, true, noHolders, noModSrc, [h149 30], 30,
      ["pb-149-delay"]⟩,
    ⟨castPlain, true, [⟨72101, 107, 20, 9⟩], [modMatch], noHolders,
      19, ["pb-flat-resist"]⟩,
    ⟨castPlain, true, [⟨72101, 107, 20, 9⟩], [modMatch], noHolders,
      20, ["pb-flat-delay"]⟩,
    ⟨castPlain, true, [⟨72101, 108, 50, 9⟩], [modMatch], noHolders,
      49, ["pb-pct-resist"]⟩,
    ⟨castPlain, true, [⟨72101, 108, 50, 9⟩], [modMatch], noHolders,
      50, ["pb-pct-delay"]⟩,
    ⟨castPlain, true, [⟨72101, 107, 1, 9⟩, ⟨72101, 108, 33, 9⟩],
      [modMatch], noHolders, 33, ["pb-trunc"]⟩,
    ⟨castPlain, true, noHolders, noModSrc, [h149 150], 99,
      ["pb-always"]⟩,
    ⟨castIgnore, true, [⟨72101, 107, 20, 9⟩], [modMatch], noHolders,
      0, ["pb-ignore"]⟩,
    ⟨castPlain, false, noHolders, noModSrc, noHolders, 99,
      ["pb-creature"]⟩,
    ⟨castCancel, true, noHolders, noModSrc, noHolders, 99,
      ["pb-cancel"]⟩,
    ⟨castNoPush, true, noHolders, noModSrc, noHolders, 99,
      ["pb-nopush"]⟩,
    ⟨castCancelOrder, true, noHolders, noModSrc, noHolders, 99,
      ["pb-cancel-order"]⟩]

def pushbackPayloads
    : List (String × String × String × List String) :=
  pushbackCases.map pushbackPayload

/-! ## `dispatch` (CBT-5/6/10) -/

def spellMissByte : SpellMiss → Nat
  | .none => 0 | .miss => 1 | .resist => 2 | .dodge => 3
  | .parry => 4 | .block => 5 | .evade => 6 | .immune => 7
  | .reflect => 11

def dispMeleeVerdict (c : OutCase) : SpellMiss :=
  let (inp, _, _, _, _, _, _) := outModel c
  meleeSpellOutcome inp c.roll ((c.coinLo + c.coinHi) / 2)

def dispFire : CombatSpell :=
  ⟨71401, .magic, 2, 0, 0, 0, 0, 0, 0, 0, 8, 1, 2, 0,
    [eff 2 0 25 0]⟩
def dispFirePos : CombatSpell :=
  ⟨71402, .magic, 2, 0, 0, 0, 0, 0, 0, 0, 8, 1, 4, 0,
    [eff 2 0 25 0]⟩
def dispFireMech7 : CombatSpell :=
  ⟨71403, .magic, 2, 0, 0, 0, 0, 0, 7, 0, 8, 1, 2, 0,
    [eff 2 0 25 0]⟩
def dispFireNoImm : CombatSpell :=
  ⟨71404, .magic, 2, 0x20000000, 0, 0, 0, 0, 0, 0, 8, 1, 2, 0,
    [eff 2 0 25 0]⟩
def dispMelee : CombatSpell :=
  ⟨71405, .melee, 2, 0, 0, 0, 0, 0, 0, 0, 8, 1, 2, 0,
    [eff 2 0 25 0]⟩
def dispMeleePos : CombatSpell :=
  ⟨71406, .melee, 2, 0, 0, 0, 0, 0, 0, 0, 8, 1, 4, 0,
    [eff 2 0 25 0]⟩
def dispRanged : CombatSpell :=
  ⟨71407, .ranged, 2, 0, 0, 0, 0, 0, 0, 0, 8, 1, 2, 0,
    [eff 2 0 25 0]⟩
def dispNone : CombatSpell :=
  ⟨71408, .none, 2, 0, 0, 0, 0, 0, 0, 0, 8, 1, 2, 0,
    [eff 2 0 25 0]⟩
def dispNonePos : CombatSpell :=
  ⟨71409, .none, 2, 0, 0, 0, 0, 0, 0, 0, 8, 1, 4, 0,
    [eff 2 0 25 0]⟩
def dispFireEx4 : CombatSpell :=
  ⟨71410, .magic, 2, 0, 0, 0, 0, 1, 0, 0, 8, 1, 2, 0,
    [eff 2 0 25 0]⟩

structure DispCase where
  spell : CombatSpell
  sameUnit : Bool
  castPlayer : Bool
  victPlayer : Bool
  evading : Bool
  schoolImm : Bool
  mechImm : Bool
  refl28 : List HolderSpec
  refl74 : List HolderSpec
  coinALo : Rat
  coinAHi : Rat
  coinBLo : Rat
  coinBHi : Rat
  melee : Option OutCase
  pins : List String
  victimAlive : Bool
  noDefense : Bool

def dispPayload (c : DispCase)
    : (String × String × String × List String) :=
  -- Positivity mirror: every dispatch spell sets custom 2/4
  -- (verifier-enforced), short-circuiting target analysis.
  let positive := c.spell.custom &&& 4 ≠ 0
  let attrNoImm := c.spell.attr &&& 0x20000000 ≠ 0
  -- Immunity mirrors (template-mask arms; the harness cross-checks
  -- the real fns per vector, validating the empty-entries premise).
  let dmgImm := !attrNoImm && c.schoolImm
  let spellImm := !attrNoImm
    && (c.mechImm || (c.schoolImm && !positive))
  let immune := !c.sameUnit && ((!positive && dmgImm) || spellImm)
  let mask := 1 <<< c.spell.school
  let sum28 : Int := (c.refl28.filter (·.aura = 28)).foldl
    (fun acc h => acc + h.amount) 0
  let sum74 : Int := (c.refl74.filter
    (fun h => h.aura = 74 && h.misc.toNat &&& mask ≠ 0)).foldl
    (fun acc h => acc + h.amount) 0
  let reflChance := sum28 + sum74
  let reflectable := c.spell.dmg = .magic
    && c.spell.attr &&& 0x10 = 0 && c.spell.attr &&& 0x40 = 0
    && !attrNoImm && c.spell.ex &&& 0x80 = 0 && !positive
  let reflected := reflectable && reflChance > 0 && c.coinAHi < reflChance
  -- Bare-fixture hit (L60/60, res 0, no sums): the magic_hit chunk
  -- owns the formula; dispatch owns the routing.
  let hitInp : MagicHitInputs :=
    ⟨false, false, 0, true, false, ⟨0, 0⟩, 0, false, 0, 0, 0, 0, 0,
      false, 0⟩
  let hit100 := magicHitChance100 hitInp
  -- EXC-CBT-16: Rust rolls the continuous percent, so the magic
  -- sub-result comes from the interval side, NOT `magicOutcome`
  -- (whose `irand(0, 10000)` shape is C++-only and untestable here).
  let usesB := reflectable && reflChance > 0
  let mcoin := if usesB then c.coinBHi else c.coinAHi
  let magicResult := if mcoin < (hit100 : Rat) / 100 then .none
    else .resist
  let meleeResult := match c.melee with
    | some m => dispMeleeVerdict m | none => .none
  -- Evade gate (C++ `IsCreature()`, no self exclusion): the flag
  -- fires only on creature victims.
  let evade := c.evading && !c.victPlayer
  -- EXC-CBT-8 gates: victim-alive and no-defense are case
  -- inputs; ignore-resist rides the spell's ex4 bit (Rust
  -- `ATTR_EX4_IGNORE_RESISTANCES`, `SpellDefines.h:933`).
  let ignoreResist := c.spell.ex4 &&& 1 ≠ 0
  let dispatch := spellHitDispatch evade immune c.sameUnit positive
    reflected c.victimAlive ignoreResist c.noDefense c.spell.dmg
    meleeResult magicResult
  let expectHit := dispatch = .none
  let missByte := if expectHit then 255 else spellMissByte dispatch
  let reflectByte := if dispatch = .reflect then 0 else 255
  -- Roll kind (harness seed plan): 0 fixed, 1 coinA, 2 melee urand,
  -- 3 joint coinA+coinB.
  let rollKind : Nat :=
    if reflected then 1
    else if usesB then 3
    else match c.spell.dmg with
      | .melee => if positive then 0 else 2
      | .ranged => if positive then 0 else 2
      | .magic => if positive then 0 else 1
      | .none => if positive then 0 else 1
  let rollKind := if immune || evade then 0 else rollKind
  -- Absent nesting is `{}` (the oracle JSON reader has no `null`).
  let meleeIn := match c.melee with
    | some m => let (_, inj, _, _) := outPayload m; inj
    | none => "{}"
  let meleeLean := match c.melee with
    | some m => let (_, _, out, _) := outPayload m; out
    | none => "{}"
  ("dispatch",
    jObj [("spell", jSpellEcho c.spell),
      ("same_unit", jBool c.sameUnit),
      ("cast_player", jBool c.castPlayer),
      ("vict_player", jBool c.victPlayer),
      ("evading", jBool c.evading),
      ("school_imm", jBool c.schoolImm),
      ("mech_imm", jBool c.mechImm),
      ("victim_alive", jBool c.victimAlive),
      ("no_defense", jBool c.noDefense),
      ("refl28_holders", jHolders c.refl28),
      ("refl74_holders", jHolders c.refl74),
      ("coinA_lo", jRat c.coinALo), ("coinA_hi", jRat c.coinAHi),
      ("coinB_lo", jRat c.coinBLo), ("coinB_hi", jRat c.coinBHi),
      ("melee", meleeIn)],
    jObj [("immune", jBool immune), ("evade", jBool evade),
      ("dmg_imm", jBool dmgImm),
      ("spell_imm", jBool spellImm), ("positive", jBool positive),
      ("refl_chance", toString reflChance),
      ("refl_flat28", toString sum28),
      ("refl_mask74", toString sum74),
      ("reflectable", jBool reflectable),
      ("reflected", jBool reflected),
      ("hit100", toString hit100),
      ("melee_verdict", toString (spellMissByte meleeResult)),
      ("magic_verdict", toString (spellMissByte magicResult)),
      ("dispatch_byte", toString (spellMissByte dispatch)),
      ("expect_hit", jBool expectHit),
      ("miss_byte", toString missByte),
      ("reflect_byte", toString reflectByte),
      ("roll_kind", toString rollKind),
      ("melee_lean", meleeLean)],
    c.pins)

def dispMeleeSub (spell : CombatSpell) (roll : Nat) (pin : String)
    : OutCase :=
  ⟨spell, 60, 60, true, true, false, 0, 5, 5, 0, 0, [], [], [], [],
    [], false, 0, 0, 0, [], roll, 0, 0, [pin], none, false, none, false⟩

def dispCases : List DispCase :=
  let noHolders : List HolderSpec := []
  let h28 : Int → HolderSpec := (⟨72001, 28, ·, 0⟩)
  let h74 : Int → HolderSpec := (⟨72001, 74, ·, 4⟩)
  let r100 := ([h28 60], [h74 40])
  [⟨dispMelee, false, true, true, false, false, false, r100.1, r100.2,
      0, 100, 0, 100, some (dispMeleeSub dispMelee 250 "m"),
      ["disp-melee-miss"], true, false⟩,
    ⟨dispMelee, false, true, true, false, false, false, noHolders, noHolders,
      0, 100, 0, 100, some (dispMeleeSub dispMelee 750 "m"),
      ["disp-melee-dodge"], true, false⟩,
    ⟨dispMelee, false, true, true, false, false, false, noHolders, noHolders,
      0, 100, 0, 100, some (dispMeleeSub dispMelee 1250 "m"),
      ["disp-melee-parry"], true, false⟩,
    ⟨dispMelee, false, true, true, false, false, false, noHolders, noHolders,
      0, 100, 0, 100, some (dispMeleeSub dispMelee 5000 "m"),
      ["disp-melee-hit"], true, false⟩,
    -- EXC-CBT-14 (JEF-514): positive melee auto-hits with no
    -- roll, so no nested melee sub-case rides along (as with
    -- the positive magic/none vectors).
    ⟨dispMeleePos, false, true, true, false, false, false, r100.1, r100.2,
      0, 100, 0, 100, none,
      ["disp-melee-positive"], true, false⟩,
    ⟨dispRanged, false, true, true, false, false, false, noHolders, noHolders,
      0, 100, 0, 100, some (dispMeleeSub dispRanged 250 "m"),
      ["disp-ranged-miss"], true, false⟩,
    ⟨dispFire, false, true, true, false, false, false, noHolders, noHolders,
      0, 90, 0, 100, none, ["disp-magic-hit"], true, false⟩,
    ⟨dispFire, false, true, true, false, false, false, noHolders, noHolders,
      97, 100, 0, 100, none, ["disp-magic-resist"], true, false⟩,
    ⟨dispFirePos, false, true, true, false, false, false, r100.1, r100.2,
      0, 100, 0, 100, none, ["disp-magic-positive"], true, false⟩,
    ⟨dispNone, false, true, true, false, false, false, r100.1, r100.2,
      0, 90, 0, 100, none, ["disp-none-hostile"], true, false⟩,
    ⟨dispNonePos, false, true, true, false, false, false, r100.1, r100.2,
      0, 100, 0, 100, none, ["disp-none-positive"], true, false⟩,
    ⟨dispFire, false, true, true, false, false, false, [h28 20], [h74 10],
      0, 59 / 2, 0, 100, none, ["disp-reflect-yes"], true, false⟩,
    ⟨dispFire, false, true, true, false, false, false, [h28 20], [h74 10],
      61 / 2, 100, 0, 90, none, ["disp-reflect-no"], true, false⟩,
    ⟨dispFire, true, false, false, false, true, false, noHolders, noHolders,
      0, 90, 0, 100, none, ["disp-self"], true, false⟩,
    ⟨dispFire, false, true, false, false, true, false, noHolders, noHolders,
      0, 100, 0, 100, none, ["disp-immune-school"], true, false⟩,
    ⟨dispFireMech7, false, true, false, false, false, true, noHolders,
      noHolders, 0, 100, 0, 100, none, ["disp-immune-mech"], true, false⟩,
    ⟨dispFirePos, false, true, false, false, true, false, noHolders,
      noHolders, 0, 100, 0, 100, none, ["disp-immune-positive"], true, false⟩,
    ⟨dispFireNoImm, false, true, false, false, true, false, noHolders,
      noHolders, 0, 90, 0, 100, none, ["disp-immune-noimm"], true, false⟩,
    ⟨dispMelee, false, true, true, false, false, false, [h28 60], [h74 40],
      0, 100, 0, 100, some (dispMeleeSub dispMelee 250 "m"),
      ["disp-melee-noreflect"], true, false⟩,
    -- Evade pins (EXC-CBT-9 closed): hostile magic, positive
    -- auto-hit, and would-hit melee all miss with byte 6 on an
    -- evading creature; evade beats immunity and reflection; the
    -- flag on a player victim does not fire (C++ `IsCreature()`).
    ⟨dispFire, false, true, false, true, false, false, noHolders, noHolders,
      0, 90, 0, 100, none, ["disp-evade-magic"], true, false⟩,
    ⟨dispFirePos, false, true, false, true, false, false, noHolders, noHolders,
      0, 100, 0, 100, none, ["disp-evade-positive"], true, false⟩,
    ⟨dispMelee, false, true, false, true, false, false, noHolders, noHolders,
      0, 100, 0, 100, some (dispMeleeSub dispMelee 5000 "m"),
      ["disp-evade-melee"], true, false⟩,
    ⟨dispFire, false, true, false, true, true, false, noHolders, noHolders,
      0, 100, 0, 100, none, ["disp-evade-beats-immune"], true, false⟩,
    ⟨dispFire, false, true, false, true, false, false, [h28 20], [h74 10],
      0, 59 / 2, 0, 100, none, ["disp-evade-beats-reflect"], true, false⟩,
    ⟨dispFire, false, true, true, true, false, false, noHolders, noHolders,
      0, 90, 0, 100, none, ["disp-evade-player"], true, false⟩,
    -- Magic auto-hit gates (EXC-CBT-8 closed): dead victims,
    -- `IGNORE_RESISTANCES` spells, and `NO_SPELL_DEFENSE`
    -- creatures take `none` with the magic coin in the
    -- would-be-miss band (`magic_verdict` resists, dispatch
    -- hits). `none`-class hostile spells and self casts ride
    -- the same trap through their own dispatch arms.
    ⟨dispFire, false, true, false, false, false, false, noHolders, noHolders,
      97, 100, 0, 100, none, ["disp-dead-victim"], false, false⟩,
    ⟨dispFireEx4, false, true, false, false, false, false, noHolders, noHolders,
      97, 100, 0, 100, none, ["disp-ignore-resist"], true, false⟩,
    ⟨dispFire, false, true, false, false, false, false, noHolders, noHolders,
      97, 100, 0, 100, none, ["disp-no-defense"], true, true⟩,
    ⟨dispNone, false, true, false, false, false, false, noHolders, noHolders,
      97, 100, 0, 100, none, ["disp-none-missband"], true, false⟩,
    ⟨dispFire, true, false, false, false, false, false, noHolders, noHolders,
      97, 100, 0, 100, none, ["disp-self-missband"], true, false⟩]

def dispPayloads : List (String × String × String × List String) :=
  dispCases.map dispPayload

/-! ## `heal_crit` (CBT-11 heal roll) -/

def healBase : CombatSpell :=
  ⟨71501, .magic, 2, 0, 0, 0, 0, 0, 0, 0, 8, 1, 4, 100,
    [eff 10 0 25 0]⟩
def healCantCrit : CombatSpell :=
  ⟨71502, .magic, 2, 0, 0, 0x20000000, 0, 0, 0, 0, 8, 1, 4, 100,
    [eff 10 0 25 0]⟩
def healMelee : CombatSpell :=
  ⟨71503, .melee, 2, 0, 0, 0, 0, 0, 0, 0, 8, 1, 4, 100,
    [eff 10 0 25 0]⟩
def healIgnore : CombatSpell :=
  ⟨71504, .magic, 2, 0, 0, 0, 0x20000000, 0, 0, 0, 8, 1, 4, 100,
    [eff 10 0 25 0]⟩
def healBase0 : CombatSpell :=
  ⟨71505, .magic, 2, 0, 0, 0, 0, 0, 0, 0, 8, 1, 4, 0,
    [eff 10 0 25 0]⟩

structure HealCase where
  spell : CombatSpell
  casterPlayer : Bool
  classId : Nat
  intellect : Rat
  level : Nat
  mod7 : List HolderSpec
  mod7src : List ModSource
  crit57 : List HolderSpec
  crit71 : List HolderSpec
  victim179 : List HolderSpec
  shatter : List HolderSpec
  frozenHeld : List HolderSpec
  coinLo : Rat
  coinHi : Rat
  melee : Option OutCase
  pins : List String

def healPayload (c : HealCase)
    : (String × String × String × List String) :=
  let mods7 := modSums c.spell 7 c.mod7 c.mod7src
  let fromInt := spellCritFromIntellect c.casterPlayer c.classId
    c.intellect c.level
  let aura57 := critAura57 c.crit57
  let aura71 := critAura71 c.spell c.crit71
  let victim179 := critVictim179 c.spell c.victim179
  let frozen := critFrozen c.frozenHeld
  let shatter := critShatter c.spell c.shatter c.mod7src frozen
  let isPositive := c.spell.custom &&& 4 ≠ 0
  let ignores := c.spell.ex3 &&& 0x20000000 ≠ 0
  let cantCrit := c.spell.ex2 &&& 0x20000000 ≠ 0
  let chance := rustSpellCritPercent c.casterPlayer ignores mods7
    fromInt aura57 aura71 victim179 isPositive shatter
  -- JEF-341: CANT_CRIT gates the roll; IGNORE_MODS still rolls.
  let crit := healSpellCrit cantCrit (c.spell.base0 > 0)
    chance c.coinHi
  let base := (c.spell.base0 : Rat)
  let delta : Rat := base + (if crit then base / 2 else 0)
  let meleeIn := match c.melee with
    | some m => let (_, inj, _, _) := outPayload m; inj
    | none => "{}"
  let meleeLean := match c.melee with
    | some m => let (_, _, out, _) := outPayload m; out
    | none => "{}"
  ("heal_crit",
    jObj [("spell", jSpellEcho c.spell),
      ("caster_player", jBool c.casterPlayer),
      ("class_id", toString c.classId),
      ("intellect", jRat c.intellect),
      ("level", toString c.level),
      ("mod7_holders", jHolders c.mod7),
      ("mod7_sources", jArr (c.mod7src.map jModSource)),
      ("crit57_holders", jHolders c.crit57),
      ("crit71_holders", jHolders c.crit71),
      ("victim179_holders", jHolders c.victim179),
      ("shatter_holders", jHolders c.shatter),
      ("frozen_holders", jHolders c.frozenHeld),
      ("coin_lo", jRat c.coinLo), ("coin_hi", jRat c.coinHi),
      ("melee", meleeIn)],
    jObj [("crit", jBool crit), ("chance", jRat chance),
      ("delta", jRat delta), ("from_intellect", jRat fromInt),
      ("mod7_flat", toString mods7.totalFlat),
      ("mod7_pct", toString mods7.totalPct),
      ("aura57", toString aura57),
      ("aura71", toString aura71),
      ("victim179", toString victim179),
      ("shatter", jRat shatter),
      ("melee_lean", meleeLean)],
    c.pins)

def healCases : List HealCase :=
  let noHolders : List HolderSpec := []
  let noModSrc : List ModSource := []
  let h57 : Int → HolderSpec := (⟨72001, 57, ·, 0⟩)
  let h71 : Int → Int → HolderSpec := fun a m => ⟨72002, 71, a, m⟩
  let h179 : Int → Int → HolderSpec := fun a m => ⟨72201, 179, a, m⟩
  let hscript : Int → HolderSpec := (⟨72301, 112, 0, ·⟩)
  let hstun : HolderSpec := ⟨72401, 12, 0, 0⟩
  let shatterSrc : ModSource := ⟨72301, 8, 0⟩
  [⟨healCantCrit, true, 8, 200, 60, noHolders, noModSrc, noHolders,
      noHolders, noHolders, noHolders, noHolders,
      0, 100, none, ["hc-gates-cantcrit"]⟩,
    -- No damage-class gate on the heal path (unlike damage): a
    -- melee-class heal still crits. Both sides agree (effects.rs).
    -- The melee dispatch sub-roll (roll 5000 -> hit) is nested so
    -- the joint finder lands the hit band and the crit interval;
    -- JEF-514 (EXC-CBT-14 NARROWED): the positive melee heal takes
    -- the dispatch positivity gate with no roll, so the harness
    -- seeds it coin-only and the nested sub-case pins the
    -- would-be inputs.
    ⟨healMelee, true, 8, 200, 60, noHolders, noModSrc, noHolders,
      noHolders, noHolders, noHolders, noHolders,
      0, 7, some (dispMeleeSub healMelee 5000 "m"),
      ["hc-noclassgate"]⟩,
    ⟨healIgnore, true, 8, 200, 60, noHolders, noModSrc, noHolders,
      noHolders, noHolders, noHolders, noHolders,
      0, 100, none, ["hc-gates-ignores"]⟩,
    ⟨healBase0, true, 8, 200, 60, noHolders, noModSrc, noHolders,
      noHolders, noHolders, noHolders, noHolders,
      0, 100, none, ["hc-gates-base0"]⟩,
    ⟨healBase, true, 8, 200, 60, noHolders, noModSrc, noHolders,
      noHolders, noHolders, noHolders, noHolders,
      0, 7, none, ["hc-roll-yes"]⟩,
    ⟨healBase, true, 8, 200, 60, noHolders, noModSrc, noHolders,
      noHolders, noHolders, noHolders, noHolders,
      8, 100, none, ["hc-roll-no"]⟩,
    ⟨healBase, true, 8, 200, 60, noHolders, noModSrc, [h57 10],
      noHolders, noHolders, noHolders, noHolders,
      17, 69 / 4, none, ["hc-chance-57"]⟩,
    -- JEF-505: 71 lands on the fire mask only.
    ⟨healBase, true, 8, 200, 60, noHolders, noModSrc, noHolders,
      [h71 6 4, h71 100 16], noHolders, noHolders, noHolders,
      8, 13, none, ["hc-chance-71"]⟩,
    -- JEF-505: positive heals drop the 179 term (gate pin).
    ⟨healBase, true, 8, 200, 60, noHolders, noModSrc, noHolders,
      noHolders, [h179 7 4], noHolders, noHolders,
      0, 7, none, ["hc-179-positive-drops"]⟩,
    -- JEF-505: Shatter rank 2 (+20) on a frozen victim.
    ⟨healBase, true, 8, 200, 60, noHolders, [shatterSrc],
      noHolders, noHolders, noHolders, [hscript 910], [hstun],
      8, 27, none, ["hc-shatter"]⟩,
    ⟨healBase, false, 0, 0, 60, noHolders, noModSrc, noHolders,
      noHolders, noHolders, noHolders, noHolders,
      0, 19 / 4, none, ["hc-creature"]⟩,
    ⟨healBase, true, 8, 200, 60, [⟨72101, 107, 3, 7⟩], [modMatch],
      noHolders, noHolders, noHolders, noHolders, noHolders,
      10, 41 / 4, none, ["hc-mods7-flat-yes"]⟩,
    ⟨healBase, true, 8, 200, 60, [⟨72101, 107, -20, 7⟩], [modMatch],
      noHolders, noHolders, noHolders, noHolders, noHolders,
      0, 100, none, ["hc-chance-neg"]⟩,
    ⟨healBase, true, 2, 100, 1, noHolders, noModSrc, noHolders,
      noHolders, noHolders, noHolders, noHolders,
      19 / 2, 10, none, ["hc-level1"]⟩]

def healPayloads : List (String × String × String × List String) :=
  healCases.map healPayload

/-! ## `spell_mod` (scan gates: missing source, accumulation) -/

def smBase : CombatSpell :=
  ⟨71601, .magic, 2, 0, 0, 0, 0, 0, 0, 0, 8, 1, 0, 0,
    [eff 2 0 6 0]⟩

structure SpellModCase where
  spell : CombatSpell
  op : Nat
  holders : List HolderSpec
  sources : List ModSource
  pins : List String

def smPayload (c : SpellModCase)
    : (String × String × String × List String) :=
  let sums := modSums c.spell c.op c.holders c.sources
  ("spell_mod",
    jObj [("spell", jSpellEcho c.spell),
      ("op", toString c.op),
      ("holders", jHolders c.holders),
      ("sources", jArr (c.sources.map jModSource))],
    jObj [("flat", toString sums.totalFlat),
      ("pct", toString sums.totalPct)],
    c.pins)

def smCases : List SpellModCase :=
  [⟨smBase, 7, [⟨72999, 107, 5, 7⟩], [], ["sm-nosource"]⟩,
    ⟨smBase, 7, [⟨72101, 107, 3, 7⟩, ⟨72101, 107, 4, 7⟩],
      [modMatch], ["sm-twoflat"]⟩,
    ⟨smBase, 15, [⟨72101, 108, 10, 15⟩, ⟨72101, 108, -4, 15⟩],
      [modMatch], ["sm-twopct"]⟩,
    ⟨smBase, 7,
      [⟨72101, 107, 5, 7⟩, ⟨72101, 108, 12, 7⟩, ⟨72102, 107, 9, 7⟩,
        ⟨72103, 107, 9, 7⟩, ⟨72101, 107, 9, 15⟩, ⟨72001, 52, 9, 0⟩,
        ⟨72999, 107, 9, 7⟩],
      [modMatch, modNomatchFam, modNomatchMask], ["sm-combined"]⟩]

def smPayloads : List (String × String × String × List String) :=
  smCases.map smPayload

/-! ## Assembly -/

def allPayloads : List (String × String × String × List String) :=
  areaPayloads ++ standingPayloads ++ modApplyPayloads ++ fitPayloads
    ++ swingPayloads ++ resistReadPayloads ++ missPayloads ++ whitePayloads
    ++ hitPayloads ++ outPayloads ++ magPayloads ++ critPayloads
    ++ dmgCritPayloads ++ resistPayloads ++ pushbackPayloads
    ++ dispPayloads ++ healPayloads ++ smPayloads

def withIds : Nat → List (String × String × String × List String)
    → List String
  | _, [] => []
  | n, (fn, inj, outj, pins) :: rest =>
    jObj [("id", toString n), ("fn", jStr fn), ("in", inj),
      ("lean", outj), ("pins", jPins pins)] :: withIds (n + 1) rest

/-- The golden JSONL lines, IDs assigned sequentially from 0. -/
def combatGoldenLines : List String := withIds 0 allPayloads

end AzerothSpec.CombatGen
