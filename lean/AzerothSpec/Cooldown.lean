/-
GCD + cooldown timing counters — Lean 4 model (CD seam, slice CD2).

Pins: each definition is pinned in its doc comment to the Rust source
and to the C++ parity oracle (VMaNGOS is Tier 1 truth; see
`agent-docs/spec-mapping.md`, reqs GCD-1..GCD-5, CD-1..CD-9, DBC-1..DBC-2).
This file models the RUST behavior branch-for-branch. Where Rust and
C++ diverge, the divergence stays a named exception (EXC-GCD-2..6,
EXC-CD-5/8/9/10, EXC-GATE-7/11) recorded at the exact definition it
touches; no exception is silently matched to either side. (EXC-GCD-1,
GCD arming at execution instead of start, was closed by W2b: both
sides now arm at cast start.) Theorems over this model are slice CD3
plus the W2b split-phase pins; the golden-trace comparison against
Rust is slice CD4 plus the W2b start/finish/interrupt traces.

Rust sources:
* GCD arm: `vmangos-rs/crates/mangos-map/src/spells/cast.rs:1966-1982`
* GCD/cooldown cast gate, sequenced around the dead gate
  (EXC-GAT-2 CLOSED): spell-CD arm `cast.rs:107-109`, GCD arm
  `:123-129`
* Entries, duration pick, adds, event conversion, login seeding:
  `vmangos-rs/crates/mangos-map/src/spells/cooldown.rs:135-483`
* Spell-mod application (players-only gate):
  `cooldown.rs:564-680`; composition
  `vmangos-rs/crates/mangos-spells/src/entry.rs:743`
* Entry record: `vmangos-rs/crates/mangos-map/src/map.rs:663-690`;
  the cooldown map itself is `map.rs:854-857`
* Spell constants: `vmangos-rs/crates/mangos-spells/src/defines.rs`
  (`spellmod::COOLDOWN` :383, `spellmod::GLOBAL_COOLDOWN` :402,
  `cast_result::FAILED_NOT_READY` :571, `FAILED_DONT_REPORT` :618-621)
* DBC inputs: `vmangos-rs/crates/mangos-world-data/src/`
  `spell_template.rs` (:29-33 query, :148-149 fields 20/21,
  :179-180 fields 133/134)

Idealizations, uniform across the file:

* Time: the Rust clock is `Map.now_ms`, a `u32` millisecond counter
  (set per tick, `map.rs:2839`), and every expiry in this seam is a
  plain `u32` sum `now_ms + duration` with no saturating or wrapping
  guard. Here time and durations are unbounded `Nat`. The model
  agrees with the Rust arithmetic exactly while every sum stays
  below `u32Span` (2^32). Wrap behavior is explicitly OUT of scope:
  past the wrap a wrapped `u32` expiry compares as instantly expired
  (and a debug build would panic on the overflowing sum), while the
  model keeps counting. Traces and theorems must keep
  `now + duration < u32Span`.
* `f32` spell-mod arithmetic is exact `Rat` (as in `AzerothSpec.Xp`):
  the `u32 as f32` precision loss above 2^24 and binary rounding are
  not modeled, and the `f32 as u32` casts truncate through
  `truncToNat` (negative values reach it only after the `.max(0.0)`
  floor, so truncation is the floor). Mod amounts themselves are
  `i32` integers in Rust and are `Int` here.
* Caster GUIDs are opaque `Nat` keys. Unit existence is caller-side:
  the Rust GCD write and gate go through `unit_base_mut`, so a caster
  with no unit record silently keeps no GCD counter; the model takes
  the counter value itself (`0` = never armed, the Rust default,
  `mangos-entities` `unit.rs:365`, :456).
* The cooldown map (`HashMap<(ObjectGuid, u32), CooldownEntry>`) is
  an association-list `Store` with at most one entry per key
  (`insert` replaces, as `HashMap::insert` does). Spell keys and
  category keys share one key space through the high-bit tag, as in
  Rust; the two spaces are disjoint while spell ids stay below the
  tag, which every 1.12.1 spell id does by a wide margin.

Explicitly OUT of this model (U2): swing timers, cast timers, aura
periodic ticks, and cooldown packet emission (U1). The aura-holder
scan that collects spell-mod sums (family/mask filtering, charge
drops) is also outside: sums arrive as `SpellModSums` inputs, the
same way `AzerothSpec.Xp.explorationXp` takes its table reads as
arguments. Direct map writes outside the add paths (proc-event
cooldown rows, script commands) are plain `insert` on the `Store`.
-/

namespace AzerothSpec.Cooldown

/-- Scope bound for the `Nat` time idealization: the model agrees
with the Rust `u32` clock while all times and expiries stay below
2^32 milliseconds. -/
def u32Span : Nat := 4294967296

/-- `spellmod::COOLDOWN` op id (Rust
`mangos-spells/src/defines.rs:383`) — C++ `SPELLMOD_COOLDOWN = 11`
(`vmangos/src/game/Spells/SpellDefines.h:577`, pin GCD-2). Recorded
for trace fidelity; the model receives the collected sums per op, so
the id itself drives no branch here. -/
def spellmodCooldown : Nat := 11

/-- `spellmod::GLOBAL_COOLDOWN` op id (Rust
`mangos-spells/src/defines.rs:402`) — C++
`SPELLMOD_GLOBAL_COOLDOWN = 21` (`SpellDefines.h:586`, pin GCD-2). -/
def spellmodGlobalCooldown : Nat := 21

/-- `SPELL_ATTR_PASSIVE` bit tested by the add paths (Rust
`cooldown.rs:219`, :318; pin CD-4). -/
def attrPassive : Nat := 0x40

/-- `SPELL_ATTR_USES_RANGED_SLOT` bit (Rust `spells.rs:249`;
C++ `SpellDefines.h:778`): every ranged ability carries it —
the first half of `IsAutoRepeatRangedSpell`
(`SpellEntry.h:952`). Unfolds globally: the add-path pins below
evaluate the ranged gate through it. -/
@[simp] def attrUsesRangedSlot : Nat := 0x2

/-- `SPELL_ATTR_EX2_DO_NOT_RESET_COMBAT_TIMERS` bit (Rust
`cooldown.rs`; C++ `SpellDefines.h:870`): exempts the ranged-slot
recovery bonus (autoshoot never takes it). Unfolds globally with
the slot bit above. -/
@[simp] def attrEx2DoNotResetCombatTimers : Nat := 0x0002_0000

/-- `SPELL_ATTR_COOLDOWN_ON_EVENT`, Attributes bit 25 (Rust
`spells.rs:236-237`); drives the permanent hold (CD-6) and its
aura-fade conversion (CD-9). -/
def attrCooldownOnEvent : Nat := 0x0200_0000

/-- `SPELL_ATTR_EX3_IGNORE_CASTER_MODIFIERS` bit: with it set,
`apply_spell_mod` returns the base value untouched (Rust
`cooldown.rs:574-576`). -/
def attrEx3IgnoreCasterModifiers : Nat := 0x2000_0000

