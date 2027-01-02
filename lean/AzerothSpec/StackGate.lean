/-
Aura stacking gate — Lean 4 model (aura seam JEF-325, slice JEF-346).

Pins: each definition is pinned in its doc comment to the Rust
source and to the C++ parity oracle (VMaNGOS is Tier 1 truth; see
`agent-docs/spec-mapping.md`, reqs P-AUR-1..P-AUR-10 plus the
classification row P-AUR-15 and the slot row P-AUR-14). This file
models the RUST behavior branch-for-branch. Where Rust and C++
diverge, the divergence stays a named exception
(EXC-AUR-1..19, 23, 25 in this file) recorded at the exact
definition it touches; nothing is smoothed toward either side.
Theorems over this model and the golden-trace comparison against
Rust are the following slices.

The gate answers one application: given the victim's live
holders, does a new `(caster, spell)` application refresh in
place (or rebuild, for charged-only spells), get blocked,
displace held auras and land, or land fresh coexisting with
everything held? (`Verdict`.) The pipeline order
is Rust's `apply_spell_aura` order: duration suppression
(`AzerothSpec.Aura.initialDuration`, AU seam) first, then the
same-caster refresh, then the buff-shaped chain-rank compare,
then the exclusivity scan. Removal mechanics for the displaced
holders live in `AzerothSpec.RemovalFunnel`; the pairs named
here are removed there with remove-mode Default (EXC-AUR-22).

Rust sources:
* Apply pipeline, same-family exclusivity, chain-rank compare,
  refresh, holder construction:
  `vmangos-rs/crates/mangos-map/src/spells/aura.rs`
  (:2120-2342 gate, :2344-2361 pair removal, :2369-2405 rank
  compare, :2425-2710 apply + refresh + construct,
  :660-667 slot allocation, :2051-2067 set-stack)
* Spell rows, exclusivity classification, spec tables, rank and
  strength compares, positivity, chain nodes:
  `vmangos-rs/crates/mangos-spells/src/entry.rs`
  (:22-56 effect row, :286 duration, :694 simple value,
  :781-888 positivity + channeled, :961-966 chain node,
  :1127 chain lookup, :1267-1456 classification,
  :1501-1597 compares + tables)
* Effect/aura/target ids:
  `vmangos-rs/crates/mangos-spells/src/defines.rs`
* Holder record + apply-time stack 1 + slot bounds:
  `vmangos-rs/crates/mangos-entities/src/aura.rs`
  (:9-12 bounds, :85-165 holder)

C++ oracle: `Objects/Unit.cpp` apply/exclusivity spine
(:3378-3415 same-spell, :3594-3599 HoT promotion, :3632-3666
trigger links + passives, :3713-3714 HoT per-target,
:3741-3786 rank gates), `Spells/SpellEntry.cpp:13-169` +
`Spells/SpellEntry.h:109-172` (classification + tables),
`Spells/SpellMgr.cpp:1203-1207` (buff rank chain),
`Spells/SpellAuras.cpp:6607-6620` (slots), :7223-7227 (refresh
duration). All under `vmangos/src/game/`.

Idealizations, uniform across the file:

* Spell ids, caster GUIDs, attribute words, and the `u64`
  family-flags word are unbounded `Nat`; bit tests are `&&&`
  (see `hasBit`). Base points and durations are exact `Int`
  (Rust `i32`): no wraparound. The model agrees wherever the
  fixed-width arithmetic does not overflow.
* A spell row is the `SpellInfo` extraction record: exactly the
  `SpellEntry` fields the gate, the classification, and the
  compares read. `durationMs` is the precomputed
  `duration_ms(tables)` value (missing row 0, DBC -1 kept,
  otherwise the absolute column; entry.rs:286-292) — the DBC
  duration table itself stays caller-side, as in the cooldown
  seam. Effect slots arrive as a `List EffectInfo` in slot
  order; Rust's fixed three slots are read through `effectAt`
  with the zero slot past the end, matching the zero-filled
  DBC row. Apply-time computed amounts and modded periods for
  the fresh holder arrive as `AzerothSpec.Aura.EffectState`
  inputs built by `AzerothSpec.Aura.newEffectState` (AU-3).
* The spell store is an association list (`List SpellInfo`,
  first match by id, as in `AzerothSpec.Cooldown.Store`); the
  rank-chain table is a `List ChainNode`. Hash-map iteration
  order never enters: every scan here is over the victim's
  holder list in slot-append order, which Rust also uses.
* A held aura is `Held`: the timer seam's `Aura.Holder` (spell,
  caster, durations, effects) plus the stacking fields the
  timer model omits (slot, positivity, cancelable, stack).
  Refresh and fresh construction reuse `Aura.refreshHolder`
  and `Aura.newHolder` on the embedded holder verbatim.

DoseStack is built (EXC-AUR-1 closed): a same-caster
reapply of a stacking spell doses through `doseFirstHeld`
(stack +1 capped at `StackAmount`, clock restored from
max) under the same `refresh` verdict; plain spells
refresh in place and charged-only spells rebuild. A fresh
holder always starts at stack 1.
-/

import AzerothSpec.Aura

namespace AzerothSpec.StackGate

/-- Bit test on a flags word (Rust `flags & mask != 0`). -/
def hasBit (flags mask : Nat) : Bool :=
  flags &&& mask != 0

/-- `effect::APPLY_AURA` (defines.rs `effect` module). -/
def effectApplyAura : Nat := 6

/-- `effect::HEAL`. -/
def effectHeal : Nat := 10

/-- `effect::PERSISTENT_AREA_AURA`: builds a holder effect at
construct like `APPLY_AURA` (aura.rs:2530-2537). -/
def effectPersistentAreaAura : Nat := 27

/-- `effect::APPLY_AREA_AURA_PARTY`: builds a holder effect,
and its presence classifies a paladin spell as `Aura`
(entry.rs:1418-1424). -/
def effectApplyAreaAuraParty : Nat := 35

/-- `aura::DUMMY`. -/
def auraDummy : Nat := 4

/-- `aura::MOD_CONFUSE` (mage polymorph test). -/
def auraModConfuse : Nat := 5

/-- `aura::MOD_STUN` (single-stun positivity arm). -/
def auraModStun : Nat := 12

/-- `aura::OBS_MOD_HEALTH`. -/
def auraObsModHealth : Nat := 20

/-- `aura::OBS_MOD_MANA`. -/
def auraObsModMana : Nat := 21

/-- `aura::MOD_ROOT`. -/
def auraModRoot : Nat := 26

/-- `aura::MOD_STAT`. -/
def auraModStat : Nat := 29

/-- `aura::MOD_DECREASE_SPEED` (snare test). -/
def auraModDecreaseSpeed : Nat := 33

/-- `aura::MOD_INCREASE_HEALTH`. -/
def auraModIncreaseHealth : Nat := 34

/-- `aura::MOD_REGEN` (food test). -/
def auraModRegen : Nat := 84

/-- `aura::MOD_POWER_REGEN` (drink test). -/
def auraModPowerRegen : Nat := 85

/-- Channel-death-item aura id 86: named only inside
`exclusivity_allows` (`CHANNEL_DEATH_ITEM`, aura.rs:2180); no
`defines::aura` entry exists. -/
def auraChannelDeathItem : Nat := 86

/-- `aura::PERIODIC_DAMAGE_PERCENT`. -/
def auraPeriodicDamagePercent : Nat := 89

/-- `aura::MOD_MELEE_HASTE` (negative-haste test). -/
def auraModMeleeHaste : Nat := 138

/-- Tracker aura ids named only inside `spell_specific`
(entry.rs:1331-1333). -/
def auraTrackCreatures : Nat := 44

/-- See `auraTrackCreatures`. -/
def auraTrackResources : Nat := 45

/-- See `auraTrackCreatures`. -/
def auraTrackStealthed : Nat := 151

/-- Aura ids read only by the debuff-limit fallback
(`SpellAuraDefines.h`, via Rust `defines::aura`):
possess 2, periodic damage 3, charm 6, fear 7, threat 10,
taunt 11, damage done/taken 13/14, resistance 22,
disarm 67, stalked 68, language 75, damage-percent-taken 87,
prevents-fleeing 92, attack power 99, healing-pct 118,
ranged-AP-attacker-bonus 127, attacker-spell-crit 179. -/
def auraModPossess : Nat := 2
def auraPeriodicDamage : Nat := 3
def auraModCharm : Nat := 6
def auraModFear : Nat := 7
def auraModThreat : Nat := 10
def auraModTaunt : Nat := 11
def auraModDamageDone : Nat := 13
def auraModDamageTaken : Nat := 14
def auraModResistance : Nat := 22
def auraPeriodicLeech : Nat := 53
def auraModDisarm : Nat := 67
def auraModStalked : Nat := 68
def auraModLanguage : Nat := 75
def auraModDamagePercentTaken : Nat := 87
def auraPreventsFleeing : Nat := 92
def auraModAttackPower : Nat := 99
def auraModHealingPct : Nat := 118
def auraRangedAttackPowerAttackerBonus : Nat := 127
def auraModAttackerSpellCritChance : Nat := 179

/-- Aura ids read only by the exclusive-aura flag
(`SpellAuraDefines.h`, via Rust `defines::aura`):
healing-done 135, attack-power-pct 166,
ranged-attack-power-pct 167, ranged attack power 124,
water breathing 82, spell crit 57, resistance-pct 101,
resistance-exclusive 143. -/
def auraModHealingDone : Nat := 135
def auraModAttackPowerPct : Nat := 166
def auraModRangedAttackPowerPct : Nat := 167
def auraModRangedAttackPower : Nat := 124
def auraWaterBreathing : Nat := 82
def auraModSpellCritChance : Nat := 57
def auraModResistancePct : Nat := 101
def auraModResistanceExclusive : Nat := 143

/-- `SpellClassMask.h` CM0 bit indices read by the exclusive
flag (`IsFitToFamilyMask`): warlock imp buffs 23, shaman
strength-of-earth 16, warrior battle shout 16, paladin
blessing-of-might 1, paladin blessings 28, hunter
aspect-of-the-hawk 20. -/
def cfWarlockImpBuffs : Nat := 23
def cfShamanStrengthOfEarth : Nat := 16
def cfWarriorBattleShout : Nat := 16
def cfPaladinBlessingOfMight : Nat := 1
def cfPaladinBlessings : Nat := 28
def cfHunterAspectOfTheHawk : Nat := 20

/-- `effect::APPLY_AREA_AURA_PET` (need-slot arm). -/
def effectApplyAreaAuraPet : Nat := 119

/-- `effect::APPLY_AREA_AURA_FRIEND` (same-spell guard arm). -/
def effectApplyAreaAuraFriend : Nat := 128

/-- `effect::APPLY_AREA_AURA_ENEMY` (same-spell guard arm). -/
def effectApplyAreaAuraEnemy : Nat := 129

/-- `effect::APPLY_AREA_AURA_RAID` (same-spell guard arm). -/
def effectApplyAreaAuraRaid : Nat := 132

/-- `DebuffLimit` resolved at 1.12.1 (`World.cpp:980-989`;
Rust `MapConfig.debuff_limit` default): debuffs past this
count evict the least-important holder. -/
def debuffLimit : Nat := 16

/-- Spell family ids (`DBCEnums.h:198-208`): warrior 4,
druid 7, rogue 8. -/
def spellFamilyWarrior : Nat := 4
def spellFamilyDruid : Nat := 7
def spellFamilyRogue : Nat := 8

/-- `SPELL_ATTR_PASSIVE` (Attributes bit 6). -/
def attrPassive : Nat := 0x40

/-- `SPELL_ATTR_DO_NOT_DISPLAY` (Attributes bit 7): counted as
passive for the held-side gate only (aura.rs:2176, :2220),
not by the save filter. -/
def attrDoNotDisplay : Nat := 0x80

/-- `SPELL_ATTR_ALLOW_WHILE_MOUNTED` (tracker test). -/
def attrAllowWhileMounted : Nat := 0x01000000

/-- `SPELL_ATTR_AURA_IS_DEBUFF` (positivity veto). -/
def attrAuraIsDebuff : Nat := 0x04000000

/-- `SPELL_ATTR_ALLOW_WHILE_SITTING` (priest food test). -/
def attrAllowWhileSitting : Nat := 0x08000000

/-- `SPELL_ATTR_NO_AURA_CANCEL` (Attributes bit 31,
spells.rs:234-235): a positive holder is cancelable exactly
when this is clear (aura.rs:2485). -/
def attrNoAuraCancel : Nat := 0x80000000

/-- `SPELL_ATTR_EX_PREVENTS_ANIM` (snare veto). -/
def attrExPreventsAnim : Nat := 0x4000

/-- `SPELL_ATTR_EX_NO_AUTOCAST_AI` (tracker test). -/
def attrExNoAutocastAi : Nat := 0x20000

/-- `SPELL_ATTR_EX2_RETAIN_ITEM_CAST` (generic WellFed test). -/
def attrEx2RetainItemCast : Nat := 0x80000000

/-- `ATTR_EX3_DOT_STACKING_RULE` (AttributesEx3 bit 7,
aura.rs:2175): with the bit set, a same-spell PERIODIC_ENERGIZE
application from another caster stacks instead of replacing
(P-AUR-3). -/
def attrEx3DotStackingRule : Nat := 0x80

/-- `SPELL_ATTR_EX2_ALLOW_DEAD_TARGET` (AttributesEx2 bit 0,
`SpellDefines.h:853`): the spell may target dead units. -/
def attrEx2AllowDeadTarget : Nat := 0x1

/-- `SPELL_ATTR_EX3_ONLY_ON_GHOSTS` (AttributesEx3 bit 12,
`SpellDefines.h:905`): the death-only ghost shape. -/
def attrEx3OnlyOnGhosts : Nat := 0x1000

/-- `SPELL_ATTR_EX3_ALLOW_AURA_WHILE_DEAD` (AttributesEx3 bit 20,
`SpellDefines.h:914`): death-persistent auras land on and
survive dead victims. -/
def attrEx3AllowAuraWhileDead : Nat := 0x100000

/-- Hardcoded death-only spell id (BG "Waiting to Resurrect",
`SpellEntry.h:879`, cast at `Player.cpp` repop). -/
def deathOnlySpellId : Nat := 2584

/-- `SPELL_CUSTOM_ALLOW_STACK_BETWEEN_CASTER` (customFlags
bit 0, aura.rs:2177). EXC-AUR-3 (CLOSED by JEF-588):
cross-caster same-spell ALLOW pairs replace to 1 holder
(C++ `Unit.cpp:3347`; refresh impossible cross-caster).
Cross-caster ALLOW_STACK dosing is still
unbuilt (JEF-533; the dose arm is same-caster only) — the
staged shape is non-stacking, so the scan displaces. -/
def customAllowStackBetweenCaster : Nat := 0x1

/-- `SPELL_CUSTOM_SEPARATE_AURA_PER_CASTER` (customFlags
bit 12, aura.rs:2178; P-AUR-2). -/
def customSeparateAuraPerCaster : Nat := 0x1000

/-- Custom positivity overrides (entry.rs:828-834). -/
def customNegative : Nat := 0x2

/-- See `customNegative`. -/
def customPositive : Nat := 0x4

/-- `AuraInterruptFlags` standing-cancels bit (food/drink
test, entry.rs:1324). -/
def auraInterruptStandingCancels : Nat := 0x40000

/-- `SPELL_INTERRUPT_FLAG_COMBAT` (priest food test). -/
def interruptFlagCombat : Nat := 0x8

/-- `target::UNIT_CASTER` (defines.rs:427); also the save
filter's single-target heuristic value (P-AUR-16, in
`RemovalFunnel`). -/
def targetUnitCaster : Nat := 1

/-- `target::UNIT_ENEMY` (defines.rs:436). -/
def targetUnitEnemy : Nat := 6

/-- Spell family ids read by `spellSpecific`
(entry.rs:1311-1318). -/
def familyGeneric : Nat := 0

/-- See `familyGeneric`. -/
def familyMage : Nat := 3

/-- See `familyGeneric`. -/
def familyWarrior : Nat := 4

/-- See `familyGeneric`. -/
def familyWarlock : Nat := 5

/-- See `familyGeneric`. -/
def familyPriest : Nat := 6

/-- See `familyGeneric`. -/
def familyHunter : Nat := 9

/-- See `familyGeneric`. -/
def familyPaladin : Nat := 10

/-- See `familyGeneric`. -/
def familyShaman : Nat := 11

/-- See `familyGeneric`. -/
def familyDruid : Nat := 7

/-- See `familyGeneric`. -/
def familyRogue : Nat := 8

/-- Potion family id (`DBCEnums.h:198-208`): potions stack. -/
def familyPotion : Nat := 13

/-- Spell family 2 is unused (`DBCEnums.h`): no
`spellSpecific` arm and no C++ IsNoStack family-switch arm key
on it. The NS fixture pair lives here. -/
def familyUnused : Nat := 2

/-- `effect::DUMMY` (defines.rs `effect` module). -/
def effectDummy : Nat := 3

/-- `aura::ADD_FLAT_MODIFIER` (the generic-icon arm reads it
and the pct twin below). -/
def auraAddFlatModifier : Nat := 107

