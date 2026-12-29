/-
Golden-trace + vector generator over the regen model (JEF-334, slice
JEF-461).

`lake exe oracle regen` prints one JSON object per line (JSONL) to
stdout. The Rust DRT
(`vmangos-rs/crates/mangos-map/src/regen_oracle_tests.rs`, a child
module of `regen` so the private tick fns diff directly) replays
every line against the real code; the checked-in copy lives at
`lean/goldens/regen.jsonl`.

Mixed shape per the JEF-458 verdict: TRACES for P-REG-1/2/3, the
P-REG-7 flip, P-REG-19/20, and C-REG-1 (tick-by-tick state plus
scripted diffs with full pre/post state); VECTORS for every
formula and gate pin.

Schema notes (the Rust DRT parses exactly this shape; keep them in
sync):

* `"fn"` routes the line: `regen_step` (player tick trace),
  `creature_step` (creature stub trace), `spirit_hp`,
  `spirit_mp`, `aura_sums`, `mana_pair`, `power_step`,
  `health_step`, `regen_all`, `five_sec_arm`, `five_sec_tick`,
  `five_sec_read`, `take_power`, `poly`.
* Trace `regen_step` lines carry `in: {trace, step, diff, rates,
  pre}` and `lean: {fired, post, pre}`. `pre`/`post` are the full
  `PlayerRegenState` (minus rates, which ride once per line):
  alive, combat, class, spirit (exact `num`/`den`, always integral
  — the test asserts the denominator is 1 and feeds the word to
  `set_stat`), stand, poly holders, effects, the four pools with
  maxima, the signed timer, the carry (`num`/`den`), and the
  five-second pair. `pre` (the second one, under `lean`) carries
  the pre-truncation exact rationals the Rust `as` casts truncate
  (`hp_total`, `hp_clamped`, `mana`, `rage`, `energy`); all five
  are zero unless the tick fired, and the test knife-screens them
  (a value within float-error distance of an integer boundary
  fails loudly, so the generator can never silently straddle a
  truncation). The test sets only exogenous pre-state per step
  (alive, combat, class, spirit, stand, poly, effects, maxima,
  rates); pools, timer, carry, and the five-second pair flow from
  the live Rust state, so continuity is diffed, not staged. Step-0
  setup requires the golden carry to be exactly 0.
* Trace `creature_step` lines carry `in: {trace, step, kind, diff,
  pre}` and `lean: {called, fired, post}`. `kind` is one of
  `normal`, `pet`, `totem`, `null` (the C-REG-1 routing arms);
  `called` echoes the model routing predicate for wiring checks
  while the live `update_ai` post-state pins the behavior.
* Vector lines carry their inputs under `in` and the model outputs
  under `lean`, plus pre-truncation rationals wherever Rust casts:
  `power_step` carries `add`; `health_step` carries `total` and
  `clamped`; `regen_all` carries the gate verdicts (`hg`, `rg`)
  and the full `pre` set (the test screens selectively: health
  only under an open gate below max, rage only under both gates).
* Every `f32` INPUT is an object `{"bits": N, "num": "I", "den":
  "D", "label": "..."}` (the `Gen.jFloat` shape): rates, carry
  inputs. Spirit words are small integers, exactly representable;
  the model takes them as exact `Rat`.
* Poly holders are flat objects `{"spell":N,"tr":B,"has":B,
  "fam":N,"flags":N,"aura":N,"prev":N}` (`has:false` means the
  spell-table lookup misses — no nulls in the schema). Effects
  are `{"t":N,"amt":I,"misc":I,"per":N}`. The signed player
  timer, amounts, and misc values are JSON ints (the parser takes
  a leading `-`).
* No other JSON shapes appear: objects, arrays, strings,
  integers, and booleans only. Strings need no escaping.

Branch intent: the traces step every timed behavior with its
boundaries (fire/hold at 1999/2000, the exact-zero fire, deep
overshoot keeping phase at -500, the dead arm with its advancing
countdown, the five-second flip pinned 1 ms apart at 100/101, the
1 ms hold clearing on a later tick, over-expiry clears, the
interrupt-zero stark pin, combat routing in situ, polymorph in
situ with the EXC-REG-3 armor row, the negative-rate tick, the
composed sitting/food/bonus tick, creature 999/1000, the flat
creature rearm, combat freeze with its post-peace refire,
pet/totem/null routing, and the thirds cap/truncation); the
vectors sweep every formula arm (all nine spirit classes with
floor crossings and unknown-class zeros, aura sums with the
presence/misc split and the empty list, the mana pair with the
interrupt cap both ways and negative passthrough, every power
arm with caps/floors/misc routing/dead powers/zero and negative
rates, every health arm with the poly exclusions/combat
scales/early return/cap/negative carry, the full routing matrix,
arm/tick/read of the five-second rule with stale-spell
passthrough, all four take-power arms through live casts, and
the polymorph scan with every row field negated plus the empty
and armor rows). Each named EXC-REG-* divergence has at least
one pinning vector or step asserting the modeled Rust side; the
Rust test records a hit per EXC and fails on an empty list.

Float discipline (U-REG-4): the model idealizes `f32` as exact
`Rat`. Integer pool outputs must match exactly (knife-screened);
`f32` outputs (spirit tables, aura multiplier, carry, the mana
pair mirror) diff within the measured relative bound the Rust
test owns. Spirit words stay below 2^24 so the `u32 as f32`
read is exact.

