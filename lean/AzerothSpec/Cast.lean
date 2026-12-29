/-
Cast timers — Lean 4 model (timers seam, slice W3-s2).

Pins: each definition is pinned in its doc comment to the Rust
source and to the C++ parity oracle (VMaNGOS is Tier 1 truth; see
`agent-docs/spec-mapping.md`, reqs CS-1..CS-11, revalidated post-W2b).
This file models the RUST behavior branch-for-branch. Where Rust
and C++ diverge, the divergence stays a named exception
(EXC-TMR-9..17) recorded at the exact definition it touches.
Family theorems are slice W3-s3; golden traces are slice W3-s4.

The machine is two-phase (Rust `ActiveCast`, `spells.rs:318-369`):
a preparing phase counts `remaining_ms` down to execution, then a
channeled spell reuses the same record as a channeling phase with
the channel duration as its new timer. Triggered non-channeled
casts never enter the per-caster slot at all (CS-7).

Rust sources: `mangos-map/src/spells/cast.rs` (init :320-414,
cancel :1169-1210, damage interference :1331-1540, preparing tick
:1543-1568, channel start :2376-2439, channel tick :2445-2540,
channel end :2569-2599, all-casts tick :2741-2791),
`mangos-map/src/spells.rs:438-448` (delay schedule),
`mangos-spells/src/entry.rs:322-346` (DBC cast time),
`mangos-map/src/spells/cooldown.rs:64-95` (power read/write,
hostile pair), `:712-727` (modded duration).

C++ oracle: `vmangos/src/game/Spells/Spell.cpp` (prepare
:3531-3541, triggered placement :3595-3607, cancel :3620-3632,
update :4179-4297, channel start :5093, delayed :7535-7610),
`Spells/Spell.h:423,525-526`, `Spells/SpellEntry.cpp:454-512`,
`Spells/SpellAuras.cpp:7146-7176` (drain), :7199-7218 (range),
`Objects/Unit.cpp:4196-4217` (holder shorten), `shared/Util.h:110`.

Idealizations: shared with `AzerothSpec.Timer` (signed remaining
is exact `Int`, ranges are exact `Rat`). Cast-time, duration,
range, and pushback-resist spell mods arrive as collected sums or
post-mod values (the holder scan and its charge drops are
caller-side, as in the cooldown seam); the resist roll's
`irand(0, 99)` draw is an explicit input so traces stay
deterministic. Scope: cast times and totals below `2^31` (Rust
`i32::try_from(cast_time).unwrap_or(i32::MAX)` at init, and
`total_ms as i32` wraps in the pushback path).
-/

import AzerothSpec.Timer

namespace AzerothSpec.Cast

/-- `spellmod::CASTING_TIME` op id (Rust
`mangos-spells/src/defines.rs:382`). Recorded for trace fidelity;
the model receives the post-mod cast time. -/
def spellmodCastingTime : Nat := 10

/-- `spellmod::NOT_LOSE_CASTING_TIME` op id (Rust
`defines.rs:381`): the mod the pushback-resist base 100 passes
through (CS-5). -/
def spellmodNotLoseCastingTime : Nat := 9

/-- `spellmod::RANGE` op id (Rust `defines.rs:377`): applied to
the channel max range after the CS-11 tolerance. -/
def spellmodRange : Nat := 5

/-- `spell_interrupt_flag::DAMAGE_PUSHBACK` bit (Rust
`defines.rs:307`): without it a preparing cast cannot be delayed. -/
def interruptDamagePushback : Nat := 0x02

/-- `spell_interrupt_flag::DAMAGE_CANCELS` bit (Rust
`defines.rs:308`): damage interrupts a preparing cast outright. -/
def interruptDamageCancels : Nat := 0x10

/-- `aura_interrupt_flag::DAMAGE_CANCELS` bit (Rust
`defines.rs:414`): damage ends a channel outright. -/
def chanDamageCancels : Nat := 0x0000_0002

/-- `aura_interrupt_flag::DAMAGE_CHANNEL_DURATION` bit (Rust
`defines.rs:418`): damage shortens a channel (CS-4). -/
def chanDamageDuration : Nat := 0x0000_4000

/-- `SPELL_CUSTOM_CHAN_NO_DIST_LIMIT` bit (Rust `cast.rs:2462`):
unlimited-range channel marker (CS-11; see the freeze candidate
at `updateChannel`). -/
def chanNoDistLimit : Nat := 0x008

/-- `power::HEALTH` sentinel (Rust `defines.rs:510`,
`0xFFFF_FFFE`): the power type whose pool is the health field
(`cooldown.rs:64-68`), with the strict never-pay-the-last-point
drain rule (CS-10). -/
def powerHealth : Nat := 4294967294

