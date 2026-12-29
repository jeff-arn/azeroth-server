import Mathlib.Tactic
import AzerothSpec.HonorCore
import AzerothSpec.RankBands
import AzerothSpec.HonorGain
import AzerothSpec.WeeklyScores
import AzerothSpec.XpTheorems

/-!
Honor theorems (honor seam JEF-331, slice JEF-420) — proven
properties of the model in `AzerothSpec.HonorCore`,
`AzerothSpec.RankBands`, `AzerothSpec.HonorGain`, and
`AzerothSpec.WeeklyScores` (reqs P-HON-1..P-HON-9 and
P-HON-16..P-HON-22, `agent-docs/spec-mapping.md`).

Every theorem here is about the Lean model only. No result
assumes anything about Rust or C++ code: fidelity of the
model to the Rust honor paths is established by the JEF-421
vector/trace DRT, not by extra assumptions in this file.
The audit for every theorem below lives in
`AzerothSpec.HonorAxiomAudit` (`#print axioms`); this file
contains zero stub proofs.

Centerpieces, per the slice brief:

* Rank thresholds are exact: the calculator branch
  equations, the crossing pins at 2000/5000/60000, band
  containment on the positive side, and the full
  characterization `calculateRank_eq_init_iff` (rank info
  resets exactly at 0 and at the modeled -15000 anomaly,
  where the negative 5000-step first lands on rank 0 —
  proven as modeled, with the visual-rank monotonicity
  break at that point pinned by witnesses, never smoothed).
* The DB lockstep duplicate agrees with the entity
  calculator on every input
  (`calculateRankDb_eq_calculateRank`, the P-HON-6
  obligation), which discharges the flush-side agreement
  obligation at `flushUpdateFor_highestRank_eq_calculateRank`.
* The honor-bar denominator is never zero on
  calculator-produced bands
  (`calculateRank_band_width_ne_zero`, the `honorUpdate`
  doc obligation), by a finite census over ranks 0..18.
* Gain bands: same-victim diminishing bounds,
  antitonicity, and exact zero cutoffs; level-coefficient
  monotonicity; dishonorable-kill monotonicity with the
  cap crossing at level 60; full-gain monotonicity in the
  victim level by composition with the proven XP-3 factor
  (`AzerothSpec.XpTheorems` reused verbatim).
* Weekly interpolation: breakpoint tables and pool-100
  censuses, `FX[0] = 0`, earning-index bound, the
  interpolation sandwich, earning bounds `[0, 13000]` on
  every generated scaffold, and decay boundaries (the
  -2500 delta floor, halving, earning monotonicity).

Named exceptions stay named, never closed — except
EXC-HON-2, which the JEF-488 fix closed (the 74-band adds
both bounding radii on all six Rust sites now; the loot
trace DRT pins the widened band). Where Rust and
the C++ oracle diverge (EXC-HON-1..EXC-HON-20 minus the
closed -2), the
theorems pin the modeled Rust side only and say so at the
theorem: the group-size wrapper split (EXC-HON-3), the
guarded earning index (EXC-HON-4), one-decimal rounding
ties (EXC-HON-5), the `u16` clamp (EXC-HON-6), stable
standing ties (EXC-HON-8), the other-victim credit rank
field (EXC-HON-10), wide levels (EXC-HON-11), the
unknown-race team split (EXC-HON-19), and the float
idealization (EXC-HON-20 — every result here is exact
`Rat` arithmetic; float closeness is the DRT's tolerance
job). The out-of-model divergences have no definition to
pin and stay in the spec mapping only: pet honor targets
(EXC-HON-1), battleground
bonus truncation (EXC-HON-7), weekday derivation and
auto-restart (EXC-HON-9, EXC-HON-17, next to the game-day
pins below), HCR report formatting (EXC-HON-12), honor log
sinks (EXC-HON-13, next to `honorAdd`), AV kill reputation
(EXC-HON-14), quest/GM `Add` callers (EXC-HON-15,
EXC-HON-16, next
to `honorAdd` — the `Add` arithmetic they would call is
the part proven here), and the no-kill-reward arm
(EXC-HON-18).

Proof methods are decidable/Nat automation (`decide`,
`omega`, `split_ifs`, `interval_cases`) plus
`norm_num`/`linarith` for the `Rat` arithmetic that kernel
reduction cannot evaluate (precedent:
`AzerothSpec.XpTheorems`). The model files stay
import-free; only this proofs file depends on Mathlib
tactics.
-/
namespace AzerothSpec.Honor

open AzerothSpec.HonorCore AzerothSpec.RankBands
  AzerothSpec.HonorGain AzerothSpec.WeeklyScores AzerothSpec.Xp

/-- Successor-step monotonicity lifted to all `a ≤ b`, over
`Nat → Rat` functions. Shared by the level-band
monotonicity theorems below (RP cap, DK points,
coefficients). -/
theorem monotoneRat_of_le_succ (f : Nat → Rat)
    (hstep : ∀ n, f n ≤ f (n + 1)) :
    ∀ {a b : Nat}, a ≤ b → f a ≤ f b := by
  intro a b h
  obtain ⟨k, hk⟩ := Nat.le.dest h
  subst hk
  clear h
  induction k with
  | zero => simp
  | succ k ih =>
      have e : a + (k + 1) = (a + k) + 1 := by omega
      rw [e]
      exact le_trans ih (hstep (a + k))

/-! ## Core rounding helpers (P-HON-9/20/22 support) -/

/-- The core floor is the rational floor: the `den = 1`
fast path in `Rat.floor` is the same quotient. -/
theorem floorRatToInt_eq_ratFloor (q : Rat) :
    floorRatToInt q = Rat.floor q := by
  unfold floorRatToInt Rat.floor
  split_ifs with h
  · rw [h]; simp
  · rfl

/-- Floor lower bound: the floor never exceeds its input. -/
theorem floorRatToInt_le (q : Rat) : (floorRatToInt q : Rat) ≤ q := by
  rw [floorRatToInt_eq_ratFloor]
  exact Rat.floor_le q

/-- Floor upper bound: the input stays below floor + 1. -/
theorem lt_floorRatToInt_add_one (q : Rat) :
    q < (floorRatToInt q : Rat) + 1 := by
  rw [floorRatToInt_eq_ratFloor]
  have h := Rat.lt_floor_add_one q
  push_cast at h ⊢
  linarith

/-- Floor monotonicity. -/
theorem floorRatToInt_mono {a b : Rat} (h : a ≤ b) :
    floorRatToInt a ≤ floorRatToInt b := by
  have h1 := floorRatToInt_le a
  have h2 := lt_floorRatToInt_add_one b
  have h3 : (floorRatToInt a : Rat) < (floorRatToInt b : Rat) + 1 := by
    linarith
  have h4 : floorRatToInt a < floorRatToInt b + 1 := by
    exact_mod_cast h3
  omega

/-- Floor characterization: any integer bracket is the floor. -/
theorem floorRatToInt_eq_of_bounds {q : Rat} {z : Int}
    (h1 : (z : Rat) ≤ q) (h2 : q < (z : Rat) + 1) :
    floorRatToInt q = z := by
  have hlo : z ≤ floorRatToInt q := by
    have h := lt_floorRatToInt_add_one q
    have h' : z < floorRatToInt q + 1 := by
      have : (z : Rat) < (floorRatToInt q : Rat) + 1 := by linarith
      exact_mod_cast this
    omega
  have hhi : floorRatToInt q ≤ z := by
    have h := floorRatToInt_le q
    have h' : floorRatToInt q < z + 1 := by
      have : (floorRatToInt q : Rat) < (z : Rat) + 1 := by linarith
      exact_mod_cast this
    omega
  omega

/-- The floor of an integer value is itself. -/
theorem floorRatToInt_intCast (z : Int) : floorRatToInt (z : Rat) = z :=
  floorRatToInt_eq_of_bounds (by simp) (by simp)

/-- `floorRat` stays at or below its input. -/
theorem floorRat_le (q : Rat) : floorRat q ≤ q :=
  floorRatToInt_le q

/-- `floorRat` stays within one of its input. -/
theorem lt_floorRat_add_one (q : Rat) : q < floorRat q + 1 :=
  lt_floorRatToInt_add_one q

/-- `floorRat` is monotone. -/
theorem floorRat_mono {a b : Rat} (h : a ≤ b) : floorRat a ≤ floorRat b := by
  unfold floorRat
  exact_mod_cast floorRatToInt_mono h

/-- On a non-negative input the truncating cast is the floor. -/
theorem truncRatToNat_cast_of_nonneg {q : Rat} (h : 0 ≤ q) :
    ((truncRatToNat q : Nat) : Rat) = (floorRatToInt q : Rat) := by
  have hf : 0 ≤ floorRatToInt q := by
    have h2 := lt_floorRatToInt_add_one q
    have h3 : (-1 : Rat) < (floorRatToInt q : Rat) := by linarith
    have h4 : -1 < floorRatToInt q := by exact_mod_cast h3
    omega
  unfold truncRatToNat
  have h2 : (((floorRatToInt q).toNat : Nat) : Int) = floorRatToInt q :=
    Int.toNat_of_nonneg hf
  exact_mod_cast h2

/-- Bounds for the truncating cast on a non-negative input. -/
theorem truncRatToNat_bounds {q : Rat} (h : 0 ≤ q) :
    ((truncRatToNat q : Nat) : Rat) ≤ q ∧
      q < ((truncRatToNat q : Nat) : Rat) + 1 := by
  rw [truncRatToNat_cast_of_nonneg h]
  exact ⟨floorRatToInt_le q, lt_floorRatToInt_add_one q⟩

/-- Non-positive inputs truncate to 0 (saturating cast). -/
theorem truncRatToNat_eq_zero_of_nonpos {q : Rat} (h : q ≤ 0) :
    truncRatToNat q = 0 := by
  unfold truncRatToNat
  apply Int.toNat_of_nonpos
  have h2 := floorRatToInt_le q
  have h3 : (floorRatToInt q : Rat) ≤ 0 := by linarith
  exact_mod_cast h3

/-- The truncating cast is monotone on non-negative inputs. -/
theorem truncRatToNat_mono {a b : Rat} (ha : 0 ≤ a) (h : a ≤ b) :
    truncRatToNat a ≤ truncRatToNat b := by
  have hb : 0 ≤ b := le_trans ha h
  have hcast : ((truncRatToNat a : Nat) : Rat)
      ≤ ((truncRatToNat b : Nat) : Rat) := by
    rw [truncRatToNat_cast_of_nonneg ha, truncRatToNat_cast_of_nonneg hb]
    exact_mod_cast floorRatToInt_mono h
  exact_mod_cast hcast

/-- Truncation bound: below `n + 1` truncates to at most `n`. -/
theorem truncRatToNat_le_of_lt {q : Rat} (h0 : 0 ≤ q) {n : Nat}
    (h : q < (n : Rat) + 1) :
    truncRatToNat q ≤ n := by
  have hb := (truncRatToNat_bounds h0).1
  have hcast : ((truncRatToNat q : Nat) : Rat) < (n : Rat) + 1 := by
    linarith
  have : truncRatToNat q < n + 1 := by exact_mod_cast hcast
  omega

/-- Signed truncation on a non-negative input is the floor. -/
theorem truncRatToInt_of_nonneg {q : Rat} (h : 0 ≤ q) :
    truncRatToInt q = floorRatToInt q := by
  unfold truncRatToInt
  rw [ite_eq_left h]

/-- Signed-truncation pins on both signs, by computation. -/
theorem truncRatToInt_pins :
    truncRatToInt (3 / 2 : Rat) = 1 ∧ truncRatToInt (-3 / 2 : Rat) = -1 ∧
      truncRatToInt (5 : Rat) = 5 ∧ truncRatToInt (-1 : Rat) = -1 := by
  refine ⟨?_, ?_, ?_, ?_⟩ <;>
    norm_num [truncRatToInt, floorRatToInt]

/-- Half-away rounding stays within a half of its input. -/
theorem roundHalfAwayToInt_close (q : Rat) :
    |(roundHalfAwayToInt q : Rat) - q| ≤ 1 / 2 := by
  by_cases h : 0 ≤ q
  · have he : roundHalfAwayToInt q = floorRatToInt (q + 1 / 2) := by
      unfold roundHalfAwayToInt
      rw [ite_eq_left h]
    rw [he]
    have h1 := floorRatToInt_le (q + 1 / 2)
    have h2 := lt_floorRatToInt_add_one (q + 1 / 2)
    rw [abs_le]
    constructor <;> linarith
  · have hq : q < 0 := by linarith [not_le.mp h]
    have he : roundHalfAwayToInt q = -floorRatToInt (-q + 1 / 2) := by
      unfold roundHalfAwayToInt
      rw [ite_eq_right h]
    rw [he]
    have h1 := floorRatToInt_le (-q + 1 / 2)
    have h2 := lt_floorRatToInt_add_one (-q + 1 / 2)
    push_cast
    rw [abs_le]
    constructor <;> linarith

/-- Half-away pins: exact halves round away from zero. -/
theorem roundHalfAwayToInt_pins :
    roundHalfAwayToInt (1 / 2 : Rat) = 1 ∧
      roundHalfAwayToInt (-1 / 2 : Rat) = -1 ∧
        roundHalfAwayToInt (3 / 2 : Rat) = 2 ∧
          roundHalfAwayToInt (-3 / 2 : Rat) = -2 ∧
            roundHalfAwayToInt (2 / 5 : Rat) = 0 := by
  refine ⟨?_, ?_, ?_, ?_, ?_⟩ <;>
    norm_num [roundHalfAwayToInt, floorRatToInt]

/-- EXC-HON-5 (rounding ties): one-decimal rounding is the
Rust half-away shape modeled at `HonorCore.round1`; exact
`x.x5` ties go away from zero on both signs. The C++ `%.1f`
tie follows host printf rounding (U-HON-2) — the divergence
stays named, never closed. -/
theorem round1_ties :
    round1 (1 / 20 : Rat) = 1 / 10 ∧ round1 (-1 / 20 : Rat) = -1 / 10 ∧
      round1 (3 / 20 : Rat) = 1 / 5 ∧ round1 (5 / 2 : Rat) = 5 / 2 ∧
        round1 (12347 / 100 : Rat) = 247 / 2 := by
  refine ⟨?_, ?_, ?_, ?_, ?_⟩ <;>
    norm_num [round1, roundHalfAwayToInt, floorRatToInt]

/-- One-decimal rounding stays within 1/20 of its input. -/
theorem round1_close (q : Rat) : |round1 q - q| ≤ 1 / 20 := by
  have h := roundHalfAwayToInt_close (q * 10)
  unfold round1
  have h10 : (0 : Rat) < 10 := by norm_num
  have he : (roundHalfAwayToInt (q * 10) : Rat) / 10 - q
      = ((roundHalfAwayToInt (q * 10) : Rat) - q * 10) / 10 := by ring
  rw [he, abs_div, abs_of_pos h10]
  have h' : |(roundHalfAwayToInt (q * 10) : Rat) - q * 10| / 10
      ≤ (1 / 2 : Rat) / 10 :=
    div_le_div_of_nonneg_right h h10.le
  linarith

/-- Integer values are half-away fixed points. -/
theorem roundHalfAwayToInt_intCast (w : Int) :
    roundHalfAwayToInt (w : Rat) = w := by
  by_cases hw : (0 : Rat) ≤ (w : Rat)
  · unfold roundHalfAwayToInt
    rw [ite_eq_left hw]
    apply floorRatToInt_eq_of_bounds
    · linarith
    · linarith
  · unfold roundHalfAwayToInt
    rw [ite_eq_right hw]
    have hfloor : floorRatToInt (-(w : Rat) + 1 / 2) = -w := by
      apply floorRatToInt_eq_of_bounds
      · push_cast; linarith
      · push_cast; linarith
    rw [hfloor, neg_neg]

/-- Integer values are one-decimal fixed points. -/
theorem round1_intCast (z : Int) : round1 (z : Rat) = (z : Rat) := by
  unfold round1
  have hcast : (z : Rat) * 10 = ((z * 10 : Int) : Rat) := by push_cast; ring
  rw [hcast, roundHalfAwayToInt_intCast]
  push_cast
  ring

/-- The finite wrap is the identity on exact values. -/
theorem finiteRat_eq (q : Rat) : finiteRat q = q := rfl

/-- The byte saturation never exceeds 255. -/
theorem saturateU8_le (q : Rat) : saturateU8 q ≤ 255 := by
  unfold saturateU8
  split_ifs with h1 h2
  · omega
  · omega
  · have h0 : (0 : Rat) ≤ q := by linarith
    have hlt : q < (255 : Rat) + 1 := by
      have : q < 255 := by by_contra hc; exact h2 (by linarith)
      linarith
    exact truncRatToNat_le_of_lt h0 hlt

/-- Byte saturation at or below zero is 0. -/
theorem saturateU8_of_nonpos {q : Rat} (h : q ≤ 0) : saturateU8 q = 0 := by
  unfold saturateU8
  rw [ite_eq_left h]

/-- Byte saturation at or above 255 is 255. -/
theorem saturateU8_of_ge_255 {q : Rat} (h : q ≥ 255) : saturateU8 q = 255 := by
  unfold saturateU8
  rw [ite_eq_right (by linarith : ¬ q ≤ 0), ite_eq_left h]

/-- Byte saturation in between truncates. -/
theorem saturateU8_mid {q : Rat} (h1 : 0 < q) (h2 : q < 255) :
    saturateU8 q = truncRatToNat q := by
  unfold saturateU8
  rw [ite_eq_right (by linarith : ¬ q ≤ 0),
    ite_eq_right (by linarith : ¬ q ≥ 255)]

/-- Honor kind constants 1..5, in order. -/
theorem honorType_values :
    honorTypeHonorable = 1 ∧ honorTypeDishonorable = 2 ∧
      honorTypeBonus = 3 ∧ honorTypeQuest = 4 ∧ honorTypeOther = 5 :=
  ⟨rfl, rfl, rfl, rfl, rfl⟩

/-- Honorable and dishonorable kinds differ. -/
theorem honorType_honorable_ne_dishonorable :
    honorTypeHonorable ≠ honorTypeDishonorable := by decide

/-- Victim-type constants (player 4, unit 3). -/
theorem honorVictim_values :
    honorVictimPlayer = 4 ∧ honorVictimUnit = 3 := ⟨rfl, rfl⟩

/-- Racial-leader honor is the pinned 488. -/
theorem racialLeaderHonor_eq : racialLeaderHonor = 488 := rfl

/-- The credit leader rank is 19. -/
theorem creditLeaderRank_eq : creditLeaderRank = 19 := rfl

/-- Game-day pins around the day boundary, with offset.
EXC-HON-9 (weekday derivation) and EXC-HON-17
(auto-restart) live on the P-HON-23 scheduling surface
around this arithmetic and stay named there. -/
theorem gameDay_pins :
    gameDay 0 0 = 0 ∧ gameDay 86399 0 = 0 ∧ gameDay 86400 0 = 1 ∧
      gameDay 86400 (-3600) = 0 ∧ gameDay 90000 (-3600) = 1 := by
  refine ⟨?_, ?_, ?_, ?_, ?_⟩ <;> decide

/-- Adding one day of seconds advances the game day by one,
wherever the shifted clock is non-negative (every real
clock). -/
theorem gameDay_add_day (n : Nat) (o : Int)
    (h : (0 : Int) ≤ (n : Int) + o) :
    gameDay (n + 86400) o = gameDay n o + 1 := by
  unfold gameDay
  have h1 : (((n + 86400 : Nat) : Int) + o) = ((n : Int) + o) + 86400 * 1 := by
    push_cast; ring
  rw [h1, Int.add_mul_ediv_left _ 1 (by norm_num)]
  have hx : (0 : Int) ≤ ((n : Int) + o) / 86400 :=
    Int.ediv_nonneg h (by norm_num)
  rw [Int.toNat_add hx (by norm_num)]
  simp

/-- Yesterday of a successor day is the day itself, below
the `u32` wrap. -/
theorem yesterdayOf_succ {d : Nat} (h : d < 4294967295) :
    yesterdayOf (d + 1) = d := by
  unfold yesterdayOf
  omega

/-- Yesterday of day 0 wraps like both implementations. -/
theorem yesterdayOf_zero : yesterdayOf 0 = 4294967295 := by decide

/-- Yesterday stays in the `u32` range. -/
theorem yesterdayOf_lt (d : Nat) : yesterdayOf d < 4294967296 := by
  unfold yesterdayOf
  exact Nat.mod_lt _ (by norm_num)

/-! ## P-HON-3 `totalKillsToday` -/

/-- P-HON-3 over no rows counts nothing. -/
theorem totalKillsToday_nil (vt vi day : Nat) :
    totalKillsToday [] vt vi day = 0 := rfl

/-- P-HON-3 never counts more rows than exist. -/
theorem totalKillsToday_le_length (rows : List CpRow) (vt vi day : Nat) :
    totalKillsToday rows vt vi day ≤ rows.length := by
  unfold totalKillsToday
  exact List.length_filter_le _ _

/-- P-HON-3 cons equation for a matching head row. -/
theorem totalKillsToday_cons_match (r : CpRow) (rest : List CpRow)
    (vt vi day : Nat) (h1 : r.victimType = vt) (h2 : r.victimId = vi)
    (h3 : r.date = day) :
    totalKillsToday (r :: rest) vt vi day
      = totalKillsToday rest vt vi day + 1 := by
  simp [totalKillsToday, h1, h2, h3]

/-- P-HON-3 cons equation when the victim type differs. -/
theorem totalKillsToday_cons_type_mismatch (r : CpRow) (rest : List CpRow)
    (vt vi day : Nat) (h : r.victimType ≠ vt) :
    totalKillsToday (r :: rest) vt vi day
      = totalKillsToday rest vt vi day := by
  have hb : (r.victimType == vt) = false := by simp [h]
  simp [totalKillsToday, hb]

/-- P-HON-3 is additive over row append. -/
theorem totalKillsToday_append (a b : List CpRow) (vt vi day : Nat) :
    totalKillsToday (a ++ b) vt vi day
      = totalKillsToday a vt vi day + totalKillsToday b vt vi day := by
  simp [totalKillsToday, List.filter_append, List.length_append]

/-- P-HON-3: self rows (victim type 0) never match a player
key, by computation. -/
theorem totalKillsToday_self_row_pin :
    totalKillsToday [⟨0, 7, 10, 5, 1⟩] 4 7 5 = 0 := by decide

/-- P-HON-3: the count takes rows of any kind, by
computation. -/
theorem totalKillsToday_any_kind_pin :
    totalKillsToday [⟨4, 7, 10, 5, 1⟩, ⟨4, 7, 10, 5, 3⟩] 4 7 5 = 2 := by
  decide

/-- P-HON-3: a row on another day does not count, by
computation. -/
theorem totalKillsToday_wrong_day_pin :
    totalKillsToday [⟨4, 7, 10, 6, 1⟩] 4 7 5 = 0 := by decide

/-! ## P-HON-7 `honorAdd` and victim derivation -/

/-- P-HON-7: zero CP is rejected with the state unchanged.
EXC-HON-13 (per-grant log lines with no Rust sink) and
EXC-HON-15, EXC-HON-16 (quest/GM `Add` callers with no Rust
counterpart) sit on the call-site surface around this
arithmetic and stay named there. -/
theorem honorAdd_zero_cp (d : HonorPlayerData) (kind vt vi day : Nat) :
    honorAdd d 0 kind vt vi day = (false, d) := by
  simp [honorAdd]

/-- P-HON-7: nonzero CP is accepted. -/
theorem honorAdd_accept {cp : Rat} (h : cp ≠ 0) (d : HonorPlayerData)
    (kind vt vi day : Nat) :
    (honorAdd d cp kind vt vi day).1 = true := by
  have hb : (cp == 0) = false := by simp [h]
  simp [honorAdd, hb]

/-- P-HON-7: an accepted add appends exactly the new row. -/
theorem honorAdd_rows {cp : Rat} (h : cp ≠ 0) (d : HonorPlayerData)
    (kind vt vi day : Nat) :
    (honorAdd d cp kind vt vi day).2.rows
      = d.rows ++ [⟨vt, vi, cp, day, kind⟩] := by
  have hb : (cp == 0) = false := by simp [h]
  simp [honorAdd, hb]

/-- P-HON-7: an accepted add grows the row count by one. -/
theorem honorAdd_rows_length {cp : Rat} (h : cp ≠ 0) (d : HonorPlayerData)
    (kind vt vi day : Nat) :
    (honorAdd d cp kind vt vi day).2.rows.length = d.rows.length + 1 := by
  rw [honorAdd_rows h]
  simp

