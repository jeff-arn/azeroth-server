/-
Spell cast gating precedence — Lean 4 model (gating seam JEF-330,
slice JEF-401).

Pins: each definition is pinned in its doc comment to the Rust
source and to the C++ parity oracle (VMaNGOS is Tier 1 truth;
see `agent-docs/spec-mapping.md`, reqs P-GAT-1..P-GAT-21, inventory
JEF-400). This file models the RUST behavior branch-for-branch:
one ordered verdict pipeline (`checkCast`) over caster, spell
entry, target, options, `now`, and the cooldown store. Where
Rust and C++ diverge, the divergence stays a named exception
(EXC-GAT-1..EXC-GAT-34, plus the cooldown-seam pair
EXC-GATE-7/11 at P-GAT-7) recorded at the exact definition it
touches; nothing is smoothed toward either side, and order is
Rust order even where it swaps C++ precedence (GAT-2/4;
GAT-1/3 closed by 405-C1).
Theorems over this model and the trace comparison against Rust
are the following slices (JEF-402, JEF-403).

One-model verdict (inventory JEF-400): ONE model, no
submodels. The chain is a single linear pipeline returning the
three-way verdict Rust itself returns (`CastOutcome`:
started, failed with a code byte, unknown spell); every gate
except the silent unknown-spell drop is an `Option` failure
code (`none` passes the gate). P-GAT-7 composes
`AzerothSpec.Cooldown.castGate`/`hasCooldown` verbatim rather
than remodeling the proven GCD/cooldown machine; the power
sentinel is `AzerothSpec.Cast.powerHealth` verbatim. Handler
arms (`SpellHandler.cpp`) stay OUT except as cited pins for
P-GAT-1/4/5; packet bytes stay OUT except code values
(GAT-29 is recorded at `emitsFailurePacket`).

Geometry boundary (brief): distances, line-of-sight
computation, facing angles, and arcs are EXPLICIT predicate
inputs, read only for their trigger conditions. The unit
range measurement behind `rangeExceeded`/`distBelowMin` is
modeled as exact-`Rat` defs below (EXC-GAT-22/23 CLOSED);
dest geometry is likewise exact defs below (EXC-GAT-24 CLOSED);
facing and LOS stay inputs. The same extraction style carries
the other map
reads the chain
performs (known-spell, immunity votes, chain-rank vote, item
counts, script verdict): the holder/DB scans behind them stay
caller-side, as in `AzerothSpec.Cooldown` and
`AzerothSpec.Combat`. Spell-method projections that would need
the DBC stores (`isPositive`, per-effect positivity, talent
cost, min-range positivity) enter as `SpellInfo` fields; pure
bit-shape methods (`needsComboPoints`, `isFromBehindOnly`,
`ignoreLineOfSight`) are recomputed here branch-for-branch.

Rust sources:
* Prepare chain and target validation:
  `vmangos-rs/crates/mangos-map/src/spells/cast.rs`
  (`cast_spell` :21-415, loot arms :441-544, pet :551-578,
  `check_target` :581-983, reagents :1659-1707, LOS helpers
  :1729-1780, creature type :1788-1820)
* Spell rows and rank/power helpers:
  `vmangos-rs/crates/mangos-spells/src/entry.rs`
  (:357-362 area targets, :550-560 ranges, :567-598 power cost,
  :743-745 mod composition via the cooldown seam, :750-796
  positivity targets, :877-915 positivity/combo/behind/LOS,
  :1143-1186 rank selection) and
  `vmangos-rs/crates/mangos-spells/src/defines.rs`
  (target/effect/power/aura-state/cast-result vocabulary)
* Cooldown gate, shapeshift gate, hostile pair:
  `vmangos-rs/crates/mangos-map/src/spells/cooldown.rs`
  (:91-95, :104-112, :186-207, :842-871, :878-934)
* Cast request records:
  `vmangos-rs/crates/mangos-map/src/spells.rs`
  (:260-314 target/options, :409-413 outcome)
* Script check-cast dispatch (bodies OUT, verdict input):
  `vmangos-rs/crates/mangos-map/src/spell_scripts/check_cast.rs`
  (:9-45)
* Loot-arm helpers: `vmangos-rs/crates/mangos-map/src/loot.rs`
  (:1133-1165 pickpocket, :1171-1232 skinning); combo target
  `combo.rs:40-44`; pet lookup `pets.rs:173-178`; facing
  `spell_scripts.rs:48-58` + `procs.rs:2087-2101`; creature
  mask `spells/damage.rs:11-26`; rank vote
  `spells/aura.rs:2369-2405`; AV gate `bg_av.rs:1931-1956`.

C++ oracle (all under `vmangos/src/game/`): `Spells/Spell.cpp`
(`prepare` :3458-3550, `CheckCast` :5472-6573,
`CheckCasterAuras` :6646-6760, `CheckRange` :6936-7030,
`CalculatePowerCost` :7032-7100, `CheckPower` :7102-7139,
`IgnoreItemRequirements` :7141-7156, `CheckItems`
:7158-7450), `Handlers/SpellHandler.cpp:286-340`,
`Objects/SpellCaster.cpp` (:1727-1745 slot test, :2120-2129
`HasGCD`, :2202-2229 `IsSpellReady`), `Spells/SpellEntry.cpp`
(:1012-1054 shapeshift), `Spells/SpellMgr.cpp:1302-1342`
(rank), `Objects/Unit.cpp:3025-3038` (behind),
`Objects/Object.cpp:1737-1750,1849` (melee reach, facing).

Idealizations, uniform across the file:

* Ids, GUIDs, attribute words, codes, and the millisecond
  clock are unbounded `Nat` (Rust `u32`/`u8`); signed reagent
  ids, skill requirements, and the skinning roll are exact
  `Int`; `f32` spell-mod/range/health arithmetic reaches this
  model only through exact comparisons or `Rat` destination
  coordinates, with binary rounding unmodeled (the spell-mod
  composition itself is the cooldown seam's exact `Rat` one).
  The 20%-health test is the exact integer `5 * hp < max`
  form of Rust's `f32` compare (GAT-7 keeps the predicate
  divergence against C++ `HasAuraState`).
* The spell and chain stores are association lists, first
  match by id, as in `AzerothSpec.Cooldown.Store`. The rank
  prev-walk is fueled by the chain-table length: every
  acyclic chain terminates inside that bound, and a cyclic
  table (no Rust counterpart; the Rust loop would not
  terminate) reads as `none` past it.
* `CastOptions.custom_base_points` (spells.rs:309) is
  dropped: no gate in this chain reads it (execution and the
  script Life Tap arm read base points, both OUT).
* Caller invariants, stated once: `cooldownInfo` projects
  the same row the other `SpellInfo` fields project;
  `victim` facts describe the `CastTarget.unit` guid when
  the target is a unit (a missing record is encoded as
  `positioned = false`, as the Rust `unit_position` miss);
  destination/corpse/pet/loot predicates describe the arm
  that reads them. Unread arms' inputs are inert.

Explicitly OUT of this seam: cast start/execution, GCD
arming, cooldown writes, power/reagent taking, packet bytes
past code values (GAT-29), the script-arm bodies behind
P-GAT-20, and every C++ arm with no Rust counterpart —
GAT-30 (caster/target-state arms), GAT-31 (effect arms),
GAT-32 (aura arms plus trade) are named at `checkCast`,
the one definition that would hold them. GAT-33 (landing
re-check) is CLOSED: it landed in execution
(`execute_cast`, EXC-GAT-33 CLOSED), which is outside
`checkCast`'s prepare surface — the re-check is pinned by
`landingRangeBonus` below plus Rust probes, not by this
pipeline. Unresolved items U-GAT-1..U-GAT-5 from the
inventory stay unresolved here and are named at the
definitions they touch (U-GAT-5: no C++ execution anywhere;
enum values were verified by counting under 1.12.1 flags,
see GAT-29).
-/

import AzerothSpec.Cooldown
import AzerothSpec.Cast
import AzerothSpec.LootCore
import AzerothSpec.LootRights

namespace AzerothSpec.Gate

open AzerothSpec.Cooldown

/-! ## Failure codes

Every code value was verified by enum count under 1.12.1
flags (GAT-29, `vmangos/src/game/Spells/SpellDefines.h:350-526`):
7/9/10/19/22/23/29/30/34/35/38/40/42/43/44/51/52/54/60/61/70/76/
77/86/89/90/96/97/100/101/103/109/112/114/116/118/122/124/145
match the C++ values. Rust names live in
`mangos-spells/src/defines.rs:554-621`. -/

/-- `SPELL_FAILED_ALREADY_AT_FULL_HEALTH`
(Rust defines.rs `FAILED_ALREADY_AT_FULL_HEALTH`;
`SpellDefines.h:353`, enum-counted 1 at 1.12.1): the
consumable heal arm (`Spell.cpp:7215-7227`). -/
def failedAlreadyAtFullHealth : Nat := 1

/-- `SPELL_FAILED_ALREADY_AT_FULL_POWER`
(`SpellDefines.h:354`, enum-counted 2 at 1.12.1): the
consumable energize arm (`Spell.cpp:7230-7248`). -/
def failedAlreadyAtFullPower : Nat := 2

/-- `SPELL_FAILED_AURA_BOUNCED` (Rust defines.rs:554). -/
def failedAuraBounced : Nat := 7

/-- `SPELL_FAILED_BAD_IMPLICIT_TARGETS` (defines.rs:555). -/
def failedBadImplicitTargets : Nat := 9

/-- `SPELL_FAILED_BAD_TARGETS` (defines.rs:556). -/
def failedBadTargets : Nat := 10

/-- `SPELL_FAILED_CANT_BE_DISENCHANTED` (12): the
disenchant gate (`Spell.cpp:7443-7461`) — missing or
loot-disabled item target, trade-slot owner mismatch,
null prototype, or missing `DisenchantID` /
`NO_DISENCHANT` flag. First-hand enum count at 1.12.1
(`SpellDefines.h:364`; no `SUPPORTED_CLIENT_BUILD`
gate precedes it, so the count holds on every build). -/
def failedCantBeDisenchanted : Nat := 12

/-- `SPELL_FAILED_CASTER_DEAD` (defines.rs:558). -/
def failedCasterDead : Nat := 19

/-- `SPELL_FAILED_CASTER_AURASTATE` (defines.rs:662-666):
the health power arm (`Spell.cpp:7113-7118`). -/
def failedCasterAurastate : Nat := 18

/-- `SPELL_FAILED_CONFUSED` (defines.rs:585). -/
def failedConfused : Nat := 22

/-- `SPELL_FAILED_FLEEING` (defines.rs:586). -/
def failedFleeing : Nat := 30

/-- `SPELL_FAILED_ITEM_GONE` (defines.rs:560-561): totem arm. -/
def failedItemGone : Nat := 38

/-- `SPELL_FAILED_EQUIPPED_ITEM_CLASS` (25): the target-item
fit arm (`Spell.cpp:7266-7267`) and the equipped-item else arm
(`:7296`) — first-hand enum count at 1.12.1
(`SpellDefines.h:381`; every `SUPPORTED_CLIENT_BUILD` gate
true, so `CANT_BE_PROSPECTED` sits at 13 and shifts the tail). -/
def failedEquippedItemClass : Nat := 25

/-- `SPELL_FAILED_EQUIPPED_ITEM_CLASS_MAINHAND` (26): the EX3
main-hand arm (`Spell.cpp:7287-7289`,
`SUPPORTED_CLIENT_BUILD > CLIENT_BUILD_1_5_1` true at 1.12.1,
`SpellDefines.h:383`). -/
def failedEquippedMainhand : Nat := 26

/-- `SPELL_FAILED_EQUIPPED_ITEM_CLASS_OFFHAND` (27): the EX3
off-hand arm (`Spell.cpp:7291-7294`,
`SUPPORTED_CLIENT_BUILD > CLIENT_BUILD_1_9_4` true at 1.12.1,
`SpellDefines.h:386`). -/
def failedEquippedOffhand : Nat := 27

/-- `SPELL_FAILED_MAINHAND_EMPTY` (45): the `HELD_ITEM_ONLY`
arm (`Spell.cpp:7269-7270`, `SpellDefines.h:405`). -/
def failedMainhandEmpty : Nat := 45

/-- `SPELL_FAILED_NOT_TRADEABLE` (63): the enchant
trade-slot block (`Spell.cpp:7408,7415`; first-hand enum
count at 1.12.1, `SpellDefines.h:423`). -/
def failedNotTradeable : Nat := 63

/-- `SPELL_FAILED_ERROR` (28): the enchant trade-slot
block naming an unknown `SpellItemEnchantment` id
(`Spell.cpp:7411-7413`; first-hand enum count at 1.12.1,
`SpellDefines.h:388`). -/
def failedError : Nat := 28

/-- `SPELL_FAILED_ITEM_NOT_READY` (defines.rs:562-564): reagent
arm (`SPELL_FAILED_REAGENTS` is never emitted server-side). -/
def failedItemNotReady : Nat := 40

/-- `SPELL_FAILED_NO_CHARGES_REMAIN` (`cast_result`
in defines.rs): a charged cast-item slot reading zero on the
instance (`Spell.cpp:7194-7197`; first-hand enum count 68 at
1.12.1). -/
def failedNoChargesRemain : Nat := 68

/-- `SPELL_FAILED_NO_AMMO` (67): the ammo arm
(`Spell.cpp:7478-7517`) — no ammo id, null ammo
prototype, non-projectile class, wrong
projectile-vs-weapon pairing, or zero count. First-hand
enum count at 1.12.1 (`SpellDefines.h:427`; every
`SUPPORTED_CLIENT_BUILD` gate true, so
`CANT_BE_PROSPECTED` sits at 13 and shifts the tail). -/
def failedNoAmmo : Nat := 67

/-- `SPELL_FAILED_NEED_EXOTIC_AMMO` (49): the ammo arm's
exotic gate (`Spell.cpp:7494-7495`) — the spell carries
`SPELL_ATTR_NEED_EXOTIC_AMMO` but the ammo template lacks
`ITEM_FLAG_EXOTIC`. First-hand enum count at 1.12.1
(`SpellDefines.h:409`; same all-gates-true count). -/
def failedNeedExoticAmmo : Nat := 49

/-- `SPELL_FAILED_EQUIPPED_ITEM` (24): the ammo arm's
missing ranged weapon (`Spell.cpp:7470-7471`).
First-hand enum count at 1.12.1 (`SpellDefines.h:380`;
same all-gates-true count). -/
def failedEquippedItem : Nat := 24

/-- `SPELL_FAILED_REQUIRES_SPELL_FOCUS` (94): the
spell-focus arm (`Spell.cpp:7300-7313`; first-hand enum count
94 at 1.12.1, `SpellDefines.h:460`; every
`SUPPORTED_CLIENT_BUILD` gate true). -/
def failedRequiresSpellFocus : Nat := 94

/-- `SPELL_FAILED_LINE_OF_SIGHT` (defines.rs:568). -/
def failedLineOfSight : Nat := 42

/-- `SPELL_FAILED_LOWLEVEL` (defines.rs:594-597). -/
def failedLowlevel : Nat := 43

/-- `SPELL_FAILED_LOW_CASTLEVEL` (defines.rs:592-593):
skinning skill gate. Distinct from `failedLowlevel`. -/
def failedLowCastlevel : Nat := 44

/-- `SPELL_FAILED_NOT_BEHIND` (defines.rs:569-570). -/
def failedNotBehind : Nat := 51

/-- `SPELL_FAILED_NOT_INFRONT` (defines.rs:609-612):
target-faces-caster arm. Distinct from
`failedUnitNotInfront`. -/
def failedNotInfront : Nat := 54

/-- `SPELL_FAILED_NOT_KNOWN` (defines.rs:573). Recorded
because the known-spell gate does NOT use it: Rust sends
`failedUnknown` there (GAT-10). No gate below returns it. -/
def failedNotKnown : Nat := 56

/-- `SPELL_FAILED_NOT_READY` (defines.rs:571): the single
code P-GAT-7 emits. The value is the cooldown seam's
`AzerothSpec.Cooldown.failedNotReady`; kept as a name here
so gate docs read uniformly. -/
def failedNotReadyCode : Nat := failedNotReady

/-- `SPELL_FAILED_NOT_SHAPESHIFT` (defines.rs:572). -/
def failedNotShapeshift : Nat := 61

/-- `SPELL_FAILED_NO_COMBO_POINTS` (defines.rs:576-577). -/
def failedNoComboPoints : Nat := 70

/-- `SPELL_FAILED_NO_PET` (defines.rs:615-617). -/
def failedNoPet : Nat := 76

/-- `SPELL_FAILED_NO_POWER` (defines.rs:578). -/
def failedNoPower : Nat := 77

/-- `SPELL_FAILED_ONLY_SHAPESHIFT` (defines.rs:579). -/
def failedOnlyShapeshift : Nat := 86

/-- `SPELL_FAILED_OUT_OF_RANGE` (defines.rs:580). -/
def failedOutOfRange : Nat := 89

/-- `SPELL_FAILED_PACIFIED` (defines.rs:587). -/
def failedPacified : Nat := 90

/-- `SPELL_FAILED_SILENCED` (defines.rs:584). -/
def failedSilenced : Nat := 96

/-- `SPELL_FAILED_SPELL_IN_PROGRESS` (defines.rs:589). -/
def failedSpellInProgress : Nat := 97

/-- `SPELL_FAILED_SPELL_UNAVAILABLE` (defines.rs:
`FAILED_SPELL_UNAVAILABLE`; `SpellDefines.h:465`, all
`SUPPORTED_CLIENT_BUILD` gates true at 1.12.1): the AV
shredder-gate code (EXC-GAT-28 CLOSED). -/
def failedSpellUnavailable : Nat := 99

/-- `SPELL_FAILED_STUNNED` (defines.rs:588). -/
def failedStunned : Nat := 100

/-- `SPELL_FAILED_TARGETS_DEAD` (defines.rs:590). -/
def failedTargetsDead : Nat := 101

/-- `SPELL_FAILED_TARGET_NOT_DEAD` (defines.rs:694-697):
death-only spell on a living unit target. -/
def failedTargetNotDead : Nat := 110

/-- `SPELL_FAILED_TARGET_AURASTATE` (defines.rs:591):
positive-immunity arm. -/
def failedTargetAurastate : Nat := 103

/-- `SPELL_FAILED_TARGET_IS_PLAYER` (defines.rs:565-567). -/
def failedTargetIsPlayer : Nat := 109

/-- `SPELL_FAILED_TARGET_NOT_LOOTED` (defines.rs:598-599). -/
def failedTargetNotLooted : Nat := 112

/-- `SPELL_FAILED_TARGET_NO_POCKETS` (defines.rs:600-601). -/
def failedTargetNoPockets : Nat := 114

/-- `SPELL_FAILED_TARGET_UNSKINNABLE`
(defines.rs:602-603). -/
def failedTargetUnskinnable : Nat := 116

/-- `SPELL_FAILED_TOO_CLOSE` (defines.rs:581-583). -/
def failedTooClose : Nat := 118

/-- `SPELL_FAILED_TRY_AGAIN` (defines.rs:604-605):
skinning orange-attempt roll. -/
def failedTryAgain : Nat := 122

/-- `SPELL_FAILED_UNIT_NOT_INFRONT` (defines.rs:614):
caster-facing arm. -/
def failedUnitNotInfront : Nat := 124

/-- `SPELL_FAILED_UNKNOWN` (defines.rs:613): known-spell
gate (GAT-10) and the mode-dispatch fallthrough
(cast.rs:981). -/
def failedUnknown : Nat := 145

/-! ## Gate vocabulary

Flag, attribute, effect, and target constants the chain
branches on. Each is pinned to its Rust definition; C++
spellings are noted where the inventory verified them. -/

/-- Bit test (Rust `flags & mask != 0`). -/
def hasBit (flags mask : Nat) : Bool :=
  flags &&& mask != 0

/-- `UNIT_FLAG_SILENCED` (spells.rs UNIT_FIELD_FLAGS bits;
C++ UnitDefines.h:554-564 per JEF-400). -/
def unitFlagSilenced : Nat := 0x0000_2000

/-- `UNIT_FLAG_PACIFIED` (spells.rs). -/
def unitFlagPacified : Nat := 0x0002_0000

/-- `UNIT_FLAG_STUNNED` (spells.rs). -/
def unitFlagStunned : Nat := 0x0004_0000

/-- `UNIT_FLAG_CONFUSED` (spells.rs). -/
def unitFlagConfused : Nat := 0x0040_0000

/-- `UNIT_FLAG_FLEEING` (spells.rs). -/
def unitFlagFleeing : Nat := 0x0080_0000

/-- `UNIT_FLAG_POSSESSED` (spells.rs): behind-gate
incapacitation mask member. -/
def unitFlagPossessed : Nat := 0x0100_0000

/-- `UNIT_FLAG_SKINNABLE` (loot.rs:91-92). -/
def unitFlagSkinnable : Nat := 0x0400_0000

/-- `UNIT_FLAG_DISARMED` (`UnitDefines.h:562`; Rust
`spells.rs` `UNIT_FLAG_DISARMED`, maintained from the
`MOD_DISARM` aura by `refresh_disarm_flag`, aura.rs):
prevents using abilities that require a weapon. The
creature-disarm gate reads this bit on the caster
(`CanUseEquippedWeapon(BASE_ATTACK)`, `Unit.h:976-990`). -/
def unitFlagDisarmed : Nat := 0x0020_0000

/-- `AURA_INTERRUPT_SHAPESHIFTING_CANCELS`
(`SpellDefines.h:554`; Rust defines.rs
`aura_interrupt_flag`). -/
def auraInterruptShapeshiftingCancels : Nat := 0x0000_8000

/-- `AURA_INTERRUPT_MOUNT_CANCELS`
(`SpellDefines.h:556`; Rust defines.rs
`aura_interrupt_flag`). -/
def auraInterruptMountCancels : Nat := 0x0002_0000

/-- Prevention type 1, silence (cast.rs:67; C++
`SPELL_PREVENTION_TYPE_SILENCE`, SpellDefines.h:197). -/
def preventionSilence : Nat := 1

/-- Prevention type 2, pacify (cast.rs:70; C++
SpellDefines.h:198). -/
def preventionPacify : Nat := 2

/-- `SPELL_ATTR_PASSIVE` (cooldown.rs:219; cooldown seam
`attrPassive`). The reagent gate and the rank fast cases test
it; the dead gate and the spell-CD arm bypass on it
(EXC-GAT-9 CLOSED, GAT-13 passive half CLOSED by 406-GAT-9). -/
def attrPassiveBit : Nat := attrPassive

