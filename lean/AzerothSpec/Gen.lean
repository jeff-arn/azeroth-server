/-
Golden-vector generator + JSONL emitter over the T1 XP model
(Phase 0, slice 5).

`lake exe oracle` prints one JSON object per line (JSONL) to stdout.
Each line pins one T1 function input to the model's output:

  {"id":0,"fn":"gray_level","in":{"pl":10},"lean":{"u32":4}}

Schema notes (the Rust DRT shim in
`vmangos-rs/crates/mangos-map/tests/xp_lean_oracle.rs` parses exactly
this shape; keep the two in sync):

* `"fn"` is one of `gray_level`, `zero_difference`,
  `base_gain_level_factor`, `base_gain`, `xp_in_group_rate`,
  `creature_xp_gain`, `exploration_xp`.
* `Nat` outputs use `{"u32": N}` with a JSON number.
* `Rat` outputs use `{"num": "I", "den": "D"}` with DECIMAL STRINGS
  (signed numerator, positive denominator, from `Rat.num`/`Rat.den`).
* XP-6 lines carry BOTH: `{"u32": N, "rat": {"num", "den"}}`, where
  `rat` is the pre-round exact value (`creaturePreRound` below, `0`
  when a model early-out fires). The shim checks
  `exact_ties_even(rat) == u32` on every vector (validating this
  mirror) and uses `rat` for the IDEAL-3 rounding-knife-edge verdict.
* Every `f32` INPUT is an object `{"bits": N, "num": "I", "den": "D",
  "label": "..."}`. `bits` is the IEEE-754 binary32 pattern; the Rust
  side runs `f32::from_bits(bits)` and both sides evaluate the EXACT
  value of those bits (here via `f32ToRat`, there via integer
  reconstruction that the shim cross-checks against `num`/`den`).
  `label` is the human decimal the bits came from (e.g. `"1.4"`); the
  shim re-parses canonical labels to `f32` and asserts the bits match,
  so a wrong constant fails loudly instead of drifting silently.
* No other JSON shapes appear: objects, strings, non-negative small
  integers, and booleans only. Strings are alphanumeric plus
  `_.+-` and need no escaping.

Float discipline: the XP model (`AzerothSpec.Xp`) idealizes `f32` as
exact `Rat`. The goldens keep that idealization HONEST by feeding both
sides the exact value of identical `f32` bits. The remaining gap is
Rust's intermediate roundings (e.g. `1.0 - n * 0.05` rounds twice),
which the shim absorbs with a principled relative tolerance on the
three `f32`-returning functions only; every `u32` output must match
exactly, divergence allowlist aside (see IDEAL-1 below).

Known divergence: IDEAL-1. The XP-6 spell early-out compares the
`health_multiplier` against `0.1`; Rust compares `f32 <= 0.1f32`
while the model compares the exact value against exact `1/10`. Input
`0.1f32` (bits 1036831949, exact value 0.10000000149...) is EQUAL in
Rust (`<=` holds) but GREATER in the model. The vector with
`spell=true` + `health=0.1f32` is expected to diverge (Rust 0, model
nonzero); the `0.1±ulp` neighbors must agree. The shim allowlists that
single vector by predicate, and fails if the divergence ever goes
missing (a stale allowlist is a lie).

Branch intent: the enumerations below hit every feasible branch of the
seven T1 functions (boundaries ±1 around each threshold, each match
arm, each early-out outcome, the `min(4)` cap both ways, the
exploration clamp outcomes, exact tie roundings 237.5/42.5/47.5, and
the negative-rate saturation pins). The shim owns the audited branch
inventory with `xp.rs` line pins and the ≥95% gate.

Excluded by predicate (UNDERFLOW-1, see `xp3Pairs`): mid-branch
victims with `(ZD + v) - pl` underflowing Rust `u32` (only reachable
beyond the client range — slice 4 proves the numerator non-negative
for `pl < 61` and exhibits the failure at `pl = 100`). There Rust
panics (debug) or wraps (release), so no single golden can pin both
profiles; the model stays total (negative rationals) and the vectors
are omitted, not papered over.
-/