/-- P-HON-7: a non-dishonorable add keeps the rank points. -/
theorem honorAdd_rankPoints_of_not_dishonorable {cp : Rat} (h : cp ≠ 0)
    (d : HonorPlayerData) {kind : Nat}
    (hk : kind ≠ honorTypeDishonorable) (vt vi day : Nat) :
    (honorAdd d cp kind vt vi day).2.rankPoints = d.rankPoints := by
  have hb : (cp == 0) = false := by simp [h]
  have hk' : (kind == honorTypeDishonorable) = false := by simp [hk]
  simp [honorAdd, hb, hk']

/-- P-HON-7: a dishonorable add subtracts when the balance
strictly covers the CP. -/
theorem honorAdd_rankPoints_dishonorable_sub {cp : Rat} (h : cp ≠ 0)
    (d : HonorPlayerData) (hcover : d.rankPoints > cp) (vt vi day : Nat) :
    (honorAdd d cp honorTypeDishonorable vt vi day).2.rankPoints
      = d.rankPoints - cp := by
  have hb : (cp == 0) = false := by simp [h]
  simp [honorAdd, hb, hcover]

/-- P-HON-7: a dishonorable add floors at 0 otherwise — an
exactly covering balance reaches 0 through the else arm. -/
theorem honorAdd_rankPoints_dishonorable_floor {cp : Rat} (h : cp ≠ 0)
    (d : HonorPlayerData) (hcover : ¬ d.rankPoints > cp) (vt vi day : Nat) :
    (honorAdd d cp honorTypeDishonorable vt vi day).2.rankPoints = 0 := by
  have hb : (cp == 0) = false := by simp [h]
  simp [honorAdd, hb, hcover]

/-- P-HON-7: after a dishonorable add the rank points are
never negative from the subtraction itself. -/
theorem honorAdd_rankPoints_dishonorable_nonneg {cp : Rat} (h : cp ≠ 0)
    (d : HonorPlayerData) (vt vi day : Nat) :
    0 ≤ (honorAdd d cp honorTypeDishonorable vt vi day).2.rankPoints := by
  by_cases hcover : d.rankPoints > cp
  · rw [honorAdd_rankPoints_dishonorable_sub h d hcover]
    linarith
  · rw [honorAdd_rankPoints_dishonorable_floor h d hcover]

/-- P-HON-7: stored and cached counters outside rows and
rank points survive any add, accepted or not. -/
theorem honorAdd_preserves_counters (d : HonorPlayerData) (cp : Rat)
    (kind vt vi day : Nat) :
    (honorAdd d cp kind vt vi day).2.storedHk = d.storedHk ∧
      (honorAdd d cp kind vt vi day).2.storedDk = d.storedDk ∧
        (honorAdd d cp kind vt vi day).2.totalHk = d.totalHk ∧
          (honorAdd d cp kind vt vi day).2.totalDk = d.totalDk ∧
            (honorAdd d cp kind vt vi day).2.highestRank = d.highestRank ∧
              (honorAdd d cp kind vt vi day).2.standing = d.standing := by
  unfold honorAdd
  split_ifs <;> simp

/-- P-HON-7 victim derivation: a player source gives its
counter at the player victim type. -/
theorem cpRowVictim_player (owner counter : Nat) :
    cpRowVictim owner (.player counter) = (4, counter) := rfl

/-- P-HON-7 victim derivation: a creature source gives its
entry at the unit victim type. -/
theorem cpRowVictim_creature (owner entry : Nat) :
    cpRowVictim owner (.creature entry) = (3, entry) := rfl

/-- P-HON-7 victim derivation: anything else records a self
row against the owner counter. -/
theorem cpRowVictim_other (owner : Nat) :
    cpRowVictim owner .selfOrOther = (0, owner) := rfl

/-! ## P-HON-8 `pvpCredit` field values -/

/-- P-HON-8: no victim writes GUID 0, rank 0, field present. -/
theorem pvpCredit_none (honor : Rat) :
    pvpCredit honor .none = ⟨truncRatToInt honor, 0, 0, true⟩ := rfl

/-- P-HON-8: a racial-leader creature writes rank 19. -/
theorem pvpCredit_creature_leader (honor : Rat) (guid : Nat) :
    pvpCredit honor (.creature guid true)
      = ⟨truncRatToInt honor, guid, 19, true⟩ := rfl

/-- P-HON-8: any other creature writes rank 0. -/
theorem pvpCredit_creature_not_leader (honor : Rat) (guid : Nat) :
    pvpCredit honor (.creature guid false)
      = ⟨truncRatToInt honor, guid, 0, true⟩ := rfl

/-- P-HON-8: a rank-0 player displays the first rank, 5. -/
theorem pvpCredit_player_zero (honor : Rat) (guid : Nat) :
    (pvpCredit honor (.player guid 0)).rank = 5 := rfl

/-- P-HON-8: a ranked player writes its internal rank byte. -/
theorem pvpCredit_player_rank (honor : Rat) (guid rank : Nat)
    (h : rank ≠ 0) :
    (pvpCredit honor (.player guid rank)).rank = (rank : Int) := by
  have hb : (rank == 0) = false := by simp [h]
  simp [pvpCredit, hb]

/-- P-HON-8, EXC-HON-10 (other-victim rank field): the
modeled Rust shape writes rank 0 where C++ writes no rank
field at all — pinned here, never closed. -/
theorem pvpCredit_other (honor : Rat) (guid : Nat) :
    pvpCredit honor (.other guid) = ⟨truncRatToInt honor, guid, 0, true⟩ :=
  rfl

/-- P-HON-8, EXC-HON-10: the rank field is on the wire for
every modeled victim shape (Rust behavior). -/
theorem pvpCredit_rankWritten (honor : Rat) (v : CreditVictim) :
    (pvpCredit honor v).rankWritten = true := by
  cases v <;> rfl

/-- P-HON-8: the honor field is always the signed
truncation of its input. -/
theorem pvpCredit_honor (honor : Rat) (v : CreditVictim) :
    (pvpCredit honor v).honor = truncRatToInt honor := by
  cases v <;> rfl

/-- P-HON-8: the GUID field is the victim GUID, 0 with no
victim. -/
theorem pvpCredit_guid (honor : Rat) (g : Nat) :
    (pvpCredit honor .none).victimGuid = 0 ∧
      (pvpCredit honor (.other g)).victimGuid = g ∧
        (pvpCredit honor (.creature g true)).victimGuid = g ∧
          (pvpCredit honor (.player g 3)).victimGuid = g :=
  ⟨rfl, rfl, rfl, rfl⟩

/-! ## P-HON-9 `honorTotals` -/

/-- One step of the totals fold, copied from the model body so
the fold invariants below can be stated step by step. -/
def totalsStep (today weekBegin : Nat) (t : HonorTotals) (r : CpRow) :
    HonorTotals :=
  let yesterday := yesterdayOf today
  let t := if r.kind == honorTypeHonorable then
    { t with
      todayHk := if r.date == today then t.todayHk + 1 else t.todayHk
      yesterdayKills :=
        if r.date == yesterday then t.yesterdayKills + 1
        else t.yesterdayKills
      thisWeekKills :=
        if r.date ≥ weekBegin then t.thisWeekKills + 1
        else t.thisWeekKills
      totalHk := if r.date ≥ weekBegin then t.totalHk + 1 else t.totalHk }
  else t
  let t := if r.kind != honorTypeDishonorable then
    { t with
      yesterdayCp :=
        if r.date == yesterday then t.yesterdayCp + r.cp
        else t.yesterdayCp
      thisWeekCp :=
        if r.date ≥ weekBegin then t.thisWeekCp + r.cp else t.thisWeekCp }
  else t
  if r.kind == honorTypeDishonorable then
    { t with
      todayDk := if r.date == today then t.todayDk + 1 else t.todayDk
      totalDk := t.totalDk + 1 }
  else t

/-- P-HON-9: the totals are the fold of the step above. -/
theorem honorTotals_eq_foldl (rows : List CpRow)
    (storedHk storedDk today weekBegin : Nat) :
    honorTotals rows storedHk storedDk today weekBegin
      = rows.foldl (totalsStep today weekBegin)
          ⟨0, 0, 0, 0, 0, 0, storedHk, storedDk⟩ := rfl

/-- P-HON-9: one step moves no counter backwards and moves each
counter by at most one. -/
theorem totalsStep_bounds (today weekBegin : Nat) (t : HonorTotals)
    (r : CpRow) :
    t.todayHk ≤ (totalsStep today weekBegin t r).todayHk ∧
      (totalsStep today weekBegin t r).todayHk ≤ t.todayHk + 1 ∧
      t.todayDk ≤ (totalsStep today weekBegin t r).todayDk ∧
      (totalsStep today weekBegin t r).todayDk ≤ t.todayDk + 1 ∧
      t.yesterdayKills ≤ (totalsStep today weekBegin t r).yesterdayKills ∧
      (totalsStep today weekBegin t r).yesterdayKills ≤ t.yesterdayKills + 1 ∧
      t.thisWeekKills ≤ (totalsStep today weekBegin t r).thisWeekKills ∧
      (totalsStep today weekBegin t r).thisWeekKills ≤ t.thisWeekKills + 1 ∧
      t.totalHk ≤ (totalsStep today weekBegin t r).totalHk ∧
      (totalsStep today weekBegin t r).totalHk ≤ t.totalHk + 1 ∧
      t.totalDk ≤ (totalsStep today weekBegin t r).totalDk ∧
      (totalsStep today weekBegin t r).totalDk ≤ t.totalDk + 1 := by
  simp only [totalsStep]
  split_ifs <;> (try dsimp only) <;> omega

/-- P-HON-9: lifetime HK and this-week kills advance together. -/
theorem totalsStep_totalHk_thisWeek (today weekBegin : Nat)
    (t : HonorTotals) (r : CpRow) :
    (totalsStep today weekBegin t r).totalHk + t.thisWeekKills
      = t.totalHk + (totalsStep today weekBegin t r).thisWeekKills := by
  simp only [totalsStep]
  split_ifs <;> dsimp only <;> omega

/-- P-HON-9: when the week starts no later than today, a step
keeps today HK at or below this-week kills. -/
theorem totalsStep_today_le_week {today weekBegin : Nat}
    (hwb : weekBegin ≤ today) {t : HonorTotals}
    (ht : t.todayHk ≤ t.thisWeekKills) (r : CpRow) :
    (totalsStep today weekBegin t r).todayHk
      ≤ (totalsStep today weekBegin t r).thisWeekKills := by
  simp only [totalsStep]
  split_ifs <;> simp only [beq_iff_eq, bne_iff_ne] at * <;> omega

/-- P-HON-9 fold invariant: every counter grows by at most the
number of rows, and lifetime HK tracks this-week kills. -/
theorem foldl_totalsStep_bounds (today weekBegin : Nat) :
    ∀ (rows : List CpRow) (acc : HonorTotals),
      (rows.foldl (totalsStep today weekBegin) acc).todayHk
          ≤ acc.todayHk + rows.length ∧
        (rows.foldl (totalsStep today weekBegin) acc).todayDk
          ≤ acc.todayDk + rows.length ∧
        (rows.foldl (totalsStep today weekBegin) acc).yesterdayKills
          ≤ acc.yesterdayKills + rows.length ∧
        (rows.foldl (totalsStep today weekBegin) acc).thisWeekKills
          ≤ acc.thisWeekKills + rows.length ∧
        (rows.foldl (totalsStep today weekBegin) acc).totalHk
          ≤ acc.totalHk + rows.length ∧
        (rows.foldl (totalsStep today weekBegin) acc).totalDk
          ≤ acc.totalDk + rows.length ∧
        acc.todayHk ≤ (rows.foldl (totalsStep today weekBegin) acc).todayHk ∧
        acc.totalHk ≤ (rows.foldl (totalsStep today weekBegin) acc).totalHk ∧
        acc.totalDk ≤ (rows.foldl (totalsStep today weekBegin) acc).totalDk ∧
        (rows.foldl (totalsStep today weekBegin) acc).totalHk + acc.thisWeekKills
          = acc.totalHk
            + (rows.foldl (totalsStep today weekBegin) acc).thisWeekKills := by
  intro rows
  induction rows with
  | nil => intro acc; simp
  | cons r rest ih =>
      intro acc
      simp only [List.foldl_cons, List.length_cons]
      have hb := totalsStep_bounds today weekBegin acc r
      have htw := totalsStep_totalHk_thisWeek today weekBegin acc r
      have hi := ih (totalsStep today weekBegin acc r)
      refine ⟨?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_⟩ <;> omega

/-- P-HON-9: today HK never exceeds the row count. -/
theorem honorTotals_todayHk_le (rows : List CpRow)
    (storedHk storedDk today weekBegin : Nat) :
    (honorTotals rows storedHk storedDk today weekBegin).todayHk
      ≤ rows.length := by
  rw [honorTotals_eq_foldl]
  obtain ⟨h1, -, -, -, -, -, -, -, -, -⟩ := foldl_totalsStep_bounds
    today weekBegin rows ⟨0, 0, 0, 0, 0, 0, storedHk, storedDk⟩
  simpa using h1

/-- P-HON-9: this-week kills never exceed the row count. -/
theorem honorTotals_thisWeek_le (rows : List CpRow)
    (storedHk storedDk today weekBegin : Nat) :
    (honorTotals rows storedHk storedDk today weekBegin).thisWeekKills
      ≤ rows.length := by
  rw [honorTotals_eq_foldl]
  obtain ⟨-, -, -, h4, -, -, -, -, -, -⟩ := foldl_totalsStep_bounds
    today weekBegin rows ⟨0, 0, 0, 0, 0, 0, storedHk, storedDk⟩
  simpa using h4

/-- P-HON-9: lifetime HK is the stored base plus this-week kills. -/
theorem honorTotals_totalHk_eq (rows : List CpRow)
    (storedHk storedDk today weekBegin : Nat) :
    (honorTotals rows storedHk storedDk today weekBegin).totalHk
      = storedHk
        + (honorTotals rows storedHk storedDk today weekBegin).thisWeekKills := by
  rw [honorTotals_eq_foldl]
  obtain ⟨-, -, -, -, -, -, -, -, -, h10⟩ := foldl_totalsStep_bounds
    today weekBegin rows ⟨0, 0, 0, 0, 0, 0, storedHk, storedDk⟩
  simpa using h10

/-- P-HON-9: lifetime DK grows by at most the row count over the
stored base. -/
theorem honorTotals_totalDk_le (rows : List CpRow)
    (storedHk storedDk today weekBegin : Nat) :
    (honorTotals rows storedHk storedDk today weekBegin).totalDk
      ≤ storedDk + rows.length := by
  rw [honorTotals_eq_foldl]
  obtain ⟨-, -, -, -, -, h6, -, -, -, -⟩ := foldl_totalsStep_bounds
    today weekBegin rows ⟨0, 0, 0, 0, 0, 0, storedHk, storedDk⟩
  simpa using h6

/-- P-HON-9: today HK is at most this-week kills when the week
starts no later than today. -/
theorem honorTotals_todayHk_le_thisWeek (rows : List CpRow)
    (storedHk storedDk : Nat) {today weekBegin : Nat}
    (hwb : weekBegin ≤ today) :
    (honorTotals rows storedHk storedDk today weekBegin).todayHk
      ≤ (honorTotals rows storedHk storedDk today weekBegin).thisWeekKills := by
  rw [honorTotals_eq_foldl]
  have step : ∀ (rs : List CpRow) (acc : HonorTotals),
      acc.todayHk ≤ acc.thisWeekKills →
      (rs.foldl (totalsStep today weekBegin) acc).todayHk
        ≤ (rs.foldl (totalsStep today weekBegin) acc).thisWeekKills := by
    intro rs
    induction rs with
    | nil => intro acc h; simpa using h
    | cons r' rest' ih' =>
        intro acc h
        simp only [List.foldl_cons]
        exact ih' _ (totalsStep_today_le_week hwb h r')
  exact step rows _ (by simp)

/-- P-HON-9: no rows keep exactly the stored bases. -/
theorem honorTotals_nil (storedHk storedDk today weekBegin : Nat) :
    honorTotals [] storedHk storedDk today weekBegin
      = ⟨0, 0, 0, 0, 0, 0, storedHk, storedDk⟩ := rfl

/-- P-HON-9 pin: one honorable row today. -/
theorem honorTotals_pin_today :
    honorTotals [⟨4, 9, 10, 100, 1⟩] 5 7 100 94
      = ⟨1, 0, 0, 1, 0, 10, 6, 7⟩ := by
  norm_num [honorTotals, yesterdayOf, honorTypeHonorable, honorTypeDishonorable]

/-- P-HON-9 pin: an old honorable row stays out of lifetime HK
while an old dishonorable row still adds to lifetime DK. -/
theorem honorTotals_pin_old_asymmetry :
    (honorTotals [⟨4, 9, 10, 10, 1⟩, ⟨4, 9, 10, 10, 2⟩] 5 7 100 94).totalHk = 5 ∧
      (honorTotals [⟨4, 9, 10, 10, 1⟩, ⟨4, 9, 10, 10, 2⟩] 5 7 100 94).totalDk = 8 := by
  constructor <;> norm_num [honorTotals, yesterdayOf, honorTypeHonorable, honorTypeDishonorable]

/-- P-HON-9 pin: a future row counts this week and a yesterday
bonus row feeds both CP sums. -/
theorem honorTotals_pin_future_yesterday :
    (honorTotals [⟨4, 9, 10, 105, 1⟩, ⟨4, 9, 20, 99, 3⟩] 0 0 100 94).yesterdayCp = 20 ∧
      (honorTotals [⟨4, 9, 10, 105, 1⟩, ⟨4, 9, 20, 99, 3⟩] 0 0 100 94).thisWeekCp = 30 ∧
      (honorTotals [⟨4, 9, 10, 105, 1⟩, ⟨4, 9, 20, 99, 3⟩] 0 0 100 94).thisWeekKills = 1 := by
  refine ⟨?_, ?_, ?_⟩ <;>
    norm_num [honorTotals, yesterdayOf, honorTypeHonorable,
      honorTypeDishonorable]

/-! ## P-HON-5 rank counts, init, and band fill -/

/-- P-HON-5: the negative rank count is 4. -/
theorem negativeHonorRankCount_eq : negativeHonorRankCount = 4 := rfl

/-- P-HON-5: the positive rank count is 15. -/
theorem positiveHonorRankCount_eq : positiveHonorRankCount = 15 := rfl

/-- P-HON-5: the total rank count is 19. -/
theorem honorRankCount_eq : honorRankCount = 19 := rfl

/-- P-HON-5: rank init is rank 0 over the 0..2000 positive band. -/
theorem rankInfoInit_eq : rankInfoInit = ⟨0, 0, 2000, 0, true⟩ := rfl

/-- P-HON-5: rank 0 re-inits on either sign side. -/
theorem calculateInfo_zero (p : Bool) : calculateInfo 0 p = rankInfoInit := by
  simp [calculateInfo]

/-- P-HON-5: the filled rank is the input rank, even at 0. -/
theorem calculateInfo_rank_eq (r : Nat) (p : Bool) :
    (calculateInfo r p).rank = r := by
  by_cases h : r = 0
  · subst h; simp [calculateInfo, rankInfoInit]
  · have hb : (r == 0) = false := by simp [h]
    simp [calculateInfo, hb]

/-- P-HON-5: a nonzero rank keeps its sign side. -/
theorem calculateInfo_positive_of_ne_zero {r : Nat} (h : r ≠ 0) (p : Bool) :
    (calculateInfo r p).positive = p := by
  have hb : (r == 0) = false := by simp [h]
  simp [calculateInfo, hb]

/-- P-HON-6: the stored-rank visual of byte 0 is 0. -/
theorem visualOfRank_zero : visualOfRank 0 = 0 := rfl

/-- P-HON-6: stored-rank visual above the negative ranks. -/
theorem visualOfRank_of_gt_four {r : Nat} (h : r > 4) :
    visualOfRank r = (r : Int) - 4 := by
  have hne : r ≠ 0 := by omega
  have hb : (r == 0) = false := by simp [hne]
  simp [visualOfRank, hb, h]

/-- P-HON-6: stored-rank visual at ranks 1..4 is the negation. -/
theorem visualOfRank_of_pos_le_four {r : Nat} (h1 : r ≠ 0) (h2 : r ≤ 4) :
    visualOfRank r = -(r : Int) := by
  have hb : (r == 0) = false := by simp [h1]
  simp [visualOfRank, hb, show ¬ r > 4 by omega]

/-- P-HON-5/6: the band-fill visual is the stored-rank visual
on every byte and either sign side. -/
theorem calculateInfo_visual_eq_visualOfRank (r : Nat) (p : Bool) :
    (calculateInfo r p).visualRank = visualOfRank r := by
  by_cases h : r = 0
  · subst h; simp [calculateInfo, rankInfoInit, visualOfRank]
  · have hb : (r == 0) = false := by simp [h]
    by_cases h4 : r > 4
    · simp [calculateInfo, visualOfRank, hb, h4, negativeHonorRankCount]
    · simp [calculateInfo, visualOfRank, hb, h4, negativeHonorRankCount]

/-- P-HON-5: highest-rank info is a positive band fill. -/
theorem highestRankInfo_eq (r : Nat) :
    highestRankInfo r = calculateInfo r true := rfl

/-- P-HON-5/6: the highest-rank visual is the stored-rank visual. -/
theorem highestRankInfo_visual (r : Nat) :
    (highestRankInfo r).visualRank = visualOfRank r :=
  calculateInfo_visual_eq_visualOfRank r true

/-- P-HON-5: rank 5 is overridden to the 0..2000 band. -/
theorem calculateInfo_five (p : Bool) :
    calculateInfo 5 p = ⟨5, 1, 2000, 0, p⟩ := by
  cases p <;> norm_num [calculateInfo, negativeHonorRankCount]

/-- P-HON-5 pin: rank 4 on the negative side has the inverted
band (top 0, bottom 2000), modeled as written. -/
theorem calculateInfo_four_false :
    calculateInfo 4 false = ⟨4, -4, 0, 2000, false⟩ := by
  norm_num [calculateInfo, negativeHonorRankCount]

/-- P-HON-5 band-width census over every calculator rank and
both sign sides: the width is never 0 and takes only the four
listed values. Finite check by intervals. -/
theorem calculateInfo_band_width_census (r : Nat) (hr : r < 19) (p : Bool) :
    (calculateInfo r p).maxRp - (calculateInfo r p).minRp ≠ 0 ∧
      ((calculateInfo r p).maxRp - (calculateInfo r p).minRp = 2000 ∨
        (calculateInfo r p).maxRp - (calculateInfo r p).minRp = 3000 ∨
        (calculateInfo r p).maxRp - (calculateInfo r p).minRp = 5000 ∨
        (calculateInfo r p).maxRp - (calculateInfo r p).minRp = -2000) := by
  interval_cases r <;> cases p <;>
    norm_num [calculateInfo, rankInfoInit, negativeHonorRankCount]

/-- P-HON-6: no stored-rank visual drops below -4. -/
theorem visualOfRank_ge_neg_four (r : Nat) : -4 ≤ visualOfRank r := by
  by_cases h0 : r = 0
  · subst h0; simp [visualOfRank]
  · by_cases h4 : r > 4
    · rw [visualOfRank_of_gt_four h4]; omega
    · rw [visualOfRank_of_pos_le_four h0 (by omega : r ≤ 4)]; omega

/-- P-HON-6: a stored-rank visual on calculator ranks stays
at or below 14. -/
theorem visualOfRank_le_fourteen {r : Nat} (h : r ≤ 18) :
    visualOfRank r ≤ 14 := by
  by_cases h0 : r = 0
  · subst h0; simp [visualOfRank]
  · by_cases h4 : r > 4
    · rw [visualOfRank_of_gt_four h4]; omega
    · rw [visualOfRank_of_pos_le_four h0 (by omega : r ≤ 4)]; omega

/-! ## P-HON-5 `rankOfPoints` characterizations -/

/-- P-HON-5: positive points take the positive side. -/
theorem rankOfPoints_pos_snd {q : Rat} (h : 0 < q) :
    (rankOfPoints q).2 = true := by
  simp [rankOfPoints, h]