/-- High-bit tag separating category keys from spell keys in the one
cooldown map (Rust `category | 0x8000_0000`, `cooldown.rs:204` and
every category insert; `map.rs:854-857`). -/
def categoryKeyTag : Nat := 0x8000_0000

/-- `cast_result::FAILED_NOT_READY` (Rust
`mangos-spells/src/defines.rs:571`): the single failure code the
GCD/cooldown gate produces (pin GCD-5). -/
def failedNotReady : Nat := 60

/-- EXC-GATE-7 (CLOSED by JEF-559, `agent-docs/spec-mapping.md`):
C++ returns `SPELL_FAILED_DONT_REPORT` for aura-triggered or
cooldown-on-event spells failing the GCD/CD gate
(`vmangos/src/game/Spells/Spell.cpp:5485`, :5502), and so does
`castGate` below (Rust `FAILED_DONT_REPORT = 23`,
`defines.rs:824-827`). -/
def excGate7FailedDontReport : Nat := 23

/-- The `SpellEntry` fields the GCD/cooldown machine reads, with DBC
column indices from the `SELECT *` loader (DBC-1: Rust
`spell_template.rs:29-33`, identical query in C++
`vmangos/src/game/Spells/SpellMgr.cpp:3550`). DBC-2: the four timing
fields are columns 20/21/133/134 (Rust `spell_template.rs:148-149`,
:179-180; C++ `SpellMgr.cpp:3651-3652`, :3766-3767, the `+1` offset
coming from the leading `entry` column). Every field is a `u32` in
Rust (`mangos-spells/src/entry.rs:70-185`), hence `Nat` here. -/
structure SpellCooldownInfo where
  /-- `id`, fields[0] (`entry`). -/
  id : Nat
  /-- `category`, fields[3]. -/
  category : Nat
  /-- `attributes`, fields[7] (passive, cooldown-on-event, and
  uses-ranged-slot bits). -/
  attributes : Nat
  /-- `attributes_ex2`, fields[9] (autorepeat bit for the
  GATE-11 autorepeat exemption, JEF-560). -/
  attributesEx2 : Nat := 0
  /-- `attributes_ex3`, fields[10] (ignore-caster-modifiers bit). -/
  attributesEx3 : Nat
  /-- `recovery_time`, fields[20]. -/
  recoveryTime : Nat
  /-- `category_recovery_time`, fields[21]. -/
  categoryRecoveryTime : Nat
  /-- `start_recovery_category`, fields[133]. EXC-GCD-2: C++ keys its
  GCD map by this category (`GCDMap`, `SpellCaster.h`), but Rust has
  a single per-unit GCD counter and never reads the field in
  `mangos-map`. It is carried as an input so the collapse is visible
  in the model; no definition below branches on it. -/
  startRecoveryCategory : Nat
  /-- `start_recovery_time`, fields[134]: the base GCD duration. -/
  startRecoveryTime : Nat
  /-- `dmg_class`, fields[140] (drives the GCD haste gate,
  `Player.cpp:21842-21851`: melee 2 / ranged 3 skip haste).
  Default 0: no cd-trace golden stages a weapon spell
  (probe-only, GAT-4b precedent), so the default is
  verdict-inert. -/
  dmgClass : Nat := 0
deriving DecidableEq

/-- One item-spell row, the `ItemSpell` fields the duration pick
reads (Rust `mangos-world-data/src/item_prototype.rs:117-125`).
`cooldown` and `category_cooldown` are `i32` in Rust, hence `Int`;
a negative value means "no override" (pin CD-3). -/
structure ItemSpellRow where
  /-- `spell_id`: the spell this row belongs to. -/
  spellId : Nat
  /-- `cooldown`: spell-cooldown override when `≥ 0`. -/
  cooldown : Int
  /-- `category`: category override when nonzero. -/
  category : Nat
  /-- `category_cooldown`: category-cooldown override when `≥ 0`. -/
  categoryCooldown : Int
deriving DecidableEq

/-- The result of the duration pick (Rust `cooldown_durations`
return tuple, `cooldown.rs:135-169`): effective recovery, effective
category, effective category recovery, and the item id recorded on
spell-key entries (`0` when no item row matched). -/
structure Durations where
  recovery : Nat
  category : Nat
  categoryRecovery : Nat
  itemId : Nat
deriving DecidableEq

/-- Collected spell-mod sums for one op: `total_flat`/`total_pct` at
the end of the `apply_spell_mod` holder scan (Rust
`cooldown.rs:564-680`). The scan itself (same family name, affect
mask nonzero, exhausted-mod gate, once-per-cast charge drops) is
caller-side state and stays outside the model. Collection rules the
caller has already applied, recorded because they shape valid
inputs: percent effects contribute nothing when the base value is
`0` (`cooldown.rs:629-631`), so a faithful `totalPct` for a zero
base is `0`; the casting-time special cases in the scan never fire
for ops 11/21. Amounts are `i32` in Rust, hence `Int`. -/
structure SpellModSums where
  totalFlat : Int
  totalPct : Int
deriving DecidableEq

/-- Floor of a rational (same definition as `AzerothSpec.Xp`); the
denominator is always positive. -/
def ratFloor (q : Rat) : Int :=
  q.num / (q.den : Int)

/-- The Rust `f32 as u32` truncating cast: truncate toward zero,
negatives saturate to `0`. On non-negative `q` this is the floor;
every cooldown use reaches it after the `.max(0.0)` floor. -/
def truncToNat (q : Rat) : Nat :=
  (ratFloor q).toNat

/-- Spell-mod composition (Rust `spell_mod_apply`,
`mangos-spells/src/entry.rs:743`): flat sums add to the base, then
the percent sum scales the sum —
`base + ((base + flat) * pct / 100 + flat)`. Exact over `Rat`. -/
def spellModApply (base : Rat) (flat pct : Int) : Rat :=
  base + ((base + (flat : Rat)) * (pct : Rat) / 100 + (flat : Rat))

/-- Passivity test (Rust `spell.attributes & 0x40 != 0`,
`cooldown.rs:220`, :319; pin CD-4). -/
def isPassive (spell : SpellCooldownInfo) : Bool :=
  spell.attributes &&& attrPassive != 0

/-- Autorepeat test (`SpellEntry::IsAutoRepeatRangedSpell`,
`SpellEntry.h:952`: `USES_RANGED_SLOT && AUTO_REPEAT Ex2`;
Rust `cast.rs` autorepeat bypass, JEF-560 GATE-11
autorepeat half): wand-Shoot shapes skip the cooldown gate.
The Ex2 bit is `SPELL_ATTR_EX2_AUTO_REPEAT`
(`SpellDefines.h:858` bit 5). -/
def isAutoRepeatRanged (spell : SpellCooldownInfo) : Bool :=
  spell.attributes &&& attrUsesRangedSlot != 0
    && spell.attributesEx2 &&& 0x0000_0020 != 0