/-- `cast_result::FAILED_FIZZLE` (Rust `defines.rs:557`): sent
to a player caster when a per-second drain cannot be paid. -/
def failedFizzle : Nat := 29

/-- `cast_result::FAILED_INTERRUPTED` (Rust `defines.rs:575`):
sent when an interrupted preparing cast with a positive total is
cancelled. Recorded; packet emission is outside the seam. -/
def failedInterrupted : Nat := 35

/-- CS-1 (DBC half): the raw cast time from the
`SpellCastTimes` row (Rust `cast_time_ms_for_rank`,
`mangos-spells/src/entry.rs:336-346`; `cast_time_ms`,
`:322-324`, is the rank-`0` special case): `cast_time +
per_level * (rank / 5 - base_level)`, floored at `min_cast_time`,
negative results reading as instant (JEF-544 closed EXC-TMR-12:
the per-level term now threads the C++ `spellRank / 5`
(`SpellEntry.cpp:480-482`) — the caller passes the caster rank,
`0` for players/skill-less units, so the golden traces keep
passing `0`). A missing row is `0` and is a caller-side input
choice. The post-mod scaling half (`scaledCastTime` below)
closes EXC-TMR-9, -10, and -14. -/
def dbcCastTime (castTime castTimePerLevel rank baseLevel minCastTime :
    Int) : Nat :=
  (max (castTime + castTimePerLevel * (rank / 5 - baseLevel)) minCastTime).toNat

/-- CS-1 (modded half): the CASTING_TIME-modded cast time with
the `.max(0.0) as u32` tail (Rust `cast.rs:706-717`). The modded
value arrives post-scan as exact `Rat`. EXC-TMR-13 CLOSED
(JEF-545): flat CASTING_TIME mods skip on a zero raw cast time —
in Rust the scan drops neither value nor charges (`cooldown.rs`
zero-base guard), matching C++ which skips the mod on a zero base
(`SpellEntry.cpp:488-491`) so charges survive. Script
start hooks may still rewrite the value afterwards
(`cast.rs:761`); that rewrite is a caller-side input here. -/
def moddedCastTime (modded : Rat) : Nat :=
  Timer.truncToNat (max modded 0)

/-- CS-1 (scaling half, JEF-544): post-mod cast-speed scaling
with the ranged-slot `+500` (Rust `cast.rs:733-759`; C++
`GetCastTime`, `SpellEntry.cpp:493-509`). The caller passes the
scale `factor` — the `UNIT_MOD_CAST_SPEED` float for
non-ability/non-tradeskill casts, the ranged attack-speed pct for
ability-or-tradeskill ranged non-autorepeat casts, else `1` — and
sets `rangedSlotBonus` exactly when the spell is ranged-slot,
non-autorepeat, and its DBC row is present. EXC-TMR-9, -10, and
-14 closed: the modded-half divergences they named are gone; the
golden traces thread neutral inputs (`1`, no bonus), so the
scaled arms ride the Rust probes instead. -/
def scaledCastTime (modded : Nat) (factor : Rat)
    (rangedSlotBonus : Bool) : Nat :=
  Timer.truncToNat ((modded : Rat) * factor) +
    if rangedSlotBonus then 500 else 0

/-- One in-progress cast, timer-relevant fields of Rust
`ActiveCast` (`spells.rs:318-369`). Proc flags, applied-mod
bookkeeping, item context, and script state ride the same record
in Rust but never touch the countdowns and are omitted. -/
structure ActiveCast where
  /-- Casting spell id. -/
  spellId : Nat
  /-- Unit target guid when the cast target is a unit (Rust
  `CastTarget::Unit`); `none` for self/destination/item targets.
  Only the unit shape routes CS-9 holder shortening and CS-11
  range checks. -/
  targetUnit : Option Nat
  /-- Ms remaining, signed and allowed to overshoot below zero
  (Rust `remaining_ms: i32`). In the preparing phase this counts
  to execution; in the channeling phase, to channel end. -/
  remainingMs : Int
  /-- Phase total in ms (Rust `total_ms: u32`): the modded cast
  time while preparing, the channel duration while channeling.
  Pushback may not extend `remainingMs` past this (CS-3). -/
  totalMs : Nat
  /-- Triggered cast (Rust `triggered`): skips GCD (cooldown
  seam) and, when not channeled, the cast slot (CS-7). -/
  triggered : Bool
  /-- The spell is channeled (Rust `channeled`, from
  `is_channeled()`, `entry.rs:884-887`). -/
  channeled : Bool
  /-- Phase: `false` while preparing (including a channeled
  spell still in its cast time), `true` once channeling (Rust
  `channeling`). -/
  channeling : Bool
  /-- Pushback hits taken so far (Rust `delay_count: u8`, init
  `0`); shared across both phases of one cast, as in C++
  (`m_delayAtDamageCount`). -/
  delayCount : Nat
  /-- Per-second channel cost clock (Rust `channel_cost_ms`,
  init/reset 1000; CS-10). -/
  channelCostMs : Int
