/-
Derived stats shared core — Lean 4 model (JEF-333, slice 2).

Family verdict (JEF-443): SHARED CORE + 3 FAMILY SUBMODELS
(one model insufficient). This file is the shared core:
the 4-register modifier group and its total formula, the
percent-register update, the stat-aura routing and display
halves, the unsigned stat read, the health/power modifier
sums, and the trunc/clamp atoms the families share.
`AzerothSpec.PlayerStats` (P-DRV-6..18),
`AzerothSpec.CreatureStats` (P-DRV-19..21 plus pet arms),
and `AzerothSpec.Mitigation` (P-DRV-22..27 plus the
expectation operator over the CBT-9 table) import this
file. Pins here: P-DRV-1..5.

Pins: `agent-docs/spec-mapping.md` (reqs P-DRV-1..27). VMaNGOS
C++ is Tier 1 truth; definitions model the RUST behavior
branch-for-branch, and divergences stay named exceptions
(EXC-DRV-1..32) at the exact definitions they touch.

Rust sources: `vmangos-rs/crates/mangos-entities/src/
unit.rs` (registers, totals, modifier sums),
`vmangos-rs/crates/mangos-map/src/spells/aura.rs`
(stat-aura routing, display halves, health-energy
adjustments), `vmangos-rs/crates/mangos-entities/src/
player.rs` (display load seed).
C++ oracle: `vmangos/src/shared/Util.h`,
`vmangos/src/game/Objects/Unit.cpp` / `Unit.h`,
`vmangos/src/game/Spells/SpellAuras.cpp`,
`vmangos/src/game/Objects/Player.h` / `Player.cpp`
(exact lines per definition).

Idealizations, uniform across the derived-stats family
(XP precedent):

* `u32` counts, levels, and field words are unbounded
  `Nat`; signed values are `Int`. The definitions agree
  wherever the fixed-width arithmetic does not overflow,
  in particular on every 1.12.1 level/stat/damage range.
  The one modeled saturation is the Rust float-to-`i16`
  AP-field cast in `PlayerStats` (Rust `as` saturates);
  the `u32` stat word reaches `statRead` already
  extracted, so its huge-read-back shape is the input.
* `f32` values are exact `Rat`. Decimal constants take
  their exact decimal value (`-99.99 = -9999/100`,
  `0.1 = 1/10`, `8.5 = 17/2`, `0.7 = 7/10`); binary
  rounding is not modeled (the DRT tolerance absorbs it,
  XP IDEAL precedent). Float-to-int casts truncate
  toward zero; float-to-`u32` casts saturate negatives
  to `0` (Rust `as` semantics).
* Aura sums, item rows, class-level rows, levels, and
  spell-knowledge flags are explicit extraction inputs,
  as in `AzerothSpec.Combat`. Neither side has a separate
  talent register in the stat pipeline (JEF-443):
  talents arrive as auras/spellmods, so the talent
  explicit input is the spellmod/talent-driven aura
  amounts inside those sums. Aura content and lifecycle
  stay with the AUR seam; CBT-8/9/10/11/15 formulas are
  reused by reference in `Mitigation`, never re-pinned.
* Stochastic rounding (`ditheru`) and range rolls stay
  out: mitigation returns exact fractions and the DRT
  compares through the real Rust dither.

EXC-DRV-26 is CLOSED (JEF-455): its preserve arm
(`preservePercentTrunc` below, with the min-1 floor)
and its three special arms (spell 23782 heal,
aura 133 kill-at-1, the dead-unit power gate, all
below) share the `apply_health_energy_adjustments` /
`remove_health_energy_adjustments` surface.
-/

namespace AzerothSpec.DerivedCore

/-- `MAX_STATS` (Rust `unit.rs:138`; C++ `MAX_STATS`). -/
def maxStats : Nat := 5

/-- `STAT_STRENGTH` (Rust `unit.rs:140`). -/
def statStrength : Nat := 0

/-- `STAT_AGILITY` (Rust `unit.rs:142`). -/
def statAgility : Nat := 1

