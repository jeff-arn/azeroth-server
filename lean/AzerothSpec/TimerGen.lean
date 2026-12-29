/-
Golden-TRACE generator over the timer (swing / cast / aura) models
(slice W3-s4, JEF-319).

`lake exe oracle timer-trace` prints one JSON object per line (JSONL)
to stdout. Each line pins one scripted timer step to the model's
post-step state:

  {"id":0,"fn":"swing_step",
   "in":{"trace":"swing-basic","step":0,"now":0,...},
   "lean":{"timers":{"main":2000,"off":0},...}}

Schema notes (the Rust DRT in
`vmangos-rs/crates/mangos-map/src/timer_trace_tests.rs` parses exactly
this shape; keep the two in sync):

* `"fn"` is one of `swing_step`, `haste_step`, `cast_step`,
  `aura_step`, `phase_step`.
* `"in"` carries the step inputs: `trace` (scenario name), `step`
  (0-based index within the trace), `now` (scripted `Map.now_ms`
  before the step; `now` advances by `diff` every step so the
  sequence is a scripted clock), `diff` (the tick length), plus the
  family inputs below.
* `"lean"` carries the FULL post-step state the Rust side diffs
  against the real machine after replaying the step.
* `f32` inputs (swing attack-time fields, channel ranges) use the
  `{"bits","num","den","label"}` shape from `AzerothSpec.Gen`
  (`jFloat`): both sides evaluate the EXACT value of identical bits.
  Swing fields and range/distance values are exact-binary-chosen so
  the Rust `f32` arithmetic agrees exactly; haste pcts/fields are
  compared as exact rationals reconstructed from `f32` bits.
* Every other value is an integer (signed where noted), bool, or
  string over the same safe alphabet as `AzerothSpec.Gen`.

