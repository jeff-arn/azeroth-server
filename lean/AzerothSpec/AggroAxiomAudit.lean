import AzerothSpec.AggroTheorems

/-!
Axiom audit for the creature aggro-range theorems
(parity slice JEF-570).

Every theorem in `AzerothSpec.AggroTheorems` is listed
below with `#print axioms`. A clean audit prints, per
theorem, either "does not depend on any axioms" or a
dependency list drawn only from `propext`,
`Classical.choice`, and `Quot.sound`. Any other entry (a
stub-proof axiom, or the native-code axiom
`Lean.ofReduceBool`) fails the CI gate. This file is
imported by the library root so `lake build` prints the
full audit on every build.
-/


/-! ## Creature aggro range (JEF-570) -/
#print axioms AzerothSpec.Aggro.attackDistance_of_detection_pos
#print axioms AzerothSpec.Aggro.attackDistance_of_detection_nonpos
#print axioms AzerothSpec.Aggro.attackDistance_detection_pin
#print axioms AzerothSpec.Aggro.attackDistance_detection_ignores_level
#print axioms AzerothSpec.Aggro.attackDistance_fallback_pins