/-- P-HON-5: non-positive points take the negative side. -/
theorem rankOfPoints_nonpos_snd {q : Rat} (h : q ≤ 0) :
    (rankOfPoints q).2 = false := by
  have h' : ¬ 0 < q := by linarith
  simp [rankOfPoints, h']

/-- P-HON-5: small positive points give the first rank. -/
theorem rankOfPoints_pos_small {q : Rat} (h1 : 0 < q) (h2 : q < 2000) :
    rankOfPoints q = (5, true) := by
  simp [rankOfPoints, h1, h2, negativeHonorRankCount]

/-- P-HON-5: mid positive points count 5000 steps from rank 5. -/
theorem rankOfPoints_pos_mid {q : Rat} (h1 : 2000 ≤ q) (h2 : q ≤ 60000) :
    (rankOfPoints q).1 = truncRatToNat (q / 5000) + 6 := by
  have hpos : 0 < q := by linarith
  have h3 : ¬ q < 2000 := by linarith
  have h4 : ¬ (60000 : Rat) < q := by linarith
  simp only [rankOfPoints, gt_iff_lt, hpos, ↓reduceIte, h3,
    positiveHonorRankCount, Nat.reduceSub, Nat.add_one_sub_one,
    Nat.cast_ofNat, negativeHonorRankCount, Nat.reduceAdd, decide_true,
    ite_eq_right_iff, Nat.pred_eq_succ_iff]
  intro hc
  exfalso
  norm_num at hc
  linarith

/-- P-HON-5: large positive points cap at the last rank. -/
theorem rankOfPoints_pos_large {q : Rat} (h : 60000 < q) :
    rankOfPoints q = (18, true) := by
  have hpos : 0 < q := by linarith
  have h3 : ¬ q < 2000 := by linarith
  simp only [rankOfPoints, gt_iff_lt, hpos, ↓reduceIte, h3,
    positiveHonorRankCount, Nat.reduceSub, Nat.add_one_sub_one,
    Nat.cast_ofNat, honorRankCount, negativeHonorRankCount, Nat.reduceAdd,
    decide_true, Prod.mk.injEq, ite_eq_left_iff, not_lt, Nat.reduceEqDiff,
    and_true]
  intro hc
  exfalso
  norm_num at hc
  linarith

/-- P-HON-5: small-magnitude non-positive points give rank 4
(the 0 case included: the magnitude is still below 2000). -/
theorem rankOfPoints_neg_nonpos_small {q : Rat} (h1 : -2000 < q)
    (h2 : q ≤ 0) :
    rankOfPoints q = (4, false) := by
  have hpos : ¬ 0 < q := by linarith
  have h3 : -q < 2000 := by linarith
  simp [rankOfPoints, hpos, h3, negativeHonorRankCount]

/-- P-HON-5: mid negative points count 5000 steps down from 4. -/
theorem rankOfPoints_neg_mid {q : Rat} (h1 : -15000 ≤ q) (h2 : q ≤ -2000) :
    (rankOfPoints q).1 = 4 - (truncRatToNat (-q / 5000) + 1) := by
  have hpos : ¬ 0 < q := by linarith
  have h3 : ¬ -q < 2000 := by linarith
  have h4 : ¬ (15000 : Rat) < -q := by linarith
  simp only [rankOfPoints, gt_iff_lt, hpos, ↓reduceIte, h3,
    negativeHonorRankCount, Nat.add_one_sub_one, Nat.cast_ofNat,
    Nat.reduceSubDiff, decide_false, ite_eq_right_iff]
  intro hc
  exfalso
  norm_num at hc
  linarith

/-- P-HON-5: large-magnitude negative points floor at rank 1. -/
theorem rankOfPoints_neg_large {q : Rat} (h : q < -15000) :
    rankOfPoints q = (1, false) := by
  have hpos : ¬ 0 < q := by linarith
  have h3 : ¬ -q < 2000 := by linarith
  have h4 : (15000 : Rat) < -q := by linarith
  simp only [rankOfPoints, gt_iff_lt, hpos, ↓reduceIte, h3,
    negativeHonorRankCount, Nat.add_one_sub_one, Nat.cast_ofNat,
    Nat.reduceSubDiff, decide_false, Prod.mk.injEq, ite_eq_left_iff, not_lt,
    and_true]
  intro hc
  exfalso
  norm_num at hc
  linarith

/-- P-HON-5: zero points sit at the negative-side first rank
before `calculateRank` re-inits them. -/
theorem rankOfPoints_zero : rankOfPoints 0 = (4, false) := by
  norm_num [rankOfPoints, negativeHonorRankCount]

/-- P-HON-5: the internal rank never exceeds 18. -/
theorem rankOfPoints_le_18 (q : Rat) : (rankOfPoints q).1 ≤ 18 := by
  by_cases hpos : 0 < q
  · by_cases hs : q < 2000
    · have e : (rankOfPoints q).1 = 5 := by
        rw [rankOfPoints_pos_small hpos hs]
      omega
    · by_cases hm : q ≤ 60000
      · have e := rankOfPoints_pos_mid (by linarith) hm
        have ht : truncRatToNat (q / 5000) ≤ 12 := by
          apply truncRatToNat_le_of_lt
            (div_nonneg (by linarith) (by norm_num))
          have hle : q / 5000 ≤ 60000 / 5000 :=
            div_le_div_of_nonneg_right hm (by norm_num)
          norm_num at hle
          push_cast
          linarith
        omega
      · have e : (rankOfPoints q).1 = 18 := by
          rw [rankOfPoints_pos_large (by linarith)]
        omega
  · have hle : q ≤ 0 := by linarith
    by_cases hs : -2000 < q
    · have e : (rankOfPoints q).1 = 4 := by
        rw [rankOfPoints_neg_nonpos_small hs hle]
      omega
    · by_cases hm : -15000 ≤ q
      · have e := rankOfPoints_neg_mid hm (by linarith)
        omega
      · have e : (rankOfPoints q).1 = 1 := by
          rw [rankOfPoints_neg_large (by linarith)]
        omega

/-- P-HON-5: positive points never rank below the first rank. -/
theorem rankOfPoints_pos_ge_five {q : Rat} (h : 0 < q) :
    5 ≤ (rankOfPoints q).1 := by
  by_cases hs : q < 2000
  · have e : (rankOfPoints q).1 = 5 := by
      rw [rankOfPoints_pos_small h hs]
    omega
  · by_cases hm : q ≤ 60000
    · have e := rankOfPoints_pos_mid (by linarith) hm
      omega
    · have e : (rankOfPoints q).1 = 18 := by
        rw [rankOfPoints_pos_large (by linarith)]
      omega

/-- P-HON-5: the internal rank is monotone on positive points. -/
theorem rankOfPoints_pos_mono {a b : Rat} (ha : 0 < a) (h : a ≤ b) :
    (rankOfPoints a).1 ≤ (rankOfPoints b).1 := by
  have hb : 0 < b := by linarith
  by_cases hs : a < 2000
  · have ea : (rankOfPoints a).1 = 5 := by
      rw [rankOfPoints_pos_small ha hs]
    have h5 := rankOfPoints_pos_ge_five hb
    omega
  · by_cases hm : a ≤ 60000
    · have ea := rankOfPoints_pos_mid (by linarith) hm
      by_cases hbm : b ≤ 60000
      · have eb := rankOfPoints_pos_mid (by linarith) hbm
        have hdiv : a / 5000 ≤ b / 5000 :=
          div_le_div_of_nonneg_right h (by norm_num)
        have ht := truncRatToNat_mono
          (div_nonneg (by linarith) (by norm_num)) hdiv
        omega
      · have eb : (rankOfPoints b).1 = 18 := by
          rw [rankOfPoints_pos_large (by linarith)]
        have h18 := rankOfPoints_le_18 a
        omega
    · have ea : (rankOfPoints a).1 = 18 := by
        rw [rankOfPoints_pos_large (by linarith)]
      have eb : (rankOfPoints b).1 = 18 := by
        rw [rankOfPoints_pos_large (by linarith)]
      omega

/-! ## P-HON-5 `calculateRank` -/

/-- P-HON-5: zero points give the init info. -/
theorem calculateRank_zero : calculateRank 0 = rankInfoInit := by
  simp [calculateRank]

/-- P-HON-5: nonzero points run the band fill on
`rankOfPoints`. -/
theorem calculateRank_eq_calculateInfo {q : Rat} (h : q ≠ 0) :
    calculateRank q
      = calculateInfo (rankOfPoints q).1 (rankOfPoints q).2 := by
  have hb : (q == 0) = false := by simp [h]
  simp [calculateRank, hb]

/-- P-HON-5: the calculated rank is the `rankOfPoints` rank
away from zero. -/
theorem calculateRank_rank_of_ne_zero {q : Rat} (h : q ≠ 0) :
    (calculateRank q).rank = (rankOfPoints q).1 := by
  rw [calculateRank_eq_calculateInfo h, calculateInfo_rank_eq]

/-- P-HON-5: positive points reach at least the first rank. -/
theorem calculateRank_rank_ge_five_of_pos {q : Rat} (h : 0 < q) :
    5 ≤ (calculateRank q).rank := by
  have hne : q ≠ 0 := by linarith
  rw [calculateRank_rank_of_ne_zero hne]
  exact rankOfPoints_pos_ge_five h

/-- P-HON-5: the calculated rank never exceeds 18. -/
theorem calculateRank_rank_le (q : Rat) : (calculateRank q).rank ≤ 18 := by
  by_cases h : q = 0
  · subst h
    rw [calculateRank_zero, rankInfoInit_eq]
    decide
  · rw [calculateRank_rank_of_ne_zero h]
    exact rankOfPoints_le_18 q

/-- P-HON-5: the calculated visual is the stored-rank visual
of the calculated rank. -/
theorem calculateRank_visual_eq (q : Rat) :
    (calculateRank q).visualRank = visualOfRank (calculateRank q).rank := by
  by_cases h : q = 0
  · subst h
    rw [calculateRank_zero, rankInfoInit_eq, visualOfRank_zero]
  · rw [calculateRank_eq_calculateInfo h,
      calculateInfo_visual_eq_visualOfRank, calculateInfo_rank_eq]

/-- P-HON-5: calculated visuals stay in `[-4, 14]`. -/
theorem calculateRank_visual_bounds (q : Rat) :
    -4 ≤ (calculateRank q).visualRank ∧
      (calculateRank q).visualRank ≤ 14 := by
  rw [calculateRank_visual_eq q]
  exact ⟨visualOfRank_ge_neg_four _,
    visualOfRank_le_fourteen (calculateRank_rank_le q)⟩

/-- P-HON-5 rank-threshold crossing pins on the positive
side, by computation: 2000 and every 5000 step move exactly
one rank, with the top rank reached at 60000. -/
theorem calculateRank_pos_crossing_pins :
    (calculateRank 1999).rank = 5 ∧ (calculateRank 2000).rank = 6 ∧
      (calculateRank 4999).rank = 6 ∧ (calculateRank 5000).rank = 7 ∧
        (calculateRank 55000).rank = 17 ∧ (calculateRank 59999).rank = 17 ∧
          (calculateRank 60000).rank = 18 ∧
            (calculateRank 100000).rank = 18 := by
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_⟩ <;>
    norm_num [calculateRank, rankOfPoints, calculateInfo, rankInfoInit,
      truncRatToNat, floorRatToInt, negativeHonorRankCount,
      positiveHonorRankCount, honorRankCount]

/-- P-HON-5 rank-threshold crossing pins on the negative
side, by computation. -/
theorem calculateRank_neg_crossing_pins :
    (calculateRank (-1999)).rank = 4 ∧ (calculateRank (-2000)).rank = 3 ∧
      (calculateRank (-10000)).rank = 1 ∧
        (calculateRank (-15001)).rank = 1 := by
  refine ⟨?_, ?_, ?_, ?_⟩ <;>
    norm_num [calculateRank, rankOfPoints, calculateInfo, rankInfoInit,
      truncRatToNat, floorRatToInt, negativeHonorRankCount,
      positiveHonorRankCount, honorRankCount]

/-- P-HON-5 full-info pin at the 2000 crossing. -/
theorem calculateRank_two_thousand :
    calculateRank 2000 = ⟨6, 2, 5000, 2000, true⟩ := by
  norm_num [calculateRank, rankOfPoints, calculateInfo, rankInfoInit,
    truncRatToNat, floorRatToInt, negativeHonorRankCount,
    positiveHonorRankCount, honorRankCount]

/-- P-HON-5: small positive points give the first-rank info. -/
theorem calculateRank_pos_small {q : Rat} (h1 : 0 < q) (h2 : q < 2000) :
    calculateRank q = ⟨5, 1, 2000, 0, true⟩ := by
  have hne : q ≠ 0 := by linarith
  rw [calculateRank_eq_calculateInfo hne, rankOfPoints_pos_small h1 h2]
  exact calculateInfo_five true

/-- P-HON-5: at exactly -15000 points the negative 5000-step
lands on rank 0 and the band fill re-inits — the calculated
info is the zero-points info, modeled as written. -/
theorem calculateRank_neg_fifteen_thousand :
    calculateRank (-15000) = rankInfoInit := by
  norm_num [calculateRank, rankOfPoints, calculateInfo, rankInfoInit,
    truncRatToNat, floorRatToInt, negativeHonorRankCount,
    positiveHonorRankCount, honorRankCount]

/-- P-HON-5: the rank info resets exactly at 0 and -15000. -/
theorem calculateRank_eq_init_iff (q : Rat) :
    calculateRank q = rankInfoInit ↔ q = 0 ∨ q = -15000 := by
  constructor
  · intro h
    by_cases h0 : q = 0
    · exact Or.inl h0
    · right
      have hrank : (rankOfPoints q).1 = 0 := by
        have hr : (calculateRank q).rank = 0 := by rw [h, rankInfoInit_eq]
        rwa [calculateRank_rank_of_ne_zero h0] at hr
      by_cases hpos : 0 < q
      · have h5 := rankOfPoints_pos_ge_five hpos
        omega
      · have hnonpos : q ≤ 0 := by linarith
        by_cases hs : -2000 < q
        · rw [rankOfPoints_neg_nonpos_small hs hnonpos] at hrank
          simp at hrank
        · by_cases hm : -15000 ≤ q
          · have hmid := rankOfPoints_neg_mid hm (by linarith : q ≤ -2000)
            rw [hmid] at hrank
            have hnn : (0 : Rat) ≤ -q / 5000 :=
              div_nonneg (by linarith) (by norm_num)
            have hle : truncRatToNat (-q / 5000) ≤ 3 :=
              truncRatToNat_le_of_lt hnn (by
                have : -q / 5000 ≤ 3 := by
                  rw [div_le_iff₀ (by norm_num : (0 : Rat) < 5000)]
                  linarith
                linarith)
            have ht : truncRatToNat (-q / 5000) = 3 := by omega
            have hb := (truncRatToNat_bounds hnn).1
            rw [ht] at hb
            have hcast : (3 : Rat) ≤ -q / 5000 := by exact_mod_cast hb
            rw [le_div_iff₀ (by norm_num : (0 : Rat) < 5000)] at hcast
            linarith
          · have hl : q < -15000 := by linarith
            rw [rankOfPoints_neg_large hl] at hrank
            simp at hrank
  · rintro (rfl | rfl)
    · exact calculateRank_zero
    · exact calculateRank_neg_fifteen_thousand

/-- P-HON-5: the calculated visual rank is NOT monotone in
the points at the -15000 reset — it reads -1, 0, -1 across
-15001, -15000, -14999. Pinned as modeled; monotonicity is
claimed only on the non-negative side below. -/
theorem calculateRank_visual_reset_witnesses :
    (calculateRank (-15001)).visualRank = -1 ∧
      (calculateRank (-15000)).visualRank = 0 ∧
        (calculateRank (-14999)).visualRank = -1 := by
  refine ⟨?_, ?_, ?_⟩ <;>
    norm_num [calculateRank, rankOfPoints, calculateInfo, rankInfoInit,
      truncRatToNat, floorRatToInt, negativeHonorRankCount,
      positiveHonorRankCount, honorRankCount]

/-- P-HON-5: on positive points the visual is rank minus 4. -/
theorem calculateRank_visual_pos {q : Rat} (h : 0 < q) :
    (calculateRank q).visualRank = ((calculateRank q).rank : Int) - 4 := by
  rw [calculateRank_visual_eq q]
  exact visualOfRank_of_gt_four (calculateRank_rank_ge_five_of_pos h)

/-- P-HON-5: the calculated visual is monotone on
non-negative points. -/
theorem calculateRank_visual_mono_nonneg {a b : Rat} (ha : 0 ≤ a)
    (h : a ≤ b) :
    (calculateRank a).visualRank ≤ (calculateRank b).visualRank := by
  by_cases ha0 : a = 0
  · subst ha0
    have hva : (calculateRank 0).visualRank = 0 := by
      rw [calculateRank_zero, rankInfoInit_eq]
    rw [hva]
    by_cases hb0 : b = 0
    · subst hb0; rw [hva]
    · have hb : 0 < b := by
        rcases h.eq_or_lt with he | hlt
        · exact absurd he.symm hb0
        · exact hlt
      rw [calculateRank_visual_pos hb]
      have h5 := calculateRank_rank_ge_five_of_pos hb
      have hc : (5 : Int) ≤ ((calculateRank b).rank : Int) := by
        exact_mod_cast h5
      linarith
  · have ha' : 0 < a := by
      rcases ha.eq_or_lt with he | hlt
      · exact absurd he.symm ha0
      · exact hlt
    have hb' : 0 < b := by linarith
    rw [calculateRank_visual_pos ha', calculateRank_visual_pos hb']
    have hr : (calculateRank a).rank ≤ (calculateRank b).rank := by
      rw [calculateRank_rank_of_ne_zero (by linarith : a ≠ 0),
        calculateRank_rank_of_ne_zero (by linarith : b ≠ 0)]
      exact rankOfPoints_pos_mono ha' h
    have hc : ((calculateRank a).rank : Int)
        ≤ ((calculateRank b).rank : Int) := by exact_mod_cast hr
    linarith

/-- P-HON-5: the positive band formula on ranks 6..18. -/
theorem calculateInfo_band_pos {r : Nat} (h6 : 6 ≤ r) (h18 : r ≤ 18) :
    (calculateInfo r true).maxRp = ((r - 5 : Nat) : Rat) * 5000 ∧
      (calculateInfo r true).minRp
        = if r = 6 then 2000 else ((r - 6 : Nat) : Rat) * 5000 := by
  interval_cases r <;>
    norm_num [calculateInfo, negativeHonorRankCount]

/-- P-HON-5: on positive points up to the 65000 cap, the
points sit inside their own calculated band. Above the cap
the top band stays (60000, 65000] while the points run on. -/
theorem calculateRank_band_containment {q : Rat} (hq : 0 < q)
    (hcap : q ≤ 65000) :
    (calculateRank q).minRp ≤ q ∧ q ≤ (calculateRank q).maxRp := by
  have hne : q ≠ 0 := by linarith
  by_cases hs : q < 2000
  · rw [calculateRank_pos_small hq hs]
    exact ⟨hq.le, hs.le⟩
  · by_cases hm : q ≤ 60000
    · have hmid := rankOfPoints_pos_mid (by linarith) hm
      have hsnd := rankOfPoints_pos_snd hq
      have hpair : rankOfPoints q = (truncRatToNat (q / 5000) + 6, true) :=
        Prod.ext hmid hsnd
      rw [calculateRank_eq_calculateInfo hne, hpair]
      have hnn : (0 : Rat) ≤ q / 5000 :=
        div_nonneg (by linarith) (by norm_num)
      have ht12 : truncRatToNat (q / 5000) ≤ 12 :=
        truncRatToNat_le_of_lt hnn (by
          rw [div_lt_iff₀ (by norm_num : (0 : Rat) < 5000)]
          norm_num
          linarith)
      have hb := calculateInfo_band_pos (r := truncRatToNat (q / 5000) + 6)
        (by omega) (by omega)
      rw [hb.1, hb.2]
      have htb := truncRatToNat_bounds hnn
      have hk5 : ((truncRatToNat (q / 5000) + 6 - 5 : Nat) : Rat)
          = (truncRatToNat (q / 5000) : Rat) + 1 := by
        have he : truncRatToNat (q / 5000) + 6 - 5
            = truncRatToNat (q / 5000) + 1 := by omega
        rw [he]; push_cast; ring
      have hk6 : ((truncRatToNat (q / 5000) + 6 - 6 : Nat) : Rat)
          = (truncRatToNat (q / 5000) : Rat) := by
        have he : truncRatToNat (q / 5000) + 6 - 6
            = truncRatToNat (q / 5000) := by omega
        rw [he]
      rw [hk5]
      constructor
      · by_cases ht0 : truncRatToNat (q / 5000) + 6 = 6
        · rw [ite_eq_left ht0]; linarith
        · rw [ite_eq_right ht0, hk6]
          have h1 : (truncRatToNat (q / 5000) : Rat) * 5000 ≤ q := by
            have := mul_le_mul_of_nonneg_right htb.1
              (show (0 : Rat) ≤ 5000 by norm_num)
            rwa [div_mul_cancel₀ _ (by norm_num : (5000 : Rat) ≠ 0)] at this
          linarith
      · have h2 : q < ((truncRatToNat (q / 5000) : Rat) + 1) * 5000 := by
          have := mul_lt_mul_of_pos_right htb.2
            (show (0 : Rat) < 5000 by norm_num)
          rwa [div_mul_cancel₀ _ (by norm_num : (5000 : Rat) ≠ 0)] at this
        linarith
    · have hpair := rankOfPoints_pos_large (by linarith : 60000 < q)
      rw [calculateRank_eq_calculateInfo hne, hpair]
      have hb := calculateInfo_band_pos (r := 18) (by norm_num) (by norm_num)
      rw [hb.1, hb.2]
      norm_num
      constructor <;> linarith

/-- P-HON-5/9: the honor-bar denominator over calculated
bands is never zero — the `honorUpdate` doc obligation,
discharged by the rank census above. -/
theorem calculateRank_band_width_ne_zero (q : Rat) :
    (calculateRank q).maxRp - (calculateRank q).minRp ≠ 0 := by
  by_cases h : q = 0
  · subst h
    rw [calculateRank_zero, rankInfoInit_eq]
    norm_num
  · rw [calculateRank_eq_calculateInfo h]
    exact (calculateInfo_band_width_census _
      (by have := rankOfPoints_le_18 q; omega) _).1

/-! ## P-HON-6 DB duplicate agreement -/

/-- P-HON-6: the DB calculator's rank is the shared
`rankOfPoints` rank (its literal 15/4/19 constants are the
named counts). -/
theorem calculateRankDb_fst {q : Rat} (h : q ≠ 0) :
    (calculateRankDb q).1 = (rankOfPoints q).1 := by
  have hb : (q == 0) = false := by simp [h]
  simp [calculateRankDb, rankOfPoints, hb, negativeHonorRankCount,
    positiveHonorRankCount, honorRankCount]

/-- P-HON-6: away from zero the DB calculator returns the
shared rank with its stored-rank visual (byte 0 agrees
through `-(0 : Int) = 0`). -/
theorem calculateRankDb_eq_pair {q : Rat} (h : q ≠ 0) :
    calculateRankDb q
      = ((rankOfPoints q).1, visualOfRank (rankOfPoints q).1) := by
  have hb : (q == 0) = false := by simp [h]
  have h1 := calculateRankDb_fst h
  have hDb2 : (calculateRankDb q).2
      = if (calculateRankDb q).1 > 4
        then ((calculateRankDb q).1 : Int) - 4
        else -((calculateRankDb q).1 : Int) := by
    simp [calculateRankDb, hb]
  apply Prod.ext h1
  rw [hDb2, h1]
  by_cases hr0 : (rankOfPoints q).1 = 0
  · rw [hr0, visualOfRank_zero, ite_eq_right (by norm_num : ¬ (0 > 4))]
    norm_num
  · by_cases hr4 : (rankOfPoints q).1 > 4
    · rw [visualOfRank_of_gt_four hr4, ite_eq_left hr4]
    · rw [visualOfRank_of_pos_le_four hr0 (by omega), ite_eq_right hr4]

/-- P-HON-6 centerpiece: the DB-side lockstep duplicate
agrees with the entity calculator on every input. This is
the theorem-slice obligation the model slice recorded; the
two definitions stay independent, as in Rust. -/
theorem calculateRankDb_eq_calculateRank (q : Rat) :
    calculateRankDb q
      = ((calculateRank q).rank, (calculateRank q).visualRank) := by
  by_cases h : q = 0
  · subst h
    simp [calculateRankDb, calculateRank_zero, rankInfoInit_eq]
  · rw [calculateRankDb_eq_pair h, calculateRank_visual_eq q,
      calculateRank_rank_of_ne_zero h]

/-! ## P-HON-21 level RP cap
(EXC-HON-11 range scope: levels are unbounded `Nat` here;
the bands agree with both implementations on every client
level.) -/

/-- P-HON-21 band equation: levels to 29. -/
theorem maximumRpAtLevel_of_le_29 {l : Nat} (h : l ≤ 29) :
    maximumRpAtLevel l = 6500 := by
  unfold maximumRpAtLevel
  rw [ite_eq_left h]

/-- P-HON-21 band equation: levels 30..35. -/
theorem maximumRpAtLevel_band_30_35 {l : Nat} (h1 : 29 < l) (h2 : l ≤ 35) :
    maximumRpAtLevel l = 7150 + 975 * ((l : Rat) - 30) := by
  unfold maximumRpAtLevel
  rw [ite_eq_right (by omega), ite_eq_left h2]

/-- P-HON-21 band equation: levels 36..39. -/
theorem maximumRpAtLevel_band_36_39 {l : Nat} (h1 : 35 < l) (h2 : l ≤ 39) :
    maximumRpAtLevel l = 12025 + 1300 * ((l : Rat) - 35) := by
  unfold maximumRpAtLevel
  rw [ite_eq_right (by omega), ite_eq_right (by omega), ite_eq_left h2]

/-- P-HON-21 band equation: levels 40..43. -/
theorem maximumRpAtLevel_band_40_43 {l : Nat} (h1 : 39 < l) (h2 : l ≤ 43) :
    maximumRpAtLevel l = 17225 + 1625 * ((l : Rat) - 39) := by
  unfold maximumRpAtLevel
  rw [ite_eq_right (by omega), ite_eq_right (by omega),
    ite_eq_right (by omega), ite_eq_left h2]

/-- P-HON-21 band equation: levels 44..52. -/
theorem maximumRpAtLevel_band_44_52 {l : Nat} (h1 : 43 < l) (h2 : l ≤ 52) :
    maximumRpAtLevel l = 23725 + 2275 * ((l : Rat) - 43) := by
  unfold maximumRpAtLevel
  rw [ite_eq_right (by omega), ite_eq_right (by omega),
    ite_eq_right (by omega), ite_eq_right (by omega), ite_eq_left h2]

/-- P-HON-21 band equation: levels 53..60. -/
theorem maximumRpAtLevel_band_53_60 {l : Nat} (h1 : 52 < l) (h2 : l ≤ 60) :
    maximumRpAtLevel l = 44200 + 2600 * ((l : Rat) - 52) := by
  unfold maximumRpAtLevel
  rw [ite_eq_right (by omega), ite_eq_right (by omega),
    ite_eq_right (by omega), ite_eq_right (by omega),
    ite_eq_right (by omega), ite_eq_left h2]

/-- P-HON-21 band equation: above level 60. -/
theorem maximumRpAtLevel_of_gt_60 {l : Nat} (h : 60 < l) :
    maximumRpAtLevel l = 65000 := by
  unfold maximumRpAtLevel
  rw [ite_eq_right (by omega), ite_eq_right (by omega),
    ite_eq_right (by omega), ite_eq_right (by omega),
    ite_eq_right (by omega), ite_eq_right (by omega)]

/-- P-HON-21: level 60 and above all cap at 65000 (the
53..60 band lands exactly on the flat cap). -/
theorem maximumRpAtLevel_of_ge_60 {l : Nat} (h : 60 ≤ l) :
    maximumRpAtLevel l = 65000 := by
  by_cases h60 : l = 60
  · subst h60
    norm_num [maximumRpAtLevel]
  · exact maximumRpAtLevel_of_gt_60 (by omega)

/-- P-HON-21 threshold pins at every band edge, by
computation. The joins at 35/39/43/52/60 are continuous;
29 to 30 steps from 6500 to 7150. -/
theorem maximumRpAtLevel_threshold_pins :
    maximumRpAtLevel 0 = 6500 ∧ maximumRpAtLevel 29 = 6500 ∧
      maximumRpAtLevel 30 = 7150 ∧ maximumRpAtLevel 35 = 12025 ∧
        maximumRpAtLevel 36 = 13325 ∧ maximumRpAtLevel 39 = 17225 ∧
          maximumRpAtLevel 40 = 18850 ∧ maximumRpAtLevel 43 = 23725 ∧
            maximumRpAtLevel 44 = 26000 ∧ maximumRpAtLevel 52 = 44200 ∧
              maximumRpAtLevel 53 = 46800 ∧ maximumRpAtLevel 60 = 65000 ∧
                maximumRpAtLevel 61 = 65000 := by
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_⟩ <;>
    norm_num [maximumRpAtLevel]

/-- P-HON-21 one-step monotonicity. Below 60 this is a
finite check; at and above 60 both sides are the flat cap. -/
theorem maximumRpAtLevel_le_succ (n : Nat) :
    maximumRpAtLevel n ≤ maximumRpAtLevel (n + 1) := by
  by_cases h : n < 60
  · interval_cases n <;> norm_num [maximumRpAtLevel]
  · rw [maximumRpAtLevel_of_ge_60 (by omega : 60 ≤ n),
      maximumRpAtLevel_of_ge_60 (by omega : 60 ≤ n + 1)]

/-- P-HON-21 monotonicity: higher levels never cap lower. -/
theorem maximumRpAtLevel_mono {a b : Nat} (h : a ≤ b) :
    maximumRpAtLevel a ≤ maximumRpAtLevel b :=
  monotoneRat_of_le_succ maximumRpAtLevel maximumRpAtLevel_le_succ h

/-- P-HON-21 bounds: every cap lies in `[6500, 65000]`. -/
theorem maximumRpAtLevel_bounds (l : Nat) :
    6500 ≤ maximumRpAtLevel l ∧ maximumRpAtLevel l ≤ 65000 := by
  constructor
  · have h0 : maximumRpAtLevel 0 = 6500 :=
      maximumRpAtLevel_of_le_29 (by norm_num)
    have hm := maximumRpAtLevel_mono (Nat.zero_le l)
    linarith
  · by_cases h : l ≤ 60
    · have hm := maximumRpAtLevel_mono h
      rw [maximumRpAtLevel_of_ge_60 (by norm_num : 60 ≤ 60)] at hm
      exact hm
    · rw [maximumRpAtLevel_of_ge_60 (by omega : 60 ≤ l)]

/-! ## P-HON-9 `honorUpdate` field assembly -/

/-- P-HON-9: the update returns the freshly calculated rank. -/
theorem honorUpdate_rank (d : HonorPlayerData) (today weekBegin : Nat) :
    (honorUpdate d today weekBegin).2.1 = calculateRank d.rankPoints := rfl

/-- P-HON-9: the rank byte is the calculated rank. -/
theorem honorUpdate_rankByte (d : HonorPlayerData) (today weekBegin : Nat) :
    (honorUpdate d today weekBegin).2.2.rankByte
      = (calculateRank d.rankPoints).rank := rfl

/-- P-HON-9, EXC-HON-6 (`u16` clamp): today HK/DK fields
clamp at 65535 where C++ writes through a `u16` setter and
wraps — modeled as the Rust clamp, never closed. -/
theorem honorUpdate_today_clamps (d : HonorPlayerData)
    (today weekBegin : Nat) :
    (honorUpdate d today weekBegin).2.2.todayHk16
        = min (honorTotals d.rows d.storedHk d.storedDk today
            weekBegin).todayHk 65535 ∧
      (honorUpdate d today weekBegin).2.2.todayDk16
        = min (honorTotals d.rows d.storedHk d.storedDk today
            weekBegin).todayDk 65535 ∧
      (honorUpdate d today weekBegin).2.2.todayHk16 ≤ 65535 ∧
        (honorUpdate d today weekBegin).2.2.todayDk16 ≤ 65535 :=
  ⟨rfl, rfl, min_le_right _ _, min_le_right _ _⟩

/-- P-HON-9: the honor bar is a byte. -/
theorem honorUpdate_honorBar_le (d : HonorPlayerData)
    (today weekBegin : Nat) :
    (honorUpdate d today weekBegin).2.2.honorBar ≤ 255 :=
  saturateU8_le _

/-- P-HON-9: the bar fraction's denominator at its use site
is the calculated band width, proven nonzero above. -/
theorem honorUpdate_bar_denominator (d : HonorPlayerData) :
    (calculateRank d.rankPoints).maxRp
        - (calculateRank d.rankPoints).minRp ≠ 0 :=
  calculateRank_band_width_ne_zero _

/-- P-HON-9: lifetime fields are the totals' lifetime counts. -/
theorem honorUpdate_lifetime (d : HonorPlayerData) (today weekBegin : Nat) :
    (honorUpdate d today weekBegin).2.2.lifetimeHonorableKills
        = (honorTotals d.rows d.storedHk d.storedDk today
            weekBegin).totalHk ∧
      (honorUpdate d today weekBegin).2.2.lifetimeDishonorableKills
        = (honorTotals d.rows d.storedHk d.storedDk today
            weekBegin).totalDk :=
  ⟨rfl, rfl⟩

/-- P-HON-9: yesterday/week kill fields pass the totals through. -/
theorem honorUpdate_kill_fields (d : HonorPlayerData)
    (today weekBegin : Nat) :
    (honorUpdate d today weekBegin).2.2.yesterdayKills
        = (honorTotals d.rows d.storedHk d.storedDk today
            weekBegin).yesterdayKills ∧
      (honorUpdate d today weekBegin).2.2.thisWeekKills
        = (honorTotals d.rows d.storedHk d.storedDk today
            weekBegin).thisWeekKills :=
  ⟨rfl, rfl⟩

/-- P-HON-9: contribution fields truncate positive CP, else 0. -/
theorem honorUpdate_contribution_fields (d : HonorPlayerData)
    (today weekBegin : Nat) :
    (honorUpdate d today weekBegin).2.2.yesterdayContribution
        = (if (honorTotals d.rows d.storedHk d.storedDk today
              weekBegin).yesterdayCp > 0
          then truncRatToNat (honorTotals d.rows d.storedHk d.storedDk
              today weekBegin).yesterdayCp
          else 0) ∧
      (honorUpdate d today weekBegin).2.2.thisWeekContribution
        = (if (honorTotals d.rows d.storedHk d.storedDk today
              weekBegin).thisWeekCp > 0
          then truncRatToNat (honorTotals d.rows d.storedHk d.storedDk
              today weekBegin).thisWeekCp
          else 0) ∧
      (honorUpdate d today weekBegin).2.2.lastWeekContribution
        = (if d.lastWeekCp > 0 then truncRatToNat d.lastWeekCp else 0) :=
  ⟨rfl, rfl, rfl⟩

/-- P-HON-9: last-week stored scalars pass through. -/
theorem honorUpdate_lastWeek (d : HonorPlayerData) (today weekBegin : Nat) :
    (honorUpdate d today weekBegin).2.2.lastWeekKills = d.lastWeekHk ∧
      (honorUpdate d today weekBegin).2.2.lastWeekRank = d.standing :=
  ⟨rfl, rfl⟩

/-- P-HON-9: the returned data keeps rows, rank points, and
the stored bases; only the cached totals and the highest
rank move. -/
theorem honorUpdate_data (d : HonorPlayerData) (today weekBegin : Nat) :
    (honorUpdate d today weekBegin).1.rows = d.rows ∧
      (honorUpdate d today weekBegin).1.rankPoints = d.rankPoints ∧
        (honorUpdate d today weekBegin).1.storedHk = d.storedHk ∧
          (honorUpdate d today weekBegin).1.storedDk = d.storedDk ∧
            (honorUpdate d today weekBegin).1.totalHk
              = (honorTotals d.rows d.storedHk d.storedDk today
                  weekBegin).totalHk ∧
            (honorUpdate d today weekBegin).1.totalDk
              = (honorTotals d.rows d.storedHk d.storedDk today
                  weekBegin).totalDk :=
  ⟨rfl, rfl, rfl, rfl, rfl, rfl⟩

/-- P-HON-9: the highest rank rises on a strictly greater
positive visual. -/
theorem honorUpdate_highest_of_gt (d : HonorPlayerData)
    (h1 : (calculateRank d.rankPoints).visualRank > 0)
    (h2 : (calculateRank d.rankPoints).visualRank
        > (highestRankInfo d.highestRank).visualRank)
    (today weekBegin : Nat) :
    (honorUpdate d today weekBegin).1.highestRank
      = (calculateRank d.rankPoints).rank := by
  simp [honorUpdate, h1, h2]

/-- P-HON-9: otherwise the highest rank stands. -/
theorem honorUpdate_highest_of_not (d : HonorPlayerData)
    (h : ¬ ((calculateRank d.rankPoints).visualRank > 0 ∧
        (calculateRank d.rankPoints).visualRank
          > (highestRankInfo d.highestRank).visualRank))
    (today weekBegin : Nat) :
    (honorUpdate d today weekBegin).1.highestRank = d.highestRank := by
  simp [honorUpdate, h]

/-- P-HON-9: the highest-rank visual never decreases. -/
theorem honorUpdate_highest_visual_mono (d : HonorPlayerData)
    (today weekBegin : Nat) :
    (highestRankInfo (honorUpdate d today weekBegin).1.highestRank).visualRank
      ≥ (highestRankInfo d.highestRank).visualRank := by
  by_cases h : (calculateRank d.rankPoints).visualRank > 0 ∧
      (calculateRank d.rankPoints).visualRank
        > (highestRankInfo d.highestRank).visualRank
  · rw [honorUpdate_highest_of_gt d h.1 h.2, highestRankInfo_visual,
      ← calculateRank_visual_eq d.rankPoints]
    exact h.2.le
  · rw [honorUpdate_highest_of_not d h]

/-! ## P-HON-7 `honorAddPlayer` composition -/

/-- P-HON-7: zero CP yields no composition. -/
theorem honorAddPlayer_none_of_cp_zero (d : HonorPlayerData)
    (present : Bool) (kind oc day weekBegin : Nat)
    (rv : CpVictimSource) (cv : CreditVictim) :
    honorAddPlayer d present 0 kind oc rv cv day weekBegin = none := by
  simp [honorAddPlayer]

/-- P-HON-7: a missing player yields no composition. -/
theorem honorAddPlayer_none_of_not_present (d : HonorPlayerData) (cp : Rat)
    (kind oc day weekBegin : Nat) (rv : CpVictimSource)
    (cv : CreditVictim) :
    honorAddPlayer d false cp kind oc rv cv day weekBegin = none := by
  by_cases hc : cp = 0
  · subst hc
    simp [honorAddPlayer]
  · have hb : (cp == 0) = false := by simp [hc]
    simp [honorAddPlayer, hb]

/-- P-HON-7: an accepted add composes record, credit, and
refresh in that order. -/
theorem honorAddPlayer_some {cp : Rat} (hcp : cp ≠ 0) (d : HonorPlayerData)
    (kind oc day weekBegin : Nat) (rv : CpVictimSource)
    (cv : CreditVictim) :
    honorAddPlayer d true cp kind oc rv cv day weekBegin =
      some ((honorUpdate (honorAdd d cp kind (cpRowVictim oc rv).1
              (cpRowVictim oc rv).2 day).2 day weekBegin).1,
        pvpCredit (if kind == honorTypeDishonorable then -cp else cp) cv,
        (honorUpdate (honorAdd d cp kind (cpRowVictim oc rv).1
              (cpRowVictim oc rv).2 day).2 day weekBegin).2.1,
        (honorUpdate (honorAdd d cp kind (cpRowVictim oc rv).1
              (cpRowVictim oc rv).2 day).2 day weekBegin).2.2) := by
  have hb : (cp == 0) = false := by simp [hcp]
  have hadded := honorAdd_accept hcp d kind (cpRowVictim oc rv).1
    (cpRowVictim oc rv).2 day
  simp [honorAddPlayer, hb, hadded]

/-- P-HON-7/8: the dishonorable credit carries the negated
CP, truncated. -/
theorem honorAddPlayer_credit_dishonorable {cp : Rat} (hcp : cp ≠ 0)
    (d : HonorPlayerData) (oc day weekBegin : Nat) (rv : CpVictimSource)
    (cv : CreditVictim) :
    ∃ x, honorAddPlayer d true cp honorTypeDishonorable oc rv cv day
        weekBegin = some x ∧ x.2.1.honor = truncRatToInt (-cp) := by
  rw [honorAddPlayer_some hcp]
  exact ⟨_, rfl, by simp [pvpCredit_honor]⟩

/-- P-HON-7/8: any other kind credits its CP, truncated. -/
theorem honorAddPlayer_credit_not_dishonorable {cp : Rat} (hcp : cp ≠ 0)
    (d : HonorPlayerData) {kind : Nat}
    (hk : kind ≠ honorTypeDishonorable) (oc day weekBegin : Nat)
    (rv : CpVictimSource) (cv : CreditVictim) :
    ∃ x, honorAddPlayer d true cp kind oc rv cv day weekBegin = some x ∧
      x.2.1.honor = truncRatToInt cp := by
  rw [honorAddPlayer_some hcp]
  have hk' : (kind == honorTypeDishonorable) = false := by simp [hk]
  exact ⟨_, rfl, by simp [pvpCredit_honor, hk']⟩

/-! ## P-HON-1 patch constants and rank exponent inputs -/

/-- Patch-number constants (108=6, 110=8, 112=10). -/
theorem wowPatch_values :
    wowPatch108 = 6 ∧ wowPatch110 = 8 ∧ wowPatch112 = 10 :=
  ⟨rfl, rfl, rfl⟩

/-- The `u32` victim rank is the rank itself on the
non-negative in-range inputs. -/
theorem victimRankU32_of_nonneg {v : Int} (h0 : 0 ≤ v)
    (h1 : v < 4294967296) :
    victimRankU32 v = v.toNat := by
  unfold victimRankU32
  rw [Int.emod_eq_of_lt h0 h1]

/-- The `u32` victim rank stays below `2^32`. -/
theorem victimRankU32_lt (v : Int) : victimRankU32 v < 4294967296 := by
  unfold victimRankU32
  have h1 := Int.emod_nonneg v (show (4294967296 : Int) ≠ 0 by norm_num)
  have h2 := Int.emod_lt_of_pos v (show (0 : Int) < 4294967296 by norm_num)
  omega

/-- Negative visual ranks wrap near `2^32` — the exact
reinterpretation both implementations perform. -/
theorem victimRankU32_neg_pins :
    victimRankU32 (-1) = 4294967295 ∧ victimRankU32 (-4) = 4294967292 := by
  exact ⟨by decide, by decide⟩

/-- The exponent argument is the fixed scale times the
`u32` rank. -/
theorem rankExpArg_eq (v : Int) :
    rankExpArg v = (5331 / 100000 : Rat) * (victimRankU32 v : Rat) := rfl

/-- Rank 0 has exponent argument 0. -/
theorem rankExpArg_zero : rankExpArg 0 = 0 := by
  norm_num [rankExpArg, victimRankU32]

/-- The exponent argument is never negative (the factor
itself stays an oracle input; no property of `exp` is used
here). -/
theorem rankExpArg_nonneg (v : Int) : 0 ≤ rankExpArg v := by
  unfold rankExpArg
  exact mul_nonneg (by norm_num) (Nat.cast_nonneg _)

/-- Rank-1 exponent argument pin. -/
theorem rankExpArg_one : rankExpArg 1 = 5331 / 100000 := by
  norm_num [rankExpArg, victimRankU32]

/-- A rank -1 victim's exponent argument is the wrapped
huge value — the overflow both implementations feed to
`exp`, pinned here as an argument value only. -/
theorem rankExpArg_neg_one_pin :
    rankExpArg (-1) = 4579294129929 / 20000 := by
  norm_num [rankExpArg, victimRankU32]

/-! ## P-HON-1 same-victim diminishing
(EXC-HON-20 covers the `f64`/`float` division edges of this
factor; the results here are exact-`Rat` statements.) -/

/-- The penalty step count is 10 from patch 1.12 on. -/
theorem sameVictimPenaltySteps_of_ge {p : Nat} (h : wowPatch112 ≤ p)
    (a : Bool) :
    sameVictimPenaltySteps p a = 10 := by
  cases a <;> simp [sameVictimPenaltySteps, wowPatch112, show 10 ≤ p from h]

/-- The penalty step count is 10 without accurate rewards. -/
theorem sameVictimPenaltySteps_of_not_accurate (p : Nat) :
    sameVictimPenaltySteps p false = 10 := by
  simp [sameVictimPenaltySteps]

/-- The penalty step count is 4 on early accurate patches. -/
theorem sameVictimPenaltySteps_of_lt_accurate {p : Nat} (h : p < wowPatch112) :
    sameVictimPenaltySteps p true = 4 := by
  simp [sameVictimPenaltySteps, wowPatch112, show p < 10 from h]

/-- The penalty step count takes only the values 10 and 4. -/
theorem sameVictimPenaltySteps_or (p : Nat) (a : Bool) :
    sameVictimPenaltySteps p a = 10 ∨ sameVictimPenaltySteps p a = 4 := by
  unfold sameVictimPenaltySteps
  split_ifs
  · exact Or.inl rfl
  · exact Or.inr rfl

/-- The penalty step count is positive. -/
theorem sameVictimPenaltySteps_pos (p : Nat) (a : Bool) :
    0 < sameVictimPenaltySteps p a := by
  rcases sameVictimPenaltySteps_or p a with h | h <;> omega

/-- Same-victim factor at or past the step count is 0. -/
theorem sameVictimFactor_of_ge {p k : Nat} {a : Bool}
    (h : sameVictimPenaltySteps p a ≤ k) :
    sameVictimFactor p a k = 0 := by
  simp [sameVictimFactor, h]

/-- Same-victim factor below the step count is the linear
falloff. -/
theorem sameVictimFactor_of_lt {p k : Nat} {a : Bool}
    (h : k < sameVictimPenaltySteps p a) :
    sameVictimFactor p a k
      = 1 - (k : Rat) / (sameVictimPenaltySteps p a : Rat) := by
  simp [sameVictimFactor, show ¬ k ≥ sameVictimPenaltySteps p a by omega]

/-- A first kill of this victim today is undiminished. -/
theorem sameVictimFactor_zero_kills (p : Nat) (a : Bool) :
    sameVictimFactor p a 0 = 1 := by
  rw [sameVictimFactor_of_lt (sameVictimPenaltySteps_pos p a)]
  norm_num

/-- The same-victim factor lies in `[0, 1]`. -/
theorem sameVictimFactor_bounds (p k : Nat) (a : Bool) :
    0 ≤ sameVictimFactor p a k ∧ sameVictimFactor p a k ≤ 1 := by
  by_cases h : sameVictimPenaltySteps p a ≤ k
  · rw [sameVictimFactor_of_ge h]
    norm_num
  · have hlt : k < sameVictimPenaltySteps p a := by omega
    rw [sameVictimFactor_of_lt hlt]
    have hs : (0 : Rat) < (sameVictimPenaltySteps p a : Rat) := by
      exact_mod_cast sameVictimPenaltySteps_pos p a
    have hk : (k : Rat) < (sameVictimPenaltySteps p a : Rat) := by
      exact_mod_cast hlt
    have hdiv_lt : (k : Rat) / (sameVictimPenaltySteps p a : Rat) < 1 := by
      rw [div_lt_iff₀ hs]
      linarith
    have hdiv_nn : (0 : Rat) ≤ (k : Rat) / (sameVictimPenaltySteps p a : Rat) :=
      div_nonneg (Nat.cast_nonneg _) hs.le
    constructor <;> linarith

/-- Below the step count the factor is strictly positive. -/
theorem sameVictimFactor_pos_of_lt {p k : Nat} {a : Bool}
    (h : k < sameVictimPenaltySteps p a) :
    0 < sameVictimFactor p a k := by
  rw [sameVictimFactor_of_lt h]
  have hs : (0 : Rat) < (sameVictimPenaltySteps p a : Rat) := by
    exact_mod_cast sameVictimPenaltySteps_pos p a
  have hk : (k : Rat) < (sameVictimPenaltySteps p a : Rat) := by
    exact_mod_cast h
  have hdiv_lt : (k : Rat) / (sameVictimPenaltySteps p a : Rat) < 1 := by
    rw [div_lt_iff₀ hs]
    linarith
  linarith

/-- The same-victim factor is 0 exactly at or past the
step count. -/
theorem sameVictimFactor_eq_zero_iff (p k : Nat) (a : Bool) :
    sameVictimFactor p a k = 0 ↔ sameVictimPenaltySteps p a ≤ k := by
  constructor
  · intro hz
    by_contra hcon
    have hlt : k < sameVictimPenaltySteps p a := by omega
    have hpos := sameVictimFactor_pos_of_lt hlt
    rw [hz] at hpos
    exact lt_irrefl (0 : Rat) hpos
  · exact sameVictimFactor_of_ge

/-- More kills of the same victim never raise the factor. -/
theorem sameVictimFactor_antitone {k1 k2 : Nat} (h : k1 ≤ k2)
    (p : Nat) (a : Bool) :
    sameVictimFactor p a k2 ≤ sameVictimFactor p a k1 := by
  by_cases h2 : sameVictimPenaltySteps p a ≤ k2
  · rw [sameVictimFactor_of_ge h2]
    exact (sameVictimFactor_bounds p k1 a).1
  · have hlt2 : k2 < sameVictimPenaltySteps p a := by omega
    have hlt1 : k1 < sameVictimPenaltySteps p a := by omega
    rw [sameVictimFactor_of_lt hlt1, sameVictimFactor_of_lt hlt2]
    have hs : (0 : Rat) ≤ (sameVictimPenaltySteps p a : Rat) := by
      exact_mod_cast Nat.zero_le _
    have hcast : (k1 : Rat) ≤ (k2 : Rat) := by exact_mod_cast h
    have hd := div_le_div_of_nonneg_right hcast hs
    linarith

/-- Same-victim boundary pins on both step counts. -/
theorem sameVictimFactor_pins :
    sameVictimFactor 10 true 1 = 9 / 10 ∧
      sameVictimFactor 10 true 9 = 1 / 10 ∧
        sameVictimFactor 10 true 10 = 0 ∧
          sameVictimFactor 5 true 1 = 3 / 4 ∧
            sameVictimFactor 5 true 3 = 1 / 4 ∧
              sameVictimFactor 5 true 4 = 0 ∧
                sameVictimFactor 5 false 9 = 1 / 10 := by
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_, ?_⟩ <;>
    norm_num [sameVictimFactor, sameVictimPenaltySteps, wowPatch112]

/-! ## P-HON-1 killer-level coefficients
(EXC-HON-11 range scope as at the RP cap.) -/

/-- Coefficient band equation: level 60 and above. -/
theorem levelCoeff_of_ge_60 {l : Nat} (h : l ≥ 60) :
    levelCoeff l = 1 := by
  unfold levelCoeff
  rw [ite_eq_left h]

/-- Coefficient band equation: levels 50..59. -/
theorem levelCoeff_band_50_59 {l : Nat} (h1 : l ≥ 50) (h2 : l < 60) :
    levelCoeff l = 1909 / 2000 := by
  unfold levelCoeff
  rw [ite_eq_right (by omega), ite_eq_left h1]

/-- Coefficient band equation: levels 40..49. -/
theorem levelCoeff_band_40_49 {l : Nat} (h1 : l ≥ 40) (h2 : l < 50) :
    levelCoeff l = 5707 / 10000 := by
  unfold levelCoeff
  rw [ite_eq_right (by omega), ite_eq_right (by omega), ite_eq_left h1]

/-- Coefficient band equation: levels 30..39. -/
theorem levelCoeff_band_30_39 {l : Nat} (h1 : l ≥ 30) (h2 : l < 40) :
    levelCoeff l = 1717 / 5000 := by
  unfold levelCoeff
  rw [ite_eq_right (by omega), ite_eq_right (by omega),
    ite_eq_right (by omega), ite_eq_left h1]

/-- Coefficient band equation: levels 20..29. -/
theorem levelCoeff_band_20_29 {l : Nat} (h1 : l ≥ 20) (h2 : l < 30) :
    levelCoeff l = 207 / 1000 := by
  unfold levelCoeff
  rw [ite_eq_right (by omega), ite_eq_right (by omega),
    ite_eq_right (by omega), ite_eq_right (by omega), ite_eq_left h1]

/-- Coefficient band equation: below level 20 (the catch-all
both implementations repeat). -/
theorem levelCoeff_of_lt_20 {l : Nat} (h : l < 20) :
    levelCoeff l = 303 / 2500 := by
  unfold levelCoeff
  rw [ite_eq_right (by omega), ite_eq_right (by omega),
    ite_eq_right (by omega), ite_eq_right (by omega),
    ite_eq_right (by omega)]

/-- Coefficient bounds: every band lies in `[303/2500, 1]`. -/
theorem levelCoeff_bounds (l : Nat) :
    303 / 2500 ≤ levelCoeff l ∧ levelCoeff l ≤ 1 := by
  unfold levelCoeff
  split_ifs <;> constructor <;> norm_num

/-- The coefficient is always positive. -/
theorem levelCoeff_pos (l : Nat) : 0 < levelCoeff l := by
  have h := (levelCoeff_bounds l).1
  linarith

/-- Coefficient threshold pins at every band edge. -/
theorem levelCoeff_threshold_pins :
    levelCoeff 19 = 303 / 2500 ∧ levelCoeff 20 = 207 / 1000 ∧
      levelCoeff 29 = 207 / 1000 ∧ levelCoeff 30 = 1717 / 5000 ∧
        levelCoeff 39 = 1717 / 5000 ∧ levelCoeff 40 = 5707 / 10000 ∧
          levelCoeff 49 = 5707 / 10000 ∧ levelCoeff 50 = 1909 / 2000 ∧
            levelCoeff 59 = 1909 / 2000 ∧ levelCoeff 60 = 1 := by
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_⟩ <;>
    norm_num [levelCoeff]

/-- Coefficient one-step monotonicity. -/
theorem levelCoeff_le_succ (n : Nat) :
    levelCoeff n ≤ levelCoeff (n + 1) := by
  by_cases h : n < 60
  · interval_cases n <;> norm_num [levelCoeff]
  · rw [levelCoeff_of_ge_60 (by omega), levelCoeff_of_ge_60 (by omega)]

/-- Coefficients never decrease with killer level. -/
theorem levelCoeff_mono {a b : Nat} (h : a ≤ b) :
    levelCoeff a ≤ levelCoeff b :=
  monotoneRat_of_le_succ levelCoeff levelCoeff_le_succ h

/-! ## P-HON-1 exponential base factor -/

/-- The pre-1.8 accurate-rewards base is 157.4. -/
theorem expFactor_old {p : Nat} (h : p < wowPatch108) :
    expFactor p true = 787 / 5 := by
  simp [expFactor, wowPatch108, show p < 6 from h]

/-- From patch 1.8 on the base is 188.3. -/
theorem expFactor_new_patch {p : Nat} (h : wowPatch108 ≤ p) (a : Bool) :
    expFactor p a = 1883 / 10 := by
  have h6 : ¬ p < 6 := by
    have h' : 6 ≤ p := h
    omega
  cases a <;> simp [expFactor, wowPatch108, h6]

/-- Without accurate rewards the base is 188.3 at any patch. -/
theorem expFactor_new_inaccurate (p : Nat) :
    expFactor p false = 1883 / 10 := by
  simp [expFactor]

/-- The base factor lies in `[787/5, 1883/10]`. -/
theorem expFactor_bounds (p : Nat) (a : Bool) :
    787 / 5 ≤ expFactor p a ∧ expFactor p a ≤ 1883 / 10 := by
  cases a with
  | false =>
      rw [expFactor_new_inaccurate]
      constructor <;> norm_num
  | true =>
      by_cases h : p < wowPatch108
      · rw [expFactor_old h]
        constructor <;> norm_num
      · rw [expFactor_new_patch (by omega : wowPatch108 ≤ p)]
        constructor <;> norm_num

/-- The base factor is positive. -/
theorem expFactor_pos (p : Nat) (a : Bool) : 0 < expFactor p a := by
  have h := (expFactor_bounds p a).1
  linarith

/-! ## P-HON-1 full honor gain
(EXC-HON-20 covers the mixed-precision product edges; these
are exact-`Rat` statements over the oracle rank factor.) -/

/-- The non-difference prefactor of the gain is
non-negative for a non-negative rank factor. -/
theorem honorGainFull_prefactor_nonneg (p : Nat) (a : Bool) (k : Nat)
    {rf : Rat} (hrf : 0 ≤ rf) (kills : Nat) :
    0 ≤ levelCoeff k * sameVictimFactor p a kills * (expFactor p a * rf) :=
  mul_nonneg (mul_nonneg (levelCoeff_pos k).le
    (sameVictimFactor_bounds p kills a).1)
    (mul_nonneg (expFactor_pos p a).le hrf)

/-- EXC-HON-3 (group-size-0 divisor): the modeled Rust
`max(1)` makes group size 0 pay exactly the group-size-1
gain, where the C++ wrapper returns 0 first — pinned here
against the wrapper zero below, never closed. -/
theorem honorGainFull_group_zero (p : Nat) (a : Bool) (k v : Nat)
    (rf : Rat) (kills : Nat) :
    honorGainFull p a k v rf kills 0
      = honorGainFull p a k v rf kills 1 := by
  simp [honorGainFull]

/-- At or past the diminishing count the gain is 0. -/
theorem honorGainFull_eq_zero_of_kills_ge {p kills : Nat} {a : Bool}
    (h : sameVictimPenaltySteps p a ≤ kills) (k v gs : Nat) (rf : Rat) :
    honorGainFull p a k v rf kills gs = 0 := by
  simp [honorGainFull, sameVictimFactor_of_ge h]

/-- A gray victim gives no honor, through the shared XP-3
factor (proven at `baseGainLevelFactor_eq_zero_of_le_gray`). -/
theorem honorGainFull_eq_zero_of_gray (p : Nat) (a : Bool) {k v : Nat}
    (h1 : v < k) (h2 : v ≤ grayLevel k) (rf : Rat) (kills gs : Nat) :
    honorGainFull p a k v rf kills gs = 0 := by
  simp [honorGainFull, baseGainLevelFactor_eq_zero_of_le_gray h1 h2]

/-- A zero rank factor gives no honor. -/
theorem honorGainFull_eq_zero_of_rankFactor_zero (p : Nat) (a : Bool)
    (k v kills gs : Nat) :
    honorGainFull p a k v 0 kills gs = 0 := by
  simp [honorGainFull]

/-- On the client level range with a non-negative rank
factor, the gain is non-negative. -/
theorem honorGainFull_nonneg (p : Nat) (a : Bool) {k : Nat} (hk : k < 61)
    (v : Nat) {rf : Rat} (hrf : 0 ≤ rf) (kills gs : Nat) :
    0 ≤ honorGainFull p a k v rf kills gs := by
  unfold honorGainFull
  exact div_nonneg
    (mul_nonneg (honorGainFull_prefactor_nonneg p a k hrf kills)
      (baseGainLevelFactor_nonneg hk v))
    (le_trans (by norm_num : (0 : Rat) ≤ 1) (le_max_right _ _))

/-- Raising the victim level never lowers the gain, by
composition with XP-3 victim monotonicity. -/
theorem honorGainFull_mono_victim (p : Nat) (a : Bool) {k : Nat}
    (hk : k < 61) {rf : Rat} (hrf : 0 ≤ rf) (kills gs : Nat)
    {v1 v2 : Nat} (h : v1 ≤ v2) :
    honorGainFull p a k v1 rf kills gs
      ≤ honorGainFull p a k v2 rf kills gs := by
  unfold honorGainFull
  exact div_le_div_of_nonneg_right
    (mul_le_mul_of_nonneg_left (baseGainLevelFactor_mono_victim hk h)
      (honorGainFull_prefactor_nonneg p a k hrf kills))
    (le_trans (by norm_num : (0 : Rat) ≤ 1) (le_max_right _ _))

/-- More same-victim kills never raise the gain. -/
theorem honorGainFull_antitone_kills (p : Nat) (a : Bool) {k : Nat}
    (hk : k < 61) (v : Nat) {rf : Rat} (hrf : 0 ≤ rf)
    {k1 k2 : Nat} (h : k1 ≤ k2) (gs : Nat) :
    honorGainFull p a k v rf k2 gs ≤ honorGainFull p a k v rf k1 gs := by
  unfold honorGainFull
  have hs : sameVictimFactor p a k2 ≤ sameVictimFactor p a k1 :=
    sameVictimFactor_antitone h p a
  have hd : 0 ≤ baseGainLevelFactor k v := baseGainLevelFactor_nonneg hk v
  have he : 0 ≤ expFactor p a * rf :=
    mul_nonneg (expFactor_pos p a).le hrf
  have h1 : levelCoeff k * sameVictimFactor p a k2
      ≤ levelCoeff k * sameVictimFactor p a k1 :=
    mul_le_mul_of_nonneg_left hs (levelCoeff_pos k).le
  have h2 : levelCoeff k * sameVictimFactor p a k2 * (expFactor p a * rf)
      ≤ levelCoeff k * sameVictimFactor p a k1 * (expFactor p a * rf) :=
    mul_le_mul_of_nonneg_right h1 he
  have h3 : levelCoeff k * sameVictimFactor p a k2 * (expFactor p a * rf)
        * baseGainLevelFactor k v
      ≤ levelCoeff k * sameVictimFactor p a k1 * (expFactor p a * rf)
        * baseGainLevelFactor k v :=
    mul_le_mul_of_nonneg_right h2 hd
  exact div_le_div_of_nonneg_right h3
    (le_trans (by norm_num : (0 : Rat) ≤ 1) (le_max_right _ _))

/-- A larger group never raises the per-member gain (with
the EXC-HON-3 divisor floor at 1). -/
theorem honorGainFull_antitone_group (p : Nat) (a : Bool) {k : Nat}
    (hk : k < 61) (v : Nat) {rf : Rat} (hrf : 0 ≤ rf) (kills : Nat)
    {g1 g2 : Nat} (h : g1 ≤ g2) :
    honorGainFull p a k v rf kills g2
      ≤ honorGainFull p a k v rf kills g1 := by
  unfold honorGainFull
  have hnum : 0 ≤ levelCoeff k * sameVictimFactor p a kills
      * (expFactor p a * rf) * baseGainLevelFactor k v :=
    mul_nonneg (honorGainFull_prefactor_nonneg p a k hrf kills)
      (baseGainLevelFactor_nonneg hk v)
  have hd1 : (0 : Rat) < max (g1 : Rat) 1 :=
    lt_of_lt_of_le (by norm_num) (le_max_right _ _)
  have hmono : max (g1 : Rat) 1 ≤ max (g2 : Rat) 1 :=
    max_le_max (by exact_mod_cast h) (le_refl 1)
  have hinv : (max (g2 : Rat) 1)⁻¹ ≤ (max (g1 : Rat) 1)⁻¹ :=
    inv_anti₀ hd1 hmono
  calc levelCoeff k * sameVictimFactor p a kills * (expFactor p a * rf)
        * baseGainLevelFactor k v / max (g2 : Rat) 1
      = levelCoeff k * sameVictimFactor p a kills * (expFactor p a * rf)
        * baseGainLevelFactor k v * (max (g2 : Rat) 1)⁻¹ :=
        div_eq_mul_inv _ _
    _ ≤ levelCoeff k * sameVictimFactor p a kills * (expFactor p a * rf)
        * baseGainLevelFactor k v * (max (g1 : Rat) 1)⁻¹ :=
        mul_le_mul_of_nonneg_left hinv hnum
    _ = levelCoeff k * sameVictimFactor p a kills * (expFactor p a * rf)
        * baseGainLevelFactor k v / max (g1 : Rat) 1 :=
        (div_eq_mul_inv _ _).symm

/-- Full-gain pins, by computation: equal-level 60s at unit
rank factor, the EXC-HON-3 group-0 equality, a diminished
group split, and the pre-1.8 accurate base at level 30. -/
theorem honorGainFull_pins :
    honorGainFull 10 true 60 60 1 0 1 = 1883 / 10 ∧
      honorGainFull 10 true 60 60 1 0 0 = 1883 / 10 ∧
        honorGainFull 10 true 60 60 1 5 2 = 1883 / 40 ∧
          honorGainFull 10 true 10 4 1 0 1 = 0 ∧
            honorGainFull 5 true 30 30 1 1 1 = 4053837 / 100000 := by
  refine ⟨?_, ?_, ?_, ?_, ?_⟩ <;>
    norm_num [honorGainFull, levelCoeff, sameVictimFactor,
      sameVictimPenaltySteps, expFactor, wowPatch108, wowPatch112,
      baseGainLevelFactor, grayLevel, zeroDifference]

/-! ## P-HON-2 honorable-kill wrapper -/

/-- P-HON-2: a missing killer pays nothing. -/
theorem honorableKillPoints_zero_of_killer_absent (vp : Bool) (p : Nat)
    (a : Bool) (k v : Nat) (rf : Rat) (kills gs : Nat) :
    honorableKillPoints false vp p a k v rf kills gs = 0 := by
  simp [honorableKillPoints]

/-- P-HON-2: a missing victim pays nothing. -/
theorem honorableKillPoints_zero_of_victim_absent (p : Nat) (a : Bool)
    (k v : Nat) (rf : Rat) (kills gs : Nat) :
    honorableKillPoints true false p a k v rf kills gs = 0 := by
  simp [honorableKillPoints]

/-- P-HON-2: group size 0 pays nothing at the wrapper (the
C++ arm; contrast EXC-HON-3 at `honorGainFull_group_zero`). -/
theorem honorableKillPoints_zero_of_group_zero (p : Nat) (a : Bool)
    (k v : Nat) (rf : Rat) (kills : Nat) :
    honorableKillPoints true true p a k v rf kills 0 = 0 := by
  simp [honorableKillPoints]

/-- P-HON-2: with both sides present and a real group, the
wrapper is the full gain. -/
theorem honorableKillPoints_eq_gain (p : Nat) (a : Bool) (k v : Nat)
    (rf : Rat) (kills : Nat) {gs : Nat} (hgs : gs ≠ 0) :
    honorableKillPoints true true p a k v rf kills gs
      = honorGainFull p a k v rf kills gs := by
  have hb : (gs == 0) = false := by simp [hgs]
  simp [honorableKillPoints, hb]

/-- EXC-HON-3 contrast pin, at identical inputs: the
wrapper pays 0 at group size 0 while the modeled full gain
pays the group-size-1 value. -/
theorem excHon3_group_zero_contrast :
    honorableKillPoints true true 10 true 60 60 1 0 0 = 0 ∧
      honorGainFull 10 true 60 60 1 0 0 = 1883 / 10 := by
  refine ⟨honorableKillPoints_zero_of_group_zero 10 true 60 60 1 0, ?_⟩
  norm_num [honorGainFull, levelCoeff, sameVictimFactor,
    sameVictimPenaltySteps, expFactor, wowPatch108, wowPatch112,
    baseGainLevelFactor, grayLevel, zeroDifference]

/-- P-HON-2: the wrapper is non-negative on the client
range. -/
theorem honorableKillPoints_nonneg (kp vp : Bool) (p : Nat) (a : Bool)
    {k : Nat} (hk : k < 61) (v : Nat) {rf : Rat} (hrf : 0 ≤ rf)
    (kills gs : Nat) :
    0 ≤ honorableKillPoints kp vp p a k v rf kills gs := by
  cases kp with
  | false => simp [honorableKillPoints]
  | true =>
      cases vp with
      | false => simp [honorableKillPoints]
      | true =>
          by_cases hg : gs = 0
          · subst hg
            simp [honorableKillPoints]
          · rw [honorableKillPoints_eq_gain p a k v rf kills hg]
            exact honorGainFull_nonneg p a hk v hrf kills gs

/-- P-HON-2: a gray victim pays nothing through the wrapper. -/
theorem honorableKillPoints_zero_of_gray (p : Nat) (a : Bool) {k v : Nat}
    (h1 : v < k) (h2 : v ≤ grayLevel k) (rf : Rat) (kills : Nat)
    {gs : Nat} (hgs : gs ≠ 0) :
    honorableKillPoints true true p a k v rf kills gs = 0 := by
  rw [honorableKillPoints_eq_gain p a k v rf kills hgs,
    honorGainFull_eq_zero_of_gray p a h1 h2 rf kills gs]

/-! ## P-HON-4 dishonorable-kill points
(EXC-HON-11 range scope: the killer level is `Nat`; bands
agree at byte levels.) -/

/-- P-HON-4: below level 30 the points are the base 10. -/
theorem dishonorableKillPoints_of_lt_30 {l : Nat} (h : l < 30) :
    dishonorableKillPoints l = 10 := by
  have h1 : ¬ (30 ≤ l) := by omega
  have h2 : ¬ (36 ≤ l) := by omega
  have h3 : ¬ (42 ≤ l) := by omega
  have h4 : ¬ (51 ≤ l) := by omega
  simp [dishonorableKillPoints, h1, h2, h3, h4]
  norm_num

/-- P-HON-4 band equation: levels 30..35. -/
theorem dishonorableKillPoints_band_30_35 {l : Nat} (h1 : 30 ≤ l)
    (h2 : l ≤ 35) :
    dishonorableKillPoints l = 10 + (3 / 2 : Rat) * ((l : Rat) - 29) := by
  have hl : (l : Rat) ≤ 35 := by exact_mod_cast h2
  have n2 : ¬ (36 ≤ l) := by omega
  have n3 : ¬ (42 ≤ l) := by omega
  have n4 : ¬ (51 ≤ l) := by omega
  simp only [dishonorableKillPoints, h1, decide_true, h2, Bool.and_self,
    ↓reduceIte, n2, decide_false, Bool.false_and, Bool.false_eq_true,
    add_zero, n3, ge_iff_le, n4, gt_iff_lt, ite_eq_right_iff]
  intro hc
  linarith

/-- P-HON-4 band equation: levels 36..41. -/
theorem dishonorableKillPoints_band_36_41 {l : Nat} (h1 : 36 ≤ l)
    (h2 : l ≤ 41) :
    dishonorableKillPoints l = 19 + 2 * ((l : Rat) - 35) := by
  have hl : (l : Rat) ≤ 41 := by exact_mod_cast h2
  have n1 : ¬ (l ≤ 35) := by omega
  have n3 : ¬ (42 ≤ l) := by omega
  have n4 : ¬ (51 ≤ l) := by omega
  simp only [dishonorableKillPoints, n1, decide_false, Bool.and_false,
    Bool.false_eq_true, ↓reduceIte, add_zero, h1, decide_true, h2,
    Bool.and_self, n3, Bool.false_and, ge_iff_le, n4, gt_iff_lt]
  split_ifs with hc
  · exfalso; linarith
  · ring

/-- P-HON-4 band equation: levels 42..50. -/
theorem dishonorableKillPoints_band_42_50 {l : Nat} (h1 : 42 ≤ l)
    (h2 : l ≤ 50) :
    dishonorableKillPoints l = 31 + (16 / 5 : Rat) * ((l : Rat) - 41) := by
  have hl : (l : Rat) ≤ 50 := by exact_mod_cast h2
  have n1 : ¬ (l ≤ 35) := by omega
  have n2 : ¬ (l ≤ 41) := by omega
  have n4 : ¬ (51 ≤ l) := by omega
  simp only [dishonorableKillPoints, n1, decide_false, Bool.and_false,
    Bool.false_eq_true, ↓reduceIte, add_zero, n2, h1, decide_true, h2,
    Bool.and_self, ge_iff_le, n4, gt_iff_lt]
  split_ifs with hc
  · exfalso; linarith
  · ring

/-- P-HON-4 band equation: levels 51..59 (still under the
cap). -/
theorem dishonorableKillPoints_band_51_59 {l : Nat} (h1 : 51 ≤ l)
    (h2 : l ≤ 59) :
    dishonorableKillPoints l = 60 + 4 * ((l : Rat) - 50) := by
  have hl : (l : Rat) ≤ 59 := by exact_mod_cast h2
  have n1 : ¬ (l ≤ 35) := by omega
  have n2 : ¬ (l ≤ 41) := by omega
  have n3 : ¬ (l ≤ 50) := by omega
  simp only [dishonorableKillPoints, n1, decide_false, Bool.and_false,
    Bool.false_eq_true, ↓reduceIte, add_zero, n2, n3, ge_iff_le, h1, gt_iff_lt]
  split_ifs with hc
  · exfalso; linarith
  · ring

/-- P-HON-4: from level 60 on the points sit at the 100 cap
(at exactly 60 the uncapped sum is itself 100; past it the
cap branch pays 100). -/
theorem dishonorableKillPoints_of_ge_60 {l : Nat} (h : 60 ≤ l) :
    dishonorableKillPoints l = 100 := by
  by_cases h60 : l = 60
  · subst h60
    norm_num [dishonorableKillPoints]
  · have hl : (60 : Rat) < (l : Rat) := by
      exact_mod_cast (by omega : 60 < l)
    have h51 : 51 ≤ l := by omega
    have n1 : ¬ (l ≤ 35) := by omega
    have n2 : ¬ (l ≤ 41) := by omega
    have n3 : ¬ (l ≤ 50) := by omega
    simp only [dishonorableKillPoints, n1, decide_false, Bool.and_false,
      Bool.false_eq_true, ↓reduceIte, add_zero, n2, n3, ge_iff_le, h51,
      gt_iff_lt, ite_eq_left_iff, not_lt]
    intro hc
    linarith

/-- P-HON-4 threshold pins at every band edge and the cap
crossing. -/
theorem dishonorableKillPoints_pins :
    dishonorableKillPoints 29 = 10 ∧ dishonorableKillPoints 30 = 23 / 2 ∧
      dishonorableKillPoints 35 = 19 ∧ dishonorableKillPoints 36 = 21 ∧
        dishonorableKillPoints 41 = 31 ∧
          dishonorableKillPoints 42 = 171 / 5 ∧
            dishonorableKillPoints 50 = 299 / 5 ∧
              dishonorableKillPoints 51 = 64 ∧
                dishonorableKillPoints 59 = 96 ∧
                  dishonorableKillPoints 60 = 100 ∧
                    dishonorableKillPoints 100 = 100 := by
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_⟩ <;>
    norm_num [dishonorableKillPoints]

/-- P-HON-4 bounds: the points lie in `[10, 100]`. -/
theorem dishonorableKillPoints_bounds (l : Nat) :
    10 ≤ dishonorableKillPoints l ∧ dishonorableKillPoints l ≤ 100 := by
  by_cases h1 : l < 30
  · rw [dishonorableKillPoints_of_lt_30 h1]
    norm_num
  · by_cases h2 : l ≤ 35
    · rw [dishonorableKillPoints_band_30_35 (by omega) h2]
      have ha : (30 : Rat) ≤ (l : Rat) := by exact_mod_cast (by omega : 30 ≤ l)
      have hb : (l : Rat) ≤ 35 := by exact_mod_cast h2
      constructor <;> linarith
    · by_cases h3 : l ≤ 41
      · rw [dishonorableKillPoints_band_36_41 (by omega) h3]
        have ha : (36 : Rat) ≤ (l : Rat) := by
          exact_mod_cast (by omega : 36 ≤ l)
        have hb : (l : Rat) ≤ 41 := by exact_mod_cast h3
        constructor <;> linarith
      · by_cases h4 : l ≤ 50
        · rw [dishonorableKillPoints_band_42_50 (by omega) h4]
          have ha : (42 : Rat) ≤ (l : Rat) := by
            exact_mod_cast (by omega : 42 ≤ l)
          have hb : (l : Rat) ≤ 50 := by exact_mod_cast h4
          constructor <;> linarith
        · by_cases h5 : l ≤ 59
          · rw [dishonorableKillPoints_band_51_59 (by omega) h5]
            have ha : (51 : Rat) ≤ (l : Rat) := by
              exact_mod_cast (by omega : 51 ≤ l)
            have hb : (l : Rat) ≤ 59 := by exact_mod_cast h5
            constructor <;> linarith
          · rw [dishonorableKillPoints_of_ge_60 (by omega)]
            norm_num

/-- P-HON-4 one-step monotonicity: finite check below the
cap crossing, flat cap above it. -/
theorem dishonorableKillPoints_le_succ (n : Nat) :
    dishonorableKillPoints n ≤ dishonorableKillPoints (n + 1) := by
  by_cases h : n < 60
  · interval_cases n <;> norm_num [dishonorableKillPoints]
  · rw [dishonorableKillPoints_of_ge_60 (by omega : 60 ≤ n),
      dishonorableKillPoints_of_ge_60 (by omega : 60 ≤ n + 1)]

/-- P-HON-4 monotonicity: higher killer levels never cost
fewer dishonorable points. -/
theorem dishonorableKillPoints_mono {a b : Nat} (h : a ≤ b) :
    dishonorableKillPoints a ≤ dishonorableKillPoints b :=
  monotoneRat_of_le_succ dishonorableKillPoints
    dishonorableKillPoints_le_succ h

/-! ## P-HON-16 weekly aggregation -/

/-- One weekly-aggregation fold step (the `weeklyAggregate`
body, named so the fold bounds can induct on it). -/
def aggStep (guid weekBegin weekEnd : Nat)
    (acc : Nat × Nat × Rat × Bool) (r : WeeklyCpRow) :
    Nat × Nat × Rat × Bool :=
  if r.guid == guid && weekBegin ≤ r.date && r.date ≤ weekEnd then
    ( if r.kind == honorTypeHonorable then acc.1 + 1 else acc.1
    , if r.kind == honorTypeDishonorable then acc.2.1 + 1 else acc.2.1
    , if r.kind != honorTypeDishonorable then acc.2.2.1 + r.cp
      else acc.2.2.1
    , true )
  else acc

/-- P-HON-16: the aggregate is the fold of `aggStep`. -/
theorem weeklyAggregate_eq_foldl (rows : List WeeklyCpRow)
    (guid weekBegin weekEnd : Nat) :
    weeklyAggregate rows guid weekBegin weekEnd
      = rows.foldl (aggStep guid weekBegin weekEnd) (0, 0, 0, false) := rfl

/-- One aggregation step moves each kill counter by at
most one, never down. -/
theorem aggStep_bounds (guid weekBegin weekEnd : Nat)
    (acc : Nat × Nat × Rat × Bool) (r : WeeklyCpRow) :
    (aggStep guid weekBegin weekEnd acc r).1 ≤ acc.1 + 1 ∧
      (aggStep guid weekBegin weekEnd acc r).2.1 ≤ acc.2.1 + 1 ∧
        acc.1 ≤ (aggStep guid weekBegin weekEnd acc r).1 ∧
          acc.2.1 ≤ (aggStep guid weekBegin weekEnd acc r).2.1 := by
  unfold aggStep
  split_ifs <;> refine ⟨?_, ?_, ?_, ?_⟩ <;> simp

/-- Aggregation fold bounds over any accumulator. -/
theorem foldl_aggStep_bounds (guid weekBegin weekEnd : Nat) :
    ∀ (rows : List WeeklyCpRow) (acc : Nat × Nat × Rat × Bool),
      (rows.foldl (aggStep guid weekBegin weekEnd) acc).1
          ≤ acc.1 + rows.length ∧
        (rows.foldl (aggStep guid weekBegin weekEnd) acc).2.1
          ≤ acc.2.1 + rows.length ∧
          acc.1 ≤ (rows.foldl (aggStep guid weekBegin weekEnd) acc).1 ∧
            acc.2.1
              ≤ (rows.foldl (aggStep guid weekBegin weekEnd) acc).2.1 := by
  intro rows acc
  induction rows generalizing acc with
  | nil => simp
  | cons r rest ih =>
      simp only [List.foldl_cons, List.length_cons]
      have hs := aggStep_bounds guid weekBegin weekEnd acc r
      have h := ih (acc := aggStep guid weekBegin weekEnd acc r)
      refine ⟨by omega, by omega, by omega, by omega⟩

/-- P-HON-16: weekly HK never exceeds the row count. -/
theorem weeklyAggregate_hk_le (rows : List WeeklyCpRow)
    (guid weekBegin weekEnd : Nat) :
    (weeklyAggregate rows guid weekBegin weekEnd).1 ≤ rows.length := by
  rw [weeklyAggregate_eq_foldl]
  have h := (foldl_aggStep_bounds guid weekBegin weekEnd rows
    (0, 0, 0, false)).1
  simpa using h

/-- P-HON-16: weekly DK never exceeds the row count. -/
theorem weeklyAggregate_dk_le (rows : List WeeklyCpRow)
    (guid weekBegin weekEnd : Nat) :
    (weeklyAggregate rows guid weekBegin weekEnd).2.1 ≤ rows.length := by
  rw [weeklyAggregate_eq_foldl]
  have h := (foldl_aggStep_bounds guid weekBegin weekEnd rows
    (0, 0, 0, false)).2.1
  simpa using h

/-- P-HON-16 singleton: an in-window honorable row counts
one HK and its CP (window edges included). -/
theorem weeklyAggregate_single_honorable {g d weekBegin weekEnd : Nat}
    {cp : Rat} (h1 : weekBegin ≤ d) (h2 : d ≤ weekEnd) :
    weeklyAggregate [⟨g, 1, cp, d⟩] g weekBegin weekEnd
      = (1, 0, cp, true) := by
  simp [weeklyAggregate, honorTypeHonorable, honorTypeDishonorable, h1, h2]

/-- P-HON-16 singleton: a dishonorable row counts one DK
and zero CP (the union's dishonorable arm). -/
theorem weeklyAggregate_single_dishonorable {g d weekBegin weekEnd : Nat}
    {cp : Rat} (h1 : weekBegin ≤ d) (h2 : d ≤ weekEnd) :
    weeklyAggregate [⟨g, 2, cp, d⟩] g weekBegin weekEnd
      = (0, 1, 0, true) := by
  simp [weeklyAggregate, honorTypeHonorable, honorTypeDishonorable, h1, h2]

/-- P-HON-16 singleton: any other kind counts only CP. -/
theorem weeklyAggregate_single_other {g d weekBegin weekEnd : Nat}
    {cp : Rat} (h1 : weekBegin ≤ d) (h2 : d ≤ weekEnd) :
    weeklyAggregate [⟨g, 3, cp, d⟩] g weekBegin weekEnd
      = (0, 0, cp, true) := by
  simp [weeklyAggregate, honorTypeHonorable, honorTypeDishonorable, h1, h2]

/-- P-HON-16 singleton: a row past the week end is invisible. -/
theorem weeklyAggregate_single_after_window (g weekBegin weekEnd : Nat)
    (cp : Rat) :
    weeklyAggregate [⟨g, 1, cp, weekEnd + 1⟩] g weekBegin weekEnd
      = (0, 0, 0, false) := by
  simp [weeklyAggregate, show ¬ (weekEnd + 1 ≤ weekEnd) by omega]

/-- P-HON-16 aggregation pin over a mixed window: the
out-of-window and other-owner rows drop, the DK row adds
no CP. -/
theorem weeklyAggregate_pin :
    weeklyAggregate [⟨7, 1, 10, 94⟩, ⟨7, 2, 30, 100⟩, ⟨7, 3, 5, 101⟩,
        ⟨8, 1, 7, 95⟩] 7 94 100 = (1, 1, 10, true) := by
  norm_num [weeklyAggregate, honorTypeHonorable, honorTypeDishonorable]

/-! ## P-HON-16 weekly scores -/

/-- P-HON-16: no characters, no scores. -/
theorem weeklyScores_nil (rows : List WeeklyCpRow) (weekBegin weekEnd : Nat) :
    weeklyScores [] rows weekBegin weekEnd = [] := rfl

/-- P-HON-16: scores never outnumber characters. -/
theorem weeklyScores_length_le (chars : List CharacterRow)
    (rows : List WeeklyCpRow) (weekBegin weekEnd : Nat) :
    (weeklyScores chars rows weekBegin weekEnd).length
      ≤ chars.length := by
  unfold weeklyScores
  exact List.length_filterMap_le _ _

/-- P-HON-16: every fresh score starts undistributed. -/
theorem weeklyScores_new_fields {chars : List CharacterRow}
    {rows : List WeeklyCpRow} {weekBegin weekEnd : Nat} {s : WeeklyScore}
    (hs : s ∈ weeklyScores chars rows weekBegin weekEnd) :
    s.newRp = 0 ∧ s.earning = 0 ∧ s.standing = 0 := by
  simp only [weeklyScores, List.mem_filterMap] at hs
  obtain ⟨c, -, hcs⟩ := hs
  split at hcs
  · simp only [Option.some.injEq] at hcs
    rw [← hcs]
    exact ⟨rfl, rfl, rfl⟩
  · simp at hcs

/-- P-HON-16: every score traces to its character row. -/
theorem weeklyScores_mem_char {chars : List CharacterRow}
    {rows : List WeeklyCpRow} {weekBegin weekEnd : Nat} {s : WeeklyScore}
    (hs : s ∈ weeklyScores chars rows weekBegin weekEnd) :
    ∃ c ∈ chars, s.guid = c.guid ∧ s.oldRp = c.rankPoints ∧
      s.level = c.level ∧ s.highestRank = c.highestRank := by
  simp only [weeklyScores, List.mem_filterMap] at hs
  obtain ⟨c, hc, hcs⟩ := hs
  refine ⟨c, hc, ?_, ?_, ?_, ?_⟩
  · split at hcs
    · simp only [Option.some.injEq] at hcs
      rw [← hcs]
    · simp at hcs
  · split at hcs
    · simp only [Option.some.injEq] at hcs
      rw [← hcs]
    · simp at hcs
  · split at hcs
    · simp only [Option.some.injEq] at hcs
      rw [← hcs]
    · simp at hcs
  · split at hcs
    · simp only [Option.some.injEq] at hcs
      rw [← hcs]
    · simp at hcs

/-- P-HON-16 presence pin: positive rank points alone put a
character in the weekly scores. -/
theorem weeklyScores_pin_present_rp :
    weeklyScores [⟨7, 60, 1, 1, 100, 5⟩] [] 94 100
      = [⟨7, 60, 1, 1, 0, 0, 0, 100, 0, 0, 0, 5⟩] := by decide

/-- P-HON-16 absence pin: no rows and no points, no score. -/
theorem weeklyScores_pin_absent :
    weeklyScores [⟨7, 60, 1, 1, 0, 5⟩] [] 94 100 = [] := by decide

/-! ## P-HON-17 minimum kills and race split -/

/-- P-HON-17: a set config wins over the default. -/
theorem effectiveMinHonorKills_of_cfg {cfg : Nat} (h : cfg ≠ 0) (p : Nat) :
    effectiveMinHonorKills cfg p = cfg := by
  have hb : (cfg == 0) = false := by simp [h]
  simp [effectiveMinHonorKills, hb]

/-- P-HON-17: the unset default is 15 from patch 1.10 on. -/
theorem effectiveMinHonorKills_default_ge {p : Nat} (h : wowPatch110 ≤ p) :
    effectiveMinHonorKills 0 p = 15 := by
  simp [effectiveMinHonorKills, wowPatch110, show 8 ≤ p from h]

/-- P-HON-17: the unset default is 25 before patch 1.10. -/
theorem effectiveMinHonorKills_default_lt {p : Nat} (h : p < wowPatch110) :
    effectiveMinHonorKills 0 p = 25 := by
  have h8 : ¬ (8 ≤ p) := by
    have h' : p < 8 := h
    omega
  simp [effectiveMinHonorKills, wowPatch110, h8]

/-- P-HON-17: the unset default is positive, 15 or 25. -/
theorem effectiveMinHonorKills_default_or (p : Nat) :
    effectiveMinHonorKills 0 p = 15 ∨ effectiveMinHonorKills 0 p = 25 := by
  by_cases h : wowPatch110 ≤ p
  · exact Or.inl (effectiveMinHonorKills_default_ge h)
  · exact Or.inr (effectiveMinHonorKills_default_lt (by omega))

/-- P-HON-17, EXC-HON-19 (unknown-race team): Alliance is
exactly races 1/3/4/7 in the modeled Rust split; every
other race, known or not, lands Horde where the DBC route
errors Alliance — pinned, never closed. -/
theorem raceIsAlliance_iff (r : Nat) :
    raceIsAlliance r = true ↔ r = 1 ∨ r = 3 ∨ r = 4 ∨ r = 7 := by
  simp [raceIsAlliance, or_assoc]

/-- P-HON-17 race census over the vanilla races and two
unknown values, by computation. -/
theorem raceIsAlliance_census :
    raceIsAlliance 1 = true ∧ raceIsAlliance 2 = false ∧
      raceIsAlliance 3 = true ∧ raceIsAlliance 4 = true ∧
        raceIsAlliance 5 = false ∧ raceIsAlliance 6 = false ∧
          raceIsAlliance 7 = true ∧ raceIsAlliance 8 = false ∧
            raceIsAlliance 0 = false ∧ raceIsAlliance 9 = false := by
  decide

/-! ## P-HON-17 standing sort -/

/-- CP-descending order on standing lists. -/
def SortedStandingDesc (l : List Standing) : Prop :=
  l.Pairwise (fun a b => b.cp ≤ a.cp)

/-- Insertion into the empty list is a singleton. -/
theorem insertStandingDesc_nil (x : Standing) :
    insertStandingDesc x [] = [x] := rfl

/-- Insertion grows length by exactly one. -/
theorem insertStandingDesc_length (x : Standing) (l : List Standing) :
    (insertStandingDesc x l).length = l.length + 1 := by
  induction l with
  | nil => rfl
  | cons a rest ih =>
      simp only [insertStandingDesc]
      split_ifs <;> simp [ih]

/-- Membership after insertion is the new row or an old one. -/
theorem mem_insertStandingDesc {x e : Standing} {l : List Standing} :
    e ∈ insertStandingDesc x l ↔ e = x ∨ e ∈ l := by
  induction l with
  | nil => simp [insertStandingDesc]
  | cons a rest ih =>
      simp only [insertStandingDesc]
      split_ifs
      · simp [eq_comm]
      · simp only [List.mem_cons, ih]
        tauto

/-- Insertion in front of a strictly lower head puts the
new row first. -/
theorem insertStandingDesc_head_of_lt {x y : Standing}
    (h : y.cp < x.cp) (l : List Standing) :
    insertStandingDesc x (y :: l) = x :: y :: l := by
  simp [insertStandingDesc, h]

/-- Insertion behind a head at or above it keeps that head:
the step that makes equal-CP order stable (EXC-HON-8). -/
theorem insertStandingDesc_tail_of_le {x y : Standing}
    (h : x.cp ≤ y.cp) (l : List Standing) :
    insertStandingDesc x (y :: l) = y :: insertStandingDesc x l := by
  simp [insertStandingDesc, not_lt.mpr h]

/-- Insertion preserves CP-descending order. -/
theorem insertStandingDesc_sorted (x : Standing) {l : List Standing}
    (h : SortedStandingDesc l) :
    SortedStandingDesc (insertStandingDesc x l) := by
  induction l with
  | nil => simp [SortedStandingDesc, insertStandingDesc]
  | cons a rest ih =>
      unfold SortedStandingDesc at h ⊢
      rw [List.pairwise_cons] at h
      obtain ⟨ha, hrest⟩ := h
      simp only [insertStandingDesc]
      by_cases hlt : a.cp < x.cp
      · rw [ite_eq_left hlt, List.pairwise_cons]
        constructor
        · intro b hb
          rw [List.mem_cons] at hb
          rcases hb with rfl | hb
          · exact le_of_lt hlt
          · exact le_trans (ha b hb) (le_of_lt hlt)
        · exact List.Pairwise.cons ha hrest
      · rw [ite_eq_right hlt, List.pairwise_cons]
        constructor
        · intro b hb
          rw [mem_insertStandingDesc] at hb
          rcases hb with rfl | hb
          · exact not_lt.mp hlt
          · exact ha b hb
        · exact ih hrest

/-- The fold sort preserves descending order from any
sorted accumulator. -/
theorem sortStandingsDesc_fold_sorted :
    ∀ (l acc : List Standing), SortedStandingDesc acc →
      SortedStandingDesc (l.foldl (fun a s => insertStandingDesc s a) acc) := by
  intro l acc hacc
  induction l generalizing acc with
  | nil => exact hacc
  | cons s rest ih =>
      simp only [List.foldl_cons]
      exact ih _ (insertStandingDesc_sorted s hacc)

/-- P-HON-17: the standing sort is CP-descending. -/
theorem sortStandingsDesc_sorted (l : List Standing) :
    SortedStandingDesc (sortStandingsDesc l) := by
  unfold sortStandingsDesc
  exact sortStandingsDesc_fold_sorted l [] List.Pairwise.nil

/-- The fold sort preserves total length from any
accumulator. -/
theorem sortStandingsDesc_fold_length :
    ∀ (l acc : List Standing),
      (l.foldl (fun a s => insertStandingDesc s a) acc).length
        = acc.length + l.length := by
  intro l acc
  induction l generalizing acc with
  | nil => simp
  | cons s rest ih =>
      simp only [List.foldl_cons, List.length_cons, ih,
        insertStandingDesc_length]
      omega

/-- P-HON-17: sorting preserves length. -/
theorem sortStandingsDesc_length (l : List Standing) :
    (sortStandingsDesc l).length = l.length := by
  unfold sortStandingsDesc
  have h := sortStandingsDesc_fold_length l []
  simpa using h

/-- The fold sort preserves membership against any
accumulator. -/
theorem sortStandingsDesc_fold_mem {e : Standing} :
    ∀ (l acc : List Standing),
      e ∈ l.foldl (fun a s => insertStandingDesc s a) acc
        ↔ e ∈ acc ∨ e ∈ l := by
  intro l acc
  induction l generalizing acc with
  | nil => simp
  | cons s rest ih =>
      simp only [List.foldl_cons, List.mem_cons, ih, mem_insertStandingDesc]
      tauto

/-- P-HON-17: sorting preserves membership. -/
theorem mem_sortStandingsDesc {e : Standing} {l : List Standing} :
    e ∈ sortStandingsDesc l ↔ e ∈ l := by
  unfold sortStandingsDesc
  have h := sortStandingsDesc_fold_mem (e := e) l []
  simpa using h

/-- Two-row sort: the second row leads exactly on strictly
greater CP. -/
theorem sortStandingsDesc_pair (a b : Standing) :
    sortStandingsDesc [a, b] = if a.cp < b.cp then [b, a] else [a, b] := by
  simp [sortStandingsDesc, insertStandingDesc]

/-- EXC-HON-8 stability: equal-CP rows keep their input
order (the modeled Rust stable sort; C++ uses an unstable
sort — never closed). -/
theorem sortStandingsDesc_pair_eq {a b : Standing} (h : a.cp = b.cp) :
    sortStandingsDesc [a, b] = [a, b] := by
  rw [sortStandingsDesc_pair, ite_eq_right (by simp [h])]

/-- A strictly higher second row moves to the front. -/
theorem sortStandingsDesc_pair_lt {a b : Standing} (h : a.cp < b.cp) :
    sortStandingsDesc [a, b] = [b, a] := by
  rw [sortStandingsDesc_pair, ite_eq_left h]

/-- EXC-HON-8 stability pin: three tied rows keep their
order behind the one higher row, by computation. -/
theorem sortStandingsDesc_stability_pin :
    sortStandingsDesc [⟨1, 50⟩, ⟨2, 50⟩, ⟨3, 70⟩, ⟨4, 50⟩]
      = [⟨3, 70⟩, ⟨1, 50⟩, ⟨2, 50⟩, ⟨4, 50⟩] := by
  norm_num [sortStandingsDesc, insertStandingDesc]

/-! ## P-HON-17 standing lists -/

/-- P-HON-17: no scores, three empty lists. -/
theorem loadStandingLists_nil (m : Nat) :
    loadStandingLists [] m = ([], [], []) := rfl

/-- P-HON-17: the Alliance list comes out CP-descending. -/
theorem loadStandingLists_alliance_sorted (scores : List WeeklyScore)
    (m : Nat) :
    SortedStandingDesc (loadStandingLists scores m).1 := by
  unfold loadStandingLists
  exact sortStandingsDesc_sorted _

/-- P-HON-17: the Horde list comes out CP-descending. -/
theorem loadStandingLists_horde_sorted (scores : List WeeklyScore)
    (m : Nat) :
    SortedStandingDesc (loadStandingLists scores m).2.1 := by
  unfold loadStandingLists
  exact sortStandingsDesc_sorted _

/-- P-HON-17 partition boundary pins at `minHK = 15`: 14 HK
is inactive, exactly 15 is active on both teams, and
account 0 is inactive at any HK. -/
theorem loadStandingLists_boundary_pins :
    loadStandingLists [⟨1, 60, 1, 1, 14, 0, 100, 0, 0, 0, 0, 0⟩] 15
        = ([], [], [⟨1, 100⟩]) ∧
      loadStandingLists [⟨1, 60, 1, 1, 15, 0, 100, 0, 0, 0, 0, 0⟩] 15
        = ([⟨1, 100⟩], [], []) ∧
      loadStandingLists [⟨1, 60, 1, 2, 15, 0, 100, 0, 0, 0, 0, 0⟩] 15
        = ([], [⟨1, 100⟩], []) ∧
      loadStandingLists [⟨1, 60, 0, 1, 99, 0, 100, 0, 0, 0, 0, 0⟩] 15
        = ([], [], [⟨1, 100⟩]) := by
  refine ⟨?_, ?_, ?_, ?_⟩ <;>
    norm_num [loadStandingLists, sortStandingsDesc, insertStandingDesc,
      raceIsAlliance]

/-- P-HON-17: the three lists together hold every score
exactly once (the fold partitions, the sorts preserve
length). -/
theorem loadStandingLists_length_sum (scores : List WeeklyScore) (m : Nat) :
    (loadStandingLists scores m).1.length
        + (loadStandingLists scores m).2.1.length
        + (loadStandingLists scores m).2.2.length
      = scores.length := by
  have hgen : ∀ (sc : List WeeklyScore)
      (acc : List Standing × List Standing × List Standing),
      (sc.foldl (fun acc s =>
        let standing : Standing := ⟨s.guid, s.cp⟩
        if s.hk < m || s.account == 0 then
          (acc.1, acc.2.1, acc.2.2 ++ [standing])
        else if raceIsAlliance s.race then
          (acc.1 ++ [standing], acc.2.1, acc.2.2)
        else
          (acc.1, acc.2.1 ++ [standing], acc.2.2)) acc).1.length
          + (sc.foldl (fun acc s =>
              let standing : Standing := ⟨s.guid, s.cp⟩
              if s.hk < m || s.account == 0 then
                (acc.1, acc.2.1, acc.2.2 ++ [standing])
              else if raceIsAlliance s.race then
                (acc.1 ++ [standing], acc.2.1, acc.2.2)
              else
                (acc.1, acc.2.1 ++ [standing], acc.2.2)) acc).2.1.length
          + (sc.foldl (fun acc s =>
              let standing : Standing := ⟨s.guid, s.cp⟩
              if s.hk < m || s.account == 0 then
                (acc.1, acc.2.1, acc.2.2 ++ [standing])
              else if raceIsAlliance s.race then
                (acc.1 ++ [standing], acc.2.1, acc.2.2)
              else
                (acc.1, acc.2.1 ++ [standing], acc.2.2)) acc).2.2.length
        = acc.1.length + acc.2.1.length + acc.2.2.length + sc.length := by
    intro sc acc
    induction sc generalizing acc with
    | nil => simp
    | cons s rest ih =>
        simp only [List.foldl_cons, List.length_cons]
        rw [ih]
        split_ifs <;> simp [List.length_append] <;> omega
  unfold loadStandingLists
  dsimp only
  rw [sortStandingsDesc_length, sortStandingsDesc_length]
  have h := hgen scores ([], [], [])
  simpa using h

/-! ## P-HON-18 scaffold tables -/

/-- The head of a list reads at index 0. -/
theorem ratAt_zero (x : Rat) (l : List Rat) : ratAt (x :: l) 0 = x := rfl

/-- Every index into the empty list defaults to 0. -/
theorem ratAt_nil (n : Nat) : ratAt [] n = 0 := by
  simp [ratAt]

/-- Past-the-end reads default to 0. -/
theorem ratAt_of_length_le {l : List Rat} {n : Nat} (h : l.length ≤ n) :
    ratAt l n = 0 := by
  simp [ratAt, List.drop_of_length_le h]

/-- A scaffold read is 0 or an actual table entry. -/
theorem ratAt_eq_zero_or_mem (l : List Rat) (n : Nat) :
    ratAt l n = 0 ∨ ratAt l n ∈ l := by
  unfold ratAt
  cases h : l.drop n with
  | nil => exact Or.inl rfl
  | cons x xs =>
      exact Or.inr (List.mem_of_mem_drop (by rw [h]; simp))

/-- Reading through a map inside the list maps the read. -/
theorem ratAt_map_of_lt {f : Rat → Rat} {l : List Rat} {i : Nat}
    (h : i < l.length) :
    ratAt (l.map f) i = f (ratAt l i) := by
  unfold ratAt
  rw [← List.map_drop]
  cases hd : l.drop i with
  | nil =>
      exfalso
      have hlen := List.length_drop (l := l) (i := i)
      rw [hd] at hlen
      simp at hlen
      omega
  | cons x xs => simp

/-- Both breakpoint tables carry 14 fractions. -/
theorem brkFractions_length (p : Nat) : (brkFractions p).length = 14 := by
  unfold brkFractions
  split_ifs <;> rfl

/-- The pre-1.12 breakpoint table, exactly as modeled. -/
theorem brkFractions_eq_pre {p : Nat} (h : p < wowPatch112) :
    brkFractions p
      = [1, 429 / 500, 143 / 200, 587 / 1000, 477 / 1000, 377 / 1000,
          287 / 1000, 207 / 1000, 137 / 1000, 77 / 1000, 37 / 1000,
          17 / 1000, 7 / 1000, 1 / 500] := by
  unfold brkFractions
  rw [ite_eq_left h]

/-- The post-1.12 breakpoint table, exactly as modeled. -/
theorem brkFractions_eq_post {p : Nat} (h : wowPatch112 ≤ p) :
    brkFractions p
      = [1, 169 / 200, 697 / 1000, 283 / 500, 109 / 250, 327 / 1000,
          57 / 250, 159 / 1000, 1 / 10, 3 / 50, 7 / 200, 1 / 50,
          1 / 125, 3 / 1000] := by
  unfold brkFractions
  rw [ite_eq_right (by omega : ¬ p < wowPatch112)]

/-- The first breakpoint fraction is the whole pool. -/
theorem ratAt_brkFractions_zero (p : Nat) : ratAt (brkFractions p) 0 = 1 := by
  by_cases h : p < wowPatch112
  · rw [brkFractions_eq_pre h]
    rfl
  · rw [brkFractions_eq_post (by omega : wowPatch112 ≤ p)]
    rfl

/-- Every breakpoint fraction lies in `(0, 1]`. -/
theorem brkFractions_mem_bounds (p : Nat) {x : Rat}
    (hx : x ∈ brkFractions p) :
    0 < x ∧ x ≤ 1 := by
  by_cases h : p < wowPatch112
  · rw [brkFractions_eq_pre h] at hx
    fin_cases hx <;> norm_num
  · rw [brkFractions_eq_post (by omega : wowPatch112 ≤ p)] at hx
    fin_cases hx <;> norm_num

/-- The post-1.12 fractions strictly decrease, adjacent
pair by adjacent pair. -/
theorem brkFractions_post_adjacent_gt :
    ratAt (brkFractions 10) 0 > ratAt (brkFractions 10) 1 ∧
      ratAt (brkFractions 10) 1 > ratAt (brkFractions 10) 2 ∧
        ratAt (brkFractions 10) 2 > ratAt (brkFractions 10) 3 ∧
          ratAt (brkFractions 10) 3 > ratAt (brkFractions 10) 4 ∧
            ratAt (brkFractions 10) 4 > ratAt (brkFractions 10) 5 ∧
              ratAt (brkFractions 10) 5 > ratAt (brkFractions 10) 6 ∧
                ratAt (brkFractions 10) 6 > ratAt (brkFractions 10) 7 ∧
                  ratAt (brkFractions 10) 7 > ratAt (brkFractions 10) 8 ∧
                    ratAt (brkFractions 10) 8 > ratAt (brkFractions 10) 9 ∧
                      ratAt (brkFractions 10) 9
                          > ratAt (brkFractions 10) 10 ∧
                        ratAt (brkFractions 10) 10
                            > ratAt (brkFractions 10) 11 ∧
                          ratAt (brkFractions 10) 11
                              > ratAt (brkFractions 10) 12 ∧
                            ratAt (brkFractions 10) 12
                                > ratAt (brkFractions 10) 13 := by
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_⟩ <;>
    norm_num [brkFractions, wowPatch112, ratAt]

/-- The pre-1.12 fractions strictly decrease as well. -/
theorem brkFractions_pre_adjacent_gt :
    ratAt (brkFractions 9) 0 > ratAt (brkFractions 9) 1 ∧
      ratAt (brkFractions 9) 1 > ratAt (brkFractions 9) 2 ∧
        ratAt (brkFractions 9) 2 > ratAt (brkFractions 9) 3 ∧
          ratAt (brkFractions 9) 3 > ratAt (brkFractions 9) 4 ∧
            ratAt (brkFractions 9) 4 > ratAt (brkFractions 9) 5 ∧
              ratAt (brkFractions 9) 5 > ratAt (brkFractions 9) 6 ∧
                ratAt (brkFractions 9) 6 > ratAt (brkFractions 9) 7 ∧
                  ratAt (brkFractions 9) 7 > ratAt (brkFractions 9) 8 ∧
                    ratAt (brkFractions 9) 8 > ratAt (brkFractions 9) 9 ∧
                      ratAt (brkFractions 9) 9 > ratAt (brkFractions 9) 10 ∧
                        ratAt (brkFractions 9) 10
                            > ratAt (brkFractions 9) 11 ∧
                          ratAt (brkFractions 9) 11
                              > ratAt (brkFractions 9) 12 ∧
                            ratAt (brkFractions 9) 12
                                > ratAt (brkFractions 9) 13 := by
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_⟩ <;>
    norm_num [brkFractions, wowPatch112, ratAt]

/-- The FY table carries 15 points. -/
theorem fyTable_length : fyTable.length = 15 := rfl

/-- Every FY read (in or out of range) lies in `[0, 13000]`. -/
theorem ratAt_fyTable_bounds (i : Nat) :
    0 ≤ ratAt fyTable i ∧ ratAt fyTable i ≤ 13000 := by
  by_cases hi : i < 15
  · interval_cases i <;> norm_num [ratAt, fyTable]
  · rw [ratAt_of_length_le (by rw [fyTable_length]; omega)]
    norm_num

/-- FY read pins, including the out-of-range default. -/
theorem ratAt_fyTable_pins :
    ratAt fyTable 0 = 0 ∧ ratAt fyTable 1 = 400 ∧
      ratAt fyTable 2 = 1000 ∧ ratAt fyTable 13 = 12000 ∧
        ratAt fyTable 14 = 13000 ∧ ratAt fyTable 15 = 0 := by
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_⟩
  · norm_num [ratAt, fyTable]
  · norm_num [ratAt, fyTable]
  · norm_num [ratAt, fyTable]
  · norm_num [ratAt, fyTable]
  · norm_num [ratAt, fyTable]
  · exact ratAt_of_length_le (by rw [fyTable_length])

/-- The FY table strictly increases, adjacent pair by
adjacent pair. -/
theorem fyTable_adjacent_lt :
    ratAt fyTable 0 < ratAt fyTable 1 ∧ ratAt fyTable 1 < ratAt fyTable 2 ∧
      ratAt fyTable 2 < ratAt fyTable 3 ∧ ratAt fyTable 3 < ratAt fyTable 4 ∧
        ratAt fyTable 4 < ratAt fyTable 5 ∧
          ratAt fyTable 5 < ratAt fyTable 6 ∧
            ratAt fyTable 6 < ratAt fyTable 7 ∧
              ratAt fyTable 7 < ratAt fyTable 8 ∧
                ratAt fyTable 8 < ratAt fyTable 9 ∧
                  ratAt fyTable 9 < ratAt fyTable 10 ∧
                    ratAt fyTable 10 < ratAt fyTable 11 ∧
                      ratAt fyTable 11 < ratAt fyTable 12 ∧
                        ratAt fyTable 12 < ratAt fyTable 13 ∧
                          ratAt fyTable 13 < ratAt fyTable 14 := by
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_⟩ <;>
    norm_num [ratAt, fyTable]

/-- A four-row standing fixture for scaffold pins. -/
def standings4 : List Standing := [⟨1, 400⟩, ⟨2, 300⟩, ⟨3, 200⟩, ⟨4, 100⟩]

/-- Position 0 always reads 0 CP. -/
theorem standingCpByPosition_zero (l : List Standing) :
    standingCpByPosition l 0 = 0 := by
  simp [standingCpByPosition]

/-- Position 1 reads the head CP. -/
theorem standingCpByPosition_one (x : Standing) (l : List Standing) :
    standingCpByPosition (x :: l) 1 = x.cp := by
  simp [standingCpByPosition]

/-- Positions past the end read 0. -/
theorem standingCpByPosition_of_length_lt {l : List Standing} {pos : Nat}
    (h : l.length < pos) :
    standingCpByPosition l pos = 0 := by
  by_cases h0 : pos = 0
  · subst h0
    exact standingCpByPosition_zero l
  · have hb : (pos == 0) = false := by simp [h0]
    have hdrop : l.drop (pos - 1) = [] :=
      List.drop_of_length_le (by omega)
    simp [standingCpByPosition, hb, hdrop]

/-- Position-read pins on the fixture. -/
theorem standingCpByPosition_pins :
    standingCpByPosition standings4 0 = 0 ∧
      standingCpByPosition standings4 1 = 400 ∧
        standingCpByPosition standings4 2 = 300 ∧
          standingCpByPosition standings4 4 = 100 ∧
            standingCpByPosition standings4 5 = 0 := by
  refine ⟨?_, ?_, ?_, ?_, ?_⟩ <;>
    norm_num [standingCpByPosition, standings4]

/-! ## P-HON-18 score generation -/

/-- Generated scaffolds always carry the FY table. -/
theorem generateScores_fy (l : List Standing) (p c : Nat) :
    (generateScores l p c).fy = fyTable := rfl

/-- Generated breakpoints are the floored scaled fractions. -/
theorem generateScores_brk (l : List Standing) (p c : Nat) :
    (generateScores l p c).brk = (brkFractions p).map
      (fun g => floorRat
        (g * (if c == 0 then (l.length : Rat) else (c : Rat)) + 1 / 2)) := rfl

/-- Generated scaffolds carry 14 breakpoints. -/
theorem generateScores_brk_length (l : List Standing) (p c : Nat) :
    (generateScores l p c).brk.length = 14 := by
  rw [generateScores_brk, List.length_map, brkFractions_length]

/-- Breakpoint read `i` (in range) is the floored scaled
fraction `i`. -/
theorem ratAt_generateScores_brk (l : List Standing) (p c i : Nat)
    (h : i < 14) :
    ratAt (generateScores l p c).brk i
      = floorRat (ratAt (brkFractions p) i
          * (if c == 0 then (l.length : Rat) else (c : Rat)) + 1 / 2) := by
  rw [generateScores_brk, ratAt_map_of_lt (by
    rw [brkFractions_length]; exact h)]

/-- One FX step appends exactly one FX value. -/
theorem fxStep_length (l : List Standing) (brk : List Rat) (fc : Rat)
    (st : List Rat × Bool) (k : Nat) :
    (fxStep l brk fc st k).1.length = st.1.length + 1 := by
  obtain ⟨acc, top⟩ := st
  simp only [fxStep]
  split_ifs <;> simp

/-- The FX fold grows by one per index. -/
theorem fxFold_length (l : List Standing) (brk : List Rat) (fc : Rat) :
    ∀ (ks : List Nat) (st : List Rat × Bool),
      (ks.foldl (fxStep l brk fc) st).1.length
        = st.1.length + ks.length := by
  intro ks st
  induction ks generalizing st with
  | nil => simp
  | cons k rest ih =>
      simp only [List.foldl_cons, List.length_cons, ih, fxStep_length]
      omega

/-- One FX step keeps a trailing 0 a trailing 0. -/
theorem fxStep_suffix_zero (l : List Standing) (brk : List Rat) (fc : Rat)
    (st : List Rat × Bool) (k : Nat) {pre : List Rat}
    (h : st.1 = pre ++ [0]) :
    ∃ pre', (fxStep l brk fc st k).1 = pre' ++ [0] := by
  obtain ⟨acc, top⟩ := st
  simp only [] at h
  subst h
  simp only [fxStep]
  split_ifs <;> exact ⟨_ :: pre, rfl⟩

/-- The FX fold keeps its trailing 0. -/
theorem fxFold_suffix_zero (l : List Standing) (brk : List Rat) (fc : Rat) :
    ∀ (ks : List Nat) (st : List Rat × Bool),
      (∃ pre, st.1 = pre ++ [0]) →
        ∃ pre, (ks.foldl (fxStep l brk fc) st).1 = pre ++ [0] := by
  intro ks st hst
  induction ks generalizing st with
  | nil => exact hst
  | cons k rest ih =>
      simp only [List.foldl_cons]
      obtain ⟨pre, hpre⟩ := hst
      exact ih _ (fxStep_suffix_zero l brk fc st k hpre)

/-- P-HON-18: generated scaffolds carry 15 FX points. -/
theorem generateScores_fx_length (l : List Standing) (p c : Nat) :
    (generateScores l p c).fx.length = 15 := by
  unfold generateScores
  dsimp only
  simp only [List.length_append, List.length_reverse, List.length_cons,
    List.length_nil]
  have hf := fxFold_length l
    ((brkFractions p).map (fun g => floorRat
      (g * (if c == 0 then (l.length : Rat) else (c : Rat)) + 1 / 2)))
    ((l.head?.map Standing.cp).getD 0) (List.range 13) ([0], false)
  rw [hf, List.length_range]
  norm_num

/-- P-HON-18: FX[0] is always 0. -/
theorem generateScores_fx_zero (l : List Standing) (p c : Nat) :
    ratAt (generateScores l p c).fx 0 = 0 := by
  obtain ⟨pre, hpre⟩ := fxFold_suffix_zero l
    ((brkFractions p).map (fun g => floorRat
      (g * (if c == 0 then (l.length : Rat) else (c : Rat)) + 1 / 2)))
    ((l.head?.map Standing.cp).getD 0) (List.range 13) ([0], false)
    ⟨[], rfl⟩
  unfold generateScores ratAt
  dsimp only
  rw [hpre]
  simp [List.reverse_append]

/-- Pool-100 breakpoint census, post-1.12 table. -/
theorem generateScores_brk_pool100_post :
    (generateScores [] 10 100).brk
      = [100, 85, 70, 57, 44, 33, 23, 16, 10, 6, 4, 2, 1, 0] := by
  norm_num [generateScores, brkFractions, wowPatch112, floorRat,
    floorRatToInt]

/-- Pool-100 breakpoint census, pre-1.12 table. -/
theorem generateScores_brk_pool100_pre :
    (generateScores [] 9 100).brk
      = [100, 86, 72, 59, 48, 38, 29, 21, 14, 8, 4, 2, 1, 0] := by
  norm_num [generateScores, brkFractions, wowPatch112, floorRat,
    floorRatToInt]

/-- The empty-pool scaffold, whole: all-zero FX under the
pool-100 breakpoints (unreachable in Rust, where
distribution early-returns; modeled as written). -/
theorem generateScores_empty :
    generateScores [] 10 100
      = ⟨[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], fyTable,
          [100, 85, 70, 57, 44, 33, 23, 16, 10, 6, 4, 2, 1, 0]⟩ := by
  norm_num [generateScores, fxStep, standingCpByPosition, ratAt,
    brkFractions, wowPatch112, floorRat, floorRatToInt, truncRatToNat,
    fyTable]
  rw [show List.range 13 = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]
    from rfl]
  norm_num [List.foldl, fxStep, standingCpByPosition, ratAt, truncRatToNat,
    floorRatToInt]

/-- The empty-pool FX is fifteen zeros. -/
theorem generateScores_empty_fx :
    (generateScores [] 10 100).fx
      = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0] := by
  rw [generateScores_empty]

/-- The fixture scaffold, whole: breakpoints floor at the
pool-4 positions and the top-fill lands the leader CP at
FX[8] before the zeros. -/
theorem generateScores_standings4 :
    generateScores standings4 10 0
      = ⟨[0, 150, 150, 250, 250, 350, 350, 350, 400, 0, 0, 0, 0, 0, 0],
          fyTable, [4, 3, 3, 2, 2, 1, 1, 1, 0, 0, 0, 0, 0, 0]⟩ := by
  norm_num [generateScores, fxStep, standingCpByPosition, ratAt,
    brkFractions, wowPatch112, floorRat, floorRatToInt, truncRatToNat,
    standings4, fyTable]
  rw [show List.range 13 = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]
    from rfl]
  norm_num [List.foldl, fxStep, standingCpByPosition, ratAt, truncRatToNat,
    floorRatToInt, standings4]

