import AzerothSpec.AnticheatTheorems

/-!
Axiom audit for the PvE fly-hack arm theorems (parity
slice JEF-566).

Every theorem in `AzerothSpec.AnticheatTheorems` is
listed below with `#print axioms`. A clean audit prints,
per theorem, either "does not depend on any axioms" or a
dependency list drawn only from `propext`,
`Classical.choice`, and `Quot.sound`. Any other entry (a
stub-proof axiom, or the native-code axiom
`Lean.ofReduceBool`) fails the CI gate. This file is
imported by the library root so `lake build` prints the
full audit on every build.
-/

/-! ## PvE fly-hack arm (JEF-566) -/
#print axioms AzerothSpec.Anticheat.flyHackAllowed_bite_pair
#print axioms AzerothSpec.Anticheat.flyHackFires_iff
#print axioms AzerothSpec.Anticheat.flyHackFires_far
#print axioms AzerothSpec.Anticheat.flyHackFires_edge
#print axioms AzerothSpec.Anticheat.flyHackFires_quiet