/-- `SPELL_ATTR_ALLOW_CAST_WHILE_DEAD` (cast.rs:30;
C++ `SpellDefines.h:800`): dead-gate bypass
(EXC-GAT-9 CLOSED by 406-GAT-9). -/
def attrAllowCastWhileDead : Nat := 0x0080_0000

/-- `SPELL_ATTR_NOT_SHAPESHIFT`, Attributes bit 16
(spells.rs `ATTR_NOT_SHAPESHIFT`). -/
def attrNotShapeshift : Nat := 0x0001_0000

/-- `SPELL_ATTR_ON_NEXT_SWING` (cast.rs:12-14;
SpellDefines.h:787). -/
def attrOnNextSwing : Nat := 0x0000_0400

/-- `SPELL_ATTR_ON_NEXT_SWING_NO_DAMAGE` (cast.rs:15-17;
SpellDefines.h:779). -/
def attrOnNextSwingNoDamage : Nat := 0x0000_0004

/-- `SPELL_ATTR_SCALES_WITH_CREATURE_LEVEL`
(`SpellDefines.h:796`; Rust entry.rs `power_cost`):
the power-cost creature-scaling gate
(EXC-GAT-14 14c arm CLOSED by 410-GAT-14c). -/
def attrScalesWithCreatureLevel : Nat := 0x0008_0000

/-- `SPELL_ATTR_EX_USE_ALL_MANA` (entry.rs:575). -/
def attrExUseAllMana : Nat := 0x0000_0002

/-- Finishing-move bits for `needs_combo_points`
(entry.rs:891-893): `0x0010_0000 | 0x0040_0000` on
`attributes_ex`. -/
def attrExNeedsComboMask : Nat := 0x0050_0000

/-- From-behind attribute half (entry.rs:904):
`attributes_ex & 0x0000_0200`. -/
def attrExBehindBit : Nat := 0x0000_0200

/-- From-behind `attributes_ex2` exact value
(entry.rs:904): `0x0010_0000`. -/
def attrEx2BehindExact : Nat := 0x0010_0000

/-- `SPELL_ATTR_EX2_ALLOW_LOW_LEVEL_BUFF` (cast.rs:91-92;
entry.rs:1145). -/
def attrEx2AllowLowLevelBuff : Nat := 0x0000_0008

/-- `SPELL_ATTR_EX2_IGNORE_LINE_OF_SIGHT` (entry.rs:913;
SpellDefines.h:855 bit 2). -/
def attrEx2IgnoreLineOfSight : Nat := 0x0000_0004

/-- `SPELL_ATTR_EX2_ALLOW_WHILE_NOT_SHAPESHIFTED`
(spells.rs `ATTR_EX2_ALLOW_WHILE_NOT_SHAPESHIFTED`, bit 19). -/
def attrEx2AllowWhileNotShapeshifted : Nat := 0x0008_0000

/-- `SPELL_ATTR_EX2_ALLOW_DEAD_TARGET` (entry.rs:949;
SpellDefines.h:853 bit 0). -/
def attrEx2AllowDeadTarget : Nat := 0x0000_0001

/-- `SPELL_ATTR_EX3_ONLY_ON_GHOSTS` (entry.rs:932;
SpellDefines.h:905 bit 12). -/
def attrEx3OnlyOnGhosts : Nat := 0x0000_1000

/-- `SPELL_ATTR_HELD_ITEM_ONLY` (SpellDefines.h:786
bit 9). -/
def attrHeldItemOnly : Nat := 0x0000_0200

/-- `SPELL_ATTR_EX3_REQUIRES_MAIN_HAND_WEAPON`
(SpellDefines.h:902 bit 10). -/
def attrEx3RequiresMainHandWeapon : Nat := 0x0000_0400

/-- `SPELL_ATTR_EX3_REQUIRES_OFFHAND_WEAPON` (spells.rs:257;
SpellDefines.h:919 bit 24). -/
def attrEx3RequiresOffhandWeapon : Nat := 0x0100_0000

/-- `SPELL_ATTR_EX2_AUTO_REPEAT` (wands; SpellDefines.h:858
bit 5). -/
def attrEx2AutoRepeat : Nat := 0x0000_0020

/-- `SPELL_ATTR_EX2_ENCHANT_OWN_ITEM_ONLY` (cast.rs;
SpellDefines.h:866 bit 13). -/
def attrEx2EnchantOwnItemOnly : Nat := 0x0000_2000

/-- `SPELL_ATTR_NEED_EXOTIC_AMMO` (cast.rs;
`SpellDefines.h:780` bit 3): the ammo exotic gate. -/
def attrNeedExoticAmmo : Nat := 0x0000_0008

/-- `TARGET_FLAG_ITEM` (SpellDefines.h:101). -/
def tgtFlagItem : Nat := 0x0000_0010

/-- `TARGET_FLAG_TRADE_ITEM` (SpellDefines.h:109). -/
def tgtFlagTradeItem : Nat := 0x0000_1000

/-- `EquipmentSlots` (Player.h:483-503). -/
def slotEquipmentStart : Nat := 0
def slotMainhand : Nat := 15
def slotOffhand : Nat := 16
def slotRanged : Nat := 17
def slotTabard : Nat := 18

/-- Item classes (`ItemPrototype.h:139-141`). -/
def itemClassWeapon : Nat := 2
def itemClassArmor : Nat := 4

/-- `ITEM_CLASS_PROJECTILE` (`ItemPrototype.h:143`): the
ammo arm fails `NO_AMMO` on any other ammo class
(`Spell.cpp:7497-7498`). -/
def itemClassProjectile : Nat := 6

/-- Ranged weapon subclasses (`ItemPrototype.h:194-211`)
read by the ammo arm (`Spell.cpp:7473-7523`). -/
def subclassBow : Nat := 2
def subclassGun : Nat := 3
def subclassThrown : Nat := 16
def subclassCrossbow : Nat := 18

/-- Projectile subclasses (`ItemPrototype.h:260-261`):
bows and crossbows take arrows, guns take bullets
(`Spell.cpp:7501-7514`). -/
def subclassArrow : Nat := 2
def subclassBullet : Nat := 3

/-- `ITEM_FLAG_EXOTIC` (`ItemPrototype.h:67`): the ammo
exotic gate (`Spell.cpp:7494-7495`). -/
def itemFlagExotic : Nat := 0x0000_0008

/-- `INVTYPE_CLOAK` (ItemPrototype.h:118). -/
def invTypeCloak : Nat := 16

/-- `SPELL_DAMAGE_CLASS_RANGED`
(`SpellEntry::GetWeaponAttackType`, SpellEntry.cpp:431). -/
def dmgClassRanged : Nat := 3

/-- Dead-target `Targets` mask arms (entry.rs:933-935;
SpellDefines.h:106-112): corpse-enemy, unit-dead,
corpse-ally. -/
def tgtFlagCorpseEnemy : Nat := 0x0000_0200
def tgtFlagUnitDead : Nat := 0x0000_0400
def tgtFlagCorpseAlly : Nat := 0x0000_8000

/-- `SPELL_CUSTOM_BEHIND_TARGET` (entry.rs:903). -/
def customBehindTarget : Nat := 0x040

/-- `SPELL_CUSTOM_FACE_TARGET` (cast.rs:9-11;
SpellDefines.h:955). -/
def customFaceTarget : Nat := 0x080

/-- `SHAPESHIFT_FLAG_STANCE` (spells.rs; cooldown.rs:917). -/
def shapeshiftFlagStance : Nat := 0x0000_0001

/-- `SPELL_RANGE_IDX_COMBAT` (cast.rs:6-8;
SpellDefines.h:205). -/
def spellRangeIdxCombat : Nat := 2

/-- Faces-caster exact attribute shape `0x0015_0010`
(cast.rs:872-873; C++ Spell.cpp:5780). -/
def facesCasterAttributes : Nat := 0x0015_0010

/-- `effect::NONE` (defines.rs:5). -/
def effectNone : Nat := 0

/-- `effect::APPLY_AURA` (defines.rs:34). -/
def effectApplyAura : Nat := 6

/-- `effect::LEARN_SPELL` (defines.rs:13): talent-learn
shapeshift bypass. -/
def effectLearnSpell : Nat := 36

/-- `effect::APPLY_AREA_AURA_PARTY` (defines.rs:73):
rank-selection shape. -/
def effectApplyAreaAuraParty : Nat := 35

/-- `effect::RESURRECT` (defines.rs:39). -/
def effectResurrect : Nat := 18

/-- `effect::RESURRECT_NEW` (defines.rs:41). -/
def effectResurrectNew : Nat := 113

/-- `effect::SKINNING` (defines.rs:9). -/
def effectSkinning : Nat := 95

/-- `effect::PICKPOCKET` (defines.rs:11). -/
def effectPickpocket : Nat := 71

/-- `effect::SKIN_PLAYER_CORPSE` (defines.rs:46). -/
def effectSkinPlayerCorpse : Nat := 116

/-- `effect::DISPEL` (defines.rs:12): the only victim-dependent
positivity arm (EXC-GAT-19 CLOSED). -/
def effectDispel : Nat := 38

/-- `effect::HEAL` (defines.rs:35): the consumable
full-health scan reads this effect id
(`Spell.cpp:7215-7227`). -/
def effectHeal : Nat := 10

/-- `effect::ENERGIZE` (defines.rs:71): the consumable
full-power scan reads this effect id
(`Spell.cpp:7230-7248`). -/
def effectEnergize : Nat := 30

/-- `effect::CREATE_ITEM` (defines.rs:21): the bag-space
pre-check reads this effect id at slot 0
(`Spell.cpp:7372-7374`). -/
def effectCreateItem : Nat := 24

/-- `effect::ENCHANT_ITEM` (defines.rs; `Spell.cpp:7395`,
`SpellDefines.h:264`): the permanent enchant arm. -/
def effectEnchantItem : Nat := 53

/-- `effect::ENCHANT_ITEM_TEMPORARY` (defines.rs:40): the
temporary enchant arm (`Spell.cpp:7419`), which skips the
level check. -/
def effectEnchantItemTemporary : Nat := 54

/-- `effect::ENCHANT_HELD_ITEM` (defines.rs;
`Spell.cpp:7440`, `SpellDefines.h:303`): explicitly no
gate. -/
def effectEnchantHeldItem : Nat := 92

/-- `effect::DISENCHANT` (defines.rs:49;
`Spell.cpp:7443`, `SpellDefines.h:310`): the disenchant
gate. Default 0: no golden row stages a disenchant
effect (probe-only), so the default is verdict-inert. -/
def effectDisenchant : Nat := 99

/-- `effect::WEAPON_DAMAGE` (defines.rs:83;
`Spell.cpp:7462`, `SpellDefines.h:269`): the ammo gate
reads this effect id. -/
def effectWeaponDamage : Nat := 58

/-- `effect::WEAPON_DAMAGE_NOSCHOOL` (defines.rs:38;
`Spell.cpp:7463`, `SpellDefines.h:228`): the ammo gate
reads this effect id alongside 58. -/
def effectWeaponDamageNoschool : Nat := 17

/-- `ITEM_CLASS_CONSUMABLE` (`ItemPrototype.h:137`): the
consumable full-health/full-power scan runs only for cast
items of this class (`Spell.cpp:7205`). -/
def itemClassConsumable : Nat := 0

/-- `MAX_POWERS` 5 (`SharedDefines.h:160`): an energize
misc outside `0..5` fails full-power without reading a
pool (`Spell.cpp:7232-7236`). -/
def maxPowers : Nat := 5

/-- `power::MANA` (defines.rs:505); health is
`AzerothSpec.Cast.powerHealth` verbatim. -/
def powerMana : Nat := 0

/-- `aura_state::HEALTHLESS_20_PERCENT` (defines.rs:545). -/
def auraStateHealthless20 : Nat := 2

/-- `CLASS_WARRIOR` = 1 (cast.rs:204 warrior arm reads the
class byte; C++ `CLASS_WARRIOR` at CheckPower). -/
def classWarrior : Nat := 1

/-- `SKILL_SKINNING` (loot.rs:95-96). Recorded: the skill
value itself enters as `GateContext.skinningSkill`. -/
def skillSkinning : Nat := 393

/-- `CREATURE_TYPE_UNDEAD` (creature_template.rs:36). -/
def creatureTypeUndead : Nat := 6

/-- `CREATURE_TYPE_HUMANOID` (creature_template.rs:38). -/
def creatureTypeHumanoid : Nat := 7

/-- `CREATURE_TYPE_CRITTER` (creature_template.rs:40;
loot.rs:93-94). -/
def creatureTypeCritter : Nat := 8

/-- `SPELL_SUMMON_SHREDDER_H2` (bg_av.rs:266) → team 1. -/
def spellSummonShredderH2 : Nat := 21544

/-- `SPELL_SUMMON_SHREDDER_A2` (bg_av.rs:267) → team 0. -/
def spellSummonShredderA2 : Nat := 21565

/-- `NPC_SHREDDER_A2` (bg_av.rs:268). -/
def npcShredderA2 : Nat := 13416

/-- `NPC_SHREDDER_H2` (bg_av.rs:269). -/
def npcShredderH2 : Nat := 13378

/-- Enchant Cloak - Minor Agility (the 13419 cloak exception,
`Item.cpp:943-946`). -/
def enchantCloakMinorAgility : Nat := 13419

/-! ## Target vocabulary

`defines::target` ids the discharge branches on
(defines.rs:425-501). The dispatch lists below carry the
numeric values directly, as the Rust match arms do. -/

/-- `target::NONE` (defines.rs:426). -/
def tgtNone : Nat := 0

/-- `target::UNIT_CASTER` (defines.rs:427). -/
def tgtUnitCaster : Nat := 1

/-- `target::UNIT_CASTER_PET` (defines.rs:435). -/
def tgtUnitCasterPet : Nat := 5

/-- `target::UNIT_ENEMY` (defines.rs:436). -/
def tgtUnitEnemy : Nat := 6

/-- `target::UNIT_FRIEND` (defines.rs:446). -/
def tgtUnitFriend : Nat := 21

/-- `target::UNIT` (defines.rs:447). -/
def tgtUnit : Nat := 25

/-- `target::UNIT_PARTY` (defines.rs:448). -/
def tgtUnitPartyId : Nat := 35

/-- `target::UNIT_SCRIPT_NEAR_CASTER` (defines.rs:461). -/
def tgtUnitScriptNearCaster : Nat := 38

/-- `target::GAMEOBJECT_SCRIPT_NEAR_CASTER`
(defines.rs:463). -/
def tgtGameobjectScriptNearCaster : Nat := 40

/-- `target::UNIT_FRIEND_CHAIN_HEAL` (defines.rs:490). -/
def tgtUnitFriendChainHeal : Nat := 45

/-- `target::LOCATION_SCRIPT_NEAR_CASTER`
(defines.rs:465). -/
def tgtLocationScriptNearCaster : Nat := 46

/-- `target::LOCATION_CASTER_TARGET_POSITION`
(defines.rs:491). -/
def tgtLocationCasterTargetPosition : Nat := 53

/-- `target::UNIT_RAID` (defines.rs:492). -/
def tgtUnitRaid : Nat := 57

/-- `target::UNIT_RAID_AND_CLASS` (defines.rs:493). -/
def tgtUnitRaidAndClass : Nat := 61

/-! ## Substrate records -/

/-- One spell effect slot, gate projection (Rust
`SpellEffectData`, entry.rs effect row): effect id, both
implicit targets, and the `is_positive_effect` projection
(entry.rs:826-872; store-dependent arms stay caller-side,
see file header). Rust's fixed three slots are read through
`effectAt` with the zero slot past the end. -/
structure EffectInfo where
  /-- `effect` (`defines::effect`). -/
  effect : Nat
  /-- `implicit_target_a` (`defines::target`). -/
  implicitTargetA : Nat
  /-- `implicit_target_b`. -/
  implicitTargetB : Nat
  /-- `is_positive_effect` for this slot. -/
  positive : Bool
  /-- `EffectMiscValue[]` (fields[110]): the consumable
  energize scan reads the misc-selected power. Default 0:
  no golden row stages a nonzero misc (probe-only). -/
  miscValue : Int := 0
  /-- `EffectItemType[]` (fields[107]): the created item
  entry the create-item arm stores. Default 0: no golden
  row stages a create effect (probe-only, GAT-4b
  precedent), and the JSONL emission prints no item type,
  so the default is verdict- and byte-inert. -/
  itemType : Nat := 0
deriving DecidableEq

/-- The zero effect slot (Rust default row). -/
def zeroEffect : EffectInfo where
  effect := 0
  implicitTargetA := 0
  implicitTargetB := 0
  positive := true

/-- The spell row the gate chain reads (Rust `SpellEntry`,
entry.rs:70-181; field indices in the Rust docs). Only gate
inputs are carried: DBC range values arrive as the
`rangeMinPositive` projection plus per-arm distance
predicates, and `isPositive` projects `is_positive_spell`
(entry.rs:877-879). EXC-GAT-19 CLOSED: the immunity arm reads
`isPositiveSpellFor` (two-argument, dispel-aware) instead of
this projection; the bounce arm and the aura gates keep the
0-argument projection (their C++ two-argument counterparts
are out of scope, named at `checkExplicitUnit`). -/
structure SpellInfo where
  /-- `id`. -/
  id : Nat
  /-- `category`, fields[3]. -/
  category : Nat
  /-- `attributes`, fields[7]. -/
  attributes : Nat
  /-- `attributes_ex`, fields[8]. -/
  attributesEx : Nat
  /-- `attributes_ex2`, fields[9]. -/
  attributesEx2 : Nat
  /-- `attributes_ex3`, fields[10]. -/
  attributesEx3 : Nat
  /-- `custom`, fields[149]. -/
  custom : Nat
  /-- `prevention_type`, fields[141]. -/
  preventionType : Nat
  /-- `stances`, fields[12]. -/
  stances : Nat
  /-- `stances_not`, fields[13]. -/
  stancesNot : Nat
  /-- `targets`, fields[14]. -/
  targets : Nat
  /-- `target_aura_state`, fields[18]. -/
  targetAuraState : Nat
  /-- `power_type`, fields[32]. -/
  powerType : Nat
  /-- `mana_cost`, fields[33]. -/
  manaCost : Nat
  /-- `mana_cost_per_level`, fields[34]. -/
  manaCostPerLevel : Nat
  /-- `base_level`, fields[29]. -/
  baseLevel : Nat
  /-- `max_level`, fields[28]. 0 disables the rank cap
  (oracle `maxLevel > 0` guard, `Unit.cpp:5332`). Default 0:
  unstaged in goldens (probe-only, GAT-4b precedent). -/
  maxSpellLevel : Nat := 0
  /-- `mana_cost_percentage`, fields[132]. -/
  manaCostPercentage : Nat
  /-- `range_index`, fields[37]. -/
  rangeIndex : Nat
  /-- `target_creature_type`, fields[15] (0 = any). -/
  targetCreatureType : Nat
  /-- `recovery_time`, fields[20]. -/
  recoveryTime : Nat
  /-- `category_recovery_time`, fields[21]. -/
  categoryRecoveryTime : Nat
  /-- `start_recovery_category`, fields[133]. -/
  startRecoveryCategory : Nat
  /-- `start_recovery_time`, fields[134]. -/
  startRecoveryTime : Nat
  /-- `spell_level`, fields[30]. -/
  spellLevel : Nat
  /-- `talent_spell_cost` projection (entry.rs:1219-1223):
  rank+1 for talent spells, 0 otherwise. -/
  talentCost : Nat
  /-- `range_min(tables) > 0` projection (entry.rs:558-560). -/
  rangeMinPositive : Bool
  /-- `is_positive_spell` projection (entry.rs:877-879). -/
  isPositive : Bool
  /-- Effect slots in slot order. -/
  effects : List EffectInfo
  /-- `(reagents[i], reagent_counts[i])` pairs,
  fields[43..59]; non-positive items are skipped. -/
  reagents : List (Int × Nat)
  /-- `totems`, fields[41..43]. -/
  totems : List Nat
  /-- `aura_interrupt_flags` (entry.rs:107). Default 0:
  no golden row stages interrupt flags (probe-only;
  golden verdicts never read it). -/
  auraInterruptFlags : Nat := 0
  /-- `equipped_item_class` (`SpellEntry`, `Item.cpp:939`):
  -1 means no item demand. The target-item and equipped
  arms run only for demanding spells, so demand-less golden
  rows keep their pre-existing verdicts
  (notably `itemcast:5` id264). -/
  equippedItemClass : Int := -1
  /-- `equipped_item_subclass_mask` (`Item.cpp:953-958`). -/
  equippedItemSubClassMask : Nat := 0
  /-- `equipped_item_inventory_mask` (`Item.cpp:961-966`). -/
  equippedItemInventoryMask : Nat := 0
  /-- `dmg_class` (drives `GetWeaponAttackType`,
  `SpellEntry.cpp:431`). Default 0: no golden row reads the
  attack type (probe-only), so the default is verdict-inert. -/
  dmgClass : Nat := 0
  /-- `RequiresSpellFocus`, fields[16] (0 = no focus: the
  focus arm is skipped silently). Default 0: no golden row
  stages a focus spell (probe-only, GAT-4b precedent), so
  the default is verdict-inert. -/
  requiresSpellFocus : Nat := 0
deriving DecidableEq

/-- Cooldown-seam projection of the spell row (P-GAT-7
composition): the fields `Cooldown.SpellCooldownInfo`
carries, taken from the same row. Nothing is recomputed. -/
def cooldownInfo (s : SpellInfo) : SpellCooldownInfo where
  id := s.id
  category := s.category
  attributes := s.attributes
  attributesEx2 := s.attributesEx2
  attributesEx3 := s.attributesEx3
  recoveryTime := s.recoveryTime
  categoryRecoveryTime := s.categoryRecoveryTime
  startRecoveryCategory := s.startRecoveryCategory
  startRecoveryTime := s.startRecoveryTime
  dmgClass := s.dmgClass

/-- Cast request target (Rust `CastTarget`, spells.rs:260-278).
Destination coordinates are exact `Rat`; only the variant
and the per-arm predicates drive verdicts here. -/
inductive CastTarget where
  | selfCast
  | unit (guid : Nat)
  | dest (x y z : Rat)
  | corpse (guid : Nat)
  | item (guid : Nat)
deriving DecidableEq

/-- Unit target guid of a cast request (Rust matches on
`CastTarget` at cast.rs:190-196, :517-519). -/
def unitTargetOf : CastTarget → Option Nat
  | .unit g => some g
  | _ => none

