import AzerothSpec.DerivedCore
import AzerothSpec.Combat
import AzerothSpec.CoeffCore

/-
Player derived stats — Lean 4 model (JEF-333, slice 2).

Family (JEF-443 verdict): the player production rules
over the `AzerothSpec.DerivedCore` registers — equipped
item accumulation, stat/armor/resistance field writes,
health/power maxima, attack power from stats and its
fields, min/max damage, offhand gating, the materialized
combat percentages and their block read, block value,
level-up gains, and the refresh order. Pins:
P-DRV-6..18. Creature production
differs per-kind (armor agility factor, CLS attack
power, spawn bases, the 30% rule) and lives in
`AzerothSpec.CreatureStats`; mitigation is a separate
capped consumer stage in `AzerothSpec.Mitigation`.

Pins: `agent-docs/spec-mapping.md` (reqs P-DRV-1..27).
VMaNGOS C++ is Tier 1 truth; definitions model the RUST
behavior branch-for-branch, and divergences stay named
exceptions (EXC-DRV-1..32) at the exact definitions they
touch.

Rust sources: `vmangos-rs/crates/mangos-entities/src/
player.rs` (items, writes, maxima, percentages,
level-up), `.../unit.rs` (AP, damage),
`vmangos-rs/crates/mangos-map/src/spells/aura.rs`
(AP buckets), `vmangos-rs/crates/mangos-map/src/ai.rs`
(block value, bot offhand gate),
`vmangos-rs/crates/mangos-map/src/inventory.rs`
(equip hook).
C++ oracle: `vmangos/src/game/StatSystem.cpp`,
`vmangos/src/game/Objects/Player.cpp`,
`vmangos/src/game/Objects/Unit.cpp`,
`vmangos/src/game/Objects/SpellCaster.cpp`,
`vmangos/src/game/Spells/SpellAuras.cpp`,
`vmangos/src/game/Spells/SpellEffects.cpp`
(exact lines per definition).

Idealizations: the `DerivedCore` header applies. Item
rows arrive post-prototype-lookup with the equip/broken
gates as explicit flags; stat vectors use five explicit
fields in stat order (strength, agility, stamina,
intellect, spirit) instead of arrays. The Rust
float-to-`i16` AP-field cast saturates (Rust `as`
semantics) and is modeled by `toI16Saturating`.
-/

namespace AzerothSpec.PlayerStats

open AzerothSpec.DerivedCore

/-- `POWER_MANA` (Rust `unit.rs:154`). -/
def powerMana : Nat := 0

/-- `MAX_SPELL_SCHOOL` (Rust `unit.rs:165`): schools
0 normal/armor, 1 holy, 2 fire, 3 nature, 4 frost,
5 shadow, 6 arcane. -/
def maxSpellSchool : Nat := 7

/-- Holy school id (Rust literal `1` at
`player.rs:1897`). -/
def schoolHoly : Nat := 1

/-- `EQUIPMENT_SLOT_END` (Rust `player.rs:66`). -/
def equipmentSlotEnd : Nat := 19

/-- Dual-wield passive spell id (Rust `DUAL_WIELD_SPELL`,
`player.rs:157`; C++ mechanism `EffectDualWield`,
`SpellEffects.cpp:2549-2553`).
U-DRV-1: the id itself is unverified — no spell DBC or
world DB is in the worktree; the C++ flag mechanism is
verified. P-DRV-14. -/
def dualWieldSpellId : Nat := 674

/-- Parry passive spell id (Rust literal `3127` at
`player.rs:1692-1699`). U-DRV-1 as at
`dualWieldSpellId`. P-DRV-15. -/
def parrySpellId : Nat := 3127

/-- Five stat values in stat order (strength, agility,
stamina, intellect, spirit), standing in for the Rust
`[f32; MAX_STATS]` arrays. -/
structure StatVec where
  strength : Rat
  agility : Rat
  stamina : Rat
  intellect : Rat
  spirit : Rat
deriving DecidableEq

/-- All-zero stat vector (Rust array default). -/
def statVecZero : StatVec :=
  ⟨0, 0, 0, 0, 0⟩

/-- Stat-vector component by stat index (out-of-range
indexes read the spirit slot; callers supply `0..4`). -/
def statVecAt (v : StatVec) (stat : Nat) : Rat :=
  match stat with
  | 0 => v.strength
  | 1 => v.agility
  | 2 => v.stamina
  | 3 => v.intellect
  | _ => v.spirit

/-- Add `val` to one stat-vector component (indexes
past 3 land in spirit, as in `statVecAt`). -/
def statVecAdd (v : StatVec) (stat : Nat) (val : Rat) :
    StatVec :=
  match stat with
  | 0 => { v with strength := v.strength + val }
  | 1 => { v with agility := v.agility + val }
  | 2 => { v with stamina := v.stamina + val }
  | 3 => { v with intellect := v.intellect + val }
  | _ => { v with spirit := v.spirit + val }

/-- Seven resistance values in school order (0 armor,
1 holy, 2 fire, 3 nature, 4 frost, 5 shadow, 6 arcane),
standing in for `[f32; MAX_SPELL_SCHOOL]`. -/
structure ResistVec where
  normal : Rat
  holy : Rat
  fire : Rat
  nature : Rat
  frost : Rat
  shadow : Rat
  arcane : Rat
deriving DecidableEq

/-- All-zero resistance vector. -/
def resistVecZero : ResistVec :=
  ⟨0, 0, 0, 0, 0, 0, 0⟩

/-- Resistance component by school (out-of-range reads
arcane; callers supply `0..6`). -/
def resistVecAt (v : ResistVec) (school : Nat) : Rat :=
  match school with
  | 0 => v.normal
  | 1 => v.holy
  | 2 => v.fire
  | 3 => v.nature
  | 4 => v.frost
  | 5 => v.shadow
  | _ => v.arcane

/-- Add `val` to one resistance component. -/
def resistVecAdd (v : ResistVec) (school : Nat)
    (val : Rat) : ResistVec :=
  match school with
  | 0 => { v with normal := v.normal + val }
  | 1 => { v with holy := v.holy + val }
  | 2 => { v with fire := v.fire + val }
  | 3 => { v with nature := v.nature + val }
  | 4 => { v with frost := v.frost + val }
  | 5 => { v with shadow := v.shadow + val }
  | _ => { v with arcane := v.arcane + val }

/-- One prototype stat entry (extraction input; Rust
`proto.stats` at `player.rs:656`). -/
structure ItemStat where
  statType : Nat
  value : Int
deriving DecidableEq

/-- One prototype spell entry (extraction input; Rust
`proto.spells`, `ItemSpell`): only the two fields
the equip path reads. Charges/ppm/cooldowns belong
to the on-use and proc paths. -/
structure ItemSpell where
  spellId : Nat
  trigger : Nat
deriving DecidableEq

/-- One prototype damage row (extraction input; Rust
`proto.damages`, `ItemDamage`): the min/max ends plus
the school the row swings (`damage_type`). -/
structure ItemDamage where
  min : Rat
  max : Rat
  school : Nat
deriving DecidableEq

/-- One equipped-row prototype view (extraction input:
the equip-range and broken gates plus every field
`equipped_bonuses_from_rows` reads, `player.rs:636-731`).
`damages` is the full damage-row view the multi-row
weapon loop reads (EXC-DRV-17).
`spells` is the trigger-1 view the equip-spell
dispatch reads (EXC-DRV-16b). `setId` is the
`item_set` key and `inSetRange` the bag-inclusive
slot gate the set-count reads (EXC-DRV-16d).
`enchants` is the parsed row-text enchant-id view
the enchant phase reads (EXC-DRV-16a). -/
structure ItemRow where
  inEquipRange : Bool
  broken : Bool
  setId : Nat
  inSetRange : Bool
  stats : List ItemStat
  armor : Int
  block : Int
  holyRes : Int
  fireRes : Int
  natureRes : Int
  frostRes : Int
  shadowRes : Int
  arcaneRes : Int
  itemClass : Nat
  inventoryType : Nat
  slot : Nat
  damages : List ItemDamage
  delay : Nat
  spells : List ItemSpell
  enchants : List Nat
deriving DecidableEq

/-- The retained item aggregates (Rust `EquippedBonuses`,
`player.rs:567-588`). Weapon ranges and attack times use
three explicit slots: 0 main, 1 off, 2 ranged. Each
slot keeps its row-0 range (the field-fed row), its
row-0 school, the rows-1+ tail with schools, and the
live row count (EXC-DRV-17). The
enchant aggregates compose at the TOTAL position, apart
from the proto-only item bases (EXC-DRV-16a). -/
structure EquippedBonuses where
  statBase : StatVec
  posStat : StatVec
  negStat : StatVec
  healthBase : Rat
  manaBase : Rat
  armorBase : Rat
  resistBase : ResistVec
  statEnchantTotal : StatVec
  posEnchant : StatVec
  negEnchant : StatVec
  healthEnchant : Rat
  manaEnchant : Rat
  armorEnchant : Rat
  resistEnchant : ResistVec
  blockFlat : Rat
  weaponMain : Rat × Rat
  weaponOff : Rat × Rat
  weaponRanged : Rat × Rat
  weaponMainSchool : Nat
  weaponOffSchool : Nat
  weaponRangedSchool : Nat
  weaponMainTail : List ItemDamage
  weaponOffTail : List ItemDamage
  weaponRangedTail : List ItemDamage
  weaponMainCount : Nat
  weaponOffCount : Nat
  weaponRangedCount : Nat
  attackTimeMain : Rat
  attackTimeOff : Rat
  attackTimeRanged : Rat
  hasOffhandWeapon : Bool
deriving DecidableEq