/-- `aura::ADD_PCT_MODIFIER`. -/
def auraAddPctModifier : Nat := 108

/-- `SPELL_ATTR_EX_AURA_UNIQUE` (AttributesEx bit 11). -/
def attrExAuraUnique : Nat := 0x800

/-- Hardcoded resurrection-sickness spell id
(`SharedDefines.h:1183`). -/
def resurrectionSicknessSpellId : Nat := 15007

/-- `MAX_POSITIVE_AURAS` (mangos-entities aura.rs:10):
positive holders take slots `0..32` (P-AUR-14). -/
def maxPositiveAuras : Nat := 32

/-- `MAX_AURAS` (mangos-entities aura.rs:9): negative holders
take slots `32..48` (P-AUR-14). -/
def maxAuras : Nat := 48

/-- `NULL_AURA_SLOT` (mangos-entities aura.rs:12): the slot a
holder keeps when its range is full and no eviction freed
one — the holder still lands (EXC-AUR-23 closed at
`limitEvict`: participants evict first). -/
def nullAuraSlot : Nat := 0xFF

/-- Aura-family exclusivity classes (Rust `SpellSpecific`,
entry.rs:1267-1293). Only the classes the stacking rules name
are reachable from `spellSpecific`; everything else is
`normal`. The elixir classes are declared but unreachable
(EXC-AUR-13 at `spellSpecific`). -/
inductive SpellSpecific where
  /-- Default class: no spec gate applies. -/
  | normal
  /-- Paladin seals: one per target. -/
  | seal
  /-- Paladin blessings: one per caster, one rank chain. -/
  | blessing
  /-- Paladin party auras. -/
  | aura
  /-- Hunter stings. -/
  | sting
  /-- Warlock curses. -/
  | curse
  /-- Hunter aspects. -/
  | aspect
  /-- Tracking spells: one per target. -/
  | tracker
  /-- Warlock armors (visual/icon pair). -/
  | warlockArmor
  /-- Mage armors. -/
  | mageArmor
  /-- Shaman elemental shields. -/
  | elementalShield
  /-- Mage polymorph shape. -/
  | magePolymorph
  /-- Warrior shouts. -/
  | positiveShout
  /-- Paladin judgements. -/
  | judgement
  /-- Battle elixirs (unreachable, EXC-AUR-13). -/
  | battleElixir
  /-- Guardian elixirs (unreachable, EXC-AUR-13). -/
  | guardianElixir
  /-- Flask elixirs (unreachable, EXC-AUR-13). -/
  | flaskElixir
  /-- Well-fed food buffs (no spec gate reads it, EXC-AUR-6). -/
  | wellFed
  /-- Eating. -/
  | food
  /-- Drinking. -/
  | drink
  /-- Eating and drinking in one spell. -/
  | foodAndDrink
  /-- Single negative melee-haste aura: strongest wins. -/
  | negativeHaste
  /-- Single decrease-speed aura: strongest wins. -/
  | snare
deriving DecidableEq

/-- Rust discriminant of each class (entry.rs:1270-1292),
recorded for trace emission. -/
def specificCode : SpellSpecific → Nat
  | .normal => 0
  | .seal => 1
  | .blessing => 2
  | .aura => 3
  | .sting => 4
  | .curse => 5
  | .aspect => 6
  | .tracker => 7
  | .warlockArmor => 8
  | .mageArmor => 9
  | .elementalShield => 10
  | .magePolymorph => 11
  | .positiveShout => 12
  | .judgement => 13
  | .battleElixir => 14
  | .guardianElixir => 15
  | .flaskElixir => 16
  | .wellFed => 19
  | .food => 20
  | .drink => 21
  | .foodAndDrink => 22
  | .negativeHaste => 23
  | .snare => 24

/-- One effect slot, gate-relevant fields of Rust
`SpellEffectData` (entry.rs:22-56). Dice/level/amplitude
fields never enter the gate and are omitted; the apply-time
amount snapshot is AU-seam state (`Aura.EffectState`). -/
structure EffectInfo where
  /-- `Effect[]` id (0 = empty slot). -/
  effect : Nat
  /-- `EffectApplyAuraName[]` aura type id. -/
  applyAuraName : Nat
  /-- `EffectBasePoints[]`. -/
  basePoints : Int
  /-- `EffectBaseDice[]` (the `simpleValue` addend). -/
  baseDice : Nat
  /-- `EffectImplicitTargetA[]`. -/
  implicitTargetA : Nat
  /-- `EffectImplicitTargetB[]`. -/
  implicitTargetB : Nat
  /-- `EffectTriggerSpell[]` (0 = none). -/
  triggerSpell : Nat
deriving DecidableEq

/-- The empty effect slot (DBC zero fill). -/
def zeroEffect : EffectInfo where
  effect := 0
  applyAuraName := 0
  basePoints := 0
  baseDice := 0
  implicitTargetA := 0
  implicitTargetB := 0
  triggerSpell := 0

/-- One spell row, gate-relevant fields of Rust `SpellEntry`
(entry.rs:58-184). `procCharges` routes a same-caster reapply
(`refreshRoute`: nonzero with zero `stackAmount` rebuilds the
holder instead of refreshing in place); `stackAmount` is the
dose cap a stacking reapply doses toward (EXC-AUR-1 and
EXC-AUR-2 both closed: the gate consults both fields). -/
structure SpellInfo where
  /-- Spell id. -/
  id : Nat
  /-- Dispel type (fields[5]). -/
  dispel : Nat
  /-- Attributes word. -/
  attributes : Nat
  /-- AttributesEx word. -/
  attributesEx : Nat
  /-- AttributesEx2 word. -/
  attributesEx2 : Nat
  /-- AttributesEx3 word. -/
  attributesEx3 : Nat
  /-- Spell interrupt flags (priest food test). -/
  interruptFlags : Nat
  /-- Aura interrupt flags (food test; strip in
  `RemovalFunnel`). -/
  auraInterruptFlags : Nat
  /-- Proc charges DBC value (read by `refreshRoute`:
  nonzero with zero `stackAmount` rebuilds the holder;
  EXC-AUR-2 closed). -/
  procCharges : Nat
  /-- Base level (judgement test reads `≠ 0`). -/
  baseLevel : Nat
  /-- Stack amount DBC value: the dose cap
  (`refreshRoute` reads it — nonzero doses — and
  `doseFirstHeld` caps the dosed stack at it;
  EXC-AUR-1 closed, EXC-AUR-2 stack half closed). -/
  stackAmount : Nat
  /-- Effect slots in slot order (Rust fixed three). -/
  effects : List EffectInfo
  /-- Spell visual id (warlock-armor + old-judgement tests). -/
  spellVisual : Nat
  /-- Spell icon id. -/
  spellIconId : Nat
  /-- Active icon id (hunter-aspect test keys on 122). -/
  activeIconId : Nat
  /-- Spell family name id. -/
  spellFamilyName : Nat
  /-- Spell family flags (`u64` in Rust). -/
  spellFamilyFlags : Nat
  /-- Prevention type (polymorph test reads `= 1`). -/
  preventionType : Nat
  /-- customFlags word (stack bits + positivity overrides). -/
  custom : Nat
  /-- Precomputed `duration_ms(tables)` (entry.rs:286-292):
  the snare strength tiebreak input. -/
  durationMs : Int
deriving DecidableEq

/-- Effect slot read with the zero slot past the end (Rust
indexes the fixed `[SpellEffectData; 3]` array). -/
def effectAt (spell : SpellInfo) (i : Nat) : EffectInfo :=
  (spell.effects[i]?).getD zeroEffect

/-- Spell-store lookup by id, first match (Rust
`stores.spells.get`, a hash map with unique ids). -/
def lookupSpell (store : List SpellInfo) (spellId : Nat) :
    Option SpellInfo :=
  store.find? (fun s => s.id = spellId)

/-- Enemy-shaped implicit targets (entry.rs:785-787:
`UNIT_ENEMY` plus the enemy AoE location modes 15/16/24/28/53). -/
def isEnemyTarget (targetA : Nat) : Bool :=
  targetA = targetUnitEnemy || targetA = 15 || targetA = 16
    || targetA = 24 || targetA = 28 || targetA = 53

/-- Positive-target test (Rust `is_positive_target`,
entry.rs:781-796): enemy A modes are negative; mode 22
(LOCATION_CASTER_SRC) is positive only for party/friend/script
B modes 33/30/7; a nonzero B recurses once as `(B, 0)` —
unfolded here, since the recursive call sees B `0` and answers
by the same two tests. -/
def isPositiveTarget (targetA targetB : Nat) : Bool :=
  if isEnemyTarget targetA then false
  else if targetA = 22 then
    (targetB = 33 || targetB = 30 || targetB = 7)
  else if targetB ≠ 0 then
    (!isEnemyTarget targetB && targetB ≠ 22)
  else true

/-- Simple value: base points + base dice (Rust
`simple_value`, entry.rs:694-701; the dice addend is the
`u32 as i32` cast, exact while it stays in `i32` range). -/
def simpleValue (spell : SpellInfo) (i : Nat) : Int :=
  let eff := effectAt spell i
  eff.basePoints + (eff.baseDice : Int)

/-- Per-effect positivity subset (Rust `is_positive_effect`,
entry.rs:826-874): custom-bit overrides, then the aura-type
arms, then the positive-target fallback and the debuff
attribute veto. The Rust doc records the unmodeled oracle arms
(family/dummy/script/trigger recursion) as a permanent subset
deviation from C++ `IsPositiveEffect`
(`SpellEntry.cpp:795`); the subset is ported as-is. -/
def isPositiveEffect (spell : SpellInfo) (i : Nat) : Bool :=
  if hasBit spell.custom customPositive then true
  else if hasBit spell.custom customNegative then false
  else
    let eff := effectAt spell i
    let early : Option Bool :=
      if eff.effect = effectHeal then some true
      else if eff.effect = effectApplyAura then
        if eff.applyAuraName = auraModStat then
          (if simpleValue spell i < 0 then some false else none)
        else if eff.applyAuraName = auraModIncreaseHealth then
          some true
        else if eff.applyAuraName = auraModStun then
          (if i = 0 && (effectAt spell 1).effect = 0
              && (effectAt spell 2).effect = 0
            then some false else none)
        else if eff.applyAuraName = auraModRoot
            || eff.applyAuraName = auraPeriodicDamagePercent then
          some false
        else if eff.applyAuraName = Aura.auraPeriodicDamage
            && eff.implicitTargetA = targetUnitCaster then
          some false
        else none
      else none
    match early with
    | some b => b
    | none =>
      if !isPositiveTarget eff.implicitTargetA eff.implicitTargetB
        then false
      else if hasBit spell.attributes attrAuraIsDebuff then false
      else true

/-- Holder positivity (Rust `is_positive_spell`,
entry.rs:877-879): every nonempty effect slot positive. Drives
the slot range (`allocSlot`) and cancelability (`freshHeld`). -/
def isPositiveSpell (spell : SpellInfo) : Bool :=
  [0, 1, 2].all (fun i =>
    (effectAt spell i).effect = 0 || isPositiveEffect spell i)

/-- Channeled shape (Rust `is_channeled`, entry.rs:884-886):
either channeled AttributesEx bit (0x04 or 0x40). Read by
P-AUR-1 and by the save filter. -/
def isChanneled (spell : SpellInfo) : Bool :=
  hasBit spell.attributesEx (0x4 ||| 0x40)

/-- Any effect slot carries this aura type (Rust `has_aura`,
entry.rs:1493-1495): tests the aura name alone, whatever the
effect kind. -/
def hasAuraType (spell : SpellInfo) (auraType : Nat) : Bool :=
  spell.effects.any (fun eff => eff.applyAuraName = auraType)

/-- Exactly one aura shape present (Rust `has_single_aura`,
entry.rs:1497-1508): some slot carries the type and no other
`APPLY_AURA` slot carries a different type. -/
def hasSingleAura (spell : SpellInfo) (auraType : Nat) : Bool :=
  spell.effects.any (fun eff => eff.applyAuraName = auraType)
    && spell.effects.all (fun eff =>
      eff.applyAuraName = auraType || eff.effect ≠ effectApplyAura)

/-- Seal shape (Rust `is_seal_spell`, entry.rs:1460-1466):
paladin family with any seal family flag (Crusader 0x200,
Command 0x2000000, generic seals 0x8000000). U-AUR-3: the
seal/elemental-shield bodies were not compared against C++
in the inventory; the Rust shape is modeled. -/
def isSealSpell (spell : SpellInfo) : Bool :=
  spell.spellFamilyName = familyPaladin
    && hasBit spell.spellFamilyFlags
      (0x200 ||| 0x2000000 ||| 0x8000000)

/-- Elemental-shield shape (Rust `is_elemental_shield`,
C++ `IsElementalShield` via `IsFitToFamilyMask`): the T2
proc shield 23552, or any spell carrying the Lightning
Shield bit 10 (0x400) — bit-only, no family gate. -/
def isElementalShield (spell : SpellInfo) : Bool :=
  spell.id = 23552 || hasBit spell.spellFamilyFlags 0x400

/-- Family-arm half of the classification (Rust
`spell_specific` match, entry.rs:1336-1430): `none` falls
through to the family-blind tail tests in `spellSpecific`,
exactly like a Rust arm that returns nothing. -/
def specificByFamily (spell : SpellInfo) : Option SpellSpecific :=
  if spell.spellFamilyName = familyGeneric then
    -- Aspect of the Beast rides the generic family.
    if spell.id = 13161 then some .aspect
    else if hasBit spell.auraInterruptFlags
        auraInterruptStandingCancels then
      let food := spell.effects.any (fun eff =>
        eff.applyAuraName = auraModRegen
          || eff.applyAuraName = auraObsModHealth)
      let drink := spell.effects.any (fun eff =>
        eff.applyAuraName = auraModPowerRegen
          || eff.applyAuraName = auraObsModMana)
      if food && drink then some .foodAndDrink
      else if food then some .food
      else if drink then some .drink
      else none
    else if hasBit spell.attributesEx2 attrEx2RetainItemCast then
      some .wellFed
    else none
  else if spell.spellFamilyName = familyMage then
    if hasBit spell.spellFamilyFlags 0x12000000 then
      some .mageArmor
    else if (effectAt spell 0).applyAuraName = auraModConfuse
        && spell.preventionType = 1 then
      some .magePolymorph
    else none
  else if spell.spellFamilyName = familyWarrior then
    if hasBit spell.spellFamilyFlags 0x8000010000 then
      some .positiveShout
    else none
  else if spell.spellFamilyName = familyWarlock then
    if spell.dispel = 2 then some .curse else none
  else if spell.spellFamilyName = familyPriest then
    if hasBit spell.attributes attrAllowWhileSitting
        && hasBit spell.interruptFlags interruptFlagCombat
        && (spell.spellIconId = 52 || spell.spellIconId = 79) then
      some .wellFed
    else none
  else if spell.spellFamilyName = familyHunter then
    if spell.dispel = 4 then some .sting
    else if spell.activeIconId = 122 && spell.id ≠ 75 then
      some .aspect
    else none
  else if spell.spellFamilyName = familyPaladin then
    if isSealSpell spell then some .seal
    else if hasBit spell.spellFamilyFlags 0x10000100 then
      some .blessing
    else if hasBit spell.spellFamilyFlags 0x20180400
        && spell.baseLevel ≠ 0 then
      some .judgement
    else if spell.spellIconId = 561 && spell.spellVisual = 5652 then
      some .judgement
    else if spell.effects.any
        (fun eff => eff.effect = effectApplyAreaAuraParty) then
      some .aura
    else none
  else if spell.spellFamilyName = familyShaman
      && isElementalShield spell then
    some .elementalShield
  else none

/-- P-AUR-15: exclusivity classification (Rust
`spell_specific`, entry.rs:1308-1456; C++
`GetSpellSpecific`, SpellEntry.cpp:13-169): the family arms
(`specificByFamily`), then the warlock-armor visual pair,
trackers, single negative-haste, and single snare tests, else
`normal`.

EXC-AUR-13 (kept, recorded in the Rust doc at
entry.rs:1300-1307): potion/elixir specifics need the
`spell_elixir` table, which is never loaded, so battle,
guardian, and flask elixirs all stay `normal` here and the
elixir arms of `isSingleFromPerTarget` are unreachable.
EXC-AUR-10 (closed by the JEF-534 arm 3 fix): the
Blessing-of-Light spell list (`Unit.cpp:3676-3680`) is ported
as `isBlessingOfLight`, read in the same-spell cross-caster
arm — listed ranks displace, every other same-spell pair
runs `sameSpellReplaces`. -/
def spellSpecific (spell : SpellInfo) : SpellSpecific :=
  match specificByFamily spell with
  | some spec => spec
  | none =>
    if spell.spellVisual = 130 && spell.spellIconId = 89 then
      .warlockArmor
    else if (hasAuraType spell auraTrackCreatures
        || hasAuraType spell auraTrackResources
        || hasAuraType spell auraTrackStealthed)
        && (hasBit spell.attributesEx attrExNoAutocastAi
          || hasBit spell.attributes attrAllowWhileMounted) then
      .tracker
    else if hasSingleAura spell auraModMeleeHaste
        && spell.effects.any (fun eff =>
          eff.applyAuraName = auraModMeleeHaste
            && eff.basePoints < 0) then
      .negativeHaste
    else if hasSingleAura spell auraModDecreaseSpeed
        && !hasBit spell.attributesEx attrExPreventsAnim then
      .snare
    else .normal

