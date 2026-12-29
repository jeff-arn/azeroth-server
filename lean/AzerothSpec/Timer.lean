/-
Shared countdown-timer core — Lean 4 model (timers seam, slice W3-s2).

The timer inventory (JEF-316, `agent-docs/spec-mapping.md` timers seam)
found one countdown discipline under three family machines, so the
shared arithmetic lives here once: decrement-by-diff, clamp shapes,
fire predicates, the periodic anti-drift rearm, the per-second drain
clock, and the modulo realign. The family submodels
(`AzerothSpec.Swing`, `AzerothSpec.Cast`, `AzerothSpec.Aura`) hold
the state machines built from these steps, each pinned to its
SW/CS/AU row. The small decrement/clamp/fire lemmas at the end of
this file are the proven core for this slice; family boundary and
monotonicity theorems are slice W3-s3, golden traces W3-s4.

Two arithmetics, kept distinct because Rust keeps them distinct:

* Unsigned remaining (`Nat`): the swing timers are `[u32; 2]`
  decremented with `saturating_sub` (`ai.rs:2097-2099`), which is
  exactly `Nat` truncated subtraction. Readiness is `= 0`.
* Signed remaining (`Int`): cast `remaining_ms`, the channel cost
  clock, holder `duration_ms`, and aura `periodic_timer` are all
  `i32` and may overshoot below zero (`cast.rs:1550-1551`,
  `aura.rs:2869-2870`); firing is `≤ 0` and the overshoot carries
  phase information the periodic rearm uses. Folding these into
  saturating `Nat` would destroy that phase, so nothing here does.

Idealizations, uniform across the timer files:

* `diff` (Rust `diff_ms : u32`) is `Nat`. Signed steps agree with
  Rust while `diff < 2^31`: Rust converts with
  `i32::try_from(diff).unwrap_or(i32::MAX)` while C++ masks with
  `diff & 0x7FFFFFFF` (`SpellAuras.cpp:532`); at and above `2^31`
  those two already disagree with each other, and the model
  subtracts the exact `diff`. Real map ticks are far below this.
* Signed values are exact `Int`: no `i32` overflow. The model
  agrees while every `i32` intermediate (remaining ± delay,
  drain sums) stays in range; Rust debug builds would panic past
  it and release builds would wrap.
* `f32` field and range values are exact `Rat` (as in
  `AzerothSpec.Xp` / `AzerothSpec.Cooldown`); `f32 as u32` casts go
  through `truncToNat`. `NaN` has no `Rat` counterpart and is out
  of scope (Rust comparisons against it are false, noted at each
  use).
* Unit and caster GUIDs are opaque `Nat` keys; existence, position,
  and holder-collection questions arrive as explicit inputs, the
  same convention as `AzerothSpec.Cooldown.SpellModSums`.
-/

namespace AzerothSpec.Timer

/-- Scope bound for the signed steps: model and Rust agree while a
tick's `diff` stays below `2^31` ms (see file header). -/
def diffScope : Nat := 2147483648

/-- The channel per-second drain period: `channel_cost_ms` starts
and resets at exactly 1000 ms (Rust `spells.rs` `ActiveCast`,
`channel_cost_ms: 1000`; `cast.rs:357`, :2408, :2496) — C++ holder
`m_timeCla` (ctor init `SpellAuras.cpp:6501`, reset :7154). -/
def channelCostPeriod : Int := 1000

/-- Floor of a rational (same definition as `AzerothSpec.Xp`); the
denominator is always positive. -/
def ratFloor (q : Rat) : Int :=
  q.num / (q.den : Int)

/-- The Rust `f32 as u32` truncating cast: truncate toward zero,
negatives saturate to `0`. On non-negative `q` this is the floor. -/
def truncToNat (q : Rat) : Nat :=
  (ratFloor q).toNat

/-- Collected spell-mod sums for one op (`total_flat`/`total_pct`
from the `apply_spell_mod` holder scan, Rust `cooldown.rs:564-680`).
Same shape and caller-side convention as
`AzerothSpec.Cooldown.SpellModSums`; duplicated so the timer files
stay self-contained like the earlier model files. Amounts are
`i32` in Rust, hence `Int`. -/
structure ModSums where
  totalFlat : Int
  totalPct : Int
deriving DecidableEq

/-- Spell-mod composition (Rust `spell_mod_apply`,
`mangos-spells/src/entry.rs:743`): flat sums add to the base, then
the percent sum scales the sum. Exact over `Rat`. -/
def spellModApply (base : Rat) (flat pct : Int) : Rat :=
  base + ((base + (flat : Rat)) * (pct : Rat) / 100 + (flat : Rat))