/-- Empty aggregates (Rust `EquippedBonuses::default`,
`player.rs:590-606`: fists `(1, 2)`, attack times
`2000`, schools `NORMAL`, empty tails, counts 1).
Also the no-prototype-table result. -/
def equippedBonusesDefault : EquippedBonuses :=
  ⟨statVecZero, statVecZero, statVecZero, 0, 0, 0,
    resistVecZero, statVecZero, statVecZero, statVecZero,
    0, 0, 0, resistVecZero, 0, (1, 2), (1, 2), (1, 2),
    0, 0, 0, [], [], [], 1, 1, 1,
    2000, 2000, 2000, false⟩

/-- Add one stat to the base sum and the sign-picked
display half (Rust `add_stat`, `player.rs:608-616`;
the item-side half of P-DRV-4). -/
def equippedAddStat (b : EquippedBonuses) (stat : Nat)
    (val : Rat) : EquippedBonuses :=
  let b := { b with statBase := statVecAdd b.statBase stat val }
  if val > 0 then
    { b with posStat := statVecAdd b.posStat stat val }
  else
    { b with negStat := statVecAdd b.negStat stat val }

/-- Add one stat to the enchant total and the sign-picked
enchant display half (Rust `add_enchant_stat`; the C++
`ApplyStatBuffMod` half of the enchant STAT arm). -/
def equippedAddEnchantStat (b : EquippedBonuses)
    (stat : Nat) (val : Rat) : EquippedBonuses :=
  let b :=
    { b with statEnchantTotal :=
      statVecAdd b.statEnchantTotal stat val }
  if val > 0 then
    { b with posEnchant := statVecAdd b.posEnchant stat val }
  else
    { b with negEnchant := statVecAdd b.negEnchant stat val }

/-- One prototype stat entry's contribution: zero values
skip; types 0/1 feed mana/health, 3/4/5/6/7 feed
agility/strength/intellect/spirit/stamina, everything
else drops (Rust `player.rs:656-672`; C++
`ItemPrototype.h:29-35` ids match). P-DRV-6. -/
def applyItemStat (b : EquippedBonuses) (s : ItemStat) :
    EquippedBonuses :=
  if s.value = 0 then b
  else
    let val : Rat := (s.value : Rat)
    match s.statType with
    | 0 => { b with manaBase := b.manaBase + val }
    | 1 => { b with healthBase := b.healthBase + val }
    | 3 => equippedAddStat b statAgility val
    | 4 => equippedAddStat b statStrength val
    | 5 => equippedAddStat b statIntellect val
    | 6 => equippedAddStat b statSpirit val
    | 7 => equippedAddStat b statStamina val
    | _ => b

/-- Weapon attack slot for a class-2 row: ranged slot
17 counts as ranged only for inventory types 15/25/26,
slot 16 is offhand, everything else main (Rust
`player.rs:700-707`). P-DRV-6. -/
def weaponAttackSlot (slot inventoryType : Nat) : Nat :=
  let rangedWeapon : Bool :=
    inventoryType = 15 || inventoryType = 25
      || inventoryType = 26
  if slot = 17 && rangedWeapon then 2
  else if slot = 16 then 1 else 0

/-- Store a weapon damage range in one attack slot. -/
def setWeaponDamage (b : EquippedBonuses) (att : Nat)
    (range : Rat × Rat) : EquippedBonuses :=
  match att with
  | 1 => { b with weaponOff := range }
  | 2 => { b with weaponRanged := range }
  | _ => { b with weaponMain := range }

/-- Store a row-0 damage school in one attack slot
(Rust `weapon_damage_school`, EXC-DRV-17). -/
def setWeaponSchool (b : EquippedBonuses) (att : Nat)
    (school : Nat) : EquippedBonuses :=
  match att with
  | 1 => { b with weaponOffSchool := school }
  | 2 => { b with weaponRangedSchool := school }
  | _ => { b with weaponMainSchool := school }

/-- Store a rows-1+ tail in one attack slot (Rust
`weapon_damage` rows past 0, EXC-DRV-17). -/
def setWeaponTail (b : EquippedBonuses) (att : Nat)
    (tail : List ItemDamage) : EquippedBonuses :=
  match att with
  | 1 => { b with weaponOffTail := tail }
  | 2 => { b with weaponRangedTail := tail }
  | _ => { b with weaponMainTail := tail }

/-- Store a live row count in one attack slot (Rust
`weapon_damage_count`, EXC-DRV-17). -/
def setWeaponCount (b : EquippedBonuses) (att : Nat)
    (count : Nat) : EquippedBonuses :=
  match att with
  | 1 => { b with weaponOffCount := count }
  | 2 => { b with weaponRangedCount := count }
  | _ => { b with weaponMainCount := count }

/-- Live damage rows: the prefix before the first
zero-max row (the loop break, `Player.cpp:7048-7049`;
Rust `equipped_bonuses_from_rows`). -/
def liveDamageRows : List ItemDamage → List ItemDamage
  | [] => []
  | d :: ds => if d.max = 0 then [] else d :: liveDamageRows ds

/-- One weapon's row contribution: the live rows land
(row 0 as range + school, the rest as tail) and the
count is the live length floored at 1
(`Player.cpp:7061-7070`; Rust
`equipped_bonuses_from_rows`). No live rows writes
the floor only — ranges stay untouched. -/
def setWeaponRows (b : EquippedBonuses) (att : Nat)
    (damages : List ItemDamage) : EquippedBonuses :=
  let live := liveDamageRows damages
  match live with
  | [] => setWeaponCount b att 1
  | r0 :: tail =>
    setWeaponCount
      (setWeaponTail
        (setWeaponSchool (setWeaponDamage b att (r0.min, r0.max))
          att r0.school)
        att tail)
      att live.length

/-- Store a weapon delay by EQUIPMENT slot (15 main,
16 off, 17 ranged), not by attack slot (Rust
`player.rs:716-727`). P-DRV-6. -/
def setAttackTime (b : EquippedBonuses) (slot : Nat)
    (delay : Rat) : EquippedBonuses :=
  match slot with
  | 15 => { b with attackTimeMain := delay }
  | 16 => { b with attackTimeOff := delay }
  | 17 => { b with attackTimeRanged := delay }
  | _ => b

/-- One row's full contribution: stat entries, nonzero
armor/block, the six magic resists, and the class-2
weapon routing (Rust `player.rs:673-729`). The weapon
arm runs the multi-row loop over `r.damages`
(`setWeaponRows`); slot 16 sets the offhand flag even
with no live rows. P-DRV-6. -/
def applyItemRow (b : EquippedBonuses) (r : ItemRow) :
    EquippedBonuses :=
  let b := r.stats.foldl applyItemStat b
  let b :=
    if r.armor ≠ 0 then
      { b with armorBase := b.armorBase + (r.armor : Rat) }
    else b
  let b :=
    if r.block ≠ 0 then
      { b with blockFlat := b.blockFlat + (r.block : Rat) }
    else b
  let addRes (b : EquippedBonuses) (school : Nat)
      (res : Int) : EquippedBonuses :=
    if res ≠ 0 then
      { b with resistBase :=
        resistVecAdd b.resistBase school (res : Rat) }
    else b
  let b := addRes b 1 r.holyRes
  let b := addRes b 2 r.fireRes
  let b := addRes b 3 r.natureRes
  let b := addRes b 4 r.frostRes
  let b := addRes b 5 r.shadowRes
  let b := addRes b 6 r.arcaneRes
  if r.itemClass ≠ 2 then b
  else
    let att := weaponAttackSlot r.slot r.inventoryType
    let b := setWeaponRows b att r.damages
    let b :=
      if r.slot = 16 then { b with hasOffhandWeapon := true }
      else b
    if r.delay > 0 then setAttackTime b r.slot (r.delay : Rat)
    else b

/-- P-DRV-6 item accumulation over the equipped rows:
out-of-range and broken rows contribute nothing, the
rest fold in row order (Rust `equipped_bonuses_from_rows`,
`player.rs:636-731`; C++ gates `Player.cpp:6916-6923`,
`_ApplyItemBonuses` `:6968-7135` — STRUCTURAL).
EXC-DRV-16a CLOSED by the 16a fix (was: the C++
enchantment channel had no Rust input; now the
enchant effects read `ItemRow.enchants` at
`equipped_bonuses_from_rows` plus the shared
desired set, modeled by `enchantBonusesOf` +
`equipSpellsDesiredAll`).
EXC-DRV-16b CLOSED by the 16b fix (was: the C++
equip-spell channel had no Rust input; now the
trigger-1 dispatch reads `ItemRow.spells` at
`equipped_equip_spell_ids` plus the map
post-refresh, modeled by `equipSpellsDesired` +
`reconcileEquipSpells`). EXC-DRV-16c CLOSED by
the DRV-16c fix (was: the C++ ammo channel had no Rust
input; now the ammo DPS re-derives from the ammo id +
ranged-slot weapon through the compat map, modeled by
`ammoCompatible` + `ammoDpsOf`, and feeds ranged row 0
via `ammoDamageTerm` + `calculateMinMaxDamageAmmo`).
EXC-DRV-16d CLOSED by the 16d fix (was: the C++
item-set channel had no Rust input; now the set
counts read `ItemRow.setId` at
`equipped_equip_spell_ids` plus the map
post-refresh, modeled by `setPieceCount` +
`equipSpellsDesiredFull`).
EXC-DRV-17 CLOSED by the DRV-17 fix (was: only
damage row 0 was read and no per-row school was kept;
now the weapon loop reads `ItemRow.damages` into
per-slot row-0 range + school, tail, and count,
modeled by `liveDamageRows` + `setWeaponRows`, and the
send shape reads back count + schools via
`attackerStateShape`). With `hasTable = false`
the result is the default, as in Rust. -/
def equippedBonusesOf (rows : List ItemRow)
    (hasTable : Bool) : EquippedBonuses :=
  if !hasTable then equippedBonusesDefault
  else
    rows.foldl
      (fun b r =>
        if !r.inEquipRange || r.broken then b
        else applyItemRow b r)
      equippedBonusesDefault

