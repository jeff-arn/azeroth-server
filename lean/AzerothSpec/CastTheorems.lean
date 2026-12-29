import Mathlib.Tactic
import AzerothSpec.Cast
import AzerothSpec.TimerTheorems

/-!
Cast timer theorems (timers seam, slice W3-s3) — proven properties
of the model in `AzerothSpec.Cast` (reqs CS-1..CS-11,
`agent-docs/spec-mapping.md`).

Every theorem here is about the Lean model only. No result assumes
anything about Rust or C++ code: fidelity of the model is
established by the slice-W3-s4 golden traces, not by extra
assumptions in this file. The audit for every theorem below lives
in `AzerothSpec.TimerAxiomAudit` (`#print axioms`).

Named exceptions `EXC-TMR-9..17` stay named at their model
definitions and are never closed here. JEF-322 closed the W3-s2
parity candidate an earlier revision pinned here (an
unlimited-range channel on another unit used to freeze before
drain and decrement); `updateChannel_noDistLimit_ticks` and
`updateChannel_noDistLimit_ignores_distance` prove the fixed
shape instead. JEF-544 closed EXC-TMR-9/10/12/14 (the rank term
and post-mod scaling are now modeled; the `dbcCastTime`
theorems above carry the rank argument, golden traces pass `0`).
-/
namespace AzerothSpec.Cast

/-- Fixture: channel-tick inputs with a known spell, a friendly
30-yard base range, zero RANGE mods, and no per-second cost. -/
def chanInputs : ChannelInputs where
  spellKnown := true
  victimAliveAndPresent := true
  noDistLimit := false
  hostile := false
  baseRange := 30
  rangeModIsPlayer := true
  rangeModIgnores := false
  rangeMods := ⟨0, 0⟩
  distance := 0
  manaPerSecond := 0
  manaPerSecondPerLevel := 0
  casterLevel := 60
  powerType := 0
  currentPower := 1000

/-- Fixture: `chanInputs` with the unlimited-range bit set
and a 10-mana per-second cost (the JEF-322 nodist drain
shape). -/
def nodistDrainInputs : ChannelInputs :=
  { chanInputs with noDistLimit := true, manaPerSecond := 10 }

/-- Fixture: a channeling cast on no unit target with a full
second on both its remaining time and its cost clock. -/
def chanCast : ActiveCast where
  spellId := 1
  targetUnit := none
  remainingMs := 1000
  totalMs := 1000
  triggered := false
  channeled := true
  channeling := true
  delayCount := 0
  channelCostMs := 1000

/-- Fixture: `chanCast` retargeted onto another unit with 5000
ms left (the JEF-322 nodist pre-tick shape). -/
def nodistChanCast (t : Nat) : ActiveCast :=
  { chanCast with targetUnit := some t, remainingMs := 5000 }

/-- Fixture: `nodistChanCast` after a 1500 ms tick with a due
drain — decremented to 3500, cost clock back to a full
second. -/
def nodistCastDrained (t : Nat) : ActiveCast :=
  { nodistChanCast t with remainingMs := 3500, channelCostMs := Timer.channelCostPeriod }

/-! ## Recorded constants -/

/-- The spell-mod and interrupt-flag ids the cast timers read. -/
theorem cast_ids :
    spellmodCastingTime = 10 ∧ spellmodNotLoseCastingTime = 9 ∧
      spellmodRange = 5 ∧ interruptDamagePushback = 0x02 ∧
      interruptDamageCancels = 0x10 ∧ chanDamageCancels = 0x0000_0002 ∧
      chanDamageDuration = 0x0000_4000 ∧ chanNoDistLimit = 0x008 ∧
      failedFizzle = 29 ∧ failedInterrupted = 35 :=
  ⟨rfl, rfl, rfl, rfl, rfl, rfl, rfl, rfl, rfl, rfl⟩

/-- The health power sentinel stays `0xFFFF_FFFE`. -/
theorem powerHealth_eq : powerHealth = 4294967294 := rfl

/-! ## CS-1 cast-time init (`dbcCastTime`, `moddedCastTime`, `newCast`) -/

/-- Below the minimum, the DBC cast time is the minimum. -/
theorem dbcCastTime_of_le_min {ct per rank base mn : Int}
    (h : ct + per * (rank / 5 - base) ≤ mn) :
    dbcCastTime ct per rank base mn = mn.toNat := by
  unfold dbcCastTime
  rw [max_eq_right h]

/-- At or above the minimum, the DBC cast time is the computed
value. -/
theorem dbcCastTime_of_ge_min {ct per rank base mn : Int}
    (h : mn ≤ ct + per * (rank / 5 - base)) :
    dbcCastTime ct per rank base mn =
      (ct + per * (rank / 5 - base)).toNat := by
  unfold dbcCastTime
  rw [max_eq_left h]

/-- A longer raw cast time never gives a shorter DBC cast time. -/
theorem dbcCastTime_mono_castTime {a b per rank base mn : Int}
    (h : a ≤ b) :
    dbcCastTime a per rank base mn ≤
      dbcCastTime b per rank base mn := by
  unfold dbcCastTime
  exact Int.toNat_le_toNat (max_le_max (by omega) le_rfl)

/-- A non-positive modded cast time reads as instant. -/
theorem moddedCastTime_of_nonpos {m : Rat} (h : m ≤ 0) :
    moddedCastTime m = 0 := by
  unfold moddedCastTime
  rw [max_eq_right h]
  simp [Timer.truncToNat, Timer.ratFloor]

/-- A non-negative modded cast time truncates. -/
theorem moddedCastTime_of_nonneg {m : Rat} (h : 0 ≤ m) :
    moddedCastTime m = Timer.truncToNat m := by
  unfold moddedCastTime
  rw [max_eq_left h]

/-- CS-1 init: remaining and total both start at the cast time, in
the preparing phase, with a zero pushback count and a full-second
cost clock. -/
theorem newCast_fields (sid : Nat) (tgt : Option Nat) (ct : Nat)
    (tr ch : Bool) :
    (newCast sid tgt ct tr ch).remainingMs = (ct : Int) ∧
      (newCast sid tgt ct tr ch).totalMs = ct ∧
      (newCast sid tgt ct tr ch).channeling = false ∧
      (newCast sid tgt ct tr ch).delayCount = 0 ∧
      (newCast sid tgt ct tr ch).channelCostMs =
        Timer.channelCostPeriod :=
  ⟨rfl, rfl, rfl, rfl, rfl⟩

