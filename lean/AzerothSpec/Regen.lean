/-
Regeneration and resource ticks — Lean 4 model
(JEF-334, slice 2).

Inventory verdict (JEF-458): ONE model, one tick loop.
This file holds the player 2-second regen tick (spirit
tables, live mana-regen update, health and power apply,
the five-second rule, and the players-gate cadence) plus
the out-of-combat creature stub, in the seven sections
`SpiritTables` / `ManaUpdate` / `HealthApply` /
`PowerApply` / `Gates` / `TickSteps` / `CreatureStub`.
Pins: `agent-docs/spec-mapping.md` (P-REG-1..25, C-REG-1..6).
VMaNGOS C++ is Tier 1 truth; definitions model the RUST
behavior branch-for-branch, and every divergence stays a
named exception (EXC-REG-1..11) at the exact definition
it touches. Theorems are JEF-460; the mixed trace/vector
differential test is JEF-461 (traces for P-REG-1/2/3,
the P-REG-7 flip, P-REG-19/20, and C-REG-1; vectors for
the formula and gate pins); the gate leg is JEF-462.

Shared countdown arithmetic is reused from
`AzerothSpec.Timer`, exactly where the bodies share it:
`tickInt`/`firedInt` for the signed player timer
(P-REG-2), `tickNat`/`readyNat` for the five-second and
creature countdowns (P-REG-19/20, C-REG-1), `truncToNat`
for the power casts, and `diffScope` for the signed-diff
scope. Three atoms here are new because no timer-core
step has their shape: `rearmRegen` (adds one period and
keeps the overshoot), `fiveSecClear` (the spell-id
companion clear), and `creatureRearm` (a flat reset).
`Timer` extend/shorten/periodic/drain/gated/realign
steps are deliberately not reused: no regen body shares
them (JEF-458 verdict).

Rust sources: `vmangos-rs/crates/mangos-map/src/
regen.rs` (the player tick), `vmangos-rs/crates/
mangos-entities/src/unit.rs` (spirit tables, five-second
state, stat/stand/power reads), `mangos-map/src/spells/
cast.rs` (take-power arm), `mangos-map/src/map.rs`
(rates, players gate), `mangos-map/src/ai.rs` (creature
stub), `mangos-map/src/spells/aura.rs` (periodic list,
tracked transform), `mangos-entities/src/aura.rs`
(effect state).
C++ oracle: `vmangos/src/game/Objects/Player.cpp`,
`Objects/Unit.cpp` / `Unit.h`, `StatSystem.cpp`,
`Objects/Creature.cpp` / `Creature.h`, `Spells/
Spell.cpp`, `Spells/SpellAuras.cpp`, `Spells/
SpellEntry.cpp`, `World.cpp` / `World.h`, `Maps/
Map.cpp` (exact lines per definition).

Idealizations, uniform across the file:

* `u32` health/power/countdown values are unbounded
  `Nat`; the signed player `regen_timer_ms : i32` and
  aura amounts are exact `Int`. The definitions agree
  wherever fixed-width arithmetic stays in range: player
  timers sit within one period of zero, and signed diffs
  stay below `Timer.diffScope` (2^31). The Rust
  saturating `i32` subtract and the wrapping gate
  accumulator agree with exact arithmetic in that scope.
* `f32` regen amounts and rates are exact `Rat`.
  Decimal constants take their exact decimal value
  (`0.11 = 11/100`, `1.5 = 3/2`, `0.6 = 3/5`); binary
  rounding is not modeled. The float operation order
  matches on both sides at every pin, so the tolerance
  was measured in JEF-461 at scaled 1.5e-6 (U-REG-4),
  at XP scale or below. Percent folds take the effect list in
  holder order; under exact `Rat` the order cannot
  change the value, while `f32` fold order can differ
  in the last bits (the P-REG-23 idealization).
* Spirit, class, combat and stand state, the
  polymorphed verdict inputs, rates, the health carry,
  and the flattened aura-effect list are explicit
  extraction inputs, as in `AzerothSpec.Combat`.
  Intellect drops out entirely: no in-scope Rust body
  reads it. Only the unapplied C++ creature contrast
  (EXC-REG-7) mentions it, and there its square root
  arrives as an input.
* The health carry (`carry_health_regen : f32`) is
  carried as exact `Rat`; it is by construction the
  fractional remainder of the last fired health tick.
-/

import AzerothSpec.Timer

namespace AzerothSpec.Regen

/-! ## Shared atoms and extraction records -/

/-- Scope for the signed player-timer steps: model and
Rust agree while a gate `diff` stays below 2^31 ms (the
shared `Timer` scope; Rust converts with
`i32::try_from(diff).unwrap_or(i32::MAX)` at
`regen.rs:172`). -/
def regenDiffScope : Nat :=
  Timer.diffScope

/-- The Rust `f32 as i32` / C++ `int32(...)` cast:
truncate toward zero. Built on `Timer.ratFloor` with a
sign split, because the floor is one lower than the
truncation on negative values. -/
def truncRatToInt (q : Rat) : Int :=
  if q ≥ 0 then Timer.ratFloor q else -Timer.ratFloor (-q)

/-- `POWER_MANA` (Rust `unit.rs:154`; C++ Powers enum,
`SharedDefines.h:152`). -/
def powerMana : Nat := 0

/-- `POWER_RAGE` (Rust `unit.rs:156`;
`SharedDefines.h:153`). Rage values are stored in
tenths, so one regen tick moves 20 units. -/
def powerRage : Nat := 1

/-- `POWER_FOCUS` (Rust `unit.rs:158`;
`SharedDefines.h:154`). No regen body reads its rate:
dead on both sides (P-REG-25). -/
def powerFocus : Nat := 2

/-- `POWER_ENERGY` (Rust `unit.rs:160`;
`SharedDefines.h:155`). -/
def powerEnergy : Nat := 3

/-- `POWER_HAPPINESS` (Rust `unit.rs:162`;
`SharedDefines.h:156`). -/
def powerHappiness : Nat := 4

/-- One applied aura effect, reduced to the fields the
regen bodies read (Rust `AuraEffectState`,
`mangos-entities/aura.rs:17-35`; C++ `Modifier`,
`SpellAuras.h`): aura type id, amount, misc value, and
effect period. Aura lists below are the holder effects
flattened in holder order (Rust `auras.iter().
flat_map(|h| h.effects.iter().flatten())`,
`regen.rs:47`; C++ `GetAurasByType` lists,
`Unit.cpp:3201`). Stack counts never multiply these
sums on either side (P-REG-23). -/
structure AuraEffectLite where
  /-- Aura type id (`aura_type`). -/
  auraType : Nat
  /-- Effect amount (`amount`, Rust `i32`). -/
  amount : Int
  /-- Effect misc value (`misc_value`, Rust `i32`). -/
  miscValue : Int
  /-- Effect period ms, 0 = not periodic
  (`period_ms`). -/
  periodMs : Nat
deriving DecidableEq

/-- Player regeneration rates (Rust `RegenRates`,
`map.rs:302-313`; C++ `CONFIG_FLOAT_RATE_*`,
`World.h:388-399`). P-REG-25: keys and 1.0 defaults
match (`mangosd/src/lib.rs:300-308` reads, `:733-737`
wiring, `world_actor.rs:8057-8063` into the map config;
C++ `World.cpp:471-477`).

EXC-REG-11 (named here, at the rates): C++ clamps a
negative configured Health/Mana/RageLoss rate back to
the 1.0 default at load (`setConfigPos`,
`World.cpp:471-472`, `:474`, helper `:2909-2917`),
while Rust reads all five rates with the unclamped
`float_default` (`lib.rs:733-737`), so a negative
configured rate reaches the tick math below verbatim.
The modeled tick therefore takes rates unclamped;
`excReg11CppClampedRates` records the C++ load shape.
Config-edge only. -/
structure RegenRates where
  /-- `Rate.Health` (1.0). -/
  health : Rat
  /-- `Rate.Mana` (1.0). -/
  mana : Rat
  /-- `Rate.Rage.Loss` (1.0). -/
  rageLoss : Rat
  /-- `Rate.Rage.Income` (1.0). Read by the damage-side
  rage gain, never by the regen tick. -/
  rageIncome : Rat
  /-- `Rate.Energy` (1.0). -/
  energy : Rat