/-- Resolved item-target row: the instance the item target
guid points at, with its template class facts. Staged only
by theorem fixtures (goldens never carry it, so the default
`none` keeps every golden verdict). -/
structure ItemTargetRow where
  /-- Template class (`ItemPrototype.Class`). -/
  itemClass : Nat := 0
  /-- Template subclass (`ItemPrototype.SubClass`). -/
  itemSubClass : Nat := 0
  /-- Template inventory type (`ItemPrototype.InventoryType`). -/
  invType : Nat := 0
  /-- Template item level (`ItemPrototype.ItemLevel`): the
  permanent-enchant arm fails `LOWLEVEL` below the spell
  `baseLevel` (`Spell.cpp:7401-7402`). Default 0: no golden
  row stages an enchant effect (probe-only), so the default
  is verdict-inert. -/
  itemLevel : Nat := 0
  /-- Worn slot (`Item.GetSlot`); mainhand is 15. -/
  slot : Nat := 0
  /-- Broken (`Item.IsBroken`: max durability with a zero
  reading). -/
  broken : Bool := false
  /-- Template disenchant id (`ItemPrototype.DisenchantID`):
  the disenchant arm fails `CANT_BE_DISENCHANTED` on zero
  (`Spell.cpp:7457`; null prototype reads as zero here —
  same fail code, probe-only). Default 0: no golden row
  stages a disenchant effect, so the default is
  verdict-inert. -/
  disenchantId : Nat := 0
  /-- Template `NO_DISENCHANT` flag
  (`ItemPrototype.Flags & 0x8000`, `ItemPrototype.h:79`):
  a flagged template fails `CANT_BE_DISENCHANTED` even
  with a nonzero id (`Spell.cpp:7457`). Default false:
  probe-only, golden verdict-inert. -/
  noDisenchant : Bool := false
  /-- Loot-disabled instance (`Item.HasGeneratedLoot`,
  `Spell.cpp:7445`): fails `CANT_BE_DISENCHANTED`.
  Default false: goldens never carry it (probe-only). -/
  hasGeneratedLoot : Bool := false
deriving Repr, DecidableEq

/-- Staged ammo-template facts (Rust `ItemPrototype`
read at the ammo id, gate projection): the null-prototype
arm reads `none` here. Default `none` (via the field):
goldens stage no ammo rows, so golden inputs never read
it. -/
structure AmmoProto where
  /-- Template class (`ItemPrototype.Class`). -/
  protoClass : Nat := 0
  /-- Template subclass (`ItemPrototype.SubClass`). -/
  protoSubClass : Nat := 0
  /-- Template `ITEM_FLAG_EXOTIC`
  (`ItemPrototype.Flags & 0x8`, `ItemPrototype.h:67`). -/
  exotic : Bool := false
deriving Repr, DecidableEq

/-- One equipped inventory row, gate projection (Rust
`InventoryRow` + `ItemPrototype` class facts). -/
structure EquippedRow where
  /-- Worn slot (`Item.GetSlot`). -/
  slot : Nat := 0
  /-- Instance guid (ignore-weapon compare). -/
  guid : Nat := 0
  /-- Template entry (`ItemPrototype` id): the thrown arm
  counts this entry (`HasItemCount`, `Spell.cpp:7478`).
  Default 0: goldens stage no worn rows, so golden inputs
  never read it. -/
  itemId : Nat := 0
  /-- Template class (`ItemPrototype.Class`). -/
  itemClass : Nat := 0
  /-- Template subclass (`ItemPrototype.SubClass`). -/
  itemSubClass : Nat := 0
  /-- Template inventory type
  (`ItemPrototype.InventoryType`). -/
  invType : Nat := 0
  /-- `Item.IsBroken` projection (max durability with a
  zero reading). -/
  broken : Bool := false
deriving Repr, DecidableEq

/-- One staged spell-focus gameobject fact (Rust
`GameObject` + `GameObjectInfo`, data0 = focus id, data1 =
range). `maxDist` is the GO's own `dist` (data1);
`dist` is the staged 3D caster→GO center distance; all
exact `Rat` (the `f32`-as-`Rat` convention; binary rounding
is not modeled). `casterRadius` is the staged caster
`GetObjectBoundingRadius`; `goRadius` is the staged GO
bounding radius (`DEFAULT_WORLD_OBJECT_SIZE`,
`ObjectDefines.h:42` — `GameObject` does not override it,
`GameObject.cpp:2201`). The oracle adds both to the
threshold (`IsWithinDistInMap` defaults, `Object.h:600`,
via `GetSizeFactorForDistance`, `Object.cpp:1494-1496`).
No golden stages the arm, so golden inputs never read
these fields. -/
structure FocusGo where
  /-- `spellFocus.focusId` (data0). -/
  focusId : Nat := 0
  /-- `spellFocus.dist` (data1). -/
  maxDist : Rat := 0
  /-- Staged 3D caster→GO center distance. -/
  dist : Rat := 0
  /-- Staged caster `GetObjectBoundingRadius`. -/
  casterRadius : Rat := 0
  /-- Staged GO `GetObjectBoundingRadius`
  (`DEFAULT_WORLD_OBJECT_SIZE`). -/
  goRadius : Rat := 0
  /-- `isSpawned`. -/
  spawned : Bool := false
  /-- GO type is `GAMEOBJECT_TYPE_SPELL_FOCUS` (8). -/
  isFocusType : Bool := false
deriving Repr, DecidableEq

/-- Caller-side cast overrides (Rust `CastOptions`,
spells.rs:293-314, minus `custom_base_points`, OUT per the
file header). `castItemRows` are the cast item prototype's
rows for the CD-3 pick; the item-instance guid plays no
part in gate verdicts. `castItemInTrade`, `castItemProto`
(slot-aligned prototype charges, `none` = missing
prototype), and `castItemCharges` (slot-aligned instance
charges) carry the GAT-16a cast-item head; `castItemClass`
carries the GAT-16b consumable scan (`none` = class
unknown); `itemTargetInTrade` and `itemTargetRow` carry the
GAT-16b target-item arm (`false`/`none` = non-trade /
unresolvable). All keep golden defaults, so golden inputs
are unchanged. `triggeredByAuraSpell` is stored on
the cast but no gate branches on it. -/
structure CastOptions where
  /-- `triggered`. -/
  triggered : Bool
  /-- `triggered_by_aura`. -/
  triggeredByAura : Bool
  /-- `skip_known`. -/
  skipKnown : Bool
  /-- Cast-item template entry (`cast_item.item_entry`). -/
  castItemEntry : Option Nat
  /-- Cast-item prototype rows (CD-3 pick input). -/
  castItemRows : List ItemSpellRow
  /-- Cast-item in-trade mark (`Item::IsInTrade`). -/
  castItemInTrade : Bool := false
  /-- Cast-item prototype charges, slot-aligned
  (`ItemPrototype.spells[].charges`; `none` = missing
  prototype). -/
  castItemProto : Option (List Int) := none
  /-- Cast-item instance charges, slot-aligned
  (`Item::GetSpellCharges`). -/
  castItemCharges : List Int := []
  /-- Cast-item prototype class (`ItemPrototype.Class`):
  the consumable scan fires only on `some 0`. Default
  none: the golden schema carries no item-class field, so
  golden inputs never fire the arm. -/
  castItemClass : Option Nat := none
  /-- Item-target trade mark: the `TARGET_FLAG_TRADE_ITEM`
  half of the `triggered && !(mask&TRADE)` ternary on all
  four target-item returns. Default false: the golden schema
  carries no trade bit, and trade plumbing is unmodeled, so
  golden inputs never take the trade half. -/
  itemTargetInTrade : Bool := false
  /-- Resolved item-target row (`getItemTarget` hit facts):
  `none` = unresolvable guid (fires `ITEM_GONE` on demanding
  spells). Default none. -/
  itemTargetRow : Option ItemTargetRow := none
  /-- Misc-selected enchant id resolves in the DBC
  `SpellItemEnchantment` table (`Spell.cpp:7411-7413`):
  `false` fires `ERROR` on trade-marked enchants past the
  own-item-only bit. Default true: no golden row stages an
  enchant effect (probe-only), so the default is
  verdict-inert. -/
  enchantKnown : Bool := true
  /-- Misc-selected enchant slot carries
  `ENCHANTMENT_CAN_SOULBOUND` (`Spell.cpp:7414-7415`,
  `ItemDefines.h:173`): fires `NOT_TRADEABLE` on
  trade-marked enchants. Default false: probe-only, golden
  verdict-inert (the Rust store carries no `slot` — named
  residual, Rust passes known ids). -/
  enchantSoulbound : Bool := false
  /-- `triggered_by_aura_spell` (0 = none; unread here). -/
  triggeredByAuraSpell : Nat
  /-- `triggered_by_spell` (0 = none). -/
  triggeredBySpell : Nat
deriving DecidableEq

/-- Caster facts the chain reads (Rust `unit_base` /
`players` / `casts` reads at the cited gates). GUIDs are
`Nat` with 0 as `ObjectGuid::EMPTY`. -/
structure CasterInfo where
  /-- Caster guid. -/
  guid : Nat
  /-- `caster.is_player()` (guid kind). -/
  isPlayerGuid : Bool
  /-- `self.player(caster)` resolves (reagent gate). -/
  hasPlayerRecord : Bool
  /-- `self.is_pet(caster)` (pet registry; pets are
  UNIT-high, `HighGuid::PET` never minted). Default
  false: no golden row stages a pet caster
  (probe-only, GAT-4b precedent). -/
  isPet : Bool := false
  /-- `unit_base(caster)` resolves. -/
  unitPresent : Bool
  /-- `is_alive()` where a unit record exists. -/
  unitAlive : Bool
  /-- `UNIT_FIELD_FLAGS` (0 where no record). -/
  unitFlags : Nat
  /-- `player_knows_spell` for the requested id
  (cooldown.rs:842-871; true for non-players). -/
  knowsRequested : Bool
  /-- `casts.contains_key(&caster)`. -/
  slotOccupied : Bool
  /-- Held cast's `channeled` flag (false where the
  slot is free). -/
  slotHolderChanneled : Bool
  /-- `original_caster.is_some_and(
  ObjectGuid::is_game_object)` (`None` reads false). -/
  originalCasterIsGO : Bool
  /-- `gcd_until_ms` (0 = never armed). -/
  gcdUntil : Nat
  /-- Shapeshift form byte (cooldown.rs:893-895). -/
  form : Nat
  /-- Form-row `flags1`; `none` = unknown form. -/
  formFlags1 : Option Nat
  /-- `unit_power(caster, spell.power_type)`. -/
  powerForSpell : Nat
  /-- `unit_max_power(caster, spell.power_type)`. -/
  maxPowerForSpell : Nat
  /-- `UNIT_FIELD_HEALTH`. -/
  health : Nat
  /-- `create_mana` (0 where no unit record). -/
  createMana : Nat
  /-- `create_health` (0 where no unit record). -/
  createHealth : Nat
  /-- `unit_level(caster)` (0 where no unit record; GO
  levels never read — Rust gates the rank read on
  creature-or-pet). Default 0: no golden stages a leveled
  creature caster (probe-only, GAT-4b precedent); the
  staged creature rows all carry per-level-0 spells, so the
  default is verdict-inert. -/
  casterLevel : Nat := 0
  /-- `GetInt32Value(UNIT_FIELD_POWER_COST_MODIFIER +
  school)` at the spell's school (`power_cost_flat_mod`,
  cast.rs; `Spell.cpp:7080`; EXC-GAT-14 14b arm CLOSED by
  410-GAT-14b). Signed: auras may discount as well as
  surcharge. Default 0: no golden stages a nonzero field
  (probe-only, GAT-4b precedent), so the default is
  verdict-inert. -/
  powerCostFlatMod : Int := 0
  /-- `GetFloatValue(UNIT_FIELD_POWER_COST_MULTIPLIER +
  school)` at the spell's school (`power_cost_pct_mult`,
  cast.rs; `Spell.cpp:7093`; EXC-GAT-14 14d arm CLOSED by
  410-GAT-14d). Exact `Rat` (the `f32`-as-`Rat`
  convention; binary rounding is not modeled). Default
  0: no golden stages a nonzero field (probe-only,
  GAT-4b precedent), so the default is verdict-inert. -/
  powerCostPctMult : Rat := 0
  /-- Collected COST-mod sums (op 14), no charge drops at
  the check (`drop_charge = false`). -/
  costMods : SpellModSums
  /-- Class byte (`UNIT_FIELD_BYTES_0 >> 8 & 0xFF`). -/
  classId : Nat
  /-- `combo_target(caster)` (combo.rs:40-44). -/
  comboTarget : Nat
  /-- `reactive_overpower` victim, if any. -/
  reactiveVictim : Option Nat
  /-- `reactive_overpower` deadline on the map clock. -/
  reactiveDeadline : Nat
  /-- Item counts by template entry
  (`quest_item_count`, first match). -/
  itemCounts : List (Nat × Nat)
  /-- Equipped rows by worn slot (the equipped-item scan
  input; Rust reads `deferred.inventory` + `ItemPrototype`
  class facts). Default `[]`: goldens stage no worn rows,
  so golden inputs never fire the scan arms. -/
  equippedRows : List EquippedRow := []
  /-- Staged spell-focus gameobject facts (the focus-arm
  input; Rust scans `self.gameobjects`,
  `GameObjectFocusCheck`, `GridNotifiers.h:675-700`).
  Default `[]`: goldens stage no focus rows, so golden
  inputs never fire the arm. -/
  focusGos : List FocusGo := []
  /-- Staged create-item bag verdict (the `CanStoreNewItem`
  gate input; Rust runs `can_store_auto` over the resolved
  target's bags, `Player.cpp` via `inventory.rs`). `true` =
  the staged bags fit the created count. Default `true`:
  no golden row stages a create effect (probe-only, GAT-4b
  precedent), so golden inputs never read it. -/
  bagFitsCreate : Bool := true
  /-- `PLAYER_AMMO_ID` value (Rust
  `unit_value_u32(caster, PLAYER_AMMO_ID)`): 0 = no ammo
  selected, fails `NO_AMMO` on firing weapons
  (`Spell.cpp:7486-7488`). Default 0: goldens stage no
  weapon-damage rows, so golden inputs never read it. -/
  ammoId : Nat := 0
  /-- Staged ammo-template facts at `ammoId` (`none` = null
  prototype, fails `NO_AMMO`, `Spell.cpp:7490-7492`).
  Default `none`: goldens stage no weapon-damage rows, so
  golden inputs never read it. -/
  ammoProto : Option AmmoProto := none
  /-- BASE virtual-item weapon flag (`Creature::HasWeapon`,
  `Creature.cpp:4081`: BASE `UNIT_VIRTUAL_ITEM_INFO` class
  byte is `ITEM_CLASS_WEAPON`). Default `false`: goldens
  stage no weapon-damage rows and no disarmed caster flags,
  so golden inputs never fire the arm. -/
  creatureHasWeapon : Bool := false
deriving DecidableEq

/-- Caster liveness as Rust reads it
(`unit_base_mut(caster).is_some_and(is_alive)`,
cast.rs:47): a missing record is dead. -/
def casterAlive (c : CasterInfo) : Bool :=
  c.unitPresent && c.unitAlive

/-- Unit-target facts the chain reads for a
`CastTarget.unit` victim (Rust reads at cast.rs:90-98,
:230-272, :810-978). Geometry votes are predicates only:
`inArcCaster` is `has_in_arc(victim, caster, PI)`,
`casterFacingVictim` is `is_facing_target(caster, victim)`,
`rangeExceeded` is `dist > moddedMax + bonus + leeway`,
`distBelowMin` is `dist < rawMin`. The distance
measurement behind them is the exact-`Rat` model below
(EXC-GAT-22/23 CLOSED); the pipeline keeps the votes as
inputs (facing/LOS precedent). -/
structure UnitTargetInfo where
  /-- `unit_position(victim)` resolves. -/
  positioned : Bool
  /-- Victim alive (creature or player record). -/
  alive : Bool
  /-- `victim.is_player()`. -/
  isPlayer : Bool
  /-- `creatures.contains_key(&victim)`. -/
  isCreatureRecord : Bool
  /-- `unit_level(victim)`. -/
  level : Nat
  /-- `UNIT_FIELD_HEALTH`. -/
  health : Nat
  /-- `UNIT_FIELD_MAXHEALTH`. -/
  maxHealth : Nat
  /-- Victim power in the misc-selected pool
  (`GetPower`, read only by the consumable energize
  scan). Default 0: no golden row stages a victim pool
  (probe-only). -/
  victimPower : Nat := 0
  /-- Victim max power in the misc-selected pool
  (`GetMaxPower`, same scope as `victimPower`). -/
  victimMaxPower : Nat := 0
  /-- `UNIT_FIELD_FLAGS`. -/
  flags : Nat
  /-- `CAN_NOT_REACT_OR_LOST_CONTROL` unit state. -/
  cannotReact : Bool
  /-- Victim melee victim (`melee_victim`). -/
  meleeVictim : Option Nat
  /-- `casts.contains_key(&victim)`. -/
  casting : Bool
  /-- `has_in_arc(victim, caster, PI)` predicate input
  (procs.rs:2087-2101; C++ Object.cpp:1803-1828). -/
  inArcCaster : Bool
  /-- `unit_los_clear(caster, victim)` predicate input
  (cast.rs:1728-1743). -/
  losClear : Bool
  /-- Victim holds aura 8179 (creature-type exemption). -/
  hasAura8179 : Bool
  /-- Target is a player or player-owned (spell 603 arm:
  summoned/charmed-by a player). -/
  playerOwned : Bool
  /-- Raw creature type (7 for players by race default;
  0 = NONE). -/
  creatureType : Nat
  /-- `is_immune_to_spell(victim, spell, false)` vote
  (immunity.rs:136-197). -/
  spellImmune : Bool
  /-- `is_immune_to_damage(victim, 1 << school, spell)`
  vote (immunity.rs:100-132). -/
  damageImmune : Bool
  /-- `chain_rank_compare(victim, spell).0` vote
  (aura.rs:4598-4634). -/
  chainHigherHeld : Bool
  /-- `has_more_powerful_spell_active(victim, spell.id)`
  vote (aura.rs:4643-4651): a held aura ranked above the
  spell in its `POWERFULL_CHAIN` groups. Default false:
  no golden row stages a group-list-higher hold (the gate
  fixture carries no spell groups; probe-only). -/
  groupHigherHeld : Bool := false
  /-- `is_facing_target(caster, victim)` predicate input
  (spell_scripts.rs:48-58). -/
  casterFacingVictim : Bool
  /-- `dist > max` on the generic unit arm predicate
  input (cast.rs:994-1010; EXC-GAT-22 CLOSED). -/
  rangeExceeded : Bool
  /-- `dist < rawMin` predicate input
  (cast.rs:1012-1015; EXC-GAT-22 CLOSED). -/
  distBelowMin : Bool
  /-- `is_shape_shifted(victim)` vote (aura.rs:4660-4673):
  nonzero form byte with no `STANCE` flag. Default
  false: no golden row stages a shifted victim
  (probe-only). -/
  shapeshifted : Bool := false
  /-- Victim `UNIT_FIELD_MOUNTDISPLAYID != 0`
  (`IsMounted`). Default false: no golden row stages a
  mounted victim (probe-only). -/
  mounted : Bool := false
deriving DecidableEq

/-- Rank-chain node (Rust `SpellChainNode`,
entry.rs:961-966). -/
structure ChainNode where
  /-- Previous (lower) rank spell id, 0 = first. -/
  prev : Nat
  /-- Chain first spell id. -/
  first : Nat
  /-- Rank within the chain. -/
  rank : Nat
  /-- Required spell id. -/
  req : Nat
deriving DecidableEq

/-- Map-read facts outside caster and victim: spell/chain
stores for downranking, and the per-arm predicate inputs
for pet, corpse, destination, loot, script, and AV arms.
Each field is read only on its arm (see file header). -/
structure GateContext where
  /-- Spell store rows (`stores.spells`), first match. -/
  spellTable : List SpellInfo
  /-- Chain nodes by spell id (`spell_chains`). -/
  chainTable : List (Nat × ChainNode)
  /-- `pet_of(caster)` (pets.rs:173-178). -/
  pet : Option Nat
  /-- `unit_is_alive(pet)`. -/
  petAlive : Bool
  /-- `unit_los_clear(pet, caster)` predicate input in
  Rust argument order (cast.rs:574). -/
  petLosClear : Bool
  /-- Corpse record exists (`corpses.get`). -/
  corpseExists : Bool
  /-- `corpse_los_clear(corpse, caster)` input. -/
  corpseLosClear : Bool
  /-- Resurrect range positive (deleted arm,
  EXC-GAT-25 CLOSED; golden-echo vote only). -/
  corpseRangePositive : Bool
  /-- `dist > range` to the corpse (deleted arm,
  EXC-GAT-25 CLOSED; golden-echo vote only). -/
  corpseDistExceeds : Bool
  /-- `dist > range` to the destination predicate input
  (cast.rs dest arm; EXC-GAT-24 CLOSED). -/
  destDistExceeds : Bool
  /-- `point_los_clear(caster, dest + 2)` input. -/
  destLosClear : Bool
  /-- Dest coords all nonzero (`Spell.cpp:7017`); unset
  dests skip the arm. -/
  destCoordsSet : Bool
  /-- `IsWithinDist3d(dest, min)` verdict input
  (`Spell.cpp:7021`). -/
  destDistBelowMin : Bool
  /-- `spell_script_targets.get(spell.id).is_empty()`. -/
  scriptRowsEmpty : Bool
  /-- Victim is a creature guid with a creature record
  (skinning head, loot.rs:1179-1184). -/
  skinVictimIsCreature : Bool
  /-- `is_skinnable_by(caster, victim)` vote (loot seam
  P-LOT-24; loot.rs `IsSkinnableBy`). -/
  skinIsSkinnableBy : Bool
  /-- Caster skinning skill value. -/
  skinningSkill : Nat
  /-- `max_skill_value()` ceiling. -/
  maxSkill : Nat
  /-- Body already skinned (`loot_for_skin`). -/
  skinSkinned : Bool
  /-- Body fully looted (`is_looted`). -/
  skinLooted : Bool
  /-- Orange-attempt `irand(skill-25, skill+37)` draw as an
  explicit input (live RNG OUT). -/
  skinTryAgainRoll : Int
  /-- `dist > max` to the skinning victim predicate
  input (cast.rs:479-491; EXC-GAT-25 CLOSED). -/
  skinDistExceeds : Bool
  /-- Pickpocket victim is a creature record. -/
  pickCreatureExists : Bool
  /-- Pickpocket victim owner is a player
  (`pet_owner` is a player). -/
  pickVictimPlayerOwnedPet : Bool
  /-- Pickpocket loot template id (0 = none). -/
  pickLootId : Nat
  /-- Pickpocket victim creature type. -/
  pickCreatureType : Nat
  /-- Script `OnCheckCast` verdict input (P-GAT-20;
  `none` = pass / no script). -/
  scriptVerdict : Option Nat
  /-- AV battleground active (`bg_type_id == 1`). -/
  inAlteracBG : Bool
  /-- Shredder owners by team index (`shredder_owners`;
  0 = `EMPTY`). -/
  avOwners : List Nat
  /-- `object_entry(pet_of(owner))` per team index. -/
  avOwnerPetEntries : List (Option Nat)
deriving DecidableEq

/-- Pipeline verdict (Rust `CastOutcome`,
spells.rs:409-413). -/
inductive CheckVerdict where
  | started
  | failed (code : Nat)
  | unknownSpell
deriving DecidableEq

/-- Spell-loot arm result (Rust `Option<CastOutcome>` at
cast.rs:529-544): fall through to the generic arms, pass
the whole target check, or fail it. -/
inductive LootArm where
  | fallthrough
  | started
  | failed (code : Nat)
deriving DecidableEq

/-! ## Lookups and spell-shape helpers -/

/-- Effect slot by index, zero-filled past the end (Rust
`spell.effects[i]` on the fixed three-slot row). -/
def effectAt (s : SpellInfo) (i : Nat) : EffectInfo :=
  s.effects.getD i zeroEffect

/-- Any effect with this effect id (Rust
`effects.iter().any(...)` at the loot/pet/resurrect heads). -/
def hasEffect (s : SpellInfo) (eff : Nat) : Bool :=
  s.effects.any fun e => e.effect == eff

/-- Any effect with this `implicit_target_a` (pet head,
cast.rs:639-642). -/
def hasTargetA (s : SpellInfo) (t : Nat) : Bool :=
  s.effects.any fun e => e.implicitTargetA == t

/-- Spell-store lookup, first match by id (Rust
`stores.spells.get`). -/
def lookupSpell (table : List SpellInfo) (id : Nat) :
    Option SpellInfo :=
  table.find? fun s => s.id == id

/-- Chain-node lookup (Rust `chain_node`,
entry.rs:1127-1129). -/
def chainNodeOf (table : List (Nat × ChainNode)) (id : Nat) :
    Option ChainNode :=
  (table.find? fun p => p.1 == id).map fun p => p.2

/-- Chain rank, 0 for unranked (Rust `spell_rank`,
entry.rs:1133-1135). -/
def spellRankOf (table : List (Nat × ChainNode)) (id : Nat) :
    Nat :=
  (chainNodeOf table id).map (fun n => n.rank) |>.getD 0

/-- Inventory count by template entry (Rust
`quest_item_count`, first match; 0 where absent). -/
def itemCount (counts : List (Nat × Nat)) (item : Nat) : Nat :=
  (counts.find? fun p => p.1 == item).map (fun p => p.2)
    |>.getD 0

/-- List read with default (AV owner arrays). -/
def listGetD {α : Type} (l : List α) (i : Nat) (d : α) : α :=
  l.getD i d

/-- `needs_combo_points` (entry.rs:891-893): either
finishing-move bit on `attributes_ex`. C++ `NeedsComboPoints`
reads the same bits at CheckPower. -/
def needsComboPoints (s : SpellInfo) : Bool :=
  hasBit s.attributesEx attrExNeedsComboMask

/-- `is_from_behind_only` (entry.rs:902-906;
SpellEntry.h:867): exact ex2 value with the ex bit, or the
custom flag. -/
def isFromBehindOnly (s : SpellInfo) : Bool :=
  (s.attributesEx2 == attrEx2BehindExact
    && hasBit s.attributesEx attrExBehindBit)
  || hasBit s.custom customBehindTarget

/-- `ignore_line_of_sight` (entry.rs:912-915). -/
def ignoreLineOfSight (s : SpellInfo) : Bool :=
  hasBit s.attributesEx2 attrEx2IgnoreLineOfSight

/-- `is_death_only_spell` (entry.rs:931-942;
SpellEntry.h:879): the EX3 ghost bit, a dead-target
cast mask arm, or spell 2584. -/
def isDeathOnlySpell (s : SpellInfo) : Bool :=
  hasBit s.attributesEx3 attrEx3OnlyOnGhosts
    || hasBit s.targets tgtFlagCorpseEnemy
    || hasBit s.targets tgtFlagUnitDead
    || hasBit s.targets tgtFlagCorpseAlly
    || s.id == 2584

/-- `can_target_alive_state` (entry.rs:958-966;
SpellEntry.h:883-889): death-only spells invert; other
spells take living victims, or dead ones with the EX2
dead-target bit. -/
def canTargetAliveState (s : SpellInfo) (alive : Bool) : Bool :=
  if isDeathOnlySpell s then !alive
  else alive || hasBit s.attributesEx2 attrEx2AllowDeadTarget

/-- `is_area_effect_target` (entry.rs:357-362; C++
SpellEntry.h:374-398): the 15 area target ids. -/
def isAreaEffectTarget (t : Nat) : Bool :=
  [7, 8, 15, 16, 20, 24, 28, 30, 31, 33, 34, 37, 52, 56, 61]
    |>.any (fun x => x == t)

/-- `is_explicit_positive_target` (entry.rs:750-760; C++
SpellEntry.h:233). -/
def isExplicitPositiveTarget (t : Nat) : Bool :=
  [tgtUnitFriend, tgtUnitPartyId, tgtUnitFriendChainHeal,
    tgtUnitRaid, tgtUnitRaidAndClass]
    |>.any (fun x => x == t)

/-- `is_area_positive_target` (entry.rs:764-777). -/
def isAreaPositiveTarget (t : Nat) : Bool :=
  [20, 30, 31, 33, 34, 37, 56, 61]
    |>.any (fun x => x == t)

/-- Explicit combo target ids (cast.rs:178-188): effect 0
only. P-GAT-11: the list equals C++
`IsExplicitlySelectedUnitTarget` (SpellEntry.h:265-280):
6/21/25/35/45/53/57/61. -/
def isExplicitComboTarget (t : Nat) : Bool :=
  [tgtUnitEnemy, tgtUnitFriend, tgtUnit, tgtUnitPartyId,
    tgtUnitFriendChainHeal, tgtLocationCasterTargetPosition,
    tgtUnitRaid, tgtUnitRaidAndClass]
    |>.any (fun x => x == t)

/-- `is_hostile_pair` (cooldown.rs:103-105): player-versus-
creature xor, the gate's reaction proxy (no faction data;
EXC-GAT-20 CLOSED, U-GAT-3 bodies now read). C++ consults
`IsValidAttackTarget`/`IsValidHelpfulTarget`
(`Object.cpp:3570-3674`) plus the charmed-pet rule
(`Spell.cpp:5752-5766`); duel, PvP/FFA, neutral at-war,
reputation, and targetable refinements are named residuals
(no such state), and the port is pinned at
`checkExplicitUnit`. -/
def isHostilePair (aPlayer bPlayer : Bool) : Bool :=
  aPlayer != bPlayer

