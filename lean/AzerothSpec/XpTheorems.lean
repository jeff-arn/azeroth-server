import Mathlib.Tactic
import AzerothSpec.Xp

/-!
T1 XP theorems (Phase 0, slice 4) — proven properties of the model in
`AzerothSpec.Xp` (reqs XP-1..XP-7, `agent-docs/spec-mapping.md`).

Every theorem here is about the Lean model only. No result assumes
anything about Rust or C++ code: fidelity of the model to `xp.rs` is
established by the slice-5 DRT (golden-vector diff), not by axioms in
this file. Axiom audit for every theorem below lives in
`AzerothSpec.XpAxiomAudit` (`#print axioms`).

Scope note (client range): several properties are stated for player
levels `p < 61`, the levels the 1.12.1 client allows (max level 60).
That restriction is load-bearing, not incidental: the link invariant
`p - grayLevel p ≤ zeroDifference p` fails beyond it
(`sub_grayLevel_gt_zeroDifference_at_100`), because `grayLevel`
diverges from `p` linearly above level 40 while `zeroDifference` is
capped at 17. The Rust/C++ formulas extrapolate the same way, so the
model keeps the unrestricted definitions and the theorems carry the
client-range hypothesis where (and only where) truth needs it.

Former EXC-1 (victim-IsPet `0.75` factor, Formulas.h:165-166),
closed by W2a (JEF-314): the factor is now a model argument and these
theorems pin it. `creatureXpGain_baseline_equal_level` pins the
non-pet value; `creatureXpGain_pet_*` pins the pet-victim values,
including the elite+pet composed behavior whose C++ divergence
(rank-only elite vs `IsElite` false for pets) stays named in
`agent-docs/spec-mapping.md` as a residual, out of W2a scope.

Proof methods are decidable/Nat automation (`decide`, `omega`,
`split_ifs`) plus `norm_num`/`linarith` for the `Rat` arithmetic that
kernel reduction cannot evaluate. The model file stays import-free;
only this proofs file depends on Mathlib tactics.
-/
namespace AzerothSpec.Xp

/-- Successor-step monotonicity lifted to all `a ≤ b`, over `Nat`
functions. Shared by the XP-1 and XP-2 monotonicity theorems. -/
theorem monotone_of_le_succ (f : Nat → Nat) (hstep : ∀ n, f n ≤ f (n + 1)) :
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

/-! ## XP-1 `grayLevel` -/

/-- XP-1 branch equation: levels 0--5 have gray level 0. -/
theorem grayLevel_of_le_five {p : Nat} (h : p ≤ 5) : grayLevel p = 0 := by
  unfold grayLevel
  rw [ite_eq_left h]

/-- XP-1 branch equation: the middle branch (`5 < p ≤ 39`). -/
theorem grayLevel_mid {p : Nat} (h1 : 5 < p) (h2 : p ≤ 39) :
    grayLevel p = p - 5 - p / 10 := by
  unfold grayLevel
  rw [ite_eq_right (by omega), ite_eq_left h2]

/-- XP-1 branch equation: the high branch (`39 < p`). -/
theorem grayLevel_high {p : Nat} (h : 39 < p) :
    grayLevel p = p - 1 - p / 5 := by
  unfold grayLevel
  rw [ite_eq_right (by omega), ite_eq_right (by omega)]

/-- XP-1 bound: the gray level never exceeds the player level. -/
theorem grayLevel_le (p : Nat) : grayLevel p ≤ p := by
  unfold grayLevel
  split_ifs <;> omega

/-- XP-1 strict bound: every positive level has a gray level below it,
so an equal-level victim is never gray. -/
theorem grayLevel_lt {p : Nat} (h : 0 < p) : grayLevel p < p := by
  unfold grayLevel
  split_ifs <;> omega

/-- XP-1 characterization: gray level 0 exactly on levels 0--5, so a
level-5-or-lower player gets XP from every victim of level ≥ 1. -/
theorem grayLevel_eq_zero_iff (p : Nat) : grayLevel p = 0 ↔ p ≤ 5 := by
  unfold grayLevel
  split_ifs <;> omega

/-- XP-1 one-step monotonicity. -/
theorem grayLevel_le_succ (p : Nat) : grayLevel p ≤ grayLevel (p + 1) := by
  unfold grayLevel
  split_ifs <;> omega

/-- XP-1 monotonicity: higher-level players have gray levels at least
as high. -/
theorem grayLevel_mono {a b : Nat} (h : a ≤ b) : grayLevel a ≤ grayLevel b :=
  monotone_of_le_succ grayLevel grayLevel_le_succ h