/-- P-AUR-6 (table): one aura per target across casters
(Rust `is_single_from_per_target`, entry.rs:1573-1597; C++
SpellEntry.h:109-172). EXC-AUR-6 (closed by the JEF-534 arm 1
fix): `wellFed` rides the table (`SpellEntry.h:153`), so a
held well-fed buff drops to a well-fed newcomer; food and
well-fed never gate each other (`:163-168` omit the cross
arms). The elixir arms are unreachable (EXC-AUR-13) but
ported, since the table is also the C++ shape. -/
def isSingleFromPerTarget (a b : SpellSpecific) : Bool :=
  match a with
  | .seal | .tracker | .warlockArmor | .mageArmor
  | .elementalShield | .magePolymorph | .wellFed
  | .negativeHaste | .snare => a = b
  | .battleElixir => b = .battleElixir || b = .flaskElixir
  | .guardianElixir => b = .guardianElixir || b = .flaskElixir
  | .flaskElixir =>
    b = .battleElixir || b = .guardianElixir || b = .flaskElixir
  | .food => b = .food || b = .foodAndDrink
  | .drink => b = .drink || b = .foodAndDrink
  | .foodAndDrink =>
    b = .food || b = .drink || b = .foodAndDrink
  | _ => false

/-- P-AUR-6 (table): one aura per caster per target (Rust
`is_single_from_per_target_per_caster`, entry.rs:1552-1560):
same class, and the class must be one of blessing, aura,
sting, curse, aspect, positiveShout, judgement. The caller
adds the same-caster conjunct. -/
def isSingleFromPerTargetPerCaster (a b : SpellSpecific) : Bool :=
  match a with
  | .blessing | .aura | .sting | .curse | .aspect
  | .positiveShout | .judgement => a = b
  | _ => false

/-- P-AUR-7 (table): one rank chain per target across casters,
strongest wins (Rust `is_single_ranks_per_target`,
entry.rs:1563-1568): same class among blessing, aura, curse,
aspect, judgement. The caller adds cross-caster + chained. -/
def isSingleRanksPerTarget (a b : SpellSpecific) : Bool :=
  match a with
  | .blessing | .aura | .curse | .aspect | .judgement => a = b
  | _ => false

/-- First-slot rank difference scan for `compareAuraRanks`
over the fixed slot indices. -/
def rankDiffAt (newSpell held : SpellInfo) : List Nat → Option Int
  | [] => none
  | i :: rest =>
    let a := effectAt newSpell i
    let b := effectAt held i
    if a.effect ≠ 0 && a.effect = b.effect then
      let diff := a.basePoints - b.basePoints
      some (if simpleValue newSpell i < 0
          && simpleValue held i < 0 then -diff else diff)
    else rankDiffAt newSpell held rest

/-- Aura-rank compare (Rust `compare_aura_ranks`,
entry.rs:1501-1519): negative when the new spell is the weaker
rank, positive when stronger, 0 for the same spell or no
shared nonempty effect slot. Only the FIRST slot whose effect
ids agree decides; when both simple values there are negative
(debuff ranks) the difference flips sign, so a more negative
base reads stronger. Read by P-AUR-5, P-AUR-6, P-AUR-7. -/
def compareAuraRanks (newSpell held : SpellInfo) : Int :=
  if newSpell.id = held.id then 0
  else (rankDiffAt newSpell held [0, 1, 2]).getD 0

/-- Snare/haste strength compare (Rust
`compare_spell_specific_auras`, entry.rs:1522-1548): true when
some shared `APPLY_AURA` aura type has the new spell strictly
stronger (more negative against a negative held base, larger
against a nonnegative one), or equal with at least the held
duration. The same spell never qualifies. Durations are the
`durationMs` extraction fields, as Rust passes
`duration_ms(tables)` for both sides (aura.rs:2313-2317). -/
def compareSpellSpecificAuras (newSpell held : SpellInfo) : Bool :=
  if newSpell.id = held.id then false
  else newSpell.effects.any (fun a =>
    held.effects.any (fun b =>
      a.effect = effectApplyAura && a.effect = b.effect
        && a.applyAuraName = b.applyAuraName
        && ((a.basePoints < b.basePoints && b.basePoints < 0)
          || (a.basePoints > b.basePoints && b.basePoints ≥ 0)
          || (a.basePoints = b.basePoints
            && newSpell.durationMs ≥ held.durationMs))))

/-- One rank-chain row (Rust `SpellChainNode`,
entry.rs:961-966): the chain head and this spell's rank.
`prev`/`req` never enter the gate and are omitted. -/
structure ChainNode where
  /-- Chained spell id (the table key). -/
  spellId : Nat
  /-- First spell of the chain (`first`). -/
  first : Nat
  /-- Rank within the chain. -/
  rank : Nat
deriving DecidableEq

/-- Chain lookup by spell id, first match (Rust
`chain_node`, entry.rs:1127). -/
def chainNode (chains : List ChainNode) (spellId : Nat) :
    Option ChainNode :=
  chains.find? (fun n => n.spellId = spellId)

/-- Same-chain test (Rust `same_chain` closure,
aura.rs:2195-2205): identical ids are chained outright;
otherwise both spells need chain rows with equal heads.
EXC-AUR-8 (kept): the relation is chain-table only — two
ranks with no loaded chain rows are unrelated here however
their DBC rows look, so every rank gate below silently
passes them by. -/
def sameChain (chains : List ChainNode) (a b : Nat) : Bool :=
  if a = b then true
  else match chainNode chains a, chainNode chains b with
    | some x, some y => x.first = y.first
    | _, _ => false

/-- Periodic aura types excluded from the buff rank shape
(Rust `is_rank_replacement_shaped` match, aura.rs:2126-2138):
the eleven periodic types. A spell whose positive aura
effects are all periodic is not buff-shaped, so its rank
chain never enters `chainRankCompare`. -/
def rankShapePeriodicAuras : List Nat :=
  [Aura.auraPeriodicDamage, auraPeriodicDamagePercent,
   Aura.auraPeriodicHeal, Aura.auraPeriodicLeech,
   Aura.auraPeriodicTriggerSpell, Aura.auraPeriodicEnergize,
   auraObsModHealth, auraObsModMana,
   Aura.auraPeriodicHealthFunnel, Aura.auraPeriodicManaLeech,
   Aura.auraPowerBurnMana]

/-- P-AUR-8 (shape): buff-shaped for rank replacement (Rust
`is_rank_replacement_shaped`, aura.rs:2120-2140): at least one
positive, non-periodic `APPLY_AURA` effect. Whole-spell
positivity is deliberately not used — a buff carrying a
hostile DUMMY leg still qualifies. -/
def isRankReplacementShaped (spell : SpellInfo) : Bool :=
  [0, 1, 2].any (fun i =>
    let eff := effectAt spell i
    eff.effect = effectApplyAura && isPositiveEffect spell i
      && !rankShapePeriodicAuras.contains eff.applyAuraName)

/-- Which of the new spell's effect slots build holder
effects (Rust construct loop filter): APPLY_AURA,
APPLY_AREA_AURA_PARTY, and PERSISTENT_AREA_AURA slots with a
nonzero aura type, as a slot-index list. The amounts inside
those effects are AU-seam snapshot state; the gate needs
only which slots are present (the all-absent suppression in
`Aura.newHolder`). Lives ahead of `sameSpellReplaces`,
which reads it for new-side presence. -/
def presentEffectSlots (spell : SpellInfo) : List Nat :=
  [0, 1, 2].filter (fun i =>
    let eff := effectAt spell i
    (eff.effect = effectApplyAura
      || eff.effect = effectApplyAreaAuraParty
      || eff.effect = effectPersistentAreaAura)
      && eff.applyAuraName ≠ 0)

/-- Same-spell cross-caster stacking types (Rust same-spell
arm match, aura.rs:4045-4064): an `APPLY_AURA` effect with one
of these aura types never makes `sameSpellReplaces` replace
the other caster's holder. Same-spell HoTs (PERIODIC_HEAL,
OBS_MOD_HEALTH) still displace ahead of that test via the
`hasHot` arm in `scanOne` (C++ `Unit.cpp:3668-3672`,
JEF-589). PERIODIC_ENERGIZE is the eleventh
arm, gated on AttributesEx3 in `sameSpellReplaces`.
PERIODIC_TRIGGER_SPELL is absent (JEF-575 closed EXC-AUR-28):
C++ `Unit.cpp:3396-3415` never lists it, so trigger shapes
fall to default and replace. -/
def dotStackAuras : List Nat :=
  [auraDummy, Aura.auraPeriodicDamage, auraPeriodicDamagePercent,
   Aura.auraPeriodicHeal, Aura.auraPeriodicLeech,
   auraObsModHealth, auraObsModMana,
   Aura.auraPeriodicManaLeech, Aura.auraPowerBurnMana,
   auraChannelDeathItem]

/-- P-AUR-3: same-spell different-caster replace test (Rust
aura.rs:4010-4064; C++ Unit.cpp:3396-3415): the new spell
replaces the held holder exactly when some guard-family
effect (`APPLY_AURA` + area 35/119/128/132/129) falls
outside the stacking list — non-periodic buff and debuff
shapes replace, damage-over-time shapes stack per caster
(P-AUR-10 is this test returning false with no other gate
firing). PERIODIC_ENERGIZE replaces only while the
AttributesEx3 DoT-stacking bit is clear. Both sides must be
present at the scanned index (C++ Unit.cpp:3390): the held
holder carries the effect (`heldFx`) and the new holder
builds one there (the construct-guard shape over
guard-family effects — the new holder itself is built after
the scan, so this side reads the proto).

EXC-AUR-4 (CLOSED by JEF-576): new-side presence used to
cover the `APPLY_AURA` family only, so a cross-caster
same-spell area effect always coexisted where C++ would
replace a presence-holding pair; the guard now scans the
C++ `IsAreaAuraEffect` family (35/119/128/132/129), and the
PARTY pair displaces. `PERSISTENT_AREA_AURA` (27) stays out
of the guard: C++ `Unit.cpp:3339` skips the scan for
persistent holders, and that skip is EXC-AUR-14's (JEF-536).
EXC-AUR-9 (CLOSED by JEF-589): a same-spell HoT from
another caster displaces via the `hasHot` arm in `scanOne`
(C++ `Unit.cpp:3668-3672`) — PERIODIC_HEAL stays on the
stacking list, so `sameSpellReplaces` still returns false
for it and different-spell DoT pairs still stack. The 1.x
HoT-per-target promotion (`hasHot`) still governs chained
different-spell HoTs. EXC-AUR-17 (kept): the
channel-death-item skip tests the NEW spell's effects only;
there is no held-side skip for a held death-item aura. -/
def sameSpellReplaces (spell : SpellInfo)
    (heldFx : List (Option Aura.EffectState)) : Bool :=
  [0, 1, 2].any (fun i =>
    let heldPresent := match heldFx[i]? with
      | some (some _) => true
      | _ => false
    let eff := effectAt spell i
    let newPresent := (presentEffectSlots spell).contains i
      && (eff.effect = effectApplyAura
        || eff.effect = effectApplyAreaAuraParty
        || eff.effect = effectApplyAreaAuraPet
        || eff.effect = effectApplyAreaAuraFriend
        || eff.effect = effectApplyAreaAuraRaid
        || eff.effect = effectApplyAreaAuraEnemy)
    if !heldPresent || !newPresent then false
    else if dotStackAuras.contains eff.applyAuraName then false
    else if eff.applyAuraName = Aura.auraPeriodicEnergize then
      !hasBit spell.attributesEx3 attrEx3DotStackingRule
    -- JEF-575 U3 residual: the default arm replaces
    -- unconditionally, but C++ `Unit.cpp:3410-3413` sets
    -- `stop = !DOT_STACKING_RULE` -- an Ex3-carrying
    -- default-arm spell coexists there. Pinned
    -- (`sameSpellReplaces_ex3_default_pin`), not fixed:
    -- no DBC census of such spells.
    else true)

/-- Passive cross-caster pass (Rust `exclusivity_allows`,
aura.rs; C++ `Unit::RemoveNoStackAurasDueToAuraHolder`,
`Unit.cpp:3646-3666`, JEF-536 arm 2): a held
passive/`DO_NOT_DISPLAY` holder from another caster coexists
with the new apply when neither side carries
`APPLY_AREA_AURA_PARTY` (new-side `Unit.cpp:3618`,
held-side `:3651`). PARTY-involved pairs fall through to the
`:3653-3661` rank check in `scanOne` (JEF-533 arm 3). -/
def passiveCrossCasterPass (store : List SpellInfo)
    (newSpell : SpellInfo) (heldId : Nat) : Bool :=
  match lookupSpell store heldId with
  | none => false
  | some proto =>
    hasBit proto.attributes (attrPassive ||| attrDoNotDisplay)
      && !(newSpell.effects.any
        (fun eff => eff.effect = effectApplyAreaAuraParty))
      && !(proto.effects.any
        (fun eff => eff.effect = effectApplyAreaAuraParty))

/-- Nonzero trigger spells of a spell, in slot order (Rust
`new_triggers`, aura.rs:2183-2188). -/
def triggersOf (spell : SpellInfo) : List Nat :=
  spell.effects.filterMap (fun eff =>
    if eff.triggerSpell ≠ 0 then some eff.triggerSpell else none)

/-- P-AUR-9 (shape): heal-over-time presence (Rust
`new_has_hot`, aura.rs:2189-2193): an `APPLY_AURA`
PERIODIC_HEAL or OBS_MOD_HEALTH effect. Promotes a chained
pair into the per-target gate in `exclusivityScan`
(aura.rs:2304; C++ Unit.cpp:3594-3599 + :3713-3714). -/
def hasHot (spell : SpellInfo) : Bool :=
  spell.effects.any (fun eff =>
    eff.effect = effectApplyAura
      && (eff.applyAuraName = Aura.auraPeriodicHeal
        || eff.applyAuraName = auraObsModHealth))

/-- Periodic-damage presence (C++ `Unit.cpp:3594-3605`
`dmgPeriodic`): an `APPLY_AURA` periodic-damage, -percent, or
-leech effect. Gates the `:3762-3766` cross-caster carve-out
in `exclusivityScan` (JEF-533 arm 2). -/
def hasPeriodicDamage (spell : SpellInfo) : Bool :=
  spell.effects.any (fun eff =>
    eff.effect = effectApplyAura
      && (eff.applyAuraName = Aura.auraPeriodicDamage
        || eff.applyAuraName = Aura.auraPeriodicDamagePercent
        || eff.applyAuraName = Aura.auraPeriodicLeech))

/-- One live aura application as the gate sees it: the timer
seam's `Aura.Holder` plus the stacking fields (Rust
`AuraHolder`, mangos-entities aura.rs). `casterLevel`, proc
charges, dynobject link, and script state never enter
stacking and stay out. -/
structure Held where
  /-- Timer-seam holder (spell, caster, durations, effects). -/
  base : Aura.Holder
  /-- Visible slot: `nullAuraSlot` when no slot was free
  (eviction frees one for participants, so only
  non-participating holders keep it). -/
  slot : Nat
  /-- Holder positivity at apply (`isPositiveSpell`). -/
  positive : Bool
  /-- Cancelable at apply (positive, no NO_AURA_CANCEL). -/
  cancelable : Bool
  /-- Stack count: 1 at apply; `setStackAmount`
  and the dose arm (`doseFirstHeld` via
  `gateStep`) rewrite it (EXC-AUR-1 closed). -/
  stack : Nat
  /-- Limit participation at apply (Rust `affected`, C++
  `m_visibleSlotLimitAffected`). -/
  affected : Bool
  /-- Limit score at apply (Rust `visible_score`, C++
  `m_visibleSlotLimitScore`). -/
  score : Nat
  /-- Apply clock at apply (Rust `apply_time_ms`): the
  eviction tie-break after score. -/
  applyTime : Nat
deriving DecidableEq

/-- Held spell id (projection into the timer holder). -/
def heldSpell (h : Held) : Nat := h.base.spellId

/-- Held caster guid. -/
def heldCaster (h : Held) : Nat := h.base.caster

/-- The `(spell, caster)` identity every gate and removal
keys on. -/
def heldPair (h : Held) : Nat × Nat := (h.base.spellId, h.base.caster)

