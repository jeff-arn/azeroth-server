/-
Loot window machine — Lean 4 model (loot seam JEF-326,
slice JEF-351).

The state machine around an open loot window: view plans
(P-LOT-10), window opens for creatures (P-LOT-9), chests
(P-LOT-25), bones (P-LOT-28), and fishing (P-LOT-27); body
and dependent fills (P-LOT-3, P-LOT-7, P-LOT-23, P-LOT-24);
slot resolution and takes (P-LOT-11, P-LOT-12, P-LOT-13);
releases (P-LOT-14, P-LOT-26, P-LOT-31); money (P-LOT-15);
and master give (P-LOT-22), in `agent-docs/spec-mapping.md`.

Conventions follow the seam: permissions come from
`LootRights`, generation from `LootGen`, rolls from
`LootRolls`; this file composes their results at the exact
points Rust does (composition order is documented per
definition). Grants, condition evaluations, distances, and
template presence enter as inputs; packets leave as outcome
data. Area-loot merges (custom WNL) and item-container deep
arms stay out (U1); the pure item slot helpers are modeled.

Rust sources: `vmangos-rs/crates/mangos-map/src/loot.rs`.
C++ oracle: `Objects/Player.cpp` (SendLoot), `Loot/LootMgr.cpp`
(views/fills), `Handlers/LootHandler.cpp` (handlers),
`Objects/GameObject.cpp` (fishing).
-/

import AzerothSpec.LootCore

namespace AzerothSpec.LootWindow

open AzerothSpec.LootCore

/-- Loot error byte `DIDNT_KILL` (loot.rs:141). Outcomes
below stay symbolic; the bytes pin the mapping for the
trace slice. -/
def errDidntKill : Nat := 0

/-- Loot error byte `TOO_FAR` (loot.rs:142). -/
def errTooFar : Nat := 4

/-- Loot error byte `NOTSTANDING` (loot.rs:143). -/
def errNotStanding : Nat := 8

/-- Loot error byte `STUNNED` (loot.rs:144). -/
def errStunned : Nat := 9

/-- Loot error byte `PLAYER_NOT_FOUND` (loot.rs:145). -/
def errPlayerNotFound : Nat := 10

/-- Loot error byte `MASTER_INV_FULL` (loot.rs:146). -/
def errMasterInvFull : Nat := 12

/-- Loot error byte `MASTER_UNIQUE_ITEM` (loot.rs:147). -/
def errMasterUniqueItem : Nat := 13

/-- Loot error byte `MASTER_OTHER` (loot.rs:148). -/
def errMasterOther : Nat := 14

/-- GO chest loot-state word `GO_NOT_READY`
(gameobjects.rs:57). -/
def goNotReady : Nat := 0

/-- GO loot-state word `GO_READY` (gameobjects.rs:58). -/
def goReady : Nat := 1

/-- GO loot-state word `GO_ACTIVATED` (gameobjects.rs:59). -/
def goActivated : Nat := 2

/-- GO loot-state word `GO_JUST_DEACTIVATED`
(gameobjects.rs:60). -/
def goJustDeactivated : Nat := 3

/-- Fallback vein `ReqValue` when the chest lock row is
missing (loot.rs:77); only the release roll band reads it
(through the precomputed vein chance input). -/
def veinReqFallback : Nat := 175

/-- One shown view slot: wire slot byte, source index
(into `items`, or into `questItems` when `isQuest`), and
wire slot type. -/
structure ShownSlot where
  wireSlot : Nat
  index : Nat
  isQuest : Bool
  slotType : Nat
deriving DecidableEq

/-- `GetSlotTypeForSharedLoot` (loot.rs:1807-1838):
looted, free-for-all, condition-failed, and disallowed
slots hide; GROUP shows blocked-or-under slots as takeable
and the rest as roll-ongoing (note this differs from the
inline GROUP arm inside `viewPlan` — Rust has both and
they are not unified here); ALL/OWNER takeable; MASTER
takeable under threshold else master-held; ROUND_ROBIN
and NONE hide. Only the conditional personal section
consults this in Rust. -/
def sharedSlotType (item : SlotItem) (permission : Permission)
    (allowed conditionOk : Bool) : Nat :=
  if item.isLooted || item.freeforall
      || (item.conditionId != 0 && !conditionOk) || !allowed then
    slotHidden
  else
    match permission with
    | Permission.groupPerm =>
        if item.isBlocked || item.isUnderthreshold then slotAllowLoot
        else slotRollOngoing
    | Permission.allPerm => slotAllowLoot
    | Permission.ownerPerm => slotAllowLoot
    | Permission.masterPerm =>
        if item.isUnderthreshold then slotAllowLoot else slotMaster
    | Permission.roundRobinPerm => slotHidden
    | Permission.nonePerm => slotHidden

/-- Mark lookup by stored index. -/
def findMark (marks : List QuestMark) (index : Nat) : Option QuestMark :=
  marks.find? (fun m => m.index = index)

/-- Shared-section plan for one permission, over
(index, item, allowed) triples (loot.rs:1939-1989 minus
bytes). GROUP: blocked slots show roll-ongoing; unblocked
show takeable when there is no round-robin player, the
item is over threshold, or the viewer is the round-robin
player; otherwise the slot is skipped entirely.
ROUND_ROBIN: only the round-robin player (or nobody named)
sees takeable slots. ALL/OWNER takeable; MASTER shows the
master slot type for every shown slot here (the
under-threshold split lives in `sharedSlotType` only). -/
def sharedPlan (permission : Permission) (rr viewer : Nat)
    (rows : List (Nat × SlotItem × Bool)) : List ShownSlot :=
  let viewerIsRr := rr != 0 && rr = viewer
  rows.foldl (fun acc row =>
    let (i, item, allowed) := row
    if item.isLooted || item.freeforall || !allowed then acc
    else
      match permission with
      | Permission.groupPerm =>
          if item.isBlocked then
            acc ++ [{ wireSlot := i, index := i, isQuest := false,
                      slotType := slotRollOngoing }]
          else if rr = 0 || !item.isUnderthreshold || viewerIsRr then
            acc ++ [{ wireSlot := i, index := i, isQuest := false,
                      slotType := slotAllowLoot }]
          else acc
      | Permission.roundRobinPerm =>
          if rr != 0 && !viewerIsRr then acc
          else
            acc ++ [{ wireSlot := i, index := i, isQuest := false,
                      slotType := slotAllowLoot }]
      | Permission.allPerm =>
          acc ++ [{ wireSlot := i, index := i, isQuest := false,
                    slotType := slotAllowLoot }]
      | Permission.ownerPerm =>
          acc ++ [{ wireSlot := i, index := i, isQuest := false,
                    slotType := slotAllowLoot }]
      | Permission.masterPerm =>
          acc ++ [{ wireSlot := i, index := i, isQuest := false,
                    slotType := slotMaster }]
      | Permission.nonePerm => acc) []

