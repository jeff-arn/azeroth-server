/-
T1 XP formulas — Lean 4 model (Phase 0, slice 3).

Pins: each definition is pinned in its doc comment to the Rust source in
`vmangos-rs/crates/mangos-map/src/xp.rs` and to the C++ parity oracle
(VMaNGOS is Tier 1 truth; see `agent-docs/spec-mapping.md`, reqs XP-1..XP-7).
Definitions are total functions over `Nat` (Rust `u32`), `Int` (signed level
differences), and `Rat` (Rust/C++ `f32` factors and multipliers).

Idealizations, uniform across the file:

* `u32` is modeled as unbounded `Nat`: no wraparound or saturation. The
  definitions agree with the Rust/C++ arithmetic wherever the `u32`
  arithmetic does not overflow — in particular on every level range the
  1.12.1 client admits.
* `f32` is modeled as exact `Rat`. Decimal constants take their exact
  decimal value (`0.05` is `1/20`, `1.166` is `583/500`, and so on);
  binary floating-point rounding is not modeled. Slice 5 diffs this
  model against Rust golden vectors to confirm the idealization.
* The Rust `f32 as u32` casts saturate in Rust; here a negative
  intermediate becomes `0` (via `Int.toNat`), which matches that
  saturation, and no upper clamp is applied (see the first bullet).

Explicitly OUT of this model:

* `OnBaseGainCalculation` script hooks: no hook point is modeled; the
  formulas are the un-hooked C++/Rust computation.
* `reward_quest_xp` (Rust xp.rs:1097) is a `GiveXP` call site, not a
  formula; it stays out of T1 scope (`agent-docs/spec-mapping.md`).
* Former EXC-1 (closed by W2a, JEF-314): the victim-IsPet `0.75`
  factor (Formulas.h:165-166) was unapplied while Rust had no
  counterpart; it is now threaded as `victimIsPet` and applied here.
  The named constant `exc1PetVictimFactor` keeps its EXC-1 name as
  history.
-/

namespace AzerothSpec.Xp

/-- `CREATURE_TYPE_CRITTER` (Rust xp.rs:24). -/
def creatureTypeCritter : Nat := 8

/-- `CREATURE_TYPE_NOT_SPECIFIED` (Rust xp.rs:26). -/
def creatureTypeNotSpecified : Nat := 10

/-- `CREATURE_TYPE_TOTEM` (Rust xp.rs:28). -/
def creatureTypeTotem : Nat := 11

/-- `CREATURE_ELITE_NORMAL` rank value (Rust xp.rs:31). -/
def rankNormal : Nat := 0

/-- `CREATURE_ELITE_RARE` rank value (Rust xp.rs:33). -/
def rankRare : Nat := 4

/-- `CREATURE_STATIC_FLAG_NO_XP` (Rust xp.rs:35). -/
def staticFlagNoXp : Nat := 0x0000_0002

/-- The `CreatureInfo` fields the kill-XP formula reads (Rust
`mangos-world-data` `creature_template.rs` `CreatureInfo`: `creature_type`,
`rank`, `xp_multiplier`, `health_multiplier`, `static_flags1`), with the
`f32` multipliers idealized to `Rat`. -/
structure CreatureInfo where
  /-- `creature_type` column (enum `CreatureType`). -/
  creatureType : Nat
  /-- `rank` column (elite rank). -/
  rank : Nat
  /-- `static_flags1` bitflags. -/
  staticFlags1 : Nat
  /-- `health_multiplier`. -/
  healthMultiplier : Rat
  /-- `xp_multiplier`. -/
  xpMultiplier : Rat
deriving DecidableEq

/-- The `XpRates` fields the kill-XP formula reads (Rust map.rs `XpRates`:
`kill` and `kill_elite`; `quest` and `explore` belong to other formulas),
with `f32` idealized to `Rat`. -/
structure XpRates where
  /-- `kill` (`CONFIG_FLOAT_RATE_XP_KILL`). -/
  kill : Rat
  /-- `kill_elite` (`CONFIG_FLOAT_RATE_XP_KILL_ELITE`). -/
  killElite : Rat
deriving DecidableEq

/-- Floor of a rational: `q.num / q.den` with Euclidean division (`q.den`
is always positive). -/
def ratFloor (q : Rat) : Int :=
  q.num / (q.den : Int)

/-- Round half to even: Rust `f32::round_ties_even` (xp.rs:162-164) and
C++ `std::nearbyint` under the default rounding mode (Formulas.h:172).
The equivalence of the two is a named assumption in
`agent-docs/spec-mapping.md`; this is the single definition both are modeled
by. -/
def roundTiesEven (q : Rat) : Int :=
  let f := ratFloor q
  let frac : Rat := q - (f : Rat)
  if frac < (1 / 2 : Rat) then f
  else if frac > (1 / 2 : Rat) then f + 1
  else if f % 2 = 0 then f
  else f + 1

/-- `roundTiesEven` followed by the Rust `as u32` cast: negative results
saturate to `0` (`Int.toNat`). -/
def roundTiesEvenToNat (q : Rat) : Nat :=
  (roundTiesEven q).toNat

