import AzerothSpec.ExecuteGateTheorems

/-!
Axiom audit for the execute-gate theorems (parity slices
JEF-564, JEF-478).

Every theorem in `AzerothSpec.ExecuteGateTheorems` is listed
below with `#print axioms`. A clean audit prints, per
theorem, either "does not depend on any axioms" or a
dependency list drawn only from `propext`,
`Classical.choice`, and `Quot.sound`. Any other entry (a
stub-proof axiom, or the native-code axiom
`Lean.ofReduceBool`) fails the CI gate. This file is
imported by the library root so `lake build` prints the
full audit on every build.
-/

/-! ## Execute gates (JEF-564) -/
#print axioms AzerothSpec.ExecuteGate.schoolDamageGate_pins
#print axioms AzerothSpec.ExecuteGate.healGate_pins
#print axioms AzerothSpec.ExecuteGate.energizeGate_pins
#print axioms AzerothSpec.ExecuteGate.threatGate_deny_pins
#print axioms AzerothSpec.ExecuteGate.threatGate_allow_pin
#print axioms AzerothSpec.ExecuteGate.exec_gate_closure
/-! ## Group fill (JEF-478) -/
#print axioms AzerothSpec.ExecuteGate.groupFillUsable_pins
#print axioms AzerothSpec.ExecuteGate.groupFillMember_pins
#print axioms AzerothSpec.ExecuteGate.fill_exec_dead_compose