Honestly fenced, never smoothed (see also `agent-docs/spec-mapping.md`
REG DRT cells): the mana-pair intermediates diff against a
test-side `f64` mirror fed by the LIVE f32 base/multiplier (the
pair composition is inline in `regenerate_power`, no Rust fn —
the mirror failing means the mirror or the model
mistranscribed; pool-vs-Rust stays with the `power_step` mana
vectors); spell power costs arrive as extraction inputs
cross-checked against the mana actually paid by the live cast
(their computation belongs to the cast/gating seams); P-REG-24
is harness-n/a (the players-gate cadence runs on live map
ticks); P-REG-25 rates arrive as inputs (the config load is
live); the `called` routing echo is a wiring check, behavior
pins via frozen-vs-evolved post-state.
-/

import AzerothSpec.Regen
import AzerothSpec.Gen

namespace AzerothSpec.RegenGen

open AzerothSpec.Regen
open AzerothSpec.Gen

/-! ## f32 inputs (honest bits; labels re-parsed by the tests) -/

def r1_5 : F32Input := ⟨1069547520, "1.5"⟩
def r2_5 : F32Input := ⟨1075838976, "2.5"⟩
def r0_4 : F32Input := ⟨1053609165, "0.4"⟩
def r0_8 : F32Input := ⟨1061997773, "0.8"⟩
def rneg0_4 : F32Input := ⟨3201092813, "-0.4"⟩

/-- Five rate inputs as the golden carries them. -/
structure RateInputs where
  health : F32Input
  mana : F32Input
  rageLoss : F32Input
  rageIncome : F32Input
  energy : F32Input

def ratesOf (r : RateInputs) : RegenRates :=
  ⟨f32ToRat r.health.bits, f32ToRat r.mana.bits,
    f32ToRat r.rageLoss.bits, f32ToRat r.rageIncome.bits,
    f32ToRat r.energy.bits⟩

def jRates (r : RateInputs) : String :=
  jObj [("health", jFloat r.health), ("mana", jFloat r.mana),
    ("rageloss", jFloat r.rageLoss),
    ("rageincome", jFloat r.rageIncome),
    ("energy", jFloat r.energy)]

def ratesDefault : RateInputs := ⟨f1_0, f1_0, f1_0, f1_0, f1_0⟩

def ratesNegHealth : RateInputs :=
  ⟨fneg1_0, f1_0, f1_0, f1_0, f1_0⟩

/-! ## JSON rendering -/

def jArr (xs : List String) : String :=
  "[" ++ joinWith "," xs ++ "]"

def jEffect (e : AuraEffectLite) : String :=
  jObj [("t", toString e.auraType), ("amt", toString e.amount),
    ("misc", toString e.miscValue), ("per", toString e.periodMs)]

def jHolder (h : PolyHolder) : String :=
  match h.spellRow with
  | some row =>
    jObj [("spell", toString h.spellId),
      ("tr", jBool h.hasTransform), ("has", "true"),
      ("fam", toString row.familyName),
      ("flags", toString row.familyFlags),
      ("aura", toString row.effect0AuraName),
      ("prev", toString row.preventionType)]
  | none =>
    jObj [("spell", toString h.spellId),
      ("tr", jBool h.hasTransform), ("has", "false"),
      ("fam", "0"), ("flags", "0"), ("aura", "0"), ("prev", "0")]

/-- Full player state minus rates (rates ride once per line). -/
def jPlayerState (s : PlayerRegenState) : String :=
  jObj [("alive", jBool s.alive), ("combat", jBool s.inCombat),
    ("class", toString s.classId), ("spirit", jRat s.spirit),
    ("stand", toString s.standState),
    ("poly", jArr (s.polyHolders.map jHolder)),
    ("fx", jArr (s.effects.map jEffect)),
    ("hp", toString s.health), ("maxhp", toString s.maxHealth),
    ("mana", toString s.mana), ("maxmana", toString s.maxMana),
    ("rage", toString s.rage), ("maxrage", toString s.maxRage),
    ("energy", toString s.energy),
    ("maxenergy", toString s.maxEnergy),
    ("timer", toString s.regenTimerMs),
    ("carry", jRat s.carryHealthRegen),
    ("t5", toString s.fiveSecTimerMs),
    ("t5spell", toString s.fiveSecSpell)]

def jCreatureState (s : CreatureRegenState) : String :=
  jObj [("timer", toString s.timerMs),
    ("combat", jBool s.inCombat), ("hp", toString s.health),
    ("maxhp", toString s.maxHealth), ("mana", toString s.mana),
    ("maxmana", toString s.maxMana)]

/-! ## Pre-truncation rationals (knife-screen inputs)

Re-execution of the model's own reads (same leaf fns, same
arguments as `regenerateAll` makes): the emitter is not a second
model, and any wiring drift fails loudly on the pool diffs, never
by weakening the screen.
-/

structure PreTruncs where
  hpTotal : Rat
  hpClamped : Rat
  mana : Rat
  rage : Rat
  energy : Rat

def zeroPre : PreTruncs := ⟨0, 0, 0, 0, 0⟩

def jPre (p : PreTruncs) : String :=
  jObj [("hp_total", jRat p.hpTotal),
    ("hp_clamped", jRat p.hpClamped), ("mana", jRat p.mana),
    ("rage", jRat p.rage), ("energy", jRat p.energy)]

