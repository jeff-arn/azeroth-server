/-
Spell bonus coefficients, entry-side core — Lean 4 model
(JEF-332, slice 2).

Family (JEF-425 verdict): shared atoms + 3 families. This
file is the entry-side pure math: cast-time and duration
sources, the bonus cast-time derivation with the direct /
periodic split, the default coefficient, aura max ticks,
and the level penalty, plus the atoms the other families
share (spell-mod composition, school mask, truncating
casts). `AzerothSpec.BonusCombine` (Done/Taken combines and
the custom-coefficient dispatch) and
`AzerothSpec.ProcChance` (proc chance ladders) import this
file.

Pins: `agent-docs/spec-mapping.md` (P-COE-1..14 here, plus the
P-COE-26/27/28 atoms). VMaNGOS C++ is Tier 1 truth;
definitions model the RUST behavior branch-for-branch, and
divergences stay named exceptions at the exact definitions
they touch.

Rust sources: `vmangos-rs/crates/mangos-spells/src/
entry.rs`, `vmangos-rs/crates/mangos-spells/src/
defines.rs`, `vmangos-rs/crates/mangos-map/src/spells/
cooldown.rs` (spell-mod gate), `vmangos-rs/crates/
mangos-world-data/src/spell_template.rs` (loader columns).
C++ oracle: `vmangos/src/game/Spells/SpellEntry.cpp`,
`Spells/SpellEntry.h`, `game/Objects/SpellCaster.cpp`,
`Spells/SpellMgr.cpp` (exact lines per definition).

Idealizations: `u32`/`u64` are unbounded `Nat` — the only
modeled wraps are the ones that are the behavior (the
`u16` tick cast, the EXC-COE-1 `uint32` contrast); `i32`
is `Int`; `f32` is exact `Rat` with exact decimal
constants (`0.95 = 19/20`, `0.0375 = 3/80`); float-to-int
casts truncate toward zero. DBC aux rows (cast-time row,
duration column) and spell-mod sums are explicit inputs
(extraction layer). `effects` lists carry the 3 effect
slots in slot order; amplitudes are post-load-default
values (0 -> 5000 at load on both sides). Stack and
amplitude magnitudes stay below `2^31`. Damage amounts,
RNG draws, and proc gating stay out (JEF-425 scope).
-/

namespace AzerothSpec.CoeffCore

/-- `effect::SCHOOL_DAMAGE` (Rust `defines.rs:27`). -/
def effectSchoolDamage : Nat := 2

/-- `effect::APPLY_AURA` (Rust `defines.rs:34`). -/
def effectApplyAura : Nat := 6

/-- `effect::ENVIRONMENTAL_DAMAGE` (Rust `defines.rs:30`). -/
def effectEnvironmentalDamage : Nat := 7

/-- `effect::POWER_DRAIN` (Rust `defines.rs:31`). -/
def effectPowerDrain : Nat := 8

/-- `effect::HEALTH_LEECH` (Rust `defines.rs:32`). -/
def effectHealthLeech : Nat := 9

/-- `effect::HEAL` (Rust `defines.rs:35`). -/
def effectHeal : Nat := 10

/-- `effect::POWER_BURN` (Rust `defines.rs:33`). -/
def effectPowerBurn : Nat := 62

/-- `aura::PERIODIC_DAMAGE` (Rust `defines.rs:89`). -/
def auraPeriodicDamage : Nat := 3

/-- `aura::DUMMY` (Rust `defines.rs:110`). -/
def auraDummy : Nat := 4

/-- `aura::MOD_CONFUSE` (Rust `defines.rs:103`). -/
def auraModConfuse : Nat := 5

/-- `aura::PERIODIC_HEAL` (Rust `defines.rs:109`). -/
def auraPeriodicHeal : Nat := 8

/-- `aura::MOD_STUN` (Rust `defines.rs:136`). -/
def auraModStun : Nat := 12

/-- `aura::MOD_ROOT` (Rust `defines.rs:186`). -/
def auraModRoot : Nat := 26

/-- `aura::MOD_DECREASE_SPEED` (Rust `defines.rs:193`). -/
def auraModDecreaseSpeed : Nat := 33

/-- `aura::PERIODIC_LEECH` (Rust `defines.rs:111`). -/
def auraPeriodicLeech : Nat := 53