/-- Personal (quest/FFA/conditional) view sections
(loot.rs:1844-1911): quest slots ride at wire slot
`items.length + mark position` and hide for non-round-robin
viewers while the round-robin player has a quest list
(FFA quest items exempt); FFA slots show at their own
index with no round-robin hiding; conditional slots go
through `sharedSlotType` with the mark's own unlooted flag
passed as the condition argument (loot.rs:1896 — the real
condition was already applied when the mark was filled)
and the same round-robin hiding against the conditional
lists. Looted marks and looted items skip everywhere. -/
def personalPlan (s : LootState) (viewer : Nat)
    (permission : Permission) (allowed : List Bool) : List ShownSlot :=
  let rr := s.roundRobinPlayer
  let viewerIsRr := rr != 0 && rr = viewer
  let itemD := slotOfGenerated
    { itemid := 0, count := 0, conditionId := 0, needsQuest := false,
      freeforall := false }
  let questRows :=
    match lookupNat s.playerQuestItems viewer with
    | none => []
    | some marks =>
        let rrHas := (lookupNat s.playerQuestItems rr).isSome
        (List.range marks.length).foldl (fun acc pos =>
          let mark := nthD marks pos { index := 0, isLooted := true }
          let item := nthD s.questItems mark.index itemD
          if mark.isLooted || item.isLooted then acc
          else if !item.freeforall && rr != 0 && !viewerIsRr && rrHas then acc
          else
            acc ++ [{ wireSlot := s.items.length + pos, index := mark.index,
                      isQuest := true, slotType := slotAllowLoot }]) []
  let ffaRows :=
    match lookupNat s.playerFfaItems viewer with
    | none => []
    | some marks =>
        marks.foldl (fun acc mark =>
          let item := nthD s.items mark.index itemD
          if mark.isLooted || item.isLooted then acc
          else
            acc ++ [{ wireSlot := mark.index, index := mark.index,
                      isQuest := false, slotType := slotAllowLoot }]) []
  let condRows :=
    match lookupNat s.playerCondItems viewer with
    | none => []
    | some marks =>
        let rrHas := (lookupNat s.playerCondItems rr).isSome
        marks.foldl (fun acc mark =>
          let item := nthD s.items mark.index itemD
          let slot := sharedSlotType item permission
            (nthD allowed mark.index false) (!mark.isLooted)
          if slot >= slotHidden then acc
          else if !item.freeforall && rr != 0 && !viewerIsRr && rrHas then acc
          else
            acc ++ [{ wireSlot := mark.index, index := mark.index,
                      isQuest := false, slotType := slot }]) []
  questRows ++ ffaRows ++ condRows

/-- P-LOT-10 creature view plan (`loot_view_bytes` minus
bytes, loot.rs:1914-2002; C++ `LootMgr.cpp:841-1013` +
:435-452): NONE permission serves gold `0` and no slots;
otherwise the state's gold plus the shared section for the
permission followed by the viewer's personal sections.
`allowed` is the per-item `AllowedForPlayer` vector Rust
precomputes (loot.rs:1928-1932). The wire item count is
the plan length. -/
def viewPlan (s : LootState) (viewer : Nat) (permission : Permission)
    (allowed : List Bool) : Nat × List ShownSlot :=
  match permission with
  | Permission.nonePerm => (0, [])
  | _ =>
      let rows := (List.range s.items.length).map (fun i =>
        (i, nthD s.items i (slotOfGenerated
          { itemid := 0, count := 0, conditionId := 0,
            needsQuest := false, freeforall := false }),
          nthD allowed i false))
      (s.gold,
        sharedPlan permission s.roundRobinPlayer viewer rows
          ++ personalPlan s viewer permission allowed)

/-- Item-container view plan (`item_loot_view_bytes`,
loot.rs:3507-3538): gold plus every unlooted slot as
takeable, quest tail at `items.length + qi`. A missing
entry serves the empty view; callers pass
`lootStateDefault` gold `0` equivalently. -/
def itemViewPlan (s : LootState) : Nat × List ShownSlot :=
  let plain := (List.range s.items.length).foldl (fun acc i =>
    let item := nthD s.items i (slotOfGenerated
      { itemid := 0, count := 0, conditionId := 0, needsQuest := false,
        freeforall := false })
    if item.isLooted then acc
    else
      acc ++ [{ wireSlot := i, index := i, isQuest := false,
                slotType := slotAllowLoot }]) []
  let quest := (List.range s.questItems.length).foldl (fun acc qi =>
    let item := nthD s.questItems qi (slotOfGenerated
      { itemid := 0, count := 0, conditionId := 0, needsQuest := false,
        freeforall := false })
    if item.isLooted then acc
    else
      acc ++ [{ wireSlot := s.items.length + qi, index := qi,
                isQuest := true, slotType := slotAllowLoot }]) []
  (s.gold, plain ++ quest)

/-- `AddItem` slotting (`loot_add_item`, loot.rs:1595-1619):
non-personal fills mark under-threshold by the looter's
group threshold against prototype quality (missing
prototype reads quality `0`); the unlooted counter rises
only for plain counted items (no condition, not
free-for-all) — FFA and conditional items count per player
in `fillDependent` instead. -/
def lootAddItem (s : LootState) (g : GeneratedItem)
    (threshold quality : Nat) : LootState :=
  let slot := slotOfGenerated g
  let slot1 :=
    if !s.personal && quality < threshold then
      { slot with isUnderthreshold := true }
    else slot
  let counted := g.conditionId = 0 && !g.freeforall
  { s with
    items := s.items ++ [slot1],
    unlootedCount := if counted then s.unlootedCount + 1
                     else s.unlootedCount }

/-- Fill a fresh state from generation output the way the
creature/GO/fishing/insignia fills do (loot.rs:935-943 and
siblings): plain items through `lootAddItem` (qualities
aligned by position, missing reads `0`), quest items
pushed bare with no counter change; gold and the
FFA-quest flag set by the caller-side fields here. A
missing template (`generated = none`) leaves an itemless
state that still carries its gold. -/
def fillFromGenerated (s : LootState) (generated : Option Generated)
    (gold threshold : Nat) (qualities : List Nat) : LootState :=
  let s0 := { s with gold := gold }
  match generated with
  | none => s0
  | some gen =>
      let s1 := { s0 with hasFfaQuestItems := gen.hasFfaQuestItems }
      let s2 := (List.range gen.items.length).foldl (fun acc i =>
        lootAddItem acc
          (nthD gen.items i
            { itemid := 0, count := 0, conditionId := 0,
              needsQuest := false, freeforall := false })
          threshold (nthD qualities i 0)) s1
      { s2 with
        questItems := s2.questItems ++ gen.questItems.map slotOfGenerated }

/-- Item-container generation slotting (`deal_item_loot`,
loot.rs:3713-3723): both lists push bare and BOTH count,
unlike `fillFromGenerated`. -/
def fillItemContainer (s : LootState) (generated : Option Generated)
    (gold : Nat) : LootState :=
  let s0 := { s with gold := gold }
  match generated with
  | none => s0
  | some gen =>
      { s0 with
        hasFfaQuestItems := gen.hasFfaQuestItems,
        items := s0.items ++ gen.items.map slotOfGenerated,
        questItems := s0.questItems ++ gen.questItems.map slotOfGenerated,
        unlootedCount := s0.unlootedCount + gen.items.length
          + gen.questItems.length }