/-- Cooldown-on-event test (Rust
`spell.attributes & ATTR_COOLDOWN_ON_EVENT != 0`,
`cooldown.rs:247`, :350; pin CD-6). -/
def cooldownOnEvent (spell : SpellCooldownInfo) : Bool :=
  spell.attributes &&& attrCooldownOnEvent != 0

/-- Ignore-caster-modifiers test (Rust
`spell.attributes_ex3 & 0x2000_0000 != 0`, `cooldown.rs:575`). -/
def ignoresCasterMods (spell : SpellCooldownInfo) : Bool :=
  spell.attributesEx3 &&& attrEx3IgnoreCasterModifiers != 0

/-- One modded duration: the value half of `apply_spell_mod`
(`cooldown.rs:564-680`) composed with the `.max(0.0) as u32` tail
shared by `modded_cooldown` (`cooldown.rs:172-184`) and the GCD arm
(`cast.rs:1967-1977`). Spell mods are players-only (GCD-4): a
non-player caster, or a spell with the ignore-caster-modifiers bit,
gets the raw duration back (`cooldown.rs:574-576`); C++ likewise
applies the GCD mod only in `Player::AddGCD`
(`vmangos/src/game/Objects/Player.cpp:21839`) while creature
`SpellCaster::AddGCD` (`SpellCaster.cpp:2111-2118`) has none.
EXC-CD-9: the `.max(0.0)` floor on the cooldown path is Rust-only —
C++ has none there — and is modeled because Rust is the behavior
under verification. The GCD site reaches the same floor through its
own `.max(0.0)`; C++ instead returns early on `gcdDuration < 1`
(`Player.cpp:21853-21854`), the same observable outcome (GCD-3). -/
def moddedDuration (isPlayer : Bool) (spell : SpellCooldownInfo)
    (mods : SpellModSums) (raw : Nat) : Nat :=
  let value : Rat :=
    if isPlayer && !ignoresCasterMods spell then
      spellModApply (raw : Rat) mods.totalFlat mods.totalPct
    else (raw : Rat)
  truncToNat (max value 0)

/-- `SPELLCATEGORY_GLOBAL` (`SpellDefines.h:1153`): the only
category whose GCD hastes (`Player.cpp:21842`). -/
def spellcategoryGlobal : Nat := 133

/-- `SPELL_DAMAGE_CLASS_MELEE` (`SpellDefines.h:190`): hastes never. -/
def dmgClassMelee : Nat := 2

/-- `SPELL_DAMAGE_CLASS_RANGED` (`SpellDefines.h:191`): hastes never. -/
def dmgClassRanged : Nat := 3

/-- `SPELL_ATTR_IS_ABILITY` (`SpellDefines.h:781`): hastes never;
`SPELL_ATTR_USES_RANGED_SLOT` reuses the existing `attrUsesRangedSlot`
(`SpellDefines.h:778`) above. -/
def attrIsAbility : Nat := 0x10

/-- Haste-clamp floor (`Player.cpp:21849`). -/
def gcdHasteMin : Nat := 1000

/-- Haste-clamp ceiling (`Player.cpp:21850`) + the gated base:
only a modded 1500 ms GCD hastes (`Player.cpp:21842`). -/
def gcdHasteBase : Nat := 1500

/-- The haste gate (`Player.cpp:21842-21844`): global category,
modded 1500, player caster (call-site: creatures ride
`SpellCaster::AddGCD` with no haste), non-melee, non-ranged,
no uses-ranged-slot, no is-ability. `modded` is the
post-spellmod value, exactly as C++ reads it. -/
def gcdHasteApplies (isPlayer : Bool) (spell : SpellCooldownInfo)
    (modded : Nat) : Bool :=
  isPlayer && spell.startRecoveryCategory == spellcategoryGlobal
    && modded == gcdHasteBase && spell.dmgClass != dmgClassMelee
    && spell.dmgClass != dmgClassRanged
    && spell.attributes &&& attrUsesRangedSlot == 0
    && spell.attributes &&& attrIsAbility == 0

/-- Map-update subtraction (`Player.cpp:21856-21860`): packets are
handled on map update, so `Player::AddGCD` pre-deducts the
`MapUpdateInterval` (default 100, `World.cpp:573`; Rust has no
equivalent knob and pins the oracle default, `cast.rs`). The
category re-arm below emplaces raw `recTime` with no subtraction. -/
def mapUpdateInterval : Nat := 100

/-- GCD-2 + GCD-3 + GCD-4: the GCD duration for one cast —
`start_recovery_time` through the GLOBAL_COOLDOWN (21) mod with
the `0` floor (Rust `cast.rs` GCD arm), then EXC-GCD-3 CLOSED:
the haste-scale plus `[1000, 1500]` clamp
(`Player.cpp:21842-21851`), then EXC-GCD-4 CLOSED: the
map-update subtraction, player-only, min 1 (`Player.cpp:21856-
21860`; creatures ride `SpellCaster::AddGCD` with no subtraction,
and a duration modded to zero stays zero through the C++ `< 1`
early return, preserving the EXC-GCD-6 agreement). `haste` is the
1.12.1 `GetFloatValue(UNIT_MOD_CAST_SPEED)` pin
(`UpdateFields_1_12_1.h:90`, float). -/
def gcdDuration (isPlayer : Bool) (spell : SpellCooldownInfo)
    (gcdMods : SpellModSums) (haste : Rat) : Nat :=
  let modded := moddedDuration isPlayer spell gcdMods spell.startRecoveryTime
  let hasted :=
    if gcdHasteApplies isPlayer spell modded then
      Nat.min gcdHasteBase (Nat.max gcdHasteMin (truncToNat ((modded : Rat) * haste)))
    else modded
  if isPlayer && hasted > 0 then Nat.max 1 (hasted - mapUpdateInterval) else hasted

/-- Per-category GCD store: C++ `GCDMap` (`Objects/SpellCaster.h:437`,
`SpellCaster.cpp:2111-2118`) keyed by `StartRecoveryCategory`.
Rust (`cast.rs` map + gate, `mangos-entities` `unit.rs` `gcd_map`;
legacy `gcd_until_ms` tracks the map max for golden observability +
holdout staging) is modeled here as a flat association list of
`(caster, category, expiry)`. Expired entries are retained and read
as inactive (swept observable, `UpdateCooldowns` `:2138-2149`).
EXC-GCD-2 CLOSED by 557-GCD2: the gate checks only the spell's own
category (`HasGCD` `:2120-2129`), the arm emplaces by category
(`AddGCD` `:2111-2118`, preserve-active else insert). -/
abbrev GcdStore := List (Nat × Nat × Nat)

/-- Empty per-category GCD store. -/
def emptyGcd : GcdStore := []

/-- Lookup one category expiry for a caster (`0` = never armed). -/
def getGcdCat (g : GcdStore) (caster cat : Nat) : Nat :=
  match g.find? fun p => p.1 == caster && p.2.1 == cat with
  | some p => p.2.2
  | none => 0

