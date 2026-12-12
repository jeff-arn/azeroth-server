import Mathlib.Tactic
import AzerothSpec.Timer

/-!
Timer core theorems (timers seam, slice W3-s3) — proven properties
of the shared countdown arithmetic in `AzerothSpec.Timer`, on top
of the 21 core lemmas shipped with the model in W3-s2.

Every theorem here is about the Lean model only. No result assumes
anything about Rust or C++ code: fidelity of the model is
established by the slice-W3-s4 golden traces, not by extra
assumptions in this file. The audit for every theorem below lives
in `AzerothSpec.TimerAxiomAudit` (`#print axioms`), together with
the W3-s2 core lemmas.

The themes, per the slice brief: tick scheduling exactness (a tick
of exactly the remaining time lands on zero; one millisecond less
leaves exactly one), expiry boundaries, pushback and channel
clamp arithmetic, duration monotonicity, and the periodic
anti-drift rearm. Named exceptions `EXC-TMR-*` stay named at their
model definitions and are never closed here; where a theorem pins
a modeled divergence it says so.
-/
namespace AzerothSpec.Timer

/-- The channel drain period stays exactly one second. -/
theorem channelCostPeriod_eq : channelCostPeriod = 1000 := rfl

/-- The signed-step scope bound stays exactly `2^31` ms. -/
theorem diffScope_eq : diffScope = 2 ^ 31 := by norm_num [diffScope]

/-! ## Unsigned decrement: exact scheduling and boundaries -/

/-- Exact schedule: an unsigned tick of exactly the remaining time
lands on zero. -/
theorem tickNat_self (t : Nat) : tickNat t t = 0 := by
  unfold tickNat
  omega

/-- One millisecond short of the schedule leaves exactly one
millisecond (the expiry-minus-one side of the boundary). -/
theorem tickNat_pred {t : Nat} (h : 0 < t) : tickNat t (t - 1) = 1 := by
  unfold tickNat
  omega

/-- An unsigned timer still has time left after a tick exactly
when the tick was shorter than the remainder. -/
theorem tickNat_pos_iff {t diff : Nat} :
    0 < tickNat t diff ↔ diff < t := by
  unfold tickNat
  omega

/-- Below the boundary no saturation happens: what the tick took
plus what remains is the original timer. -/
theorem tickNat_add_diff_eq_of_le {t diff : Nat} (h : diff ≤ t) :
    tickNat t diff + diff = t := by
  unfold tickNat
  omega

/-- Readiness is exactly the zero test. -/
theorem readyNat_eq_true_iff {t : Nat} : readyNat t = true ↔ t = 0 := by
  simp [readyNat]

/-- Readiness after a tick is exactly the boundary test. -/
theorem readyNat_tickNat_iff {t diff : Nat} :
    readyNat (tickNat t diff) = true ↔ t ≤ diff := by
  rw [readyNat_eq_true_iff, tickNat_eq_zero_iff]

/-- Duration monotonicity, unsigned side: a longer timer never
leaves less remaining than a shorter one under the same tick. -/
theorem tickNat_mono_t {t₁ t₂ diff : Nat} (h : t₁ ≤ t₂) :
    tickNat t₁ diff ≤ tickNat t₂ diff := by
  unfold tickNat
  omega

/-- Once an unsigned tick covers the remainder, every longer tick
does too. -/
theorem tickNat_eq_zero_mono_diff {t d₁ d₂ : Nat}
    (h : tickNat t d₁ = 0) (hd : d₁ ≤ d₂) : tickNat t d₂ = 0 := by
  rw [tickNat_eq_zero_iff] at h ⊢
  omega

/-! ## Signed decrement: exact scheduling and boundaries -/

/-- The signed fire predicate is exactly the at-or-below-zero
test. -/
theorem firedInt_eq_true_iff {t : Int} : firedInt t = true ↔ t ≤ 0 := by
  simp [firedInt]

/-- Exact schedule, signed side: a tick of exactly the (natural)
remaining time lands on zero. -/
theorem tickInt_self_of_nat (t : Nat) : tickInt (t : Int) t = 0 := by
  unfold tickInt
  omega

