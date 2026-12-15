import AzerothSpec.CoeffCore
import AzerothSpec.Gen

/-
Proc chances — Lean 4 model (JEF-332, slice 2).

Family (JEF-425 verdict): the chance selection ladders —
the aura ladder (DBC chance, proc-event custom chance,
PPM), the item combat-spell ladder, and the weapon
enchant ladder — over the shared PPM atom and roll
boundary. Rolls are explicit inputs and the RNG draws
themselves stay out, as do all proc gating (flags,
equipment, cooldowns, charges) before the chance is
selected (JEF-425 scope notes). The item and enchant
ladders are EXC-COE-7: Rust has no
`CastItemCombatSpell` runtime, so those definitions
model the C++ Tier 1 math as the spec for the parity
fix; the effective Rust outcome today is that these
chances are never computed. This modeling choice is
flagged for coordinator adjudication.

Pins: `docs/spec-mapping.md` (P-COE-28..34 here).
Definitions model the RUST behavior branch-for-branch
where Rust has one.

Rust sources: `vmangos-rs/crates/mangos-map/src/
procs.rs`, `vmangos-rs/crates/mangos-spells/src/
entry.rs` (`ProcEventEntry`), `vmangos-rs/crates/
mangos-world-data/src/proc_events.rs` (loader).
C++ oracle: `vmangos/src/game/UnitAuraProcHandler.cpp`,
`game/Objects/Unit.cpp`, `game/Objects/Unit.h`,
`game/Objects/Player.cpp`, `Spells/SpellMgr.h`,
`shared/Util.h` (exact lines per definition).

Idealizations: the `CoeffCore` header applies. Chances
are exact `Rat` percents; a roll is an explicit `Rat`
in `[0, 100)`. There is no `NaN` here: a `NaN` custom
chance or PPM rate would take the nonzero arm on both
sides but then roll OPPOSITE ways (Rust `roll >= chance`
is false and procs, `procs.rs:1114`; C++ `chance > roll`
is false and fails, `Util.h:109`) — the JEF-425
"same-outcome" note covers negatives only. DB float
columns cannot carry `NaN` in practice; recorded as an
observation.
-/

namespace AzerothSpec.ProcChance

open AzerothSpec.CoeffCore AzerothSpec.Gen

/-- `att_type::BASE` (Rust `procs.rs:91`). -/
def attBase : Nat := 0

/-- `att_type::OFF` (Rust `procs.rs:92`). -/
def attOff : Nat := 1

/-- `att_type::RANGED` (Rust `procs.rs:93`). -/
def attRanged : Nat := 2

/-- Wrath of Cenarius aura spell id (Rust
`procs.rs:824`; C++ `UnitAuraProcHandler.cpp:287`). -/
def wrathOfCenariusId : Nat := 25906

/-- Omen of Clarity aura spell id (Rust
`procs.rs:843`; C++ `UnitAuraProcHandler.cpp:306`). -/
def omenOfClarityId : Nat := 16864

/-- One `spell_proc_event` row (Rust `ProcEventEntry`,
`entry.rs:1006-1017`; C++ `SpellProcEventEntry`,
`SpellMgr.h:43-53`). P-COE-28: the 8 fields agree in
name, order, and meaning; only `ppmRate` and
`customChance` feed the chance math. -/
structure ProcEventLite where
  schoolMask : Nat
  spellFamilyName : Nat
  spellFamilyMask : Nat × Nat × Nat
  procFlags : Nat
  procEx : Nat
  ppmRate : Rat
  customChance : Rat
  cooldown : Nat
deriving DecidableEq

/-- P-COE-28 loader column of `ppmRate` (Rust
`proc_events.rs:41`, field 8 of the SELECT at `:24-26`;
C++ `SpellMgr.cpp:308`). -/
def ppmRateColumn : Nat := 8

/-- P-COE-28 loader column of `CustomChance` (Rust
`proc_events.rs:42`, field 9). -/
def customChanceColumn : Nat := 9