def manaAddOf (s : PlayerRegenState) : Rat :=
  let pair :=
    manaRegenPair (regenMpPerSpirit s.classId s.spirit)
      s.effects
  manaTickAdd (underLastManaUse s.fiveSecTimerMs) pair.1
    pair.2 s.rates

def powerAddOf (s : PlayerRegenState) (power : Nat) : Rat :=
  nonManaPctFold power s.effects
    (powerBaseAdd power (manaAddOf s) s.rates)

def preTruncs (s : PlayerRegenState) : PreTruncs :=
  let polymorphed : Bool := isPolymorphed s.polyHolders
  let hpTotal : Rat :=
    if s.health ≥ s.maxHealth then 0
    else
      healthAddValue polymorphed s.inCombat
          (isStandingUp s.standState) s.maxHealth
          (regenHpPerSpirit s.classId s.spirit) s.effects
          s.rates
        + s.carryHealthRegen
  ⟨hpTotal, (if hpTotal < 0 then 0 else hpTotal),
    powerAddOf s powerMana, powerAddOf s powerRage,
    powerAddOf s powerEnergy⟩

/-! ## Shared fixtures (local mirrors of the theorem probes) -/

def fxSums : List AuraEffectLite :=
  [⟨85, 10, 0, 0⟩, ⟨85, -4, 0, 0⟩, ⟨29, 99, 0, 0⟩,
    ⟨110, 50, 0, 0⟩, ⟨110, 100, 0, 0⟩,
    ⟨110, 100, 1, 0⟩, ⟨134, 30, 0, 0⟩]

def fxHealth : List AuraEffectLite :=
  [⟨88, 50, 0, 0⟩, ⟨84, 5, 0, 2000⟩, ⟨161, 10, 0, 0⟩]

def fxDuring : List AuraEffectLite := [⟨116, 50, 0, 0⟩]

def fxDuringPair : List AuraEffectLite :=
  [⟨116, 50, 0, 0⟩, ⟨116, 50, 0, 0⟩]

/-- Fresh food post-apply (EXC-REG-1 closed):
the 0-to-5000 default has run. -/
def fxFoodFresh : List AuraEffectLite :=
  [⟨84, 100, 0, 5000⟩]

def fxRagePct : List AuraEffectLite :=
  [⟨110, 100, 1, 0⟩]

def fxInterrupt50 : List AuraEffectLite :=
  [⟨134, 50, 0, 0⟩]

def fxInterrupt : List AuraEffectLite := [⟨94, 0, 0, 0⟩]

def fxEnergyPct : List AuraEffectLite :=
  [⟨110, 50, 3, 0⟩]

def fxFocusPct : List AuraEffectLite :=
  [⟨110, 100, 2, 0⟩]

def fxPctMisc0 : List AuraEffectLite :=
  [⟨110, 100, 0, 0⟩]

def fxInterruptNeg : List AuraEffectLite :=
  [⟨134, -200, 0, 0⟩]

def fxInterruptCap : List AuraEffectLite :=
  [⟨134, 150, 0, 0⟩]

def fxInterruptNegSmall : List AuraEffectLite :=
  [⟨134, -20, 0, 0⟩]

def fxBonus : List AuraEffectLite := [⟨161, 10, 0, 0⟩]

def fxFoodSlow : List AuraEffectLite :=
  [⟨84, 5, 0, 4000⟩]

/-- Polymorph spell row (mage, confuse, silence). -/
def rowPoly : SpellLite := ⟨3, 0, 5, 1⟩

/-- Armor-flagged row (EXC-REG-3: Rust still reads poly). -/
def rowArmorPoly : SpellLite := ⟨3, 0x12000000, 5, 1⟩

def rowWrongFam : SpellLite := ⟨4, 0, 5, 1⟩
def rowWrongAura : SpellLite := ⟨3, 0, 6, 1⟩
def rowWrongPrev : SpellLite := ⟨3, 0, 5, 0⟩

def holderPoly : PolyHolder := ⟨118, true, some rowPoly⟩
def holderArmor : PolyHolder := ⟨122, true, some rowArmorPoly⟩
def holderNoT : PolyHolder := ⟨118, false, some rowPoly⟩
def holderMiss : PolyHolder := ⟨9999, true, none⟩
def holderWrongFam : PolyHolder := ⟨119, true, some rowWrongFam⟩
def holderWrongAura : PolyHolder :=
  ⟨120, true, some rowWrongAura⟩
def holderWrongPrev : PolyHolder :=
  ⟨121, true, some rowWrongPrev⟩

/-- Fresh living priest (spirit 100, empty pools, full rage). -/
def basePlayer : PlayerRegenState :=
  { alive := true
    inCombat := false
    classId := 5
    spirit := 100
    standState := 0
    polyHolders := []
    effects := []
    health := 0
    maxHealth := 1000
    mana := 0
    maxMana := 1000
    rage := 100
    maxRage := 1000
    energy := 0
    maxEnergy := 100
    regenTimerMs := 0
    carryHealthRegen := 0
    fiveSecTimerMs := 0
    fiveSecSpell := 0
    rates := defaultRates }

def baseBeast : CreatureRegenState :=
  { timerMs := 1000
    inCombat := false
    health := 0
    maxHealth := 90
    mana := 0
    maxMana := 60 }

/-! ## Player traces -/

structure PTrace where
  name : String
  rates : RateInputs
  init : PlayerRegenState
  steps : List (Nat × (PlayerRegenState → PlayerRegenState))

