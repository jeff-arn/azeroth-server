import AzerothSpec.HonorCore
import AzerothSpec.Xp

/-
Honor gain formulas — Lean 4 model (JEF-331, slice 2).

Family (JEF-418 verdict): the pure per-kill formulas — the full
honor gain (P-HON-1), its honorable-kill wrapper (P-HON-2), and
dishonorable-kill points (P-HON-4). P-HON-3 (kills today) is a
core fold in `AzerothSpec.HonorCore`. Vector-DRT shape like the
XP pilot. The level-difference factor is XP-3, reused verbatim
from `AzerothSpec.Xp` exactly as both implementations reuse it
(Rust imports `xp::base_gain_level_factor`; C++ calls
`XP::BaseGainLevelFactor`).

Pins: `agent-docs/spec-mapping.md` (P-HON-1/2/4). VMaNGOS C++ is
Tier 1 truth; definitions model the RUST behavior
branch-for-branch and divergences stay named exceptions.

Rust sources: `vmangos-rs/crates/mangos-map/src/honor.rs`
(gain, wrapper), `vmangos-rs/crates/mangos-entities/src/honor.rs`
(DK points).
C++ oracle: `vmangos/src/game/Formulas.h` (`Honor::GetHonorGain`),
`vmangos/src/game/HonorMgr.cpp` (wrapper, DK points),
`vmangos/cmake/generators/Progression.h.in` (patch numbers).

Idealizations: the `HonorCore` header applies, plus — `exp` is
an oracle input (SRP precedent): the exact exponent argument
`0.05331 * victimRank` is `rankExpArg` below, and the gain
takes the evaluated factor as an explicit `Rat` argument. No
property of `exp` itself is used; the DRT pins argument and
factor separately (EXC-HON-20 covers the float edges).
-/

namespace AzerothSpec.HonorGain

open AzerothSpec.HonorCore

/-- `WOW_PATCH_108` (Progression.h.in:72): the pre-1.8
exp-factor boundary. -/
def wowPatch108 : Nat := 6

/-- `WOW_PATCH_110` (Progression.h.in:74): the minimum-kills
default boundary (family-shared; consumed in
`AzerothSpec.WeeklyScores`). -/
def wowPatch110 : Nat := 8

/-- `WOW_PATCH_112` (Progression.h.in:76): the 10-per-day
diminishing boundary and the post-1.12 breakpoints. -/
def wowPatch112 : Nat := 10

/-- The victim visual rank reinterpreted as `u32`
(mangos-map honor.rs:75 — `i8` sign-extended to `i32`, bytes
read back as `u32`; C++ `uint32 victimRank = ...
visualRank`, HonorMgr.cpp:983, the same two-complement value).
For an `i8`-range input this is `visualRank` itself when
non-negative and `2^32 + visualRank` when negative — which is
what makes the exponential overflow for dishonorable-rank
victims, exactly as in the original arithmetic. Stated for
every `Int` as the mathematical mod-`2^32` representative. -/
def victimRankU32 (visualRank : Int) : Nat :=
  (visualRank % 4294967296).toNat

/-- The exact exponent argument `0.05331 * victimRank`
(Formulas.h:237; mangos-map honor.rs:79): `0.05331 =
5331/100000`. The `exp` of this argument is the oracle factor
the gain definitions take as input (file header). -/
def rankExpArg (visualRank : Int) : Rat :=
  (5331 / 100000 : Rat) * (victimRankU32 visualRank : Rat)

/-- Same-victim diminishing count: penalty steps 10 from patch
1.12 on or without accurate rewards, else 4 (mangos-map
honor.rs:51-55; Formulas.h:206-208). -/
def sameVictimPenaltySteps (wowPatch : Nat) (accurateRewards : Bool) :
    Nat :=
  if wowPatch ≥ wowPatch112 || !accurateRewards then 10 else 4

/-- Same-victim diminishing factor: 0 once today's kills of
this victim reach the step count, else `1 - kills / steps`
(mangos-map honor.rs:57-61; Formulas.h:210). EXC-HON-20: Rust
divides in `f64`, C++ in `float` then widens — sub-ulp, exact
here. -/
def sameVictimFactor (wowPatch : Nat) (accurateRewards : Bool)
    (totalKills : Nat) : Rat :=
  let steps := sameVictimPenaltySteps wowPatch accurateRewards
  if totalKills ≥ steps then 0
  else 1 - (totalKills : Rat) / (steps : Rat)