/-- `STAT_STAMINA` (Rust `unit.rs:144`). -/
def statStamina : Nat := 2

/-- `STAT_INTELLECT` (Rust `unit.rs:146`). -/
def statIntellect : Nat := 3

/-- `STAT_SPIRIT` (Rust `unit.rs:148`). -/
def statSpirit : Nat := 4

/-- `aura_type::MOD_STAT` (29; Rust dispatch at
`aura.rs:432`). P-DRV-3. -/
def auraModStat : Nat := 29

/-- `aura_type::MOD_PERCENT_STAT` (80; Rust dispatch at
`aura.rs:445`). P-DRV-3. -/
def auraModPercentStat : Nat := 80

/-- `aura_type::MOD_TOTAL_STAT_PERCENTAGE` (137; Rust
dispatch at `aura.rs:456`). P-DRV-3. -/
def auraModTotalStatPercentage : Nat := 137

/-- Health total-value aura id 34 (Rust
`health_modifier_groups`, `unit.rs:749`). -/
def auraModIncreaseHealth : Nat := 34

/-- Power total-value aura id 35 (Rust
`power_modifier_groups`, `unit.rs:769`). -/
def auraModIncreaseEnergy : Nat := 35

/-- Power total-pct aura id 132 (Rust `unit.rs:770`). -/
def auraModIncreaseEnergyPercent : Nat := 132

/-- Health total-pct aura id 133 (Rust `unit.rs:750`). -/
def auraModIncreaseHealthPercent : Nat := 133

/-- Floor of a rational (`q.den` is always positive, so
`Int` division floors). Same definition as
`AzerothSpec.HonorCore.floorRatToInt`, kept core-local
so the core depends on no other seam. -/
def floorRatToInt (q : Rat) : Int :=
  q.num / (q.den : Int)

/-- The Rust `f32 as i32` / C++ `int32(...)` truncating
cast: truncate toward zero. On negative `q` the floor is
one lower than the truncation, hence the sign split. -/
def truncRatToInt (q : Rat) : Int :=
  if q ≥ 0 then floorRatToInt q else -floorRatToInt (-q)

/-- The Rust `f32 as u32` cast on the values that reach
it here: truncate toward zero, negatives saturate to 0.
On non-negative `q` this is the floor. -/
def truncRatToNat (q : Rat) : Nat :=
  (floorRatToInt q).toNat

/-- `Rat` clamp to `[lo, hi]` (Rust `f32::clamp` on the
finite values that reach it here). -/
def clampRat (lo hi q : Rat) : Rat :=
  min (max q lo) hi

/-- Rust `f32::round` (half away from zero) as a `Nat`
for the non-negative creature-create inputs (Rust
`round_u32`, `creature.rs:1123-1125`; negatives saturate
to 0 under the `as u32` cast). -/
def roundRatToNat (q : Rat) : Nat :=
  if q ≥ 0 then (floorRatToInt (q + 1 / 2)).toNat else 0

/-- P-DRV-1 percent register update: `-100` is rewritten
to `-99.99`, then the register scales by `(100 + v)/100`
on apply or by its inverse on remove (Rust
`apply_percent_mod_float_var`, `unit.rs:281-289`; C++
`ApplyPercentModFloatVar`, `Util.h:167-172` — EXACT).
The rewrite keeps the remove divisor nonzero; any other
`val = -100` shape cannot occur because the test is on
the incoming value on both sides. -/
def applyPercentModFloatVar (var val : Rat) (apply : Bool) :
    Rat :=
  let v : Rat := if val = -100 then -9999 / 100 else val
  if apply then var * (100 + v) / 100
  else var * 100 / (100 + v)

/-- One 4-register modifier group (Rust `StatModGroup`,
`unit.rs:251-267`; C++ `m_auraModifiersGroup` unit-mod
row: BASE_VALUE / BASE_PCT / TOTAL_VALUE / TOTAL_PCT). -/
structure StatModGroup where
  baseValue : Rat
  basePct : Rat
  totalValue : Rat
  totalPct : Rat
deriving DecidableEq

