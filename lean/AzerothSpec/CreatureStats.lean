import AzerothSpec.DerivedCore
import AzerothSpec.PlayerStats

/-
Creature derived stats — Lean 4 model (JEF-333, slice 2).

Family (JEF-443 verdict): the creature production rules
over the `AzerothSpec.DerivedCore` registers — spawn
create initialization from the class-level row, the
aura refresh over spawn bases, and the 30% weapon
scaling rule, plus the pet arms that share those sites.
Pins: P-DRV-19..21 and the creature half of P-DRV-16.
Per-kind differences from `PlayerStats` are the reason
for the split: armor takes the full agility field at
1x, 2x for hunter pets (EXC-DRV-7 CLOSED by JEF-453),
attack power is the CLS row value rather than a stat
formula, maxima grow from spawn bases with create
deltas, and weapon damage scales by the 30% factor
instead of `AP/14 * speed`.

Pins: `agent-docs/spec-mapping.md` (reqs P-DRV-1..27).
VMaNGOS C++ is Tier 1 truth; definitions model the RUST
behavior branch-for-branch, and divergences stay named
exceptions (EXC-DRV-1..32) at the exact definitions they
touch.

Rust sources: `vmangos-rs/crates/mangos-entities/src/
creature.rs` (create init, refresh, rates),
`vmangos-rs/crates/mangos-map/src/ai.rs` (30% rule,
block value).
C++ oracle: `vmangos/src/game/Objects/Creature.cpp`,
`vmangos/src/game/StatSystem.cpp`,
`vmangos/src/game/Objects/Creature.h`
(exact lines per definition).

Idealizations: the `DerivedCore` header applies.
Class-level rows, template multipliers, and rates are
explicit extraction inputs. U-DRV-2 (pet create oracle
in `Pet.cpp` unread) and U-DRV-3 (power-type oracle
`SetInitCreaturePowerType` unread): the Rust pet and
power-type rules are pinned alone where noted.
U-DRV-6: mana regen is out of DRV scope and has no
definition here.
-/

namespace AzerothSpec.CreatureStats

open AzerothSpec.DerivedCore AzerothSpec.PlayerStats

/-- `POWER_RAGE` index for the power-type rule (Rust
`creature.rs:800-812` via `create_power`). -/
def powerRage : Nat := 1

/-- `POWER_ENERGY` index (Rust `creature.rs:789-799`). -/
def powerEnergy : Nat := 3

/-- Rank-to-rate index: 0 normal, 2 rare-elite,
3 world boss, 4 rare, everything else elite slot 1
(Rust `by_rank`, `creature.rs:93-103`). -/
def rankIndex (rank : Nat) : Nat :=
  match rank with
  | 0 => 0
  | 2 => 2
  | 3 => 3
  | 4 => 4
  | _ => 1

/-- One rank rate out of the five explicit rate inputs
(normal, elite, rare-elite, world boss, rare). -/
def rateByRank (r0 r1 r2 r3 r4 : Rat) (rank : Nat) : Rat :=
  match rankIndex rank with
  | 0 => r0
  | 2 => r2
  | 3 => r3
  | 4 => r4
  | _ => r1

/-- `SetHealthPercent` shape: truncating
`max * percent / 100` (Rust `set_percent`,
`creature.rs:1129-1134`). -/
def setPercent (max : Nat) (percent : Rat) : Nat :=
  truncRatToNat ((max : Rat) * percent / 100)

/-- Power type at spawn: mana rows keep mana (0),
rogues (class 4) get energy, everything else rage
(Rust `init_stats_for_level`, `creature.rs:779-812`).
U-DRV-3: the C++ `SetInitCreaturePowerType` body was
not read; this Rust rule is pinned alone. P-DRV-19. -/
def spawnPowerType (clsMana : Nat) (classId : Nat) : Nat :=
  if clsMana > 0 then 0
  else if classId = 4 then powerEnergy
  else powerRage