/-- Attacker-state sub-block shape for one attack slot:
the live count plus the per-row schools in send order
(Rust `send_attacker_state`; C++
`SendAttackStateUpdate`, `Unit.cpp:4542-4554`). Row
damages are roll outcomes, not modeled — only the
count byte and the school slots. P-DRV-6. -/
def attackerStateShape (b : EquippedBonuses) (att : Nat) :
    Nat × List Nat :=
  let school0 := match att with
    | 1 => b.weaponOffSchool
    | 2 => b.weaponRangedSchool
    | _ => b.weaponMainSchool
  let tail := match att with
    | 1 => b.weaponOffTail
    | 2 => b.weaponRangedTail
    | _ => b.weaponMainTail
  let count := match att with
    | 1 => b.weaponOffCount
    | 2 => b.weaponRangedCount
    | _ => b.weaponMainCount
  (count, (school0 :: tail.map ItemDamage.school).take count)

/-- Ammo-vs-weapon compatibility (Rust
`ammo_compatible_with_weapon`, `player.rs`; C++
`Player::CheckAmmoCompatibility`, `Player.cpp:7620-7651`):
bows (2) and crossbows (18) take arrows (2), guns (3)
take bullets (3); every other weapon subclass takes
nothing. P-DRV-6. -/
def ammoCompatible (weaponSub ammoSub : Nat) : Bool :=
  match weaponSub with
  | 2 => ammoSub == 2
  | 18 => ammoSub == 2
  | 3 => ammoSub == 3
  | _ => false

/-- Equipped-ammo DPS (Rust `Player::current_ammo_dps`,
`player.rs`; C++ `Player::_ApplyAmmoBonuses`,
`Player.cpp:7596-7618`): the ammo row-0 average gated on
the projectile class (6), a usable ranged weapon
(`hasWeapon`: present, class 2, unbroken — the
`GetWeaponForAttack` nonbroken arm, `:8464-8493`, as an
extraction input), and `ammoCompatible`. Anything else
reads 0. P-DRV-6. -/
def ammoDpsOf (ammoClass ammoSub weaponClass weaponSub : Nat)
    (hasWeapon : Bool) (dmgMin dmgMax : Rat) : Rat :=
  if ammoClass == 6 && hasWeapon && weaponClass == 2
      && ammoCompatible weaponSub ammoSub then
    (dmgMin + dmgMax) / 2
  else 0

/-- `ITEM_SPELLTRIGGER_ON_EQUIP`
(`ItemPrototype.h:43`, Rust `item_prototype.rs`):
the trigger value the equip path dispatches. -/
def itemSpellTriggerOnEquip : Nat := 1

/-- One spell entry's contribution to the desired
equip-spell set: zero ids and non-1 triggers skip,
else first-occurrence dedup (Rust
`equipped_equip_spell_ids` inner arm). P-DRV-6. -/
def addEquipSpell (acc : List Nat) (s : ItemSpell) :
    List Nat :=
  if s.spellId = 0 || s.trigger != itemSpellTriggerOnEquip then acc
  else if acc.contains s.spellId then acc
  else acc ++ [s.spellId]

/-- Desired equip-spell set over the equipped rows
(Rust `equipped_equip_spell_ids`, `player.rs`;
C++ apply arm `Player.cpp:7243-7248`):
out-of-range and broken rows contribute nothing,
the rest fold spell-by-spell in row order with
first-occurrence dedup. With `hasTable = false`
the set is empty, as in Rust. P-DRV-6. -/
def equipSpellsDesired (rows : List ItemRow)
    (hasTable : Bool) : List Nat :=
  if !hasTable then []
  else
    rows.foldl
      (fun acc r =>
        if !r.inEquipRange || r.broken then acc
        else r.spells.foldl addEquipSpell acc)
      []

/-- Form stance bit for the gate (Rust
`shapeshift_cast_error`, `cooldown.rs`: form 0
reads mask 0, else bit `form - 1`). -/
def formStanceBit (form : Nat) : Nat :=
  if form = 0 then 0 else 2 ^ (form - 1)

/-- The `stancesNot` veto arm of the form gate: the
form bit hits the spell's forbidden mask (Rust
`shapeshift_cast_error` `FAILED_NOT_SHAPESHIFT`
arm; C++ `GetErrorAtShapeshiftedCast`). The full
gate also consults the form-table flags and spell
attributes in Rust — only the veto arm is modeled
(extraction residual). -/
def stanceVetoes (stancesNot form : Nat) : Bool :=
  formStanceBit form &&& stancesNot != 0

/-- Live-holder view the reconcile reads
(extraction input; Rust `AuraHolder`
`spell_id`/caster/`from_equip`/effects): `mine`
is caster-self, `fromEquip` the equip
attribution, `minimal` the effect-less
placeholder the entities refresh stages. -/
structure EquipHolder where
  spellId : Nat
  mine : Bool
  fromEquip : Bool
  minimal : Bool
deriving DecidableEq

/-- Holder kept by the remove pass: not
equip-attributed, or still wanted and already
real (Rust `equip_spell_drop_index` negation:
minimals are rebuilt real by the add arm).
`allowed` is the extraction input carrying
desired ∩ known ∩ gate-ok ∩ funnel-admitted. -/
def equipHolderKept (h : EquipHolder)
    (allowed : List Nat) : Bool :=
  !h.fromEquip || (allowed.contains h.spellId && !h.minimal)

/-- Spell already held by a live caster-self holder
of any origin (Rust held-checks in both
reconciles; C++ already-active arm,
`Player.cpp:7279-7299`). -/
def equipSpellHeld (holders : List EquipHolder)
    (spell : Nat) : Bool :=
  holders.any (fun h => h.spellId == spell && h.mine)

/-- Composed refresh end-state (Rust entities
`reconcile_equipped_spells` plus the map
post-refresh): drop equip holders outside
`allowed` (departed, unknown, or form-vetoed —
the C++ remove half, `Player.cpp:7249-7268`),
keep every other holder (on-use and foreign
holders are never `from_equip`, so the C++
on-use keep holds), and add one real holder per
allowed-but-unheld spell (the C++ triggered
item cast, `:7303`). -/
def reconcileEquipSpells (holders : List EquipHolder)
    (allowed : List Nat) : List EquipHolder :=
  let kept :=
    holders.filter (fun h => equipHolderKept h allowed)
  allowed.foldl
    (fun acc s =>
      if equipSpellHeld acc s then acc
      else
        acc
          ++ [{ spellId := s, mine := true, fromEquip := true,
                minimal := false }])
    kept

/-- One item-set threshold row (extraction input; Rust
`ItemSetEntry`, DBC `ItemSetEntry`): parallel bonus
spell / piece-threshold lists plus the skill gate.
Zero spell slots are empty, as in Rust. -/
structure ItemSetEntry where
  id : Nat
  spells : List Nat
  thresholds : List Nat
  requiredSkill : Nat
  requiredSkillRank : Nat
deriving DecidableEq

/-- One live skill value (extraction input; Rust
`SkillRow.skill` / `.value`): only the two fields
the set skill gate reads. `max` is unread. -/
structure SkillValue where
  skill : Nat
  value : Nat
deriving DecidableEq

/-- Current pure value of a skill, 0 when unknown
(Rust `equipped_set_counts` lookup). C++ reads
value + perm/temp bonuses (`GetSkillValue`);
Rust tracks no skill-bonus state, so the pure
row value is the whole gate (extraction residual). -/
def skillValueOf : List SkillValue → Nat → Nat
  | [], _ => 0
  | s :: ss, id =>
    if s.skill == id then s.value else skillValueOf ss id

/-- Whether one row counts toward one set (Rust
`equipped_set_counts` inner arm): worn in the
bag-inclusive range with a matching nonzero set
key and a passing skill gate (ungated sets always
pass). Broken rows count — the C++ set path has
no broken skip. P-DRV-6. -/
def rowCountsTowardSet (r : ItemRow) (set : ItemSetEntry)
    (skills : List SkillValue) : Bool :=
  r.inSetRange && r.setId == set.id && !(r.setId == 0)
    && (set.requiredSkill == 0
      || decide
        (set.requiredSkillRank
          ≤ skillValueOf skills set.requiredSkill))