/-- One refreshed effect (C++ `Aura::Refresh` modifier copy,
`SpellAuras.cpp:347-349`, plus the periodic restart:
`:313` zeroes `m_periodicTick` and `:316`
`CalculatePeriodic` retimes to a full period — EXC-TMR-21
CLOSED by JEF-498): the fresh modifier (aura name, amount,
misc) lands on the held period; ticks restart at zero and
the timer at a full period. Absent on either side keeps
the held slot: only existing auras refresh (`:310-312`),
and the reapply builds exactly the spell's effects.
Amounts here are the model's dummy inputs (`freshInputs`),
as on fresh holders — real amounts are AU-seam state. -/
def refreshEffect (old fresh : Option Aura.EffectState) :
    Option Aura.EffectState :=
  match old, fresh with
  | some o, some f =>
      some { o with
        auraType := f.auraType
        amount := f.amount
        miscValue := f.miscValue
        periodicTicks := 0
        periodicTimer := (o.periodMs : Int) }
  | _, _ => old

/-- Slot-wise refresh over the effect slots; a short fresh
list keeps the held tail (lengths always agree in the
fold). -/
def refreshEffects : List (Option Aura.EffectState) →
    List (Option Aura.EffectState) →
    List (Option Aura.EffectState)
  | [], _ => []
  | o :: os, [] => o :: refreshEffects os []
  | o :: os, f :: fs =>
      refreshEffect o f :: refreshEffects os fs

/-- Where a same-caster reapply goes (C++
`Unit::AddSpellAuraHolder`, `Unit.cpp:3349-3375`): the held
`(spell, caster)` pair either refreshes in place, is
removed and rebuilt fresh, or (stacking spells) doses. -/
inductive RefreshRoute where
  /-- Plain spell: `refreshHeld` in place. -/
  | inPlace
  /-- Charged-only spell: `rebuildRefresh` — the pair is
  stripped and the reapply lands fresh (charges reseeded;
  EXC-AUR-2 charges half closed). -/
  | rebuild
  /-- Stacking spell: the C++ dose branch
  (`ModStackAmount`, `Unit.cpp:3361-3367`) —
  `doseFirstHeld` under the same `refresh` verdict
  (EXC-AUR-1 closed). -/
  | dose
deriving DecidableEq

/-- Refresh routing (C++ `CanBeRefreshedBy` gates,
`SpellAuras.cpp:388-391`, plus the dose branch order,
`Unit.cpp:3361-3375`): a nonzero `stackAmount` takes the
dose branch first (whatever the charges — C++ doses and
leaves charges untouched); a charged-only spell rebuilds;
anything else refreshes in place. -/
def refreshRoute (spell : SpellInfo) : RefreshRoute :=
  if spell.stackAmount ≠ 0 then .dose
  else if spell.procCharges ≠ 0 then .rebuild
  else .inPlace

/-- Refresh in place (Rust `apply_spell_aura` refresh arm):
the reapply's freshly computed duration becomes BOTH the
remaining and the max duration, and each held effect takes
the fresh modifier through `refreshEffects` — spell,
caster, slot, positivity, cancelability, stack, and
apply-time all ride along.

EXC-AUR-1 (CLOSED by the dose fix): stacking reapplies
dose through `doseFirstHeld` (stack +1 capped, clock
restored) instead of coming here — only plain spells
refresh in place. EXC-AUR-2 (CLOSED: charges half by the
JEF-532 fix, stack half by the dose fix): both gates are
consulted — charged-only reapplies rebuild through
`rebuildRefresh` instead of coming here (probe-pinned).
EXC-AUR-5 (CLOSED by the JEF-532 refresh fix): the
reapply's fresh duration, max, and amounts land through
unapply + reapply; nothing is discarded. EXC-AUR-14
(kept): passive and persistent spells get no self-stack
exception here; they refresh like everything else. The
scan-level half (C++ `Unit.cpp:3339` skipping persistent
holders) is likewise unmodeled — `sameSpellReplaces`
keeps 27 out of the guard (JEF-576 re-home), so a
persistent pair coexists on the modeled side; JEF-536
owns the skip. -/
def refreshHeld (h : Held) (freshDur : Int)
    (freshFx : List (Option Aura.EffectState)) : Held :=
  { h with base :=
      { h.base with
        durationMs := freshDur
        maxDurationMs := freshDur
        effects := refreshEffects h.base.effects freshFx } }

/-- Refresh routing (Rust `iter().position`): refresh the
FIRST holder matching `(spell, caster)` with the reapply's
fresh values. `none` means no match — the gate continues. -/
def refreshFirstHeld (holders : List Held) (spellId caster : Nat)
    (freshDur : Int)
    (freshFx : List (Option Aura.EffectState)) :
    Option (List Held) :=
  match holders with
  | [] => none
  | h :: rest =>
    if h.base.spellId = spellId && h.base.caster = caster then
      some (refreshHeld h freshDur freshFx :: rest)
    else (refreshFirstHeld rest spellId caster freshDur freshFx).map
      (fun tail => h :: tail)

/-- Dose one holder (Rust `set_aura_stack_at`, C++
`SpellAuraHolder::SetStackAmount`,
`SpellAuras.cpp:6812-6850`): the stack rises by one
capped at `cap` (the spell's `StackAmount`, nonzero on
the dose route — floored at 1 so the def is total),
and the clock restores from the held max
(`RefreshHolder`, `:6847-6849`) — including the
at-cap dose, whose stack is unchanged. Effects ride
along untouched: amounts are the AU-seam's dummy
inputs here, so the per-effect rescale (`new_stack x
per-dose`, `:6826-6842`) has no model counterpart
(Rust pins it by unit test). -/
def doseHeld (h : Held) (cap : Nat) : Held :=
  { h with
    base :=
      { h.base with durationMs := h.base.maxDurationMs }
    stack := min (h.stack + 1) (max cap 1) }

/-- Dose routing (Rust `iter().position` plus the dose
gate): dose the FIRST holder matching `(spell, caster)`
with the spell's `StackAmount` cap. No match leaves
the list unchanged (`gateStep` only calls this on a
match). -/
def doseFirstHeld (holders : List Held) (spellId caster cap : Nat) :
    List Held :=
  match holders with
  | [] => []
  | h :: rest =>
    if h.base.spellId = spellId && h.base.caster = caster then
      doseHeld h cap :: rest
    else h :: doseFirstHeld rest spellId caster cap

/-- P-AUR-14 (ranges): the slot window a holder of this
positivity draws from (Rust aura.rs:662-667; C++
SpellAuras.cpp:6607-6620): positive `0..32`, negative
`32..48`, as `(first, lastExclusive)`. -/
def slotRange (positive : Bool) : Nat × Nat :=
  if positive then (0, maxPositiveAuras)
  else (maxPositiveAuras, maxAuras)

/-- P-AUR-14: first free slot in range (Rust
`add_aura_holder` scan). Rust tests the update-field mirror
for a zero spell id; the model tests the occupied slot
list, which agrees while slot bookkeeping is faithful (two
holders may share `nullAuraSlot`, which is in no range and
so never blocks allocation). EXC-AUR-23 (closed): a full
range now evicts the least-important holder before this
scan runs (`limitEvict` in `applyAura`); the scan itself
still reports `nullAuraSlot` on a full input. -/
def allocSlot (positive : Bool) (occupied : List Nat) : Nat :=
  let range := slotRange positive
  let candidates :=
    (List.range range.2).filter (fun s => range.1 ≤ s)
  (candidates.find? (fun s => !occupied.contains s)).getD
    nullAuraSlot

/-- Passive holder test (Rust `aura_holder_is_passive`): the
passive attribute bit. The C++ `(attr = 0x80, duridx = 21)`
arm is unmodeled — `SpellInfo` carries no duration index
(model residual; no fixture pairs attr `0x80` with index
21, whose fixtures all use `0..5`). -/
def passiveOf (spell : SpellInfo) : Bool :=
  hasBit spell.attributes attrPassive

/-- Area-aura spell test (C++ `IsAreaAuraEffect`,
`SpellEntry.h:400-405`): any area-aura effect (party, pet,
raid, enemy, friend). OWNER (133) and PERSISTENT (27) are
not area auras. -/
def isAreaAuraSpell (spell : SpellInfo) : Bool :=
  spell.effects.any (fun eff =>
    eff.effect = effectApplyAreaAuraParty
      || eff.effect = effectApplyAreaAuraPet
      || eff.effect = effectApplyAreaAuraRaid
      || eff.effect = effectApplyAreaAuraEnemy
      || eff.effect = effectApplyAreaAuraFriend)

/-- Persistent spell test: any `PERSISTENT_AREA_AURA` (27)
effect (C++ `SpellAuraHolder::IsPersistent`, via
`PersistentAreaAura`). -/
def isPersistentSpell (spell : SpellInfo) : Bool :=
  spell.effects.any (fun eff => eff.effect = effectPersistentAreaAura)

/-- Passive/persistent self-stack exception (C++
`Unit::AddSpellAuraHolder`, `Unit.cpp:3338-3339`): a passive
or persistent non-area holder skips the same-spell
refresh/dose/rebuild entirely and coexists (EXC-AUR-14,
JEF-536 arm 1). Area auras keep the same-spell path
(`IsAreaAura` arm). -/
def passiveSelfStackSkipsRefresh (spell : SpellInfo) : Bool :=
  (passiveOf spell || isPersistentSpell spell) && !isAreaAuraSpell spell

/-- Per-slot area-aura arm (C++ `IsNeedVisibleSlot`,
`SpellAuras.cpp:6934-6937`): `some` verdict when slot `i`
carries an area-aura pet/party effect with a built aura. -/
def areaSlotVerdict (spell : SpellInfo) (victim caster : Nat)
    (totem passive persistent : Bool)
    (held : List (Option Aura.EffectState)) (i : Nat) :
    Option Bool :=
  let eff := effectAt spell i
  if eff.effect = effectApplyAreaAuraPet
      || eff.effect = effectApplyAreaAuraParty then
    let st : Option Aura.EffectState := (held[i]?).getD none
    if st.isNone && !persistent then none
    else
      let auraName := (st.map (fun e => e.auraType)).getD 0
      some ((victim ≠ caster || totem || !passive)
        && auraName ≠ 0)
  else none

/-- Persistent secondary-effect test (C++
`SpellAuras.cpp:6940-6946`): some persistent effect applies
more than plain damage. Only read for persistent spells,
whose slots C++ never skips, so no built-aura gate. -/
def persistentSecondary (spell : SpellInfo) : Bool :=
  [0, 1, 2].any fun i =>
    let eff := effectAt spell i
    eff.effect = effectPersistentAreaAura
      && eff.applyAuraName ≠ auraPeriodicDamage

/-- Visible-slot need test (Rust
`holder_needs_visible_slot`, C++ `IsNeedVisibleSlot`,
`SpellAuras.cpp:6910-6974`), participation arms only. The
oracle passes `totem = false` (it models no units; model
residual, unobservable — every fixture caster is a
player). -/
def needSlot (spell : SpellInfo) (victim caster : Nat)
    (totem passive : Bool)
    (held : List (Option Aura.EffectState)) : Bool :=
  match areaSlotVerdict spell victim caster totem passive
      ((effectAt spell 0).effect = effectPersistentAreaAura)
      held 0 with
  | some b => b
  | none =>
    match areaSlotVerdict spell victim caster totem passive
        ((effectAt spell 0).effect = effectPersistentAreaAura)
        held 1 with
    | some b => b
    | none =>
      match areaSlotVerdict spell victim caster totem passive
          ((effectAt spell 0).effect
            = effectPersistentAreaAura)
          held 2 with
      | some b => b
      | none =>
        let persistent :=
          (effectAt spell 0).effect = effectPersistentAreaAura
        if persistent && !persistentSecondary spell then false
        else if spell.spellVisual ≠ 0 then true
        else !passive || totem

/-- Buff-limit category (Rust `buff_limit_score`, C++
`CalculateForBuffLimit`, `SpellAuras.cpp:7412-7424`). -/
def buffScore (permanent selfCast fromItem : Bool) : Nat :=
  if permanent then 3
  else if !selfCast then 2
  else if fromItem then 1
  else 0

/-- `IsFitToFamily<F, CF>()`
(`SpellEntry.h:690-694`): family id plus one class-flag
bit (`SpellClassMask.h` indices at the call sites). -/
def fitFamily (spell : SpellInfo) (family bit : Nat) : Bool :=
  spell.spellFamilyName = family
    && hasBit spell.spellFamilyFlags (2 ^ bit)

/-- First spell of the rank chain (Rust
`first_spell_in_chain`, C++ `GetFirstSpellInChain`,
`SpellMgr.h:476-482`). -/
def chainFirst (chains : List ChainNode) (spellId : Nat) :
    Nat :=
  match chainNode chains spellId with
  | some n => n.first
  | none => spellId

/-- Per-effect fallback score (C++
`SpellAuras.cpp:7826-7866`). -/
def debuffEffectScore (auraType : Nat) : Nat :=
  if auraType ∈ [auraModTaunt, auraModThreat, auraModCharm,
      auraModFear, auraModConfuse, auraModPossess,
      auraModStun] then 4
  else if auraType ∈ [auraModResistance, auraModLanguage,
      auraModStalked, auraModDisarm,
      auraModDamagePercentTaken, auraPreventsFleeing,
      auraModAttackerSpellCritChance, auraModMeleeHaste,
      auraModAttackPower, auraModDamageDone,
      auraModDamageTaken, auraModHealingPct] then 3
  else if auraType ∈ [auraPeriodicDamage,
      auraPeriodicDamagePercent, auraPeriodicLeech] then 1
  else 0

/-- Debuff-limit category (Rust `debuff_limit_score`, C++
`CalculateForDebuffLimit`, `SpellAuras.cpp:7436-7880`):
family checks in C++ order, the first-rank switch, the
per-effect fallback, then the triggered clamp / channeled
floor. The oracle passes `triggered = false` (apply steps
carry no triggered input; model residual). -/
def debuffScore (spell : SpellInfo) (firstRank : Nat)
    (triggered : Bool) : Nat :=
  if fitFamily spell spellFamilyRogue 3 then 1
  else if fitFamily spell spellFamilyRogue 8 then 2
  else if fitFamily spell spellFamilyRogue 20 then 2
  else if fitFamily spell spellFamilyWarrior 5 then 2
  else if fitFamily spell spellFamilyDruid 12 then 2
  else if fitFamily spell spellFamilyDruid 23 then 2
  else if fitFamily spell spellFamilyWarrior 1 then 3
  else if fitFamily spell spellFamilyRogue 21 then 3
  else if fitFamily spell spellFamilyDruid 13 then 3
  else if fitFamily spell spellFamilyRogue 19 then 3
  else if fitFamily spell spellFamilyWarrior 14 then 3
  else if fitFamily spell spellFamilyWarrior 7 then 3
  else if fitFamily spell spellFamilyRogue 25 then 3
  else if fitFamily spell spellFamilyWarrior 27 then 3
  else if fitFamily spell spellFamilyWarrior 25 then 3
  else if fitFamily spell spellFamilyWarrior 17 then 4
  else if fitFamily spell spellFamilyDruid 3 then 4
  else if firstRank ∈ [1604, 2094, 3409, 11201, 3600, 4066,
      4067, 4069, 4507, 5246, 5530, 6358, 6788, 9672, 339,
      2908, 8056, 8122, 605, 6770, 18202, 18075, 17511,
      17504, 17484, 17483, 17407, 17196, 16406, 14914, 21162,
      13752, 12328, 13526, 13318, 11366, 133, 12721, 24388,
      21159, 21151, 12421, 12562, 118, 13237, 13327, 13747,
      13808, 14251, 3355, 14308, 14309, 15235, 15487, 8034,
      16454, 17153, 5484, 18093, 18118, 18223, 710, 18798,
      19229, 19410, 19755, 19784, 19872, 19975, 19974, 19973,
      19972, 19971, 19970, 20066, 20586, 24375, 24394] then 0
  else if firstRank ∈ [1833, 5917, 7922, 9658, 10578, 2096,
      453, 1714, 11103, 11113, 2974, 3043, 16413, 16415,
      17330, 17506, 17639, 18289, 18425, 18469, 18498, 19821,
      20184, 20511, 22639, 23023, 28272] then 1
  else if firstRank ∈ [12579, 67, 26017, 26018, 23605, 702,
      11374, 8921, 18265, 980, 13797, 1978, 21992, 2818, 348,
      23577, 17315, 16928, 17877, 23415, 9035, 2944, 24640,
      12766, 2943, 19249, 19251, 19252, 19253, 19254, 8050,
      172, 16528, 15258, 13003, 589, 12654] then 2
  else if firstRank ∈ [355, 603, 676, 1161, 1543, 2855,
      4068, 5116, 5209, 5782, 770, 16857, 120, 10, 2120, 122,
      853, 5760, 8692, 11398, 1120, 5740, 689, 5138, 704,
      1490, 12323, 11071, 12543, 12798, 12809, 13218, 13810,
      3034, 1510, 13812, 1130, 15286, 15268, 15407, 16922,
      17364, 16914, 17794, 6789, 17862, 18656, 2637, 19185,
      10797, 19503, 19675, 19769, 20006, 21183, 20188, 20300,
      20301, 20302, 20303, 20185, 20344, 20345, 20346, 20186,
      20354, 20355, 20549, 20253, 20614, 20615, 20116, 26573,
      21152, 22959, 23454, 23694, 24423, 5570, 116,
      25999] then 3
  else if firstRank ∈ [6136, 6795, 17331, 27648, 24323,
      24322, 28732, 25181, 25177, 25178, 25180, 25183, 7321,
      16597, 20005] then 4
  else debuffFallback spell triggered
