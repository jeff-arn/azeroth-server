import Mathlib.Tactic
import AzerothSpec.Aggro

/-!
Creature aggro-range theorems (parity slice JEF-570)
— proven properties of the model in
`AzerothSpec.Aggro` (creature aggro range P-AGG-1,
`agent-docs/spec-mapping.md`).

Every theorem here is about the Lean model only. No result
assumes anything about Rust or C++ code: fidelity of the
model to the `attack_distance` arms is established by two
Rust pins (`target_select_tests.rs`
`probe_570_attack_distance_no_reach_term` /
`attack_distance_uses_detection_range`), not by extra
assumptions in this file and not by DRT (no aggro-trace
generator exists). The axiom audit for every theorem
below lives in `AzerothSpec.AggroAxiomAudit`
(`#print axioms`).
-/

namespace AzerothSpec.Aggro

/-- Set detection range wins outright (Rust `ai.rs:1533-1534`;
C++ `Creature.cpp:2085-2086`): the level difference is
ignored. -/
theorem attackDistance_of_detection_pos {d : Rat} {l : Int} (h : d > 0) :
    attackDistance d l = d := by
  simp [attackDistance, h]

/-- Unset detection range falls back to 25 minus the
level difference (Rust `ai.rs:1536`; C++
`Creature.cpp:2090-2092`). -/
theorem attackDistance_of_detection_nonpos {d : Rat} {l : Int} (h : ¬ d > 0) :
    attackDistance d l = 25 - (l : Rat) := by
  simp [attackDistance, h]

/-- The probe pin: template detection 25 at same level is
exactly 25 (fixture reach 1.5 contributes nothing — the
removed `+ 2R` read 28). -/
theorem attackDistance_detection_pin : attackDistance 25 0 = 25 := by
  have h : (25 : Rat) > 0 := by norm_num
  rw [attackDistance_of_detection_pos h]

/-- Set detection ignores the level difference in both
directions. -/
theorem attackDistance_detection_ignores_level :
    attackDistance 25 5 = 25 ∧ attackDistance 25 (-5) = 25 := by
  have h : (25 : Rat) > 0 := by norm_num
  exact ⟨attackDistance_of_detection_pos h, attackDistance_of_detection_pos h⟩

/-- Fallback slope is 1 yard per level each way (small
diffs, where the Rust symmetric and C++ one-sided
clamps agree; the clamp divergence itself is out of
slice, named at the def). -/
theorem attackDistance_fallback_pins :
    attackDistance 0 5 = 20 ∧ attackDistance 0 (-5) = 30 := by
  have h : ¬ (0 : Rat) > 0 := by norm_num
  constructor
  · rw [attackDistance_of_detection_nonpos h]
    push_cast
    norm_num
  · rw [attackDistance_of_detection_nonpos h]
    push_cast
    norm_num

end AzerothSpec.Aggro