import AzerothSpec.Xp

namespace AzerothSpec.Gen

open AzerothSpec.Xp

/-! ## Exact f32 input values -/

/-- Exact value of an IEEE-754 binary32 pattern as a `Rat`.
Total: exponent 255 (inf/NaN) maps to 0, but no golden vector uses
non-finite bits — the Rust shim rejects such vectors outright. -/
def f32ToRat (bits : Nat) : Rat :=
  let s : Nat := bits / 2 ^ 31 % 2
  let e : Nat := bits / 2 ^ 23 % 256
  let f : Nat := bits % 2 ^ 23
  if e == 255 then 0
  else
    let mant : Rat := if e == 0 then (f : Rat) else (((2 ^ 23 + f : Nat)) : Rat)
    let shift : Int := if e == 0 then -149 else (e : Int) - 150
    let mag : Rat :=
      if shift < 0 then mant / (((2 ^ shift.natAbs : Nat)) : Rat)
      else mant * (((2 ^ shift.toNat : Nat)) : Rat)
    if s == 1 then -mag else mag

/-- A named f32 input: its bits plus the human label. -/
structure F32Input where
  bits : Nat
  label : String

def f1_0 : F32Input := ⟨1065353216, "1.0"⟩
def f1_4 : F32Input := ⟨1068708659, "1.4"⟩
def f2_0 : F32Input := ⟨1073741824, "2.0"⟩
def f2_5 : F32Input := ⟨1075838976, "2.5"⟩
def f0_5 : F32Input := ⟨1056964608, "0.5"⟩
def f0_0 : F32Input := ⟨0, "0.0"⟩
def f0_1 : F32Input := ⟨1036831949, "0.1"⟩
def f0_1below : F32Input := ⟨1036831948, "0.1-ulp"⟩
def f0_1above : F32Input := ⟨1036831950, "0.1+ulp"⟩
def f0_09 : F32Input := ⟨1035489772, "0.09"⟩
def f0_11 : F32Input := ⟨1038174126, "0.11"⟩
def f1_25 : F32Input := ⟨1067450368, "1.25"⟩
def f0_75 : F32Input := ⟨1061158912, "0.75"⟩
def fneg1_0 : F32Input := ⟨3212836864, "-1.0"⟩

/-! ## Minimal JSON rendering (fixed safe alphabet, no escaping needed) -/

def joinWith (sep : String) : List String → String
  | [] => ""
  | [x] => x
  | x :: xs => x ++ sep ++ joinWith sep xs

def jStr (s : String) : String := "\"" ++ s ++ "\""

def jBool (b : Bool) : String := if b then "true" else "false"

def jObj (fields : List (String × String)) : String :=
  "{" ++ joinWith "," (fields.map fun (k, v) => jStr k ++ ":" ++ v) ++ "}"

/-- A float input as JSON: bits plus the exact `num`/`den` of
`f32ToRat bits` (cross-checked by the shim) plus the label. -/
def jFloat (x : F32Input) : String :=
  let q := f32ToRat x.bits
  jObj [("bits", toString x.bits), ("num", jStr (toString q.num)),
    ("den", jStr (toString q.den)), ("label", jStr x.label)]

/-- A `Rat` model output as JSON (decimal strings). -/
def jRat (q : Rat) : String :=
  jObj [("num", jStr (toString q.num)), ("den", jStr (toString q.den))]

/-- A `Nat` model output as JSON. -/
def jNatOut (n : Nat) : String :=
  jObj [("u32", toString n)]

/-! ## Vector enumerations: (function name, inputs JSON, model output JSON) -/

def grayPayloads : List (String × String × String) :=
  [0, 1, 5, 6, 7, 10, 39, 40, 41, 59, 60, 61, 100].map fun pl =>
    ("gray_level", jObj [("pl", toString pl)], jNatOut (grayLevel pl))

