import Mathlib.Tactic
import AzerothSpec.Anticheat

/-!
PvE fly-hack arm theorems (parity slice JEF-566)
— proven properties of the model in
`AzerothSpec.Anticheat` (PvE fly-hack arm P-ACH-1,
`agent-docs/spec-mapping.md`).

Every theorem here is about the Lean model only. No result
assumes anything about Rust or C++ code: fidelity of the
model to the `push_unreachable_if_flying` check is
established by the flipped Rust probe
(`target_select_tests.rs`
`probe_485_anticheat_allowed_keeps_raw`), not by extra
assumptions in this file and not by DRT (no
fly-hack-trace generator exists). The axiom audit for
every theorem below lives in
`AzerothSpec.AnticheatAxiomAudit` (`#print axioms`).
-/

namespace AzerothSpec.Anticheat

/-- Bite-pair allowed is 0.5 + 3.0 + 5.0 = 8.5 (C++
`TargetedMovementGenerator.cpp:240`): the old shape
floored 0.5 + 3.0 + 1.333 to 5.0 and added 5.0 for
10.0. -/
theorem flyHackAllowed_bite_pair :
    flyHackAllowed (1 / 2) 3 = 17 / 2 := by
  unfold flyHackAllowed
  norm_num

/-- The fire check is the `:242` inequality. -/
theorem flyHackFires_iff {o t z d : Rat} :
    flyHackFires o t z d = true ↔ z - flyHackAllowed o t - 5 > d := by
  simp [flyHackFires]

/-- Far above the threshold fires (Rust probe z-16
leg). -/
theorem flyHackFires_far :
    flyHackFires (1 / 2) 3 16 0 = true := by
  rw [flyHackFires_iff, flyHackAllowed_bite_pair]
  norm_num

/-- z 14 fires: the oracle threshold is 13.5 (Rust
probe z-14 leg; the pre-fix shape kept z 14 quiet). -/
theorem flyHackFires_edge :
    flyHackFires (1 / 2) 3 14 0 = true := by
  rw [flyHackFires_iff, flyHackAllowed_bite_pair]
  norm_num

/-- z 12 stays quiet below the 13.5 threshold (Rust
probe z-12 leg). -/
theorem flyHackFires_quiet :
    flyHackFires (1 / 2) 3 12 0 = false := by
  by_contra h
  have ht : flyHackFires (1 / 2) 3 12 0 = true := by
    cases hh : flyHackFires (1 / 2) 3 12 0 with
    | false => exact absurd hh h
    | true => rfl
  rw [flyHackFires_iff, flyHackAllowed_bite_pair] at ht
  norm_num at ht

end AzerothSpec.Anticheat