/-- Scalar max for a caster (legacy `gcd_until_ms` observability +
golden emission): the max expiry across its categories, `0` when
none. Single-category traces emit exactly the old scalar. -/
def getGcdMax (g : GcdStore) (caster : Nat) : Nat :=
  g.foldl (fun acc p => if p.1 == caster then Nat.max acc p.2.2 else acc) 0

/-- GCD-1 + GCD-3: arming the GCD at successful cast start
(Rust `cast_spell`, `cast.rs` map arm; C++ `Spell::prepare`,
`Spell.cpp:3593`, inside the `!m_IsTriggeredSpell` block :3587-3594
that GCD-1 pins for the triggered skip). Triggered casts skip
entirely, and so do spells with `start_recovery_time = 0` (EXC-GCD-6
CLOSED not-a-bug: both sides return pre-record — `SpellCaster.cpp`
`:2111-2115`, `Player.cpp` `:21853-21854` — so zero-time never
arms, even with nonzero category). Otherwise emplace by category:
preserve an ACTIVE same-category expiry (C++ `emplace`
no-overwrite, pinned by the GCD-4 latent pin), overwrite when
expired-or-absent (swept observable). A duration modded to `0`
still inserts `now` when absent, which the strict gate reads as
ready. EXC-GCD-1 (execution-time arming) stays CLOSED: both sides
arm at start, exactly once per cast.
Duration is `gcdDuration` with haste (EXC-GCD-3 CLOSED) minus the
map-update tick (EXC-GCD-4 CLOSED).
* EXC-CD-5 CLOSED: C++ category cooldowns flagged global re-arm
  the GCD (`Player.cpp:21974-21981`); the re-arm below
  (`armGcdCategory`, folded after each plain add) matches it. -/
def armGcd (g : GcdStore) (caster now : Nat) (triggered isPlayer : Bool)
    (spell : SpellCooldownInfo) (gcdMods : SpellModSums) (haste : Rat) : GcdStore :=
  if triggered || spell.startRecoveryTime = 0 then g
  else if getGcdCat g caster spell.startRecoveryCategory > now then g
  else
    let expiry := now + gcdDuration isPlayer spell gcdMods haste
    ((caster, spell.startRecoveryCategory, expiry) ::
      g.filter fun p => !(p.1 == caster && p.2.1 == spell.startRecoveryCategory))

/-- `SCF_COOLDOWN_IS_GLOBAL` (`SpellDefines.h:1235`): the category
flag routing a category cooldown back into the GCD
(`Player.cpp:21979`). -/
def scfCooldownIsGlobal : Nat := 0x2

/-- Category flags (`SpellCategory.dbc` col 2; Rust loads no
category store): the first-hand 1.12.1 read finds 166 rows with
exactly one flagged — category 351 (Shoot 1485/5019/19881, all
zero-recovery). Unknown categories read `0`, matching the C++
missed-lookup path (no entry, no arm). -/
def spellCategoryFlags (category : Nat) : Nat :=
  if category == 351 then scfCooldownIsGlobal else 0

/-- EXC-CD-10 CLOSED (JEF-558): the ranged-slot recovery bonus
(`Player.cpp:21929-21931`) — a player caster's ranged-slot spell
without the no-reset bit adds the unit's
`UNIT_FIELD_RANGEDATTACKTIME` (`rangedMs`, carried as an input
like the GCD `haste`: the golden fold passes the fixture default
2000, and no golden stages a ranged spell). Forced and permanent
adds skip it (C++ takes the forced duration verbatim and returns
before the tail, `:21917-21924`); callers gate those two, this
helper gates the spell/player half. Registered globally: every
add-path pin below evaluates the bonus through it. -/
@[simp] def rangedBonus (isPlayer : Bool) (spell : SpellCooldownInfo)
    (rangedMs : Nat) : Nat :=
  if isPlayer && spell.attributes &&& attrUsesRangedSlot != 0
      && spell.attributesEx2 &&& attrEx2DoNotResetCombatTimers == 0 then
    rangedMs
  else 0

/-- EXC-CD-5 CLOSED (JEF-558): the category-cooldown GCD re-arm
(`Player::AddCooldown` tail, `Player.cpp:21974-21981`):
`spellCategory && recTime` emplaces the GLOBAL GCD at
`recTime + now` — no haste, no clamp, no map-update subtraction.
`recTime` is the recorded post-mod spell recovery (`0` when the
add recorded no spell entry). The emplace preserves an ACTIVE
133 expiry, mirroring `armGcd`. -/
def armGcdCategory (g : GcdStore) (caster now : Nat) (isPlayer : Bool)
    (category recTime : Nat) : GcdStore :=
  if isPlayer && category ≠ 0 && recTime ≠ 0
      && spellCategoryFlags category &&& scfCooldownIsGlobal ≠ 0 then
    if getGcdCat g caster spellcategoryGlobal > now then g
    else ((caster, spellcategoryGlobal, now + recTime) ::
      g.filter fun p => !(p.1 == caster && p.2.1 == spellcategoryGlobal))
  else g


/-- GCD reset on interrupting a preparing cast (Rust `cancel_cast`;
C++ `Spell::cancel()` in `SPELL_STATE_PREPARING`, `Spell.cpp:3632`,
via `SpellCaster::ResetGCD`, `SpellCaster.cpp:2273-2283`
per-category erase; EXC-GCD-2 CLOSED). Only a preparing
non-triggered cast with a GCD base armed anything, so only that
shape erases its own category; other categories stay armed.
Channeling casts never reach this (Rust returns through
`end_channel` first; C++ `SPELL_STATE_CASTING` keeps the GCD), and
already-executed instants never sit in the slot — so
preparing-ness is a call-site precondition, not an argument. -/
def resetGcd (g : GcdStore) (caster : Nat) (triggered : Bool)
    (spell : SpellCooldownInfo) : GcdStore :=
  if !triggered && spell.startRecoveryTime > 0 then
    g.filter fun p => !(p.1 == caster && p.2.1 == spell.startRecoveryCategory)
  else g

/-- The GCD scalar half: strictly `expiry > now`
(Rust legacy `gcd_until_ms > now`; at `now = expiry` allowed).
Kept for the scalar predicate; the gate below uses the
per-category `gcdActiveCat`. -/
def gcdActive (gcdUntil now : Nat) : Bool :=
  gcdUntil > now

/-- Per-category GCD activity (`HasGCD` `:2120-2129`): only the
spell's own category blocks, strictly (`UpdateCooldowns`
`:2138-2149` swept observable). -/
def gcdActiveCat (g : GcdStore) (caster cat now : Nat) : Bool :=
  gcdActive (getGcdCat g caster cat) now

/-- One cooldown entry (Rust `CooldownEntry`, `map.rs:663-682`): the
expiry on the map millisecond clock, the item that created it (`0`
for spell casts), the permanent cooldown-on-event hold, the
effective category recorded at add time (meaningful on spell-key
entries), and the originating spell. -/
structure Entry where
  expiryMs : Nat
  itemId : Nat
  permanent : Bool
  category : Nat
  spellId : Nat
deriving DecidableEq

