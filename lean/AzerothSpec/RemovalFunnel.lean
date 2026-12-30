/-
Aura removal funnel — Lean 4 model (aura seam JEF-325, slice
JEF-346).

Pins: each definition is pinned in its doc comment to the Rust
source and to the C++ parity oracle (VMaNGOS is Tier 1 truth;
see `agent-docs/spec-mapping.md`, reqs P-AUR-11..P-AUR-13, P-AUR-16,
and the CD-9 cooldown coupling). This file models the RUST
behavior branch-for-branch. Where Rust and C++ diverge, the
divergence stays a named exception (EXC-AUR-19..22, 24..26 in
this file) recorded at the exact definition it touches.
Theorems and golden traces are the following slices.

Every holder removal in Rust funnels through one function,
`remove_aura_at_mode` (aura.rs:1848-2033): expiry, dispel,
cancel, displacement (StackGate), death cleanup, orphan and
interrupt strips all extract ONE whole holder by index there,
run the unapply/script/stat battery, and convert any
cooldown-on-event hold into its timed cooldown (CD-9). This
model keeps that shape: every public removal below is a
selection of holders plus an execution order, realized
through the single `removeCore`, which is also the only place
CD-9 `conversions` are computed. The timer seam's expiry and
orphan sweeps (`Aura.updateUnitAuras`, `Aura.orphanSweep`,
AU-4) compute the same survivor sets from the countdown side;
`sweepRemove` is the funnel-side adapter between the two.

Rust sources:
* Funnel + modes: `vmangos-rs/crates/mangos-map/src/`
  `spells/aura.rs:1843-2033` (remove_at / remove_at_mode,
  CD-9 arm :2014-2019), `spells.rs:417-422` (AuraRemoveMode),
  `spells.rs:234-237` (ATTR_COOLDOWN_ON_EVENT)
* Selection loops: aura.rs:2035-2043 (remove all),
  :2069-2079 (by spell), :2088-2111 (cancel), :2344-2361
  (by caster+spell), :857-882 (interrupt flags, causing
  aura), :2815-2853 + :2900-2905 (orphan + expiry sweeps),
  `spells/effects.rs:1370-1504` (dispel: candidates, resist,
  stack-narrow removal)
* Event conversion: `spells/cooldown.rs:398-447`
  (`start_event_cooldown`, modeled in `AzerothSpec.Cooldown`)
* Save filter: aura.rs:150-207 (`savable_auras_from`)

C++ oracle: `Objects/Unit.cpp` (:3817-3831 remove by
caster+spell, :3914-3928 remove all by spell, :3974-3988
single-target save handling, :4023-4084 removal spine),
`Spells/SpellAuras.cpp:6752-6758` (fade conversion),
`Objects/Player.cpp:21950-21971` (cooldown-event packet,
packet side unmodeled — U1). All under `vmangos/src/game/`.

Idealizations, uniform across the file:

* Holder lists, GUIDs, and flags as in `AzerothSpec.StackGate`
  (`Held` over `Aura.Holder`); indices are positions in the
  victim's holder list, the same indices Rust removes by.
* The funnel's unit-side effects — script before/after hooks,
  stat and health-energy adjustments, threat fanout, derived
  refresh battery, VS dirtying — never change which holders
  remain and are out of the model; P-AUR-13 pins the funnel
  SHAPE (one whole-holder extraction point, mode passed to
  those hooks, mode-blind CD-9 arm), not the battery.
* CD-9 is modeled as data: `conversions` is the ordered list
  of `(caster, spell)` fades a removal triggers. Applying a
  fade to a cooldown store is
  `AzerothSpec.Cooldown.startEventCooldown`, composed by the
  caller in list order (it is a no-op without a permanent
  hold, so over-emission here would still be safe — but the
  list is exact: one entry per removed on-event holder).
  `onEvent` inputs are the extraction of the Rust funnel test
  (spell present in the store and COOLDOWN_ON_EVENT set);
  `cooldownOnEventOf` computes it from a `SpellInfo` store.
* Dispel resist rolls arrive as per-index verdicts; the RNG
  stays out, as in every seam.
-/

import AzerothSpec.StackGate

namespace AzerothSpec.RemovalFunnel

open AzerothSpec.StackGate

/-- `SPELL_ATTR_COOLDOWN_ON_EVENT` (Attributes bit 25,
spells.rs:236-237): the funnel converts the caster's
permanent hold to its timed cooldown when a holder of such a
spell fades (CD-9). -/
def attrCooldownOnEvent : Nat := 0x02000000

