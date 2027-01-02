/-
Combat chance formulas — Lean 4 model (JEF-324, slice 2).

Pins: each definition is pinned in its doc comment to the Rust source
and to the C++ parity oracle (VMaNGOS is Tier 1 truth; see
`agent-docs/spec-mapping.md`, reqs CBT-1..CBT-19). This file models the
RUST behavior branch-for-branch. Where Rust and C++ diverge, the
divergence stays a named exception (EXC-CBT-1..EXC-CBT-20) recorded
at the exact definition it touches; nothing is smoothed toward
either side. The one brief-ordered exception is `MagicHit`: the
chance is modeled in C++ integer hundredths (`MagicSpellHitChance`
returns `int32`), not as a Rust `f32` percent round-trip — Rust
truncates to the same hundredths before its roll, so the two agree
up to `f32` rounding and roll granularity (EXC-CBT-16).

Submodels verdict (JEF-336): one pure definition per roll. Every
random draw in Rust/C++ (`urand(0, 9999)`, `irand(0, 10000)`,
`irand(0, 99)`, `frand01() * 100`, `roll_chance_f/i`) becomes an
explicit roll input — `Nat` for the integer rolls, `Rat` in
`[0, 100)` for the continuous percent rolls. Live RNG stays out.
Aura sums, spell-mod sums, skills, and levels arrive as precomputed
`Nat`/`Int` inputs from an extraction layer (the holder scans in
`damage.rs`/`cooldown.rs` and the skill system stay caller-side, as
in `AzerothSpec.Cooldown`). Damage amounts stay out: only their
positivity enters, as a `Bool`, where a Rust call site gates on it.

Rust sources:
* Weapon hit / melee-spell / magic / resist / spell crit:
  `vmangos-rs/crates/mangos-map/src/spells/damage.rs`
  (:468-500 fit gate, :587-622 weapon hit, :2216-2254 resist,
  :2373-2517 magic + melee-spell hit, :2529-2563 spell crit)
* White swing + melee-spell outcome:
  `vmangos-rs/crates/mangos-map/src/ai.rs`
  (:2589-2621 miss, :2625-2732 unit chances, :2871-2970 bands,
  :3161-3304 melee-spell outcome)
* Binary / reflectable / partial-resist table + roll:
  `vmangos-rs/crates/mangos-map/src/spells.rs`
  (:497-621); AoE target ids:
  `vmangos-rs/crates/mangos-spells/src/entry.rs:357-362`
* Reflect + magic dispatch rolls, pushback:
  `vmangos-rs/crates/mangos-map/src/spells/cast.rs`
  (:1334-1366, :2109-2167)
* Per-effect mechanic resist: `spells/immunity.rs`
  (`is_effect_resist`), `spells/effects.rs` (`apply_effects`
  strip), `spells/aura.rs` (`fresh_aura_amounts` build)
* Spell-mod scan + composition:
  `vmangos-rs/crates/mangos-map/src/spells/cooldown.rs:564-681`,
  `vmangos-rs/crates/mangos-spells/src/entry.rs:743-745`
* Standing: `vmangos-rs/crates/mangos-entities/src/unit.rs:918-920`;
  arc: `vmangos-rs/crates/mangos-map/src/procs.rs:2087-2101`

C++ oracle: `Objects/SpellCaster.cpp` (:70-157 levels/skills,
:167-224 hit dispatch, :321-372 melee-spell miss, :375-491
melee-spell outcome, :493-646 magic hit + resist),
`Objects/Unit.cpp` (:1789-1831 resist table, :2206-2414 melee
outcome, :2515-2533 spell block, :2536-2598 partial resist,
:2600-2611 effect resist, :2613-2689 melee miss, :2691-2885
unit chances + spell crit, :5381-5485 IsSpellCrit),
`StatSystem.cpp` (:473-496, :949-968
weapon-based modifier; :116-125 resistances), `Spells/SpellMgr.cpp`
(:3119 AoE, :3141 reflectable, :3173-3226 binary),
`Spells/SpellEntry.h:374-398` (AoE targets), `Spells/Spell.cpp`
(:1714-1721 per-effect strip, :7535-7584 pushback),
`Spells/SpellAuras.cpp:4907` (spell-hit
field writer), `Objects/Unit.h:393` (resistance field read),
`Objects/Unit.cpp:9351-9355` (standing), `Objects/Object.cpp:1803-1828`
(arc). All under `vmangos/src/game/`.

Idealizations, uniform across the file:

* Levels, skills, and aura amounts are unbounded `Nat`/`Int`
  (Rust `u32`/`i32`): no wraparound. The model agrees wherever the
  fixed-width arithmetic does not overflow — in particular on every
  1.12.1 level/skill range.
* `f32` percents are exact `Rat`. Decimal constants take their
  exact decimal value (`0.04 = 1/25`, `0.15 = 3/20`, `0.1 = 1/10`
  for the DoT tenth, and so on); binary rounding is not modeled.
  The `* 100` truncations to hundredths are `trunc100` (truncate
  toward zero), matching Rust `as i32` and C++ `int32(...)` casts.
  Residual `f32` edge effects live under EXC-CBT-16.
* Chance values keep the unit their source keeps: miss/crit/unit
  chances are `Rat` percents, the magic hit chance is `Int`
  hundredths, band widths are `Int` hundredths, the resist factor
  and partial-resist result are `Rat` fractions. Conversions happen
  exactly where Rust/C++ convert, never earlier.
* GUID identity, positions, inventory, and holder collections are
  extraction inputs. In particular the facing test (CBT-18) enters
  as a `fromBehind : Bool`: both implementations decide it with
  `atan2` geometry, which has no exact `Rat` form.

Explicitly OUT of this model: damage amounts and every formula
that consumes them (armor, block value, crit bonus damage, glancing
reduction), live RNG, threat, procs, immunity sets (a single
precomputed immunity `Bool` enters the dispatch order only), the
pushback delay schedule (cast-timer seam), and packet bytes.
Unresolved items U1-U7 from the inventory stay unresolved here and
are named at the definitions they touch.
-/

namespace AzerothSpec.Combat

/-- Spell damage class (Rust `dmg_class`,
`mangos-spells/src/defines.rs:531-535`; C++
`SPELL_DAMAGE_CLASS_*`): `none = 0`, `magic = 1`, `melee = 2`,
`ranged = 3`. -/
inductive DmgClass where
  | none
  | magic
  | melee
  | ranged
deriving DecidableEq

/-- Weapon attack type (C++ `WeaponAttackType`): base (main hand),
off hand, ranged. Only the weapon-fit slot choice consumes it. -/
inductive AttackType where
  | base
  | off
  | ranged
deriving DecidableEq

/-- White-swing outcome (Rust `MeleeOutcome`, `ai.rs:4297-4306`,
plus the evade pre-check at `ai.rs:2877-2887`; C++
`MeleeHitOutcome`, `Objects/Unit.cpp:2206-2414`). C++ also has
`MELEE_HIT_BLOCK_CRIT`, reachable only on the spell-cast path
(U4); Rust has no such outcome and neither does this type. -/
inductive WhiteOutcome where
  | evade
  | miss
  | dodge
  | parry
  | glancing
  | block
  | crit
  | crushing
  | normal
deriving DecidableEq

/-- Spell miss result (Rust `spells.rs:208-219`; C++
`SpellMissInfo`): `none = 0` (hit), `miss = 1`, `resist = 2`,
`dodge = 3`, `parry = 4`, `block = 5`, `evade = 6` (the byte the
Rust dispatch pushes for victims in evade mode, `cast.rs:2101`),
`immune = 7` (the byte the Rust dispatch pushes, `cast.rs:2114`),
`reflect = 11`. -/
inductive SpellMiss where
  | none
  | miss
  | resist
  | dodge
  | parry
  | block
  | immune
  | evade
  | reflect
deriving DecidableEq

/-- `school::NORMAL` (Rust `defines.rs:515`); schools run
`0..6` (normal, holy, fire, nature, frost, shadow, arcane) and
school masks are `1 << school` at every aura-sum call site. -/
def schoolNormal : Nat := 0

/-- `SPELL_ATTR_EX3_ALWAYS_HIT` (Rust `spells.rs:226`; C++
`SpellDefines.h:912`), pin CBT-19. Recorded for extraction: the
model takes the tested bit as a `Bool`. -/
def attrEx3AlwaysHit : Nat := 0x0004_0000

/-- `SPELL_ATTR_NO_ACTIVE_DEFENSE` (Rust `ai.rs:3173`; C++
`SpellDefines.h:798`): cannot be dodged/parried/blocked. -/
def attrNoActiveDefense : Nat := 0x0020_0000

/-- `SPELL_ATTR_EX3_COMPLETELY_BLOCKED` (Rust `ai.rs:3177`; C++
`SpellDefines.h:893`): a block prevents all effects. -/
def attrEx3CompletelyBlocked : Nat := 0x0000_0008

/-- `SPELL_ATTR_EX2_CANT_CRIT` (Rust `effects.rs:1664`, the
`attributes_ex2 & 0x2000_0000` test; C++ `SpellDefines.h:882`). -/
def attrEx2CantCrit : Nat := 0x2000_0000

/-- `SPELL_ATTR_EX3_IGNORE_CASTER_MODIFIERS` (Rust
`cooldown.rs:574`): with it set, `apply_spell_mod` returns the
base untouched — the crit rolls still fire, only the mod is
skipped (JEF-341; see `damageSpellCrit`/`healSpellCrit`). -/
def attrEx3IgnoreCasterModifiers : Nat := 0x2000_0000

/-- `spellmod::CRITICAL_CHANCE = 7` (Rust `defines.rs:379`),
pin CBT-12 op for `rustSpellCritPercent`. -/
def spellmodCriticalChance : Nat := 7

/-- `spellmod::NOT_LOSE_CASTING_TIME = 9` (Rust
`defines.rs:381`), pin CBT-12 op for `pushbackResistChance`. -/
def spellmodNotLoseCastingTime : Nat := 9

/-- `spellmod::RESIST_MISS_CHANCE = 16` (Rust `defines.rs:392`),
pin CBT-12 op for `meleeSpellMiss` and `magicHitChance100`. -/
def spellmodResistMissChance : Nat := 16

/-- Collected spell-mod sums for one op: `total_flat`/`total_pct`
at the end of the `apply_spell_mod` holder scan (Rust
`cooldown.rs:564-680`; C++ `Player::ApplySpellMod`,
`Objects/Player.cpp:22149-22199`), pin CBT-12. The scan itself
(same family name, affect mask, exhausted-mod gate, charge drops)
stays caller-side, as in `AzerothSpec.Cooldown`. Percent effects
contribute nothing on a zero base (`cooldown.rs:629-631`), so a
faithful `totalPct` for the zero-base call in `meleeSpellMiss`
is `0`. Amounts are `i32` in Rust, hence `Int`. -/
structure ModSums where
  totalFlat : Int
  totalPct : Int
deriving DecidableEq

/-- Floor of a rational (same definition as `AzerothSpec.Xp`);
the denominator is always positive. -/
def ratFloor (q : Rat) : Int :=
  q.num / (q.den : Int)

/-- Truncation toward zero: the Rust `as i32` / C++ `int32(...)`
float cast. On non-negative values this is the floor. -/
def ratTrunc (q : Rat) : Int :=
  if q ≥ 0 then ratFloor q else -ratFloor (-q)

/-- Percent to integer hundredths, truncating toward zero: Rust
`(chance * 100.0) as i32` (`ai.rs:2890-2894`, `damage.rs:2448`)
and C++ `int32(chance * 100)` (`Objects/Unit.cpp:2224`,
`Objects/SpellCaster.cpp:389`, :595). The single conversion every
band width and the magic hit chance pass through. -/
def trunc100 (percent : Rat) : Int :=
  ratTrunc (percent * 100)