/-! ## CS-2 delay schedule (`nextDelay`) -/

/-- The first five hits take 1000, 800, 600, 400, 200 ms. -/
theorem nextDelay_pins :
    nextDelay 0 = (1000, 1) ∧ nextDelay 1 = (800, 2) ∧
      nextDelay 2 = (600, 3) ∧ nextDelay 3 = (400, 4) ∧
      nextDelay 4 = (200, 5) ∧ nextDelay 5 = (200, 5) := by
  decide

/-- Formula below the cap, counter advancing. -/
theorem nextDelay_of_lt_five {n : Nat} (h : n < 5) :
    nextDelay n = (1000 - (n : Int) * 200, n + 1) := by
  unfold nextDelay
  rw [ite_eq_left h]

/-- At and above the cap the delay floors at 200 ms and the
counter stops. -/
theorem nextDelay_of_ge_five {n : Nat} (h : 5 ≤ n) :
    nextDelay n = (200, n) := by
  unfold nextDelay
  rw [ite_eq_right (by omega)]

/-- Every scheduled delay lies in `[200, 1000]` — in particular it
is always positive, which the pushback and shortening monotonicity
theorems below lean on. -/
theorem nextDelay_delay_bounds (n : Nat) :
    200 ≤ (nextDelay n).1 ∧ (nextDelay n).1 ≤ 1000 := by
  by_cases h : n < 5
  · rw [nextDelay_of_lt_five h]
    have hn : (n : Int) ≤ 4 := by exact_mod_cast (by omega : n ≤ 4)
    have hn0 : (0 : Int) ≤ (n : Int) := by exact_mod_cast Nat.zero_le n
    constructor <;> omega
  · rw [nextDelay_of_ge_five (by omega)]
    omega

/-- The counter never runs backwards, and from a count of five or
less it never passes five. -/
theorem nextDelay_count_bounds {n : Nat} (h : n ≤ 5) :
    n ≤ (nextDelay n).2 ∧ (nextDelay n).2 ≤ 5 := by
  by_cases hn : n < 5
  · rw [nextDelay_of_lt_five hn]
    omega
  · have h5 : n = 5 := by omega
    subst h5
    decide

/-- The schedule steps down by exactly 200 ms per hit until the
floor. -/
theorem nextDelay_step_down {n : Nat} (h : n < 4) :
    (nextDelay (n + 1)).1 = (nextDelay n).1 - 200 := by
  rw [nextDelay_of_lt_five (by omega), nextDelay_of_lt_five (by omega)]
  push_cast
  ring

/-! ## CS-3 preparing pushback (`pushbackPreparing`) -/

/-- Pushback never extends past the phase total. -/
theorem pushbackPreparing_le_total (c : ActiveCast) :
    (pushbackPreparing c).1.remainingMs ≤ (c.totalMs : Int) := by
  unfold pushbackPreparing
  exact Timer.extendCapped_le_total _ _ _

/-- Inside the total, pushback never shortens the cast: the
scheduled delay is always positive. -/
theorem pushbackPreparing_ge_of_le {c : ActiveCast}
    (h : c.remainingMs ≤ (c.totalMs : Int)) :
    c.remainingMs ≤ (pushbackPreparing c).1.remainingMs := by
  unfold pushbackPreparing
  exact Timer.extendCapped_ge _ _ _
    (by have hb := nextDelay_delay_bounds c.delayCount; omega) h

/-- The reported delay is exactly the gain in remaining time. -/
theorem pushbackPreparing_delay_eq (c : ActiveCast) :
    (pushbackPreparing c).2 =
      (pushbackPreparing c).1.remainingMs - c.remainingMs := by
  unfold pushbackPreparing
  exact Timer.extendCapped_snd_eq_fst_sub _ _ _

/-- Inside the total the reported delay is non-negative and no
more than the scheduled delay. -/
theorem pushbackPreparing_delay_bounds {c : ActiveCast}
    (h : c.remainingMs ≤ (c.totalMs : Int)) :
    0 ≤ (pushbackPreparing c).2 ∧
      (pushbackPreparing c).2 ≤ (nextDelay c.delayCount).1 := by
  constructor
  · rw [pushbackPreparing_delay_eq]
    have hge := pushbackPreparing_ge_of_le h
    omega
  · unfold pushbackPreparing
    exact Timer.extendCapped_snd_le_delay _ _ _

/-- Pushback advances the shared delay counter by the schedule
step and writes nothing else on the record. -/
theorem pushbackPreparing_delayCount (c : ActiveCast) :
    (pushbackPreparing c).1.delayCount =
      (nextDelay c.delayCount).2 ∧
    (pushbackPreparing c).1.totalMs = c.totalMs ∧
      (pushbackPreparing c).1.channeling = c.channeling := by
  simp [pushbackPreparing]

/-- Boundary: a hit at full remaining reports zero and leaves the
cast exactly at its total. -/
theorem pushbackPreparing_at_full {c : ActiveCast}
    (h : c.remainingMs = (c.totalMs : Int)) :
    (pushbackPreparing c).1.remainingMs = c.remainingMs ∧
      (pushbackPreparing c).2 = 0 := by
  have hle : c.remainingMs ≤ (c.totalMs : Int) := by rw [h]
  have hge := pushbackPreparing_ge_of_le hle
  have htop := pushbackPreparing_le_total c
  have heq : (pushbackPreparing c).1.remainingMs = c.remainingMs := by
    omega
  refine ⟨heq, ?_⟩
  rw [pushbackPreparing_delay_eq, heq]
  simp

/-- First-hit pins: uncapped extension and clamped extension. -/
theorem pushbackPreparing_first_hit_pins :
    (pushbackPreparing
      { newCast 1 none 2000 false false with
          remainingMs := 500 }).1.remainingMs = 1500 ∧
    (pushbackPreparing
      { newCast 1 none 2000 false false with
          remainingMs := 500 }).2 = 1000 ∧
    (pushbackPreparing
      { newCast 1 none 2000 false false with
          remainingMs := 1500 }).1.remainingMs = 2000 ∧
    (pushbackPreparing
      { newCast 1 none 2000 false false with
          remainingMs := 1500 }).2 = 500 := by
  decide

/-! ## CS-4 channel shortening (`shortenChannelCast`) -/