where
  /-- Per-effect max with the two immediate returns, then
  the triggered clamp / channeled floor (C++
  `SpellAuras.cpp:7819-7879`). -/
  debuffFallback (spell : SpellInfo) (triggered : Bool) :
      Nat :=
    let auras : List Nat := ([0, 1, 2].map fun i =>
      (effectAt spell i).applyAuraName).filter (· ≠ 0)
    -- Either immediate shape anywhere returns 3 (C++
    -- returns at the first one, discarding the
    -- running max); otherwise the max rules.
    let immediate := auras.any fun a =>
      a = auraRangedAttackPowerAttackerBonus
        || (a = auraDummy && spell.spellVisual = 3582
          && spell.spellIconId = 150)
    let base := if immediate then 3
      else auras.foldl
        (fun (acc a : Nat) => acc.max (debuffEffectScore a)) 0
    if triggered then (if base > 2 then 2 else 0)
    else if isChanneled spell && base < 1 then 1
    else base

/-- Participating same-polarity count (C++
`GetVisibleAurasCount`, `Unit.cpp:3526-3537`). -/
def limitCount (holders : List Held) (positive : Bool) :
    Nat :=
  (holders.filter fun h =>
    h.affected && h.positive = positive).length

/-- Eviction key (score, apply time, spell id): the strict
minimum reproduces the C++ spell-id-ordered multimap scan
(`Unit.h:327`); first-in-list wins full ties. -/
def evictKey (h : Held) : Nat × Nat × Nat :=
  (h.score, h.applyTime, heldSpell h)

/-- Strict key order (`IsMoreImportantVisualAuraThan`
flipped, `SpellAuras.cpp:395-402`, plus the spell-id leg). -/
def evictLess (x y : Nat × Nat × Nat) : Bool :=
  x.1 < y.1
    || (x.1 = y.1 && x.2.1 < y.2.1)
    || (x.1 = y.1 && x.2.1 = y.2.1 && x.2.2 < y.2.2)

/-- Strict-minimum fold over eviction candidates. -/
def evictBest : List Held → Bool → Option Held → Option Held
  | [], _, best => best
  | h :: rest, positive, best =>
    if !h.affected || h.positive ≠ positive then
      evictBest rest positive best
    else match best with
      | none => evictBest rest positive (some h)
      | some b =>
        if evictLess (evictKey h) (evictKey b) then
          evictBest rest positive (some h)
        else evictBest rest positive best

/-- Least-important pair past the limit (Rust
`remove_aura_due_to_visible_slot_limit`, C++
`RemoveAuraDueToVisibleSlotLimit`, `Unit.cpp:3539-3560`):
`none` at or under the limit. -/
def limitEvictPair (holders : List Held) (positive : Bool)
    (limit : Nat) : Option (Nat × Nat) :=
  if limitCount holders positive ≤ limit then none
  else match evictBest holders positive none with
    | none => none
    | some h => some (heldPair h)

/-- Remove the first holder of a pair (C++ evicts one
holder, not every holder of the pair). -/
def removeFirstPair : List Held → Nat × Nat → List Held
  | [], _ => []
  | h :: rest, q =>
    if heldPair h = q then rest
    else h :: removeFirstPair rest q

/-- Re-allot a surviving newcomer over post-eviction
survivors (Rust scans after the eviction). -/
def reallot (held : Held) (survivors : List Held) : Held :=
  let taken := survivors.map fun h => h.slot
  { held with slot := allocSlot held.positive taken }

/-- Fresh holder construction (Rust `AuraHolder::new` via
`apply_spell_aura` + the `add_aura_holder` limit stamp;
mangos-entities aura.rs): positivity is `isPositiveSpell`,
cancelable adds the NO_AURA_CANCEL test, the slot comes
from `allocSlot` over the survivors' slots, and the timer
holder is `Aura.newHolder` — so a suppressed duration or an
all-absent effect list builds nothing. `freshEffects` are
the AU-seam effect states for the present slots
(`Aura.newEffectState` outputs, in slot order with `none`
gaps); `duration` is the `Aura.initialDuration` result;
`now` stamps `applyTime`.

Stack pin: `stack` is 1, unconditionally — Rust
`AuraHolder::new` writes `stack: 1`; the dose arm raises
it only on reapply, never at construction (EXC-AUR-1
closed). EXC-AUR-19 (kept): there is no cast-item guid input and
no weapon-buff coexistence rule; a weapon-buff application
is an ordinary holder here, and its save row writes item
guid 0 (`RemovalFunnel.savableRows`).

Limit stamp (EXC-AUR-23 closed): `affected` is `needSlot`
(totem `false`, as the oracle models no units),
`score` is the polarity score (`chainFirst` for debuffs),
and triggered/from-item read `false` (apply steps carry
neither input). -/
def freshHeld (holders : List Held) (victim caster : Nat)
    (chains : List ChainNode) (spell : SpellInfo)
    (duration : Option Int)
    (freshEffects : List (Option Aura.EffectState))
    (now : Nat) : Option Held :=
  match Aura.newHolder spell.id caster duration freshEffects with
  | none => none
  | some base =>
    let positive := isPositiveSpell spell
    let passive := passiveOf spell
    let affected :=
      needSlot spell victim caster false passive freshEffects
    let score := if !affected then 0
      else if positive then
        -- Permanent reads the built max (Rust reads
        -- `duration_ms`, equal to max at add); the
        -- `duridx = 0` sub-arm is unmodeled with the
        -- duration index (model residual, R4).
        let permanent := base.maxDurationMs = -1
          || (passive && spell.spellVisual = 0)
        buffScore permanent (caster == victim) false
      else debuffScore spell (chainFirst chains spell.id)
        false
    some
      { base := base
        slot := allocSlot positive (holders.map (fun h => h.slot))
        positive := positive
        cancelable :=
          positive && !hasBit spell.attributes attrNoAuraCancel
        stack := 1
        affected := affected
        score := score
        applyTime := now }

/-- Set-stack-amount (Rust `set_aura_stack_amount` via
`set_aura_stack_at`, C++
`SpellAuraHolder::SetStackAmount`,
`SpellAuras.cpp:6812-6850`): the FIRST holder of the
spell takes `max stack 1`; no match leaves the list
unchanged. When the new stack covers the old
(`:6819`), the clock restores from max
(`RefreshHolder`, `:6847-6849`); a write down keeps
the held clock. Effects ride along: the per-effect
rescale has no model counterpart (AU-seam dummy
amounts; Rust pins it by unit test). EXC-AUR-1
closed: the dose arm also raises `stack` on
reapply. -/
def setStackAmount (holders : List Held) (spellId stack : Nat) :
    List Held :=
  match holders with
  | [] => []
  | h :: rest =>
    if h.base.spellId = spellId then
      { h with
        base :=
          if max stack 1 >= h.stack then
            { h.base with durationMs := h.base.maxDurationMs }
          else h.base
        stack := max stack 1 } :: rest
    else h :: setStackAmount rest spellId stack

/-- Split holders by a keep predicate, removed in holder
order: `(survivors, removed)`. The displacement steps below
are all this split under different predicates; removal
orders per Rust loop are pinned in `RemovalFunnel`. -/
def splitRemove (holders : List Held) (gone : Held → Bool) :
    List Held × List Held :=
  (holders.filter (fun h => !gone h), holders.filter gone)

/-- Remove every holder of one spell, any caster (Rust
`remove_auras_due_to_spell` shape, aura.rs:2069-2079): the
chain-lower displacement step. Removed keep holder order
(the position-loop order; see `RemovalFunnel`). -/
def removeAllOfSpell (holders : List Held) (spellId : Nat) :
    List Held × List Held :=
  splitRemove holders (fun h => h.base.spellId = spellId)

/-- Remove every holder of one `(spell, caster)` pair (Rust
`remove_aura_by_caster_spell` shape, aura.rs:2344-2361):
the exclusivity displacement step. -/
def removePair (holders : List Held) (spellId caster : Nat) :
    List Held × List Held :=
  splitRemove holders (fun h =>
    h.base.spellId = spellId && h.base.caster = caster)

/-- Holder scan body of `chainRankCompare`: accumulates
`(higherHeld, lowerIds)` in holder order. -/
def chainScan (store : List SpellInfo) (chains : List ChainNode)
    (node : ChainNode) (newSpell : SpellInfo) :
    List Held → Bool × List Nat
  | [] => (false, [])
  | h :: rest =>
    let tail := chainScan store chains node newSpell rest
    if h.base.spellId = newSpell.id then tail
    else match chainNode chains h.base.spellId with
      | none => tail
      | some hnode =>
        if hnode.first ≠ node.first then tail
        else match lookupSpell store h.base.spellId with
          | none => tail
          | some held =>
            if !isRankReplacementShaped held then tail
            else if hnode.rank > node.rank then (true, tail.2)
            else if hnode.rank < node.rank
                && !tail.2.contains h.base.spellId then
              (tail.1, h.base.spellId :: tail.2)
            else tail

/- Order note on `chainScan`: Rust pushes lower ids in
holder order; the right fold above conses them in that same
order, and the duplicate test mirrors the Rust `contains`
check against the ids collected so far. -/

/-- P-AUR-8: same-chain buff rank compare (Rust
`chain_rank_compare`, aura.rs:2369-2405; C++
Unit.cpp:3769-3786 via SpellMgr.cpp:1203-1207): for a
buff-shaped new spell in a rank chain, `(higherHeld,
lowerIds)` over the victim's holders of the same chain —
any caster. Unchained or non-buff-shaped new spells, and
unchained or non-buff-shaped held spells, never participate.
The same spell is skipped: it rides the refresh path.

EXC-AUR-7 CLOSED by JEF-533: rank chains of non-buff
shape no longer coexist freely — same-caster ranks displace
or block through the scan's NoStack arm (`IsRank`
disjunct), while cross-caster periodic-damage ranks coexist
through the carve-out. This compare still skips them
because both it and the P-AUR-7 cross-caster gate require
shapes/spec classes they do not have. -/
def chainRankCompare (store : List SpellInfo)
    (chains : List ChainNode) (holders : List Held)
    (newSpell : SpellInfo) : Bool × List Nat :=
  match chainNode chains newSpell.id with
  | none => (false, [])
  | some node =>
    if !isRankReplacementShaped newSpell then (false, [])
    else chainScan store chains node newSpell holders

/-- Which gate blocked an application, for trace fidelity.
Each constructor is one Rust early return; the blocking
holder is the first one in holder order that fires it. -/
inductive BlockReason where
  /-- A higher buff rank is held (P-AUR-8). -/
  | buffRank
  /-- A same-caster passive of higher chain rank (P-AUR-5). -/
  | passiveRank
  /-- A held snare/haste is at least as strong (P-AUR-6). -/
  | snareStrength
  /-- A higher chain rank in the per-target gate (P-AUR-6). -/
  | specRank
  /-- A higher chain rank across casters (P-AUR-7). -/
  | crossRank
  /-- An `IsRank` weaker rank refused by the IsNoStack gate
  (P-AUR-17, `Unit.cpp:3772-3775`, JEF-533 arm 2). -/
  | noStackRank
  /-- A held aura the shared group rule ranks above the
  newcomer (P-AUR-18, `Unit.cpp:3692-3695`). -/
  | groupChain
deriving DecidableEq

/-- The gate verdict for one application. `removed` lists the
`(spell, caster)` pairs actually displaced, in funnel order
(chain lowers first, then exclusivity displacements, then
the less-powerful strip). A
`block` may still carry removals: Rust strips chain lowers
BEFORE the exclusivity scan can block (aura.rs:2466-2480),
and those holders stay removed. Exclusivity displacements
collected before a block are discarded, as in Rust (the
remove loop never runs on the `false` return). -/
inductive Verdict where
  /-- Blocked: nothing lands; `removed` already happened. -/
  | block (reason : BlockReason) (removed : List (Nat × Nat))
  /-- Lands, displacing the listed pairs. -/
  | displace (removed : List (Nat × Nat))
  /-- Same `(spell, caster)` held: refreshed in place. -/
  | refresh
  /-- Lands displacing nothing (coexistence, incl. P-AUR-10). -/
  | fresh
deriving DecidableEq

/-- Outcome of the exclusivity scan (`exclusivityScan`). -/
inductive ScanResult where
  /-- First blocking holder's reason; removals discarded. -/
  | blockedBy (reason : BlockReason)
  /-- Allowed; `(spell, caster)` pairs to displace, in the
  order the scan collected them. -/
  | allows (remove : List (Nat × Nat))
deriving DecidableEq

/-- Paladin-seal pair (`SpellMgr.cpp` paladin/paladin arm):
the only family-switch arm that refuses stacking. Hoisted
ahead of the stacking arms below: seals key on
family-10/both-sides, which no earlier C++ case reads, so the
reorder is behavior-preserving. -/
def isNoStackSeals (s1 s2 : SpellInfo) : Bool :=
  s1.spellFamilyName = familyPaladin
    && s2.spellFamilyName = familyPaladin
    && isSealSpell s1 && isSealSpell s2

