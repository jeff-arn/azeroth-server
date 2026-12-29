/-
Threat table manager — Lean 4 model (threat seam JEF-329,
slice JEF-384).

Pins: each definition is pinned in its doc comment to the Rust
source and to the C++ parity oracle (VMaNGOS is Tier 1 truth;
see `agent-docs/spec-mapping.md`, reqs P-THR-1..P-THR-27). This file
models the RUST behavior branch-for-branch: the `mangos-threat`
crate state machine first, then its live `mangos-map` wiring
where a pin covers one. Where Rust and C++ diverge, the
divergence stays a named exception (EXC-THR-1..EXC-THR-18,
inventory JEF-383) recorded at the exact definition it
touches; nothing is smoothed toward either side. Theorems
over this model and the trace comparison against Rust are
the following slices (JEF-385, JEF-386).

One-model verdict (inventory JEF-383): ONE ordered-list state
serves transitions, victim selection, and the hated-by
fan-outs, so there are no submodels. Timer verdict from the
same inventory: reuse of the timer core is DENIED. There are
no duration or timer fields in the Rust crate (all three
files) or in the C++ `Threat/` files; the C++ fixate shape
is taunt-target priority in target selection, and taunt
expiry is aura-holder expiry in the aura seam. Threat
therefore models taunt as apply and fade EVENTS (`tauntApply`,
`tauntFadeOut`, the C'Thun head), never as a countdown, and
the future DRT is UNTIMED op sequences: no `now_ms` exists
in this seam.

Rust sources:
* Threat crate: `vmangos-rs/crates/mangos-threat/src/lib.rs`
  (spell facts, host trait, `calc_threat`),
  `.../src/manager.rs` (one creature's table),
  `.../src/hated_by.rs` (back-reference fan-outs).
* Live wiring: `vmangos-rs/crates/mangos-map/src/ai.rs`
  (production host :921-995, add wrappers :1685-1780,
  selection and evade :2160-2176, evade wipe :2247-2248,
  delete list :2281-2285, reset :1228-1251),
  `spells/damage.rs` (spell facts :1345-1371, heal, assist,
  bonus-threat :1382-1523, damage threat :1702-1714 and
  :1873-1915, kill path :1922, :2025-2045, school modifier
  :2313-2356), `spells/aura.rs` (total-threat capture
  :720-758 and :1950-1986), `spells/effects.rs` (flat
  threat effect :1502-1514), `target_select.rs` (taunt
  casters :242-254), `content/cai_aq_temple.rs` (C'Thun
  taunt head :6721-6742), `battlegrounds.rs` (purge
  :1708-1717), `scripts.rs` (percent wrapper :3409-3423).

C++ oracle (all under `vmangos/src/game/`): `Threat/`
`ThreatManager.h`, `ThreatManager.cpp`,
`HostileRefManager.h`, `HostileRefManager.cpp`, plus the
call-site files named at each live definition (`Objects/`
`Unit.cpp`, `Spells/Spell.cpp`, `Spells/SpellAuras.cpp`,
`Spells/SpellEffects.cpp`, `Spells/SpellDefines.h`, boss
script `boss_cthun.cpp` per the inventory).

Substrate, uniform across the file:

* A unit is its GUID as an unbounded `Nat` (Rust
  `ObjectGuid`). Whether a GUID is a player, a creature,
  alive, or targetable is never read off the number here;
  those facts enter through `ThreatHost` or as explicit
  predicate inputs at the live definitions, exactly where
  Rust asks the map.
* Threat is exact `Rat` (Rust and C++ `f32`): decimal
  constants take their exact decimal value (`1.1` is
  `11/10`, `1.3` is `13/10`, `0.25` is `1/4`), operation
  order is written as the sources write it (percent is
  `threat * percent / 100`), and binary rounding is not
  modeled. There is no NaN in `Rat`; see U-THR-1 at
  `sortDescending`. Percents are `Int` (Rust `i32`), school
  masks and spell ids are `Nat` (Rust `u32`; no wrap arm is
  reachable on 1.12.1 data, see U-THR-6).
* `ThreatHost` mirrors the Rust trait: the thirteen world
  queries are fields. Twelve are plain functions. The
  pet-owner query is a finite table `petOwners` (pet GUID
  to owner GUID, first match wins) instead of a function,
  because the entry-add pet hook recurses along owner
  links: with a table, every acyclic chain is at most the
  table length, which supplies the totality bound in
  `petRegisterGo` with no behavior change on any acyclic
  host (a cyclic owner table has no Rust counterpart:
  ownership is a forest, and the Rust recursion would not
  terminate on one). The production map host is modeled
  separately as `liveThreatHost`, stub for stub.
* The manager state is two ordered entry lists (online,
  offline) with the online dirty flag, exactly the Rust
  `Vec` containers. List order is observable everywhere
  Rust makes it observable: creation appends, container
  moves append, sorting is stable descending, and
  selection scans in list order. The hated-by side is an
  attacker list plus a manager table (association list,
  first key wins); where Rust iterates its AI map to find
  haters, the map order enters as the table order.
* Damage and healing AMOUNTS are inputs (inventory scope):
  what is modeled is how an amount becomes, divides, and
  accumulates threat, never the damage or heal formula
  that produced the amount. Aura-holder scans likewise
  enter as flattened effect lists and collected results.
* EXC-THR-17 (structural, named once here and at
  `HostileRef`): the Rust state is GUID-keyed rows in
  `Vec`s, while the C++ state is a linked-reference graph
  whose validity and unlink events drive transitions
  (ThreatManager.h:119-146 and the link callbacks). The
  model follows the Rust rows; Rust's manual sync points
  (`noteHater`, `forgetHater`) replace the link callbacks
  and, per EXC-THR-13, have no production callers.

Explicitly OUT of this seam: damage and heal amount
formulas, the spell-mod holder scan behind a threat
spell-mod result (the result enters as a function at the
call sites that use it), aura apply and expiry itself
(taunt apply and fade are the events it emits here),
movement, chase, and evade consequences past the
selection result, script target picks other than the
C'Thun taunt head (P-THR-24), and the VG threat feed.
Unresolved items U-THR-1..U-THR-6 from the inventory stay
unresolved here and are named at the definitions they
touch.
-/

import AzerothSpec.ExecuteGate

namespace AzerothSpec.Threat

/-! ## Vocabulary and substrate -/

/-- `SPELL_SCHOOL_MASK_NONE` (Rust `mangos-threat` lib.rs:25;
C++ `SPELL_SCHOOL_MASK_NONE`, SpellDefines.h, used at
ThreatManager.h:205). -/
def schoolMaskNone : Nat := 0

/-- `SPELL_SCHOOL_MASK_NORMAL`, physical (Rust lib.rs:27;
C++ `SPELL_SCHOOL_MASK_NORMAL`, the assist default school
at HostileRefManager.cpp:66). -/
def schoolMaskNormal : Nat := 1

/-- `SPELL_ATTR_EX_NO_THREAT` bit value `0x400` (Rust
`threat_spell_for`, damage.rs:1368; C++ `SPELL_ATTR_EX_NO_THREAT`,
SpellDefines.h:754 per the inventory, read at
ThreatManager.cpp:404). -/
def spellAttrExNoThreat : Nat := 0x400

/-- `SPELL_ATTR_EX4_NO_HELPFUL_THREAT` bit value `0x8`
(Rust damage.rs:1369 and the local copy at :1447; C++
SpellDefines.h:936 per the inventory, read at
HostileRefManager.cpp:58). -/
def spellAttrEx4NoHelpfulThreat : Nat := 0x8

/-- EXC-THR-10 record (named exception): the
`SPELL_ATTR_EX4_NO_HARMFUL_THREAT` bit value `0x10`
(C++ gate in `Unit::AddThreat`, Unit.cpp:7530-7538). Rust
drops the gate entirely: `ThreatSpell` has no field for it
(lib.rs:32-40) and no add path tests it. The value is
recorded here only; no definition below reads it, as in
Rust. -/
def excThr10SpellAttrEx4NoHarmfulThreat : Nat := 0x10

/-- `SPELL_AURA_MOD_THREAT` aura id 10 (Rust
`mangos-spells/src/defines.rs:137-141`; C++ handler table
SpellAuras.cpp:74, handler :3777). -/
def auraModThreat : Nat := 10

/-- `SPELL_AURA_MOD_TAUNT` aura id 11 (Rust defines.rs:135;
C++ SpellAuras.cpp:75, handler `HandleModTaunt` :3829-3857
per the inventory). -/
def auraModTaunt : Nat := 11

/-- `SPELL_AURA_MOD_TOTAL_THREAT` aura id 103 (Rust
defines.rs:142-147; C++ SpellAuras.cpp:167, handler :3810). -/
def auraModTotalThreat : Nat := 103

/-- `SPELL_AURA_MOD_CRITICAL_THREAT` aura id 183 (Rust
defines.rs:148-153; C++ read through the aura multiplier
in `CalcThreat`, ThreatManager.cpp:47). Recorded for trace
fidelity; the multiplier itself enters through
`ThreatHost.critThreatMultiplier`. -/
def auraModCriticalThreat : Nat := 183

/-- `spellmod::THREAT` op id 2 (Rust defines.rs:374; C++
`SPELLMOD_THREAT` at Spell.cpp:1510-1516 per the
inventory). Recorded for trace fidelity; threat spell-mod
results enter as function inputs at their call sites. -/
def spellmodThreat : Nat := 2

/-- Spell effect id 63, flat threat (Rust `effect::THREAT`,
defines.rs:7, dispatched at effects.rs:1502; C++
`SPELL_EFFECT_THREAT` handler SpellEffects.cpp:3401-3412). -/
def effectThreat : Nat := 63

/-- Spell effect id 114, taunt (C++ `SpellEffects.cpp:
3254-3293` per the inventory). EXC-THR-3, ARM A closed: Rust
dispatches it (`effect::ATTACK_ME` arm, effects.rs:1527-1578,
modeled by `effectTauntStep`); ARM E closed: the none-arm
evade gate (ai.rs:2321-2336, modeled by
`callerEvadeStep`); ARM BC closed: the MOD_TAUNT aura
capture (aura.rs add/remove arms driving the ai.rs
wrappers, modeled by `tauntAuraApplyStep` /
`tauntAuraFadeStep`); ARM D closed: the taunt-first
selection head (modeled by `liveSelectVictim`) plus the
mirrored GM-taunter gates. The exception is CLOSED. -/
def excThr3EffectTaunt : Nat := 114

/-- `CLASS_PALADIN` value 2 (Rust heal assist local,
damage.rs:1400; C++ `CLASS_PALADIN` at Spell.cpp:1510-1516
per the inventory). -/
def classPaladin : Nat := 2

/-- Arcane Shroud spell 26400, one of the two level-scaled
`MOD_THREAT` spells (Rust damage.rs:2346-2347; C++
SpellAuras.cpp:3788-3792). -/
def arcaneShroudSpell : Nat := 26400

/-- Eye of Diminution spell 28862 (Rust damage.rs:2348-2349;
C++ SpellAuras.cpp:3793-3797). -/
def eyeOfDiminutionSpell : Nat := 28862

/-- The melee-range switch factor `1.1` as an exact decimal
(Rust manager.rs:214, :526, :531; C++ `1.1f` at
ThreatManager.cpp:327, :334, :512). -/
def meleeSwitchFactor : Rat := 11 / 10

/-- The at-range switch factor `1.3` (Rust manager.rs:530;
C++ `1.3f` at ThreatManager.cpp:334). -/
def rangedSwitchFactor : Rat := 13 / 10

/-- P-THR-22 (record): the spell facts the threat code reads
(Rust `ThreatSpell`, lib.rs:29-40: id, school mask, the
`NO_THREAT` bit, the `NO_HELPFUL_THREAT` bit; C++
`SpellEntry` attribute reads at ThreatManager.cpp:404 and
HostileRefManager.cpp:58, school mask
HostileRefManager.cpp:66). EXC-THR-10 is named here: the
C++ `NO_HARMFUL_THREAT` bit (Unit.cpp:7530-7538) has no
field, so no Rust add path can test it. -/
structure ThreatSpell where
  /-- Spell id, for spell mods. -/
  id : Nat
  /-- School mask. -/
  schoolMask : Nat
  /-- `NO_THREAT`: may only add to existing references. -/
  noThreat : Bool
  /-- `NO_HELPFUL_THREAT`: assist fan-outs do nothing. -/
  noHelpfulThreat : Bool
deriving DecidableEq

/-- Gated-add decision (Rust `AddDecision`, lib.rs:97-106;
the three C++ outcomes inside `ThreatManager::addThreat`,
ThreatManager.cpp:372-405: proceed, drop at :380-389,
zero the assist threat at :395-401). -/
inductive AddDecision
  | allow
  | reject
  | zeroedAssist
deriving DecidableEq

/-- One threat-table row (Rust `HostileRef`, lib.rs:42-51;
C++ `HostileReference` fields ThreatManager.h:142-146).
EXC-THR-17 is named here: Rust addresses the row by GUID
value in a `Vec`, while the C++ row is a node in a
linked-reference graph (ThreatManager.h:50, callbacks
at ThreatManager.cpp:70-79); validity and destroy events
of that graph have no Rust counterpart and no field here. -/
structure HostileRef where
  /-- The hated unit. -/
  target : Nat
  /-- Current threat value. -/
  threat : Rat
  /-- Stored temporary modifier (taunt, total-threat). -/
  tempModifier : Rat
  /-- Online flag; the entry lives in the matching list. -/
  online : Bool
  /-- Accessibility flag. See P-THR-27 at
  `updateOnlineStatusOf`: refresh always writes `false`
  and nothing in production writes `true` after creation. -/
  accessible : Bool
deriving DecidableEq

/-- Fresh row at creation: online and accessible, zero
temp modifier (Rust `HostileRef::new`, lib.rs:53-64; C++
constructor ThreatManager.cpp:58-66). -/
def newHostileRef (target : Nat) (threat : Rat) : HostileRef :=
  { target := target, threat := threat, tempModifier := 0,
    online := true, accessible := true }

/-- One entry container with its dirty flag (Rust
`Container`, manager.rs:10-14; C++ `ThreatContainer`,
ThreatManager.h:154-188). -/
structure Container where
  /-- Rows in list order. -/
  entries : List HostileRef
  /-- Sort-needed flag. Only the online container's flag
  is ever set or read in Rust; the offline flag is carried
  for shape, as in both sources. -/
  dirty : Bool
deriving DecidableEq

/-- Empty container (Rust `Container::default`,
manager.rs:54-55; C++ `ThreatContainer()`,
ThreatManager.h:169). -/
def emptyContainer : Container :=
  { entries := [], dirty := false }

/-- One creature's threat table (Rust `ThreatManager`,
manager.rs:40-46; C++ `ThreatManager`,
ThreatManager.h:235-239). -/
structure Manager where
  /-- The creature owning the table. -/
  owner : Nat
  /-- The remembered victim, if any. -/
  currentVictim : Option Nat
  /-- Online (attackable) rows in current order. -/
  online : Container
  /-- Offline rows in current order. -/
  offline : Container
deriving DecidableEq

/-- Fresh empty table for `owner` (Rust
`ThreatManager::new`, manager.rs:49-57; C++ constructor
ThreatManager.cpp:359). EXC-THR-18 is named here: the C++
debug assertion that the owner is a creature unit
(ThreatManager.cpp:391, in the gated add) has no Rust
counterpart, so any GUID may own a modeled table, as in
Rust; who gets a table in production is EXC-THR-11 at
`ensureManager`. -/
def newManager (owner : Nat) : Manager :=
  { owner := owner, currentVictim := none,
    online := emptyContainer, offline := emptyContainer }

/-- The world-query surface (Rust `ThreatHost` trait,
lib.rs:108-161; each field names its C++ read). The trait
itself is exact against the C++ call sites (P-THR-5,
P-THR-13); the production implementation is stubbed, see
`liveThreatHost` for EXC-THR-1, 4, 5, 6, 7, 8, 9, 12. -/
structure ThreatHost where
  /-- Spell threat modification for the hated unit
  (lib.rs:111-113; C++ `ApplySpellMod(SPELLMOD_THREAT)`,
  ThreatManager.cpp:43-44). Args: hated, spell id, threat. -/
  spellmodThreat : Nat -> Nat -> Rat -> Rat
  /-- Critical-threat multiplier by school mask
  (lib.rs:115-116; C++ ThreatManager.cpp:47).
  Args: hated, school mask. -/
  critThreatMultiplier : Nat -> Nat -> Rat
  /-- Total threat modifier (lib.rs:118-119; C++
  `ApplyTotalThreatModifier`, ThreatManager.cpp:50,
  Unit.cpp:7515-7526). Args: hated, threat, school mask. -/
  applyTotalThreatModifier : Nat -> Rat -> Nat -> Rat
  /-- Gated-add decision (lib.rs:121-125; C++
  ThreatManager.cpp:383-401). Args: table owner, victim,
  is-assist flag. -/
  addGate : Nat -> Nat -> Bool -> AddDecision
  /-- Direct-add gate (lib.rs:127-129; C++
  ThreatManager.cpp:409). Args: table owner, victim. -/
  directGate : Nat -> Nat -> Bool
  /-- GM-player test for new references (lib.rs:131-133;
  C++ ThreatManager.cpp:424-425). Arg: victim. -/
  isGamemasterPlayer : Nat -> Bool
  /-- Online refresh result (lib.rs:135-137; C++
  ThreatManager.cpp:119-138). Args: table owner, victim. -/
  refreshOnline : Nat -> Nat -> Bool
  /-- Pet-owner links as a finite table (the trait query
  `pet_owner_to_register`, lib.rs:139-141; C++
  ThreatManager.cpp:108-113). First matching row wins.
  The table form bounds the pet-chain recursion; see the
  file header. -/
  petOwners : List (Nat × Nat)
  /-- Out-of-threat-area test (lib.rs:143-144; C++
  ThreatManager.cpp:294, :297-298, leash body
  Creature.cpp:2664-2686 per the inventory).
  Args: attacker, target. -/
  outOfThreatArea : Nat -> Nat -> Bool
  /-- Valid-attack-target test (lib.rs:146-147; C++
  ThreatManager.cpp:295, body Object.cpp:3570-3635 per
  the inventory). Args: attacker, target. -/
  validAttackTarget : Nat -> Nat -> Bool
  /-- Second-choice target test (lib.rs:149-153; C++
  ThreatManager.cpp:308-322). Args: attacker, target. -/
  lowPriorityTarget : Nat -> Nat -> Bool
  /-- Melee reach test for the 110% arm (lib.rs:155-157;
  C++ ThreatManager.cpp:334). Args: attacker, target. -/
  canReachWithMelee : Nat -> Nat -> Bool
  /-- Faction id for faction deletes (lib.rs:159-160;
  C++ HostileRefManager.cpp:139). Arg: unit. -/
  factionId : Nat -> Nat

/-- Pet-owner lookup in the host table, first match wins
(Rust query `pet_owner_to_register`, lib.rs:139-141; C++
`getTarget()->GetOwner()` plus targetable test,
ThreatManager.cpp:108-113). EXC-THR-8 (production stub:
always `none`) is named at `liveThreatHost`, not here. -/
def petOwnerToRegister (host : ThreatHost) (victim : Nat) :
    Option Nat :=
  match host.petOwners.find? (fun row => row.1 = victim) with
  | some row => some row.2
  | none => none

/-- P-THR-16/17 (record): a unit's hated-by back-reference
list (Rust `HatedByList`, hated_by.rs:19-24; C++
`HostileRefManager`, HostileRefManager.h:35-74).
EXC-THR-13 is named here: in production this list is dead
(no storage on units, no sync callers); the live fan-outs
scan manager tables instead, see `liveAssistThreat`.
EXC-THR-17 also touches this record: `attackers` is a
manually synced GUID list where C++ maintains the link
graph itself (HostileRefManager.h:60, link callbacks
ThreatManager.cpp:70-79). -/
structure HatedBy where
  /-- The hated unit. -/
  owner : Nat
  /-- Attackers linking to it, in link order. -/
  attackers : List Nat
deriving DecidableEq

/-- Empty hated-by list (Rust `HatedByList::new`,
hated_by.rs:27-33; C++ `HostileRefManager(Unit*)`,
HostileRefManager.cpp:28). -/
def newHatedBy (owner : Nat) : HatedBy :=
  { owner := owner, attackers := [] }

/-- The manager table a fan-out resolves attackers through:
(owner GUID, table) rows, first key wins (Rust
`ThreatManagerResolver`, hated_by.rs:13-17; C++ resolves
through each link's source manager,
HostileRefManager.cpp:66 and passim). Row order is also
the live map-scan order where Rust iterates its AI map
(ai.rs:1778-1784, damage.rs:1454-1459). -/
abbrev ManagerTable : Type := List (Nat × Manager)

/-! ## Entry-list primitives -/

/-- First row for `target` in list order (Rust
`Container::get` over `find`, manager.rs:21-23; C++
`getReferenceByTarget` scan, ThreatManager.cpp:201-218). -/
def findRef (target : Nat) : List HostileRef -> Option HostileRef
  | [] => none
  | e :: rest => if e.target = target then some e else findRef target rest

/-- Whether a list holds a row for `target` (Rust
`Container::find` position test, manager.rs:17-19; C++
ThreatManager.cpp:201-218). -/
def hasRef (entries : List HostileRef) (target : Nat) : Bool :=
  (findRef target entries).isSome

/-- Rewrite the first row for `target`, keep order (Rust
`locate_mut` indexing through `Container::find`,
manager.rs:154-162; C++ mutates the found reference in
place, ThreatManager.cpp:223-232). -/
def updateFirstRef (target : Nat) (f : HostileRef -> HostileRef) :
    List HostileRef -> List HostileRef
  | [] => []
  | e :: rest =>
      if e.target = target then f e :: rest
      else e :: updateFirstRef target f rest

/-- Remove the first row for `target`, keep order (Rust
`Vec::remove` at the found position, manager.rs:218-220,
:227-229, :271-273; C++ list erase through the container
`remove`, ThreatManager.h:162). Reachable states hold at
most one row per target across both containers. -/
def removeFirstRef (target : Nat) : List HostileRef -> List HostileRef
  | [] => []
  | e :: rest =>
      if e.target = target then rest
      else e :: removeFirstRef target rest

/-- Non-negative clamp on a stored threat value (Rust
manager.rs:170-171; C++ ThreatManager.cpp:94-96). Only the
entry add clamps; deltas, temp modifiers, and percents
are never clamped on their own. U-THR-1 touches this
definition: both sources pass a NaN through the `< 0`
test unchanged, and no NaN source was found in the
inventory; `Rat` has no NaN, so the case is unmodeled. -/
def clampThreat (t : Rat) : Rat :=
  if t < 0 then 0 else t

/-- P-THR-3: the dirty-on-change rule (Rust
manager.rs:179-185; C++ threat-change event,
ThreatManager.cpp:495-498): the current victim losing
threat, or anyone else gaining it, can change the order.
The caller applies this only for a nonzero delta; a zero
delta yields `false` from this predicate as well. -/
def threatensOrder (isCurrent : Bool) (delta : Rat) : Bool :=
  (isCurrent && delta < 0) || (!isCurrent && delta > 0)

/-- Insert one row into a descending list after every row
whose threat is at least its own (the stability step of
Rust `sort_by`, manager.rs:29-33; C++ `list::sort` with
the `>` predicate, ThreatManager.cpp:252-256). -/
def insertDescending (x : HostileRef) : List HostileRef -> List HostileRef
  | [] => [x]
  | y :: ys =>
      if y.threat < x.threat then x :: y :: ys
      else y :: insertDescending x ys

/-- P-THR-12 (order half): stable descending sort by
threat (Rust stable `sort_by` descending,
manager.rs:29-33; C++ stable `list::sort`,
ThreatManager.cpp:261-266). Equal-threat rows keep their
prior order on both sides. U-THR-1 is named here: under a
NaN threat, Rust orders the pair `Equal` (manager.rs:32)
while the C++ `>` predicate orders it false both ways,
which `list::sort` need not survive; no NaN source exists
and `Rat` cannot form one, so the orders agree here. -/
def sortDescending (entries : List HostileRef) : List HostileRef :=
  entries.foldl (fun acc e => insertDescending e acc) []

/-- P-THR-12 (flag half): container update sorts only
when dirty and longer than one row, and clears the flag
either way (Rust manager.rs:27-36; C++
ThreatManager.cpp:261-266). -/
def containerUpdate (c : Container) : Container :=
  { entries := if c.dirty && c.entries.length > 1
      then sortDescending c.entries else c.entries,
    dirty := false }

/-! ## Manager lookups (P-THR-15) -/

/-- P-THR-15: online-row lookup (Rust `reference_by_target`,
manager.rs:119-123 over the online container; C++
`getReferenceByTarget` on the online container,
ThreatManager.cpp:201-218 with :460, :475). -/
def referenceByTarget (m : Manager) (victim : Nat) : Option HostileRef :=
  findRef victim m.online.entries

/-- P-THR-15: lookup across both containers, online first
(Rust `find_reference`, manager.rs:125-130; C++ has no
single helper: call sites search the online then the
offline container, ThreatManager.cpp:412-415,
:448-450). -/
def findReference (m : Manager) (victim : Nat) : Option HostileRef :=
  match findRef victim m.online.entries with
  | some r => some r
  | none => findRef victim m.offline.entries

/-- P-THR-15: threat value for a victim, default zero;
offline rows count only when asked (Rust `get_threat`,
manager.rs:140-152; C++ `getThreat`,
ThreatManager.cpp:445-454). -/
def getThreat (m : Manager) (victim : Nat) (alsoSearchOffline : Bool) :
    Rat :=
  match findRef victim m.online.entries with
  | some r => r.threat
  | none =>
      if alsoSearchOffline then
        match findRef victim m.offline.entries with
        | some r => r.threat
        | none => 0
      else 0

/-- P-THR-15: front of the online list WITHOUT sorting
first (Rust `most_hated`, manager.rs:113-117; C++
`getMostHated`, ThreatManager.h:184). On an unsorted list
this is the oldest row, not the largest threat. -/
def mostHated (m : Manager) : Option HostileRef :=
  m.online.entries.head?

/-- Online emptiness only (Rust `is_threat_list_empty`,
manager.rs:96-100; C++ `isThreatListEmpty`,
ThreatManager.h:214). -/
def isThreatListEmpty (m : Manager) : Bool :=
  m.online.entries.isEmpty

/-- Online dirty flag (Rust `is_dirty`, manager.rs:102-106;
C++ `isDirty`, ThreatManager.h:180). -/
def isDirty (m : Manager) : Bool :=
  m.online.dirty

/-- Set the online dirty flag (Rust `set_dirty`,
manager.rs:108-111; C++ `setDirty`, ThreatManager.h:178,
forwarded at :230). -/
def setDirty (m : Manager) (dirty : Bool) : Manager :=
  { m with online := { m.online with dirty := dirty } }

/-- P-THR-15 (write half): remember any victim unchecked
(Rust `set_current_victim`, manager.rs:71-74; C++
`setCurrentVictim(HostileReference*)`,
ThreatManager.cpp:481). EXC-THR-15 is named here: Rust
stores any GUID, even one with no row in either list,
where C++ stores a live reference pointer; the inventory
found no production callers. Selection copes by resolving
the GUID back through the online list (`selectNextVictim`
falls back to no-current when it misses). -/
def setCurrentVictim (m : Manager) (victim : Option Nat) : Manager :=
  { m with currentVictim := victim }

/-- P-THR-15 (write half): remember a victim only when an
online row exists (Rust `set_current_victim_if_can`,
manager.rs:76-82; C++ `setCurrentVictimIfCan`,
ThreatManager.cpp:532-538). -/
def setCurrentVictimIfCan (m : Manager) (victim : Nat) : Manager :=
  if hasRef m.online.entries victim
  then { m with currentVictim := some victim }
  else m

/-- P-THR-15: empty both containers and forget the
victim; both dirty flags are left untouched (Rust
`clear_references`, manager.rs:132-138; C++
`clearReferences`, ThreatManager.cpp:363-368 over
:189-197). -/
def clearReferences (m : Manager) : Manager :=
  { m with
    currentVictim := none,
    online := { m.online with entries := [] },
    offline := { m.offline with entries := [] } }

/-! ## Online and offline state (P-THR-10, P-THR-11, P-THR-27) -/

/-- Rewrite the located row wherever it lives, online
container first (Rust `locate_mut`, manager.rs:154-162;
C++ holds the reference itself, so no relocation search
exists there). -/
def updateLocatedRef (m : Manager) (target : Nat)
    (f : HostileRef -> HostileRef) : Manager :=
  if hasRef m.online.entries target then
    { m with online :=
        { m.online with entries := updateFirstRef target f m.online.entries } }
  else if hasRef m.offline.entries target then
    { m with offline :=
        { m.offline with entries := updateFirstRef target f m.offline.entries } }
  else m

/-- Accessibility write only; the manager takes no other
action (Rust `set_accessible_state_of`, manager.rs:234-239;
C++ `setAccessibleState` plus its status event,
ThreatManager.cpp:158-167, whose manager handler has no
accessible arm at :487-530). P-THR-27 is named at
`updateOnlineStatusOf`, its only production-shaped caller
in this model. -/
def setAccessibleStateOf (m : Manager) (target : Nat)
    (accessible : Bool) : Manager :=
  updateLocatedRef m target (fun e => { e with accessible := accessible })

/-- P-THR-10: online/offline state change with its event
effects. No row or no change: nothing happens. Going
offline also clears accessibility, forgets the row as
current victim (with dirty), and appends it to the
offline list end. Coming online appends it to the online
list end and marks dirty only when its (already updated)
threat strictly beats `11/10` of the current victim's
(Rust `set_online_offline_state_of`, manager.rs:197-232;
C++ `setOnlineOfflineState`, ThreatManager.cpp:143-154,
plus the manager event handler :499-517). The flag flips
in place before the move on both sides, so an
inconsistent flag/container pairing (unreachable through
these transitions) flips without moving. -/
def setOnlineOfflineStateOf (m : Manager) (target : Nat)
    (online : Bool) : Manager :=
  match findReference m target with
  | none => m
  | some entry =>
      if entry.online = online then m
      else
        let flipped : HostileRef :=
          { entry with
            online := online,
            accessible := if online then entry.accessible else false }
        let m1 := updateLocatedRef m target (fun _ => flipped)
        if online then
          let threat : Rat :=
            match findRef target m1.offline.entries with
            | some r => r.threat
            | none => 0
          let m2 : Manager :=
            match m1.currentVictim with
            | some current =>
                if threat > meleeSwitchFactor * getThreat m1 current true
                then setDirty m1 true else m1
            | none => m1
          if hasRef m2.offline.entries target then
            { m2 with
              offline := { m2.offline with
                entries := removeFirstRef target m2.offline.entries },
              online := { m2.online with
                entries := m2.online.entries ++ [flipped] } }
          else m2
        else
          let m2 : Manager :=
            if m1.currentVictim = some target
            then setDirty { m1 with currentVictim := none } true
            else m1
          if hasRef m2.online.entries target then
            { m2 with
              online := { m2.online with
                entries := removeFirstRef target m2.online.entries },
              offline := { m2.offline with
                entries := m2.offline.entries ++ [flipped] } }
          else m2

/-- P-THR-10 and P-THR-27: online-status refresh.
Accessibility is recomputed to `false` unconditionally;
the online bit comes from the host (Rust
`update_online_status_of`, manager.rs:241-250; C++
`updateOnlineStatus`, ThreatManager.cpp:119-138, where
`accessible` is likewise a constant `false` local at
:122). P-THR-27 is named here: the inventory verified no
`setAccessibleState(true)` caller in C++ and no production
caller of the Rust setter, so past creation the flag is
write-only-and-false on both sides. EXC-THR-7 (the
production refresh stub) is named at `liveThreatHost`. -/
def updateOnlineStatusOf (host : ThreatHost) (m : Manager)
    (target : Nat) : Manager :=
  match findReference m target with
  | none => m
  | some _ =>
      let online := host.refreshOnline m.owner target
      setOnlineOfflineStateOf
        (setAccessibleStateOf m target false) target online

/-- P-THR-10: the hated unit was destroyed, so its row
goes offline (Rust `on_target_destroyed`,
manager.rs:252-255; C++ `sourceObjectDestroyLink`,
ThreatManager.cpp:79). The row is kept, not deleted;
compare `killUnitThreatStep`, where the production
kill path goes further and deletes the victim's rows
from surviving tables outright (EXC-THR-2, closed by
JEF-389) instead of marking them offline. -/
def onTargetDestroyed (m : Manager) (target : Nat) : Manager :=
  setOnlineOfflineStateOf m target false

/-- P-THR-11: row removal with its event effects. A
current-victim removal forgets the victim and marks the
online list dirty even when the row was offline; the row
is then taken from the container its online FLAG names
(Rust `remove_reference`, manager.rs:257-274; C++
`removeReference`, ThreatManager.cpp:173-179, plus the
manager handler :518-528). -/
def removeReference (m : Manager) (target : Nat) : Manager :=
  match findReference m target with
  | none => m
  | some entry =>
      let m1 : Manager :=
        if m.currentVictim = some target
        then setDirty { m with currentVictim := none } true
        else m
      if entry.online then
        { m1 with online := { m1.online with
            entries := removeFirstRef target m1.online.entries } }
      else
        { m1 with offline := { m1.offline with
            entries := removeFirstRef target m1.offline.entries } }

/-! ## Threat calculation and entry adds (P-THR-1..P-THR-5) -/

/-- P-THR-1: threat calculation control flow. A zero input
(including the `f32` negative zero, the same `Rat` here)
returns zero before any host modifier runs. With spell
facts, the spell modification runs first and the crit
multiplier second, crit only; the total modifier always
runs last, spell or not (Rust `calc_threat`,
lib.rs:166-186; C++ `ThreatCalcHelper::CalcThreat`,
ThreatManager.cpp:35-52). U-THR-2 touches the `crit`
input: Rust passes its spell crit flag here
(damage.rs:1252), while the traced C++ damage path passes
a melee clean-damage crit (Unit.cpp:840 per the
inventory); whether a C++ spell damage ever supplies one
was not traced, so the flag stays an input. -/
def calcThreat (host : ThreatHost) (hated : Nat) (threat : Rat)
    (crit : Bool) (schoolMask : Nat)
    (spell : Option ThreatSpell) : Rat :=
  if threat = 0 then 0
  else
    let threat1 : Rat :=
      match spell with
      | some s =>
          let t := host.spellmodThreat hated s.id threat
          if crit then t * host.critThreatMultiplier hated schoolMask
          else t
      | none => threat
    host.applyTotalThreatModifier hated threat1 schoolMask

/-- P-THR-2 (core half): the entry threat update without
the pet-owner hook. Order is observable: the clamped sum
is stored first, an offline row is then refreshed back
online (so the online-move dirty test reads the NEW
threat), and only then does a nonzero delta run the
P-THR-3 dirty rule (Rust `entry_add_threat` first half,
manager.rs:166-185; C++ `HostileReference::addThreat`,
ThreatManager.cpp:92-106). A missing row changes nothing. -/
def entryAddCore (host : ThreatHost) (m : Manager) (target : Nat)
    (delta : Rat) : Manager :=
  match findReference m target with
  | none => m
  | some entry =>
      let m1 := updateLocatedRef m target
        (fun e => { e with threat := clampThreat (e.threat + delta) })
      let m2 := if entry.online then m1
        else updateOnlineStatusOf host m1 target
      if delta != 0 && threatensOrder (m2.currentVictim = some target) delta
      then setDirty m2 true
      else m2

/-- P-THR-2 (pet half): one zero-threat simple add for a
pet owner, then the same again for that owner's owner,
bounded by `fuel` (Rust hook at manager.rs:187-192
calling `add_threat_simple` with `0.0`, :362-364 through
the gated add :331-358 and the direct add :298-327; C++
ThreatManager.cpp:108-113 calling `addThreat(owner, 0)`
through :372-427). The expansion is exact for a zero add:
self and gate-reject stop, the calculator early-outs at
zero whatever the gate decided otherwise, an existing row
takes a zero entry update, a missing row is created at
zero, the next owner registers BEFORE a created GM row is
forced offline (the Rust creation order, manager.rs:
320-325). Fuel is a totality bound only; `entryAddThreat`
supplies one more than the pet table length, which every
acyclic owner chain fits. -/
def petRegisterGo (host : ThreatHost) (m : Manager) (victim : Nat) :
    Nat -> Manager
  | 0 => m
  | fuel + 1 =>
      if victim = m.owner then m
      else match host.addGate m.owner victim false with
        | .reject => m
        | _ =>
            if !host.directGate m.owner victim then m
            else
              let created := (findReference m victim).isNone
              let m0 : Manager :=
                if created then
                  { m with online := { m.online with
                      entries := m.online.entries ++ [newHostileRef victim 0] } }
                else m
              let m1 := entryAddCore host m0 victim 0
              let m2 : Manager :=
                match petOwnerToRegister host victim with
                | some next => petRegisterGo host m1 next fuel
                | none => m1
              if created && host.isGamemasterPlayer victim
              then setOnlineOfflineStateOf m2 victim false
              else m2

/-- P-THR-2: the full entry threat update: clamp, relink,
dirty rule (P-THR-3), then for a non-negative delta the
pet-owner registration chain at zero threat (Rust
`entry_add_threat`, manager.rs:164-193; C++
ThreatManager.cpp:92-114). A missing row returns before
the hook, as in both sources. EXC-THR-8 (production pet
stub) is named at `liveThreatHost`. -/
def entryAddThreat (host : ThreatHost) (m : Manager) (target : Nat)
    (delta : Rat) : Manager :=
  match findReference m target with
  | none => m
  | some _ =>
      let m1 := entryAddCore host m target delta
      if delta >= 0 then
        match petOwnerToRegister host target with
        | some petOwner =>
            petRegisterGo host m1 petOwner (host.petOwners.length + 1)
        | none => m1
      else m1

/-- Container-scoped add probe: a row in the chosen
container takes the entry update; the result reports
whether it was found THERE, while the update itself
re-locates online-first (Rust `container_add_threat`,
manager.rs:276-294; C++ `ThreatContainer::addThreat`,
ThreatManager.cpp:223-232). -/
def containerAddThreat (host : ThreatHost) (m : Manager)
    (onlineContainer : Bool) (victim : Nat) (threat : Rat) :
    Manager × Bool :=
  let found :=
    if onlineContainer then hasRef m.online.entries victim
    else hasRef m.offline.entries victim
  if found then (entryAddThreat host m victim threat, true)
  else (m, false)

/-- P-THR-4: raw-value add with creation. The self and
direct gates run first; online then offline rows take the
update; a missing victim is created AT ZERO in the online
list and only then given the real (clamped) threat, so a
negative first add still creates a zero row, and a GM
victim is forced offline after creation (Rust
`add_threat_directly`, manager.rs:296-327; C++
`addThreatDirectly`, ThreatManager.cpp:407-427). With
`noNew`, a missing victim stays missing. EXC-THR-6 and the
creation half of EXC-THR-7 (production gates) are named at
`liveThreatHost`. -/
def addThreatDirectly (host : ThreatHost) (m : Manager)
    (victim : Nat) (threat : Rat) (noNew : Bool) : Manager :=
  if victim = m.owner || !host.directGate m.owner victim then m
  else
    let (m1, foundOnline) := containerAddThreat host m true victim threat
    if foundOnline then m1
    else
      let (m2, foundOffline) :=
        containerAddThreat host m1 false victim threat
      if foundOffline then m2
      else if noNew then m2
      else
        let m3 : Manager :=
          { m2 with online := { m2.online with
              entries := m2.online.entries ++ [newHostileRef victim 0] } }
        let m4 := entryAddThreat host m3 victim threat
        if host.isGamemasterPlayer victim
        then setOnlineOfflineStateOf m4 victim false
        else m4

/-- P-THR-5: the gated add shape. Self-adds drop before
the gate; a rejected gate drops; a zeroed assist proceeds
at zero and can still CREATE the row through the direct
add (the calculator early-outs at zero, creation follows
P-THR-4); spell facts with `noThreat` forbid creation
(Rust `add_threat`, manager.rs:329-358; C++
`ThreatManager::addThreat`, ThreatManager.cpp:372-405).
The gate bodies are host-delegated in the trait;
EXC-THR-5 (production gate stub) and EXC-THR-18 (the
dropped C++ owner assertion at ThreatManager.cpp:391)
are named at `liveThreatHost` and `newManager`. -/
def addThreat (host : ThreatHost) (m : Manager) (victim : Nat)
    (threat : Rat) (crit : Bool) (schoolMask : Nat)
    (spell : Option ThreatSpell) (isAssistThreat : Bool) : Manager :=
  if victim = m.owner then m
  else match host.addGate m.owner victim isAssistThreat with
    | .reject => m
    | .zeroedAssist =>
        addThreatDirectly host m victim
          (calcThreat host victim 0 crit schoolMask spell)
          (match spell with | some s => s.noThreat | none => false)
    | .allow =>
        addThreatDirectly host m victim
          (calcThreat host victim threat crit schoolMask spell)
          (match spell with | some s => s.noThreat | none => false)

/-- Simple add: no crit, no spell, no assist, and the
NONE school mask as written (Rust `add_threat_simple`,
manager.rs:360-364, passes `SCHOOL_MASK_NONE` despite its
doc line; C++ two-argument overload, ThreatManager.h:205,
likewise). The total modifier still runs inside
`calcThreat`, with mask zero. -/
def addThreatSimple (host : ThreatHost) (m : Manager) (victim : Nat)
    (threat : Rat) : Manager :=
  addThreat host m victim threat false schoolMaskNone none false

/-! ## Percent, set, and temporary threat (P-THR-6..P-THR-9) -/

/-- P-THR-6: percent delta. Exactly `-100` returns the
negated threat (no rounding path, so the row lands on
exact zero and survives); every other percent multiplies
first and divides by 100 second, written in that order
(Rust `percent_delta`, manager.rs:366-377; C++
`addThreatPercent`, ThreatManager.h:60-64). -/
def percentDelta (threat : Rat) (percent : Int) : Rat :=
  if percent = -100 then -threat
  else threat * (percent : Rat) / 100

/-- P-THR-6: percent update on a row in EITHER container,
with no deletion arm at any percent (Rust
`add_threat_percent_to`, manager.rs:379-391; C++
`HostileReference::addThreatPercent` reached per link,
ThreatManager.h:60-64). Contrast `modifyThreatPercent`. -/
def addThreatPercentTo (host : ThreatHost) (m : Manager)
    (target : Nat) (percent : Int) : Manager :=
  match findReference m target with
  | none => m
  | some entry =>
      entryAddThreat host m target (percentDelta entry.threat percent)

/-- P-THR-7: percent update on the ONLINE container only.
An offline or missing victim is untouched even below
`-100`; an online victim below `-100` is removed and
deleted, anything else takes the percent delta (Rust
`modify_threat_percent`, manager.rs:393-409; C++
`ThreatContainer::modifyThreatPercent`,
ThreatManager.cpp:236-248, forwarded at :431). Exactly
`-100` keeps the row at zero, per P-THR-6. -/
def modifyThreatPercent (host : ThreatHost) (m : Manager)
    (victim : Nat) (percent : Int) : Manager :=
  if !hasRef m.online.entries victim then m
  else if percent < -100 then removeReference m victim
  else addThreatPercentTo host m victim percent

/-- Set threat to an absolute level through a computed
delta, so clamping, relink, dirty, and the pet hook all
apply to the difference (Rust `set_threat_of`,
manager.rs:411-417; C++ `setThreat`, ThreatManager.h:58). -/
def setThreatOf (host : ThreatHost) (m : Manager) (target : Nat)
    (threat : Rat) : Manager :=
  match findReference m target with
  | none => m
  | some entry => entryAddThreat host m target (threat - entry.threat)

/-- P-THR-8: move threat to a level and remember the
modification. The modifier is stored BEFORE the update
and is the raw difference even when the update then
clamps stored threat at zero; a zero modifier skips the
update entirely (Rust `set_temp_threat_of`,
manager.rs:419-430; C++ `setTempThreat`,
ThreatManager.h:76-81). -/
def setTempThreatOf (host : ThreatHost) (m : Manager) (target : Nat)
    (threat : Rat) : Manager :=
  match findReference m target with
  | none => m
  | some entry =>
      let modifier := threat - entry.threat
      let m1 := updateLocatedRef m target
        (fun e => { e with tempModifier := modifier })
      if modifier != 0 then entryAddThreat host m1 target modifier
      else m1

/-- P-THR-8: apply a raw temporary modification. Unlike
`setTempThreatOf`, the update runs unconditionally, so a
zero modifier still relinks an offline row and still
fires the pet hook through a zero entry update (Rust
`set_temp_modifier_of`, manager.rs:432-444; C++
`setTempThreatModifier`, ThreatManager.h:82-86). -/
def setTempModifierOf (host : ThreatHost) (m : Manager) (target : Nat)
    (modifier : Rat) : Manager :=
  match findReference m target with
  | none => m
  | some _ =>
      let m1 := updateLocatedRef m target
        (fun e => { e with tempModifier := modifier })
      entryAddThreat host m1 target modifier

/-- P-THR-8: remove the temporary modification. A zero
modifier does nothing at all (no relink, no hook);
otherwise the negated modifier is applied first and the
stored modifier cleared only after (Rust
`reset_temp_threat_of`, manager.rs:446-457; C++
`resetTempThreat`, ThreatManager.h:88-95). Because the
stored modifier kept its pre-clamp value, resetting a
clamped row does not in general restore the original
threat; both sources keep that arithmetic. -/
def resetTempThreatOf (host : ThreatHost) (m : Manager)
    (target : Nat) : Manager :=
  match findReference m target with
  | none => m
  | some entry =>
      if entry.tempModifier != 0 then
        let m1 := entryAddThreat host m target (-entry.tempModifier)
        updateLocatedRef m1 target (fun e => { e with tempModifier := 0 })
      else m

/-- P-THR-9: taunt apply EVENT (no timer; see the file
header). An online taunter below the current victim with
no temp modifier in use is raised to the current victim's
level through temp threat; every other shape is a no-op,
including a second taunt while one is active (Rust
`taunt_apply`, manager.rs:459-473; C++ `tauntApply`,
ThreatManager.cpp:458-469). EXC-THR-3, ARM BC closed:
production calls this from the aura add arm
(aura.rs `taunt_apply` fanout) through the
`taunt_aura_apply` wrapper (ai.rs, modeled by
`tauntAuraApplyStep`); the wrapper's GM-taunter gate
is mirrored by ARM D. Live taunt priority is the ARM D
head plus the C'Thun head (P-THR-24). -/
def tauntApply (host : ThreatHost) (m : Manager) (taunter : Nat) :
    Manager :=
  match referenceByTarget m taunter with
  | none => m
  | some entry =>
      match m.currentVictim with
      | none => m
      | some current =>
          let currentThreat := getThreat m current true
          if entry.threat < currentThreat && entry.tempModifier = 0
          then setTempThreatOf host m taunter currentThreat
          else m

/-- P-THR-9: taunt fade EVENT resets the temp threat,
online rows only (Rust `taunt_fade_out`,
manager.rs:475-480; C++ `tauntFadeOut`,
ThreatManager.cpp:473-477). EXC-THR-3, ARM BC closed:
production calls this from the aura removal arm
(aura.rs `taunt_fade` fanout) through the
`taunt_aura_fade` wrapper (ai.rs, modeled by
`tauntAuraFadeStep`, which adds the reselect and the
leave-combat arm); the wrapper's GM-taunter gate
is mirrored by ARM D. -/
def tauntFadeOut (host : ThreatHost) (m : Manager) (taunter : Nat) :
    Manager :=
  if hasRef m.online.entries taunter
  then resetTempThreatOf host m taunter
  else m

/-! ## Victim selection (P-THR-13, P-THR-14) -/

/-- Sort the online list if dirty (Rust `update`,
manager.rs:482-485; C++ container `update` reached from
`getHostileTarget`, ThreatManager.cpp:437). Selection
itself never sorts; callers go through
`getHostileTarget`. -/
def managerUpdate (m : Manager) : Manager :=
  { m with online := containerUpdate m.online }

/-- One selection scan outcome. The `exhausted` arm
carries the possibly-dropped current victim into the
second pass (Rust loop-local `current`, manager.rs:
495-522; C++ mutated `pCurrentVictim`,
ThreatManager.cpp:302-303, :317-318); the `abort` arm is
the immediate whole-selection `None` on an
out-of-threatarea row. -/
inductive ScanOutcome
  | found (victim : Nat)
  | abort
  | exhausted (current : Option (Nat × Rat))
deriving DecidableEq

/-- One pass of the P-THR-13 scan in list order. The
out-of-area test precedes validity and aborts the whole
selection; invalid and (on the strict pass) low-priority
rows are skipped and drop the current victim from
comparison when they ARE the current victim. Against a
live current, the scanned row keeps the current victim
when it is the current row or at most `11/10` of it,
switches past `13/10` at any range or past `11/10` in
melee reach, and otherwise the scan continues (Rust
manager.rs:504-540; C++ ThreatManager.cpp:287-347). -/
def scanEntries (host : ThreatHost) (owner : Nat)
    (allowLowPriority : Bool) (current : Option (Nat × Rat)) :
    List HostileRef -> ScanOutcome
  | [] => .exhausted current
  | entry :: rest =>
      let target := entry.target
      if host.outOfThreatArea owner target then .abort
      else if !host.validAttackTarget owner target then
        let current' : Option (Nat × Rat) :=
          match current with
          | some (g, _) => if g = target then none else current
          | none => none
        scanEntries host owner allowLowPriority current' rest
      else if !allowLowPriority && host.lowPriorityTarget owner target then
        let current' : Option (Nat × Rat) :=
          match current with
          | some (g, _) => if g = target then none else current
          | none => none
        scanEntries host owner allowLowPriority current' rest
      else
        match current with
        | some (currentGuid, currentThreat) =>
            if currentGuid = target
                || entry.threat <= meleeSwitchFactor * currentThreat then
              .found currentGuid
            else if entry.threat > rangedSwitchFactor * currentThreat
                || (entry.threat > meleeSwitchFactor * currentThreat
                    && host.canReachWithMelee owner target) then
              .found target
            else scanEntries host owner allowLowPriority current rest
        | none => .found target

/-- P-THR-13: select the next victim. The current victim
is resolved ONCE through the online list (a remembered
GUID with no online row, possible under EXC-THR-15,
counts as no current); pass one rejects low-priority
rows, pass two allows them, and a current victim dropped
during pass one stays dropped in pass two. This function
does not sort (Rust `select_next_victim`,
manager.rs:487-543; C++ `selectNextVictim`,
ThreatManager.cpp:272-353). EXC-THR-1 and EXC-THR-4 are
named here: the crate control flow is exact, but the
production host feeds it `outOfThreatArea = not alive`
(so a dead front row aborts instead of being skipped)
and `lowPriorityTarget = false` (so the second pass is a
re-scan, never a fallback); both stubs live at
`liveThreatHost`. Boundary note: exactly `11/10` keeps
the current victim and exactly `13/10` without melee
reach also keeps it, because both switch tests are
strict. -/
def selectNextVictim (host : ThreatHost) (m : Manager) : Option Nat :=
  let current : Option (Nat × Rat) :=
    match m.currentVictim with
    | some g =>
        match referenceByTarget m g with
        | some r => some (g, r.threat)
        | none => none
    | none => none
  match scanEntries host m.owner false current m.online.entries with
  | .found v => some v
  | .abort => none
  | .exhausted current' =>
      match scanEntries host m.owner true current' m.online.entries with
      | .found v => some v
      | .abort => none
      | .exhausted _ => none

/-- P-THR-14: sort if dirty, select, and remember the
result as the new current victim, including remembering
`none` (Rust `get_hostile_target`, manager.rs:545-551;
C++ `getHostileTarget`, ThreatManager.cpp:435-441). -/
def getHostileTarget (host : ThreatHost) (m : Manager) :
    Manager × Option Nat :=
  let m1 := managerUpdate m
  let next := selectNextVictim host m1
  ({ m1 with currentVictim := next }, next)

/-! ## Manager table and hated-by fan-outs (P-THR-16, P-THR-17) -/

/-- Resolve one attacker's table by owner, first key wins
(Rust resolver `manager_mut`, hated_by.rs:15-17; C++
`ref->getSource()` per link, HostileRefManager.cpp:66
and passim). A missing owner is skipped by every fan-out
below, as in Rust. -/
def lookupManager (table : ManagerTable) (owner : Nat) :
    Option Manager :=
  match table.find? (fun row => row.1 = owner) with
  | some row => some row.2
  | none => none

/-- Apply a transition to the first table for `owner`;
missing owners keep the table (Rust `if let Some(manager)`
guard at every fan-out step, hated_by.rs:98, :113, :129,
:151, :164, :176, :186, :198, :214; C++ walks live links
only, HostileRefManager.cpp:33-185). -/
def updateManager (owner : Nat) (f : Manager -> Manager) :
    ManagerTable -> ManagerTable
  | [] => []
  | row :: rest =>
      if row.1 = owner then (row.1, f row.2) :: rest
      else row :: updateManager owner f rest

/-- Owners whose table currently holds a row for
`victim`, in table order (the live Rust hater scan over
its AI map, damage.rs:1454-1459 and ai.rs:1778-1784; C++
walks the victim's link list instead,
HostileRefManager.cpp:63-69). U-THR-5 is named here:
whether the live scan equals the C++ link set while a
link is invalidated but not yet deleted was not resolved
in the inventory; the model takes the Rust scan result,
with table order standing in for map iteration order. -/
def managersHolding (table : ManagerTable) (victim : Nat) :
    List Nat :=
  table.filterMap (fun row =>
    match findReference row.2 victim with
    | some _ => some row.1
    | none => none)

/-- Record an attacker once, in link order (Rust
`note_hater`, hated_by.rs:58-64; C++ link construction
`targetObjectBuildLink`, ThreatManager.cpp:70).
EXC-THR-13 and EXC-THR-17 touch this sync point: Rust
needs a manual call the graph made automatic, and
production never makes it. -/
def noteHater (h : HatedBy) (attacker : Nat) : HatedBy :=
  if h.attackers.contains attacker then h
  else { h with attackers := h.attackers ++ [attacker] }

/-- Drop every link record for an attacker (Rust
`forget_hater` retain, hated_by.rs:66-70; C++
`targetObjectDestroyLink`, ThreatManager.cpp:74). -/
def forgetHater (h : HatedBy) (attacker : Nat) : HatedBy :=
  { h with attackers := h.attackers.filter (fun a => a != attacker) }

/-- P-THR-16: divided assist threat from the crate list.
A `noHelpfulThreat` spell and an empty attacker list are
both no-ops here; there is NO positivity gate in the
crate version, so a zero amount still runs the gated add
on every hater and links the victim at zero threat,
matching the C++ zero-link behavior. Single-target
assists are not divided; the school defaults to NORMAL
without spell facts (Rust `threat_assist`,
hated_by.rs:72-102; C++ `threatAssist`,
HostileRefManager.cpp:56-70, whose division by a zero
size on an empty list is unobservable because the loop
then has no iterations). EXC-THR-13: dead in production;
the live shape with its extra gates is
`liveAssistThreat`. -/
def hatedByThreatAssist (host : ThreatHost) (table : ManagerTable)
    (h : HatedBy) (victim : Nat) (threat : Rat)
    (spell : Option ThreatSpell) (singleTarget : Bool) : ManagerTable :=
  let noHelpful : Bool :=
    match spell with
    | some s => s.noHelpfulThreat
    | none => false
  if noHelpful || h.attackers.isEmpty then table
  else
    let size : Rat :=
      if singleTarget then 1 else (h.attackers.length : Rat)
    let each : Rat := threat / size
    let school : Nat :=
      match spell with
      | some s => s.schoolMask
      | none => schoolMaskNormal
    h.attackers.foldl (fun t attacker =>
      updateManager attacker
        (fun m => addThreat host m victim each false school spell true)
        t) table

/-- P-THR-17: percent fan-out to every hater's row for
this unit, through the either-container helper, so no
percent ever deletes a row here (Rust
`add_threat_percent_all`, hated_by.rs:104-117; C++
`addThreatPercent`, HostileRefManager.cpp:74-84). -/
def addThreatPercentAll (host : ThreatHost) (table : ManagerTable)
    (h : HatedBy) (value : Int) : ManagerTable :=
  h.attackers.foldl (fun t attacker =>
    updateManager attacker
      (fun m => addThreatPercentTo host m h.owner value) t) table

/-- P-THR-16: temp-threat fan-out. Applying writes the
raw modifier only where none is active, so a second
apply is a no-op; removing resets every row (Rust
`add_temp_threat_all`, hated_by.rs:119-142; C++
`addTempThreat`, HostileRefManager.cpp:33-49). -/
def addTempThreatAll (host : ThreatHost) (table : ManagerTable)
    (h : HatedBy) (threat : Rat) (apply : Bool) : ManagerTable :=
  h.attackers.foldl (fun t attacker =>
    updateManager attacker (fun m =>
      if apply then
        let temp : Rat :=
          match findReference m h.owner with
          | some r => r.tempModifier
          | none => 0
        if temp = 0 then setTempModifierOf host m h.owner threat
        else m
      else resetTempThreatOf host m h.owner) t) table

/-- P-THR-17: online-state fan-out with the state given
(Rust `set_online_offline_state_all`, hated_by.rs:144-155;
C++ `setOnlineOfflineState(bool)`,
HostileRefManager.cpp:89-99). -/
def setOnlineOfflineStateAll (table : ManagerTable) (h : HatedBy)
    (online : Bool) : ManagerTable :=
  h.attackers.foldl (fun t attacker =>
    updateManager attacker
      (fun m => setOnlineOfflineStateOf m h.owner online) t) table

/-- P-THR-17: online-state write for one attacker (Rust
`set_online_offline_state_for`, hated_by.rs:157-167; C++
`setOnlineOfflineState(Unit*, bool)`,
HostileRefManager.cpp:170-183, which stops at the first
matching link as the table update does). -/
def setOnlineOfflineStateFor (table : ManagerTable) (h : HatedBy)
    (attacker : Nat) (online : Bool) : ManagerTable :=
  updateManager attacker
    (fun m => setOnlineOfflineStateOf m h.owner online) table

/-- P-THR-17: recompute every row's online status (Rust
`update_threat_tables`, hated_by.rs:169-180; C++
`updateThreatTables`, HostileRefManager.cpp:104-112). -/
def updateThreatTables (host : ThreatHost) (table : ManagerTable)
    (h : HatedBy) : ManagerTable :=
  h.attackers.foldl (fun t attacker =>
    updateManager attacker
      (fun m => updateOnlineStatusOf host m h.owner) t) table