/-- Replace a mark list entry (Rust `HashMap::insert` on
the per-player maps). -/
def setMarks (player : Nat) (marks : List QuestMark) :
    List (Nat × List QuestMark) → List (Nat × List QuestMark)
  | [] => [(player, marks)]
  | (k, v) :: rest =>
      if k = player then (k, marks) :: rest
      else (k, v) :: setMarks player marks rest

/-- P-LOT-7 dependent fill, quest half (`FillQuestLoot`
inside `loot_fill_dependent`, loot.rs:1647-1670; C++
`LootMgr.cpp:550-663`): only while plain items leave wire
room (`itemsLen < 16`); each allowed quest item counts
unless already blocked for a previous player and not
free-for-all, then blocks; marks stop once
`itemsLen + marks = 16`. Returns the state (counter and
blocked flags updated) and this player's quest marks. -/
def fillQuestPart (s : LootState) (questAllowed : List Bool) :
    LootState × List QuestMark :=
  let itemsLen := s.items.length
  if itemsLen >= maxNrLootItems then (s, [])
  else
    let step := fun (acc : LootState × List QuestMark) (i : Nat) =>
      let (st, marks) := acc
      if itemsLen + marks.length >= maxNrLootItems then acc
      else if !(nthD questAllowed i false) then acc
      else
        let item := nthD st.questItems i (slotOfGenerated
          { itemid := 0, count := 0, conditionId := 0,
            needsQuest := false, freeforall := false })
        let st1 :=
          if item.freeforall || !item.isBlocked then
            { st with unlootedCount := st.unlootedCount + 1 }
          else st
        let blockedItems := modifyAt
          (fun q => { q with isBlocked := true }) st1.questItems i
        let st2 := { st1 with questItems := blockedItems }
        (st2, marks ++ [{ index := i, isLooted := false }])
    (List.range s.questItems.length).foldl step (s, [])

/-- P-LOT-7 dependent fill (`FillNotNormalLootFor`,
loot.rs:1623-1700): runs at most once per player (quest-map
key presence is the guard, and all three mark lists are
inserted even when empty). FFA marks always count;
conditional marks count once per item across players
(the `isCounted` latch). The `questAllowed`/`itemAllowed`
vectors are Rust's precomputed `AllowedForPlayer`-and-
unlooted results (loot.rs:1634-1643), aligned by index. -/
def fillDependent (s : LootState) (player : Nat)
    (questAllowed itemAllowed : List Bool) : LootState :=
  if (lookupNat s.playerQuestItems player).isSome then s
  else
    let (s1, qmarks) := fillQuestPart s questAllowed
    let itemD := slotOfGenerated
      { itemid := 0, count := 0, conditionId := 0, needsQuest := false,
        freeforall := false }
    let (s2, fmarks) :=
      (List.range s1.items.length).foldl (fun acc i =>
        let (st, marks) := acc
        let item := nthD st.items i itemD
        if nthD itemAllowed i false && item.freeforall then
          ({ st with unlootedCount := st.unlootedCount + 1 },
            marks ++ [{ index := i, isLooted := false }])
        else acc) (s1, [])
    let (s3, cmarks) :=
      (List.range s2.items.length).foldl (fun acc i =>
        let (st, marks) := acc
        let item := nthD st.items i itemD
        if nthD itemAllowed i false && !item.freeforall
            && item.conditionId != 0 then
          let st1 :=
            if !item.isCounted then
              let counted := modifyAt (fun q => { q with isCounted := true })
                st.items i
              { st with
                items := counted,
                unlootedCount := st.unlootedCount + 1 }
            else st
          (st1, marks ++ [{ index := i, isLooted := false }])
        else acc) (s2, [])
    { s3 with
      playerQuestItems := setMarks player qmarks s3.playerQuestItems,
      playerFfaItems := setMarks player fmarks s3.playerFfaItems,
      playerCondItems := setMarks player cmarks s3.playerCondItems }

/-- Fresh window state fields shared by the creature fills
(`generate_window_state`, loot.rs:894-901): the
round-robin player is the looter on group fills and `0`
on personal fills; allowed set and team arrive computed
(reward-distance group scan in `LootRights` terms). -/
def freshWindowState (personal : Bool) (team lootId looter : Nat)
    (allowed : List Nat) : LootState :=
  { lootStateDefault with
    personal := personal, team := team, lootId := lootId,
    roundRobinPlayer := if personal then 0 else looter,
    allowedLooters := allowed }

/-- Skinning/pickpocket fill tail (loot.rs:961-972,
:998-1031): the fresh state replaces the old over the
shared slot, `bodyProcessed` is forced, skin fills set
`lootForSkin`, and in-flight rolls survive from the old
state (Rust `clear` never owned them). Dependent fills
for the allowed members compose after this step in the
first-fill arms only. -/
def replaceWithFill (old : Option LootState) (fresh : LootState)
    (forSkin : Bool) : LootState :=
  let oldRolls := (old.map (fun o => o.rolls)).getD []
  { fresh with
    bodyProcessed := true, lootForSkin := forSkin, rolls := oldRolls }

/-- P-LOT-23 stale-viewer refills: first open fills fresh;
a marked victim whose window is empty (or missing — a full
take removed the entry while the pickpocket mark survived)
or does not list the viewer refills quest-only; otherwise
nothing refills (loot.rs:2274-2286). -/
inductive PickpocketAction where
  | firstFill
  | questRefill
  | serveExisting
deriving DecidableEq

/-- Pickpocket fill decision. The quest-only refill runs
no dependent-fill loop in Rust (loot.rs:1041-1064), so its
fresh marks stay empty until some other path fills them;
modeled by composing `replaceWithFill` +
`leaveOnlyQuestItems` without `fillDependent`. -/
def pickpocketAction (alreadyPickpocketed : Bool)
    (state : Option LootState) (viewer : Nat) : PickpocketAction :=
  if !alreadyPickpocketed then PickpocketAction.firstFill
  else
    match state with
    | none => PickpocketAction.questRefill
    | some s =>
        if isEmptyLoot s || !isAllowedLooter s viewer then
          PickpocketAction.questRefill
        else PickpocketAction.serveExisting

/-- P-LOT-24 skinning fill condition (loot.rs:2293-2301):
fill once (until `lootForSkin`); non-empty skin loot
relights the stored LOOTABLE dynflag, returned as the
second component by the caller-side check
`skinningRelights`. -/
def skinningFillNeeded (state : Option LootState) : Bool :=
  !(state.any (fun s => s.lootForSkin))

/-- Skinning dynflag relight test: filled skin state is
not fully looted. -/
def skinningRelights (s : LootState) : Bool :=
  !isLooted s

/-- GO group-rule allowed set (loot.rs:2544-2553):
group-rule chests allow the opener's whole on-map group;
solo windows allow the opener alone.
EXC-LOT-5b (GO allowed set unfiltered, JEF-357): C++
filters this set by reward distance
(`LootHandler.cpp:520-528`); Rust takes every on-map
member. Modeled as-is.
EXC-LOT-17 (GO RR rotation skipped): the round-robin
pointer parks on the opener (`freshWindowState` via
`personal = false`) and no `UpdateLooterGuid` rotation
ever advances it (loot.rs:2325-2328). Modeled as-is. -/
def goAllowed (groupRules : Bool) (opener : Nat)
    (onMapGroupMembers : List Nat) : List Nat :=
  if groupRules then onMapGroupMembers else [opener]