deriving DecidableEq

/-- Default rates, all 1 (Rust `RegenRates::default`,
`map.rs:315-325`). P-REG-25. -/
def defaultRates : RegenRates where
  health := 1
  mana := 1
  rageLoss := 1
  rageIncome := 1
  energy := 1

/-- EXC-REG-11 contrast (unapplied): the C++
`setConfigPos` load clamp for the three clamped rates
(`World.cpp:471-477`): a negative configured value is
replaced by the 1.0 default. Rage income and energy
use plain `setConfig` on the C++ side too, so they pass
through on both sides. -/
def excReg11CppClampedRates (r : RegenRates) :
    RegenRates where
  health := if r.health < 0 then 1 else r.health
  mana := if r.mana < 0 then 1 else r.mana
  rageLoss := if r.rageLoss < 0 then 1 else r.rageLoss
  rageIncome := r.rageIncome
  energy := r.energy

/-! ## Spirit tables

Per-class spirit conversion (P-REG-11/12). Class ids
are the DBC class byte (Rust `class()`, `unit.rs:645`;
C++ `GetClass()`, values at `SharedDefines.h:82-92`:
warrior 1, paladin 2, hunter 3, rogue 4, priest 5,
shaman 7, mage 8, warlock 9, druid 11). Spirit itself
is the unsigned stat-word read on both sides (below),
so every table input is non-negative by construction.
-/

section SpiritTables

/-- Class warrior (1, `SharedDefines.h:82`). -/
def classWarrior : Nat := 1

/-- Class paladin (2, `SharedDefines.h:83`). -/
def classPaladin : Nat := 2

/-- Class hunter (3, `SharedDefines.h:84`). -/
def classHunter : Nat := 3

/-- Class rogue (4, `SharedDefines.h:85`). -/
def classRogue : Nat := 4

/-- Class priest (5, `SharedDefines.h:86`). -/
def classPriest : Nat := 5

/-- Class shaman (7, `SharedDefines.h:88`). -/
def classShaman : Nat := 7

/-- Class mage (8, `SharedDefines.h:89`). -/
def classMage : Nat := 8

/-- Class warlock (9, `SharedDefines.h:90`). -/
def classWarlock : Nat := 9

/-- Class druid (11, `SharedDefines.h:92`). -/
def classDruid : Nat := 11

/-- The spirit stat read: the `u32` stat word read as
float (Rust `stat(STAT_SPIRIT)`, `unit.rs:802-808` with
`STAT_SPIRIT = 4` at `:142`; C++ `GetStat`,
`Unit.h:390`). Unsigned on both sides, so the modeled
spirit is the word itself as exact `Rat`. -/
def spiritOfStatWord (word : Nat) : Rat :=
  (word : Rat)

/-- P-REG-11 `regen_hp_per_spirit` (Rust
`unit.rs:966-980`) — C++ `GetRegenHPPerSpirit`
(`Unit.cpp:6403-6442`). Health per 2-second tick,
branch-for-branch by class, floored at 0 on both sides
(Rust `.max(0.0)`; C++ `std::max`). Classes without a
case give 0. Exact decimals: `0.11 = 11/100`,
`0.43 = 43/100`, `5.5 = 11/2`, `0.25 = 1/4`,
`0.15 = 3/20`, `1.4 = 7/5`, `0.84 = 21/25`,
`0.28 = 7/25`, `3.6 = 18/5`, `0.12 = 3/25`,
`1.5 = 3/2`, `1.26 = 63/50`, `22.6 = 113/5`. -/
def regenHpPerSpirit (classId : Nat) (spirit : Rat) :
    Rat :=
  let raw : Rat :=
    if classId = classDruid ∨ classId = classMage then
      spirit * (11 / 100 : Rat) + 1
    else if classId = classHunter then
      spirit * (43 / 100 : Rat) - (11 / 2 : Rat)
    else if classId = classPaladin then
      spirit * (1 / 4 : Rat)
    else if classId = classPriest then
      spirit * (3 / 20 : Rat) + (7 / 5 : Rat)
    else if classId = classRogue then
      spirit * (21 / 25 : Rat) - 13
    else if classId = classShaman then
      spirit * (7 / 25 : Rat) - (18 / 5 : Rat)
    else if classId = classWarlock then
      spirit * (3 / 25 : Rat) + (3 / 2 : Rat)
    else if classId = classWarrior then
      spirit * (63 / 50 : Rat) - (113 / 5 : Rat)
    else 0
  max raw 0

/-- P-REG-12 `regen_mp_per_spirit` (Rust
`unit.rs:985-994`) — C++ `GetRegenMPPerSpirit`
(`Unit.cpp:6444-6479`). Mana per second: the table
value is per 2-second tick and both sides halve it
(Rust `addvalue / 2.0`; C++ `addvalue /= 2.0f`).
Neither side floors the result; with the unsigned
spirit read it is non-negative on every case anyway.
Classes without a case (warrior, rogue) give 0. -/
def regenMpPerSpirit (classId : Nat) (spirit : Rat) :
    Rat :=
  let perTick : Rat :=
    if classId = classDruid ∨ classId = classHunter
        ∨ classId = classPaladin
        ∨ classId = classWarlock then
      spirit / 5 + 15
    else if classId = classMage ∨ classId = classPriest
        then
      spirit / 4 + (25 / 2 : Rat)
    else if classId = classShaman then
      spirit / 5 + 17
    else 0
  perTick / 2

end SpiritTables

/-! ## Mana update

The aura sums (P-REG-23) and the mana-regen pair
(P-REG-8) with its five-second branch (P-REG-7). Rust
computes the pair live at the tick (`regen.rs:215-230`
header note `:10-13`); C++ caches it in
`m_modManaRegen` / `m_modManaRegenInterrupt` refreshed
by `Player::UpdateManaRegen` (`StatSystem.cpp:633-652`)
from every stat and aura writer (`UpdateStats:74`,
`UpdateAllStats:108`, aura handlers
`SpellAuras.cpp:4707`, `:4720`, `:4874`). The inventory
verified the two shapes equivalent because every
writer funnels through the refresh, so the model takes
the live form with no named exception. -/

section ManaUpdate

/-- `SPELL_AURA_MOD_REGEN` (food) aura type id (Rust
`defines.rs:212` = 84). -/
def auraModRegen : Nat := 84

/-- `SPELL_AURA_MOD_POWER_REGEN` (MP5 / drink) aura
type id (Rust `defines.rs:217` = 85). -/
def auraModPowerRegen : Nat := 85

/-- `SPELL_AURA_MOD_HEALTH_REGEN_PERCENT` aura type id
(Rust `defines.rs:218` = 88). -/
def auraModHealthRegenPercent : Nat := 88

/-- `SPELL_AURA_INTERRUPT_REGEN` aura type id (Rust
`defines.rs:220` = 94). -/
def auraInterruptRegen : Nat := 94

/-- `SPELL_AURA_MOD_POWER_REGEN_PERCENT` aura type id
(Rust `defines.rs:240` = 110). -/
def auraModPowerRegenPercent : Nat := 110

/-- `SPELL_AURA_MOD_REGEN_DURING_COMBAT` aura type id
(Rust `defines.rs:241` = 116). -/
def auraModRegenDuringCombat : Nat := 116

/-- `SPELL_AURA_MOD_MANA_REGEN_INTERRUPT` aura type
id (Rust `defines.rs:243` = 134). -/
def auraModManaRegenInterrupt : Nat := 134

/-- `SPELL_AURA_MOD_HEALTH_REGEN_IN_COMBAT` aura type
id (Rust `defines.rs:244` = 161). -/
def auraModHealthRegenInCombat : Nat := 161

/-- P-REG-23 presence test (Rust `has_aura_type`,
`regen.rs:38-42`) — C++ `HasAuraType`
(`Unit.cpp:4231`): any held effect with the type. -/
def hasAuraType (effects : List AuraEffectLite)
    (wanted : Nat) : Bool :=
  effects.any (fun e => e.auraType = wanted)

