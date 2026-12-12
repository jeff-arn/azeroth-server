import AzerothSpec.Timer

/-!
Axiom audit for the shared countdown core lemmas (timers seam,
slice W3-s2).

Every theorem in `AzerothSpec.Timer` is listed below with
`#print axioms`. A clean audit prints, per theorem, either "does
not depend on any axioms" or a dependency list drawn only from
`propext`, `Classical.choice`, and `Quot.sound`. Family theorem
audits join this pattern in slice W3-s3, and the gate leg that
enforces all of them is extended in slice W3-s5. This file is
imported by the library root so `lake build` prints the full
audit on every build.
-/

/-! ## Unsigned decrement -/
#print axioms AzerothSpec.Timer.tickNat_le
#print axioms AzerothSpec.Timer.tickNat_eq_zero_iff
#print axioms AzerothSpec.Timer.tickNat_zero_diff
#print axioms AzerothSpec.Timer.tickNat_add
#print axioms AzerothSpec.Timer.tickNat_anti_diff

/-! ## Signed decrement -/
#print axioms AzerothSpec.Timer.tickInt_le_self
#print axioms AzerothSpec.Timer.tickInt_nonpos_iff
#print axioms AzerothSpec.Timer.tickInt_add
#print axioms AzerothSpec.Timer.tickInt_anti_diff

/-! ## Clamps -/
#print axioms AzerothSpec.Timer.extendCapped_le_total
#print axioms AzerothSpec.Timer.extendCapped_ge
#print axioms AzerothSpec.Timer.shortenFloored_nonneg
#print axioms AzerothSpec.Timer.shortenFloored_le

/-! ## Periodic, drain, gated, and realign steps -/
#print axioms AzerothSpec.Timer.periodicStep_ticked_iff
#print axioms AzerothSpec.Timer.periodicStep_bounds_of_fired
#print axioms AzerothSpec.Timer.periodicStep_eq_of_not_fired
#print axioms AzerothSpec.Timer.perSecondStep_due_iff
#print axioms AzerothSpec.Timer.perSecondStep_due_value
#print axioms AzerothSpec.Timer.gatedTickInt_of_nonpos
#print axioms AzerothSpec.Timer.gatedTickInt_expired_iff
#print axioms AzerothSpec.Timer.realignTimer_bounds