/-- Equipped pieces toward one set (Rust
`equipped_set_counts`, one set's count): rows fold
in order, counting wears. P-DRV-6. -/
def setPieceCount (rows : List ItemRow)
    (skills : List SkillValue) (set : ItemSetEntry) : Nat :=
  rows.foldl
    (fun acc r =>
      if rowCountsTowardSet r set skills then acc + 1 else acc)
    0

/-- Insert one set row into id order (Rust
`counts.sort_by_key`, stable ascending). -/
def insertSetById (s : ItemSetEntry) :
    List ItemSetEntry → List ItemSetEntry
  | [] => [s]
  | t :: ts =>
    if s.id < t.id then s :: t :: ts
    else t :: insertSetById s ts

/-- Set rows in stable ascending id order, the order
Rust counts (and dispatches) multi-set wears. -/
def sortSetsById : List ItemSetEntry → List ItemSetEntry
  | [] => []
  | s :: ss => insertSetById s (sortSetsById ss)

/-- One threshold entry's contribution: zero spells
and unmet thresholds skip, else first-occurrence
dedup against the accumulator (Rust set arm,
`equipped_equip_spell_ids`). P-DRV-6. -/
def addSetSpell (acc : List Nat) (count spell threshold : Nat) :
    List Nat :=
  if spell = 0 || threshold > count then acc
  else if acc.contains spell then acc
  else acc ++ [spell]

/-- One set's threshold phase over its parallel
spell / threshold lists (extra entries on either
side stop the walk, as in Rust). -/
def addSetSpells (acc : List Nat) (count : Nat) :
    List Nat → List Nat → List Nat
  | [], _ => acc
  | _, [] => acc
  | spell :: spells, threshold :: thresholds =>
    addSetSpells (addSetSpell acc count spell threshold)
      count spells thresholds

/-- Full desired equip-spell set: the 16b trigger-1
phase, then the set-threshold phase over the
id-sorted table (Rust `equipped_equip_spell_ids`
both arms; C++ `AddItemsSetItem`, `Item.cpp:57-91`).
Dedup spans both phases: a row and a set naming
one spell want one holder. With `hasTable = false`
the set is empty, as in Rust. P-DRV-6. -/
def equipSpellsDesiredFull (rows : List ItemRow)
    (sets : List ItemSetEntry) (skills : List SkillValue)
    (hasTable : Bool) : List Nat :=
  if !hasTable then []
  else
    (sortSetsById sets).foldl
      (fun acc set =>
        addSetSpells acc (setPieceCount rows skills set)
          set.spells set.thresholds)
      (equipSpellsDesired rows hasTable)

/-- `ITEM_ENCHANTMENT_TYPE_NONE` (`DBCEnums.h:164`,
Rust `item_enchantment.rs`): empty effect. -/
def enchantTypeNone : Nat := 0

/-- `ITEM_ENCHANTMENT_TYPE_COMBAT_SPELL`
(`DBCEnums.h:165`): weapon proc, handled by the
combat-proc path, not the equip refresh. -/
def enchantTypeCombatSpell : Nat := 1

/-- `ITEM_ENCHANTMENT_TYPE_DAMAGE` (`DBCEnums.h:166`):
flat weapon damage (DRV-18 owns the damage-group
arms; the refresh skips this type). -/
def enchantTypeDamage : Nat := 2

/-- `ITEM_ENCHANTMENT_TYPE_EQUIP_SPELL`
(`DBCEnums.h:167`): aura spell id. -/
def enchantTypeEquipSpell : Nat := 3

/-- `ITEM_ENCHANTMENT_TYPE_RESISTANCE`
(`DBCEnums.h:168`): school in the spell-id slot
(0 armor, 1..6 the magic schools). -/
def enchantTypeResistance : Nat := 4

/-- `ITEM_ENCHANTMENT_TYPE_STAT` (`DBCEnums.h:169`):
item-mod type in the spell-id slot (0 mana,
1 health, 3..7 the five stats). -/
def enchantTypeStat : Nat := 5

/-- `ITEM_ENCHANTMENT_TYPE_TOTEM` (`DBCEnums.h:170`):
shaman Rockbiter delay-scaled damage (DRV-18 owns
the damage-group arms; the refresh skips this
type). -/
def enchantTypeTotem : Nat := 6

/-- One enchantment effect (extraction input; Rust
`ItemEnchantmentEffect`): type, flat amount, and
the spell-id slot (spell, school, or item-mod by
type). -/
structure EnchantmentEffect where
  effectType : Nat
  amount : Nat
  spellId : Nat
deriving DecidableEq

/-- One enchantment row (extraction input; Rust
`ItemEnchantmentEntry`, DBC
`SpellItemEnchantmentEntry`): three effects by id. -/
structure EnchantmentEntry where
  id : Nat
  effects : List EnchantmentEffect
deriving DecidableEq

/-- Enchant row by id; 0 and unknown ids miss (Rust
`ItemEnchantments::get` plus the C++ zero skip,
`Player.cpp:11679-11685`). -/
def enchantEntryOf : List EnchantmentEntry → Nat →
    Option EnchantmentEntry
  | [], _ => none
  | e :: es, id =>
    if e.id == id && !(id == 0) then some e
    else enchantEntryOf es id

/-- One enchant effect's contribution (Rust
`apply_enchant_effects` inner arm; C++
`Player.cpp:11696-11789`): STAT feeds the enchant
mana/health sums and the enchant total plus the
enchant display halves, RESISTANCE the enchant
armor sum at 0 and the enchant resist sums at
1..6; EQUIP_SPELL, DAMAGE, TOTEM, and every other
type skip here (the equip spell joins the desired
set; DAMAGE/TOTEM stay unimplemented for DRV-18).
P-DRV-6. -/
def applyEnchantEffect (b : EquippedBonuses)
    (e : EnchantmentEffect) : EquippedBonuses :=
  if e.effectType == enchantTypeStat then
    let val : Rat := (e.amount : Rat)
    match e.spellId with
    | 0 => { b with manaEnchant := b.manaEnchant + val }
    | 1 =>
      { b with healthEnchant := b.healthEnchant + val }
    | 3 => equippedAddEnchantStat b statAgility val
    | 4 => equippedAddEnchantStat b statStrength val
    | 5 => equippedAddEnchantStat b statIntellect val
    | 6 => equippedAddEnchantStat b statSpirit val
    | 7 => equippedAddEnchantStat b statStamina val
    | _ => b
  else if e.effectType == enchantTypeResistance then
    let val : Rat := (e.amount : Rat)
    if e.spellId == 0 then
      { b with armorEnchant := b.armorEnchant + val }
    else if e.spellId < maxSpellSchool then
      { b with resistEnchant :=
        resistVecAdd b.resistEnchant e.spellId val }
    else b
  else b

/-- One row's enchant contribution: every row-text id
resolves through the store and each effect folds
(Rust `apply_enchant_effects`; C++ slot loop,
`Player.cpp:11665-11669`). P-DRV-6. -/
def applyEnchantRow (b : EquippedBonuses) (r : ItemRow)
    (store : List EnchantmentEntry) : EquippedBonuses :=
  r.enchants.foldl
    (fun b id =>
      match enchantEntryOf store id with
      | none => b
      | some e => e.effects.foldl applyEnchantEffect b)
    b

/-- P-DRV-6 enchant accumulation over the equipped rows:
out-of-range and broken rows contribute nothing, the
rest fold in row order (Rust
`equipped_bonuses_from_rows` enchant phase; C++ gates
`Player.cpp:6916-6923`). With `hasTable = false` the
result is the default, as in Rust. -/
def enchantBonusesOf (rows : List ItemRow)
    (store : List EnchantmentEntry) (hasTable : Bool) :
    EquippedBonuses :=
  if !hasTable then equippedBonusesDefault
  else
    rows.foldl
      (fun b r =>
        if !r.inEquipRange || r.broken then b
        else applyEnchantRow b r store)
      equippedBonusesDefault

/-- Composed stat with the recomputed enchant total
(Rust `total_stat_value_extra`, `unit.rs`; C++ STAT
arm `TOTAL_VALUE`, `Player.cpp:11740-11761`): the
enchant term joins the total register after base
pct, never in `itemBase`. -/
def totalStatValueExtra (create itemBase : Rat)
    (g : StatModGroup) (extraTotal : Rat) : Rat :=
  if g.totalPct ≤ 0 then 0
  else ((create + itemBase + g.baseValue) * g.basePct
    + (g.totalValue + extraTotal)) * g.totalPct

/-- One enchant effect's equip-spell contribution: zero
ids and non-EQUIP_SPELL effects skip, else
first-occurrence dedup (Rust enchant arm,
`equipped_equip_spell_ids`). P-DRV-6. -/
def addEnchantSpell (acc : List Nat)
    (e : EnchantmentEffect) : List Nat :=
  if e.effectType != enchantTypeEquipSpell || e.spellId = 0 then acc
  else if acc.contains e.spellId then acc
  else acc ++ [e.spellId]

/-- One row's enchant-spell phase over its row-text ids
(zero and unknown ids skip, as in Rust). -/
def addRowEnchantSpells (store : List EnchantmentEntry)
    (acc : List Nat) (r : ItemRow) : List Nat :=
  r.enchants.foldl
    (fun acc id =>
      match enchantEntryOf store id with
      | none => acc
      | some e => e.effects.foldl addEnchantSpell acc)
    acc

/-- Full desired equip-spell set: the trigger-1 plus
set phases, then the enchant phase in row order (Rust
`equipped_equip_spell_ids` all three arms). Dedup
spans all phases. With `hasTable = false` the set is
empty, as in Rust. P-DRV-6. -/
def equipSpellsDesiredAll (rows : List ItemRow)
    (sets : List ItemSetEntry) (skills : List SkillValue)
    (store : List EnchantmentEntry) (hasTable : Bool) :
    List Nat :=
  if !hasTable then []
  else
    rows.foldl
      (fun acc r =>
        if !r.inEquipRange || r.broken then acc
        else addRowEnchantSpells store acc r)
      (equipSpellsDesiredFull rows sets skills hasTable)

/-- P-DRV-7 stat totals write: the composed total
truncates to the `i32` stat field (Rust
`apply_stat_bonuses`, `player.rs:1877-1882`; C++
`UpdateAllStats` loop, `StatSystem.cpp:89-96` —
EXACT). -/
def playerStatField (total : Rat) : Int :=
  truncRatToInt total

/-- Composed player stat field for one stat: P-DRV-2
composition over the item base, then the P-DRV-7
truncation. -/
def composedStatField (create itemBase : Rat)
    (g : StatModGroup) : Int :=
  playerStatField (totalStatValue create itemBase g)

/-- P-DRV-8 aura-182 intellect armor term: live
intellect times the NORMAL-masked 182 amounts in
hundredths (Rust `resist_of_stat_armor`,
`player.rs`; C++ `StatSystem.cpp:131-139` — EXC-DRV-12
CLOSED). The per-effect amounts are extraction inputs
(holder scan + `& NORMAL` gate); the factored sum is
exactly the per-effect loop in `Rat` (Rust folds in
`f32`, agreeing except sub-ulp boundary truncations).
Players only, like both implementations. -/
def resistOfStatArmor (intellect : Rat)
    (amounts : List Int) : Rat :=
  intellect * (amounts.map (fun (a : Int) => (a : Rat))).sum / 100