/-! ## P-HON-19 RP earning -/

/-- The earning scan never passes index 14. -/
theorem earningIndex_le_14 (sc : HonorScores) (cp : Rat) :
    earningIndex sc cp ≤ 14 := by
  unfold earningIndex
  have h : ∀ (l : List Nat) (i : Nat), i ≤ 14 →
      (l.foldl (fun i _ =>
        if i < 14 && ratAt sc.brk i > 0 && ratAt sc.fx i ≤ cp
        then i + 1 else i) i) ≤ 14 := by
    intro l i hi
    induction l generalizing i with
    | nil => exact hi
    | cons _ _ ih =>
        simp only [List.foldl_cons]
        apply ih
        split_ifs with hif
        · simp only [Bool.and_eq_true, decide_eq_true_eq] at hif
          omega
        · exact hi
  exact h (List.range 15) 0 (by omega)

/-- With no positive first breakpoint the scan never starts. -/
theorem earningIndex_eq_zero_of_brk0 (sc : HonorScores) (cp : Rat)
    (h : ratAt sc.brk 0 ≤ 0) :
    earningIndex sc cp = 0 := by
  unfold earningIndex
  have hstep :
      (if (0 : Nat) < 14 && ratAt sc.brk 0 > 0 && ratAt sc.fx 0 ≤ cp
        then (0 : Nat) + 1 else 0) = 0 := by
    simp [show ¬ ratAt sc.brk 0 > 0 by linarith]
  have hfold : ∀ l : List Nat,
      l.foldl (fun i _ =>
        if i < 14 && ratAt sc.brk i > 0 && ratAt sc.fx i ≤ cp
        then i + 1 else i) 0 = 0 := by
    intro l
    induction l with
    | nil => rfl
    | cons y ys ih =>
        simp only [List.foldl_cons, hstep]
        exact ih
  exact hfold (List.range 15)