/-- `CooldownEntry::timed` (Rust `map.rs:684-690`): a plain timed
entry with no item, no category, no recorded spell. -/
def timedEntry (expiryMs : Nat) : Entry where
  expiryMs := expiryMs
  itemId := 0
  permanent := false
  category := 0
  spellId := 0

/-- CD-1: the active predicate, `permanent || expiry_ms > now`,
STRICT (Rust `cooldown.rs:196`; the same test is inlined at :236,
:330). At `now = expiry_ms` the entry no longer blocks. This is the
negation of the C++ expiry tests `IsSpellCDExpired` /
`IsCatCDExpired` (`vmangos/src/game/Objects/SpellCaster.h:123-143`: permanent
never expires, otherwise expired once `now ≥ expireTime`). -/
def entryActive (now : Nat) (e : Entry) : Bool :=
  e.permanent || e.expiryMs > now

/-- Activity of a lookup result (Rust `Option::is_some_and(active)`):
a missing entry never blocks. -/
def optionActive (now : Nat) : Option Entry → Bool
  | some e => entryActive now e
  | none => false

/-- The category key in the shared cooldown map:
`category | 0x8000_0000` (Rust `cooldown.rs:204`, :290, and every
category site). On `Nat` the bitwise or agrees with the `u32` or
while the category is a `u32` value, as every DBC category is. -/
def categoryKey (category : Nat) : Nat :=
  category ||| categoryKeyTag

/-- The cooldown store: Rust `HashMap<(ObjectGuid, u32), Entry>`
(`map.rs:854-857`) as an association list of
`(caster, key, entry)`. Invariant kept by `insert`: at most one
entry per `(caster, key)`, matching `HashMap` replacement. -/
abbrev Store := List (Nat × Nat × Entry)

/-- The empty store. -/
def emptyStore : Store := []

/-- Map lookup (Rust `cooldowns.get(&(caster, key))`). -/
def lookup (s : Store) (caster key : Nat) : Option Entry :=
  (s.find? fun p => p.1 == caster && p.2.1 == key).map fun p => p.2.2

/-- Map removal (Rust `cooldowns.remove(&(caster, key))`). -/
def remove (s : Store) (caster key : Nat) : Store :=
  s.filter fun p => !(p.1 == caster && p.2.1 == key)

/-- Map insertion with replacement (Rust `cooldowns.insert`). -/
def insert (s : Store) (caster key : Nat) (e : Entry) : Store :=
  (caster, key, e) :: remove s caster key

/-- First item-spell row for a spell (Rust `item_spell_row`,
`cooldown.rs:116-128`: linear `find` over the prototype's rows by
`spell_id`). The prototype store lookup that yields the row list is
caller-side; an unknown item contributes the empty list. -/
def pickItemSpellRow (rows : List ItemSpellRow) (spellId : Nat) :
    Option ItemSpellRow :=
  rows.find? fun row => row.spellId == spellId

/-- CD-3: the duration pick (Rust `cooldown_durations`,
`cooldown.rs:135-169`) — C++ `pickCooldowns`
(`Player.cpp:21878-21894`). With a cast item whose prototype has a
row for this spell: the item cooldown overrides the spell recovery
when `≥ 0`, the item category overrides the spell category when
nonzero, the item category cooldown overrides when `≥ 0`, and the
item entry is the recorded item id. In every other case — no cast
item, or no matching row — the spell's own fields apply and the
item id is `0` (the Rust fall-through discards the item entry too). -/
def cooldownDurations (spell : SpellCooldownInfo)
    (itemEntry : Option Nat) (itemRows : List ItemSpellRow) : Durations :=
  match itemEntry, pickItemSpellRow itemRows spell.id with
  | some entry, some row =>
      { recovery := if row.cooldown ≥ 0 then row.cooldown.toNat
                    else spell.recoveryTime
        category := if row.category ≠ 0 then row.category
                    else spell.category
        categoryRecovery := if row.categoryCooldown ≥ 0 then
                              row.categoryCooldown.toNat
                            else spell.categoryRecoveryTime
        itemId := entry }
  | _, _ =>
      { recovery := spell.recoveryTime
        category := spell.category
        categoryRecovery := spell.categoryRecoveryTime
        itemId := 0 }

/-- CD-2: the two-key cooldown check (Rust `has_cooldown`,
`cooldown.rs:186-207`) — C++ `FindBySpellId` plus `FindByCategory`
with the item override (`SpellCaster.cpp:2202-2229`). The spell key
is checked directly; the category key only when the effective
category (after the item pick) is nonzero. Both use the strict
CD-1 predicate. -/
def hasCooldown (s : Store) (now caster : Nat) (spell : SpellCooldownInfo)
    (itemEntry : Option Nat) (itemRows : List ItemSpellRow) : Bool :=
  let spellCd := optionActive now (lookup s caster spell.id)
  let category := (cooldownDurations spell itemEntry itemRows).category
  let catCd := category ≠ 0
    && optionActive now (lookup s caster (categoryKey category))
  spellCd || catCd

/-- GCD-5: the cast gate (Rust `cast.rs:120-122` +
`:143-154`, sequenced around the dead gate with EXC-GAT-2
CLOSED): for a
non-triggered cast, an active GCD counter or an active cooldown
fails the cast with `FAILED_NOT_READY`; `none` means the cast
passes this gate (other gates are outside the seam). C++ fails
through `CheckCast`'s `HasGCD` test (`Spell.cpp:5497-5502`).
The cooldown half exempts passive spells (`Spell.cpp:5482`;
GAT-13 passive half CLOSED by 406-GAT-9) while the GCD half
keeps no exemption, matching C++.
EXC-GATE-11 CLOSED by JEF-560: the C++ cooldown gate is
player-only and autorepeat-exempt (`Spell.cpp:5482`), and so is
this gate — the cooldown half runs only for a player caster
(`caster.is_player()`, guid lib) on a non-autorepeat spell
(`isAutoRepeatRanged`, `SpellEntry.h:952`). The caster guid
stays opaque (unit existence is caller-side), so player-ness
arrives as an explicit `isPlayer` input, matching the seam's
`moddedDuration`/`armGcd` convention. The GCD half keeps no
such scoping, matching C++ (`:5497-5502` gates every caster).
Aura origin likewise arrives as an explicit `byAura` input
(Rust `CastOptions.triggered_by_aura`, C++
`m_triggeredByAuraSpell`, set at `Spell.cpp:3467`).
EXC-GATE-7 CLOSED by JEF-559: a failing aura-triggered or
cooldown-on-event cast denies `excGate7FailedDontReport`
(C++ `:5485` on the spell-CD arm, `:5502` on the strict GCD
arm — the GCD half reads only the on-event bit, never the
aura flag). -/
def castGate (g : GcdStore) (now : Nat) (triggered isPlayer byAura : Bool)
    (s : Store) (caster : Nat) (spell : SpellCooldownInfo)
    (itemEntry : Option Nat) (itemRows : List ItemSpellRow) : Option Nat :=
  if !triggered && (gcdActiveCat g caster spell.startRecoveryCategory now
      || (isPlayer && !isPassive spell && !isAutoRepeatRanged spell
        && hasCooldown s now caster spell itemEntry itemRows)) then
    some (if (byAura && (isPlayer && !isPassive spell
        && !isAutoRepeatRanged spell
        && hasCooldown s now caster spell itemEntry itemRows))
        || cooldownOnEvent spell then
      excGate7FailedDontReport else failedNotReady)
  else none