/-- P-DRV-8 player armor field: truncating
`armorBase + agility * 2 +` the 182 intellect term,
with the POST-WRITE agility field value (Rust
`apply_stat_bonuses`, `player.rs`; C++
`Player::UpdateArmor`, `StatSystem.cpp:127-146` —
EXACT; EXC-DRV-12 CLOSED). -/
def playerArmorField (armorBase agility intellect : Rat)
    (statAmounts : List Int) : Int :=
  truncRatToInt
    (armorBase + agility * 2
      + resistOfStatArmor intellect statAmounts)

/-- P-DRV-9 player resistance field: holy writes `0`,
every other school writes the truncating item base
(Rust `apply_stat_bonuses`, `player.rs`; C++
`StatSystem.cpp:116-125` — EXACT as a write).
EXC-DRV-12 CLOSED by the DRV-12 fix (was: the C++
resistance aura slots 83 BASE_VALUE, 142 BASE_PCT, 101
TOTAL_PCT (`SpellAuras.cpp:4452-4489`) plus 143
exclusive-max (`:4372-4418`) were unmodeled; now all
four slots compose at the `unit_resistance` read —
`Mitigation.composedResistRead` — while this field
write stays aura-free, exactly like Rust).
EXC-DRV-28 CLOSED by the DRV-28
fix (was: the C++ resist buff-mod display stores
(`Player.h:1546-1549`) were never written in Rust; now
the 22/101/143 dispatch arms write them per the oracle
sign rule and materialize zeroes them —
`DerivedCore.applyResistBuffMod` +
`DerivedCore.resistBuffModsZero`). The
negative-resistance half of this pin (EXC-DRV-3) lives
at the read in `Mitigation.rustResistanceRead`. -/
def playerResistanceField (school : Nat) (base : Rat) :
    Int :=
  if school = schoolHoly then 0 else truncRatToInt base

/-- Health bonus from stamina: the first 20 count once,
the rest tenfold (Rust `health_bonus_from_stamina`,
`player.rs:552-555`; C++ `StatSystem.cpp:148-153` —
EXACT). P-DRV-10. -/
def healthBonusFromStamina (stamina : Rat) : Rat :=
  let base : Rat := if stamina < 20 then stamina else 20
  base + (stamina - base) * 10

/-- Mana bonus from intellect: the first 20 count once,
the rest fifteenfold (Rust `mana_bonus_from_intellect`,
`player.rs:559-561`; C++ `StatSystem.cpp:155-161` —
EXACT). P-DRV-10. -/
def manaBonusFromIntellect (intellect : Rat) : Rat :=
  let base : Rat := if intellect < 20 then intellect else 20
  base + (intellect - base) * 15

/-- P-DRV-10 player max health:
`(healthBase + create + totalValue + staminaBonus)
* totalPct`, floored at `1` by the `value < 1 -> 1`
test (Rust `update_max_health`, `player.rs:1839-1851`;
C++ `UpdateMaxHealth`, `StatSystem.cpp:164-174` —
EXACT; the C++ BASE_PCT register is sourceless `1`, as
is the Rust omission). `(totalValue, totalPct)` is
`healthModifierGroups`. -/
def playerMaxHealth (healthBase create : Rat)
    (totalValue totalPct stamina : Rat) : Nat :=
  let value : Rat :=
    (healthBase + create + totalValue
      + healthBonusFromStamina stamina) * totalPct
  if value < 1 then 1 else truncRatToNat value

/-- Create-time power (Rust `create_power`,
`unit.rs:788-795`): mana takes the create mana, rage
(1) is `1000`, energy (3) is `100`, else `0`. -/
def createPower (power createMana : Nat) : Nat :=
  if power = 0 then createMana
  else if power = 1 then 1000
  else if power = 3 then 100
  else 0

/-- P-DRV-10 player max power:
`(base + create + totalValue + bonus) * totalPct` cast
to `u32`, where the intellect bonus applies only to
mana with positive create (Rust `update_max_power`,
`player.rs:1856-1869`; C++ `UpdateMaxPower`,
`StatSystem.cpp:176-191` — EXACT modulo EXC-DRV-24).
EXC-DRV-24 (named here): a negative product saturates
to `0` under the Rust `as u32` cast, where the C++
`uint32(value)` cast wraps huge; this definition is the
Rust saturation. `base` is the item mana base for mana
and `0` otherwise (caller shape, `player.rs:1824-1831`). -/
def playerMaxPower (power : Nat) (base : Rat)
    (create : Nat) (totalValue totalPct intellect : Rat) :
    Nat :=
  let bonus : Rat :=
    if power = powerMana && create > 0 then
      manaBonusFromIntellect intellect
    else 0
  truncRatToNat
    ((base + (create : Rat) + totalValue + bonus) * totalPct)

/-- P-DRV-11 attack power from stats, every class arm
(Rust `attack_power_for_stats`, `unit.rs:1216-1256`;
C++ `GetAttackPowerFromStrengthAndAgility`,
`StatSystem.cpp:193-306` — EXACT incl. the `-20`/`-10`
constants). Classes: 1 warrior, 2 paladin, 3 hunter,
4 rogue, 5 priest, 7 shaman, 8 mage, 9 warlock,
11 druid. `form` is the shapeshift byte (0 caster, 1
cat, 5 bear, 8 dire bear, `SharedDefines.h:1436-1444`);
`predMult` is the Predatory Strikes level multiplier
(DUMMY/icon-1563 amount / 100,
`StatSystem.cpp:259-268`), an extraction input the
map layer scans from the live holders. EXC-DRV-19
CLOSED by the DRV-19 fix (was: the C++ druid form
arms and Predatory Strikes absent, caster-form
defaults; now the feral ranged-0 arm, the
CAT/BEAR/DIREBEAR melee arms, and the mult input
land — the oracle scans the mult only in feral
forms, but the caster arm ignores it, so the
unconditional input is equivalent). -/
def attackPowerFromStats (classId level strength agility :
    Rat) (ranged : Bool) (form : Nat)
    (predMult : Rat) : Rat :=
  if ranged then
    if classId = 3 then level * 2 + agility * 2 - 10
    else if classId = 4 || classId = 1 then
      level + agility - 10
    else if classId = 11 then
      if form = 1 || form = 5 || form = 8 then 0
      else agility - 10
    else agility - 10
  else
    if classId = 1 || classId = 2 then
      level * 3 + strength * 2 - 20
    else if classId = 4 || classId = 3 then
      level * 2 + strength + agility - 20
    else if classId = 7 then level * 2 + strength * 2 - 20
    else if classId = 11 then
      if form = 1 then
        level * predMult + strength * 2 + agility - 20
      else if form = 5 || form = 8 then
        level * predMult + strength * 2 - 20
      else strength * 2 - 20
    else if classId = 8 || classId = 5 || classId = 9 then
      strength - 10
    else 0

/-- The Rust float-to-`i16` field cast: truncate toward
zero, saturate to `[-32768, 32767]` (Rust `as`
semantics at `aura.rs:313-317`). -/
def toI16Saturating (q : Rat) : Int :=
  let t : Int := truncRatToInt q
  if t < -32768 then -32768
  else if t > 32767 then 32767
  else t

/-- Signed AP bucket pair, positive first (Rust
`attack_power_mods[2]`; bucket index is `!positive`,
`aura.rs:306-312`). -/
structure ApBuckets where
  positive : Rat
  negative : Rat
deriving DecidableEq

/-- All-zero AP buckets. -/
def apBucketsZero : ApBuckets :=
  ⟨0, 0⟩

/-- Full AP modifier state: melee and ranged flat
buckets plus the two percent multipliers (identity 1;
C++ `m_attackPowerMods`, `Unit.h:165-169`; Rust
`attack_power_mods` / `ranged_attack_power_mods` /
`attack_power_mult`, `unit.rs:359-372`). -/
structure ApState where
  melee : ApBuckets
  ranged : ApBuckets
  multMelee : Rat
  multRanged : Rat
deriving DecidableEq

/-- All-zero AP state: empty buckets, identity mults. -/
def apStateZero : ApState :=
  ⟨⟨0, 0⟩, ⟨0, 0⟩, 1, 1⟩

/-- P-DRV-12 AP modifier write, all four aura arms
(Rust `apply_attack_power_flat` /
`apply_attack_power_pct`, `aura.rs:334-400`; C++
`HandleAttackPowerModifier`, `Unit.cpp:7845-7871`).
Ranged arms no-op for wand-users (priest/mage/warlock
bit in `wandUser`; `SharedDefines.h:102`,
`SpellAuras.cpp:5036`, `:5065`). Flat arms move the
holder-sign bucket of the melee/ranged register; pct
arms scale that index's multiplier through
`applyPercentModFloatVar`. The landing amount is the
`SPELLMOD_ATTACK_POWER`-scaled value
(`CoeffCore.spellModApply` over the collected flat/pct
totals, truncated; Rust `spell_mod_apply` at the aura
calc, `aura.rs:3617-3642`; C++ apply-time scaling,
`SpellAuras.cpp:5022-5078`). The mod-holder scan stays
caller-side (the `ModSums` precedent).
EXC-DRV-10 CLOSED by the DRV-10 fix (was: the C++
ranged-AP and AP-PCT aura arms were absent — only
melee buckets existed; now the ranged buckets and
both multipliers are modeled inputs with the wand
gate). EXC-DRV-11 CLOSED by the DRV-11(ii)
correction (was: the amount landed unscaled with no
spellmod input; now the flat/pct totals scale it).
Residual: pet/totem-caster mod-owner resolution
(the apply_spell_mod subject gate) stays open under
JEF-571. -/
def applyAttackPowerMod (s : ApState) (ranged pct : Bool)
    (positive : Bool) (amount flat pctMod : Int)
    (wandUser apply : Bool) : ApState :=
  if ranged && wandUser then s
  else
    let scaled : Int :=
      truncRatToInt (AzerothSpec.CoeffCore.spellModApply
        (amount : Rat) flat pctMod)
    if pct then
      let m : Rat :=
        applyPercentModFloatVar
          (if ranged then s.multRanged else s.multMelee)
          (scaled : Rat) apply
      if ranged then { s with multRanged := m }
      else { s with multMelee := m }
    else
      let delta : Rat :=
        if apply then (scaled : Rat) else -(scaled : Rat)
      if ranged then
        if positive then
          { s with ranged :=
            { s.ranged with positive := s.ranged.positive + delta } }
        else
          { s with ranged :=
            { s.ranged with negative := s.ranged.negative + delta } }
      else
        if positive then
          { s with melee :=
            { s.melee with positive := s.melee.positive + delta } }
        else
          { s with melee :=
            { s.melee with negative := s.melee.negative + delta } }