/-- P-REG-23 raw amount sum (Rust
`total_aura_modifier`, `regen.rs:45-53`) — C++
`GetTotalAuraModifier` (`Unit.cpp:3201-3221`). No
stack multiplier on either side. Rust sums in `i32`
and C++ in float over the same integer amounts; the
inventory verified the difference unreachable
(overflow needs billions of held amount), so the model
sums in exact `Int`. -/
def totalAuraModifier (effects : List AuraEffectLite)
    (wanted : Nat) : Int :=
  effects.foldl
    (fun acc e =>
      if e.auraType = wanted then acc + e.amount else acc)
    0

/-- P-REG-23 amount sum by misc value (Rust
`total_aura_modifier_by_misc`, `regen.rs:56-64`) —
C++ `GetTotalAuraModifierByMiscValue`
(`Unit.cpp:3292-3304`). -/
def totalAuraModifierByMisc
    (effects : List AuraEffectLite) (wanted : Nat)
    (misc : Int) : Int :=
  effects.foldl
    (fun acc e =>
      if e.auraType = wanted ∧ e.miscValue = misc then
        acc + e.amount
      else acc)
    0

/-- One per-aura percent factor, `(100 + amount) /
100` (Rust `regen.rs:72-73`, `:251-252`, `:300`; C++
`Unit.cpp:3228`, `:3314`, `Player.cpp:2376`,
`:2418`). -/
def pctFactor (amount : Int) : Rat :=
  ((100 + amount : Int) : Rat) / 100

/-- P-REG-23 percent product by misc value (Rust
`total_aura_multiplier_by_misc`, `regen.rs:67-77`) —
C++ `GetTotalAuraMultiplierByMiscValue`
(`Unit.cpp:3306-3318`): starts at 1 and multiplies
each matching per-aura factor in held order. -/
def totalAuraMultiplierByMisc
    (effects : List AuraEffectLite) (wanted : Nat)
    (misc : Int) : Rat :=
  effects.foldl
    (fun acc e =>
      if e.auraType = wanted ∧ e.miscValue = misc then
        acc * pctFactor e.amount
      else acc)
    1

/-- P-REG-8 interrupt percent cap (Rust
`regen.rs:222-226`; C++ `StatSystem.cpp:645-647`):
only the top is capped, at 100. Negative sums pass
through uncapped on both sides (spell-data question:
U-REG-1). -/
def manaRegenInterruptPct (rawPct : Int) : Int :=
  if rawPct > 100 then 100 else rawPct

/-- P-REG-8 mana-regen pair (Rust live update,
`regen.rs:215-230`) — C++ `UpdateManaRegen`
(`StatSystem.cpp:633-652`). Returns `(full,
interrupt)`, both per second: the spirit base
(`regenMpPerSpirit`) first takes the mana-misc percent
product, the MP5 flat sum contributes a fifth per
second to both arms, and the interrupt arm keeps only
`min(pct, 100)` percent of the spirit part. In C++
form: `full = mp5 + spirit`, `interrupt = mp5 +
spirit * pct / 100`. -/
def manaRegenPair (mpPerSpirit : Rat)
    (effects : List AuraEffectLite) : Rat × Rat :=
  let powerRegen : Rat :=
    mpPerSpirit
      * totalAuraMultiplierByMisc effects
          auraModPowerRegenPercent 0
  let powerRegenMp5 : Rat :=
    (totalAuraModifierByMisc effects auraModPowerRegen
        0 : Rat)
      / 5
  let pct : Rat :=
    (manaRegenInterruptPct
      (totalAuraModifier effects
        auraModManaRegenInterrupt) : Rat)
  (powerRegenMp5 + powerRegen,
    powerRegenMp5 + powerRegen * pct / 100)

/-- P-REG-7 mana tick amount (Rust `regen.rs:232-236`)
— C++ `Regenerate(POWER_MANA)`
(`Player.cpp:2340-2348`): under the five-second rule
the interrupt rate applies, otherwise the full rate;
either way the per-second value is scaled by the mana
rate and by 2 for the 2-second tick. The branch flip
is trace-pinned (JEF-461); the formula itself is
vector-pinned. -/
def manaTickAdd (underFiveSec : Bool)
    (full interrupt : Rat) (rates : RegenRates) : Rat :=
  (if underFiveSec then interrupt else full)
    * rates.mana * 2

end ManaUpdate

/-! ## Health apply

The health tick amount and its carry application
(P-REG-13..18), following Rust `regenerate_health`
(`regen.rs:277-353`) against C++ `RegenerateHealth`
(`Player.cpp:2395-2446`) step by step: polymorph or
spirit base, percent scale, sitting scale, food, the
always-on in-combat bonus, then carry and clamp. -/

section HealthApply

/-- Stand-state byte for standing (Rust
`is_standing_up`, `unit.rs:918-920`; C++
`UNIT_STAND_STATE_STAND = 0`, `UnitDefines.h:102`). -/
def standStateStand : Nat := 0

/-- Stand-state byte for dead (C++
`UNIT_STAND_STATE_DEAD = 7`, `UnitDefines.h:109`),
which also counts as standing up. -/
def standStateDead : Nat := 7

/-- P-REG-15 standing test (Rust `is_standing_up`,
`unit.rs:918-920`) — C++ `IsStandingUp`
(`Unit.cpp:9351-9355`): exactly stand states 0 and 7.
Every other state (sit, chairs, sleep, kneel) takes
the sitting scale below. -/
def isStandingUp (standState : Nat) : Bool :=
  standState = standStateStand
    ∨ standState = standStateDead

/-- P-REG-13 polymorph health amount (Rust
`regen.rs:289-292`) — C++ `Player.cpp:2407-2408`: a
tenth of max health per tick, before the always-on
bonus. Sitting and food do not apply on this arm. -/
def polyHealthAdd (maxHealth : Nat) : Rat :=
  (maxHealth : Rat) / 10

/-- P-REG-14 out-of-combat percent fold (Rust
`regen.rs:295-302`) — C++ `Player.cpp:2414-2419`:
each `MOD_HEALTH_REGEN_PERCENT` effect multiplies the
running value by its per-aura factor, in held order. -/
def healthPctFold (effects : List AuraEffectLite)
    (base : Rat) : Rat :=
  effects.foldl
    (fun acc e =>
      if e.auraType = auraModHealthRegenPercent then
        acc * pctFactor e.amount
      else acc)
    base

/-- P-REG-14 in-combat percent scale (Rust
`regen.rs:303-307`) — C++ `Player.cpp:2420-2421`: with
`MOD_REGEN_DURING_COMBAT` held in combat, the spirit
value scales by the raw total of those amounts over
100 (a sum, not a per-aura product). -/
def duringCombatScale (effects : List AuraEffectLite)
    (base : Rat) : Rat :=
  base
    * (totalAuraModifier effects auraModRegenDuringCombat
        : Rat)
    / 100

/-- P-REG-15 sitting scale (Rust `regen.rs:309-311`)
— C++ `Player.cpp:2423-2424`: not standing up
multiplies the spirit value by 3/2. Applies on the
spirit arm in and out of combat; never on the
polymorph arm. -/
def sittingScale (standing : Bool) (value : Rat) : Rat :=
  if standing then value else value * (3 / 2 : Rat)

/-- P-REG-16 food contribution, Rust shape (Rust
`regen.rs:324-334`) — C++ `Player.cpp:2427-2432`:
each `MOD_REGEN` effect adds
`amount * (2000 / period)`.

EXC-REG-1 CLOSED (was SEVERE: fresh food always
carried period 0 and the guard skipped it, so food
regen was dead): `MOD_REGEN` (84) is now in both
periodic lists — the apply-time list
(`aura.rs:2624-2639`) and `is_periodic`
(`mangos-entities/aura.rs:41-70`) — apply seeds the
amplitude-derived period with the `HandleModRegen`
0-to-5000 default (`aura.rs:2645-2650`), and reload
re-applies the default (`aura.rs:2791-2793`), so a
zero period is unreachable from the pipeline. The
modeled sum keeps the Rust guard (`regen.rs:326`)
exactly: a totality guard over degenerate direct
inputs, never fired on pipeline output. C++ adds
unguarded (`Player.cpp:2431`) but likewise never
feeds 0 (the default runs at apply and at load);
see the closed reference `excReg1CppFoodAdd`.
U-REG-2 closes with this fix (the bite was
structural; amplitude data cannot exonerate). -/
def foodAdd (effects : List AuraEffectLite) : Rat :=
  effects.foldl
    (fun acc e =>
      if e.auraType = auraModRegen ∧ e.periodMs > 0 then
        acc + (e.amount : Rat) * (2000 / (e.periodMs : Rat))
      else acc)
    0