/-- CD-5: the already-existing guard shared by both add paths (Rust
`cooldown.rs:228-240`, duplicated at :322-334; factored here once).
When a non-permanent spell-key entry exists and is still running —
its own expiry is in the future, or the category recorded on it is
active — the add is blocked and the store is left untouched: a
triggered recast executes but does not refresh its own cooldown.
C++ logs an error and returns at the same point
(`Player.cpp:21902-21915`); the Rust return is silent, and the log
is not modeled. Note the asymmetry kept from Rust: the spell entry
is tested by raw expiry (it is already known non-permanent), the
category entry by the full CD-1 predicate. -/
def unexpiredGuardBlocks (s : Store) (now caster spellId : Nat) : Bool :=
  match lookup s caster spellId with
  | some e =>
      !e.permanent && (e.expiryMs > now || (e.category ≠ 0
        && optionActive now (lookup s caster (categoryKey e.category))))
  | none => false

/-- The plain (non-item) add (Rust `add_cooldowns`,
`cooldown.rs:209-301`). Step order, branch-for-branch:

* CD-4: passive spells record nothing — unless the add is forced
  (the proc/gameobject forced adds pass `forced = some _` and stay
  ungated). C++: the PASSIVE early return in `SendSpellCooldown`
  (`Spell.cpp:4090-4092`).
* CD-5: the unexpired guard returns with the store untouched.
* CD-6: a cooldown-on-event spell (unforced) enters a permanent
  hold — C++ `AddCooldown(..., COOLDOWN_ON_EVENT)`
  (`Spell.cpp:4098`). A forced add is never permanent; its recovery
  replaces the spell's own `recovery_time` (category fields still
  come from the spell).
* Category-only hold: when permanent with zero spell recovery but a
  positive category recovery (Stealth), a spell-key permanent entry
  is recorded with the UNMODDED category recovery as its would-be
  expiry — the aura-fade conversion keys off this entry.
* The spell entry: `now + recovery` for the COOLDOWN-modded (11)
  recovery, inserted only when both the raw and the modded values
  are positive. A recovery modded to `0` inserts nothing.
* The category entry: the RAW category recovery when the spell
  recovery is nonzero (single-mod choosing leaves it unmodded),
  else the modded category recovery — under the tagged key.

EXC-CD-8 CLOSED by JEF-558: blizzlike choosing
(`Player.cpp:21933-21937`) — mod exactly one of the pair: the
spell recovery when nonzero, else the category recovery when a
category and its recovery are present. The divergence bit only
when both raw recoveries are nonzero (U3: unchecked against real
spell data; synthetic-only fixtures). EXC-CD-10 CLOSED by
JEF-558 CD-10: ranged-slot spells add the unit's ranged attack
time to the spell recovery here (`rangedBonus`,
`Player.cpp:21929-21931`); the mod then applies to the augmented
value on exactly the same choosing arms. The modded values are
pure, so computing them before the
branch tests changes no result; Rust calls the mod inside each
positive branch (charge drops from those calls are holder state,
outside the model). -/
def addCooldowns (s : Store) (now caster : Nat) (isPlayer : Bool)
    (spell : SpellCooldownInfo) (cooldownMods : SpellModSums)
    (forced : Option Nat) (rangedMs : Nat := 0) : Store :=
  if forced.isNone && isPassive spell then s
  else if unexpiredGuardBlocks s now caster spell.id then s
  else
    let permanent := forced.isNone && cooldownOnEvent spell
    let baseRecovery := match forced with
      | some f => f
      | none => spell.recoveryTime
    -- EXC-CD-10 CLOSED (JEF-558 CD-10): the ranged bonus lands on
    -- the spell recovery before the choosing below; forced takes
    -- the duration verbatim and permanent returns before.
    let baseRecovery := baseRecovery +
      (if forced.isNone && !permanent then
        rangedBonus isPlayer spell rangedMs else 0)
    let spellRecovery :=
      if baseRecovery > 0 then
        moddedDuration isPlayer spell cooldownMods baseRecovery
      else baseRecovery
    let categoryRecovery :=
      if baseRecovery > 0 then spell.categoryRecoveryTime
      else if spell.category ≠ 0 && spell.categoryRecoveryTime > 0 then
        moddedDuration isPlayer spell cooldownMods spell.categoryRecoveryTime
      else spell.categoryRecoveryTime
    let s1 :=
      if permanent && baseRecovery = 0 && spell.categoryRecoveryTime > 0 then
        insert s caster spell.id
          { expiryMs := now + spell.categoryRecoveryTime, itemId := 0,
            permanent := true, category := spell.category,
            spellId := spell.id }
      else s
    let s2 :=
      if baseRecovery > 0 && spellRecovery > 0 then
        insert s1 caster spell.id
          { expiryMs := now + spellRecovery, itemId := 0,
            permanent := permanent, category := spell.category,
            spellId := spell.id }
      else s1
    if spell.category ≠ 0 && spell.categoryRecoveryTime > 0
        && categoryRecovery > 0 then
      insert s2 caster (categoryKey spell.category)
        { expiryMs := now + categoryRecovery, itemId := 0,
          permanent := permanent, category := 0, spellId := spell.id }
    else s2

/-- The re-arm folded after a plain add (mirrors the Rust arm inside
`add_cooldowns`, `cooldown.rs`): skipped exactly when the add is
skipped (passive, unexpired guard, on-event permanent path), else
`armGcdCategory` with the add's post-mod spell recovery. Takes the
PRE-add store (the guard reads pre-add state), matching the Gen
fold and the Rust in-add placement. Forced adds are never
permanent, matching `addCooldowns`. The item path re-arms through
`rearmAfterItem` (landed by JEF-558 CD-10); this fold covers the
plain path only. The spell recovery here carries the EXC-CD-10
ranged bonus exactly like `addCooldowns`, so the tail re-arms
with the augmented time. -/
def rearmAfterPlain (g : GcdStore) (s : Store) (now caster : Nat)
    (isPlayer : Bool) (spell : SpellCooldownInfo)
    (cooldownMods : SpellModSums) (forced : Option Nat)
    (rangedMs : Nat := 0) : GcdStore :=
  if forced.isNone && isPassive spell then g
  else if unexpiredGuardBlocks s now caster spell.id then g
  else if forced.isNone && cooldownOnEvent spell then g
  else
    let base := match forced with | some f => f | none => spell.recoveryTime
    -- Same EXC-CD-10 bonus as `addCooldowns` (in this branch an
    -- unforced add is never permanent, so only `forced` gates).
    let base := base + (if forced.isNone then
      rangedBonus isPlayer spell rangedMs else 0)
    let spellRec :=
      if base > 0 then moddedDuration isPlayer spell cooldownMods base else 0
    armGcdCategory g caster now isPlayer spell.category spellRec

