/-
Group loot rolls — Lean 4 model (loot seam JEF-326,
slice JEF-351).

The need/greed vote machine over `LootCore.LootState`:
roll start and voter selection (P-LOT-16), the single-voter
forced win (P-LOT-17), resolution with explicit `1..100`
dice (P-LOT-18), voting (P-LOT-19), timeouts (P-LOT-20),
and start-roll resends (P-LOT-21) in `agent-docs/spec-mapping.md`.

Every die is an explicit input, consumed in ascending
voter-low order (the stored vote order) and only for the
winning vote class, exactly where Rust calls `urand(1,100)`.
Grant results (bag space) and per-candidate eligibility
checks enter as `Bool`s; packet echoes stay out, with the
rolled dice returned as data for the trace slice.

Rust sources: `vmangos-rs/crates/mangos-map/src/loot.rs`
(:4544-4896). C++ oracle: `Group/Group.cpp` (:817-861,
:896-1203), `Handlers/GroupHandler.cpp:410-436`.
-/

import AzerothSpec.LootCore

namespace AzerothSpec.LootRolls

open AzerothSpec.LootCore

/-- One eligibility candidate for voter selection
(extraction row; Rust checks at loot.rs:4596-4623):
tap-group membership, need-before-greed usability,
`AllowedForPlayer` for the rolled item, allowed-looter
membership, and reward distance, all precomputed. -/
structure VoterCandidate where
  guid : Nat
  inTapGroup : Bool
  usable : Bool
  allowedForItem : Bool
  allowedLooter : Bool
  atReward : Bool
deriving DecidableEq

/-- Voter selection (`StartLootRoll` filter,
loot.rs:4595-4624; C++ `Group.cpp:959-1004`): tap-group
members that (under need-before-greed) can use the item,
are allowed for the item and the corpse, and are at reward
distance. Rust iterates its player hash map; the vote map
sorts the result (`LootCore.mkVotes`), so only set
membership is behavior here. -/
def selectVoters (needBeforeGreed : Bool)
    (candidates : List VoterCandidate) : List Nat :=
  (candidates.filter (fun c =>
    c.inTapGroup && (!needBeforeGreed || c.usable)
      && c.allowedForItem && c.allowedLooter && c.atReward)).map
    (fun c => c.guid)

/-- Per-slot start-roll action (`start_loot_rolls`,
loot.rs:4559-4571). -/
inductive SlotAction where
  | skip
  | markUnder
  | start
deriving DecidableEq

/-- Slot classification: free-for-all slots and
prototype-less slots are skipped untouched (in particular
a missing prototype never marks under-threshold); quality
at/over threshold starts a roll; below marks under. -/
def classifySlot (threshold : Nat) (item : SlotItem)
    (quality : Option Nat) : SlotAction :=
  if item.freeforall then SlotAction.skip
  else
    match quality with
    | none => SlotAction.skip
    | some q =>
        if q >= threshold then SlotAction.start else SlotAction.markUnder

/-- Plan one corpse's roll starts: apply the
under-threshold marks and list the slots to start, in slot
order. Marks only ever set the flag (loot.rs:4568-4570);
an item already marked at fill time keeps its mark even
when this pass starts a roll on it. Qualities align with
items by index (short lists read as missing prototypes). -/
def planRollStarts (threshold : Nat) (items : List SlotItem)
    (qualities : List (Option Nat)) : List SlotItem × List Nat :=
  let rec go : List SlotItem → List (Option Nat) → Nat →
      List SlotItem × List Nat
    | [], _, _ => ([], [])
    | item :: rest, qs, slot =>
        let q := match qs with | [] => none | h :: _ => h
        let qs' := match qs with | [] => [] | _ :: t => t
        let (restItems, restStarts) := go rest qs' (slot + 1)
        match classifySlot threshold item q with
        | SlotAction.skip => (item :: restItems, restStarts)
        | SlotAction.markUnder =>
            ({ item with isUnderthreshold := true } :: restItems, restStarts)
        | SlotAction.start => (item :: restItems, slot :: restStarts)
  go items qualities 0

