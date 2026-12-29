import AzerothSpec.DerivedCore
import AzerothSpec.Combat

/-
Armor and resistance mitigation — Lean 4 model
(JEF-333, slice 2).

Family (JEF-443 verdict): the capped consumer stage
over the produced armor/resistance fields — the armor
reduction formula and its melee/spell/proc sites, the
resistance read and partial-resist gate wired to the
CBT-8/CBT-9 formulas BY REFERENCE, the expectation
operator over the CBT-9 table (new Lean math: average
mitigation has NO C++ function; Tier-1 truth is the
table + roll + chance), and the level-cap inventory.
Pins: P-DRV-22..27.

Pins: `agent-docs/spec-mapping.md` (reqs P-DRV-1..27;
CBT-8/9/10 stay pinned in the combat seam and are
reused here, never re-pinned). VMaNGOS C++ is Tier 1
truth; definitions model the RUST behavior
branch-for-branch, and divergences stay named
exceptions (EXC-DRV-1..32) at the exact definitions
they touch.

Rust sources: `vmangos-rs/crates/mangos-spells/src/
entry.rs` (armor formula), `vmangos-rs/crates/
mangos-map/src/ai.rs` (melee site),
`vmangos-rs/crates/mangos-map/src/spells/damage.rs`
(spell site, gate, resistance read/chance call),
`vmangos-rs/crates/mangos-map/src/spells.rs`
(table+roll via `AzerothSpec.Combat`),
`vmangos-rs/crates/mangos-map/src/procs.rs`
(reconstitution).
C++ oracle: `vmangos/src/game/Objects/SpellCaster.cpp`,
`vmangos/src/game/Objects/Unit.cpp`,
`vmangos/src/game/Spells/SpellAuras.cpp` (periodic
armor-free check), `vmangos/src/game/Spells/
UnitAuraProcHandler.cpp` (exact lines per definition).

Idealizations: the `DerivedCore` header applies.
Damage values are exact `Rat` BEFORE `ditheru`; the
stochastic rounding and the range roll stay DRT-side
(combat-seam precedent: outcomes are fractions, rolls
are inputs). Skill values beyond the modeled divisors
are extraction inputs (U-DRV-5, CBT-owned); melee-spell
crit-bonus amounts stay with the damage-bonus seam
(U-DRV-7).
-/

namespace AzerothSpec.Mitigation

open AzerothSpec.DerivedCore

/-- NORMAL (physical) school id 0 (Rust `school::NORMAL`
at `damage.rs:1191`, `procs.rs:2129`). -/
def schoolNormal : Nat := 0

/-- Execute proc-spell id selecting the reconstitution
arm (Rust `procs.rs:2416`). P-DRV-25. -/
def executeSpellId : Nat := 20647

/-- Execute triggered-spell id on the low-health arm
(Rust `procs.rs:2419`). P-DRV-25. -/
def executeTriggeredId : Nat := 26654

/-- Armor reduction fraction before the cap:
`tmp = 0.1*A/(8.5*L + 40)`, then `tmp/(1 + tmp)`, with
negative armor floored to `0` first (Rust
`armor_reduced_damage`, `entry.rs:734-746`; C++
`CalcArmorReducedDamage`, `SpellCaster.cpp:850-874`).
Decimals exact: `0.1 = 1/10`, `8.5 = 17/2`. P-DRV-22. -/
def armorFractionRaw (victimArmor : Int)
    (attackerLevel : Nat) : Rat :=
  let armor : Rat := max (victimArmor : Rat) 0
  let tmp : Rat :=
    (1 / 10 : Rat) * armor
      / ((17 / 2 : Rat) * (attackerLevel : Rat) + 40)
  tmp / (1 + tmp)

/-- Capped armor fraction in `[0, 3/4]` (both sides
clamp; Rust `entry.rs:743`, C++
`SpellCaster.cpp:866-869`). P-DRV-22/P-DRV-27. -/
def armorFraction (victimArmor : Int)
    (attackerLevel : Nat) : Rat :=
  clampRat 0 (3 / 4) (armorFractionRaw victimArmor attackerLevel)