/-- The Rust `f32 as u32` truncating cast (exploration XP): truncate
toward zero, negatives saturate to `0`. On non-negative `q` this is the
floor; on negative `q` both the floor and the truncated value map to `0`
under `Int.toNat`, matching Rust saturation. -/
def truncToNat (q : Rat) : Nat :=
  (ratFloor q).toNat

/-- XP-1 `gray_level` (Rust xp.rs:49) — C++ `GetGrayLevel`
(`vmangos/src/game/Formulas.h:43`). The highest victim level
that still counts as gray (no XP) for a player of level `plLevel`.
Branch-for-branch; the `Nat` subtractions cannot underflow on their
branches (`plLevel ≥ 6`, then `plLevel ≥ 40`), so truncated subtraction
agrees with the `u32` arithmetic. -/
def grayLevel (plLevel : Nat) : Nat :=
  if plLevel ≤ 5 then 0
  else if plLevel ≤ 39 then plLevel - 5 - plLevel / 10
  else plLevel - 1 - plLevel / 5

/-- XP-2 `zero_difference` (Rust xp.rs:61) — C++ `GetZeroDifference`
(`vmangos/src/game/Formulas.h:67`). Written with the C++ `<` thresholds;
they cut at exactly the Rust match ranges `0..8, 8..10, …, 55..60, _`. -/
def zeroDifference (plLevel : Nat) : Nat :=
  if plLevel < 8 then 5
  else if plLevel < 10 then 6
  else if plLevel < 12 then 7
  else if plLevel < 16 then 8
  else if plLevel < 20 then 9
  else if plLevel < 30 then 11
  else if plLevel < 40 then 12
  else if plLevel < 45 then 13
  else if plLevel < 50 then 14
  else if plLevel < 55 then 15
  else if plLevel < 60 then 16
  else 17

/-- XP-3 `base_gain_level_factor` (Rust xp.rs:81) — C++
`BaseGainLevelFactor` (`vmangos/src/game/Formulas.h:94`). Above-level
victims scale by `1 + 0.05 * min(victimLevel - plLevel, 4)`; below-level
but non-gray victims scale linearly to `0` at the zero difference; gray
victims give `0`. The middle numerator is computed over `Rat`, so it is
exact; on that branch `victimLevel > grayLevel plLevel` keeps the `u32`
form `(ZD + victimLevel) - plLevel` from underflowing within client level
range (slice 4 proves the XP-1/2 link invariant only for `plLevel < 61`;
e.g. (100, 80) underflows `u32` in Rust — UNDERFLOW-1, excluded from
goldens by predicate — while the model stays total), and the two forms
agree where no underflow occurs. -/
def baseGainLevelFactor (plLevel victimLevel : Nat) : Rat :=
  if victimLevel ≥ plLevel then
    1 + (1 / 20 : Rat) * (min (victimLevel - plLevel) 4 : Rat)
  else if victimLevel > grayLevel plLevel then
    ((zeroDifference plLevel : Rat) + (victimLevel : Rat) - (plLevel : Rat))
      / (zeroDifference plLevel : Rat)
  else 0

/-- XP-4 `base_gain` (Rust xp.rs:96) — C++ `BaseGain`
(`vmangos/src/game/Formulas.h:115`): `(ownerLevel * 5 + 45)` times the
level factor. The owner/unit split is kept (it is the caller, Rust
xp.rs:146, that passes the gainer level for both; see `creatureXpGain`).
The `u32` multiply-then-cast shape is mirrored. No
`OnBaseGainCalculation` hook is modeled. -/
def baseGain (ownerLevel unitLevel mobLevel : Nat) : Rat :=
  (((ownerLevel * 5 : Nat) : Rat) + 45) * baseGainLevelFactor unitLevel mobLevel

/-- XP-5 `xp_in_group_rate` (Rust xp.rs:104) — C++ `xp_in_group_rate`
(`vmangos/src/game/Formulas.h:175`). The C++ raid flag is unused in the
formula and, as in Rust, is not an argument. Decimal constants are exact:
`1.166 = 583/500`, `1.3 = 13/10`, `1.4 = 7/5`, `0.05 = 1/20`,
`0.01 = 1/100`. -/
def xpInGroupRate (count : Nat) : Rat :=
  match count with
  | 0 => 1
  | 1 => 1
  | 2 => 1
  | 3 => (583 / 500 : Rat)
  | 4 => (13 / 10 : Rat)
  | 5 => (7 / 5 : Rat)
  | n => max (1 - (n : Rat) * (1 / 20 : Rat)) (1 / 100 : Rat)

/-- `IsElite` for a non-pet victim (Rust xp.rs:115): every rank except
normal and rare. -/
def isElite (info : CreatureInfo) : Bool :=
  info.rank != rankNormal && info.rank != rankRare

/-- Former EXC-1 factor (named exception, closed by W2a, JEF-314;
history in `agent-docs/spec-mapping.md`): C++ `Gain` multiplies by `0.75`
when the victim is a pet (`vmangos/src/game/Formulas.h:165-166`).
Rust `creature_xp_gain` now threads `victim_is_pet`, and
`creatureXpGain` below applies this factor for pet victims. The
`exc1` name stays so the closure stays traceable. -/
def exc1PetVictimFactor : Rat := 3 / 4

