/-
Aura timers — Lean 4 model (timers seam, slice W3-s2).

Pins: each definition is pinned in its doc comment to the Rust
source and to the C++ parity oracle (VMaNGOS is Tier 1 truth; see
`agent-docs/spec-mapping.md`, reqs AU-1..AU-6 plus the holder half of
CS-9). This file models the RUST behavior branch-for-branch.
Where Rust and C++ diverge, the divergence stays a named
exception (EXC-TMR-18..27) recorded at the exact definition it
touches. Family theorems are slice W3-s3; golden traces are
slice W3-s4.

Shape: one holder per (spell, caster) application carries a
signed duration countdown; each of its (up to) three effects
carries its own periodic countdown (Rust
`mangos-entities/src/aura.rs:16-165`). Tick collection, expiry,
and removal are separate phases of one update (AU-4).

Rust sources: `mangos-entities/src/aura.rs` (effect state,
`is_periodic`, holder record), `mangos-map/src/spells/aura.rs`
(apply + duration normalize :2433-2463, effect build
:2614-2685, update :2807-2906), holder shortening in
`spells/cast.rs:1498-1539`, tick phase order in
`mangos-map/src/map.rs:2874-2905`.

C++ oracle: `vmangos/src/game/Spells/SpellAuras.cpp` (periodic
update :528-546, realign :503-519, holder ctor :6501-6543,
holder update :7095-7221, refresh :7223-7248, activation
:7909-7940), `Spells/SpellEntry.cpp:704-750` (duration),
`Objects/Unit.cpp:2894-2936` (per-unit spell/aura update),
:4196-4217 (holder delay).

Idealizations: shared with `AzerothSpec.Timer`. GUIDs are `Nat`
keys; the per-unit holder vector is a `List` in slot order (its
indices are the sweep indices Rust sorts on); each holder's fixed
three effect slots are a `List (Option EffectState)` in effect
order. DBC amplitudes, durations, and their spell-modded values
arrive as inputs. Cross-unit iteration order is list order:
Rust iterates hash-map keys (players then creatures), whose order
is unspecified, so traces must not depend on it.
-/

import AzerothSpec.Timer

namespace AzerothSpec.Aura

/-- Periodic aura type ids (Rust `mangos-spells/src/defines.rs`
aura module). Two membership lists exist in Rust and both are
modeled: the apply-side list that earns a period
(`spells/aura.rs:2624-2639`, plus the `MOD_REGEN`
default arm at :2645-2650) and the tick-side
`is_periodic` list
(`mangos-entities/src/aura.rs:41-70`), which
additionally contains DUMMY. The `period > 0`
conjunct of `isPeriodic` keeps an apply-side DUMMY
(period `0`) from ever ticking, so the lists agree
on every state `newEffectState` can build. -/
def auraPeriodicDamage : Nat := 3

/-- Tick-side only periodic type (see `auraPeriodicDamage`). -/
def auraDummy : Nat := 4

/-- Periodic heal aura type id. -/
def auraPeriodicHeal : Nat := 8

/-- Obsolete-mod-health aura type id (heal-shaped ticks). -/
def auraObsModHealth : Nat := 20

/-- Obsolete-mod-mana aura type id (energize-shaped ticks). -/
def auraObsModMana : Nat := 21

/-- Periodic trigger-spell aura type id. -/
def auraPeriodicTriggerSpell : Nat := 23

/-- Periodic energize aura type id. -/
def auraPeriodicEnergize : Nat := 24

/-- Periodic leech aura type id. -/
def auraPeriodicLeech : Nat := 53

/-- Periodic health-funnel aura type id. -/
def auraPeriodicHealthFunnel : Nat := 62

/-- Periodic mana-leech aura type id. -/
def auraPeriodicManaLeech : Nat := 64

/-- Food regen aura type id (`MOD_REGEN`): periodic
with the 0-to-5000 default (`newEffectState`). -/
def auraModRegen : Nat := 84