/-- Shortening never goes below zero. -/
theorem shortenChannelCast_nonneg (c : ActiveCast) :
    0 ≤ (shortenChannelCast c).1.remainingMs := by
  unfold shortenChannelCast
  exact Timer.shortenFloored_nonneg _ _

/-- With a non-negative remainder, shortening never lengthens the
channel. -/
theorem shortenChannelCast_le_of_nonneg {c : ActiveCast}
    (h : 0 ≤ c.remainingMs) :
    (shortenChannelCast c).1.remainingMs ≤ c.remainingMs := by
  unfold shortenChannelCast
  exact Timer.shortenFloored_le _ _ h
    (by have hb := nextDelay_delay_bounds c.delayCount; omega)

/-- The effective cut is exactly what the remainder lost. -/
theorem shortenChannelCast_cut_eq (c : ActiveCast) :
    (shortenChannelCast c).1.remainingMs +
        (shortenChannelCast c).2 = c.remainingMs := by
  unfold shortenChannelCast
  exact Timer.shortenFloored_fst_add_snd _ _

/-- With a non-negative remainder the effective cut lies between
zero and the scheduled delay. -/
theorem shortenChannelCast_cut_bounds {c : ActiveCast}
    (h : 0 ≤ c.remainingMs) :
    0 ≤ (shortenChannelCast c).2 ∧
      (shortenChannelCast c).2 ≤ (nextDelay c.delayCount).1 := by
  constructor
  · have hsum := shortenChannelCast_cut_eq c
    have hle := shortenChannelCast_le_of_nonneg h
    omega
  · unfold shortenChannelCast
    exact Timer.shortenFloored_snd_le_delay _ _

/-- A remainder at or below the scheduled delay is cut to exactly
zero: the expiry side of the channel boundary. -/
theorem shortenChannelCast_to_zero {c : ActiveCast}
    (h : c.remainingMs ≤ (nextDelay c.delayCount).1) :
    (shortenChannelCast c).1.remainingMs = 0 := by
  have hfst : (shortenChannelCast c).1.remainingMs =
      (Timer.shortenFloored c.remainingMs
        (nextDelay c.delayCount).1).1 := rfl
  rw [hfst, Timer.shortenFloored_fst_eq_max]
  omega

/-- Shortening advances the same shared counter as pushback. -/
theorem shortenChannelCast_delayCount (c : ActiveCast) :
    (shortenChannelCast c).1.delayCount =
      (nextDelay c.delayCount).2 := by
  simp [shortenChannelCast]

/-- First-hit pins: plain cut and floored cut. -/
theorem shortenChannelCast_first_hit_pins :
    (shortenChannelCast
      { newCast 1 none 2000 false true with
          remainingMs := 1500, channeling := true }).1.remainingMs =
        500 ∧
    (shortenChannelCast
      { newCast 1 none 2000 false true with
          remainingMs := 1500, channeling := true }).2 = 1000 ∧
    (shortenChannelCast
      { newCast 1 none 2000 false true with
          remainingMs := 500, channeling := true }).1.remainingMs =
        0 ∧
    (shortenChannelCast
      { newCast 1 none 2000 false true with
          remainingMs := 500, channeling := true }).2 = 500 := by
  decide

/-! ## CS-9 routing (`shortenTargets`) -/

/-- No unit target: only the caster's holders shorten. -/
theorem shortenTargets_of_none {caster : Nat} {c : ActiveCast}
    (h : c.targetUnit = none) :
    shortenTargets caster c = [caster] := by
  unfold shortenTargets
  rw [h]

/-- Self-target: still only the caster, once. -/
theorem shortenTargets_of_self {caster : Nat} {c : ActiveCast}
    (h : c.targetUnit = some caster) :
    shortenTargets caster c = [caster] := by
  unfold shortenTargets
  rw [h]
  simp

/-- Another unit target: target first, then caster — the modeled
order (EXC-TMR-15 stays named at the model). -/
theorem shortenTargets_of_other {caster t : Nat} {c : ActiveCast}
    (h : c.targetUnit = some t) (ht : t ≠ caster) :
    shortenTargets caster c = [t, caster] := by
  unfold shortenTargets
  rw [h]
  simp [ht]

/-- The caster is always among the shortened units, and there are
never more than two. -/
theorem shortenTargets_caster_mem (caster : Nat) (c : ActiveCast) :
    caster ∈ shortenTargets caster c ∧
      (shortenTargets caster c).length ≤ 2 := by
  cases ht : c.targetUnit with
  | none => simp [shortenTargets_of_none ht]
  | some t =>
      by_cases htc : t = caster
      · subst htc
        simp [shortenTargets_of_self ht]
      · simp [shortenTargets_of_other ht htc]

/-! ## CS-5 resist roll (`pushbackResistChance`, `pushbackResisted`) -/

/-- With identity mods the resist chance is exactly the summed
RESIST_PUSHBACK amount. -/
theorem pushbackResistChance_identity (total : Int) :
    pushbackResistChance 100 total = total := by
  unfold pushbackResistChance
  ring

/-- Resisted exactly when the chance strictly beats the draw. -/
theorem pushbackResisted_iff {chance roll : Int} :
    pushbackResisted chance roll = true ↔ roll < chance := by
  simp [pushbackResisted]

/-- Boundary: a draw equal to the chance does not resist; one less
does. The strictness is the whole rule. -/
theorem pushbackResisted_boundary (chance : Int) :
    pushbackResisted chance chance = false ∧
      pushbackResisted chance (chance - 1) = true := by
  simp [pushbackResisted]

/-- At chance at or below zero no in-range draw resists. -/
theorem pushbackResisted_of_chance_le_zero {chance roll : Int}
    (hc : chance ≤ 0) (hr : 0 ≤ roll) :
    pushbackResisted chance roll = false := by
  simp [pushbackResisted]
  omega

/-- At chance at least 100 every `irand(0, 99)` draw resists. -/
theorem pushbackResisted_of_chance_ge_100 {chance roll : Int}
    (hc : 100 ≤ chance) (hr : roll ≤ 99) :
    pushbackResisted chance roll = true := by
  simp [pushbackResisted]
  omega

/-- Resisting is monotone in the chance and antitone in the draw. -/
theorem pushbackResisted_mono {c₁ c₂ r₁ r₂ : Int}
    (h : pushbackResisted c₁ r₁ = true) (hc : c₁ ≤ c₂)
    (hr : r₂ ≤ r₁) : pushbackResisted c₂ r₂ = true := by
  simp [pushbackResisted] at h ⊢
  omega

