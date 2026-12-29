/-
Swing timers — Lean 4 model (timers seam, slice W3-s2).

Pins: each definition is pinned in its doc comment to the Rust
source and to the C++ parity oracle (VMaNGOS is Tier 1 truth; see
`agent-docs/spec-mapping.md`, reqs SW-1..SW-4). This file models the
RUST behavior branch-for-branch. Where Rust and C++ diverge, the
divergence stays a named exception (EXC-TMR-1..8) recorded at the
exact definition it touches. Family theorems are slice W3-s3; the
golden-trace comparison against Rust is slice W3-s4.

Rust sources:
* Timer storage: `mangos-entities/src/unit.rs:343` (attack-speed
  pct triple), :361 (`attack_timers: [u32; 2]`), :442/:451 (init).
* Decrement + tick order: `mangos-map/src/ai.rs:2085-2111`.
* Combat entry: `ai.rs:1979-1991`; attack stop (timers untouched):
  `ai.rs:2031-2048`.
* Swing step: `ai.rs:2797-2857` (offhand presence :2773-2777,
  swing intervals :2781-2792 and :2847-2857).
* Reach (distance only): `motion.rs:2862-2864`.
* Haste recompute: `spells/immunity.rs:463-523`; the aura-apply
  arm that multiplies stored pcts into form base times:
  `spells/aura.rs:1347-1362`.

C++ oracle: `vmangos/src/game/Objects/Unit.cpp` (decrement
:303-310, melee state :388-428, extra attacks :284-301, combat
entry `Attack` :4666-4750, percent mod :9740-9762, readiness
:9378, reset :501), `Objects/Unit.h:421-428`,
`Objects/UnitDefines.h:62,73`,
`Objects/SpellCaster.cpp:1727-1745`.

Idealizations: shared with `AzerothSpec.Timer` (unsigned timers
are `Nat`, attack-time fields and pcts are exact `Rat`). The
`UNIT_FIELD_BASEATTACKTIME` fields are `f32` bit patterns read
through `f32::from_bits` in Rust; here each field arrives as its
exact `Rat` value. Reach, victim presence, script melee toggles,
and the HASTE spell-modded amounts are explicit inputs.
-/

import AzerothSpec.Timer

namespace AzerothSpec.Swing

/-- Default swing interval when an attack-time field is not
positive (Rust literal `2000` at `ai.rs:2790` and :2855) — C++
`BASE_ATTACK_TIME` (`Objects/UnitDefines.h:73`). -/
def defaultAttackTimeMs : Nat := 2000

/-- EXC-TMR-2 record (named exception, `agent-docs/spec-mapping.md`):
C++ keeps main- and off-hand swings at least
`ATTACK_DISPLAY_DELAY` (200 ms, `Objects/UnitDefines.h:62`) apart
by pushing the other timer up on every swing (`Unit.cpp:410-415`,
:420-424). Rust has no separation: both timers at `0` swing on the
same tick (see `updateMelee`). The value is recorded here only. -/
def excTmr2AttackDisplayDelayMs : Nat := 200

/-- `DelayAutoAttacks` push-out delay (Rust literal `100` at
`ai.rs:3039` and `:3044`; C++ `Unit.cpp:378-386`,
`max(batch, 100)`). The spell-batching interval is unmodeled
(instant casts apply synchronously, `spells.rs`), so only the
100 ms floor is recorded here. -/
def delayAutoAttacksMs : Nat := 100

/-- `SPELL_AURA_MOD_ATTACKSPEED` aura type id (Rust
`mangos-spells/src/defines.rs:127`): hastes all three slots. -/
def auraModAttackSpeed : Nat := 9

/-- `SPELL_AURA_MOD_MELEE_HASTE` aura type id (Rust
`defines.rs:130`): hastes main + offhand. -/
def auraModMeleeHaste : Nat := 138

/-- `SPELL_AURA_MOD_RANGED_HASTE` aura type id (Rust
`defines.rs:131`): hastes the ranged slot. -/
def auraModRangedHaste : Nat := 140

/-- `SPELL_AURA_MOD_RANGED_AMMO_HASTE` aura type id (Rust
`defines.rs:132`): hastes the ranged slot. -/
def auraModRangedAmmoHaste : Nat := 141

/-- `spellmod::HASTE` op id (Rust `defines.rs:404`): the mod each
haste amount passes through before folding (`immunity.rs:488-495`).
Recorded for trace fidelity; the model receives post-mod amounts. -/
def spellmodHaste : Nat := 23