/-- Family/icon stacking specials (`SpellMgr.cpp:892-1193`):
every arm that lets a pair stack. C++ evaluates these in
family-case order with an early `false` return; every arm
returns `false`, so the big disjunction is exactly equivalent
(Rust `is_no_stack_spell_due_to_spell`, same order). The 1.6.1
Demon Armor arm is compiled out at 1.12.1 (named, not ported).
-/
def isNoStackFamilyStacks (s1 s2 : SpellInfo) : Bool :=
  (s1.spellFamilyName = familyGeneric
    && s2.spellFamilyName = familyGeneric
    && (((s1.id = 21992 && s2.id = 27648)
      || (s2.id = 21992 && s1.id = 27648))
      || (s1.spellIconId = 46 && s2.spellIconId = 46)
      || (s1.spellIconId = 92 && s2.spellIconId = 92
        && ((s1.spellVisual = 99 && s2.spellVisual = 0)
          || (s2.spellVisual = 99 && s1.spellVisual = 0)))
      || (s1.spellIconId = 240 && s2.spellIconId = 240
        && ((s1.spellVisual = 0 && s2.spellVisual = 78)
          || (s2.spellVisual = 0 && s1.spellVisual = 78)))
      || (s1.spellIconId = 2606 && s2.spellIconId = 2606)
      || ((s1.id = 23170 && s2.id = 23171)
        || (s2.id = 23170 && s1.id = 23171))
      || ((s1.id = 8326 && s2.id = 20584)
        || (s2.id = 8326 && s1.id = 20584))))
  || (s1.spellFamilyName = familyGeneric
    && s2.spellFamilyName = familyMage
    && s2.spellIconId = 125 && s1.id = 18820)
  || (s1.spellFamilyName = familyGeneric
    && s2.spellFamilyName = familyWarrior
    && ((s1.spellIconId = 276 && s1.spellVisual = 196
      && s2.id = 71)
      || (hasBit s2.spellFamilyFlags 0x2 && s1.id = 23694)))
  || (s1.spellFamilyName = familyGeneric
    && s2.spellFamilyName = familyDruid
    && s1.spellIconId = 312 && s1.spellVisual = 216
    && s2.id = 24932)
  || (s1.spellFamilyName = familyGeneric
    && s2.spellFamilyName = familyRogue
    && s1.spellIconId = 498 && s1.spellVisual = 0
    && s2.spellIconId = 498)
  || (s1.spellFamilyName = familyGeneric
    && s2.spellFamilyName = familyHunter
    && ((s1.id = 19410 && s2.id = 5116)
      || (hasBit s2.spellFamilyFlags 0x40 && s1.id = 19229)))
  || (s1.spellFamilyName = familyGeneric
    && s2.spellFamilyName = familyPaladin
    && s2.spellIconId = 502 && s1.spellIconId = 502
    && s1.spellVisual = 969)
  || (s1.spellFamilyName = familyMage
    && ((s2.spellFamilyName = familyMage
      && (((s1.spellIconId = 184 && s2.spellIconId = 185)
        || (s2.spellIconId = 184 && s1.spellIconId = 185))
        || ((hasBit s1.spellFamilyFlags 0x80
          && hasBit s2.spellFamilyFlags 0x10_0000)
          || (hasBit s2.spellFamilyFlags 0x80
            && hasBit s1.spellFamilyFlags 0x10_0000))
        || ((hasBit s1.spellFamilyFlags 0x1_0000
          && s2.spellVisual = 72 && s2.spellIconId = 1499)
          || (hasBit s2.spellFamilyFlags 0x1_0000
            && s1.spellVisual = 72 && s1.spellIconId = 1499))
        || ((hasBit s1.spellFamilyFlags 0x1
          && hasBit s2.spellFamilyFlags 0x40_0000)
          || (hasBit s2.spellFamilyFlags 0x1
            && hasBit s1.spellFamilyFlags 0x40_0000))
        || (hasBit s1.spellFamilyFlags 0x800
          && hasBit s2.spellFamilyFlags 0x800)))
      || (s2.id = 132 && s1.spellIconId = 209
        && s1.spellVisual = 968)
      || (s1.id = 11129 && s2.spellIconId = 33
        && s2.spellVisual = 321)
      || (s1.spellIconId = 125 && s2.id = 18820)))
  || (s1.spellFamilyName = familyWarlock
    && ((s2.spellFamilyName = familyWarlock
      && (((s1.spellIconId = 152 && s2.spellIconId = 546)
        || (s2.spellIconId = 152 && s1.spellIconId = 546))
        || ((s1.spellIconId = 313
          && (s2.spellIconId = 544 || s2.spellIconId = 91))
          || (s2.spellIconId = 313
            && (s1.spellIconId = 544 || s1.spellIconId = 91)))))
      || (s1.id = 132 && s2.spellIconId = 209
        && s2.spellVisual = 968)))
  || (s1.spellFamilyName = familyWarrior
    && ((s2.spellFamilyName = familyWarrior
      && (((hasBit s1.spellFamilyFlags 0x20
        && hasBit s2.spellFamilyFlags 0x10_0000_0000)
        || (hasBit s2.spellFamilyFlags 0x20
          && hasBit s1.spellFamilyFlags 0x10_0000_0000))
        || ((s1.spellIconId = 456 && s2.spellIconId = 2006)
          || (s2.spellIconId = 456 && s1.spellIconId = 2006))
        || ((s2.spellVisual = 246 && s1.spellVisual = 210)
          || (s1.spellVisual = 246 && s2.spellVisual = 210))))
      || (hasBit s1.spellFamilyFlags 0x2 && s2.id = 23694)
      || (s1.id = 71 && s2.spellIconId = 276
        && s2.spellVisual = 196)
      || (s2.id = 2825 && s1.spellIconId = 38
        && s1.spellVisual = 0)))
  || (s1.spellFamilyName = familyPriest
    && s2.spellFamilyName = familyPriest
    && ((s1.id = 22009 || s2.id = 22009)
      || (s1.spellIconId = s2.spellIconId
        && ((s1.id = 15258 && s2.spellFamilyFlags = 0x200_0000)
          || (s2.id = 15258 && s1.spellFamilyFlags = 0x200_0000)))
      || ((hasBit s1.spellFamilyFlags 0x200_0000
        && hasBit s2.spellFamilyFlags 0x8_0000_0000)
        || (hasBit s2.spellFamilyFlags 0x200_0000
          && hasBit s1.spellFamilyFlags 0x8_0000_0000))
      || ((hasBit s1.spellFamilyFlags 0x20_0000
        && hasBit s2.spellFamilyFlags 0x8000)
        || (hasBit s2.spellFamilyFlags 0x20_0000
          && hasBit s1.spellFamilyFlags 0x8000))))
  || (s1.spellFamilyName = familyDruid
    && ((s2.spellFamilyName = familyDruid
      && ((s1.spellIconId = 493 && s2.spellIconId = 493)
        || ((s1.spellFamilyFlags = 0 && s1.spellIconId = 108
          && hasBit s2.spellFamilyFlags 0x20_0000_0000_0000)
          || (s2.spellFamilyFlags = 0 && s2.spellIconId = 108
            && hasBit s1.spellFamilyFlags 0x20_0000_0000_0000))))
      || (s1.id = 24932 && s2.spellIconId = 312
        && s2.spellVisual = 216)))
  || (s1.spellFamilyName = familyRogue
    && s1.spellIconId = 498 && s2.spellIconId = 498
    && s2.spellVisual = 0)
  || (s1.spellFamilyName = familyHunter
    && ((s2.spellFamilyName = familyHunter
      && (((hasBit s1.spellFamilyFlags 0x20
        && hasBit s2.spellFamilyFlags 0x200_0000_0000)
        || (hasBit s2.spellFamilyFlags 0x20
          && hasBit s1.spellFamilyFlags 0x200_0000_0000))
        || ((hasBit s1.spellFamilyFlags 0x4
          && hasBit s2.spellFamilyFlags 0x4000)
          || (hasBit s2.spellFamilyFlags 0x4
            && hasBit s1.spellFamilyFlags 0x4000))
        || ((hasBit s1.spellFamilyFlags 0x1_0000
          && hasBit s2.spellFamilyFlags 0x4)
          || (hasBit s2.spellFamilyFlags 0x1_0000
            && hasBit s1.spellFamilyFlags 0x4))
        || (s1.spellIconId = 1680 && s2.spellIconId = 1680)))
      || (hasBit s1.spellFamilyFlags 0x40 && s2.id = 19229)
      || (s2.id = 19410 && s1.id = 5116)))
  || (s1.spellFamilyName = familyPaladin
    && ((s2.spellFamilyName = familyPaladin
      && s1.spellIconId = 1487 && s2.spellIconId = 1487)
      || (s2.id = 11129 && s1.spellIconId = 33
        && s1.spellVisual = 321)
      || (s1.spellIconId = 502
        && s2.spellFamilyName = familyGeneric
        && s2.spellIconId = 502 && s2.spellVisual = 969)
      || (s1.spellIconId = 561 && s1.spellVisual = 7992
        && s2.id = 35081)))
  || (s1.spellFamilyName = familyShaman
    && ((s2.spellFamilyName = familyShaman
      && s1.spellIconId = 220 && s2.spellIconId = 220
      && s1.spellFamilyFlags &&& s2.spellFamilyFlags = 0)
      || (s1.id = 2825 && s2.spellIconId = 38
        && s2.spellVisual = 0)))

/-- Per-index (effect, aura) shape agreement — the Lean-(ii)
tail: item/misc fields do not exist on `EffectInfo`, so the
Lean tail omits them. Sound on every scanned pair: the Rust
`isnostack_item_misc_seam_closed` enumeration proves every
fixture pair the Lean tail fires on agrees on (item,misc)
except the allowlisted DMOD/SUPP pair, and the DRT co-scan
guard proves that pair never meets in one scan. -/
def tailShapesEqual (s1 s2 : SpellInfo) : Bool :=
  [0, 1, 2].all fun i =>
    (effectAt s1 i).effect = (effectAt s2 i).effect
      && (effectAt s1 i).applyAuraName
        = (effectAt s2 i).applyAuraName

/-- Dummy-only tail test (C++ `:1224-1240`: an index clears the
flag unless its effect is empty, `DUMMY`, or aura-`DUMMY`). -/
def tailDummyOnly (s : SpellInfo) : Bool :=
  [0, 1, 2].all fun i =>
    let eff := effectAt s i
    eff.effect = 0 || eff.effect = effectDummy
      || eff.applyAuraName = auraDummy

/-- Modifier veto for the generic-icon arm: either spell
carrying a flat/pct modifier aura on any index (`:1195-1202`). -/
def hasModifierAura (s1 s2 : SpellInfo) : Bool :=
  [0, 1, 2].any fun i =>
    (effectAt s1 i).applyAuraName = auraAddFlatModifier
      || (effectAt s1 i).applyAuraName = auraAddPctModifier
      || (effectAt s2 i).applyAuraName = auraAddFlatModifier
      || (effectAt s2 i).applyAuraName = auraAddPctModifier

/-- `SpellMgr::IsRankSpellDueToSpell` (`SpellMgr.cpp:843-862`,
JEF-533): true when the two spells are ranks of one chain —
the generic same-family/same-icon/same-visual clause, else
the shared chain head. Drives the NoStack disjunct
(`:1203-1207`), the `:3762-3766` carve-out gate, the
`:3772-3775` sub-veto, and the `:3653-3661` passive
fallthrough. Seam: `EffectInfo` carries no item-type or
misc-value fields (no fixture row uses aura 107), so a
flat-modifier aura-0 pair falls back to the chain instead of
the misc-equality/disjoint-item refinements (`:849-856`). -/
def isRankSpellDueToSpell (chains : List ChainNode)
    (s1 s2 : SpellInfo) : Bool :=
  if s1.id = s2.id then
    false
  else
    let e1 := effectAt s1 0
    let e2 := effectAt s2 0
    if s1.spellFamilyName = s2.spellFamilyName
        && s1.spellFamilyFlags = s2.spellFamilyFlags
        && s1.spellIconId = s2.spellIconId
        && s1.spellVisual = s2.spellVisual
        && s1.spellFamilyName != 0
        && e1.effect = e2.effect
        && e1.applyAuraName = e2.applyAuraName
        && s1.spellIconId > 1
        && e1.applyAuraName != auraAddFlatModifier then
      true
    else
      chainFirst chains s1.id = chainFirst chains s2.id

/-- Generic checks (`SpellMgr.cpp:1195-1240`): the same-icon arm,
the `IsRank` disjunct (`:1203-1207`, JEF-533), then the
family/positivity/potion gates, then the shape tail. The
1.7.1 Sayge exception is compiled out at 1.12.1 (named, not
ported). -/
def isNoStackGeneric (chains : List ChainNode)
    (s1 s2 : SpellInfo) : Bool :=
  if s1.spellIconId = s2.spellIconId
      && s1.spellIconId != 0 && s1.spellIconId != 1
      && s1.spellFamilyName = s2.spellFamilyName
      && s1.spellVisual = s2.spellVisual
      && s1.spellIconId != 516
      && isPositiveSpell s1 = isPositiveSpell s2
      && !hasModifierAura s1 s2 then
    true
  else if isRankSpellDueToSpell chains s1 s2 then
    true
  else if s1.spellFamilyName = 0 || s2.spellFamilyName = 0 then
    false
  else if s1.spellFamilyName != s2.spellFamilyName then
    false
  else if isPositiveSpell s1 != isPositiveSpell s2 then
    false
  else if s1.spellFamilyName = familyPotion then
    false
  else
    tailShapesEqual s1 s2 && !tailDummyOnly s1

/-- Spell-group stack rules (`SpellMgr.h:80-87`
`SpellGroupStackRule`). Rule 2
(`EXCLUSIVE_FROM_SAME_CASTER`) is unused and unimplemented
in C++ and has no name here, but a stored 2 still counts as
firing (any nonzero rule displaces; only
`POWERFULL_CHAIN` vetoes). -/
def groupStackRuleDefault : Nat := 0
def groupStackRuleExclusive : Nat := 1
def groupStackRulePowerfulChain : Nat := 3
def groupStackRuleMax : Nat := 4

/-- One `spell_group` (JEF-535 arm2): id plus ordered member
list (later = more powerful). Negative members name nested
groups (`-group_id`). -/
structure SpellGroup where
  /-- The `group_id` key. -/
  groupId : Nat
  /-- Members in load order (`group_spell_id`, `spell_id`). -/
  members : List Int
deriving DecidableEq

/-- Ordered members of one group (the `mSpellGroupSpell`
read side; unknown groups hold nothing). -/
def groupMembers (groups : List SpellGroup) (groupId : Nat) :
    List Int :=
  match groups.find? (fun g => g.groupId = groupId) with
  | some g => g.members
  | none => []

/-- Stack rule of one group (the `mSpellGroupStack` read
side; last row wins, like the C++ map assignment). -/
def ruleOf (rules : List (Nat × Nat)) (groupId : Nat) :
    Option Nat :=
  match rules.reverse.find? (fun r => r.1 = groupId) with
  | some (_, rule) => some rule
  | none => none

/-- Insertion sort over spell/group ids (the ascending
`std::set` iteration order C++ gets for free). -/
def insertSorted (x : Nat) : List Nat → List Nat
  | [] => [x]
  | y :: ys => if x ≤ y then x :: y :: ys else y :: insertSorted x ys

def sortNat : List Nat → List Nat
  | [] => []
  | x :: xs => insertSorted x (sortNat xs)

/-- Nested-group expansion worker
(`GetSetOfSpellsInSpellGroup`, `SpellMgr.h:292-311`):
negative members recurse into the named group, `visited`
breaks reference cycles exactly like the C++ `usedGroups`
set. Fuel bounds the evaluation (every visit consumes
one); the wrapper below computes enough for any input. -/
def resolveGroupSpellsAux (groups : List SpellGroup)
    (members : List Int) (fuel : Nat) (visited found : List Nat) :
    List Nat :=
  match fuel, members with
  | 0, _ => found
  | _, [] => found
  | f + 1, m :: rest =>
    if m < 0 then
      let nested := m.natAbs
      if visited.contains nested then
        resolveGroupSpellsAux groups rest f visited found
      else
        let inner := resolveGroupSpellsAux groups
          (groupMembers groups nested) f (nested :: visited) found
        resolveGroupSpellsAux groups rest f (nested :: visited) inner
    else
      let spell := m.natAbs
      let found' :=
        if found.contains spell then found else spell :: found
      resolveGroupSpellsAux groups rest f visited found'

/-- Member spells of one group, nested refs resolved (the
`mSpellSpellGroup` build side). Fuel covers the longest
descent path (`groups.length + 1` levels of at most
`maxMembers + 1` visits each), so exhaustion never
truncates. -/
def resolveGroupSpells (groups : List SpellGroup)
    (groupId : Nat) : List Nat :=
  let maxMembers := groups.foldl
    (fun acc g => Nat.max acc g.members.length) 0
  let fuel := (groups.length + 1) * (maxMembers + 1) + 1
  resolveGroupSpellsAux groups (groupMembers groups groupId)
    fuel [groupId] []

/-- Groups holding `spellId`, ascending (the
`mSpellSpellGroup` read side). -/
def groupsOfSpell (groups : List SpellGroup) (spellId : Nat) :
    List Nat :=
  sortNat ((groups.filter (fun g =>
    (resolveGroupSpells groups g.groupId).contains spellId)).map
    (fun g => g.groupId))

/-- Group stack rule shared by two spells
(`CheckSpellGroupStackRules`, `SpellMgr.h:313-340`): both
ids collapse to first-in-chain (same chain = no rule),
then the lowest common group carrying a rule wins (`none`
= `DEFAULT`; an explicit `DEFAULT` entry does not stop
the search, `:336-337`). -/
def checkSpellGroupStackRules (chains : List ChainNode)
    (groups : List SpellGroup) (rules : List (Nat × Nat))
    (spellId1 spellId2 : Nat) : Option (Nat × Nat) :=
  let first1 := chainFirst chains spellId1
  let first2 := chainFirst chains spellId2
  if first1 = first2 then none
  else
    let second := groupsOfSpell groups first2
    let common := (groupsOfSpell groups first1).filter
      (fun g => second.contains g)
    common.findSome? (fun g =>
      match ruleOf rules g with
      | some rule =>
        if rule = groupStackRuleDefault then none
        else some (rule, g)
      | none => none)

/-- First-match rank decision over one member list
(`IsMorePowerfulSpell`, `SpellMgr.h:350-364`): whichever
of the two spells appears FIRST loses the crown — the
stronger member appears later. Neither present returns
true (C++ release fallthrough). -/
def morePowerfulIn (members : List Int) (powerful other : Int) :
    Bool :=
  match members with
  | [] => true
  | m :: rest =>
    if m = powerful then false
    else if m = other then true
    else morePowerfulIn rest powerful other

/-- True when `powerfulSpell` actually outranks
`otherSpell` in `group`. -/
def isMorePowerfulSpell (groups : List SpellGroup)
    (powerfulSpell otherSpell : Nat) (group : Nat) : Bool :=
  morePowerfulIn (groupMembers groups group)
    (powerfulSpell : Int) (otherSpell : Int)

/-- `POWERFULL_CHAIN` groups holding `spellId`, ascending
(the collection loop shared by `ListMorePowerfulSpells`
and `ListLessPowerfulSpells`, `SpellMgr.cpp:625-640` +
`:669-683`). -/
def powerfulChainGroups (groups : List SpellGroup)
    (rules : List (Nat × Nat)) (spellId : Nat) : List Nat :=
  sortNat ((groups.filter (fun g =>
    g.members.contains (spellId : Int)
      && ruleOf rules g.groupId == some groupStackRulePowerfulChain)).map
    (fun g => g.groupId))

/-- Members after the first occurrence (later duplicates
included, `:650-656`). -/
def afterFirst : List Int → Int → List Int
  | [], _ => []
  | m :: rest, target =>
    if m = target then rest else afterFirst rest target

/-- Members before the first occurrence (`:692-697`). -/
def beforeFirst : List Int → Int → List Int
  | [], _ => []
  | m :: rest, target =>
    if m = target then [] else m :: beforeFirst rest target

/-- C++ `push_back(int32)` into `vector<uint32>` wraps
negatives mod 2^32. -/
def wrapMember (m : Int) : Nat := (m % 4294967296).toNat

/-- Spells ranked ABOVE `spellId` in its
`POWERFULL_CHAIN` groups (`ListMorePowerfulSpells`,
`SpellMgr.cpp:620-661`): group-ascending, members after
the first occurrence. -/
def listMorePowerfulSpells (groups : List SpellGroup)
    (rules : List (Nat × Nat)) (spellId : Nat) : List Nat :=
  (powerfulChainGroups groups rules spellId).flatMap (fun g =>
    (afterFirst (groupMembers groups g) (spellId : Int)).map
      wrapMember)