/-- `Rat` clamp: Rust `f32::clamp` (`ai.rs:2620`,
`damage.rs:2244`, :2517) and the C++ if-chains at the same sites
(`Objects/Unit.cpp:2683-2686`, `Objects/SpellCaster.cpp:367-370`,
:640-643`). -/
def clampRat (lo hi q : Rat) : Rat :=
  max lo (min hi q)

/-- `Int` clamp: Rust `i32::clamp(100, 9900)` (`damage.rs:2449`),
C++ `Objects/SpellCaster.cpp:596-599`; also the glancing band
clamp (`ai.rs:2927`). -/
def clampInt (lo hi n : Int) : Int :=
  max lo (min hi n)

/-- Spell-mod composition (Rust `spell_mod_apply`,
`mangos-spells/src/entry.rs:743-745`; pin CBT-12): flat sums add
to the base, then the percent sum scales the sum —
`base + ((base + flat) * pct / 100 + flat)`. Exact over `Rat`. -/
def spellModApply (base : Rat) (flat pct : Int) : Rat :=
  base + ((base + (flat : Rat)) * (pct : Rat) / 100 + (flat : Rat))

/-- One modded value with the players-only gate of
`apply_spell_mod` (Rust `cooldown.rs:574-576`): a non-player
caster, or a spell with the ignore-caster-modifiers bit, gets the
base value back. C++ applies chance mods only through
`GetSpellModOwner()` (players and their pets), e.g.
`Objects/SpellCaster.cpp:345-346`, :558-561. -/
def moddedValue (isPlayer ignoresCasterMods : Bool) (mods : ModSums)
    (base : Rat) : Rat :=
  if isPlayer && !ignoresCasterMods then
    spellModApply base mods.totalFlat mods.totalPct
  else base

/-- Effective level against a target, C++
`SpellCaster::GetLevelForTarget` (`Objects/SpellCaster.cpp:70-114`),
unit-caster arms: a world boss counts as the target unit's level
plus `bossDiff` (`CONFIG_UINT32_WORLD_BOSS_LEVEL_DIFF`,
`World.cpp:725`, default `3`, clamped to `[1, 255]`); every other
unit counts at its own level. The gameobject arms (chest/trap
level, `GAMEOBJECT_LEVEL`, target-level fallback,
`PLAYER_MAX_LEVEL`) have no Rust unit-level counterpart and stay
extraction-side (U7: a level-0 caster reaches the resist factor's
division). EXC-CBT-2: Rust had no boss arm — every formula read
raw `unit_level` — so faithful extraction passed
`isWorldBoss = false`; JEF-503 lands the victim-side white-miss
arm (boss victim defends at attacker level +3), so `melee_miss`
extraction passes `vicBoss` through; the attacker-side arm (boss
attacker weapon at victim +3, same function) and all other seams
stay `false` (residual). -/
def levelForTarget (isWorldBoss targetIsUnit : Bool)
    (selfLevel targetLevel bossDiff : Nat) : Nat :=
  if isWorldBoss && targetIsUnit then
    min 255 (max 1 (targetLevel + bossDiff))
  else selfLevel

/-- Level difference `victim - caster` over effective levels:
Rust `unit_level(victim) as i32 - unit_level(caster) as i32`
(`damage.rs:2385`, raw levels), C++
`victim->GetLevelForTarget(this) - GetLevelForTarget(victim)`
(`Objects/SpellCaster.cpp:537`). The two disagree exactly when a
world boss is involved (EXC-CBT-2); each side's levels arrive
through `levelForTarget`. -/
def levelDif (victimForTarget casterForTarget : Nat) : Int :=
  (victimForTarget : Int) - (casterForTarget : Int)

/-- Max skill for an effective level: `level * 5` (Rust
`skill_max_for_level`, `ai.rs:2571-2576`; C++
`GetSkillMaxForLevel`, `Objects/SpellCaster.h:320`). EXC-CBT-1
narrowed by the JEF-519/JEF-502 fixes: Rust attacker weapon
skills read the current value (`Player::weapon_skill_value`,
`GetWeaponSkillValue`, `Objects/SpellCaster.cpp:116-140`) and
Rust victim defense reads the current value
(`Map::victim_defense_skill`, `GetDefenseSkillValue`,
`Objects/SpellCaster.cpp:143-157` — player victims read max in
PvP else current, `NO_DEFENSE` creatures read zero, every other
victim reads the boss-aware level maxima through
`GetUnitMeleeSkill`). Avoidance-band maxima (`skillDiff` /
`cappedSkillDiff` over victim max) stay maxed on both sides.
Skill inputs below are precomputed `Int`; faithful Rust
extraction supplies the current arm each definition pins. -/
def skillMaxForLevel (levelForTarget : Nat) : Int :=
  (levelForTarget : Int) * 5

/-- Skill difference `attacker - victim` (C++ `skillDiff` at
`Objects/Unit.cpp:2242`, :2637, :2811 and
`Objects/SpellCaster.cpp:382`): plain subtraction over whichever
skill pair the call site names — weapon vs victim max
(avoidance bands), weapon vs defense (`fullSkillDiff`: miss,
crit, glancing), weapon vs capped defense (`crushDiff`).
The pair is part of each definition's pin; this helper only
fixes the sign. -/
def skillDif (attackerSkill victimSkill : Int) : Int :=
  attackerSkill - victimSkill

/-- Capped skill difference: attacker skill clamped at the
attacker's own max before differencing (C++
`cappedSkillDiff`, `Objects/Unit.cpp:2243`, :2812-2813;
`Objects/SpellCaster.cpp:384-385`). Rust keeps the avoidance
arms collapsed to the uncapped level-max difference (attacker
maxima residual, named not modeled), under which capped and
uncapped agree wherever weapon skill sits at or below max. -/
def cappedSkillDif (attackerMax attackerSkill victimSkill : Int) : Int :=
  min attackerMax attackerSkill - victimSkill

/-- Low-level reduction on a `Rat` percent: creature victims
below level 10 scale by `level / 10` (Rust `ai.rs:2607-2609`,
`damage.rs:2489-2492`; C++ `Objects/Unit.cpp:2649-2650`,
`Objects/SpellCaster.cpp:339-340`). Player victims never scale.
Level is the victim's raw `unit_level`/`GetLevel()` in both. -/
def lowLevelScaleRat (victimIsPlayer : Bool) (victimLevel : Nat)
    (chance : Rat) : Rat :=
  if !victimIsPlayer && victimLevel < 10 then
    chance * (victimLevel : Rat) / 10
  else chance

/-- Low-level reduction on integer hundredths: Rust
`(chance as f32 * victim_level as f32 / 10.0) as i32`
(`ai.rs:2896-2902`, :3255-3261`) and C++ `chance *= level / 10.0f`
on an `int32` (`Objects/Unit.cpp:2281-2282` and twins) both
truncate toward zero after scaling. Kept distinct from
`lowLevelScaleRat` because the truncation point differs. -/
def lowLevelScale100 (victimIsPlayer : Bool) (victimLevel : Nat)
    (chance100 : Int) : Int :=
  if !victimIsPlayer && victimLevel < 10 then
    ratTrunc ((chance100 : Rat) * (victimLevel : Rat) / 10)
  else chance100

/-- CBT-17 standing test: stand state `0` (stand) or `7` (dead)
counts as standing up (Rust `UnitBase::is_standing_up`,
`mangos-entities/src/unit.rs:918-920`; C++ `Unit::IsStandingUp`,
`Objects/Unit.cpp:9351-9355`, `UNIT_STAND_STATE_STAND` or
`UNIT_STAND_STATE_DEAD`). Sitting victims take the zero-miss arm
of `meleeSpellMiss`; the white-swing sitting rules are absent in
Rust (EXC-CBT-3, at `whiteOutcome`). -/
def isStandingUp (standState : Nat) : Bool :=
  standState = 0 || standState = 7

/-- Weapon-fit gate, CBT-1 (Rust `equipped_weapon_fits`,
`damage.rs:472-530`; C++ `Item::IsFitToSpellRequirements`,
`Item.cpp:939-967`, reached for creatures through
`Creature::GetWeaponBasedAuraModifier`, `StatSystem.cpp:949-968`):
fully unrestricted sources pass weaponless; the inventory-type
mask only restricts item-target sources (`targets & 0x10`);
anything else restricted needs a fitting weapon — the equipped
item for players, the virtual item for the attack slot for
creatures (a zero virtual display reads as absent, the C++
`!GetVirtualItemDisplayId` skip). Item fields arrive
precomputed (`CombatGen` selects equipped vs virtual by caster);
`hasItem = false` covers the empty slot, the missing prototype,
and the display-zero virtual item (all `false` in Rust). -/
def equippedWeaponFits (equippedClass : Int)
    (subclassMask inventoryMask targets : Nat) (hasItem : Bool)
    (itemClass : Int) (itemSubclass itemInventoryType : Nat) : Bool :=
  if equippedClass = -1 && subclassMask = 0
      && (inventoryMask = 0 || targets &&& 0x10 = 0) then true
  else if !hasItem then false
  else if equippedClass ≠ -1 && equippedClass ≠ itemClass then false
  else if subclassMask ≠ 0
      && subclassMask &&& (1 <<< itemSubclass) = 0 then false
  else if inventoryMask ≠ 0 && targets &&& 0x10 ≠ 0
      && inventoryMask &&& (1 <<< itemInventoryType) = 0 then false
  else true

/-- One `MOD_HIT_CHANCE` (aura 54) holder effect as the weapon-hit
sums consume it: amount, the source spell's equipped-item class,
and its `equippedWeaponFits` verdict for the swinging slot. -/
structure HitAura where
  amount : Int
  equippedClass : Int
  weaponFits : Bool
deriving DecidableEq