/-- `aura::PERIODIC_HEALTH_FUNNEL` (Rust `defines.rs:171`):
the fourth apply-time snapshot aura (P-COE-35 routing in
`AzerothSpec.BonusCombine`). -/
def auraPeriodicHealthFunnel : Nat := 62

/-- `aura::MOD_INCREASE_SWIM_SPEED` (Rust `defines.rs:195`;
C++ `SPELL_AURA_MOD_INCREASE_SWIM_SPEED`,
`SpellAuraDefines.h:196`). P-COE-36. -/
def auraModIncreaseSwimSpeed : Nat := 58

/-- `dmg_class::NONE` (Rust `defines.rs:532`; C++
`SPELL_DAMAGE_CLASS_NONE`, `SpellDefines.h:188`). P-COE-21. -/
def dmgClassNone : Nat := 0

/-- `dmg_class::MAGIC` (Rust `defines.rs:533`). P-COE-21. -/
def dmgClassMagic : Nat := 1

/-- `dmg_class::MELEE` (Rust `defines.rs:534`). P-COE-21. -/
def dmgClassMelee : Nat := 2

/-- `dmg_class::RANGED` (Rust `defines.rs:535`). P-COE-21. -/
def dmgClassRanged : Nat := 3

/-- Mage spell family (Rust literal 3 at `damage.rs:157`;
C++ `SPELLFAMILY_MAGE`, `DBCEnums.h:197`). P-COE-21. -/
def familyMage : Nat := 3

/-- Paladin spell family (Rust `entry.rs:514`; C++
`SPELLFAMILY_PALADIN`, `DBCEnums.h:204`). P-COE-21. -/
def familyPaladin : Nat := 10

/-- Shaman spell family (Rust `entry.rs:515`; C++
`SPELLFAMILY_SHAMAN`, `DBCEnums.h:205`). P-COE-21. -/
def familyShaman : Nat := 11

/-- `SPELL_ATTR_PASSIVE` (Rust literal `0x40` at
`damage.rs:772`; C++ `SpellCaster.cpp:1194`). P-COE-22. -/
def attrPassive : Nat := 0x40

/-- Channeled attribute-ex bits `0x04 | 0x40` (Rust
`entry.rs:884-886`; C++ `SpellEntry.h:956` with
`SpellDefines.h:819,823`). P-COE-27. -/
def channeledMask : Nat := 0x0000_0044

/-- Ignore-caster-modifiers attribute-ex3 bit
`0x20000000` (Rust `damage.rs:152,789`,
`cooldown.rs:574`; C++ `SPELL_ATTR_EX3_IGNORE_CASTER_
MODIFIERS`, `SpellDefines.h:925`). P-COE-22. -/
def attrEx3IgnoreCasterModifiers : Nat := 0x2000_0000

/-- Ignore-taken-modifiers attribute-ex4 bit `0x100`
(Rust `damage.rs:260,312`; C++ `SPELL_ATTR_EX4_IGNORE_
DAMAGE_TAKEN_MODIFIERS`, `SpellDefines.h:941`). P-COE-22. -/
def attrEx4IgnoreTaken : Nat := 0x0000_0100

/-- Fixed-damage custom flag `0x10` (Rust
`damage.rs:136,771`; C++ `SPELL_CUSTOM_FIXED_DAMAGE`,
`SpellDefines.h:953`). P-COE-22. -/
def customFixedDamage : Nat := 0x10

/-- `spellmod::DAMAGE` op id (Rust `defines.rs:369`). -/
def spellmodDamage : Nat := 0

/-- `spellmod::CHANCE_OF_SUCCESS` op id (Rust
`defines.rs:386`); the proc-chance sandwich op. -/
def spellmodChanceOfSuccess : Nat := 18

/-- `spellmod::EFFECT_PAST_FIRST` op id (Rust
`defines.rs:400`); the chain-multiplier mod, which enters
the coefficient seam as the modded multiplier input. -/
def spellmodEffectPastFirst : Nat := 20

/-- `spellmod::DOT` op id (Rust `defines.rs:403`). -/
def spellmodDot : Nat := 22

/-- `spellmod::SPELL_BONUS_DAMAGE` op id (Rust
`defines.rs:405`); the x100 coefficient sandwich op. -/
def spellmodSpellBonusDamage : Nat := 24