/-! ## CS-3 + CS-4 + CS-5 dispatch (`delayAtDamage`) -/

/-- Channel shortening never touches a cast for self-damage. -/
theorem delayAtDamage_channel_self {caster : Nat} {c : ActiveCast}
    {inp : DamageInputs} (hch : c.channeling = true)
    (hflag : inp.chanDuration = true) (hself : inp.selfDamage = true) :
    delayAtDamage caster c inp =
      { cast := some c, outcome := DamageOutcome.ignored,
        delayMs := 0, targets := [] } := by
  simp [delayAtDamage, hch, hflag, hself]

/-- Channel shortening never touches a creature owner's cast. -/
theorem delayAtDamage_channel_creature {caster : Nat}
    {c : ActiveCast} {inp : DamageInputs}
    (hch : c.channeling = true) (hflag : inp.chanDuration = true)
    (hpl : inp.victimIsPlayer = false) :
    (delayAtDamage caster c inp).outcome = DamageOutcome.ignored ∧
      (delayAtDamage caster c inp).cast = some c := by
  simp [delayAtDamage, hch, hflag, hpl]

/-- A resisted hit leaves a channel exactly as it was. -/
theorem delayAtDamage_channel_resisted {caster : Nat}
    {c : ActiveCast} {inp : DamageInputs}
    (hch : c.channeling = true) (hflag : inp.chanDuration = true)
    (hres : inp.resisted = true) :
    (delayAtDamage caster c inp).outcome = DamageOutcome.ignored ∧
      (delayAtDamage caster c inp).cast = some c := by
  simp [delayAtDamage, hch, hflag, hres]

/-- Without the duration flag, the channel cancels flag ends the
channel outright — no player or self test on that arm. -/
theorem delayAtDamage_channel_cancelled {caster : Nat}
    {c : ActiveCast} {inp : DamageInputs}
    (hch : c.channeling = true) (hflag : inp.chanDuration = false)
    (hcan : inp.chanCancels = true) :
    delayAtDamage caster c inp =
      { cast := none, outcome := DamageOutcome.channelCancelled,
        delayMs := 0, targets := [] } := by
  simp [delayAtDamage, hch, hflag, hcan]

/-- A channel hit with neither flag is ignored. -/
theorem delayAtDamage_channel_no_flags {caster : Nat}
    {c : ActiveCast} {inp : DamageInputs}
    (hch : c.channeling = true) (hflag : inp.chanDuration = false)
    (hcan : inp.chanCancels = false) :
    (delayAtDamage caster c inp).outcome = DamageOutcome.ignored ∧
      (delayAtDamage caster c inp).cast = some c := by
  simp [delayAtDamage, hch, hflag, hcan]

/-- Creature owners are never pushed while preparing. -/
theorem delayAtDamage_preparing_creature {caster : Nat}
    {c : ActiveCast} {inp : DamageInputs}
    (hch : c.channeling = false) (hpl : inp.victimIsPlayer = false) :
    (delayAtDamage caster c inp).outcome = DamageOutcome.ignored ∧
      (delayAtDamage caster c inp).cast = some c := by
  simp [delayAtDamage, hch, hpl]

/-- Order pin: while preparing, the cancels flag is read before
the pushback flag, so a hit carrying both interrupts instead of
pushing. -/
theorem delayAtDamage_preparing_cancels_precedence {caster : Nat}
    {c : ActiveCast} {inp : DamageInputs}
    (hch : c.channeling = false) (hpl : inp.victimIsPlayer = true)
    (hcan : inp.damageCancels = true)
    (_hpb : inp.damagePushback = true) :
    delayAtDamage caster c inp =
      { cast := none, outcome := DamageOutcome.castCancelled,
        delayMs := 0, targets := [] } := by
  simp [delayAtDamage, hch, hpl, hcan]

/-- Without the pushback flag a preparing hit is ignored. -/
theorem delayAtDamage_preparing_no_flag {caster : Nat}
    {c : ActiveCast} {inp : DamageInputs}
    (hch : c.channeling = false) (hpl : inp.victimIsPlayer = true)
    (hcan : inp.damageCancels = false)
    (hpb : inp.damagePushback = false) :
    (delayAtDamage caster c inp).outcome = DamageOutcome.ignored ∧
      (delayAtDamage caster c inp).cast = some c := by
  simp [delayAtDamage, hch, hpl, hcan, hpb]

/-- A resisted preparing hit is ignored. -/
theorem delayAtDamage_preparing_resisted {caster : Nat}
    {c : ActiveCast} {inp : DamageInputs}
    (hch : c.channeling = false) (hpl : inp.victimIsPlayer = true)
    (hcan : inp.damageCancels = false)
    (hpb : inp.damagePushback = true) (hres : inp.resisted = true) :
    (delayAtDamage caster c inp).outcome = DamageOutcome.ignored ∧
      (delayAtDamage caster c inp).cast = some c := by
  simp [delayAtDamage, hch, hpl, hcan, hpb, hres]

/-- The pushed arm is exactly `pushbackPreparing`, with its
effective delay and no holder targets. -/
theorem delayAtDamage_preparing_pushed {caster : Nat}
    {c : ActiveCast} {inp : DamageInputs}
    (hch : c.channeling = false) (hpl : inp.victimIsPlayer = true)
    (hcan : inp.damageCancels = false)
    (hpb : inp.damagePushback = true) (hres : inp.resisted = false) :
    delayAtDamage caster c inp =
      { cast := some (pushbackPreparing c).1,
        outcome := DamageOutcome.pushed,
        delayMs := (pushbackPreparing c).2, targets := [] } := by
  simp [delayAtDamage, hch, hpl, hcan, hpb, hres]

/-- The shortened arm: the cast survives with the cut applied, and
the holder targets ride along for the CS-9 shortening. -/
theorem delayAtDamage_channel_shortened {caster : Nat}
    {c : ActiveCast} {inp : DamageInputs}
    (hch : c.channeling = true) (hflag : inp.chanDuration = true)
    (hself : inp.selfDamage = false)
    (hpl : inp.victimIsPlayer = true) (hres : inp.resisted = false)
    (hpos : 0 < (shortenChannelCast c).1.remainingMs) :
    delayAtDamage caster c inp =
      { cast := some (shortenChannelCast c).1,
        outcome := DamageOutcome.shortened,
        delayMs := (shortenChannelCast c).2,
        targets := shortenTargets caster c } := by
  have hnot : ¬ (shortenChannelCast c).1.remainingMs ≤ 0 := by omega
  simp [delayAtDamage, hch, hflag, hself, hpl, hres, hnot]