def idOv : PlayerRegenState → PlayerRegenState := id

def pTraces : List PTrace :=
  [ { name := "fresh-priest", rates := ratesDefault,
      init := basePlayer,
      steps := [(100, idOv), (100, idOv), (1800, idOv),
        (2000, idOv)] }
  , { name := "gate-boundary", rates := ratesDefault,
      init :=
        { basePlayer with
          regenTimerMs := 2000
          health := 500
          mana := 500
          rage := 500
          energy := 50 },
      steps := [(1999, idOv), (1, idOv)] }
  , { name := "deep-overshoot", rates := ratesDefault,
      init := { basePlayer with regenTimerMs := 500 },
      steps := [(3000, idOv), (100, idOv)] }
  , { name := "dead-countdown", rates := ratesDefault,
      init :=
        { basePlayer with
          alive := false
          regenTimerMs := 500
          fiveSecTimerMs := 5000
          fiveSecSpell := 7
          health := 500
          mana := 500 },
      steps :=
        [(100, idOv),
          (100, fun s => { s with alive := true })] }
  , { name := "five-flip", rates := ratesDefault,
      init :=
        { basePlayer with
          effects := fxInterrupt50
          fiveSecTimerMs := 100
          fiveSecSpell := 7 },
      steps := [(100, idOv), (100, idOv)] }
  , { name := "five-hold", rates := ratesDefault,
      init :=
        { basePlayer with
          effects := fxInterrupt50
          fiveSecTimerMs := 101
          fiveSecSpell := 7 },
      steps := [(100, idOv), (1, idOv)] }
  , { name := "five-chain", rates := ratesDefault,
      init :=
        { basePlayer with
          fiveSecTimerMs := 5000
          fiveSecSpell := 9 },
      steps := [(100, idOv), (4900, idOv), (100, idOv)] }
  , { name := "combat-gates", rates := ratesDefault,
      init :=
        { basePlayer with
          inCombat := true
          health := 500
          mana := 500
          rage := 500
          energy := 50 },
      steps :=
        [(100, idOv),
          (2000, fun s => { s with effects := fxDuring }),
          (2000,
            fun s =>
              { s with
                inCombat := false
                effects := fxInterrupt })] }
  , { name := "poly-tick", rates := ratesDefault,
      init :=
        { basePlayer with polyHolders := [holderPoly] },
      steps :=
        [(100, idOv),
          (2000,
            fun s => { s with polyHolders := [holderArmor] }),
          (2000,
            fun s => { s with polyHolders := [holderNoT] })] }
  , { name := "neg-rate", rates := ratesNegHealth,
      init := { basePlayer with health := 500 },
      steps := [(100, idOv), (2000, idOv)] }
  , { name := "sit-food", rates := ratesDefault,
      init :=
        { basePlayer with
          standState := 1
          effects := fxHealth },
      steps := [(100, idOv), (2000, idOv)] }
  ]

def pStepLine (t : PTrace) (idx : Nat)
    (s : PlayerRegenState)
    (step : Nat × (PlayerRegenState → PlayerRegenState)) :
    (String × String × String) × PlayerRegenState :=
  let (diff, ov) := step
  let pre := ov s
  let (post, fired) := playerRegenStep pre diff
  let counted :=
    fiveSecClear pre.fiveSecTimerMs pre.fiveSecSpell diff
  let ticked : PlayerRegenState :=
    { pre with
      fiveSecTimerMs := counted.1
      fiveSecSpell := counted.2 }
  let pt : PreTruncs :=
    if fired then preTruncs ticked else zeroPre
  let inj :=
    jObj [("trace", jStr t.name), ("step", toString idx),
      ("diff", toString diff), ("rates", jRates t.rates),
      ("pre", jPlayerState pre)]
  let outj :=
    jObj [("fired", jBool fired),
      ("post", jPlayerState post), ("pre", jPre pt)]
  (("regen_step", inj, outj), post)