/-- Periodic damage-percent aura type id. -/
def auraPeriodicDamagePercent : Nat := 89

/-- Power-burn-mana aura type id. -/
def auraPowerBurnMana : Nat := 162

/-- `spellmod::ACTIVATION_TIME` op id (Rust `defines.rs:397`):
the mod a periodic amplitude passes through at apply (AU-3).
Recorded for trace fidelity; the model receives post-mod
periods. -/
def spellmodActivationTime : Nat := 19

/-- `spellmod::DURATION` op id (Rust `defines.rs:370`): the mod
a positive raw duration passes through at apply. Recorded for
trace fidelity; the model receives post-mod durations. -/
def spellmodDuration : Nat := 1

/-- EXC-TMR-26 record (named exception,
`agent-docs/spec-mapping.md`): C++ leaves the periodic timer at `0`
for these totem/trap passive spells, so the first tick lands
immediately on the next update (`SpellAuras.cpp:7920-7939`).
Rust has no such list — every periodic effect starts at a full
period (see `newEffectState`). The ids are recorded here only. -/
def excTmr26TimerZeroSpells : List Nat :=
  [8145, 6474, 8179, 8172, 8167, 8515, 10609, 10612, 13797,
   14298, 14299, 14300, 14301, 23184, 25041]

/-- Tick-side periodicity by aura type (Rust `is_periodic` type
test, `mangos-entities/src/aura.rs:43-70`). -/
def isPeriodicTickType (auraType : Nat) : Bool :=
  auraType = auraPeriodicDamage
    || auraType = auraPeriodicHeal
    || auraType = auraPeriodicEnergize
    || auraType = auraPeriodicTriggerSpell
    || auraType = auraPeriodicDamagePercent
    || auraType = auraPeriodicLeech
    || auraType = auraDummy
    || auraType = auraModRegen
    || auraType = auraObsModHealth
    || auraType = auraObsModMana
    || auraType = auraPeriodicHealthFunnel
    || auraType = auraPeriodicManaLeech
    || auraType = auraPowerBurnMana

/-- Apply-side periodicity by aura type (Rust
`spells/aura.rs:2624-2639`): the tick list without
DUMMY. The haunting-spirits script period and the
`MOD_REGEN` default (`newEffectState`) are separate. -/
def isPeriodicApplyType (auraType : Nat) : Bool :=
  isPeriodicTickType auraType && auraType ≠ auraDummy

/-- One effect's timer-relevant state (Rust `AuraEffectState`,
`mangos-entities/src/aura.rs:16-37`). `base_points` (a copy of
`amount` at apply) and spell-mod charges never touch the
countdowns and are omitted. -/
structure EffectState where
  /-- Aura type id. -/
  auraType : Nat
  /-- Effect amount, carried into each tick payload. -/
  amount : Int
  /-- Effect misc value, carried into each tick payload. -/
  miscValue : Int
  /-- Period in ms (`0` = not periodic). -/
  periodMs : Nat
  /-- Periodic countdown, signed (AU-1). -/
  periodicTimer : Int
  /-- Ticks fired so far. -/
  periodicTicks : Nat
deriving DecidableEq

/-- The full periodic predicate (Rust `AuraEffectState::is_periodic`,
`mangos-entities/src/aura.rs:41-42`): a positive period and a
tick-side type. -/
def isPeriodic (e : EffectState) : Bool :=
  e.periodMs > 0 && isPeriodicTickType e.auraType