/-- Below FX[0] the scan never starts — the reachable half
of EXC-HON-4 (the guarded `i = 0` read; the Rust guard is
modeled at `rpEarning`, never closed). -/
theorem earningIndex_eq_zero_of_cp_lt_fx0 (sc : HonorScores) (cp : Rat)
    (h : cp < ratAt sc.fx 0) :
    earningIndex sc cp = 0 := by
  unfold earningIndex
  have hstep :
      (if (0 : Nat) < 14 && ratAt sc.brk 0 > 0 && ratAt sc.fx 0 ≤ cp
        then (0 : Nat) + 1 else 0) = 0 := by
    simp [show ¬ ratAt sc.fx 0 ≤ cp by linarith]
  have hfold : ∀ l : List Nat,
      l.foldl (fun i _ =>
        if i < 14 && ratAt sc.brk i > 0 && ratAt sc.fx i ≤ cp
        then i + 1 else i) 0 = 0 := by
    intro l
    induction l with
    | nil => rfl
    | cons y ys ih =>
        simp only [List.foldl_cons, hstep]
        exact ih
  exact hfold (List.range 15)

/-- At scan index 0 the earning is FY[0]. -/
theorem rpEarning_of_index_zero (sc : HonorScores) (cp : Rat)
    (h : earningIndex sc cp = 0) :
    rpEarning cp sc = ratAt sc.fy 0 := by
  unfold rpEarning
  dsimp only
  rw [h]
  simp