/-- Equipment slot for an attack type: main hand 15, off hand 16,
ranged 17 (Rust `damage.rs:589-591`, :600-601`; C++
`GetWeaponForAttack(attType)`). -/
def attackSlot (attType : AttackType) : Nat :=
  match attType with
  | .base => 15
  | .off => 16
  | .ranged => 17

/-- CBT-1 weapon-based hit chance: sum of `MOD_HIT_CHANCE`
amounts whose source is weapon-independent (equipped class
`< 0`) or fits the attack weapon (Rust `weapon_hit_chance_slot`,
`damage.rs:603-622`, backing `weapon_hit_chance` :587-591 and
`white_swing_hit_chance` :598-601; C++
`GetWeaponBasedAuraModifier`, `StatSystem.cpp:473-496` player,
:949-968 creature). The gate tests only the class: a class `-1`
source with a subclass mask still counts unchecked, in both.
EXC-CBT-20: the C++ creature arm fits against virtual items
(`GetVirtualItem*`); Rust creatures have no virtual-item runtime,
so class-restricted creature sources extract with
`weaponFits = false` and contribute `0` (U3: whether such auras
reach creatures in practice). The result feeds `meleeMissChance`
and `meleeSpellMiss` as their weapon-hit bonus input. -/
def weaponHitChance (auras : List HitAura) : Int :=
  auras.foldl
    (fun acc a => if a.equippedClass ≥ 0 && !a.weaponFits then acc
      else acc + a.amount) 0

/-- CBT-2 white-swing miss chance in percent (Rust
`melee_miss_chance`, `ai.rs`; C++
`Unit::MeleeMissChanceCalc`, `Objects/Unit.cpp:2613-2689`, with the
skill pair through `SpellCaster::GetLevelForTarget`
(`Objects/SpellCaster.cpp:70-114`) and `GetUnitMeleeSkill`
(`Objects/SpellCaster.h:320-322`)).
Base `5` adjusted by the skill difference (player victims
`0.04`/point; creature victims `0.2`/point deep in the red,
`0.1` otherwise), plus the `19` dual-wield penalty, times the
low-level scale, minus the hit bonus — the weapon-fit sum first
loses its first point deep in the red (`diff < -10`, positive
bonus only), then the victim's attacker-melee-hit aura (184)
joins — clamped to `[0, 60]`. `fullSkillDiff` is weapon minus
defense skill (Rust supplies max minus boss-adjusted max on the
victim side, JEF-503; EXC-CBT-1 for the maxima, EXC-CBT-2
narrowed to the attacker-side residual).
`haveOffhand` must already exclude ranged attacks (C++
`attType != RANGED_ATTACK`, :2622; Rust white swings are melee
hands only, and the C++ while-casting suppression of the penalty
is vacuous there because casting units never swing).
EXC-CBT-3 (half): C++ returns `0` against a sitting victim
(:2615-2616); Rust has no standing input here, so neither does
this definition. The compiled-out pre-1.8 dual-wield block
(:2664-2674) is inactive at 1.12.1 on both sides. -/
def meleeMissChance (victimIsPlayer : Bool) (fullSkillDiff : Int)
    (haveOffhand : Bool) (victimLevel : Nat)
    (weaponHitBonus victimAttackerMeleeHit : Int) : Rat :=
  let base : Rat :=
    if victimIsPlayer then 5 - (fullSkillDiff : Rat) * (1 / 25 : Rat)
    else if fullSkillDiff < -10 then
      5 - (fullSkillDiff : Rat) * (1 / 5 : Rat)
    else 5 - (fullSkillDiff : Rat) * (1 / 10 : Rat)
  let penalized : Rat := if haveOffhand then base + 19 else base
  let scaled : Rat :=
    lowLevelScaleRat victimIsPlayer victimLevel penalized
  let bonus0 : Rat := (weaponHitBonus : Rat)
  let bonus1 : Rat :=
    if fullSkillDiff < -10 && bonus0 > 0 then bonus0 - 1 else bonus0
  clampRat 0 60 (scaled - (bonus1 + (victimAttackerMeleeHit : Rat)))

/-- Unit dodge chance in percent (Rust `unit_dodge_chance`,
`ai.rs`; C++ `GetUnitDodgeChance`,
`Objects/Unit.cpp:2691-2708`): `0` while casting or stunned,
else the materialized player field, else `0` for totems, else
`5` plus the creature `MOD_DODGE_PERCENT` (49) aura sum
(floored at `0`; JEF-510 closes EXC-CBT-10 for this arm).
Residuals: `UNIT_STATE_PENDING_STUNNED`
(`UnitDefines.h:421`) has no Rust counterpart (named, not
modeled); the Rust cast-map read is wider than C++
non-melee-cast-or-stunned (any active cast zeroes).
U5: whether the Rust percentage fields are maintained with aura
changes decides how far the player arm tracks C++. -/
def unitDodgeChance (isCasting isStunned isPlayer isTotem : Bool)
    (playerField : Rat) (creatureBonus : Int) : Rat :=
  if isCasting || isStunned then 0
  else if isPlayer then playerField
  else if isTotem then 0
  else max (5 + (creatureBonus : Rat)) 0

/-- Unit parry chance in percent (Rust `unit_parry_chance`,
`ai.rs`; C++ `GetUnitParryChance`,
`Objects/Unit.cpp:2710-2734`): same shape as dodge with the
creature `MOD_PARRY_PERCENT` (47) aura sum (JEF-510 closes
EXC-CBT-10 for this arm; same pending-stun residual). The C++
player arm additionally needs `CanParry()` and a parry weapon,
which in Rust must already be folded into the field/extraction. -/
def unitParryChance (isCasting isStunned isPlayer isTotem : Bool)
    (playerField : Rat) (creatureBonus : Int) : Rat :=
  if isCasting || isStunned then 0
  else if isPlayer then playerField
  else if isTotem then 0
  else max (5 + (creatureBonus : Rat)) 0

/-- Unit block chance in percent (Rust `unit_block_chance`,
`ai.rs`; C++ `GetUnitBlockChance`,
`Objects/Unit.cpp:2736-2775`): `0` while casting or stunned,
`0` for players without the latched shield read, `0` for
totems, else `5` plus the creature `MOD_BLOCK_PERCENT` (51)
aura sum (floored at `0`; JEF-510 closes EXC-CBT-10 for this
arm; same pending-stun residual). The C++ player arm (shield
equipped and unbroken, sheath state, field value) reads the
gated Rust field, so there is no field parameter. -/
def unitBlockChance (isCasting isStunned isPlayer isTotem : Bool)
    (creatureBonus : Int) : Rat :=
  if isCasting || isStunned then 0
  else if isPlayer then 0
  else if isTotem then 0
  else max (5 + (creatureBonus : Rat)) 0

/-- Melee critical chance in percent (Rust `unit_crit_chance`,
`ai.rs`; C++ `GetUnitCriticalChance`,
`Objects/Unit.cpp:2777-2820`): player field or creature `5`
plus the attacker `MOD_CRIT_PERCENT` (52) sum (JEF-342;
`Unit.cpp:2800-2802`, live `total_aura_modifier` on the
creature attacker; the player arm already folds aura 52 into
the materialized field), plus the victim
`MOD_ATTACKER_MELEE_CRIT_CHANCE` (187) flat (JEF-511;
`Unit.cpp:2808`, white BASE/OFF melee arm — the 188 ranged
arm lives on the melee-spell path, JEF-507), plus the skill
adjustment (`0.04`/point against players or uphill, `0.2`
downhill against creatures), floored at `0`. `skillDiff` is
weapon minus current victim defense (JEF-502,
`GetDefenseSkillValue`). EXC-CBT-11 CLOSED for the white arm
(the ranged-field read stays on the melee-spell path,
`rustMeleeSpellCritPercent`). C++ uses the capped difference
in the `0.2` arm (:2815); Rust keeps the uncapped difference
(attacker-maxima residual — the two coincide wherever weapon
skill sits at or below max, named not modeled). -/
def unitCritChance (attackerIsPlayer victimIsPlayer : Bool)
    (playerField : Rat) (skillDiff : Int) (attackerCritBonus victimCritBonus : Int) : Rat :=
  let base : Rat := if attackerIsPlayer then playerField else 5 + (attackerCritBonus : Rat)
  let adj : Rat :=
    if victimIsPlayer || skillDiff > 0 then
      (skillDiff : Rat) * (1 / 25 : Rat)
    else (skillDiff : Rat) * (1 / 5 : Rat)
  max (base + adj + (victimCritBonus : Rat)) 0

/-- Glancing-blow band width in hundredths (Rust `ai.rs:3556-3577`;
C++ `Objects/Unit.cpp:2313-2337`): (player or pet) attackers against
non-player, non-pet, non-totem victims glance `(10 - 2 * skillDiff)`
percent, clamped to `[0, 4000]`. `skillDiff` here is weapon
minus current victim defense on both sides (JEF-502,
`GetDefenseSkillValue`); C++ additionally caps the weapon at its
max (`Objects/Unit.cpp:2324-2330`) — Rust keeps the uncapped
weapon (attacker-maxima residual, named not modeled). JEF-344
ports the pet/totem eligibility gates (Rust `ai.rs`
`attacker_is_pet` / `victim_is_pet` / `victim_is_totem`); the
`attackerIsPet` input is shared with the JEF-513 crushing gate.
C++ additionally gates on non-ranged, non-spell — recorded, not
smoothed. -/
def glancingChance100 (attackerIsPlayer attackerIsPet victimIsPlayer
    victimIsPet victimIsTotem : Bool) (skillDiff : Int) : Int :=
  if (attackerIsPlayer || attackerIsPet)
      && !victimIsPlayer && !victimIsPet && !victimIsTotem then
    clampInt 0 4000 ((10 + (-skillDiff) * 2) * 100)
  else 0

/-- Crushing-blow band width in hundredths (Rust
`ai.rs:melee_swing`; C++ `Objects/Unit.cpp:2383-2410`): a
non-player, non-pet attacker whose `NO_CRUSHING_BLOWS`
(`CREATURE_STATIC_FLAG_2_NO_CRUSHING_BLOWS`,
`CreatureDefines.h:139`) bit is clear crushes at `skillDiff ≥ 15`
for `2` percent per point past a `15` percent floor
(`diff * 200 - 1500`, no upper clamp on either side).
`ALWAYS_CRUSH` (`CREATURE_FLAG_EXTRA_ALWAYS_CRUSH`,
`CreatureDefines.h:171`) forces the crush outright once the roll
reaches the crush position, encoded here as width `10000` (every
roll in `0..9999` wins past the earlier bands). `skillDiff` here
is attacker weapon against capped current victim defense
(weapon minus `min(victimDefense, victimMax)`, JEF-502,
`GetDefenseSkillValue`); C++ differences attacker *max* against
the same cap (`Objects/Unit.cpp:2399-2403`) — Rust keeps the
current weapon (attacker-maxima residual, named not modeled).
EXC-CBT-13 CLOSED by the JEF-513 fix: the port now excludes pets
and honors both flags. Residuals (named, not modeled):
boss-aware attacker maxima (`GetLevelForTarget`,
`SpellCaster.cpp:70-114` — boss attacker vs near-level victims
diverges) and the `!SpellCasted` arm (vacuous on the white
autoattack path). -/
def crushingChance100 (attackerIsPlayer attackerIsPet attackerAlwaysCrush
    attackerNoCrushing : Bool) (skillDiff : Int) : Int :=
  if attackerIsPlayer || attackerIsPet || attackerNoCrushing then 0
  else if attackerAlwaysCrush then 10000
  else if skillDiff ≥ 15 then skillDiff * 200 - 1500
  else 0

/-- Inputs for one white swing's outcome roll (Rust
`melee_swing`, `ai.rs:2871-2965`). Chances are `Rat` percents as
`meleeMissChance`/`unitDodgeChance`/etc. return them;
`skillDiff` is weapon minus victim *max* (dodge/parry/block
bands); `cappedSkillDiff` feeds only the parry adjustment (Rust
extraction passes the max difference, attacker-maxima
residual); `fullSkillDiff` is weapon minus *current* victim
defense (miss/crit inputs are precomputed from it; the glance
band reads it — JEF-502); `crushDiff` is weapon minus capped
current defense (`min(victimDefense, victimMax)` — JEF-502,
attacker-maxima residual);
`attackerIsPet` is the managed-pet flag (`World.is_pet`; shared
with the JEF-513 crushing gate); `attackerAlwaysCrush`/
`attackerNoCrushing` are the attacker creature template flag bits
(`flags_extra 0x2000` / `static_flags2 0x10`, false for players
and pets without the bits; JEF-513); `attackerSchoolIsNormal` is the
attacker melee school NORMAL bit (template `damage_school == 0`;
players always true at extraction, pets always true on the Rust
thread); `victimIsPet`/`victimIsTotem` are the victim managed-pet
flag and the victim totem kind (`creature_type == 11`);
`victimSitting` is the victim not-standing-up flag
(`!is_standing_up`, JEF-504a sitting arm); `fromBehind` is the
CBT-18 extraction verdict for the white swing
(`!has_in_arc(victim, attacker, PI)`, JEF-504b behind arm,
shared name with `MeleeSpellInputs.fromBehind`);
`noParry`/`noBlock` are the victim creature
`flags_extra` bits (`0x4`/`0x10`, false for players). -/
structure WhiteInputs where
  evading : Bool
  attackerIsPlayer : Bool
  attackerIsPet : Bool
  /-- Attacker `ALWAYS_CRUSH` extra flag (JEF-513 crushing gate;
  forces the crush band once reached). -/
  attackerAlwaysCrush : Bool
  /-- Attacker `NO_CRUSHING_BLOWS` static-2 flag (JEF-513;
  shuts the crush band outright). -/
  attackerNoCrushing : Bool
  attackerSchoolIsNormal : Bool
  victimIsPlayer : Bool
  victimIsPet : Bool
  victimIsTotem : Bool
  victimSitting : Bool
  fromBehind : Bool
  victimLevel : Nat
  skillDiff : Int
  cappedSkillDiff : Int
  /-- Weapon minus current victim defense (JEF-502): glance band. -/
  fullSkillDiff : Int
  /-- Weapon minus capped current defense (JEF-502): crush band. -/
  crushDiff : Int
  missChance : Rat
  dodgeChance : Rat
  parryChance : Rat
  blockChance : Rat
  critChance : Rat
  noParry : Bool
  noBlock : Bool
deriving DecidableEq

/-- Adjusted white dodge width: hundredths minus `4`/`10` per
skill point, low-level scaled (Rust `ai.rs:2904-2909`; C++
`Objects/Unit.cpp:2278-2285`). No zero floor here: non-positive
widths disable the band in `whiteOutcome`, matching both. -/
def whiteDodge100 (inp : WhiteInputs) : Int :=
  let adj : Int :=
    if inp.victimIsPlayer then 4 * inp.skillDiff
    else 10 * inp.skillDiff
  lowLevelScale100 inp.victimIsPlayer inp.victimLevel
    (trunc100 inp.dodgeChance - adj)

/-- Adjusted white parry width: `4` per point against players,
`60` deep in the red else `20` (on the capped difference),
low-level scaled (Rust `ai.rs:2910-2917`; C++
`Objects/Unit.cpp:2298-2305`). C++ requires the pre-adjustment
chance to be positive before entering the band (:2294); JEF-343
ports the gate (Rust `ai.rs` `parry_base > 0`), so a zero base
boosted by a negative difference no longer parries. -/
def whiteParry100 (inp : WhiteInputs) : Int :=
  if trunc100 inp.parryChance ≤ 0 then 0
  else
    let adj : Int :=
      if inp.victimIsPlayer then 4 * inp.skillDiff
      else if inp.cappedSkillDiff < -10 then 60 * inp.cappedSkillDiff
      else 20 * inp.cappedSkillDiff
    lowLevelScale100 inp.victimIsPlayer inp.victimLevel
      (trunc100 inp.parryChance - adj)

/-- Adjusted white block width: hundredths minus `4`/`10` per
skill point, creature victims capped at `500` before the
low-level scale (Rust `ai.rs:2918-2924`; C++
`Objects/Unit.cpp:2345-2356`, same order). C++ requires the
pre-adjustment chance to be positive (:2341); JEF-343 ports the
gate (Rust `ai.rs` `block_base > 0`), so a zero base boosted by a
negative difference no longer blocks. -/
def whiteBlock100 (inp : WhiteInputs) : Int :=
  if trunc100 inp.blockChance ≤ 0 then 0
  else
    let adj : Int :=
      if inp.victimIsPlayer then 4 * inp.skillDiff
      else 10 * inp.skillDiff
    let raw : Int := trunc100 inp.blockChance - adj
    let capped : Int :=
      if !inp.victimIsPlayer && raw > 500 then 500 else raw
    lowLevelScale100 inp.victimIsPlayer inp.victimLevel capped

/-- C++ contrast gate for EXC-CBT-12: white melee is
blockable iff the attacker is a player or its melee school is
NORMAL (`Unit.cpp:2343`: `!(IsCreature() && mask != NORMAL)`;
Rust `melee_swing` block band, `ai.rs:3177`, via the shared
`melee_damage_school` thread, `ai.rs:2959`). Wired into
`whiteOutcome` and `whiteEffWidths` (closure pin). -/
def excCbt12CppMeleeBlockable (attackerIsPlayer
    attackerSchoolIsNormal : Bool) : Bool :=
  attackerIsPlayer || attackerSchoolIsNormal

/-- Sitting-victim always-crit gate (JEF-504a; C++
`RollMeleeOutcomeAgainst`, `Objects/Unit.cpp:2261-2266`): a
sitting player victim is crit when the white crit width is
positive or the attacker is not a player (creatures and pets,
C++ `IsCreature()`), checked right after the miss band. Rust
`melee_swing` (`ai.rs`) applies the same gate over `crit_c`.
Rear-arc suppression lives in `whiteOutcome` (JEF-504b). -/
def whiteSittingCrit (inp : WhiteInputs) : Bool :=
  inp.victimIsPlayer && inp.victimSitting
    && (trunc100 inp.critChance > 0 || !inp.attackerIsPlayer)

/-- CBT-15 white-swing outcome: one `Nat` roll in `0..9999`
(Rust `urand(0, 9999)`, `ai.rs:2950`; C++ same,
`Objects/Unit.cpp:2248`) walked through cumulative bands in the
order miss, dodge, parry, glancing, block, crit, crushing, else
normal (Rust `ai.rs:2951-2965`; C++ :2253-2413, same order).
Evading creature victims short-circuit before the roll (both).
Bands with non-positive width, and parry/block under their
creature flags, contribute nothing. EXC-CBT-3 CLOSED by JEF-504a:
C++ always crits a sitting player victim with positive crit
chance (or any creature attacker) right after the miss band
(:2262-2266); `victimSitting` carries the gate into
`whiteOutcome` via `whiteSittingCrit`. EXC-CBT-4 CLOSED by
JEF-504b: C++ suppresses dodge (player victims only), parry,
and block from behind via CBT-18 (`HasInArc` with the default
arc, `Objects/Object.cpp:1803-1828`); `fromBehind` carries the
verdict into `whiteOutcome`, gating the same three bands Rust
`melee_swing` (`ai.rs`) gates. EXC-CBT-12 CLOSED by the 512 fix (was:
C++ refuses block against elemental-school creature melee
(:2343) while Rust blocked it; now the
`attackerSchoolIsNormal` extraction input reaches the block
band through the kept `excCbt12CppMeleeBlockable` contrast).
U4: the C++ blocked-crit second roll (`roll_chance_i(crit/100)`,
integer division, :2358-2367) needs a player spell-cast swing,
which this white wrapper never is in Rust. -/
def whiteOutcome (inp : WhiteInputs) (roll : Nat) : WhiteOutcome :=
  if inp.evading then .evade
  else
    let r : Int := (roll : Int)
    let wMiss : Int :=
      let w := trunc100 inp.missChance
      if w > 0 then w else 0
    let wDodge : Int :=
      if inp.fromBehind && inp.victimIsPlayer then 0
      else
        let w := whiteDodge100 inp
        if w > 0 then w else 0
    let wParry : Int :=
      if inp.fromBehind then 0
      else
        let w := whiteParry100 inp
        if !inp.noParry && w > 0 then w else 0
    let wGlancing : Int :=
      glancingChance100 inp.attackerIsPlayer inp.attackerIsPet
        inp.victimIsPlayer inp.victimIsPet inp.victimIsTotem
        inp.fullSkillDiff
    let wBlock : Int :=
      if inp.fromBehind then 0
      else
        let w := whiteBlock100 inp
        if !inp.noBlock
            && excCbt12CppMeleeBlockable inp.attackerIsPlayer
              inp.attackerSchoolIsNormal && w > 0 then w else 0
    let wCrit : Int :=
      let w := trunc100 inp.critChance
      if w > 0 then w else 0
    let wCrushing : Int :=
      crushingChance100 inp.attackerIsPlayer inp.attackerIsPet
        inp.attackerAlwaysCrush inp.attackerNoCrushing inp.crushDiff
    if r < wMiss then .miss
    else if whiteSittingCrit inp then .crit
    else if r < wMiss + wDodge then .dodge
    else if r < wMiss + wDodge + wParry then .parry
    else if r < wMiss + wDodge + wParry + wGlancing then .glancing
    else if r < wMiss + wDodge + wParry + wGlancing + wBlock then .block
    else if r < wMiss + wDodge + wParry + wGlancing + wBlock + wCrit
      then .crit
    else if r < wMiss + wDodge + wParry + wGlancing + wBlock + wCrit
        + wCrushing then .crushing
    else .normal

/-- CBT-3 melee-spell miss chance in percent (C++
`MeleeSpellMissChance`, `Objects/SpellCaster.cpp:321-372`; Rust
computes its complement in `melee_spell_hit_chance`,
`damage.rs:2466-2517`): sitting victims cannot be missed; else
the same base/skill/low-level shape as `meleeMissChance`
without the dual-wield penalty, minus a bonus built in oracle
order — resist-miss spell-mod on a zero base, plus the
weapon-fit hit sum, minus the deep-red first point, plus the
victim attacker melee/ranged hit aura (184/185, pre-selected
into `victimAttackerHit`) — clamped to `[0, 60]`.
`fullSkillDiff` is weapon minus current victim defense
(C++ :383; JEF-502, `GetDefenseSkillValue` — C++ :382
`skillDiff` over victim max feeds only the
dodge/parry/block bands). EXC-CBT-19 CLOSED by JEF-519 for the
attacker arm: Rust reads the real weapon skill for
combat-range or weapon-class spells (`attackerWeaponSkill`,
:381), else the level maximum — same gate as C++.
EXC-CBT-7 (CLOSED by JEF-507 for the damage path) touches the
crit roll after a hit, not this miss value. -/
def meleeSpellMiss (victimStanding victimIsPlayer : Bool)
    (fullSkillDiff : Int) (victimLevel : Nat)
    (casterIsPlayer ignoresCasterMods : Bool)
    (resistMissMods : ModSums)
    (weaponHitBonus victimAttackerHit : Int) : Rat :=
  if !victimStanding then 0
  else
    let base : Rat :=
      if victimIsPlayer then
        5 - (fullSkillDiff : Rat) * (1 / 25 : Rat)
      else if fullSkillDiff < -10 then
        5 - (fullSkillDiff : Rat) * (1 / 5 : Rat)
      else 5 - (fullSkillDiff : Rat) * (1 / 10 : Rat)
    let scaled : Rat :=
      lowLevelScaleRat victimIsPlayer victimLevel base
    let bonus0 : Rat :=
      moddedValue casterIsPlayer ignoresCasterMods resistMissMods 0
        + (weaponHitBonus : Rat)
    let bonus1 : Rat :=
      if fullSkillDiff < -10 && bonus0 > 0 then bonus0 - 1 else bonus0
    clampRat 0 60 (scaled - (bonus1 + (victimAttackerHit : Rat)))

/-- Melee-spell hit chance in percent: `100` under ALWAYS_HIT
(CBT-19), else `100 - meleeSpellMiss` (Rust
`melee_spell_hit_chance`, `damage.rs:2473-2478`, :2517; C++ keeps
the miss and zeroes its band under the same bit,
`Objects/SpellCaster.cpp:391`). Sitting victims reach `100`
through the zero miss on both sides. -/
def meleeSpellHitChance (alwaysHit : Bool) (miss : Rat) : Rat :=
  if alwaysHit then 100 else 100 - miss

/-- Full-block chance in hundredths for completely-blocked melee
spells (Rust `ai.rs:3293-3304`; C++
`Unit::RollSpellBlockChanceOutcome`, `Objects/Unit.cpp:2515-2533`):
block hundredths minus `4`/`10` per skill point, creature cap
`500`, zero floor, low-level scale — in that order. `skillDiff`
is weapon minus victim max (C++ :2519). Rust computes the player
adjustment as a truncated float product of the same value
(EXC-CBT-16); C++ stays in float percent throughout. The coin
that consumes this width is in `meleeSpellOutcome`, where the
Rust domain error lives. Partial block (damage reduction) stays
out with damage amounts. -/
def spellBlockChance100 (victimIsPlayer : Bool) (victimLevel : Nat)
    (skillDiff : Int) (blockChance : Rat) : Int :=
  let adj : Int :=
    if victimIsPlayer then 4 * skillDiff else 10 * skillDiff
  let raw : Int := trunc100 blockChance - adj
  let capped : Int :=
    if !victimIsPlayer && raw > 500 then 500 else raw
  lowLevelScale100 victimIsPlayer victimLevel (max capped 0)

/-- Inputs for one melee-spell outcome roll (Rust
`melee_spell_hit_result`, `ai.rs:3161-3304`). `hitChance` is the
`meleeSpellHitChance` result (folds CBT-3/CBT-17/CBT-19);
`mechanicResist` is the exact-misc mechanic-resistance sum in
percent points (consumed `* 100`, gated on `mechanic ≠ 0`);
`fromBehind` is the CBT-18 extraction verdict
(`!has_in_arc(victim, caster, PI)`); `noParryFlag`/`noBlockFlag`
are creature `flags_extra` bits; `playerCanParry`/
`playerCanBlock` are the Rust player proxies (parry/block chance
positive — block is therefore always false for Rust players —
against C++ `CanParry()`/`CanBlock()`). -/
structure MeleeSpellInputs where
  hitChance : Rat
  mechanic : Nat
  mechanicResist : Int
  noActiveDefense : Bool
  isRanged : Bool
  completelyBlocked : Bool
  fromBehind : Bool
  casterIsPlayer : Bool
  victimIsPlayer : Bool
  victimLevel : Nat
  skillDiff : Int
  cappedSkillDiff : Int
  noParryFlag : Bool
  noBlockFlag : Bool
  playerCanParry : Bool
  playerCanBlock : Bool
  dodgeChance : Rat
  parryChance : Rat
  blockChance : Rat
deriving DecidableEq

/-- CBT-4 melee-spell outcome: one `Nat` roll in `0..9999`
through miss, mechanic-resist, dodge, and parry bands, then a
separate `Rat` block coin in `[0, 100)` (Rust `ai.rs:3188-3304`;
C++ `MeleeSpellHitResult`, `Objects/SpellCaster.cpp:375-491`,
block at `Objects/Unit.cpp:2515-2533`). The miss width is
`10000 - trunc100 hitChance`; dodge/parry widths are floored at
`0` before the low-level scale (both sides); no-active-defense
and ranged spells stop after the resist band; from behind,
parry/block die and PvP dodge dies. EXC-CBT-16 (block coin half
CLOSED by the JEF-516 fix): Rust compared its percent coin
against the hundredths width cast straight to float
(`frand01() * 100 < block as f32`, `ai.rs:3996` pre-fix), so any
block width of `100` or more always blocked; the fix divides the
width back to percent (`block as f32 / 100.0`), matching the C++
`roll_chance_f` percent domain
(`Objects/Unit.cpp:2515-2533`) — modeled as
`blockRoll < (width : Rat) / 100`. Pure `f32` rounding and roll
granularity residue keeps per the IDEAL precedent. EXC-CBT-18 CLOSED by the
JEF-518 fix for the per-effect half: the C++ per-effect
mechanic roll (`IsEffectResist`,
`Objects/Unit.cpp:2600-2611`) now rolls in the Rust effect
pass (`is_effect_resist`, `isEffectResist`/`effectResistMask`);
there is still no band here — the whole-spell band above keeps
spell-mechanic effects. -/
def meleeSpellOutcome (inp : MeleeSpellInputs) (roll : Nat)
    (blockRoll : Rat) : SpellMiss :=
  let r : Int := (roll : Int)
  let tmp0 : Int := 10000 - trunc100 inp.hitChance
  if r < tmp0 then .miss
  else
    let tmp1 : Int :=
      tmp0 + (if inp.mechanic ≠ 0 then inp.mechanicResist * 100 else 0)
    if r < tmp1 then .resist
    else if inp.noActiveDefense || inp.isRanged then .none
    else
      let canDodge : Bool :=
        !(inp.fromBehind && inp.casterIsPlayer && inp.victimIsPlayer)
      let canParry : Bool :=
        !inp.fromBehind
          && (if inp.victimIsPlayer then inp.playerCanParry
            else !inp.noParryFlag)
      let canBlock : Bool :=
        inp.completelyBlocked && !inp.fromBehind
          && (if inp.victimIsPlayer then inp.playerCanBlock
            else !inp.noBlockFlag)
      let dodgeAdj : Int :=
        if inp.victimIsPlayer then 4 * inp.skillDiff
        else 10 * inp.skillDiff
      let dodge100 : Int :=
        lowLevelScale100 inp.victimIsPlayer inp.victimLevel
          (max (trunc100 inp.dodgeChance - dodgeAdj) 0)
      let tmp2 : Int := if canDodge then tmp1 + dodge100 else tmp1
      if canDodge && r < tmp2 then .dodge
      else
        let parryAdj : Int :=
          if inp.victimIsPlayer then 4 * inp.skillDiff
          else if inp.cappedSkillDiff < -10 then
            60 * inp.cappedSkillDiff
          else 20 * inp.cappedSkillDiff
        let parry100 : Int :=
          lowLevelScale100 inp.victimIsPlayer inp.victimLevel
            (max (trunc100 inp.parryChance - parryAdj) 0)
        let tmp3 : Int := if canParry then tmp2 + parry100 else tmp2
        if canParry && r < tmp3 then .parry
        else if canBlock
            && blockRoll
              < ((spellBlockChance100 inp.victimIsPlayer
                  inp.victimLevel inp.skillDiff inp.blockChance : Int)
                  : Rat) / 100 then .block
        else .none

/-- One spell effect as the binary/AoE predicates consume it:
effect id, applied-aura id, implicit targets A/B (Rust
`SpellEffectData`; C++ `Effect`/`EffectApplyAuraName`/
`EffectImplicitTargetA/B` arrays). Live spells carry three; the
predicates stay total over any list. -/
structure SpellEffectLite where
  effect : Nat
  auraName : Nat
  targetA : Nat
  targetB : Nat
deriving DecidableEq

/-- CBT-7 area-effect target ids (Rust `is_area_effect_target`,
`mangos-spells/src/entry.rs:357-362`; C++ `IsAreaEffectTarget`,
`Spells/SpellEntry.h:374-398` over `SpellDefines.h` target
values): script/AoE enumerations at source or destination, cone,
party/raid within range, friend-and-party, raid-and-class. -/
def isAreaEffectTarget (target : Nat) : Bool :=
  match target with
  | 7 | 8 | 15 | 16 | 20 | 24 | 28 | 30 | 31 | 33 | 34 | 37 | 52
    | 56 | 61 => true
  | _ => false

/-- Area-of-effect spell test: any effect targets an area (Rust
inline at `damage.rs:2413-2416`; C++ `IsAreaOfEffectSpell`,
`Spells/SpellMgr.cpp:3119`). U1: whether every victim of such a
spell reaches the hit roll alive is a target-collection
question, outside this predicate. The verdict gates the
AoE-avoidance term in `magicHitChance100`. -/
def isAreaOfEffectSpell (effects : List SpellEffectLite) : Bool :=
  effects.any (fun e =>
    isAreaEffectTarget e.targetA || isAreaEffectTarget e.targetB)

/-- No-damage control auras for the binary rule (Rust
`spells.rs:524-538`; C++ `Spells/SpellMgr.cpp:3198-3211`):
decrease-speed 33, stun 12, root 26, fear 7, pacify 25, silence
27, disarm 67, resistance 22, damage-taken 14. -/
def isBinaryAura (auraName : Nat) : Bool :=
  match auraName with
  | 33 | 12 | 26 | 7 | 25 | 27 | 67 | 22 | 14 => true
  | _ => false

/-- One binary-triggering effect: interrupt-cast (68) or
knock-back (98), or apply-aura (6) with a control aura (Rust
`spells.rs:524-541`; C++ `Spells/SpellMgr.cpp:3192-3217`). -/
def isBinaryEffect (e : SpellEffectLite) : Bool :=
  e.effect = 68 || e.effect = 98
    || (e.effect = 6 && isBinaryAura e.auraName)

/-- CBT-6 binary-spell rule (Rust `spell_is_binary`,
`spells.rs:519-542`; C++ `SpellInternal::IsBinary`,
`Spells/SpellMgr.cpp:3173-3226`): magic-class, non-normal-school
spells with a control effect, plus the hardcoded ids `26143` and
`26478` (which still must pass the class/school gates on both
sides). U2: whether a normal-school magic-class spell exists in
the DBC decides if the school gate is load-bearing. The verdict
scales `magicHitChance100` by the resist factor. -/
def spellIsBinary (dmgClass : DmgClass) (school spellId : Nat)
    (effects : List SpellEffectLite) : Bool :=
  dmgClass = .magic && school ≠ schoolNormal
    && (effects.any isBinaryEffect || spellId = 26143
      || spellId = 26478)

/-- CBT-10 resistance read: stored field plus the
`MOD_RESISTANCE` (22) aura sum for the school (Rust
`unit_resistance`, `damage.rs`, school bit
`1 << school`), with the patch-1.9 floor: a negative raw sum
reads `0` unless the field itself is negative (C++
`GetTotalResistanceValue`, `Unit.cpp:8029-8030` — JEF-448
closed EXC-DRV-3 by porting the `!vulnerability` guard with
the Rust field standing in for create). A negative field is
innate template vulnerability and passes through to amplify
(`SpellCaster.cpp:619-628`); this is NOT a naive `max 0`.
Holy reads `0` for every victim kind before the sum and the
floor ever run (Rust early return; C++ forces holy `0` at
every refresh for players AND creatures — the `:120` and
`:748` ternaries of `StatSystem.cpp` bypass
`GetTotalResistanceValue` entirely — so no holy
vulnerability arm can exist). EXC-CBT-17: C++
`GetResistance` reads the field only
(`Objects/Unit.h:393`); the aura reaches the field when
stats refresh (Rust composes at read instead — accepted
variance, no rework scheduled), and the separate
base/percent aura slots (`StatSystem.cpp:116-125`) now
compose at the Rust read too (slot half superseded by
EXC-DRV-12, closed). U5/U6 cover field maintenance and
which auras the DBC actually feeds. School `0` is armor;
this read backs both, but only the magic schools reach the
resist factor. -/
def unitResistance (school : Nat) (fieldValue auraSum : Int) : Int :=
  -- Holy is school `1` (no named const: the `drv_eval`
  -- unfold list is at Lean's recursion-depth limit, so the
  -- gate compares the literal both here and in
  -- `Mitigation.composedResistRead`).
  if school = 1 then 0
  else
    let raw := fieldValue + auraSum
    if raw < 0 && fieldValue ≥ 0 then 0 else raw

/-- CBT-8 spell resist factor: the fraction resisted (negative
means vulnerability) behind binary spells and partial resists
(Rust `spell_resist_chance`, `damage.rs:2216-2245`; C++
`GetSpellResistChance`, `Objects/SpellCaster.cpp:603-646`).
Order: base plus penetration; a penetration-driven negative is
zeroed when the base itself is non-negative; a remaining
negative divides by `max(casterSkillMax, 100)` and floors at
`-3/4`; otherwise an optional truncated innate term
(`(8 * diff * casterLevel / 63)` toward zero, creature victims
only) joins, the sum scales by `(3/20) / casterLevel`, and the
result clamps to `[0, 3/4]`. `casterLevel` is used as
`max casterLevel 1` (Rust :2235; C++ divides by raw `GetLevel()`
— U7). EXC-CBT-6 (CLOSED): penetration is the attacker's live
`MOD_TARGET_RESISTANCE` school-mask sum on both sides now, and the
`resist_damage` extraction passes it through (`rd-pen*` vectors),
so the zeroing branch is live in Rust. The innate difference is
effective-level based in C++
(boss-aware) and raw-level based in Rust (EXC-CBT-2);
`casterSkillMax` likewise: C++ `this->GetSkillMaxForLevel(victim)`
on the caster (`SpellCaster.cpp:622`) is the CASTER's effective
(boss-aware) level for the victim — adjudicated at bodies
(JEF-449; the `:621` comment says victim-based but the code
passes the victim as the target argument to the caster's own
`GetLevelForTarget`, so code wins) — while Rust feeds raw
`unit_level(caster) * 5` (EXC-DRV-4 closed by JEF-449; the
world-boss caster remainder stays a named gap here, since
`GetLevelForTarget`'s boss arm has no Rust counterpart). -/
def spellResistChance (baseResistance penetration : Int)
    (casterSkillMax casterLevel : Nat)
    (innateResists victimIsPlayer : Bool)
    (innateLevelDiff : Int) : Rat :=
  let casterLevel1 : Nat := max casterLevel 1
  let c0 : Rat := ((baseResistance + penetration : Int) : Rat)
  let c1 : Rat :=
    if c0 < 0 && (baseResistance : Rat) ≥ 0 then 0 else c0
  if c1 < 0 then
    max (c1 / ((max casterSkillMax 100 : Nat) : Rat)) (-3 / 4 : Rat)
  else
    let c2 : Rat :=
      if innateResists && !victimIsPlayer then
        c1 + ((ratTrunc
          ((8 * (innateLevelDiff : Rat)) * (casterLevel1 : Rat)
            / 63) : Int) : Rat)
      else c1
    clampRat 0 (3 / 4 : Rat)
      (c2 * (3 / 20 : Rat) / (casterLevel1 : Rat))

/-- Inputs for the magic hit chance (Rust `magic_hit_chance`,
`damage.rs:2373-2450`). Aura sums are percent points:
`victimAttackerSpellHit` by school mask (186),
`victimAoEAvoidance` (160), `mechanicResist` exact-misc (117),
`debuffResist` exact-misc by dispel type (178),
`attackerSpellHit` (55 — CBT-16: Rust live-sums the holders;
C++ reads the maintained `m_modSpellHitChance` field whose only
writer is the same aura's handler, `Spells/SpellAuras.cpp:4907`,
through an `int32` truncation — identical values, different
maintenance). `binaryResist` is `spellResistChance` with
`innateResists = false` for the spell school. -/
structure MagicHitInputs where
  alwaysHit : Bool
  victimIsPlayer : Bool
  levelDiff : Int
  casterIsPlayer : Bool
  ignoresCasterMods : Bool
  resistMissMods : ModSums
  victimAttackerSpellHit : Int
  isAoE : Bool
  victimAoEAvoidance : Int
  mechanic : Nat
  mechanicResist : Int
  debuffResist : Int
  attackerSpellHit : Int
  isBinary : Bool
  binaryResist : Rat
deriving DecidableEq

/-- CBT-5 magic hit chance in integer hundredths (C++
`MagicSpellHitChance`, `Objects/SpellCaster.cpp:516-601`; Rust
`damage.rs:2373-2450` computes the same truncating hundredths
and divides back to a percent). ALWAYS_HIT (CBT-19) returns
`10000`, outside the clamp. Else: level base (`96 - diff` below
`3`, else `94 - (diff - 2) * (7 player | 11 creature)`), floored
at `22` *before* mods, resist-miss spell-modded, plus victim
attacker-spell-hit, minus AoE avoidance on area spells (CBT-7),
minus mechanic and debuff resists, plus attacker spell-hit,
times `(1 - binaryResist)` for binary spells (CBT-6) — then
`trunc100` and clamp to `[100, 9900]`. `levelDiff` is
`levelDif` over effective levels (raw in Rust, EXC-CBT-2; the
compiled-out pre-1.7 gameobject/persistent-aura level rule at
:539 is inactive at 1.12.1). -/
def magicHitChance100 (inp : MagicHitInputs) : Int :=
  if inp.alwaysHit then 10000
  else
    let lChance : Int := if inp.victimIsPlayer then 7 else 11
    let base0 : Rat :=
      if inp.levelDiff < 3 then (96 - inp.levelDiff : Int)
      else ((94 - (inp.levelDiff - 2) * lChance : Int) : Rat)
    let base1 : Rat := max base0 22
    let m0 : Rat :=
      moddedValue inp.casterIsPlayer inp.ignoresCasterMods
        inp.resistMissMods base1
    let m1 : Rat := m0 + (inp.victimAttackerSpellHit : Rat)
    let m2 : Rat :=
      if inp.isAoE then m1 - (inp.victimAoEAvoidance : Rat) else m1
    let m3 : Rat :=
      m2 - (if inp.mechanic ≠ 0 then (inp.mechanicResist : Rat)
        else 0)
    let m4 : Rat :=
      m3 - (inp.debuffResist : Rat) + (inp.attackerSpellHit : Rat)
    let m5 : Rat :=
      if inp.isBinary then m4 * (1 - inp.binaryResist) else m4
    clampInt 100 9900 (trunc100 m5)

/-- Magic hit outcome: resist exactly when the roll falls in the
miss width `10000 - hit100` (C++ `MagicSpellHitResult`,
`Objects/SpellCaster.cpp:493-514`, roll `irand(0, 10000)` —
inclusive, `10001` values; Rust `cast.rs:2220-2222` rolls the
continuous percent instead, EXC-CBT-16). EXC-CBT-8 CLOSED: the
dead/`IGNORE_RESISTANCES`/`NO_SPELL_DEFENSE` gates (C++
:496-504) run pre-roll in the Rust magic arm
(`cast.rs:2200-2219`) and are modeled as the
`victimAlive`/`ignoreResist`/`noDefense` inputs of
`spellHitDispatch`; this definition stays the pure :506-513
roll (the positive/self handling lives in `spellHitDispatch`
too). EXC-CBT-18 CLOSED by the JEF-518 fix: the per-effect
mechanic roll now follows a hit in the effect pass
(`isEffectResist`/`effectResistMask` below). -/
def magicOutcome (hit100 : Int) (roll : Nat) : SpellMiss :=
  if (roll : Int) < 10000 - hit100 then .resist else .none

/-- One effect's per-effect mechanic-resist inputs (EXC-CBT-18,
`Unit::IsEffectResist`, `Objects/Unit.cpp:2600-2611`): the effect
mechanic, the victim's exact-misc mechanic-resistance sum for it,
and the `0..99` roll. Rolls are per-index inputs in effect-index
order over all three slots (`DoSpellHitOnUnit`,
`Spells/Spell.cpp:1714-1721`); whole-spell (spell-mechanic)
effects never roll. -/
structure EffectResistCase where
  mech : Nat
  resist : Int
  roll : Nat
deriving DecidableEq

/-- EXC-CBT-18 (CLOSED by the JEF-518 fix): per-effect mechanic
resist. An effect whose mechanic is nonzero and differs from the
spell's is resisted exactly when its roll falls under the
resistance sum (Rust `is_effect_resist`,
`spells/immunity.rs`; C++ `rand < mechanicResistance`, strict,
`Objects/Unit.cpp:2606-2608`). -/
def isEffectResist (spellMech : Nat) (c : EffectResistCase) : Bool :=
  c.mech ≠ 0 ∧ c.mech ≠ spellMech ∧ (c.roll : Int) < c.resist

/-- Per-effect resist mask over one victim's effect pass: `true`
marks a stripped index (Rust `effect_resisted` in `apply_effects`,
`spells/effects.rs`; C++ the stripped effect mask in
`DoSpellHitOnUnit`). The shared aura holder builds only from
surviving indices (Rust `fresh_aura_amounts`; C++ per-effect
`EffectApplyAura` under the stripped mask). -/
def effectResistMask (spellMech : Nat) (cases : List EffectResistCase) : List Bool :=
  cases.map (isEffectResist spellMech)

/-- One partial-resist table row in percent: full/75/50/25/0
buckets plus the row's resist-chance breakpoint (C++
`ResistanceValues`, `Objects/Unit.cpp:1789-1797`; Rust
`RESIST_VALUES`, `spells.rs:547-552`). -/
structure ResistRow where
  r100 : Nat
  r75 : Nat
  r50 : Nat
  r25 : Nat
  r0 : Nat
  chance : Nat
deriving DecidableEq

/-- CBT-9 partial-resist table: the 31 rows for resistance
`0, 10, ..., 300` (Rust `RESIST_VALUES`, `spells.rs:547-580`;
C++ `resistValues`, `Objects/Unit.cpp:1799-1831` — identical).
Rows `2, 7, 9, 11, 13, 21, 22, 23, 28` sum to
`101/89/103/99/101/99/99/101/101`, not `100` — kept as-is, as both
implementations keep them (proven in `partialResistRow_sum_eq_100_iff`);
interpolation in `partialResistOutcome` inherits the dips. Indexes past `30`
return the last row; `partialResistIndex` never produces them. -/
def partialResistRow (i : Nat) : ResistRow :=
  match i with
  | 0 => ⟨0, 0, 0, 0, 100, 0⟩
  | 1 => ⟨0, 0, 2, 6, 92, 3⟩
  | 2 => ⟨0, 1, 4, 12, 84, 5⟩
  | 3 => ⟨0, 1, 5, 18, 76, 8⟩
  | 4 => ⟨0, 1, 7, 23, 69, 10⟩
  | 5 => ⟨0, 2, 9, 28, 61, 13⟩
  | 6 => ⟨0, 2, 11, 33, 54, 15⟩
  | 7 => ⟨0, 2, 13, 37, 37, 18⟩
  | 8 => ⟨0, 3, 15, 41, 41, 20⟩
  | 9 => ⟨1, 3, 17, 46, 36, 23⟩
  | 10 => ⟨1, 4, 19, 47, 29, 25⟩
  | 11 => ⟨1, 5, 21, 48, 24, 28⟩
  | 12 => ⟨1, 6, 24, 49, 20, 30⟩
  | 13 => ⟨1, 8, 28, 47, 17, 33⟩
  | 14 => ⟨1, 9, 33, 43, 14, 35⟩
  | 15 => ⟨1, 11, 37, 39, 12, 38⟩
  | 16 => ⟨1, 13, 41, 35, 10, 40⟩
  | 17 => ⟨1, 16, 45, 30, 8, 43⟩
  | 18 => ⟨1, 18, 48, 26, 7, 45⟩
  | 19 => ⟨2, 20, 48, 24, 6, 48⟩
  | 20 => ⟨4, 23, 48, 21, 4, 50⟩
  | 21 => ⟨5, 25, 47, 19, 3, 53⟩
  | 22 => ⟨7, 28, 45, 17, 2, 55⟩
  | 23 => ⟨9, 31, 43, 16, 2, 58⟩
  | 24 => ⟨11, 34, 40, 14, 1, 60⟩
  | 25 => ⟨13, 37, 37, 12, 1, 62⟩
  | 26 => ⟨15, 41, 33, 10, 1, 65⟩
  | 27 => ⟨18, 44, 29, 8, 1, 68⟩
  | 28 => ⟨20, 48, 25, 7, 1, 70⟩
  | 29 => ⟨23, 51, 20, 5, 1, 73⟩
  | _ => ⟨25, 55, 16, 3, 1, 75⟩

/-- First row (from `1`) whose breakpoint covers the resist
percent, defaulting to row `30` (Rust `spells.rs:600-606`; C++
`Objects/Unit.cpp:2568-2578` asserts the search succeeds — it
always does for factors `spellResistChance` can return, whose
percent is at most `75`; past that, Rust keeps row `30` and
extrapolates, and so does this). The result is in `[1, 30]`. -/
def partialResistIndex (chancePct : Rat) : Nat :=
  ((List.range' 1 30).find?
    (fun i => chancePct ≤ ((partialResistRow i).chance : Rat))).getD 30

/-- Linear bucket interpolation between adjacent rows (Rust
`spells.rs:609-611`; C++ `Objects/Unit.cpp:2580-2584`). C++ also
interpolates the `r0` bucket and never reads it; Rust skips it,
and so does `partialResistOutcome`. -/
def resistInterp (prev next : Nat) (coeff : Rat) : Rat :=
  (prev : Rat) + ((next : Rat) - (prev : Rat)) * coeff

/-- DoT ids exempt from the one-tenth partial-resist rule
(Rust `spells.rs:596`; C++ `Objects/Unit.cpp:2552-2560`:
Vaelastrasz flame breath, nightmare-dragon breath, toxic
volley, Sapphiron frost aura). -/
def isDotFullResistId (spellId : Nat) : Bool :=
  spellId = 23461 || spellId = 24818 || spellId = 25812
    || spellId = 28531

/-- CBT-9 partial-resist outcome: the resisted fraction for one
damage application, in `{-3/4, -1/2, -1/4, 0, 1/4, 1/2, 3/4}`
(Rust `resist_multiplier_outcome`, `spells.rs:587-621`; C++
`RollMagicResistanceMultiplierOutcomeAgainst`,
`Objects/Unit.cpp:2536-2598`). The factor's sign is remembered,
its percent is cut to a tenth for DoTs (four named exceptions),
the covering rows interpolate, and one `Nat` roll in `0..99`
picks the bucket — the `100` bucket folds into `75` on both
sides. Breakpoints strictly increase, so the interpolation
divisor never vanishes on reachable indexes. -/
def partialResistOutcome (resistanceChance : Rat) (isDot : Bool)
    (spellId roll : Nat) : Rat :=
  let negative : Bool := resistanceChance < 0
  let pct0 : Rat :=
    (if negative then -resistanceChance else resistanceChance) * 100
  let pct : Rat :=
    if isDot && !isDotFullResistId spellId then pct0 / 10 else pct0
  let idx : Nat := partialResistIndex pct
  let prev : ResistRow := partialResistRow (idx - 1)
  let next : ResistRow := partialResistRow idx
  let coeff : Rat :=
    (pct - (prev.chance : Rat))
      / ((next.chance : Rat) - (prev.chance : Rat))
  let i100 : Rat := resistInterp prev.r100 next.r100 coeff
  let i75 : Rat := resistInterp prev.r75 next.r75 coeff
  let i50 : Rat := resistInterp prev.r50 next.r50 coeff
  let i25 : Rat := resistInterp prev.r25 next.r25 coeff
  let r : Rat := (roll : Rat)
  let magnitude : Rat :=
    if r < i100 + i75 then 3 / 4
    else if r < i100 + i75 + i50 then 1 / 2
    else if r < i100 + i75 + i50 + i25 then 1 / 4
    else 0
  if negative then -magnitude else magnitude

/-- Per-class intellect-crit constants (Rust `CRIT_DATA`,
`damage.rs:2530-2543`; C++ `crit_data`,
`Objects/Unit.cpp:2831-2848`): crit `= base + INT / (rate0 +
rate1 * level)`. Decimals exact. -/
structure CritData where
  base : Rat
  rate0 : Rat
  rate1 : Rat
deriving DecidableEq

/-- Crit constants by class id (`0` unused, `1` warrior, `2`
paladin, `3` hunter, `4` rogue, `5` priest, `6` unused, `7`
shaman, `8` mage, `9` warlock, `10` unused, `11` druid). Rust
clamps the index at `11` (`damage.rs:2546`); C++ indexes
directly. Out-of-range ids return the druid row under that
clamp; extraction supplies real class ids. -/
def critData (classId : Nat) : CritData :=
  match min classId 11 with
  | 2 => ⟨37 / 10, 1477 / 100, 13 / 20⟩
  | 5 => ⟨297 / 100, 1003 / 100, 41 / 50⟩
  | 7 => ⟨177 / 50, 1151 / 100, 4 / 5⟩
  | 8 => ⟨37 / 10, 1477 / 100, 13 / 20⟩
  | 9 => ⟨159 / 50, 113 / 10, 41 / 50⟩
  | 11 => ⟨333 / 100, 1241 / 100, 79 / 100⟩
  | _ => ⟨0, 0, 10⟩

/-- CBT-11 spell crit from intellect in percent (Rust
`UnitBase::spell_crit_from_intellect`, `unit.rs`; C++
`GetSpellCritFromIntellect`, `Objects/Unit.cpp:2822-2864`):
players scale intellect by the class row, floored at `0`;
creatures are flat `5`. Stat-word read correction (DRV-14):
`intellect` is the `GetStat` u32->float read of the int stat
word (`Unit.h:390`); the pre-fix `from_bits` read is gone on
both the store and the DRT plantings. A zero denominator
(level `0` on a `rate0 = 0` row) divides by zero in both
float implementations and yields `0` here by `Rat` totality
(U7 territory). -/
def spellCritFromIntellect (isPlayer : Bool) (classId : Nat)
    (intellect : Rat) (level : Nat) : Rat :=
  if isPlayer then
    let d : CritData := critData classId
    max (d.base + intellect / (d.rate0 + d.rate1 * (level : Rat))) 0
  else 5

/-- Rust spell crit percent (Rust `spell_crit_percent`,
`damage.rs`): the critical-chance spell-mod (CBT-12) applied
over the maintained per-school store value plus the roll-time
victim and script terms, with no final floor. The store reads
intellect crit plus the `MOD_SPELL_CRIT_CHANCE` (57) sum plus
the school-masked `MOD_SPELL_CRIT_CHANCE_SCHOOL` (71) sum
(JEF-505: `UpdateSpellCritChance`, `Unit.cpp:2875-2884`,
normal forced `0` extraction-side); the roll adds the victim
`MOD_ATTACKER_SPELL_CRIT_CHANCE` (179) school-masked sum on
non-positive spells (`Unit.cpp:5417-5421`) and the Shatter
script total over frozen victims (`Unit.cpp:5424-5461`). The
mod-over-total order mirrors C++
(`ApplySpellMod(SPELLMOD_CRITICAL_CHANCE, critChance)`,
`Objects/Unit.cpp:5479-5480`). EXC-CBT-5 NARROWED to the
potion flat, the creature-owner gate, and the none-class arm —
JEF-507 closed the melee/ranged arms (sitting always-crit,
`GetUnitCriticalChance`-path crit plus the live school-71 sum),
modeled in `rustMeleeSpellCritPercent`/`meleeSpellCrit` below;
the remainders stay modeled only in `cppIsSpellCrit`. The store itself
(`m_modSpellCritChance`) is modeled in
`AzerothSpec.PlayerStats` (`spellCritStoreEntry`,
EXC-DRV-14 closed). -/
def rustSpellCritPercent (casterIsPlayer ignoresCasterMods : Bool)
    (critMods : ModSums) (fromIntellect : Rat)
    (aura57 aura71 victim179 : Int) (isPositive : Bool)
    (shatterTotal : Rat) : Rat :=
  let victimTerm : Int := if isPositive then 0 else victim179
  moddedValue casterIsPlayer ignoresCasterMods critMods
    (fromIntellect + (aura57 : Rat) + (aura71 : Rat)
      + (victimTerm : Rat) + shatterTotal)

/-- Rust damage-path spell crit roll (Rust `damage.rs:1165-1185`):
direct (non-DoT) magic damage crits when the `Rat` roll in
`[0, 100)` (Rust `frand01() * 100`) falls under
`rustSpellCritPercent`. CANT_CRIT spells never crit (C++
`Unit.cpp:5391-5393`); IGNORE_CASTER_MODIFIERS still rolls —
only the spell-mod is skipped inside `spell_crit_percent`
(JEF-341; C++ `Player.cpp:22149-22203` + `roll_chance_f`
`Unit.cpp:5479-5484`). EXC-CBT-7 CLOSED by JEF-507 for the
damage path: melee/ranged-class spells roll through
`rustMeleeSpellCritPercent`/`meleeSpellCrit` below (the
`GetUnitCriticalChance` path); this def stays the magic-only
roll. `damagePositive` is the only trace of the
damage amount (gate `damage_f > 0`). -/
def damageSpellCrit (isDot : Bool) (dmgClass : DmgClass)
    (cantCrit damagePositive : Bool)
    (chance roll : Rat) : Bool :=
  !isDot && dmgClass = .magic && !cantCrit && damagePositive
    && roll < chance

/-- Rust melee/ranged-spell crit percent (Rust
`melee_spell_crit_chance`, `damage.rs`; C++
`Unit::IsSpellCrit` melee/ranged arm, `Unit.cpp:5469-5475`,
over `GetUnitCriticalChance`, `Unit.cpp:2777-2820`): the
critical-chance spell-mod (CBT-12) applied over the unit-crit
base plus the roll-time victim and school terms, with no final
floor (a negative chance never beats a `[0, 100)` roll, same
verdict as the C++ floor). The base is the player melee/ranged
field by attack type (ranged spells read
`PLAYER_RANGED_CRIT_PERCENTAGE`) or flat `5` plus the attacker
`MOD_CRIT_PERCENT` (52) sum for creatures (JEF-342); the skill
adjustment mirrors `unitCritChance` (capped downhill arm
coincides under EXC-CBT-1); the victim `MOD_ATTACKER_*_CRIT`
(187/188) flat sum rides the C++ flat arm (carried by JEF-507
for JEF-511 white reuse); the live school-masked
`MOD_SPELL_CRIT_CHANCE_SCHOOL` (71) sum lands after
(`Unit.cpp:5470`). The mod-over-total order mirrors C++
(`ApplySpellMod(SPELLMOD_CRITICAL_CHANCE, critChance)`,
`Objects/Unit.cpp:5479-5480`). -/
def rustMeleeSpellCritPercent (attackerIsPlayer victimIsPlayer : Bool)
    (playerField : Rat) (skillDiff : Int)
    (attackerCritBonus victimCritBonus schoolCritSum : Int)
    (casterIsPlayer ignoresCasterMods : Bool)
    (critMods : ModSums) : Rat :=
  let base : Rat :=
    if attackerIsPlayer then playerField
    else 5 + (attackerCritBonus : Rat)
  let adj : Rat :=
    if victimIsPlayer || skillDiff > 0 then
      (skillDiff : Rat) * (1 / 25 : Rat)
    else (skillDiff : Rat) * (1 / 5 : Rat)
  moddedValue casterIsPlayer ignoresCasterMods critMods
    (base + adj + (victimCritBonus : Rat) + (schoolCritSum : Rat))

/-- Rust melee/ranged damage-path spell crit roll (Rust
`damage.rs`, JEF-507; C++ `Unit::IsSpellCrit` melee/ranged arm,
`Unit.cpp:5465-5475`): CANT_CRIT suppresses even the sitting
arm (oracle order: the CANT_CRIT gate precedes the class arms,
`:5391-5393`); a sitting player victim otherwise always crits
(`:5467-5468`); else the `Rat` roll in `[0, 100)` falls under
`rustMeleeSpellCritPercent`. `damagePositive` is the only trace
of the damage amount (gate `damage_f > 0`); DoTs never reach
this roll (caller-side `!dot` gate, same as the magic arm). -/
def meleeSpellCrit (sittingAlwaysCrit cantCrit damagePositive : Bool)
    (chance roll : Rat) : Bool :=
  !cantCrit && damagePositive && (sittingAlwaysCrit || roll < chance)

/-- Rust heal-path spell crit roll (Rust `effects.rs:1823-1843`):
positive heals crit under the same chance/roll shape, gated on
CANT_CRIT clear only — IGNORE_CASTER_MODIFIERS still rolls,
only the mod is skipped (JEF-341, same oracle as the damage
path). No damage-class or DoT test. -/
def healSpellCrit (cantCrit healPositive : Bool)
    (chance roll : Rat) : Bool :=
  !cantCrit && healPositive && roll < chance

/-- Shatter script bonus in percent by override-script misc
value, against frozen victims only (C++
`Objects/Unit.cpp:5435-5460`): ranks `849/910/911/912/913` give
`10/20/30/40/50`. Oracle-side input assembly for
`cppIsSpellCrit`; Rust has no equivalent term (EXC-CBT-5). -/
def shatterBonus (misc : Nat) (victimFrozen : Bool) : Rat :=
  if !victimFrozen then 0
  else match misc with
    | 849 => 10
    | 910 => 20
    | 911 => 30
    | 912 => 40
    | 913 => 50
    | _ => 0

/-- Inputs for the C++ spell-crit oracle. `spellCritPercent` is
the maintained per-school value (`m_modSpellCritChance`, itself
`spellCritFromIntellect` plus two aura sums, `0` for normal —
assembled extraction-side); `meleeChance` is
`GetUnitCriticalChance` (see `unitCritChance` for its Rust
gaps). -/
structure SpellCritOracleInputs where
  creatureWithoutPlayerOwner : Bool
  cantCrit : Bool
  potionOrHealthstone : Bool
  dmgClass : DmgClass
  wandRanged : Bool
  normalSchool : Bool
  spellCritPercent : Rat
  victimAttackerSpellCrit : Int
  isPositive : Bool
  shatterTotal : Rat
  victimPlayerSitting : Bool
  meleeChance : Rat
  schoolCritSum : Int
  casterIsPlayer : Bool
  ignoresCasterMods : Bool
  critMods : ModSums
deriving DecidableEq

/-- C++ `Unit::IsSpellCrit` chance structure
(`Objects/Unit.cpp:5381-5485`), ORACLE ONLY — Rust executes
`damageSpellCrit`/`healSpellCrit` over `rustSpellCritPercent`
for magic and `meleeSpellCrit` over
`rustMeleeSpellCritPercent` for melee/ranged (JEF-507) instead
(EXC-CBT-5 narrowed, EXC-CBT-7 closed for the damage path).
Per-damage-class arms: creature
casters without a player owner and CANT_CRIT spells never crit;
potions/healthstones crit at flat `10`; wand shoots take the
ranged arm; `none` class never crits; the magic arm reads `0`
for normal school else the per-school percent, plus the victim
attacker-spell-crit sum on non-positive spells, plus Shatter;
the melee/ranged arm always crits a sitting player victim,
else melee crit plus school crit sum. The result is `none` for
cannot-crit, `some chance` pre-spell-mod otherwise, with
`some 100` encoding the sitting always-crit (any roll in
`[0, 100)` crits; C++ returns before the mod, same outcome).
The always-crit cheat arm has no model input. -/
def cppSpellCritChance (inp : SpellCritOracleInputs) : Option Rat :=
  if inp.creatureWithoutPlayerOwner then none
  else if inp.cantCrit then none
  else if inp.potionOrHealthstone then some 10
  else
    let effective : DmgClass :=
      if inp.wandRanged then .ranged else inp.dmgClass
    match effective with
    | .none => none
    | .magic =>
      let base : Rat :=
        if inp.normalSchool then 0 else inp.spellCritPercent
      let victimTerm : Rat :=
        if inp.isPositive then 0
        else (inp.victimAttackerSpellCrit : Rat)
      some (base + victimTerm + inp.shatterTotal)
    | .melee => if inp.victimPlayerSitting then some 100
      else some (inp.meleeChance + (inp.schoolCritSum : Rat))
    | .ranged => if inp.victimPlayerSitting then some 100
      else some (inp.meleeChance + (inp.schoolCritSum : Rat))

/-- C++ spell-crit roll over `cppSpellCritChance`: the chance
through the critical-chance spell-mod, floored at `0`, crit
exactly when the `Rat` roll in `[0, 100)` (C++ `roll_chance_f`,
`shared/Util.h:109` — `chance > rand_chance()`) falls under it
(`Objects/Unit.cpp:5479-5484`). ORACLE ONLY, see
`cppSpellCritChance`. -/
def cppIsSpellCrit (inp : SpellCritOracleInputs) (roll : Rat) : Bool :=
  match cppSpellCritChance inp with
  | none => false
  | some chance =>
    roll < max (moddedValue inp.casterIsPlayer
      inp.ignoresCasterMods inp.critMods chance) 0

/-- Reflectable-spell test (Rust `is_reflectable_spell`,
`spells.rs:497-511`; C++ `IsReflectableSpell`,
`Spells/SpellMgr.cpp:3141`): magic class, not an ability, not
passive, immunities allowed, reflection allowed, and not
positive. EXC-CBT-14 (half): positivity is the target-agnostic
spell verdict on both sides (Rust `is_positive_spell()` behind a
`_for_target` name, `spells.rs:513-515`; C++ `IsPositiveSpell()`
with no units), so a spell positive in general but hostile to
this victim still reads unreflectable here — the target-aware
positive gate lives in the dispatch order instead. -/
def isReflectableSpell (dmgClass : DmgClass)
    (isAbility passive noImmunities noReflection isPositive : Bool) :
    Bool :=
  dmgClass = .magic && !isAbility && !passive && !noImmunities
    && !noReflection && !isPositive

/-- Victim reflect chance in percent points: flat
`REFLECT_SPELLS` (28) sum plus school-masked
`REFLECT_SPELLS_SCHOOL` (74) sum (Rust `cast.rs:2124-2131`; C++
`Objects/SpellCaster.cpp:200-204`). The school filtering is
extraction-side, as with every aura sum. -/
def reflectChance (flatSum schoolSum : Int) : Int :=
  flatSum + schoolSum

/-- CBT-13 reflect roll: a reflectable spell cast at another
unit reflects when the chance is positive and the `Rat` roll in
`[0, 100)` (Rust `frand01() * 100`, `cast.rs:2135`) falls under
it (C++ `roll_chance_i`, `shared/Util.h:110` — integer roll
`0..99` under the same integral chance; granularity only,
EXC-CBT-16). `canReflect` is the call-site permission (C++
`CanReflect`, `Objects/SpellCaster.cpp:198`; Rust dispatch
always permits). Self casts never reflect (both). EXC-CBT-15
CLOSED by the 515 fix: on reflection the effect pass runs on
the caster only for unit casters with a non-gameobject
original (Rust reflect arm, `cast.rs`); gameobject casters —
or gameobject originals (trap shape) — stamp IMMUNE with no
chained hit (`Spells/Spell.cpp:1118-1146`, `:1379-1385`) —
retargeting is dispatch behavior outside this roll; the
`reflect` verdict and its chained result byte (NONE for unit
casters, IMMUNE for gameobject casters) are pinned in
`spellHitDispatch`. -/
def reflectOutcome (sameUnit canReflect reflectable : Bool)
    (chance : Int) (roll : Rat) : Bool :=
  !sameUnit && canReflect && reflectable && chance > 0
    && roll < (chance : Rat)

/-- CBT-14 pushback resist chance in percent points (Rust
`pushback_resist_chance` + `pushback_resisted`,
`cast.rs:1334-1367`; C++ `Spell::Delayed`/`DelayedChannel`,
`Spells/Spell.cpp:7547-7552`, :7579-7584`): `100` through the
not-lose-casting-time spell-mod (CBT-12), plus the
`RESIST_PUSHBACK` (149) aura sum, minus `100`. Rust truncates
the modded float to `i32` before the sum (`cast.rs:1354-1362`);
C++ mods an `int32` in place — percent-mod rounding can differ
by a point (EXC-CBT-16). The victim here is the caster whose
cast is being pushed; the players-only mod gate keys on them,
and only player casts are ever pushed (both). The delay amount
itself is cast-timer behavior, out of this seam. -/
def pushbackResistChance (victimIsPlayer ignoresCasterMods : Bool)
    (notLoseMods : ModSums) (resistPushbackSum : Int) : Int :=
  ratTrunc (moddedValue victimIsPlayer ignoresCasterMods
    notLoseMods 100) + resistPushbackSum - 100