deriving DecidableEq

/-- CS-1: cast initialization (Rust `ActiveCast` construction,
`cast.rs:347-370`): remaining and total both start at the modded
cast time, pushback count at zero, channel cost clock at a full
second, preparing phase. C++ is the same two writes
(`m_casttime` at `Spell.cpp:3532`, `ReSetTimer()` at :3541 with
`Spell.h:423`). Rust saturates the signed copy at `i32::MAX`
(`cast.rs:350`); the scope bound keeps cast times below that, so
the exact cast is modeled. EXC-TMR-11 (kept): a triggered cast
keeps its full DBC cast time here — C++ zeroes the timer for
triggered-with-redundant-data and triggered-by-item casts
(`SpellEntry.cpp:456-464`), so those execute instantly there and
tick through `updatePendingTriggered` here. -/
def newCast (spellId : Nat) (targetUnit : Option Nat)
    (castTimeMs : Nat) (triggered channeled : Bool) : ActiveCast where
  spellId := spellId
  targetUnit := targetUnit
  remainingMs := (castTimeMs : Int)
  totalMs := castTimeMs
  triggered := triggered
  channeled := channeled
  channeling := false
  delayCount := 0
  channelCostMs := Timer.channelCostPeriod

/-- Where a successfully started cast lands (Rust slot placement,
`cast.rs:397-414`). -/
inductive Placement where
  /-- Triggered, not channeled, zero cast time: executes inside
  the start call. -/
  | executeNow
  /-- Triggered, not channeled, positive cast time: ticks on the
  pending list, never in the slot (CS-7). -/
  | pending
  /-- Everything else takes the per-caster current-cast slot.
  A zero-time slotted cast immediately runs one `updateCast`
  with `diff = 0`, which executes it (`cast.rs:410-413`). -/
  | slotted
deriving DecidableEq

/-- CS-7 (placement half): triggered non-channeled casts never
occupy the current-cast slot — timer `0` executes in the call,
timer `> 0` goes pending; channeled casts always take the slot,
triggered or not (Rust `cast.rs:402-410`). C++ `prepare` has the
same shape: triggered casts with `m_timer == 0` cast in place,
the rest "will execute at next tick or later without adding to
cast type slot" (`Spell.cpp:3595-3607`) — except the class of
triggered casts whose timer C++ forced to zero (EXC-TMR-11). -/
def placement (c : ActiveCast) : Placement :=
  if c.triggered && !c.channeled then
    if c.totalMs = 0 then Placement.executeNow else Placement.pending
  else Placement.slotted

/-- CS-2: the pushback delay schedule (Rust
`next_delay_at_damage_ms`, `spells.rs:440-448`): the first five
hits take 1000, 800, 600, 400, 200 ms and every later hit takes
200 ms; the counter stops advancing at `5`. Returns the delay
together with the next counter value. C++ is the same expression
(`GetNextDelayAtDamageMsTime`, `Spell.h:526`); Rust's `u8`
counter cannot wrap because it only increments below `5`. -/
def nextDelay (count : Nat) : Int × Nat :=
  if count < 5 then (1000 - (count : Int) * 200, count + 1)
  else (200, count)

/-- CS-5 (chance half): the resist total — base `100` through
the NOT_LOSE_CASTING_TIME mod, plus the summed RESIST_PUSHBACK
aura amounts, minus `100` (Rust `pushback_resisted` +
`pushback_resist_chance`, `cast.rs:1334-1367`). The modded base
and the aura sum are collected inputs; with identity mods the
total is exactly the aura sum. C++ composes it identically
(`Spell.cpp:7548-7551`, :7580-7584). -/
def pushbackResistChance (moddedBase resistPushbackTotal : Int) : Int :=
  moddedBase + resistPushbackTotal - 100

/-- CS-5 (roll half): pushback is resisted exactly when the
chance strictly beats the `irand(0, 99)` draw (Rust
`cast.rs:1366`; C++ `roll_chance_i`, `shared/Util.h:110`). The
draw is an input; at chance `≤ 0` no draw resists, at chance
`≥ 100` every draw does. -/
def pushbackResisted (chance roll : Int) : Bool :=
  chance > roll