/-- The identity group (Rust `StatModGroup::default`,
`unit.rs:259-267`: values 0, percents 1). -/
def statModGroupDefault : StatModGroup :=
  ⟨0, 1, 0, 1⟩

/-- Which register a modifier targets (Rust
`StatModKind`, `unit.rs:269-277`). -/
inductive StatModKind where
  | baseValue
  | basePct
  | totalValue
  | totalPct
deriving DecidableEq

/-- One register write (Rust `handle_stat_modifier`,
`unit.rs:824-838`): value registers add on apply and
subtract on remove; percent registers go through
`applyPercentModFloatVar`. -/
def handleStatModifier (g : StatModGroup) (kind : StatModKind)
    (amount : Rat) (apply : Bool) : StatModGroup :=
  match kind with
  | .baseValue =>
    { g with baseValue :=
      g.baseValue + (if apply then amount else -amount) }
  | .totalValue =>
    { g with totalValue :=
      g.totalValue + (if apply then amount else -amount) }
  | .basePct =>
    { g with basePct :=
      applyPercentModFloatVar g.basePct amount apply }
  | .totalPct =>
    { g with totalPct :=
      applyPercentModFloatVar g.totalPct amount apply }

/-- P-DRV-2 stat composition:
`((create + itemBase + baseValue) * basePct + totalValue)
* totalPct`, and `0` when `totalPct ≤ 0` (Rust
`total_stat_value`, `unit.rs:842-852`; C++
`GetTotalStatValue`, `Unit.cpp:7990-8004` — EXACT modulo
input mapping). EXC-DRV-31 (structural, named here):
the C++ BASE_VALUE register is the shared item+aura
base channel, while Rust feeds items through the
`itemBase` parameter and its `baseValue` register has
zero writers — this definition pins `itemBase` as THE
base channel and keeps the dead register in the formula
exactly as Rust computes it. -/
def totalStatValue (create itemBase : Rat) (g : StatModGroup) :
    Rat :=
  if g.totalPct ≤ 0 then 0
  else ((create + itemBase + g.baseValue) * g.basePct
    + g.totalValue) * g.totalPct

/-- P-DRV-5 unsigned stat read: the stored `u32` word as
a float (Rust `stat`, `unit.rs:802-808`; C++ `GetStat`,
`Unit.h:390` — EXACT). A negative stat written through a
raw setter therefore reads back huge (`2^32 + value`);
that shape is the extraction input `word` here, and the
model agrees with both sides on every word. -/
def statRead (word : Nat) : Rat :=
  (word : Rat)

/-- Misc-value stat selection: negative misc matches
every stat (Rust `stat_matches`, `aura.rs:382-387`). -/
def statMatches (miscValue : Int) (stat : Nat) : Bool :=
  miscValue < 0 || miscValue = (stat : Int)

/-- The register a stat aura writes, if any (Rust
`apply_stat_aura_mod` dispatch, `aura.rs:423-514`;
C++ `HandleAuraModStat` `SpellAuras.cpp:4507-4566`,
`HandleModPercentStat` `:4568-4585`,
`HandleModTotalPercentStat` `:4616-4644`). P-DRV-3. -/
def statAuraKind (auraType : Nat) : Option StatModKind :=
  if auraType = auraModStat then some .totalValue
  else if auraType = auraModPercentStat then some .basePct
  else if auraType = auraModTotalStatPercentage then
    some .totalPct
  else none

/-- P-DRV-3 routing gate for one stat: aura 29 takes
misc `-2..4`, aura 80 is players-only with misc
`-1..4`, aura 137 takes misc `-1..4`; inside the range
the misc must match the stat (Rust `aura.rs:431-468` —
EXACT incl. ranges and the players-only gate).
EXC-DRV-27 CLOSED by the DRV-27 fix (was: the C++
Scorpid Sting 19486 override-class-script branch
deferred, no input to this gate able to express it;
now the branch lives at the Rust add/remove call
sites and is modeled at `scorpidTalentPct`,
`scorpidStaminaCut`, `scorpidStingTriggers`, and
`scorpidUnstingStrips` below — this gate itself is
unchanged, the branch is a parallel side effect). -/
def statAuraApplies (auraType : Nat) (miscValue : Int)
    (isPlayer : Bool) (stat : Nat) : Bool :=
  let inRange : Bool :=
    if auraType = auraModStat then
      -2 ≤ miscValue && miscValue ≤ 4
    else if auraType = auraModPercentStat then
      isPlayer && -1 ≤ miscValue && miscValue ≤ 4
    else if auraType = auraModTotalStatPercentage then
      -1 ≤ miscValue && miscValue ≤ 4
    else false
  inRange && statMatches miscValue stat

