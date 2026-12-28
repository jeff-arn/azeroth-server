import AzerothSpec.EquipTheorems

/-!
Axiom audit for the offhand equip-gating theorems (parity
slice JEF-563).

Every theorem in `AzerothSpec.EquipTheorems` is listed
below with `#print axioms`. A clean audit prints, per
theorem, either "does not depend on any axioms" or a
dependency list drawn only from `propext`,
`Classical.choice`, and `Quot.sound`. Any other entry (a
stub-proof axiom, or the native-code axiom
`Lean.ofReduceBool`) fails the CI gate. This file is
imported by the library root so `lake build` prints the
full audit on every build.
-/

/-! ## Offhand equip gating (JEF-563) -/
#print axioms AzerothSpec.Equip.needsDualWield_pins
#print axioms AzerothSpec.Equip.offhandGate_shield_bypass
#print axioms AzerothSpec.Equip.offhandGate_holdable_bypass
#print axioms AzerothSpec.Equip.offhandGate_weaponoffhand_deny
#print axioms AzerothSpec.Equip.offhandGate_weaponoffhand_allow
#print axioms AzerothSpec.Equip.offhandGate_weapon_deny
#print axioms AzerothSpec.Equip.offhandGate_twohand_shield
#print axioms AzerothSpec.Equip.offhandGate_twohand_order
#print axioms AzerothSpec.Equip.weaponThrottleBlocks_pins
#print axioms AzerothSpec.Equip.weaponThrottleArm_rogue_pin
#print axioms AzerothSpec.Equip.weaponThrottleArm_nonrogue_pin
#print axioms AzerothSpec.Equip.weaponThrottleArm_relic_pins
#print axioms AzerothSpec.Equip.weaponThrottleArm_running_no_restart
#print axioms AzerothSpec.Equip.weaponThrottleArm_calm_noop
#print axioms AzerothSpec.Equip.weaponThrottleArm_nonweapon_noop
#print axioms AzerothSpec.Equip.weaponThrottleTick_pins