/-- Spells ranked BELOW `spellId` in its
`POWERFULL_CHAIN` groups (`ListLessPowerfulSpells`,
`SpellMgr.cpp:663-698`): group-ascending, members before
the first occurrence. -/
def listLessPowerfulSpells (groups : List SpellGroup)
    (rules : List (Nat × Nat)) (spellId : Nat) : List Nat :=
  (powerfulChainGroups groups rules spellId).flatMap (fun g =>
    (beforeFirst (groupMembers groups g) (spellId : Int)).map
      wrapMember)

/-- `SpellMgr::IsNoStackSpellDueToSpell` (`SpellMgr.cpp:865-1241`,
JEF-535 arm1, reading B retired by JEF-533): true when the
two spells refuse to stack at all. The group-rule pre-check
(`:868`) landed with
JEF-535 arm2: tables arrive as params defaulting to empty
(pre-arm2 behavior), and a group-ruled pair never consults
the body. The `IsRank` disjunct (`:1203-1207`) landed with
JEF-533 (see `isNoStackGeneric`); the `:3762-3766`
periodic-damage cross-caster carve-out rides the scan, not
the predicate. -/
def isNoStackSpellDueToSpell (s1 s2 : SpellInfo)
    (chains : List ChainNode := []) (groups : List SpellGroup := [])
    (rules : List (Nat × Nat) := []) : Bool :=
  match checkSpellGroupStackRules chains groups rules s1.id s2.id with
  | some _ => false
  | none =>
    if s1.id = s2.id then
      hasBit s1.attributesEx attrExAuraUnique
    else if decide (s1.id = resurrectionSicknessSpellId)
        != decide (s2.id = resurrectionSicknessSpellId) then
      false
    else if s1.attributes &&& attrPassive
        != s2.attributes &&& attrPassive then
      false
    else if isNoStackSeals s1 s2 then
      true
    else if isNoStackFamilyStacks s1 s2 then
      false
    else
      isNoStackGeneric chains s1 s2

/-- Blessing-of-Light ranks never stack between casters
(Rust `BLESSING_OF_LIGHT_IDS`, aura.rs; C++
`Unit::RemoveNoStackAurasDueToAuraHolder`,
`Unit.cpp:3676-3680`). JEF-534 arm 3 (EXC-AUR-10). -/
def isBlessingOfLight (spellId : Nat) : Bool :=
  [19977, 19978, 19979, 25890].contains spellId

/-- One held holder against the new application (Rust
`exclusivity_allows` loop body, aura.rs:2228-2338). Returns a
block, or allows with at most one displaced pair.

Same spell (another caster — same-caster refreshed earlier):
EXC-AUR-3 an ALLOW_STACK new spell displaces (C++
Unit.cpp:3347, JEF-588); P-AUR-1 a channeled new spell never
displaces (C++ Unit.cpp:3378-3380); P-AUR-2 the
separate-per-caster custom bit skips (Unit.cpp:3382-3383);
EXC-AUR-10 a Blessing-of-Light rank always displaces
(Unit.cpp:3676-3680, JEF-534 arm 3); P-AUR-3 otherwise
`sameSpellReplaces` decides.

Different spell: P-AUR-4 trigger-linked pairs never displace
each other in either direction (Unit.cpp:3632-3644);
P-AUR-5 a held passive (PASSIVE or DO_NOT_DISPLAY) is only in
play for the same caster or a PARTY-involved cross-caster
pair, and then only when `IsRank` (chain or generic shape),
where a weaker new rank blocks (Unit.cpp:3647-3666,
JEF-533 arm 3) — a passive that passes falls through below,
it is not skipped; PARTY-free cross-caster pairs coexist
regardless of rank (JEF-536 arm 2);
P-AUR-18 the spell-group arm decides before the spec gates
(Unit.cpp:3688-3700): under `POWERFULL_CHAIN` the stronger
member wins (held stronger vetoes, otherwise the held aura
drops), any other rule drops the held aura; P-AUR-6 the
per-target / per-target-per-caster spec
gates displace, with the snare strength test and the chain
rank test blocking first (SpellEntry.h:109-172 tables);
P-AUR-9 a HoT-shaped new spell promotes any chained pair
into the per-target gate (Unit.cpp:3713-3714); P-AUR-7 the
ranks-per-target gate displaces across casters on a chain,
strongest wins (Unit.cpp:3741-3760, `IsRank`-gated,
JEF-533 arm 2); P-AUR-17 the IsNoStack arm displaces
non-spec-excluded pairs the predicate refuses to stack
(`Unit.cpp:3769-3786`, `IsRank` disjunct included), with an
`IsRank` weaker rank blocking instead — the `!perTarget`
guard rides the arm order, the spec-only `!perCaster` guard
is re-checked explicitly. P-AUR-10 is this whole step
allowing with no pair: the periodic-damage cross-caster
carve-out allows same-chain ranks from different casters,
and no gate fires for non-rank damage pairs
(Unit.cpp:3762-3766, JEF-533 arm 2). -/
def scanOne (store : List SpellInfo) (chains : List ChainNode)
    (caster : Nat) (newSpell : SpellInfo) (h : Held)
    (groups : List SpellGroup := []) (rules : List (Nat × Nat) := []) :
    ScanResult :=
  let heldId := h.base.spellId
  let heldCaster := h.base.caster
  if heldId = newSpell.id then
    if heldCaster = caster then .allows []
    else if hasBit newSpell.custom customAllowStackBetweenCaster then
      -- ALLOW_STACK cross-caster replacement (C++
      -- `Unit::AddSpellAuraHolder`, `Unit.cpp:3347`, JEF-588,
      -- EXC-AUR-3): replaces to 1 holder. Ahead of the
      -- channeled skip per oracle order (:3347 before :3379).
      .allows [(newSpell.id, heldCaster)]
    else if isChanneled newSpell then .allows []
    else if hasBit newSpell.custom customSeparateAuraPerCaster then
      .allows []
    else if passiveCrossCasterPass store newSpell heldId then
      .allows []
    else if hasBit newSpell.attributes
        (attrPassive ||| attrDoNotDisplay) then
      -- Rank fallthrough for PARTY-involved pairs (C++
      -- `Unit.cpp:3653-3666`, JEF-533 arm 3): `IsRank` is
      -- vacuous for identical spell ids, so the `:3664` else
      -- arm decides — same-spell passive PARTY-involved
      -- pairs coexist instead of replacing.
      .allows []
    else if isBlessingOfLight newSpell.id then
      -- Blessing-of-Light ranks displace same-spell
      -- cross-caster holders (C++ `Unit.cpp:3676-3680`,
      -- JEF-534 arm 3), bypassing `sameSpellReplaces`.
      .allows [(newSpell.id, heldCaster)]
    else if hasHot newSpell then
      -- Same-spell HoT cross-caster removal (C++
      -- `Unit.cpp:3668-3672`, JEF-589): new-side
      -- PERIODIC_HEAL/OBS_MOD_HEALTH sets `firstInChain`
      -- (`:3594-3599`), so the same-spell holder leaves
      -- before `sameSpellReplaces` (the `:3390-3415`
      -- presence test) is consulted.
      .allows [(newSpell.id, heldCaster)]
    else if sameSpellReplaces newSpell h.base.effects then
      .allows [(newSpell.id, heldCaster)]
    else .allows []
  else match lookupSpell store heldId with
    | none => .allows []
    | some proto =>
      if (triggersOf newSpell).contains heldId then .allows []
      else if proto.effects.any
          (fun eff => eff.triggerSpell = newSpell.id) then
        .allows []
      else
        let heldPassive := hasBit proto.attributes
          (attrPassive ||| attrDoNotDisplay)
        let chained := sameChain chains newSpell.id heldId
        -- PARTY involvement stays inline (no `let`): the
        -- shape corollaries split the whole gate tree.
        let passiveGate : Option ScanResult :=
          if !heldPassive then none
          else if heldCaster ≠ caster && !(newSpell.effects.any
              (fun eff => eff.effect = effectApplyAreaAuraParty)
              || proto.effects.any
              (fun eff => eff.effect = effectApplyAreaAuraParty)) then
            -- JEF-536 arm 2 PARTY-free pass (C++ `:3649-3651`):
            -- coexists regardless of rank.
            some (.allows [])
          else if isRankSpellDueToSpell chains newSpell proto then
            -- Rank fallthrough (C++ `:3653-3661`, JEF-533 arm
            -- 3): a weaker newcomer of the same chain is
            -- blocked, a stronger-or-equal one falls through.
            (if compareAuraRanks newSpell proto < 0
              then some (.blockedBy .passiveRank) else none)
          else some (.allows [])
        match passiveGate with
        | some r => r
        | none =>
          -- Spell-group arm (`Unit.cpp:3688-3700`): a shared
          -- rule decides before the spec gates.
          match checkSpellGroupStackRules chains groups rules
              heldId newSpell.id with
          | some (rule, group) =>
            if rule = groupStackRulePowerfulChain
                && isMorePowerfulSpell groups heldId newSpell.id
                  group then
              .blockedBy .groupChain
            else
              .allows [(heldId, heldCaster)]
          | none =>
            -- Death-item holders are never displaced by the
            -- specificity loop (Rust `exclusivity_allows`,
            -- aura.rs; C++ `Unit::RemoveNoStackAurasDueToAuraHolder`,
            -- `Unit.cpp:3702`; JEF-536 arm 4).
            let deathItemHeld := proto.effects.any
              (fun eff => eff.applyAuraName = auraChannelDeathItem)
            let newSpec := spellSpecific newSpell
            let heldSpec := spellSpecific proto
            let perTarget :=
              isSingleFromPerTarget newSpec heldSpec
                || (hasHot newSpell && chained)
            if deathItemHeld then .allows []
            else if perTarget
                || (isSingleFromPerTargetPerCaster newSpec heldSpec
                  && heldCaster = caster) then
              if (newSpec = .snare || newSpec = .negativeHaste)
                  && !compareSpellSpecificAuras newSpell proto then
                .blockedBy .snareStrength
              else if isRankSpellDueToSpell chains newSpell proto
                  && compareAuraRanks newSpell proto < 0 then
                .blockedBy .specRank
              else .allows [(heldId, heldCaster)]
            else if isSingleRanksPerTarget newSpec heldSpec
                && heldCaster ≠ caster
                && isRankSpellDueToSpell chains newSpell proto then
              if compareAuraRanks newSpell proto < 0 then
                .blockedBy .crossRank
              else .allows [(heldId, heldCaster)]
            else if hasPeriodicDamage newSpell
                && heldCaster ≠ caster
                && isRankSpellDueToSpell chains newSpell proto then
              -- Periodic damage: different ranks from different
              -- casters for the same chain coexist (C++
              -- `Unit.cpp:3762-3766`, JEF-533 arm 2).
              .allows []
            else if !isSingleFromPerTargetPerCaster newSpec heldSpec
                && isNoStackSpellDueToSpell newSpell proto chains groups rules then
              if isRankSpellDueToSpell chains newSpell proto
                  && compareAuraRanks newSpell proto < 0 then
                .blockedBy .noStackRank
              else .allows [(heldId, heldCaster)]
            else .allows []

/-- The exclusivity scan over all held holders in holder
order (Rust `exclusivity_allows`, aura.rs:2158-2342): the
first blocking holder decides, and pairs collected before it
are discarded. Rust snapshots `(spell, caster, passive,
per-index effect presence)` before the loop because
displacements mutate through `&mut self` afterwards; the
pure scan reads the same fields from the list it is given,
which the caller has already stripped of chain lowers —
matching Rust, whose snapshot is taken after those
removals. -/
def exclusivityScan (store : List SpellInfo)
    (chains : List ChainNode) (caster : Nat)
    (newSpell : SpellInfo) (hs : List Held)
    (groups : List SpellGroup := []) (rules : List (Nat × Nat) := []) :
    ScanResult :=
  match hs with
  | [] => .allows []
  | h :: rest =>
    match scanOne store chains caster newSpell h groups rules with
    | .blockedBy r => .blockedBy r
    | .allows pushed =>
      match exclusivityScan store chains caster newSpell rest groups
          rules with
      | .blockedBy r => .blockedBy r
      | .allows more => .allows (pushed ++ more)

/-- Execute displacement pairs in scan order (Rust remove
loop, aura.rs:2339-2341): each pair strips every matching
holder still present; returns survivors and the pairs
actually removed, in removal order. -/
def displacePairs (holders : List Held) :
    List (Nat × Nat) → List Held × List (Nat × Nat)
  | [] => (holders, [])
  | (spellId, caster) :: rest =>
    let step := removePair holders spellId caster
    let tail := displacePairs step.1 rest
    (tail.1, (step.2.map heldPair) ++ tail.2)

/-- Execute chain-lower spell ids in compare order (Rust
aura.rs:2471-2473): each id strips every holder of that
spell, any caster. -/
def displaceSpells (holders : List Held) :
    List Nat → List Held × List (Nat × Nat)
  | [] => (holders, [])
  | spellId :: rest =>
    let step := removeAllOfSpell holders spellId
    let tail := displaceSpells step.1 rest
    (tail.1, (step.2.map heldPair) ++ tail.2)

