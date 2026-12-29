/-
PvE fly-hack arm — Lean 4 model (parity slice JEF-566).

Pins: the defs below are pinned in their doc comments to
the Rust arm (`Map::push_unreachable_if_flying`,
`vmangos-rs/crates/mangos-map/src/motion.rs`) and to the
C++ parity oracle (VMaNGOS is Tier 1 truth; see
`agent-docs/spec-mapping.md`, PvE fly-hack arm P-ACH-1). This
file models the RUST `:240`-shape check over caller-side
facts: the target is already a player, the transport
gate already passed, and the spline destination z is
already read. Reaches and heights are exact `Rat` (the
`f32`-as-`Rat` convention; binary rounding is not
modeled). Where Rust and C++ diverge, the divergence is
named at the exact definition it touches; nothing is
smoothed toward either side.

Out of model (named, not smoothed): the `:240`-cadence
call into `chase_set_target_location` (Rust counterpart
landed by JEF-568; cadence itself is not modeled), the
`:332-335` placement
site (a different formula, `GetMaxChaseDistance`), the
water-level, knockback, and charmer exemptions (no
equivalent at the map-side site), and the transport
case (no transport fixture exists; unresolved).

Theorems over these predicates live in
`AzerothSpec.AnticheatTheorems`. There is no
fly-hack-trace generator: the check is pinned by the
flipped Rust probe (`target_select_tests.rs`
`probe_485_anticheat_allowed_keeps_raw`: z 16 and z 14
fire, z 12 stays quiet), not by DRT goldens.
-/

namespace AzerothSpec.Anticheat

/-- Fly-hack allowed distance (Rust `motion.rs`
`push_unreachable_if_flying`; C++
`TargetedMovementGenerator.cpp:240`): raw owner reach
+ raw target reach + 5.0 (`GetCombatReach(false)`
both endpoints, `Unit.cpp:10418-10422`), with no
melee offset and no `ATTACK_DISTANCE` floor. -/
def flyHackAllowed (ownerReach targetReach : Rat) : Rat :=
  ownerReach + targetReach + 5

/-- Fly-hack fire check (C++ `:242`): the target z
minus allowed minus 5.0 clears the owner's spline
destination z. -/
def flyHackFires (ownerReach targetReach targetZ destZ : Rat) : Bool :=
  targetZ - flyHackAllowed ownerReach targetReach - 5 > destZ

end AzerothSpec.Anticheat
