/-
Offhand equip gating — Lean 4 model (parity slice JEF-563).

Pins: the gate below is pinned in its doc comment to the Rust
arm (`Map::can_equip_item`, `vmangos-rs/crates/mangos-map/src/inventory.rs`)
and to the C++ parity oracle (VMaNGOS is Tier 1 truth; see
`docs/spec-mapping.md`, offhand equip gating P-EQP-1). This file
models the RUST offhand arms branch-for-branch over caller-side
facts: the destination slot is already the offhand (slot 16),
dual-wield is known spell 674, and two-hand use is the
mainhand-row read. Outcomes are the equip error codes
(`ERR_OK = 0`, `ERR_TWOHANDED_EQUIPPED = 13`,
`ERR_CANT_DUAL_WIELD = 14`; C++ `EQUIP_ERR_*`,
`ItemDefines.h:37-53`, same numbers). Where Rust and C++
diverge, the divergence is named at the exact definition it
touches; nothing is smoothed toward either side.

Out of model (named, not smoothed): the 2H-equip `!swap`
arm shape (Rust `ERR_TWOHANDED_EQUIPPED`, C++ `SWAP` vs
`INVENTORY_FULL`; triage residual (c), rides the JEF-563
close-note), the slot-search and use-check gates above the
offhand arms, and dual-wield auto-learn (C++ `Player.cpp:700-702`
has no Rust equivalent; triage U2, out of slice).

Theorems over these predicates live in
`AzerothSpec.EquipTheorems`. There is no equip-trace
generator: the composed arms are pinned by six Rust tests
(`ai.rs` `probe_563_*` / `equip_563_*`), not by DRT goldens.
-/

namespace AzerothSpec.Equip

/-- Dual-wield demand (Rust `inventory.rs` offhand arm;
C++ `Player::CanEquipItem`, `Player.cpp:9701-9705`): an
offhand equip demands dual-wield (spell 674) exactly for
weapon inventory types — `INVTYPE_WEAPON = 13` and
`INVTYPE_WEAPONOFFHAND = 22` (`ItemPrototype.h:115-125`).
Shields (14) and holdables (23) bypass; the C++ gate has
no arm for them. `INVTYPE_2HWEAPON = 17` also reads
false here: C++ denies it offhand unconditionally
(`Player.cpp:9707-9708`), but both slot maps route 2H
mainhand-only (C++ `Item.cpp:628-630`, Rust
`allowed_equip_slots`), so the offhand arms never see it. -/
def needsDualWield (inventoryType : Nat) : Bool :=
  inventoryType == 13 || inventoryType == 22

/-- Offhand equip outcome (Rust `inventory.rs` offhand
arms; C++ `Player.cpp:9701-9712`): code 0 on success, 13
when a two-hander is equipped, 14 when a weapon offhand
lacks dual-wield. The two-hand check runs FIRST (Rust
order): a weapon offhand with a two-hander equipped and
no 674 yields 13. C++ checks dual-wield first and yields
14 there (triage residual (b), rides the JEF-563
close-note, not a numbered exception). Type 13 without
674 is pre-filtered upstream by the Rust slot map (slot
16 offered only when dual-wield is known), so the 13
deny arm below matches the C++ gate text but is reached
in Rust only when 674 is known (and then allows). -/
def offhandGate (inventoryType : Nat) (canDualWield twoHandUsed : Bool) : Nat :=
  if twoHandUsed then 13
  else if needsDualWield inventoryType then
    if canDualWield then 0 else 14
  else 0

end AzerothSpec.Equip