/-- Two-argument effect positivity (EXC-GAT-19 CLOSED;
`is_positive_effect_for`, entry.rs; C++
`IsPositiveEffect`, SpellEntry.cpp:795-1008): dispel reads
the pair's friendliness (`IsFriendlyTo`, :834-846, via the
`isHostilePair` xor); every other effect keeps its
`is_positive_effect` projection. -/
def isPositiveEffectFor (friendly : Bool) (e : EffectInfo) : Bool :=
  if e.effect == effectDispel then friendly else e.positive

/-- Two-argument spell positivity (EXC-GAT-19 CLOSED;
`is_positive_spell_for`, entry.rs; C++ `IsPositiveSpell`,
SpellEntry.cpp:783-793): spells without a dispel effect keep
the `isPositive` projection verbatim; spells with one
conjoin the pair-aware effect votes. Self pairs are friendly
(`isHostilePair` is false on equal kinds), matching C++
`IsFriendlyTo` on self. -/
def isPositiveSpellFor (caster : CasterInfo)
    (victim : UnitTargetInfo) (s : SpellInfo) : Bool :=
  if s.effects.any fun e => e.effect == effectDispel then
    let friendly := !isHostilePair caster.isPlayerGuid
      victim.isPlayer
    s.effects.all fun e => isPositiveEffectFor friendly e
  else s.isPositive

/-- Creature-type mask (damage.rs:11-26): players read as
humanoid type 7; type 0 reads mask 0. Carried as `Nat`;
the Rust `i32` values are small positive masks. -/
def creatureTypeMask (isPlayer : Bool) (creatureType : Nat) :
    Nat :=
  let t := if isPlayer then 7 else creatureType
  if t = 0 then 0 else 2 ^ (t - 1)

/-- `check_target_creature_type` (cast.rs:1788-1820; C++
Spell.cpp:5710-5720 + :7646-7674, per JEF-400 EXACT):
aura 8179 exempts; Curse of Doom (603) refuses player-owned
targets and widens to `0x7FF`; Dismiss Pet (2641) and
Taming Lesson (23356) clear the mask; a zero spell mask or
zero target mask passes. -/
def checkTargetCreatureType (s : SpellInfo)
    (victim : UnitTargetInfo) : Bool :=
  if victim.hasAura8179 then true
  else if s.id = 603 && victim.playerOwned then false
  else
    let mask : Nat :=
      if s.id = 603 then 0x7FF
      else if s.id = 2641 || s.id = 23356 then 0
      else s.targetCreatureType
    if mask = 0 then true
    else
      let tm := creatureTypeMask victim.isPlayer
        victim.creatureType
      tm = 0 || (mask &&& tm) ≠ 0

/-! ## Power cost and shapeshift bodies (P-GAT-8, P-GAT-9) -/

/-- `GetSpellRank` for the power-cost rank arm
(`power_cost_rank`, cast.rs; `Unit::GetSpellRank`,
`Unit.cpp:5332`; EXC-GAT-14 rank arm CLOSED by 410-GAT-14a):
creatures read the caster level capped at
`maxLevel * 5`; players read 0 (the C++ skill value,
`Player.cpp:20270`, is unmodeled — Rust carries no skill
values). GO casters are unstaged in the rank arm (Rust
reads 0 there; the oracle takes a `Unit*`). -/
def spellRank (s : SpellInfo) (caster : CasterInfo) : Nat :=
  if caster.isPlayerGuid then 0
  else if s.maxSpellLevel > 0
    ∧ caster.casterLevel ≥ s.maxSpellLevel * 5 then
    s.maxSpellLevel * 5
  else caster.casterLevel

/-- Truncation toward zero: the Rust `as i32` / C++
`int32(...)` float cast, over the cooldown seam's
`ratFloor` (already imported and opened; no new floor
def — a seam-local `ratFloor` would shadow it). On
non-negative values this is the floor. -/
def ratTrunc (q : Rat) : Int :=
  if q ≥ 0 then ratFloor q else -ratFloor (-q)

/-- `power_cost` (entry.rs:580-614; C++
`CalculatePowerCost`, Spell.cpp:7028-7100). Use-all-mana
drains the whole pool (health reads the full health value);
otherwise flat plus ranked per-level plus the percentage arm
on create health (health), create mana (mana), or max power
(everything else), plus the school flat modifier, plus
creature-level scaling when the attribute is set, plus the
school percent multiplier, floored at 0. Integer division
is Rust `u32` division on the percentage arm; the flat arm
is the Rust `i32` sum `manaCost + manaCostPerLevel * (rank
/ 5 - baseLevel)` (`Spell.cpp:7051`), carried exactly.

RAT MODELING (14c): the oracle computes the scaling
divisor and quotient in `f32` and truncates toward zero
via `int32()`; Rust ports that shape verbatim (`f32`
arithmetic, `as i32`). Here the computation is exact
`Rat` (the `f32`-as-`Rat` convention; binary rounding is
not modeled) with truncation toward zero (`ratTrunc`).
Caster level 0 (a missing Rust record; C++ `Unit`s never
carry it) pins the Rust `f32` fallthrough 0 explicitly.
An exact-zero divisor needs `spellLevel` 1327 (1327 is
prime and coprime to the denominator), unreachable;
`Rat` division by zero reads 0 there.

RAT MODELING (14d): the oracle scales the post-scaling
total by `(1.0f + mult)` in `f32` (the parenthesized sum
first) and truncates toward zero via `int32()`,
unconditionally; Rust ports that shape verbatim. Here
the computation is exact `Rat` with `ratTrunc`. A zero
field takes the scaled total directly (the zero-gate):
the oracle computes `int32(x * 1.0f)`, which is `x` on
every `f32`-exact cost, so the gate is observably
identical on the modeled domain and keeps the
mult-free statements in their 14c form.

Divergences:
* EXC-GAT-14 rank arm CLOSED by 410-GAT-14a: the per-level
  term uses `spellRank` where the old code used rank 0.
* EXC-GAT-14 14b arm CLOSED by 410-GAT-14b: the school
  flat modifier (`powerCostFlatMod`, `Spell.cpp:7080`)
  adds after the percentage arm, before the floor.
* EXC-GAT-14 14c arm CLOSED by 410-GAT-14c: the
  creature-level scaling (`Spell.cpp:7088-7089`) divides
  the post-flat total when the attribute is set, before
  the floor.
* EXC-GAT-14 14d arm CLOSED by 410-GAT-14d: the school
  percent multiplier (`powerCostPctMult`,
  `Spell.cpp:7093`) scales the post-scaling total by
  `(1 + mult)` with truncation toward zero, before the
  floor. Nothing stays open: EXC-GAT-14 CLOSED in full.
The spell-mod half (COST op, no charge drop at the check)
is `gatePower` via the cooldown seam's `moddedDuration`. -/
def powerCost (s : SpellInfo) (caster : CasterInfo) : Nat :=
  if hasBit s.attributesEx attrExUseAllMana then
    if s.powerType = AzerothSpec.Cast.powerHealth then
      caster.health
    else caster.powerForSpell
  else
    let rank := spellRank s caster
    let flat : Int := (s.manaCost : Int)
      + (s.manaCostPerLevel : Int)
        * (((rank / 5 : Nat) : Int) - (s.baseLevel : Int))
    let pct : Nat :=
      if s.manaCostPercentage ≠ 0 then
        let base : Nat :=
          if s.powerType = AzerothSpec.Cast.powerHealth then
            caster.createHealth
          else if s.powerType = powerMana then caster.createMana
          else caster.maxPowerForSpell
        base * s.manaCostPercentage / 100
      else 0
    let preScale : Int := flat + (pct : Int) + caster.powerCostFlatMod
    let scaled : Int :=
      if hasBit s.attributes attrScalesWithCreatureLevel then
        if caster.casterLevel = 0 then 0
        else
          let divisor : Rat :=
            (1117 / 1000 : Rat) * (s.spellLevel : Rat)
              / (caster.casterLevel : Rat) - (1327 / 10000 : Rat)
          ratTrunc ((preScale : Rat) / divisor)
      else preScale
    let multed : Int :=
      if caster.powerCostPctMult = 0 then scaled
      else ratTrunc ((scaled : Rat) * (1 + caster.powerCostPctMult))
    if multed < 0 then 0 else multed.toNat

/-- Shapeshift gate body (Rust `shapeshift_cast_error`,
cooldown.rs:878-934; C++ `GetErrorAtShapeshiftedCast`,
SpellEntry.cpp:1012-1054). P-GAT-8 EXACT, branch for branch:
talent-learn bypass, `stancesNot` to 61, `stances` to pass,
unknown form to pass, act-as-shifted arms, ex2 bit. The
outer `!triggered` guard lives at `gateShapeshift`. -/
def shapeshiftCastError (caster : CasterInfo)
    (s : SpellInfo) : Option Nat :=
  if hasEffect s effectLearnSpell && s.talentCost > 0 then none
  else
    let stanceMask : Nat :=
      if caster.form = 0 then 0 else 1 <<< (caster.form - 1)
    if stanceMask &&& s.stancesNot ≠ 0 then
      some failedNotShapeshift
    else if stanceMask &&& s.stances ≠ 0 then none
    else if caster.form > 0 then
      match caster.formFlags1 with
      | none => none
      | some flags1 =>
          let actAsShifted :=
            !hasBit flags1 shapeshiftFlagStance
          if actAsShifted then
            if hasBit s.attributes attrNotShapeshift then
              some failedNotShapeshift
            else if s.stances ≠ 0 then
              some failedOnlyShapeshift
            else none
          else if !hasBit s.attributesEx2
              attrEx2AllowWhileNotShapeshifted
              && s.stances ≠ 0 then
            some failedOnlyShapeshift
          else none
    else if !hasBit s.attributesEx2
        attrEx2AllowWhileNotShapeshifted && s.stances ≠ 0 then
      some failedOnlyShapeshift
    else none

/-! ## Rank selection (P-GAT-5) -/

/-- Rank-selection shape for one effect
(entry.rs:1162-1169): apply-aura with an explicit or area
positive target, or apply-area-aura-party, and the effect
itself positive. -/
def rankShaped (e : EffectInfo) : Bool :=
  ((e.effect = effectApplyAura
      && (isExplicitPositiveTarget e.implicitTargetA
        || isAreaPositiveTarget e.implicitTargetA))
    || e.effect = effectApplyAreaAuraParty)
  && e.positive

/-- Fueled prev-walk for rank selection
(entry.rs:1174-1185). Fuel is the chain-table length from
`selectAuraRankForLevel`; each step either qualifies the
cursor (`level + 10 ≥ spellLevel`), ends at `prev = 0` or a
missing row (`none`), or steps to `prev`. -/
def selectRankWalk (spells : List SpellInfo)
    (chains : List (Nat × ChainNode)) (targetLevel : Nat) :
    Nat → Nat → Option Nat
  | 0, _ => none
  | fuel + 1, cursor =>
      match lookupSpell spells cursor with
      | none => none
      | some cur =>
          if targetLevel + 10 ≥ cur.spellLevel then some cursor
          else
            match chainNodeOf chains cursor with
            | none => none
            | some node =>
                if node.prev = 0 then none
                else selectRankWalk spells chains targetLevel
                  fuel node.prev

/-- `select_aura_rank_for_level` (entry.rs:1143-1186; C++
`SelectAuraRankForLevel`, SpellMgr.cpp:1302-1342, driven
from SpellHandler.cpp:316-333). P-GAT-5 mechanism MATCH:
fast case, passive and allow-low-level keep, rank-shape and
ranked checks, prev-walk, `none` = C++ `nullptr`. The
in-block failure precedence is pinned at
`checkExplicitUnit` (EXC-GAT-11 CLOSED).
A missing requested row is `none` here (the composition
only calls this after P-GAT-1 resolves the row). -/
def selectAuraRankForLevel (spells : List SpellInfo)
    (chains : List (Nat × ChainNode)) (spellId : Nat)
    (targetLevel : Nat) : Option Nat :=
  match lookupSpell spells spellId with
  | none => none
  | some entry =>
      if targetLevel + 10 ≥ entry.spellLevel then some spellId
      else if hasBit entry.attributes attrPassiveBit
          || hasBit entry.attributesEx2
            attrEx2AllowLowLevelBuff then
        some spellId
      else if !(entry.effects.any rankShaped)
          || spellRankOf chains spellId = 0 then
        some spellId
      else selectRankWalk spells chains targetLevel
        (chains.length + 1) spellId

/-! ## Prepare-chain gates before targets

Rust `cast_spell` order, verbatim. C++ precedence differs
(GAT-2/3/4); the swaps are named here and at `checkCast`,
never reconciled. -/

/-- P-GAT-1 unknown spell (cast.rs:29-31; C++
SpellHandler.cpp:291-297). MATCH: both drop silently with
no packet. In the composition this is `unknownSpell`, not
a failure code. -/
def gateUnknownSpell (requested : Option SpellInfo) : Bool :=
  requested.isNone

/-- EXC-GAT-29 CLOSED (414-suppression fix; shape half CLOSED
by the 414-shape fix): the Rust `fail` closure sends every
failure packet (`cast.rs`: unconditional `send_cast_result`),
matching C++ (`Spell.cpp:4522-4533` silences ONLY `OK +
triggered`). The wire shape matches C++ (`u32 id + u8 status
+ u8 problem` + on-event `u32`, Spell.cpp:4536-4576, in
`send_cast_result`). Verdicts below are unaffected; this pins
only whether a failure packet is emitted (always true). -/
def emitsFailurePacket (_ : CastOptions) : Bool :=
  true

/-- P-GAT-2 dead caster (cast.rs:131-142; C++
Spell.cpp:5489-5495). EXACT. Order at this seam matches
C++ (EXC-GAT-2 CLOSED by 405-GAT-2: slot, then the
spell-cooldown arm, then dead, then the GCD arm;
EXC-GAT-4 CLOSED by 405-GAT-4 for the power/reagents/combo
tail). EXC-GAT-9 CLOSED by 406-GAT-9: passive and
`ALLOW_CAST_WHILE_DEAD` (SpellDefines.h:800) bypass, only
triggered non-`byaura` casts skip, and a dead
aura-triggered cast fails `DONT_REPORT` (:5492). -/
def gateDeadCaster (caster : CasterInfo) (s : SpellInfo)
    (opts : CastOptions) : Option Nat :=
  if !casterAlive caster
      && !(hasBit s.attributes attrPassiveBit)
      && !(hasBit s.attributes attrAllowCastWhileDead)
      && !(opts.triggered && !opts.triggeredByAura) then
    some (if opts.triggeredByAura then
      AzerothSpec.Cooldown.excGate7FailedDontReport
      else failedCasterDead)
  else none

/-- P-GAT-3 loss-of-control flags (cast.rs:150-172; C++
`CheckCasterAuras`, Spell.cpp:6688-6697, called at :5856).
Flag/code mapping MATCH (prevention types
SpellDefines.h:197-198, bits UnitDefines.h:554-564),
checked stun, confuse, flee, silence, pacify.

Divergences closed (405-C1 + 405-GAT-4):
* EXC-GAT-1 CLOSED: skipped for triggered casts — the gate
  sits inside the `!triggered` block (:5833) as in C++.
* EXC-GAT-3 CLOSED: runs post-power, adjacent to the power
  gate (:5851-5856) as in C++.
* EXC-GAT-4 CLOSED: runs post-target with power, matching
  :5856 after targets/items/range.