/-- Order pin: a cut that ends the channel still reports the
holder targets and the effective cut — holders shorten before the
channel ends. -/
theorem delayAtDamage_channel_shortenedEnded {caster : Nat}
    {c : ActiveCast} {inp : DamageInputs}
    (hch : c.channeling = true) (hflag : inp.chanDuration = true)
    (hself : inp.selfDamage = false)
    (hpl : inp.victimIsPlayer = true) (hres : inp.resisted = false)
    (hend : (shortenChannelCast c).1.remainingMs ≤ 0) :
    delayAtDamage caster c inp =
      { cast := none, outcome := DamageOutcome.shortenedEnded,
        delayMs := (shortenChannelCast c).2,
        targets := shortenTargets caster c } := by
  simp [delayAtDamage, hch, hflag, hself, hpl, hres, hend]

/-! ## CS-6 preparing tick (`tickPreparing`) -/

/-- Still casting: a tick falling short decrements and stays
slotted. -/
theorem tickPreparing_of_gt {c : ActiveCast} {d : Nat}
    (h : (d : Int) < c.remainingMs) :
    tickPreparing c d = PrepTick.casting
      { c with remainingMs := Timer.tickInt c.remainingMs d } := by
  unfold tickPreparing
  have hf : ¬ ({ c with
      remainingMs := Timer.tickInt c.remainingMs d } :
        ActiveCast).remainingMs ≤ 0 := by
    simp [Timer.tickInt]
    omega
  rw [ite_eq_right hf]

/-- Executing: a tick reaching the remainder leaves the slot,
overshoot included. -/
theorem tickPreparing_of_le {c : ActiveCast} {d : Nat}
    (h : c.remainingMs ≤ (d : Int)) :
    tickPreparing c d = PrepTick.execute
      { c with remainingMs := Timer.tickInt c.remainingMs d } := by
  unfold tickPreparing
  have hf : ({ c with
      remainingMs := Timer.tickInt c.remainingMs d } :
        ActiveCast).remainingMs ≤ 0 := by
    simp [Timer.tickInt]
    omega
  rw [ite_eq_left hf]

/-- Characterization: execution happens exactly on the reaching
side of the boundary, with the decremented record. -/
theorem tickPreparing_execute_iff {c : ActiveCast} {d : Nat}
    {c₁ : ActiveCast} :
    tickPreparing c d = PrepTick.execute c₁ ↔
      c.remainingMs ≤ (d : Int) ∧
        c₁ = { c with
          remainingMs := Timer.tickInt c.remainingMs d } := by
  constructor
  · intro h
    by_cases hle : c.remainingMs ≤ (d : Int)
    · rw [tickPreparing_of_le hle] at h
      injection h with h
      exact ⟨hle, h.symm⟩
    · have hgt : (d : Int) < c.remainingMs := by omega
      rw [tickPreparing_of_gt hgt] at h
      exact absurd h (by simp)
  · rintro ⟨hle, rfl⟩
    exact tickPreparing_of_le hle

/-- Exact schedule: a cast ticked by exactly its remaining time
executes with exactly zero left. -/
theorem tickPreparing_boundary_at {c : ActiveCast} {d : Nat}
    (h : c.remainingMs = (d : Int)) :
    ∃ c₁, tickPreparing c d = PrepTick.execute c₁ ∧
      c₁.remainingMs = 0 := by
  refine ⟨_, tickPreparing_of_le (by omega), ?_⟩
  simp [Timer.tickInt, h]

/-- One millisecond short: still casting with exactly one
millisecond left. -/
theorem tickPreparing_boundary_pred {c : ActiveCast} {d : Nat}
    (h : c.remainingMs = (d : Int) + 1) :
    ∃ c₁, tickPreparing c d = PrepTick.casting c₁ ∧
      c₁.remainingMs = 1 := by
  refine ⟨_, tickPreparing_of_gt (by omega), ?_⟩
  simp [Timer.tickInt, h]

/-- Zero tick on a live cast is a no-op. -/
theorem tickPreparing_zero_diff_of_pos {c : ActiveCast}
    (h : 0 < c.remainingMs) :
    tickPreparing c 0 = PrepTick.casting c := by
  rw [tickPreparing_of_gt (by simpa using h)]
  simp [Timer.tickInt]

/-- Zero tick on an elapsed cast executes it unchanged (the
instant slotted cast path). -/
theorem tickPreparing_zero_diff_of_nonpos {c : ActiveCast}
    (h : c.remainingMs ≤ 0) :
    tickPreparing c 0 = PrepTick.execute c := by
  rw [tickPreparing_of_le (by simpa using h)]
  simp [Timer.tickInt]

/-- Execution is monotone in the tick length: a cast that executed
under a short tick executes under every longer tick. -/
theorem tickPreparing_execute_mono_diff {c : ActiveCast}
    {d₁ d₂ : Nat} {c₁ : ActiveCast}
    (h : tickPreparing c d₁ = PrepTick.execute c₁) (hd : d₁ ≤ d₂) :
    ∃ c₂, tickPreparing c d₂ = PrepTick.execute c₂ := by
  have hle := (tickPreparing_execute_iff.mp h).1
  have hcast : ((d₁ : Int)) ≤ ((d₂ : Int)) := by exact_mod_cast hd
  exact ⟨_, tickPreparing_of_le (by omega)⟩

/-- And remaining after any preparing tick never exceeds the
pre-tick remainder (the surviving and executing records agree on
the arithmetic). -/
theorem tickPreparing_remaining_le {c : ActiveCast} {d : Nat}
    {c₁ : ActiveCast}
    (h : tickPreparing c d = PrepTick.casting c₁ ∨
      tickPreparing c d = PrepTick.execute c₁) :
    c₁.remainingMs = Timer.tickInt c.remainingMs d ∧
      c₁.remainingMs ≤ c.remainingMs := by
  rcases h with h | h
  · by_cases hle : c.remainingMs ≤ (d : Int)
    · rw [tickPreparing_of_le hle] at h
      exact absurd h (by simp)
    · rw [tickPreparing_of_gt (by omega)] at h
      injection h with h₁
      subst h₁
      exact ⟨rfl, Timer.tickInt_le_self _ _⟩
  · have heq := (tickPreparing_execute_iff.mp h).2
    subst heq
    exact ⟨rfl, Timer.tickInt_le_self _ _⟩