/-- One millisecond short of the signed schedule leaves exactly
one millisecond. -/
theorem tickInt_pred_of_nat {t : Nat} (h : 0 < t) :
    tickInt (t : Int) (t - 1) = 1 := by
  unfold tickInt
  omega

/-- A signed timer is strictly positive after a tick exactly when
the tick fell short of the remainder. -/
theorem tickInt_pos_iff {t : Int} {diff : Nat} :
    0 < tickInt t diff ↔ (diff : Int) < t := by
  unfold tickInt
  omega

/-- Signed arithmetic is exact at every tick, overshoot included:
what remains plus what elapsed is the original timer. -/
theorem tickInt_add_diff (t : Int) (diff : Nat) :
    tickInt t diff + (diff : Int) = t := by
  unfold tickInt
  ring

/-- Duration monotonicity, signed side. -/
theorem tickInt_mono_t {t₁ t₂ : Int} {diff : Nat} (h : t₁ ≤ t₂) :
    tickInt t₁ diff ≤ tickInt t₂ diff := by
  unfold tickInt
  omega

/-- Once a signed tick fires, every longer tick fires. -/
theorem tickInt_nonpos_mono_diff {t : Int} {d₁ d₂ : Nat}
    (h : tickInt t d₁ ≤ 0) (hd : d₁ ≤ d₂) : tickInt t d₂ ≤ 0 := by
  have hle := tickInt_anti_diff (t := t) hd
  omega