/-- AU-3: effect construction at apply (Rust
`spells/aura.rs:2614-2697`). The period is `5000` for the
haunting-spirits script effect (spell 7057, effect 0 — the
`haunt` input), else the raw amplitude with the 0-to-5000
default for `MOD_REGEN` (`aura.rs:2645-2650`, C++
`HandleModRegen`, `SpellAuras.cpp:4680-4687`), else the
ACTIVATION_TIME-modded amplitude for the remaining
apply-side periodic types, else `0`; the countdown starts at
a full period and the tick count at zero. No mod touches the
food arm: C++ `CalculatePeriodic` returns early for types
outside its list (`SpellAuras.cpp:7886-7909`), so the
`moddedPeriodMs` input for `MOD_REGEN` is the raw amplitude.
C++ applies the same mod then sets
`m_periodicTimer = periodictime`
(`SpellAuras.cpp:7909-7914`, :7939) — EXC-TMR-26 (kept): except
for `excTmr26TimerZeroSpells`, which C++ leaves at `0` for an
immediate first tick and Rust starts at a full period like
everything else. The modded period arrives post-cast
(`apply_spell_mod(...) as u32`, `aura.rs:2654-2661`: a negative
modded amplitude saturates to `0` in that cast, killing
periodicity — inputs here are the saturated `Nat`). Rust also
writes the timer through a wrapping `period_ms as i32` cast;
scope keeps periods below `2^31`. -/
def newEffectState (auraType : Nat) (amount miscValue : Int)
    (haunt : Bool) (moddedPeriodMs : Nat) : EffectState :=
  let period := if haunt then 5000
    else if auraType = auraModRegen then
      (if moddedPeriodMs = 0 then 5000 else moddedPeriodMs)
    else if isPeriodicApplyType auraType then moddedPeriodMs
    else 0
  { auraType := auraType
    amount := amount
    miscValue := miscValue
    periodMs := period
    periodicTimer := (period : Int)
    periodicTicks := 0 }

/-- Holder duration normalization at apply (Rust
`spells/aura.rs:4963-4986` plus the JEF-548b ctor clamp):
a zero raw becomes `300` on a non-permanent spell, while a
permanent zero (max duration `-1` or the passive-visual
shape) becomes `-1`. A negative raw (the DBC `-1`) stays,
and a positive raw takes the DURATION-modded value — with a
modded result at or below zero suppressing the whole
application (`none`), and a modded result under 200 ms
clamped to `300`. `rawDuration` is the post-scaling base
(`comboScaledDuration` over `duration_ms`, DBC column 0
absolute value, `-1` preserved, missing row `0`;
`entry.rs:290-313` — identity at 0 combo), `moddedDuration`
its post-mod value (`cooldown.rs:712-727`, which itself
returns the raw value untouched at or below zero).
Permanent shapes reach this function as a `-1` raw (the
apply gate maps them before the call), so the zero arm here
is exactly the non-permanent case.