/-! ## CS-7 triggered placement and ticking -/

/-- Triggered non-channeled instant: executes inside the start
call. -/
theorem placement_triggered_zero {c : ActiveCast}
    (ht : c.triggered = true) (hc : c.channeled = false)
    (hz : c.totalMs = 0) : placement c = Placement.executeNow := by
  simp [placement, ht, hc, hz]

/-- Triggered non-channeled timed: pending, never slotted. -/
theorem placement_triggered_pos {c : ActiveCast}
    (ht : c.triggered = true) (hc : c.channeled = false)
    (hz : c.totalMs ≠ 0) : placement c = Placement.pending := by
  simp [placement, ht, hc, hz]

/-- Triggered channeled casts still take the slot. -/
theorem placement_triggered_channeled {c : ActiveCast}
    (ht : c.triggered = true) (hc : c.channeled = true) :
    placement c = Placement.slotted := by
  simp [placement, ht, hc]

/-- Untriggered casts take the slot whatever their timer. -/
theorem placement_of_not_triggered {c : ActiveCast}
    (ht : c.triggered = false) : placement c = Placement.slotted := by
  simp [placement, ht]

/-- Pending ticking is preparing ticking, definitionally. -/
theorem tickTriggered_eq (c : ActiveCast) (d : Nat) :
    tickTriggered c d = tickPreparing c d := rfl

/-- The empty pending list stays empty and executes nothing. -/
theorem updatePendingTriggered_nil (d : Nat) :
    updatePendingTriggered [] d = ([], []) := rfl

/-- An absent-owner pending cast is silently dropped. -/
theorem updatePendingTriggered_absent (g : Nat) (c : ActiveCast)
    (d : Nat) :
    updatePendingTriggered [(g, c, false)] d = ([], []) := by
  simp [updatePendingTriggered]

/-- A due pending cast moves to the due list with its decremented
record. -/
theorem updatePendingTriggered_due {g : Nat} {c : ActiveCast}
    {d : Nat} (h : c.remainingMs ≤ (d : Int)) :
    updatePendingTriggered [(g, c, true)] d =
      ([], [(g, { c with
        remainingMs := Timer.tickInt c.remainingMs d })]) := by
  simp [updatePendingTriggered, tickTriggered_eq,
    tickPreparing_of_le h]

/-- A not-yet-due pending cast survives in place with its
decremented record. -/
theorem updatePendingTriggered_casting {g : Nat} {c : ActiveCast}
    {d : Nat} (h : (d : Int) < c.remainingMs) :
    updatePendingTriggered [(g, c, true)] d =
      ([(g, { c with
          remainingMs := Timer.tickInt c.remainingMs d }, true)],
        []) := by
  simp [updatePendingTriggered, tickTriggered_eq,
    tickPreparing_of_gt h]

/-- The delayed-hit countdown is the plain signed tick, due
exactly at the boundary. -/
theorem delayedHitStep_eq (r : Int) (d : Nat) :
    delayedHitStep r d = (Timer.tickInt r d, decide (r ≤ (d : Int))) := by
  unfold delayedHitStep
  simp [Timer.tickInt_nonpos_iff]

/-- Delayed-hit boundaries: exact tick is due at zero, one short
is not due at one. -/
theorem delayedHitStep_boundaries {n : Nat} (hn : 0 < n) :
    delayedHitStep (n : Int) n = (0, true) ∧
      delayedHitStep (n : Int) (n - 1) = (1, false) := by
  constructor
  · rw [delayedHitStep_eq, Timer.tickInt_self_of_nat]
    simp
  · rw [delayedHitStep_eq]
    have h1 : Timer.tickInt (n : Int) (n - 1) = 1 :=
      Timer.tickInt_pred_of_nat hn
    rw [h1]
    have h2 : ¬ (n : Int) ≤ (((n - 1 : Nat)) : Int) := by omega
    simp [h2]

/-! ## CS-8 channel entry (`startChannel`) -/

/-- A non-positive duration never starts a channel. -/
theorem startChannel_of_nonpos {c : ActiveCast} {dur : Int}
    (alive : Bool) (h : dur ≤ 0) :
    startChannel c alive dur = none := by
  unfold startChannel
  simp [h]

/-- A dead caster never starts a channel. -/
theorem startChannel_of_dead (c : ActiveCast) (dur : Int) :
    startChannel c false dur = none := by
  simp [startChannel]

/-- Channel entry: remaining and total become the duration, the
cost clock resets, the phase flips, and the pushback counter
carries over from the preparing phase. -/
theorem startChannel_of_pos {c : ActiveCast} {dur : Int}
    (h : 0 < dur) :
    startChannel c true dur = some { c with
      channeling := true
      remainingMs := dur
      totalMs := dur.toNat
      channelCostMs := Timer.channelCostPeriod } ∧
    ∀ c₁, startChannel c true dur = some c₁ →
      c₁.delayCount = c.delayCount ∧
        ((c₁.totalMs : Int)) = dur := by
  have heq : startChannel c true dur = some { c with
      channeling := true
      remainingMs := dur
      totalMs := dur.toNat
      channelCostMs := Timer.channelCostPeriod } := by
    unfold startChannel
    simp [h]
  refine ⟨heq, ?_⟩
  intro c₁ hc₁
  rw [heq] at hc₁
  injection hc₁ with hc₁
  subst hc₁
  exact ⟨rfl, Int.toNat_of_nonneg (le_of_lt h)⟩

/-! ## CS-11 channel range (`channelToleranceRange`, `moddedChannelRange`) -/

/-- Hostile tolerance multiplies the base range by `1.33`. -/
theorem channelToleranceRange_hostile (base : Rat) :
    channelToleranceRange base true = base * (133 / 100 : Rat) := by
  simp [channelToleranceRange]

/-- Friendly tolerance adds `1.25`. -/
theorem channelToleranceRange_friendly (base : Rat) :
    channelToleranceRange base false = base + (5 / 4 : Rat) := by
  simp [channelToleranceRange]

