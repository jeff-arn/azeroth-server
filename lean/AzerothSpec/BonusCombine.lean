import AzerothSpec.CoeffCore

/-
Spell bonus combines — Lean 4 model (JEF-332, slice 2).

Family (JEF-425 verdict): the Done/Taken x Damage/Heal
combines, the melee Taken arm, and the custom-coefficient
dispatch, over the `AzerothSpec.CoeffCore` atoms. Aura
sums, percent products, and spell-mod sums arrive as
extraction inputs; the combine algebra (flat scaling,
the dampen clamp, positivity gates, the x100 spell-mod
sandwich) is modeled exactly. Damage application past
these combines (crit, armor, absorb, dither) stays out
(JEF-425 scope notes), as do the melee Done arms and the
attack-power multiplier (melee seam, not spellpower).

Pins: `agent-docs/spec-mapping.md` (P-COE-15..25, P-COE-35).
VMaNGOS C++ is Tier 1 truth; definitions model the RUST
behavior branch-for-branch, and divergences stay named
exceptions at the exact definitions they touch.

Rust sources: `vmangos-rs/crates/mangos-map/src/spells/
damage.rs` (combines), `vmangos-rs/crates/mangos-spells/
src/entry.rs` (custom dispatch), `spells/effects.rs`
and `spells/aura.rs` (routing).
C++ oracle: `vmangos/src/game/Objects/SpellCaster.cpp`,
`game/Objects/Unit.cpp`, `Spells/SpellEntry.cpp` (exact
lines per definition).

Idealizations: the `CoeffCore` header applies. `total`,
`benefit`, and damage values are exact `Rat`; the Rust
`stack as i32 as f32` cast is the plain `Nat` value
(stack counts stay far below `2^31`). The `benefit == 0`
and template `>= 0` float tests are exact `Rat` tests:
no `NaN` exists here (a `NaN` benefit falls through on
both sides in the originals).
-/

namespace AzerothSpec.BonusCombine

open AzerothSpec.CoeffCore

/-- Seal of Command spell id (Rust `entry.rs:517`; C++
`SpellEntry.cpp:665`). -/
def sealOfCommandId : Nat := 20424

/-- Chain-spell family-mask literal `0x142` (Rust
`entry.rs:524`; C++ `SpellEntry.cpp:676` through
`IsFitToFamilyMask`, `SpellEntry.h:686`). U-COE-5: the
literal was not cross-checked against the
`SpellClassMask.h` per-bit constants. -/
def chainFamilyMask : Nat := 0x142

/-- Seal of Righteousness family-mask literal
`0x8000000` (C++ `SpellEntry.cpp:648`; the Rust comment
carries it at `entry.rs:498-499`). U-COE-5 as above. -/
def sealOfRighteousnessMask : Nat := 0x8000000

/-- Ignite family-flag bit 27, `0x08000000` (Rust
`damage.rs:157`; C++ `SpellClassMask.h:52`). P-COE-21. -/
def igniteFlagBit : Nat := 0x0800_0000

/-- Per-jump chain scaling: the coefficient times the
multiplier once per target past the first (Rust loop
`entry.rs:527-529`; C++ `SpellEntry.cpp:692-693`).
Repeated `f32` multiplication is the exact power
here. -/
def chainScale (coeff multiplier : Rat) (chainTargets :
    Nat) : Rat :=
  coeff * multiplier ^ (chainTargets - 1)

/-- The Seal of Righteousness gate the C++ dispatch
tests (family mask plus icon 25, `SpellEntry.cpp:648`),
named for EXC-COE-2: Rust `custom_coefficient` has no
such arm at all, so nothing below calls this. -/
def sealOfRighteousnessGate (s : CoeffSpell) : Bool :=
  s.spellFamilyName == familyPaladin &&
  bitTest s.spellFamilyFlags sealOfRighteousnessMask &&
  s.spellIconId == 25