/-- Aura remove modes (Rust `AuraRemoveMode`, spells.rs;
C++ `AuraRemoveMode`, `UnitDefines.h:313-325`, JEF-538). EXC-AUR-22
(CLOSED by JEF-538 for the vocabulary half): eleven modes against
the eleven C++ names, in C++ order — Rust `remove_aura_at` is
exactly `remove_aura_at_mode` at Default, cancel/dispel/expiry
sweeps route Cancel/Dispel/Expire, the charged-only rebuild
routes Stack (`Unit.cpp:3374`), death cleanup routes Death
(`Unit.cpp:4188`), and channel-end strips route Channel
(`Spell.cpp:5003/5011`). Delete/ShieldBreak/Range/Group have no
Rust producer yet. The mode reaches only the script
hook seams in the funnel; the holder-list result of
`removeAtMode` is mode-independent, which is itself the
observable content of this exception. -/
inductive RemoveMode where
  /-- Everything not routed below. -/
  | default
  /-- Replace by a similar aura (`Unit.cpp:3374/3420`). -/
  | stack
  /-- Player cancel (cancelable-gated). -/
  | cancel
  /-- Dispel effect removal. -/
  | dispel
  /-- Death cleanup (`Unit.cpp:4188`). -/
  | death
  /-- Logout/pet-unsummon fast path (no Rust producer yet). -/
  | delete
  /-- Absorb-shield break (no Rust producer yet). -/
  | shieldBreak
  /-- Duration expiry sweep. -/
  | expire
  /-- Channel finish/cancel (`Spell.cpp:5003/5011`). -/
  | channel
  /-- Area-aura out-of-range (no Rust producer yet). -/
  | range
  /-- Out-of-group (no Rust producer yet). -/
  | group
deriving DecidableEq

/-- C++ `AuraRemoveMode` ordinals (`UnitDefines.h:313-325`),
for trace emission. -/
def modeCode : RemoveMode → Nat
  | .default => 0
  | .stack => 1
  | .cancel => 2
  | .dispel => 3
  | .death => 4
  | .delete => 5
  | .shieldBreak => 6
  | .expire => 7
  | .channel => 8
  | .range => 9
  | .group => 10

/-- CD-9 fade test for one spell id against a spell store
(Rust funnel arm, aura.rs:2014-2019): the spell must be in
the store and carry COOLDOWN_ON_EVENT. -/
def cooldownOnEventOf (store : List SpellInfo) (spellId : Nat) :
    Bool :=
  match lookupSpell store spellId with
  | some spell => hasBit spell.attributes attrCooldownOnEvent
  | none => false

/-- One funnel execution's result. -/
structure Removal where
  /-- Mode the removal ran under (script seams only). -/
  mode : RemoveMode
  /-- Surviving holders, original order. -/
  survivors : List Held
  /-- Removed holders in funnel order: the order
  `remove_aura_at_mode` extracted them, hence the order
  script/stat/CD-9 side effects fired. -/
  removed : List Held
  /-- CD-9 fades triggered, `(caster, spell)` in removal
  order; feed to `Cooldown.startEventCooldown` in order. -/
  conversions : List (Nat × Nat)
deriving DecidableEq

/-- CD-9 coupling (Rust aura.rs:2014-2019 over
cooldown.rs:398-447; C++ SpellAuras.cpp:6752-6758): every
removed holder whose spell is cooldown-on-event converts
its CASTER's hold, whatever the mode — expiry, dispel,
cancel, and displacement all fade the aura the same way.
One entry per removed holder, removal order. -/
def eventConversions (removed : List Held)
    (onEvent : Nat → Bool) : List (Nat × Nat) :=
  removed.filterMap (fun h =>
    if onEvent h.base.spellId then some (h.base.caster, h.base.spellId)
    else none)

/-- The single funnel point of the model: wrap a computed
`(survivors, removedInOrder)` split with its mode and CD-9
conversions. Every removal definition below ends here, so
no path can remove a holder without the fade test — the
model form of Rust's single `remove_aura_at_mode`. -/
def removeCore (mode : RemoveMode) (onEvent : Nat → Bool)
    (split : List Held × List Held) : Removal :=
  { mode := mode
    survivors := split.1
    removed := split.2
    conversions := eventConversions split.2 onEvent }

