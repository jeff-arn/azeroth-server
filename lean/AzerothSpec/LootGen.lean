/-
Loot generation — Lean 4 model (loot seam JEF-326, slice JEF-351).

Pure template/group/reference/money expansion over
`AzerothSpec.LootCore` shapes: pins P-LOT-5 (money) and
P-LOT-6 (template/group/ref) in `agent-docs/spec-mapping.md`.
Every random draw is explicit. `Draws` carries the two Rust
streams (`chance100` percents and `urand` result values) and
each definition consumes draws in exactly Rust's order,
including Rust's short-circuits: a chance at/over `100`
consumes no draw in `rollChance`/`itemRoll`, while the
explicit-group roll consumes its one draw up front. An
exhausted stream yields `0` and stops shrinking; the model
agrees with Rust wherever the stream is long enough and each
`urand` value lies in its Rust range (the DRT slice supplies
such streams). Template contents stay inputs; reference
cycles are cut by `fuel`, a totality device only (Rust
recurses without a bound and live tables are acyclic).

Rust sources: `vmangos-rs/crates/mangos-world-data/src/loot.rs`
(generation), `vmangos-rs/crates/mangos-map/src/loot.rs`
(pickpocket/insignia money at the fill sites).
C++ oracle: `Loot/LootMgr.cpp` (template/group/reference
processing :258-271, :1090-1127, :1240-1274; money :736-747).
-/

import AzerothSpec.LootCore

namespace AzerothSpec.LootGen

open AzerothSpec.LootCore

/-- In-range fallback row for indexed reads (never returned
on in-range draws; see `nextPick`). -/
def storeItemDefault : StoreItem :=
  { itemid := 0, chance := 0, mincountOrRef := 1, group := 0,
    needsQuest := false, maxcount := 1, conditionId := 0 }

/-- The two explicit draw streams (`LootRng`, world-data
loot.rs:299-304): `chance` values are `chance100` results in
`[0, 100)`; `pick` values are `urand` result values, each in
its call site's inclusive range. -/
structure Draws where
  chance : List Rat
  pick : List Nat
deriving DecidableEq

/-- Draw one `chance100` value. -/
def nextChance (d : Draws) : Rat × Draws :=
  match d.chance with
  | [] => (0, d)
  | c :: rest => (c, { d with chance := rest })

/-- Draw one `urand` result value. For index picks the
caller reduces modulo the list length, which is the
identity on in-range Rust results and keeps the model total
off-range. -/
def nextPick (d : Draws) : Nat × Draws :=
  match d.pick with
  | [] => (0, d)
  | n :: rest => (n, { d with pick := rest })

/-- Generation context (`LootRollCtx`, world-data
loot.rs:307-317, minus the RNG): prototype table, rates,
looting team, and the condition-team probe as an association
list (`condition_id -> team`; absence is Rust's `None`,
unknown condition). The map-side probe maps condition type
`6` rows to their team value and every other known row to
`0` (loot.rs:915-923), so `0` here means known/non-team. -/
structure GenCtx where
  protos : List Proto
  rates : Rates
  team : Nat
  condTeams : List (Nat × Nat)
deriving DecidableEq