/-- The re-arm folded after an item add (mirrors the Rust tail
inside `add_cooldowns_item`, `cooldown.rs`, landed by JEF-558
CD-10): skipped exactly when the item add is skipped (passive,
unexpired guard, on-event permanent path), else `armGcdCategory`
with the item add's post-selection spell recovery (post-ranged,
post-mod over the PICKED durations). Takes the PRE-add store,
like `rearmAfterPlain`. -/
def rearmAfterItem (g : GcdStore) (s : Store) (now caster : Nat)
    (isPlayer : Bool) (spell : SpellCooldownInfo) (itemEntry : Nat)
    (itemRows : List ItemSpellRow) (cooldownMods : SpellModSums)
    (rangedMs : Nat := 0) : GcdStore :=
  if isPassive spell then g
  else if unexpiredGuardBlocks s now caster spell.id then g
  else if cooldownOnEvent spell then g
  else
    let picked := cooldownDurations spell (some itemEntry) itemRows
    let pickedRecovery := picked.recovery +
      rangedBonus isPlayer spell rangedMs
    let spellRec :=
      if pickedRecovery > 0 then
        moddedDuration isPlayer spell cooldownMods pickedRecovery
      else 0
    armGcdCategory g caster now isPlayer picked.category spellRec

/-- The item add (Rust `add_cooldowns_item`, `cooldown.rs:309-390`).
Same passive gate (always on: this path has no forced variant) and
same unexpired guard, then the CD-3 pick and CD-8 mod selection:
the COOLDOWN mod (11) applies to the spell recovery when it is
nonzero, else to the category recovery when a category and its
recovery are present, else to neither (C++
`Player.cpp:21933-21937`). Entries then mirror the plain path
with the picked values: the spell-key entry records the item id
and the effective category; the category-key entry records no
item. One kept asymmetry against the plain path: the
category-only permanent hold here uses the post-selection
(category-modded) recovery as its would-be expiry, while the
plain path uses the raw category recovery. EXC-CD-10 CLOSED by
JEF-558 CD-10: the picked spell recovery takes the ranged bonus
(`rangedBonus`; on-event holds skip it, this path has no forced
variant), and the choosing branches on the augmented value. The
`CastItemCtx` item-instance guid plays no part in cooldown
arithmetic; only the item template entry does. The GCD tail for
this path folds separately (`rearmAfterItem`, landed CD-10). -/
def addCooldownsItem (s : Store) (now caster : Nat) (isPlayer : Bool)
    (spell : SpellCooldownInfo) (itemEntry : Nat)
    (itemRows : List ItemSpellRow) (cooldownMods : SpellModSums)
    (rangedMs : Nat := 0) : Store :=
  if isPassive spell then s
  else if unexpiredGuardBlocks s now caster spell.id then s
  else
    let picked := cooldownDurations spell (some itemEntry) itemRows
    let pickedRecovery := picked.recovery +
      (if cooldownOnEvent spell then 0 else
        rangedBonus isPlayer spell rangedMs)
    let moddedRecovery :=
      moddedDuration isPlayer spell cooldownMods pickedRecovery
    let moddedCategoryRecovery :=
      moddedDuration isPlayer spell cooldownMods picked.categoryRecovery
    let (rec, catRec) :=
      if pickedRecovery > 0 then (moddedRecovery, picked.categoryRecovery)
      else if picked.category ≠ 0 && picked.categoryRecovery > 0 then
        (picked.recovery, moddedCategoryRecovery)
      else (picked.recovery, picked.categoryRecovery)
    let permanent := cooldownOnEvent spell
    let s1 :=
      if permanent && rec = 0 && catRec > 0 then
        insert s caster spell.id
          { expiryMs := now + catRec, itemId := picked.itemId,
            permanent := true, category := picked.category,
            spellId := spell.id }
      else s
    let s2 :=
      if rec > 0 then
        insert s1 caster spell.id
          { expiryMs := now + rec, itemId := picked.itemId,
            permanent := permanent, category := picked.category,
            spellId := spell.id }
      else s1
    if picked.category ≠ 0 && catRec > 0 then
      insert s2 caster (categoryKey picked.category)
        { expiryMs := now + catRec, itemId := 0,
          permanent := permanent, category := 0, spellId := spell.id }
    else s2