/-- Spawn max health: rounded
`hpRate * clsHealth * healthMultiplier`, at least `1`
(Rust `creature.rs:815-823`; C++ `InitStatsForLevel`,
`Creature.cpp:1669-1735` — EXACT non-pet path).
P-DRV-19. -/
def spawnMaxHealth (hpRate clsHealth healthMultiplier :
    Rat) : Nat :=
  max (roundRatToNat (hpRate * clsHealth * healthMultiplier)) 1

/-- Create (base) health: rounded `hpRate * clsBase`,
at least `1`, WITHOUT the template multiplier (Rust
`creature.rs:825-827`). P-DRV-19. -/
def createHealth (hpRate clsBaseHealth : Rat) : Nat :=
  max (roundRatToNat (hpRate * clsBaseHealth)) 1

/-- Spawn max mana: rounded `clsMana * manaMultiplier`,
no floor (Rust `creature.rs:833-838`). P-DRV-19. -/
def spawnMaxMana (clsMana manaMultiplier : Rat) : Nat :=
  roundRatToNat (clsMana * manaMultiplier)

/-- Current health/mana at spawn: full at percent `100`
(the `f32` equality test), else the truncating percent
(Rust `creature.rs:827-832,838-844`). P-DRV-19. -/
def spawnCurrent (max : Nat) (percent : Rat) : Nat :=
  if percent = 100 then max else setPercent max percent

/-- Melee average damage: `cls * templateMult * rate`
(Rust `creature.rs:847-850`). P-DRV-19. -/
def damageAverage (clsDamage damageMultiplier
    damageRate : Rat) : Rat :=
  clsDamage * damageMultiplier * damageRate

/-- Base weapon range around an average:
`(avg - avg*var, avg + avg*var)` (Rust
`creature.rs:850-862` main/ranged arms). P-DRV-19. -/
def weaponRange (avg variance : Rat) : Rat × Rat :=
  let v : Rat := avg * variance
  (avg - v, avg + v)

/-- Offhand base range: `((avg - var)/2, midpoint)` with
`midpoint = (avg + var)/2` (Rust `creature.rs:856-859`,
`f32::midpoint`). P-DRV-19. -/
def offhandRange (avg variance : Rat) : Rat × Rat :=
  let v : Rat := avg * variance
  ((avg - v) / 2, (avg + v) / 2)

/-- Create armor: `clsArmor * armorMultiplier`, kept as
the exact product until the naked projection truncates
it (Rust `creature.rs:877-880`). P-DRV-19. -/
def createArmor (clsArmor armorMultiplier : Rat) : Rat :=
  clsArmor * armorMultiplier

/-- Naked spawn projection: create values truncate to
the `i32` fields (Rust `apply_entry_tail`,
`creature.rs:915-959` stat/resistance halves; C++
resists `Creature.cpp:542-548`). P-DRV-19. -/
def nakedField (create : Rat) : Int :=
  truncRatToInt create