/-- The two swing countdowns (Rust `attack_timers: [u32; 2]`,
`mangos-entities/src/unit.rs:367`, initialized `[0, 0]` at :451,
so a fresh unit is immediately swing-ready). EXC-TMR-1: there is
no third (ranged) timer and no auto-shot machine — C++ ticks
`RANGED_ATTACK` alongside the melee pair (`Unit.cpp:309-310`);
the ranged entry survives in Rust only as an attack-time field
and pct slot (`refreshAttackTimes`), never as a countdown. -/
structure SwingTimers where
  /-- Main-hand ms until the next swing is due (`attack_timers[0]`). -/
  main : Nat
  /-- Off-hand ms until the next swing is due (`attack_timers[1]`). -/
  off : Nat
deriving DecidableEq

/-- SW-1: one AI tick decrements both timers by `diff`,
saturating at zero, for every player and creature whether or not
it has a victim (Rust `update_ai`, `ai.rs:2095-2101`). There is no
conditional skip: C++ decrements only nonzero timers
(`Unit.cpp:303-310`), which is the same function on `u32`. -/
def tickTimers (s : SwingTimers) (diff : Nat) : SwingTimers where
  main := Timer.tickNat s.main diff
  off := Timer.tickNat s.off diff

/-- Main-hand readiness (Rust `attack_timers[0] == 0`,
`ai.rs:2819-2821`). -/
def mainReady (s : SwingTimers) : Bool :=
  Timer.readyNat s.main

/-- Off-hand readiness (Rust `attack_timers[1] == 0`,
`ai.rs:2833-2836`). -/
def offReady (s : SwingTimers) : Bool :=
  Timer.readyNat s.off

/-- SW-2: one swing interval from an attack-time field (Rust
`swing_time_ms`, `ai.rs:2847-2857`, and `offhand_swing_time_ms`,
:2781-2792, same shape on the `+1` field): a positive field
truncates to `u32` ms, anything else (zero, negative, or NaN,
whose `> 0.0` test is false in Rust) falls back to
`defaultAttackTimeMs`. C++ resets from field over pct times pct —
the stored field value itself (`Unit.h:421`, `Unit.cpp:501`) —
with the 2000 ms default coming from field initialization rather
than a reset-time fallback, so the truncation points differ while
the observable interval agrees on positive fields. The fields are
net of haste already: haste rewrites the fields (SW-3), and the
reset reads them raw, exactly as here. -/
def swingTimeMs (field : Rat) : Nat :=
  if field > 0 then Timer.truncToNat field else defaultAttackTimeMs

/-- Combat entry (Rust `attack_start`, `ai.rs:2110-2144`): the
MAIN timer is never touched. Any entry with an off-hand weapon
equipped delays the OFF-hand to a full interval
(`offhand_swing_time_ms`, `ai.rs:2973-2986`), matching
C++ `Unit::Attack` ("delay offhand weapon attack to next attack
time", `Unit.cpp:4741-4744`, `ResetAttackTimer(OFF_ATTACK)`,
`Unit.cpp:501`). JEF-495 closes EXC-TMR-5 for fresh entry: the
old Rust behavior zeroed MAIN and kept OFF, the exact inverse.
JEF-542 closes the switch-victim residual the same way: the
oracle tail is unconditional, so `hadVictim` no longer gates the
delay (kept as a parameter for the golden surface). -/
def attackStart (s : SwingTimers) (_hadVictim haveOffhand : Bool)
    (offField : Rat) : SwingTimers :=
  if haveOffhand then { s with off := swingTimeMs offField }
  else s

/-- The three attack-time fields the haste recompute rewrites:
`UNIT_FIELD_BASEATTACKTIME`, `+1` (off-hand), and
`UNIT_FIELD_RANGEDATTACKTIME` (Rust `immunity.rs:512-520`). The
ranged field exists even though no ranged countdown does
(EXC-TMR-1). -/
structure AttackTimeFields where
  main : Rat
  off : Rat
  ranged : Rat
deriving DecidableEq

/-- The stored attack-speed pct triple (Rust
`mod_attack_speed_pct: [f32; 3]`, `unit.rs:343`, init `[1.0; 3]`
at :442) — C++ `m_modAttackSpeedPct` (`Unit.h:421`). Values below
`1` mean faster (shorter) swings. -/
structure AttackSpeedPct where
  main : Rat
  off : Rat
  ranged : Rat
deriving DecidableEq

/-- The neutral pct triple, Rust init `[1.0; 3]`. -/
def neutralPct : AttackSpeedPct where
  main := 1
  off := 1
  ranged := 1