/-- EXC-COE-2 contrast, NOT applied: the C++ Seal of
Righteousness custom coefficient (`SpellEntry.cpp:648-
663`): `0.10 = 1/10` by default and for a one-handed
mainhand, `0.125 = 1/8` for a two-handed one (`none`
covers the non-player and no-item cases, which keep the
default). Rust cannot express the split at the entry
seam (no equipped-weapon input, `entry.rs:496-505`), so
a gated spell falls through `customCoefficient` with its
template/default coefficient instead. The identically
named trigger-damage handler (`procs.rs:2742`) is a
different mechanism. -/
def excCoe2SealOfRighteousnessCoeff (mainhandOneHanded :
    Option Bool) : Rat :=
  match mainhandOneHanded with
  | some false => (1 / 8 : Rat)
  | _ => (1 / 10 : Rat)

/-- Custom coefficient dispatch (Rust
`custom_coefficient`, `entry.rs:507-534`; C++
`CalculateCustomCoefficient`, `SpellEntry.cpp:638-702`):
- P-COE-19: Seal of Command (paladin family, id 20424)
  replaces the coefficient outright: `0.20 = 1/5` on the
  Done part, `0.29 = 29/100` on the Taken part;
- P-COE-20: a shaman chain spell (family flags meeting
  `0x142`) past its first target scales by the chain
  multiplier — the caller-supplied post-spellmod value
  when known (`SPELLMOD_EFFECT_PAST_FIRST` is extraction,
  C++ `SpellEntry.cpp:684-688`), else effect slot 0's
  `DmgMultiplier` regardless of the effect being
  bonused (the index-0 quirk, `entry.rs:525`; C++
  `SpellEntry.cpp:678`);
- anything else passes the coefficient through.
EXC-COE-2: no Seal of Righteousness arm (gate and
values above). EXC-COE-10: the C++ paladin case has no
`break` (`SpellEntry.cpp:669-670`), so a paladin spell
matching neither seal arm falls into the shaman chain
arm when a live cast supplies targets past the first;
the Rust match requires the shaman family, modeled
here. Data reachability is U-COE-1. -/
def customCoefficient (s : CoeffSpell) (coeff : Rat)
    (donePart : Bool) (chainTargets : Nat)
    (chainMultiplier : Option Rat) : Rat :=
  if s.spellFamilyName == familyPaladin &&
      s.id == sealOfCommandId then
    if donePart then (1 / 5 : Rat) else (29 / 100 : Rat)
  else if s.spellFamilyName == familyShaman &&
      bitTest s.spellFamilyFlags chainFamilyMask &&
      chainTargets > 1 then
    chainScale coeff
      (chainMultiplier.getD (effectAt s 0).dmgMultiplier)
      chainTargets
  else coeff

/-- Spell bonus with coefficients (Rust
`spell_bonus_with_coeffs`, `damage.rs:46-82`; C++
`SpellBonusWithCoeffs`, `SpellCaster.cpp:1463-1498`):
- P-COE-16: a zero benefit returns the total untouched
  (both sides test the float benefit itself, so `-0.0`
  also passes through);
- P-COE-15: a non-negative template coefficient wins
  and skips the level penalty; otherwise the default
  coefficient (P-COE-12) and the level penalty
  (P-COE-14) apply;
- the custom dispatch runs next — EXC-COE-3: the sole
  Rust caller passes `chain_targets = 1` and no
  multiplier (`damage.rs:70`), so the P-COE-20 chain arm
  never fires on the wired path and multi-target chain
  bonuses miss their per-jump decay; the arm stays
  reachable on `customCoefficient` itself;
- P-COE-17: the coefficient passes through the
  SPELL_BONUS_DAMAGE spell-mod scaled by 100 and back.
  The mod subject is the caster for Done and the VICTIM
  for Taken on both sides (Rust `mod_subject`,
  `damage.rs:42-44`; C++ `this` at
  `SpellCaster.cpp:1484`) — preserved, not corrected;
- P-COE-18: the result is
  `total + benefit * coeff * penalty`. -/