Mechanic-immunity and stun-interrupt nuances are unmodeled
in Rust (its own comment) and stay unmodeled here. -/
def gateLossOfControl (caster : CasterInfo)
    (s : SpellInfo) (opts : CastOptions) : Option Nat :=
  if opts.triggered then none
  else if hasBit caster.unitFlags unitFlagStunned then
    some failedStunned
  else if hasBit caster.unitFlags unitFlagConfused then
    some failedConfused
  else if hasBit caster.unitFlags unitFlagFleeing then
    some failedFleeing
  else if s.preventionType = preventionSilence
      && hasBit caster.unitFlags unitFlagSilenced then
    some failedSilenced
  else if s.preventionType = preventionPacify
      && hasBit caster.unitFlags unitFlagPacified then
    some failedPacified
  else none

/-- P-GAT-4 known spell + passive handler drop (cast.rs:60-79; C++
SpellHandler.cpp:299-306). EXC-GAT-10 unknown-drop CLOSED:
a client-path cast of an untaught spell drops silently
(`.unknownSpell`, no packet), like the C++ handler return;
triggered casts skip (no known check in C++ `CheckCast`).
EXC-GAT-10 passive half CLOSED: a client-path cast of a
taught passive spell drops silently too (C++ drops
`IsPassiveSpell()` in the same handler `||`), player-only
(the C++ handler is a player-session handler; creatures
cast direct). The gate still returns `failedUnknown` (145)
as the handler-miss marker; `checkCast` maps it to silent.
EXC-GAT-10 self-negative half CLOSED by the
`gateSelfNegative` arm below (407c): no narrowed open
remains. -/
def gateKnownSpell (caster : CasterInfo) (spell : SpellInfo)
    (opts : CastOptions) : Option Nat :=
  if !opts.triggered && !opts.skipKnown
      && opts.castItemEntry.isNone
      && (!caster.knowsRequested
        || (caster.isPlayerGuid && hasBit spell.attributes attrPassiveBit)) then
    some failedUnknown
  else none

/-- P-GAT-4 handler self-negative arm (cast.rs:77-111; C++
SpellHandler.cpp:316-328). EXC-GAT-10 self-negative half
CLOSED: a client-path cast by a player of a negative
explicit-unit spell at the caster's own unit fails
`failedBadTargets` (10) WITH a packet, like the C++
handler arm. Runs after the silent-drop gate (an untaught
self-negative cast drops silent, as C++ :299-306 runs
before :316-328) and before downrank (the C++ check reads
pre-rank `spellInfo`, so `checkCast` passes the requested
row). Triggered, item, and `skipKnown` casts skip
(internal self-negative casts stay legal); creatures skip
(both C++ sites are client-opcode handlers; creatures
cast direct). The explicit set is `isExplicitComboTarget`
(the same oracle predicate,
`IsExplicitlySelectedUnitTarget`, shared with the combo
gate); mode 25 (`tgtUnit`) is explicitly-selected but in
neither GAT-20 mode set, so this handler arm is its only
cover. Positivity is the two-argument
`isPositiveSpellFor` read; self pairs are friendly, as
documented there. -/
def gateSelfNegative (caster : CasterInfo) (spell : SpellInfo)
    (target : CastTarget) (victim : UnitTargetInfo)
    (opts : CastOptions) : Option Nat :=
  if !opts.triggered && !opts.skipKnown
      && opts.castItemEntry.isNone
      && caster.isPlayerGuid
      && (match target with | .unit g => g == caster.guid | _ => false)
      && isExplicitComboTarget (effectAt spell 0).implicitTargetA
      && !isPositiveSpellFor caster victim spell then
    some failedBadTargets
  else none

/-- P-GAT-5 downrank resolution (cast.rs:86-111; C++
SpellHandler.cpp:316-333 + CheckCast :5630-5635). Runs only
for a player-guid, non-triggered, non-item cast on a unit
target whose spell lacks the allow-low-level bit. A
different qualifying rank swaps the effective row (missing
resolved row keeps the requested row, as
`unwrap_or(spell)`); no qualifying rank keeps the row and
arms the flag read in-block by `checkExplicitUnit`
(P-GAT-19; EXC-GAT-11 CLOSED) — except for a self
unit-cast, which never arms (JEF-579 arm B: C++
:5611-5613 gates the :5630-5635 miss on
non_caster_target, while handler :331 selects for every
unit target, so the swap half still runs for self). The
failure packet keeps the requested id
(cast.rs:36-39); packet bytes are OUT, so only the
effective row and the flag are returned. -/
def resolveDownrank (ctx : GateContext) (caster : CasterInfo)
    (opts : CastOptions) (target : CastTarget)
    (victimLevel : Nat) (requested : SpellInfo) :
    SpellInfo × Bool :=
  if caster.isPlayerGuid && !opts.triggered
      && opts.castItemEntry.isNone
      && (match target with | .unit _ => true | _ => false)
      && !hasBit requested.attributesEx2
        attrEx2AllowLowLevelBuff then
    match selectAuraRankForLevel ctx.spellTable ctx.chainTable
        requested.id victimLevel with
    | some id =>
        if id ≠ requested.id then
          ((lookupSpell ctx.spellTable id).getD requested, false)
        else (requested, false)
    | none =>
        match target with
        | .unit v => (requested, v != caster.guid)
        | _ => (requested, true)
  else (requested, false)

/-- P-GAT-6 current-cast slot (cast.rs:113-118; C++
`prepare` :3477-3486 + `IsNonMeleeSpellCasted`,
SpellCaster.cpp:1727-1745).

EXC-GAT-12 CLOSED by 408-GAT-12: Rust denies only
on a non-channeled holder and exempts GO original
casters, matching the oracle's channeled skip and
the :3480 exemption; the triggered skip matches
`!m_IsTriggeredSpell`. The autorepeat, melee, and
delayed exclusions are vacuous: no such slot or
state exists in Rust. Slot contents and phases are
the cast-timer seam; only occupancy enters here. -/
def gateCastSlot (caster : CasterInfo)
    (opts : CastOptions) : Option Nat :=
  if !opts.triggered && caster.slotOccupied
      && !caster.slotHolderChanneled
      && !caster.originalCasterIsGO then
    some failedSpellInProgress
  else none

/-- Per-category GCD store for the joint gate (EXC-GCD-2 CLOSED):
scalar `gcdUntil` (0 = never armed / missing unit) as a single-entry
map keyed by the spell's own `startRecoveryCategory` (isolated Gate
rows stage at most one category, so this composes exactly). -/
def gcdStoreOf (caster : CasterInfo) (cat : Nat) : GcdStore :=
  if caster.unitPresent && caster.gcdUntil > 0 then
    [(caster.guid, cat, caster.gcdUntil)]
  else []

/-- P-GAT-7 GCD plus cooldown, joint form
(cast.rs:107-109 + :123-129; C++
Spell.cpp:5481-5486 + :5497-5508, `IsSpellReady`
SpellCaster.cpp:2202-2229, `HasGCD` :2120-2129). PARTIAL.
This definition is exactly the cooldown seam's `castGate`
over `cooldownInfo` — compose, do not remodel. A missing
unit record reads the GCD through `is_some_and` (ready),
encoded by passing 0 for the counter.

Named exceptions riding here, all kept:
* EXC-GATE-7 CLOSED by JEF-559 (cooldown seam): a failing
  aura-triggered or cooldown-on-event cast denies
  `DONT_REPORT` (23), per `castGate` (`:5485`, `:5502`; the
  GCD half reads only the on-event bit). Aura origin rides
  `castGate`'s `byAura` input (`opts.triggeredByAura`).
* EXC-GATE-11 CLOSED by JEF-560 (cooldown seam): C++
  gates players only and exempts autorepeat
  (`Spell.cpp:5482`); so does this joint form, through
  `castGate`'s `isPlayer` input (`caster.isPlayerGuid`) and
  the autorepeat exemption.
* EXC-GAT-13: passive exemption (:5482) CLOSED by
  406-GAT-9 (at `gateSpellCooldown`; the GCD arm keeps no
  exemption, matching C++); no silence lockout
  (`CheckLockout`, SpellCaster.cpp:2165-2175 via :2225),
  no BG `WAIT_LEAVE` `DONT_REPORT` (:5505-5508) — both
  halves stay OPEN.
The pipeline sequences the two arms around the dead gate
(EXC-GAT-2 CLOSED): `gateSpellCooldown` runs before dead,
`gateGcd` first inside `gatesAfterSlot`; this joint form
stays exactly `castGate` (EXC-GCD-2 CLOSED: scalar as single-entry
per-category map via `gcdStoreOf`). -/
def gateGcdCooldown (caster : CasterInfo) (s : SpellInfo)
    (opts : CastOptions) (now : Nat) (store : Store) :
    Option Nat :=
  castGate (gcdStoreOf caster (cooldownInfo s).startRecoveryCategory)
    now opts.triggered caster.isPlayerGuid opts.triggeredByAura store
    caster.guid (cooldownInfo s) opts.castItemEntry opts.castItemRows

/-- P-GAT-7 spell-cooldown arm (cast.rs:120-122; C++
Spell.cpp:5481-5486, `IsSpellReady`
SpellCaster.cpp:2202-2229). Runs after the slot check and
before the dead gate (EXC-GAT-2 CLOSED): the `hasCooldown`
half of `castGate` over `cooldownInfo` — compose, do not
remodel — plus the passive exemption (:5482; GAT-13
passive half CLOSED by 406-GAT-9), the player-only scoping,
and the autorepeat exemption (EXC-GATE-11 CLOSED by
JEF-560). EXC-GATE-7 CLOSED by JEF-559: an aura-triggered
or cooldown-on-event deny takes `DONT_REPORT` (`:5485`). -/
def gateSpellCooldown (caster : CasterInfo) (s : SpellInfo)
    (opts : CastOptions) (now : Nat) (store : Store) :
    Option Nat :=
  if !opts.triggered && caster.isPlayerGuid
      && !(hasBit s.attributes attrPassiveBit)
      && !(isAutoRepeatRanged (cooldownInfo s))
      && hasCooldown store now caster.guid
      (cooldownInfo s) opts.castItemEntry opts.castItemRows then
    some (if opts.triggeredByAura || cooldownOnEvent (cooldownInfo s) then
      excGate7FailedDontReport else failedNotReady)
  else none

/-- P-GAT-7 GCD arm (cast.rs:123-129; C++ :5497-5502,
`HasGCD` SpellCaster.cpp:2120-2129). First inside
`gatesAfterSlot`, after the dead gate (EXC-GAT-2 CLOSED):
the `gcdActive` half of `castGate` — compose, do not
remodel. A missing unit record reads the GCD through
`is_some_and` (ready), encoded by passing 0 for the
counter. EXC-GATE-7 CLOSED by JEF-559: a cooldown-on-event
deny takes `DONT_REPORT`; the half reads no aura flag
(`:5502`). -/
def gateGcd (caster : CasterInfo) (s : SpellInfo)
    (opts : CastOptions) (now : Nat) : Option Nat :=
  if !opts.triggered && gcdActive
      (if caster.unitPresent then caster.gcdUntil else 0)
      now then
    some (if cooldownOnEvent (cooldownInfo s) then
      excGate7FailedDontReport else failedNotReady)
  else none

/-- P-GAT-8 shapeshift, call-site gate (cast.rs:131-135
into cooldown.rs:878-934; C++ SpellEntry.cpp:1012-1054).
EXACT (see `shapeshiftCastError`); non-triggered only. -/
def gateShapeshift (caster : CasterInfo) (s : SpellInfo)
    (opts : CastOptions) : Option Nat :=
  if opts.triggered then none
  else shapeshiftCastError caster s

/-- P-GAT-9 power (cast.rs post-target over entry.rs:567-598;
C++ `CalculatePowerCost` :7028-7100 + `CheckPower`
:7102-7139). PARTIAL: item casts are free (skipped
entirely) and the COST mod drops no charge at the check —
both MATCH (C++ :7034, prepare :3495
`dropModCharge = false`). Runs after targets, items, and
range (EXC-GAT-4 CLOSED by 405-GAT-4, matching :5851).

EXC-GAT-15 CLOSED (unknown-power half by 406-GAT-15,
health/creature remainder by 580): health-power casts
fail `CASTER_AURASTATE` on `≤` and pass outright above
(:7113-7118); non-pet creatures casting a power they
lack skip the amount check (:7128-7131; pets read via
the registry, `isPet`, default false — no golden row
stages a pet caster). Unknown types (`≠ HEALTH`,
`≥ MAX_POWERS` 5, `SharedDefines.h:160`) fail
`DONT_REPORT` before any amount check (:7120-7125).
Cost terms themselves are GAT-14 at `powerCost`. -/
def gatePower (caster : CasterInfo) (s : SpellInfo)
    (opts : CastOptions) : Option Nat :=
  if opts.triggered || opts.castItemEntry.isSome then none
  else if s.powerType ≠ AzerothSpec.Cast.powerHealth
      ∧ 5 ≤ s.powerType then
    some AzerothSpec.Cooldown.excGate7FailedDontReport
  else
    let cost := moddedDuration caster.isPlayerGuid
      (cooldownInfo s) caster.costMods (powerCost s caster)
    if s.powerType = AzerothSpec.Cast.powerHealth then
      if caster.health ≤ cost then some failedCasterAurastate
      else none
    else if !caster.isPlayerGuid && !caster.isPet
        && ((s.powerType = powerMana && caster.createMana = 0)
          || s.powerType ≠ powerMana) then none
    else if caster.powerForSpell < cost then some failedNoPower
    else none

/-- `ignore_item_requirements` (cast.rs:1659-1669; C++
`IgnoreItemRequirements`, Spell.cpp:7141-7156): only a
triggered cast can ignore, and it stops ignoring exactly
when its master spell resolves with an empty first reagent
slot (then it pays its own). The C++ traded-item arm
(:7146-7148) has no row flag in Rust (GAT-16). -/
def ignoreItemRequirements (spells : List SpellInfo)
    (opts : CastOptions) : Bool :=
  if !opts.triggered then false
  else
    let paysOwn := opts.triggeredBySpell ≠ 0
      && (match lookupSpell spells opts.triggeredBySpell with
          | some m =>
              ((m.reagents.head?.map (fun p => p.1)).getD 0) = 0
          | none => false)
    !paysOwn

/-- Bumped required count when the cast item is its own reagent
(`Spell.cpp:7327-7342`): a nearly-spent negative-charge slot
bumps the requirement by one, so the consumed cast item does
not count toward the reagent. -/
def bumpedRequired (opts : CastOptions) (p : Int × Nat) : Nat :=
  if opts.castItemEntry.isSome && opts.castItemEntry.getD 0 == p.1.toNat
      && p.2 > 1 && !opts.castItemProto.isNone
      && (List.range 5).any (fun i =>
        listGetD (opts.castItemProto.getD []) i 0 < 0
          && (listGetD opts.castItemCharges i 0).natAbs < 2)
  then p.2 + 1
  else p.2

/-- Consumable-scan openness (`Spell.cpp:7207-7249`): a
non-skipped heal/energize effect with room left passes the
whole gate outright (the C++ `failReason = CAST_OK;
break` arms). -/
def consumableHasOpen (fx : List EffectInfo)
    (victim : UnitTargetInfo) : Bool :=
  fx.any fun e =>
    e.implicitTargetA != tgtUnitCasterPet &&
      ((e.effect == effectHeal
          && victim.health != victim.maxHealth) ||
        (e.effect == effectEnergize && 0 <= e.miscValue
          && e.miscValue < (maxPowers : Int)
          && victim.victimPower != victim.victimMaxPower))

/-- Consumable-scan last full code (`Spell.cpp:7219/7234/
7241`): the code of the last full non-skipped effect, if
any (the C++ `failReason` register). Structural recursion
so the code-set pins induct on the effect list; only
meaningful when no arm is open (the caller gates on
`consumableHasOpen` first). -/
def consumableLastFull : List EffectInfo → UnitTargetInfo → Option Nat
  | [], _ => none
  | e :: rest, victim =>
    let tail := consumableLastFull rest victim
    if e.implicitTargetA == tgtUnitCasterPet then tail
    else if e.effect == effectHeal
      && victim.health == victim.maxHealth then
      match tail with
      | some code => some code
      | none => some failedAlreadyAtFullHealth
    else if e.effect == effectEnergize
      && (e.miscValue < 0 || (maxPowers : Int) <= e.miscValue
        || victim.victimPower == victim.victimMaxPower) then
      match tail with
      | some code => some code
      | none => some failedAlreadyAtFullPower
    else tail

/-- Consumable full-health/full-power gate
(`Spell.cpp:7204-7253`): a consumable-class cast item on a
unit target scans every effect; pet-aimed slots are
skipped, a full arm records its code while a not-full arm
passes outright. -/
def consumableDeny (s : SpellInfo) (target : CastTarget)
    (victim : UnitTargetInfo) (opts : CastOptions) :
    Option Nat :=
  if opts.castItemEntry.isNone
      || opts.castItemClass != some itemClassConsumable
      || (unitTargetOf target).isNone then none
  else if consumableHasOpen s.effects victim then none
  else consumableLastFull s.effects victim

/-- Reagent/totem tail (`Spell.cpp:7315-7366`): the
triggered-master skip, then missing reagent to
`ITEM_NOT_READY` (40) and missing totem item to
`ITEM_GONE` (38). Split out so the code-set proof reasons
about the arms without unfolding the scan loops. -/
def gateReagentTail (spells : List SpellInfo) (caster : CasterInfo)
    (s : SpellInfo) (opts : CastOptions) : Option Nat :=
  if ignoreItemRequirements spells opts then none
  else if s.reagents.any fun p =>
      p.1 > 0 && itemCount caster.itemCounts p.1.toNat < bumpedRequired opts p
    then some failedItemNotReady
  else if s.totems.any fun t =>
      t ≠ 0 && itemCount caster.itemCounts t = 0 then
    some failedItemGone
  else none

/-- Target-item fit (`Item::IsFitToSpellRequirements`,
`Item.cpp:939-966`): class with the 13419 cloak exception,
subclass mask, and the inventory-type mask (item-target
sources only, `TARGET_FLAG_ITEM`). Shared by the
target-item arm and the equipped scan below. -/
def itemFitsSpellRequirements (s : SpellInfo)
    (row : ItemTargetRow) : Bool :=
  let classOk :=
    if s.equippedItemClass == -1 then true
    else if s.id == enchantCloakMinorAgility
        && row.invType == invTypeCloak then true
    else if s.equippedItemClass != (row.itemClass : Int)
        && s.id != enchantCloakMinorAgility then false
    else if s.equippedItemSubClassMask != 0
        && s.equippedItemSubClassMask &&& (1 <<< row.itemSubClass) == 0 then
      false
    else true
  let invOk :=
    s.equippedItemInventoryMask == 0
      || !hasBit s.targets tgtFlagItem
      || s.equippedItemInventoryMask &&& (1 <<< row.invType) != 0
  classOk && invOk

/-- Target-item arm (`Spell.cpp:7257-7271` player half):
unresolvable guid to `ITEM_GONE` (38), fit failure to
`EQUIPPED_ITEM_CLASS` (25), `HELD_ITEM_ONLY` off-mainhand
to `MAINHAND_EMPTY` (45); triggered casts fail silent
unless the item target is a trade-slot item. Scoped to
item-demanding spells (`EquippedItemClass != -1`):
demand-less rows pass here, preserving the pre-existing
allow on shapes the targets phase already passed (notably
`itemcast:5` id264). The `:7260` non-player sub-arm is
unreachable in practice — the oracle returns `OK` for
non-players at `:7176-7178` and the player gate above keeps
them out — so only the player half runs. -/
def targetItemDeny (s : SpellInfo) (target : CastTarget)
    (opts : CastOptions) : Option Nat :=
  match target with
  | .item _ =>
    if s.equippedItemClass == -1 then none
    else
      let silent := opts.triggered && !opts.itemTargetInTrade
      let fail := fun code => some (if silent
        then AzerothSpec.Cooldown.excGate7FailedDontReport else code)
      match opts.itemTargetRow with
      | none => fail failedItemGone
      | some row =>
        if !itemFitsSpellRequirements s row then
          fail failedEquippedItemClass
        else if hasBit s.attributes attrHeldItemOnly
            && row.slot != slotMainhand then
          fail failedMainhandEmpty
        else none
  | _ => none

/-- Equipped-item scan predicate
(`Player::HasItemFitToSpellReqirements`,
`Player.cpp:19535-19578`): weapon slots `MAINHAND..TABARD`
minus the attack-type ignore, armor slots `HEAD..MAINHAND`
plus offhand shield plus ranged. `GetWeaponAttackType`
(`SpellEntry.cpp:431`): ranged damage class or auto-repeat
wands read ranged (no ignore); off-hand-attributed melee
ignores the main hand; everything else ignores the off hand
(`GetWeaponForAttack` with the useable/broken checks off —
a broken candidate still counts as the ignore weapon, while
`IsBroken` items never satisfy the scan). -/
def equippedFitExists (s : SpellInfo) (caster : CasterInfo) : Bool :=
  let ranged := s.dmgClass == dmgClassRanged
    || hasBit s.attributesEx2 attrEx2AutoRepeat
  let ignoreSlot :=
    if ranged then none
    else if hasBit s.attributesEx3 attrEx3RequiresOffhandWeapon then
      some slotMainhand
    else some slotOffhand
  let ignoreGuid : Option Nat :=
    match ignoreSlot with
    | none => none
    | some slot =>
      (caster.equippedRows.find? fun r =>
        r.slot == slot && r.itemClass == itemClassWeapon).map fun r => r.guid
  let fitsSlot := fun slot =>
    match caster.equippedRows.find? fun r => r.slot == slot with
    | none => false
    | some row =>
      ignoreGuid != some row.guid
        && !row.broken
        && itemFitsSpellRequirements s
          { itemClass := row.itemClass, itemSubClass := row.itemSubClass,
            invType := row.invType, slot := row.slot, broken := row.broken }
  if s.equippedItemClass == (itemClassWeapon : Int) then
    [slotMainhand, slotOffhand, slotRanged].any fitsSlot
  else if s.equippedItemClass == (itemClassArmor : Int) then
    (List.range slotMainhand).any fitsSlot
      || fitsSlot slotOffhand
      || fitsSlot slotRanged
  else s.equippedItemClass < 0

/-- Equipped-item else arm (`Spell.cpp:7281-7298`): fails
silent on triggered casts, then the EX3 main/offhand arms
(both live at the 1.12.1 build), else `EQUIPPED_ITEM_CLASS`. -/
def equippedItemDeny (s : SpellInfo) (caster : CasterInfo)
    (opts : CastOptions) : Option Nat :=
  if equippedFitExists s caster then none
  else if opts.triggered then
    some AzerothSpec.Cooldown.excGate7FailedDontReport
  else if hasBit s.attributesEx3 attrEx3RequiresMainHandWeapon then
    some failedEquippedMainhand
  else if hasBit s.attributesEx3 attrEx3RequiresOffhandWeapon then
    some failedEquippedOffhand
  else some failedEquippedItemClass