/-- The mult update field for one multiplier:
multiplier − 1 (Rust `apply_attack_power_pct`,
`aura.rs:380-400`; C++ `StatSystem.cpp:337-340`).
P-DRV-12. -/
def apMultField (m : Rat) : Rat :=
  m - 1

/-- The two `i16` AP-mods field halves for a bucket pair
(Rust mirror loop, `aura.rs:360-377`; C++ field writes
`StatSystem.cpp:308-351`). P-DRV-12. -/
def apModFields (b : ApBuckets) : Int × Int :=
  (toI16Saturating b.positive, toI16Saturating b.negative)

/-- Base AP field write: truncating `i32` (Rust
`apply_weapon_state`, `player.rs:1931-1938`; C++
`StatSystem.cpp:308-351`). P-DRV-12. -/
def attackPowerField (ap : Rat) : Int :=
  truncRatToInt ap

/-- P-DRV-12 total attack power: base field plus both
`i16` halves, floored at `0`, scaled by `1 + mult`
(Rust `total_attack_power`, `unit.rs:1035-1059`; C++
`GetTotalAttackPowerValue`, `Unit.cpp:8137-8162` —
EXACT on the active post-1.8.4 multiplier arm). `att`
selects the field triple in Rust (2 ranged, else
melee; offhand shares melee); the three field values
arrive extracted here, so selection is the caller's.
The ranged triple's mods halves gained their aura
writer with the DRV-10 fix (EXC-DRV-10 CLOSED at
`applyAttackPowerMod`). -/
def totalAttackPower (baseField posHalf negHalf : Int)
    (mult : Rat) : Rat :=
  let ap : Int := baseField + posHalf + negHalf
  if ap < 0 then 0 else (ap : Rat) * (1 + mult)

/-- Weapon range and attack time for one attack slot
from the retained aggregates (0 main, 1 off, else
ranged; Rust indexing at `unit.rs:1069-1077`). -/
def weaponRangeOf (b : EquippedBonuses) (att : Nat) :
    Rat × Rat :=
  match att with
  | 1 => b.weaponOff
  | 2 => b.weaponRanged
  | _ => b.weaponMain

/-- Attack-time field (raw delay times attack-speed
pct, Rust `apply_weapon_state`, `player.rs:1913-1928`)
for one attack slot. -/
def attackTimeOf (b : EquippedBonuses) (att : Nat) : Rat :=
  match att with
  | 1 => b.attackTimeOff
  | 2 => b.attackTimeRanged
  | _ => b.attackTimeMain

/-- P-DRV-13 player min/max damage with live damage
groups (Rust `calculate_min_max_damage_indexed`,
`unit.rs`; C++ `Player::CalculateMinMaxDamage`,
`StatSystem.cpp:353-446` — EXACT): `baseValue` is the
AP term on row 0 only (`:373`, with the DRV-17 past-row-0
zero); `base_pct` is the constant 1 (no C++ writer feeds
damage `BASE_PCT`); `totalValue` is the composed
per-hand total (aura + enchant, extraction inputs);
`totalPct` is the per-hand register read 0 when
non-positive (`Unit.cpp:7984-7985`; offhand starts at
0.5); `totalPhys` is the composed physical group.
`form` is the shapeshift byte (1 cat, 5 bear, 8 dire
bear take the override, `SharedDefines.h:1469-1480`);
`level` caps at 60 (`:396-398`); `disarmed` is the
`UNIT_FLAG_DISARMED` read for mainhand
(`Unit.h:976-990`); `offhandUsable` gates the offhand
range to 0/0 (`Unit.cpp:8165-8166`). Feral row 0 reads
`min(level,60) * 17/20 / 5/4 * speed` with no total
(the post-1.6.1 default, `:414-417`); feral past-row-0
reads 0/0 (`:387-393`); disarmed mainhand reads fists
1/2 with no total (`:425-430`); past row 0 the total
and physical zero (`:437-442`); compose `:444-445`.
EXC-DRV-18 CLOSED by the DRV-18 fix (was: groups,
shapeshift, and broken arms identity-only; now all
live). The ammo-DPS term sub-arm stays COVERED by the
DRV-16c fix (JEF-455 DRV-18 must not reduplicate it):
ranged row 0 adds `ammoDamageTerm`, modeled by
`calculateMinMaxDamageAmmo`. -/
def calculateMinMaxDamage (totalAp attackTimeMs
    weaponMin weaponMax : Rat) (totalValue totalPct
    totalPhys : Rat) (level : Rat) (form : Nat)
    (disarmed offhandUsable : Bool) (att index : Nat) :
    Rat × Rat :=
  let baseValue : Rat :=
    if index = 0 then totalAp / 14 * (attackTimeMs / 1000)
    else 0
  let pctRead : Rat := if totalPct ≤ 0 then 0 else totalPct
  let gatedWeapon : Rat × Rat :=
    if att = 1 && !offhandUsable then (0, 0)
    else (weaponMin, weaponMax)
  let feral : Bool := form = 1 || form = 5 || form = 8
  let capped : Rat := if level ≤ 60 then level else 60
  let speed : Rat := attackTimeMs / 1000
  let shaped : (Rat × Rat) × Rat :=
    if feral then
      if index = 0 then
        ((capped * 17 / 20 * speed, capped * 5 / 4 * speed), 0)
      else ((0, 0), totalValue)
    else if att = 0 && disarmed then ((1, 2), 0)
    else (gatedWeapon, totalValue)
  let totalRead : Rat := if index = 0 then shaped.2 else 0
  let physRead : Rat := if index = 0 then totalPhys else 0
  ((baseValue + shaped.1.1 + totalRead + physRead) * pctRead,
    (baseValue + shaped.1.2 + totalRead + physRead) * pctRead)

/-- Ranged row-0 ammo term (Rust
`UnitBase::calculate_min_max_damage_indexed`, `unit.rs`;
C++ `StatSystem.cpp:431-435`): ammo DPS × attack speed on
the ranged attack (`att = 2`) at row 0 only. P-DRV-13;
the DRV-18 ammo sub-arm, covered by the DRV-16c fix. -/
def ammoDamageTerm (ammoDps attackTimeMs : Rat)
    (att index : Nat) : Rat :=
  if att == 2 && index == 0 then ammoDps * (attackTimeMs / 1000)
  else 0

/-- Min/max damage with the ammo term: the full group
formula over weapon ends already shifted by
`ammoDamageTerm` (Rust `calculate_min_max_damage_indexed`
ammo arm; C++ `:431-435` composed under `:444-445`).
The pre-add is sound under the arm chain: the form
override discards the weapon (term included) and the
disarm arm never fires for ranged, so the term survives
exactly when the `else if att = 2 && index = 0` arm
runs. Group/form/disarm inputs pass through.
P-DRV-13. -/
def calculateMinMaxDamageAmmo (totalAp attackTimeMs
    weaponMin weaponMax ammoDps : Rat) (totalValue
    totalPct totalPhys : Rat) (level : Rat) (form : Nat)
    (disarmed offhandUsable : Bool) (att index : Nat) :
    Rat × Rat :=
  let term := ammoDamageTerm ammoDps attackTimeMs att index
  calculateMinMaxDamage totalAp attackTimeMs (weaponMin + term)
    (weaponMax + term) totalValue totalPct totalPhys level
    form disarmed offhandUsable att index

/-- P-DRV-14 player-side offhand gate: the sticky dual-wield
latch and an offhand weapon (Rust `apply_weapon_state`
reads `Player.can_dual_wield`, `player.rs:2818`; C++
`CanDualWield() && HaveOffhandWeapon()`,
`StatSystem.cpp:345-347` — STRUCTURAL, id U-DRV-1).
EXC-DRV-32 CLOSED by the DRV-32 fix: every Rust gate reads
the same latch. -/
def playerOffhandGate (latch hasOffhand : Bool) :
    Bool :=
  latch && hasOffhand

/-- P-DRV-14 bot-side offhand gate: the same latch with the
retained offhand flag (Rust
`refresh_weapon_damage_fields`, `ai.rs:4486`; the equip
gate reads the same latch, `inventory.rs:833-834`).
EXC-DRV-32 CLOSED (named here): the fix replaced the two
divergent 674 spell-knowledge reads (learned list vs bot
spellbook, which could disagree on the same unit) with
the one sticky latch. -/
def botOffhandGate (latch hasOffhandWeapon : Bool) :
    Bool :=
  hasOffhandWeapon && latch