/-- Fishing template choice (`getFishLoot`,
loot.rs:2877-2948; C++ `GameObject.cpp:848-863`): the
hidden wetlands lake yields no state at all; else the
subzone template, falling back to the zone template only
when the subzone has none and differs from the zone.
Presence here is template existence (`generate_loot`
`Some`), not non-empty rolls. Junk-fail windows always use
entry `0` (loot.rs:2952-2999) and need no choice. -/
inductive FishChoice where
  | noState
  | subzone
  | zone
  | emptyState
deriving DecidableEq

/-- Fish choice decision. `emptyState` is a served empty
window (templates absent outside the hidden lake). -/
def fishChoice (inHiddenLake subzoneHas zoneHas sameZone : Bool) :
    FishChoice :=
  if inHiddenLake then FishChoice.noState
  else if subzoneHas then FishChoice.subzone
  else if !sameZone && zoneHas then FishChoice.zone
  else FishChoice.emptyState

/-- `CMSG_LOOT` target kinds (guid high kinds as
extraction facts). -/
inductive LootTarget where
  | gameObject
  | creature
  | playerGuid
  | corpseBones
  | other
deriving DecidableEq

/-- `handle_loot` routing outcomes (loot.rs:2061-2098). -/
inductive RouteOutcome where
  | goWindow
  | creatureWindow
  | bonesWindow
  | errDidntKill
  | errPlayerNotFound
  | errNotStanding
  | errStunned
deriving DecidableEq

/-- P-LOT-9 routing (`CMSG_LOOT` head): gameobjects go to
the chest window; non-unit non-corpse guids refuse
DIDNT_KILL; then alive/standing/stun gates in order (an
in-flight cast is cancelled between the stun gate and the
window — cast state is outside loot state); bones open
the corpse window; creature and player guids open the
creature window (player guids then refuse inside it).
EXC-LOT-15 (CMSG_LOOT on GO accepted): C++ rejects
non-unit guids on this opcode (chests open via the
open-lock spell only); Rust routes GO guids to the chest
window so both opcode paths share one window
(loot.rs:2054-2060). Modeled as-is. -/
def handleLootRoute (target : LootTarget)
    (playerAlive standing stunned : Bool) : RouteOutcome :=
  match target with
  | LootTarget.gameObject => RouteOutcome.goWindow
  | LootTarget.other => RouteOutcome.errDidntKill
  | _ =>
      if !playerAlive then RouteOutcome.errPlayerNotFound
      else if !standing then RouteOutcome.errNotStanding
      else if stunned then RouteOutcome.errStunned
      else
        match target with
        | LootTarget.corpseBones => RouteOutcome.bonesWindow
        | _ => RouteOutcome.creatureWindow

/-- Creature-open gate outcomes (`open_creature_loot_window`
prelude + gates, loot.rs:2124-2179). `proceed` continues to
the body block and kind fill; `setsLootingFlag` records
the `UNIT_FLAG_LOOTING` consequence (corpse wire byte
only, loot.rs:2239-2246). -/
inductive OpenGateOutcome where
  | releaseOnly
  | errDidntKill
  | errTooFar
  | proceed
deriving DecidableEq

/-- P-LOT-9 creature gate chain, in Rust order:
disabled-map release; non-creature guids (release for
corpse opens, DIDNT_KILL for spell windows); the
alive-XOR gate (alive exactly for pickpocket); the range
gate (skinning exempt — its spell range was checked at
cast); friendly pickpocket release; recipient presence
for non-pickpocket (absent recipient releases). Prior
window release and looting-cancel aura strips happen on
every path before these gates and live outside loot
state; the caller composes them. `recipient` is
`LootRights.lootRecipientPlayer`'s result. -/
def openCreatureGate (mapDisabled guidIsCreature creatureExists
    creatureAlive inRange hostilePair : Bool)
    (recipient : Option Nat) (kind : CreatureKind) : OpenGateOutcome :=
  if mapDisabled then OpenGateOutcome.releaseOnly
  else if !guidIsCreature then
    match kind with
    | CreatureKind.corpse => OpenGateOutcome.releaseOnly
    | _ => OpenGateOutcome.errDidntKill
  else if !creatureExists
      || creatureAlive != (kind = CreatureKind.pickpocket) then
    OpenGateOutcome.errDidntKill
  else if kind != CreatureKind.skinning && !inRange then
    OpenGateOutcome.errTooFar
  else if kind = CreatureKind.pickpocket && !hostilePair then
    OpenGateOutcome.releaseOnly
  else if kind != CreatureKind.pickpocket && recipient.isNone then
    OpenGateOutcome.releaseOnly
  else OpenGateOutcome.proceed

/-- Wire consequences: only the CORPSE wire byte sets
`UNIT_FLAG_LOOTING`; pickpocket and (remapped) skinning
windows do not (loot.rs:2222-2246). -/
def creatureOpenSetsLootingFlag (kind : CreatureKind) : Bool :=
  kind = CreatureKind.corpse

/-- Skinning body-state materialization (loot.rs:2188-2196):
a fully-looted body left no entry, so the skinning path
inserts a personal empty state for the body flag. -/
def skinningBodyState (state : Option LootState) : LootState :=
  state.getD { lootStateDefault with personal := true }

/-- Body block (`lootForBody`, loot.rs:2197-2212): the
first corpse/skinning open marks `bodyProcessed` and,
for tap-grouped corpses under GROUP/NEED methods (exactly
`3`/`4`, read off the recipient, defaulting `3`), starts
rolls (`LootRolls` composes next). Returns the state,
whether rolls start, and the need-before-greed flag.
Pickpocket has no body block. -/
def bodyBlock (s : LootState) (tapGrouped : Bool) (method : Nat) :
    LootState × Bool × Bool :=
  if s.bodyProcessed then (s, false, false)
  else
    ({ s with bodyProcessed := true },
      tapGrouped && (method = methodGroupLoot
        || method = methodNeedBeforeGreed),
      method = methodNeedBeforeGreed)

/-- Join a served window (loot.rs:2232-2236 and siblings):
the viewer is recorded as looting exactly when their
permission is not NONE (GO/bones/fishing opens record
unconditionally, which is permission ALL here). -/
def joinWindow (s : LootState) (viewer : Nat)
    (permission : Permission) : LootState :=
  if permission = Permission.nonePerm then s
  else { s with playersLooting := insertNat viewer s.playersLooting }

/-- GO/fishing open gate outcomes. -/
inductive GoOpenAction where
  | releaseOnly
  | fillFresh
  | fillDependentOnly
  | serveOnly
deriving DecidableEq