/-- Bit test on the unbounded-`Nat` flag words. -/
def bitTest (flags mask : Nat) : Bool :=
  flags &&& mask != 0

/-- One effect slot, restricted to the fields the
coefficient math reads (Rust `SpellEffectData`,
`entry.rs:22-65`; loader columns stride by group,
`spell_template.rs:88-113`). `amplitude` is the stored
value after the load-time periodic 0 -> 5000 default
(`spell_template.rs:117-121`; C++ `SpellMgr.cpp:3807-
3808`). -/
structure SpellEffectLite where
  /-- `Effect[]` (column `62 + i`). -/
  effect : Nat
  /-- `EffectBonusCoefficient[]` (column `80 + i`). -/
  bonusCoefficient : Rat
  /-- `EffectImplicitTargetA[]` (column `86 + i`). -/
  implicitTargetA : Nat
  /-- `EffectImplicitTargetB[]` (column `89 + i`). -/
  implicitTargetB : Nat
  /-- `EffectApplyAuraName[]` (column `95 + i`). -/
  applyAuraName : Nat
  /-- `EffectAmplitude[]` (column `98 + i`), post-default. -/
  amplitude : Nat
  /-- `DmgMultiplier[]` (column `143 + i`). -/
  dmgMultiplier : Rat
deriving DecidableEq

/-- A spell entry restricted to the fields this seam reads
(Rust `SpellEntry`, `entry.rs:70-181`). Flag words are
unbounded `Nat` (the `u64` family-flags word included);
bit tests are `bitTest`. -/
structure CoeffSpell where
  id : Nat
  school : Nat
  attributes : Nat
  attributesEx : Nat
  attributesEx3 : Nat
  attributesEx4 : Nat
  baseLevel : Nat
  spellLevel : Nat
  procChance : Nat
  spellIconId : Nat
  spellFamilyName : Nat
  spellFamilyFlags : Nat
  dmgClass : Nat
  custom : Nat
  effects : List SpellEffectLite
deriving DecidableEq

/-- The zero effect slot (Rust `SpellEffectData` default).
The loader always fills 3 slots and every Rust call site
indexes `0..3`, so an out-of-range read here is off the
Rust call graph. -/
def zeroEffect : SpellEffectLite :=
  { effect := 0, bonusCoefficient := 0, implicitTargetA := 0,
    implicitTargetB := 0, applyAuraName := 0, amplitude := 0,
    dmgMultiplier := 0 }

/-- Effect slot by index (Rust `effects[i]`). -/
def effectAt (s : CoeffSpell) (i : Nat) : SpellEffectLite :=
  (s.effects.drop i).head?.getD zeroEffect

/-- One `SpellCastTimes.dbc` row (Rust `CastTimeEntry`,
`entry.rs:251-255`). -/
structure CastTimeRow where
  castTime : Int
  castTimePerLevel : Int
  minCastTime : Int
deriving DecidableEq

/-- Floor of a rational (same definition as in
`AzerothSpec.Xp`; the denominator is always positive). -/
def ratFloor (q : Rat) : Int :=
  q.num / (q.den : Int)

/-- Truncation toward zero: the Rust `as` / C++ float-to-int
cast. -/
def ratTrunc (q : Rat) : Int :=
  if q ≥ 0 then ratFloor q else -ratFloor (-q)

/-- The Rust `as u32` float cast: truncate, saturate at 0,
no upper clamp (unbounded `Nat` idealization). -/
def truncRatToNat (q : Rat) : Nat :=
  (ratTrunc q).toNat

/-- P-COE-2 bonus cast-time clamp `[1500, 7000]` (Rust
`entry.rs:410`; C++ `SpellEntry.cpp:518-521`). -/
def clampBonusCastTime (t : Nat) : Nat :=
  max 1500 (min 7000 t)

/-- Collected spell-mod sums for one op (same shape as
`AzerothSpec.Combat.ModSums`): `total_flat`/`total_pct`
at the end of the `apply_spell_mod` holder scan (Rust
`cooldown.rs:564-680`). The scan stays caller-side. -/
structure ModSums where
  totalFlat : Int
  totalPct : Int
deriving DecidableEq