Named divergences kept from C++ `CalculateDuration` + holder
construction (`SpellEntry.cpp:720-750`, `SpellAuras.cpp:6501`,
:6531-6543`): EXC-TMR-19 CLOSED (JEF-497a: permanence only on
max `-1` or passive-visual; a non-permanent zero used to stay
`0` and the sweep expired it, matching the pre-548b oracle —
JEF-548b invalidated that shape, see below), EXC-TMR-22
CLOSED (JEF-497 arm 2: combo-point scaling toward max via
`comboScaledDuration`, matching the oracle; the negative
clamp is modeled, the `i32::MAX` saturation is not),
EXC-TMR-25 (a duration modded to zero or below suppresses
the apply entirely; C++ clamps the modded value at `0` and
still creates the holder), EXC-TMR-20 CLOSED (JEF-548b: the
ctor `else` arm (`SpellAuras.cpp:6539-6543`) rewrites a
non-permanent duration under 200 ms — including the 0-row —
to 300/300 at construction; the sweep now only sees live
holders diminished to 0 mid-life). -/
def initialDuration (rawDuration moddedDuration : Int) : Option Int :=
  if rawDuration = 0 then some 300
  else if rawDuration < 0 then some rawDuration
  else if moddedDuration ≤ 0 then none
  else if moddedDuration < 200 then some 300
  else some moddedDuration

/-- Combo-point duration scaling toward max (Rust
`entry.rs:combo_scaled_duration_ms`, C++
`SpellEntry.cpp:724-730`, clamp `:741-742`): a player-held
combo count scales a non-permanent base toward max —
`raw + (max - raw) * combo / 5` in integer math. Skipped on
negative raws (pinned passthrough, `-1` included), on equal
rows, and at 0 combo (identity). A scaling that lands below
`0` clamps to `0`; the Rust upper saturation at `i32::MAX`
is unmodeled (unreachable in traces). Callers feed the
scaled base as `initialDuration`'s raw arm. -/
def comboScaledDuration (raw maxDur combo : Int) : Int :=
  if raw = -1 ∨ raw < 0 then raw
  else if raw = maxDur ∨ combo = 0 then raw
  else max 0 (raw + (maxDur - raw) * combo / 5)

/-- One aura application, timer-relevant fields of Rust
`AuraHolder` (`mangos-entities/src/aura.rs:85-116`). Slot,
positivity, stacks, proc charges, and script state never touch
the countdowns and are omitted; the persistent-area dynobject
link is an `orphanSweep` input flag. Permanent is not a flag:
it is exactly `durationMs = -1` (any non-positive duration is
frozen by AU-2), where C++ keeps a separate `m_permanent`. -/
structure Holder where
  /-- Applied spell id. -/
  spellId : Nat
  /-- Applying caster guid. -/
  caster : Nat
  /-- Remaining duration ms, signed; `-1` permanent. -/
  durationMs : Int
  /-- Duration at apply; refresh restores to this (AU-5). -/
  maxDurationMs : Int
  /-- Effect slots in effect-index order (Rust fixed three). -/
  effects : List (Option EffectState)
deriving DecidableEq

/-- Holder construction (Rust `AuraHolder::new` via apply,
`aura.rs:2487-2494` + :2683-2685): duration and max duration
both start at the normalized value, and an application whose
effects are all absent applies nothing. Composes with
`initialDuration`: `none` there (suppressed) stays `none` here,
and suppression is tested before the refresh path in Rust, so a
suppressed reapply does not refresh either (see
`refreshFirst`). -/
def newHolder (spellId caster : Nat) (duration : Option Int)
    (effects : List (Option EffectState)) : Option Holder :=
  match duration with
  | none => none
  | some d =>
    if effects.all Option.isNone then none
    else some
      ({ spellId := spellId, caster := caster, durationMs := d,
          maxDurationMs := d, effects := effects } : Holder)

/-- AU-5: refresh restores the remaining duration to the
holder's own max duration and restarts the periodic phase
(Rust `spells/aura.rs` refresh arm, C++ `Aura::Refresh`
`SpellAuras.cpp:308-360`: `:313` zeroes `m_periodicTick`
and `:316` `CalculatePeriodic` retimes to a full period).
Each held effect keeps its aura type, amount, misc, and
period; ticks restart at zero and the timer at a full period.
EXC-TMR-21 CLOSED (JEF-498, named in
`agent-docs/spec-mapping.md`): a refreshed periodic aura
restarts at a full period, matching the oracle.
C++ `RefreshHolder` writes the same duration field
(`SpellAuras.cpp:7223-7227`); the periodic restart is the
`Aura::Refresh` half (`:308-360`). -/
def refreshEffect (e : EffectState) : EffectState :=
  { e with periodicTicks := 0, periodicTimer := (e.periodMs : Int) }

def refreshHolder (h : Holder) : Holder :=
  { h with durationMs := h.maxDurationMs, effects := h.effects.map (Option.map refreshEffect) }

/-- AU-5 routing: a reapply refreshes the FIRST holder matching
(spell, caster) on the unit (Rust `iter_mut().find`,
`spells/aura.rs:2448-2463`) and applies nothing new. `none`
means no match — the fresh-apply path. Rust reaches this only
after the duration normalization, so an EXC-TMR-25 suppression
returns before any refresh. -/
def refreshFirst (holders : List Holder) (spellId caster : Nat) :
    Option (List Holder) :=
  match holders with
  | [] => none
  | h :: rest =>
    if h.spellId = spellId && h.caster = caster then
      some (refreshHolder h :: rest)
    else (refreshFirst rest spellId caster).map (fun tail => h :: tail)

/-- One due periodic tick, collected during the holder pass and
applied afterwards (Rust `PeriodicTick`, `spells.rs:426-436`). -/
structure PeriodicTick where
  /-- Holder owner. -/
  target : Nat
  /-- Holder caster. -/
  caster : Nat
  /-- Holder spell id. -/
  spellId : Nat
  /-- Firing effect's aura type. -/
  auraType : Nat
  /-- Firing effect's amount. -/
  amount : Int
  /-- Firing effect's index within the holder. -/
  effectIndex : Nat
  /-- Firing effect's misc value. -/
  miscValue : Int
deriving DecidableEq

/-- Index-annotated list, order preserved (the indices are the
Rust `enumerate` holder/effect indices the sweep sorts on). -/
def enumerate (xs : List α) : List (Nat × α) :=
  let rec go (i : Nat) : List α → List (Nat × α)
    | [] => []
    | x :: rest => (i, x) :: go (i + 1) rest
  go 0 xs

/-- AU-1: one effect step (Rust `spells/aura.rs:2864-2891`):
non-periodic effects pass through; a periodic effect decrements
and, at or below zero, fires exactly one tick — rearming with
phase kept (`Timer.periodicStep`) and counting the tick. C++
`Aura::Update` is the same step (`SpellAuras.cpp:528-546`),
including firing at exactly `0`. The tick count is `u32` in
Rust (`periodic_ticks`); overflow past `2^32` ticks is out of
scope, as its C++ comment concedes for infinite auras. -/
def tickEffect (target : Nat) (h : Holder) (effectIndex : Nat)
    (e : EffectState) (diff : Nat) : EffectState × Option PeriodicTick :=
  if !isPeriodic e then (e, none)
  else
    let step := Timer.periodicStep e.periodicTimer (e.periodMs : Int) diff
    let e1 := { e with periodicTimer := step.1 }
    if step.2 then
      ({ e1 with periodicTicks := e.periodicTicks + 1 },
        some
          ({ target := target, caster := h.caster,
              spellId := h.spellId, auraType := e.auraType,
              amount := e.amount, effectIndex := effectIndex,
              miscValue := e.miscValue } : PeriodicTick))
    else (e1, none)

/-- AU-1 + AU-2: one holder step (Rust `spells/aura.rs:2863-2898`):
every present effect ticks in index order, then the holder
duration steps (`Timer.gatedTickInt` — positive durations only,
expiring at or below zero, AU-2). A holder expiring on this tick
has therefore already fired any tick due on it. Returns the
post-step holder, its ticks in effect order, and the expiry flag.

Ordering note against C++ `SpellAuraHolder::Update`
(`SpellAuras.cpp:7095-7221`): there the duration decrement (and
the channel drain inside it) runs BEFORE the per-effect aura
updates (:7140 against :7178-7180); Rust runs effects first.
The fire/expire events on a shared tick come out the same — C++
expiry removal is a separate later sweep — but any observer
reading mid-update state sees them in the opposite order; the
Rust order is modeled. EXC-TMR-23 (kept): the C++ holder update
opens with PvP/PvE heartbeat break rolls (:7099-7138) that can
remove the holder before any countdown; Rust has no heartbeat
state at all, and none is modeled. -/
def tickHolder (target : Nat) (h : Holder) (diff : Nat) :
    Holder × List PeriodicTick × Bool :=
  let stepped := (enumerate h.effects).map (fun pair =>
    match pair.2 with
    | none => (none, none)
    | some e =>
      let r := tickEffect target h pair.1 e diff
      (some r.1, r.2))
  let effects1 := stepped.map Prod.fst
  let ticks := stepped.filterMap Prod.snd
  let dur := Timer.gatedTickInt h.durationMs diff
  ({ h with effects := effects1, durationMs := dur.1 }, ticks, dur.2)

/-- Result of one unit's aura update (AU-4). -/
structure UnitStep where
  /-- Surviving holders, original order, post-tick state. -/
  holders : List Holder
  /-- Ticks collected this update, holder then effect order. -/
  ticks : List PeriodicTick
  /-- Expired holder indices in removal order: back-to-front
  (descending). Removal side effects run in this order. -/
  removalOrder : List Nat
deriving DecidableEq

/-- AU-4 corpse arm (Rust `update_auras` dead path): the
periodic-only step — every present effect ticks via `tickEffect`,
durations untouched, no expiry, no removals. -/
def tickCorpseHolder (target : Nat) (h : Holder) (diff : Nat) :
    Holder × List PeriodicTick :=
  let stepped := (enumerate h.effects).map (fun pair =>
    match pair.2 with
    | none => (none, none)
    | some e =>
      let r := tickEffect target h pair.1 e diff
      (some r.1, r.2))
  ({ h with effects := stepped.map Prod.fst },
    stepped.filterMap Prod.snd)

/-- AU-4: one unit's holder pass with expiry sweep (Rust
`update_auras` inner loop + sweep, `spells/aura.rs:5560-5668`,
zero arm `sweep_zero_duration_holders:5671-5705`).

* A dead unit's holders still step their periodic effects
  (JEF-499b corpse arm, C++ `Aura::Update`, which carries no
  alive gate): timers advance and due ticks collect, exactly as
  `tickEffect` steps them alive. Duration countdown, expiry,
  and the zero sweep stay frozen on the corpse — the kept
  EXC-TMR-24 freeze remainder. Death removal itself lives
  outside this update: the kill path strips every holder except
  passive and death-persistent ones (JEF-499a, C++
  `Unit::RemoveAllAurasOnDeath`), which is why corpses can
  carry ticking holders at all.
* Otherwise every holder steps in order (`tickHolder`), ticks
  collect across the whole pass, and expired holders are swept
  only after tick application (`process_periodic_ticks` runs
  between collection and removal in Rust; here ticks are
  returned for the caller to apply at that point). Removal is
  back-to-front by holder index with remove-mode Expire.
  EXC-TMR-27 (kept, Rust-landed JEF-550): Lean models no
  combo-point cleanup on the Expire path; Rust
  `remove_aura_at_mode` now subtracts the 148 holder amount on
  Expire (`SpellAuras.cpp:5530-5546`). Lean stays unmodeled.
* EXC-TMR-18 (kept): holders of channeled spells tick in this
  general pass like any other — Rust holder state has no
  channeled marker. C++ skips channeled holders here
  (`Objects/Unit.cpp:2916-2919`) and updates them from the
  channel instead (`Spell.cpp:4247-4287`), so tick phase
  relative to the channel differs while tick counts agree.

C++ removes expired holders in a separate front-to-back pass
that restarts after each removal (`Unit.cpp:2924-2936`): the
surviving set is the same, but removal side effects (including
the cooldown seam's CD-9 fade conversion on holder removal)
fire in ascending order there and descending order here.
`removalOrder` exists so traces can pin the modeled order. -/
def updateUnitAuras (target : Nat) (alive : Bool)
    (holders : List Holder) (diff : Nat) : UnitStep :=
  if !alive then
    let stepped := holders.map (fun h => tickCorpseHolder target h diff)
    { holders := stepped.map Prod.fst,
      ticks := stepped.flatMap Prod.snd,
      removalOrder := [] }
  else
    let stepped := (enumerate holders).map (fun pair =>
      (pair.1, tickHolder target pair.2 diff))
    let ticks := stepped.flatMap (fun p => p.2.2.1)
    -- A non-permanent zero-duration holder is swept on its next
    -- update even though its countdown never ran (Rust
    -- `sweep_zero_duration_holders`, `spells/aura.rs:5671-5705`;
    -- C++ `Objects/Unit.cpp:2929-2932`).
    -- Permanent is exactly `durationMs = -1` here, so every `0`
    -- holder is non-permanent. Its tick still fired above.
    let expired := stepped.filterMap (fun p =>
      if p.2.2.2 || p.2.1.durationMs == 0 then some p.1 else none)
    let kept := stepped.filterMap (fun p =>
      if p.2.2.2 || p.2.1.durationMs == 0 then none else some p.2.1)
    { holders := kept, ticks := ticks, removalOrder := expired.reverse }

/-- Persistent-area orphan pre-pass (Rust `update_auras` head,
`spells/aura.rs:2815-2853`): holders whose dynamic object is
gone (or whose owner left its radius, or a reloaded persistent
holder with no object at all) are visited — back-to-front by
index, remove-mode Default — BEFORE any ticking. The orphan
verdict per holder (object presence, radius test, persistent
spell shape) is caller-side and arrives paired with each
holder. Rust drops only the persistent-area slots there
(JEF-537 arm 1: `remove_single_aura_effect`, whole-holder
funnel exit only for the last effect); the timer-observable
fact modeled here is the visitation-before-tick order, and
the kept/removed partition is exact for the single-effect
holders the generator emits. -/
def orphanSweep (flagged : List (Holder × Bool)) :
    List Holder × List Nat :=
  let idx := enumerate flagged
  let removed := idx.filterMap (fun p =>
    if p.2.2 then some p.1 else none)
  let kept := idx.filterMap (fun p =>
    if p.2.2 then none else some p.2.1)
  (kept, removed.reverse)

/-- AU-4 (global half): Rust sorts ALL expired `(target, index)`
pairs by descending index alone before removing
(`spells/aura.rs:2902`, stable `sort_by_key` on `Reverse(index)`),
so removals interleave across units by index while each unit's
own removals stay back-to-front and equal-index removals keep
target collection order. -/
def sweepOrder (expired : List (Nat × Nat)) : List (Nat × Nat) :=
  expired.mergeSort (fun a b => b.2 ≤ a.2)

/-- Result of one map-wide aura update (AU-4 + AU-6 phases). -/
structure AurasStep where
  /-- Per-unit results in input unit order. -/
  perUnit : List (Nat × UnitStep)
  /-- Every tick collected, unit then holder then effect order;
  applied before any removal (AU-4). -/
  ticks : List PeriodicTick
  /-- Global removal visitation order (`sweepOrder`). -/
  removals : List (Nat × Nat)
deriving DecidableEq

/-- The full aura update over all units (Rust `update_auras`,
`spells/aura.rs:2807-2906`, minus the orphan pre-pass in
`orphanSweep`, which Rust runs first). Units arrive as
`(guid, alive, holders)`; Rust collects player keys then
creature keys from hash maps, so cross-unit order is unspecified
there and is exactly the list order here. Tick application
(`process_periodic_ticks`) sits between collection and the
sweep in Rust — ticks from a holder expiring on this same
update still land. -/
def updateAuras (units : List (Nat × Bool × List Holder))
    (diff : Nat) : AurasStep :=
  let perUnit := units.map (fun u =>
    (u.1, updateUnitAuras u.1 u.2.1 u.2.2 diff))
  let ticks := perUnit.flatMap (fun p => p.2.ticks)
  let expiredAll := perUnit.flatMap (fun p =>
    p.2.removalOrder.reverse.map (fun i => (p.1, i)))
  { perUnit := perUnit, ticks := ticks,
    removals := sweepOrder expiredAll }

/-- CS-9 (holder half): shorten one holder by `delay` and
realign its periodic timers to the new duration (Rust
`delay_aura_holders` body, `spells/cast.rs:1512-1532`): the
duration floors at zero (`Timer.shortenFloored`), then each
periodic effect's countdown becomes `Timer.realignTimer` of the
new duration — including effects on a holder just shortened to
zero, whose timers become a full period (the holder itself is
swept on its next update, AU-2). Rust re-tests `period = 0`
beside `is_periodic`; the predicate already implies it. C++ is
`DelaySpellAuraHolder` + `RefreshAuraPeriodicTimers`
(`Objects/Unit.cpp:4196-4217`, `SpellAuras.cpp:7236-7248`). -/
def shortenHolder (h : Holder) (delay : Int) : Holder :=
  let duration1 := (Timer.shortenFloored h.durationMs delay).1
  let effects1 := h.effects.map (fun oe =>
    match oe with
    | none => none
    | some e =>
      if isPeriodic e then
        some { e with
          periodicTimer :=
            Timer.realignTimer duration1 (e.periodMs : Int) }
      else some e)
  { h with durationMs := duration1, effects := effects1 }

/-- CS-9: shorten every matching holder on one unit (Rust
`delay_aura_holders`, `spells/cast.rs:1498-1539`): holders of
`spellId` from `caster` with a strictly positive duration —
permanent and already-expired holders are skipped whole, their
periodic timers included. Driven per unit in
`AzerothSpec.Cast.shortenTargets` order with the effective
delay from `AzerothSpec.Cast.shortenChannelCast`. -/
def delayAuraHolders (holders : List Holder) (spellId caster : Nat)
    (delay : Int) : List Holder :=
  holders.map (fun h =>
    if h.spellId ≠ spellId || h.caster ≠ caster || h.durationMs ≤ 0
      then h
    else shortenHolder h delay)

/-- CS-4 (removal half): drop every holder of `spellId` from
`caster` on one unit (Rust `remove_auras_by_caster_spell`,
`spells/cast.rs:2549-2564`): the `end_channel(interrupted =
true)` tail that runs after a shorten-to-zero
(`cast.rs:1479-1480`). Survivors keep unit order — Rust removes
back-to-front by repeated `rposition`, which preserves the order
of what stays. C++ is `Unit::RemoveAurasByCasterSpell`
(`Objects/Unit.cpp:3817-3831`), reached from `DelayedChannel`
through `InterruptSpell` → `cancel` (`Spell.cpp:7618`,
`Objects/SpellCaster.cpp:1798-1821`, `Spell.cpp:3646-3658`).
JEF-323 closed the W3-s4 finding that the model kept shortened
holders here: on the ending cut the caller shortens first
(`delayAuraHolders`), then removes with this on the same
`shortenTargets` units. -/
def removeHoldersByCasterSpell (holders : List Holder)
    (spellId caster : Nat) : List Holder :=
  holders.filter (fun h =>
    !decide (h.spellId = spellId ∧ h.caster = caster))

/-- Timer families in map-tick phase order (AU-6 record). -/
inductive TickPhase where
  /-- Swing decrement + melee (`update_ai`). -/
  | swing
  /-- Cast/channel ticks, pending triggered, delayed hits
  (`update_casts`). -/
  | casts
  /-- Aura periodic ticks + durations + sweep (`update_auras`). -/
  | auras
deriving DecidableEq

/-- AU-6: within one map tick the timer families run swings,
then casts, then auras (Rust `map.rs:2874`, :2877, :2905` —
proc processing, scripts, summons, and other phases sit between
casts and auras but touch no countdown in this seam). Observable
consequences: a cast executed this tick applies auras that first
tick on the NEXT aura phase, and a channel's drain/range verdict
for the tick precedes that tick's aura ticks on its target. C++
runs spells and auras together per unit inside `Unit::Update`
(`_UpdateSpells`, `Objects/Unit.cpp:2894-2936`), so cross-unit
same-tick interactions interleave differently there; the
per-family order for one unit agrees. This constant is the
order record traces pin against. -/
def mapTickPhaseOrder : List TickPhase :=
  [TickPhase.swing, TickPhase.casts, TickPhase.auras]

end AzerothSpec.Aura