def spellBonusWithCoeffs (s : CoeffSpell)
    (row : Option CastTimeRow) (durationColumn :
    Option Int) (effIndex : Nat) (total benefit : Rat)
    (dot donePart : Bool) (modSubjectIsPlayer : Bool)
    (bonusDamageMods : ModSums) : Rat :=
  if benefit == 0 then total
  else
    let templateCoeff :=
      (effectAt s effIndex).bonusCoefficient
    let coeff0 : Rat :=
      if templateCoeff ≥ 0 then templateCoeff
      else defaultCoefficient s row durationColumn dot
    let penalty : Rat :=
      if templateCoeff ≥ 0 then 1
      else levelPenalty s.spellLevel
    let coeff1 :=
      customCoefficient s coeff0 donePart 1 none
    let coeff2 :=
      moddedValue (modSubjectOfPlayer modSubjectIsPlayer)
        (ignoresCasterModifiers s) bonusDamageMods
        (coeff1 * 100) / 100
    total + benefit * coeff2 * penalty

/-- One damage override-class-script add (Rust
`damage.rs:195-208`; C++ `SpellCaster.cpp:1361-1382`):
scripts 4418 and 4554 add their amount; 4555 (Idol of
the Moon) adds `amount * damage / divisor` with divisor
800 direct or `100 * ticks` periodic. Observed
contrast, reported for filing: Rust skips the 4555 term
at a zero divisor (`damage.rs:203-205`, reachable when
`auraMaxTicks` is 0); C++ divides anyway
(`SpellCaster.cpp:1379`), making the total infinite or
`NaN` in float. Rust is modeled. The (miscValue,
amount) pairs are the affected-holder scan result
(extraction). -/
def overrideDamageTerm (damage : Rat) (dot : Bool)
    (ticks : Nat) : Nat × Int → Rat
  | (4418, amount) => (amount : Rat)
  | (4554, amount) => (amount : Rat)
  | (4555, amount) =>
      let divisor : Rat :=
        if dot then 100 * (ticks : Rat) else 800
      if divisor != 0 then (amount : Rat) * damage / divisor
      else 0
  | _ => 0

/-- The damage override fold, in holder order. -/
def overrideDamageAdds (mods : List (Nat × Int))
    (damage : Rat) (dot : Bool) (ticks : Nat) : Rat :=
  mods.foldl (fun acc m =>
    acc + overrideDamageTerm damage dot ticks m) 0

/-- One healing override-class-script add (Rust
`damage.rs:805-809`; C++ `SpellCaster.cpp:1223-1228`):
4415 adds `amount / 4` (float division on both sides —
the C++ modifier amount is a `float`), 3736 adds its
amount. -/
def overrideHealTerm : Nat × Int → Rat
  | (4415, amount) => (amount : Rat) / 4
  | (3736, amount) => (amount : Rat)
  | _ => 0

/-- The healing override fold, in holder order. -/
def overrideHealAdds (mods : List (Nat × Int)) : Rat :=
  mods.foldl (fun acc m => acc + overrideHealTerm m) 0

/-- Hunter-pet happiness Done factor (Rust
`damage.rs:212-223`; C++ happiness states,
`SpellCaster.cpp:1386-1402`): at or above 666000 the
factor is `1.25 = 5/4`, below 333000 it is
`0.75 = 3/4`, between (or not a hunter pet) 1. The
happiness value and pet facts are extraction inputs. -/
def hunterPetHappinessFactor (isHunterPet : Bool)
    (happiness : Nat) : Rat :=
  if !isHunterPet then 1
  else if happiness ≥ 666000 then (5 / 4 : Rat)
  else if happiness < 333000 then (3 / 4 : Rat)
  else 1

/-- P-COE-24 totem delegation subject: when the caster
is a totem with a living distinct owner, the Done
combines re-run with the OWNER's input bundle (Rust
`totem_bonus_owner`, `damage.rs:751-756`, recursions at
`:140-151` and `:776-786`; C++ `SpellCaster.cpp:1189-
1191,1304-1307`). The owner resolution (totem test,
owner distinct and alive) is extraction; this names the
selected subject the bundles are built for. Order note:
Rust delegates before the P-COE-22 gates where C++
damage gates run first (`SpellCaster.cpp:1292-1308`) —
same outcome, since the recursion re-checks the same
gates on the same spell. -/
def bonusSubject (totemOwner : Option Nat) (caster :
    Nat) : Nat :=
  totemOwner.getD caster