/-- P-COE-31 roll boundary: a roll passes iff it is
strictly below the chance (Rust `roll_chance_f`,
`procs.rs:2027-2029`, with the fail arm phrased
`roll >= chance` at `procs.rs:1114-1116,835-839`; C++
`roll_chance_f`, `Util.h:109`). The boundary
`roll == chance` fails on both sides; a chance of 0
never passes and a chance above 100 always does, for
rolls in `[0, 100)`. -/
def rollChanceF (chance roll : Rat) : Bool :=
  roll < chance

/-- P-COE-30 PPM formula (Rust inline at
`procs.rs:1101`; C++ `GetPPMProcChance`,
`Unit.cpp:5949-5955`): a non-positive PPM never procs,
else `speedMs * ppm / 600` percent. The speed is an
explicit input entering as each side reads it — the
Rust read is `unitBaseAttackTimeMs` below. -/
def ppmProcChance (speedMs : Nat) (ppm : Rat) : Rat :=
  if ppm ≤ 0 then 0 else (speedMs : Rat) * ppm / 600

/-- The PPM speed source as Rust reads it (Rust
`unit_base_attack_time`, `procs.rs:1251-1299`): the
selected attack-time field word decoded as `f32`
(`f32ToRat`), divided back by the stored attack-speed
pct word for the attack-type slot (C++
`m_modAttackSpeedPct[att]`, `Unit.h:421`), truncated
toward zero (`truncRatToNat`) — the C++ `(uint32)`
cast — and saturated to `u32::MAX`, which is the Rust
`as u32` cast exactly (negatives and `NaN` read 0,
huge reads `u32::MAX`; a `+0.0` pct overflows a
positive field to `u32::MAX` via `+inf` — pinned,
never clamped). Off-hand takes the next field. Zero
reads 0: the old 0-to-2000 default is dropped (no
production writer emits exact `0.0`).
Rat-vs-`f32` choice (stated, JEF-434): the division is
exact-`Rat` over the two decoded words. That matches
`(field / pct) as u32` bit-for-bit except where `f32`
rounding moves the quotient across a whole-ms
boundary — `2400.0 / 1.2` reads 1999 on both sides by
such a coincidence (`f32(1.2)` is 1.2000000477, both
quotients truncate below 2000), and the model proves
no rounding theorem there. Golden vectors therefore
carry exactly-representable pcts with exact quotients
only; the 2400/1.2 fidelity pin lives in Rust
(`probe_434_division_saturation_domain`), where a
future cleanup toward 2000 fails loudly.
EXC-COE-4 (the raw-bits misread) is CLOSED by the
decoder: a 2000 ms weapon's word 1157234688 reads as
2000 ms. EXC-COE-5 (no de-haste) is CLOSED by the
division: a hasted 3000.0 ms word at 1.5x reads as
2000 ms. EXC-COE-6 (ranged read main-hand) is CLOSED
by the selection: a RANGED attack type reads the
ranged-field word (`RANGEDATTACKTIME`, the C++
`BASEATTACKTIME + 2` word per the update-field
layout). Unknown attack types keep main-hand — the
junk else-arm policy, which never occurs in
production (pinned at 99 in
`excCoe6_fixed_ranged_reads_ranged`). Inputs are
the three stored field words plus the selected pct
word, exactly as read. -/
def unitBaseAttackTimeMs (baseFieldBits offFieldBits
    rangedFieldBits attackType pctBits : Nat) : Nat :=
  let w :=
    if attackType == attOff then offFieldBits
    else if attackType == attRanged then rangedFieldBits
    else baseFieldBits
  let e := w / 2 ^ 23 % 256
  let s := w / 2 ^ 31 % 2
  let f := w % 2 ^ 23
  let pe := pctBits / 2 ^ 23 % 256
  let ps := pctBits / 2 ^ 31 % 2
  -- Non-finite pct: `NaN` poisons the quotient and
  -- `±inf` zeroes a finite field (`inf / inf` is `NaN`
  -- too) — Rust reads 0 on every arm.
  if pe == 255 then 0
  -- Zero pct: `+0.0` keeps the field sign (a positive
  -- field overflows via `+inf` to `u32::MAX`); `-0.0`
  -- flips it. Zero and `NaN` fields read 0 on both.
  else if pctBits == 0 then
    if s == 0 && w != 0 && !(e == 255 && f != 0) then
      4294967295
    else 0
  else if pctBits == 2 ^ 31 then
    if s == 1 && w != 2 ^ 31 && !(e == 255 && f != 0) then
      4294967295
    else 0
  -- Non-finite field over finite-nonzero pct: `NaN`
  -- reads 0; `±inf` keeps `u32::MAX` iff the pct sign
  -- agrees, else reads 0.
  else if e == 255 then
    if f != 0 then 0
    else if s == ps then 4294967295 else 0
  -- Finite quotient: exact `Rat` division, saturate at
  -- 2^32, truncate toward zero (negatives read 0).
  else
    let q := f32ToRat w / f32ToRat pctBits
    if 4294967296 ≤ q then 4294967295 else truncRatToNat q