/-- Both tolerances are monotone in the base range. -/
theorem channelToleranceRange_mono (hostile : Bool)
    {a b : Rat} (h : a ≤ b) :
    channelToleranceRange a hostile ≤
      channelToleranceRange b hostile := by
  cases hostile
  · rw [channelToleranceRange_friendly, channelToleranceRange_friendly]
    linarith
  · rw [channelToleranceRange_hostile, channelToleranceRange_hostile]
    have hpos : (0 : Rat) ≤ 133 / 100 := by norm_num
    exact mul_le_mul_of_nonneg_right h hpos

/-- A positive base range keeps a positive tolerated range on
either arm. -/
theorem channelToleranceRange_pos (hostile : Bool) {base : Rat}
    (h : 0 < base) : 0 < channelToleranceRange base hostile := by
  cases hostile
  · rw [channelToleranceRange_friendly]
    linarith
  · rw [channelToleranceRange_hostile]
    positivity

/-- A non-player caster's tolerated range is unmodded (the
players-only RANGE gate). -/
theorem moddedChannelRange_of_not_player (ignores : Bool)
    (mods : Timer.ModSums) (base : Rat) (hostile : Bool) :
    moddedChannelRange false ignores mods base hostile =
      channelToleranceRange base hostile := by
  simp [moddedChannelRange, Timer.moddedValue_of_not_player]

/-- Zero RANGE mods leave the tolerated range alone (the fixture
range used by the channel-tick pins below). -/
theorem moddedChannelRange_chanInputs :
    moddedChannelRange chanInputs.rangeModIsPlayer
      chanInputs.rangeModIgnores chanInputs.rangeMods
      chanInputs.baseRange chanInputs.hostile = 125 / 4 := by
  simp [moddedChannelRange, chanInputs, channelToleranceRange,
    Timer.moddedValue, Timer.spellModApply]
  norm_num

/-! ## CS-10 drain amount and payment (`drainAmount`, `canPayDrain`) -/

/-- At level zero the drain is the flat per-second amount. -/
theorem drainAmount_level_zero (mps per : Int) :
    drainAmount mps per 0 = mps := by
  simp [drainAmount]

/-- The drain grows with caster level at exactly the per-level
rate per level. -/
theorem drainAmount_succ (mps per : Int) (lvl : Nat) :
    drainAmount mps per (lvl + 1) = drainAmount mps per lvl + per := by
  unfold drainAmount
  push_cast
  ring

/-- With a non-negative per-level rate the drain is monotone in
caster level. -/
theorem drainAmount_mono_level {mps per : Int} {a b : Nat}
    (hper : 0 ≤ per) (h : a ≤ b) :
    drainAmount mps per a ≤ drainAmount mps per b := by
  unfold drainAmount
  have hcast : ((a : Int)) ≤ ((b : Int)) := by exact_mod_cast h
  have := Int.mul_le_mul_of_nonneg_left hcast hper
  omega

/-- Health boundary, exact balance: a health-cost channel never
pays its last point. -/
theorem canPayDrain_health_exact (cur : Nat) :
    canPayDrain powerHealth cur (cur : Int) = false := by
  simp [canPayDrain]

/-- Health boundary, one more point: strictly more than the amount
pays. -/
theorem canPayDrain_health_succ (cur amt : Nat) (h : amt < cur) :
    canPayDrain powerHealth cur (amt : Int) = true := by
  simp [canPayDrain]
  omega

/-- Non-health boundary, exact balance: pays in full and
survives. -/
theorem canPayDrain_nonhealth_exact {pw cur : Nat}
    (h : pw ≠ powerHealth) :
    canPayDrain pw cur (cur : Int) = true := by
  simp [canPayDrain, h]

/-- Non-health boundary, one short: cannot pay. -/
theorem canPayDrain_nonhealth_short {pw cur : Nat}
    (h : pw ≠ powerHealth) :
    canPayDrain pw cur ((cur : Int) + 1) = false := by
  simp [canPayDrain, h]

/-- A non-positive amount is always payable on a non-health pool
(it also never drains: see the channel tick). -/
theorem canPayDrain_nonhealth_of_nonpos {pw cur : Nat}
    {amt : Int} (h : pw ≠ powerHealth) (ha : amt ≤ 0) :
    canPayDrain pw cur amt = true := by
  simp [canPayDrain, h]
  have hcur : (0 : Int) ≤ (cur : Int) := by exact_mod_cast Nat.zero_le cur
  omega

/-! ## CS-10 + CS-11 channel tick (`updateChannel`) -/

/-- A missing spell ends the channel interrupted before anything
else. -/
theorem updateChannel_unknown_spell (caster : Nat) (c : ActiveCast)
    (d : Nat) :
    updateChannel caster c d { chanInputs with spellKnown := false } =
      channelEnded chanInputs.currentPower
        ChannelEnd.interrupted := by
  simp [updateChannel, chanInputs]

/-- A dead or unpositioned unit target ends the channel
interrupted. -/
theorem updateChannel_dead_target {caster t : Nat}
    {c : ActiveCast} (hc : c.targetUnit = some t) (ht : t ≠ caster)
    (d : Nat) :
    (updateChannel caster c d
      { chanInputs with victimAliveAndPresent := false }).ending =
        some ChannelEnd.interrupted := by
  simp [updateChannel, chanInputs, channelEnded, hc, ht]

/-- JEF-322 (fixed shape): the unlimited-range bit skips
only the distance test — a due drain still pays and the
remaining time still decrements on another unit's channel. -/
theorem updateChannel_noDistLimit_ticks (caster t : Nat)
    (ht : t ≠ caster) :
    (updateChannel caster (nodistChanCast t)
      1500 nodistDrainInputs).frozen = false ∧
    (updateChannel caster (nodistChanCast t)
      1500 nodistDrainInputs).drained = true ∧
    (updateChannel caster (nodistChanCast t)
      1500 nodistDrainInputs).power = 990 ∧
    (updateChannel caster (nodistChanCast t)
      1500 nodistDrainInputs).cast = some (nodistCastDrained t) ∧
    (updateChannel caster (nodistChanCast t)
      1500 nodistDrainInputs).ending = none := by
  simp [updateChannel, nodistDrainInputs, nodistChanCast,
    nodistCastDrained, chanInputs, chanCast, ht,
    Timer.perSecondStep, Timer.tickInt, drainAmount, canPayDrain,
    Timer.channelCostPeriod]