/-- XP-6 `creature_xp_gain` (Rust xp.rs:126) — C++ `Gain`
(`vmangos/src/game/Formulas.h:121`), PARTIAL pin. This is the Rust
player-gainer behavior, branch-for-branch:

* Spell-created critter/unspecified/totem victims and
  `health_multiplier ≤ 0.1` give `0` (Formulas.h:123-124; Rust takes the
  `UNIT_CREATED_BY_SPELL` test as the `createdBySpell` argument).
* The `CREATURE_STATIC_FLAG_NO_XP` bit gives `0` (Formulas.h:129-130).
* A gray victim gives `0` through `baseGain = 0` (Formulas.h:151-153).
* Elites scale by `5/2` in a non-raid dungeon, else `2`, then by the
  elite kill rate (Formulas.h:155-163); pet victims then scale by
  `exc1PetVictimFactor` (`0.75`, Formulas.h:165-166 —
  formerly EXC-1, closed by W2a); then the creature
  `xp_multiplier` and the kill rate apply (Formulas.h:168,170), and the
  result rounds half to even (Formulas.h:172; see `roundTiesEvenToNat`).
  Rust takes the runtime `IsPet` test as the `victimIsPet` argument
  (`Map::is_pet` at every call site).

Named gaps against the C++ oracle, all inherited from Rust (see
`agent-docs/spec-mapping.md`); none is silently resolved here:

* C++ `IsElite` is false for pets (Creature.h:197-204) while the
  elite step here is rank-only, so an elite-rank pet victim earns the
  elite scaling times `0.75` (composed behavior, pinned in goldens;
  residual named in `agent-docs/spec-mapping.md`, out of W2a scope).
* The `UNIT_STATE_NO_KILL_REWARD` early-out (Formulas.h:126-127) has no
  Rust state and no argument here.
* The damage-origin modifier (Formulas.h:169) is hardcoded `1` in Rust
  and is the identity here.
* The pet-gainer owner/unit level split and its `WOW_PATCH_107` gate
  (Formulas.h:134-149) are unmodeled: as at Rust xp.rs:146, the gainer
  level is passed to `baseGain` for both owner and unit. -/
def creatureXpGain (gainerLevel mobLevel : Nat) (info : CreatureInfo)
    (createdBySpell nonRaidDungeon victimIsPet : Bool)
    (rates : XpRates) : Nat :=
  if createdBySpell ∧ (info.creatureType = creatureTypeCritter
      ∨ info.creatureType = creatureTypeNotSpecified
      ∨ info.creatureType = creatureTypeTotem
      ∨ info.healthMultiplier ≤ (1 / 10 : Rat)) then 0
  else if info.staticFlags1 &&& staticFlagNoXp ≠ 0 then 0
  else
    let base := baseGain gainerLevel gainerLevel mobLevel
    if base = 0 then 0
    else
      let afterElite :=
        if isElite info then
          base * (if nonRaidDungeon then (5 / 2 : Rat) else 2) * rates.killElite
        else base
      -- Former EXC-1 point (closed by W2a): C++ multiplies by
      -- `exc1PetVictimFactor` (`0.75`) here when the victim is a pet
      -- (Formulas.h:165-166); Rust threads `victim_is_pet` and so
      -- does this model, in the same order.
      let afterPet :=
        if victimIsPet then afterElite * exc1PetVictimFactor else afterElite
      roundTiesEvenToNat (afterPet * info.xpMultiplier * rates.kill)

/-- XP-7 `exploration_xp` (Rust xp.rs:178) — C++ discovery XP in
`Player::CheckAreaExploreAndOutdoor`
(`vmangos/src/game/Objects/Player.cpp:6271-6290`; not in Formulas.h).
The two `GetBaseXP` reads are arguments, mirroring the Rust split:
`baseAtArea` is `GetBaseXP(areaLevel)` and `baseAtPlus5` is
`GetBaseXP(level + 5)`. The call-site guards (`AreaLevel > 0`, below max
level, Player.cpp:6272) stay outside, as in Rust. The far-above-area
percent is clamped to `[0, 100]` over `Int` (Player.cpp:6280-6283) and
the `* percent / 100` step is integer arithmetic; the final `* rate`
products truncate like the Rust `as u32` casts (`truncToNat`). -/
def explorationXp (level : Nat) (areaLevel : Int)
    (baseAtArea baseAtPlus5 : Nat) (rate : Rat) : Nat :=
  let diff : Int := (level : Int) - areaLevel
  if diff < -5 then truncToNat ((baseAtPlus5 : Rat) * rate)
  else if diff > 5 then
    let rawPercent : Int := 100 - (diff - 5) * 5
    let percent : Int :=
      if rawPercent > 100 then 100
      else if rawPercent < 0 then 0
      else rawPercent
    truncToNat (((baseAtArea * percent.toNat / 100 : Nat) : Rat) * rate)
  else truncToNat ((baseAtArea : Rat) * rate)

end AzerothSpec.Xp