def zeroDiffPayloads : List (String × String × String) :=
  [0, 7, 8, 9, 10, 11, 12, 15, 16, 19, 20, 29, 30, 39, 40, 44, 45, 49,
    50, 54, 55, 59, 60, 61, 100].map fun pl =>
    ("zero_difference", jObj [("pl", toString pl)],
      jNatOut (zeroDifference pl))

/-- XP-3 pairs: per player level, victim at 0, the gray boundary ±,
the gainer ±, and the +4 cap ±. Level 100 covers the beyond-client
range, minus the UNDERFLOW-1 victims (see below). -/
def xp3Pairs : List (Nat × Nat) :=
  [1, 6, 10, 39, 40, 60, 100].flatMap fun pl =>
    let g := grayLevel pl
    let vs :=
      [0, g, g + 1, pl, pl + 1, pl + 4, pl + 5]
        ++ (if pl == 0 then [] else [pl - 1])
    vs.eraseDups.filterMap fun v =>
      -- UNDERFLOW-1: on the mid branch (`v < pl`, `g < v`) Rust
      -- evaluates `(ZD + v) - pl` in `u32` (xp.rs:87). When that
      -- underflows, debug Rust panics and release Rust wraps, while
      -- the model returns a negative rational — unpinnable by one
      -- golden, so the vector is omitted. Slice 4 proves this needs
      -- `pl ≥ 61` (`sub_grayLevel_le_zeroDifference_of_lt_61`); in
      -- this set only `(100, 80)` is dropped.
      if decide (v < pl ∧ g < v ∧ zeroDifference pl + v < pl) then none
      else some (pl, v)

def xp3Payloads : List (String × String × String) :=
  xp3Pairs.map fun (pl, v) =>
    ("base_gain_level_factor",
      jObj [("pl", toString pl), ("victim", toString v)],
      jRat (baseGainLevelFactor pl v))

/-- XP-4 triples: the Rust unit-test pins, the owner/unit split, and
edges (level 0, 60, 100). -/
def baseGainTriples : List (Nat × Nat × Nat) :=
  [(10, 10, 10), (10, 10, 14), (10, 10, 19), (10, 10, 6), (10, 10, 4),
    (0, 0, 0), (0, 10, 10), (10, 0, 0), (10, 20, 15), (60, 60, 60),
    (1, 1, 1), (100, 100, 100), (10, 10, 0), (5, 5, 5)]

def xp4Payloads : List (String × String × String) :=
  baseGainTriples.map fun (o, u, m) =>
    ("base_gain",
      jObj [("owner", toString o), ("unit", toString u),
        ("mob", toString m)],
      jRat (baseGain o u m))

def groupPayloads : List (String × String × String) :=
  [0, 1, 2, 3, 4, 5, 6, 7, 10, 18, 19, 20, 21, 22, 40, 100].map fun n =>
    ("xp_in_group_rate", jObj [("count", toString n)],
      jRat (xpInGroupRate n))

/-- One XP-6 case: levels, creature record, flags, the victim-pet
flag (EXC-1 closure, W2a), rates. Float fields are `F32Input` so both
sides share identical bits. -/
structure Xp6Case where
  gainer : Nat
  mob : Nat
  ctype : Nat
  rank : Nat
  flags : Nat
  health : F32Input
  xpm : F32Input
  spell : Bool
  dungeon : Bool
  pet : Bool
  kill : F32Input
  killElite : F32Input