/-- Negative CP earns nothing on a generated scaffold
(FX[0] = 0 stops the scan; FY[0] = 0). -/
theorem rpEarning_neg_of_generated (l : List Standing) (p c : Nat)
    {cp : Rat} (h : cp < 0) :
    rpEarning cp (generateScores l p c) = 0 := by
  have hfx : cp < ratAt (generateScores l p c).fx 0 := by
    rw [generateScores_fx_zero]
    exact h
  rw [rpEarning_of_index_zero _ cp
    (earningIndex_eq_zero_of_cp_lt_fx0 _ cp hfx), generateScores_fy]
  exact (ratAt_fyTable_pins).1

/-- Interpolation sandwich: on the interpolation branch the
earning lies between the two bounding FY values. -/
theorem rpEarning_interp_bounds (sc : HonorScores) (cp : Rat)
    (hi : 0 < earningIndex sc cp)
    (hgt : ratAt sc.fx (earningIndex sc cp) > cp)
    (hge : cp ≥ ratAt sc.fx (earningIndex sc cp - 1)) :
    min (ratAt sc.fy (earningIndex sc cp - 1))
        (ratAt sc.fy (earningIndex sc cp))
      ≤ rpEarning cp sc ∧
    rpEarning cp sc
      ≤ max (ratAt sc.fy (earningIndex sc cp - 1))
          (ratAt sc.fy (earningIndex sc cp)) := by
  unfold rpEarning
  dsimp only
  split_ifs with hcond
  · have hb : (0 : Rat)
        < ratAt sc.fx (earningIndex sc cp)
          - ratAt sc.fx (earningIndex sc cp - 1) := by linarith
    have ht0 : (0 : Rat)
        ≤ (cp - ratAt sc.fx (earningIndex sc cp - 1))
          / (ratAt sc.fx (earningIndex sc cp)
            - ratAt sc.fx (earningIndex sc cp - 1)) :=
      div_nonneg (by linarith) hb.le
    have ht1 : (cp - ratAt sc.fx (earningIndex sc cp - 1))
          / (ratAt sc.fx (earningIndex sc cp)
            - ratAt sc.fx (earningIndex sc cp - 1)) ≤ 1 := by
      rw [div_le_iff₀ hb]
      linarith
    have hterm : (ratAt sc.fy (earningIndex sc cp)
          - ratAt sc.fy (earningIndex sc cp - 1))
          * (cp - ratAt sc.fx (earningIndex sc cp - 1))
          / (ratAt sc.fx (earningIndex sc cp)
            - ratAt sc.fx (earningIndex sc cp - 1))
        = (ratAt sc.fy (earningIndex sc cp)
          - ratAt sc.fy (earningIndex sc cp - 1))
          * ((cp - ratAt sc.fx (earningIndex sc cp - 1))
            / (ratAt sc.fx (earningIndex sc cp)
              - ratAt sc.fx (earningIndex sc cp - 1))) := by
      rw [mul_div_assoc]
    rw [hterm]
    rcases le_total (ratAt sc.fy (earningIndex sc cp - 1))
        (ratAt sc.fy (earningIndex sc cp)) with huv | huv
    · rw [min_eq_left huv, max_eq_right huv]
      constructor
      · have : (0 : Rat) ≤ (ratAt sc.fy (earningIndex sc cp)
            - ratAt sc.fy (earningIndex sc cp - 1))
            * ((cp - ratAt sc.fx (earningIndex sc cp - 1))
              / (ratAt sc.fx (earningIndex sc cp)
                - ratAt sc.fx (earningIndex sc cp - 1))) :=
          mul_nonneg (by linarith) ht0
        linarith
      · have hid : (ratAt sc.fy (earningIndex sc cp)
              - ratAt sc.fy (earningIndex sc cp - 1))
            - (ratAt sc.fy (earningIndex sc cp)
              - ratAt sc.fy (earningIndex sc cp - 1))
            * ((cp - ratAt sc.fx (earningIndex sc cp - 1))
              / (ratAt sc.fx (earningIndex sc cp)
                - ratAt sc.fx (earningIndex sc cp - 1)))
          = (ratAt sc.fy (earningIndex sc cp)
              - ratAt sc.fy (earningIndex sc cp - 1))
            * (1 - (cp - ratAt sc.fx (earningIndex sc cp - 1))
              / (ratAt sc.fx (earningIndex sc cp)
                - ratAt sc.fx (earningIndex sc cp - 1))) := by ring
        have hprod : (0 : Rat)
            ≤ (ratAt sc.fy (earningIndex sc cp)
              - ratAt sc.fy (earningIndex sc cp - 1))
            * (1 - (cp - ratAt sc.fx (earningIndex sc cp - 1))
              / (ratAt sc.fx (earningIndex sc cp)
                - ratAt sc.fx (earningIndex sc cp - 1))) :=
          mul_nonneg (by linarith) (by linarith [ht1])
        linarith [hid, hprod]
    · rw [min_eq_right huv, max_eq_left huv]
      constructor
      · have hid : (ratAt sc.fy (earningIndex sc cp)
              - ratAt sc.fy (earningIndex sc cp - 1))
            * ((cp - ratAt sc.fx (earningIndex sc cp - 1))
              / (ratAt sc.fx (earningIndex sc cp)
                - ratAt sc.fx (earningIndex sc cp - 1)))
            + ratAt sc.fy (earningIndex sc cp - 1)
          = ratAt sc.fy (earningIndex sc cp)
            + (ratAt sc.fy (earningIndex sc cp - 1)
              - ratAt sc.fy (earningIndex sc cp))
            * (1 - (cp - ratAt sc.fx (earningIndex sc cp - 1))
              / (ratAt sc.fx (earningIndex sc cp)
                - ratAt sc.fx (earningIndex sc cp - 1))) := by ring
        have hprod : (0 : Rat)
            ≤ (ratAt sc.fy (earningIndex sc cp - 1)
              - ratAt sc.fy (earningIndex sc cp))
            * (1 - (cp - ratAt sc.fx (earningIndex sc cp - 1))
              / (ratAt sc.fx (earningIndex sc cp)
                - ratAt sc.fx (earningIndex sc cp - 1))) :=
          mul_nonneg (by linarith) (by linarith [ht1])
        linarith [hid, hprod]
      · have : (ratAt sc.fy (earningIndex sc cp)
              - ratAt sc.fy (earningIndex sc cp - 1))
            * ((cp - ratAt sc.fx (earningIndex sc cp - 1))
              / (ratAt sc.fx (earningIndex sc cp)
                - ratAt sc.fx (earningIndex sc cp - 1))) ≤ 0 :=
          mul_nonpos_of_nonpos_of_nonneg (by linarith) ht0
        linarith
  · simp only [Bool.and_eq_true, decide_eq_true_eq] at hcond
    exact (hcond ⟨⟨hi, hgt⟩, hge⟩).elim