/-- Spell-mod composition (Rust `spell_mod_apply`,
`entry.rs:743-745`): `base + ((base + flat) * pct / 100 +
flat)`, exact over `Rat`. -/
def spellModApply (base : Rat) (flat pct : Int) : Rat :=
  base + ((base + (flat : Rat)) * (pct : Rat) / 100 +
    (flat : Rat))

/-- Spell-mod subject kinds (`Unit::GetSpellModOwner`,
`Unit.cpp:9067-9082`; Rust `spell_mod_owner`,
`cooldown.rs`): players read their own mods; pets and
totems read their player owner's; plain creatures and
temp summons read none. -/
inductive ModSubject where
  | player
  | pet
  | totem
  | creature
  | summon
deriving DecidableEq, Repr

/-- Whether the subject reads (owner-resolved) mods. -/
def subjectReadsMods : ModSubject → Bool
  | .player | .pet | .totem => true
  | .creature | .summon => false

/-- Legacy playerhood bool to subject kind, for fixtures
that only know player vs plain creature. -/
def modSubjectOfPlayer : Bool → ModSubject
  | true => .player
  | false => .creature

/-- One modded value with the owner-resolved gate of
`apply_spell_mod` (Rust `cooldown.rs`): a subject that
reads no mods, or a spell with the
ignore-caster-modifiers bit, gets the base value back.
EXC-COE-8 CLOSED: C++ reaches the mod through
`GetSpellModOwner()` (`Unit.cpp:9067-9082`), which
resolves pet and totem casters to their player owner, and
Rust now resolves the same way before the gate, so
pet-cast spells take the owner's SPELL_BONUS_DAMAGE and
CHANCE_OF_SUCCESS mods. -/
def moddedValue (subject : ModSubject)
    (ignoresCasterMods : Bool) (mods : ModSums)
    (base : Rat) : Rat :=
  if subjectReadsMods subject && !ignoresCasterMods then
    spellModApply base mods.totalFlat mods.totalPct
  else base

/-- Whether the spell carries the
ignore-caster-modifiers bit. -/
def ignoresCasterModifiers (s : CoeffSpell) : Bool :=
  bitTest s.attributesEx3 attrEx3IgnoreCasterModifiers

/-- School mask `1 << school` (Rust `damage.rs:161`; C++
`GetSchoolMask`, `SpellDefines.h:754`). P-COE-28.
EXC-COE-9: this is the PROTO mask on every Rust read
(`damage.rs:265,336,877`); C++ reads the live cast's
`m_spellSchoolMask` instead for the Taken percent arm
(`Unit.cpp:5349,5353`) and for both melee-Taken arms
(`Unit.cpp:5855,5869,5884`). The two are usually equal;
the aura sums that consume this mask are extraction
inputs, so the divergence surface is the mask value the
extraction feeds. -/
def schoolMask (school : Nat) : Nat :=
  2 ^ school

/-- P-COE-27 channeled test: either channeled
attribute-ex bit set (Rust `is_channeled`,
`entry.rs:884-886`). -/
def isChanneled (s : CoeffSpell) : Bool :=
  bitTest s.attributesEx channeledMask

/-- Duration in ms from the `SpellDuration` column 0
(Rust `duration_ms`, `entry.rs:286-292`; C++
`GetDuration`, `SpellEntry.cpp:704-710`): a missing row
is 0, `-1` (infinite) stays `-1`, anything else is the
absolute value. -/
def durationMsOf (column : Option Int) : Int :=
  match column with
  | none => 0
  | some d => if d = -1 then -1 else (d.natAbs : Int)

/-- P-COE-1 cast-time source (Rust `cast_time_ms`,
`entry.rs:322-324`; C++ `GetCastTime(nullptr, nullptr)`,
`SpellEntry.cpp:454-512` with the spell-dependent arms
skipped and the rank term 0): a missing row is 0, else
`castTime + perLevel * (-baseLevel)` floored at
`minCastTime` and read as unsigned. The same Rust
function feeds the cast timers (`AzerothSpec.Cast.
dbcCastTime`, pin CS-1); the two kept timer-seam
divergences ride along here: EXC-TMR-10 (the C++
ranged-slot `+500` at `SpellEntry.cpp:508-509` has no
Rust counterpart, so a ranged-slot spell takes a smaller
bonus cast time in Rust) and EXC-TMR-12 (rank 0 in the
per-level term). -/
def castTimeMs (row : Option CastTimeRow) (baseLevel :
    Nat) : Nat :=
  match row with
  | none => 0
  | some r =>
      (max (r.castTime +
        r.castTimePerLevel * (-(baseLevel : Int)))
        r.minCastTime).toNat