/-- P-DRV-14 latch seed: a stored non-disabled 674 row or a
race/class default 674 (Rust `Player::dual_wield_seed`,
`player.rs:1561-1565`, run at materialize, `:1409`, and at
the create grant, `world_actor.rs:7124-7125`; C++ restores
the latch on login by re-casting stored non-disabled
passives, `Player.cpp:3758-3767`, ignoring `active`). -/
def dualWieldSeed (learned674 defaults674 : Bool) : Bool :=
  learned674 || defaults674

/-- P-DRV-14 latch step: a 674 learn sets the latch;
anything else (including unlearn) keeps it (Rust
`Player::learn_spell`, `player.rs:1581-1582`, and
`learn_spell_full`, `talents.rs:173-176`; C++
`EffectDualWield` is set-only,
`SpellEffects.cpp:2549-2553`, zero unset sites). -/
def dualWieldLatchNext (latch learn674 : Bool) : Bool :=
  latch || learn674

/-- Dodge/crit class base additions (Rust
`pct_class_base`, `player.rs:735-747`; the C++ adds live
in `StatSystem.cpp:522-568,598-631`). P-DRV-15. Decimals
exact: `0.9 = 9/10`, `3.2 = 16/5`, `0.7 = 7/10`,
`1.7 = 17/10`. -/
def pctClassBase (classId : Nat) : Rat :=
  match classId with
  | 11 => 9 / 10
  | 8 => 16 / 5
  | 2 => 7 / 10
  | 5 => 3
  | 7 => 17 / 10
  | 9 => 2
  | _ => 0

/-- Dodge agility divisors at levels 1 and 60 (Rust
`pct_dodge_rate`, `player.rs:749-762`; C++
`GetDodgeFromAgility`, `Player.cpp:5231-5273` — EXACT
tables). P-DRV-15. -/
def dodgeRate (classId : Nat) : Rat × Rat :=
  match classId with
  | 2 => (23 / 5, 20)
  | 7 => (23 / 5, 20)
  | 11 => (23 / 5, 20)
  | 8 => (129 / 10, 20)
  | 4 => (11 / 10, 29 / 2)
  | 3 => (9 / 5, 53 / 2)
  | 5 => (11, 20)
  | 9 => (42 / 5, 20)
  | 1 => (39 / 10, 20)
  | _ => (0, 0)

/-- Melee-crit agility divisors: rogue and hunter split
from dodge, every other class reuses the dodge row
(Rust `pct_crit_rate`, `player.rs:765-771`; C++
`GetMeleeCritFromAgility`, `Player.cpp:5187-5229`).
P-DRV-15. -/
def critRate (classId : Nat) : Rat × Rat :=
  match classId with
  | 4 => (11 / 5, 29)
  | 3 => (7 / 2, 53)
  | _ => dodgeRate classId

/-- Agility-over-lerped-rate quotient: `0` on the
`(0, 0)` row, else `agi / (r1*(60-L)/59 + r60*(L-1)/59)`
(Rust `interp`, `player.rs:1834-1840`). A zero lerped
divisor off the zero row follows the `Rat` division
convention; the table rows keep it positive on
`1 ≤ L ≤ 60`. P-DRV-15. -/
def agiInterp (agility level : Rat) (rates : Rat × Rat) :
    Rat :=
  if rates.1 = 0 && rates.2 = 0 then 0
  else agility
    / (rates.1 * (60 - level) / 59
      + rates.2 * (level - 1) / 59)

/-- The five percentage fields (Rust field writes at
`player.rs:1909-1913`). -/
structure CombatPercentages where
  dodge : Rat
  parry : Rat
  block : Rat
  crit : Rat
  rangedCrit : Rat
deriving DecidableEq

/-- Skill delta at 0.04/pt against the level max (Rust
`update_combat_percentages`, `player.rs:1851-1886`; C++
`(int32(skill) - int32(max)) * 0.04`,
`StatSystem.cpp:514/565/590/626`). The weapon-skill
resolution (feral max, unarmed fallback, empty ranged
reads 0) happens Rust-side; this takes the resolved
values. -/
def skillDelta (value skillMax : Int) : Rat :=
  (value - skillMax : Rat) * 4 / 100

/-- Avoidance/crit aura totals feeding the cascade
(Rust `PctAuraTotals`, `player.rs:606-619`): the
dispatch-maintained `pct_aura_*` sums
(`unit.rs:372-376`), read through
`produced_pct_totals` (`player.rs:1796-1804`) at
every cascade call site. -/
structure CombatPctAuras where
  dodge : Rat
  parry : Rat
  block : Rat
  critMelee : Rat
  critRanged : Rat
deriving DecidableEq

/-- Pct-aura ids producing the combat totals (Rust
`defines.rs:259-267` `MOD_*`; C++
`SpellAuraDefines.h:185-190`). -/
def auraModParryPercent : Nat := 47
def auraModDodgePercent : Nat := 49
def auraModBlockPercent : Nat := 51
def auraModCritPercent : Nat := 52

/-- One pct-aura effect's maintained-total contribution as
a `CombatPctAuras` delta (Rust `apply_stat_aura_mod` pct
arms, `aura.rs:470-511`; C++
`HandleAuraModParryPercent` / `HandleAuraModDodgePercent`
/ `HandleAuraModBlockPercent` /
`HandleAuraModCritPercent`, `SpellAuras.cpp:4839-4905`).
`isPlayer` gates all four arms (the oracle handlers
early-return for non-players); `fitParry`, `fitMelee`,
and `fitRanged` are the holder's precomputed weapon-fit
flags (Rust `PctFit`, `aura.rs:35-47`, evaluated in
`pct_aura_fit`, `aura.rs:562-595` — unrestricted sources
always fit, restricted sources need a fitting equipped
weapon); `apply` signs the amount (+ on apply, - on
remove). Dodge and block ignore the fit flags (plain
`GetTotalAuraModifier` sums, `Unit.cpp:3201`); parry
reads `fitParry` (`GetWeaponBasedAuraModifier`,
`StatSystem.cpp:473-496`); crit lands per arm
(`CRIT_PERCENTAGE` / `RANGED_CRIT_PERCENTAGE`
`FLAT_MOD`, `Player.h:1557`). Every other aura type
contributes nothing. -/
def pctAuraDelta (auraType : Nat) (amount : Rat)
    (isPlayer fitParry fitMelee fitRanged apply : Bool) :
    CombatPctAuras :=
  let s : Rat := if apply then amount else -amount
  if !isPlayer then ⟨0, 0, 0, 0, 0⟩
  else if auraType = auraModParryPercent then
    ⟨0, if fitParry then s else 0, 0, 0, 0⟩
  else if auraType = auraModDodgePercent then
    ⟨s, 0, 0, 0, 0⟩
  else if auraType = auraModBlockPercent then
    ⟨0, 0, s, 0, 0⟩
  else if auraType = auraModCritPercent then
    ⟨0, 0, 0, if fitMelee then s else 0,
      if fitRanged then s else 0⟩
  else ⟨0, 0, 0, 0, 0⟩

/-- Maintained-total accumulation: pointwise sum of the
stored totals with one effect delta (Rust
`apply_pct_total`, `aura.rs:517-524`, per arm; the
equip-path `recompute_pct_aura_totals`,
`aura.rs:605-651`, folds the same deltas from the live
holders, so recompute is the fixed point of incremental
maintenance). -/
def pctAuraAdd (t d : CombatPctAuras) : CombatPctAuras :=
  ⟨t.dodge + d.dodge, t.parry + d.parry,
    t.block + d.block, t.critMelee + d.critMelee,
    t.critRanged + d.critRanged⟩

/-- P-DRV-15 combat percentage cascade: class base plus
the agility quotient plus the skill delta plus the aura
total, floored at `0`; parry/block add `5` to the
defense delta and aura total under their gates (Rust
`update_combat_percentages`, `player.rs:1827-1914`,
called at materialize `:1022`, skill `:1229`/`:2452`,
and refresh `:1994`/`:2041`; C++
`StatSystem.cpp:505-631` — EXACT arms).
EXC-DRV-5 CLOSED by the cascade fix (was: fields frozen
after materialize; now every stat/skill/equip/aura
refresh re-runs the five arms).
EXC-DRV-6 CLOSED by the reader fix: the `ai.rs`
outcome-table reader now runs the gated field read
(`blockChanceRead` below — casting shut, `canBlock`
latch plus a live unbroken offhand shield with
`Block` value, then the field). Residuals: the C++
sheath gate (`SHEATH_STATE_UNARMED` reads `0`,
`Unit.cpp:2751-2752`) has no Rust readable, and the
feral-form `OFF_ATTACK` arm
(`SharedDefines.h:1469-1477`) is not sensed.
EXC-DRV-13 CLOSED by the production fix (player
half): the 47/49/51/52 dispatch arms maintain the
`pct_aura_*` sums (`pctAuraDelta`, `pctAuraAdd`), the
equip path recomputes fit, and every cascade call site
passes `produced_pct_totals()` — a refresh never zeroes
live aura percentages. Residuals: the crit weapon arm
has no cast-item gating, offhand arm, applied-flag
dedup, or broken/can-use gate (no Rust readables); the
creature half stays open (named at
`CreatureStats.creatureApAfterRefresh`; the getter-side
formulas stay EXC-CBT-10/11).
EXC-DRV-14 (named here): there is no spell-crit percent
store at all — Rust sums it live per cast
(`damage.rs:2522-2563`) where C++ maintains
`m_modSpellCritChance` (`Unit.cpp:2866-2883`); hence no
spell-crit field in `CombatPercentages` (the chance
formula gap stays EXC-CBT-5). -/
def combatPercentages (classId : Nat) (level agility : Rat)
    (knowsParry canBlock : Bool)
    (defenseValue skillMax mainWeapon rangedWeapon : Int)
    (auras : CombatPctAuras) : CombatPercentages :=
  let dDelta := skillDelta defenseValue skillMax
  let mDelta := skillDelta mainWeapon skillMax
  let rDelta := skillDelta rangedWeapon skillMax
  let dodge : Rat :=
    max (pctClassBase classId
      + agiInterp agility level (dodgeRate classId)
      + dDelta + auras.dodge) 0
  let parry : Rat :=
    if knowsParry then max (5 + dDelta + auras.parry) 0
    else 0
  let block : Rat :=
    if canBlock then max (5 + dDelta + auras.block) 0
    else 0
  let crit : Rat :=
    max (pctClassBase classId
      + agiInterp agility level (critRate classId)
      + mDelta + auras.critMelee) 0
  let rangedCrit : Rat :=
    max (pctClassBase classId
      + agiInterp agility level (critRate classId)
      + rDelta + auras.critRanged) 0
  ⟨dodge, parry, block, crit, rangedCrit⟩