/-- Off the interpolation branch the earning is the FY at
the scan stop. -/
theorem rpEarning_of_not_guard (sc : HonorScores) (cp : Rat)
    (h : ¬ (0 < earningIndex sc cp ∧
        ratAt sc.fx (earningIndex sc cp) > cp ∧
          cp ≥ ratAt sc.fx (earningIndex sc cp - 1))) :
    rpEarning cp sc = ratAt sc.fy (earningIndex sc cp) := by
  unfold rpEarning
  dsimp only
  split_ifs with hcond
  · simp only [Bool.and_eq_true, decide_eq_true_eq] at hcond
    exact absurd ⟨hcond.1.1, hcond.1.2, hcond.2⟩ h
  · rfl

/-- On every generated scaffold the earning lies in
`[0, 13000]`, for every CP. -/
theorem rpEarning_generated_bounds (l : List Standing) (p c : Nat)
    (cp : Rat) :
    0 ≤ rpEarning cp (generateScores l p c) ∧
      rpEarning cp (generateScores l p c) ≤ 13000 := by
  by_cases hcp : cp < 0
  · rw [rpEarning_neg_of_generated l p c hcp]
    norm_num
  · by_cases hg : 0 < earningIndex (generateScores l p c) cp ∧
        ratAt (generateScores l p c).fx (earningIndex (generateScores l p c) cp)
          > cp ∧
          cp ≥ ratAt (generateScores l p c).fx
            (earningIndex (generateScores l p c) cp - 1)
    · have hb := rpEarning_interp_bounds (generateScores l p c) cp hg.1
        hg.2.1 hg.2.2
      rw [generateScores_fy] at hb
      have hu := ratAt_fyTable_bounds (earningIndex (generateScores l p c) cp - 1)
      have hv := ratAt_fyTable_bounds (earningIndex (generateScores l p c) cp)
      exact ⟨le_trans (le_min hu.1 hv.1) hb.1,
        le_trans hb.2 (max_le hu.2 hv.2)⟩
    · rw [rpEarning_of_not_guard _ cp hg, generateScores_fy]
      exact ratAt_fyTable_bounds _