/-- P-LOT-25 chest open gates + state arm
(`open_go_loot_window`, loot.rs:2430-2506; C++
`Player.cpp:7726-7793`): disabled-map, missing GO, and
out-of-use-range release; over-level chests
(`chestRefLevel > playerLevel + 10`, precomputed as
`overLevel`) release; then READY-and-spawned fills fresh
(and flips ACTIVATED), ACTIVATED and JUST_DEACTIVATED
serve with a dependent fill, anything else serves the
stored window as-is. Fills happen here at first open.
EXC-LOT-13 (GO lazy fill added): the fill is lazy in
Rust — state is generated on the first qualifying open,
not ahead of it. Modeled as-is. Permission is always ALL
on this arm. -/
def openGoAction (mapDisabled goExists inUseRange overLevel
    spawned : Bool) (lootState : Nat) : GoOpenAction :=
  if mapDisabled || !goExists || !inUseRange || overLevel then
    GoOpenAction.releaseOnly
  else if lootState = goReady && spawned then GoOpenAction.fillFresh
  else if lootState = goActivated || lootState = goJustDeactivated then
    GoOpenAction.fillDependentOnly
  else GoOpenAction.serveOnly

/-- P-LOT-27 fishing open: same state arms, but the
distance gate is bypassed for fishing holes and for the
bobber's owner, and over-level does not apply
(loot.rs:3062-3124). `bypassRange` precomputes
(hole || owned bobber). -/
def openFishingAction (mapDisabled goExists inUseRange bypassRange
    spawned : Bool) (lootState : Nat) : GoOpenAction :=
  if mapDisabled || !goExists || (!bypassRange && !inUseRange) then
    GoOpenAction.releaseOnly
  else if lootState = goReady && spawned then GoOpenAction.fillFresh
  else if lootState = goActivated || lootState = goJustDeactivated then
    GoOpenAction.fillDependentOnly
  else GoOpenAction.serveOnly

/-- GO runtime after a fresh-fill open: ACTIVATED
(loot.rs:2487-2497). Other arms leave the word alone. -/
def goStateAfterOpen (action : GoOpenAction) (lootState : Nat) : Nat :=
  match action with
  | GoOpenAction.fillFresh => goActivated
  | _ => lootState

/-- P-LOT-28 bones open (`open_corpse_loot_window`,
loot.rs:1464-1529; C++ `Player.cpp:7837-7870`): unlike
every other window there is NO distance gate; disabled
maps and missing bones release; the first open fills
insignia loot; permission is ALL; the looting flag is set
only on the plain (non-insignia) corpse window. Returns
(proceeds, needsFill, setsLootingFlag). -/
def openBones (mapDisabled bonesExist statePresent insignia : Bool) :
    Bool × Bool × Bool :=
  if mapDisabled || !bonesExist then (false, false, false)
  else (true, !statePresent, !insignia)

/-- P-LOT-11 slot resolution (`loot_item_in_slot`,
loot.rs:4000-4065; C++ `LootMgr.cpp:749-810`): wire slots
past the plain items index the VIEWER's quest marks by
position, then the shared quest item by stored index;
plain-range slots prefer an FFA mark, else a conditional
mark on an unlooted conditioned item, else the plain slot
itself. Looted items/marks resolve to nothing. Two quirks
modeled as-is: a free-for-all item with NO mark for the
viewer resolves as PLAIN (its take then decrements the
shared counter, saturating — loot.rs:4035-4043,
:4130-4132), and a conditioned item with no mark likewise
resolves PLAIN (the `AllowedForPlayer` check downstream
is what refuses it). -/
def slotResolve (s : LootState) (slot player : Nat) :
    Option (SlotItem × SlotKind) :=
  let itemD := slotOfGenerated
    { itemid := 0, count := 0, conditionId := 0, needsQuest := false,
      freeforall := false }
  if slot >= s.items.length then
    let questSlot := slot - s.items.length
    match lookupNat s.playerQuestItems player with
    | none => none
    | some marks =>
        if questSlot >= marks.length then none
        else
          let mark := nthD marks questSlot { index := 0, isLooted := true }
          if mark.index >= s.questItems.length then none
          else
            let item := nthD s.questItems mark.index itemD
            if item.isLooted || mark.isLooted then none
            else some (item, SlotKind.quest mark.index)
  else
    let item := nthD s.items slot itemD
    if item.freeforall then
      match (lookupNat s.playerFfaItems player).bind
          (fun marks => findMark marks slot) with
      | some mark =>
          if mark.isLooted then none
          else some (item, SlotKind.ffa slot)
      | none =>
          if item.isLooted then none else some (item, SlotKind.plain)
    else
      let condHit :=
        if item.conditionId != 0 && !item.isLooted then
          (lookupNat s.playerCondItems player).bind
            (fun marks => findMark marks slot)
        else none
      match condHit with
      | some mark =>
          if mark.isLooted then none
          else some (item, SlotKind.cond slot)
      | none =>
          if item.isLooted then none else some (item, SlotKind.plain)

/-- Mark one mark looted by stored index. -/
def markMarkLooted (index : Nat) (marks : List QuestMark) :
    List QuestMark :=
  marks.map (fun m => if m.index = index then { m with isLooted := true }
                      else m)

/-- Set one player's mark looted inside a mark map;
absent players keep the map unchanged (Rust `get_mut`
miss arms). -/
def withMarkLooted (player idx : Nat)
    (tbl : List (Nat × List QuestMark)) : List (Nat × List QuestMark) :=
  match lookupNat tbl player with
  | none => tbl
  | some marks => setMarks player (markMarkLooted idx marks) tbl

/-- P-LOT-12 take marks (`apply_loot_take_marks`,
loot.rs:4070-4134; C++ `LootHandler.cpp:200-232`): the
taker's mark for the resolved kind is set looted (plain
takes touch no marks); non-free-for-all items then mark
the shared slot looted (quest tail for quest takes, plain
slot otherwise — including the no-mark quirks above); the
counter decrements saturating. Free-for-all items never
mark the shared slot. Removal notifications are wire
consequences and stay out. -/
def applyTakeMarks (s : LootState) (player slot : Nat)
    (item : SlotItem) (kind : SlotKind) : LootState :=
  let s1 := match kind with
    | SlotKind.quest idx =>
        { s with
          playerQuestItems := withMarkLooted player idx s.playerQuestItems }
    | SlotKind.ffa idx =>
        { s with
          playerFfaItems := withMarkLooted player idx s.playerFfaItems }
    | SlotKind.cond idx =>
        { s with
          playerCondItems := withMarkLooted player idx s.playerCondItems }
    | SlotKind.plain => s
  let s2 :=
    if !item.freeforall then
      match kind with
      | SlotKind.quest idx =>
          let looted := modifyAt (fun q => { q with isLooted := true })
            s1.questItems idx
          { s1 with questItems := looted }
      | _ =>
          let looted := modifyAt (fun q => { q with isLooted := true })
            s1.items slot
          { s1 with items := looted }
    else s1
  { s2 with unlootedCount := s2.unlootedCount - 1 }

/-- Item-container slot resolution (`item_slot_in`,
loot.rs:3493-3502): single-player, no marks; plain slots
then the quest tail; looted slots resolve to nothing.
Returns the item and whether it lives in the quest tail. -/
def itemSlotIn (s : LootState) (slot : Nat) : Option (SlotItem × Bool) :=
  let itemD := slotOfGenerated
    { itemid := 0, count := 0, conditionId := 0, needsQuest := false,
      freeforall := false }
  if slot < s.items.length then
    let item := nthD s.items slot itemD
    if item.isLooted then none else some (item, false)
  else
    let qi := slot - s.items.length
    if qi >= s.questItems.length then none
    else
      let item := nthD s.questItems qi itemD
      if item.isLooted then none else some (item, true)