/-- P-DRV-22 armor-reduced damage:
`damage - damage*frac` at the EFFECTIVE armor
(`victimArmor + penetration`), floored at `1` by the
`> 1` test (Rust `entry.rs:744-745`; C++
`SpellCaster.cpp:871-873` — MATCH formula).
EXC-DRV-1 CLOSED by the JEF-450 fix (was: C++ adds the
attacker's `MOD_TARGET_RESISTANCE` NORMAL-mask
penetration sum to armor (`SpellCaster.cpp:855-858`)
while the Rust entry point took raw armor with no
penetration input; now the `penetration` extraction
input reaches the formula, added before the floor, and
the value equals the kept
`excDrv1CppArmorReducedDamage` contrast).
EXC-DRV-2 (named here): C++ takes `uint32` damage and
truncates the reduced result back to `uint32` before
the min-1 test, where Rust carries `f32` through to
the caller's dither; this definition is the Rust float
pipeline, and `excDrv2CppArmorReducedU32` pins the
truncating contrast. -/
def armorReducedDamage (damage : Rat)
    (victimArmor penetration : Int) (attackerLevel : Nat) :
    Rat :=
  let reduced : Rat :=
    damage
      - damage * armorFraction (victimArmor + penetration)
          attackerLevel
  if reduced > 1 then reduced else 1

/-- C++ contrast for EXC-DRV-1 (CLOSED): the sum-then-
formula shape — armor plus the penetration sum
(typically negative) through the formula at pen `0`,
floored at `0` inside `armorFractionRaw` as C++ floors
after the add (`SpellCaster.cpp:855-861`). Kept as the
closure reference; `excDrv1_closure` proves the
penetration input equals this shape. -/
def excDrv1CppArmorReducedDamage (damage : Rat)
    (victimArmor penetration : Int) (attackerLevel : Nat) :
    Rat :=
  armorReducedDamage damage (victimArmor + penetration) 0
    attackerLevel

/-- C++ contrast for EXC-DRV-2: the reduced value
truncated to `u32` before the min-1 test
(`SpellCaster.cpp:871-873`; the melee caller dithers
the already-truncated value, `Unit.cpp:1344`). NOT
applied anywhere. -/
def excDrv2CppArmorReducedU32 (damage : Rat)
    (victimArmor : Int) (attackerLevel : Nat) : Nat :=
  let reduced : Nat :=
    truncRatToNat
      (damage - damage * armorFraction victimArmor attackerLevel)
  if reduced > 1 then reduced else 1

/-- C++ contrast gate for EXC-DRV-23: armor applies iff
the school mask is NORMAL. Wired into
`meleeArmorStep` (closure pin). -/
def excDrv23CppMeleeArmors (schoolIsNormal : Bool) : Bool :=
  schoolIsNormal

/-- P-DRV-23 melee armor step: the rolled field damage
armors at the ATTACKER level when the row school is
NORMAL, else passes through (Rust
`melee_row_damages`, `ai.rs:3008-3076`, gate `:3063`;
C++ `Unit.cpp:1336-1347` — MATCH order, gate `:1341`
per-row inside the count loop). EXC-DRV-23 CLOSED by
the DRV-23 fix (was: Rust armored every melee roll
including elemental-school mob melee; now the
`schoolIsNormal` extraction input reaches this gate
through the kept `excDrv23CppMeleeArmors` contrast).
The `penetration` extraction input (attacker's live
123 sum) reaches the formula (EXC-DRV-1 CLOSED).
Distinct from EXC-CBT-12 blockability. EXC-DRV-2 rides
at `armorReducedDamage`. -/
def meleeArmorStep (rolled : Rat) (schoolIsNormal : Bool)
    (victimArmor penetration : Int) (attackerLevel : Nat) :
    Rat :=
  if excDrv23CppMeleeArmors schoolIsNormal then
    armorReducedDamage rolled victimArmor penetration
      attackerLevel
  else rolled

/-- P-DRV-24 spell armor gate: positive damage, NORMAL
school, direct (non-periodic) only, and no
`SPELL_CUSTOM_IGNORE_ARMOR` opt-out (Rust
`damage.rs:1196-1216`; C++ `CalculateSpellDamage`,
`SpellCaster.cpp:951-1010`, NORMAL bit plus the
0x020 conjunct at `:1005`; the periodic
path `SpellAuras.cpp:5675-5765` is verified armor-free
— MATCH). EXC-DRV-22 CLOSED by the DRV-22 fix (was:
the ignore-armor opt-out absent in Rust; now the
`ignoreArmor` extraction input reaches this gate). -/
def spellArmorApplies (damage : Rat)
    (schoolIsNormal isDot ignoreArmor : Bool) : Bool :=
  damage > 0 && schoolIsNormal && !isDot && !ignoreArmor