/-- P-COE-5 area-effect target set, exact (Rust
`is_area_effect_target`, `entry.rs:357-362`; C++
`IsAreaEffectTarget`, `SpellEntry.h:374-398` with the
`SpellDefines.h` numeric values). Same set as
`AzerothSpec.Combat.isAreaEffectTarget` (CBT-7). -/
def isAreaEffectTarget (target : Nat) : Bool :=
  [7, 8, 15, 16, 20, 24, 28, 30, 31, 33, 34, 37, 52, 56,
    61].contains target

/-- P-COE-6 direct-damage effect set (Rust
`entry.rs:423-428`; C++ `SpellEntry.cpp:539-546`). -/
def isDirectDamageEffect (effect : Nat) : Bool :=
  effect == effectSchoolDamage ||
  effect == effectPowerDrain ||
  effect == effectHealthLeech ||
  effect == effectEnvironmentalDamage ||
  effect == effectPowerBurn ||
  effect == effectHeal

/-- The three periodic aura names the tick and over-time
scans key on (Rust `entry.rs:378-382,430-432`). -/
def isPeriodicAuraName (aura : Nat) : Bool :=
  aura == auraPeriodicDamage ||
  aura == auraPeriodicHeal ||
  aura == auraPeriodicLeech

/-- Whether any effect is direct damage (the Rust
`direct_damage` flag, `entry.rs:416-428`). -/
def hasDirectDamageEffect (s : CoeffSpell) : Bool :=
  s.effects.any fun e => isDirectDamageEffect e.effect

/-- Whether any effect is SCHOOL_DAMAGE (the melee-Taken
weapon-based test, `damage.rs:351-355`). -/
def hasSchoolDamageEffect (s : CoeffSpell) : Bool :=
  s.effects.any fun e => e.effect == effectSchoolDamage

/-- Whether any effect targets an area, slot A or B
(Rust `entry.rs:417-420`; C++ `SpellEntry.cpp:531-
533`). -/
def areaEffect (s : CoeffSpell) : Bool :=
  s.effects.any fun e =>
    isAreaEffectTarget e.implicitTargetA ||
    isAreaEffectTarget e.implicitTargetB

/-- Whether any effect leeches: HEALTH_LEECH, or
APPLY_AURA of PERIODIC_LEECH (Rust `entry.rs:462-466`;
C++ `SpellEntry.cpp:603-610`, first match only). -/
def hasLeechEffect (s : CoeffSpell) : Bool :=
  s.effects.any fun e =>
    e.effect == effectHealthLeech ||
    (e.effect == effectApplyAura &&
      e.applyAuraName == auraPeriodicLeech)

/-- P-COE-7 periodic over-time: the spell duration when
some effect applies a periodic aura and the duration is
nonzero, else 0 (Rust `entry.rs:430-437`; C++
`SpellEntry.cpp:550-555`). The Rust loop re-reads the
same duration on every match, so last-match and
any-match agree; an infinite (`-1`) duration lands here
as `-1` and fails the split's `> 0` guard on both sides. -/
def overTimeMs (s : CoeffSpell) (durationMs : Int) : Int :=
  if durationMs != 0 && s.effects.any fun e =>
      e.effect == effectApplyAura &&
        isPeriodicAuraName e.applyAuraName
  then durationMs else 0

/-- P-COE-8 per-effect penalty weight: DUMMY and
MOD_DECREASE_SPEED count 1, MOD_CONFUSE / MOD_STUN /
MOD_ROOT count 2, only on APPLY_AURA effects (Rust
`entry.rs:438-442`; C++ `SpellEntry.cpp:557-568`). -/
def penaltyOfEffect (e : SpellEffectLite) : Nat :=
  if e.effect == effectApplyAura then
    if e.applyAuraName == auraDummy ||
        e.applyAuraName == auraModDecreaseSpeed then 1
    else if e.applyAuraName == auraModConfuse ||
        e.applyAuraName == auraModStun ||
        e.applyAuraName == auraModRoot then 2
    else 0
  else 0