/-- EXC-REG-1 closed reference (unapplied): the C++
food sum. A zero amplitude reads as 5000
(`HandleModRegen`, `SpellAuras.cpp:4682-4683`) and
every `MOD_REGEN` effect contributes
(`Player.cpp:2431`). Kept as the closed record: the
Rust sum agrees with it on every pipeline output. -/
def excReg1CppFoodAdd (effects : List AuraEffectLite) :
    Rat :=
  effects.foldl
    (fun acc e =>
      if e.auraType = auraModRegen then
        let period : Rat :=
          if e.periodMs = 0 then 5000 else (e.periodMs : Rat)
        acc + (e.amount : Rat) * (2000 / period)
      else acc)
    0

/-- P-REG-17 always-on in-combat bonus (Rust
`regen.rs:327-330`) — C++ `Player.cpp:2435-2437`:
`rate * 2 * (total / 5)` over the
`MOD_HEALTH_REGEN_IN_COMBAT` raw sum. Added on every
arm, including polymorph and plain in-combat. -/
def healthInCombatBonus (effects : List AuraEffectLite)
    (rates : RegenRates) : Rat :=
  rates.health * 2
    * ((totalAuraModifier effects
        auraModHealthRegenInCombat : Rat) / 5)

/-- Health tick amount before carry (Rust
`regen.rs:285-330`) — C++ `Player.cpp:2405-2437`, in
source order:

* P-REG-13: polymorphed takes `polyHealthAdd`;
  otherwise the spirit arm runs when out of combat or
  holding `MOD_REGEN_DURING_COMBAT`, starting from
  `regenHpPerSpirit * health rate`. Plain in-combat
  without that aura starts from 0.
* P-REG-14: out of combat, the percent fold; in
  combat with the during-combat aura, the total
  scale. The two are exclusive arms, as written.
* P-REG-15: the sitting scale, on the spirit arm
  only.
* P-REG-16: food, out of combat only (EXC-REG-1 at
  `foodAdd`).
* P-REG-17: the always-on bonus last.

`hpPerSpirit` is the P-REG-11 table value, passed in
so this composition stays class-free. -/
def healthAddValue (polymorphed inCombat standing :
    Bool) (maxHealth : Nat) (hpPerSpirit : Rat)
    (effects : List AuraEffectLite)
    (rates : RegenRates) : Rat :=
  let spiritArm : Rat :=
    if polymorphed then polyHealthAdd maxHealth
    else if !inCombat
        ∨ hasAuraType effects auraModRegenDuringCombat
        then
      let scaled : Rat :=
        if !inCombat then
          healthPctFold effects
            (hpPerSpirit * rates.health)
        else
          duringCombatScale effects
            (hpPerSpirit * rates.health)
      sittingScale standing scaled
        + (if !inCombat then foodAdd effects else 0)
    else 0
  spiritArm + healthInCombatBonus effects rates

/-- P-REG-18 carry split and apply (Rust
`regen.rs:332-352`) — C++ `Player.cpp:2439-2446` with
`ModifyHealth` (`Unit.cpp:6341-6370`). Order matters
and is kept exactly: the stored carry joins the tick
amount first, the new carry is the fractional
remainder after truncating toward zero, the total is
then clamped below at 0, and only a positive whole
part heals, capped at max health. Returns
`(newHealth, newCarry)`. The full-health early return
lives in `regenerateHealthStep`, so this definition
assumes `cur < max`. -/
def applyHealthRegen (cur max : Nat) (addValue : Rat)
    (carry : Rat) : Nat × Rat :=
  let total : Rat := addValue + carry
  let whole : Int := truncRatToInt total
  let newCarry : Rat := total - (whole : Rat)
  let clamped : Rat := if total < 0 then 0 else total
  let addInt : Int := truncRatToInt clamped
  let newHealth : Nat :=
    if addInt > 0 then min (cur + addInt.toNat) max
    else cur
  (newHealth, newCarry)

/-- One fired health regen (Rust `regenerate_health`,
`regen.rs:277-353`) — C++ `RegenerateHealth`
(`Player.cpp:2395-2446`). At full health both sides
return before touching anything: health and carry
pass through unchanged (`regen.rs:281-283`;
`Player.cpp:2400-2401`). Standing arrives as the
stand-state byte and resolves through `isStandingUp`.
Returns `(newHealth, newCarry)`. -/
def regenerateHealthStep (cur max : Nat) (carry : Rat)
    (polymorphed inCombat : Bool) (standState : Nat)
    (hpPerSpirit : Rat) (effects : List AuraEffectLite)
    (rates : RegenRates) : Nat × Rat :=
  if cur ≥ max then (cur, carry)
  else
    applyHealthRegen cur max
      (healthAddValue polymorphed inCombat
        (isStandingUp standState) max hpPerSpirit
        effects rates)
      carry

end HealthApply

/-! ## Power apply

The generic power tick (P-REG-5/6/9/10) over the mana
amount from `ManaUpdate`, following Rust
`regenerate_power` (`regen.rs:206-274`) against C++
`Regenerate` (`Player.cpp:2329-2392`). -/

section PowerApply

/-- Per-tick base amount by power (Rust
`regen.rs:213-242`) — C++ `Player.cpp:2337-2367`.
Mana takes the P-REG-7 amount computed in
`ManaUpdate`; rage decays 20 tenths scaled by the
loss rate (P-REG-5, `regen.rs:239`,
`Player.cpp:2351-2356`); energy gains 20 scaled by
the energy rate (P-REG-6, `regen.rs:240`,
`Player.cpp:2357-2362`); every other power (focus,
happiness, health-as-power) bases at 0. -/
def powerBaseAdd (power : Nat) (manaAdd : Rat)
    (rates : RegenRates) : Rat :=
  if power = powerMana then manaAdd
  else if power = powerRage then 20 * rates.rageLoss
  else if power = powerEnergy then 20 * rates.energy
  else 0

/-- P-REG-9 non-mana percent fold (Rust
`regen.rs:246-255`) — C++ `Player.cpp:2371-2377`:
for every power except mana (whose percent already
folded into `manaRegenPair`), each
`MOD_POWER_REGEN_PERCENT` effect with
`misc = power` multiplies the running amount by its
factor, in held order. Rust converts the power index
with `i32::try_from(power).unwrap_or(i32::MAX)`
(`regen.rs:247`), unobservable at the five 1.12.1
indices. -/
def nonManaPctFold (power : Nat)
    (effects : List AuraEffectLite) (base : Rat) : Rat :=
  if power = powerMana then base
  else
    effects.foldl
      (fun acc e =>
        if e.auraType = auraModPowerRegenPercent
            ∧ e.miscValue = (power : Int) then
          acc * pctFactor e.amount
        else acc)
      base

/-- P-REG-10 power clamp and store (Rust
`regen.rs:257-273`) — C++ `Player.cpp:2379-2392`.
The float amount first truncates through the casting
form (`Timer.truncToNat`: Rust `as u32` saturates a
negative amount to 0, so a negative tick is a no-op).
Non-rage powers then gain, capped at max; rage loses,
floored at 0 (P-REG-5 store half; energy's cap is the
P-REG-6 store half).

EXC-REG-4 (named here, at the cast): C++ converts
with `uint32(addValue)` (`Player.cpp:2381`, `:2387`),
which for a negative amount is undefined behavior
whose practical reading wraps to a huge unsigned
value — non-rage then clamps to max, rage reads
`cur <= huge` and zeroes. Rust saturates to 0
instead. Reachability needs negative regen spell data
(negative MP5 sum, percent at or below -100, or a
negative interrupt sum): U-REG-1. The modeled store
keeps the Rust saturation; `excReg4CppPowerValue`
records the practical C++ reading. -/
def applyPowerRegen (power cur max : Nat)
    (addValue : Rat) : Nat :=
  let addNat : Nat := Timer.truncToNat addValue
  if power ≠ powerRage then min (cur + addNat) max
  else if cur ≤ addNat then 0
  else cur - addNat

