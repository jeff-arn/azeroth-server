import Mathlib.Tactic
import AzerothSpec.ExecuteGate

/-!
Execute-time per-arm dead-gate theorems (parity slice JEF-564)
— proven properties of the model in
`AzerothSpec.ExecuteGate` (combat U1 execute-time pins,
`agent-docs/spec-mapping.md`).

Every theorem here is about the Lean model only. No result
assumes anything about Rust or C++ code: fidelity of the
model to the `effects.rs` arms is established by the threat
trace DRT (`flat_effect` dead-arm steps + `exec_gate` deny
steps), not by extra assumptions in this file. The axiom
audit for every theorem below lives in
`AzerothSpec.ExecuteGateAxiomAudit` (`#print axioms`).
-/

namespace AzerothSpec.ExecuteGate

/-- The school-damage gate denies corpses and allows the
living (C++ `SpellEffects.cpp:297`). -/
theorem schoolDamageGate_pins :
    schoolDamageGate false = false ∧
    schoolDamageGate true = true := by
  decide

/-- The heal gate denies corpses and allows the living
(C++ `SpellEffects.cpp:1748`). -/
theorem healGate_pins :
    healGate false = false ∧
    healGate true = true := by
  decide

/-- The energize gate denies corpses and allows the living
(C++ `SpellEffects.cpp:1958`). -/
theorem energizeGate_pins :
    energizeGate false = false ∧
    energizeGate true = true := by
  decide

/-- The threat gate denies non-creatures, dead victims, and
dead casters (C++ `SpellEffects.cpp:3403`). -/
theorem threatGate_deny_pins :
    threatGate false true true = false ∧
    threatGate true false true = false ∧
    threatGate true true false = false := by
  decide

/-- The threat gate allows a living caster threatening a
living creature victim. -/
theorem threatGate_allow_pin :
    threatGate true true true = true :=
  rfl

/-- Four-arm closure: every gated arm denies a dead victim,
and the threat arm additionally denies a dead caster. -/
theorem exec_gate_closure :
    schoolDamageGate false = false ∧
    healGate false = false ∧
    energizeGate false = false ∧
    threatGate true false true = false ∧
    threatGate true true false = false := by
  decide

/-- The group-fill usability gate passes non-hostile
candidates and rejects hostile ones (C++
`Spell.cpp:8229`). Liveness is not a conjunct. -/
theorem groupFillUsable_pins :
    groupFillUsable false = true ∧
    groupFillUsable true = false := by
  decide

/-- The group-fill member gate passes a dead,
non-hostile, level-open, in-radius member, and denies
each failing arm (hostile, level-closed,
out-of-radius). The allow pin carries `memberAlive =
false`: dead members fill. -/
theorem groupFillMember_pins :
    groupFillMember false false true true = true ∧
    groupFillMember false true true true = false ∧
    groupFillMember false false false true = false ∧
    groupFillMember false false true false = false := by
  decide

/-- Fill/execute composition (JEF-478 H2): a dead
member fills, and every execute gate denies it. -/
theorem fill_exec_dead_compose :
    groupFillMember false false true true = true ∧
    schoolDamageGate false = false ∧
    healGate false = false ∧
    energizeGate false = false ∧
    threatGate true false true = false := by
  decide

end AzerothSpec.ExecuteGate