/-- P-AUR-13: remove the holder at one index through the
funnel (Rust `remove_aura_at_mode`, aura.rs:1848-2033; C++
Unit.cpp:4023-4084). Out-of-range indices remove nothing
(Rust returns after the dirty insert, aura.rs:1943-1946 —
the holder list is untouched either way). EXC-AUR-20
(narrowed JEF-537 arm 1): the funnel entry points
(`removeAtMode` and every selection loop above it) stay
whole-holder; per-effect removal exists only in the orphan
pre-pass (Rust `remove_single_aura_effect`, aura.rs:4767,
driven by `remove_orphaned_persistent_holder`, aura.rs:4965,
at the pre-pass, aura.rs:6045; C++
`RemoveSingleAuraFromSpellAuraHolder(holder, index)`,
Unit.cpp:4086-4096 via `PersistentAreaAura::Update`,
SpellAuras.cpp:879), which drops persistent-area slots and
keeps siblings — the holder exits through the funnel only
for its last effect. The remaining C++-only narrow paths
(area-aura range/group, bind-sight visibility, Ghost-Wolf
water-walking) stay unmodeled. EXC-AUR-24
(kept): the funnel itself interrupts no channel and cleans
up no triggered casts; the one channel-aware removal lives
outside it, in `cancelBySpell`'s interrupt arm. -/
def removeAtMode (holders : List Held) (index : Nat)
    (mode : RemoveMode) (onEvent : Nat → Bool) : Removal :=
  let split :=
    ((Aura.enumerate holders).filterMap (fun p =>
        if p.1 = index then none else some p.2),
      (Aura.enumerate holders).filterMap (fun p =>
        if p.1 = index then some p.2 else none))
  removeCore mode onEvent split

/-- `removeAtMode` at Default (Rust `remove_aura_at`,
aura.rs:1843-1845) — the call every displacement and strip
makes (EXC-AUR-22). -/
def removeAt (holders : List Held) (index : Nat)
    (onEvent : Nat → Bool) : Removal :=
  removeAtMode holders index .default onEvent

/-- Remove a set of indices back-to-front (the shared Rust
sweep shape: collect indices, sort by `Reverse(index)` or
iterate `.rev()`, then `remove_aura_at` each so earlier
removals never shift later indices). Survivors keep order;
removed come out in descending-index funnel order. Indices
are those of the input list and are assumed distinct, as
every Rust collector produces them from one `enumerate`. -/
def removeByIndices (holders : List Held) (indices : List Nat)
    (mode : RemoveMode) (onEvent : Nat → Bool) : Removal :=
  let descending := indices.mergeSort (fun a b => b ≤ a)
  let removed := descending.filterMap (fun i => holders[i]?)
  let survivors := (Aura.enumerate holders).filterMap (fun p =>
    if indices.contains p.1 then none else some p.2)
  removeCore mode onEvent (survivors, removed)

/-- Remove by predicate with an explicit funnel order: the
position loops below remove front-to-back (each `position`
search finds the first match of the shrinking list, so the
net removed order is ascending holder order), while the
index sweeps remove back-to-front. `descending` selects
which shape; survivors always keep holder order. -/
def removeMatching (holders : List Held) (gone : Held → Bool)
    (descending : Bool) (mode : RemoveMode)
    (onEvent : Nat → Bool) : Removal :=
  let split := splitRemove holders gone
  let removed := if descending then split.2.reverse else split.2
  removeCore mode onEvent (split.1, removed)

/-- P-AUR-11: remove every holder of one `(spell, caster)`
pair (Rust `remove_aura_by_caster_spell`, aura.rs:2344-2361;
C++ `RemoveAurasByCasterSpell`, Unit.cpp:3817-3831) — the
exclusivity displacement primitive, at Default mode
(EXC-AUR-22). Same-spell holders from other casters stay.
The channel-end twin in cast.rs (modeled for survivors as
`Aura.removeHoldersByCasterSpell`) removes back-to-front by
`rposition`: the survivor list agrees, the funnel order of
side effects is reversed between the two Rust sites. -/
def removeByCasterSpell (holders : List Held)
    (spellId caster : Nat) (onEvent : Nat → Bool) : Removal :=
  removeMatching holders
    (fun h => h.base.spellId = spellId && h.base.caster = caster)
    false .default onEvent