/-- P-COE-8 total penalty count over the effect
slots. -/
def penaltyEffectCount (s : CoeffSpell) : Nat :=
  s.effects.foldl (fun acc e => acc + penaltyOfEffect e) 0

/-- P-COE-9 portion to over-time:
`(over / 15000) / ((over / 15000) + (original / 3500))`
(Rust `entry.rs:449-450`; C++ `SpellEntry.cpp:588`),
exact over `Rat`. -/
def ptOt (overTime : Int) (originalCastTime : Nat) : Rat :=
  let o : Rat := (overTime : Rat) / 15000
  o / (o + (originalCastTime : Rat) / 3500)

/-- One `0.95` penalty step with the per-step truncating
cast (Rust `entry.rs:470`; C++ `SpellEntry.cpp:614`,
where the compound assignment truncates each pass). -/
def effectPenaltyStep (t : Nat) : Nat :=
  truncRatToNat ((t : Rat) * (19 / 20 : Rat))

/-- P-COE-11 the truncating `0.95`-per-penalty-effect
loop (Rust `entry.rs:469-471`; C++
`SpellEntry.cpp:613-614`). -/
def applyEffectPenalty (t : Nat) : Nat → Nat
  | 0 => t
  | n + 1 => applyEffectPenalty (effectPenaltyStep t) n

/-- EXC-COE-1 contrast, NOT applied: the C++ channeled
base. `GetCastTimeForBonus` assigns the signed
`GetDuration()` into a `uint32` (`SpellEntry.cpp:516`),
so an infinite (`-1`) duration wraps to `4294967295` and
the P-COE-2 clamp pins it to 7000. Rust floors the
duration at 0 first (`entry.rs:406`), so the same input
bases at 1500 in `castTimeForBonus` below — coefficient
`2.0` against `3/7` for a plain channeled spell.
Reachability needs a duration-table scan (U-COE-1). -/
def excCoe1CppChanneledBase (durationMs : Int) : Nat :=
  clampBonusCastTime ((durationMs % 4294967296).toNat)

/-- Cast time for bonus scaling (Rust
`cast_time_for_bonus`, `entry.rs:402-473`; C++
`GetCastTimeForBonus`, `SpellEntry.cpp:514-617`):
- P-COE-3: a channeled spell bases on its duration
  (`duration_ms.max(0)`; EXC-COE-1 at the `-1` edge,
  contrast above), anything else on `castTimeMs`;
- P-COE-2 clamp, then P-COE-4: a non-channeled DoT is
  exactly 3500;
- P-COE-9: a combined direct + over-time spell splits
  by `ptOt` against the re-clamped raw cast time (the
  DoT arm takes the over-time share, the direct arm the
  complement, and a share of 1 zeroes the direct arm —
  unreachable in exact arithmetic since the cast term
  is positive; the `f32` rounding edge stays unmodeled);
- P-COE-5: an area spell halves (integer division);
- P-COE-10: a leech spell halves again;
- P-COE-11: the `0.95` truncating loop runs once per
  penalty count (P-COE-8). -/
def castTimeForBonus (s : CoeffSpell)
    (row : Option CastTimeRow) (durationColumn :
    Option Int) (dot : Bool) : Nat :=
  let channeled := isChanneled s
  let duration := durationMsOf durationColumn
  let rawCast := castTimeMs row s.baseLevel
  let base : Nat :=
    if channeled then (max duration 0).toNat else rawCast
  let clamped := clampBonusCastTime base
  let afterDot : Nat :=
    if dot && !channeled then 3500 else clamped
  let overTime := overTimeMs s duration
  let split : Nat :=
    if overTime > 0 && afterDot > 0 &&
        hasDirectDamageEffect s then
      let p := ptOt overTime (clampBonusCastTime rawCast)
      if dot then truncRatToNat ((afterDot : Rat) * p)
      else if p < 1 then
        truncRatToNat ((afterDot : Rat) * (1 - p))
      else 0
    else afterDot
  let afterArea : Nat :=
    if areaEffect s then split / 2 else split
  let afterLeech : Nat :=
    if hasLeechEffect s then afterArea / 2 else afterArea
  applyEffectPenalty afterLeech (penaltyEffectCount s)