/-- Pre-round exact value of `creatureXpGain`: the product the model
rounds, or `0` when a model early-out fires (the conditions below
repeat the model's over the same exact `Rat`/`Nat` semantics). This
deliberately duplicates `creatureXpGain`'s shape — the single source
of truth stays `AzerothSpec.Xp`; the Rust shim checks
`exact_ties_even(pre) == out` on every vector, so any drift between
this mirror and the model fails loudly instead of silently changing
goldens. -/
def creaturePreRound (gainerLevel mobLevel : Nat) (info : CreatureInfo)
    (createdBySpell nonRaidDungeon victimIsPet : Bool)
    (rates : XpRates) : Rat :=
  if createdBySpell ∧ (info.creatureType = creatureTypeCritter
      ∨ info.creatureType = creatureTypeNotSpecified
      ∨ info.creatureType = creatureTypeTotem
      ∨ info.healthMultiplier ≤ (1 / 10 : Rat)) then 0
  else if info.staticFlags1 &&& staticFlagNoXp ≠ 0 then 0
  else
    let base := baseGain gainerLevel gainerLevel mobLevel
    if base = 0 then 0
    else
      let afterElite :=
        if isElite info then
          base * (if nonRaidDungeon then (5 / 2 : Rat) else 2) * rates.killElite
        else base
      let afterPet :=
        if victimIsPet then afterElite * exc1PetVictimFactor else afterElite
      afterPet * info.xpMultiplier * rates.kill

def xp6Payload (c : Xp6Case) : (String × String × String) :=
  let info : CreatureInfo :=
    ⟨c.ctype, c.rank, c.flags, f32ToRat c.health.bits,
      f32ToRat c.xpm.bits⟩
  let rates : XpRates := ⟨f32ToRat c.kill.bits, f32ToRat c.killElite.bits⟩
  let pre :=
    creaturePreRound c.gainer c.mob info c.spell c.dungeon c.pet rates
  let out :=
    creatureXpGain c.gainer c.mob info c.spell c.dungeon c.pet rates
  ("creature_xp_gain",
    jObj [("gainer", toString c.gainer), ("mob", toString c.mob),
      ("ctype", toString c.ctype), ("rank", toString c.rank),
      ("flags", toString c.flags), ("health", jFloat c.health),
      ("xpm", jFloat c.xpm), ("spell", jBool c.spell),
      ("dungeon", jBool c.dungeon), ("pet", jBool c.pet),
      ("kill", jFloat c.kill), ("kill_elite", jFloat c.killElite)],
    jObj [("u32", toString out), ("rat", jRat pre)])

/-- Core matrix: level pairs × xp multipliers × rank × dungeon. Holds
the two slice-4 theorem pins: (10,10,rank 0,dungeon F) = 95 and
(10,10,rank 1,dungeon T) = 238, plus exact tie roundings via
`xpm = 0.5` (42.5 → 42 at gainer 8, 47.5 → 48 at gainer 10). -/
def xp6Core : List Xp6Case :=
  [(10, 10), (10, 14), (10, 6), (10, 4), (10, 0), (60, 60), (1, 1),
    (8, 8)].flatMap fun (g, m) =>
    [f1_0, f0_5, f1_4].flatMap fun x =>
      [0, 1].flatMap fun r =>
        [false, true].map fun d =>
          ⟨g, m, 1, r, 0, f1_0, x, false, d, false, f1_0, f1_0⟩

/-- Spell early-out probes: each disjunct true, the 0.1-boundary trio
(IDEAL-1 lives here), and both false paths. -/
def xp6Spell : List Xp6Case :=
  [⟨10, 10, 8, 0, 0, f1_0, f1_0, true, false, false, f1_0, f1_0⟩,
    ⟨10, 10, 10, 0, 0, f1_0, f1_0, true, false, false, f1_0, f1_0⟩,
    ⟨10, 10, 11, 0, 0, f1_0, f1_0, true, false, false, f1_0, f1_0⟩,
    ⟨10, 10, 1, 0, 0, f0_1, f1_0, true, false, false, f1_0, f1_0⟩,
    ⟨10, 10, 1, 0, 0, f0_1below, f1_0, true, false, false, f1_0, f1_0⟩,
    ⟨10, 10, 1, 0, 0, f0_1above, f1_0, true, false, false, f1_0, f1_0⟩,
    ⟨10, 10, 1, 0, 0, f0_09, f1_0, true, false, false, f1_0, f1_0⟩,
    ⟨10, 10, 1, 0, 0, f0_11, f1_0, true, false, false, f1_0, f1_0⟩,
    ⟨10, 10, 1, 0, 0, f1_0, f1_0, true, false, false, f1_0, f1_0⟩,
    ⟨10, 10, 8, 0, 0, f1_0, f1_0, false, false, false, f1_0, f1_0⟩,
    ⟨10, 10, 0, 0, 0, f0_09, f1_0, false, false, false, f1_0, f1_0⟩]

/-- Static-flag probes: NO_XP set (alone / with another bit) and a
nonzero flag word WITHOUT the bit. -/
def xp6Flags : List Xp6Case :=
  [⟨10, 10, 1, 0, 2, f1_0, f1_0, false, false, false, f1_0, f1_0⟩,
    ⟨10, 10, 1, 0, 3, f1_0, f1_0, false, false, false, f1_0, f1_0⟩,
    ⟨10, 10, 1, 0, 1, f1_0, f1_0, false, false, false, f1_0, f1_0⟩]

/-- Rank probes: rare (non-elite), worldboss + rank 2 (elite). -/
def xp6Ranks : List Xp6Case :=
  [⟨10, 10, 1, 4, 0, f1_0, f1_0, false, false, false, f1_0, f1_0⟩,
    ⟨10, 10, 1, 3, 0, f1_0, f1_0, false, false, false, f1_0, f1_0⟩,
    ⟨10, 10, 1, 2, 0, f1_0, f1_0, false, false, false, f1_0, f1_0⟩]

/-- Rate probes: production kill 1.4, elite rate 2.0 (the Rust
unit-test 532/665 mirrors), zero kill, and the negative-rate
saturation pin. -/
def xp6Rates : List Xp6Case :=
  [⟨10, 10, 1, 0, 0, f1_0, f1_0, false, false, false, f1_4, f1_0⟩,
    ⟨10, 10, 1, 1, 0, f1_0, f1_0, false, false, false, f1_4, f1_0⟩,
    ⟨10, 10, 1, 1, 0, f1_0, f1_0, false, false, false, f1_0, f2_0⟩,
    ⟨10, 10, 1, 0, 0, f1_0, f1_0, false, false, false, f0_0, f1_0⟩,
    ⟨10, 10, 1, 1, 0, f1_0, f1_0, false, false, false, f1_4, f2_0⟩,
    ⟨10, 10, 1, 1, 0, f1_0, f1_0, false, true, false, f1_4, f2_0⟩,
    ⟨10, 10, 1, 0, 0, f1_0, f1_0, false, false, false, fneg1_0, f1_0⟩]

/-- Multiplier variety at the baseline kill. -/
def xp6Mults : List Xp6Case :=
  [⟨10, 10, 1, 0, 0, f1_0, f0_75, false, false, false, f1_0, f1_0⟩,
    ⟨10, 10, 1, 0, 0, f1_0, f1_25, false, false, false, f1_0, f1_0⟩,
    ⟨10, 10, 1, 0, 0, f1_0, f2_0, false, false, false, f1_0, f1_0⟩]

/-- Victim-pet probes (EXC-1 closure, W2a): pet victims scale by
`exc1PetVictimFactor` (`0.75`) after the elite step, in C++ order
(baseline `71.25 → 71`, elite-outdoor exact tie `142.5 → 142`,
elite-dungeon `178.125 → 178`, above-level `85.5 → 86`, half-xpm
`35.625 → 36`, production-rate `~99.75 → 100`, and the three zero
cases with the flag set). The elite+pet vectors pin the COMPOSED
behavior — rank-only elite scaling times `0.75` — which still
diverges from C++ `IsElite` (false for pets, Creature.h:197-204);
that residual is named in `agent-docs/spec-mapping.md`, not closed here. -/
def xp6Pet : List Xp6Case :=
  [⟨10, 10, 1, 0, 0, f1_0, f1_0, false, false, true, f1_0, f1_0⟩,
    ⟨10, 10, 1, 1, 0, f1_0, f1_0, false, false, true, f1_0, f1_0⟩,
    ⟨10, 10, 1, 1, 0, f1_0, f1_0, false, true, true, f1_0, f1_0⟩,
    ⟨10, 14, 1, 0, 0, f1_0, f1_0, false, false, true, f1_0, f1_0⟩,
    ⟨10, 10, 1, 0, 0, f1_0, f0_5, false, false, true, f1_0, f1_0⟩,
    ⟨10, 10, 1, 0, 0, f1_0, f1_0, false, false, true, f1_4, f1_0⟩,
    ⟨10, 4, 1, 0, 0, f1_0, f1_0, false, false, true, f1_0, f1_0⟩,
    ⟨10, 10, 8, 0, 0, f1_0, f1_0, true, false, true, f1_0, f1_0⟩,
    ⟨10, 10, 1, 0, 2, f1_0, f1_0, false, false, true, f1_0, f1_0⟩]

def xp6Payloads : List (String × String × String) :=
  (xp6Core ++ xp6Spell ++ xp6Flags ++ xp6Ranks ++ xp6Rates
    ++ xp6Mults ++ xp6Pet).map xp6Payload

/-- One XP-7 case. `area` stays non-negative (area levels from the DB
are); the `Int` shape is the model's, shared with Rust's `i32`
argument over this range. -/
structure Xp7Case where
  level : Nat
  area : Nat
  baseAtArea : Nat
  baseAtPlus5 : Nat
  rate : F32Input

def xp7Payload (c : Xp7Case) : (String × String × String) :=
  let out :=
    explorationXp c.level (c.area : Int) c.baseAtArea c.baseAtPlus5
      (f32ToRat c.rate.bits)
  ("exploration_xp",
    jObj [("level", toString c.level), ("area", toString c.area),
      ("base_at_area", toString c.baseAtArea),
      ("base_at_plus5", toString c.baseAtPlus5),
      ("rate", jFloat c.rate)],
    jNatOut out)

/-- XP-7 cases: the three bands with ±1 boundaries, the clamp edges
(diff 24/25/26), the slice-4 branch pins, the Rust unit-test mirrors,
zero/negative rates, and zero bases. -/
def xp7Cases : List Xp7Case :=
  [⟨20, 18, 100, 999, f1_0⟩, ⟨20, 25, 100, 999, f1_0⟩,
    ⟨20, 15, 100, 999, f1_0⟩, ⟨20, 20, 100, 999, f1_0⟩,
    ⟨0, 0, 50, 60, f1_0⟩, ⟨10, 10, 100, 999, f1_0⟩,
    ⟨20, 18, 100, 999, f1_4⟩, ⟨20, 26, 100, 160, f1_4⟩,
    ⟨1, 20, 100, 999, f1_0⟩, ⟨0, 6, 100, 160, f1_0⟩,
    ⟨26, 20, 100, 999, f1_0⟩, ⟨35, 20, 110, 999, f1_4⟩,
    ⟨20, 10, 100, 999, f1_0⟩, ⟨45, 20, 110, 999, f1_4⟩,
    ⟨60, 20, 110, 999, f1_4⟩, ⟨25, 20, 100, 999, f1_0⟩,
    ⟨44, 20, 100, 999, f1_0⟩, ⟨46, 20, 100, 999, f1_0⟩,
    ⟨20, 18, 100, 999, f0_0⟩, ⟨20, 26, 100, 160, f0_0⟩,
    ⟨26, 20, 100, 999, f0_0⟩, ⟨20, 18, 100, 999, fneg1_0⟩,
    ⟨20, 18, 0, 0, f1_4⟩, ⟨30, 0, 200, 300, f1_4⟩]

def xp7Payloads : List (String × String × String) :=
  xp7Cases.map xp7Payload

/-! ## Assembly -/

def allPayloads : List (String × String × String) :=
  grayPayloads ++ zeroDiffPayloads ++ xp3Payloads ++ xp4Payloads
    ++ groupPayloads ++ xp6Payloads ++ xp7Payloads

def withIds : Nat → List (String × String × String) → List String
  | _, [] => []
  | n, (fn, inj, outj) :: rest =>
    jObj [("id", toString n), ("fn", jStr fn), ("in", inj),
      ("lean", outj)] :: withIds (n + 1) rest

/-- The golden JSONL lines, IDs assigned sequentially from 0. -/
def goldenLines : List String := withIds 0 allPayloads

end AzerothSpec.Gen