/-- One stat-aura register write: the routed
`handleStatModifier` when the gate passes, else the
group unchanged (Rust `apply_stat_aura_mod` register
half, `aura.rs:423-514`). P-DRV-3; EXC-DRV-27 rides at
`statAuraApplies`. -/
def applyStatAuraToGroup (g : StatModGroup) (auraType : Nat)
    (miscValue : Int) (isPlayer : Bool) (stat : Nat)
    (amount : Rat) (apply : Bool) : StatModGroup :=
  if statAuraApplies auraType miscValue isPlayer stat then
    match statAuraKind auraType with
    | some kind => handleStatModifier g kind amount apply
    | none => g
  else g

/-- How a stat aura touches the player display halves:
29 adds to the sign-picked half, 137 percent-scales both
halves, 80 touches neither (Rust `aura.rs:432-468`;
the asymmetry is EXACT against the C++ handlers).
P-DRV-3/P-DRV-4. -/
inductive DisplayEffect where
  | none
  | buff
  | percentBuff
deriving DecidableEq

/-- Display routing by aura id (player victims only;
callers gate on `isPlayer` as Rust does). P-DRV-3. -/
def statAuraDisplay (auraType : Nat) : DisplayEffect :=
  if auraType = auraModStat then .buff
  else if auraType = auraModTotalStatPercentage then .percentBuff
  else .none

/-- Improved Scorpid Sting talent-rank map (Rust
`scorpid_sting_trigger`, `spells/aura.rs`; C++
`SpellAuras.cpp:4531-4542`): the caster's first
override-class-scripts misc in 2388/2389/2390 selects
10/20/30 pct; anything else selects 0 (no ranked
talent). The first-match scan over the live holders
is a map-layer extraction; this definition is the
pure per-misc map. P-DRV-3; EXC-DRV-27 CLOSED. -/
def scorpidTalentPct (misc : Int) : Nat :=
  if misc = 2388 then 10
  else if misc = 2389 then 20
  else if misc = 2390 then 30
  else 0

/-- Improved Scorpid Sting stamina cut: `amount * pct /
100` with C++/Rust truncate-toward-zero division
(`SpellAuras.cpp:4532/4536/4540`; Rust i32 `/`), via
the magnitude form (exact: truncation is symmetric in
the sign). P-DRV-3; EXC-DRV-27 CLOSED. -/
def scorpidStaminaCut (amount : Int) (pct : Nat) : Int :=
  let mag : Nat := amount.natAbs * pct / 100
  if amount < 0 then -(mag : Int) else (mag : Int)

/-- Improved Scorpid Sting trigger gate (Rust
`scorpid_sting_trigger`, `spells/aura.rs`;
`SpellAuras.cpp:4518-4548`): the sting-family mask
bit (`CF_HUNTER_SCORPID_STING`, bit 15 = 32768,
`SpellClassMask.h:256` — mask only, no family-name
check) with a strength misc (`STAT_STRENGTH = 0`)
and a nonzero ranked cut casts 19486.
`familyFlags` is the entry word; the landed-holder
and eviction arms are map-layer extractions. The
cut conjunct is the `:4547` zero guard: a missing
talent, a zero amount, or a truncation to zero all
cut 0 and skip the cast. P-DRV-3; EXC-DRV-27
CLOSED. -/
def scorpidStingTriggers (familyFlags : Nat) (miscValue : Int)
    (talentPct : Nat) (amount : Int) : Bool :=
  familyFlags &&& 32768 != 0 && miscValue = 0
    && scorpidStaminaCut amount talentPct != 0