/-- Pushback resist roll: resisted exactly when the chance
beats one `Nat` roll in `0..99` (Rust
`resist_chance > irand(0, 99)`, `cast.rs:1366`; C++
`roll_chance_i(resistChance)`, the same comparison). Chances
past `99` always resist and non-positive chances never do, on
both sides, with no clamp anywhere. -/
def pushbackResisted (chance : Int) (roll : Nat) : Bool :=
  chance > (roll : Int)

/-- Spell-hit dispatch order, RUST shape (Rust `cast.rs:2094-2230`):
evading creatures miss first, then immunity (other-unit only),
then reflection, then self casts, then by damage class —
melee/ranged take `meleeResult` unconditionally, `none` class
takes `none`, and magic takes `none` for positive spells, for
dead victims, for `IGNORE_RESISTANCES` spells, and for
`NO_SPELL_DEFENSE` creatures, else `magicResult`.
`evading` folds the creature + evade-mode tests (C++
`IsCreature()`, Rust `is_in_evade_mode`);
`meleeResult`/`magicResult` are the
`meleeSpellOutcome`/`magicOutcome` verdicts; `reflected` is the
`reflectOutcome` verdict (which already excludes self casts —
the input contract, as with the immunity fold); `immune` folds
the damage/spell immunity tests (their sets stay out).
`victimAlive`/`ignoreResist`/`noDefense` are the EXC-CBT-8
gates. C++ order differs
(`SpellCaster::SpellHitResult`, `Objects/SpellCaster.cpp:167-224`):
evade, spell immunity, self, target-aware positivity, damage
immunity, reflect, then class switch with `none` class hitting.
EXC-CBT-9 CLOSED by the evade-gate fix (was: no evade input in
the Rust spell dispatch; now the gate runs first per
`SpellCaster.cpp:169-171`, no self exclusion).
EXC-CBT-8 CLOSED by the magic auto-hit fix (was: no
dead/`IGNORE_RESISTANCES`/`NO_SPELL_DEFENSE` gates on the Rust
magic path and no `none`-class/self arms at dispatch; now the
gates run pre-roll in C++ order per
`SpellCaster.cpp:493-504`, `none` class hits per `:215-216`,
and self casts hit per `:179-180`).
EXC-CBT-14 (rest, NARROWED by the JEF-514 fix): the
port's positivity gate now runs after the self arm for every
damage class (C++ `SpellCaster.cpp:184` in dispatch order), so
positive melee/ranged spells take `none` without rolling
`meleeResult`. The input stays the holder-level pair verdict
(extraction-side); the per-effect-index half of the oracle gate
and the target-agnostic reflectability read above are kept.
On reflection the victim's entry is `reflect` (the
chained caster roll reads `none` for unit casters, C++
`Spells/Spell.cpp:1136-1139`, and `immune` with no chained
roll for gameobject casters or gameobject originals, `:1124-1131`;
Rust records exactly that pair, reflect arm, `cast.rs`). -/
def spellHitDispatch (evading immune sameUnit positive reflected : Bool)
    (victimAlive ignoreResist noDefense : Bool)
    (dmgClass : DmgClass) (meleeResult magicResult : SpellMiss) :
    SpellMiss :=
  if evading then .evade
  else if !sameUnit && immune then .immune
  else if reflected then .reflect
  else if sameUnit then .none
  else if positive then .none
  else match dmgClass with
    | .melee => meleeResult
    | .ranged => meleeResult
    | .magic =>
      if !victimAlive || ignoreResist || noDefense then .none
      else magicResult
    | .none => .none

end AzerothSpec.Combat