/-- CheckItems item block (`Spell.cpp:7257-7298`): the
target-item arm for item targets, the equipped-item else
arm otherwise. Runs after the consumable scan and before
the triggered-master skip, as in the oracle. -/
def gateItemArms (s : SpellInfo) (target : CastTarget)
    (caster : CasterInfo) (opts : CastOptions) : Option Nat :=
  match target with
  | .item _ => targetItemDeny s target opts
  | _ => equippedItemDeny s caster opts

/-- Spell-focus arm (`Spell.cpp:7300-7313`): a nonzero
`RequiresSpellFocus` fails `REQUIRES_SPELL_FOCUS` unless a
spawned spell-focus GO with the same focus id is in range
(`GameObjectFocusCheck`, `GridNotifiers.h:675-700`:
type `SPELL_FOCUS`, `isSpawned`, focus-id match, within
the GO's own `dist` — 3D center distance plus both
bounding radii (the caster's plus
`DEFAULT_WORLD_OBJECT_SIZE`, `ObjectDefines.h:42`;
`GameObject` does not override
`GetObjectBoundingRadius`, `GameObject.cpp:2201`) —
strict `<` (`IsWithinDistInMap` defaults, is3D).
Zero focus skips silently (the `if` is false). Runs after
the item arms and before the triggered-master skip, as in
the oracle (only the reagent half honors
`IgnoreItemRequirements`). -/
def focusDeny (s : SpellInfo) (caster : CasterInfo) : Option Nat :=
  if s.requiresSpellFocus == 0 then none
  else if caster.focusGos.any fun g =>
      g.spawned && g.isFocusType && g.focusId == s.requiresSpellFocus
        && g.dist < g.maxDist + g.casterRadius + g.goRadius then none
  else some failedRequiresSpellFocus

/-- CREATE_ITEM arm (`Spell::CheckItems`,
`Spell.cpp:7372-7389`): only the idx0 non-triggered
create effect arms — later effect slots and triggered
casts skip (`:7374`). Target resolution (`:7376`):
caster-aimed `B` reads the player caster (upstream
`hasPlayerRecord` already passed, so always a player); a
self cast reads the caster; an explicit unit target reads
the staged victim; dest, corpse, and item targets carry
no unit and skip (the oracle null guard). A non-player
target fails `BAD_TARGETS` (`:7378-7379`); otherwise the
staged `CanStoreNewItem` verdict decides — fit passes,
full fails silent `DONT_REPORT` (`:7385-7388`, the equip
error rides the packet seam). Runs after the
reagent/totem tail, as in the oracle. -/
def createItemDeny (s : SpellInfo) (t : CastTarget)
    (c : CasterInfo) (v : UnitTargetInfo)
    (o : CastOptions) : Option Nat :=
  if o.triggered then none
  else if (effectAt s 0).effect != effectCreateItem then none
  else
    let b := (effectAt s 0).implicitTargetB
    let targetIsPlayer : Option Bool :=
      if b == tgtUnitCaster then some true
      else match t with
        | .selfCast => some true
        | .unit _ => some v.isPlayer
        | _ => none
    match targetIsPlayer with
    | none => none
    | some false => some failedBadTargets
    | some true =>
      if c.bagFitsCreate then none
      else some AzerothSpec.Cooldown.excGate7FailedDontReport

/-- Enchant trade-slot block (`Spell.cpp:7404-7416`,
permanent, and `:7425-7437`, temporary): the
`ENCHANT_OWN_ITEM_ONLY` attribute bit fails
`NOT_TRADEABLE` outright (trade plumbing is unmodeled, so
any present item stands in for the trade slot — named
residual, probe-pinned); past it, a trade-marked item
whose misc-selected enchant id is unknown fails `ERROR`,
a known soulbound-slotted one fails `NOT_TRADEABLE` (the
Rust `ItemEnchantments` store carries no `slot` column,
so Rust passes known ids — named residual), and anything
else passes. -/
def enchantTradeDeny (s : SpellInfo) (o : CastOptions) : Option Nat :=
  if hasBit s.attributesEx2 attrEx2EnchantOwnItemOnly then some failedNotTradeable
  else if o.itemTargetInTrade && !o.enchantKnown then some failedError
  else if o.itemTargetInTrade && o.enchantSoulbound then some failedNotTradeable
  else none

/-- One enchant effect slot (`Spell.cpp:7395-7442`): the
permanent effect gates the template level against the
spell `baseLevel`, then runs the trade block; the
temporary effect skips the level check. -/
def enchantSlotDeny (s : SpellInfo) (row : ItemTargetRow)
    (o : CastOptions) (i : Nat) : Option Nat :=
  if (effectAt s i).effect == effectEnchantItem then
    if row.itemLevel < s.baseLevel then some failedLowlevel
    else enchantTradeDeny s o
  else if (effectAt s i).effect == effectEnchantItemTemporary then
    enchantTradeDeny s o
  else none

/-- Enchant arms (`Spell.cpp:7395-7442`): only permanent
(53) and temporary (54) effects gate — the held-item
effect (92) is an explicit no-gate (`:7440-7442`). A
non-item target, or an unresolvable item guid (the oracle
`getItemTarget` null, `:7397-7399`, `:7421-7423`), fails
`ITEM_GONE`; otherwise slots 0..2 decide in order (the
oracle per-effect loop). Runs after the create-item arm,
as in the oracle. -/
def enchantDeny (s : SpellInfo) (target : CastTarget)
    (opts : CastOptions) : Option Nat :=
  if !(hasEffect s effectEnchantItem
      || hasEffect s effectEnchantItemTemporary) then none
  else match target with
    | .item _ =>
      match opts.itemTargetRow with
      | none => some failedItemGone
      | some row =>
        match enchantSlotDeny s row opts 0 with
        | some code => some code
        | none =>
          match enchantSlotDeny s row opts 1 with
          | some code => some code
          | none => enchantSlotDeny s row opts 2
    | _ => some failedItemGone

/-- Disenchant arm (`Spell.cpp:7443-7461`): after the
enchant arms, as in the oracle. Every `DISENCHANT` (99)
effect resolves the same item target: a missing row —
or a non-item target, the oracle `getItemTarget` null
(`:7445`) — fails `CANT_BE_DISENCHANTED`; a
loot-disabled instance (`HasGeneratedLoot`, `:7445`)
fails the same; a trade-slot item (`GetOwnerGuid !=
caster`, `:7448-7450`, `itemTargetInTrade` here) fails
the same; a null prototype (`:7452-7454`, reads as
`disenchantId` 0 here — same code) fails the same; a
missing `DisenchantID` or `NO_DISENCHANT` flag
(`:7456-7458`) fails the same. No handler, loot, or
craft-skill code here — gate only (handler stays
JEF-484). -/
def disenchantDeny (s : SpellInfo) (target : CastTarget)
    (opts : CastOptions) : Option Nat :=
  if !hasEffect s effectDisenchant then none
  else match target with
    | .item _ =>
      match opts.itemTargetRow with
      | none => some failedCantBeDisenchanted
      | some row =>
        if row.hasGeneratedLoot then some failedCantBeDisenchanted
        else if opts.itemTargetInTrade then some failedCantBeDisenchanted
        else if row.disenchantId == 0 || row.noDisenchant then
          some failedCantBeDisenchanted
        else none
    | _ => some failedCantBeDisenchanted

/-- Ammo-vs-weapon compatibility (`Spell.cpp:7501-7514`):
bows and crossbows take arrows, guns take bullets; the
oracle inner-switch default (reached only on shapes the
outer switch already excluded) fails. -/
def ammoCompat (weaponSub ammoSub : Nat) : Bool :=
  if weaponSub == subclassBow || weaponSub == subclassCrossbow then
    ammoSub == subclassArrow
  else if weaponSub == subclassGun then ammoSub == subclassBullet
  else false

/-- Ammo firing-weapons arm (`Spell.cpp:7482-7518`):
bows, guns, and crossbows fail `NO_AMMO` on a zero ammo
id or a null ammo prototype (`:7486-7492`),
`NEED_EXOTIC_AMMO` when the spell carries the exotic bit
and the ammo template lacks the flag (`:7494-7495`),
`NO_AMMO` on a non-projectile class (`:7497-7498`), a
weapon-vs-projectile mismatch (`:7501-7514`), or a zero
ammo count (`:7516-7517`). Factored out so the cases
lemma splits on single-kind hypotheses (the 16e
`enchantDeny_cases` precedent: a disjunctive hypothesis
normalizes a negated `||` into implication residues
`simp_all` cannot close). -/
def ammoFireDeny (s : SpellInfo) (c : CasterInfo)
    (weaponSub : Nat) : Option Nat :=
  if c.ammoId == 0 then some failedNoAmmo
  else match c.ammoProto with
    | none => some failedNoAmmo
    | some ammo =>
      if hasBit s.attributes attrNeedExoticAmmo && !ammo.exotic then
        some failedNeedExoticAmmo
      else if ammo.protoClass != itemClassProjectile then
        some failedNoAmmo
      else if !ammoCompat weaponSub ammo.protoSubClass then
        some failedNoAmmo
      else if itemCount c.itemCounts c.ammoId == 0 then
        some failedNoAmmo
      else none

/-- Ammo per-weapon arm (`Spell.cpp:7473-7523`): a thrown
weapon fails `NO_AMMO` when its own entry count reads
zero (`:7475-7479`); bows, guns, and crossbows run the
firing arm above; wands and every other subclass pass
(`:7520-7523`). -/
def ammoRowDeny (s : SpellInfo) (c : CasterInfo)
    (row : EquippedRow) : Option Nat :=
  if row.itemSubClass == subclassThrown then
    if itemCount c.itemCounts row.itemId == 0 then some failedNoAmmo
    else none
  else if row.itemSubClass == subclassGun
      || row.itemSubClass == subclassBow
      || row.itemSubClass == subclassCrossbow then
    ammoFireDeny s c row.itemSubClass
  else none

/-- Ammo arm (`Spell.cpp:7462-7526`): after the disenchant
arm, as in the oracle. Every `WEAPON_DAMAGE` (58) or
`WEAPON_DAMAGE_NOSCHOOL` (17) effect runs the ranged check
— non-ranged damage classes pass (the oracle
`m_attackType != RANGED_ATTACK` break, via
`GetWeaponAttackType`, `SpellEntry.cpp:431`; wands read
ranged through the auto-repeat bit, like the
equipped-item scan). The oracle non-player
`TARGET_NOT_PLAYER` (`:7465`) is unreachable — the oracle
returns `OK` for non-players at `:7176-7178` and the
player gate above keeps them out — so only the player
half runs. A missing slot-17 row (the oracle
`GetWeaponForAttack` null, `:7469-7471`) fails
`EQUIPPED_ITEM`; otherwise the per-weapon arm above
decides. -/
def ammoDeny (s : SpellInfo) (c : CasterInfo) : Option Nat :=
  if !(hasEffect s effectWeaponDamage
      || hasEffect s effectWeaponDamageNoschool) then none
  else if !(s.dmgClass == dmgClassRanged
      || hasBit s.attributesEx2 attrEx2AutoRepeat) then none
  else match c.equippedRows.find? fun r => r.slot == slotRanged with
    | none => some failedEquippedItem
    | some row => ammoRowDeny s c row

/-- P-GAT-10 reagents and totems (inside `checkTarget`; C++
`CheckItems` reagent half, Spell.cpp:7315-7366).
PARTIAL: missing reagent to `ITEM_NOT_READY` (40), missing
totem item to `ITEM_GONE` (38), and the slot-0 master rule
above MATCH. Runs for every non-passive cast, triggered
included; passive spells and non-player casters skip.
Runs between the target arms and the range tail
(EXC-GAT-4 CLOSED by 405-GAT-4, matching :5828 after
targets :5576-5800 and before range :5837).

EXC-GAT-16 NARROWED by 410-GAT-16a: the cast-item head
(`CheckItems`, Spell.cpp:7181-7198) plus the
charge-as-own-reagent bump (:7327-7342) MATCH — trade-window
mark to `ITEM_GONE` (38), absent entry to `ITEM_NOT_READY`
(40), missing prototype to 40, a charged slot reading zero
on the instance to `NO_CHARGES_REMAIN` (68), bump applied
before the reagent count — ahead of the triggered-master
skip, as in the oracle. NARROWED FURTHER by 410-GAT-16b:
the consumable full-health/full-power scan (:7204-7253)
MATCHES — class-0 cast item on a unit target, pet-aimed
slots skipped, full heal to 1 / bad-misc-or-full-power
energize to 2, a not-full arm passing outright, ahead of
the triggered-master skip, as in the oracle. NARROWED
FURTHER by 410-GAT-16b target-item + equipped: the
target-item arm (:7257-7271) MATCHES — unresolvable guid to
38, fit failure to 25, `HELD_ITEM_ONLY` off-mainhand to 45,
triggered casts silent unless the trade-slot bit is set,
scoped to item-demanding spells so demand-less rows keep
their pre-existing verdicts — and the equipped-item else
arm (:7272-7298) MATCHES — weapon/armor scan with the
attack-type ignore, triggered silent, EX3 main to 26 /
offhand to 27 (both arms live at the 1.12.1 build), else
25. The `:7260` non-player sub-arm stays unreachable (the
oracle returns `OK` for non-players at `:7176-7178`; both
sides keep the explicit-arm mask failure for it). NARROWED
FURTHER by 410-GAT-16c: the spell-focus arm (:7300-7313)
MATCHES — nonzero `RequiresSpellFocus` fails
`REQUIRES_SPELL_FOCUS` (94) unless a spawned spell-focus
GO with the same focus id sits within its own `dist`
(strict `<`), zero focus skips silently, ahead of the
triggered-master skip, as in the oracle. NARROWED
FURTHER by 410-GAT-16d: the create-item arm (:7372-7389)
MATCHES — only the idx0 non-triggered create effect arms
(later slots and triggered casts skip); a null unit
target skips (the oracle `if (Unit* target = ...)`
guard); a non-player target fails `BAD_TARGETS`;
otherwise the staged `CanStoreNewItem` verdict decides
(fit passes, full fails silent `DONT_REPORT` with the
equip error on the packet seam and no `SMSG_CAST_RESULT`
— the Rust caller sends the equip error and suppresses
the cast-result packet, EXC-GAT-29 keeps every other
`DONT_REPORT` packeted). CLOSED by 410-GAT-16e: the
enchant arms (`Spell.cpp:7395-7442`) MATCH — permanent
(53) and temporary (54) effects only, held (92) an
explicit no-gate; missing or non-item target to
`ITEM_GONE` (38), permanent under-level (`item_level <
base_level`) to `LOWLEVEL` (43, temporary skips),
own-item-only trade to `NOT_TRADEABLE` (63, present stands
in for the trade slot — trade plumbing unmodeled, named
residual), unknown misc id on trade to `ERROR` (28),
soulbound slot on trade to 63 (Lean-faithful; the Rust
store carries no `slot` — named residual); slots 0..2
decide in order. (+12: `enchantTradeDeny_cases`,
`enchantSlotDeny_cases`, `enchantDeny_cases` + 9 pins
(missing/underlevel/temp-open/owned-EX2/trade-EX2/
trade-unknown/trade-soulbound/trade-open/held-off);
Gate 545->557). CLOSED by 410-GAT-16f: the disenchant arm
(`Spell.cpp:7443-7461`) MATCHES — `DISENCHANT` (99) only;
missing or non-item target to `CANT_BE_DISENCHANTED`
(12, `:7445`), loot-disabled instance to 12 (`:7445`),
trade-slot owner mismatch to 12 (`:7448-7450`,
`itemTargetInTrade` here), null prototype to 12
(`:7452-7454`, reads as `disenchantId` 0 — same code),
missing `DisenchantID` or `NO_DISENCHANT` flag to 12
(`:7456-7458`); gate only, handler stays JEF-484.
(+8: `disenchantDeny_cases` + 7 pins
(missing/nonitem/loot/trade/no-id/no-flag/open);
Gate 557->565). CLOSED by 410-GAT-16g: the ammo arm
(`Spell.cpp:7462-7526`) MATCHES — ranged-gated
weapon-damage (58/17) only, non-ranged passing via
`GetWeaponAttackType`; the oracle non-player
`TARGET_NOT_PLAYER` unreachable (non-players return `OK`
at `:7176-7178`); missing slot-17 weapon to
`EQUIPPED_ITEM` (24); thrown self-count to `NO_AMMO`
(67); bow/gun/crossbow zero-ammo-id or null-prototype to
67, exotic-bit-without-flag to `NEED_EXOTIC_AMMO` (49),
non-projectile class to 67, weapon-vs-projectile
mismatch (bow/crossbow-arrow, gun-bullet) to 67, zero
ammo count to 67; wands and other subclasses open; after
the disenchant arm, as in the oracle.
(+11: `ammoFireDeny_cases` + `ammoRowDeny_cases` +
`ammoDeny_cases` + 8 pins
(missing/wrong-class/wand-open/thrown-open/thrown-deny/
exotic/compat-open/missing-weapon); Gate 565->576).
CLOSED by 410-GAT-16h: the creature-disarm arm
(`Spell.cpp:7163-7174`) MATCHES — a creature caster
(`!isPlayerGuid`, present) holding a BASE weapon
(`creatureHasWeapon`, `Creature::HasWeapon`,
`Creature.cpp:4081`) and reading disarmed
(`unitFlagDisarmed` in `unitFlags`,
`CanUseEquippedWeapon(BASE_ATTACK)`, `Unit.h:976-990`)
fails `EQUIPPED_ITEM` (24) when any effect is
`WEAPON_DAMAGE` (58) or `WEAPON_DAMAGE_NOSCHOOL` (17);
non-creatures, unarmed, undis armed, and non-weapon casts
pass, falling through to the non-player `OK`
(`:7176-7178`); ahead of the player arms, as in the
oracle. (+5: `creatureDisarmDeny_cases` + 4 pins
(deny/nonweapon-open/unarmed-open/undisarmed-open);
Gate 576->581). EXC-GAT-16 CLOSED in full by
410-GAT-16a..h. -/

def creatureDisarmDeny (c : CasterInfo) (s : SpellInfo) : Option Nat :=
  if !c.isPlayerGuid && c.unitPresent && c.creatureHasWeapon
      && hasBit c.unitFlags unitFlagDisarmed
      && (hasEffect s effectWeaponDamage
        || hasEffect s effectWeaponDamageNoschool) then
    some failedEquippedItem
  else none

def gateReagents (spells : List SpellInfo)
    (caster : CasterInfo) (s : SpellInfo)
    (target : CastTarget) (victim : UnitTargetInfo)
    (opts : CastOptions) : Option Nat :=
  if hasBit s.attributes attrPassiveBit then none
  else if !caster.hasPlayerRecord then creatureDisarmDeny caster s
  else if opts.castItemEntry.isSome && opts.castItemInTrade then
    some failedItemGone
  else if opts.castItemEntry.isSome
      && itemCount caster.itemCounts (opts.castItemEntry.getD 0) == 0 then
    some failedItemNotReady
  else if opts.castItemEntry.isSome && opts.castItemProto.isNone then
    some failedItemNotReady
  else if opts.castItemEntry.isSome && (List.range 5).any (fun i =>
      listGetD (opts.castItemProto.getD []) i 0 ≠ 0
        && listGetD opts.castItemCharges i 0 == 0) then
    some failedNoChargesRemain
  else if let some code := consumableDeny s target victim opts then
    some code
  else if let some code := gateItemArms s target caster opts then
    some code
  else if let some code := focusDeny s caster then
    some code
  else if let some code := gateReagentTail spells caster s opts then
    some code
  else if let some code := createItemDeny s target caster victim opts then
    some code
  else if let some code := enchantDeny s target opts then
    some code
  else if let some code := disenchantDeny s target opts then
    some code
  else ammoDeny s caster

/-- P-GAT-11 combo points (cast.rs post-target; C++
`CheckPower` :7108-7110). PARTIAL: the explicit-target
list and the warrior `BAD_TARGETS` versus
`NO_COMBO_POINTS` split MATCH. Runs after targets
(EXC-GAT-4 CLOSED by 405-GAT-4, inside `CheckPower`
after targets in C++).

EXC-GAT-5 CLOSED by 410-GAT-5: triggered casts skip
the gate (C++ `CheckPower` early-outs them, :7105).
The guard is `!triggered` ONLY, with no by-aura half
(C++ checks `m_IsTriggeredSpell` alone, so a
non-triggered by-aura cast still runs it).

EXC-GAT-6 CLOSED by 410-GAT-6: the gate reads
combo-target only (C++ `:7108` checks the combo
target alone) — no cast-time reactive/deadline
read, so the gate takes no clock. The 4s dodge
window is enforced purely by `UpdateReactives`
expiry clearing (`Unit.cpp:9496-9537`: timer +
target cleared every tick, warrior combo dropped
on the overpower arm), which has no gate-side
model: `reactiveVictim`/`reactiveDeadline` stay
as inputs (staged by the DRT, cleared by the
Rust tick sweep). -/
def gateCombo (caster : CasterInfo) (s : SpellInfo)
    (target : CastTarget) (opts : CastOptions)
    : Option Nat :=
  if opts.triggered then none
  else if !(caster.isPlayerGuid && needsComboPoints s) then none
  else if !isExplicitComboTarget
      (effectAt s 0).implicitTargetA then none
  else
    let unitTarget := unitTargetOf target
    if unitTarget ≠ some caster.comboTarget then
      some (if caster.classId = classWarrior then
        failedBadTargets else failedNoComboPoints)
    else none

/-- Below-20% test: strictly below one fifth, zero
max never below. Substrate of the maintained flag, exact
form of the tick `f32` compare (`Unit.cpp:313`). -/
def below20Pct (victim : UnitTargetInfo) : Bool :=
  victim.maxHealth > 0 && victim.health * 5 < victim.maxHealth

/-- Maintained healthless-20% flag value, post-tick
(`Unit::Update`, `Unit.cpp:312-313`, alive-only; death
clears it, `:7463`): the gate reads the flag, not live
health. Every input here is post-tick, so the flag
equals alive-and-below. -/
def hasHealthless20Flag (victim : UnitTargetInfo) : Bool :=
  victim.alive && below20Pct victim

/-- P-GAT-12 target aura-state 20% (cast.rs:288-313; C++
Spell.cpp:5868-5876). Codes MATCH. Post-chain position
(after power `:5851` and loss-of-control `:5856`), no
triggered skip (`:5868` outside the `:5833` guard).

EXC-GAT-7 CLOSED by 408-GAT-7: the predicate is the
maintained `HasAuraState` flag (`Unit.h:823`; tick
`Unit.cpp:312-313`, death `:7463`), modeled post-tick
as alive-and-below. -/
def gateAuraState20 (s : SpellInfo) (target : CastTarget)
    (victim : UnitTargetInfo) : Option Nat :=
  if s.targetAuraState ≠ auraStateHealthless20 then none
  else match target with
    | .unit _ =>
        if hasHealthless20Flag victim then none
        else some failedBadTargets
    | _ => some failedBadImplicitTargets

/-- Behind computation (cast.rs:255-272; C++
`IsBehindTarget`, Unit.cpp:3025-3038): a creature whose
melee victim is the caster counts as facing it unless
incapacitated or itself casting; otherwise the PI arc
predicate input decides. The arc itself is geometry and
stays an input. -/
def isBehind (casterGuid : Nat) (victim : UnitTargetInfo) :
    Bool :=
  let incapacitated :=
    hasBit victim.flags unitFlagStunned
    || hasBit victim.flags unitFlagConfused
    || hasBit victim.flags unitFlagFleeing
    || hasBit victim.flags unitFlagPossessed
    || victim.cannotReact
  let creatureFacingCaster := victim.isCreatureRecord
    && victim.meleeVictim = some casterGuid
    && !victim.casting && !incapacitated
  !creatureFacingCaster && !victim.inArcCaster

/-- P-GAT-13 behind-only (predicate + send
cast.rs:681-720; C++ Spell.cpp:5772-5777). NEAR-EXACT:
incapacitation mask, creature-facing rule, and PI arc
(Object.h:612 default) match. A non-unit target passes
silently.

EXC-GAT-8 CLOSED by 408-GAT-8: the gate runs inside
`check_target` at two sites sharing this predicate —
the explicit-unit arm after xor/bounce
(cast.rs:1223-1240) and the (G) gate for non-explicit
modes with unit targets (cast.rs:802-831, after
loot/resurrect/pet, before the mode dispatch). The
`SendInterrupted(2)` side send (:5775) is packet OUT
of the model; Rust broadcasts it unguarded. Residual:
no immunity runs before the (G) site (those modes
evaluate none), where the oracle fails 103 first. -/
def gateBehind (caster : CasterInfo) (s : SpellInfo)
    (target : CastTarget) (victim : UnitTargetInfo) :
    Option Nat :=
  if !isFromBehindOnly s then none
  else match target with
    | .unit _ =>
        if isBehind caster.guid victim then none
        else some failedNotBehind
    | _ => none

/-! ## Target validation (`check_target`)

Rust `check_target` (cast.rs:724-1378) against C++
`CheckCast` target arms (:5576-5785, :5794-5800) and
`CheckRange` (:6936-7030). Order verbatim: spell-loot,
resurrect-corpse, pet presence, the (G) behind gate for
non-explicit modes (EXC-GAT-8 CLOSED), mode dispatch. -/

/-- Skinning skill requirement (loot.rs:1203-1210):
below skill 100 the requirement is `(level - 10) * 10`
(negative below level 10 passes), otherwise `level * 5`. -/
def skinningRequired (skill level : Nat) : Int :=
  if skill < 100 then ((level : Int) - 10) * 10
  else (level : Int) * 5

/-- Orange-attempt failure (loot.rs:133-135): the clamped
requirement beats the roll. -/
def skinningTryAgainFails (req roll : Int) : Bool :=
  max req 0 > roll

/-- `skinning_cast_error` (loot.rs:1171-1232; C++
Spell.cpp:6069-6094). Player caster on a creature with the
skinnable flag, `IsSkinnableBy`, skill requirement,
fully-looted unskinned non-critter body, then the
non-triggered orange roll. The range arm of P-GAT-15
lives in `checkSkinningTarget`. -/
def skinningCastError (ctx : GateContext)
    (caster : CasterInfo) (victim : UnitTargetInfo)
    (triggered : Bool) : Option Nat :=
  if !caster.isPlayerGuid || !caster.hasPlayerRecord
      || !ctx.skinVictimIsCreature then
    some failedBadTargets
  else if !hasBit victim.flags unitFlagSkinnable then
    some failedTargetUnskinnable
  else if !ctx.skinIsSkinnableBy then
    some failedTargetNotLooted
  else
    let req := skinningRequired ctx.skinningSkill victim.level
    if req > (ctx.skinningSkill : Int) then
      some failedLowCastlevel
    else if victim.creatureType ≠ creatureTypeCritter
        && (ctx.skinSkinned || !ctx.skinLooted) then
      some failedTargetNotLooted
    else if !triggered && ctx.skinningSkill < ctx.maxSkill
        && skinningTryAgainFails req ctx.skinTryAgainRoll
      then some failedTryAgain
    else none

/-- `pickpocket_cast_error` (loot.rs:1133-1165; C++
Spell.cpp:6188-6198). Creature record with a non-player
owner; pockets need a template id or the humanoid/undead
type. Keys on the victim only. -/
def pickpocketCastError (ctx : GateContext) : Option Nat :=
  if !ctx.pickCreatureExists then some failedBadTargets
  else if ctx.pickVictimPlayerOwnedPet then
    some failedBadTargets
  else if ctx.pickLootId = 0
      && ctx.pickCreatureType ≠ creatureTypeHumanoid
      && ctx.pickCreatureType ≠ creatureTypeUndead then
    some failedTargetNoPockets
  else none

/-- Insignia branch (cast.rs:509-521). EXC-GAT-26: any unit
target starts the cast, skipping ALL generic gates; no
C++ arm exists (Rust extension). -/
def checkInsigniaTarget (s : SpellInfo)
    (target : CastTarget) : LootArm :=
  if !hasEffect s effectSkinPlayerCorpse then .fallthrough
  else match target with
    | .unit _ => .started
    | _ => .failed failedBadTargets

/-- Pickpocket branch (cast.rs:485-501). A passing victim
falls through to the generic unit arm; there is no
in-combat gate (1.12.1). -/
def checkPickpocketTarget (ctx : GateContext) (s : SpellInfo)
    (target : CastTarget) : LootArm :=
  if !hasEffect s effectPickpocket then .fallthrough
  else match target with
    | .unit _ =>
        (match pickpocketCastError ctx with
          | some code => .failed code
          | none => .fallthrough)
    | _ => .failed failedBadTargets

/-- Skinning branch (cast.rs:448-496). A passing victim
starts the cast outright (corpses would fail the generic
alive gate).

EXC-GAT-25 CLOSED by the 409-25 fix (shape (b),
diverged counterpart): `skinDistExceeds` is the
`CheckRange` generic max (`Spell.cpp:6982-7014`) for the
rangeIndex-12 row (min 0 / max 5) — modded max + strict
bonus + ability leeway against the 3D combat distance
(`unitRangeExceeded` over `combatDist`); C++ skinning
(:6069-6094) carries no range arm of its own. The vote
stays a planted input (facing/LOS precedent).

EXC-GAT-17 CLOSED (same fix): the oracle's unit block
runs ahead of the skinning effect arm, so a death-only
skinning shape on a living victim fails
`TARGET_NOT_DEAD` non-triggered (:5593), `BAD_TARGETS`
triggered (:5706). Other shapes fall through to the
loot arm (plain-shape dead victims reach it where C++
:5706 reads 10 — residual; real 8613 is death-only). -/
def checkSkinningTarget (ctx : GateContext)
    (caster : CasterInfo) (s : SpellInfo)
    (target : CastTarget) (victim : UnitTargetInfo)
    (triggered : Bool) : LootArm :=
  if !hasEffect s effectSkinning then .fallthrough
  else match target with
    | .unit _ =>
        if !victim.positioned then .failed failedBadTargets
        else if isDeathOnlySpell s && victim.alive then
          .failed (if triggered then failedBadTargets
            else failedTargetNotDead)
        else if ctx.skinDistExceeds then
          .failed failedOutOfRange
        else match skinningCastError ctx caster victim
            triggered with
          | some code => .failed code
          | none => .started
    | _ => .failed failedBadTargets

/-- P-GAT-15 spell-loot dispatch (cast.rs:529-544):
insignia, then pickpocket, then skinning. Skinning and
pickpocket otherwise MATCH their C++ arms (see the branch
defs); EXC-GAT-25 CLOSED, GAT-26 rides here. -/
def checkSpellLootTarget (ctx : GateContext)
    (caster : CasterInfo) (s : SpellInfo)
    (target : CastTarget) (victim : UnitTargetInfo)
    (triggered : Bool) : LootArm :=
  match checkInsigniaTarget s target with
  | .fallthrough =>
      (match checkPickpocketTarget ctx s target with
        | .fallthrough =>
            checkSkinningTarget ctx caster s target victim
              triggered
        | arm => arm)
  | arm => arm

/-- P-GAT-16 resurrect corpse arm (cast.rs:615-640; C++
Spell.cpp:5907-5920). Corpse resolution and LOS MATCH.
`none` means the arm did not apply (unit/self shapes keep
the generic arms).

EXC-GAT-25 CLOSED by the 409-25 fix: the Rust-added
range arm is deleted (corpse casts carry no unit target
and no dest flag, so `CheckRange` cannot fire); the
`corpseRangePositive`/`corpseDistExceeds` inputs stay in
the context as golden-echo/driver-cross-check votes only
and are unread here. -/
def gateResurrectCorpse (ctx : GateContext) (s : SpellInfo)
    (target : CastTarget) : Option (Option Nat) :=
  if !(hasEffect s effectResurrect
      || hasEffect s effectResurrectNew) then none
  else match target with
    | .corpse _ =>
        some (if !ctx.corpseExists then
          some failedBadTargets
        else if !ignoreLineOfSight s && !ctx.corpseLosClear
          then some failedLineOfSight
        else none)
    | _ => none

/-- P-GAT-17 pet presence (cast.rs:551-578 + :639-647;
C++ Spell.cpp:5676-5708). NEAR-EXACT, including
`DONT_REPORT` for aura-triggered casts in both arms
(:5690/:5697 against :559/:569).

Divergences kept:
* EXC-GAT-27: the `GetCharm` fallback (:5686) is missing
  (D1, admitted at cast.rs:549-550). The LOS predicate
  input is read in Rust's reversed order
  `(pet, caster)`; distance class GAT-22 does not apply
  to the LOS vote itself. -/
def gatePetTarget (ctx : GateContext) (s : SpellInfo)
    (opts : CastOptions) : Option Nat :=
  if !hasTargetA s tgtUnitCasterPet then none
  else match ctx.pet with
    | none =>
        some (if opts.triggeredByAura then
          AzerothSpec.Cooldown.excGate7FailedDontReport
          else failedNoPet)
    | some _ =>
        if !ctx.petAlive then
          some (if opts.triggeredByAura then
            AzerothSpec.Cooldown.excGate7FailedDontReport
            else failedTargetsDead)
        else if !ignoreLineOfSight s && !ctx.petLosClear
          then some failedLineOfSight
        else none

/-! ## Mode dispatch (P-GAT-14) and its arms -/

/-- P-GAT-14 target mode (cast.rs:1090-1119): the first
effect with `effect ≠ NONE` supplies `implicit_target_a`,
else `UNIT_CASTER`. Mode 0 then behaves as caster-targeted.

EXC-GAT-34 CLOSED: the collapse still supplies the
caster/dest/script arms and self/non-unit targets, but a
non-caster unit target with any live explicit-unit effect
routes to the explicit-unit arm under the first such
effect's mode (`dispatchMode`, C++ `non_caster_target`,
`:5611`). U-GAT-2 (no DBC witness scan) stays named here. -/
def spellMode (s : SpellInfo) : Nat :=
  match s.effects.find? fun e => e.effect ≠ effectNone with
  | some e => e.implicitTargetA
  | none => tgtUnitCaster