/-- EXC-REG-4 contrast (unapplied): the practical
C++ reading of `uint32(addValue)` at
`Player.cpp:2381-2391` for a negative amount — wrap
to huge, so a gaining power lands on its max and
rage zeroes. Non-negative amounts agree with
`applyPowerRegen`. The C++ conversion is undefined
behavior for negatives, so this is a named reading,
not pinned truth (U-REG-1). -/
def excReg4CppPowerValue (power cur max : Nat)
    (addValue : Rat) : Nat :=
  if addValue < 0 then
    if power = powerRage then 0 else max
  else applyPowerRegen power cur max addValue

/-- One fired power regen (Rust `regenerate_power`,
`regen.rs:206-274`) — C++ `Regenerate`
(`Player.cpp:2329-2392`): base amount by power, the
non-mana percent fold, then the truncating clamp
store. `manaAdd` is consumed only on the mana arm.

EXC-REG-5 (named here): there is no periodic rage
grant anywhere in this composition. C++ Anger
Management rides the `MOD_POWER_REGEN` periodic tick
(`SpellAuras.cpp:6218-6239`, contrast below), but
Rust never makes type 85 periodic (see `foodAdd`:
neither periodic list holds it), so no tick arm
exists to grant it. MP5 drink amounts still reach
mana through `manaRegenPair`; only the rage periodic
grant is missing. -/
def regeneratePower (power cur max : Nat)
    (manaAdd : Rat) (effects : List AuraEffectLite)
    (rates : RegenRates) : Nat :=
  applyPowerRegen power cur max
    (nonManaPctFold power effects
      (powerBaseAdd power manaAdd rates))

/-- EXC-REG-5 record: the C++ Anger Management period.
`HandleModPowerRegen` defaults a zero period to 3000
for rage power types (`SpellAuras.cpp:4695-4701`).
Recorded only; no Rust timer consumes it. -/
def excReg5AngerPeriodMs : Nat := 3000

/-- EXC-REG-5 contrast (unapplied): one C++ Anger
Management tick grants `amount * 3 / 5` rage in
integer arithmetic (`SpellAuras.cpp:6234-6239`; the
comment there works the 17-amount example). The tick
fires only for a living target whose power type
matches the effect misc value; those gates stay with
the aura tick machine. -/
def excReg5CppAngerTickAmount (amount : Int) : Int :=
  amount * 3 / 5

end PowerApply

/-! ## Gates

The predicates and timer atoms that decide when regen
runs: the signed player gate with its overshoot-keeping
rearm (P-REG-2), the RegenerateAll routing arms
(P-REG-4), the five-second rule (P-REG-19/20/21), the
polymorph verdict (P-REG-22), and the players-gate
cadence (P-REG-24). -/

section Gates

/-- Player full-regen period (Rust
`REGEN_TIME_PLAYER_FULL_MS`, `regen.rs:31`) — C++
`REGEN_TIME_PLAYER_FULL` (`UnitDefines.h:65`). -/
def regenTimePlayerFullMs : Int := 2000

/-- P-REG-2 fire test (Rust `regen_timer_ms > 0`
early return, `regen.rs:174-176`, repeated at
`regen.rs:184` caller note) — C++ `m_regenTimer > 0`
(`Player.cpp:2312-2313`): the tick fires exactly when
the decremented signed timer is at or below zero,
which is the shared `Timer.firedInt` predicate. -/
def regenFired (timerAfter : Int) : Bool :=
  Timer.firedInt timerAfter

/-- NEW atom (JEF-458 verdict): the player regen
rearm (Rust `regen_timer_ms += 2000`, `regen.rs:178`)
— C++ `m_regenTimer += REGEN_TIME_PLAYER_FULL`
(`Player.cpp:2326`). One period is added to the
possibly negative remainder, so the overshoot carries
phase into the next cycle and a deep overshoot can
leave the timer still fired for the next gate diff.
This is deliberately not `Timer.periodicRearm` (which
clamps a deeper-than-period overshoot to 0) and not
`Timer.perSecondStep` (which resets to a flat period):
at overshoot at least one period the three disagree,
and only this form matches either body. -/
def rearmRegen (timerAfter : Int) : Int :=
  timerAfter + regenTimePlayerFullMs

/-- P-REG-4 health-arm routing (Rust `regen.rs:188-
192`) — C++ `Player.cpp:2316-2317`: health (and the
nested rage decay) runs when out of combat, or
holding either in-combat regen aura, or polymorphed.
Energy and mana always run and need no gate. -/
def healthGate (inCombat hasDuring hasInCombatBonus
    polymorphed : Bool) : Bool :=
  !inCombat ∨ hasDuring ∨ hasInCombatBonus ∨ polymorphed

/-- P-REG-4 nested rage routing (Rust
`regen.rs:194-198`) — C++ `Player.cpp:2319-2320`:
inside the health arm, rage decays only out of combat
without `INTERRUPT_REGEN` held. Rust re-reads combat
state after the health regen; the health store cannot
change it, so the single read here is exact. -/
def rageGate (inCombat hasInterrupt : Bool) : Bool :=
  !inCombat ∧ !hasInterrupt

/-- Five-second-rule duration (Rust
`set_last_mana_use`, `unit.rs:936`) — C++
`SetLastManaUse` (`Unit.h:874-878`). P-REG-20. -/
def fiveSecondMs : Nat := 5000

/-- P-REG-20 arm state read (Rust
`is_under_last_mana_use_effect`, `unit.rs:942-944`) —
C++ `IsUnderLastManaUseEffect` (`Unit.h:879`): armed
exactly while the countdown is nonzero, the
`Timer.readyNat` complement. -/
def underLastManaUse (timer : Nat) : Bool :=
  !Timer.readyNat timer

/-- P-REG-20 arm write (Rust `set_last_mana_use`,
`unit.rs:935-938`) — C++ `Unit.h:874-878`: timer to
5000 with the spending spell recorded beside it.
Returns `(timer, spell)`. -/
def armFiveSec (spellId : Nat) : Nat × Nat :=
  (fiveSecondMs, spellId)

/-- NEW atom (JEF-458 verdict): one five-second
countdown step with its spell-id companion (Rust
`update_last_mana_use`, `unit.rs:950-960`) — C++
`Unit.cpp:229-248`. P-REG-19: an unarmed timer is
untouched; a diff covering the remainder clears both
fields; otherwise the timer counts down by the shared
`Timer.tickNat` and keeps its spell. Boundaries:
`diff = timer - 1` leaves 1 (still armed), `diff =
timer` clears.

EXC-REG-2 (named here, at the clear): C++ holds the
timer — leaving both fields exactly as they were —
while the unit still channels the very spell that
armed it (`Unit.cpp:238-244`, the patch-1.7 channel
fix). Rust always clears on expiry; its source
comment (`unit.rs:946-949`) claims no channeled spell
exists, which is stale since the channel machine
landed (timers seam CS-8). The modeled step always
clears; `excReg2CppFiveSecClear` records the hold. -/
def fiveSecClear (timer spell diff : Nat) : Nat × Nat :=
  if timer = 0 then (timer, spell)
  else
    let next : Nat := Timer.tickNat timer diff
    if Timer.readyNat next then (0, 0) else (next, spell)

/-- EXC-REG-2 contrast (unapplied): the C++
countdown (`Unit.cpp:229-248`). `channeledSpell` is
the currently channeled spell id, if any. On expiry
while channeling the arming spell, both fields keep
their pre-tick values (the timer is not even
decremented); every other case matches
`fiveSecClear`. -/
def excReg2CppFiveSecClear (timer spell diff : Nat)
    (channeledSpell : Option Nat) : Nat × Nat :=
  if timer = 0 then (timer, spell)
  else if diff ≥ timer then
    if channeledSpell = some spell then (timer, spell)
    else (0, 0)
  else (Timer.tickNat timer diff, spell)

/-- Dont-block-mana-regen spell flag
`SPELL_ATTR_EX2_DONT_BLOCK_MANA_REGEN = 0x02000000`
(Rust literal at `cast.rs:2004`; C++
`SpellDefines.h:878`). P-REG-21. -/
def attrEx2DontBlockManaRegen : Nat := 0x0200_0000