/-- SW-3 factor: one haste amount as a swing-time multiplier
(Rust `refresh_attack_speed`, `immunity.rs:465-474`): a positive
amount `v` speeds swings up (`100 / (100 + v)`, always in
`(0, 1)`), a negative amount slows them (`(100 - v) / 100`), zero
is neutral. Exact over `Rat`; the amount is the HASTE-modded aura
amount already truncated back to `i32` (`immunity.rs:496-497`).
C++ applies the same percent algebra incrementally through
`ApplyAttackTimePercentMod` (`Unit.cpp:9740-9762`) on apply and
remove; Rust recomputes the product from scratch on every holder
change, so apply/remove drift cannot accumulate here. -/
def hasteFactor (amount : Int) : Rat :=
  if amount > 0 then 100 / (100 + (amount : Rat))
  else if amount < 0 then (100 - (amount : Rat)) / 100
  else 1

/-- SW-3 slot routing + fold: each holder effect multiplies its
routed slots by its factor — attack-speed to all three, melee
haste to main + off-hand, both ranged hastes to ranged, anything
else ignored (Rust `immunity.rs:480-501`). Effects arrive as
`(auraType, moddedAmount)` pairs in holder order; the holder scan
itself is caller-side. -/
def hasteStep (p : AttackSpeedPct) (auraType : Nat) (amount : Int) :
    AttackSpeedPct :=
  let f := hasteFactor amount
  { main := if auraType = auraModAttackSpeed
        || auraType = auraModMeleeHaste then p.main * f else p.main
    off := if auraType = auraModAttackSpeed
        || auraType = auraModMeleeHaste then p.off * f else p.off
    ranged := if auraType = auraModAttackSpeed
        || auraType = auraModRangedHaste
        || auraType = auraModRangedAmmoHaste then p.ranged * f
      else p.ranged }

/-- SW-3 recompute: the full pct triple from all held haste
effects, folded left from neutral (Rust `immunity.rs:475-502`). -/
def hastePcts (effects : List (Nat × Int)) : AttackSpeedPct :=
  effects.foldl (fun p e => hasteStep p e.1 e.2) neutralPct

/-- SW-3 field rescale for one slot: unchanged slots (old pct
zero or equal to new) and zero fields are skipped; otherwise the
field is rewritten by the old-to-new ratio `cur / old * new`
(Rust `immunity.rs:508-521`), which preserves the unmodded base
the field was derived from. -/
def rescaleSlot (cur old new : Rat) : Rat :=
  if old = 0 || old = new || cur = 0 then cur else cur / old * new

/-- SW-3 refresh: when the recomputed pct triple differs from
the stored one, every attack-time field is rescaled
slot-by-slot; an identical triple leaves the fields untouched
(Rust `immunity.rs:503-523`). Only the fields move — an in-flight
swing countdown keeps its remaining time and the new speed takes
effect at the next reset, as in C++ (whose percent-mod likewise
never rewrites `m_attackTimer`). The stored triple becomes `new`
at the same point; callers keep it beside the fields. -/
def refreshAttackTimes (fields : AttackTimeFields)
    (old new : AttackSpeedPct) : AttackTimeFields :=
  if old = new then fields
  else
    { main := rescaleSlot fields.main old.main new.main
      off := rescaleSlot fields.off old.off new.off
      ranged := rescaleSlot fields.ranged old.ranged new.ranged }

/-- Everything outside the timers that one melee step reads
(Rust `update_melee_attacking`, `ai.rs:2797-2845`), supplied by
the caller. -/
structure MeleeInputs where
  /-- A melee victim is set (`melee_victim`, `ai.rs:2798`). -/
  hasVictim : Bool
  /-- Attacker is alive (`ai.rs:2801`). -/
  attackerAlive : Bool
  /-- Victim is alive (`ai.rs:2801`). -/
  victimAlive : Bool
  /-- SW-4: the current-cast slot is occupied
  (`casts.contains_key`, `ai.rs:2806`). -/
  castOccupied : Bool
  /-- Script melee toggle off, or creature fleeing
  (`ai.rs:2811-2818`). -/
  meleeBlocked : Bool
  /-- Victim in melee reach, distance only (`can_reach_melee`,
  `motion.rs:2862-2864`; the reach arm of `CanAutoAttackTarget`,
  `Unit.cpp:366-367`). -/
  canReach : Bool
  /-- Swing facing gate (`CanAutoAttackTarget` BAD_FACING arm,
  `Unit.cpp:369-373`; JEF-543 arm 1, EXC-TMR-7): beyond 1.4yd 2D
  center distance the victim must lie inside the attacker's
  2*PI/3 front arc. Rust `swing_has_bad_facing`
  (`ai.rs`, `has_in_arc` + 1.4 center threshold, missing
  positions fail open). The golden traces stage every in-reach
  victim 3.0yd behind the attacker, so the generator feeds this
  as `s.reach` (see `TimerGen.swingRunStep`). -/
  badFacing : Bool
  /-- Dual-wielding (`have_offhand_weapon`, `ai.rs:2773-2777`:
  players with an equipped off-hand only; EXC-TMR-8: creature
  off-hand swings are dead — C++ creatures resolve virtual
  off-hand weapons here). -/
  haveOffhand : Bool
  /-- Main-hand attack-time field (`UNIT_FIELD_BASEATTACKTIME`). -/
  mainField : Rat
  /-- Off-hand attack-time field (`+1`). -/
  offField : Rat