/-- Killer-level coefficient bands (mangos-map honor.rs:62-69;
Formulas.h:215-228 — the C++ final `else` repeats the ≤19
value as a catch-all, and the Rust `_` arm does the same).
Exact decimals: `0.9545 = 1909/2000`, `0.5707 = 5707/10000`,
`0.3434 = 1717/5000`, `0.2070 = 207/1000`, `0.1212 =
303/2500`. -/
def levelCoeff (killerLevel : Nat) : Rat :=
  if killerLevel ≥ 60 then 1
  else if killerLevel ≥ 50 then (1909 / 2000 : Rat)
  else if killerLevel ≥ 40 then (5707 / 10000 : Rat)
  else if killerLevel ≥ 30 then (1717 / 5000 : Rat)
  else if killerLevel ≥ 20 then (207 / 1000 : Rat)
  else (303 / 2500 : Rat)

/-- Exponential base factor: `188.3`, or `157.4` before patch
1.8 with accurate rewards (mangos-map honor.rs:70-74;
Formulas.h:230-235). -/
def expFactor (wowPatch : Nat) (accurateRewards : Bool) : Rat :=
  if wowPatch < wowPatch108 && accurateRewards
  then (787 / 5 : Rat)
  else (1883 / 10 : Rat)

/-- P-HON-1 full honor gain (`honor_gain_full`, mangos-map
honor.rs:41-83) — C++ `Honor::GetHonorGain`
(Formulas.h:198-237):

`levelCoeff * sameVictim * (expFactor * rankFactor) * diff /
groupSize`

with `diff` = XP-3 `baseGainLevelFactor` and `rankFactor`
the oracle `exp (rankExpArg victimVisualRank)` (the visual
rank itself enters only through that argument, so it is not a
separate parameter). EXC-HON-3: the divisor is
`groupSize.max(1)` (mangos-map honor.rs:81) where the C++
formula divides by the raw `groupSize` and its wrapper
returns 0 first (HonorMgr.cpp:979-980) — unreachable, every
caller passes ≥ 1; the wrapper half is
`honorableKillPoints` below. EXC-HON-20: the product is
`f64` then cast `f32` in Rust, `float`/`double` mixed in C++;
exact here. Levels are `Nat` (EXC-HON-11: C++ takes `uint8`
levels, Rust `u32`). -/
def honorGainFull (wowPatch : Nat) (accurateRewards : Bool)
    (killerLevel victimLevel : Nat) (rankFactor : Rat)
    (totalKills groupSize : Nat) : Rat :=
  levelCoeff killerLevel *
    sameVictimFactor wowPatch accurateRewards totalKills *
    (expFactor wowPatch accurateRewards * rankFactor) *
    AzerothSpec.Xp.baseGainLevelFactor killerLevel victimLevel /
    (max groupSize 1 : Rat)

/-- P-HON-2 honorable-kill wrapper (`honorable_kill_points`,
mangos-map honor.rs:293-316) — C++ `HonorableKillPoints`
(HonorMgr.cpp:977-988): 0 when either side is missing (Rust
missing player row, C++ null unit) or the group size is 0
(C++ arm; Rust's only call site passes 1 and `honorGainFull`
maxes instead — EXC-HON-3 lives between the two); otherwise
the full gain over the killer's own today-count for this
victim (`totalKillsToday` at the player victim key, core),
the victim's visual rank (through `rankFactor`), and both
levels. Presence, counts, and levels are extraction inputs. -/
def honorableKillPoints (killerPresent victimPresent : Bool)
    (wowPatch : Nat) (accurateRewards : Bool)
    (killerLevel victimLevel : Nat) (rankFactor : Rat)
    (totalKills groupSize : Nat) : Rat :=
  if !killerPresent || !victimPresent || groupSize == 0 then 0
  else honorGainFull wowPatch accurateRewards killerLevel victimLevel
    rankFactor totalKills groupSize

/-- P-HON-4 dishonorable-kill points
(`dishonorable_kill_points`, entities/honor.rs:152-168) —
C++ `DishonorableKillPoints` (HonorMgr.cpp:960-975): base 10
with four disjoint level-band adds (30..35 `1.5/level`,
36..41 `2/level`, 42..50 `3.2/level`, 51+ `4/level` — exact
decimals `3/2` and `16/5`), capped at 100. The disjointness
makes the sequential adds a piecewise sum, as written here.
The level is the KILLER's at the call site (P-HON-11,
mangos-map honor.rs:255-260, clamped to a byte there —
EXC-HON-11 range scope) despite the Rust doc comment naming
the victim. -/
def dishonorableKillPoints (level : Nat) : Rat :=
  let result : Rat :=
    10 +
    (if 30 ≤ level && level ≤ 35
     then (3 / 2 : Rat) * ((level : Rat) - 29) else 0) +
    (if 36 ≤ level && level ≤ 41
     then 9 + 2 * ((level : Rat) - 35) else 0) +
    (if 42 ≤ level && level ≤ 50
     then 21 + (16 / 5 : Rat) * ((level : Rat) - 41) else 0) +
    (if level ≥ 51 then 50 + 4 * ((level : Rat) - 50) else 0)
  if result > 100 then 100 else result

end AzerothSpec.HonorGain