/-- One modded value with the players-only gate of
`apply_spell_mod` (Rust `cooldown.rs:574-576`): a non-player
caster, or a spell with the ignore-caster-modifiers bit, gets the
base value back. -/
def moddedValue (isPlayer ignoresCasterMods : Bool) (mods : ModSums)
    (base : Rat) : Rat :=
  if isPlayer && !ignoresCasterMods then
    spellModApply base mods.totalFlat mods.totalPct
  else base

/-- Unsigned decrement: Rust `timer.saturating_sub(diff_ms)` on the
`u32` swing timers (`ai.rs:2097-2099`), which is `Nat` truncated
subtraction. C++ reaches the same values by a conditional subtract
with an explicit zero floor (`Objects/Unit.cpp:303-310`, three
timers to Rust's two — EXC-TMR-1, recorded in `Swing.lean`). -/
def tickNat (t diff : Nat) : Nat :=
  t - diff

/-- Unsigned readiness: a swing is due exactly at `0` (Rust
`attack_timers[i] == 0`, `ai.rs:2821`, :2836; C++
`IsAttackReady`, `Objects/Unit.cpp:9378`). -/
def readyNat (t : Nat) : Bool :=
  t = 0

/-- Signed decrement: Rust `remaining -= diff as i32` on cast,
channel, holder, and periodic timers (`cast.rs:1550`, :2494, :2532,
:2760; `aura.rs:2869`, :2893`). The result may go negative; the
overshoot is behavior, not noise (see `periodicRearm`). C++
preparing/channel timers instead clamp through
`difftime >= m_timer ? 0 : m_timer - difftime`
(`Spell.cpp:4193-4196`, :4289-4292) on an unsigned `m_timer`; the
observable fire point (`m_timer == 0` against Rust `≤ 0`) is the
same, and pushback arithmetic in C++ runs on the clamped value
where Rust runs on the possibly negative one — both only ever read
it while strictly positive, so the clamp difference is not
observable there either. -/
def tickInt (t : Int) (diff : Nat) : Int :=
  t - (diff : Int)

/-- Signed fire predicate: due at or below zero (Rust
`remaining_ms <= 0` throughout `cast.rs` update paths;
`periodic_timer <= 0`, `aura.rs:2870` — C++ `Aura::Update` ticks
also at exactly 0 "to prevent lost last tick",
`SpellAuras.cpp:534`). -/
def firedInt (t : Int) : Bool :=
  t ≤ 0

/-- Pushback extension clamp (CS-3 arithmetic core): adding
`delay` to `remaining` may not pass `total`; the second component
is the effective (possibly clamped) delay Rust reports in
`SMSG_SPELL_DELAYED` (Rust `cast.rs:1420-1428`; C++ `Spell::Delayed`,
`Spell.cpp:7554-7562`). A hit at full remaining clamps to a zero
delay and changes nothing. -/
def extendCapped (remaining delay total : Int) : Int × Int :=
  if remaining + delay > total then (total, total - remaining)
  else (remaining + delay, delay)

/-- Shortening clamp (CS-4 arithmetic core): removing `delay`
from `remaining` floors at zero; the second component is the
effective removed amount (Rust `cast.rs:1461-1467`; C++
`Spell::DelayedChannel`, `Spell.cpp:7586-7594`). Holder durations
take the same shape without the reported amount
(`cast.rs:1512-1516`; C++ `DelaySpellAuraHolder`,
`Objects/Unit.cpp:4206-4209`). -/
def shortenFloored (remaining delay : Int) : Int × Int :=
  if remaining < delay then (0, remaining)
  else (remaining - delay, delay)

/-- Periodic anti-drift rearm (AU-1 core): after a fire, the timer
keeps its phase by adding one period back, unless it overshot by
more than a full period, in which case it restarts from `0` (and
therefore fires again on the next tick). At most one period is
ever added back, so one update yields at most one tick however
large `diff` was (Rust `aura.rs:2870-2878`; C++ `Aura::Update`,
`SpellAuras.cpp:538-541`). -/
def periodicRearm (t period : Int) : Int :=
  if t < -period then 0 else t + period

/-- One periodic-effect step (AU-1): decrement by `diff`, fire at
or below zero, rearm with `periodicRearm`. The second component
reports the (single) tick. Callers only invoke this for periodic
effects with `period > 0`; the function is total regardless. -/
def periodicStep (timer period : Int) (diff : Nat) : Int × Bool :=
  if tickInt timer diff ≤ 0 then
    (periodicRearm (tickInt timer diff) period, true)
  else (tickInt timer diff, false)

/-- One per-second drain-clock step (CS-10 core): decrement by
`diff`; at or below zero a drain falls due and the clock resets to
exactly `channelCostPeriod` — the overshoot is discarded, unlike
`periodicRearm`, so a long tick still drains only once (Rust
`cast.rs:2492-2503`; C++ `m_timeCla`, `SpellAuras.cpp:7146-7154`). -/
def perSecondStep (cost : Int) (diff : Nat) : Int × Bool :=
  if tickInt cost diff ≤ 0 then (channelCostPeriod, true)
  else (tickInt cost diff, false)

/-- Holder-duration step (AU-2 core): only a strictly positive
duration counts down at all — permanent (`-1`) and already-expired
holders are untouched — and the holder expires when the
decremented value reaches zero or below. Rust keeps the negative
remainder until the sweep removes the holder (`aura.rs:2892-2897`);
C++ clamps the stored value to `0` (`SpellAuras.cpp:7140-7144`),
which its sweep then tests for equality. The expiry event is the
same; the stored remainder differs and the Rust value is kept
here. -/
def gatedTickInt (duration : Int) (diff : Nat) : Int × Bool :=
  if duration > 0 then
    (tickInt duration diff, tickInt duration diff ≤ 0)
  else (duration, false)

/-- Modulo realign (CS-9 core): after a holder's duration is
shortened, each periodic timer is reset so the remaining ticks
still divide the new duration — `duration % period` when a full
period remains, the whole remaining duration otherwise, with an
exact division taking a full period instead of `0` (Rust
`cast.rs:1523-1531`; C++ `Aura::UpdatePeriodicTimer`,
`SpellAuras.cpp:503-519`). Call sites have `duration ≥ 0` and
`period > 0`, where `Int` modulo is the C++ remainder. -/
def realignTimer (duration period : Int) : Int :=
  if (if duration > period then duration % period else duration) = 0
    then period
  else if duration > period then duration % period else duration

/-! ## Core lemmas

Decrement, clamp, and fire facts every family submodel relies on.
All statements are about the definitions above only. The audit for
every theorem in this section lives in
`AzerothSpec.TimerAxiomAudit`. -/

/-- Unsigned decrement never increases the timer. -/
theorem tickNat_le (t diff : Nat) : tickNat t diff ≤ t := by
  unfold tickNat
  omega

/-- An unsigned timer is ready after a tick exactly when the tick
covered the whole remainder (boundary: `diff = t` fires). -/
theorem tickNat_eq_zero_iff (t diff : Nat) :
    tickNat t diff = 0 ↔ t ≤ diff := by
  unfold tickNat
  omega

/-- A zero-length unsigned tick changes nothing. -/
theorem tickNat_zero_diff (t : Nat) : tickNat t 0 = t := by
  unfold tickNat
  omega

/-- Successive unsigned ticks compose into one tick of the summed
length: intermediate saturation loses nothing. -/
theorem tickNat_add (t a b : Nat) :
    tickNat (tickNat t a) b = tickNat t (a + b) := by
  unfold tickNat
  omega

/-- A longer unsigned tick leaves no more remaining than a shorter
one. -/
theorem tickNat_anti_diff {t d1 d2 : Nat} (h : d1 ≤ d2) :
    tickNat t d2 ≤ tickNat t d1 := by
  unfold tickNat
  omega

/-- Signed decrement never increases the timer. -/
theorem tickInt_le_self (t : Int) (diff : Nat) :
    tickInt t diff ≤ t := by
  unfold tickInt
  omega

/-- A signed timer has fired after a tick exactly when the tick
reached the remainder (boundary: `diff = t` fires). -/
theorem tickInt_nonpos_iff (t : Int) (diff : Nat) :
    tickInt t diff ≤ 0 ↔ t ≤ (diff : Int) := by
  unfold tickInt
  omega

/-- Successive signed ticks compose into one tick of the summed
length, overshoot included. -/
theorem tickInt_add (t : Int) (a b : Nat) :
    tickInt (tickInt t a) b = tickInt t (a + b) := by
  unfold tickInt
  omega

/-- A longer signed tick leaves no more remaining than a shorter
one. -/
theorem tickInt_anti_diff {t : Int} {d1 d2 : Nat} (h : d1 ≤ d2) :
    tickInt t d2 ≤ tickInt t d1 := by
  unfold tickInt
  omega

/-- Extension never passes the total. -/
theorem extendCapped_le_total (r dl total : Int) :
    (extendCapped r dl total).1 ≤ total := by
  unfold extendCapped
  split <;> omega

/-- With a non-negative delay and a remainder within the total,
extension never shortens the cast. -/
theorem extendCapped_ge (r dl total : Int) (hdl : 0 ≤ dl)
    (hr : r ≤ total) : r ≤ (extendCapped r dl total).1 := by
  unfold extendCapped
  split <;> omega

/-- Shortening never goes below zero, whatever the inputs. -/
theorem shortenFloored_nonneg (r dl : Int) :
    0 ≤ (shortenFloored r dl).1 := by
  unfold shortenFloored
  split <;> omega

/-- With a non-negative delay, shortening never lengthens the
remainder. -/
theorem shortenFloored_le (r dl : Int) (hr : 0 ≤ r) (hdl : 0 ≤ dl) :
    (shortenFloored r dl).1 ≤ r := by
  unfold shortenFloored
  split <;> omega

/-- A periodic step ticks exactly when the tick reached the
remainder. -/
theorem periodicStep_ticked_iff (timer period : Int) (diff : Nat) :
    (periodicStep timer period diff).2 = true ↔
      timer ≤ (diff : Int) := by
  unfold periodicStep tickInt
  by_cases h : timer - (diff : Int) ≤ 0
  · simp [h]
    omega
  · simp [h]
    omega

/-- A fired periodic step rearms into `[0, period]`: phase is kept,
and the deep-overshoot clamp lands on `0`, never below. -/
theorem periodicStep_bounds_of_fired (timer period : Int)
    (diff : Nat) (hp : 0 < period) (h : timer ≤ (diff : Int)) :
    0 ≤ (periodicStep timer period diff).1 ∧
      (periodicStep timer period diff).1 ≤ period := by
  have hf : tickInt timer diff ≤ 0 := by
    unfold tickInt
    omega
  unfold periodicStep periodicRearm
  simp [hf]
  split <;> omega

/-- An unfired periodic step is the plain decrement. -/
theorem periodicStep_eq_of_not_fired (timer period : Int)
    (diff : Nat) (h : (diff : Int) < timer) :
    periodicStep timer period diff = (tickInt timer diff, false) := by
  have hf : ¬ tickInt timer diff ≤ 0 := by
    unfold tickInt
    omega
  unfold periodicStep
  simp [hf]

/-- A drain falls due exactly when the tick reached the cost
clock. -/
theorem perSecondStep_due_iff (cost : Int) (diff : Nat) :
    (perSecondStep cost diff).2 = true ↔ cost ≤ (diff : Int) := by
  unfold perSecondStep tickInt
  by_cases h : cost - (diff : Int) ≤ 0
  · simp [h]
    omega
  · simp [h]
    omega

/-- A due drain resets the clock to a full second; overshoot is
discarded. -/
theorem perSecondStep_due_value (cost : Int) (diff : Nat)
    (h : cost ≤ (diff : Int)) :
    (perSecondStep cost diff).1 = channelCostPeriod := by
  have hf : tickInt cost diff ≤ 0 := by
    unfold tickInt
    omega
  unfold perSecondStep
  simp [hf]

/-- A non-positive holder duration never counts down and never
newly expires (permanent holders included). -/
theorem gatedTickInt_of_nonpos (duration : Int) (diff : Nat)
    (h : duration ≤ 0) :
    gatedTickInt duration diff = (duration, false) := by
  unfold gatedTickInt
  split
  · exfalso
    omega
  · rfl

/-- A positive holder duration expires exactly when the tick
reaches it (boundary: `diff = duration` expires). -/
theorem gatedTickInt_expired_iff (duration : Int) (diff : Nat)
    (h : 0 < duration) :
    (gatedTickInt duration diff).2 = true ↔
      duration ≤ (diff : Int) := by
  unfold gatedTickInt tickInt
  split
  · simp only [decide_eq_true_eq]
    omega
  · exfalso
    omega

/-- Realignment of a positive duration against a positive period
lands in `(0, period]`: the next tick is always a genuine fraction
of the new duration away. -/
theorem realignTimer_bounds (duration period : Int)
    (hd : 0 < duration) (hp : 0 < period) :
    0 < realignTimer duration period ∧
      realignTimer duration period ≤ period := by
  have hmod_nonneg : 0 ≤ duration % period :=
    Int.emod_nonneg duration (by omega)
  have hmod_lt : duration % period < period :=
    Int.emod_lt_of_pos duration hp
  unfold realignTimer
  by_cases hgt : duration > period
  · by_cases hz : duration % period = 0
    · simp [hgt, hz]
      omega
    · simp [hgt, hz]
      omega
  · by_cases hz : duration = 0
    · simp [hz]
      omega
    · simp [hgt, hz]
      omega

end AzerothSpec.Timer