/-- The tick count from the first periodic effect:
`dotDuration / amplitude` with truncating signed
division, read as `u16`; a zero stored amplitude stops
the scan (Rust `break`), as does running out of slots.
`none` is the caller's 6 default either way. Observed
contrast at `dotDuration = -1`, reported for filing
(no EXC-COE number yet): C++ divides in `uint32`
(`EffectAmplitude` is `uint32`, `SpellEntry.h:641`;
`SpellEntry.cpp:767`), so `-1` becomes `4294967295`
before the division, while Rust casts the amplitude to
`i32` and divides signed (`entry.rs:390`) — at amplitude
2000 the counts are 50331 against 0. Negative durations
other than `-1` cannot arise (`durationMsOf`). -/
def firstPeriodicTicks (dotDuration : Int) :
    List SpellEffectLite → Option Nat
  | [] => none
  | e :: rest =>
      if e.effect == effectApplyAura &&
          isPeriodicAuraName e.applyAuraName then
        if e.amplitude != 0 then
          some ((ratTrunc ((dotDuration : Rat) /
            (e.amplitude : Rat)) % 65536).toNat)
        else none
      else firstPeriodicTicks dotDuration rest

/-- P-COE-13 aura max ticks (Rust `aura_max_ticks`,
`entry.rs:366-396`; C++ `GetAuraMaxTicks`,
`SpellEntry.cpp:752-773`): duration 0 gives 1; the
duration clamps at 30000 only from above (an infinite
`-1` passes through); the first periodic effect decides,
with divisor or scan-stop; the default is 6. -/
def auraMaxTicks (s : CoeffSpell) (durationColumn :
    Option Int) : Nat :=
  let d0 := durationMsOf durationColumn
  if d0 == 0 then 1
  else
    let d : Int := if d0 > 30000 then 30000 else d0
    (firstPeriodicTicks d s.effects).getD 6

/-- The DoT factor of the default coefficient (Rust
`entry.rs:479-488`; C++ `SpellEntry.cpp:622-630`): 1
for a direct spell; for a DoT, a non-channeled spell
takes `duration / 15000` (signed — an infinite duration
makes it `-1/15000` on both sides) while a channeled one
keeps 1 (the DOT-factor skip), and either then divides
by the tick count unless it is 0. -/
def dotFactor (s : CoeffSpell) (durationColumn :
    Option Int) (dot : Bool) : Rat :=
  if !dot then 1
  else
    let base : Rat :=
      if isChanneled s then 1
      else (durationMsOf durationColumn : Rat) / 15000
    let ticks := auraMaxTicks s durationColumn
    if ticks != 0 then base / (ticks : Rat) else base

/-- P-COE-12 default bonus coefficient (Rust
`default_coefficient`, `entry.rs:478-490`; C++
`CalculateDefaultCoefficient`, `SpellEntry.cpp:619-
636`): `(castTimeForBonus / 3500) * dotFactor`. -/
def defaultCoefficient (s : CoeffSpell)
    (row : Option CastTimeRow) (durationColumn :
    Option Int) (dot : Bool) : Rat :=
  (castTimeForBonus s row durationColumn dot : Rat) /
      3500 * dotFactor s durationColumn dot

/-- P-COE-14 level penalty (Rust `level_penalty`,
`entry.rs:539-545`; C++ `CalculateLevelPenalty`,
`SpellCaster.cpp:1528-1534`): spell level 0 or above 20
gives 1, else `1 - (20 - level) * 0.0375` with
`0.0375 = 3/80` exact. -/
def levelPenalty (spellLevel : Nat) : Rat :=
  if spellLevel == 0 || spellLevel > 20 then 1
  else 1 - (20 - (spellLevel : Rat)) * (3 / 80 : Rat)

/-- P-COE-26 template bonus-coefficient column `80 + i`
(Rust `spell_template.rs:98`; C++ the `EffectBonus
Coefficient` load, `SpellMgr.cpp:3711-3713`). A loader
shape pin: the model consumes the loaded
`SpellEffectLite.bonusCoefficient` field. -/
def bonusCoefficientColumn (i : Nat) : Nat :=
  80 + i

/-- `spell_meleedamage` damage-class test (Rust
`spells.rs:487-489`): melee and ranged classes route
through the melee bonus arms (P-COE-35). -/
def isMeleeDamageClass (dmgClass : Nat) : Bool :=
  dmgClass == dmgClassMelee || dmgClass == dmgClassRanged

end AzerothSpec.CoeffCore