/-- Item-container take mark (`mark_item_slot_taken`,
loot.rs:3477-3486): mark the slot looted (quest tail
addressed by wire slot) and decrement saturating. -/
def markItemSlotTaken (s : LootState) (slot : Nat)
    (isQuest : Bool) : LootState :=
  let s1 :=
    if isQuest then
      let looted := modifyAt (fun q => { q with isLooted := true })
        s.questItems (slot - s.items.length)
      { s with questItems := looted }
    else
      let looted := modifyAt (fun q => { q with isLooted := true })
        s.items slot
      { s with items := looted }
  { s1 with unlootedCount := s1.unlootedCount - 1 }

/-- Take verdicts across the autostore arms. `taken`
composes with `applyTakeMarks`/`markItemSlotTaken` after
a successful grant. -/
inductive TakeVerdict where
  | taken
  | releaseWindow
  | errDidntKill
  | errTooFar
  | errAlreadyLooted
  | errGrant
deriving DecidableEq

/-- Corpse-take permission re-check (`autostore_creature_
permitted`, loot.rs:4186-4194). EXC-LOT-1 (NONE-take
refusal, FIXED under JEF-203 per the JEF-52 verdict): C++
autostore never re-checks the permission ladder, so a
NONE-permission window holder guessing a plain unblocked
slot could take it; Rust refuses NONE takes, exempting
pickpocket (live + marked) and skinning windows, which
are always OWNER-viewed. Modeled as the fixed Rust;
`permission` is `LootRights.lootPermission`'s result. -/
def autostoreCreaturePermitted (livePickpocket lootForSkin : Bool)
    (permission : Permission) : Bool :=
  livePickpocket || lootForSkin || permission != Permission.nonePerm

/-- Master-loot steal guard (`autostore_master_blocked`,
loot.rs:4319-4331): in master-loot groups, over-threshold
plain/conditional takes are master-only (quest and FFA
takes exempt by kind).
EXC-LOT-6 (cond master takes blocked, JEF-358): C++
allows the conditioned take here; Rust blocks Plain and
Cond alike. Modeled as-is. -/
def masterBlocked (item : SlotItem) (kind : SlotKind)
    (inMasterGroup : Bool) : Bool :=
  !item.isUnderthreshold
    && (match kind with
        | SlotKind.plain => true
        | SlotKind.cond _ => true
        | _ => false)
    && inMasterGroup

/-- P-LOT-13 creature take (`handle_autostore_loot_item`
creature arm, loot.rs:4254-4313; C++
`LootHandler.cpp:42-184`), gate order: creature exists;
live victims only through a pickpocket mark; loot range;
permission re-check (EXC-LOT-1); slot resolves;
`AllowedForPlayer`; non-quest blocked slots refuse
(quest items reuse `isBlocked` and are exempt); master
steal guard; prototype known (silent no-op in Rust —
`errGrant` here stands for both that and grant failure at
verdict granularity; states differ only in packets);
grant. Area-loot merged takes route elsewhere in Rust
and stay out. -/
def creatureTakeVerdict (creatureExists alive pickpocketed inRange
    permitted allowed protoKnown grantOk : Bool)
    (resolved : Option (SlotItem × SlotKind)) : TakeVerdict :=
  if !creatureExists then TakeVerdict.errDidntKill
  else if alive && !pickpocketed then TakeVerdict.errDidntKill
  else if !inRange then TakeVerdict.errTooFar
  else if !permitted then TakeVerdict.errDidntKill
  else
    match resolved with
    | none => TakeVerdict.errAlreadyLooted
    | some (item, kind) =>
        if !allowed then TakeVerdict.errDidntKill
        else if (match kind with
                 | SlotKind.quest _ => false
                 | _ => item.isBlocked) then TakeVerdict.errDidntKill
        else if !protoKnown || !grantOk then TakeVerdict.errGrant
        else TakeVerdict.taken

/-- Creature take with the master guard folded in
(the guard sits between the blocked check and the grant,
loot.rs:4300-4304). -/
def creatureTakeVerdictFull (creatureExists alive pickpocketed
    inRange permitted allowed protoKnown grantOk : Bool)
    (resolved : Option (SlotItem × SlotKind))
    (inMasterGroup : Bool) : TakeVerdict :=
  match resolved with
  | some (item, kind) =>
      if creatureExists && !(alive && !pickpocketed) && inRange
          && permitted && allowed
          && !(match kind with
               | SlotKind.quest _ => false
               | _ => item.isBlocked)
          && masterBlocked item kind inMasterGroup then
        TakeVerdict.errDidntKill
      else
        creatureTakeVerdict creatureExists alive pickpocketed inRange
          permitted allowed protoKnown grantOk resolved
  | none =>
      creatureTakeVerdict creatureExists alive pickpocketed inRange
        permitted allowed protoKnown grantOk resolved

/-- GO chest take (loot.rs:4211-4249): GO exists, use
band, slot resolves, then the allowed-looter +
`AllowedForPlayer` gate, then grant. No alive, blocked,
or master guards on this arm.
EXC-LOT-5a (GO take gate added, JEF-356): C++ has no
allowed-looter take gate on gameobjects; Rust requires
`is_allowed_looter` (stricter). Modeled as-is (`allowed`
conjoins both Rust checks). -/
def goTakeVerdict (goExists inUseRange allowed protoKnown
    grantOk : Bool) (resolved : Option (SlotItem × SlotKind)) :
    TakeVerdict :=
  if !goExists then TakeVerdict.errDidntKill
  else if !inUseRange then TakeVerdict.errTooFar
  else
    match resolved with
    | none => TakeVerdict.errAlreadyLooted
    | some _ =>
        if !allowed then TakeVerdict.errDidntKill
        else if !protoKnown || !grantOk then TakeVerdict.errGrant
        else TakeVerdict.taken

/-- Bones take (`autostore_corpse_item`, loot.rs:4140-4174):
bones existence only — no distance gate, no permission
re-check, no master guard; the non-quest blocked check
still applies. -/
def bonesTakeVerdict (bonesExist allowed protoKnown grantOk : Bool)
    (resolved : Option (SlotItem × SlotKind)) : TakeVerdict :=
  if !bonesExist then TakeVerdict.releaseWindow
  else
    match resolved with
    | none => TakeVerdict.errAlreadyLooted
    | some (item, kind) =>
        if !allowed then TakeVerdict.errDidntKill
        else if (match kind with
                 | SlotKind.quest _ => false
                 | _ => item.isBlocked) then TakeVerdict.errDidntKill
        else if !protoKnown || !grantOk then TakeVerdict.errGrant
        else TakeVerdict.taken

/-- Item-container take (`handle_item_autostore`,
loot.rs:3807-3834): missing entry releases the window;
then slot, prototype, grant. -/
def itemTakeVerdict (entryExists protoKnown grantOk : Bool)
    (resolved : Option (SlotItem × Bool)) : TakeVerdict :=
  if !entryExists then TakeVerdict.releaseWindow
  else
    match resolved with
    | none => TakeVerdict.errAlreadyLooted
    | some _ =>
        if !protoKnown || !grantOk then TakeVerdict.errGrant
        else TakeVerdict.taken