/-- Award outcomes (`award_roll_item` arms,
loot.rs:4659-4704). -/
inductive AwardOutcome where
  | offlineNeedClaim
  | offlineNoop
  | protoMissing
  | granted
  | grantFailed
deriving DecidableEq

/-- Winner grant (`award_roll_item`): an offline need
winner still claims the slot through `lootOwner` and the
slot stays blocked; an offline greed winner changes
nothing; a missing prototype changes nothing (a stored
roll's slot stays blocked); a successful grant marks the
slot looted and decrements the counter (saturating); a
failed grant unblocks and, for need only, sets the owner.
The grant itself (bag space) is the `grantOk` input. -/
def awardRollItem (s : LootState) (slot winner : Nat) (need : Bool)
    (winnerOnMap protoKnown grantOk : Bool) : LootState × AwardOutcome :=
  if !winnerOnMap then
    if need then
      ({ s with items :=
          modifyAt (fun i => { i with lootOwner := winner }) s.items slot },
        AwardOutcome.offlineNeedClaim)
    else (s, AwardOutcome.offlineNoop)
  else if !protoKnown then (s, AwardOutcome.protoMissing)
  else if grantOk then
    ({ s with
        items := modifyAt (fun i => { i with isLooted := true }) s.items slot,
        unlootedCount := s.unlootedCount - 1 },
      AwardOutcome.granted)
  else
    let failedItems := modifyAt
      (fun i => { i with
        isBlocked := false,
        lootOwner := if need then winner else i.lootOwner })
      s.items slot
    ({ s with items := failedItems }, AwardOutcome.grantFailed)

/-- Roll-start outcome kinds (`start_one_roll`,
loot.rs:4575-4654). -/
inductive StartOutcome where
  | noVoters
  | singleWin (winner : Nat)
  | started
deriving DecidableEq

/-- Live slot item read with the generation fallback
(only reached for out-of-range slots, outside scope). -/
def slotItemD (s : LootState) (slot : Nat) : SlotItem :=
  nthD s.items slot (slotOfGenerated
    { itemid := 0, count := 0, conditionId := 0, needsQuest := false,
      freeforall := false })

/-- Start one roll on a slot: no voters leaves the state
untouched (the slot is NOT blocked); P-LOT-17's single
voter wins a forced need at roll `100` with no start
packet and no stored roll (loot.rs:4638-4645; C++
`CountSingleLooterRoll`, `Group.cpp:1056-1085`), awarded
through `awardRollItem`; multiple voters block the slot
and store the roll with deadline `nowMs + 60000` and all
votes un-emitted. -/
def startOneRoll (s : LootState) (slot : Nat) (voters : List Nat)
    (nowMs : Nat) (winnerOnMap protoKnown grantOk : Bool) :
    LootState × StartOutcome :=
  match voters with
  | [] => (s, StartOutcome.noVoters)
  | [only] =>
      let (s1, _) := awardRollItem s slot only true
        winnerOnMap protoKnown grantOk
      (s1, StartOutcome.singleWin only)
  | _ =>
      let item := slotItemD s slot
      let roll : RollState :=
        { itemSlot := slot, itemid := item.itemid, count := item.count,
          votes := mkVotes voters, totalNeed := 0, totalGreed := 0,
          totalPass := 0, deadlineMs := nowMs + lootRollTimeoutMs }
      ({ s with
          items := modifyAt (fun i => { i with isBlocked := true })
            s.items slot,
          rolls := s.rolls ++ [roll] },
        StartOutcome.started)

/-- Vote step outcomes. `recorded` carries whether this
vote completed the roll. -/
inductive VoteOutcome where
  | ignored
  | recorded (complete : Bool)
deriving DecidableEq

/-- P-LOT-19 vote (`CMSG_LOOT_ROLL`, loot.rs:4774-4845;
C++ `GroupHandler.cpp:410-436` + `Group.cpp:896-957`):
choices at/over `3`, ungrouped voters, voters outside the
roll, and votes against an item-less corpse are ignored.
EXC-LOT-2 (vote dedup, FIXED under JEF-203 per the JEF-52
verdict): C++ counts a repeat vote again per call, which
double-counts and can resolve early; Rust treats a
recorded vote as final and ignores repeats entirely (no
total, no echo, no early resolve). Modeled as the fixed
Rust: any vote other than `voteNotEmitted` ignores.
A recorded vote bumps only its class total; the roll is
complete when the totals reach the voter count, after
which Rust removes the roll and resolves it (see
`removeRollAtSlot` + `applyResolve` composition). -/
def castVote (roll : RollState) (voter choice : Nat)
    (voterGrouped itemsNonEmpty : Bool) : RollState × VoteOutcome :=
  if choice >= 3 then (roll, VoteOutcome.ignored)
  else if !voterGrouped then (roll, VoteOutcome.ignored)
  else
    match voteOf roll.votes voter with
    | none => (roll, VoteOutcome.ignored)
    | some recorded =>
        if !itemsNonEmpty then (roll, VoteOutcome.ignored)
        else if recorded != voteNotEmitted then
          (roll, VoteOutcome.ignored)
        else
          let roll1 := { roll with votes := setVote voter choice roll.votes }
          let roll2 :=
            if choice = votePass then
              { roll1 with totalPass := roll.totalPass + 1 }
            else if choice = voteNeed then
              { roll1 with totalNeed := roll.totalNeed + 1 }
            else { roll1 with totalGreed := roll.totalGreed + 1 }
          let complete :=
            roll2.totalPass + roll2.totalNeed + roll2.totalGreed
              >= roll2.votes.length
          (roll2, VoteOutcome.recorded complete)

/-- First stored roll for a wire slot (Rust
`rolls.iter_mut().find(item_slot == slot)`), with its
position, for vote routing and completion removal. -/
def findRollAtSlot (rolls : List RollState) (slot : Nat) :
    Option (Nat × RollState) :=
  let rec go : List RollState → Nat → Option (Nat × RollState)
    | [], _ => none
    | r :: rest, i =>
        if r.itemSlot = slot then some (i, r) else go rest (i + 1)
  go rolls 0

/-- Replace the roll at a position (vote write-back). -/
def setRollAt (rolls : List RollState) (pos : Nat) (roll : RollState) :
    List RollState :=
  modifyAt (fun _ => roll) rolls pos

/-- Remove the roll at a position (completion path,
loot.rs:4834-4842). -/
def removeRollAt : List RollState → Nat → List RollState
  | [], _ => []
  | _ :: rest, 0 => rest
  | r :: rest, n + 1 => r :: removeRollAt rest n

/-- Winner pick for one vote class (`CountTheRoll` inner
loop, loot.rs:4714-4726 / :4738-4750): dice are consumed
in stored (ascending-low) order for voters of the class
only; the best replaces only on strict `<`.
EXC-LOT-3 (roll order/ties): C++ iterates its vote map in
hash order, so tied dice resolve nondeterministically
there; Rust's `BTreeMap` order makes the lowest low win
every tie. Modeled as-is. The initial winner is the first
stored key whatever its vote (loot.rs:4710-4713); in-range
dice (`1..100`) always displace it through the first
class voter, so the initializer is observable only for
out-of-range `0` dice. Returns winner, best die, the
(voter, die) broadcast list in roll order, and the
remaining dice. -/
def pickWinner (votes : List (Nat × Nat)) (voteClass : Nat)
    (dice : List Nat) : Nat × Nat × List (Nat × Nat) × List Nat :=
  let firstKey := match votes with | [] => 0 | (k, _) :: _ => k
  let rec go : List (Nat × Nat) → List Nat → Nat → Nat →
      List (Nat × Nat) → Nat × Nat × List (Nat × Nat) × List Nat
    | [], ds, winner, best, rolled => (winner, best, rolled, ds)
    | (low, vote) :: rest, ds, winner, best, rolled =>
        if vote != voteClass then go rest ds winner best rolled
        else
          let (die, ds') := match ds with
            | [] => (0, [])
            | d :: t => (d, t)
          if best < die then
            go rest ds' low die (rolled ++ [(low, die)])
          else go rest ds' winner best (rolled ++ [(low, die)])
  go votes dice firstKey 0 []

/-- Resolution outcomes (`CountTheRoll` arms). Win arms
carry winner, best die, and the broadcast list. -/
inductive ResolveOutcome where
  | needWin (winner best : Nat) (rolled : List (Nat × Nat))
  | greedWin (winner best : Nat) (rolled : List (Nat × Nat))
  | allPassed
deriving DecidableEq

/-- P-LOT-18 resolution pick (`resolve_roll`,
loot.rs:4707-4764; C++ `Group.cpp:1087-1203`): any need
vote makes only need dice roll; else any greed vote rolls
greed dice; else everyone passed. Un-emitted votes (timeout
path) neither roll nor count toward either class. -/
def resolveOutcome (roll : RollState) (dice : List Nat) :
    ResolveOutcome × List Nat :=
  if roll.totalNeed > 0 then
    let (winner, best, rolled, rest) :=
      pickWinner roll.votes voteNeed dice
    (ResolveOutcome.needWin winner best rolled, rest)
  else if roll.totalGreed > 0 then
    let (winner, best, rolled, rest) :=
      pickWinner roll.votes voteGreed dice
    (ResolveOutcome.greedWin winner best rolled, rest)
  else (ResolveOutcome.allPassed, dice)

/-- Apply a resolution to the corpse state: wins award
through `awardRollItem` (need flag by class); all-pass
unblocks the slot (loot.rs:4758-4762). The roll itself is
removed by the caller first, as in Rust. -/
def applyResolve (s : LootState) (roll : RollState)
    (outcome : ResolveOutcome)
    (winnerOnMap protoKnown grantOk : Bool) : LootState :=
  match outcome with
  | ResolveOutcome.needWin winner _ _ =>
      (awardRollItem s roll.itemSlot winner true
        winnerOnMap protoKnown grantOk).1
  | ResolveOutcome.greedWin winner _ _ =>
      (awardRollItem s roll.itemSlot winner false
        winnerOnMap protoKnown grantOk).1
  | ResolveOutcome.allPassed =>
      let unblocked := modifyAt (fun i => { i with isBlocked := false })
        s.items roll.itemSlot
      { s with items := unblocked }

/-- P-LOT-20 timeout scan (`update_loot_rolls`,
loot.rs:4850-4868; C++ `Group.cpp:1042-1054`): a corpse is
due when ANY of its rolls has reached its deadline
(`now >= deadline`). -/
def rollsDue (nowMs : Nat) (s : LootState) : Bool :=
  s.rolls.any (fun r => nowMs >= r.deadlineMs)

/-- Take every roll off a due corpse (loot.rs:4859-4863):
when any roll is due, ALL rolls on the corpse resolve,
including undue ones. Resolution itself is
`resolveOutcome` + `applyResolve` per roll, in stored
order. -/
def takeAllRolls (s : LootState) : LootState × List RollState :=
  ({ s with rolls := [] }, s.rolls)

/-- P-LOT-21 pending resends (`send_pending_rolls`,
loot.rs:4873-4896; C++ `Group.cpp:1006-1039`): rolls the
player has not voted on whose deadline is still ahead,
each with its remaining countdown clamped to `u32::MAX`.
Expired-but-unswept rolls are not resent. -/
def pendingForPlayer (nowMs player : Nat) (rolls : List RollState) :
    List (RollState × Nat) :=
  (rolls.filter (fun r =>
    voteOf r.votes player = some voteNotEmitted
      && r.deadlineMs > nowMs)).map
    (fun r => (r, min (r.deadlineMs - nowMs) 4294967295))

end AzerothSpec.LootRolls