/-- P-DRV-15 block-chance reader: casting reads `0`;
otherwise the `canBlock` latch plus a live unbroken
offhand shield with `Block` value (`shieldOk`) reads
the produced field, and any missing gate reads `0`
(Rust `unit_block_chance` + `offhand_block_shield`,
`ai.rs`; C++ `GetUnitBlockChance`,
`Unit.cpp:2736-2775`). EXC-DRV-6 CLOSED (residuals:
sheath state, feral-form `OFF_ATTACK` arm — named at
`combatPercentages`). -/
def blockChanceRead (casting canBlock shieldOk : Bool)
    (field : Rat) : Rat :=
  if casting then 0 else if canBlock && shieldOk then field else 0

/-- P-DRV-16 player shield block value with the PCT
factor: `(flat + strength/20 - 1) * (100 + pct)/100`,
floored at `0` by the cast guard (Rust
`unit_block_value` player arm, `ai.rs:2735-2756`; C++
`GetShieldBlockValue`, `Player.cpp:5178-5185` —
EXACT). EXC-DRV-15 CLOSED by the DRV-15 fix (was: no
PCT multiplier input; now the type-150 dispatch arm
maintains `pct_aura_shield_blockvalue`, `unit.rs:386`,
players only with no refresh gate — the oracle
refreshes nothing for this group — and the reader
multiplies `(100 + sum)/100`; single-aura exact,
stacked pct auras add rather than compound, the
DRV-13 sums precedent). The creature arm is in
`CreatureStats`. -/
def playerBlockValue (flat strength pct : Rat) : Nat :=
  let value : Rat :=
    (flat + strength / 20 - 1) * (100 + pct) / 100
  if value < 0 then 0 else truncRatToNat value

/-- P-DRV-17 level-up health gain: create-health delta
plus the truncating stamina-bonus delta, `0` when
either info row is missing (Rust `give_level`,
`player.rs:2382-2389`; C++ `GiveLevel` core,
`Player.cpp:3195-3246` -- STRUCTURAL). Stamina inputs
are the create values before/after re-basing; the
result is the signed packet gain before the caller's
`as u32` wrap. EXC-DRV-30 CLOSED by JEF-453 (refill
at `levelUpHealthRefill`, sync at
`levelUpPetSyncLevel`). -/
def levelUpHealthGain (hasRows : Bool)
    (newBaseHealth createHealth : Int)
    (newStamina createStamina : Rat) : Int :=
  if !hasRows then 0
  else (newBaseHealth - createHealth)
    + truncRatToInt (healthBonusFromStamina newStamina
      - healthBonusFromStamina createStamina)

/-- P-DRV-17 level-up mana gain: the intellect mirror
(Rust `player.rs:2391-2398`). The caller zeroes it for
non-mana power types; that gate is `reportedManaGain`. -/
def levelUpManaGain (hasRows : Bool)
    (newBaseMana createMana : Int)
    (newIntellect createIntellect : Rat) : Int :=
  if !hasRows then 0
  else (newBaseMana - createMana)
    + truncRatToInt (manaBonusFromIntellect newIntellect
      - manaBonusFromIntellect createIntellect)

/-- The reported mana gain: kept only for mana power
types (Rust `player.rs:2433-2440`). P-DRV-17. -/
def reportedManaGain (isManaPower : Bool) (gain : Int) :
    Int :=
  if isManaPower then gain else 0

/-- P-DRV-17 per-stat level gain: new create minus old
create, `0` without a level row (Rust
`player.rs:2399-2407`). EXC-DRV-30 (named here)
CLOSED by JEF-453: the C++ level-up HP refill
alive-gate and pet level sync (`Player.cpp:3239-3244`,
`:3250-3251`) are now modeled at
`levelUpHealthRefill` / `levelUpPowerRefill` /
`levelUpPetSyncLevel` alongside the gains, create
re-basing, and equipped recompute. -/
def levelUpStatGain (hasRow : Bool) (newCreate : Int)
    (create : Rat) : Int :=
  if !hasRow then 0
  else newCreate - truncRatToInt create

/-- P-DRV-17 level-up HP refill: current HP jumps to max
only when the unit is alive (Rust
`recompute_derived_stats`, `player.rs:2013-2016`; C++
`Player.cpp:3239-3240`). A dead level-up (the non-XP
`GiveLevel` path) keeps its current HP. EXC-DRV-30
CLOSED by JEF-453. -/
def levelUpHealthRefill (alive : Bool) (cur max : Nat) :
    Nat :=
  if alive then max else cur

/-- P-DRV-17 level-up power refill: mana and energy jump
to max with NO alive gate (Rust `player.rs:2017-2020`;
C++ `Player.cpp:3241-3242`) -- the function takes
no alive input at all. EXC-DRV-30 CLOSED by JEF-453. -/
def levelUpPowerRefill (max : Nat) : Nat :=
  max

/-- P-DRV-17 owner level-up pet sync
(`Pet::SynchronizeLevelWithOwner`, `Pet.cpp:2313-2333`;
Rust `Map::synchronize_pet_level_with_owner`,
`pets.rs:1257-1275`, run per level-up from
`emit_xp_outcome`, `xp.rs:260`): HUNTER pets cap to the
owner level, SUMMON pets always match it, any other pet
type keeps its level. EXC-DRV-30 CLOSED by JEF-453. -/
def levelUpPetSyncLevel (isHunter isSummon : Bool)
    (petLevel ownerLevel : Nat) : Nat :=
  if isHunter then min petLevel ownerLevel
  else if isSummon then ownerLevel
  else petLevel

/-- One refresh phase label (P-DRV-18 topology as data,
`Aura.mapTickPhaseOrder` precedent). -/
inductive RefreshPhase where
  | statTotals
  | combatPercentages
  | spellCritStore
  | maxHealth
  | maxPowers
  | weaponState
  | weaponDamageFields
deriving DecidableEq

/-- P-DRV-18 player refresh order: stat totals (with
armor/resistances inside `apply_stat_bonuses`), the
combat-percentage cascade, the spell-crit store
recompute, max health, max powers, weapon state (Rust
`refresh_derived_stats`, `player.rs`); the equip hook
recomputes aggregates first and refreshes weapon
damage fields after (`inventory.rs`), and the aura
triggers re-enter the same order (`aura.rs`). C++
cascades from `HandleStatModifier` (`Unit.cpp:7917-7971`)
and equip/remove (`Player.cpp:6916-6965`) — STRUCTURAL.
EXC-DRV-5 CLOSED by the cascade fix (was: no
percentage phase; now `.combatPercentages` runs inside
every refresh). EXC-DRV-14 CLOSED by the store fix
(was: no spell-crit maintenance; now `.spellCritStore`
recomputes inside every refresh, and regen stays out
of this order — a map-tick seam, JEF-334). -/
def playerRefreshOrder : List RefreshPhase :=
  [.statTotals, .combatPercentages, .spellCritStore, .maxHealth,
    .maxPowers, .weaponState, .weaponDamageFields]

/-- Maintained per-school spell-crit store entry (Rust
`UnitBase::spell_crit_chance`, `unit.rs`; C++
`m_modSpellCritChance`, `Unit.h:375`): normal forced `0`,
every magic school the intellect crit plus the aura-57 sum
plus the school-masked aura-71 sum (JEF-505:
`UpdateSpellCritChance`, `Unit.cpp:2875-2884`).
EXC-DRV-14 CLOSED. P-DRV-15. -/
def spellCritStoreEntry (fromIntellect : Rat) (aura57 aura71 : Int)
    (school : Nat) : Rat :=
  if school = 0 then 0
  else fromIntellect + (aura57 : Rat) + (aura71 : Rat)

/-- Store update from live words (Rust
`UnitBase::update_all_spell_crit_chances`, `unit.rs`; C++
`UpdateAllSpellCritChances`, `Unit.cpp:2887-2891`): the
intellect word converts u32->float (`GetStat`, `Unit.h:390` —
the DRV-14 stat-word read correction, modeled by the
`Nat`-to-`Rat` cast), then feeds `spellCritFromIntellect`;
no final floor. -/
def updateSpellCritStore (isPlayer : Bool) (classId : Nat)
    (intellectWord level : Nat) (aura57 aura71 : Int)
    (school : Nat) : Rat :=
  spellCritStoreEntry
    (AzerothSpec.Combat.spellCritFromIntellect isPlayer classId
      (intellectWord : Rat) level)
    aura57 aura71 school

/-- Save read: the Holy slot of the store (Rust `stats_row`,
`character_save.rs`; C++
`GetSpellCritPercent(SPELL_SCHOOL_HOLY)`,
`Player.cpp:16873`). -/
def spellCritSaveRead (isPlayer : Bool) (classId : Nat)
    (intellectWord level : Nat) (aura57 aura71 : Int) : Rat :=
  updateSpellCritStore isPlayer classId intellectWord level
    aura57 aura71 1

end AzerothSpec.PlayerStats