/-- First live explicit-unit effect's mode, if any (the
C++ per-effect voter scope: the explicit dispatch list —
plain-`UNIT` and script-near-caster ride the arm even
though the `:5726-5748` xor loop only votes its 7-set). -/
def firstExplicitMode (s : SpellInfo) : Option Nat :=
  (s.effects.find? fun e => e.effect ≠ effectNone
    && (e.implicitTargetA = tgtUnitEnemy
      || e.implicitTargetA = tgtUnitFriend
      || e.implicitTargetA = tgtUnit
      || e.implicitTargetA = tgtUnitFriendChainHeal
      || e.implicitTargetA = tgtUnitRaid
      || e.implicitTargetA = tgtUnitRaidAndClass
      || e.implicitTargetA = tgtUnitScriptNearCaster
      || e.implicitTargetA
        = tgtLocationCasterTargetPosition
      || e.implicitTargetA = tgtUnitPartyId)).map
    fun e => e.implicitTargetA

/-- Dispatch mode (EXC-GAT-34 CLOSED, cast.rs
per-effect dispatch): the collapse, except a non-caster
unit target with a live explicit-unit effect takes the
first such effect's mode — C++ validates per-effect loops
(pet/alive `:5677-5708`, hostile/friendly `:5726-5748`)
and ranges any non-caster unit target (`CheckRange`,
`:6936-7030`), so the collapse hid those arms. -/
def dispatchMode (s : SpellInfo) (caster : CasterInfo)
    (target : CastTarget) : Nat :=
  match target with
  | .unit v =>
      if v ≠ caster.guid then
        (firstExplicitMode s).getD (spellMode s)
      else spellMode s
  | _ => spellMode s

/-- Caster-centered dispatch arm (cast.rs:835-911):
these modes start with no target check. Totalities follow
the Rust match list verbatim. -/
def casterModes : List Nat :=
  [0, 1, 27, 5, 20, 37, 18, 32, 22, 47, 48, 49, 50, 44,
    41, 43, 42, 55, 24, 7, 54, 33, 34, 56, 36, 2, 3, 4, 58,
    59, 62, 19, 63]

/-- Ground-enumeration dispatch arm (cast.rs:921-1033):
only a `Dest` target is range/LOS gated (P-GAT-18). -/
def destModes : List Nat :=
  [16, 31, 15, 30, 28, 29, 8, 17, 39]

/-- Explicit-unit dispatch arm (cast.rs:1068-1362):
`UNIT_ENEMY`, `UNIT_FRIEND`, `UNIT`, chain heal, raid,
raid-and-class, script-near-caster (38), caster-target
position (53), party (35, EXC-GAT-20 CLOSED). -/
def explicitUnitModes : List Nat :=
  [tgtUnitEnemy, tgtUnitFriend, tgtUnit, tgtUnitFriendChainHeal,
    tgtUnitRaid, tgtUnitRaidAndClass,
    tgtUnitScriptNearCaster, tgtLocationCasterTargetPosition,
    tgtUnitPartyId]

/-- Membership in a dispatch list (Rust match arms). -/
def inModes (modes : List Nat) (mode : Nat) : Bool :=
  modes.any fun x => x == mode

/-- Script-near-caster arm shape (cast.rs:1043-1059):
rowless casts fail closed (`CheckScriptTargeting`,
Spell.cpp:650-665). -/
def isScriptNearMode (mode : Nat) : Bool :=
  mode = tgtLocationScriptNearCaster
  || mode = tgtGameobjectScriptNearCaster

/-- P-GAT-18 destination arm (cast.rs dest arm; C++
`CheckRange` :7017-7023 + dest LOS :5794-5800).
EXC-GAT-24 CLOSED by the 409-24 fix: unset-dest skip
(:7017 all-nonzero), dest-min gate (:7021-7022), 3D
`IsWithinDist3d` measurement (:7019), dest LOS nonzero
condition (:5797), shared `:6995` max bonus, strict-`<`
boundary. Order verbatim (JEF-578, oracle-verbatim
LOS-first): LOS, reagents, max, min — `:5797` precedes
`CheckItems` (`:5826`) and `CheckRange` (`:5837`), so a
both-out-of-range-and-blocked (or reagent-missing-and-blocked)
dest cast fails `LINE_OF_SIGHT`.
Triggered and aura-triggered casts skip the max/min
arms with the rest of `CheckRange` (`Spell.cpp:5833-5835`,
JEF-577); the LOS arm stays unguarded (`:5797` sits
outside the skip). -/
def gateDestLos (ctx : GateContext) (caster : CasterInfo)
    (s : SpellInfo) (target : CastTarget) : Option Nat :=
  match target with
  | .dest _ _ _ =>
      if ctx.destCoordsSet && caster.isPlayerGuid
          && !ignoreLineOfSight s && !ctx.destLosClear then
        some failedLineOfSight
      else none
  | _ => none

/-- P-GAT-18 destination range arm (JEF-578 split: the LOS
conjunct above runs first in the pipeline, then reagents,
then this max/min tail). -/
def gateDest (ctx : GateContext) (_caster : CasterInfo)
    (_s : SpellInfo) (target : CastTarget) (opts : CastOptions) :
    Option Nat :=
  match target with
  | .dest _ _ _ =>
      let checkRange := !opts.triggered && !opts.triggeredByAura
      if !ctx.destCoordsSet then none
      else if checkRange && ctx.destDistExceeds then
        some failedOutOfRange
      else if checkRange && ctx.destDistBelowMin then
        some failedTooClose
      else none
  | _ => none

/-! ## Range geometry (EXC-GAT-22/23 close)

The unit range measurement behind `rangeExceeded` /
`distBelowMin` (Rust `combat_distance`, customs.rs, and
`can_reach_melee_spell_with_flat`, motion.rs; C++
`CheckRange`, Spell.cpp:6936-7026), exact `Rat` (the
`f32`-as-`Rat` convention; binary rounding is not
modeled). The verdict pipeline keeps the votes as
inputs; these defs pin the measurement. Melee-reach
and leeway readers compose `AzerothSpec.LootRights`
verbatim (P-LOT-32/33). -/

/-- Strict cast-time range bonus (`CheckRange(true)`,
`Spell.cpp:6982-6983`; Rust
`STRICT_PLAYER_RANGE_BONUS`, cast.rs:15): +1.25 for
player casters, +0 for creatures. Runs at prepare
(`Spell::prepare`, `Spell.cpp:3503` → `CheckCast(true)`). -/
def strictRangeBonus (casterIsPlayer : Bool) : Rat :=
  if casterIsPlayer then 5 / 4 else 0

/-- Landing (non-strict) range bonus (`CheckRange(false)`,
`Spell.cpp:6982-6983`; Rust `LANDING_PLAYER_RANGE_BONUS` /
`LANDING_CREATURE_RANGE_BONUS`, cast.rs): +6.25 for player
casters, +2.25 for creatures — the strict bonus plus the
+5.0 landing give, which is player-only. Runs at landing
(`Spell::cast`, `Spell.cpp:3765` → `CheckCast(false)`).
EXC-GAT-33 CLOSED by 415-GAT-33: the execution arm reuses
`unitRangeExceeded` with this bonus (Rust probes pin the
window: dist 32 player lands, dist 38 denies; dist 31
creature lands, dist 34 denies). -/
def landingRangeBonus (casterIsPlayer : Bool) : Rat :=
  if casterIsPlayer then 25 / 4 else 9 / 4

/-- 3D combat distance (`combat_distance`,
customs.rs:150; C++ `GetCombatDistance`,
`Object.cpp:1524-1532`): the 3D center distance minus
both RAW 0-arg combat reaches (`Unit.h:432`), floored
at 0. No 1.5 floor on this path (unlike
`GetCombatReachToTarget`), and no victim-absent
zeroing. The center distance enters as a plain input
(the root is not modeled). -/
def combatDist (centerDist casterRaw victimRaw : Rat) : Rat :=
  let d := centerDist - casterRaw - victimRaw
  if d < 0 then 0 else d

/-- Generic max verdict (`Spell.cpp:7008`; Rust the
generic arm, cast.rs:994-1010): the combat distance
clears the modded max plus the strict bonus plus the
ability leeway. -/
def unitRangeExceeded (combatD moddedMax bonus leeway : Rat) : Bool :=
  combatD > moddedMax + bonus + leeway

/-- Generic min verdict (`Spell.cpp:7010`; Rust the
generic arm, cast.rs:1012-1015): the RAW DBC min, no
radii, no bonus, no leeway. -/
def unitTooClose (combatD rawMin : Rat) : Bool :=
  rawMin > 0 && combatD < rawMin

/-- Flat-carrying ability-leeway reach
(`reach_between_with_leeway_ability_flat`,
motion.rs:2924; C++
`GetCombatReachToTarget(ability=true)`,
`Unit.cpp:10424-10440`): floored owner reach + victim
term + flat + base offset (`4/3`, the `f32`-as-`Rat`
convention), floored at 5.0, plus the speed-gated
ability bonus (`LootRights.leewayBonusAbility`)
after the floor. -/
def meleeSpellReach (ownerRaw victimRaw flat : Rat)
    (victimPresent playerInvolved : Bool)
    (aSpeed bSpeed : Rat) : Rat :=
  let victim := if victimPresent
    then AzerothSpec.LootRights.flooredReach victimRaw else 0
  let reach := AzerothSpec.LootRights.flooredReach ownerRaw
    + victim + flat + 4 / 3
  (if reach < 5 then 5 else reach)
    + AzerothSpec.LootRights.leewayBonusAbility
        playerInvolved aSpeed bSpeed

/-- Combat-range verdict
(`CanReachWithMeleeSpellAttack`,
`Object.cpp:1737-1750`): strict 2D-XY center distance
below the reach (melee spells ignore Z). -/
def meleeSpellInReach
    (casterPos victimPos : AzerothSpec.LootCore.Pos)
    (reach : Rat) : Bool :=
  AzerothSpec.LootRights.distSq2d casterPos victimPos
    < reach * reach

/-! ## Dest geometry (EXC-GAT-24 close)

The destination measurement behind `destDistExceeds` /
`destDistBelowMin` / `destCoordsSet` (Rust the cast.rs
dest arm; C++ `CheckRange`, Spell.cpp:7017-7023, and
`IsWithinDist3d`, Object.cpp:1578-1587), exact `Rat`
(the `f32`-as-`Rat` convention; binary rounding is not
modeled). The verdict pipeline keeps the votes as
inputs; these defs pin the measurement. Distances enter
as squared 3D center distances (no root is modeled —
the oracle compares squares verbatim). -/

/-- Unset-dest verdict (`Spell.cpp:7017`): the arm runs
only when ALL THREE dest coords are nonzero. -/
def destCoordsSet (x y z : Rat) : Bool :=
  x != 0 && y != 0 && z != 0