/-- Extraction bundle for `spellDamageBonusDone`. The
percent factors stay separate so the Rust product order
is pinned in the definition. -/
structure DamageDoneInputs where
  damage : Rat
  /-- Whether the creature-rank rate arm applies
  (creature caster not a player-owned pet). -/
  creatureRankApplies : Bool
  creatureRankMod : Rat
  /-- `spell_done_pct_school` result. -/
  schoolPctDone : Rat
  /-- `MOD_DAMAGE_DONE_VERSUS` multiplier product. -/
  versusMultiplier : Rat
  /-- `MOD_DAMAGE_DONE_CREATURE` flat sum. -/
  doneCreatureFlat : Int
  overrideMods : List (Nat × Int)
  isHunterPet : Bool
  happiness : Nat
  /-- `spell_base_damage_bonus_done` result (extraction;
  its stat-percent truncation is outside this seam). -/
  benefit : Rat
  stack : Nat
  dot : Bool
  casterIsPlayer : Bool
  bonusDamageMods : ModSums
  /-- `SPELLMOD_DOT` or `SPELLMOD_DAMAGE` sums by `dot`
  (op selection is pinned in the definition; both
  bundles ride so the selection is exercised). -/
  damageMods : ModSums
  dotMods : ModSums
deriving DecidableEq

/-- Damage-bonus Done, magic arm (Rust
`spell_damage_bonus_done`, `damage.rs:125-246`; C++
`SpellDamageBonusDone`, `SpellCaster.cpp:1286-1428`),
with post-delegation inputs (P-COE-24):
- P-COE-22 gates run first: fixed damage or
  ignore-caster-modifiers returns the damage; an Ignite
  spell (mage family, flag bit 27) returns it too, its
  modifiers already included;
- the Done percent product composes creature rank,
  school percent, versus multiplier, and the happiness
  factor; the flat total is the creature-versus sum
  plus the override fold;
- P-COE-23: the bonused flat goes through
  `spellBonusWithCoeffs`, then
  `(damage + total * stack) * mod`, the DOT/DAMAGE
  spell-mod, and the `> 0` gate.
The C++ `DIRECT_DAMAGE` early return
(`SpellCaster.cpp:1288`) is unreachable on spell paths
on both sides (JEF-425 scope notes). -/
def spellDamageBonusDone (s : CoeffSpell)
    (row : Option CastTimeRow) (durationColumn :
    Option Int) (effIndex : Nat)
    (inp : DamageDoneInputs) : Rat :=
  if bitTest s.custom customFixedDamage ||
      ignoresCasterModifiers s then inp.damage
  else if s.spellFamilyName == familyMage &&
      bitTest s.spellFamilyFlags igniteFlagBit then
    inp.damage
  else
    let rankFactor : Rat :=
      if inp.creatureRankApplies then inp.creatureRankMod
      else 1
    let doneTotalMod : Rat :=
      rankFactor * inp.schoolPctDone *
        inp.versusMultiplier *
        hunterPetHappinessFactor inp.isHunterPet
          inp.happiness
    let doneTotal0 : Rat :=
      (inp.doneCreatureFlat : Rat) +
        overrideDamageAdds inp.overrideMods inp.damage
          inp.dot (auraMaxTicks s durationColumn)
    let doneTotal :=
      spellBonusWithCoeffs s row durationColumn effIndex
        doneTotal0 inp.benefit inp.dot true
        inp.casterIsPlayer inp.bonusDamageMods
    let out0 : Rat :=
      (inp.damage + doneTotal * (inp.stack : Rat)) *
        doneTotalMod
    let mods :=
      if inp.dot then inp.dotMods else inp.damageMods
    let out1 :=
      moddedValue (modSubjectOfPlayer inp.casterIsPlayer)
        (ignoresCasterModifiers s) mods out0
    if out1 > 0 then out1 else 0

/-- Extraction bundle for `spellDamageBonusTaken`. -/
structure DamageTakenInputs where
  damage : Rat
  /-- `MOD_DAMAGE_TAKEN` flat sum under the school
  mask. -/
  takenFlatSum : Int
  /-- `MOD_DAMAGE_PERCENT_TAKEN` multiplier product. -/
  takenTotalMod : Rat
  stack : Nat
  dot : Bool
  /-- The spell-mod subject is the victim (P-COE-17
  note). -/
  victimIsPlayer : Bool
  bonusDamageMods : ModSums