/-- P-REG-21 take-power arm gate (Rust
`cast.rs:1999-2008`) — C++ `Spell::TakePower`
(`Spell.cpp:5252-5254`): a positive mana spend
without the dont-block flag arms the five-second
rule for the spent spell. The surrounding call-site
guards (Rust: no cast item, not aura-triggered,
player or creature caster, `cast.rs:1975-1977`; C++:
no cast item, not aura-triggered, not a channeling
visual, no no-power cheat, `Spell.cpp:5226-5233`)
stay caller-side on both sides. The cost VALUE is an
extraction input: its computation (C++
`CalculatePowerCost`, `Spell.cpp:7028-7100`, against
`entry.rs:567-598`) belongs to the cast/gating seams.
Exactness of the missing visual arm needs the ritual
visual spell to cost 0 mana (U-REG-3: Rust has no
channeling-visual concept at all; C++ gate at
`Spell.cpp:5228` with `Spell.h:489`). -/
def takePowerArmsFiveSec (powerType cost : Nat)
    (attributesEx2 : Nat) : Bool :=
  powerType = powerMana ∧ cost > 0
    ∧ (attributesEx2 &&& attrEx2DontBlockManaRegen) = 0

/-- Mage spell family (Rust `SPELLFAMILY_MAGE`,
`regen.rs:33`; C++ `DBCEnums.h:197`). P-REG-22. -/
def spellFamilyMage : Nat := 3

/-- Silence prevention type (Rust
`PREVENTION_TYPE_SILENCE`, `regen.rs:35`; C++
`SPELL_PREVENTION_TYPE_SILENCE`, `SpellDefines.h:197`).
P-REG-22. -/
def preventionTypeSilence : Nat := 1

/-- `SPELL_AURA_TRANSFORM` aura type id (Rust
`defines.rs:211` = 56). P-REG-22. -/
def auraTransform : Nat := 56

/-- `SPELL_AURA_MOD_CONFUSE` aura type id (Rust
`defines.rs:103` = 5). P-REG-22. -/
def auraModConfuse : Nat := 5

/-- The spell-row fields the polymorph verdicts read
(Rust `regen.rs:113-117`; C++ `SpellEntry.cpp:66-76`):
family, family-flags word, effect-0 aura name, and
prevention type. Rust never reads the flags word; it
rides along only for the EXC-REG-3 contrast. -/
structure SpellLite where
  /-- `spell_family_name`. -/
  familyName : Nat
  /-- `SpellFamilyFlags` (contrast only). -/
  familyFlags : Nat
  /-- Effect slot 0 aura name
  (`effects[0].apply_aura_name`). -/
  effect0AuraName : Nat
  /-- `prevention_type`. -/
  preventionType : Nat
deriving DecidableEq

/-- One held application as the polymorph scan sees
it (Rust `regen.rs:101-118`): its spell, whether any
of its effects transforms, and the spell-table row
when the lookup succeeds. -/
structure PolyHolder where
  /-- Holder spell id. -/
  spellId : Nat
  /-- Any effect has aura type TRANSFORM (56). -/
  hasTransform : Bool
  /-- Spell-table row (`stores.spells.get`), missing
  rows fail the scan arm. -/
  spellRow : Option SpellLite
deriving DecidableEq

/-- Mage-armor family-flags mask `0x12000000` (C++
`SpellEntry.cpp:69-70`). Record for the EXC-REG-3
armor-order note. -/
def mageArmorFamilyMask : Nat := 0x1200_0000

/-- Rust polymorph row test (Rust `regen.rs:113-117`):
mage family, effect 0 is `MOD_CONFUSE`, prevention is
silence. -/
def rustPolyRow (row : SpellLite) : Bool :=
  row.familyName = spellFamilyMage
    ∧ row.effect0AuraName = auraModConfuse
    ∧ row.preventionType = preventionTypeSilence

/-- P-REG-22 polymorphed verdict, Rust shape (Rust
`player_is_polymorphed`, `regen.rs:97-119`) — C++
`IsPolymorphed` (`Unit.cpp:9376` via
`GetSpellSpecific`, `SpellEntry.cpp:66-76`): any held
transform application whose spell row classifies as
mage polymorph.

EXC-REG-3 (named here, at the scan): C++ keeps ONE
transform slot (`m_transform`, `Unit.h:498`): a new
transform overwrites it only when the slot is empty,
the newcomer is non-positive, or the incumbent is
positive (`SpellAuras.cpp:2542`, write at `:2622`),
and removal clears it only when the removed spell is
the incumbent (`:2628-2630`, then a re-apply scan
prefers a surviving negative). Rust instead rescans
every holder per tick here, bypassing its own tracked
`transform_spell` winner (`aura.rs:1004-1057`, write
at `:1756`), so overlapping transforms can disagree:
a polymorph shadowed in the C++ slot still reads
polymorphed here, and vice versa. The Rust header
note (`regen.rs:14-18`) claims the aura engine does
not track transform state, which is stale. A second,
theoretical split sits inside the row test: C++
checks the mage-armor flags before the polymorph arm
(`SpellEntry.cpp:69-73`), so a row matching both
classifies as armor there and polymorph here (see
`excReg3CppPolyRow`). The modeled verdict keeps the
Rust scan. -/
def isPolymorphed (holders : List PolyHolder) : Bool :=
  holders.any (fun h =>
    h.hasTransform
      && (match h.spellRow with
        | some row => rustPolyRow row
        | none => false))

/-- EXC-REG-3 contrast (unapplied): the C++ row test
(`SpellEntry.cpp:66-76`). The mage-armor flags arm
fires first, so an armored row never classifies as
polymorph. -/
def excReg3CppPolyRow (row : SpellLite) : Bool :=
  row.familyName = spellFamilyMage
    ∧ (row.familyFlags &&& mageArmorFamilyMask) = 0
    ∧ row.effect0AuraName = auraModConfuse
    ∧ row.preventionType = preventionTypeSilence

/-- EXC-REG-3 contrast (unapplied): one C++ transform
apply against the single slot
(`SpellAuras.cpp:2542`, `:2622`): the newcomer takes
the slot exactly when it is empty (0), the newcomer
is non-positive, or the incumbent is positive. -/
def excReg3CppTransformApply (current newSpell : Nat)
    (newPositive currentPositive : Bool) : Nat :=
  if current = 0 ∨ !newPositive ∨ currentPositive then
    newSpell
  else current

/-- EXC-REG-3 contrast (unapplied): one C++ transform
removal against the slot (`SpellAuras.cpp:2628-2630`):
only removing the incumbent clears it. The follow-up
re-apply scan over surviving transforms stays with
the aura machine. -/
def excReg3CppTransformRemove (current removed : Nat) :
    Nat :=
  if current = removed then 0 else current

/-- Players-gate interval default, 100 ms (Rust
`update_players_diff`, `map.rs:218`, default
`map.rs:358`) — C++ `MapUpdate.UpdatePlayersDiff`
(`World.cpp:950`). P-REG-24. -/
def updatePlayersDiffDefaultMs : Nat := 100

/-- EXC-REG-10 record: C++ accepts the players-gate
interval from config in 1..10000 (`setConfigMinMax`,
`World.cpp:950`). Rust exposes the field
(`map.rs:218`) but the production map config is built
over `MapConfig::default()` without reading the conf
key (`world_actor.rs:8057-8095`), so the gate is hard
100 in practice. Recorded only. -/
def excReg10CppUpdatePlayersDiffMinMs : Nat := 1

/-- EXC-REG-10 record: config maximum (see the
minimum record). -/
def excReg10CppUpdatePlayersDiffMaxMs : Nat := 10000

/-- P-REG-24 players-gate step (Rust `Map::tick`
gate, `map.rs:2836-2847`, over `ShortIntervalTimer`,
`mangos-guid/timer.rs:64-95`; timer seeded at
`map.rs:988-989`) — C++ `Map::UpdatePlayers`
(`Map.cpp:888-919`). The accumulator gains `diff`;
at or past the interval the gate fires once with the
whole accumulated diff and keeps the remainder past
one interval. Returns `(newAccumulator,
firedAccumulatedDiff)`. Wrapping `u32` accumulation
is out of scope with the usual `Nat` idealization.
At the default 100 ms both sides deliver the same
accumulated diffs to the per-player tick.