/-- Creature release effects (`do_loot_release` creature
arm, loot.rs:3227-3274): whether the loot entry is
removed, the skinning head-start deadline when set, and
whether the round-robin pointer cleared. -/
structure CreatureReleaseFx where
  entryRemoved : Bool
  skinningDeadline : Option Nat
  rrCleared : Bool
deriving DecidableEq

/-- P-LOT-14 + P-LOT-31 creature release: the releaser
leaves the looter set either way; a fully-looted corpse
clears LOOTABLE, arms the 5s skinning head-start, and
removes the entry; else the round-robin releaser (unless
grouped under master loot) clears the pointer so the
next opener re-rolls group visibility.
EXC-LOT-11 (RR SendLooter missing): C++ broadcasts the
new looter on this rotation (`LootHandler.cpp:593-609`);
Rust clears the pointer silently. Modeled as-is (state
only). EXC-LOT-16 (full-loot release representationally
equivalent): Rust removes the entry where C++ keeps a
cleared `Loot` object; every later read (reopen, skinning
materialization) observes the same empty window.
Modeled as-is through `entryRemoved`; bones below keep
the C++-shaped cleared entry instead. -/
def creatureRelease (s : LootState) (player : Nat)
    (groupedMaster : Bool) (nowMs : Nat) :
    LootState × CreatureReleaseFx :=
  let s0 := { s with playersLooting := removeNat player s.playersLooting }
  if isLooted s then
    (s0, { entryRemoved := true,
           skinningDeadline := some (nowMs + skinningForOthersMs),
           rrCleared := false })
  else if s.roundRobinPlayer != 0 && s.roundRobinPlayer = player
      && !groupedMaster then
    ({ s0 with roundRobinPlayer := 0 },
      { entryRemoved := false, skinningDeadline := none,
        rrCleared := true })
  else
    (s0, { entryRemoved := false, skinningDeadline := none,
           rrCleared := false })

/-- Bones release (`do_loot_release` corpse arm,
loot.rs:3183-3219): a fully-looted window `clear`s in
place (the entry survives as the body marker, so reopen
serves empty instead of refilling) and drops the bones
LOOTABLE flag (`clearsLootable`); the releaser leaves
either way. -/
def bonesRelease (s : LootState) (player : Nat) : LootState × Bool :=
  let s1 := if isLooted s then clearLoot s else s
  ({ s1 with playersLooting := removeNat player s1.playersLooting },
    isLooted s)

/-- GO runtime loot fields (`GoRuntime` loot slice):
state word, successful-use counter, cooldown unix time. -/
structure GoRuntime where
  lootState : Nat
  uses : Nat
  cooldownUntil : Nat
deriving DecidableEq

/-- GO template fields the release arm reads (extraction
row): chest/hole/bobber kinds, spawn defaults, vein
success band (`data4/5`), hole use band (`data2/3` on
holes), restock seconds and consumable flag (`data2/3`
on chests). -/
structure GoInfo where
  isChest : Bool
  isHole : Bool
  isFishingNode : Bool
  spawnedByDefault : Bool
  respawnDelay : Nat
  veinMin : Nat
  veinMax : Nat
  holeMin : Nat
  holeMax : Nat
  restockSecs : Nat
  consumable : Bool
deriving DecidableEq

/-- Vein depletion verdict (`vein_release_state`,
loot.rs:2784-2811): maxed uses deplete; below-min uses
re-arm; between, `roll < veinChance` re-arms. The chance
`100 * 0.8 ^ (4/max * uses) + skill/(req+25)` has no exact
`Rat` form (the `0.8` power), so it enters precomputed;
`roll` is the explicit `chance100` draw. Returns the new
loot-state word. -/
def veinReleaseState (uses goMin goMax : Nat)
    (veinChance roll : Rat) : Nat :=
  if uses >= goMax then goJustDeactivated
  else if uses < goMin then goReady
  else if roll < veinChance then goReady
  else goJustDeactivated

/-- Full-loot deactivation scheduling
(`go_schedule_deactivation`, loot.rs:2821-2851): restock
chests cool down to NOT_READY; delay-less statics re-arm
READY at once; delayed statics go JUST_DEACTIVATED
(`scheduleDespawn` reports the tick-side despawn arm).
Returns runtime + despawn scheduling. -/
def goScheduleDeactivation (r : GoRuntime) (info : GoInfo)
    (nowUnix : Nat) : GoRuntime × Bool :=
  if info.restockSecs != 0 && !info.consumable then
    ({ r with
        cooldownUntil := nowUnix + info.restockSecs,
        lootState := goNotReady }, false)
  else if info.respawnDelay = 0 then
    ({ r with lootState := goReady }, false)
  else ({ r with lootState := goJustDeactivated }, true)

/-- Fishing-hole depletion (`go_hole_release`,
loot.rs:2746-2775): one more use; at the drawn threshold
(`urand(holeMin, holeMax)` result as `thresholdDraw`)
dynamic or delayed pools just-deactivate while delay-less
statics re-arm; below threshold re-arms. -/
def goHoleRelease (r : GoRuntime) (info : GoInfo)
    (thresholdDraw : Nat) : GoRuntime × Bool :=
  let uses := r.uses + 1
  let r1 := { r with uses := uses }
  if uses >= thresholdDraw then
    if !info.spawnedByDefault || info.respawnDelay > 0 then
      if r1.lootState != goNotReady then
        ({ r1 with lootState := goJustDeactivated }, true)
      else (r1, true)
    else ({ r1 with lootState := goReady }, false)
  else ({ r1 with lootState := goReady }, false)

/-- GO release result: runtime, whether the loot entry is
removed, and whether a just-deactivated despawn tick is
scheduled. -/
structure GoReleaseFx where
  runtime : GoRuntime
  entryRemoved : Bool
  scheduleDespawn : Bool
deriving DecidableEq

/-- P-LOT-26 GO release (`do_go_loot_release`,
loot.rs:2622-2731; C++ `LootHandler.cpp:416-522`): the
FFA temp-chest exception keeps loot and re-arms READY;
the full arm (looted, or any non-chest non-hole window)
runs the vein/hole/plain depletion and removes the entry;
partials stay ACTIVATED (chests gain the 5-minute
cooldown). Event-script firing on looted chests and the
chest close animation are outside loot state. The vein
arm increments `uses` before `veinReleaseState`; its
READY outcome keeps the runtime READY with the entry
still removed, exactly as Rust falls through to the
removal. -/
def goRelease (r : GoRuntime) (info : GoInfo)
    (state : Option LootState) (nowUnix : Nat)
    (veinChance veinRoll : Rat) (holeThresholdDraw : Nat) :
    GoReleaseFx :=
  let hasFfa := state.any (fun s => s.hasFfaQuestItems)
  if hasFfa && !info.spawnedByDefault && info.isChest then
    { runtime := { r with lootState := goReady },
      entryRemoved := false, scheduleDespawn := false }
  else
    let looted := match state with
      | none => true
      | some s => isLooted s
    if looted || (!info.isChest && !info.isHole) then
      if info.isChest then
        if info.veinMin != 0 && info.veinMax > info.veinMin then
          let r1 := { r with uses := r.uses + 1 }
          let verdict := veinReleaseState r1.uses info.veinMin
            info.veinMax veinChance veinRoll
          if verdict = goReady then
            { runtime := { r1 with lootState := goReady },
              entryRemoved := true, scheduleDespawn := false }
          else
            let (r2, sched) := goScheduleDeactivation r1 info nowUnix
            { runtime := r2, entryRemoved := true,
              scheduleDespawn := sched }
        else
          let (r2, sched) := goScheduleDeactivation r info nowUnix
          { runtime := r2, entryRemoved := true,
            scheduleDespawn := sched }
      else if info.isHole then
        let (r2, sched) := goHoleRelease r info holeThresholdDraw
        { runtime := r2, entryRemoved := true,
          scheduleDespawn := sched }
      else if r.lootState != goNotReady then
        { runtime := { r with lootState := goJustDeactivated },
          entryRemoved := true,
          scheduleDespawn := info.isFishingNode }
      else
        { runtime := r, entryRemoved := true,
          scheduleDespawn := false }
    else
      let cooldown :=
        if info.isChest then nowUnix + chestPartialCooldownSecs
        else r.cooldownUntil
      { runtime := { r with
          lootState := goActivated, cooldownUntil := cooldown },
        entryRemoved := false, scheduleDespawn := false }