deriving DecidableEq

/-- Damage-bonus Taken (Rust
`spell_damage_bonus_taken`, `damage.rs:250-289`; C++
`SpellDamageBonusTaken`, `Unit.cpp:5344-5367`):
- the P-COE-22 ex4 gate returns the damage;
- P-COE-23: the flat sum goes through
  `spellBonusWithCoeffs` from a zero total, scales by
  the stack, clamps below at `-(damage / 2)` (the
  dampen-magic clamp), then `(damage + flat) * mod`
  with the `> 0` gate.
EXC-COE-9 lives in the mask behind both input sums
(`CoeffCore.schoolMask`): C++ forms the percent product
under the live mask and the flat sum under the proto
mask (`Unit.cpp:5349-5356`); Rust forms both under the
proto mask. -/
def spellDamageBonusTaken (s : CoeffSpell)
    (row : Option CastTimeRow) (durationColumn :
    Option Int) (effIndex : Nat)
    (inp : DamageTakenInputs) : Rat :=
  if bitTest s.attributesEx4 attrEx4IgnoreTaken then
    inp.damage
  else
    let flat0 :=
      spellBonusWithCoeffs s row durationColumn effIndex
        0 (inp.takenFlatSum : Rat) inp.dot false
        inp.victimIsPlayer inp.bonusDamageMods
    let flat1 := flat0 * (inp.stack : Rat)
    let flat2 : Rat :=
      if flat1 < 0 && -flat1 > inp.damage / 2 then
        -(inp.damage / 2)
      else flat1
    let out := (inp.damage + flat2) * inp.takenTotalMod
    if out > 0 then out else 0

/-- Extraction bundle for `meleeDamageBonusTaken`.
Both attack-type arms ride so the in-model selection
by damage class is exercised. -/
structure MeleeTakenInputs where
  damage : Rat
  /-- `MOD_MELEE_DAMAGE_TAKEN` flat sum. -/
  meleeFlat : Int
  /-- `MOD_RANGED_DAMAGE_TAKEN` flat sum. -/
  rangedFlat : Int
  /-- `MOD_DAMAGE_TAKEN` flat sum under the school
  mask. -/
  schoolFlat : Int
  /-- `MOD_DAMAGE_PERCENT_TAKEN` product. -/
  schoolPct : Rat
  /-- `MOD_MELEE_DAMAGE_TAKEN_PCT` product. -/
  meleePct : Rat
  /-- `MOD_RANGED_DAMAGE_TAKEN_PCT` product. -/
  rangedPct : Rat
  stack : Nat
  dot : Bool
  victimIsPlayer : Bool
  bonusDamageMods : ModSums
deriving DecidableEq

/-- P-COE-25 melee damage-bonus Taken (Rust
`melee_damage_bonus_taken`, `damage.rs:302-376`; C++
`MeleeDamageBonusTaken` spell path, `Unit.cpp:5837-
5909`):
- the P-COE-22 ex4 gate, then the Seal of Command /
  Righteousness exception (id 20424, or paladin family
  with melee damage class — those bonuses already carry
  their coefficient);
- flat and percent arms select melee vs ranged by the
  spell damage class; the school-mask sums are plain
  (the spell proto is always present on this path, so
  the C++ dampen-magic arm at `Unit.cpp:5870-5877` is
  unreachable, exactly as the Rust comment records);
- a weapon-based spell (not a DoT, no SCHOOL_DAMAGE
  effect) keeps the flat unscaled; anything else scales
  it through `spellBonusWithCoeffs`; the stack then
  multiplies, and unlike the magic Taken there is NO
  `-(damage / 2)` clamp before the `> 0` gate.
