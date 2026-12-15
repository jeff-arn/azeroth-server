import Mathlib.Tactic
import AzerothSpec.Equip

/-!
Offhand equip-gating theorems (parity slice JEF-563)
— proven properties of the model in
`AzerothSpec.Equip` (offhand equip gating P-EQP-1,
`docs/spec-mapping.md`).

Every theorem here is about the Lean model only. No result
assumes anything about Rust or C++ code: fidelity of the
model to the `can_equip_item` offhand arms is established
by the six Rust pins (`ai.rs` `probe_563_*` /
`equip_563_*`), not by extra assumptions in this file and
not by DRT (no equip-trace generator exists). The axiom
audit for every theorem below lives in
`AzerothSpec.EquipAxiomAudit` (`#print axioms`).
-/

namespace AzerothSpec.Equip

/-- The dual-wield demand fires exactly for the weapon
inventory types 13 and 22 (C++ `Player.cpp:9701-9705`);
shields (14), holdables (23), and 2H (17) read false. -/
theorem needsDualWield_pins :
    needsDualWield 13 = true ∧
    needsDualWield 22 = true ∧
    needsDualWield 14 = false ∧
    needsDualWield 23 = false ∧
    needsDualWield 17 = false := by
  decide

/-- A shield equips offhand without dual-wield (the JEF-563
fix: C++ `Player.cpp:9701-9709` has no shield arm). -/
theorem offhandGate_shield_bypass :
    offhandGate 14 false false = 0 :=
  rfl

/-- A holdable equips offhand without dual-wield, like a
shield. -/
theorem offhandGate_holdable_bypass :
    offhandGate 23 false false = 0 :=
  rfl

/-- An offhand weapon without dual-wield is denied with 14
(C++ `Player.cpp:9703-9705`). -/
theorem offhandGate_weaponoffhand_deny :
    offhandGate 22 false false = 14 :=
  rfl

/-- An offhand weapon with dual-wield (674) equips. -/
theorem offhandGate_weaponoffhand_allow :
    offhandGate 22 true false = 0 :=
  rfl

/-- A plain weapon offhand without dual-wield is denied
with 14 at the gate (C++ `Player.cpp:9703-9705`). In Rust
this arm is pre-filtered by the slot map (slot 16 is
offered for type 13 only when 674 is known), so the Rust
witness for the demand is the type-22 arm above. -/
theorem offhandGate_weapon_deny :
    offhandGate 13 false false = 14 :=
  rfl

/-- The kept two-hand arm still covers shields: a shield
with a two-hander equipped yields 13 (C++
`Player.cpp:9711-9712`). -/
theorem offhandGate_twohand_shield :
    offhandGate 14 false true = 13 :=
  rfl

/-- Rust check order (two-hand first): a weapon offhand
with a two-hander equipped and no 674 yields 13. C++
checks dual-wield first and yields 14 (triage residual
(b), close-note, not a numbered exception). -/
theorem offhandGate_twohand_order :
    offhandGate 22 false true = 13 :=
  rfl

end AzerothSpec.Equip