/-- P-AUR-12: remove every holder of one spell, any caster
(Rust `remove_auras_due_to_spell`, aura.rs:2069-2079; C++
Unit.cpp:3914-3928): the chain-lower displacement and the
proc-charge exhaustion path. No cancelable gate. -/
def removeAllBySpell (holders : List Held) (spellId : Nat)
    (onEvent : Nat → Bool) : Removal :=
  removeMatching holders (fun h => h.base.spellId = spellId)
    false .default onEvent

/-- Remove all holders back-to-front (Rust `remove_all_auras`,
aura.rs:2035-2043: repeatedly removes `len - 1`). -/
def removeAllHolders (holders : List Held)
    (onEvent : Nat → Bool) : Removal :=
  removeCore .default onEvent ([], holders.reverse)

/-- Cancel's channel arm (Rust `cancel_aura` head,
aura.rs:2088-2100): cancelling the spell the victim is
currently channeling interrupts the channel first (which
strips the holder through the channel-end path); the holder
loop in `cancelBySpell` runs regardless. `channelingSpell`
is the victim's open channel spell, `none` when no channel
is running; `channeled` is `StackGate.isChanneled` of the
cancelled spell (a missing spell row reads false, as the
Rust `is_some_and` does). -/
def cancelInterruptsChannel (channeled : Bool)
    (channelingSpell : Option Nat) (spellId : Nat) : Bool :=
  channeled && channelingSpell = some spellId

/-- Cancel-aura holder loop (Rust `cancel_aura`,
aura.rs:2088-2111): every holder of the spell that is
cancelable, at Cancel mode, front-to-back. Non-cancelable
holders of the same spell stay — positivity and
NO_AURA_CANCEL were folded into `Held.cancelable` at apply
(`StackGate.freshHeld`). U-AUR-1: where the client cancel
request is admitted server-side was not pinned in the
inventory; this loop is the enforcement point the Rust code
exposes. -/
def cancelBySpell (holders : List Held) (spellId : Nat)
    (onEvent : Nat → Bool) : Removal :=
  removeMatching holders
    (fun h => h.base.spellId = spellId && h.cancelable)
    false .cancel onEvent

/-- Dispel type mask from the dispel effect's misc value
(Rust effects.rs:1363-1375; C++ `GetDispellMask`,
SpellEntry.h:448-455): negative or 7 means all types
`0x1E` (MAGIC/CURSE/DISEASE/POISON, `DISPEL_ALL_MASK`,
SpellDefines.h:687), below 31 the single bit, otherwise
nothing. -/
def dispelMask (miscValue : Int) : Nat :=
  if miscValue < 0 || miscValue = 7 then 0x1E
  else if miscValue < 31 then 2 ^ miscValue.toNat
  else 0

/-- Dispel candidate test for one holder (Rust
effects.rs:1385-1390): the holder's spell must be in the
store with dispel type below 32 whose bit is in the mask;
for MAGIC (1) and POISON (4), positive holders stay on
friendly targets and negative holders on hostile ones —
the `positive = friendly` skip. `resisted` is the
extraction of the per-holder resist roll
(effects.rs:1392-1408: holder-caster resist-dispel mod over
a zero base; a won roll keeps the aura). -/
def dispelCandidate (friendly : Bool) (maskWord dispel : Nat)
    (positive resisted : Bool) : Bool :=
  dispel < 32 && hasBit maskWord (2 ^ dispel)
    && !((dispel = 1 || dispel = 4) && positive = friendly)
    && !resisted

/-- Candidate indices for one dispel effect, in stored
order (Rust effects.rs:1376-1430; C++ `EffectDispel`,
SpellEffects.cpp:2442-2496). `dispelOf` is the store
extraction (spell to dispel type, `none` skips the holder);
`resistedAt` gives the resist verdict per holder index.
A zero `count` still attempts one dispel (:2443-2444), and
each attempt — hit or resisted — is consumed (:2445-2469):
the take runs over resist-blind candidates, then resisted
picks are dropped without refunding the attempt. Stored
order, not random — the Rust comment records that choice
at the same site. -/
def dispelCandidates (holders : List Held) (count : Nat)
    (miscValue : Int) (friendly : Bool)
    (dispelOf : Nat → Option Nat) (resistedAt : Nat → Bool) :
    List Nat :=
  let mask := dispelMask miscValue
  let cands := (Aura.enumerate holders).filterMap (fun p =>
    match dispelOf p.2.base.spellId with
    | none => none
    | some d =>
      if dispelCandidate friendly mask d p.2.positive false
        then some p.1 else none)
  let attempts := cands.take (if count == 0 then 1 else count)
  attempts.filter (fun i => !resistedAt i)