EXC-REG-10 (named here, harness level): beyond the
ignored conf interval (records above), C++ can skip
inactive continent players and repay their skipped
time on the next delivered update (`Map.cpp:899-914`);
Rust has neither arm and updates every player at
every gate fire (`regen.rs:83-91`). The modeled step
is the Rust accumulator. -/
def playersGateStep (current interval diff : Nat) :
    Nat × Option Nat :=
  let next : Nat := current + diff
  if next ≥ interval then (next - interval, some next)
  else (next, none)

end Gates

/-! ## Tick steps

The composed per-player tick (P-REG-1/2/3/4): state,
the fired `RegenerateAll` routing, and one gate-diff
step in source order. -/

section TickSteps

/-- Everything one player regen step reads or writes
(Rust `Player` + `Unit` fields at `regen.rs:161-203`;
C++ `Player`/`Unit` at `Player.cpp:1236-1245`,
`:2310-2327`). The aura list and polymorph inputs are
snapshots for this step; spell costs, damage, and
aura lifecycle between steps stay outside. -/
structure PlayerRegenState where
  /-- Alive (Rust `is_alive`; C++ `IsAlive`). The
  Rust `JustAlived` disjunct is never constructed
  (dead code), matching no behavior difference. -/
  alive : Bool
  /-- In-combat flag read. -/
  inCombat : Bool
  /-- DBC class byte for the spirit tables. -/
  classId : Nat
  /-- Spirit stat read (`spiritOfStatWord` output). -/
  spirit : Rat
  /-- Stand-state byte. -/
  standState : Nat
  /-- Polymorph verdict inputs (P-REG-22). -/
  polyHolders : List PolyHolder
  /-- Flattened held aura effects (P-REG-23). -/
  effects : List AuraEffectLite
  /-- Current / max health. -/
  health : Nat
  /-- Max health. -/
  maxHealth : Nat
  /-- Current / max mana (power 0). -/
  mana : Nat
  /-- Max mana. -/
  maxMana : Nat
  /-- Current rage in tenths (power 1). The rage arm
  never reads its max; it rides along for the generic
  `regeneratePower` call shape. -/
  rage : Nat
  /-- Max rage in tenths. -/
  maxRage : Nat
  /-- Current / max energy (power 3). -/
  energy : Nat
  /-- Max energy. -/
  maxEnergy : Nat
  /-- Signed regen countdown (`regen_timer_ms : i32`,
  init 0 at `player.rs:822`; C++ `m_regenTimer`,
  init 0 at `Player.cpp:142`). -/
  regenTimerMs : Int
  /-- Health fraction carry (`carry_health_regen`,
  init 0 at `player.rs:823`; C++
  `m_carryHealthRegen`). -/
  carryHealthRegen : Rat
  /-- Five-second countdown (`last_mana_use_timer_ms`,
  init 0 at `unit.rs:462`). -/
  fiveSecTimerMs : Nat
  /-- Five-second arming spell
  (`last_mana_use_spell`, init 0). -/
  fiveSecSpell : Nat
  /-- Server rates (P-REG-25). -/
  rates : RegenRates
deriving DecidableEq

/-- One fired regenerate-all (Rust `regenerate_all`,
`regen.rs:184-203`) — C++ `RegenerateAll` body past
its timer test (`Player.cpp:2315-2325`). P-REG-4:
the health gate wraps health plus nested rage;
energy and mana always run, in that order. The mana
arm reads the five-second state as the step left it
(the countdown runs first, P-REG-1), so a timer
expiring on this diff already pays the full rate. -/
def regenerateAll (s : PlayerRegenState) :
    PlayerRegenState :=
  let polymorphed : Bool := isPolymorphed s.polyHolders
  let pair : Rat × Rat :=
    manaRegenPair
      (regenMpPerSpirit s.classId s.spirit) s.effects
  let manaAdd : Rat :=
    manaTickAdd (underLastManaUse s.fiveSecTimerMs)
      pair.1 pair.2 s.rates
  let healthRage : PlayerRegenState :=
    if healthGate s.inCombat
        (hasAuraType s.effects auraModRegenDuringCombat)
        (hasAuraType s.effects
          auraModHealthRegenInCombat)
        polymorphed then
      let healed : Nat × Rat :=
        regenerateHealthStep s.health s.maxHealth
          s.carryHealthRegen polymorphed s.inCombat
          s.standState
          (regenHpPerSpirit s.classId s.spirit)
          s.effects s.rates
      let afterHealth : PlayerRegenState :=
        { s with
          health := healed.1
          carryHealthRegen := healed.2 }
      if rageGate s.inCombat
          (hasAuraType s.effects auraInterruptRegen)
          then
        { afterHealth with
          rage := regeneratePower powerRage s.rage
            s.maxRage manaAdd s.effects s.rates }
      else afterHealth
    else s
  { healthRage with
    energy := regeneratePower powerEnergy s.energy
      s.maxEnergy manaAdd s.effects s.rates
    mana := regeneratePower powerMana s.mana s.maxMana
      manaAdd s.effects s.rates }

/-- One per-player gate step (Rust
`update_player_regen`, `regen.rs:161-179`, driven per
player from `update_players`, `:83-91`) — C++
`Player::Update` regen arm (`Player.cpp:1116` calls
`Unit::Update` first, alive branch at `:1236-1245`).
Returns the new state and whether regen fired.

* P-REG-1 order: the five-second countdown runs
  first (Rust `:167`; C++ inside `Unit::Update`,
  `Unit.cpp:229-248`), before the alive gate, so even
  a dead player's countdown advances. Rust computes
  the polymorph verdict before fetching the player
  (`:162-163`); it is a pure read with no observable
  order, taken here inside `regenerateAll`.
* P-REG-3 dead arm: not alive zeroes the regen timer
  and regens nothing (Rust `:168-171`; C++
  `Player.cpp:1242-1245`).
* P-REG-2 gate: the signed timer takes the shared
  `Timer.tickInt` decrement (Rust saturating `i32`
  subtract, `:172-173`; C++ `m_regenTimer -=
  update_diff`, `:1238`), fires via `regenFired`, and
  rearms via `rearmRegen` after the regen runs (Rust
  `:177-178`; C++ `:2326`, inside `RegenerateAll`).
  A fresh timer of 0 therefore fires on the first
  living step. -/
def playerRegenStep (s : PlayerRegenState)
    (diff : Nat) : PlayerRegenState × Bool :=
  let counted : Nat × Nat :=
    fiveSecClear s.fiveSecTimerMs s.fiveSecSpell diff
  let ticked : PlayerRegenState :=
    { s with
      fiveSecTimerMs := counted.1
      fiveSecSpell := counted.2 }
  if !ticked.alive then
    ({ ticked with regenTimerMs := 0 }, false)
  else
    let after : Int :=
      Timer.tickInt ticked.regenTimerMs diff
    if regenFired after then
      ({ regenerateAll ticked with
          regenTimerMs := rearmRegen after }, true)
    else
      ({ ticked with regenTimerMs := after }, false)

end TickSteps

/-! ## Creature stub

The out-of-combat creature third-regen (C-REG-1/2/6)
with its four divergences recorded as unapplied C++
contrasts (EXC-REG-6..9). The stub shares only the
unsigned countdown (`Timer.tickNat`) with the player
loop (JEF-458 verdict). -/

section CreatureStub

/-- Rust creature regen period (Rust `REGEN_TIME_MS`,
`ai.rs:63`, commented as the `REGEN_TIME_CREATURE_FULL`
fallback). C-REG-1.

EXC-REG-6 (named here and at `creatureRegenStep`):
C++ ticks creature regen every
`REGEN_TIME_CREATURE_FULL = 5000` (`UnitDefines.h:66`,
reset at `Creature.cpp:1009`) from an initial 200
(`Creature.cpp:198`); Rust resets to 1000 from an
initial 1000 (`ai.rs:898`, `:2343`). Same max/3
formula, five times the cadence. -/
def creatureRegenTimeRustMs : Nat := 1000

/-- EXC-REG-6 record: the C++ creature period
(`UnitDefines.h:66`). -/
def excReg6CppCreatureRegenTimeMs : Nat := 5000

/-- EXC-REG-6 record: the C++ initial creature timer
(`Creature.cpp:198`); Rust seeds `REGEN_TIME_MS`
itself (`ai.rs:898`). -/
def excReg6CppCreatureRegenInitMs : Nat := 200