/-- Charged-only rebuild (Rust `apply_spell_aura` charged
branch into the add path; C++ `Unit.cpp:3373-3375` into the
fresh add): the first held holder of the `(spell, caster)`
pair is stripped and rebuilt last (Rust `auras.push`), with
the reapply's fresh durations and effects, a re-allotted
slot over the survivors, and stack reset to 1 (a fresh
`AuraHolder::new` — a charged-only spell never doses, so a
stack above 1 here could only come from the scripted
`setStackAmount` write, which the remove discards like
C++'s fresh construct). Positivity, cancelability, limit
stamp, and apply-time ride from the held holder: the first
three recompute to the same values (identical spell-side
inputs), and the clock is a model residual — Rust restamps
`apply_time_ms` from the reapply clock while the gate
threads no `now`, so a future charged-refresh trace with
nonzero apply clocks could mistie an eviction tiebreak.
Harmless today: the golden surface never carries
apply-time, and no trace refreshes a charged-only spell.
No match leaves the list unchanged (`gateStep` only calls
this on a match). Charges themselves are reseeded on the
Rust side and stay out of the model (proc charges never
enter stacking). -/
def rebuildRefresh (holders : List Held) (spell : SpellInfo)
    (caster : Nat) (freshDur : Int)
    (freshFx : List (Option Aura.EffectState)) : List Held :=
  match holders.find?
      (fun h => decide
        (h.base.spellId = spell.id ∧ h.base.caster = caster)) with
  | none => holders
  | some h =>
    let survivors := removeFirstPair holders (spell.id, caster)
    survivors ++
      [{ h with
        base :=
          { h.base with
            durationMs := freshDur
            maxDurationMs := freshDur
            effects := refreshEffects h.base.effects freshFx }
        slot := allocSlot h.positive
          (survivors.map fun s => s.slot)
        stack := 1 }]

/-- The full gate step: verdict plus the holder list after
refresh/displacement, before any fresh holder lands (Rust
`apply_spell_aura` from the refresh test through the
exclusivity removals, aura.rs:2448-2480 + :2158-2342 +
:2369-2405). Duration suppression is upstream
(`Aura.initialDuration`): this step runs only for an
application that survived it, exactly as Rust reaches the
refresh test only after normalizing.

Order is load-bearing: refresh first (a same-caster reapply
never blocks and never displaces, and takes the reapply's
fresh duration and effects — the charged-only shape
rebuilds through `rebuildRefresh` and the stacking shape
doses through `doseFirstHeld`, both under the same
`refresh` verdict, since the pair persists with a full
clock and an empty removed list, which is exactly what
the DRT inference reads as `refresh`), then the buff chain
compare (a higher held rank blocks with nothing removed;
lowers are stripped immediately), then the exclusivity scan
over what remains (a block there leaves the stripped lowers
removed — see `Verdict.block`).

Named absences, all kept: EXC-AUR-11 CLOSED by the
JEF-535 arm1 fix — the IsNoStack arm displaces
non-spec-excluded pairs the predicate refuses to stack,
with a chained weaker rank blocking instead; the closure
keeps two named carve-outs with JEF-533 (the predicate's
`IsRank` disjunct plus the periodic-damage cross-caster
skip) and the group-rule pre-check with arm2 (the ARM2
SEAM). EXC-AUR-12 no spell-group, less-powerful, or
more-powerful lists and no BOUNCED gates are consulted
(U-AUR-5: the C++ bounced context was not read in the
inventory);
EXC-AUR-15 no area-aura caster exception — an area aura
from the same caster refreshes/displaces like any other;
EXC-AUR-16 no in-use parent-aura skip — a holder whose aura
is mid-apply is an ordinary scan entry; EXC-AUR-18
CLOSED by the JEF-535 arm3 fix — the exclusive-aura system
lives at the modifier layer (`suppressedOverlay`), not the
holder gate: both holders persist and the weaker modifier
suppresses; EXC-AUR-25 per-caster single-target tracking
(Rust `Map::single_cast_targets`: Custom `0x100`
derivation + pair rule, apply-side cross-victim strip,
funnel unregister, despawn/logout purge) is unmodeled
here — the per-victim gate cannot express other-victim
strips, and no fixture carries the flag, so the DRT is
unaffected (the save-filter heuristic
`RemovalFunnel.savableRows` is unchanged). -/
def gateStep (store : List SpellInfo) (chains : List ChainNode)
    (holders : List Held) (caster : Nat)
    (newSpell : SpellInfo) (freshDur : Int)
    (freshFx : List (Option Aura.EffectState))
    (groups : List SpellGroup := []) (rules : List (Nat × Nat) := []) :
    Verdict × List Held :=
  match (if passiveSelfStackSkipsRefresh newSpell then none
    else refreshFirstHeld holders newSpell.id caster freshDur freshFx) with
  | some refreshed =>
    match refreshRoute newSpell with
    | .rebuild =>
      (.refresh,
        rebuildRefresh holders newSpell caster freshDur freshFx)
    | .dose =>
      (.refresh,
        doseFirstHeld holders newSpell.id caster
          newSpell.stackAmount)
    | .inPlace => (.refresh, refreshed)
  | none =>
    let cmp := chainRankCompare store chains holders newSpell
    if cmp.1 then (.block .buffRank [], holders)
    else
      let low := displaceSpells holders cmp.2
      match exclusivityScan store chains caster newSpell low.1 groups
          rules with
      | .blockedBy r => (.block r low.2, low.1)
      | .allows pairs =>
        let disp := displacePairs low.1 pairs
        -- Post-loop strip (`Unit.cpp:3792-3795`):
        -- less-powerful members drop even when the scan
        -- skipped them. The new holder is not built yet, so
        -- no `except` is needed (C++ inserts at `:3474`).
        let stripped := displaceSpells disp.1
          (listLessPowerfulSpells groups rules newSpell.id)
        let removed := low.2 ++ disp.2 ++ stripped.2
        if removed.isEmpty then (.fresh, stripped.1)
        else (.displace removed, stripped.1)

/-- The verdict alone (`gateStep` first projection): the
P-AUR-1..P-AUR-10 decision surface. -/
def stackGate (store : List SpellInfo) (chains : List ChainNode)
    (holders : List Held) (caster : Nat)
    (newSpell : SpellInfo) (freshDur : Int)
    (freshFx : List (Option Aura.EffectState))
    (groups : List SpellGroup := []) (rules : List (Nat × Nat) := []) :
    Verdict :=
  (gateStep store chains holders caster newSpell freshDur freshFx
    groups rules).1

/-- Dead-target eligibility (Rust `can_target_dead_target`,
entry.rs; C++ `CanTargetDeadTarget`, `SpellEntry.h:881`):
the EX2 allow-dead bit or the death-only shape (EX3 ghost
bit or the hardcoded 2584). The C++ Targets-mask arm
(`SpellEntry.h:879`) is unmodeled: every fixture spell on
both sides carries `targets = 0` (asserted in the Rust
DRT sync check), so the DRT slice agrees exactly, and the
full Rust predicate including the mask arm is pinned by
Rust unit tests. -/
def canTargetDeadTarget (spell : SpellInfo) : Bool :=
  hasBit spell.attributesEx2 attrEx2AllowDeadTarget
    || hasBit spell.attributesEx3 attrEx3OnlyOnGhosts
    || spell.id = deathOnlySpellId

/-- Death persistence (Rust `is_death_persistent_spell`;
C++ `IsDeathPersistentSpell`, `SpellEntry.h:891`, the
1.12.1 arm): the EX3 allow-aura-while-dead bit. -/
def isDeathPersistentSpell (spell : SpellInfo) : Bool :=
  hasBit spell.attributesEx3 attrEx3AllowAuraWhileDead

/-- The `:1611` backstop verdict: a dead victim takes the
aura exactly when the spell targets the dead or is
death-persistent (Rust `apply_spell_aura`, aura.rs). -/
def deadVictimTakes (spell : SpellInfo) (victimAlive : Bool) : Bool :=
  victimAlive || canTargetDeadTarget spell || isDeathPersistentSpell spell

/-- Result of one full application (`applyAura`). -/
structure ApplyResult where
  /-- Gate verdict. -/
  verdict : Verdict
  /-- Holders after the application (fresh holder appended
  last when it landed, as Rust pushes it). -/
  holders : List Held
  /-- A fresh holder landed: false on refresh/block, on the
  all-absent-effects construction suppression (where the
  displacements still happened), and on newcomer
  self-eviction. -/
  landed : Bool
  /-- Evicted `(spell, caster)` pair when the limit fired
  and the newcomer survived (`none` otherwise,
  including newcomer self-eviction, which removes no
  listed holder). -/
  evicted : Option (Nat × Nat)
deriving DecidableEq

/-- One full aura application (Rust `apply_spell_aura`,
aura.rs:2425-2710, stacking-relevant spine): `none` is the
duration suppression (`duration = none`, EXC-TMR-25 in the
AU seam — Rust returns before even the refresh test);
otherwise the gate runs: on refresh the reapply's duration
and effects land through `refreshHeld` (EXC-AUR-5 closed),
through `rebuildRefresh` for the charged-only shape
(EXC-AUR-2 charges half closed — same `refresh` verdict,
rebuilt holder), or through `doseFirstHeld` for the
stacking shape (EXC-AUR-1 closed — same `refresh`
verdict, dosed holder), and on displace/fresh the fresh holder is
built by `freshHeld` and appended. Past the
limit the least-important holder is evicted first
(`limitEvictPair`; possibly the newcomer, which then lands
nothing) and the newcomer re-allots over the survivors.
Amount snapshots, spell-mod charges, script inits, immunity
purges, and event hooks inside the construct loop never
change which holders exist and stay out; `freshEffects`
carries their timer-seam result. Victim liveness gates
inside apply (U-AUR-2, closed): a dead victim takes
nothing unless the spell targets the dead or is
death-persistent (`deadVictimTakes`, C++
`SpellEffects.cpp:1611` via Rust `apply_spell_aura`);
the backstop sits after the duration gate and before
the refresh test, so `none` covers both suppressions.
The C++ ghost-mode `PlayerLoading` waiver has no
counterpart by design (LOAD-BYPASS): the Rust load
path builds holders directly and never enters apply. -/
def applyAura (store : List SpellInfo) (chains : List ChainNode)
    (holders : List Held) (victim caster : Nat)
    (victimAlive : Bool)
    (newSpell : SpellInfo) (duration : Option Int)
    (freshEffects : List (Option Aura.EffectState))
    (now : Nat) (groups : List SpellGroup := [])
    (rules : List (Nat × Nat) := []) : Option ApplyResult :=
  match duration with
  | none => none
  | some d =>
    if deadVictimTakes newSpell victimAlive then
      let step := gateStep store chains holders caster newSpell d
        freshEffects groups rules
      match step.1 with
      | .block _ _ | .refresh =>
        some
          { verdict := step.1
            holders := step.2
            landed := false
            evicted := none }
      | .displace _ | .fresh =>
        match freshHeld step.2 victim caster chains newSpell
            duration freshEffects now with
        | none =>
          some
            { verdict := step.1
              holders := step.2
              landed := false
              evicted := none }
        | some held =>
          -- Limit eviction over the candidates (Rust
          -- `add_aura_holder` check): the newcomer joins the
          -- count, then the loser leaves.
          let cands := step.2 ++ [held]
          let limit :=
            if held.positive then maxPositiveAuras else debuffLimit
          match limitEvictPair cands held.positive limit with
          | none =>
            some
              { verdict := step.1
                holders := cands
                landed := true
                evicted := none }
          | some q =>
            if q = heldPair held then
              -- The newcomer lost: the survivors stand and
              -- nothing lands (Rust returns slotless).
              some
                { verdict := step.1
                  holders := step.2
                  landed := false
                  evicted := none }
            else
              -- The newcomer re-allots over the
              -- post-eviction survivors (Rust scans after
              -- the eviction).
              let survivors := removeFirstPair step.2 q
              some
                { verdict := step.1
                  holders := survivors ++ [reallot held survivors]
                  landed := true
                  evicted := some q }
    else none

/-! ## Exclusive-aura suppression overlay (P-AUR-19) -/

/-- Spell ids that stack with everything
(`_IsExclusiveSpellAura`, `SpellAuras.cpp:8016-8079`):
Blasted-lands item buffs + Spirit of Zanza, alcohols, the
mid list, Love-is-in-the-Air buffs. -/
def exclusiveExceptionIds : List Nat :=
  [10693, 10691, 10668, 10671, 10667, 10670, 10669, 10672,
   10692, 10690, 24382, 25804, 20875, 25722, 25037, 22789,
   22790, 6114, 5020, 5021, 23179, 20007, 20572, 17038,
   16329, 25891, 18264, 12022, 22817, 19506, 20905, 20906,
   18262, 24932, 24907, 22888, 15366, 22820, 17628, 22730,
   18141, 18125, 18192, 18191, 25661, 24427, 17528, 23697,
   27664, 27665, 27666, 27669, 27670, 27671]

/-- Spell-row half of the exclusive flag
(`_IsExclusiveSpellAura`, `SpellAuras.cpp:8007-8164`): raid
area auras, the exception ids, the family-mask arms, and
food never are; otherwise the (live) aura type decides,
several arms reading the proto base points. The
druid-hurricane arm (`:8108-8114`) is compiled out past
1.7.1 — named, not ported. -/
def isExclusiveSpellAura (spell : SpellInfo) (effIdx aura : Nat) :
    Bool :=
  let eff := effectAt spell effIdx
  if eff.effect = effectApplyAreaAuraRaid then false
  else if exclusiveExceptionIds.contains spell.id then false
  else if spell.id = 17538 then effIdx == 0
  else if spell.spellFamilyName = familyWarlock
      && hasBit spell.spellFamilyFlags (2 ^ cfWarlockImpBuffs) then
    false
  else if spell.spellFamilyName = familyShaman
      && hasBit spell.spellFamilyFlags (2 ^ cfShamanStrengthOfEarth) then
    false
  else if spell.spellFamilyName = familyWarrior
      && hasBit spell.spellFamilyFlags (2 ^ cfWarriorBattleShout) then
    false
  else if spell.spellFamilyName = familyPaladin
      && hasBit spell.spellFamilyFlags
        (2 ^ cfPaladinBlessingOfMight ||| 2 ^ cfPaladinBlessings) then
    false
  else if spell.spellFamilyName = familyHunter
      && hasBit spell.spellFamilyFlags (2 ^ cfHunterAspectOfTheHawk) then
    false
  else if hasBit spell.attributesEx2 attrEx2RetainItemCast then false
  else if aura = auraModHealingDone || aura = auraModDamageDone
      || aura = auraModAttackPowerPct
      || aura = auraModRangedAttackPowerPct
      || aura = auraModAttackPower || aura = auraModRangedAttackPower
      || aura = auraModPowerRegen || aura = auraModDamagePercentTaken
      || aura = auraModStat || aura = auraWaterBreathing
      || aura = auraModSpellCritChance then
    true
  else if aura = auraModAttackerSpellCritChance then
    spell.spellFamilyName != familyMage
  else if aura = auraModHealingPct then
    decide (eff.basePoints ≥ 0)
  else if aura = auraModResistancePct then
    spell.spellFamilyName != familyShaman
      && spell.spellFamilyName != familyPriest
  else if aura = auraModMeleeHaste || aura = auraModDecreaseSpeed then
    decide (eff.basePoints < 0)
  else false

/-- Per-effect exclusive flag (`Aura::ComputeExclusive`,
`SpellAuras.cpp:8166-8173`): the `PASSIVE` attribute bit
vetoes; otherwise the spell-row half decides. Seam: the
second C++ passive shape (attributes exactly
`DO_NOT_DISPLAY` with duration index 21,
`SpellAuras.cpp:6521`) is not modeled — the model carries
the precomputed duration, not the index. No fixture row
takes that shape
(`exclusive_overlay_seam_closed` pins its absence). -/
def computeExclusive (spell : SpellInfo) (effIdx aura : Nat) :
    Bool :=
  if hasBit spell.attributes attrPassive then false
  else isExclusiveSpellAura spell effIdx aura

/-- One effect's exclusive-comparison key
(`Aura::CheckExclusiveWith` inputs,
`SpellAuras.cpp:8179-8200`): live aura/misc/amount. Seam:
the item-type arm is not modeled — `EffectInfo` carries no
item type (golden spell rows never have), so the overlay is
sound where co-compared pairs share item 0 (the
suppression trace: `exclusive_overlay_seam_closed`; the
item-1 mod-source rows sit outside that trace). -/
structure ExclusiveKey where
  aura : Nat
  misc : Int
  amount : Int
deriving DecidableEq, Repr

/-- Exclusive comparison (`Aura::CheckExclusiveWith`,
`SpellAuras.cpp:8179-8200`): 0 = different category, 1 =
mine more important, 2 = other more important. Positive
amounts race upward, negative amounts race downward; ties
read 1 (the newcomer wins). -/
def checkExclusiveWith (mine other : ExclusiveKey) : Nat :=
  if other.aura != mine.aura || other.misc != mine.misc
      || decide ((other.amount > 0) ≠ (mine.amount > 0)) then
    0
  else if other.amount > mine.amount && mine.amount ≥ 0 then 2
  else if other.amount < mine.amount && mine.amount < 0 then 2
  else 1

/-- One exclusive candidate: holder identity plus slot and
key, in scan order. -/
structure ExclusiveCand where
  spell : Nat
  caster : Nat
  slot : Nat
  key : ExclusiveKey
deriving DecidableEq, Repr

/-- Candidate identity triple. -/
def candTriple (c : ExclusiveCand) : Nat × Nat × Nat :=
  (c.spell, c.caster, c.slot)

/-- One `GetMostImportantAuraAfter` loop step
(`Unit.cpp:10648-10661`): the first same-category entry
seeds; an entry replaces the seed on a 1. -/
def considerExclusive (best : Option ExclusiveCand)
    (c : ExclusiveCand) (like : ExclusiveKey) :
    Option ExclusiveCand :=
  match best with
  | none => if checkExclusiveWith c.key like > 0 then some c else none
  | some b =>
    if checkExclusiveWith c.key b.key = 1 then some c else some b

/-- Most-important exclusive effect of `like`'s category
(`Unit::GetMostImportantAuraAfter`,
`Unit.cpp:10628-10672`), skipping `except`: candidates in
order, first same-category seeds, replace on a 1 (ties go
later — insertion order). Unapplied same-category others
are not candidates (the C++ `:8219` reentrancy refusal is
not modeled; see the Rust `most_important_aura_after`
residual). -/
def mostImportantAfter (cands : List ExclusiveCand)
    (like : ExclusiveKey) (except : Option (Nat × Nat × Nat)) :
    Option ExclusiveCand :=
  cands.foldl
    (fun best c =>
      if except = some (candTriple c) then best
      else considerExclusive best c like)
    none

/-- Flagged candidates of one holder, slots in order:
the live aura/misc come from the held effect, the amount
from the spell row's simple value (base points + dice —
the model's dummy holder amounts are all zero, so the
overlay cannot read them; the seam test pins
live-equals-base on the suppression trace), and a
store-absent spell (fabricated holders) never flags. -/
def holderExclusiveCands (store : List SpellInfo) (h : Held) :
    List ExclusiveCand :=
  [0, 1, 2].filterMap fun slot =>
    match h.base.effects[slot]? with
    | some (some e) =>
      match lookupSpell store h.base.spellId with
      | none => none
      | some s =>
        if computeExclusive s slot e.auraType then
          some
            (ExclusiveCand.mk h.base.spellId h.base.caster slot
              ⟨e.auraType, e.miscValue, simpleValue s slot⟩)
        else none
    | _ => none

/-- Flagged candidates over a holder list, in holder then
slot order. -/
def exclusiveCandidates (store : List SpellInfo)
    (holders : List Held) : List ExclusiveCand :=
  holders.foldl (fun acc h => acc ++ holderExclusiveCands store h) []

/-- One simulation step (`ExclusiveAuraCanApply`,
`SpellAuras.cpp:8202-8238`): no winner applies; winning
displaces the winner (which suppresses); losing (2)
suppresses. 0 is unreachable (the winner shares the
category by construction) and fails open like the Rust
port. -/
def overlayStep (applied : List ExclusiveCand)
    (supp : List (Nat × Nat × Nat)) (c : ExclusiveCand) :
    List ExclusiveCand × List (Nat × Nat × Nat) :=
  match mostImportantAfter applied c.key none with
  | none => (applied ++ [c], supp)
  | some w =>
    match checkExclusiveWith c.key w.key with
    | 2 => (applied, candTriple c :: supp)
    | _ =>
      (applied.filter (fun a => a != w) ++ [c],
        candTriple w :: supp)

/-- Suppression overlay: the suppressed `(spell, caster,
slot)` set over a holder list, simulating sequential adds
in holder then slot order (C++ `m_modAuras` insertion
order). This is the whole exclusive-aura system at the
modifier layer — the holder gate never consults it, both
holders persist, and only the weaker modifier suppresses.
Suppressed triples come out in reverse discovery order. -/
def suppressedOverlay (store : List SpellInfo)
    (holders : List Held) : List (Nat × Nat × Nat) :=
  let (_, supp) :=
    (exclusiveCandidates store holders).foldl
      (fun acc c => overlayStep acc.1 acc.2 c) ([], [])
  supp

end AzerothSpec.StackGate