Two C++ shapes have no Rust counterpart on any caller
and stay out per the JEF-425 scope notes: the
`pdamage == 0` early return (`Unit.cpp:5842-5843`;
Rust callers never reach here at zero) and the
white-swing off-hand flat zeroing (`Unit.cpp:5902-
5903`; adjacent melee seam). EXC-COE-9 sits in the mask
behind the sums as on the magic arm. -/
def meleeDamageBonusTaken (s : CoeffSpell)
    (row : Option CastTimeRow) (durationColumn :
    Option Int) (effIndex : Nat)
    (inp : MeleeTakenInputs) : Rat :=
  if bitTest s.attributesEx4 attrEx4IgnoreTaken then
    inp.damage
  else if s.id == sealOfCommandId ||
      (s.spellFamilyName == familyPaladin &&
        s.dmgClass == dmgClassMelee) then inp.damage
  else
    let ranged := s.dmgClass == dmgClassRanged
    let attackFlat : Int :=
      if ranged then inp.rangedFlat else inp.meleeFlat
    let flatSum : Int := attackFlat + inp.schoolFlat
    let attackPct : Rat :=
      if ranged then inp.rangedPct else inp.meleePct
    let takenTotalMod : Rat := inp.schoolPct * attackPct
    let weaponBased :=
      !inp.dot && !hasSchoolDamageEffect s
    let flat0 : Rat :=
      if weaponBased then (flatSum : Rat)
      else
        spellBonusWithCoeffs s row durationColumn
          effIndex 0 (flatSum : Rat) inp.dot false
          inp.victimIsPlayer inp.bonusDamageMods
    let flat1 := flat0 * (inp.stack : Rat)
    let out := (inp.damage + flat1) * takenTotalMod
    if out > 0 then out else 0

/-- Extraction bundle for `spellHealingBonusDone`. -/
structure HealDoneInputs where
  heal : Rat
  overrideMods : List (Nat × Int)
  /-- `spell_base_healing_bonus_done` result. -/
  benefit : Rat
  /-- `MOD_HEALING_DONE_PERCENT` multiplier product. -/
  doneTotalMod : Rat
  stack : Nat
  dot : Bool
  casterIsPlayer : Bool
  bonusDamageMods : ModSums
  damageMods : ModSums
  dotMods : ModSums
deriving DecidableEq

/-- Healing-bonus Done (Rust
`spell_healing_bonus_done`, `damage.rs:761-836`; C++
`SpellHealingBonusDone`, `SpellCaster.cpp:1184-1252`),
with post-delegation inputs (P-COE-24):
- P-COE-22 heal gate: a NONE-class passive, fixed
  damage, or ignore-caster-modifiers spell returns the
  heal floored at 0 (this gate's return shape differs
  from the damage gates);
- P-COE-23: `(heal + total * stack) * mod`, the
  DOT/DAMAGE spell-mod, and the `< 0` gate. -/
def spellHealingBonusDone (s : CoeffSpell)
    (row : Option CastTimeRow) (durationColumn :
    Option Int) (effIndex : Nat)
    (inp : HealDoneInputs) : Rat :=
  let gated :=
    (s.dmgClass == dmgClassNone &&
      bitTest s.attributes attrPassive) ||
    bitTest s.custom customFixedDamage ||
    ignoresCasterModifiers s
  if gated then (if inp.heal < 0 then 0 else inp.heal)
  else
    let doneTotal0 := overrideHealAdds inp.overrideMods
    let doneTotal :=
      spellBonusWithCoeffs s row durationColumn effIndex
        doneTotal0 inp.benefit inp.dot true
        inp.casterIsPlayer inp.bonusDamageMods
    let out0 : Rat :=
      (inp.heal + doneTotal * (inp.stack : Rat)) *
        inp.doneTotalMod
    let mods :=
      if inp.dot then inp.dotMods else inp.damageMods
    let out1 :=
      moddedValue (modSubjectOfPlayer inp.casterIsPlayer)
        (ignoresCasterModifiers s) mods out0
    if out1 < 0 then 0 else out1

/-- The healing-percent Taken factor: the most negative
and most positive `MOD_HEALING_PCT` amounts each
contribute one `(100 + v) / 100` factor when nonzero
(Rust `damage.rs:850-858` over `max_aura_modifier`;
C++ `Unit.cpp:5496-5502`). The two extrema are
extraction inputs. -/
def healingPctFactor (minval maxval : Int) : Rat :=
  let afterMin : Rat :=
    if minval != 0 then (100 + (minval : Rat)) / 100
    else 1
  if maxval != 0 then
    afterMin * ((100 + (maxval : Rat)) / 100)
  else afterMin