/-- Item-container release verdicts (`do_item_loot_release`
shape, loot.rs:3916-3997). The remainder-autostore loop
and destroy mechanics are item deep arms (U1); only the
decision is modeled: missing container rows suppress the
trailing release packet (`noTrailingRelease`), temporary
(disenchant) containers destroy once fully looted
(after the remainder pass, captured by
`lootedAfterRemainder`), normal containers destroy when
fully looted and not a bag. -/
inductive ItemReleaseVerdict where
  | noTrailingRelease
  | keepContainer
  | destroyContainer
deriving DecidableEq

/-- Item release decision. `bagSlotKnown` is the nested
row's containing-bag lookup; its failure keeps the
container with a trailing release (loot.rs:3955-3958). -/
def itemReleaseVerdict (containerFound bagSlotKnown isBag temporary
    lootedAfterRemainder : Bool) : ItemReleaseVerdict :=
  if !containerFound then ItemReleaseVerdict.noTrailingRelease
  else if !bagSlotKnown then ItemReleaseVerdict.keepContainer
  else if temporary then
    if lootedAfterRemainder then ItemReleaseVerdict.destroyContainer
    else ItemReleaseVerdict.keepContainer
  else if lootedAfterRemainder && !isBag then
    ItemReleaseVerdict.destroyContainer
  else ItemReleaseVerdict.keepContainer

/-- Money take modes (`handle_loot_money` arms): solo
full payout (solo corpses, pickpocket windows, item
containers) versus the group split. -/
inductive MoneyMode where
  | soloFull
  | groupSplit
deriving DecidableEq

/-- P-LOT-15 money gate (`handle_loot_money` head,
loot.rs:3285-3327; C++ `LootHandler.cpp:239-341`): the
window target must exist and sit in its band (GO use
range, bones within interaction distance, creature loot
range — precomputed as `inBand`); live victims pay only
out of a pickpocket window. Merged-window money drains
per source corpse in Rust (area loot, out of scope). -/
def moneyAllowed (targetExists inBand alive pickpocketed : Bool) :
    Bool :=
  targetExists && inBand && (!alive || pickpocketed)

/-- P-LOT-15 money split: solo modes pay the taker in
full; the group split pays each near member
`gold / memberCount` (integer division — the remainder
is destroyed, and an empty near set pays nobody), where
`nearMembers` is the group filtered by
`LootRights.withinLootXpDist` from the taker (the taker
normally includes themselves at distance `0`). Gold
zeroes on every successful take, paid or not. Returns
the state and the (member, amount) payouts. -/
def takeMoney (s : LootState) (taker : Nat) (mode : MoneyMode)
    (nearMembers : List Nat) : LootState × List (Nat × Nat) :=
  let gold := s.gold
  let s1 := { s with gold := 0 }
  match mode with
  | MoneyMode.soloFull => (s1, [(taker, gold)])
  | MoneyMode.groupSplit =>
      if nearMembers.isEmpty then (s1, [])
      else
        let per := gold / nearMembers.length
        (s1, nearMembers.map (fun m => (m, per)))

/-- Grant failure classes for master give error mapping
(inventory results at verdict granularity). -/
inductive GrantErr where
  | ok
  | bagFull
  | unique
  | other
deriving DecidableEq

/-- Master give outcomes (`handle_loot_master_give`,
loot.rs:4334-4439). -/
inductive MasterGiveOutcome where
  | given
  | errDidntKill
  | errPlayerNotFound
  | errMasterOther
  | errTooFar
  | releaseAndNotFound
  | errMasterInvFull
  | errMasterUnique
deriving DecidableEq

/-- P-LOT-22 master give gate chain, in Rust order:
giver is the grouped master looter under master loot;
target on map; same group; giver's open window is this
loot; target is an existing creature; giver at reward
distance; slot item exists (missing releases + NOT_FOUND);
target was an allowed looter; prototype known; grant
(mapped errors). The slot read neither resolves marks nor
checks `isLooted` in Rust, so an already-given slot
(count `0`) passes every gate again — modeled as-is.
EXC-LOT-4 (GO master-give rejected, JEF-355): C++ allows
master give on gameobjects (`LootHandler.cpp:687-703`);
Rust's creature-only check refuses them DIDNT_KILL
(`targetIsCreature`). Modeled as-is.
EXC-LOT-10 (MASTER_LIST never sent): C++ sends the
master-looter candidate list with master windows; Rust
never emits it. No list exists in this model, matching
Rust. -/
def masterGiveVerdict (masterOk targetOnMap sameGroup windowMatches
    targetIsCreature giverAtReward slotExists targetAllowed
    protoKnown : Bool) (grant : GrantErr) : MasterGiveOutcome :=
  if !masterOk then MasterGiveOutcome.errDidntKill
  else if !targetOnMap then MasterGiveOutcome.errPlayerNotFound
  else if !sameGroup then MasterGiveOutcome.errMasterOther
  else if !windowMatches then MasterGiveOutcome.errDidntKill
  else if !targetIsCreature then MasterGiveOutcome.errDidntKill
  else if !giverAtReward then MasterGiveOutcome.errTooFar
  else if !slotExists then MasterGiveOutcome.releaseAndNotFound
  else if !targetAllowed then MasterGiveOutcome.errMasterOther
  else if !protoKnown then MasterGiveOutcome.errMasterOther
  else
    match grant with
    | GrantErr.ok => MasterGiveOutcome.given
    | GrantErr.bagFull => MasterGiveOutcome.errMasterInvFull
    | GrantErr.unique => MasterGiveOutcome.errMasterUnique
    | GrantErr.other => MasterGiveOutcome.errMasterOther

/-- Master give state tail (loot.rs:4431-4438): the given
slot zeroes its count (so views and re-gives see `0`),
marks looted, and decrements saturating. -/
def applyMasterGive (s : LootState) (slot : Nat) : LootState :=
  { s with
    items := modifyAt
      (fun i => { i with count := 0, isLooted := true }) s.items slot,
    unlootedCount := s.unlootedCount - 1 }

end AzerothSpec.LootWindow