/-- XP-1 boundary values at every branch threshold, by computation. -/
theorem grayLevel_boundaries :
    grayLevel 0 = 0 ∧ grayLevel 5 = 0 ∧ grayLevel 6 = 1 ∧
      grayLevel 39 = 31 ∧ grayLevel 40 = 31 ∧ grayLevel 60 = 47 := by
  decide

/-- XP-1 on the client range: no gray level above 47 (the level-60
value), by monotonicity. -/
theorem grayLevel_le_47_of_le_60 {p : Nat} (h : p ≤ 60) : grayLevel p ≤ 47 := by
  have h60 : grayLevel 60 = 47 := by decide
  rw [← h60]
  exact grayLevel_mono h

/-! ## XP-2 `zeroDifference` -/

/-- XP-2 bounds: the zero difference always lies in `[5, 17]`. -/
theorem zeroDifference_bounds (p : Nat) :
    5 ≤ zeroDifference p ∧ zeroDifference p ≤ 17 := by
  unfold zeroDifference
  split_ifs <;> omega

/-- XP-2 positivity; in particular the XP-3 divisor is never zero. -/
theorem zeroDifference_pos (p : Nat) : 0 < zeroDifference p :=
  lt_of_lt_of_le (by norm_num) (zeroDifference_bounds p).1

/-- XP-2 positivity after the cast to `Rat` used in XP-3. -/
theorem zeroDifference_cast_pos (p : Nat) :
    (0 : Rat) < (zeroDifference p : Rat) := by
  exact_mod_cast zeroDifference_pos p

/-- XP-2 top value: level 60 and above give 17. -/
theorem zeroDifference_of_ge_60 {p : Nat} (h : 60 ≤ p) :
    zeroDifference p = 17 := by
  unfold zeroDifference
  split_ifs <;> omega

/-- XP-2 characterization of the top value. -/
theorem zeroDifference_eq_17_iff (p : Nat) :
    zeroDifference p = 17 ↔ 60 ≤ p := by
  unfold zeroDifference
  split_ifs <;> omega

/-- XP-2 characterization of the bottom value. -/
theorem zeroDifference_eq_5_iff (p : Nat) :
    zeroDifference p = 5 ↔ p < 8 := by
  unfold zeroDifference
  split_ifs <;> omega

/-- XP-2 one-step monotonicity. Below 61 this is a finite check
(`decide`); at and above 61 both sides are the capped value 17. The
split avoids unfolding the 11-threshold definition on two arguments
at once. -/
theorem zeroDifference_le_succ (p : Nat) :
    zeroDifference p ≤ zeroDifference (p + 1) := by
  by_cases h : p < 61
  · have hb : ∀ q, q < 61 → zeroDifference q ≤ zeroDifference (q + 1) := by
      decide
    exact hb p h
  · have e1 : zeroDifference p = 17 := zeroDifference_of_ge_60 (by omega)
    have e2 : zeroDifference (p + 1) = 17 := zeroDifference_of_ge_60 (by omega)
    omega

/-- XP-2 monotonicity. -/
theorem zeroDifference_mono {a b : Nat} (h : a ≤ b) :
    zeroDifference a ≤ zeroDifference b :=
  monotone_of_le_succ zeroDifference zeroDifference_le_succ h

/-- XP-1/XP-2 link invariant on the client range: the gray gap
`p - grayLevel p` never exceeds the zero difference. This is what
keeps the below-level XP-3 factor positive for every non-gray victim
(see `baseGainLevelFactor_mid_pos`). Finite check over levels 0--60. -/
theorem sub_grayLevel_le_zeroDifference_of_lt_61 :
    ∀ p, p < 61 → p - grayLevel p ≤ zeroDifference p := by
  decide

/-- The link invariant does NOT extrapolate: at level 100 the gap is
21 but the zero difference is capped at 17, so the unrestricted XP-3
formula gives a negative factor just above the gray level there. This
counterexample is why the XP-3 positivity/cutoff/monotonicity
theorems carry the `p < 61` hypothesis. -/
theorem sub_grayLevel_gt_zeroDifference_at_100 :
    ¬ (100 - grayLevel 100 ≤ zeroDifference 100) := by
  decide

/-! ## XP-3 `baseGainLevelFactor` -/

/-- XP-3 branch equation: victim at or above the player level. -/
theorem baseGainLevelFactor_above {pl v : Nat} (h : pl ≤ v) :
    baseGainLevelFactor pl v
      = 1 + (1 / 20 : Rat) * (min (v - pl) 4 : Rat) := by
  simp [baseGainLevelFactor, h]