/-- Improved Scorpid Sting unsting strip predicate
(Rust remove funnel, `spells/aura.rs`;
`SpellAuras.cpp:4551-4552`): removing a
sting-family strength leg strips 19486 spell-wide —
the C++ `except` arg is the sting holder itself,
which never matches a 19486 holder
(`Unit.cpp:3914-3927`), so the plain spell-wide
removal is the exact port. P-DRV-3; EXC-DRV-27
CLOSED. -/
def scorpidUnstingStrips (familyFlags : Nat)
    (miscValue : Int) : Bool :=
  familyFlags &&& 32768 != 0 && miscValue = 0

/-- P-DRV-4 flat display half: a positive amount lands
in the positive half, anything else (including `0`) in
the negative half; apply adds, remove subtracts (Rust
`apply_stat_buff_mod`, `aura.rs:353-364`; C++
`ApplyStatBuffMod`, `Player.h:1538` — EXACT). The load
seed is the item split in `PlayerStats`
(`player.rs:1883-1891`; C++ per-item apply
`Player.cpp:6989-7006`). -/
def applyStatBuffMod (pos neg amount : Rat) (apply : Bool) :
    Rat × Rat :=
  let delta : Rat := if apply then amount else -amount
  if amount > 0 then (pos + delta, neg) else (pos, neg + delta)

/-- P-DRV-4 percent display halves: BOTH halves scale
through the percent register update (Rust
`apply_stat_percent_buff_mod`, `aura.rs:367-379`; C++
`ApplyStatPercentBuffMod`, `Player.h:1539-1543` —
EXACT). -/
def applyStatPercentBuffMod (pos neg amount : Rat)
    (apply : Bool) : Rat × Rat :=
  (applyPercentModFloatVar pos amount apply,
    applyPercentModFloatVar neg amount apply)

/-- P-DRV-9 resist display halves: the aura amount lands
on the amount-signed half (positive amounts grow the
positive half, non-positive amounts the negative half);
apply adds, remove subtracts (Rust
`apply_resistance_buff_mod`, `aura.rs:397-408`, via the
dispatch arm `:591-598` and route `:356-358`; C++
`ApplyResistanceBuffModsMod`, `Player.h:1548` — EXACT at
identity: the oracle writes the total-resist `change`,
which equals the aura amount with no interacting pct/base
production). All three oracle handlers (flat 22, pct 101,
exclusive 143) share this shape
(`SpellAuras.cpp:4415/:4436/:4469`, half by `m_amount >
0`, net `field += change` through
`ApplyModSignedFloatValue`, `Object.cpp:1217-1221`). -/
def applyResistBuffMod (pos neg amount : Rat) (apply : Bool) :
    Rat × Rat :=
  let delta : Rat := if apply then amount else -amount
  if amount > 0 then (pos + delta, neg) else (pos, neg + delta)

/-- P-DRV-9 resist display zero state: both halves read
zero at materialize (Rust load-only seed gate,
`player.rs:2121-2126`; C++ `InitStatsForLevel`,
`Player.cpp:3382-3389` — EXACT). The aura handlers adjust
the halves incrementally afterwards, so recomputes never
re-zero under live auras. -/
def resistBuffModsZero : Rat × Rat := (0, 0)

/-- One active aura effect amount for the modifier sums
(extraction input: aura id, misc value, signed amount;
Rust holder effects at `unit.rs:746-754,760-768`). -/
structure AuraAmount where
  auraType : Nat
  miscValue : Int
  amount : Int
deriving DecidableEq

/-- Health modifier totals: total value sums aura 34,
total pct multiplies `(100 + a)/100` per aura 133; the
base-pct register has no 1.12 source and stays `1`
(Rust `health_modifier_groups`, `unit.rs:743-755`).
Feeds P-DRV-10/P-DRV-20. -/
def healthModifierGroups (effects : List AuraAmount) :
    Rat × Rat :=
  effects.foldl
    (fun acc e =>
      if e.auraType = auraModIncreaseHealth then
        (acc.1 + (e.amount : Rat), acc.2)
      else if e.auraType = auraModIncreaseHealthPercent then
        (acc.1, acc.2 * (100 + (e.amount : Rat)) / 100)
      else acc)
    (0, 1)