/-- P-COE-29/30 aura chance ladder (Rust
`procs.rs:1089-1103`; C++
`UnitAuraProcHandler.cpp:463-474`): the flat chance is
the proc-event custom chance when an event row exists
with a nonzero value (a negative custom chance is used
as-is and can never pass, both sides), else the aura
spell's DBC proc chance; then a dealer-side PPM rate
OVERWRITES the flat chance wholesale. Victim-side
events never take the PPM arm. -/
def auraProcChance (spe : Option ProcEventLite)
    (dbcProcChance : Nat) (isVictim : Bool)
    (speedMs : Nat) : Rat :=
  let flat : Rat :=
    match spe with
    | some e =>
        if e.customChance != 0 then e.customChance
        else (dbcProcChance : Rat)
    | none => (dbcProcChance : Rat)
  match spe with
  | some e =>
      if !isVictim && e.ppmRate != 0 then
        ppmProcChance speedMs e.ppmRate
      else flat
  | none => flat

/-- P-COE-34 chance-of-success step plus roll: the
SPELLMOD_CHANCE_OF_SUCCESS sandwich runs AFTER the
ladder selects the chance and BEFORE the roll (Rust
`procs.rs:1104-1116`; C++
`UnitAuraProcHandler.cpp:477-487`). Rust double-gates
on playerhood (the call-site test plus the gate inside
`apply_spell_mod`) with the C++ `GetSpellModOwner`
outcome for players only; the pet-owner half of that
resolution is EXC-COE-8 at `CoeffCore.moddedValue`.
The ALWAYS_PROC cheat after the mod (`UnitAuraProc
Handler.cpp:480-481`) has no Rust counterpart and stays
out (U-COE-4). -/
def auraProcRolls (chance : Rat) (ownerIsPlayer :
    Bool) (ignoresCasterMods : Bool) (mods : ModSums)
    (roll : Rat) : Bool :=
  rollChanceF
    (moddedValue ownerIsPlayer ignoresCasterMods mods
      chance)
    roll

/-- The three proc-check outcomes (C++
`SpellProcEventTriggerCheck`, `UnitAuraProcHandler.cpp:
234`; Rust's `(matched, roll_failed)` pairs,
`procs.rs:970-971`). Only `rollFailed` consumed a roll,
which is what charge-burning downstream keys on. -/
inductive ProcVerdict where
  | ok
  | failed
  | rollFailed
deriving DecidableEq

/-- Gate facts for the Wrath of Cenarius pre-section,
in the order the originals test them. All are gating
inputs; only their conjunction reaches the roll. -/
structure WrathGate where
  isVictim : Bool
  procSpellMagicClass : Bool
  procSpellPositive : Bool
  normalOrCrit : Bool
  appliesAuraOnPeriodicSide : Bool
deriving DecidableEq

/-- The Wrath of Cenarius gate conjunction (Rust
`procs.rs:826-831`; C++
`UnitAuraProcHandler.cpp:290`). -/
def wrathGateOk (g : WrathGate) : Bool :=
  !g.isVictim && g.procSpellMagicClass &&
  !g.procSpellPositive && g.normalOrCrit &&
  !g.appliesAuraOnPeriodicSide