/-- CD-9: aura-fade conversion of a permanent hold into the timed
cooldown (Rust `start_event_cooldown`, `cooldown.rs:398-447`,
called from holder removal at `spells/aura.rs:2014-2019`; C++
`SpellAuras.cpp:6752-6758`). With no permanent spell-key hold the
store is untouched. Otherwise the held spell entry and its
category entry (held category if recorded, else the freshly
picked one) are removed and fresh timed entries start from `now`:
durations are re-picked from the held entry's item when it has one
(`heldItemRows` are that item's rows), and the COOLDOWN mod takes
exactly one of the pair (EXC-CD-8 CLOSED fade fold-in, same
blizzlike choosing `Player.cpp:21933-21937` via the
`haveToSendEvent` re-add): the spell recovery when nonzero, else
the category recovery. EXC-CD-10 CLOSED by JEF-558 CD-10: the
re-picked spell recovery takes the ranged bonus (`rangedBonus`;
the conversion is never permanent nor forced) before the same
choosing. A `+flat` mod can therefore no longer
create a timed spell entry from a zero raw recovery — the spell
half stays raw `0` when the category half takes the mod,
subject to the zero-base collection rule in `SpellModSums`. The
Rust mod calls here pass no charge-drop list (value applies, no
charge drops, exhausted gate ignored); that is sum-collection
behavior, already folded into the `cooldownMods` input. The
packet side of the C++ conversion (`Player.cpp:21950-21971`) has
no Rust send site and is not modeled (U1). The aura-holder
plumbing that decides when this runs stays outside the seam. -/
def startEventCooldown (s : Store) (now caster : Nat) (isPlayer : Bool)
    (spell : SpellCooldownInfo) (cooldownMods : SpellModSums)
    (heldItemRows : List ItemSpellRow) (rangedMs : Nat := 0) : Store :=
  match lookup s caster spell.id with
  | some held =>
      if !held.permanent then s
      else
        let picked := cooldownDurations spell
          (if held.itemId ≠ 0 then some held.itemId else none) heldItemRows
        let heldCategory :=
          if held.category ≠ 0 then held.category else picked.category
        let s1 := remove s caster spell.id
        let s2 :=
          if heldCategory ≠ 0 then remove s1 caster (categoryKey heldCategory)
          else s1
        let pickedRecovery := picked.recovery +
          rangedBonus isPlayer spell rangedMs
        let recovery :=
          if pickedRecovery > 0 then
            moddedDuration isPlayer spell cooldownMods pickedRecovery
          else picked.recovery
        let s3 :=
          if recovery > 0 then
            insert s2 caster spell.id
              { expiryMs := now + recovery, itemId := picked.itemId,
                permanent := false, category := picked.category,
                spellId := spell.id }
          else s2
        let catRecovery :=
          if pickedRecovery > 0 then picked.categoryRecovery
          else if picked.category ≠ 0 && picked.categoryRecovery > 0 then
            moddedDuration isPlayer spell cooldownMods picked.categoryRecovery
          else picked.categoryRecovery
        if picked.category ≠ 0 && picked.categoryRecovery > 0
            && catRecovery > 0 then
          insert s3 caster (categoryKey picked.category)
            { timedEntry (now + catRecovery) with spellId := spell.id }
        else s3
  | none => s

/-- One loaded login row in remaining-time form (Rust
`LoadedCooldown`, `map.rs` loaded-row record read by
`seed_cooldowns`). -/
structure LoadedRow where
  spell : Nat
  itemId : Nat
  category : Nat
  spellRemainingMs : Nat
  categoryRemainingMs : Nat
deriving DecidableEq

/-- The store with every entry of one caster dropped (Rust
`cooldowns.retain(|(guid, _), _| *guid != caster)`,
`cooldown.rs:459`). -/
def dropCaster (s : Store) (caster : Nat) : Store :=
  s.filter fun p => !(p.1 == caster)

/-- Login seeding (Rust `seed_cooldowns`, `cooldown.rs:453-483`):
the caster's existing entries are dropped wholesale — the login
reload is authoritative — then each row seeds a timed spell entry
(`now + spell_remaining`, recording the row's item and category)
and, for a nonzero category with time remaining, a timed category
entry carrying the row's spell. Seeded entries are never
permanent. -/
def seedCooldowns (s : Store) (now caster : Nat)
    (rows : List LoadedRow) : Store :=
  rows.foldl (fun acc row =>
    let acc1 :=
      if row.spellRemainingMs > 0 then
        insert acc caster row.spell
          { expiryMs := now + row.spellRemainingMs, itemId := row.itemId,
            permanent := false, category := row.category,
            spellId := row.spell }
      else acc
    if row.category ≠ 0 && row.categoryRemainingMs > 0 then
      insert acc1 caster (categoryKey row.category)
        { timedEntry (now + row.categoryRemainingMs) with
          spellId := row.spell }
    else acc1) (dropCaster s caster)

/-- The finish half of one cast (Rust `execute_cast`): add cooldowns
only — the item add when the cast used an item, the plain unforced
add otherwise — stamping FINISH time. The GCD store passes through
untouched: it was armed once at cast start and execution never
re-arms (EXC-GCD-1 closed). Takes the GCD store as an opaque input
so the start/finish split is explicit in traces. -/
def onCastFinished (g : GcdStore) (now : Nat) (s : Store) (caster : Nat)
    (isPlayer : Bool) (spell : SpellCooldownInfo)
    (cooldownMods : SpellModSums)
    (castItem : Option Nat) (itemRows : List ItemSpellRow)
    (rangedMs : Nat := 0) : GcdStore × Store :=
  let s' := match castItem with
    | some itemEntry =>
        addCooldownsItem s now caster isPlayer spell itemEntry itemRows
          cooldownMods rangedMs
    | none => addCooldowns s now caster isPlayer spell cooldownMods none
        rangedMs
  (g, s')

/-- The instant-cast combined step: start and finish share one `now`,
so arm-then-add in one fold. This is exactly
`onCastFinished (armGcd …) …` at the same `now` (see
`start_finish_eq_onCastExecuted`); CD-7: cooldowns are added for
every cast including triggered ones (C++ `SendSpellCooldown()`
inside `cast()`, `Spell.cpp:3778`, :3798); only the GCD arm
checks `triggered`. Returns the new GCD store together with
the new store. GCD and cooldown mods are separate ops (21 vs 11),
so their collected sums are separate inputs; `haste` is the
`UNIT_MOD_CAST_SPEED` read the GCD arm scales by. -/
def onCastExecuted (g : GcdStore) (caster now : Nat) (s : Store)
    (triggered isPlayer : Bool) (spell : SpellCooldownInfo)
    (gcdMods : SpellModSums) (haste : Rat) (cooldownMods : SpellModSums)
    (castItem : Option Nat) (itemRows : List ItemSpellRow)
    (rangedMs : Nat := 0) : GcdStore × Store :=
  let g' := armGcd g caster now triggered isPlayer spell gcdMods haste
  let s' := match castItem with
    | some itemEntry =>
        addCooldownsItem s now caster isPlayer spell itemEntry itemRows
          cooldownMods rangedMs
    | none => addCooldowns s now caster isPlayer spell cooldownMods none
        rangedMs
  (g', s')

/-! ## Equip on-use lockout (JEF-475) -/

/-- `ITEM_FLAG_NO_EQUIP_COOLDOWN` (`ItemPrototype.h:71`): a flagged
item seeds no equip lockout. -/
def flagNoEquipCooldown : Nat := 0x80

/-- `ITEM_SPELLTRIGGER_ON_USE` (`ItemPrototype.h:42`): the only
trigger the equip path seeds. -/
def triggerOnUse : Nat := 0

/-- Equip lockout duration: the 30 s forced add
(`Player.cpp:19043`). -/
def equipLockoutMs : Nat := 30000

/-- One item-spell row as the equip path reads it: spell id plus
trigger (Rust `ItemSpell.spell_id`/`trigger`,
`mangos-world-data/src/item_prototype.rs:118-119`). -/
structure EquipSpellRow where
  spellId : Nat
  trigger : Nat
deriving DecidableEq

/-- Equip on-use lockout (Rust `Map::apply_equip_cooldown`,
`inventory.rs`; C++ `Player::ApplyEquipCooldown`,
`Player.cpp:19024-19050`). A `0x80`-flagged item leaves the store
untouched; otherwise every row with a nonzero spell id and trigger
`ON_USE` whose spell resolves (`spellOf` is the DBC lookup: `none`
skips, as the missing-`SpellEntry` continue) seeds a forced 30 s
plain add — passive bypass, untouched guard, and the COOLDOWN mod
all inherited from `addCooldowns`. Hook placement (one call after
each `equip_apply`) is caller-side, as is the `SMSG_ITEM_COOLDOWN`
send (`Player.cpp:19045-19048`, U1 packet emission, outside the
seam). -/
def applyEquipCooldown (s : Store) (now caster : Nat) (isPlayer : Bool)
    (flags : Nat) (rows : List EquipSpellRow)
    (spellOf : Nat → Option SpellCooldownInfo)
    (cooldownMods : SpellModSums) : Store :=
  if flags &&& flagNoEquipCooldown ≠ 0 then s
  else rows.foldl (fun acc row =>
    if row.spellId ≠ 0 && row.trigger = triggerOnUse then
      match spellOf row.spellId with
      | some spell =>
          addCooldowns acc now caster isPlayer spell cooldownMods
            (some equipLockoutMs)
      | none => acc
    else acc) s

end AzerothSpec.Cooldown