/-- Dispel survivors under the stack narrow (JEF-537 arm
2; Rust effects.rs dispel arm, C++
`RemoveAuraHolderFromStack`, `Unit.cpp:3883-3897` over
`ModStackAmount`, `SpellAuras.cpp:6789-6810`): picked
indices that hit a stacked holder of a stacking spell
(`stackCapOf` nonzero and `1 < stack`) survive with one
stack less — durations ride along untouched (no clock
restore on decrease, `SpellAuras.cpp:6847-6849`), effect
amounts rescale in the AU seam (out of this model, as in
`doseHeld`); every other picked index drops. `keep`/`drop`
partition the picks, so each index lands in exactly one
arm. -/
def dispelSurvivors (holders : List Held) (keep drop : List Nat) :
    List Held :=
  (Aura.enumerate holders).filterMap (fun p =>
    if drop.contains p.1 then none
    else if keep.contains p.1 then some { p.2 with stack := p.2.stack - 1 }
    else some p.2)

/-- One dispel effect (Rust `effect::DISPEL`,
effects.rs dispel arm; C++ `EffectDispel`,
`SpellEffects.cpp:2442-2496`): decrement the stacked
survivors of up to `count` attempts (zero clamps to one;
each attempt — hit or resisted — is consumed) and remove
the remaining single-stack picks back-to-front at Dispel
mode. EXC-AUR-21 (NARROWED by JEF-537 arm 2): dispel
removes the whole holder only at stack 1 (or for a
non-stacking spell, `stackCapOf` zero — C++
`ModStackAmount` returns true when `StackAmount` is zero,
`SpellAuras.cpp:6793-6795`); a stacked holder of a stacking
spell survives at stack-1 and exits via the funnel only at
0. There is still no per-effect dispel (EXC-AUR-20), so a
removed multi-aura holder loses every aura it carries to
one dispel hit. -/
def dispelByMask (holders : List Held) (count : Nat)
    (miscValue : Int) (friendly : Bool)
    (dispelOf : Nat → Option Nat) (resistedAt : Nat → Bool)
    (stackCapOf : Nat → Nat)
    (onEvent : Nat → Bool) : Removal :=
  let picks :=
    dispelCandidates holders count miscValue friendly dispelOf
      resistedAt
  let (keep, drop) := picks.partition (fun i =>
    match holders[i]? with
    | some h => stackCapOf h.base.spellId ≠ 0 && 1 < h.stack
    | none => false)
  let removed := drop.reverse.filterMap (fun i => holders[i]?)
  removeCore .dispel onEvent (dispelSurvivors holders keep drop, removed)

/-- Interrupt-flag strip (Rust
`remove_auras_with_interrupt_flags`, aura.rs:857-875):
holders whose spell (other than `exceptSpell`) shares a bit
with `flags`, back-to-front at Default mode.
`interruptFlagsOf` is the store extraction (spell to
`AuraInterruptFlags`, 0 when the row is missing — the Rust
`is_some_and` test then fails). EXC-AUR-26 (kept): the
strip tests flags and the exception only; the C++-side
proc/stealth/invisibility guards that keep certain flagged
auras through an interrupt event have no Rust counterpart
here. -/
def removeWithInterruptFlags (holders : List Held)
    (flags exceptSpell : Nat) (interruptFlagsOf : Nat → Nat)
    (onEvent : Nat → Bool) : Removal :=
  let indices := (Aura.enumerate holders).filterMap (fun p =>
    if p.2.base.spellId ≠ exceptSpell
        && hasBit (interruptFlagsOf p.2.base.spellId) flags
      then some p.1 else none)
  removeByIndices holders indices .default onEvent

/-- Remove spells causing an aura kind (Rust
`remove_spells_causing_aura`, aura.rs:877-891): holders
carrying any present effect of the aura type, back-to-front
at Default mode. Reads the timer-seam effect states on each
holder, not the spell row. -/
def removeSpellsCausingAura (holders : List Held) (kind : Nat)
    (onEvent : Nat → Bool) : Removal :=
  removeMatching holders
    (fun h => h.base.effects.any (fun oe =>
      match oe with
      | some e => e.auraType = kind
      | none => false))
    true .default onEvent