/-- The Healing Way product: each listed dummy amount
contributes `(amount + 100) / 100` (Rust
`damage.rs:873`). Which holders qualify (victim-side
spell 29203 dummies) is extraction; the spell-side gate
is in `spellHealingBonusTaken`. -/
def healingWayFactor (amounts : List Int) : Rat :=
  amounts.foldl (fun acc (a : Int) =>
    acc * (((a : Rat) + 100) / 100)) 1

/-- One Blessing of Light dummy add: effect index 0
pays on a Holy Light-bit spell, index 1 on a Flash-bit
spell (Rust `damage.rs:896-900`; C++ `Unit.cpp:5535-
5539`). U-COE-5: the flag-bit literals (`0x80000000`,
`0x2000`, holder-side `0x10000000`) were not
cross-checked against `SpellClassMask.h`. -/
def blessingOfLightTerm (s : CoeffSpell) :
    Nat × Int → Rat
  | (idx, amount) =>
      if (bitTest s.spellFamilyFlags 0x8000_0000 &&
          idx == 0) ||
          (bitTest s.spellFamilyFlags 0x2000 &&
          idx == 1) then (amount : Rat)
      else 0

/-- The Blessing of Light flat adds, gated on a paladin
spell carrying either heal bit (Rust `damage.rs:883-
903`; C++ `Unit.cpp:5527-5542`). The pairs are the
(effect index, amount) of qualifying dummy effects on
blessing holders (source mask and visual 300 are
extraction-side filters, as is the holder scan). -/
def blessingOfLightAdds (s : CoeffSpell)
    (dummies : List (Nat × Int)) : Rat :=
  if s.spellFamilyName == familyPaladin &&
      (bitTest s.spellFamilyFlags 0x2000 ||
        bitTest s.spellFamilyFlags 0x8000_0000) then
    dummies.foldl (fun acc d =>
      acc + blessingOfLightTerm s d) 0
  else 0

/-- Extraction bundle for `spellHealingBonusTaken`. -/
structure HealTakenInputs where
  heal : Rat
  healingPctMin : Int
  healingPctMax : Int
  healingWayAmounts : List Int
  /-- `MOD_HEALING` flat sum under the school mask. -/
  takenFlatSum : Int
  blessingDummies : List (Nat × Int)
  stack : Nat
  dot : Bool
  victimIsPlayer : Bool
  bonusDamageMods : ModSums
deriving DecidableEq

/-- Healing-bonus Taken (Rust
`spell_healing_bonus_taken`, `damage.rs:840-920`; C++
`SpellHealingBonusTaken`, `Unit.cpp:5491-5553`), in
exact order: the healing-percent extrema fold; a
NONE-class spell returns `heal * factor` floored at 0
BEFORE the Healing Way arm (shaman family, flag bit
`0x40` — U-COE-5 literal) and the Blessing of Light
adds reach the flat; then P-COE-23 as on the damage
Taken (coefficients, stack, `-(heal / 2)` clamp,
combine, `< 0` gate). -/
def spellHealingBonusTaken (s : CoeffSpell)
    (row : Option CastTimeRow) (durationColumn :
    Option Int) (effIndex : Nat)
    (inp : HealTakenInputs) : Rat :=
  let pctFactor :=
    healingPctFactor inp.healingPctMin inp.healingPctMax
  if s.dmgClass == dmgClassNone then
    let out := inp.heal * pctFactor
    if out < 0 then 0 else out
  else
    let wayFactor : Rat :=
      if s.spellFamilyName == familyShaman &&
          bitTest s.spellFamilyFlags 0x40 then
        healingWayFactor inp.healingWayAmounts
      else 1
    let takenTotalMod : Rat := pctFactor * wayFactor
    let flatSum : Rat :=
      (inp.takenFlatSum : Rat) +
        blessingOfLightAdds s inp.blessingDummies
    let flat0 :=
      spellBonusWithCoeffs s row durationColumn effIndex
        0 flatSum inp.dot false inp.victimIsPlayer
        inp.bonusDamageMods
    let flat1 := flat0 * (inp.stack : Rat)
    let flat2 : Rat :=
      if flat1 < 0 && -flat1 > inp.heal / 2 then
        -(inp.heal / 2)
      else flat1
    let out := (inp.heal + flat2) * takenTotalMod
    if out < 0 then 0 else out