/-- Creature resistance field at spawn: holy (school
1) forced to `0`, every other school truncates the
template value (Rust `apply_entry_tail`,
`creature.rs:915-959`; C++ `StatSystem.cpp:744-751`,
create keeps the template's `Creature.cpp:543`).
EXC-DRV-25 CLOSED by JEF-490: the U-DRV-4 witness
(entry 35013 holy_res -100) now forces field 0, and
the model matches C++ on every school. -/
def creatureResistanceField (school : Nat)
    (templateRes : Rat) : Int :=
  if school = 1 then 0 else nakedField templateRes

/-- C++ contrast for EXC-DRV-25: holy (school 1) forced
to `0`, other schools as in Rust. KEPT after closure:
the closed theorems prove the model equals it on
every school and input. -/
def excDrv25CppResistanceField (school : Nat)
    (templateRes : Rat) : Int :=
  if school = 1 then 0 else nakedField templateRes

/-- Pet re-init resistance field: holy (school 1)
forced to `0`, every other school truncates the
template value (Rust `init_pet_stats_for_level`,
`creature.rs:478-495`; C++
`Pet::UpdateResistances`, `StatSystem.cpp:995-1001`,
routes to `Creature::UpdateResistances`,
`:744-751`; create keeps the template's).
EXC-DRV-25 pet path CLOSED by JEF-453: the model
matches C++ on every school. -/
def petResistanceField (school : Nat)
    (templateRes : Rat) : Int :=
  if school = 1 then 0 else nakedField templateRes

/-- Spawn AP field for non-pets: the CLS attack-power
value verbatim (Rust spawn write
`creature.rs:888-894`; C++
`Creature::UpdateAttackPowerAndDamage`,
`StatSystem.cpp:830-831` — EXACT on the base: C++
also takes the base from the CLS row). EXC-DRV-8
CLOSED by JEF-453: pets no longer share this
passthrough — pet melee AP is `petAttackPowerField`
below (the U-DRV-2 refinement resolves at the same
arm: Rust computes the C++ post-update value directly
at init and refresh). -/
def clsAttackPowerField (clsAttackPower : Int) : Int :=
  clsAttackPower

/-- Pet melee AP field from current strength (Rust
`update_pet_attack_power`, `creature.rs:619-634`, run
from the pet gate in `refresh_derived_stats`
(`:931-932`), which `init_pet_stats_for_level` also
calls; C++ `Pet::UpdateAttackPowerAndDamage`,
`StatSystem.cpp:1014-1042`, formula `:1021`): entry 416
takes `str - 10`, every other entry takes
`2 * str - 20`. The strength input is the refreshed
stat-word value, integer-valued (`GetStat` `float(u32)`);
the model takes it as `Int`, on which the field
write's truncation is exact. EXC-DRV-8 CLOSED by
JEF-453. P-DRV-20. -/
def petAttackPowerField (entry : Nat) (str : Int) : Int :=
  if entry = 416 then str - 10 else 2 * str - 20

/-- Refreshed creature stat field: composition with
item base `0`, truncated (Rust `refresh_derived_stats`,
`creature.rs:885-893`; C++ `UpdateStats`,
`StatSystem.cpp:684-718` — EXACT). P-DRV-20. -/
def creatureStatField (create : Rat) (g : StatModGroup) :
    Int :=
  truncRatToInt (totalStatValue create 0 g)

/-- P-DRV-20 creature max health on refresh:
`(spawnMax + totalValue + (stamField - createStam)*10)
* totalPct`, floored at `1` (Rust `creature.rs:894-901`;
C++ `Creature::UpdateMaxHealth`,
`StatSystem.cpp:766-779` — EXACT; the C++ pet create
term is inside the Rust spawn base). Stamina inputs are
the refreshed field value and the create value. -/
def creatureMaxHealth (spawnMax totalValue totalPct
    staminaField createStamina : Rat) : Nat :=
  let value : Rat :=
    (spawnMax + totalValue
      + (staminaField - createStamina) * 10) * totalPct
  if value < 1 then 1 else truncRatToNat value

/-- P-DRV-20 creature max mana on refresh: the
intellect mirror at `15` per point, clamped at `0`
instead of floored at `1` (Rust `creature.rs:902-909`;
C++ `Creature::UpdateMaxPower`,
`StatSystem.cpp:781-797` — EXACT). -/
def creatureMaxMana (spawnMax totalValue totalPct
    intellectField createIntellect : Rat) : Nat :=
  let value : Rat :=
    (spawnMax + totalValue
      + (intellectField - createIntellect) * 15) * totalPct
  if value < 0 then 0 else truncRatToNat value

/-- Creature/pet armor field: create armor plus
the full agility field at the pet-gate multiplier —
1x, 2x for hunter pets (Rust
`refresh_derived_stats` plus the spawn/pet-init
projections, which carry the create-agility term,
`creature.rs`; C++ `Creature::UpdateArmor`,
`StatSystem.cpp:755-764`, and `Pet::UpdateArmor`,
`:1003-1011` — EXACT). The agility input is the
stat-word value, integer-valued (`GetStat`
`float(u32)`); the model takes it as `Rat`, on which
the field write's truncation is exact. EXC-DRV-7
CLOSED by JEF-453. P-DRV-20. -/
def creatureArmorField (createArmorValue agility : Rat)
    (isHunterPet : Bool) : Int :=
  truncRatToInt
    (createArmorValue + agility * if isHunterPet then 2 else 1)

/-- Creature AP base after a stat refresh: the spawn
CLS value, untouched (Rust `refresh_derived_stats`
writes no AP base field). EXC-DRV-9 CLOSED by JEF-453:
the stat-delta AP bonus (current minus create
`GetAttackPowerFromStrengthAndAgility`) now lands in
the mods halves (`update_creature_attack_power_mods`,
`creature.rs:665-705`, on the `None` side of the pet
gate at `:1003-1007`; C++ `StatSystem.cpp:837-853`) —
`creatureApStatDelta` + `creatureApDeltaHalves` below.
EXC-DRV-13 creature half (named here): the C++ live
avoidance/crit aura sums (`Unit.cpp:2701-2775`)
likewise have no refresh output in Rust (getter
formulas stay EXC-CBT-10/11). -/
def creatureApAfterRefresh (spawnAp : Int) : Int :=
  spawnAp

/-- P-DRV-20 creature melee AP stat-delta: the class
table (`attackPowerFromStats`, melee arm) at the
current STR/AGI words minus the value at the create
words (Rust `update_creature_attack_power_mods`,
`creature.rs:679-682`; C++
`Creature::UpdateAttackPowerAndDamage`,
`StatSystem.cpp:839-844`). The class input is the
spawn class byte (template `unit_class` via
`init_entry`, the port of `Creature.cpp:317`); both
table calls take the live level, so the level term
cancels. Stat words are integer-valued (`GetStat`
`float(u32)`) but the Rust delta runs in `f32`, so the
model takes `Rat`, on which the table arms are exact.
Both table calls take caster form (0) and zero mult
(DRV-19): creatures do not shapeshift. -/
def creatureApStatDelta (classId level curStr curAgi
    createStr createAgi : Rat) : Rat :=
  attackPowerFromStats classId level curStr curAgi
      false 0 0
    - attackPowerFromStats classId level createStr
      createAgi false 0 0

/-- P-DRV-20 stat-delta half split: positive deltas
land pos, everything else (zero included) lands neg
(Rust `creature.rs:683-687`; C++
`StatSystem.cpp:845-848`). The refresh reconciles
these halves into the aura-owned `attack_power_mods`
register (`+= new - old`, `:691-704`) and rewrites
both field words, so repeat refreshes are no-ops and
a return to create stats unwinds the applied delta. -/
def creatureApDeltaHalves (delta : Rat) : Rat × Rat :=
  if delta > 0 then (delta, 0) else (0, delta)

/-- Current AP for the 30% rule: the field-read
total (Rust `total_attack_power(0)` at the creature arm,
`ai.rs`; C++ `GetTotalAttackPowerValue`,
`Unit.cpp:8137-8162` via `StatSystem.cpp:917-921`) —
spawn base plus both bucket halves, floored at `0`
before scaling by `1 + mult`. EXC-DRV-21 CLOSED by
the JEF-453 DRV-21 fix (was: Rust fed the plain bucket
sum, multiplier omitted). The JEF-443 pin text swaps
the EXC-DRV-20/21 numbers in a correction note; both
divergences are named at `creatureApFactor` so neither
reading is smoothed. -/
def creatureApNow (baseAp modPos modNeg mult : Rat) :
    Rat :=
  let s : Rat := baseAp + modPos + modNeg
  if s < 0 then 0 else s * (1 + mult)

/-- C++ contrast for EXC-DRV-21: the multiplier-scaled
total (floored at `0` before scaling, as in
`PlayerStats.totalAttackPower`). Kept as the C++
statement; proved equal to the applied `creatureApNow`
at `creatureApNow_eq_contrast`. -/
def excDrv21CppApNow (baseAp modPos modNeg mult : Rat) :
    Rat :=
  let s : Rat := baseAp + modPos + modNeg
  if s < 0 then 0 else s * (1 + mult)

/-- P-DRV-21 creature 30% factor: `0.7 + 0.3*now/base`,
and `1` when the base is non-positive (Rust `factor`,
`ai.rs:4281-4285`; C++ `UpdateDamagePhysical`,
`StatSystem.cpp:872-947` — MATCH shape under `if dbAP`).
EXC-DRV-20 CLOSED by JEF-453 (the BASE range takes
this factor times `disarmMult`; offhand/ranged take
this factor alone; the C++ modifier groups beyond the
factor stay unmodeled). EXC-DRV-29 CLOSED by JEF-453
(pet happiness multiplies the written ranges after
this factor, at `petHappinessMult`). EXC-DRV-21 CLOSED
by JEF-453 (the `apNow` input is the multiplier-scaled
floored total, at `creatureApNow`). Decimals exact:
`0.7 = 7/10`, `0.3 = 3/10`. -/
def creatureApFactor (baseAp apNow : Rat) : Rat :=
  if baseAp > 0 then 7 / 10 + 3 / 10 * (apNow / baseAp)
  else 1

/-- One weapon range under a factor (Rust field writes,
`ai.rs`): the BASE range takes the 30% factor times
`disarmMult`, offhand/ranged take the 30% factor alone.
P-DRV-21. -/
def scaledRange (range : Rat × Rat) (factor : Rat) :
    Rat × Rat :=
  (range.1 * factor, range.2 * factor)

/-- P-DRV-21 pet melee happiness multiplier (Rust
`refresh_weapon_damage_fields` creature arm, `ai.rs`;
C++ `Pet::UpdateDamagePhysical`,
`StatSystem.cpp:1078-1096`): HUNTER pets scale x5/4
when happiness reaches twice `HAPPINESS_LEVEL_SIZE`
(666000), x3/4 below one level (333000), else x1;
non-hunter pets always take x1. Thresholds per
`Pet::GetHappinessState` (`Pet.cpp:846-853`) with
`HAPPINESS_LEVEL_SIZE` 333000 (`Pet.h:130`).
EXC-DRV-29 CLOSED by JEF-453. -/
def petHappinessMult (isHunterPet : Bool) (happiness : Nat) :
    Rat :=
  if !isHunterPet then 1
  else if happiness ≥ 666000 then 5 / 4
  else if happiness < 333000 then 3 / 4
  else 1

/-- P-DRV-21 creature disarm multiplier (Rust
`refresh_weapon_damage_fields` creature arm, `ai.rs`;
C++ `Creature::UpdateDamagePhysical`,
`StatSystem.cpp:904-909`): a weaponed creature
(`HasWeapon`, BASE virtual-item class is
`ITEM_CLASS_WEAPON`, `Creature.cpp:4081`) that cannot
use its BASE weapon (the disarm flag,
`CanUseEquippedWeapon`, `Unit.h:976-990`) scales the
BASE range by x2/5; every other case takes x1.
Offhand/ranged never take the cut — the BASE-only
bite (`Unit.h:986-989`). Decimal exact: `0.4 = 2/5`.
EXC-DRV-20 CLOSED by JEF-453. -/
def disarmMult (hasWeapon disarmed : Bool) : Rat :=
  if hasWeapon && disarmed then 2 / 5 else 1

/-- Fallback ranges for a unit with no creature record
(Rust `ai.rs:4276-4279`): main/ranged `(1, 2)`, offhand
`(1/2, 1)`. -/
def fallbackRanges : (Rat × Rat) × (Rat × Rat) × (Rat × Rat) :=
  ((1, 2), (1 / 2, 1), (1, 2))

/-- P-DRV-16 creature shield block value:
`level/2 + trunc(strength/20)` with INTEGER level
halving (Rust `unit_block_value` creature arm,
`ai.rs:2694-2697`; C++ `Creature.h:229-232` — EXACT).
The strength input is the extracted stat value; the
Rust read path for it is CBT-owned. -/
def creatureBlockValue (level : Nat) (strength : Rat) :
    Nat :=
  level / 2 + truncRatToNat (strength / 20)

end AzerothSpec.CreatureStats