/-- NEW atom (JEF-458 verdict): the creature rearm
(Rust `regen_timer_ms = REGEN_TIME_MS`, `ai.rs:2343`)
— C++ reset shape at `Creature.cpp:1009` under the
EXC-REG-6 period split. A flat reset: unlike
`rearmRegen`, any overshoot past zero is discarded. -/
def creatureRearm (_timerAfter : Nat) : Nat :=
  creatureRegenTimeRustMs

/-- C++ no-automatic-regen static flag
`CREATURE_STATIC_FLAG_NO_AUTOMATIC_REGEN = 0x400`
(`CreatureDefines.h:109`). Record for EXC-REG-9; no
Rust body reads it on the regen path. -/
def creatureStaticFlagNoAutomaticRegen : Nat :=
  0x0000_0400

/-- Everything the creature stub step reads or writes
(Rust `CreatureAi` timer at `ai.rs:140`, unit health
and mana fields at `ai.rs:2349-2362`). -/
structure CreatureRegenState where
  /-- Unsigned regen countdown (`regen_timer_ms`,
  seeded `REGEN_TIME_MS`). -/
  timerMs : Nat
  /-- AI in-combat flag. -/
  inCombat : Bool
  /-- Current / max health. -/
  health : Nat
  /-- Max health. -/
  maxHealth : Nat
  /-- Current / max mana (power 0 fields). -/
  mana : Nat
  /-- Max mana. -/
  maxMana : Nat
deriving DecidableEq

/-- C-REG-1 call-site routing (Rust `update_ai`,
`ai.rs:2107-2122`): pets regenerate (then run pet AI),
totems skip regen entirely for the totem AI subset,
and Null-AI creatures return before regen; only the
remaining creature path regenerates. A creature with
no AI record then no-ops inside the step itself
(`ai.rs:2333-2335`). The hidden-visibility early
return above these arms (`ai.rs:2099-2104`) stays
caller-side.

EXC-REG-9 totem arm (named here): C++ totems
regenerate, because `Totem::Update` runs
`Creature::Update` (`Totem.cpp:66-82`), whose alive
arm calls `RegenerateAll` (`Creature.cpp:967`). -/
def creatureRegenCalled (isPet isTotem kindNull :
    Bool) : Bool :=
  isPet ∨ (!isTotem ∧ !kindNull)

/-- C-REG-2 third-regen store (Rust `ai.rs:2351-
2362`) — C++ uncontrolled arms (`Creature.cpp:1032`,
`:1067`): below max, gain a third of max (truncating
integer division), capped at max. At or above max the
value passes through. -/
def creatureThirdApply (cur max : Nat) : Nat :=
  if cur < max then min (cur + max / 3) max else cur

/-- One creature regen step (Rust
`regenerate_creature`, `ai.rs:2331-2363`) — C++
`Creature::RegenerateAll` (`Creature.cpp:997-1010`)
with its health and mana arms (`:1012-1072`).
Returns the new state and whether the thirds paid.

* C-REG-1/6: Rust counts the `u32` timer down with
  `saturating_sub` (the shared `Timer.tickNat`,
  `ai.rs:2339`), holds while positive, and resets to
  1000 on fire (EXC-REG-6 at
  `creatureRegenTimeRustMs`). C++ counts a signed
  timer on every update (`Creature.cpp:999-1002`).
* C-REG-6 health half matches: in combat Rust
  returns before any countdown (`ai.rs:2336-2338`,
  timer frozen) and C++ skips the health arm
  (`Creature.cpp:1004-1005`) — same health outcome,
  different timer phase afterwards.
* C-REG-2: out of combat both pay max/3 health and
  mana for an uncontrolled creature.
* EXC-REG-7 (named here): the in-combat early return
  also drops C++ combat/controlled mana regen
  (`Creature.cpp:1026-1030` over the cached rate from
  `StatSystem.cpp:799-809`; contrast
  `excReg7CppCombatManaAdd`). Rust creatures gain no
  mana in combat at all.
* EXC-REG-8 (named here): controlled (player-owned)
  creatures take the same max/3 here, where C++ pays
  spirit-based health and the cached mana rate
  (`Creature.cpp:1051-1063`, `:1026-1030`; contrasts
  below). Pets reach this step, so pet regen is the
  uncontrolled formula in Rust.
* EXC-REG-9 (named here): no `IsRegeneratingHealth/
  Mana` flag gates exist (C++ `Creature.h:474-475`,
  cleared by the no-automatic-regen static flag at
  `Creature.cpp:527-536`; checked at `:1014`,
  `:1039`), and no evade arm forces health regen
  through combat (C++ `skipCombatCheck` from
  `Creature.cpp:967` into `:1004`). The totem split
  sits at `creatureRegenCalled`.

C++ `Creature.cpp:1070` compares the unsigned health
gain against 0 from below; that check is dead and
changes nothing. -/
def creatureRegenStep (s : CreatureRegenState)
    (diff : Nat) : CreatureRegenState × Bool :=
  if s.inCombat then (s, false)
  else
    let after : Nat := Timer.tickNat s.timerMs diff
    if Timer.readyNat after then
      ({ timerMs := creatureRearm after
         inCombat := s.inCombat
         health := creatureThirdApply s.health
           s.maxHealth
         maxHealth := s.maxHealth
         mana := creatureThirdApply s.mana s.maxMana
         maxMana := s.maxMana }, true)
    else
      ({ s with timerMs := after }, false)

/-- EXC-REG-7 helper (unapplied): C++
`round_float_chance` (`Util.h:142-149`) with the
chance draw made explicit. `roll` ranges over
`[0, 100)` like `roll_chance_f`: a nonzero fraction
rounds up exactly when `roll < fraction * 100`
(strict, the combat seam's roll shape). Only the
creature combat-mana contrast consumes it. -/
def excReg7RoundFloatChance (value roll : Rat) : Nat :=
  let whole : Int := Timer.ratFloor value
  let frac : Rat := value - (whole : Rat)
  if frac ≠ 0 ∧ roll < frac * 100 then (whole + 1).toNat
  else whole.toNat

/-- EXC-REG-7 contrast (unapplied): the cached C++
creature mana rate `m_manaRegen`
(`StatSystem.cpp:799-809`): spirit regen through the
percent product, plus MP5 fifths, plus
`0.6 * sqrt(intellect) / 5` with intellect floored at
1, all scaled by the mana rate and by 5 (per 5-second
tick). `sqrtIntellect` is that square root as an
input; intellect itself has no Rust reader in scope
and drops out of the modeled stub. -/
def excReg7CppManaRegen (mpPerSpirit pctMult : Rat)
    (mp5Sum : Int) (sqrtIntellect manaRate : Rat) :
    Rat :=
  (mpPerSpirit * pctMult + (mp5Sum : Rat) / 5
    + (3 / 5 : Rat) * sqrtIntellect / 5) * manaRate * 5

/-- EXC-REG-7/8 contrast (unapplied): C++ creature
mana gain for one fired tick (`Creature.cpp:1012-
1035`, flag gate aside): in combat or player-
controlled, the chance-rounded cached rate, and only
outside the five-second rule; otherwise the
uncontrolled max/3 that `creatureThirdApply` models.
The `ModifyPower` cap applies at the C++ store. -/
def excReg7CppCombatManaAdd (inCombat controlled
    underFiveSec : Bool) (manaRegen roll : Rat)
    (maxMana : Nat) : Nat :=
  if inCombat ∨ controlled then
    if underFiveSec then 0
    else excReg7RoundFloatChance manaRegen roll
  else maxMana / 3

/-- EXC-REG-8 contrast (unapplied): C++ controlled
creature health gain for one fired tick
(`Creature.cpp:1037-1072`, flag gate aside):
polymorphed pays max/10 in integer division;
otherwise the spirit value times the health rate
truncates first and only then quadruples (the
comment says the timer ticks every 4 seconds, under
the 5000 ms EXC-REG-6 period). Uncontrolled
creatures take max/3, as modeled. -/
def excReg8CppControlledHealthAdd (polymorphed : Bool)
    (maxHealth : Nat) (hpPerSpirit healthRate : Rat) :
    Nat :=
  if polymorphed then maxHealth / 10
  else
    (truncRatToInt (hpPerSpirit * healthRate)).toNat * 4

end CreatureStub

end AzerothSpec.Regen