def pTraceLines (t : PTrace) :
    List (String × String × String) :=
  let s0 : PlayerRegenState :=
    { t.init with rates := ratesOf t.rates }
  let (_, lines, _) :=
    t.steps.foldl
      (fun (acc : Nat × List (String × String × String)
          × PlayerRegenState) step =>
        let (idx, ls, st) := acc
        let (line, st') := pStepLine t idx st step
        (idx + 1, ls ++ [line], st'))
      (0, [], s0)
  lines

/-! ## Creature traces -/

structure CTrace where
  name : String
  kind : String
  init : CreatureRegenState
  steps : List (Nat × (CreatureRegenState → CreatureRegenState))

/-- Routing arms by fixture kind (C-REG-1). -/
def kindBools : String → (Bool × Bool × Bool)
  | "pet" => (true, false, false)
  | "totem" => (false, true, false)
  | "null" => (false, false, true)
  | _ => (false, false, false)

def cIdOv : CreatureRegenState → CreatureRegenState := id

def cTraces : List CTrace :=
  [ { name := "creature-cadence", kind := "normal",
      init := baseBeast,
      steps := [(999, cIdOv), (1, cIdOv)] }
  , { name := "creature-overshoot", kind := "normal",
      init := { baseBeast with timerMs := 500 },
      steps := [(1500, cIdOv)] }
  , { name := "creature-freeze", kind := "normal",
      init :=
        { baseBeast with
          inCombat := true
          timerMs := 500
          health := 10
          mana := 10 },
      steps :=
        [(500, cIdOv),
          (500, fun s => { s with inCombat := false })] }
  , { name := "creature-pet", kind := "pet",
      init := baseBeast,
      steps := [(1000, cIdOv)] }
  , { name := "creature-totem", kind := "totem",
      init := baseBeast,
      steps := [(1000, cIdOv)] }
  , { name := "creature-null", kind := "null",
      init := baseBeast,
      steps := [(1000, cIdOv)] }
  , { name := "creature-cap", kind := "normal",
      init :=
        { baseBeast with health := 89, mana := 59 },
      steps := [(1000, cIdOv)] }
  , { name := "creature-trunc", kind := "normal",
      init :=
        { baseBeast with maxHealth := 91, maxMana := 61 },
      steps := [(1000, cIdOv)] }
  ]

def cStepLine (t : CTrace) (idx : Nat)
    (s : CreatureRegenState)
    (step : Nat × (CreatureRegenState → CreatureRegenState)) :
    (String × String × String) × CreatureRegenState :=
  let (diff, ov) := step
  let pre := ov s
  let (isPet, isTotem, kindNull) := kindBools t.kind
  let called : Bool :=
    creatureRegenCalled isPet isTotem kindNull
  -- The model step is the `regenerate_creature` body, which the
  -- caller reaches only when routing calls it (Rust
  -- `update_creature_ai` arms); unrouted kinds freeze exactly.
  let (stepped, firedHere) := creatureRegenStep pre diff
  let (post, fired) :=
    if called then (stepped, firedHere) else (pre, false)
  let inj :=
    jObj [("trace", jStr t.name), ("step", toString idx),
      ("kind", jStr t.kind), ("diff", toString diff),
      ("pre", jCreatureState pre)]
  let outj :=
    jObj [("called", jBool called),
      ("fired", jBool fired),
      ("post", jCreatureState post)]
  (("creature_step", inj, outj), post)

def cTraceLines (t : CTrace) :
    List (String × String × String) :=
  let (_, lines, _) :=
    t.steps.foldl
      (fun (acc : Nat × List (String × String × String)
          × CreatureRegenState) step =>
        let (idx, ls, st) := acc
        let (line, st') := cStepLine t idx st step
        (idx + 1, ls ++ [line], st'))
      (0, [], t.init)
  lines

/-! ## Vectors: spirit tables -/

def spiritHpPayload (classId word : Nat) :
    (String × String × String) :=
  ("spirit_hp",
    jObj [("class", toString classId),
      ("word", toString word)],
    jObj [("rat", jRat (regenHpPerSpirit classId (word : Rat)))])

def spiritHpPayloads : List (String × String × String) :=
  ([1, 2, 3, 4, 5, 7, 8, 9, 11].flatMap fun c =>
    [spiritHpPayload c 0, spiritHpPayload c 100])
    ++ [spiritHpPayload 1 17, spiritHpPayload 1 18,
      spiritHpPayload 4 15, spiritHpPayload 4 16,
      spiritHpPayload 7 12, spiritHpPayload 7 13,
      spiritHpPayload 3 12, spiritHpPayload 3 13,
      spiritHpPayload 2 1, spiritHpPayload 5 1,
      spiritHpPayload 9 1, spiritHpPayload 11 1,
      spiritHpPayload 0 100, spiritHpPayload 6 100,
      spiritHpPayload 10 100, spiritHpPayload 12 100]

def spiritMpPayload (classId word : Nat) :
    (String × String × String) :=
  ("spirit_mp",
    jObj [("class", toString classId),
      ("word", toString word)],
    jObj [("rat", jRat (regenMpPerSpirit classId (word : Rat)))])

def spiritMpPayloads : List (String × String × String) :=
  ([1, 2, 3, 4, 5, 7, 8, 9, 11].flatMap fun c =>
    [spiritMpPayload c 0, spiritMpPayload c 100])
    ++ [spiritMpPayload 6 100, spiritMpPayload 0 100]

/-! ## Vectors: aura sums -/

def auraPayload (fx : List AuraEffectLite) (wanted : Nat)
    (misc : Int) : (String × String × String) :=
  ("aura_sums",
    jObj [("fx", jArr (fx.map jEffect)),
      ("wanted", toString wanted),
      ("misc", toString misc)],
    jObj [("has", jBool (hasAuraType fx wanted)),
      ("total", toString (totalAuraModifier fx wanted)),
      ("bymisc",
        toString (totalAuraModifierByMisc fx wanted misc)),
      ("mult",
        jRat (totalAuraMultiplierByMisc fx wanted misc))])

def auraPayloads : List (String × String × String) :=
  [auraPayload fxSums 85 0, auraPayload fxSums 110 0,
    auraPayload fxSums 134 0, auraPayload fxSums 29 0,
    auraPayload fxSums 84 0, auraPayload [] 85 0,
    auraPayload fxHealth 88 0, auraPayload fxHealth 84 0,
    auraPayload fxHealth 161 0,
    auraPayload fxDuringPair 116 0,
    auraPayload fxRagePct 110 1, auraPayload fxRagePct 110 0]

/-! ## Vectors: mana pair -/

def manaPairPayload (classId word : Nat)
    (fx : List AuraEffectLite) :
    (String × String × String) :=
  let base : Rat := regenMpPerSpirit classId (word : Rat)
  let mult : Rat :=
    totalAuraMultiplierByMisc fx auraModPowerRegenPercent 0
  let mp5 : Int :=
    totalAuraModifierByMisc fx auraModPowerRegen 0
  let pct : Int :=
    manaRegenInterruptPct
      (totalAuraModifier fx auraModManaRegenInterrupt)
  let (full, interrupt) := manaRegenPair base fx
  ("mana_pair",
    jObj [("class", toString classId),
      ("word", toString word),
      ("fx", jArr (fx.map jEffect))],
    jObj [("base", jRat base), ("mult", jRat mult),
      ("mp5", toString mp5), ("pct", toString pct),
      ("full", jRat full), ("interrupt", jRat interrupt)])

def manaPairPayloads : List (String × String × String) :=
  [manaPairPayload 5 100 [], manaPairPayload 5 100 fxSums,
    manaPairPayload 5 100 fxInterruptCap,
    manaPairPayload 5 100 fxInterruptNegSmall,
    manaPairPayload 1 100 fxSums,
    manaPairPayload 7 100 [], manaPairPayload 11 50 [],
    manaPairPayload 5 0 []]

-- Extra rate shapes for the power/health vectors.
def ratesRageHalf : RateInputs :=
  ⟨f1_0, f1_0, f0_5, f1_0, f1_0⟩
def ratesRageNeg : RateInputs :=
  ⟨f1_0, f1_0, fneg1_0, f1_0, f1_0⟩
def ratesEnergy25 : RateInputs :=
  ⟨f1_0, f1_0, f1_0, f1_0, r2_5⟩
def ratesManaZero : RateInputs :=
  ⟨f1_0, f0_0, f1_0, f1_0, f1_0⟩
def ratesMana2 : RateInputs :=
  ⟨f1_0, f2_0, f1_0, f1_0, f1_0⟩

/-! ## Vectors: power step -/

structure PowerCase where
  power : Nat
  cur : Nat
  max : Nat
  classId : Nat
  word : Nat
  fx : List AuraEffectLite
  rates : RateInputs
  armed : Bool

def powerPayload (c : PowerCase) :
    (String × String × String) :=
  let s : PlayerRegenState :=
    { basePlayer with
      classId := c.classId
      spirit := (c.word : Rat)
      effects := c.fx
      rates := ratesOf c.rates
      fiveSecTimerMs := if c.armed then 5000 else 0
      fiveSecSpell := if c.armed then 7 else 0 }
  let add : Rat := powerAddOf s c.power
  let post : Nat :=
    regeneratePower c.power c.cur c.max (manaAddOf s) c.fx
      (ratesOf c.rates)
  ("power_step",
    jObj [("power", toString c.power),
      ("cur", toString c.cur), ("max", toString c.max),
      ("class", toString c.classId),
      ("word", toString c.word),
      ("fx", jArr (c.fx.map jEffect)),
      ("rates", jRates c.rates),
      ("armed", jBool c.armed)],
    jObj [("add", jRat add), ("post", toString post)])

def powerPayloads : List (String × String × String) :=
  [⟨0, 0, 1000, 5, 100, [], ratesDefault, false⟩,
    ⟨0, 0, 1000, 5, 100, fxInterrupt50, ratesDefault,
      true⟩,
    ⟨0, 0, 1000, 5, 100, fxSums, ratesDefault, true⟩,
    ⟨0, 990, 1000, 5, 100, fxSums, ratesDefault, false⟩,
    ⟨0, 500, 1000, 5, 100, fxInterruptNeg, ratesDefault,
      true⟩,
    ⟨1, 100, 1000, 5, 100, [], ratesDefault, false⟩,
    ⟨1, 10, 1000, 5, 100, [], ratesDefault, false⟩,
    ⟨1, 20, 1000, 5, 100, [], ratesDefault, false⟩,
    ⟨1, 21, 1000, 5, 100, [], ratesDefault, false⟩,
    ⟨1, 100, 1000, 5, 100, fxRagePct, ratesDefault,
      false⟩,
    ⟨1, 100, 1000, 5, 100, fxPctMisc0, ratesDefault,
      false⟩,
    ⟨1, 100, 1000, 5, 100, [], ratesRageHalf, false⟩,
    ⟨1, 100, 1000, 5, 100, [], ratesRageNeg, false⟩,
    ⟨3, 0, 100, 5, 100, [], ratesDefault, false⟩,
    ⟨3, 90, 100, 5, 100, [], ratesDefault, false⟩,
    ⟨3, 0, 100, 5, 100, [], ratesEnergy25, false⟩,
    ⟨3, 0, 100, 5, 100, fxEnergyPct, ratesDefault,
      false⟩,
    ⟨2, 30, 100, 5, 100, [], ratesDefault, false⟩,
    ⟨2, 30, 100, 5, 100, fxFocusPct, ratesDefault,
      false⟩,
    ⟨4, 50, 100, 5, 100, [], ratesDefault, false⟩,
    ⟨0, 500, 1000, 5, 100, [], ratesManaZero, false⟩,
    ⟨0, 0, 1000, 5, 100, [], ratesMana2, false⟩].map
    powerPayload

/-! ## Vectors: health step -/

structure HealthCase where
  cur : Nat
  max : Nat
  carry : F32Input
  poly : Bool
  combat : Bool
  stand : Nat
  classId : Nat
  word : Nat
  fx : List AuraEffectLite
  rates : RateInputs

def healthPayload (c : HealthCase) :
    (String × String × String) :=
  let carry : Rat := f32ToRat c.carry.bits
  let hpPer : Rat := regenHpPerSpirit c.classId (c.word : Rat)
  let total : Rat :=
    if c.cur ≥ c.max then 0
    else
      healthAddValue c.poly c.combat
          (isStandingUp c.stand) c.max hpPer c.fx
          (ratesOf c.rates)
        + carry
  let clamped : Rat := if total < 0 then 0 else total
  let (hp, carryOut) :=
    regenerateHealthStep c.cur c.max carry c.poly c.combat
      c.stand hpPer c.fx (ratesOf c.rates)
  ("health_step",
    jObj [("cur", toString c.cur), ("max", toString c.max),
      ("carry", jFloat c.carry), ("poly", jBool c.poly),
      ("combat", jBool c.combat),
      ("stand", toString c.stand),
      ("class", toString c.classId),
      ("word", toString c.word),
      ("fx", jArr (c.fx.map jEffect)),
      ("rates", jRates c.rates)],
    jObj [("total", jRat total),
      ("clamped", jRat clamped), ("hp", toString hp),
      ("carry", jRat carryOut)])

def healthPayloads : List (String × String × String) :=
  [⟨0, 1000, f0_0, true, false, 0, 5, 100, [],
    ratesDefault⟩,
    ⟨0, 1000, f0_0, true, false, 1, 5, 100, fxHealth,
      ratesDefault⟩,
    ⟨0, 1000, f0_0, false, false, 0, 5, 100, [],
      ratesDefault⟩,
    ⟨0, 1000, f0_0, false, false, 1, 5, 100, fxHealth,
      ratesDefault⟩,
    ⟨500, 1000, f0_0, false, true, 0, 5, 100,
      fxDuringPair, ratesDefault⟩,
    ⟨500, 1000, f0_0, false, true, 0, 5, 100, [],
      ratesDefault⟩,
    ⟨500, 1000, f0_0, false, true, 0, 5, 100, fxBonus,
      ratesDefault⟩,
    ⟨1000, 1000, r0_4, false, false, 0, 5, 100, [],
      ratesDefault⟩,
    ⟨990, 1000, f0_0, false, false, 0, 5, 100, [],
      ratesDefault⟩,
    ⟨500, 1000, f0_0, false, false, 0, 5, 100, [],
      ratesNegHealth⟩,
    ⟨500, 1000, r0_8, false, false, 0, 5, 100, [],
      ratesNegHealth⟩,
    ⟨0, 1000, r0_8, false, false, 0, 5, 100, [],
      ratesDefault⟩,
    ⟨0, 1000, f0_0, false, false, 0, 5, 100, fxFoodSlow,
      ratesDefault⟩,
    ⟨0, 1000, f0_0, false, false, 0, 5, 100,
      fxFoodFresh, ratesDefault⟩,
    ⟨0, 1000, f0_0, false, false, 7, 5, 100, fxHealth,
      ratesDefault⟩].map healthPayload

/-! ## Vectors: regenerate-all routing -/

structure AllCase where
  combat : Bool
  holders : List PolyHolder
  fx : List AuraEffectLite
  classId : Nat
  word : Nat
  stand : Nat
  hp : Nat
  maxhp : Nat
  carry : F32Input
  mana : Nat
  maxmana : Nat
  rage : Nat
  maxrage : Nat
  energy : Nat
  maxenergy : Nat
  armed : Bool
  rates : RateInputs

def allPayload (c : AllCase) :
    (String × String × String) :=
  let s : PlayerRegenState :=
    { basePlayer with
      inCombat := c.combat
      polyHolders := c.holders
      effects := c.fx
      classId := c.classId
      spirit := (c.word : Rat)
      standState := c.stand
      health := c.hp
      maxHealth := c.maxhp
      carryHealthRegen := f32ToRat c.carry.bits
      mana := c.mana
      maxMana := c.maxmana
      rage := c.rage
      maxRage := c.maxrage
      energy := c.energy
      maxEnergy := c.maxenergy
      fiveSecTimerMs := if c.armed then 5000 else 0
      fiveSecSpell := if c.armed then 7 else 0
      rates := ratesOf c.rates }
  let post : PlayerRegenState := regenerateAll s
  let hg : Bool :=
    healthGate s.inCombat
      (hasAuraType s.effects auraModRegenDuringCombat)
      (hasAuraType s.effects auraModHealthRegenInCombat)
      (isPolymorphed s.polyHolders)
  let rg : Bool :=
    rageGate s.inCombat
      (hasAuraType s.effects auraInterruptRegen)
  ("regen_all",
    jObj [("combat", jBool c.combat),
      ("poly", jArr (c.holders.map jHolder)),
      ("fx", jArr (c.fx.map jEffect)),
      ("class", toString c.classId),
      ("word", toString c.word),
      ("stand", toString c.stand),
      ("hp", toString c.hp), ("maxhp", toString c.maxhp),
      ("carry", jFloat c.carry),
      ("mana", toString c.mana),
      ("maxmana", toString c.maxmana),
      ("rage", toString c.rage),
      ("maxrage", toString c.maxrage),
      ("energy", toString c.energy),
      ("maxenergy", toString c.maxenergy),
      ("armed", jBool c.armed),
      ("rates", jRates c.rates)],
    jObj [("hg", jBool hg), ("rg", jBool rg),
      ("hp", toString post.health),
      ("carry", jRat post.carryHealthRegen),
      ("rage", toString post.rage),
      ("energy", toString post.energy),
      ("mana", toString post.mana), ("pre", jPre (preTruncs s))])

def regenAllPayloads : List (String × String × String) :=
  [⟨false, [], [], 5, 100, 0, 500, 1000, f0_0, 500, 1000,
    500, 1000, 50, 100, false, ratesDefault⟩,
    ⟨true, [], [], 5, 100, 0, 500, 1000, f0_0, 500, 1000,
      500, 1000, 50, 100, true, ratesDefault⟩,
    ⟨true, [], fxDuring, 5, 100, 0, 500, 1000, f0_0, 500,
      1000, 500, 1000, 50, 100, false, ratesDefault⟩,
    ⟨true, [], fxBonus, 5, 100, 0, 500, 1000, f0_0, 500,
      1000, 500, 1000, 50, 100, false, ratesDefault⟩,
    ⟨true, [holderPoly], [], 5, 100, 0, 500, 1000, f0_0,
      500, 1000, 500, 1000, 50, 100, false,
      ratesDefault⟩,
    ⟨false, [], fxInterrupt, 5, 100, 0, 500, 1000, f0_0,
      500, 1000, 500, 1000, 50, 100, false,
      ratesDefault⟩,
    ⟨false, [], fxDuring, 5, 100, 0, 500, 1000, f0_0,
      500, 1000, 500, 1000, 50, 100, false,
      ratesDefault⟩,
    ⟨false, [], [], 5, 100, 0, 1000, 1000, r0_4, 500,
      1000, 500, 1000, 50, 100, false, ratesDefault⟩].map
    allPayload

/-! ## Vectors: five-second rule, take-power, polymorph -/

def armPayload (spell : Nat) :
    (String × String × String) :=
  let (timer, kept) := armFiveSec spell
  ("five_sec_arm", jObj [("spell", toString spell)],
    jObj [("timer", toString timer),
      ("spell", toString kept)])

def armPayloads : List (String × String × String) :=
  [armPayload 0, armPayload 7, armPayload 12345]

def tick5Payload (timer spell diff : Nat) :
    (String × String × String) :=
  let (timerOut, spellOut) := fiveSecClear timer spell diff
  ("five_sec_tick",
    jObj [("timer", toString timer),
      ("spell", toString spell), ("diff", toString diff)],
    jObj [("timer", toString timerOut),
      ("spell", toString spellOut)])

def tick5Payloads : List (String × String × String) :=
  [tick5Payload 0 5 100, tick5Payload 5000 7 4999,
    tick5Payload 5000 7 5000, tick5Payload 5000 7 6000,
    tick5Payload 1 9 1, tick5Payload 100 7 100,
    tick5Payload 101 7 100]

def read5Payload (timer : Nat) :
    (String × String × String) :=
  ("five_sec_read", jObj [("timer", toString timer)],
    jObj [("under", jBool (underLastManaUse timer))])

def read5Payloads : List (String × String × String) :=
  [read5Payload 0, read5Payload 1, read5Payload 5000]

def takePowerPayload (spell power cost ex2 : Nat) :
    (String × String × String) :=
  let arms : Bool := takePowerArmsFiveSec power cost ex2
  let (timer, kept) :=
    if arms then armFiveSec spell else (0, 0)
  ("take_power",
    jObj [("spell", toString spell),
      ("power", toString power), ("cost", toString cost),
      ("ex2", toString ex2)],
    jObj [("arms", jBool arms),
      ("timer", toString timer),
      ("spell", toString kept)])

def takePowerPayloads : List (String × String × String) :=
  [takePowerPayload 9101 0 50 0,
    takePowerPayload 9102 0 50 0x02000000,
    takePowerPayload 9103 0 0 0,
    takePowerPayload 9104 3 50 0]

def polyPayload (holders : List PolyHolder) :
    (String × String × String) :=
  ("poly",
    jObj [("holders", jArr (holders.map jHolder))],
    jObj [("poly", jBool (isPolymorphed holders))])

def polyPayloads : List (String × String × String) :=
  [polyPayload [holderPoly], polyPayload [holderNoT],
    polyPayload [holderMiss],
    polyPayload [holderWrongFam],
    polyPayload [holderWrongAura],
    polyPayload [holderWrongPrev],
    polyPayload [holderArmor],
    polyPayload [holderNoT, holderPoly, holderMiss],
    polyPayload []]

/-! ## Assembly -/

def allPayloads : List (String × String × String) :=
  (pTraces.flatMap pTraceLines)
    ++ (cTraces.flatMap cTraceLines)
    ++ spiritHpPayloads
    ++ spiritMpPayloads
    ++ auraPayloads
    ++ manaPairPayloads
    ++ powerPayloads
    ++ healthPayloads
    ++ regenAllPayloads
    ++ armPayloads
    ++ tick5Payloads
    ++ read5Payloads
    ++ takePowerPayloads
    ++ polyPayloads

def withIds : Nat → List (String × String × String) → List String
  | _, [] => []
  | n, (fn, inj, outj) :: rest =>
    jObj [("id", toString n), ("fn", jStr fn),
      ("in", inj), ("lean", outj)] :: withIds (n + 1) rest

/-- The golden JSONL lines, IDs assigned sequentially from 0. -/
def regenGoldenLines : List String := withIds 0 allPayloads

end AzerothSpec.RegenGen
