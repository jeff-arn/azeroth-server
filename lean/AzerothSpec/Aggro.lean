/-
Creature aggro range — Lean 4 model (parity slice JEF-570).

Pins: the def below is pinned in its doc comment to the
Rust arm (`Map::attack_distance`,
`vmangos-rs/crates/mangos-map/src/ai.rs`) and to the C++
parity oracle (VMaNGOS is Tier 1 truth; see
`agent-docs/spec-mapping.md`, creature aggro range P-AGG-1).
This file models the RUST fixed arms branch-for-branch
over caller-side facts: the detection range is already
the template read and the level difference is already
clamped. Ranges are exact `Rat` (the `f32`-as-`Rat`
convention; binary rounding is not modeled). Where Rust
and C++ diverge, the divergence is named at the exact
definition it touches; nothing is smoothed toward either
side.

Out of model (named, not smoothed): the detect-range
auras (`MOD_DETECT_RANGE` + `MOD_DETECTED_RANGE`,
`Creature.cpp:2094-2102`), the aggro-rate zero gate and
multiply (`:2065-2067`, `:2109`), the minimum clamp
(`min(detection, 5)`, `:2104-2107`), the detection-below-1
zero arm (`:2087-2088`), the disabled-pet and owner-level
arms (`:2069-2076`), the symmetric-vs-one-sided level
clamp shape (Rust `ai.rs:1528-1531` clamps both sides,
C++ `:2081-2082` floors only — the clamp itself is a
caller-side fact here), and the caller size-factor
mismatches (`can_initiate_attack` compares edge distance
via `within_dist` where the C++ callers compare center
distance with `SizeFactor::None`; didier/mule compare
center distance in Rust where C++ uses the default edge
factor).

Theorems over this def live in
`AzerothSpec.AggroTheorems`. There is no aggro-trace
generator: the arms are pinned by two Rust tests
(`target_select_tests.rs`
`probe_570_attack_distance_no_reach_term` /
`attack_distance_uses_detection_range`), not by DRT
goldens.
-/

namespace AzerothSpec.Aggro

/-- Aggro range (Rust `ai.rs` `attack_distance`; C++
`Creature::GetAttackDistance`,
`Creature.cpp:2085-2092`): the template detection range
when set (`Rust :1533-1534`), else 25 minus the
caller-side clamped level difference (`Rust :1536`).
Takes no reach parameter by construction: the oracle
has no reach term, and the removed `+ 2R` / `.max(R)`
were migration drift (`771dc2ee`, no rationale). -/
def attackDistance (detectionRange : Rat) (levelDiff : Int) : Rat :=
  if detectionRange > 0 then detectionRange else 25 - (levelDiff : Rat)

end AzerothSpec.Aggro