/-- Dest max verdict (`Spell.cpp:7019`; Rust the dest
arm): the squared 3D center distance clears the modded
max plus the shared `:6995` strict bonus (leeway reads 0
with no unit target) plus the caster bounding radius.
Strict-`<` fails equality. -/
def destRangeExceeded (distSq moddedMax bonus radius : Rat) : Bool :=
  distSq >= (moddedMax + bonus + radius)
    * (moddedMax + bonus + radius)

/-- Dest min verdict (`Spell.cpp:7021`; Rust the dest
arm): the literal `IsWithinDist3d` — inside min plus
the caster bounding radius fails (the `:7016` TODO is
kept as behavior). Equality passes (strict-`<`). -/
def destTooClose (distSq rawMin radius : Rat) : Bool :=
  rawMin > 0 && distSq < (rawMin + radius)
    * (rawMin + radius)

/-- Bounce-block scope (`Spell.cpp:5578`): an apply-aura
spell with no area-effect target. Positivity gates only
the bounce arm (`:5581`); the interrupt arms read the
bare scope. -/
def inBounceScope (s : SpellInfo) : Bool :=
  hasEffect s effectApplyAura
    && !(s.effects.any fun e =>
      isAreaEffectTarget e.implicitTargetA
        || isAreaEffectTarget e.implicitTargetB)

/-- Explicit-unit arm (cast.rs:1400-1925; C++ target block
Spell.cpp:5576-5785 plus `CheckRange` :6936-7030), the
P-GAT-14 dispatch tail. Order verbatim:

1. Mode-38 script-rows, unit required, positioned.
2. Unit LOS (MATCH trigger conditions; U-GAT-1 below).
3. Downrank miss post-LOS/pre-alive (P-GAT-19;
   EXC-GAT-11 CLOSED; C++ :5630-5635 precedes
   the :5706+ run).
4. Alive-state, creature type (EXACT,
   `checkTargetCreatureType`), positive immunity,
   faces-caster (EXACT shape).
5. Hostile/friendly xor, aura-bounced, behind-only
   (P-GAT-13; EXC-GAT-8 CLOSED; C++ :5772 after
   :5755-5766 and :5581).
6. Facing and range tail (combat face-first MATCH).

Divergences kept, each at its arm:
* EXC-GAT-18 NARROWED (stays OPEN; the full
  `:5515` port is GAT-30): friendly self skips unit
  checks per the `:5576` null guard with items next
  (ported as a named sub-item by 405-GAT-4); triggered
  null-unit shapes skip both guards (`:5515` sits
  inside the `:5498` non-triggered guard) with items
  next; every other missing-unit shape (enemy/neutral
  self, any dest/corpse/item) is a mask failure
  failing `BAD_TARGETS` (`ValidateExplicitTargetMask`,
  :5515, :6798).
* EXC-GAT-17 CLOSED by 408-GAT-17: death-only
  spells on living victims fail `TARGET_NOT_DEAD`
  non-triggered (:5593, ahead of LOS); the
  `CanTargetAliveState` (SpellEntry.h:883-889) arm
  (:5706, after LOS) fails `BAD_TARGETS` — dead
  victims of plain spells, living victims of
  triggered death-only casts — while death-only
  and allow-dead shapes pass on the dead.
* U-GAT-1: the D5 caster-source exemption equivalence
  (cast.rs:1132-1143 against SpellEntry.h:926) is claimed in
  Rust and was not verified against the loader table.
* EXC-GAT-19 CLOSED by 408-GAT-19: the immunity arm reads
  spell immunity only (`IsImmuneToSpell`, Spell.cpp:5769;
  the damage OR lives at execution, :1174, plus the
  unguarded delayed recheck, :1724, both OUT of this seam),
  runs even on self (`Unit.cpp:5604` ignores `castOnSelf`),
  and takes two-argument dispel-aware positivity
  (`isPositiveSpellFor`, SpellEntry.cpp:783-793). The bounce
  arm keeps 0-argument positivity, faithful to `:5581`
  (which reads the 0-arg `IsPositiveSpell()`,
  `SpellEntry.h:902`), unlike the `:5768` two-arg arm.
* EXC-GAT-20 CLOSED by 408-GAT-20: the explicit arms
  consult the xor proxy per the C++ explicit sets
  (enemy {6,53}, friendly {21,35,45,57,61};
  `SpellEntry.h:233-262`) with the pet/charmed positivity
  rule (`:5752-5766`, `casterPet` conjunction, probe-only:
  golden casters are never pets); faction/duel/PvP/FFA/
  targetable refinements stay named residuals, and self
  pairs pass helpful per the `non_caster_target` skip
  (`:5611`) with self-attack denied (`:3575-3576`).
* EXC-GAT-21 CLOSED by 408-GAT-21: the bounce arm reads
  the chain-rank vote UNION the spell-group powerful list
  (`HasMorePowerfulSpellActive`, Unit.cpp:10616-10626 via
  SpellMgr.cpp:620-661), fires for triggered casts too
  (`:5581` has no exemption), positivity gates only the
  bounce arm, and the shapeshift/mount interrupt arms run
  in oracle order (`:5585-5590`). The group vote and both
  interrupt votes are probe-only inputs (no golden row
  stages them).
* EXC-GAT-22 CLOSED: the generic arm reads modded max
  + the strict bonus + ability leeway against the 3D
  combat distance, min RAW (cast.rs:1322-1351); the
  measurement is modeled above, the votes stay inputs.
* EXC-GAT-23 CLOSED: combat-range spells route to
  `CanReachWithMeleeSpellAttack` with flat 1.0 + the
  RANGE-mod diff at base 5.0 (cast.rs:1295-1320);
  `meleeSpellReach`/`meleeSpellInReach` above.
The facing trigger conditions themselves (combat index any
caster, custom bit player-only, non-triggered per :5833,
by-aura per :5835, JEF-577) and the next-swing skip
(:6957-6958) MATCH. Triggered and aura-triggered casts
skip the whole range tail with the rest of `CheckRange`
(`:5833-5835`, JEF-577); the faces-caster arm above stays
unguarded (`:5780` sits outside the skip, so 54 fires
for triggered casts in both engines). -/

def checkExplicitUnit (ctx : GateContext)
    (caster : CasterInfo) (s : SpellInfo)
    (target : CastTarget) (victim : UnitTargetInfo)
    (opts : CastOptions) (mode : Nat)
    (lowlevelPending : Bool) (casterPet : Bool := false) :
    Option Nat :=
  if mode = tgtUnitScriptNearCaster && ctx.scriptRowsEmpty
    then some failedBadTargets
  else match target with
    | .unit v =>
        if !victim.positioned then some failedBadTargets
        else if !opts.triggered && victim.alive
            && isDeathOnlySpell s then
          some failedTargetNotDead
        else if !opts.triggered && v ≠ caster.guid
            && !ignoreLineOfSight s && !victim.losClear then
          some failedLineOfSight
        else if lowlevelPending then
          some failedLowlevel
        else if !canTargetAliveState s victim.alive then
          some failedBadTargets
        else if v ≠ caster.guid
            && !checkTargetCreatureType s victim then
          some (if victim.isPlayer then failedTargetIsPlayer
            else failedBadTargets)
        else if isPositiveSpellFor caster victim s
            && victim.spellImmune
          then some failedTargetAurastate
        else if v ≠ caster.guid
            && s.attributes = facesCasterAttributes
            && !victim.inArcCaster then
          some failedNotInfront
        else if (mode = tgtUnitEnemy
              || mode = tgtLocationCasterTargetPosition)
            && !isHostilePair caster.isPlayerGuid
              victim.isPlayer then
          some failedBadTargets
        else if (mode = tgtUnitFriend || mode = tgtUnitPartyId
              || mode = tgtUnitFriendChainHeal
              || mode = tgtUnitRaid
              || mode = tgtUnitRaidAndClass)
            && isHostilePair caster.isPlayerGuid
              victim.isPlayer then
          some failedBadTargets
        else if casterPet
            && !(mode = tgtUnitEnemy || mode = tgtUnitFriend
              || mode = tgtUnitPartyId
              || mode = tgtUnitFriendChainHeal
              || mode = tgtUnitRaid || mode = tgtUnitRaidAndClass
              || mode = tgtLocationCasterTargetPosition)
            && !hasEffect s effectDispel
            && (s.isPositive
              == isHostilePair caster.isPlayerGuid
                victim.isPlayer) then
          some failedBadTargets
        else if s.isPositive && inBounceScope s
            && (victim.chainHigherHeld
              || victim.groupHigherHeld) then
          some failedAuraBounced
        else if inBounceScope s
            && hasBit s.auraInterruptFlags
              auraInterruptShapeshiftingCancels
            && victim.shapeshifted then
          some failedBadTargets
        else if inBounceScope s
            && hasBit s.auraInterruptFlags
              auraInterruptMountCancels
            && victim.mounted then
          some failedBadTargets
        else if (gateBehind caster s target victim).isSome then
          some failedNotBehind
        else match gateReagents ctx.spellTable caster s target victim opts with
          | some code => some code
          | none =>
              let nextSwing := hasBit s.attributes attrOnNextSwing
                || hasBit s.attributes attrOnNextSwingNoDamage
              let checkRange := !opts.triggered
                && !opts.triggeredByAura
              let needFace := checkRange
                && (s.rangeIndex = spellRangeIdxCombat
                  || (caster.isPlayerGuid
                    && hasBit s.custom customFaceTarget))
              if !nextSwing && v ≠ caster.guid
                  && s.rangeIndex = spellRangeIdxCombat
                  && needFace && !victim.casterFacingVictim then
                some failedUnitNotInfront
              else if !nextSwing && checkRange
                  && victim.rangeExceeded then
                some failedOutOfRange
              else if !nextSwing && checkRange
                  && v ≠ caster.guid
                  && s.rangeMinPositive
                  && victim.distBelowMin then
                some failedTooClose
              else if !nextSwing && v ≠ caster.guid
                  && s.rangeIndex ≠ spellRangeIdxCombat
                  && needFace && !victim.casterFacingVictim then
                some failedUnitNotInfront
              else none
    | .selfCast =>
        -- Null-unit skip (GAT-18 sub-item): a self cast with a
        -- friendly explicit-unit mode skips unit checks per
        -- `Spell.cpp:5576`, running items next. Triggered
        -- self casts skip both guards (`:5515` inside
        -- `:5498`); any other missing-unit shape is a mask
        -- failure (`BAD_TARGETS`, `:5515`, `:6798`).
        if opts.triggered then
          match gateReagents ctx.spellTable caster s target victim opts with
          | some code => some code
          | none => none
        else if mode = tgtUnitFriend || mode = tgtUnitPartyId
            || mode = tgtUnitFriendChainHeal || mode = tgtUnitRaid
            || mode = tgtUnitRaidAndClass then
          match gateReagents ctx.spellTable caster s target victim opts with
          | some code => some code
          | none => none
        else some failedBadTargets
    | _ =>
        if opts.triggered then
          match gateReagents ctx.spellTable caster s target victim opts with
          | some code => some code
          | none => none
        else some failedBadTargets

/-- Whole target validation (Rust `check_target`,
cast.rs:996-1942): spell-loot, resurrect corpse, pet,
the (G) behind gate for non-explicit modes
(EXC-GAT-8 CLOSED), mode dispatch. An unlisted mode
fails `failedUnknown`. The downrank-miss flag threads
into the explicit-unit arm only (EXC-GAT-11 CLOSED). -/
def checkTarget (ctx : GateContext) (caster : CasterInfo)
    (s : SpellInfo) (target : CastTarget)
    (victim : UnitTargetInfo) (opts : CastOptions)
    (lowlevelPending : Bool) : Option Nat :=
  match checkSpellLootTarget ctx caster s target victim
      opts.triggered with
  | .started =>
      -- Reagents before the loot pass (round-trip: the
      -- skinning/insignia arms return Started outright).
      match gateReagents ctx.spellTable caster s target victim opts with
      | some code => some code
      | none => none
  | .failed code => some code
  | .fallthrough =>
      match gateResurrectCorpse ctx s target with
      | some arm =>
          match arm with
          | some code => some code
          | none =>
              -- Reagents before the resurrect pass
              -- (round-trip: same unconditional-items rule).
              match gateReagents ctx.spellTable caster s target victim opts with
              | some code => some code
              | none => none
      | none =>
          match gatePetTarget ctx s opts with
          | some code => some code
          | none =>
              let mode := dispatchMode s caster target
              if !inModes explicitUnitModes mode
                  && (gateBehind caster s target victim).isSome then
                some failedNotBehind
              else if inModes casterModes mode then
                gateReagents ctx.spellTable caster s target victim opts
              else if inModes destModes mode then
                match gateDestLos ctx caster s target with
                | some code => some code
                | none =>
                    match gateReagents ctx.spellTable caster s target victim opts with
                    | some code => some code
                    | none => gateDest ctx caster s target opts
              else if isScriptNearMode mode then
                if ctx.scriptRowsEmpty then
                  some failedBadTargets
                else gateReagents ctx.spellTable caster s target victim opts
              else if inModes explicitUnitModes mode then
                checkExplicitUnit ctx caster s target victim
                  opts mode lowlevelPending
              else
                match gateReagents ctx.spellTable caster s target victim opts with
                | some code => some code
                | none => some failedUnknown

/-! ## Post-target gates (P-GAT-20..P-GAT-21) -/

/-- Script dispatch table (check_cast.rs:15-43): the 15
`script_name` arms routed to `OnCheckCast` helpers. The
helper bodies stay OUT (handler arms); only the dispatch
shape and the verdict input are pinned (P-GAT-20). -/
def scriptCheckCastNames : List String :=
  ["spell_paladin_holy_shock", "spell_warlock_conflagrate",
    "spell_warlock_life_tap",
    "spell_warlock_create_healthstone",
    "spell_warlock_ritual_of_summoning",
    "spell_hunter_mongoose_bite",
    "spell_hunter_counterattack", "spell_druid_swiftmend",
    "spell_heavy_armor_kit",
    "spell_reindeer_transformation", "spell_bag_of_gold",
    "spell_kodo_kombobulator", "spell_melodius_rapture",
    "spell_purify_and_place_food",
    "spell_summon_black_qiraji_battle_tank"]

/-- P-GAT-20 script hook (cast.rs:304-306 into
check_cast.rs:9-45; C++ `OnCheckCast`, Spell.cpp:6568-6569).
MATCH at the end of the checks; the script bodies are OUT
and arrive as `GateContext.scriptVerdict` evaluated on the
resolved spell. The battleground gate runs ahead of it
(EXC-GAT-28 CLOSED). -/
def gateScriptHook (ctx : GateContext) : Option Nat :=
  ctx.scriptVerdict

/-- Shredder team index (bg_av.rs:1931-1936):
A2 (21565) to 0, H2 (21544) to 1, else no AV gate. -/
def avTeamIndex (spellId : Nat) : Option Nat :=
  if spellId = spellSummonShredderA2 then some 0
  else if spellId = spellSummonShredderH2 then some 1
  else none

/-- AV allow test (bg_av.rs:1937-1955; C++
BattleGroundAV.cpp:1688-1710 per JEF-400): non-shredder
spells and non-player casters pass; a recorded owner whose
pet is still a shredder blocks. Order matches Rust:
team pick, player test, owner/pet test. -/
def avAllowed (ctx : GateContext) (caster : CasterInfo)
    (spellId : Nat) : Bool :=
  match avTeamIndex spellId with
  | none => true
  | some team =>
      if !caster.isPlayerGuid then true
      else
        let owner := listGetD ctx.avOwners team 0
        !(owner ≠ 0
          && (listGetD ctx.avOwnerPetEntries team none
            = some npcShredderH2
            || listGetD ctx.avOwnerPetEntries team none
              = some npcShredderA2))

/-- Owner stamped by an allowed shredder check
(bg_av.rs:1952-1954): the caster becomes the team owner
even though the verdict is allow. The stamp is the only
state write in the gate chain; `gateBattleground` reads
only the verdict. `none` = not a shredder spell. -/
def avStampedOwner (caster : CasterInfo) (spellId : Nat) :
    Option Nat :=
  (avTeamIndex spellId).map fun _ => caster.guid

/-- P-GAT-21 battleground override (cast.rs BG arm;
C++ `bg->CheckSpellCast` Spell.cpp:5840-5846 +
BattleGroundAV.cpp:1688-1710). EXACT (EXC-GAT-28
CLOSED): shredder-owner logic MATCH (`avAllowed`),
skips triggered and by-aura casts (:5833-5836),
mid-chain after targets/range before power (:5840),
and the `match` is the exhaustive virtual dispatch
(`BattleGround.h:90`): only AV overrides the hook, so
the `false` arm allows exactly like the C++ base. A
blocked shredder summon fails `failedSpellUnavailable`
(99). Position against power is golden-vacuous (the
gate's rows are cost-0/reagentless) but pinned here in
written order. -/
def gateBattleground (ctx : GateContext)
    (caster : CasterInfo) (s : SpellInfo)
    (opts : CastOptions) : Option Nat :=
  if opts.triggered || opts.triggeredByAura then none
  else match ctx.inAlteracBG with
    | true =>
        if !avAllowed ctx caster s.id then
          some failedSpellUnavailable
        else none
    | false => none

/-! ## Composed pipeline -/

/-- Outcome of the gates past the slot check, all reading
the resolved (post-downrank) spell row. First failure
wins; `none` starts the cast. Helper for `checkCast`. The
store threads through for call-shape stability; the tail
consumes it nowhere since the spell-CD arm moved to
`checkCast` (EXC-GAT-2 CLOSED). The downrank-miss flag
threads into `checkTarget` (EXC-GAT-11 CLOSED: the miss
fires in-block, post-LOS/pre-alive). -/
def gatesAfterSlot (ctx : GateContext) (caster : CasterInfo)
    (s : SpellInfo) (target : CastTarget)
    (victim : UnitTargetInfo) (opts : CastOptions)
    (now : Nat) (_store : Store) (lowlevelPending : Bool) :
    Option Nat :=
  match gateGcd caster s opts now with
  | some code => some code
  | none =>
  match gateShapeshift caster s opts with
  | some code => some code
  | none =>
  match checkTarget ctx caster s target victim opts
      lowlevelPending with
  | some code => some code
  | none =>
  match gateBattleground ctx caster s opts with
  | some code => some code
  | none =>
  match gatePower caster s opts with
  | some code => some code
  | none =>
  match gateLossOfControl caster s opts with
  | some code => some code
  | none =>
  match gateAuraState20 s target victim with
  | some code => some code
  | none =>
  match gateCombo caster s target opts with
  | some code => some code
  | none => gateScriptHook ctx

/-- Composed cast gate chain (Rust `cast_spell`,
verdict half; C++ `prepare` :3458-3550 +
`CheckCast` :5472-6573). Order verbatim:
P-GAT-1, 4, 5 (resolve), 6, 7-spellCD, 2, 7-GCD, 8,
target body (15, 16, 17, 13-(G) pre-dispatch, 14 with
10-inside and 13-in-block post-xor/bounce, 19-in-block,
and 18), 21, 9, 3, 12, 11, 20. First failure wins;
`started` means execution begins (OUT).

Precedence exceptions (kept ones, none smoothed):
* EXC-GAT-2 CLOSED by 405-GAT-2: slot, spell-cooldown
  arm, dead, GCD arm, matching C++ order spellCD-dead-GCD
  (:5481-5502). Known-before-dead absorbed with the move,
  matching the handler (SpellHandler.cpp:299-306 runs
  before `prepare`/`CheckCast`).
* EXC-GAT-4 CLOSED by 405-GAT-4: targets (with reagents
  between the target arms and the range tail, :5828 after
  :5576-5800 and before :5837), then power (:5851),
  control (:5856), combo (inside :5851 at :7108), matching
  C++ order targets-items-range-power-control.
  EXC-GAT-1/3 CLOSED by 405-C1: control runs post-power
  and skips triggered casts, riding with power post-target.
  Null-unit friendly-self skip absorbed as a named GAT-18
  sub-item (EXC-GAT-18 narrowed, stays OPEN for the
  mask-failure half with JEF-408).
* EXC-GAT-11 CLOSED by 405-GAT-11: the downrank miss
  fires in-block post-LOS/pre-alive, matching
  C++ :5630-5635 before the :5706+ run.
* EXC-GAT-7 CLOSED by 408-GAT-7: the aura-state gate
  reads the maintained flag and runs post-chain after
  power and loss-of-control, matching C++ :5868-5876
  after :5851/:5856.
* EXC-GAT-8 CLOSED by 408-GAT-8: the behind gate runs
  inside `check_target` — the explicit-unit arm after
  xor/bounce plus the (G) gate for non-explicit modes
  with unit targets — matching C++ :5772-5777 after
  :5755-5770; the `SendInterrupted(2)` broadcast is
  packet OUT (Rust sends it unguarded).
* EXC-GAT-30, EXC-GAT-31, EXC-GAT-32: C++ state, effect,
  and aura arms with
  no Rust counterpart anywhere in this pipeline (cheat,
  sitting, combat, mask, stealth, indoors, aura-state,
  moving, Loatheb, pets, levels, taxi, tapped, GO, zone,
  mount, possessed; taming, leech, charge, lockpick,
  summons, teleports, duel, dispel; charm, mounted,
  disarm, stalked, trade) are named here at the one
  definition that would hold them.
* EXC-GAT-33 CLOSED by 415-GAT-33: the strict=`false`
  landing re-check landed in execution (`execute_cast`;
  C++ re-checks at cast, Spell.cpp:3765 → `CheckCast(false)`).
  `checkCast` stays the prepare-only check — the landing arm
  is pinned by `landingRangeBonus` plus Rust probes. -/
def checkCast (ctx : GateContext) (caster : CasterInfo)
    (requested : Option SpellInfo) (target : CastTarget)
    (victim : UnitTargetInfo) (opts : CastOptions)
    (now : Nat) (store : Store) : CheckVerdict :=
  match requested with
  | none => .unknownSpell
  | some r =>
      match gateKnownSpell caster r opts with
      | some _ => .unknownSpell
      | none =>
          match gateSelfNegative caster r target victim opts with
          | some code => .failed code
          | none =>
          let (s, lowlevelPending) := resolveDownrank ctx
            caster opts target victim.level r
          match gateCastSlot caster opts with
          | some code => .failed code
          | none =>
          match gateSpellCooldown caster s opts now store with
          | some code => .failed code
          | none =>
          match gateDeadCaster caster s opts with
          | some code => .failed code
          | none =>
              match gatesAfterSlot ctx caster s target victim
                  opts now store lowlevelPending with
              | some code => .failed code
              | none => .started

end AzerothSpec.Gate










