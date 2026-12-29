/-
Offhand equip gating — Lean 4 model (parity slice JEF-563).

Pins: the gate below is pinned in its doc comment to the Rust
arm (`Map::can_equip_item`, `vmangos-rs/crates/mangos-map/src/inventory.rs`)
and to the C++ parity oracle (VMaNGOS is Tier 1 truth; see
`agent-docs/spec-mapping.md`, offhand equip gating P-EQP-1). This file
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

/-- Weapon-change throttle gate (Rust `inventory.rs`
`can_equip_item` throttle arm; C++
`Player::CanEquipItem`, `Player.cpp:9658`): an in-combat
weapon-class equip (`ITEM_CLASS_WEAPON = 2`,
`ItemPrototype.h:139`) is refused while the swap timer
still runs. The gate reads the weapon CLASS only:
relics arm the timer but are never gated (the oracle
asymmetry, `Player.cpp:9658` vs `:10286`). -/
def weaponThrottleBlocks (classId : Nat) (inCombat : Bool) (timerMs : Nat) : Bool :=
  inCombat && classId == 2 && timerMs != 0

/-- Weapon-change throttle start (Rust `inventory.rs`
`apply_weapon_throttle`; C++ `Player::EquipItem`,
`Player.cpp:10286-10307`): a successful in-combat equip
of a weapon-class item or a relic (`INVTYPE_RELIC = 28`)
restarts the timer when it reads zero — 1000 ms for
rogues, 1500 ms for everyone else (the 1.7.0 rule; the
switch spells `6119`/`6123`, `SharedDefines.h:1188-1189`).
Out of scope (named residual at the Rust def): the
oracle also arms the switch spell's GCD
(`AddGCD(*spellProto, 0, true)`, `Player.cpp:10304`). -/
def weaponThrottleArm (classId invType : Nat) (inCombat rogue : Bool) (timerMs : Nat) : Nat :=
  if inCombat && (classId == 2 || invType == 28) && timerMs == 0 then
    (if rogue then 1000 else 1500)
  else timerMs

/-- Weapon-change throttle tick (Rust `inventory.rs`
`update_weapon_change_timer`; C++ `Player::Update`,
`Player.cpp:1203-1209`): counts the timer down by the
update diff, clamping at zero. -/
def weaponThrottleTick (timerMs diffMs : Nat) : Nat :=
  if timerMs == 0 then 0
  else if diffMs >= timerMs then 0
  else timerMs - diffMs

end AzerothSpec.Equip