/-- P-THR-17: remove this unit from every hater's table
and empty the list; attackers are consumed from the
snapshot while rows disappear (Rust `delete_references`
with `mem::take`, hated_by.rs:182-190; C++
`deleteReferences`, HostileRefManager.cpp:118-128). -/
def deleteReferences (table : ManagerTable) (h : HatedBy) :
    ManagerTable × HatedBy :=
  let table' := h.attackers.foldl (fun t attacker =>
    updateManager attacker (fun m => removeReference m h.owner) t) table
  (table', { h with attackers := [] })

/-- P-THR-17: remove this unit from one attacker's table
and forget the link (Rust `delete_reference_for`,
hated_by.rs:192-202; C++ `deleteReference`,
HostileRefManager.cpp:151-165). The forget runs even when
the attacker has no table, as in Rust. -/
def deleteReferenceFor (table : ManagerTable) (h : HatedBy)
    (attacker : Nat) : ManagerTable × HatedBy :=
  (updateManager attacker (fun m => removeReference m h.owner) table,
   forgetHater h attacker)

/-- P-THR-17: remove this unit from the tables of haters
in one faction, keeping the rest in order (Rust
`delete_references_for_faction`, hated_by.rs:204-222;
C++ `deleteReferencesForFaction`,
HostileRefManager.cpp:133-146). The faction read happens
per attacker even when that attacker has no table, and a
matching attacker with no table still leaves the list. -/
def deleteReferencesForFaction (host : ThreatHost)
    (table : ManagerTable) (h : HatedBy) (faction : Nat) :
    ManagerTable × HatedBy :=
  let step : ManagerTable × List Nat -> Nat -> ManagerTable × List Nat :=
    fun (t_and_kept) attacker =>
      let (t, kept) := t_and_kept
      if host.factionId attacker = faction then
        (updateManager attacker (fun m => removeReference m h.owner) t,
         kept)
      else (t, kept ++ [attacker])
  let (table', kept) := h.attackers.foldl step (table, [])
  (table', { h with attackers := kept })

/-! ## Live wiring (P-THR-18..P-THR-27) -/

/-- The map facts the production host actually reads
(Rust `MapThreatHost` over `Map`, ai.rs:916-995): unit
liveness, unit existence by position, GUID player kind,
melee reach, the two aura products, and faction reads.
Everything else the trait asks for, this implementation
answers from constants; see `liveThreatHost`. -/
structure LiveHostInputs where
  /-- `unit_is_alive` (ai.rs:950, :974, :978-979). -/
  unitAlive : Nat -> Bool
  /-- `unit_position(..).is_some()` existence proxy
  (ai.rs:958, :966). -/
  unitHasPosition : Nat -> Bool
  /-- GUID player kind (ai.rs:980). -/
  guidIsPlayer : Nat -> Bool
  /-- `can_reach_melee` (ai.rs:987-989; C++
  `CanReachWithMeleeAutoAttack`, ThreatManager.cpp:334). -/
  canReachMelee : Nat -> Nat -> Bool
  /-- Critical-threat aura product by school mask
  (ai.rs:926-939; C++ ThreatManager.cpp:47). Args: hated,
  school mask. -/
  critMultiplier : Nat -> Nat -> Rat
  /-- School total-threat product (ai.rs:941-947 over
  damage.rs:2325-2356, modeled at `totalThreatModifier`;
  C++ Unit.cpp:7515-7526). Args: hated, school mask. -/
  totalModifier : Nat -> Nat -> Rat
  /-- Faction template read (ai.rs:991-994; C++
  HostileRefManager.cpp:139). -/
  factionOf : Nat -> Nat

/-- The production threat host, stub for stub (Rust
`MapThreatHost`, ai.rs:921-995, against the trait contract
lib.rs:108-161). The host-shaped named exceptions live
here, all modeled as Rust behaves today:

* EXC-THR-9: the spell modification is the identity
  (ai.rs:922-924), so crate spell threat never sees a
  `SPELLMOD_THREAT` result; the call-site spell-mod in
  the heal and damage amounts is a different, working
  path (`healThreatAmount`, `spellDamageThreatAmount`).
  The inventory also names two call sites that skip even
  that: mana drain threat (aura.rs:3397 against
  SpellAuras.cpp:6037-6042) and the flat threat effect
  (`effectThreatStep` below).
* EXC-THR-5: the gated add tests victim liveness only
  (ai.rs:949-955): GM victims, dead owners, and the
  assist-CC zeroing (ThreatManager.cpp:383-401) do not
  exist, so `zeroedAssist` is unreachable live.
* EXC-THR-6: the direct gate tests position existence
  only (ai.rs:957-959), dropping the victim-alive and
  same-map tests (ThreatManager.cpp:409).
* EXC-THR-7: nobody is a GM and refresh is position
  existence (ai.rs:961-967), dropping GM, taxi, and
  link-validity handling (ThreatManager.cpp:119-138);
  the GM-offline creation arm (P-THR-4) and, with
  kill-time row removal (EXC-THR-2, closed by JEF-389),
  the offline container are unreachable live.
* EXC-THR-8: pet-owner registration always answers none
  (ai.rs:969-971), dropping ThreatManager.cpp:108-113.
* EXC-THR-1: out-of-threat-area means not alive
  (ai.rs:973-975), so a dead row aborts selection where
  C++ skips dead targets and reserves the abort for the
  leash (Creature.cpp:2664-2686, Object.cpp:3570,
  Unit.cpp:6281 per the inventory). Rust has no leash
  read in selection at all.
* EXC-THR-12: valid attack target is both-alive plus
  player-kind mismatch (ai.rs:977-981) against the full
  C++ test (Object.cpp:3570-3635 per the inventory).
* EXC-THR-4: low priority is constant `false`
  (ai.rs:983-985), dropping the immunity, secondary,
  and immobilized-reach tests
  (ThreatManager.cpp:308-322, Unit.cpp:9706-9738 per the
  inventory); the second selection pass can only repeat
  the first. -/
def liveThreatHost (inp : LiveHostInputs) : ThreatHost where
  spellmodThreat := fun _ _ threat => threat
  critThreatMultiplier := inp.critMultiplier
  applyTotalThreatModifier :=
    fun hated threat mask => threat * inp.totalModifier hated mask
  addGate := fun _ victim _ =>
    if inp.unitAlive victim then .allow else .reject
  directGate := fun _ victim => inp.unitHasPosition victim
  isGamemasterPlayer := fun _ => false
  refreshOnline := fun _ victim => inp.unitHasPosition victim
  petOwners := []
  outOfThreatArea := fun _ target => !inp.unitAlive target
  validAttackTarget := fun attacker target =>
    inp.unitAlive target && inp.unitAlive attacker
      && (inp.guidIsPlayer attacker != inp.guidIsPlayer target)
  lowPriorityTarget := fun _ _ => false
  canReachWithMelee := inp.canReachMelee
  factionId := inp.factionOf

/-- Ensure a manager exists for a creature row (Rust
`ensure_ai` threat half, ai.rs:1083-1128: an existing AI
keeps its table, a present creature row gets a fresh
one, anything else is a no-op). EXC-THR-11 is named here:
Rust admits ANY present creature row, dropping the C++
`CanHaveThreatList` sub-gates (alive, non-totem,
player-owned pet and player-charmed exclusions, the
no-threat-list extra flag; Unit.cpp:7483-7511, applied
at :7536). A newly ensured row appends to the table,
standing in for map insertion. -/
def ensureManager (table : ManagerTable) (creature : Nat)
    (creatureRowPresent : Bool) : ManagerTable :=
  match lookupManager table creature with
  | some _ => table
  | none =>
      if creatureRowPresent
      then table ++ [(creature, newManager creature)]
      else table

/-- Live simple add through the ensured table (Rust
`Map::add_threat`, ai.rs:1692-1702, into
`add_threat_simple`; C++ `Unit::AddThreat` two-value use
through ThreatManager.h:205, gated by Unit.cpp:7530-7538
whose sub-gates are EXC-THR-10 and EXC-THR-11). -/
def liveAddThreat (host : ThreatHost) (table : ManagerTable)
    (creature victim : Nat) (amount : Rat)
    (creatureRowPresent : Bool) : ManagerTable :=
  updateManager creature
    (fun m => addThreatSimple host m victim amount)
    (ensureManager table creature creatureRowPresent)

/-- Live full add with spell, crit, and assist facts
(Rust `Map::add_threat_full`, ai.rs:1704-1736; C++
`ThreatManager::addThreat`, ThreatManager.cpp:372-405). -/
def liveAddThreatFull (host : ThreatHost) (table : ManagerTable)
    (creature victim : Nat) (amount : Rat) (crit : Bool)
    (schoolMask : Nat) (spell : ThreatSpell) (isAssist : Bool)
    (creatureRowPresent : Bool) : ManagerTable :=
  updateManager creature
    (fun m => addThreat host m victim amount crit schoolMask
      (some spell) isAssist)
    (ensureManager table creature creatureRowPresent)

/-- Threat reset script shape: every nonzero ONLINE row
is zeroed in snapshot order through the exact `-100`
percent arm, so rows survive at zero and offline rows
are untouched (Rust `do_reset_threat`, ai.rs:1228-1251
over `modify_threat_percent`; the percent arm is C++
ThreatManager.h:60-64 with ThreatManager.cpp:236-248).
Zero rows are skipped before any call, which matters
because a zero percent update would still relink and
hook through the entry update. -/
def resetThreat (host : ThreatHost) (m : Manager) : Manager :=
  let targets : List Nat :=
    m.online.entries.filterMap (fun e =>
      if e.threat != 0 then some e.target else none)
  targets.foldl (fun acc target =>
    modifyThreatPercent host acc target (-100)) m

/-- Script percent wrapper over the table (Rust
`modify_threat_percent_of`, scripts.rs:3409-3423; the
transition itself is P-THR-7). Unlike the live adds, the
wrapper does NOT ensure a table: a missing creature is
a no-op. -/
def modifyThreatPercentOf (host : ThreatHost)
    (table : ManagerTable) (creature victim : Nat)
    (percent : Int) : ManagerTable :=
  updateManager creature
    (fun m => modifyThreatPercent host m victim percent) table

/-- Power-of-two flag test by exact division (Rust `&`
tests at damage.rs:1368-1369; C++ attribute tests at
ThreatManager.cpp:404 and HostileRefManager.cpp:58).
`bit` is a single-bit value at every call site below. -/
def hasFlagBit (flags bit : Nat) : Bool :=
  flags / bit % 2 = 1

/-- School `school` present in a school mask (Rust bit
test at damage.rs:2338; C++ mask test at
SpellAuras.cpp:3805-3807). -/
def schoolBitSet (mask school : Nat) : Bool :=
  mask / 2 ^ school % 2 = 1

/-- Index of the first set school bit, searching schools
from `start` for at most `remaining` steps; exhaustion
returns the step after the searched range (Rust
`trailing_zeros` on the `u32` mask, damage.rs:2329; C++
`GetFirstSchoolInMask`, SpellDefines.h:756-763 per the
inventory). -/
def firstSchoolFrom (mask start : Nat) : Nat -> Nat
  | 0 => start
  | remaining + 1 =>
      if schoolBitSet mask start then start
      else firstSchoolFrom mask (start + 1) remaining

/-- First school in a mask over the full 32-bit search
(Rust damage.rs:2329; C++ SpellDefines.h:756-763 per the
inventory). Callers exclude the zero mask first. -/
def firstSchool (mask : Nat) : Nat :=
  firstSchoolFrom mask 0 32

/-- P-THR-22: build the crate spell facts from a spell
row: one-hot school mask by shift, the `0x400` no-threat
bit from `AttributesEx`, the `0x8` no-helpful bit from
`AttributesEx4` (Rust `threat_spell_for`,
damage.rs:1363-1371; C++ `SpellEntry` reads behind
ThreatManager.cpp:404, HostileRefManager.cpp:58, :66,
bit values SpellDefines.h:754, :827, :936 and
SpellEntry.h:1035 per the inventory). EXC-THR-10 is
named here again: the `0x10` bit is never read.
U-THR-6 touches the shift: Rust computes `1u32 << school`
(:1367), which assumes schools below 32 (real data stays
below 7, not verified against the DBC in the inventory);
the exact `2 ^ school` agrees on that range. -/
def threatSpellFor (spellId school attributesEx attributesEx4 :
    Nat) : ThreatSpell :=
  { id := spellId, schoolMask := 2 ^ school,
    noThreat := hasFlagBit attributesEx spellAttrExNoThreat,
    noHelpfulThreat :=
      hasFlagBit attributesEx4 spellAttrEx4NoHelpfulThreat }

/-- Damage-arm fact pair: the spell facts plus the roll
crit flag, passed through untouched (Rust
`spell_threat_facts`, damage.rs:1702-1708; C++ damage
threat call at Unit.cpp:839-841 per the inventory).
U-THR-2 (crit provenance) is named at `calcThreat`. -/
def spellThreatFacts (spellId school attributesEx attributesEx4 :
    Nat) (crit : Bool) : ThreatSpell × Bool :=
  (threatSpellFor spellId school attributesEx attributesEx4, crit)

/-- One flattened aura-holder effect as the threat scans
read them: holder caster and spell, aura type, school
misc mask, and integer amount (Rust holder iteration at
damage.rs:2336-2354, aura.rs:721-727 and :1950-1955; C++
per-effect modifier reads at SpellAuras.cpp:3777-3827).
List order is holder order, which fixes product order. -/
structure HolderEffect where
  /-- Holder caster (total-threat capture). -/
  caster : Nat
  /-- Holder spell id (the 26400/28862 tests). -/
  holderSpellId : Nat
  /-- Aura type id. -/
  auraType : Nat
  /-- School mask misc value. Rust stores an `i32`; live
  masks are non-negative, so the model carries the mask
  itself and tests it with `schoolBitSet`. -/
  miscMask : Nat
  /-- Effect amount (integer; percent for `MOD_THREAT`,
  flat temp threat for `MOD_TOTAL_THREAT`). -/
  amount : Int
deriving DecidableEq

/-- The over-60 amount bump for the two named
`MOD_THREAT` spells: Arcane Shroud gains twice the
levels past 60, Eye of Diminution once, nothing else and
nothing at or below 60 (Rust read-side fold,
damage.rs:2344-2351; C++ apply-time fold,
SpellAuras.cpp:3783-3800). -/
def modThreatAmountAtLevel (level : Nat) (eff : HolderEffect) : Int :=
  if level > 60 then
    let over : Int := (level : Int) - 60
    if eff.holderSpellId = arcaneShroudSpell
    then eff.amount + 2 * over
    else if eff.holderSpellId = eyeOfDiminutionSpell
    then eff.amount + over
    else eff.amount
  else eff.amount

/-- P-THR-21: the per-school `MOD_THREAT` percent
product. Non-players and the empty mask get one; the
school is the FIRST set bit only; matching effects
multiply `(100 + amount) / 100` in holder order with the
over-60 bumps, and no match still returns one (Rust
`total_threat_modifier`, damage.rs:2325-2356; C++
`ApplyTotalThreatModifier`, Unit.cpp:7515-7526, over the
apply-folded per-school table from SpellAuras.cpp:
3803-3807). EXC-THR-16 is named here: with a first school
at index 7 or beyond, Rust returns `1.0` (damage.rs:
2330-2332) while C++ falls back to the school-0 slot;
real masks stay below 7, so the arm is unreachable live. -/
def totalThreatModifier (hatedIsPlayer : Bool) (schoolMask : Nat)
    (level : Nat) (effects : List HolderEffect) : Rat :=
  if !hatedIsPlayer || schoolMask = 0 then 1
  else
    let school := firstSchool schoolMask
    if school >= 7 then 1
    else
      effects.foldl (fun product eff =>
        if eff.auraType != auraModThreat
            || !schoolBitSet eff.miscMask school then product
        else product * ((100
            + (modThreatAmountAtLevel level eff : Rat)) / 100)) 1

/-- One `spell_threat` table row (Rust `SpellThreatEntry`
reads at damage.rs:1345-1356 and :1486-1497; C++
`SpellThreatEntry`, Spell.cpp:5356-5362). -/
structure SpellThreatEntry where
  /-- Flat bonus threat. -/
  threat : Rat
  /-- Attack-power bonus coefficient. -/
  apBonus : Rat
  /-- Damage and heal threat multiplier. -/
  multiplier : Rat
deriving DecidableEq

/-- Row lookup in a `spell_threat` table input, first
match wins (Rust `spell_threat_entry`,
damage.rs:1347-1349; C++ `GetSpellThreatEntry` at
Spell.cpp:5356). -/
def spellThreatEntry (entries : List (Nat × SpellThreatEntry))
    (spellId : Nat) : Option SpellThreatEntry :=
  match entries.find? (fun row => row.1 = spellId) with
  | some row => some row.2
  | none => none

/-- Damage/heal multiplier from the row, one without one
(Rust `spell_threat_multiplier`, damage.rs:1351-1356;
C++ multiplier read behind the threat scaling at
Spell.cpp:1510-1516 per the inventory). -/
def spellThreatMultiplier (entries : List (Nat × SpellThreatEntry))
    (spellId : Nat) : Rat :=
  match spellThreatEntry entries spellId with
  | some entry => entry.multiplier
  | none => 1

/-- Spell damage becomes threat by the row multiplier,
then the call-site threat spell-mod (Rust
damage.rs:1890-1901; C++ Unit.cpp:839-841 per the
inventory). The damage amount and the spell-mod result
are inputs; white and script damage skip both factors
and threaten 1:1 (damage.rs:1911-1912), which is the
identity on the amount, so it needs no definition here.
The surrounding Rust gates (creature victim, basic AI
kind, attacker alive, not self) stay caller-side at
damage.rs:1878-1887; the self gate reappears in
`addThreat` itself. -/
def spellDamageThreatAmount (damage multiplier : Rat)
    (applyThreatSpellMod : Rat -> Rat) : Rat :=
  applyThreatSpellMod (damage * multiplier)

/-- Direct-heal class factor: paladins threaten at a
quarter, everyone else at a half (Rust damage.rs:1400,
:1408; C++ Spell.cpp:1510-1516 per the inventory). The
class byte itself is an input. -/
def healClassModifier (casterClass : Nat) : Rat :=
  if casterClass = classPaladin then 1 / 4 else 1 / 2

/-- P-THR-19: direct-heal threat amount before division:
gain times class factor times row multiplier, then the
call-site threat spell-mod, in that order (Rust
`heal_threat_assist` amount, damage.rs:1407-1411; C++
Spell.cpp:1510-1516 per the inventory). The gain<=0 and
liveness gates sit in the caller and in
`liveAssistThreat`, as in Rust. -/
def healThreatAmount (gain : Rat) (casterClass : Nat)
    (multiplier : Rat) (applyThreatSpellMod : Rat -> Rat) : Rat :=
  applyThreatSpellMod (gain * healClassModifier casterClass * multiplier)

/-- P-THR-19: periodic refresh amount: flat half with NO
class factor, times the row multiplier, then the
call-site threat spell-mod (Rust
`periodic_tick_threat_assist`, damage.rs:1425-1438; C++
SpellAuras.cpp:5870, :5944, :6109, :6149 per the
inventory). Which periodic shapes call this at all (and
the mana-energize exclusion) is aura-seam dispatch; only
the amount shape is pinned here. -/
def periodicThreatAmount (gain multiplier : Rat)
    (applyThreatSpellMod : Rat -> Rat) : Rat :=
  applyThreatSpellMod (gain * (1 / 2) * multiplier)

/-- P-THR-18: the LIVE divided assist fan-out. Haters are
scanned from the manager table; the threat is split
evenly over ALL of them (single-target division does not
exist live), then each living hater takes a full assist
add crediting the healer (Rust `assist_threat`,
damage.rs:1440-1471; C++ `threatAssist`,
HostileRefManager.cpp:56-70). EXC-THR-13 is named here:
against the crate shape at `hatedByThreatAssist` this
version (a) returns at non-positive threat, deleting the
C++ zero-threat linking (Spell.cpp:1515, :1824 per the
inventory), (b) adds healer, victim, and per-hater
liveness gates, and (c) has no buff zero-link caller at
all. The hater list is captured before any add runs, so
an add that creates a new row for `victim` never joins
its own fan-out. Liveness enters as one predicate input,
creature-row presence as another (the inner full add
ensures its table, ai.rs:1719-1735). -/
def liveAssistThreat (host : ThreatHost) (table : ManagerTable)
    (healer victim : Nat) (threat : Rat) (facts : ThreatSpell)
    (unitAlive : Nat -> Bool) (creatureRowPresent : Nat -> Bool) :
    ManagerTable :=
  if threat <= 0 || facts.noHelpfulThreat
      || !unitAlive healer || !unitAlive victim then table
  else
    let haters := managersHolding table victim
    if haters.isEmpty then table
    else
      let each : Rat := threat / (haters.length : Rat)
      haters.foldl (fun t hater =>
        if unitAlive hater then
          liveAddThreatFull host t hater healer each false
            facts.schoolMask facts true (creatureRowPresent hater)
        else t) table

/-- The per-effect total-threat capture: every flattened
`MOD_TOTAL_THREAT` effect contributes its holder caster
and integer amount in holder order (Rust capture at
aura.rs:720-727 for applies and :1950-1955 for removals;
C++ per-aura `m_amount`, SpellAuras.cpp:3826). -/
def totalThreatCapture (effects : List HolderEffect) :
    List (Nat × Rat) :=
  effects.filterMap (fun eff =>
    if eff.auraType = auraModTotalThreat
    then some (eff.caster, (eff.amount : Rat))
    else none)

/-- P-THR-20: the live total-threat fan-out for ONE
captured amount. The victim must be a living player and
the caster living (the same early returns gate removal);
applying writes the amount only where no temp modifier
is active, removing resets it (Rust
`total_threat_aura_fanout`, ai.rs:1738-1787; C++
`HandleAuraModTotalThreat`, SpellAuras.cpp:3810-3827,
over `addTempThreat`, HostileRefManager.cpp:33-49). -/
def totalThreatAuraFanout (host : ThreatHost)
    (table : ManagerTable) (victim caster : Nat) (amount : Rat)
    (apply : Bool) (victimIsPlayer : Bool)
    (unitAlive : Nat -> Bool) : ManagerTable :=
  if !victimIsPlayer || !unitAlive victim || !unitAlive caster
  then table
  else
    (managersHolding table victim).foldl (fun t hater =>
      updateManager hater (fun m =>
        if apply then
          let temp : Rat :=
            match findReference m victim with
            | some r => r.tempModifier
            | none => 0
          if temp = 0 then setTempModifierOf host m victim amount
          else m
        else resetTempThreatOf host m victim) t) table

/-- P-THR-20: one fan-out per captured effect, in order
(Rust apply loop aura.rs:755-757 and removal loop
aura.rs:1984-1986 over the capture; C++ runs the handler
once per aura effect, SpellAuras.cpp:3810-3827).
Re-running the holder scan between effects is what Rust
does implicitly: each call rescans `managersHolding`. -/
def totalThreatEffectsStep (host : ThreatHost)
    (table : ManagerTable) (victim : Nat)
    (captured : List (Nat × Rat)) (apply : Bool)
    (victimIsPlayer : Bool) (unitAlive : Nat -> Bool) :
    ManagerTable :=
  captured.foldl (fun t (row : Nat × Rat) =>
    totalThreatAuraFanout host t victim row.1 row.2 apply
      victimIsPlayer unitAlive) table

/-- P-THR-23: bonus-threat amount. A missing row, or a
row with both fields zero, gives no amount; otherwise
flat threat plus AP-bonus times the attack-type attack
power (entered already selected), then the call-site
threat spell-mod (Rust `handle_threat_spells` head,
damage.rs:1486-1499, AP read at :1373-1380; C++
Spell.cpp:5356-5362). -/
def bonusThreatAmount (entry : Option SpellThreatEntry)
    (attackPower : Rat) (applyThreatSpellMod : Rat -> Rat) :
    Option Rat :=
  match entry with
  | none => none
  | some e =>
      if e.threat = 0 && e.apBonus = 0 then none
      else some (applyThreatSpellMod (e.threat + e.apBonus * attackPower))

/-- P-THR-23: bonus-threat fan-out. A zero amount after
the spell-mod, and a dead caster, do nothing. Positive
spells assist each living victim (dividing per victim
through `liveAssistThreat`); negative spells directly
add the caster to each living creature victim's table
(Rust `handle_threat_spells`, damage.rs:1492-1523; C++
Spell.cpp:5347-5404). EXC-THR-14 is named here: the
`positive` input is Rust's whole-spell predicate where
every present effect must be positive (entry.rs:877-880),
while C++ aborts a spell whose effects are mixed
(Spell.cpp:5364-5380); a mixed Rust spell simply takes
the arm its predicate picks. U-THR-3 also touches this
definition: C++ skips missed targets inside the loop
(Spell.cpp:5384), while Rust takes a precomputed victim
list whose caller-side equivalence was not traced. The
amount itself is `bonusThreatAmount`, hoisted so the
spell-mod runs once before either arm, as in Rust. -/
def handleThreatSpellsStep (host : ThreatHost)
    (table : ManagerTable) (caster : Nat) (amount : Option Rat)
    (facts : ThreatSpell) (positive : Bool) (victims : List Nat)
    (unitAlive : Nat -> Bool) (guidIsCreature : Nat -> Bool)
    (creatureRowPresent : Nat -> Bool) : ManagerTable :=
  match amount with
  | none => table
  | some threat =>
      if threat = 0 || !unitAlive caster then table
      else if positive then
        victims.foldl (fun t victim =>
          if unitAlive victim then
            liveAssistThreat host t caster victim threat facts
              unitAlive creatureRowPresent
          else t) table
      else
        victims.foldl (fun t victim =>
          if guidIsCreature victim && unitAlive victim then
            liveAddThreatFull host t victim caster threat false
              facts.schoolMask facts false (creatureRowPresent victim)
          else t) table

/-- P-THR-26: flat-threat spell effect. On a creature
victim, the effect value (computed caller-side, with its
own modifier application at effects.rs:1510-1517) goes
through the SIMPLE add for the caster (Rust
effects.rs:1505-1520; C++ `EffectThreat`,
SpellEffects.cpp:3401-3412). The arm additionally gates
on a living victim and a living caster unit
(`AzerothSpec.ExecuteGate.threatGate`, C++
SpellEffects.cpp:3403). EXC-THR-9 is named here:
the simple add forwards no spell facts, so the crate
spellmod, crit, and school paths all see the identity
shape where C++ adds with the spell entry
(SpellEffects.cpp:3409). -/
def effectThreatStep (host : ThreatHost) (table : ManagerTable)
    (victim caster : Nat) (value : Rat) (victimIsCreature : Bool)
    (victimAlive casterAlive : Bool)
    (creatureRowPresent : Bool) : ManagerTable :=
  if AzerothSpec.ExecuteGate.threatGate victimIsCreature victimAlive
      casterAlive then
    liveAddThreat host table victim caster value creatureRowPresent
  else table

/-- P-THR-9 (ARM A): effect taunt. On a creature victim, the
taunter's threat rises PERMANENTLY to the live victim's level via
the simple add, then the live victim switches at once (Rust
`effect::ATTACK_ME` arm, effects.rs:1527-1578; C++
`EffectTaunt`, SpellEffects.cpp:3254-3293, 1.10.2+ arm live at
build 1.12.1). Gates, in code order: both units present
(`:3256-57`, existence only — a dead caster still taunts, so no
liveness input here); the dont-report skip for a non-player
already on the caster (`:3261-68`, packet-only, no state change);
the `CanHaveThreatList` creature-plus-alive shape (`:3271`,
shared with the THREAT arm — totem/pet/charm/flag refinements
unmodeled); a remembered live victim. The bump runs before the
switch so a rowless taunter's fresh row exists for
`setCurrentVictimIfCan`. The execute log (`:3292`) is unmodeled:
`SMSG_SPELL_GO` carries no execute bytes anywhere in the port. -/
def effectTauntStep (host : ThreatHost) (table : ManagerTable)
    (victim taunter : Nat) (victimIsCreature victimAlive : Bool)
    (taunterPresent alreadyOnCaster : Bool)
    (creatureRowPresent : Bool) : ManagerTable :=
  if !victimIsCreature || !victimAlive || !taunterPresent
      || alreadyOnCaster then
    table
  else match lookupManager table victim with
    | none => table
    | some m =>
      match m.currentVictim with
      | none => table
      | some current =>
        let bumped :=
          liveAddThreat host table victim taunter
            (getThreat m current true - getThreat m taunter false)
            creatureRowPresent
        updateManager victim
          (fun mm => setCurrentVictimIfCan mm taunter) bumped

/-- P-THR-25: evade wipe replaces the whole table with a
fresh one (Rust ai.rs:2247-2248; C++ evade reaches
`DeleteThreatList`, Unit.cpp:7542, over
ThreatManager.cpp:363-368). This differs from
`clearReferences` in exactly one observable: the dirty
flag resets too. -/
def evadeThreatWipe (owner : Nat) : Manager :=
  newManager owner

/-- P-THR-25: battleground-end purge drops one player
from every table in the map; absent rows are silent
no-ops, and each table transforms independently so order
is unobservable (Rust `bg_purge_player_threat`,
battlegrounds.rs:1708-1717; C++ per-player
`deleteReferences` at battleground end, over
HostileRefManager.cpp:118-128). -/
def bgPurgePlayerThreat (table : ManagerTable) (player : Nat) :
    ManagerTable :=
  table.map (fun row => (row.1, removeReference row.2 player))

/-- Drop one owner's whole table, keeping survivor order
(Rust `self.ai.remove(&victim)`, damage.rs:2062, over the
`HashMap` AI store, map.rs:840: the entry and its
`ThreatManager` go together, unconditionally). Every row
keyed by `victim` goes; reachable live tables hold at
most one, as in the map. -/
def dropManager (table : ManagerTable) (victim : Nat) :
    ManagerTable :=
  table.filter (fun row => row.1 != victim)

/-- P-THR-25 (kill_unit tables; EXC-THR-2, closed by
JEF-389): the production kill path's threat effect
(Rust `kill_unit`, damage.rs:1940).
The head marks the victim dead (`JustDied`, then
`Corpse` for creatures, so `is_alive` is already false);
the tail stops its swing (:2061, no table effect),
unconditionally drops its AI entry with its manager
(:2062, `dropManager`), removes the victim's row from
every surviving table (:2070-2072 over
`remove_reference`, manager.rs:257-274: absent rows
no-op and a current-victim hit clears itself), then
removes every aura on it back-to-front (:2073 over
`remove_all_auras`, aura.rs:2035). Each aura removal
captures its `MOD_TOTAL_THREAT` effects
(aura.rs:1950-1955) and runs one removal fan-out per
effect (aura.rs:1984-1986), so the step composes the
P-THR-20 removal fan-outs over the survivors, in that
order. `victimEffects` is the victim's flattened holder
effects in removal order (holders reversed; order is
unobservable for removals, whose first reset clears the
stored modifier), and `unitAlive` is the pre-kill
predicate: the fan-outs see the victim dead, so their
living-player gate (ai.rs:1738-1787) makes every one a
no-op. The composition is spelled out so that gating is
proven, not assumed. Taunt-effect fades run in the same
strip and likewise no-op, on the dead-victim gate
(`tauntAuraFadeStep_of_dead_victim`, input-general over
the unmodeled melee bit); only the fan-out composition
is written out here. The death channel strip
(damage.rs:2043-2060) removes victim-cast holders
elsewhere through the same funnel with the dead victim
as caster, so it meets the dead-caster gate and likewise
leaves tables unchanged; only the `remove_all_auras`
composition is written out here.
JEF-389 CLOSED the EXC-THR-2 divergence modeled here
before: surviving tables used to keep the victim's row
(temp modifiers included) until some other path removed
it, where EXC-THR-1 lets a dead front row abort
selection. C++ deletes those rows and clears the
victim's own list (Unit.cpp:1136, :1184 per the
inventory), and Rust now matches both halves: the drop
plus the survivor purge. Killing a victim that owns no
table (every player victim) therefore removes its rows
everywhere instead of the old identity.
Residual (named, not modeled): C++ skips the own-list
clear for pet victims (`IsPet`, Unit.cpp:1178) while
Rust drops the pet AI entry too — a potential
sub-divergence if a pet-victim trace ever pins the own
table. -/
def killUnitThreatStep (host : ThreatHost) (table : ManagerTable)
    (victim : Nat) (victimEffects : List HolderEffect)
    (victimIsPlayer : Bool) (unitAlive : Nat -> Bool) :
    ManagerTable :=
  totalThreatEffectsStep host
    ((dropManager table victim).map
      (fun row => (row.1, removeReference row.2 victim)))
    victim (totalThreatCapture victimEffects) false victimIsPlayer
    (fun u => if u = victim then false else unitAlive u)

/-- P-THR-9 (ARM D): live selection with the taunt-first
head. Casters (newest first, from `tauntAuraCasters`) are
tried in order; the first targetable one wins WITHOUT
touching the manager (Rust `select_taunt_target`,
target_select.rs, consulted at the top of
`get_hostile_target` and the combat loop, ai.rs; C++
`SelectHostileTarget`, Unit.cpp:7666-7670 — the taunt
path never calls `getHostileTarget`, so no current-victim
write lands). With no live caster the threat selection
runs as before. `targetable` is the `unit_targetable_by`
input (C'Thun precedent, boss_cthun.cpp:406 — deliberately
NOT `IsValidAttackTarget`, sidestepping the EXC-THR-12
reaction arms; the alive arm is the dead-taunter skip,
the GM screen the GM arm). EXC-THR-3 closes here: C++
consults the taunt target BEFORE the threat list
(:7666-7670, list maintenance at :7616-7628 and
Unit.h:1105-1106), suppresses evade while held (:7692,
ARM E), and applies/fades through the aura arms (ARM BC);
all four arms are ported. On taunted ticks the head
bypasses the second-choice scan, so 391/EXC-THR-4 is
RE-MASKED there and intact elsewhere. Residual: the
fade-step reselect still models bare `getHostileTarget`
while production reselects through the head — identical
with no sibling holders (every trace), named where they
survive a fade. -/
def liveSelectVictim (host : ThreatHost) (m : Manager)
    (targetable : Nat -> Bool) : List Nat -> Manager × Option Nat
  | [] => getHostileTarget host m
  | caster :: rest =>
      if targetable caster then (m, some caster)
      else liveSelectVictim host m targetable rest

/-- Taunt aura casters, newest holder first: holders are
walked in reverse, kept when any of their aura types is
`MOD_TAUNT`, and projected to casters (Rust
`taunt_aura_casters`, target_select.rs:242-254; C++
reverse `GetAurasByType(SPELL_AURA_MOD_TAUNT)` iteration
in the C'Thun script, boss_cthun.cpp:398 per the Rust
doc comment and the inventory). Holders enter as
(caster, aura type list) rows in application order.
This re-derivation from holders is the only taunt-caster
list Rust has; there is no stored list (EXC-THR-3,
closed by JEF-390 ARM D). -/
def tauntAuraCasters (holders : List (Nat × List Nat)) : List Nat :=
  holders.reverse.filterMap (fun row =>
    if row.2.contains auraModTaunt then some row.1 else none)

/-- P-THR-9 (ARM E): caller-evade composition. The AI
loop's none-arm evades exactly when selection yields none
and no `MOD_TAUNT` aura is held; a held taunt keeps combat
and the table (Rust ai.rs:2321-2336; C++
`SelectHostileTarget` tail, Unit.cpp:7691-7714). The
`GetCharmerGuid` disjunct (:7692) is NOT ported (named
residual), and the attacker-without-chase keep-out
(:7699-7706) belongs to the selection arms. `tauntHeld` is
the `unit_has_aura_type` presence bit; on evade the table
is the fresh wipe. -/
def callerEvadeStep (m : Manager) (sel : Option Nat)
    (tauntHeld : Bool) : Manager × Bool :=
  match sel with
  | some _ => (m, false)
  | none =>
      if tauntHeld then (m, false)
      else (evadeThreatWipe m.owner, true)

/-- P-THR-9 (ARM BC): taunt-aura apply wrapper, table
effect. Past the gates the victim's manager takes the
`tauntApply` raise; the row-presence, current-victim,
and live-temp no-ops inherit from it (Rust
`taunt_aura_apply`, ai.rs; C++ `Unit::TauntApply`,
Unit.cpp:7546-7572, reached from `HandleModTaunt`,
SpellAuras.cpp:3829-3857). Gates, in code order: the
GM-taunter early-out (ARM D, `:7550`), the
`CanHaveThreatList` creature-plus-alive shape, a live
taunter, and the already-on-taunter early-out. The
`:7550` `!taunter` null arm is unreachable (sole C++
caller pre-gates liveness; Rust guids are non-null and
the live-caster gate subsumes absence). Outside the table
model, by design: the melee switch, facing, packets, and
combat flags (pinned by the `fix_390_taunt_` Rust legs),
and the fear/confuse gate (it guards only those unit
effects — no table change on a rowed taunter). Residual:
with no table the step is the identity, C++-true, while
Rust seats a zero row through `enter_combat` on a fresh
rowless taunter — the rowed case is exact, and no
trace exercises the corner. -/
def tauntAuraApplyStep (host : ThreatHost) (table : ManagerTable)
    (victim taunter : Nat) (victimIsCreature victimAlive : Bool)
    (taunterAlive alreadyOnTaunter taunterIsGM : Bool) :
    ManagerTable :=
  if !victimIsCreature || !victimAlive || !taunterAlive
      || alreadyOnTaunter || taunterIsGM then
    table
  else match lookupManager table victim with
    | none => table
    | some _ =>
      updateManager victim
        (fun mm => tauntApply host mm taunter) table

/-- P-THR-9 (ARM BC): taunt-aura fade wrapper, table
effect plus the evicted bit. Past the gates an empty
online list leaves combat (the fresh wipe, flag set),
else the temp clears and the selector re-seats the
current victim (Rust `taunt_aura_fade`, ai.rs; C++
`Unit::TauntFadeOut`, Unit.cpp:7576-7612). Gates, in code order: the
GM-taunter early-out (ARM D, `:7580`), the
creature-plus-alive shape, a live taunter, and melee
still on the taunter. The `:7580` `!taunter` null arm is
unreachable, as on the apply half. With no table the step
is the identity with the flag clear: Rust routes there
into `enter_evade_mode` (C++ always owns a manager, so
missing reads as empty), whose entry-dependent effects
skip and whose table outcome is the same absence. The
reselect runs the current selector (ARM D head). Outside
the table model, by design: the fear/confuse tail
gate (facing only, no table change), the leave-combat
non-table effects, nested fades from the evict aura
strip (no trace carries sibling holders), and the
linking event. -/
def tauntAuraFadeStep (host : ThreatHost) (table : ManagerTable)
    (victim taunter : Nat) (victimIsCreature victimAlive : Bool)
    (taunterAlive meleeIsTaunter taunterIsGM : Bool) :
    ManagerTable × Bool :=
  if !victimIsCreature || !victimAlive || !taunterAlive
      || !meleeIsTaunter || taunterIsGM then
    (table, false)
  else match lookupManager table victim with
    | none => (table, false)
    | some m =>
      if m.online.entries.isEmpty then
        (updateManager victim
          (fun _ => evadeThreatWipe victim) table, true)
      else
        let faded := tauntFadeOut host m taunter
        let (m', _) := getHostileTarget host faded
        (updateManager victim (fun _ => m') table, false)

/-- P-THR-24: the C'Thun taunt head, the one live
taunt-priority site. Casters are tried newest first; the
first both targetable and in melee reach wins, and every
caster skipped before it (or all of them) loses all
threat through the exact `-100` percent arm, keeping the
row at zero (Rust cai_aq_temple.rs:6721-6731 over
target_select.rs:246-254 and scripts.rs:3409-3423; C++
boss_cthun.cpp:399-438 per the inventory). U-THR-4
touches the `targetable` input: Rust reads
`unit_targetable_by`, C++ reads in-map plus targetable,
and whether the Rust helper implies same-map was not
verified. When no caster wins, the script falls back to
other target selection (cai_aq_temple.rs:6732-6742);
only the head itself is modeled here. -/
def cthunTauntHead (host : ThreatHost) (m : Manager)
    (targetable : Nat -> Bool) (canReachMelee : Nat -> Bool) :
    List Nat -> Manager × Option Nat
  | [] => (m, none)
  | caster :: rest =>
      if targetable caster && canReachMelee caster
      then (m, some caster)
      else cthunTauntHead host
        (modifyThreatPercent host m caster (-100))
        targetable canReachMelee rest

end AzerothSpec.Threat