deriving DecidableEq

/-- The observable result of one melee step: post-step timers,
which swings fired, and whether the attacker stopped (victim or
self dead). Damage and packets are outside the timer seam. -/
structure MeleeOutcome where
  timers : SwingTimers
  mainSwung : Bool
  offSwung : Bool
  stopped : Bool
deriving DecidableEq

/-- No swing, timers untouched, still attacking. -/
def meleeIdle (s : SwingTimers) : MeleeOutcome where
  timers := s
  mainSwung := false
  offSwung := false
  stopped := false

/-- SW-2 + SW-4: the melee swing step on already-decremented
timers (Rust `update_melee_attacking`, `ai.rs:2797-2845`; C++
`UpdateMeleeAttackingState`, `Unit.cpp:388-428`). Branch order,
exactly as Rust:

* No victim: idle. Either side dead: stopped (`attack_stop`
  clears the victim but never touches the timers,
  `ai.rs:2031-2048`).
* SW-4: a unit with a cast in the current-cast slot does not
  swing at all. C++ gates on `IsNonMeleeSpellCasted(false)`
  (`Unit.cpp:392`, `SpellCaster.cpp:1727-1745`), which looks
  through next-melee and autorepeat slots; Rust has neither
  (next-melee queue is unresolved U5), so any slotted cast —
  including a channeled spell still preparing — blocks swings.
  Timers keep ticking underneath (SW-1 is unconditional), so a
  swing held by a cast fires on the first tick after it ends.
* Script toggle / fleeing: idle.
* Both hands unready: idle.
* Victim out of reach with at least one ready hand: no swing,
  each ready timer pushed out to `delayAutoAttacksMs` (JEF-496:
  Rust `ai.rs:3024-3047`, C++ `DelayAutoAttacks`,
  `Unit.cpp:378-386`, called at :433).
* Victim unfaced with at least one ready hand: no swing, each
  ready timer pushed out to `delayAutoAttacksMs` (JEF-543 arm 1:
  Rust `swing_has_bad_facing` gate, C++ BAD_FACING arm `:438-444`
  which likewise calls `DelayAutoAttacks`; the player
  `SendAttackSwingBadFacingAttack` toast (`:441-442`) has no Rust
  sender and stays a named residual — the reach arm sets the same
  precedent with no toast either).
  EXC-TMR-6 narrowed: only the cant-attack (`:447`) push-out arm
  stays unmodeled. EXC-TMR-7 CLOSED for suppression (the gate
  above); the toast send is the named residual.
* Otherwise each ready hand swings, with same-tick separation
  (JEF-542, `Unit.cpp:408-427`): a swinging hand first pushes
  the other nearly-ready (< 200) timer out to the 200 ms display
  floor, and readiness is re-checked after the push — so a main
  swing suppresses a ready off-hand this tick (and vice versa).
  A ready main hand still swings when the off-hand is on cooldown
  or no off-hand weapon is equipped; a ready off-hand (weapon
  equipped) swings when the main hand is on cooldown.

Kept divergences on this step: EXC-TMR-2 CLOSED by JEF-542
(same-tick double swing is now impossible: the push-out plus the
re-check suppress the second hand), EXC-TMR-3 (no parry haste:
when a defender parries, C++ hastes the defender's nearer timer
by 40% of its swing interval, floored at 20% remaining,
`Unit.cpp:1604-1638`; the Rust parry outcome now hastens the
victim's nearer timer the same way (`ai.rs` Parry arm, JEF-493),
unmodeled on the Lean step), EXC-TMR-4 (extra-attack queue:
C++ drains queued extra attacks before the decrement,
`Unit.cpp:284-301`; Rust drains the queue on the normal
main-hand swing (`ai.rs`, JEF-494 — off-hand and extra
swings never drain), unmodeled on the Lean step).