/-- Power modifier totals for one power: only effects
whose misc equals the power count; total value sums
aura 35, total pct multiplies per aura 132 (Rust
`power_modifier_groups`, `unit.rs:761-775`). Feeds
P-DRV-10/P-DRV-20. -/
def powerModifierGroups (effects : List AuraAmount)
    (power : Nat) : Rat × Rat :=
  effects.foldl
    (fun acc e =>
      if e.miscValue ≠ (power : Int) then acc
      else if e.auraType = auraModIncreaseEnergy then
        (acc.1 + (e.amount : Rat), acc.2)
      else if e.auraType = auraModIncreaseEnergyPercent then
        (acc.1, acc.2 * (100 + (e.amount : Rat)) / 100)
      else acc)
    (0, 1)

/-- Percent-preserving current-health rescale on a
health-percent aura landing or removal: truncating
`newMax * (oldHp / oldMax)` with the `SetHealthPercent`
min-1 floor (positive `oldHp` collapsing to `0` keeps
`1`; Rust `apply_health_energy_adjustments` /
`remove_health_energy_adjustments` percent arms,
`aura.rs:1381-1395/:1519-1533`; C++
`Unit.cpp:8232-8238`). EXC-DRV-26 CLOSED (JEF-455). The
`set_health` max clamp stays out (as before): this is
the value passed to it. A zero `oldMax` never reaches
the Rust arm (guarded); here it floors by the `Rat`
division convention (`0 * x = 0`, so positive `oldHp`
gives the pre-clamp `1`, which the clamp takes back to
`0`). -/
def preservePercentTrunc (newMax oldHp oldMax : Rat) : Nat :=
  if oldHp > 0 ∧ truncRatToNat (newMax * (oldHp / oldMax)) = 0 then 1
  else truncRatToNat (newMax * (oldHp / oldMax))

/-- Lifegiving Gem heal on spell 23782 apply: 15% of
the NEW max, truncated (Rust 23782 arm,
`aura.rs:1349-1368`; C++ `dither(max * 0.15)`,
`SpellAuras.cpp:4778` — residual: the oracle dithers,
Rust and this def truncate). Integer math matches the
Rust `u64` computation exactly. EXC-DRV-26 CLOSED
(JEF-455). -/
def lifegivingHeal (newMax : Nat) : Nat :=
  (newMax * 15) / 100

/-- Aura-133 kill-at-1 condition (Rust kill checks,
`aura.rs:1460-1466/:1559-1564`; C++
`SpellAuras.cpp:4831-4832`): the handler kills exactly
when the post-adjust max is 1. The dead-target no-op
lives in the kill callees (`DoKillUnit` /
`kill_unit`), not in this condition. EXC-DRV-26
CLOSED (JEF-455). -/
def healthPctKills (newMax : Nat) : Bool :=
  newMax == 1

/-- Unconditional flat-power adjust shared by the
increase-energy apply/remove arms (Rust flat blocks,
`aura.rs:1423-1442/:1486-1510`; C++
`HandleAuraModIncreaseEnergy`,
`SpellAuras.cpp:4798-4807`, via the gate-free
`ModifyPower`, `Unit.cpp:6372-6395`):
`clamp(cur + delta, 0, max)`. Takes no alive flag —
that IS the model of the dead-unit arm
(`probe_455_dead_power_still_drops`). `delta` is
`+amount` on apply, `-amount` on remove. EXC-DRV-26
CLOSED (JEF-455). -/
def flatPowerAdjust (cur : Nat) (delta : Int) (max : Nat) : Nat :=
  if (cur : Int) + delta ≤ 0 then 0
  else if (max : Int) ≤ (cur : Int) + delta then max
  else ((cur : Int) + delta).toNat

end AzerothSpec.DerivedCore