/-- P-COE-35 direct routing: a direct hit runs Done
then Taken, both at `dot = false`, `stack = 1` (Rust
direct call shape, e.g. `effects.rs:1796-1814`). The
bundles' own `dot`/`stack` fields are overridden, so
the forced values are pinned here rather than at the
extraction. -/
def directDamageBonus (s : CoeffSpell)
    (row : Option CastTimeRow) (durationColumn :
    Option Int) (effIndex : Nat)
    (doneInp : DamageDoneInputs)
    (takenInp : DamageTakenInputs) : Rat :=
  let done := spellDamageBonusDone s row durationColumn
    effIndex { doneInp with dot := false, stack := 1 }
  spellDamageBonusTaken s row durationColumn effIndex
    { takenInp with damage := done, dot := false, stack := 1 }

/-- P-COE-35 apply-time periodic damage snapshot: Done
runs once at application with `dot = true`,
`stack = 1`, and the result is stored in the holder
(Rust `aura.rs:2550-2560`). -/
def applySnapshotDamageDone (s : CoeffSpell)
    (row : Option CastTimeRow) (durationColumn :
    Option Int) (effIndex : Nat)
    (inp : DamageDoneInputs) : Rat :=
  spellDamageBonusDone s row durationColumn effIndex
    { inp with dot := true, stack := 1 }

/-- P-COE-35 apply-time periodic heal snapshot: the
healing Done arm at `dot = true`, `stack = 1` (Rust
`aura.rs:2561-2570`). -/
def applySnapshotHealingDone (s : CoeffSpell)
    (row : Option CastTimeRow) (durationColumn :
    Option Int) (effIndex : Nat)
    (inp : HealDoneInputs) : Rat :=
  spellHealingBonusDone s row durationColumn effIndex
    { inp with dot := true, stack := 1 }

/-- Which snapshot an applied periodic effect takes
(Rust `aura.rs:2541-2573`): a melee-class spell takes
none (its Done is folded into the weapon-based tick
seam); PERIODIC_DAMAGE, PERIODIC_LEECH, and
PERIODIC_HEALTH_FUNNEL snapshot damage Done;
PERIODIC_HEAL snapshots healing Done; any other aura
snapshots nothing. -/
inductive SnapshotRoute where
  | damage
  | heal
  | none
deriving DecidableEq

/-- The P-COE-35 snapshot selection above. -/
def snapshotRoute (dmgClass applyAuraName : Nat) :
    SnapshotRoute :=
  if isMeleeDamageClass dmgClass then .none
  else if applyAuraName == auraPeriodicDamage ||
      applyAuraName == auraPeriodicLeech ||
      applyAuraName == auraPeriodicHealthFunnel then
    .damage
  else if applyAuraName == auraPeriodicHeal then .heal
  else .none

/-- P-COE-35 periodic tick routing: a tick applies
Taken only, at `dot = true` and the holder's stack
(supplied in the bundle) — the magic arm for magic
spells, the melee arm for melee/ranged damage classes
(Rust `damage.rs:947-979`: Done lives in the apply-time
snapshot and must not run again per tick). -/
def periodicTickBonus (s : CoeffSpell)
    (row : Option CastTimeRow) (durationColumn :
    Option Int) (effIndex : Nat)
    (magicInp : DamageTakenInputs)
    (meleeInp : MeleeTakenInputs) : Rat :=
  if isMeleeDamageClass s.dmgClass then
    meleeDamageBonusTaken s row durationColumn effIndex
      { meleeInp with dot := true }
  else
    spellDamageBonusTaken s row durationColumn effIndex
      { magicInp with dot := true }

end AzerothSpec.BonusCombine