/-- A longer signed timer that has not fired keeps every shorter
tick unfired on any timer at least as long: if `t` survives `diff`
then any `t' ≥ t` survives it too. -/
theorem tickInt_pos_mono_t {t t' : Int} {diff : Nat}
    (h : 0 < tickInt t diff) (ht : t ≤ t') : 0 < tickInt t' diff := by
  have hle := tickInt_mono_t ht (diff := diff)
  omega

/-- If a signed timer fires under a tick, every shorter timer
fires under the same tick. -/
theorem tickInt_nonpos_anti_t {t t' : Int} {diff : Nat}
    (h : tickInt t diff ≤ 0) (ht : t' ≤ t) : tickInt t' diff ≤ 0 := by
  have hle := tickInt_mono_t ht (diff := diff)
  omega

/-! ## Pushback extension clamp (`extendCapped`, CS-3 core) -/

/-- Uncapped branch: below the total the full delay applies. -/
theorem extendCapped_of_le {r dl total : Int} (h : r + dl ≤ total) :
    extendCapped r dl total = (r + dl, dl) := by
  unfold extendCapped
  rw [ite_eq_right (by omega)]

/-- Capped branch: the remainder pins at the total and the
effective delay shrinks to the headroom. -/
theorem extendCapped_of_gt {r dl total : Int} (h : total < r + dl) :
    extendCapped r dl total = (total, total - r) := by
  unfold extendCapped
  rw [ite_eq_left h]

/-- The extended remainder is exactly the minimum of the naive
extension and the total. -/
theorem extendCapped_fst_eq_min (r dl total : Int) :
    (extendCapped r dl total).1 = min (r + dl) total := by
  unfold extendCapped
  split <;> omega

/-- The reported delay is exactly what the remainder gained, in
both branches. -/
theorem extendCapped_snd_eq_fst_sub (r dl total : Int) :
    (extendCapped r dl total).2 = (extendCapped r dl total).1 - r := by
  unfold extendCapped
  split <;> simp_all

/-- The extended remainder decomposes as old remainder plus
effective delay. -/
theorem extendCapped_fst_eq_add_snd (r dl total : Int) :
    (extendCapped r dl total).1 = r + (extendCapped r dl total).2 := by
  unfold extendCapped
  split <;> simp_all

/-- The effective delay never exceeds the requested delay. -/
theorem extendCapped_snd_le_delay (r dl total : Int) :
    (extendCapped r dl total).2 ≤ dl := by
  unfold extendCapped
  split <;> omega

/-- With a non-negative delay and a remainder inside the total,
the effective delay is non-negative. -/
theorem extendCapped_snd_nonneg {r dl total : Int}
    (hdl : 0 ≤ dl) (hr : r ≤ total) :
    0 ≤ (extendCapped r dl total).2 := by
  unfold extendCapped
  split <;> omega

/-- A bigger requested delay never gives a smaller extension. -/
theorem extendCapped_mono_delay {r dl₁ dl₂ total : Int}
    (h : dl₁ ≤ dl₂) :
    (extendCapped r dl₁ total).1 ≤ (extendCapped r dl₂ total).1 := by
  rw [extendCapped_fst_eq_min, extendCapped_fst_eq_min]
  exact min_le_min (by omega) le_rfl

/-- A bigger total never gives a smaller extension. -/
theorem extendCapped_mono_total {r dl t₁ t₂ : Int} (h : t₁ ≤ t₂) :
    (extendCapped r dl t₁).1 ≤ (extendCapped r dl t₂).1 := by
  rw [extendCapped_fst_eq_min, extendCapped_fst_eq_min]
  exact min_le_min le_rfl h

/-- Boundary: a hit at full remaining changes nothing and reports
a zero delay. -/
theorem extendCapped_at_total {dl total : Int} (hdl : 0 ≤ dl) :
    extendCapped total dl total = (total, 0) := by
  by_cases h : dl = 0
  · subst h
    rw [extendCapped_of_le (by omega)]
    simp
  · rw [extendCapped_of_gt (by omega)]
    simp

/-- A zero delay inside the total is a no-op. -/
theorem extendCapped_zero_delay {r total : Int} (hr : r ≤ total) :
    extendCapped r 0 total = (r, 0) := by
  rw [extendCapped_of_le (by omega)]
  simp

/-! ## Channel shortening clamp (`shortenFloored`, CS-4 core) -/

/-- Floored branch: a delay past the remainder cuts to zero and
reports the whole remainder. -/
theorem shortenFloored_of_lt {r dl : Int} (h : r < dl) :
    shortenFloored r dl = (0, r) := by
  unfold shortenFloored
  rw [ite_eq_left h]

/-- Plain branch: a delay inside the remainder subtracts in full. -/
theorem shortenFloored_of_ge {r dl : Int} (h : dl ≤ r) :
    shortenFloored r dl = (r - dl, dl) := by
  unfold shortenFloored
  rw [ite_eq_right (by omega)]

/-- The shortened remainder is exactly the naive cut floored at
zero. -/
theorem shortenFloored_fst_eq_max (r dl : Int) :
    (shortenFloored r dl).1 = max (r - dl) 0 := by
  unfold shortenFloored
  split <;> omega

/-- What remains plus what was removed is the original remainder,
in both branches. -/
theorem shortenFloored_fst_add_snd (r dl : Int) :
    (shortenFloored r dl).1 + (shortenFloored r dl).2 = r := by
  unfold shortenFloored
  split <;> simp_all

/-- The effective removed amount never exceeds the requested
delay. -/
theorem shortenFloored_snd_le_delay (r dl : Int) :
    (shortenFloored r dl).2 ≤ dl := by
  unfold shortenFloored
  split <;> omega

/-- A bigger cut never leaves more remaining. -/
theorem shortenFloored_anti_delay {r dl₁ dl₂ : Int} (h : dl₁ ≤ dl₂) :
    (shortenFloored r dl₂).1 ≤ (shortenFloored r dl₁).1 := by
  rw [shortenFloored_fst_eq_max, shortenFloored_fst_eq_max]
  exact max_le_max (by omega) le_rfl

/-- A bigger remainder never leaves less after the same cut. -/
theorem shortenFloored_mono_remaining {r₁ r₂ dl : Int}
    (h : r₁ ≤ r₂) :
    (shortenFloored r₁ dl).1 ≤ (shortenFloored r₂ dl).1 := by
  rw [shortenFloored_fst_eq_max, shortenFloored_fst_eq_max]
  exact max_le_max (by omega) le_rfl

/-- Boundary: cutting exactly the remainder ends at zero and
reports the whole remainder (the expiry side). -/
theorem shortenFloored_self_delay (r : Int) :
    shortenFloored r r = (0, r) := by
  rw [shortenFloored_of_ge le_rfl]
  simp

/-- Boundary, one short: cutting one less than the remainder
leaves exactly one millisecond (the expiry-minus-one side). -/
theorem shortenFloored_pred_delay (r : Int) :
    shortenFloored r (r - 1) = (1, r - 1) := by
  rw [shortenFloored_of_ge (by omega)]
  congr 1
  ring

/-! ## Periodic anti-drift (`periodicRearm` / `periodicStep`, AU-1 core) -/

/-- Deep overshoot branch: overshooting by more than a full period
restarts at zero. -/
theorem periodicRearm_of_deep {t period : Int} (h : t < -period) :
    periodicRearm t period = 0 := by
  unfold periodicRearm
  rw [ite_eq_left h]

/-- Phase-keeping branch: any lighter overshoot adds exactly one
period back. -/
theorem periodicRearm_of_not_deep {t period : Int}
    (h : ¬ t < -period) : periodicRearm t period = t + period := by
  unfold periodicRearm
  rw [ite_eq_right h]

/-- Rearming an exactly-on-schedule fire returns a full period. -/
theorem periodicRearm_zero {period : Int} (hp : 0 < period) :
    periodicRearm 0 period = period := by
  rw [periodicRearm_of_not_deep (by omega)]
  ring

/-- In the phase-keeping branch the rearm of a fired timer lands
in `[0, period]` and is exactly one period ahead of the fired
value: the phase (the overshoot) is preserved, never rounded. -/
theorem periodicRearm_phase {t period : Int} (_hp : 0 < period)
    (ht0 : t ≤ 0) (htp : -period ≤ t) :
    periodicRearm t period = t + period ∧
      0 ≤ t + period ∧ t + period ≤ period := by
  rw [periodicRearm_of_not_deep (by omega)]
  exact ⟨rfl, by omega, by omega⟩

/-- Fired with a moderate overshoot, the step value is exactly
`timer + period - diff`: the next tick stays on the original
schedule grid however the map tick sliced the wait. -/
theorem periodicStep_fst_of_moderate {timer period : Int}
    {diff : Nat} (_hp : 0 < period)
    (hfire : timer ≤ (diff : Int))
    (hmod : (diff : Int) ≤ timer + period) :
    (periodicStep timer period diff).1 = timer + period - (diff : Int) := by
  have hf : tickInt timer diff ≤ 0 := by unfold tickInt; omega
  have hd : ¬ tickInt timer diff < -period := by unfold tickInt; omega
  unfold periodicStep
  rw [ite_eq_left hf, periodicRearm_of_not_deep hd]
  unfold tickInt
  ring

/-- Fired with a deep overshoot, the step restarts at zero and
still reports exactly one tick: the lost whole periods are dropped,
never queued. -/
theorem periodicStep_of_deep {timer period : Int} {diff : Nat}
    (_hp : 0 < period) (h : timer + period < (diff : Int)) :
    periodicStep timer period diff = (0, true) := by
  have hf : tickInt timer diff ≤ 0 := by unfold tickInt; omega
  have hd : tickInt timer diff < -period := by unfold tickInt; omega
  unfold periodicStep
  rw [ite_eq_left hf, periodicRearm_of_deep hd]

/-- Exact schedule: starting at a full period and ticking exactly
one period fires once and rearms to a full period. -/
theorem periodicStep_exact_schedule {period : Int} (hp : 0 < period) :
    periodicStep period period period.toNat = (period, true) := by
  have hf : tickInt period period.toNat ≤ 0 := by
    unfold tickInt; omega
  have hz : tickInt period period.toNat = 0 := by
    unfold tickInt; omega
  unfold periodicStep
  rw [ite_eq_left hf, hz, periodicRearm_zero hp]

/-- One millisecond short of the exact schedule: no tick, exactly
one millisecond remains. -/
theorem periodicStep_pred_schedule {period : Int} (hp : 0 < period) :
    periodicStep period period (period.toNat - 1) = (1, false) := by
  have hf : ¬ tickInt period (period.toNat - 1) ≤ 0 := by
    unfold tickInt; omega
  unfold periodicStep
  rw [ite_eq_right hf]
  unfold tickInt
  congr 1
  omega

/-- Ticking is monotone in the tick length: a tick that fired at
one length fires at every longer length. -/
theorem periodicStep_ticked_mono_diff {timer period : Int}
    {d₁ d₂ : Nat} (h : (periodicStep timer period d₁).2 = true)
    (hd : d₁ ≤ d₂) : (periodicStep timer period d₂).2 = true := by
  rw [periodicStep_ticked_iff] at h ⊢
  have hcast : ((d₁ : Int)) ≤ ((d₂ : Int)) := by exact_mod_cast hd
  omega

/-- Not ticking is monotone the other way: a length that did not
fire settles every shorter length. -/
theorem periodicStep_not_ticked_mono_diff {timer period : Int}
    {d₁ d₂ : Nat} (h : (periodicStep timer period d₂).2 = false)
    (hd : d₁ ≤ d₂) : (periodicStep timer period d₁).2 = false := by
  by_contra hcon
  have ht : (periodicStep timer period d₁).2 = true := by
    cases hb : (periodicStep timer period d₁).2 <;> simp_all
  have := periodicStep_ticked_mono_diff ht hd
  rw [h] at this
  exact Bool.false_ne_true this

/-- Anti-drift as a congruence: outside the deep-overshoot clamp,
one step preserves the timer's residue modulo the period, so the
tick grid never walks. -/
theorem periodicStep_mod_period {timer period : Int} {diff : Nat}
    (_hp : 0 < period) (hmod : (diff : Int) ≤ timer + period) :
    (periodicStep timer period diff).1 % period =
      (timer - (diff : Int)) % period := by
  by_cases hf : tickInt timer diff ≤ 0
  · have hd : ¬ tickInt timer diff < -period := by unfold tickInt; omega
    unfold periodicStep
    rw [ite_eq_left hf, periodicRearm_of_not_deep hd]
    unfold tickInt
    have h := Int.add_mul_emod_self_left (timer - (diff : Int)) period 1
    rwa [mul_one] at h
  · unfold periodicStep
    rw [ite_eq_right hf]
    unfold tickInt
    rfl

/-- Iterated exact schedule: the countdown obtained by stepping
the periodic timer `n` times (`periodicRun` below) from a full
period by exactly one period per step stays at a full period —
each step lands on schedule with zero accumulated drift. -/
def periodicRun (timer period : Int) (diff : Nat) : Nat → Int
  | 0 => timer
  | n + 1 => (periodicStep (periodicRun timer period diff n) period diff).1

/-- Each iteration of the exact schedule returns to a full period. -/
theorem periodicRun_exact_schedule {period : Int} (hp : 0 < period)
    (n : Nat) :
    periodicRun period period period.toNat n = period := by
  induction n with
  | zero => rfl
  | succ n ih =>
      change (periodicStep (periodicRun period period period.toNat n)
        period period.toNat).1 = period
      rw [ih, periodicStep_exact_schedule hp]

/-- And each iteration of the exact schedule ticks. -/
theorem periodicRun_exact_ticked {period : Int} (hp : 0 < period)
    (n : Nat) :
    (periodicStep (periodicRun period period period.toNat n)
      period period.toNat).2 = true := by
  rw [periodicRun_exact_schedule hp n, periodicStep_exact_schedule hp]

/-! ## Per-second drain clock (`perSecondStep`, CS-10 core) -/

/-- Not due: the clock is the plain decrement. -/
theorem perSecondStep_of_not_due {cost : Int} {diff : Nat}
    (h : (diff : Int) < cost) :
    perSecondStep cost diff = (tickInt cost diff, false) := by
  have hf : ¬ tickInt cost diff ≤ 0 := by unfold tickInt; omega
  unfold perSecondStep
  rw [ite_eq_right hf]

/-- Exact schedule: a full second lands due and resets to a full
second. -/
theorem perSecondStep_exact_schedule :
    perSecondStep channelCostPeriod 1000 =
      (channelCostPeriod, true) := by
  have hdue : (perSecondStep channelCostPeriod 1000).2 = true := by
    rw [perSecondStep_due_iff]
    simp [channelCostPeriod]
  have hval := perSecondStep_due_value channelCostPeriod 1000 (by
    simp [channelCostPeriod])
  exact Prod.ext hval hdue

/-- One millisecond short: not due, one millisecond left on the
clock. -/
theorem perSecondStep_pred_schedule :
    perSecondStep channelCostPeriod 999 = (1, false) := by
  rw [perSecondStep_of_not_due (by simp [channelCostPeriod])]
  unfold tickInt channelCostPeriod
  norm_num

/-- Overshoot is discarded, in contrast to the periodic rearm: a
due drain after an arbitrarily long tick resets to the same full
second as an exactly-on-schedule drain. -/
theorem perSecondStep_overshoot_discarded {cost : Int}
    {d₁ d₂ : Nat} (h₁ : cost ≤ (d₁ : Int)) (h₂ : cost ≤ (d₂ : Int)) :
    (perSecondStep cost d₁).1 = (perSecondStep cost d₂).1 := by
  rw [perSecondStep_due_value cost d₁ h₁, perSecondStep_due_value cost d₂ h₂]

/-- Falling due is monotone in the tick length. -/
theorem perSecondStep_due_mono_diff {cost : Int} {d₁ d₂ : Nat}
    (h : (perSecondStep cost d₁).2 = true) (hd : d₁ ≤ d₂) :
    (perSecondStep cost d₂).2 = true := by
  rw [perSecondStep_due_iff] at h ⊢
  have hcast : ((d₁ : Int)) ≤ ((d₂ : Int)) := by exact_mod_cast hd
  omega

/-! ## Gated holder duration (`gatedTickInt`, AU-2 core) -/

/-- Positive durations take the plain signed decrement as their
stored value. -/
theorem gatedTickInt_fst_of_pos {duration : Int} {diff : Nat}
    (h : 0 < duration) :
    (gatedTickInt duration diff).1 = tickInt duration diff := by
  unfold gatedTickInt
  rw [ite_eq_left h]

/-- Boundary: a duration ticked by exactly its length expires at
zero. -/
theorem gatedTickInt_boundary_at {d : Nat} (hd : 0 < d) :
    gatedTickInt (d : Int) d = (0, true) := by
  unfold gatedTickInt tickInt
  rw [ite_eq_left (by exact_mod_cast hd)]
  simp

/-- Boundary, one short: one millisecond less leaves one
millisecond and no expiry. -/
theorem gatedTickInt_boundary_pred {d : Nat} (hd : 0 < d) :
    gatedTickInt (d : Int) (d - 1) = (1, false) := by
  unfold gatedTickInt tickInt
  rw [ite_eq_left (by exact_mod_cast hd)]
  have h1 : ¬ (d : Int) - (((d - 1 : Nat)) : Int) ≤ 0 := by omega
  simp [h1]
  omega

/-- Permanent holders (`-1`) never count down and never expire,
at any tick length. -/
theorem gatedTickInt_permanent (diff : Nat) :
    gatedTickInt (-1) diff = (-1, false) :=
  gatedTickInt_of_nonpos (-1) diff (by norm_num)

/-- Expiry is monotone in the tick length. -/
theorem gatedTickInt_expired_mono_diff {duration : Int}
    {d₁ d₂ : Nat} (hpos : 0 < duration)
    (h : (gatedTickInt duration d₁).2 = true) (hd : d₁ ≤ d₂) :
    (gatedTickInt duration d₂).2 = true := by
  rw [gatedTickInt_expired_iff _ _ hpos] at h ⊢
  have hcast : ((d₁ : Int)) ≤ ((d₂ : Int)) := by exact_mod_cast hd
  omega

/-- Expiry is antitone in the duration: if a long duration expired
under a tick, every shorter positive duration expired too. -/
theorem gatedTickInt_expired_anti_duration {d₁ d₂ : Int}
    {diff : Nat} (hpos : 0 < d₁) (hle : d₁ ≤ d₂)
    (h : (gatedTickInt d₂ diff).2 = true) :
    (gatedTickInt d₁ diff).2 = true := by
  have hpos₂ : 0 < d₂ := by omega
  rw [gatedTickInt_expired_iff _ _ hpos₂] at h
  rw [gatedTickInt_expired_iff _ _ hpos]
  omega

/-- Stored values are monotone in the duration among positive
durations. (Across the gate at zero this fails by design — a
frozen non-positive duration keeps its value while a positive one
overshoots below it; that is the permanent semantics of AU-2, not
a drift bug.) -/
theorem gatedTickInt_fst_mono_of_pos {d₁ d₂ : Int} {diff : Nat}
    (h₁ : 0 < d₁) (h₂ : 0 < d₂) (hle : d₁ ≤ d₂) :
    (gatedTickInt d₁ diff).1 ≤ (gatedTickInt d₂ diff).1 := by
  rw [gatedTickInt_fst_of_pos h₁, gatedTickInt_fst_of_pos h₂]
  exact tickInt_mono_t hle

/-! ## Modulo realign (`realignTimer`, CS-9 core) -/

/-- A zero duration realigns to a full period (the
shortened-to-zero holder case: its next tick is a whole period
out, and the holder itself is swept first). -/
theorem realignTimer_zero_duration {period : Int} :
    realignTimer 0 period = period := by
  unfold realignTimer
  simp

/-- A duration inside one period realigns to itself. -/
theorem realignTimer_eq_of_le {duration period : Int}
    (hd : 0 < duration) (hle : duration ≤ period) :
    realignTimer duration period = duration := by
  unfold realignTimer
  have hgt : ¬ duration > period := by omega
  have hz : duration ≠ 0 := by omega
  simp [hgt, hz]

/-- An exact multiple of the period realigns to a full period,
never to zero. -/
theorem realignTimer_eq_period_of_mod_zero {duration period : Int}
    (hgt : period < duration) (hz : duration % period = 0) :
    realignTimer duration period = period := by
  unfold realignTimer
  simp [hgt, hz]

/-- Past one period with a nonzero residue, the realigned timer is
exactly that residue. -/
theorem realignTimer_eq_mod_of_gt {duration period : Int}
    (hgt : period < duration) (hz : duration % period ≠ 0) :
    realignTimer duration period = duration % period := by
  unfold realignTimer
  simp [hgt, hz]

/-- Realignment preserves the residue modulo the period: the
remaining ticks still divide the shortened duration on the same
grid. -/
theorem realignTimer_mod_period {duration period : Int}
    (hd : 0 ≤ duration) (_hp : 0 < period) :
    realignTimer duration period % period = duration % period := by
  by_cases hd0 : duration = 0
  · subst hd0
    rw [realignTimer_zero_duration]
    simp
  · by_cases hle : duration ≤ period
    · rw [realignTimer_eq_of_le (by omega) hle]
    · have hgt : period < duration := by omega
      by_cases hz : duration % period = 0
      · rw [realignTimer_eq_period_of_mod_zero hgt hz, hz]
        simp
      · rw [realignTimer_eq_mod_of_gt hgt hz, Int.emod_emod]

/-- A positive duration never gains time from realignment. -/
theorem realignTimer_le_duration {duration period : Int}
    (hd : 0 < duration) (hp : 0 < period) :
    realignTimer duration period ≤ duration := by
  by_cases hle : duration ≤ period
  · rw [realignTimer_eq_of_le hd hle]
  · have hgt : period < duration := by omega
    have hb := realignTimer_bounds duration period hd hp
    omega

/-! ## Spell-mod composition (`spellModApply` / `moddedValue`) -/

/-- Zero mods are the identity. -/
theorem spellModApply_zero_mods (base : Rat) :
    spellModApply base 0 0 = base := by
  unfold spellModApply
  simp

/-- The players-only gate: a non-player caster keeps the base
value. -/
theorem moddedValue_of_not_player (ignores : Bool) (mods : ModSums)
    (base : Rat) : moddedValue false ignores mods base = base := by
  simp [moddedValue]

/-- The ignore-caster-modifiers bit keeps the base value. -/
theorem moddedValue_of_ignores (mods : ModSums) (base : Rat) :
    moddedValue true true mods base = base := by
  simp [moddedValue]

/-- A player caster without the ignore bit takes the modded value. -/
theorem moddedValue_of_player (mods : ModSums) (base : Rat) :
    moddedValue true false mods base =
      spellModApply base mods.totalFlat mods.totalPct := by
  simp [moddedValue]

end AzerothSpec.Timer