/-- XP-3 branch equation: victim below the player level but above the
gray level (the linear falloff). -/
theorem baseGainLevelFactor_mid {pl v : Nat} (h1 : v < pl)
    (h2 : grayLevel pl < v) :
    baseGainLevelFactor pl v
      = ((zeroDifference pl : Rat) + (v : Rat) - (pl : Rat))
          / (zeroDifference pl : Rat) := by
  unfold baseGainLevelFactor
  rw [ite_eq_right (by omega), ite_eq_left h2]

/-- XP-3 gray cutoff, zero direction (all levels): a victim at or
below the gray level (and below the player) gives factor 0. The
`v < pl` hypothesis excludes only the degenerate `pl = v = 0` case,
which the definition routes to the at/above branch. -/
theorem baseGainLevelFactor_eq_zero_of_le_gray {pl v : Nat} (h1 : v < pl)
    (h2 : v ≤ grayLevel pl) :
    baseGainLevelFactor pl v = 0 := by
  unfold baseGainLevelFactor
  rw [ite_eq_right (by omega), ite_eq_right (by omega)]

/-- XP-3 at equal levels the factor is exactly 1. -/
theorem baseGainLevelFactor_self (p : Nat) : baseGainLevelFactor p p = 1 := by
  simp [baseGainLevelFactor]

/-- XP-3 above-level cap: victims 4+ levels above give the maximal
factor `6/5`; higher victims give no more. -/
theorem baseGainLevelFactor_cap {pl v : Nat} (h : pl + 4 ≤ v) :
    baseGainLevelFactor pl v = 6 / 5 := by
  have hcast : ((pl + 4 : Nat) : Rat) ≤ (v : Rat) := by exact_mod_cast h
  push_cast at hcast
  have h4 : (4 : Rat) ≤ (v : Rat) - (pl : Rat) := by linarith
  rw [baseGainLevelFactor_above (by omega : pl ≤ v), min_eq_right h4]
  norm_num

/-- XP-3 above-level bounds: the factor lies in `[1, 6/5]`. -/
theorem baseGainLevelFactor_above_bounds {pl v : Nat} (h : pl ≤ v) :
    1 ≤ baseGainLevelFactor pl v ∧ baseGainLevelFactor pl v ≤ 6 / 5 := by
  rw [baseGainLevelFactor_above h]
  have hcast : (pl : Rat) ≤ (v : Rat) := by exact_mod_cast h
  have hmin0 : (0 : Rat) ≤ (min (v - pl) 4 : Rat) :=
    le_min (by linarith) (by norm_num)
  have hmin4 : (min (v - pl) 4 : Rat) ≤ 4 := min_le_right _ _
  constructor <;> linarith

/-- XP-3 falloff positivity on the client range: every non-gray
below-level victim gives a strictly positive factor. Uses the
XP-1/XP-2 link invariant; false without `pl < 61` (see
`sub_grayLevel_gt_zeroDifference_at_100`). -/
theorem baseGainLevelFactor_mid_pos {pl v : Nat} (hpl : pl < 61)
    (h1 : v < pl) (h2 : grayLevel pl < v) :
    0 < baseGainLevelFactor pl v := by
  have hgap := sub_grayLevel_le_zeroDifference_of_lt_61 pl hpl
  have hgapR : (pl : Rat) - (grayLevel pl : Rat)
      ≤ (zeroDifference pl : Rat) := by
    have hc : ((pl - grayLevel pl : Nat) : Rat)
        ≤ (zeroDifference pl : Rat) := by
      exact_mod_cast hgap
    rwa [Nat.cast_sub (grayLevel_le pl)] at hc
  have hv : (grayLevel pl : Rat) < (v : Rat) := by exact_mod_cast h2
  rw [baseGainLevelFactor_mid h1 h2]
  exact div_pos (by linarith) (zeroDifference_cast_pos pl)

/-- XP-3 falloff upper bound (all levels): a below-level non-gray
victim gives a factor strictly below the equal-level factor 1. -/
theorem baseGainLevelFactor_mid_lt_one {pl v : Nat} (h1 : v < pl)
    (h2 : grayLevel pl < v) :
    baseGainLevelFactor pl v < 1 := by
  have hv : (v : Rat) < (pl : Rat) := by exact_mod_cast h1
  rw [baseGainLevelFactor_mid h1 h2, div_lt_one (zeroDifference_cast_pos pl)]
  linarith

/-- XP-3 non-negativity on the client range, for every victim level. -/
theorem baseGainLevelFactor_nonneg {pl : Nat} (hpl : pl < 61) (v : Nat) :
    0 ≤ baseGainLevelFactor pl v := by
  by_cases h : pl ≤ v
  · exact le_trans (by norm_num) (baseGainLevelFactor_above_bounds h).1
  · have hlt : v < pl := by omega
    by_cases hg : v ≤ grayLevel pl
    · rw [baseGainLevelFactor_eq_zero_of_le_gray hlt hg]
    · exact le_of_lt
        (baseGainLevelFactor_mid_pos hpl hlt (by omega : grayLevel pl < v))