Divergence history: W3-s2 found the off-hand gated on the main
hand — the whole step returned early when the main timer was
nonzero (`ai.rs:2819-2824`), so the off-hand could only swing
on a main-swing tick and its period was quantized to main-hand
ticks with unequal weapon speeds. C++ admits an off-hand-only
swing: its early-out needs both timers unready
(`Unit.cpp:395-396`) and each hand then fires independently
(:408-428). JEF-321 fixed Rust to the C++ shape (independent
`main_ready` / `off_ready` arms); this definition models the
fixed behavior, proven at `updateMelee_offhand_independent`.
JEF-542 models the same-tick separation inside that shape
(push the other hand to 200 when nearly ready, re-check before
swinging), proven at `updateMelee_both_separate`. -/
def updateMelee (s : SwingTimers) (inp : MeleeInputs) : MeleeOutcome :=
  if !inp.hasVictim then meleeIdle s
  else if !inp.attackerAlive || !inp.victimAlive then
    { meleeIdle s with stopped := true }
  else if inp.castOccupied then meleeIdle s
  else if inp.meleeBlocked then meleeIdle s
  else if !mainReady s && !(inp.haveOffhand && offReady s) then meleeIdle s
  else if !inp.canReach then
    { meleeIdle s with timers :=
        { main := if mainReady s then delayAutoAttacksMs else s.main
          off := if inp.haveOffhand && offReady s then delayAutoAttacksMs
            else s.off } }
  else if inp.badFacing then
    { meleeIdle s with timers :=
        { main := if mainReady s then delayAutoAttacksMs else s.main
          off := if inp.haveOffhand && offReady s then delayAutoAttacksMs
            else s.off } }
  else
    -- JEF-542 same-tick separation (`Unit.cpp:408-427`): a
    -- swinging hand pushes the other nearly-ready (< 200) timer
    -- out to the 200 ms display floor, and readiness is re-checked
    -- after the push so a pushed hand does not swing this tick
    -- (EXC-TMR-2 CLOSED: same-tick double swing is impossible).
    let offPushed :=
      if mainReady s && inp.haveOffhand && s.off < 200 then 200 else s.off
    let offSwings := inp.haveOffhand && offPushed == 0
    let mainPushed :=
      if offSwings && s.main < 200 then 200 else s.main
    { timers :=
        { main := if mainReady s then swingTimeMs inp.mainField else mainPushed
          off := if offSwings then swingTimeMs inp.offField else offPushed }
      mainSwung := mainReady s
      offSwung := offSwings
      stopped := false }

/-- One full AI timer tick for a unit: decrement first, then the
melee step (Rust `update_ai`, `ai.rs:2085-2111` — timers for all
units, then creature AI, then swings for everyone with a victim).
A timer reaching `0` on this tick's decrement can therefore
swing on this same tick. C++ decrements inside `Unit::Update`
before its melee state runs (`Unit.cpp:303-310`), the same
observable order. -/
def updateAiStep (s : SwingTimers) (diff : Nat) (inp : MeleeInputs) :
    MeleeOutcome :=
  updateMelee (tickTimers s diff) inp

/-- Weapon-swap swing reset (parity slice JEF-561): equipping an
item with nonzero `Delay` to a melee hand slot while in combat
restarts that hand's countdown to the weapon `Delay` scaled by
the stored attack-speed pct (C++
`Player::_ApplyItemBonuses`, `Player.cpp:7075-7093`, via
`SetAttackTime`, `Unit.h:422-427`, and `ResetAttackTimer`,
`Unit.cpp:501`; unhasted pct is `1`, so the timer lands
exactly on `Delay`). Rust applies the same reset
(`apply_weapon_swap_reset`, `inventory.rs`), called after every
`equip_apply` into an equipment slot. `slot = 0` resets main,
`slot = 1` resets off; anything else (ranged included) leaves
both timers untouched — Rust models only two countdowns
(`unit.rs:448`; EXC-TMR-1, the JEF-561 ranged residual).
Out-of-combat and `Delay`-zero equips leave both timers
untouched (JEF-475 PIN). -/
def swapReset (s : SwingTimers) (slot : Nat) (inCombat : Bool)
    (delay : Nat) (pct : Rat) : SwingTimers :=
  if !inCombat || delay = 0 then s
  else if slot = 0 then { s with main := Timer.truncToNat (delay * pct) }
  else if slot = 1 then { s with off := Timer.truncToNat (delay * pct) }
  else s

end AzerothSpec.Swing