/-- `roll_chance` (world-data loot.rs:320-322): chances at
or over `100` succeed without consuming a draw (Rust `||`
short-circuit); otherwise one draw strictly below the
chance succeeds. -/
def rollChance (chance : Rat) (d : Draws) : Bool × Draws :=
  if chance >= 100 then (true, d)
  else
    let (draw, d') := nextChance d
    (draw < chance, d')

/-- `AllowedForTeam` at generation time (world-data
loot.rs:324-335). EXC-LOT-12 (gen team gate narrowed):
generation applies only this team gate; full condition
bodies are evaluated later, per viewer, by
`LootRights.allowedForPlayer`. Unknown conditions fail,
known non-team conditions (`Some 0`) pass, and team `0`
(crossfaction) passes every known condition. Modeled
as-is. -/
def allowedForTeam (ctx : GenCtx) (item : StoreItem) : Bool :=
  if item.conditionId = 0 then true
  else match lookupNat ctx.condTeams item.conditionId with
    | none => false
    | some 0 => true
    | some t => ctx.team = 0 || ctx.team = t

/-- `Roll` for one template row (world-data loot.rs:337-357):
chance at/over `100` succeeds draw-free; reference rows use
the referenced rate, plain rows the prototype-quality rate
(missing prototype or `rate = false` stores use `1`). The
scaled chance still short-circuits inside `rollChance`
when the product reaches `100`. -/
def itemRoll (ctx : GenCtx) (item : StoreItem) (rate : Bool)
    (d : Draws) : Bool × Draws :=
  if item.chance >= 100 then (true, d)
  else if item.mincountOrRef < 0 then
    rollChance (item.chance * (if rate then ctx.rates.referenced else 1)) d
  else
    let mult :=
      if rate then
        (lookupProto ctx.protos item.itemid).elim 1
          (fun p => rateForQuality ctx.rates p.quality)
      else 1
    rollChance (item.chance * mult) d

/-- `Loot::AddItem` generation half (world-data
loot.rs:359-382): sets the FFA-quest flag and draws the
count BEFORE the capacity test, so a capped-out item still
sets the flag and still consumes its count draw. The count
is the `urand(mincount, max(maxcount,1))` result clamped
to `255`. Quest items cap at `32`, plain items at `16`. -/
def addItem (ctx : GenCtx) (item : StoreItem) (out : Generated)
    (d : Draws) : Generated × Draws :=
  let freeforall :=
    (lookupProto ctx.protos item.itemid).any
      (fun p => p.flags &&& itemFlagPartyLoot != 0)
  let out1 :=
    if item.needsQuest && freeforall then
      { out with hasFfaQuestItems := true }
    else out
  let (countDraw, d') := nextPick d
  let gen : GeneratedItem :=
    { itemid := item.itemid, count := min countDraw 255,
      conditionId := item.conditionId, needsQuest := item.needsQuest,
      freeforall := freeforall }
  if item.needsQuest then
    if out1.questItems.length < maxNrQuestItems then
      ({ out1 with questItems := out1.questItems ++ [gen] }, d')
    else (out1, d')
  else if out1.items.length < maxNrLootItems then
    ({ out1 with items := out1.items ++ [gen] }, d')
  else (out1, d')

/-- One loot group (`LootGroup`, world-data loot.rs:58-62):
explicitly-chanced rows, equal-chanced (chance `0`) rows,
and whether any equal row carries a condition. -/
structure LootGroup where
  explicitlyChanced : List StoreItem
  equalChanced : List StoreItem
  hasConditionalEqual : Bool
deriving DecidableEq

/-- The empty group (`LootGroup::default`). -/
def groupEmpty : LootGroup :=
  { explicitlyChanced := [], equalChanced := [],
    hasConditionalEqual := false }

/-- `LootGroup::AddEntry` (world-data loot.rs:65-74):
chance-`0` rows are equal-chanced (flagging conditional
equals), everything else explicitly chanced. Row order is
load order. -/
def groupAddEntry (g : LootGroup) (item : StoreItem) : LootGroup :=
  if item.chance = 0 then
    { g with
      equalChanced := g.equalChanced ++ [item],
      hasConditionalEqual :=
        g.hasConditionalEqual || item.conditionId != 0 }
  else { g with explicitlyChanced := g.explicitlyChanced ++ [item] }

/-- `LootGroup::HasQuestDrop` (world-data loot.rs:76-79). -/
def groupHasQuestDrop (g : LootGroup) : Bool :=
  g.explicitlyChanced.any (fun i => i.needsQuest)
    || g.equalChanced.any (fun i => i.needsQuest)

/-- One loot id's template (`LootTemplate`, world-data
loot.rs:84-87): ungrouped/reference rows plus groups stored
0-based (`groups[groupId - 1]`). -/
structure Template where
  entries : List StoreItem
  groups : List LootGroup
deriving DecidableEq

/-- The empty template (`LootTemplate::default`). -/
def templateEmpty : Template := { entries := [], groups := [] }

/-- Grow the group list with empty groups up to `n`
(Rust `resize_with`, world-data loot.rs:93-95). -/
def padGroups : List LootGroup → Nat → List LootGroup
  | groups, n =>
      if groups.length >= n then groups
      else padGroups (groups ++ [groupEmpty]) n
termination_by groups n => n - groups.length

/-- `LootTemplate::AddEntry` (world-data loot.rs:90-100):
grouped plain rows (`group > 0` and `mincountOrRef > 0`)
join their group; reference rows and ungrouped rows stay
in `entries` even when they name a group (that group id is
the referenced template's group to roll, see
`processTemplate`). -/
def templateAddEntry (t : Template) (item : StoreItem) : Template :=
  if item.group > 0 && item.mincountOrRef > 0 then
    let idx := item.group - 1
    let groups := padGroups t.groups (idx + 1)
    { t with groups := modifyAt (fun g => groupAddEntry g item) groups idx }
  else { t with entries := t.entries ++ [item] }

/-- Build a template from load-order rows
(`load_loot_table` + `AddEntry`, world-data loot.rs:248).
Row rejection at load (`mincountOrRef = 0`, oversized
`maxcount`) stays at the load layer, outside generation. -/
def buildTemplate (rows : List StoreItem) : Template :=
  rows.foldl templateAddEntry templateEmpty

/-- Group read by 1-based group id (Rust
`groups.get((group_id - 1) as usize)`). -/
def groupAt (t : Template) (groupId : Nat) : Option LootGroup :=
  if groupId = 0 then none
  else
    let idx := groupId - 1
    if idx < t.groups.length then some (nthD t.groups idx groupEmpty)
    else none

/-- `LootTemplate::HasQuestDrop` group arm + whole-template
scan (world-data loot.rs:105-124), with `fuel` bounding
reference hops. A reference row contributes its referenced
template's quest drop for the row's own group id; missing
references contribute nothing. -/
def hasQuestDrop (refs : List (Nat × Template)) (fuel : Nat)
    (t : Template) (groupId : Nat) : Bool :=
  match fuel with
  | 0 => false
  | f + 1 =>
      if groupId > 0 then (groupAt t groupId).any groupHasQuestDrop
      else
        t.entries.any (fun e =>
          if e.mincountOrRef < 0 then
            (lookupNat refs e.mincountOrRef.natAbs).any
              (fun r => hasQuestDrop refs f r e.group)
          else e.needsQuest)
        || t.groups.any groupHasQuestDrop
termination_by fuel

/-- Explicit-chance group walk (`LootGroup::Roll` first
half, world-data loot.rs:385-398): subtract each
team-allowed row's chance in order; a row at/over `100`
wins at once (after the up-front draw); the first row to
drive the roll negative wins. Team-blocked rows are
skipped without subtracting. -/
def explicitWalk (ctx : GenCtx) (roll : Rat) :
    List StoreItem → Option StoreItem
  | [] => none
  | i :: rest =>
      if !allowedForTeam ctx i then explicitWalk ctx roll rest
      else if i.chance >= 100 then some i
      else if roll - i.chance < 0 then some i
      else explicitWalk ctx (roll - i.chance) rest

/-- `LootGroup::Roll` (world-data loot.rs:384-418): with
explicit rows present, exactly one `chance100` draw feeds
`explicitWalk`; falling through (or no explicit rows) tries
the equal rows. The equal pick indexes ALL equal rows when
none is conditional or the team is crossfaction; otherwise
it indexes the team-allowed subset (empty subset: no item
and no draw). -/
def groupRoll (ctx : GenCtx) (g : LootGroup)
    (d : Draws) : Option StoreItem × Draws :=
  let (explicitHit, d1) :=
    if g.explicitlyChanced.isEmpty then (none, d)
    else
      let (draw, d') := nextChance d
      (explicitWalk ctx draw g.explicitlyChanced, d')
  match explicitHit with
  | some item => (some item, d1)
  | none =>
      if g.equalChanced.isEmpty then (none, d1)
      else if !g.hasConditionalEqual || ctx.team = 0 then
        let (pick, d2) := nextPick d1
        let idx := pick % g.equalChanced.length
        (some (nthD g.equalChanced idx storeItemDefault), d2)
      else
        let okIdx :=
          (List.range g.equalChanced.length).filter (fun i =>
            allowedForTeam ctx
              (nthD g.equalChanced i storeItemDefault))
        if okIdx.isEmpty then (none, d1)
        else
          let (pick, d2) := nextPick d1
          let chosen := nthD okIdx (pick % okIdx.length) 0
          (some (nthD g.equalChanced chosen storeItemDefault), d2)

/-- `LootTemplate::Process` / `process_template`
(world-data loot.rs:420-456): a positive `groupId` rolls
only that group and returns; otherwise each entry rolls in
order (reference rows expand the referenced template
`maxcount` times at the row's group, missing references
skip silently; plain rows `addItem`), then every group
rolls in order. `fuel` bounds reference depth (see file
header). -/
def processTemplate (ctx : GenCtx) (refs : List (Nat × Template))
    (rate : Bool) (groupId : Nat) (t : Template) (fuel : Nat)
    (d : Draws) (out : Generated) : Generated × Draws :=
  match fuel with
  | 0 => (out, d)
  | f + 1 =>
      if groupId > 0 then
        match groupAt t groupId with
        | none => (out, d)
        | some g =>
            match groupRoll ctx g d with
            | (none, d1) => (out, d1)
            | (some item, d1) => addItem ctx item out d1
      else
        let entryStep := fun (acc : Generated × Draws) (e : StoreItem) =>
          let (o, dd) := acc
          let (hit, dd1) := itemRoll ctx e rate dd
          if !hit then (o, dd1)
          else if e.mincountOrRef < 0 then
            match lookupNat refs e.mincountOrRef.natAbs with
            | none => (o, dd1)
            | some referenced =>
                (List.range e.maxcount).foldl
                  (fun a _ =>
                    processTemplate ctx refs rate e.group referenced f
                      a.2 a.1)
                  (o, dd1)
          else addItem ctx e o dd1
        let groupStep := fun (acc : Generated × Draws) (g : LootGroup) =>
          match groupRoll ctx g acc.2 with
          | (none, d1) => (acc.1, d1)
          | (some item, d1) => addItem ctx item acc.1 d1
        t.groups.foldl groupStep (t.entries.foldl entryStep (out, d))
termination_by fuel

/-- Loot generation entry (`generate_loot`, world-data
loot.rs:461-477): `none` (and no draws consumed) when the
store holds no template for `lootId`; otherwise process at
group `0` with the store's own `ratesAllowed` flag. -/
def generateLoot (ctx : GenCtx) (store refs : List (Nat × Template))
    (ratesAllowed : Bool) (lootId fuel : Nat)
    (d : Draws) : Option Generated × Draws :=
  match lookupNat store lootId with
  | none => (none, d)
  | some t =>
      let (out, d1) :=
        processTemplate ctx refs ratesAllowed 0 t fuel d generatedEmpty
      (some out, d1)

/-- P-LOT-5 money generation (`generate_money_loot`,
world-data loot.rs:481-493; C++ `LootMgr.cpp:736-747`):
`max = 0` pays nothing draw-free; `max <= min` pays the
truncated scaled max draw-free; spans under `32700` draw
`urand(min, max)` then scale/truncate; wider spans draw in
the `>> 8` band, scale/truncate, then shift back (`* 256`),
so low bits are always zero on that arm. The `pick` draw
is the `urand` result value itself. -/
def generateMoney (moneyRate : Rat) (minAmount maxAmount : Nat)
    (d : Draws) : Nat × Draws :=
  if maxAmount = 0 then (0, d)
  else if maxAmount <= minAmount then
    (truncRatToNat ((maxAmount : Rat) * moneyRate), d)
  else if maxAmount - minAmount < 32700 then
    let (pick, d1) := nextPick d
    (truncRatToNat ((pick : Rat) * moneyRate), d1)
  else
    let (pick, d1) := nextPick d
    (truncRatToNat ((pick : Rat) * moneyRate) * 256, d1)

/-- Pickpocket extra money (loot.rs:1010-1019):
`10 * (urand(0, victimLvl/2) + urand(0, casterLvl/2))`
scaled by the money rate and truncated. The two `pick`
draws are the `urand` results, drawn victim-first. Levels
enter only through the Rust draw ranges, so they are not
arguments here. -/
def pickpocketExtraMoney (moneyRate : Rat)
    (d : Draws) : Nat × Draws :=
  let (first, d1) := nextPick d
  let (second, d2) := nextPick d1
  (truncRatToNat ((10 * (first + second) : Nat) * moneyRate), d2)

/-- Insignia (bones) gold (loot.rs:1405-1415):
`urand(50, 150) * levelFactor * moneyRate`, truncated,
where `levelFactor = 0.016 * (victimLevel / 5.76) ^ 2.5`
has no exact `Rat` form (the `2.5` power is irrational), so
it enters precomputed, as the combat seam takes `atan2`
results as inputs. Level `0` victims pay nothing and draw
nothing in Rust (`victimLevel > 0` guard), mirrored by the
`hasVictim` flag. -/
def insigniaGold (moneyRate levelFactor : Rat) (hasVictim : Bool)
    (d : Draws) : Nat × Draws :=
  if !hasVictim then (0, d)
  else
    let (pick, d1) := nextPick d
    (truncRatToNat ((pick : Rat) * levelFactor * moneyRate), d1)

end AzerothSpec.LootGen