/-- XP-3 gray cutoff on the client range, as an exact
characterization: for a below-level victim, the factor is 0 iff the
victim is gray. -/
theorem baseGainLevelFactor_eq_zero_iff_gray {pl v : Nat} (hpl : pl < 61)
    (hv : v < pl) :
    baseGainLevelFactor pl v = 0 ↔ v ≤ grayLevel pl := by
  constructor
  · intro hz
    by_contra hcon
    have hmid : grayLevel pl < v := by omega
    have hpos := baseGainLevelFactor_mid_pos hpl hv hmid
    rw [hz] at hpos
    exact lt_irrefl (0 : Rat) hpos
  · intro hg
    exact baseGainLevelFactor_eq_zero_of_le_gray hv hg

/-- XP-3 monotonicity in the victim level on the client range:
raising the victim level never lowers the factor. Covers the gray
plateau (0), the linear falloff (rising to 1), and the above-level
rise to the `6/5` cap. -/
theorem baseGainLevelFactor_mono_victim {pl : Nat} (hpl : pl < 61)
    {v1 v2 : Nat} (h : v1 ≤ v2) :
    baseGainLevelFactor pl v1 ≤ baseGainLevelFactor pl v2 := by
  by_cases hA1 : pl ≤ v1
  · have hA2 : pl ≤ v2 := le_trans hA1 h
    rw [baseGainLevelFactor_above hA1, baseGainLevelFactor_above hA2]
    have hcast12 : (v1 : Rat) ≤ (v2 : Rat) := by exact_mod_cast h
    have hsub : (v1 : Rat) - (pl : Rat) ≤ (v2 : Rat) - (pl : Rat) := by
      linarith
    have hmin : (min (v1 - pl) 4 : Rat) ≤ (min (v2 - pl) 4 : Rat) :=
      min_le_min hsub (le_refl 4)
    linarith
  · have hB1 : v1 < pl := by omega
    by_cases hA2 : pl ≤ v2
    · have h1le : baseGainLevelFactor pl v1 ≤ 1 := by
        by_cases hg : v1 ≤ grayLevel pl
        · rw [baseGainLevelFactor_eq_zero_of_le_gray hB1 hg]
          norm_num
        · exact le_of_lt (baseGainLevelFactor_mid_lt_one hB1 (by omega))
      exact le_trans h1le (baseGainLevelFactor_above_bounds hA2).1
    · have hB2 : v2 < pl := by omega
      by_cases hg1 : v1 ≤ grayLevel pl
      · rw [baseGainLevelFactor_eq_zero_of_le_gray hB1 hg1]
        exact baseGainLevelFactor_nonneg hpl v2
      · have hg1' : grayLevel pl < v1 := by omega
        have hg2 : grayLevel pl < v2 := lt_of_lt_of_le hg1' h
        rw [baseGainLevelFactor_mid hB1 hg1', baseGainLevelFactor_mid hB2 hg2]
        have hcast : (v1 : Rat) ≤ (v2 : Rat) := by exact_mod_cast h
        have hnum : (zeroDifference pl : Rat) + (v1 : Rat) - (pl : Rat)
            ≤ (zeroDifference pl : Rat) + (v2 : Rat) - (pl : Rat) := by
          linarith
        rw [div_eq_mul_inv, div_eq_mul_inv]
        exact mul_le_mul_of_nonneg_right hnum
          (inv_nonneg.mpr (Nat.cast_nonneg _))

/-! ## XP-4 `baseGain` -/

/-- XP-4 gray cutoff: a gray mob gives base gain 0, whatever the
owner level. -/
theorem baseGain_eq_zero_of_gray {o u m : Nat} (h1 : m < u)
    (h2 : m ≤ grayLevel u) :
    baseGain o u m = 0 := by
  simp [baseGain, baseGainLevelFactor_eq_zero_of_le_gray h1 h2]

/-- XP-4 at equal unit/mob levels the gain is the bare prefactor
`ownerLevel * 5 + 45`. -/
theorem baseGain_self (o u : Nat) :
    baseGain o u u = (((o * 5 : Nat) : Rat) + 45) := by
  simp [baseGain, baseGainLevelFactor_self]

/-- The XP-4 prefactor is positive. -/
theorem baseGain_prefactor_pos (o : Nat) :
    (0 : Rat) < (((o * 5 : Nat) : Rat) + 45) := by
  have h := Nat.cast_nonneg (α := Rat) (o * 5)
  linarith

/-- XP-4 non-negativity on the client range. -/
theorem baseGain_nonneg {o u m : Nat} (hu : u < 61) :
    0 ≤ baseGain o u m := by
  unfold baseGain
  exact mul_nonneg (le_of_lt (baseGain_prefactor_pos o))
    (baseGainLevelFactor_nonneg hu m)

/-- XP-4 monotonicity in the mob level on the client range (the
prefactor is a non-negative constant multiple of the XP-3 factor). -/
theorem baseGain_mono_mob {o u : Nat} (hu : u < 61) {m1 m2 : Nat}
    (h : m1 ≤ m2) :
    baseGain o u m1 ≤ baseGain o u m2 := by
  unfold baseGain
  exact mul_le_mul_of_nonneg_left
    (baseGainLevelFactor_mono_victim hu h)
    (le_of_lt (baseGain_prefactor_pos o))

/-- XP-4 above-level upper bound: at most `6/5` of the prefactor. -/
theorem baseGain_above_le {o u m : Nat} (h : u ≤ m) :
    baseGain o u m ≤ (((o * 5 : Nat) : Rat) + 45) * (6 / 5) := by
  unfold baseGain
  exact mul_le_mul_of_nonneg_left
    (baseGainLevelFactor_above_bounds h).2
    (le_of_lt (baseGain_prefactor_pos o))

/-! ## XP-5 `xpInGroupRate` -/

/-- XP-5 values for group counts 0--5, by computation. -/
theorem xpInGroupRate_small_values :
    xpInGroupRate 0 = 1 ∧ xpInGroupRate 1 = 1 ∧ xpInGroupRate 2 = 1 ∧
      xpInGroupRate 3 = 583 / 500 ∧ xpInGroupRate 4 = 13 / 10 ∧
        xpInGroupRate 5 = 7 / 5 := by
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_⟩ <;> norm_num [xpInGroupRate]

/-- XP-5 tail equation: counts ≥ 6 use the clamped linear form. -/
theorem xpInGroupRate_tail (k : Nat) :
    xpInGroupRate (k + 6)
      = max (1 - ((k + 6 : Nat) : Rat) * (1 / 20 : Rat)) (1 / 100 : Rat) := by
  simp [xpInGroupRate]

/-- XP-5 bounds: every group rate lies in `[1/100, 7/5]`. -/
theorem xpInGroupRate_bounds (n : Nat) :
    (1 / 100 : Rat) ≤ xpInGroupRate n ∧ xpInGroupRate n ≤ 7 / 5 := by
  rcases lt_or_ge n 6 with h | h
  · have hn : n = 0 ∨ n = 1 ∨ n = 2 ∨ n = 3 ∨ n = 4 ∨ n = 5 := by omega
    rcases hn with rfl | rfl | rfl | rfl | rfl | rfl <;>
      norm_num [xpInGroupRate]
  · obtain ⟨k, rfl⟩ : ∃ k, n = k + 6 := ⟨n - 6, by omega⟩
    rw [xpInGroupRate_tail k]
    constructor
    · exact le_max_right _ _
    · apply max_le _ (by norm_num)
      have hk : (0 : Rat) ≤ ((k + 6 : Nat) : Rat) := Nat.cast_nonneg _
      linarith

/-- XP-5 positivity: grouping never zeroes the rate. -/
theorem xpInGroupRate_pos (n : Nat) : 0 < xpInGroupRate n :=
  lt_of_lt_of_le (by norm_num) (xpInGroupRate_bounds n).1

/-- XP-5 floor: from 20 counted members on, the linear term is at or
below zero and the clamp pins the rate to `1/100`. -/
theorem xpInGroupRate_of_ge_20 {n : Nat} (h : 20 ≤ n) :
    xpInGroupRate n = 1 / 100 := by
  obtain ⟨k, rfl⟩ : ∃ k, n = k + 6 := ⟨n - 6, by omega⟩
  rw [xpInGroupRate_tail k]
  apply max_eq_right
  have hn : (20 : Rat) ≤ ((k + 6 : Nat) : Rat) := by exact_mod_cast h
  linarith

/-- XP-5 small-range monotonicity: rates rise (weakly) from 1 to the
`7/5` peak over counts 0--5. Finite check by exhaustion. NOT the
global shape: at count 6 the rate drops to `7/10` (see the tail), so
no global monotonicity is claimed. -/
theorem xpInGroupRate_mono_small :
    ∀ a, a < 6 → ∀ b, b < 6 → a ≤ b → xpInGroupRate a ≤ xpInGroupRate b := by
  intro a ha b hb hab
  have ha6 : a = 0 ∨ a = 1 ∨ a = 2 ∨ a = 3 ∨ a = 4 ∨ a = 5 := by omega
  have hb6 : b = 0 ∨ b = 1 ∨ b = 2 ∨ b = 3 ∨ b = 4 ∨ b = 5 := by omega
  rcases ha6 with rfl | rfl | rfl | rfl | rfl | rfl <;>
    rcases hb6 with rfl | rfl | rfl | rfl | rfl | rfl <;>
      first | omega | norm_num [xpInGroupRate]

/-- XP-5 tail antitonicity: past the peak, larger counted groups
never give a larger rate. -/
theorem xpInGroupRate_antitone_tail {a b : Nat} (ha : 6 ≤ a) (h : a ≤ b) :
    xpInGroupRate b ≤ xpInGroupRate a := by
  obtain ⟨ka, rfl⟩ : ∃ k, a = k + 6 := ⟨a - 6, by omega⟩
  obtain ⟨kb, rfl⟩ : ∃ k, b = k + 6 := ⟨b - 6, by omega⟩
  rw [xpInGroupRate_tail ka, xpInGroupRate_tail kb]
  apply max_le_max _ (le_refl _)
  have hcast : ((ka + 6 : Nat) : Rat) ≤ ((kb + 6 : Nat) : Rat) := by
    exact_mod_cast h
  linarith

/-! ## Rounding helpers (`roundTiesEven`, `truncToNat`) -/

/-- The truncating cast of 0 is 0. -/
theorem truncToNat_zero : truncToNat 0 = 0 := by
  norm_num [truncToNat, ratFloor]

/-- Ties-to-even pins: exact halves round to the even neighbor, on
both signs. These pin the shared Rust `round_ties_even` / C++
`nearbyint` semantic that `agent-docs/spec-mapping.md` records as an assumed
equivalence (slice 5 confirms it against golden vectors). -/
theorem roundTiesEven_ties :
    roundTiesEven (1 / 2 : Rat) = 0 ∧ roundTiesEven (3 / 2 : Rat) = 2 ∧
      roundTiesEven (5 / 2 : Rat) = 2 ∧ roundTiesEven (7 / 2 : Rat) = 4 ∧
        roundTiesEven (-3 / 2 : Rat) = -2 ∧
          roundTiesEven (-5 / 2 : Rat) = -2 := by
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_⟩ <;> norm_num [roundTiesEven, ratFloor]

/-! ## XP-6 `creatureXpGain` -/

/-- Former EXC-1 factor stays exactly the named `3/4` constant
(Formulas.h:165-166). It is recorded here and in `Xp.lean`, and —
since W2a closed EXC-1 — applied by `creatureXpGain` for pet
victims; the `exc1` name stays as history. -/
theorem exc1PetVictimFactor_eq : exc1PetVictimFactor = 3 / 4 := rfl

/-- Normal-rank victims are not elite. -/
theorem isElite_eq_false_of_rank_normal {info : CreatureInfo}
    (h : info.rank = rankNormal) : isElite info = false := by
  simp [isElite, h]

/-- Rare-rank victims are not elite either (the C++ `IsElite`
exclusion mirrored at Rust xp.rs:115). -/
theorem isElite_eq_false_of_rank_rare {info : CreatureInfo}
    (h : info.rank = rankRare) : isElite info = false := by
  simp [isElite, h]

/-- XP-6 first early-out, in the definition's own condition shape:
spell-created critter/unspecified/totem victims and
`health_multiplier ≤ 0.1` victims give no XP. -/
theorem creatureXpGain_eq_zero_of_spell_condition
    {g mob : Nat} {info : CreatureInfo} {c d p : Bool} {r : XpRates}
    (h : c = true ∧ (info.creatureType = creatureTypeCritter ∨
      info.creatureType = creatureTypeNotSpecified ∨
        info.creatureType = creatureTypeTotem ∨
          info.healthMultiplier ≤ (1 / 10 : Rat))) :
    creatureXpGain g mob info c d p r = 0 := by
  unfold creatureXpGain
  rw [ite_eq_left h]

/-- XP-6 early-out corollary: a spell-created critter gives no XP. -/
theorem creatureXpGain_eq_zero_of_spell_critter
    {g mob : Nat} {info : CreatureInfo} {d p : Bool} {r : XpRates}
    (h : info.creatureType = creatureTypeCritter) :
    creatureXpGain g mob info true d p r = 0 :=
  creatureXpGain_eq_zero_of_spell_condition ⟨rfl, Or.inl h⟩

/-- XP-6 early-out corollary: a spell-created victim with
`health_multiplier ≤ 0.1` gives no XP. -/
theorem creatureXpGain_eq_zero_of_spell_low_health
    {g mob : Nat} {info : CreatureInfo} {d p : Bool} {r : XpRates}
    (h : info.healthMultiplier ≤ (1 / 10 : Rat)) :
    creatureXpGain g mob info true d p r = 0 :=
  creatureXpGain_eq_zero_of_spell_condition ⟨rfl, Or.inr (Or.inr (Or.inr h))⟩

/-- XP-6 second early-out: the `CREATURE_STATIC_FLAG_NO_XP` bit gives
no XP, regardless of the first branch. -/
theorem creatureXpGain_eq_zero_of_no_xp_flag
    {g mob : Nat} {info : CreatureInfo} {c d p : Bool} {r : XpRates}
    (h : info.staticFlags1 &&& staticFlagNoXp ≠ 0) :
    creatureXpGain g mob info c d p r = 0 := by
  unfold creatureXpGain
  dsimp only
  split_ifs <;> simp_all

/-- XP-6 gray cutoff: a gray mob gives no kill XP, for every creature
record, flag state, and rate pair (it follows from `baseGain = 0`,
Formulas.h:151-153, not from either early-out). -/
theorem creatureXpGain_eq_zero_of_gray
    {g mob : Nat} {info : CreatureInfo} {c d p : Bool} {r : XpRates}
    (h1 : mob < g) (h2 : mob ≤ grayLevel g) :
    creatureXpGain g mob info c d p r = 0 := by
  have hbase : baseGain g g mob = 0 := baseGain_eq_zero_of_gray h1 h2
  unfold creatureXpGain
  dsimp only
  split_ifs <;> simp_all

/-- XP-6 baseline pin: an equal-level, normal-rank, non-pet kill at
unit multipliers and unit rates gives exactly the bare base gain
`10 * 5 + 45 = 95`. -/
theorem creatureXpGain_baseline_equal_level :
    creatureXpGain 10 10 ⟨1, 0, 0, 1, 1⟩ false false false ⟨1, 1⟩
      = 95 := by
  norm_num [creatureXpGain, baseGain, baseGainLevelFactor, grayLevel,
    zeroDifference, isElite, rankNormal, rankRare, staticFlagNoXp,
    exc1PetVictimFactor, roundTiesEvenToNat, roundTiesEven, ratFloor]

/-- XP-6 elite/dungeon/rounding pin: the same non-pet kill against an
elite (rank 1) in a non-raid dungeon scales by `5/2` to `237.5`,
which rounds half-to-even to 238. -/
theorem creatureXpGain_elite_dungeon_rounding :
    creatureXpGain 10 10 ⟨1, 1, 0, 1, 1⟩ false true false ⟨1, 1⟩
      = 238 := by
  norm_num [creatureXpGain, baseGain, baseGainLevelFactor, grayLevel,
    zeroDifference, isElite, rankNormal, rankRare, staticFlagNoXp,
    exc1PetVictimFactor, roundTiesEvenToNat, roundTiesEven, ratFloor]

/-- XP-6 gray pin by composition: level 4 is gray for a level-10
gainer (`grayLevel 10 = 4`), so the gain is 0 via
`creatureXpGain_eq_zero_of_gray`, with no computation of the rest of
the formula. -/
theorem creatureXpGain_gray_pin :
    creatureXpGain 10 4 ⟨1, 0, 0, 1, 1⟩ false false false ⟨1, 1⟩
      = 0 :=
  creatureXpGain_eq_zero_of_gray (by norm_num) (by decide)

/-- XP-6 pet-victim pin (former EXC-1, closed by W2a): the baseline
kill against a pet victim scales by `exc1PetVictimFactor` (`0.75`)
after the elite step, in C++ order: `95 * 0.75 = 71.25`, which
rounds to 71. -/
theorem creatureXpGain_pet_baseline :
    creatureXpGain 10 10 ⟨1, 0, 0, 1, 1⟩ false false true ⟨1, 1⟩
      = 71 := by
  norm_num [creatureXpGain, baseGain, baseGainLevelFactor, grayLevel,
    zeroDifference, isElite, rankNormal, rankRare, staticFlagNoXp,
    exc1PetVictimFactor, roundTiesEvenToNat, roundTiesEven, ratFloor]

/-- XP-6 pet-victim exact-tie pin: an elite pet victim outdoors scales
by `2` then `0.75` to the exact tie `142.5`, which rounds half-to-even
to 142. This pins the COMPOSED behavior (rank-only elite scaling
times `0.75`); C++ `IsElite` is false for pets, and that residual
divergence is named in `agent-docs/spec-mapping.md`, not closed here. -/
theorem creatureXpGain_pet_elite_tie :
    creatureXpGain 10 10 ⟨1, 1, 0, 1, 1⟩ false false true ⟨1, 1⟩
      = 142 := by
  norm_num [creatureXpGain, baseGain, baseGainLevelFactor, grayLevel,
    zeroDifference, isElite, rankNormal, rankRare, staticFlagNoXp,
    exc1PetVictimFactor, roundTiesEvenToNat, roundTiesEven, ratFloor]

/-- XP-6 pet-victim elite/dungeon pin: an elite pet victim in a
non-raid dungeon scales by `5/2` then `0.75` to `178.125`, which
rounds to 178. Same composed-behavior caveat as
`creatureXpGain_pet_elite_tie`. -/
theorem creatureXpGain_pet_elite_dungeon :
    creatureXpGain 10 10 ⟨1, 1, 0, 1, 1⟩ false true true ⟨1, 1⟩
      = 178 := by
  norm_num [creatureXpGain, baseGain, baseGainLevelFactor, grayLevel,
    zeroDifference, isElite, rankNormal, rankRare, staticFlagNoXp,
    exc1PetVictimFactor, roundTiesEvenToNat, roundTiesEven, ratFloor]

/-- XP-6 pet-victim gray pin by composition: the pet flag does not
resurrect a gray kill — level 4 is gray for a level-10 gainer, so
the gain is 0 via `creatureXpGain_eq_zero_of_gray`. -/
theorem creatureXpGain_pet_gray_pin :
    creatureXpGain 10 4 ⟨1, 0, 0, 1, 1⟩ false false true ⟨1, 1⟩
      = 0 :=
  creatureXpGain_eq_zero_of_gray (by norm_num) (by decide)

/-! ## XP-7 `explorationXp` -/

/-- XP-7 branch equation: area far above the player (`diff < -5`)
pays from the `level + 5` base table read. -/
theorem explorationXp_far_below {level : Nat} {area : Int}
    {bA bP : Nat} {rate : Rat} (h : (level : Int) - area < -5) :
    explorationXp level area bA bP rate = truncToNat ((bP : Rat) * rate) := by
  unfold explorationXp
  dsimp only
  rw [ite_eq_left h]

/-- XP-7 branch equation: in-band areas (`-5 ≤ diff ≤ 5`) pay the
full area base times the rate. -/
theorem explorationXp_mid {level : Nat} {area : Int}
    {bA bP : Nat} {rate : Rat} (h1 : -5 ≤ (level : Int) - area)
    (h2 : (level : Int) - area ≤ 5) :
    explorationXp level area bA bP rate = truncToNat ((bA : Rat) * rate) := by
  unfold explorationXp
  dsimp only
  rw [ite_eq_right (by omega), ite_eq_right (by omega)]

/-- XP-7 zero-rate collapse: every branch multiplies by the rate, so
rate 0 gives 0. -/
theorem explorationXp_eq_zero_of_rate_zero (level : Nat) (area : Int)
    (bA bP : Nat) :
    explorationXp level area bA bP 0 = 0 := by
  unfold explorationXp
  dsimp only
  split_ifs <;> norm_num [truncToNat, ratFloor]

/-- XP-7 far-above cutoff: once the player is 25+ levels above the
area, the clamped percent reaches 0 and exploration pays nothing,
whatever the base tables and rate say. -/
theorem explorationXp_eq_zero_of_far_above {level : Nat} {area : Int}
    {bA bP : Nat} {rate : Rat} (h : 25 ≤ (level : Int) - area) :
    explorationXp level area bA bP rate = 0 := by
  unfold explorationXp
  dsimp only
  rw [ite_eq_right (by omega), ite_eq_left (by omega)]
  have hperc :
      (if 100 - ((level : Int) - area - 5) * 5 > 100 then (100 : Int)
        else if 100 - ((level : Int) - area - 5) * 5 < 0 then 0
          else 100 - ((level : Int) - area - 5) * 5) = 0 := by
    split_ifs <;> omega
  rw [hperc]
  norm_num [truncToNat, ratFloor]

/-- XP-7 branch pins by computation: in-band pays full base, far-below
pays the +5 base, and 10-above pays 75% (`rawPercent = 75`). -/
theorem explorationXp_branch_pins :
    explorationXp 10 10 100 999 1 = 100 ∧
      explorationXp 1 20 100 999 1 = 999 ∧
        explorationXp 20 10 100 999 1 = 75 := by
  refine ⟨?_, ?_, ?_⟩ <;> norm_num [explorationXp, truncToNat, ratFloor]

end AzerothSpec.Xp