/-- P-DRV-24 spell armor step at the CASTER level when
the gate passes, else the damage unchanged (Rust
`damage.rs:1196-1216`). The `penetration` extraction
input (caster's live 123 sum) reaches the formula
(EXC-DRV-1 CLOSED). -/
def spellArmorStep (damage : Rat)
    (schoolIsNormal isDot ignoreArmor : Bool)
    (victimArmor penetration : Int) (casterLevel : Nat) :
    Rat :=
  if spellArmorApplies damage schoolIsNormal isDot
      ignoreArmor then
    armorReducedDamage damage victimArmor penetration
      casterLevel
  else damage

/-- Reconstitution divisor: armor-reduced `100` at the
OWNER level against the original victim (Rust
`armor_reduced_100`, `procs.rs:2164-2178`; C++
`UnitAuraProcHandler.cpp:619,628,635`). P-DRV-25; the
`penetration` extraction input (owner's live 123 sum)
reaches the formula (EXC-DRV-1 CLOSED). EXC-DRV-2
rides at `armorReducedDamage`. -/
def armorReduced100 (victimArmor penetration : Int)
    (ownerLevel : Nat) : Rat :=
  armorReducedDamage 100 victimArmor penetration ownerLevel

/-- P-DRV-25 reconstituted amount before the caller's
dither: `amount * 100 / reduced` (Rust Sweeping Strikes
`procs.rs:2415-2424`, Blade Flurry `:2658-2666`; C++
`UnitAuraProcHandler.cpp:948` — EXACT shape). On
reachable inputs `reduced ≥ 1` by the armor min-1 rule,
so the divisor never vanishes; off that range the
`Rat` division convention applies. -/
def reconstitutedAmount (amount reduced : Rat) : Rat :=
  amount * 100 / reduced

/-- Execute arm selection: the Execute proc spell with
the victim at or below 20% health and the second target
above it takes the triggered spell instead of the
reconstituted amount (Rust `procs.rs:2416-2424`).
Percents are extraction inputs. P-DRV-25. -/
def executeTakesTriggered (procSpellId : Nat)
    (victimHealthPct secondHealthPct : Rat) : Bool :=
  procSpellId = executeSpellId
    && victimHealthPct ≤ 20 && secondHealthPct > 20

/-- Rust resistance read, by reference to CBT-10:
stored field plus the aura-22 school sum, with the
patch-1.9 floor (Rust `unit_resistance`,
`damage.rs` =
`AzerothSpec.Combat.unitResistance`, which inherits the
clamp from `clamp_resistance_read`). Holy reads `0` for
every victim kind before the sum ever runs (the C++
`:120`/`:748` force, ported as the Rust early return).
EXC-DRV-3 is CLOSED (was SEVERE, named here): C++ clamps
the stored field so auras cannot push it below `0` unless
the create value was already vulnerable (patch-1.9 floor,
`Unit.cpp:8025-8032`) and then zeroes a penetration-only
negative chance (`SpellCaster.cpp:613-616`, inside CBT-8);
JEF-448 ported the `!vulnerability` guard to the Rust
read, so curse-style negative aura sums now zero here
instead of reaching the vulnerability arm of
`rustResistChance` and AMPLIFYING damage. A negative
field (innate vulnerability) still passes through, as in
C++ — except at holy, where the gate fires first. See
`excDrv3CppClampedResistance` for the C++
group-composition contrast. -/
def rustResistanceRead (school : Nat) (fieldValue aura22Sum : Int) : Int :=
  AzerothSpec.Combat.unitResistance school fieldValue aura22Sum

/-- C++ contrast for EXC-DRV-3: the composed resistance
field with the 1.9 floor — a negative composed value
zeroes unless the create value was itself negative
(`GetTotalResistanceValue`, `Unit.cpp:8006-8032`; the
group composition is `DerivedCore`'s 4-register shape
over the create resistance). NOT applied anywhere. -/
def excDrv3CppClampedResistance (create : Rat)
    (g : StatModGroup) : Rat :=
  let value : Rat :=
    if g.totalPct ≤ 0 then 0
    else ((create + g.baseValue) * g.basePct
      + g.totalValue) * g.totalPct
  if value < 0 && create ≥ 0 then 0 else value

/-- DRV-12 guarded percent product over one aura slot's
amounts: each amount runs through
`applyPercentModFloatVar` on apply (Rust
`total_aura_pct_guarded`, `damage.rs`; C++
`HandleStatModifier` PCT arms, `Unit.cpp:7908-7911` —
EXACT, including the `-100 -> -99.99` guard). -/
def resistPctProduct (amounts : List Int) : Rat :=
  amounts.foldl
    (fun acc (a : Int) =>
      applyPercentModFloatVar acc (a : Rat) true)
    1

/-- DRV-12 exclusive-max `TOTAL_VALUE` over one school's
143 amounts: largest bonus plus largest malus, the rest
dropped (Rust `exclusive_resist_modifier`, `damage.rs`;
C++ `bonusMax`/`malusMax` scan,
`SpellAuras.cpp:4388-4399` — EXACT; the read-time max is
the fixed point of the oracle's apply/remove swap,
`:4402-4411`). -/
def exclusiveResistMax (amounts : List Int) : Int :=
  let bonus := amounts.foldl (fun acc a => max acc a) 0
  let malus := amounts.foldl (fun acc a => min acc a) 0
  bonus + malus

/-- DRV-12 composed resist read: the full
`GetTotalResistanceValue` composition over the stored
field plus the four aura slots (Rust `unit_resistance`,
`damage.rs`; C++ `Unit.cpp:8006-8033` — EXC-DRV-12
CLOSED). Holy reads `0` before composition ever runs
(the C++ `:120`/`:748` force precedes
`GetTotalResistanceValue`, ported as the Rust early
return). `((field + base83) * basePct + total22 +
excl143) * totalPct`, truncated, with the `TOTAL_PCT ≤
0 → 0` floor (`:8010-8011`) before the patch-1.9 clamp
(JEF-448: raw `< 0` zeroes unless the field — standing
in for create — is itself negative). At identity slots
this agrees with `rustResistanceRead`; the C++ group
contrast is `excDrv3CppClampedResistance`. The 182
intellect term reaches armor through the FIELD
(`PlayerStats.playerArmorField`), never this read. The
per-effect amounts are extraction inputs (holder scan +
school-bit gate); `Rat` is exact where Rust folds in
`f32` (same float-idealization class as the armor
term). -/
def composedResistRead (school : Nat) (field base83 : Int)
    (basePct142 totalPct101 : List Int) (total22 : Int)
    (excl143 : List Int) : Int :=
  if school = 1 then 0
  else if resistPctProduct totalPct101 ≤ 0 then 0
  else
    let raw :=
      truncRatToInt
        ((((field + base83 : Int) : Rat)
          * resistPctProduct basePct142
            + ((total22 + exclusiveResistMax excl143 : Int) : Rat))
          * resistPctProduct totalPct101)
    if raw < 0 && field ≥ 0 then 0 else raw

/-- Rust caster skill-max divisor input: raw caster
level times 5 (Rust `damage.rs:2239`,
`(unit_level(caster) * 5).max(100)` with the max inside
CBT-8). EXC-DRV-4 (CLOSED by JEF-449): C++ computes
`this->GetSkillMaxForLevel(victim)` on the CASTER
(`SpellCaster.cpp:622`; `GetSkillMaxForLevel(t) =
GetLevelForTarget(t) * 5`, `SpellCaster.h:320`) — the
caster's effective (boss-aware) level for the victim —
where Rust used the victim's raw level. Adjudicated at
bodies: the C++ `:621` comment and the old CBT-8 prose
said victim-based, but the code passes the victim as the
target argument to the caster's own `GetLevelForTarget`,
so the level is the caster's; code is Tier-1 truth. Named
remainder adjacent to EXC-CBT-2: a world-boss caster's
effective level (`GetLevelForTarget` boss arm,
`SpellCaster.cpp:78`) has no Rust counterpart — Rust
feeds the raw caster level. -/
def rustCasterSkillMax (casterLevel : Nat) : Nat :=
  casterLevel * 5

/-- P-DRV-26 Rust resist chance, BY REFERENCE to CBT-8:
`Combat.spellResistChance` fed with the Rust extraction
choices — clamped read (EXC-DRV-3 closed by JEF-448),
penetration `0` (EXC-CBT-6 closed on the CBT-8 side; the
derived extraction still fixes `0` — no pen input on
derived vectors, residual), raw caster skill-max
(EXC-DRV-4 closed by JEF-449; boss-caster remainder by
reference), raw innate level difference (EXC-CBT-2 by
reference). The school rides through to the read, so a
holy chance wires base `0` (the `:120`/`:748` force).
The victim level stays an
extraction input (it drives the DRT spawn and the
`level_diff` consistency check) but provably does not
reach the divisor (`excDrv4_victim_irrelevant`). The
formula itself stays pinned in the combat seam (Rust
`spell_resist_chance`, `damage.rs`; C++
`GetSpellResistChance`, `SpellCaster.cpp:603-646`).
DRV adds only the expectation operator and caps below. -/
def rustResistChance (school : Nat) (fieldValue aura22Sum : Int)
    (_victimLevel casterLevel : Nat)
    (innateResists victimIsPlayer : Bool)
    (innateLevelDiff : Int) : Rat :=
  AzerothSpec.Combat.spellResistChance
    (rustResistanceRead school fieldValue aura22Sum) 0
    (rustCasterSkillMax casterLevel) casterLevel
    innateResists victimIsPlayer innateLevelDiff

/-- P-DRV-26 partial-resist gate: positive integer
damage, non-NORMAL school, and (resistible — not binary
and not ignore-resistances — OR a negative chance,
which amplifies through the unresistible arms too)
(Rust `damage.rs:1220-1241`; C++ gate in
`CalculateDamageAbsorbAndResist`, `Unit.cpp:1831-1870`
— EXACT). The signed dithered subtraction after the
roll stays caller-side; `resistedProduct` is its exact
pre-dither value. -/
def partialResistApplies (damagePositive schoolIsNormal
    isBinary ignoreResistances : Bool)
    (resistChance : Rat) : Bool :=
  let canResist : Bool := !isBinary && !ignoreResistances
  damagePositive && !schoolIsNormal
    && (canResist || resistChance < 0)

/-- Exact resisted product `damage * multiplier` before
the caller's signed dither (Rust `damage.rs:1233-1241`).
The multiplier is `Combat.partialResistOutcome` (CBT-9)
by reference. P-DRV-26. -/
def resistedProduct (damage multiplier : Rat) : Rat :=
  damage * multiplier

/-- Sum of CBT-9 outcomes over the full `irand(0, 99)`
roll range for one chance (the numerator of the
expectation; `Combat.partialResistOutcome` by
reference). -/
def resistOutcomeRollSum (resistanceChance : Rat)
    (isDot : Bool) (spellId : Nat) : Rat :=
  (List.range 100).foldl
    (fun acc roll =>
      acc + AzerothSpec.Combat.partialResistOutcome
        resistanceChance isDot spellId roll)
    0

/-- P-DRV-26 expectation operator (NEW LEAN MATH):
average resisted fraction over the uniform roll,
`E = (sum of outcomes over rolls 0..99) / 100`. There
is no C++ or Rust counterpart to pin: Tier-1 truth is
the CBT-9 table, interpolation, and roll
(`spells.rs:547-621` / `Unit.cpp:1798-1828,2536-2605`,
modeled in `AzerothSpec.Combat`), and this operator
averages that modeled outcome — including the table's
non-100 row sums and the DoT one-tenth rule with its
four named exceptions, inherited unchanged through
`partialResistOutcome`. A negative chance yields a
negative expectation (average amplification); the
`100` bucket folds into `75` exactly as in the outcome.
Bounds and cap characterizations are JEF-445's. -/
def expectedResistFraction (resistanceChance : Rat)
    (isDot : Bool) (spellId : Nat) : Rat :=
  resistOutcomeRollSum resistanceChance isDot spellId / 100

/-- Average damage throughput factor `1 - E` (values
above `1` are average amplification under vulnerability). -/
def expectedDamageFactor (resistanceChance : Rat)
    (isDot : Bool) (spellId : Nat) : Rat :=
  1 - expectedResistFraction resistanceChance isDot spellId

/-- Average mitigated damage before dither:
`damage * (1 - E)`. P-DRV-26. -/
def averageMitigatedDamage (damage resistanceChance : Rat)
    (isDot : Bool) (spellId : Nat) : Rat :=
  damage * expectedDamageFactor resistanceChance isDot spellId

/-- P-DRV-27 armor cap fraction (both sides clamp the
fraction at `75%`). -/
def armorCapFraction : Rat := 3 / 4

/-- P-DRV-27 vulnerability floor (CBT-8 negative clamp,
`-75%`). -/
def vulnerabilityFloor : Rat := -3 / 4

/-- P-DRV-27 skill floor inside the vulnerability
divisor: `max(skill, 100)` (Rust `damage.rs:2239`;
C++ `SpellCaster.cpp:622`). -/
def skillFloor (skillMax : Nat) : Nat :=
  max skillMax 100

/-- P-DRV-27 derived armor-for-cap: the armor whose raw
fraction equals the cap. Raw `= t/(1+t) = 3/4` gives
`t = 3`, i.e. `A = 30*(8.5*L + 40) = 255*L + 1200`
(`16500` at level 60). Cap-inventory definition for
JEF-445; the equivalence proof is that slice's. -/
def armorForCap (attackerLevel : Nat) : Nat :=
  255 * attackerLevel + 1200

/-- P-DRV-27 derived resist-for-cap (innate aside): the
resistance whose CBT-8 chance equals the cap.
`R * (3/20) / L = 3/4` gives `R = 5*L` (`300` at level
60, the last CBT-9 table row). -/
def resistForCap (casterLevel : Nat) : Nat :=
  5 * casterLevel

end AzerothSpec.Mitigation

