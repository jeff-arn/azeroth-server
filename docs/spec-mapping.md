# Spec mapping — Lean verification pilot (P-JEF-11)

Tracking doc for Lean 4 verification of azeroth-server. Linear is tracking
only; this file plus `lean/` is the spec.

Settled decision: VMaNGOS C++ is Tier 1 parity truth. Each Lean model pins to
a named C++ file:line and must match it. Known-wrong cases become named
exceptions here, never silent drift.

## T1 XP formulas (Phase 0)

Rust source: `vmangos-rs/crates/mangos-map/src/xp.rs`
C++ oracle: `vmangos/src/game/Formulas.h` (repo path; the Linear project text
cites a different path — the repo wins, content re-validated 2026-12-12).

| Req | Rust (xp.rs) | C++ oracle | Lean def | Theorems | Axioms | DRT |
|-----|--------------|------------|----------|----------|--------|-----|
| XP-1 | `gray_level`:49 | `GetGrayLevel` Formulas.h:43 | `AzerothSpec.Xp.grayLevel` (`lean/AzerothSpec/Xp.lean`) | `grayLevel_*` in `lean/AzerothSpec/XpTheorems.lean` (branch equations, `grayLevel_le/lt`, `grayLevel_eq_zero_iff`, monotonicity, boundaries, ≤47 on 0--60) | clean (`XpAxiomAudit.lean`) | slice 5 |
| XP-2 | `zero_difference`:61 | `GetZeroDifference` Formulas.h:67 | `AzerothSpec.Xp.zeroDifference` (`lean/AzerothSpec/Xp.lean`) | `zeroDifference_*` (bounds [5,17], positivity incl. `Rat` cast, =17/=5 characterizations, monotonicity) + XP-1/XP-2 gap invariant & level-100 counterexample | clean (`XpAxiomAudit.lean`) | slice 5 |
| XP-3 | `base_gain_level_factor`:81 | `BaseGainLevelFactor` Formulas.h:94 | `AzerothSpec.Xp.baseGainLevelFactor` (`lean/AzerothSpec/Xp.lean`) | `baseGainLevelFactor_*` (branch equations, above bounds [1,6/5] + cap, mid positivity & <1, non-negativity, gray-cutoff iff, victim monotonicity; client-range `pl<61` where needed) | clean (`XpAxiomAudit.lean`) | slice 5 |
| XP-4 | `base_gain`:96 | `BaseGain` Formulas.h:115 | `AzerothSpec.Xp.baseGain` (`lean/AzerothSpec/Xp.lean`) | `baseGain_*` (gray zero, equal-level prefactor, non-negativity, mob monotonicity, above ≤6/5·prefactor) | clean (`XpAxiomAudit.lean`) | slice 5 |
| XP-5 | `xp_in_group_rate`:104 | `xp_in_group_rate` Formulas.h:175 | `AzerothSpec.Xp.xpInGroupRate` (`lean/AzerothSpec/Xp.lean`) | `xpInGroupRate_*` (values 0--5, tail equation, bounds [1/100,7/5], floor at ≥20, small-range monotonicity, tail antitonicity) | clean (`XpAxiomAudit.lean`) | slice 5 |
| XP-6 | `creature_xp_gain`:122 | `Gain` Formulas.h:121 (PARTIAL, see exceptions) | `AzerothSpec.Xp.creatureXpGain` (`lean/AzerothSpec/Xp.lean`) | `creatureXpGain_*` (spell/flag/gray zero cases, Rust baseline pin 95 = EXC-1 point, elite-dungeon rounding pin 238) + `roundTiesEven_ties` | clean (`XpAxiomAudit.lean`) | slice 5 |
| XP-7 | `exploration_xp`:168 | `Player::CheckAreaExploreAndOutdoor` Player.cpp:6271-6290 (NOT in Formulas.h; Rust matches incl. arg-split of the two GetBaseXP reads) | `AzerothSpec.Xp.explorationXp` (`lean/AzerothSpec/Xp.lean`) | `explorationXp_*` (far-below/mid branch equations, rate-0 collapse, 25-above cutoff, branch pins) | clean (`XpAxiomAudit.lean`) | slice 5 |

Slice 4 (XP theorems) landed 63 theorems in `lean/AzerothSpec/XpTheorems.lean`,
zero `sorry`, `lake build` green. Axiom audit
(`lean/AzerothSpec/XpAxiomAudit.lean`, `#print axioms` for all 63): every
theorem depends only on `propext`/`Classical.choice`/`Quot.sound` (48), a
subset without `Classical.choice` (11), or no axioms (4). No theorem assumes
anything about unverified Rust/C++ code; model fidelity is slice 5's DRT.
Client-range caveat proven in-model: `p - grayLevel p ≤ zeroDifference p`
holds for `p < 61` and fails at `p = 100`, so XP-3 positivity/cutoff/
monotonicity carry `pl < 61`. EXC-1 stays named and unclosed (baseline pin
asserts the Rust value only).

XP-1..XP-5 verified exact, branch-for-branch (JEF-303).

`reward_quest_xp`:1084 is OUT of T1 formula scope: it is a
`GiveXP(xp, nullptr)` call-site from `RewardQuest` (Player.cpp:13049-13052),
not a formula. Rust `rested=false` (:1092) matches C++ `restedBonusXP`
(Player.cpp:3074).

## Named exceptions

- EXC-1 (unmodeled drift): victim-IsPet 0.75 factor (Formulas.h:165-166) has
  NO Rust counterpart in xp.rs. Slices 3-6 must name this, never silently
  match one side.
- `Gain` partial gaps (documented in Rust xp.rs:5-9): (a) NO_KILL_REWARD state
  (Formulas.h:126) never set in Rust; (b) damage-origin modifier
  (Formulas.h:169) hardcoded 1.0; (c) pet-gainer owner/unit split +
  WOW_PATCH_107 gate (Formulas.h:134-149) unmodeled, Rust passes gainer level
  twice (:141).
- Rounding equivalence assumed: Rust `round_ties_even` (:152-155) ==
  C++ `nearbyint` (:172) under default mode (slice 5 to confirm via goldens).
- Extra: `GetColorCode` (Formulas.h:53) has no Rust counterpart in xp.rs.