/-- CS-3: preparing pushback (Rust `delay_spell_at_damage`
tail, `cast.rs:1420-1428`): take the next scheduled delay and
extend `remaining`, clamped at the phase total. Returns the
post-pushback cast and the effective delay (the value in the
delay packet, possibly `0` at full remaining). C++ is the same
clamp (`Spell.cpp:7554-7562`). The caller has already applied
the flag and resist gates (`delayAtDamage`). -/
def pushbackPreparing (c : ActiveCast) : ActiveCast × Int :=
  let step := nextDelay c.delayCount
  let ext := Timer.extendCapped c.remainingMs step.1 (c.totalMs : Int)
  ({ c with remainingMs := ext.1, delayCount := step.2 }, ext.2)

/-- CS-4 (cast half): channel shortening (Rust `delay_channel`,
`cast.rs:1459-1469`): take the next scheduled delay and remove
it from `remaining`, floored at zero. Returns the shortened cast
and the effective removed amount, which the caller also feeds
to the holder shortening (CS-9, `AzerothSpec.Aura`). C++ is the
same clamp (`Spell.cpp:7586-7594`). -/
def shortenChannelCast (c : ActiveCast) : ActiveCast × Int :=
  let step := nextDelay c.delayCount
  let cut := Timer.shortenFloored c.remainingMs step.1
  ({ c with remainingMs := cut.1, delayCount := step.2 }, cut.2)

/-- CS-9 (routing half): the units whose holders a channel
shortening reaches, in Rust order — the unit target first when
the target is a unit other than the channel owner, then the
owner (Rust `cast.rs:1473-1478`). EXC-TMR-15 (kept): C++
`DelayedChannel` shortens the holders on every hit target
(`Spell.cpp:7598-7608`) and its dynamic-object targets; Rust
reaches at most these two units and has no dynobject channel
holders to shorten. -/
def shortenTargets (caster : Nat) (c : ActiveCast) : List Nat :=
  match c.targetUnit with
  | some t => if t ≠ caster then [t, caster] else [caster]
  | none => [caster]