/-- JEF-322 (fixed shape): under the unlimited-range bit the
tick ignores distance entirely — a target a thousand yards out
steps exactly like one beside the caster. -/
theorem updateChannel_noDistLimit_ignores_distance (caster t : Nat)
    (ht : t ≠ caster) :
    updateChannel caster (nodistChanCast t)
      100 { chanInputs with noDistLimit := true, distance := 1000 } =
    updateChannel caster (nodistChanCast t)
      100 { chanInputs with noDistLimit := true, distance := 0 } := by
  simp [updateChannel, nodistChanCast, chanInputs, chanCast, ht,
    Timer.perSecondStep, Timer.tickInt, drainAmount]

/-- Past the tolerated range the channel ends interrupted. -/
theorem updateChannel_out_of_range {caster t : Nat}
    {c : ActiveCast} (hc : c.targetUnit = some t) (ht : t ≠ caster)
    (d : Nat) :
    (updateChannel caster c d
      { chanInputs with distance := 1000 }).ending =
        some ChannelEnd.interrupted := by
  simp [updateChannel, chanInputs, channelEnded, hc, ht,
    moddedChannelRange, channelToleranceRange, Timer.moddedValue,
    Timer.spellModApply]
  norm_num

/-- Range boundary: at exactly the tolerated max range the
channel survives (the test is strict), here with one millisecond
to spare on its timer. -/
theorem updateChannel_range_exact_survives (caster t : Nat)
    (ht : t ≠ caster) :
    (updateChannel caster
      { chanCast with targetUnit := some t, remainingMs := 101 }
      100 { chanInputs with distance := 125 / 4 }).ending =
        none ∧
    (updateChannel caster
      { chanCast with targetUnit := some t, remainingMs := 101 }
      100 { chanInputs with distance := 125 / 4 }).cast =
        some { chanCast with targetUnit := some t, remainingMs := 1, channelCostMs := 900 } := by
  simp [updateChannel, chanInputs, chanCast, ht, moddedChannelRange,
    channelToleranceRange, Timer.moddedValue, Timer.spellModApply,
    Timer.perSecondStep, Timer.tickInt, drainAmount]
  norm_num

/-- Natural end on the exact boundary: a tick of exactly the
remaining time ends the channel naturally. -/
theorem updateChannel_boundary_at (caster : Nat) :
    updateChannel caster chanCast 1000 chanInputs =
      { cast := none, power := 1000, drained := false,
        frozen := false, ending := some ChannelEnd.natural } := by
  simp [updateChannel, chanInputs, chanCast, Timer.perSecondStep,
    Timer.tickInt, drainAmount, Timer.channelCostPeriod]

/-- One millisecond short: the channel survives with exactly one
millisecond left. -/
theorem updateChannel_boundary_pred (caster : Nat) :
    (updateChannel caster chanCast 999 chanInputs).cast =
      some { chanCast with remainingMs := 1, channelCostMs := 1 } ∧
    (updateChannel caster chanCast 999 chanInputs).ending =
      none := by
  simp [updateChannel, chanInputs, chanCast, Timer.perSecondStep,
    Timer.tickInt, drainAmount]

/-- Order pin: the drain is checked before the remaining-time
decrement, so a tick that is simultaneously the channel's last
millisecond and a due unpayable drain fizzles instead of ending
naturally. -/
theorem updateChannel_fizzle_before_natural (caster : Nat) :
    (updateChannel caster
      { chanCast with remainingMs := 100, channelCostMs := 50 }
      100 { chanInputs with manaPerSecond := 500, currentPower := 100 }).ending =
          some ChannelEnd.fizzle := by
  simp [updateChannel, chanInputs, chanCast, channelEnded,
    Timer.perSecondStep, Timer.tickInt, drainAmount, canPayDrain]

/-- A paid drain: the pool drops by the amount, the cost clock
resets to a full second, and the channel keeps its decremented
remaining time. -/
theorem updateChannel_paid_drain (caster : Nat) :
    (updateChannel caster
      { chanCast with channelCostMs := 50 }
      100 { chanInputs with manaPerSecond := 100 }).power = 900 ∧
    (updateChannel caster
      { chanCast with channelCostMs := 50 }
      100 { chanInputs with manaPerSecond := 100 }).drained =
        true ∧
    (updateChannel caster
      { chanCast with channelCostMs := 50 }
      100 { chanInputs with manaPerSecond := 100 }).cast =
        some { chanCast with remainingMs := 900, channelCostMs := Timer.channelCostPeriod } := by
  simp [updateChannel, chanInputs, chanCast, Timer.perSecondStep,
    Timer.tickInt, drainAmount, canPayDrain,
    Timer.channelCostPeriod]

/-- A due drain of zero amount never drains and never fizzles:
the channel runs to its natural end on the same tick. -/
theorem updateChannel_zero_drain_no_fizzle (caster : Nat) :
    (updateChannel caster
      { chanCast with remainingMs := 100, channelCostMs := 50 }
      100 chanInputs).ending = some ChannelEnd.natural ∧
    (updateChannel caster
      { chanCast with remainingMs := 100, channelCostMs := 50 }
      100 chanInputs).power = chanInputs.currentPower := by
  simp [updateChannel, chanInputs, chanCast, Timer.perSecondStep,
    Timer.tickInt, drainAmount]

/-! ## Dispatch and cancellation (`updateCast`, `cancelCast`) -/

/-- A preparing slotted cast ticks on the preparing arm. -/
theorem updateCast_preparing (caster : Nat) (c : ActiveCast)
    (d : Nat) (inp : ChannelInputs) (h : c.channeling = false) :
    updateCast caster c d inp =
      CastTick.preparing (tickPreparing c d) := by
  simp [updateCast, h]

/-- A channeling slotted cast ticks on the channel arm. -/
theorem updateCast_channeling (caster : Nat) (c : ActiveCast)
    (d : Nat) (inp : ChannelInputs) (h : c.channeling = true) :
    updateCast caster c d inp =
      CastTick.channeling (updateChannel caster c d inp) := by
  simp [updateCast, h]

/-- Cancellation of a channel routes to the channel end. -/
theorem cancelCast_channeling {c : ActiveCast}
    (h : c.channeling = true) :
    cancelCast c = CancelOutcome.channelEnded := by
  simp [cancelCast, h]

/-- Cancellation of a preparing cast routes to outright removal. -/
theorem cancelCast_preparing {c : ActiveCast}
    (h : c.channeling = false) :
    cancelCast c = CancelOutcome.preparingCancelled := by
  simp [cancelCast, h]

end AzerothSpec.Cast