Branch intent: the traces below step every modeled timer behavior
with its boundaries (diff = remaining-1 still waiting / diff =
remaining fires for swings, preparing casts, channels, periodic
ticks, and holder durations; pushback clamp at full remaining;
drain clock boundaries; range strictness). Each named EXC-TMR-*
divergence has at least one pinning step asserting the modeled Rust
side; the Rust test records a hit per EXC and fails on an empty
list. Time stays far below 2^31 on every step (the `Nat`-time
idealization's scope bound).
-/

import AzerothSpec.Swing
import AzerothSpec.Cast
import AzerothSpec.Aura
import AzerothSpec.Gen

namespace AzerothSpec.TimerGen

open AzerothSpec.Swing
open AzerothSpec.Cast
open AzerothSpec.Aura
open AzerothSpec.Gen
open AzerothSpec.Timer

/-! ## Shared JSON helpers (beyond `AzerothSpec.Gen`) -/

def jArr (xs : List String) : String :=
  "[" ++ joinWith "," xs ++ "]"

def jRatField (q : Rat) : String := jRat q

def jOptNat : Option Nat → String
  | some n => toString n
  | none => "null"

/-! ## Swing traces -/

/-- Swing step actions: `tick` runs the full AI timer tick
(decrement + melee step); `enter-new` / `enter-switch` run combat
entry (`attackStart`) with no victim / with a prior victim. -/
inductive SwingAction where
  | tick
  | enterNew
  | enterSwitch
deriving DecidableEq

def swingActionName : SwingAction → String
  | .tick => "tick"
  | .enterNew => "enter-new"
  | .enterSwitch => "enter-switch"

structure SwingStep where
  action : SwingAction
  diff : Nat
  reach : Bool
  occupied : Bool
  killVictim : Bool
  killAttacker : Bool

/-- Shorthand: a plain tick with victim in reach, slot free. -/
def swTick (diff : Nat) : SwingStep :=
  ⟨.tick, diff, true, false, false, false⟩

structure SwingTrace where
  name : String
  mainField : F32Input
  offField : F32Input
  haveOffhand : Bool
  initMain : Nat
  initOff : Nat
  initVictim : Bool
  steps : List SwingStep
  /-- JEF-543 Proposal A: faced twin of an unfaced trace. The Rust
  replay stages in-reach victims behind the attacker by default
  (unfaced); a faced trace stages them ahead instead, so its
  ready-hand ticks swing. Defaults false (legacy unfaced
  staging). -/
  faced : Bool := false

def f2000 : F32Input := ⟨1157234688, "2000.0"⟩
def f1500 : F32Input := ⟨1153138688, "1500.0"⟩
def f1000 : F32Input := ⟨1148846080, "1000.0"⟩
def f1999_5 : F32Input := ⟨1157230592, "1999.5"⟩
def f0_0 : F32Input := ⟨0, "0.0"⟩

def swingTraces : List SwingTrace :=
  [ { name := "swing-decrement", mainField := f2000, offField := f1500,
      haveOffhand := false, initMain := 2000, initOff := 1500,
      initVictim := false,
      steps := [⟨.tick, 1999, false, false, false, false⟩,
        ⟨.tick, 1, false, false, false, false⟩,
        ⟨.tick, 5000, false, false, false, false⟩] }
  , { name := "swing-basic", mainField := f2000, offField := f2000,
      haveOffhand := false, initMain := 0, initOff := 0,
      initVictim := true,
      steps := [swTick 0, swTick 1999, swTick 1] }
  , { name := "swing-offhand", mainField := f2000, offField := f1500,
      haveOffhand := true, initMain := 0, initOff := 0,
      initVictim := true,
      steps := [swTick 0, swTick 1500, swTick 500] }
  , { name := "swing-basic-faced", mainField := f2000, offField := f2000,
      haveOffhand := false, initMain := 0, initOff := 0,
      initVictim := true, faced := true,
      steps := [swTick 0, swTick 1999, swTick 1] }
  , { name := "swing-offhand-faced", mainField := f2000, offField := f1500,
      haveOffhand := true, initMain := 0, initOff := 0,
      initVictim := true, faced := true,
      steps := [swTick 0, swTick 1500, swTick 500] }
  , { name := "swing-trunc", mainField := f1999_5, offField := f0_0,
      haveOffhand := true, initMain := 0, initOff := 0,
      initVictim := true,
      steps := [swTick 0, swTick 1999] }
  , { name := "swing-blocked-cast", mainField := f2000, offField := f2000,
      haveOffhand := false, initMain := 500, initOff := 0,
      initVictim := true,
      steps := [⟨.tick, 500, true, true, false, false⟩, swTick 0] }
  , { name := "swing-reach", mainField := f2000, offField := f2000,
      haveOffhand := false, initMain := 0, initOff := 0,
      initVictim := true,
      steps := [swTick 0, ⟨.tick, 2000, false, false, false, false⟩,
        ⟨.tick, 100, false, false, false, false⟩, swTick 0] }
  , { name := "swing-stop", mainField := f2000, offField := f2000,
      haveOffhand := false, initMain := 0, initOff := 0,
      initVictim := true,
      steps := [swTick 0,
        ⟨.tick, 0, true, false, true, false⟩,
        ⟨.tick, 100, true, false, false, false⟩] }
  , { name := "swing-entry", mainField := f2000, offField := f2000,
      haveOffhand := false, initMain := 1234, initOff := 567,
      initVictim := false,
      steps := [⟨.enterNew, 0, true, false, false, false⟩,
        ⟨.enterSwitch, 0, true, false, false, false⟩] }
  ]

structure SwingState where
  timers : SwingTimers
  hasVictim : Bool
  victimAlive : Bool
  attackerAlive : Bool

def swingInit (t : SwingTrace) : SwingState :=
  ⟨⟨t.initMain, t.initOff⟩, t.initVictim, true, true⟩

structure SwingOut where
  state : SwingState
  mainSwung : Bool
  offSwung : Bool
  stopped : Bool

/-- One swing fold step. Kills apply before the tick (the Rust test
deals lethal damage before `update_ai`); a stop clears the victim
(`attack_stop`); entry actions touch only the timers + victim. -/
def swingRunStep (t : SwingTrace) (st : SwingState) (s : SwingStep) :
    SwingOut :=
  match s.action with
  | .enterNew =>
    { state := ⟨attackStart st.timers false t.haveOffhand
        (f32ToRat t.offField.bits), true, st.victimAlive,
        st.attackerAlive⟩,
      mainSwung := false, offSwung := false, stopped := false }
  | .enterSwitch =>
    { state := ⟨attackStart st.timers true t.haveOffhand
        (f32ToRat t.offField.bits), true, st.victimAlive,
        st.attackerAlive⟩,
      mainSwung := false, offSwung := false, stopped := false }
  | .tick =>
    let victimAlive := if s.killVictim then false else st.victimAlive
    let attackerAlive :=
      if s.killAttacker then false else st.attackerAlive
    -- Facing mirror (JEF-543 arm 1 + Proposal A): the Rust replay
    -- stages every in-reach victim 3.0yd behind the attacker
    -- (`timer_trace_tests` `replay_swing`: `base.x - 3.0`, attacker
    -- facing +x), i.e. outside the 2*PI/3 front arc beyond 1.4yd —
    -- unfaced — except `*-faced` traces, staged ahead (faced).
    -- Out-of-reach rows never reach the facing check (the reach arm
    -- fires first). No new step shape: the flag derives from the
    -- reach bit and the trace name.
    let inp : MeleeInputs :=
      { hasVictim := st.hasVictim, attackerAlive := attackerAlive,
        victimAlive := victimAlive, castOccupied := s.occupied,
        meleeBlocked := false, canReach := s.reach,
        badFacing := s.reach && !t.faced,
        haveOffhand := t.haveOffhand,
        mainField := f32ToRat t.mainField.bits,
        offField := f32ToRat t.offField.bits }
    let out := updateAiStep st.timers s.diff inp
    let hasVictim := if out.stopped then false else st.hasVictim
    { state := ⟨out.timers, hasVictim, victimAlive, attackerAlive⟩,
      mainSwung := out.mainSwung, offSwung := out.offSwung,
      stopped := out.stopped }

def swingStepLine (t : SwingTrace) (idx now : Nat) (st : SwingState)
    (s : SwingStep) : ((String × String × String) × SwingState × Nat) :=
  let out := swingRunStep t st s
  let inj := jObj
    [ ("trace", jStr t.name), ("step", toString idx)
    , ("now", toString now), ("diff", toString s.diff)
    , ("action", jStr (swingActionName s.action))
    , ("reach", jBool s.reach), ("occupied", jBool s.occupied)
    , ("killV", jBool s.killVictim), ("killA", jBool s.killAttacker)
    , ("offhand", jBool t.haveOffhand)
    , ("mainField", jFloat t.mainField), ("offField", jFloat t.offField) ]
  let outj := jObj
    [ ("timers", jObj [("main", toString out.state.timers.main),
        ("off", toString out.state.timers.off)])
    , ("mainSwung", jBool out.mainSwung)
    , ("offSwung", jBool out.offSwung)
    , ("stopped", jBool out.stopped)
    , ("hasVictim", jBool out.state.hasVictim)
    , ("victimAlive", jBool out.state.victimAlive)
    , ("attackerAlive", jBool out.state.attackerAlive) ]
  (("swing_step", inj, outj), out.state, now + s.diff)

def swingTraceLines (t : SwingTrace) : List (String × String × String) :=
  let (_, lines, _) := t.steps.foldl
    (fun (acc : Nat × List (String × String × String) × SwingState × Nat) s =>
      let (idx, ls, st, now) := acc
      let (line, st', now') := swingStepLine t idx now st s
      (idx + 1, ls ++ [line], st', now'))
    (0, [], swingInit t, 0)
  lines

/-! ## Haste traces -/

/-- One haste recompute: the held effects as `(auraType, amount)`
pairs in holder order. The Rust test clears all haste holders,
installs exactly this list (one fabricated holder per effect, in
order), and calls the real `refresh_attack_speed`. Amounts are
exact-binary-chosen so `f32` agrees with the exact `Rat`. -/
structure HasteStep where
  effects : List (Nat × Int)

structure HasteTrace where
  name : String
  steps : List HasteStep

def hasteTraces : List HasteTrace :=
  [ { name := "haste-basic", steps := [⟨[(9, 100)]⟩] }
  , { name := "haste-routing", steps := [⟨[(138, 100), (3, 100)]⟩] }
  , { name := "haste-slow", steps := [⟨[(9, -100)]⟩] }
  , { name := "haste-ranged", steps := [⟨[(140, 300)]⟩] }
  , { name := "haste-apply-remove",
      steps := [⟨[(9, 100)]⟩, ⟨[]⟩] }
  , { name := "haste-zero", steps := [⟨[(9, 0)]⟩] }
  ]

structure HasteState where
  fields : AttackTimeFields
  pcts : AttackSpeedPct

def hasteInit : HasteState :=
  ⟨⟨2000, 2000, 2000⟩, neutralPct⟩

def hasteRunStep (st : HasteState) (s : HasteStep) : HasteState :=
  let new := hastePcts s.effects
  ⟨refreshAttackTimes st.fields st.pcts new, new⟩

def jHasteEffect (e : Nat × Int) : String :=
  jObj [("type", toString e.1), ("amt", toString e.2)]

def jPct (p : AttackSpeedPct) : String :=
  jObj [("main", jRat p.main), ("off", jRat p.off),
    ("ranged", jRat p.ranged)]

def jFields (f : AttackTimeFields) : String :=
  jObj [("main", jRat f.main), ("off", jRat f.off),
    ("ranged", jRat f.ranged)]

def hasteStepLine (t : HasteTrace) (idx : Nat) (st : HasteState)
    (s : HasteStep) : ((String × String × String) × HasteState) :=
  let st' := hasteRunStep st s
  let inj := jObj
    [ ("trace", jStr t.name), ("step", toString idx)
    , ("effects", jArr (s.effects.map jHasteEffect)) ]
  let outj := jObj [("pcts", jPct st'.pcts), ("fields", jFields st'.fields)]
  (("haste_step", inj, outj), st')

def hasteTraceLines (t : HasteTrace) : List (String × String × String) :=
  let (_, lines, _) := t.steps.foldl
    (fun (acc : Nat × List (String × String × String) × HasteState) s =>
      let (idx, ls, st) := acc
      let (line, st') := hasteStepLine t idx st s
      (idx + 1, ls ++ [line], st'))
    (0, [], hasteInit)
  lines

/-! ## Cast traces -/

/- Cast units: 0 = caster player P0, 1 = other player P1,
2 = creature C. -/

/-- Fixture spell params: the DBC + flag inputs the Lean steps
read. All spell mods are identity in these traces (no mod holders
installed), so modded values equal raw values; the Rust test
cross-checks the fixture row before each step. -/
structure CastFixture where
  spellId : Nat
  ctMissing : Bool
  ctCast : Int
  ctPerLevel : Int
  ctBase : Int
  ctMin : Int
  pushback : Bool
  cancels : Bool
  chanDur : Bool
  chanCancel : Bool
  channeled : Bool
  rawDuration : Int
  mps : Int
  mpsl : Int
  power : Nat
  rangeBits : Nat
  rangeLabel : String
  noDist : Bool

def fxT1 : CastFixture :=
  ⟨9811, false, 2000, 0, 1, 0, true, false, false, false, false,
    0, 0, 0, 0, 0, "0.0", false⟩
def fxT2 : CastFixture :=
  ⟨9812, false, 10000, 0, 1, 0, true, false, false, false, false,
    0, 0, 0, 0, 0, "0.0", false⟩
def fxT3 : CastFixture :=
  ⟨9813, false, 2000, 0, 1, 0, true, true, false, false, false,
    0, 0, 0, 0, 0, "0.0", false⟩
def fxT4 : CastFixture :=
  ⟨9814, false, 2000, 0, 1, 0, false, false, false, false, false,
    0, 0, 0, 0, 0, "0.0", false⟩
def fxT5 : CastFixture :=
  ⟨9815, true, 0, 0, 1, 0, false, false, true, false, true,
    3000, 0, 0, 0, 0, "0.0", false⟩
def fxT6 : CastFixture :=
  ⟨9816, true, 0, 0, 1, 0, false, false, false, true, true,
    3000, 0, 0, 0, 0, "0.0", false⟩
def fxT7 : CastFixture :=
  ⟨9817, true, 0, 0, 1, 0, false, false, false, false, true,
    3000, 0, 0, 0, 0, "0.0", false⟩
def fxT8 : CastFixture :=
  ⟨9818, true, 0, 0, 1, 0, false, false, false, false, true,
    5000, 10, 0, 0, 0, "0.0", false⟩
def fxT9 : CastFixture :=
  ⟨9819, true, 0, 0, 1, 0, false, false, false, false, true,
    5000, 10, 0, 4294967294, 0, "0.0", false⟩
def fxT10 : CastFixture :=
  ⟨9820, true, 0, 0, 1, 0, false, false, false, false, true,
    5000, 0, 0, 0, 1092616192, "10.0", false⟩
def fxT11 : CastFixture :=
  ⟨9821, true, 0, 0, 1, 0, false, false, false, false, true,
    5000, 0, 0, 0, 1106247680, "30.0", false⟩
/-- No-dist-limit stand-in: JEF-322 gave it a 10-mana
per-second cost so the nodist trace proves drain as well as
decrement. -/
def fxT12 : CastFixture :=
  ⟨9822, true, 0, 0, 1, 0, false, false, false, false, true,
    5000, 10, 0, 0, 0, "0.0", true⟩
def fxT13 : CastFixture :=
  ⟨9823, false, 1000, 0, 1, 0, false, false, false, false, false,
    0, 0, 0, 0, 0, "0.0", false⟩
def fxT14 : CastFixture :=
  ⟨9824, false, 1000, 0, 1, 0, false, false, false, false, true,
    3000, 0, 0, 0, 0, "0.0", false⟩
def fxT17 : CastFixture :=
  ⟨9827, true, 0, 0, 1, 0, false, false, false, false, false,
    0, 0, 0, 0, 0, "0.0", false⟩
def fxT18 : CastFixture :=
  ⟨9828, false, 2000, 100, 1, 0, false, false, false, false, false,
    0, 0, 0, 0, 0, "0.0", false⟩

def castFixtureById : Nat → CastFixture
  | 9811 => fxT1
  | 9812 => fxT2
  | 9813 => fxT3
  | 9814 => fxT4
  | 9815 => fxT5
  | 9816 => fxT6
  | 9817 => fxT7
  | 9818 => fxT8
  | 9819 => fxT9
  | 9820 => fxT10
  | 9821 => fxT11
  | 9822 => fxT12
  | 9823 => fxT13
  | 9824 => fxT14
  | 9827 => fxT17
  | 9828 => fxT18
  | _ => fxT1

/-- Raw DBC cast time for a fixture (missing row reads 0;
rank `0`: the traces stage no ranked chain, matching the
skill-less/level-capped-zero Rust rank on their casters). -/
def fixtureRawCast (fx : CastFixture) : Nat :=
  if fx.ctMissing then 0
  else dbcCastTime fx.ctCast fx.ctPerLevel 0 fx.ctBase fx.ctMin

/-- Modded cast time under the identity mod, threaded through
the JEF-544 scaling half with neutral inputs (factor `1`, no
ranged-slot bonus: no trace stages haste, ranged pct, or the
ranged slot, so the scaled arms ride the Rust probes). -/
def fixtureCastTime (fx : CastFixture) : Nat :=
  scaledCastTime (moddedCastTime ((fixtureRawCast fx : Nat) : Rat)) 1 false

inductive CastAction where
  | start
  | tick
  | push
  | cancel
  | fabricate
deriving DecidableEq

def castActionName : CastAction → String
  | .start => "start"
  | .tick => "tick"
  | .push => "push"
  | .cancel => "cancel"
  | .fabricate => "fabricate"

structure CastStep where
  action : CastAction
  diff : Nat
  spell : Nat
  triggered : Bool
  target : Nat
  dxNum : Nat
  dxDen : Nat
  selfHit : Bool
  resistTotal : Int
  killTarget : Bool
  fabUnit : Nat
  fabHolder : Holder

def noHolder : Holder :=
  ⟨0, 0, 0, 0, []⟩

/-- Shorthands per action (unused fields defaulted). Distances are
`dxNum/dxDen` (denominator 1 except the exact-boundary trace). -/
def csStart (spell : Nat) (triggered : Bool) (target dx : Nat) : CastStep :=
  ⟨.start, 0, spell, triggered, target, dx, 1, false, 0, false, 0,
    noHolder⟩
def csTick (diff dx : Nat) : CastStep :=
  ⟨.tick, diff, 0, false, 0, dx, 1, false, 0, false, 0, noHolder⟩
def csTickFrac (diff num den : Nat) : CastStep :=
  ⟨.tick, diff, 0, false, 0, num, den, false, 0, false, 0, noHolder⟩
def csTickKill (diff dx : Nat) : CastStep :=
  ⟨.tick, diff, 0, false, 0, dx, 1, false, 0, true, 0, noHolder⟩
def csPush : CastStep :=
  ⟨.push, 0, 0, false, 0, 0, 1, false, 0, false, 0, noHolder⟩
def csPushResist (total : Int) : CastStep :=
  ⟨.push, 0, 0, false, 0, 0, 1, false, total, false, 0, noHolder⟩
def csPushSelf : CastStep :=
  ⟨.push, 0, 0, false, 0, 0, 1, true, 0, false, 0, noHolder⟩
def csCancel : CastStep :=
  ⟨.cancel, 0, 0, false, 0, 0, 1, false, 0, false, 0, noHolder⟩
def csFab (unit : Nat) (h : Holder) : CastStep :=
  ⟨.fabricate, 0, 0, false, 0, 0, 1, false, 0, false, unit, h⟩

/-- CS-9 fabricated holder: spell T5 from P0, one periodic effect
(period 2000, full timer), duration 5000. -/
def cs9Holder : Holder :=
  ⟨9815, 0, 5000, 5000,
    [some ⟨3, 10, 0, 2000, 2000, 0⟩, none, none]⟩

/-- EXC-TMR-15 decoy: same caster, different spell — a channel
shortening must leave it untouched. -/
def cs9Decoy : Holder :=
  ⟨9000, 0, 5000, 5000,
    [some ⟨3, 10, 0, 2000, 2000, 0⟩, none, none]⟩

structure CastTrace where
  name : String
  caster : Nat
  initMana : Nat
  initHealth : Nat
  steps : List CastStep

def castTraces : List CastTrace :=
  [ { name := "cast-init-tick", caster := 0, initMana := 100,
      initHealth := 100,
      steps := [csStart 9811 false 0 0, csTick 1999 0, csTick 1 0,
        csTick 100 0] }
  , { name := "cast-pushback-clamp", caster := 0, initMana := 100,
      initHealth := 100,
      steps := [csStart 9811 false 0 0, csTick 500 0, csPush, csPush,
        csTick 2000 0] }
  , { name := "cast-schedule", caster := 0, initMana := 100,
      initHealth := 100,
      steps := [csStart 9812 false 0 0, csTick 5000 0, csPush, csPush,
        csPush, csPush, csPush, csPush] }
  , { name := "cast-resist", caster := 0, initMana := 100,
      initHealth := 100,
      steps := [csStart 9814 false 0 0, csPush, csCancel,
        csStart 9811 false 0 0, csPushResist 100, csCancel] }
  , { name := "cast-resist-creature", caster := 2, initMana := 100,
      initHealth := 100,
      steps := [csStart 9811 false 2 0, csPush] }
  , { name := "cast-cancel-flag", caster := 0, initMana := 100,
      initHealth := 100,
      steps := [csStart 9813 false 0 0, csPush] }
  , { name := "cast-channel-shorten", caster := 0, initMana := 100,
      initHealth := 100,
      steps := [csFab 1 cs9Holder, csFab 0 cs9Holder, csFab 1 cs9Decoy,
        csStart 9815 false 1 0, csPush, csPush] }
  , { name := "cast-channel-shorten-zero", caster := 0, initMana := 100,
      initHealth := 100,
      steps := [csFab 1 cs9Holder, csFab 0 cs9Holder, csFab 1 cs9Decoy,
        csStart 9815 false 1 0, csPush, csPush, csPush, csPush,
        csPush] }
  , { name := "cast-channel-cancel", caster := 0, initMana := 100,
      initHealth := 100,
      steps := [csStart 9816 false 1 0, csPush,
        csStart 9815 false 1 0, csPushSelf, csCancel] }
  , { name := "cast-channel-noflag", caster := 0, initMana := 100,
      initHealth := 100,
      steps := [csStart 9817 false 1 0, csPush] }
  , { name := "cast-channel-drain", caster := 0, initMana := 10,
      initHealth := 100,
      steps := [csStart 9818 false 0 0, csTick 999 0, csTick 1 0,
        csTick 1000 0] }
  , { name := "cast-channel-drain-health", caster := 0, initMana := 100,
      initHealth := 10,
      steps := [csStart 9819 false 0 0, csTick 1000 0] }
  , { name := "cast-channel-range", caster := 0, initMana := 100,
      initHealth := 100,
      steps := [csStart 9820 false 1 0, csTick 100 11, csTick 0 12] }
  , { name := "cast-channel-range-exact", caster := 0, initMana := 100,
      initHealth := 100,
      steps := [csStart 9820 false 1 0, csTickFrac 100 45 4,
        csTickFrac 0 46 4] }
  , { name := "cast-channel-range-hostile", caster := 0, initMana := 100,
      initHealth := 100,
      steps := [csStart 9821 false 2 0, csTick 100 39, csTick 0 40] }
  , { name := "cast-channel-nodist", caster := 0, initMana := 100,
      initHealth := 100,
      steps := [csStart 9822 false 1 0, csTick 1500 0, csTick 100 100] }
  , { name := "cast-pending", caster := 0, initMana := 100,
      initHealth := 100,
      steps := [csStart 9823 true 0 0, csTick 999 0, csTick 1 0,
        csStart 9827 true 0 0] }
  , { name := "cast-twophase", caster := 0, initMana := 100,
      initHealth := 100,
      steps := [csStart 9824 false 0 0, csTick 1000 0, csTick 3000 0] }
  , { name := "cast-channel-dead-target", caster := 0, initMana := 100,
      initHealth := 100,
      steps := [csStart 9820 false 1 0, csTickKill 100 0] }
  , { name := "cast-perlevel", caster := 0, initMana := 100,
      initHealth := 100,
      steps := [csStart 9828 false 0 0, csTick 1900 0] }
  ]

structure CastFold where
  slot : Option ActiveCast
  pending : List (Nat × ActiveCast × Bool)
  mana : Nat
  health : Nat
  alive1 : Bool
  alive2 : Bool
  holders0 : List Holder
  holders1 : List Holder

structure CastOut where
  state : CastFold
  outcome : String
  delayEff : Int
  due : Nat

def castInit (t : CastTrace) : CastFold :=
  ⟨none, [], t.initMana, t.initHealth, true, true, [], []⟩

def isPlayerUnit : Nat → Bool
  | 2 => false
  | _ => true

def damageOutcomeName : DamageOutcome → String
  | .ignored => "ignored"
  | .pushed => "pushed"
  | .shortened => "shortened"
  | .shortenedEnded => "shortened-ended"
  | .channelCancelled => "channel-cancelled"
  | .castCancelled => "cast-cancelled"

def channelEndName : ChannelEnd → String
  | .interrupted => "interrupted"
  | .fizzle => "fizzle"
  | .natural => "natural"

/-- Hostility per `is_hostile_pair` (player-vs-creature xor only). -/
def traceHostile (caster target : Nat) : Bool :=
  (caster == 2) != (target == 2)

def chanInputsFor (t : CastTrace) (fx : CastFixture) (target : Nat)
    (dist : Rat) (victimAlive : Bool) (power : Nat) : ChannelInputs :=
  { spellKnown := true
    victimAliveAndPresent := victimAlive
    noDistLimit := fx.noDist
    hostile := traceHostile t.caster target
    baseRange := f32ToRat fx.rangeBits
    rangeModIsPlayer := isPlayerUnit t.caster
    rangeModIgnores := false
    rangeMods := ⟨0, 0⟩
    distance := dist
    manaPerSecond := fx.mps
    manaPerSecondPerLevel := fx.mpsl
    casterLevel := 60
    powerType := fx.power
    currentPower := power }

def stepDist (s : CastStep) : Rat :=
  (s.dxNum : Rat) / (s.dxDen : Rat)

def aliveOf (st : CastFold) : Nat → Bool
  | 0 => true
  | 1 => st.alive1
  | _ => st.alive2

def poolOf (st : CastFold) (fx : CastFixture) : Nat :=
  if fx.power == powerHealth then st.health else st.mana

def withPool (st : CastFold) (fx : CastFixture) (v : Nat) : CastFold :=
  if fx.power == powerHealth then { st with health := v }
  else { st with mana := v }

def castStart (t : CastTrace) (st : CastFold) (s : CastStep) : CastOut :=
  match st.slot with
  | some _ => ⟨st, "slot-busy", 0, 0⟩
  | none =>
    let fx := castFixtureById s.spell
    let ct := fixtureCastTime fx
    let c := newCast s.spell (some s.target) ct s.triggered fx.channeled
    match placement c with
    | .executeNow => ⟨st, "executed", 0, 0⟩
    | .pending =>
      ⟨{ st with pending := st.pending ++ [(t.caster, c, true)] },
        "pending", 0, 0⟩
    | .slotted =>
      if ct == 0 then
        match tickPreparing c 0 with
        | .casting c1 =>
          ⟨{ st with slot := some c1 }, "slotted", 0, 0⟩
        | .execute c1 =>
          if fx.channeled then
            match startChannel c1 true fx.rawDuration with
            | some cc =>
              ⟨{ st with slot := some cc }, "channeling", 0, 0⟩
            | none => ⟨st, "no-channel", 0, 0⟩
          else ⟨st, "executed", 0, 0⟩
      else ⟨{ st with slot := some c }, "slotted", 0, 0⟩

def castTick (t : CastTrace) (st : CastFold) (s : CastStep) : CastOut :=
  let killUnit : Option Nat :=
    match st.slot with
    | some c => if s.killTarget then c.targetUnit else none
    | none => none
  let alive1 := match killUnit with | some 1 => false | _ => st.alive1
  let alive2 := match killUnit with | some 2 => false | _ => st.alive2
  let stKilled := { st with alive1 := alive1, alive2 := alive2 }
  let (pending', due) := updatePendingTriggered st.pending s.diff
  match st.slot with
  | none =>
    ⟨{ stKilled with pending := pending' }, "empty", 0, due.length⟩
  | some c =>
    let fx := castFixtureById c.spellId
    let target := c.targetUnit.getD t.caster
    let inp := chanInputsFor t fx target (stepDist s)
      (aliveOf stKilled target) (poolOf st fx)
    match updateCast t.caster c s.diff inp with
    | .preparing (.casting c1) =>
      ⟨{ stKilled with slot := some c1, pending := pending' },
        "casting", 0, due.length⟩
    | .preparing (.execute c1) =>
      if fx.channeled then
        match startChannel c1 true fx.rawDuration with
        | some cc =>
          ⟨{ stKilled with slot := some cc, pending := pending' },
            "channeling", 0, due.length⟩
        | none =>
          ⟨{ stKilled with slot := none, pending := pending' },
            "no-channel", 0, due.length⟩
      else
        ⟨{ stKilled with slot := none, pending := pending' },
          "executed", 0, due.length⟩
    | .channeling ch =>
      let stPool := withPool stKilled fx ch.power
      let outcome := match ch.ending with
        | some e => channelEndName e
        | none => if ch.frozen then "frozen" else "channel"
      ⟨{ stPool with slot := ch.cast, pending := pending' },
        outcome, 0, due.length⟩

def castPush (t : CastTrace) (st : CastFold) (s : CastStep) : CastOut :=
  match st.slot with
  | none => ⟨st, "empty", 0, 0⟩
  | some c =>
    let fx := castFixtureById c.spellId
    let inp : DamageInputs :=
      { victimIsPlayer := isPlayerUnit t.caster
        selfDamage := s.selfHit
        damagePushback := fx.pushback
        damageCancels := fx.cancels
        chanDuration := fx.chanDur
        chanCancels := fx.chanCancel
        resisted := decide (s.resistTotal ≥ 100) }
    let out := delayAtDamage t.caster c inp
    let shorten := fun (hs : List Holder) =>
      delayAuraHolders hs c.spellId t.caster out.delayMs
    let st1 := out.targets.foldl (fun acc u =>
      if u == 0 then { acc with holders0 := shorten acc.holders0 }
      else if u == 1 then { acc with holders1 := shorten acc.holders1 }
      else acc) st
    -- JEF-323: a shorten-to-zero ends interrupted, and the
    -- interrupted channel end removes the matching holders on
    -- the same target units after shortening them (Rust
    -- `end_channel`, `cast.rs:2582-2589`).
    let remove := fun (hs : List Holder) =>
      removeHoldersByCasterSpell hs c.spellId t.caster
    let st2 := match out.outcome with
      | .shortenedEnded =>
        out.targets.foldl (fun (acc : CastFold) (u : Nat) =>
          if u == 0 then { acc with holders0 := remove acc.holders0 }
          else if u == 1 then
            { acc with holders1 := remove acc.holders1 }
          else acc) st1
      | _ => st1
    ⟨{ st2 with slot := out.cast }, damageOutcomeName out.outcome,
      out.delayMs, 0⟩

def castCancel (st : CastFold) : CastOut :=
  match st.slot with
  | none => ⟨st, "empty", 0, 0⟩
  | some c =>
    let outcome := match cancelCast c with
      | .channelEnded => "channel-ended"
      | .preparingCancelled => "preparing-cancelled"
    ⟨{ st with slot := none }, outcome, 0, 0⟩

def castFabricate (st : CastFold) (s : CastStep) : CastOut :=
  if s.fabUnit == 0 then
    ⟨{ st with holders0 := st.holders0 ++ [s.fabHolder] },
      "fabricated", 0, 0⟩
  else
    ⟨{ st with holders1 := st.holders1 ++ [s.fabHolder] },
      "fabricated", 0, 0⟩

def castRunStep (t : CastTrace) (st : CastFold) (s : CastStep) : CastOut :=
  match s.action with
  | .start => castStart t st s
  | .tick => castTick t st s
  | .push => castPush t st s
  | .cancel => castCancel st
  | .fabricate => castFabricate st s

/-! Cast + aura JSON (holders shared by both families). -/

def jActiveCast (c : ActiveCast) : String :=
  jObj [("spell", toString c.spellId),
    ("target", jOptNat c.targetUnit),
    ("remaining", toString c.remainingMs),
    ("total", toString c.totalMs),
    ("triggered", jBool c.triggered),
    ("channeled", jBool c.channeled),
    ("channeling", jBool c.channeling),
    ("delayCount", toString c.delayCount),
    ("cost", toString c.channelCostMs)]

def jSlot : Option ActiveCast → String
  | some c => jActiveCast c
  | none => "null"

def jPendingEntry (e : Nat × ActiveCast × Bool) : String :=
  jObj [("caster", toString e.1), ("cast", jActiveCast e.2.1),
    ("present", jBool e.2.2)]

def jEffectState (e : EffectState) : String :=
  jObj [("type", toString e.auraType), ("amount", toString e.amount),
    ("misc", toString e.miscValue), ("period", toString e.periodMs),
    ("timer", toString e.periodicTimer),
    ("ticks", toString e.periodicTicks)]

def jOptEffect : Option EffectState → String
  | some e => jEffectState e
  | none => "null"

def jHolder (h : Holder) : String :=
  jObj [("spell", toString h.spellId), ("caster", toString h.caster),
    ("duration", toString h.durationMs),
    ("maxDuration", toString h.maxDurationMs),
    ("effects", jArr (h.effects.map jOptEffect))]

def jCastFixture (fx : CastFixture) : String :=
  jObj [("id", toString fx.spellId),
    ("ctMissing", jBool fx.ctMissing),
    ("ct", toString fx.ctCast), ("per", toString fx.ctPerLevel),
    ("base", toString fx.ctBase), ("mn", toString fx.ctMin),
    ("pb", jBool fx.pushback), ("cancels", jBool fx.cancels),
    ("chanDur", jBool fx.chanDur), ("chanCancel", jBool fx.chanCancel),
    ("chan", jBool fx.channeled),
    ("dur", toString fx.rawDuration),
    ("mps", toString fx.mps), ("mpsl", toString fx.mpsl),
    ("power", toString fx.power),
    ("range", jFloat ⟨fx.rangeBits, fx.rangeLabel⟩),
    ("noDist", jBool fx.noDist)]

def castStepFixture (st : CastFold) (s : CastStep) : String :=
  match s.action with
  | .start => jCastFixture (castFixtureById s.spell)
  | _ =>
    match st.slot with
    | some c => jCastFixture (castFixtureById c.spellId)
    | none => "null"

def castStepLine (t : CastTrace) (idx now : Nat) (st : CastFold)
    (s : CastStep) : ((String × String × String) × CastFold × Nat) :=
  let out := castRunStep t st s
  let inj := jObj
    [ ("trace", jStr t.name), ("step", toString idx)
    , ("now", toString now), ("action", jStr (castActionName s.action))
    , ("diff", toString s.diff), ("spell", toString s.spell)
    , ("triggered", jBool s.triggered), ("target", toString s.target)
    , ("dxNum", toString s.dxNum), ("dxDen", toString s.dxDen)
    , ("dist", jRat (stepDist s))
    , ("selfHit", jBool s.selfHit)
    , ("resist", toString s.resistTotal)
    , ("killT", jBool s.killTarget)
    , ("fabUnit", toString s.fabUnit)
    , ("fabHolder", jHolder s.fabHolder)
    , ("caster", toString t.caster)
    , ("fx", castStepFixture st s) ]
  let outj := jObj
    [ ("slot", jSlot out.state.slot)
    , ("pending", jArr (out.state.pending.map jPendingEntry))
    , ("outcome", jStr out.outcome)
    , ("delayEff", toString out.delayEff)
    , ("due", toString out.due)
    , ("mana", toString out.state.mana)
    , ("health", toString out.state.health)
    , ("alive1", jBool out.state.alive1)
    , ("alive2", jBool out.state.alive2)
    , ("holders0", jArr (out.state.holders0.map jHolder))
    , ("holders1", jArr (out.state.holders1.map jHolder)) ]
  (("cast_step", inj, outj), out.state, now + s.diff)

def castTraceLines (t : CastTrace) : List (String × String × String) :=
  let (_, lines, _) := t.steps.foldl
    (fun (acc : Nat × List (String × String × String) × CastFold × Nat) s =>
      let (idx, ls, st, now) := acc
      let (line, st', now') := castStepLine t idx now st s
      (idx + 1, ls ++ [line], st', now'))
    (0, [], castInit t, 0)
  lines

/-! ## Aura traces -/

/-- One aura effect fixture: post-scan values. `modFlat`/`modPct`
are the ACTIVATION_TIME sums the Rust test installs before apply
(none when both zero); the period is modeled, not input. -/
structure AuraEffectFixture where
  auraType : Nat
  amount : Int
  misc : Int
  amplitude : Nat
  modFlat : Int
  modPct : Int

structure AuraFixture where
  spellId : Nat
  rawDuration : Int
  durFlat : Int
  durPct : Int
  effect : AuraEffectFixture

/-- Exact modded `Int` (matches Rust `as i32` on exact cases). -/
def leanModded (base flat pct : Int) : Int :=
  let q := spellModApply (base : Rat) flat pct
  q.num / (q.den : Int)

/-- Exact modded period (matches Rust `as u32` saturation). -/
def leanPeriod (amp : Nat) (flat pct : Int) : Nat :=
  truncToNat (max (spellModApply (amp : Rat) flat pct) 0)

def fxA1 : AuraFixture :=
  ⟨9841, 6000, 0, 0, ⟨3, 10, 0, 2000, 0, 0⟩⟩
def fxA2 : AuraFixture :=
  ⟨9842, 2500, 0, 0, ⟨8, 10, 0, 1000, 0, 0⟩⟩
def fxA3 : AuraFixture :=
  ⟨9843, 5000, 0, 0, ⟨29, 10, 0, 2000, 0, 0⟩⟩
def fxA4 : AuraFixture :=
  ⟨9844, 5000, 0, 0, ⟨4, 10, 0, 2000, 0, 0⟩⟩
def fxA5 : AuraFixture :=
  ⟨9845, 0, 0, 0, ⟨3, 10, 0, 2000, 0, 0⟩⟩
def fxA6 : AuraFixture :=
  ⟨7057, 5000, 0, 0, ⟨23, 10, 0, 0, 0, 0⟩⟩
def fxA7a : AuraFixture :=
  ⟨9847, 1000, 0, 0, ⟨29, 10, 0, 0, 0, 0⟩⟩
def fxA7b : AuraFixture :=
  ⟨9848, 1000, 0, 0, ⟨29, 10, 0, 0, 0, 0⟩⟩
def fxA7c : AuraFixture :=
  ⟨9849, 5000, 0, 0, ⟨29, 10, 0, 0, 0, 0⟩⟩
def fxA8 : AuraFixture :=
  ⟨9850, 5000, 0, 0, ⟨3, 10, 0, 2000, 0, 0⟩⟩
def fxA10 : AuraFixture :=
  ⟨9852, 2000, 0, 0, ⟨8, 10, 0, 2000, 0, 0⟩⟩
def fxA11 : AuraFixture :=
  ⟨9853, 5000, 0, 0, ⟨3, 10, 0, 2000, 500, 0⟩⟩
def fxA12 : AuraFixture :=
  ⟨9854, 5000, -6000, 0, ⟨3, 10, 0, 2000, 0, 0⟩⟩
def fxA13 : AuraFixture :=
  ⟨9855, -1, 0, 0, ⟨3, 10, 0, 2000, 0, 0⟩⟩
def fxA14 : AuraFixture :=
  ⟨9856, 100, 0, 0, ⟨8, 10, 0, 100, 0, 0⟩⟩
def fxA15 : AuraFixture :=
  ⟨8145, 5000, 0, 0, ⟨3, 10, 0, 2000, 0, 0⟩⟩

def auraFixtureById : Nat → AuraFixture
  | 9841 => fxA1
  | 9842 => fxA2
  | 9843 => fxA3
  | 9844 => fxA4
  | 9845 => fxA5
  | 7057 => fxA6
  | 9847 => fxA7a
  | 9848 => fxA7b
  | 9849 => fxA7c
  | 9850 => fxA8
  | 9852 => fxA10
  | 9853 => fxA11
  | 9854 => fxA12
  | 9855 => fxA13
  | 9856 => fxA14
  | 8145 => fxA15
  | _ => fxA1

inductive AuraAction where
  | apply
  | tick
  | fabricate
deriving DecidableEq

def auraActionName : AuraAction → String
  | .apply => "apply"
  | .tick => "tick"
  | .fabricate => "fabricate"

structure AuraStep where
  action : AuraAction
  diff : Nat
  spell : Nat
  fabHolder : Holder
  fabOrphan : Bool
  killUnit : Bool

def asApply (spell : Nat) : AuraStep :=
  ⟨.apply, 0, spell, noHolder, false, false⟩
def asTick (diff : Nat) : AuraStep :=
  ⟨.tick, diff, 0, noHolder, false, false⟩
def asTickKill (diff : Nat) : AuraStep :=
  ⟨.tick, diff, 0, noHolder, false, true⟩
def asFab (h : Holder) (orphan : Bool) : AuraStep :=
  ⟨.fabricate, 0, 0, h, orphan, false⟩

/-- Orphan-trace fabricated holders (spell 9851 carries the
persistent-area effect; 9841 is the non-persistent control). -/
def orphanHolder : Holder :=
  ⟨9851, 0, 5000, 5000,
    [some ⟨3, 10, 0, 2000, 2000, 0⟩, none, none]⟩
def orphanControl : Holder :=
  ⟨9841, 0, 5000, 5000,
    [some ⟨3, 10, 0, 2000, 2000, 0⟩, none, none]⟩

/-- EXC-TMR-18 pin: a holder of channeled spell T5 ticks in the
general pass like any other. -/
def chanHolder : Holder :=
  ⟨9815, 0, 5000, 5000,
    [some ⟨3, 10, 0, 2000, 2000, 0⟩, none, none]⟩

/-- EXC-TMR-24 freeze pin: an A1-shaped holder fabricated onto the
corpse (real death handling strips live holders first — the
over-strip half, a death-seam code pin — so the freeze arm is
pinned with a holder installed after death). -/
def deadHolder : Holder :=
  ⟨9841, 0, 6000, 6000,
    [some ⟨3, 10, 0, 2000, 2000, 0⟩, none, none]⟩

structure AuraTrace where
  name : String
  steps : List AuraStep

def auraTraces : List AuraTrace :=
  [ { name := "aura-periodic",
      steps := [asApply 9841, asTick 1999, asTick 1, asTick 2000] }
  , { name := "aura-overshoot",
      steps := [asApply 9842, asTick 1500, asTick 2000, asTick 1] }
  , { name := "aura-expiry",
      steps := [asApply 9842, asTick 1000, asTick 1000, asTick 499,
        asTick 1] }
  , { name := "aura-expire-tick",
      steps := [asApply 9852, asTick 2000] }
  , { name := "aura-permanent",
      steps := [asApply 9845, asTick 99999, asApply 9855, asTick 99999] }
  , { name := "aura-refresh",
      steps := [asApply 9850, asTick 1000, asApply 9850, asTick 1000] }
  , { name := "aura-sweep",
      steps := [asApply 9847, asApply 9848, asApply 9849, asTick 1000] }
  , { name := "aura-apply-shapes",
      steps := [asApply 7057, asApply 9843, asApply 9844, asApply 9853,
        asApply 9854, asApply 8145] }
  , { name := "aura-inert-tick",
      steps := [asApply 9843, asApply 9844, asTick 99999] }
  , { name := "aura-orphan",
      steps := [asFab orphanHolder true, asFab orphanControl false,
        asTick 1000] }
  , { name := "aura-dead-freeze",
      steps := [asTickKill 0, asFab deadHolder false, asTick 5000] }
  , { name := "aura-short-duration",
      steps := [asApply 9856, asTick 100] }
  , { name := "aura-channeled-pass",
      steps := [asFab chanHolder false, asTick 1000] }
  ]

structure AuraFold where
  holders : List (Holder × Bool)
  alive : Bool

structure AuraOut where
  state : AuraFold
  outcome : String
  ticks : List PeriodicTick
  expired : List Nat
  orphanRemoved : List Nat

def auraInit : AuraFold := ⟨[], true⟩

/-- One real-apply fold step: normalize first (suppression returns
before refresh), then refresh-or-append. Caster is always P0. -/
def auraApply (st : AuraFold) (fx : AuraFixture) : AuraFold :=
  -- EXC-TMR-22 CLOSED (JEF-497 arm 2): the fixture base runs
  -- through combo scaling before the spellmod, matching the
  -- Rust apply order. Fixtures model combo-free casts
  -- (`combo = 0`) and carry no max column, so the raw doubles
  -- as max — identity for every golden row.
  let scaled := comboScaledDuration fx.rawDuration fx.rawDuration 0
  let modded := leanModded scaled fx.durFlat fx.durPct
  match initialDuration scaled modded with
  | none => st
  | some d =>
    let hs := st.holders.map Prod.fst
    match refreshFirst hs fx.spellId 0 with
    | some hs' =>
      { st with holders := hs'.map (fun h => (h, false)) }
    | none =>
      let fe := fx.effect
      let haunt := fx.spellId == 7057
      let period := leanPeriod fe.amplitude fe.modFlat fe.modPct
      let e := newEffectState fe.auraType fe.amount fe.misc haunt period
      match newHolder fx.spellId 0 (some d) [some e, none, none] with
      | none => st
      | some h =>
        { st with holders := st.holders ++ [(h, false)] }

def auraTick (st : AuraFold) (diff : Nat) (kill : Bool) : AuraOut :=
  let alive := if kill then false else st.alive
  let (kept, orphanRemoved) := orphanSweep st.holders
  let unit := updateUnitAuras 1 alive kept diff
  ⟨⟨unit.holders.map (fun h => (h, false)), alive⟩,
    if !alive then "dead" else "ticked",
    unit.ticks, unit.removalOrder, orphanRemoved⟩

def auraRunStep (st : AuraFold) (s : AuraStep) : AuraOut :=
  match s.action with
  | .apply =>
    ⟨auraApply st (auraFixtureById s.spell), "applied", [], [], []⟩
  | .tick => auraTick st s.diff s.killUnit
  | .fabricate =>
    ⟨{ st with holders := st.holders ++ [(s.fabHolder, s.fabOrphan)] },
      "fabricated", [], [], []⟩

def jPeriodicTick (k : PeriodicTick) : String :=
  jObj [("target", toString k.target), ("caster", toString k.caster),
    ("spell", toString k.spellId), ("type", toString k.auraType),
    ("amount", toString k.amount),
    ("effectIndex", toString k.effectIndex),
    ("misc", toString k.miscValue)]

def jAuraFixture (fx : AuraFixture) : String :=
  jObj [("id", toString fx.spellId),
    ("rawDur", toString fx.rawDuration),
    ("durFlat", toString fx.durFlat), ("durPct", toString fx.durPct),
    ("effect", jObj [("type", toString fx.effect.auraType),
      ("amount", toString fx.effect.amount),
      ("misc", toString fx.effect.misc),
      ("amp", toString fx.effect.amplitude),
      ("flat", toString fx.effect.modFlat),
      ("pct", toString fx.effect.modPct)])]

def auraStepFixture (s : AuraStep) : String :=
  match s.action with
  | .apply => jAuraFixture (auraFixtureById s.spell)
  | _ => "null"

def auraStepLine (idx now : Nat) (t : AuraTrace) (st : AuraFold)
    (s : AuraStep) : ((String × String × String) × AuraFold × Nat) :=
  let out := auraRunStep st s
  let inj := jObj
    [ ("trace", jStr t.name), ("step", toString idx)
    , ("now", toString now), ("action", jStr (auraActionName s.action))
    , ("diff", toString s.diff), ("spell", toString s.spell)
    , ("fabHolder", jHolder s.fabHolder)
    , ("fabOrphan", jBool s.fabOrphan)
    , ("killU", jBool s.killUnit)
    , ("fx", auraStepFixture s) ]
  let hs := out.state.holders.map Prod.fst
  let outj := jObj
    [ ("holders", jArr (hs.map jHolder))
    , ("ticks", jArr (out.ticks.map jPeriodicTick))
    , ("expired", jArr (out.expired.map toString))
    , ("orphanRemoved", jArr (out.orphanRemoved.map toString))
    , ("alive", jBool out.state.alive)
    , ("outcome", jStr out.outcome) ]
  (("aura_step", inj, outj), out.state, now + s.diff)

def auraTraceLines (t : AuraTrace) : List (String × String × String) :=
  let (_, lines, _) := t.steps.foldl
    (fun (acc : Nat × List (String × String × String) × AuraFold × Nat) s =>
      let (idx, ls, st, now) := acc
      let (line, st', now') := auraStepLine idx now t st s
      (idx + 1, ls ++ [line], st', now'))
    (0, [], auraInit, 0)
  lines

/-! ## Phase-order trace (AU-6) -/

/-- T16 (9826) is a 100 ms cast applying a periodic aura (period
100, duration 1000, amount 10) to self on execution. This is the
holder the real apply path must produce; the Rust test
cross-checks every field. -/
def phaseExpectedHolder : Holder :=
  ⟨9826, 0, 1000, 1000,
    [some ⟨3, 10, 0, 100, 100, 0⟩, none, none]⟩

structure PhaseStep where
  diff : Nat

structure PhaseFold where
  timers : SwingTimers
  slot : Option ActiveCast
  holders : List Holder

structure PhaseOut where
  state : PhaseFold
  mainSwung : Bool
  offSwung : Bool
  ticks : List PeriodicTick
  expired : List Nat

def phaseInit : PhaseFold :=
  ⟨⟨0, 0⟩, some (newCast 9826 (some 0) 100 false false), []⟩

/-- One composed map tick in `mapTickPhaseOrder`: swings, then
casts, then auras. The swing sees the pre-tick slot (a cast
executing this tick still blocks this tick's swing); an aura
applied by this tick's execution ticks in this tick's aura phase. -/
def phaseRunStep (st : PhaseFold) (s : PhaseStep) : PhaseOut :=
  let inp : MeleeInputs :=
    { hasVictim := true, attackerAlive := true, victimAlive := true,
      castOccupied := st.slot.isSome, meleeBlocked := false,
      canReach := true, badFacing := false, haveOffhand := false,
      mainField := 2000, offField := 2000 }
  let swing := updateAiStep st.timers s.diff inp
  let (slot', holders') := match st.slot with
    | none => (none, st.holders)
    | some c => match tickPreparing c s.diff with
      | .casting c1 => (some c1, st.holders)
      | .execute _ => (none, st.holders ++ [phaseExpectedHolder])
  let unit := updateUnitAuras 0 true holders' s.diff
  ⟨⟨swing.timers, slot', unit.holders⟩,
    swing.mainSwung, swing.offSwung, unit.ticks, unit.removalOrder⟩

def phaseTrace : List PhaseStep := [⟨100⟩, ⟨0⟩]

def phaseStepLine (idx now : Nat) (st : PhaseFold)
    (s : PhaseStep) : ((String × String × String) × PhaseFold × Nat) :=
  let out := phaseRunStep st s
  let inj := jObj
    [ ("trace", jStr "phase-order"), ("step", toString idx)
    , ("now", toString now), ("diff", toString s.diff) ]
  let outj := jObj
    [ ("timers", jObj [("main", toString out.state.timers.main),
        ("off", toString out.state.timers.off)])
    , ("mainSwung", jBool out.mainSwung)
    , ("offSwung", jBool out.offSwung)
    , ("slot", jSlot out.state.slot)
    , ("holders", jArr (out.state.holders.map jHolder))
    , ("ticks", jArr (out.ticks.map jPeriodicTick))
    , ("expired", jArr (out.expired.map toString)) ]
  (("phase_step", inj, outj), out.state, now + s.diff)

def phaseTraceLines : List (String × String × String) :=
  let (_, lines, _) := phaseTrace.foldl
    (fun (acc : Nat × List (String × String × String) × PhaseFold × Nat) s =>
      let (idx, ls, st, now) := acc
      let (line, st', now') := phaseStepLine idx now st s
      (idx + 1, ls ++ [line], st', now'))
    (0, [], phaseInit, 0)
  lines

/-! ## Assembly -/

def allTimerLines : List (String × String × String) :=
  swingTraces.flatMap swingTraceLines
    ++ hasteTraces.flatMap hasteTraceLines
    ++ castTraces.flatMap castTraceLines
    ++ auraTraces.flatMap auraTraceLines
    ++ phaseTraceLines

/-- The golden timer-trace JSONL lines, IDs assigned sequentially. -/
def timerGoldenLines : List String := withIds 0 allTimerLines

end AzerothSpec.TimerGen