/-- The spell-flag and identity facts one damage hit reads,
supplied by the caller (Rust `delay_spell_at_damage`,
`cast.rs:1378-1443`; flags are the tested bits of
`interrupt_flags` / `channel_interrupt_flags`). -/
structure DamageInputs where
  /-- The cast owner is a player (`cast.rs:1392`, :1400-1402`):
  pushback and channel shortening are players-only; creature
  casts are never pushed. -/
  victimIsPlayer : Bool
  /-- Attacker is the cast owner: self-damage never shortens a
  channel (`cast.rs:1392`). -/
  selfDamage : Bool
  /-- `interruptDamagePushback` bit set (`cast.rs:1411-1413`). -/
  damagePushback : Bool
  /-- `interruptDamageCancels` bit set (`cast.rs:1407-1410`). -/
  damageCancels : Bool
  /-- `chanDamageDuration` bit set (`cast.rs:1389`). -/
  chanDuration : Bool
  /-- `chanDamageCancels` bit set (`cast.rs:1395-1397`). -/
  chanCancels : Bool
  /-- The CS-5 resist roll succeeded. Rust draws it only on the
  arms that reach it (after the flag tests), so traces supply it
  per hit. -/
  resisted : Bool
deriving DecidableEq

/-- What one damage hit did to the cast. -/
inductive DamageOutcome where
  /-- No timer effect (gate failed or resisted). -/
  | ignored
  /-- Preparing cast pushed back (CS-3). -/
  | pushed
  /-- Channel shortened, still running (CS-4). -/
  | shortened
  /-- Channel shortened to zero and ended; holders were
  still shortened first, then removed by the interrupted
  channel end (CS-4 + CS-9 order, JEF-323:
  `AzerothSpec.Aura.removeHoldersByCasterSpell` on `targets`). -/
  | shortenedEnded
  /-- Channel ended by the cancels flag. -/
  | channelCancelled
  /-- Preparing cast interrupted by the cancels flag. -/
  | castCancelled
deriving DecidableEq

/-- One damage hit, fully routed: the surviving cast (`none`
when the cast ended), the outcome, the effective delay, and
the units whose matching holders must be shortened by that
delay (CS-9; apply `AzerothSpec.Aura.delayAuraHolders` per
unit, in list order). -/
structure DamageStep where
  cast : Option ActiveCast
  outcome : DamageOutcome
  delayMs : Int
  targets : List Nat
deriving DecidableEq

/-- CS-3 + CS-4 + CS-5 dispatch: damage-taken interference for
the slotted cast (Rust `delay_spell_at_damage` + `delay_channel`,
`cast.rs:1378-1492`). Branch order exactly as Rust:

* Channeling: with the duration flag, shorten — but never for
  self-damage and never for a creature owner, and not when
  resisted; the holders shorten even when the cut ends the
  channel (Rust shortens before testing `remaining ≤ 0`), and
  on the ending cut the interrupted channel end then removes
  the matching holders on the `targets` units (JEF-323; Rust
  `end_channel`, `cast.rs:2574-2589`, modeled by
  `AzerothSpec.Aura.removeHoldersByCasterSpell`, applied by the
  caller after the CS-9 shortening).
  Without the duration flag but with the cancels flag, the
  channel ends unconditionally (no player or self test on that
  arm). Otherwise ignored.
* Preparing: creature owners are never pushed; the cancels flag
  interrupts before the pushback flag is read; without the
  pushback flag, ignored; resisted, ignored; otherwise pushed.

Pending triggered casts are unreachable here — they sit outside
the slot and take no pushback (CS-7). C++ runs the same two arms
through `Delayed`/`DelayedChannel` (`Spell.cpp:7535-7610`), with
its own projectile-delayed state exempted; Rust has no such
state on this path (delayed hits are castless, see
`delayedHitStep`). -/
def delayAtDamage (caster : Nat) (c : ActiveCast)
    (inp : DamageInputs) : DamageStep :=
  if c.channeling then
    if inp.chanDuration then
      if inp.selfDamage || !inp.victimIsPlayer || inp.resisted then
        { cast := some c, outcome := DamageOutcome.ignored,
          delayMs := 0, targets := [] }
      else
        let cut := shortenChannelCast c
        if cut.1.remainingMs ≤ 0 then
          { cast := none, outcome := DamageOutcome.shortenedEnded,
            delayMs := cut.2, targets := shortenTargets caster c }
        else
          { cast := some cut.1, outcome := DamageOutcome.shortened,
            delayMs := cut.2, targets := shortenTargets caster c }
    else if inp.chanCancels then
      { cast := none, outcome := DamageOutcome.channelCancelled,
        delayMs := 0, targets := [] }
    else
      { cast := some c, outcome := DamageOutcome.ignored,
        delayMs := 0, targets := [] }
  else if !inp.victimIsPlayer then
    { cast := some c, outcome := DamageOutcome.ignored,
      delayMs := 0, targets := [] }
  else if inp.damageCancels then
    { cast := none, outcome := DamageOutcome.castCancelled,
      delayMs := 0, targets := [] }
  else if !inp.damagePushback || inp.resisted then
    { cast := some c, outcome := DamageOutcome.ignored,
      delayMs := 0, targets := [] }
  else
    let pushed := pushbackPreparing c
    { cast := some pushed.1, outcome := DamageOutcome.pushed,
      delayMs := pushed.2, targets := [] }

/-- Result of one preparing-phase tick. -/
inductive PrepTick where
  /-- Still casting, timer decremented. -/
  | casting (c : ActiveCast)
  /-- Timer elapsed: the cast leaves the slot and executes
  (the record travels into execution, overshoot included). -/
  | execute (c : ActiveCast)
deriving DecidableEq

/-- CS-6: one preparing tick (Rust `update_cast`,
`cast.rs:1548-1568`): subtract `diff`; at or below zero the cast
is removed and executed. A zero `diff` executes an
already-elapsed (e.g. instant slotted) cast. C++ decrements its
unsigned timer with a zero clamp and casts at exactly `0`
(`Spell.cpp:4179-4208`) — the same fire tick; Rust's negative
overshoot is invisible because the record leaves the slot here.
Incapacitation interrupts checked beside the decrement in both
implementations route through `cancelCast`, not this step. -/
def tickPreparing (c : ActiveCast) (diff : Nat) : PrepTick :=
  let c1 := { c with remainingMs := Timer.tickInt c.remainingMs diff }
  if c1.remainingMs ≤ 0 then PrepTick.execute c1
  else PrepTick.casting c1

/-- CS-7 (ticking half): one pending triggered cast ticks with
exactly the preparing arithmetic (Rust `update_casts`,
`cast.rs:2753-2766`). Pending casts cannot be pushed back or
movement-interrupted — nothing outside this countdown and owner
existence (`updatePendingTriggered`) touches them. -/
def tickTriggered (c : ActiveCast) (diff : Nat) : PrepTick :=
  tickPreparing c diff

/-- CS-7: one tick of the whole pending-triggered list (Rust
`cast.rs:2749-2771`). Entries are `(caster, cast, present)`:
`present` records that the caster still resolves to a unit or a
gameobject (`cast.rs:2757` — gameobject casters tick here too);
absent-owner casts are silently dropped. Survivors keep list
order, due casts keep list order and execute after the partition
(Rust collects `keep`/`due` and executes `due` in order). -/
def updatePendingTriggered
    (pending : List (Nat × ActiveCast × Bool)) (diff : Nat) :
    List (Nat × ActiveCast × Bool) × List (Nat × ActiveCast) :=
  pending.foldl (fun acc entry =>
    match entry with
    | (caster, c, present) =>
      if !present then acc
      else match tickTriggered c diff with
        | PrepTick.casting c1 =>
            (acc.1 ++ [(caster, c1, true)], acc.2)
        | PrepTick.execute c1 =>
            (acc.1, acc.2 ++ [(caster, c1)])) ([], [])

/-- One projectile-delayed hit step: the same signed countdown
and partition shape as CS-7 (Rust `cast.rs:2774-2790`); the hit
payload itself is outside the timer seam, so only the timer and
due flag are modeled. -/
def delayedHitStep (remainingMs : Int) (diff : Nat) : Int × Bool :=
  let t := Timer.tickInt remainingMs diff
  (t, t ≤ 0)

/-- CS-8: channel entry at execution (Rust `start_channel`,
`cast.rs:2383-2408`): with a positive modded duration and a
living caster, the record flips to channeling with remaining
and total both set to the duration and the cost clock reset; the
pushback counter carries over from the preparing phase.
Otherwise the cast ends silently (`none`) — no channel, no
reinsertion. `moddedDurationMs` is the DURATION-modded DBC
duration (`cooldown.rs:712-727`), post-mod input. C++ writes
`m_timer = duration` at the same point (`Spell.cpp:5093`).
EXC-TMR-17 (kept): Rust computes that duration here, at
execution; C++ froze `m_duration` at prepare (`Spell.cpp:3538`)
and only assigns the timer at channel start, so holder changes
between prepare and execution move the Rust duration and not
the C++ one. -/
def startChannel (c : ActiveCast) (casterAlive : Bool)
    (moddedDurationMs : Int) : Option ActiveCast :=
  if moddedDurationMs ≤ 0 || !casterAlive then none
  else some { c with
    channeling := true
    remainingMs := moddedDurationMs
    totalMs := moddedDurationMs.toNat
    channelCostMs := Timer.channelCostPeriod }

/-- CS-11 (tolerance half): leeway on the spell's base max
range — hostile targets scale by `1.33`, everyone else adds
`1.25` — before the RANGE mod (Rust `cast.rs:2475-2482`; C++
`SpellAuras.cpp:7207-7215`). Hostility is an input: Rust reads
it through `is_hostile_pair` (player-vs-creature xor only,
`cooldown.rs:90-95`), C++ through full reactions
(`IsHostileTo`) — that approximation is caller-side and recorded
here so traces name which side supplied it. -/
def channelToleranceRange (baseRange : Rat) (hostile : Bool) : Rat :=
  if hostile then baseRange * (133 / 100 : Rat)
  else baseRange + (5 / 4 : Rat)

/-- CS-11 (modded half): tolerance first, RANGE mod second, so
flat range mods sit outside the hostile multiplier (Rust
`cast.rs:2470-2482`, `drop_charge = false` — re-checking range
never consumes charges). Players-only gate as in
`Timer.moddedValue`. -/
def moddedChannelRange (isPlayer ignoresCasterMods : Bool)
    (mods : Timer.ModSums) (baseRange : Rat) (hostile : Bool) : Rat :=
  Timer.moddedValue isPlayer ignoresCasterMods mods
    (channelToleranceRange baseRange hostile)

/-- CS-10 (amount half): one second of channel cost —
`mana_per_second + mana_per_second_per_level * caster_level`,
all `i32` in Rust (fields arrive as wrapping `u32 as i32` casts,
`cast.rs:2505-2507`; scope keeps them in range). C++ is the same
sum on the holder (`SpellAuras.cpp:7153`). Only a positive
amount ever drains. -/
def drainAmount (manaPerSecond manaPerSecondPerLevel : Int)
    (casterLevel : Nat) : Int :=
  manaPerSecond + manaPerSecondPerLevel * (casterLevel : Int)

/-- CS-10 (payment half): health-cost channels never pay the
last point (strict `current > amount`); every other power pays
on `current ≥ amount`, so an exact balance pays in full and
survives (Rust `cast.rs:2511-2528`; C++
`SpellAuras.cpp:7160-7172`, health through `ModifyHealth`, other
powers through `ModifyPower`). -/
def canPayDrain (powerType current : Nat) (amount : Int) : Bool :=
  if powerType = powerHealth then (current : Int) > amount
  else (current : Int) ≥ amount

/-- Everything outside the cast record that one channel tick
reads, supplied by the caller (Rust `update_channel`,
`cast.rs:2445-2540`). -/
structure ChannelInputs where
  /-- The spell still resolves; a missing spell ends the channel
  interrupted (`cast.rs:2450-2453`). -/
  spellKnown : Bool
  /-- Unit target alive and positioned (`cast.rs:2463-2466`). -/
  victimAliveAndPresent : Bool
  /-- Unlimited-range marker (`chanNoDistLimit` bit set). -/
  noDistLimit : Bool
  /-- Caster/target hostile pair (CS-11 tolerance choice). -/
  hostile : Bool
  /-- Spell base max range (`range_max`, `cast.rs:2475`). -/
  baseRange : Rat
  /-- RANGE-mod player gate (`cooldown.rs:574`). -/
  rangeModIsPlayer : Bool
  /-- RANGE-mod ignore-caster-modifiers bit. -/
  rangeModIgnores : Bool
  /-- Collected RANGE spell-mod sums. -/
  rangeMods : Timer.ModSums
  /-- Caster-to-target distance. Rust measures 2D center
  distance (`cast.rs:2483-2485`); C++ measures combat distance
  (`SpellAuras.cpp:7217`), so equal inputs are not equal
  measurements — traces must record which one fed the step. -/
  distance : Rat
  /-- Spell `mana_per_second` (CS-10). -/
  manaPerSecond : Int
  /-- Spell `mana_per_second_per_level` (CS-10). -/
  manaPerSecondPerLevel : Int
  /-- Caster level for the drain sum. -/
  casterLevel : Nat
  /-- Spell power type (`powerHealth` selects the strict rule). -/
  powerType : Nat
  /-- Caster's current pool for that power type. -/
  currentPower : Nat
deriving DecidableEq

/-- How a channel ended on this tick. -/
inductive ChannelEnd where
  /-- Interrupted: missing spell/target or out of range. The
  caster's holders of the spell are removed on this arm (Rust
  `end_channel`, `cast.rs:2577-2584`); removal itself is
  outside the timer seam. -/
  | interrupted
  /-- Fizzled: a due drain could not be paid (interrupted end
  plus `failedFizzle` for player casters). -/
  | fizzle
  /-- Ran its full remaining time. Holders survive this arm. -/
  | natural
deriving DecidableEq

/-- One channel tick, fully routed. -/
structure ChannelStep where
  /-- Surviving cast (`none` once ended). -/
  cast : Option ActiveCast
  /-- Caster pool after any paid drain. -/
  power : Nat
  /-- A drain was due and paid on this tick. -/
  drained : Bool
  /-- The tick returned before drain and decrement. Always
  `false` since JEF-322 closed the unlimited-range freeze
  (kept so the trace oracle still emits a `frozen` outcome if
  a freeze ever regresses). -/
  frozen : Bool
  /-- Ending, when the channel finished on this tick. -/
  ending : Option ChannelEnd
deriving DecidableEq

/-- An ended channel tick with the pool untouched. -/
def channelEnded (power : Nat) (ending : ChannelEnd) : ChannelStep where
  cast := none
  power := power
  drained := false
  frozen := false
  ending := some ending

/-- CS-10 + CS-11: one channeling tick (Rust `update_channel`,
`cast.rs:2445-2540`). Order exactly as Rust:

* Missing spell: end interrupted.
* Unit-target range block (only for a unit target other than
  the caster — self and destination channels skip it entirely):
  dead or unpositioned target ends interrupted; then, unless
  the no-distance-limit bit is set, `distance` strictly past
  `moddedChannelRange` ends interrupted (at exactly max range
  the channel survives).
* Drain clock: at most one due drain per tick, overshoot
  discarded (`Timer.perSecondStep`). A positive amount the pool
  cannot pay fizzles the channel before the remaining-time
  decrement; a non-positive amount never drains.
* Remaining time decrements last; at or below zero the channel
  ends naturally — so a channel whose last millisecond and a due
  drain land together still pays (or fizzles) first.

C++ splits this across the spell update (timer,
`Spell.cpp:4289-4297`) and the holder update (drain inside the
duration gate, `SpellAuras.cpp:7140-7176`; range,
:7182-7219), driven per-holder by the channel caster; Rust folds
all three into the cast with one cost clock per channel, which
is why multi-holder per-target costs (and the C++
no-target-per-second-cost gate) have no counterpart here.

JEF-322 CLOSED the W3-s2 parity candidate modeled here
before: the no-distance-limit branch used to return from the
whole tick (`cast.rs:2467-2469`), skipping the drain and the
remaining-time decrement, so an unlimited-range channel on
another unit never drained and never finished by timer
(`frozen` with the cast untouched). C++ skips only the
distance test and keeps updating (`SpellAuras.cpp:7199-7201`,
inside a holder update that already decremented duration and
drain clock), and Rust now matches: the bit gates just the
distance test. -/
def updateChannel (caster : Nat) (c : ActiveCast) (diff : Nat)
    (inp : ChannelInputs) : ChannelStep :=
  if !inp.spellKnown then channelEnded inp.currentPower ChannelEnd.interrupted
  else
    let rangeBlock : Bool := match c.targetUnit with
      | some t => t ≠ caster
      | none => false
    if rangeBlock && !inp.victimAliveAndPresent then
      channelEnded inp.currentPower ChannelEnd.interrupted
    else if rangeBlock && !inp.noDistLimit && inp.distance > moddedChannelRange
        inp.rangeModIsPlayer inp.rangeModIgnores inp.rangeMods
        inp.baseRange inp.hostile then
      channelEnded inp.currentPower ChannelEnd.interrupted
    else
      let cost := Timer.perSecondStep c.channelCostMs diff
      let c1 := { c with channelCostMs := cost.1 }
      let amount := drainAmount inp.manaPerSecond
        inp.manaPerSecondPerLevel inp.casterLevel
      if cost.2 && amount > 0
          && !canPayDrain inp.powerType inp.currentPower amount then
        channelEnded inp.currentPower ChannelEnd.fizzle
      else
        let paid := cost.2 && amount > 0
        let power1 := if paid then inp.currentPower - amount.toNat
                      else inp.currentPower
        let remaining := Timer.tickInt c1.remainingMs diff
        if remaining ≤ 0 then
          { cast := none, power := power1, drained := paid,
            frozen := false, ending := some ChannelEnd.natural }
        else
          { cast := some { c1 with remainingMs := remaining },
            power := power1, drained := paid, frozen := false,
            ending := none }

/-- Result of one slotted-cast tick, either phase. -/
inductive CastTick where
  /-- Preparing phase stepped (`tickPreparing`). -/
  | preparing (t : PrepTick)
  /-- Channeling phase stepped (`updateChannel`). -/
  | channeling (s : ChannelStep)
deriving DecidableEq

/-- One slotted cast tick, dispatching on phase (Rust
`update_cast`, `cast.rs:1543-1547`, driven for every slotted
caster by `update_casts`, :2741-2745). Channel inputs are read
only on the channeling arm. -/
def updateCast (caster : Nat) (c : ActiveCast) (diff : Nat)
    (inp : ChannelInputs) : CastTick :=
  if c.channeling then CastTick.channeling (updateChannel caster c diff inp)
  else CastTick.preparing (tickPreparing c diff)

/-- How a cancellation routes (Rust `cancel_cast`,
`cast.rs:1169-1210`). -/
inductive CancelOutcome where
  /-- Channeling cast: ends as an interrupted channel; the GCD
  armed at cast start stands. -/
  | channelEnded
  /-- Preparing cast: removed; the GCD reset question belongs to
  `AzerothSpec.Cooldown.resetGcd`. -/
  | preparingCancelled
deriving DecidableEq

/-- Cancellation routing (Rust `cancel_cast` head,
`cast.rs:1173-1179`): a channeling cast delegates to the channel
end — interrupt flag set, holders removed by the caller's
end-channel path, no GCD reset — while a preparing cast is
removed outright and resets its start-armed GCD exactly when
`totalMs > 0`, not triggered, and the spell has a GCD base
(`cast.rs:1188-1199`; that reset is
`AzerothSpec.Cooldown.resetGcd`, GCD-1). EXC-TMR-16 (kept,
outside the countdowns): Rust's channel end zeroes the channel
object and channel-spell fields synchronously
(`cast.rs:2585-2589`); C++ clears them through its
channel-update/finish flow (`Spell.cpp:4946`, channel clear at
`Objects/Unit.cpp:10786-10793`), so field visibility timing
differs even though the timer state after either end is empty.
Movement interruption (U4) reaches this same funnel from
movement handling and adds no timer behavior of its own. -/
def cancelCast (c : ActiveCast) : CancelOutcome :=
  if c.channeling then CancelOutcome.channelEnded
  else CancelOutcome.preparingCancelled

end AzerothSpec.Cast