/-- Sweep adapter (Rust `update_auras` tails, aura.rs
:2815-2853 orphan pre-pass at Default, :2900-2905 expiry
sweep at Expire): remove the given pre-tick indices through
the funnel under `mode`. The countdown side — which indices
expired or orphaned, and the survivors' post-tick state —
is `Aura.updateUnitAuras` / `Aura.orphanSweep` (AU-4); this
adapter is the same list transform from the funnel side,
carrying the mode and the CD-9 conversions the timer model
does not track. Cross-unit visitation order is
`Aura.sweepOrder`. -/
def sweepRemove (holders : List Held) (indices : List Nat)
    (mode : RemoveMode) (onEvent : Nat → Bool) : Removal :=
  removeByIndices holders indices mode onEvent

/-- Effect-presence mask of a holder (Rust
`effect_index_mask`, aura.rs:183-195): bit `i` set exactly
when effect slot `i` carries state. -/
def effectMaskOf (h : Held) : Nat :=
  (Aura.enumerate h.base.effects).foldl (fun acc p =>
    match p.2 with
    | some _ => acc + 2 ^ p.1
    | none => acc) 0

/-- Single-target shape heuristic (Rust aura.rs:171-174):
some effect slot is nonempty with implicit target A equal
to UNIT_CASTER (1). EXC-AUR-25 (kept): this target-value
heuristic stands in for C++ single-target tracking
(Unit.cpp:3974-3988) — it is a save-side filter only, and
no apply-side displacement reads it (`StackGate.gateStep`).
Rust tracks single-target applies separately via the
Custom `0x100` flag and a per-caster map, also unmodeled
in the per-victim gate. -/
def singleTargetShape (spell : SpellInfo) : Bool :=
  spell.effects.any (fun eff =>
    eff.effect ≠ 0 && eff.implicitTargetA = targetUnitCaster)

/-- Sight/charm aura types that fail the save filter
(Rust aura.rs:183: 1 | 2 | 6 | 76 | 177), tested against
every spell effect slot's aura name, present on the holder
or not. -/
def saveSkipAuraTypes : List Nat := [1, 2, 6, 76, 177]

/-- One savable aura row, stacking-relevant fields of Rust
`SavableAura` (mangos-entities aura.rs:172-184). Per-effect
amounts and periods are the holder's AU-seam effect states
and stay there; charges and item guid are the constant 0
writes the Rust filter records (aura.rs:200-203). -/
structure SavableRow where
  /-- Holder caster guid. -/
  caster : Nat
  /-- Holder spell id. -/
  spell : Nat
  /-- Holder stack (1 outside `setStackAmount` and the
  dose arm; EXC-AUR-1 closed). -/
  stack : Nat
  /-- Effect-presence mask (`effectMaskOf`). -/
  effectMask : Nat
  /-- Remaining duration at save. -/
  durationMs : Int
  /-- Max duration at save. -/
  maxDurationMs : Int
deriving DecidableEq

/-- P-AUR-16: save-filter verdict for one holder (Rust
`savable_auras_from`, aura.rs:150-207; C++
Unit.cpp:3974-3988): the spell must be in the store, be
neither passive (PASSIVE bit only — unlike the gate's
held-passive test, DO_NOT_DISPLAY does not count here) nor
channeled, not be a single-target shape from another
caster, carry no sight/charm aura type on any effect slot,
and have at least one present effect. The Rust doc records
the unmodeled remainders at the same site: no
AuraInterruptFlags leave/enter-world gate (the store does
not parse it for this), charges and cast-item guid written
0 (EXC-AUR-19), and no area-aura test. -/
def savable (store : List SpellInfo) (owner : Nat)
    (h : Held) : Bool :=
  match lookupSpell store h.base.spellId with
  | none => false
  | some spell =>
    !hasBit spell.attributes attrPassive
      && !isChanneled spell
      && !(singleTargetShape spell && h.base.caster ≠ owner)
      && !spell.effects.any (fun eff =>
        saveSkipAuraTypes.contains eff.applyAuraName)
      && effectMaskOf h ≠ 0

/-- P-AUR-16: savable rows for one owner, in holder order
(Rust `savable_auras_from` row emission, aura.rs:196-207). -/
def savableRows (store : List SpellInfo) (owner : Nat)
    (holders : List Held) : List SavableRow :=
  holders.filterMap (fun h =>
    if savable store owner h then
      some
        { caster := h.base.caster
          spell := h.base.spellId
          stack := h.stack
          effectMask := effectMaskOf h
          durationMs := h.base.durationMs
          maxDurationMs := h.base.maxDurationMs }
    else none)

end AzerothSpec.RemovalFunnel