/-- P-COE-32 Wrath of Cenarius pre-section (Rust
`procs.rs:824-840`; C++
`UnitAuraProcHandler.cpp:287-296`): when the aura is
25906 and the gate passes, the DBC proc chance rolls
directly — no proc-event custom chance, no PPM, and no
CHANCE_OF_SUCCESS spell-mod on either side. When the
aura matches but the gate fails, the pre-section does
not decide (`none`): the general ladder still runs. -/
def wrathOfCenariusPreSection (auraSpellId : Nat)
    (gate : WrathGate) (dbcProcChance : Nat)
    (roll : Rat) : Option ProcVerdict :=
  if auraSpellId == wrathOfCenariusId &&
      wrathGateOk gate then
    some (if rollChanceF (dbcProcChance : Rat) roll
      then .ok else .rollFailed)
  else none

/-- P-COE-33 Omen of Clarity pre-section (Rust
`procs.rs:843-854`; C++
`UnitAuraProcHandler.cpp:306-316`): aura 16864 decides
every event itself — a spell event (or a non-melee one)
fails WITHOUT a roll, and a melee swing/ability with
no proc spell rolls a flat 10. Rust draws the 10
through the float roll (`roll_chance_f`) where C++
draws an integer (`roll_chance_u`, `Util.h:111`); the
chance value and pass region agree, and the draw is an
explicit input here. -/
def omenOfClarityPreSection (auraSpellId : Nat)
    (procSpellPresent dealMelee : Bool) (roll : Rat) :
    Option ProcVerdict :=
  if auraSpellId == omenOfClarityId then
    some (if !procSpellPresent && dealMelee then
      (if rollChanceF 10 roll then .ok else .rollFailed)
      else .failed)
  else none

/-- EXC-COE-7 item ladder (C++ `CastItemCombatSpell`
item arm, `Player.cpp:7386-7396`; NO Rust runtime —
`procs.rs:30,2741` record it unmodeled): the DBC proc
chance of the item's chance-on-hit spell, replaced by
a PPM chance at the ITEM's delay (not the unit attack
time) when the item carries a PPM rate, else replaced
by a 1-PPM default when the flat chance exceeds 100.
No spell-mod touches this arm — the asymmetry against
the enchant arm is preserved exactly. The GCD check
and extra-attack exclusion around it are gating and
stay out. -/
def itemCombatSpellChance (dbcProcChance : Nat)
    (spellPpmRate : Rat) (weaponDelayMs : Nat) : Rat :=
  if spellPpmRate != 0 then
    ppmProcChance weaponDelayMs spellPpmRate
  else if (dbcProcChance : Rat) > 100 then
    ppmProcChance weaponDelayMs 1
  else (dbcProcChance : Rat)

/-- EXC-COE-7 enchant ladder (C++ `CastItemCombatSpell`
enchant arm, `Player.cpp:7421-7429`; NO Rust runtime):
the `spell_proc_item_enchant` table PPM rate for the
proc spell wins when nonzero; else the enchant amount
is the flat chance when nonzero; else a 1-PPM default
at the item delay. SPELLMOD_CHANCE_OF_SUCCESS then
applies — on this arm only. The subject is the player
by construction (`Player::CastItemCombatSpell`), so
the players-only gate is fixed true here; the
ALWAYS_PROC cheat beside the roll stays out
(U-COE-4). -/
def enchantProcChance (tablePpmRate : Rat)
    (amount : Nat) (weaponDelayMs : Nat)
    (ignoresCasterMods : Bool) (mods : ModSums) : Rat :=
  let base : Rat :=
    if tablePpmRate != 0 then
      ppmProcChance weaponDelayMs tablePpmRate
    else if amount != 0 then (amount : Rat)
    else ppmProcChance weaponDelayMs 1
  moddedValue true ignoresCasterMods mods base

end AzerothSpec.ProcChance