/-- Interpolation midpoint pin on the fixture scaffold: CP
200 sits halfway between FX 150 and 250, earning halfway
between FY 1000 and 2000. -/
theorem rpEarning_standings4_midpoint :
    rpEarning 200 (generateScores standings4 10 0) = 1500 := by
  rw [generateScores_standings4]
  norm_num [rpEarning, earningIndex, ratAt, fyTable]
  rw [show List.range 15 = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14]
    from rfl]
  norm_num [List.foldl, rpEarning, earningIndex, ratAt, fyTable]

/-- At the fixture top CP the earning stops at FY[8]. -/
theorem rpEarning_standings4_top :
    rpEarning 400 (generateScores standings4 10 0) = 7000 := by
  rw [generateScores_standings4]
  norm_num [rpEarning, earningIndex, ratAt, fyTable]
  rw [show List.range 15 = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14]
    from rfl]
  norm_num [List.foldl, rpEarning, earningIndex, ratAt, fyTable]

/-- The empty scaffold earns FY[13] at zero CP (all-zero FX
never stops the scan until the zero breakpoint) — modeled
as written; unreachable through distribution. -/
theorem rpEarning_empty_scaffold_pin :
    rpEarning 0 (generateScores [] 10 100) = 12000 := by
  rw [generateScores_empty]
  norm_num [rpEarning, earningIndex, ratAt, fyTable]
  rw [show List.range 15 = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14]
    from rfl]
  norm_num [List.foldl, rpEarning, earningIndex, ratAt, fyTable]

/-! ## P-HON-20 RP decay -/

/-- Decay never drops rank points more than 2500 in a week. -/
theorem rpDecay_ge (e rp m : Rat) : rp - 2500 ≤ rpDecay e rp m := by
  unfold rpDecay
  dsimp only
  split_ifs <;> linarith

/-- Earning at or below the decay amount never gains. -/
theorem rpDecay_le_of_earning_le_decay {e rp m : Rat}
    (h : e ≤ floorRat (m * rp + 1 / 2)) :
    rpDecay e rp m ≤ rp := by
  unfold rpDecay
  dsimp only
  split_ifs <;> linarith

/-- More earning never yields fewer new rank points. -/
theorem rpDecay_mono_earning {e1 e2 : Rat} (h : e1 ≤ e2) (rp m : Rat) :
    rpDecay e1 rp m ≤ rpDecay e2 rp m := by
  unfold rpDecay
  dsimp only
  split_ifs <;> linarith

/-- Decay of nothing is nothing, at any multiplier. -/
theorem rpDecay_zero_zero (m : Rat) : rpDecay 0 0 m = 0 := by
  norm_num [rpDecay, floorRat, floorRatToInt]

/-- Decay pins at the default multiplier: the halved loss,
the exact -2500 boundary (kept, since the floor test is
strict), past it (floored), and a pure gain. -/
theorem rpDecay_pins :
    rpDecay 0 10000 (1 / 5) = 9000 ∧ rpDecay 0 25000 (1 / 5) = 22500 ∧
      rpDecay 0 30000 (1 / 5) = 27500 ∧ rpDecay 13000 0 (1 / 5) = 13000 ∧
        rpDecay 1000 10000 (1 / 5) = 9500 := by
  refine ⟨?_, ?_, ?_, ?_, ?_⟩ <;>
    norm_num [rpDecay, floorRat, floorRatToInt]

/-! ## P-HON-22 score updates and distribution -/

/-- First-match update preserves length. -/
theorem updateScoreByGuid_length (scores : List WeeklyScore) (g : Nat)
    (f : WeeklyScore → WeeklyScore) :
    (updateScoreByGuid scores g f).length = scores.length := by
  induction scores with
  | nil => rfl
  | cons s rest ih =>
      simp only [updateScoreByGuid]
      split_ifs <;> simp [ih]

/-- Presence is exactly a matching guid in the list. -/
theorem hasScore_iff (scores : List WeeklyScore) (g : Nat) :
    hasScore scores g = true ↔ ∃ s ∈ scores, s.guid = g := by
  simp [hasScore]

/-- Updating a guid that is not present changes nothing. -/
theorem updateScoreByGuid_of_not_present {scores : List WeeklyScore}
    {g : Nat} (h : hasScore scores g = false)
    (f : WeeklyScore → WeeklyScore) :
    updateScoreByGuid scores g f = scores := by
  induction scores with
  | nil => rfl
  | cons s rest ih =>
      have h2 : (s.guid == g) = false ∧ hasScore rest g = false := by
        simpa [hasScore] using h
      simp [updateScoreByGuid, h2.1, ih h2.2]

/-- A matching head is updated in place, tail untouched
(first match only). -/
theorem updateScoreByGuid_head {s : WeeklyScore} {g : Nat} (h : s.guid = g)
    (rest : List WeeklyScore) (f : WeeklyScore → WeeklyScore) :
    updateScoreByGuid (s :: rest) g f = f s :: rest := by
  have hb : (s.guid == g) = true := by simp [h]
  simp [updateScoreByGuid, hb]

/-- Guid-preserving updates keep every score's guid traced
to an original score. -/
theorem updateScoreByGuid_guid_mem {f : WeeklyScore → WeeklyScore}
    (hf : ∀ s, (f s).guid = s.guid) :
    ∀ {scores : List WeeklyScore} {g : Nat} {t : WeeklyScore},
      t ∈ updateScoreByGuid scores g f →
        ∃ s ∈ scores, s.guid = t.guid := by
  intro scores g t ht
  induction scores with
  | nil => simp [updateScoreByGuid] at ht
  | cons s rest ih =>
      simp only [updateScoreByGuid] at ht
      split_ifs at ht
      · rw [List.mem_cons] at ht
        rcases ht with rfl | ht
        · exact ⟨s, by simp, (hf s).symm⟩
        · exact ⟨t, List.mem_cons_of_mem s ht, rfl⟩
      · rw [List.mem_cons] at ht
        rcases ht with hts | ht
        · exact ⟨s, by simp, by rw [hts]⟩
        · obtain ⟨s0, hs0, hg⟩ := ih ht
          exact ⟨s0, List.mem_cons_of_mem s hs0, hg⟩

/-- Distribution fold invariants: length stands, and every
score keeps an original guid (the per-score update touches
only earning/newRp/standing). -/
theorem distributeRankPoints_fold_invariants (sc : HonorScores) (m : Rat) :
    ∀ (list : List Standing) (acc : List WeeklyScore × Nat),
      ((list.foldl (fun acc st =>
        let (scores, position) := acc
        if hasScore scores st.guid then
          (updateScoreByGuid scores st.guid fun s =>
            let earning := rpEarning s.cp sc
            { s with
              earning := earning
              newRp := min (rpDecay earning s.oldRp m)
                (maximumRpAtLevel s.level)
              standing := position }
          , position + 1)
        else acc) acc).1.length = acc.1.length) ∧
      (∀ t ∈ (list.foldl (fun acc st =>
        let (scores, position) := acc
        if hasScore scores st.guid then
          (updateScoreByGuid scores st.guid fun s =>
            let earning := rpEarning s.cp sc
            { s with
              earning := earning
              newRp := min (rpDecay earning s.oldRp m)
                (maximumRpAtLevel s.level)
              standing := position }
          , position + 1)
        else acc) acc).1,
        ∃ s ∈ acc.1, s.guid = t.guid) := by
  intro list acc
  induction list generalizing acc with
  | nil =>
      exact ⟨rfl, fun t ht => ⟨t, ht, rfl⟩⟩
  | cons st rest ih =>
      simp only [List.foldl_cons]
      obtain ⟨scores, position⟩ := acc
      dsimp only
      by_cases hpres : hasScore scores st.guid = true
      · rw [ite_eq_left hpres]
        have h := ih (acc := (updateScoreByGuid scores st.guid (fun s =>
          let earning := rpEarning s.cp sc
          { s with
            earning := earning
            newRp := min (rpDecay earning s.oldRp m)
              (maximumRpAtLevel s.level)
            standing := position }), position + 1))
        refine ⟨?_, ?_⟩
        · rw [h.1]
          exact updateScoreByGuid_length _ _ _
        · intro t ht
          obtain ⟨s1, hs1, hg1⟩ := h.2 t ht
          obtain ⟨s0, hs0, hg0⟩ :=
            updateScoreByGuid_guid_mem (f := fun s =>
              let earning := rpEarning s.cp sc
              { s with
                earning := earning
                newRp := min (rpDecay earning s.oldRp m)
                  (maximumRpAtLevel s.level)
                standing := position }) (fun s => rfl) hs1
          exact ⟨s0, hs0, hg0.trans hg1⟩
      · rw [ite_eq_right hpres]
        exact ih (acc := (scores, position))

/-- P-HON-22: an empty standing list distributes nothing. -/
theorem distributeRankPoints_nil (scores : List WeeklyScore)
    (sc : HonorScores) (m : Rat) :
    distributeRankPoints scores [] sc m = scores := rfl

/-- P-HON-22: distribution preserves the score count. -/
theorem distributeRankPoints_length (scores : List WeeklyScore)
    (list : List Standing) (sc : HonorScores) (m : Rat) :
    (distributeRankPoints scores list sc m).length = scores.length := by
  unfold distributeRankPoints
  exact (distributeRankPoints_fold_invariants sc m list (scores, 1)).1

/-- P-HON-22: distributed scores keep original guids. -/
theorem distributeRankPoints_guid_mem (scores : List WeeklyScore)
    (list : List Standing) (sc : HonorScores) (m : Rat)
    {t : WeeklyScore} (ht : t ∈ distributeRankPoints scores list sc m) :
    ∃ s ∈ scores, s.guid = t.guid := by
  unfold distributeRankPoints at ht
  exact (distributeRankPoints_fold_invariants sc m list (scores, 1)).2 t ht

/-- A degenerate scaffold whose zero breakpoint stops every
scan at FY[0] = 0 (distribution pins). -/
def trivialScores : HonorScores := ⟨[0], fyTable, [0]⟩

/-- Every earning against the degenerate scaffold is 0. -/
theorem rpEarning_trivial (cp : Rat) : rpEarning cp trivialScores = 0 := by
  have h0 : earningIndex trivialScores cp = 0 :=
    earningIndex_eq_zero_of_brk0 trivialScores cp (le_of_eq (ratAt_zero 0 []))
  rw [rpEarning_of_index_zero _ cp h0]
  exact (ratAt_fyTable_pins).1

/-- A one-score fixture for distribution pins. -/
def weeklyScore1 : WeeklyScore :=
  ⟨1, 60, 1, 1, 20, 0, 300, 10000, 0, 0, 0, 5⟩

/-- Distribution pin: standing 1, zero earning against the
degenerate scaffold, decayed 10000 to 9000 under the cap. -/
theorem distributeRankPoints_pin :
    distributeRankPoints [weeklyScore1] [⟨1, 300⟩] trivialScores (1 / 5)
      = [⟨1, 60, 1, 1, 20, 0, 300, 10000, 9000, 0, 1, 5⟩] := by
  norm_num [distributeRankPoints, hasScore, updateScoreByGuid,
    rpEarning_trivial, rpDecay, maximumRpAtLevel, floorRat, floorRatToInt,
    weeklyScore1]

/-- Distribution pin: a phantom standing first does not
advance the counter — the real row still gets standing 1. -/
theorem distributeRankPoints_phantom_pin :
    distributeRankPoints [weeklyScore1] [⟨99, 999⟩, ⟨1, 300⟩]
        trivialScores (1 / 5)
      = [⟨1, 60, 1, 1, 20, 0, 300, 10000, 9000, 0, 1, 5⟩] := by
  norm_num [distributeRankPoints, hasScore, updateScoreByGuid,
    rpEarning_trivial, rpDecay, maximumRpAtLevel, floorRat, floorRatToInt,
    weeklyScore1]

/-! ## P-HON-20/22 inactive decay -/

/-- No inactive standings, no decay. -/
theorem inactiveDecay_nil (scores : List WeeklyScore) (m : Rat) :
    inactiveDecay scores [] m = scores := rfl

/-- Inactive decay preserves the score count. -/
theorem inactiveDecay_length (scores : List WeeklyScore)
    (inactive : List Standing) (m : Rat) :
    (inactiveDecay scores inactive m).length = scores.length := by
  unfold inactiveDecay
  have hgen : ∀ (l : List Standing) (acc : List WeeklyScore),
      (l.foldl (fun scores st =>
        updateScoreByGuid scores st.guid fun s =>
          { s with
            newRp := finiteRat (rpDecay 0 s.oldRp m) }) acc).length
        = acc.length := by
    intro l acc
    induction l generalizing acc with
    | nil => rfl
    | cons st rest ih =>
        simp only [List.foldl_cons, ih, updateScoreByGuid_length]
  exact hgen inactive scores

/-- One inactive row decays at zero earning, finite-wrapped
(the identity here), standing untouched. -/
theorem inactiveDecay_single (s : WeeklyScore) (m : Rat) :
    inactiveDecay [s] [⟨s.guid, 0⟩] m
      = [{ s with newRp := rpDecay 0 s.oldRp m }] := by
  simp [inactiveDecay, updateScoreByGuid, finiteRat_eq]

/-- Inactive-decay pin at the default multiplier. -/
theorem inactiveDecay_pin :
    inactiveDecay [weeklyScore1] [⟨1, 300⟩] (1 / 5)
      = [⟨1, 60, 1, 1, 20, 0, 300, 10000, 9000, 0, 0, 5⟩] := by
  norm_num [inactiveDecay, updateScoreByGuid, rpDecay, floorRat,
    floorRatToInt, finiteRat, weeklyScore1]

/-! ## P-HON-22 flush rows -/

/-- Flush pass-through columns. -/
theorem flushUpdateFor_fields (s : WeeklyScore) :
    (flushUpdateFor s).guid = s.guid ∧
      (flushUpdateFor s).standing = s.standing ∧
        (flushUpdateFor s).lastWeekHk = s.hk ∧
          (flushUpdateFor s).storedHkAdd = s.hk ∧
            (flushUpdateFor s).storedDkAdd = s.dk :=
  ⟨rfl, rfl, rfl, rfl, rfl⟩

/-- EXC-HON-5 at the flush: stored rank points are the
one-decimal rounding of the new RP (finite wrap is the
identity here). -/
theorem flushUpdateFor_rankPoints (s : WeeklyScore) :
    (flushUpdateFor s).rankPoints = round1 s.newRp := rfl

/-- EXC-HON-5 at the flush: stored last-week CP likewise. -/
theorem flushUpdateFor_lastWeekCp (s : WeeklyScore) :
    (flushUpdateFor s).lastWeekCp = round1 s.cp := rfl

/-- The flushed highest rank rises on a strictly greater
positive DB-calculated visual. -/
theorem flushUpdateFor_highest_of_gt (s : WeeklyScore)
    (h1 : (calculateRankDb s.newRp).2 > 0)
    (h2 : (calculateRankDb s.newRp).2 > visualOfRank s.highestRank) :
    (flushUpdateFor s).highestRank = (calculateRankDb s.newRp).1 := by
  simp [flushUpdateFor, h1, h2]

/-- Otherwise the flushed highest rank stands. -/
theorem flushUpdateFor_highest_of_not (s : WeeklyScore)
    (h : ¬ ((calculateRankDb s.newRp).2 > 0 ∧
        (calculateRankDb s.newRp).2 > visualOfRank s.highestRank)) :
    (flushUpdateFor s).highestRank = s.highestRank := by
  simp [flushUpdateFor, h]

/-- P-HON-22 agreement at the flush: by
`calculateRankDb_eq_calculateRank` the highest-rank update
reads identically on the entity calculator and the stored
highest info — the cross-calculator obligation the model
slice recorded, discharged. -/
theorem flushUpdateFor_highestRank_eq_calculateRank (s : WeeklyScore) :
    (flushUpdateFor s).highestRank
      = if (calculateRank s.newRp).visualRank > 0 &&
            (calculateRank s.newRp).visualRank
              > (highestRankInfo s.highestRank).visualRank
        then (calculateRank s.newRp).rank
        else s.highestRank := by
  unfold flushUpdateFor
  dsimp only
  rw [calculateRankDb_eq_calculateRank, ← highestRankInfo_visual]

/-- Flush pin, by computation: 60000 new RP reaches rank 18
over a stored rank 5; CP 123.47 rounds to 123.5. -/
theorem flushUpdateFor_pin :
    flushUpdateFor ⟨3, 60, 1, 1, 20, 2, 12347 / 100, 0, 60000, 0, 4, 5⟩
      = ⟨3, 18, 60000, 4, 20, 20, 2, 247 / 2⟩ := by
  norm_num [flushUpdateFor, calculateRankDb, visualOfRank, round1,
    roundHalfAwayToInt, floorRatToInt, truncRatToNat, finiteRat,
    negativeHonorRankCount]

/-- Flush pin: a small new RP keeps a stored top rank. -/
theorem flushUpdateFor_pin_keep_highest :
    flushUpdateFor ⟨3, 60, 1, 1, 20, 2, 10, 0, 100, 0, 4, 18⟩
      = ⟨3, 18, 100, 4, 20, 20, 2, 10⟩ := by
  norm_num [flushUpdateFor, calculateRankDb, visualOfRank, round1,
    roundHalfAwayToInt, floorRatToInt, truncRatToNat, finiteRat,
    negativeHonorRankCount]

/-! ## City protectors -/

/-- No candidates, no protector. -/
theorem cityProtectorForRace_nil (race : Nat) :
    cityProtectorForRace race [] = none := rfl

/-- Protector pins: the smallest positive standing wins,
ties resolve in input order, standing 0 and other races are
ignored. -/
theorem cityProtectorForRace_pins :
    cityProtectorForRace 1 [⟨5, 1, 3⟩, ⟨9, 1, 1⟩, ⟨7, 1, 2⟩] = some 9 ∧
      cityProtectorForRace 1 [⟨5, 1, 1⟩, ⟨9, 1, 1⟩] = some 5 ∧
        cityProtectorForRace 1 [⟨5, 1, 0⟩] = none ∧
          cityProtectorForRace 1 [⟨5, 2, 1⟩] = none := by
  decide

/-- At most one protector per vanilla race. -/
theorem cityProtectorGuids_length_le (cands : List CityCandidate) :
    (cityProtectorGuids cands).length ≤ 8 := by
  unfold cityProtectorGuids
  have h := List.length_filterMap_le
    (fun i => cityProtectorForRace (i + 1) cands) (List.range 8)
  simpa using h

/-- Protector GUIDs come out in race order 1..8, skipping
races with no positive standing. -/
theorem cityProtectorGuids_pin :
    cityProtectorGuids [⟨11, 1, 2⟩, ⟨12, 1, 1⟩, ⟨13, 2, 5⟩, ⟨14, 3, 0⟩]
      = [12, 13] := by
  decide

/-! ## P-HON-22 CP row retention -/

/-- Retention keeps exactly the rows dated at or after the
week end. -/
theorem mem_retainedCpRows {rows : List WeeklyCpRow} {weekEnd : Nat}
    {r : WeeklyCpRow} :
    r ∈ retainedCpRows rows weekEnd ↔ r ∈ rows ∧ weekEnd ≤ r.date := by
  simp [retainedCpRows]

/-- Retention never grows the row list. -/
theorem retainedCpRows_length_le (rows : List WeeklyCpRow) (weekEnd : Nat) :
    (retainedCpRows rows weekEnd).length ≤ rows.length := by
  unfold retainedCpRows
  exact List.length_filter_le _ _

/-- Retention boundary pin: the week-end row itself is kept
(the second-granular boundary both sides model at day
grain), the day before is dropped. -/
theorem retainedCpRows_boundary_pin :
    retainedCpRows [⟨1, 1, 10, 99⟩, ⟨1, 1, 10, 100⟩, ⟨1, 1, 10, 101⟩] 100
      = [⟨1, 1, 10, 100⟩, ⟨1, 1, 10, 101⟩] := by
  norm_num [retainedCpRows]

end AzerothSpec.Honor
