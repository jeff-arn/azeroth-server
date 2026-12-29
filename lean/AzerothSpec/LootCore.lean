/-
Loot shared shapes — Lean 4 model (loot seam JEF-326, slice JEF-351).

Pins: each definition is pinned in its doc comment to the Rust
source and to the C++ parity oracle (VMaNGOS is Tier 1 truth; see
`agent-docs/spec-mapping.md`, reqs P-LOT-1..P-LOT-32). The loot seam
models the RUST behavior branch-for-branch. Where Rust and C++
diverge, the divergence stays a named exception
(EXC-LOT-1..EXC-LOT-17) recorded at the exact definition it
touches; nothing is smoothed toward either side. EXC-LOT-1/2 are
already FIXED in Rust under JEF-203 (JEF-52 verdict: fix in the
safe direction), so this seam models the fixed Rust behavior and
keeps the names as history. Theorems over this model and the
golden-trace comparison against Rust are the following slices.

This file is `LootCore`: the shapes every loot submodel shares
(template rows, generated and slotted items, corpse loot state,
tap, rolls, permission vocabulary) plus the pure state
predicates Rust keeps on the state itself. `LootGen` expands
templates into generated items, `LootRights` decides who may
loot what, `LootRolls` runs the group vote machine, and
`LootWindow` runs the open/view/take/release/money machine.
Loot table content data stays OUT: templates arrive as inputs.

Rust sources:
* Runtime state, windows, rolls:
  `vmangos-rs/crates/mangos-map/src/loot.rs`
* Template data and pure generation:
  `vmangos-rs/crates/mangos-world-data/src/loot.rs`
* Group loot settings mirror:
  `vmangos-rs/crates/mangos-entities/src/player.rs:450-457`

C++ oracle: `Loot/LootMgr.h`, `Loot/LootMgr.cpp`,
`Handlers/LootHandler.cpp`, `Group/Group.cpp`,
`Objects/Player.cpp`, `Objects/Creature.cpp`,
`Objects/Unit.cpp`, `Objects/GameObject.cpp`,
`Objects/Object.cpp`. All under `vmangos/src/game/`.

Idealizations, uniform across the seam:

* GUIDs are opaque unbounded `Nat` ids; `0` is the empty GUID
  and also the no-round-robin-player sentinel. Rust stores the
  `u64` raw in `round_robin_player` and keys votes and marks by
  the `u32` counter; the model uses one id space, so raw and
  counter coincide. High-guid kind tests (`is_player`,
  `is_creature`, pet/summon lookup) arrive as `Bool`/table
  inputs from the extraction layer (U3 in `agent-docs/spec-mapping.md`).
* Item ids, counts, qualities, gold, and times (`now_ms`,
  unix seconds) are unbounded `Nat` (Rust `u8`/`u32`/`u64`):
  no wraparound. Count bookkeeping keeps Rust's saturating
  subtraction explicitly (`unlooted_count` decrements), since
  that saturation is observable, not overflow.
* Chances and drop/money rates are exact `Rat` (Rust `f32`);
  every random draw is an explicit input (U5): a `Rat` in
  `[0, 100)` for `chance100`, a `Nat` result value for each
  `urand`, and a `Nat` in `1..100` for each roll die. Live
  RNG and its distributions stay out.
* Hash maps become association lists with first-match lookup
  (as in `AzerothSpec.Cooldown.Store`). The one ordered map,
  roll votes (`BTreeMap`, loot.rs:259), is a key-sorted list;
  its ascending order is behavior (EXC-LOT-3).
* Positions are exact `Rat` triples where a distance formula
  is pinned (P-LOT-32); everywhere else a precomputed in-range
  `Bool` enters (U4). Inventory grant results (`CanStore` and
  friends) enter as `Bool`s: bag space is not loot state.
* Packet bytes stay out, as in the combat seam. Where Rust
  sends different packets on different arms, the model returns
  the arm as data (an outcome inductive or a notify plan).

Explicitly OUT of this seam: area loot (custom WNL),
item-container deep arms beyond the pure slot helpers (U1),
disenchant windows (U2), skill-ups, instance binding, and
anticheat sinks. AI loot-fill overrides and the other Rust-side
recorded deviations named at loot.rs:12-19 stay unmodeled,
exactly as in Rust.
-/

namespace AzerothSpec.LootCore

/-- Empty GUID (`ObjectGuid::EMPTY`) and the no-player sentinel
for `round_robin_player` / `loot_owner`. -/
def guidEmpty : Nat := 0

/-- `MAX_NR_LOOT_ITEMS` (world-data loot.rs:25; loot.rs:82). -/
def maxNrLootItems : Nat := 16

/-- `MAX_NR_QUEST_ITEMS` (world-data loot.rs:27). -/
def maxNrQuestItems : Nat := 32

/-- `ITEM_FLAG_PARTY_LOOT` (world-data loot.rs:29): the
prototype flag bit that makes a generated item free-for-all. -/
def itemFlagPartyLoot : Nat := 0x0000_0001

/-- `ITEM_EXTRA_IGNORE_QUEST_STATUS` (loot.rs:137). -/
def itemExtraIgnoreQuestStatus : Nat := 0x02

/-- `LOOT_ROLL_TIMEOUT` (loot.rs:4900), one minute in ms;
C++ `Group.cpp:67`. -/
def lootRollTimeoutMs : Nat := 60000

/-- Alliance team id (`player_team_id`, scripts.rs:99);
C++ `TEAM_ALLIANCE` 469. Team `0` is crossfaction/none. -/
def teamAlliance : Nat := 469

/-- Horde team id (scripts.rs:101); C++ `TEAM_HORDE` 67. -/
def teamHorde : Nat := 67

/-- `SKINNING_FOR_OTHERS_MS` (loot.rs:113): the tapper-only
skinning head-start after a full loot. -/
def skinningForOthersMs : Nat := 5000

/-- Partial-loot chest cooldown in unix seconds
(loot.rs:80, `5 * MINUTE`). -/
def chestPartialCooldownSecs : Nat := 300

/-- Group loot method byte `FREE_FOR_ALL` (player.rs:450-457;
C++ `LootMethod`). The method stays a `Nat` byte across the
seam because Rust's fallthrough arms differ per call site
(`loot_permission` sends unknowns to GROUP, the roll start
fires only on exactly 3 or 4). -/
def methodFreeForAll : Nat := 0

/-- Method byte `ROUND_ROBIN`. -/
def methodRoundRobin : Nat := 1

/-- Method byte `MASTER_LOOT`. -/
def methodMasterLoot : Nat := 2

/-- Method byte `GROUP_LOOT` (the player default,
player.rs:819). -/
def methodGroupLoot : Nat := 3

/-- Method byte `NEED_BEFORE_GREED`. -/
def methodNeedBeforeGreed : Nat := 4

/-- Permission ladder (`LootPermission`, loot.rs:183-190;
C++ `PermissionTypes`). -/
inductive Permission where
  | allPerm
  | groupPerm
  | masterPerm
  | roundRobinPerm
  | ownerPerm
  | nonePerm
deriving DecidableEq

/-- Wire slot type `ALLOW_LOOT` (loot.rs:174). Slot types
stay `Nat` because the view compares against the HIDDEN
sentinel with `>=` (loot.rs:1898). -/
def slotAllowLoot : Nat := 0

/-- Wire slot type `ROLL_ONGOING` (loot.rs:175). -/
def slotRollOngoing : Nat := 1

/-- Wire slot type `MASTER` (loot.rs:176). -/
def slotMaster : Nat := 2

/-- `MAX_LOOT_SLOT_TYPE` hide-slot sentinel (loot.rs:178). -/
def slotHidden : Nat := 5

/-- Roll vote byte: pass (loot.rs:257-258; C++ `RollVote`). -/
def votePass : Nat := 0

/-- Roll vote byte: need. -/
def voteNeed : Nat := 1

/-- Roll vote byte: greed. -/
def voteGreed : Nat := 2

/-- Roll vote byte: not emitted yet (`ROLL_NOT_EMITED_YET`). -/
def voteNotEmitted : Nat := 3

/-- Creature window kinds (`CreatureLootKind`, loot.rs:194-198). -/
inductive CreatureKind where
  | corpse
  | pickpocket
  | skinning
deriving DecidableEq

/-- Which per-player list a resolved take slot belongs to
(`SlotKind`, loot.rs:4904-4913), with the stored index for the
three marked kinds. -/
inductive SlotKind where
  | quest (index : Nat)
  | ffa (index : Nat)
  | cond (index : Nat)
  | plain
deriving DecidableEq

/-- Floor of a rational as a `Nat`: the Rust `f32 as u32`
truncating cast on money products. Truncate-toward-zero and
floor agree after `Int.toNat` (negatives saturate to `0`),
as in `AzerothSpec.Xp.truncToNat`. -/
def truncRatToNat (q : Rat) : Nat :=
  (q.num / (q.den : Int)).toNat

/-- First-match association lookup by `Nat` key. -/
def lookupNat {α : Type} : List (Nat × α) → Nat → Option α
  | [], _ => none
  | (k, v) :: rest, key => if k = key then some v else lookupNat rest key

/-- `Nat` list membership (Rust `contains` / set membership;
viewers and allowed sets are duplicate-free in Rust, so the
list form agrees wherever Rust inserts each guid once). -/
def memNat (x : Nat) : List Nat → Bool
  | [] => false
  | y :: rest => x = y || memNat x rest

/-- Insert when absent (Rust `HashSet::insert` for
`players_looting`). -/
def insertNat (x : Nat) (l : List Nat) : List Nat :=
  if memNat x l then l else x :: l

/-- Remove every occurrence (Rust `HashSet::remove` /
`retain`). -/
def removeNat (x : Nat) (l : List Nat) : List Nat :=
  l.filter (fun y => y != x)

/-- Indexed read with a default (Rust `get` + fallback arms;
out-of-range reads only occur outside the modeled scope). -/
def nthD {α : Type} : List α → Nat → α → α
  | [], _, d => d
  | a :: _, 0, _ => a
  | _ :: rest, n + 1, d => nthD rest n d

/-- Indexed element transform; out-of-range is the identity,
matching Rust's `get_mut` miss arms. -/
def modifyAt {α : Type} (f : α → α) : List α → Nat → List α
  | [], _ => []
  | a :: rest, 0 => f a :: rest
  | a :: rest, n + 1 => a :: modifyAt f rest n

/-- One `*_loot_template` row (`LootStoreItem`,
world-data loot.rs:33-44). `chance` is the always-positive
percent (the DB sign bit is `needsQuest`); `mincountOrRef`
is a min count when positive and `-referenced template id`
when negative. -/
structure StoreItem where
  itemid : Nat
  chance : Rat
  mincountOrRef : Int
  group : Nat
  needsQuest : Bool
  maxcount : Nat
  conditionId : Nat
deriving DecidableEq

/-- The item-prototype fields the loot paths read
(`ItemPrototype`): quality for rate multipliers and the
under-threshold test, `flags` for the party-loot bit,
`startQuest`/`extraFlags` for `AllowedForPlayer`. -/
structure Proto where
  itemid : Nat
  quality : Nat
  flags : Nat
  startQuest : Nat
  extraFlags : Nat
deriving DecidableEq

/-- Prototype lookup by item id (Rust `prototypes.get`).
First match wins. -/
def lookupProto : List Proto → Nat → Option Proto
  | [], _ => none
  | p :: rest, itemid =>
      if p.itemid = itemid then some p else lookupProto rest itemid

/-- `Rate.Drop.*` multipliers (`LootRates`, world-data
loot.rs:185-190): per-quality `0..=6`, referenced, money.
All default to `1` in Rust. -/
structure Rates where
  byQuality : List Rat
  referenced : Rat
  money : Rat
deriving DecidableEq

/-- Quality rate read (loot.rs world-data :347-351):
missing slot falls back to `1`. -/
def rateForQuality (rates : Rates) (quality : Nat) : Rat :=
  nthD rates.byQuality quality 1

/-- One rolled item before slotting (`GeneratedLootItem`,
world-data loot.rs:49-55). -/
structure GeneratedItem where
  itemid : Nat
  count : Nat
  conditionId : Nat
  needsQuest : Bool
  freeforall : Bool
deriving DecidableEq

/-- Generation output split (`GeneratedLoot`, world-data
loot.rs:292-296): plain items, quest items, and the
has-FFA-quest-items flag. -/
structure Generated where
  items : List GeneratedItem
  questItems : List GeneratedItem
  hasFfaQuestItems : Bool
deriving DecidableEq

/-- The empty generation (`GeneratedLoot::default`). -/
def generatedEmpty : Generated :=
  { items := [], questItems := [], hasFfaQuestItems := false }

/-- One generated slot at runtime (`LootSlotItem`,
loot.rs:212-223). `lootOwner` is `guidEmpty` when unset. -/
structure SlotItem where
  itemid : Nat
  count : Nat
  conditionId : Nat
  needsQuest : Bool
  freeforall : Bool
  isLooted : Bool
  isBlocked : Bool
  isCounted : Bool
  isUnderthreshold : Bool
  lootOwner : Nat
deriving DecidableEq

/-- Fresh slot from a generated item (`From<GeneratedLootItem>`,
loot.rs:225-240): every runtime flag false, no owner. -/
def slotOfGenerated (g : GeneratedItem) : SlotItem :=
  { itemid := g.itemid, count := g.count, conditionId := g.conditionId,
    needsQuest := g.needsQuest, freeforall := g.freeforall,
    isLooted := false, isBlocked := false, isCounted := false,
    isUnderthreshold := false, lootOwner := guidEmpty }

/-- Per-player quest/FFA/conditional mark (`LootQuestMark`,
loot.rs:244-247). -/
structure QuestMark where
  index : Nat
  isLooted : Bool
deriving DecidableEq

/-- Sorted-insert one voter key (Rust `BTreeMap` order,
loot.rs:259). Re-inserting a key keeps its position. -/
def insertVoter (low : Nat) : List (Nat × Nat) → List (Nat × Nat)
  | [] => [(low, voteNotEmitted)]
  | (k, v) :: rest =>
      if low < k then (low, voteNotEmitted) :: (k, v) :: rest
      else if low = k then (k, v) :: rest
      else (k, v) :: insertVoter low rest

/-- Fresh vote table for a voter set: every voter starts at
`voteNotEmitted`, keys ascending (loot.rs:4632 collects into
the `BTreeMap`). EXC-LOT-3 (roll order/ties): C++ iterates
its vote map in hash order, so tie outcomes there are
nondeterministic; Rust's `BTreeMap` fixes ascending-low
order. Modeled as-is; the lowest low wins ties in
`LootRolls`. -/
def mkVotes (voters : List Nat) : List (Nat × Nat) :=
  voters.foldl (fun acc low => insertVoter low acc) []

/-- Recorded vote for a voter, when the voter is in the roll. -/
def voteOf (votes : List (Nat × Nat)) (low : Nat) : Option Nat :=
  lookupNat votes low

/-- Overwrite one vote in place, preserving order (Rust
`votes.insert`, loot.rs:4812). Absent keys stay absent. -/
def setVote (low choice : Nat) : List (Nat × Nat) → List (Nat × Nat)
  | [] => []
  | (k, v) :: rest =>
      if k = low then (k, choice) :: rest
      else (k, v) :: setVote low choice rest

/-- One in-flight group roll (`LootRoll`, loot.rs:253-264).
`votes` is key-sorted (see `mkVotes`); totals count recorded
votes per class. -/
structure RollState where
  itemSlot : Nat
  itemid : Nat
  count : Nat
  votes : List (Nat × Nat)
  totalNeed : Nat
  totalGreed : Nat
  totalPass : Nat
  deadlineMs : Nat
deriving DecidableEq

/-- Corpse loot state (`LootState`, loot.rs:269-292; C++
`Loot`). Per-player mark maps are association lists keyed by
player id; key presence itself means the dependent fill ran
(loot.rs:1628). -/
structure LootState where
  personal : Bool
  items : List SlotItem
  questItems : List SlotItem
  gold : Nat
  unlootedCount : Nat
  team : Nat
  roundRobinPlayer : Nat
  playersLooting : List Nat
  allowedLooters : List Nat
  hasFfaQuestItems : Bool
  lootId : Nat
  bodyProcessed : Bool
  lootForSkin : Bool
  rolls : List RollState
  playerQuestItems : List (Nat × List QuestMark)
  playerFfaItems : List (Nat × List QuestMark)
  playerCondItems : List (Nat × List QuestMark)
deriving DecidableEq

/-- Default loot state (`LootState::default`): `personal`
false, everything empty or zero. Rust's `clear` instead
forces `personal` true (see `clearLoot`). -/
def lootStateDefault : LootState :=
  { personal := false, items := [], questItems := [], gold := 0,
    unlootedCount := 0, team := 0, roundRobinPlayer := 0,
    playersLooting := [], allowedLooters := [],
    hasFfaQuestItems := false, lootId := 0, bodyProcessed := false,
    lootForSkin := false, rolls := [], playerQuestItems := [],
    playerFfaItems := [], playerCondItems := [] }

/-- `is_looted` (loot.rs:297-299): no gold and nothing
counted unlooted. Per-player marks alone do not keep a
corpse unlooted once the counter drains. -/
def isLooted (s : LootState) : Bool :=
  s.gold = 0 && s.unlootedCount = 0

/-- `is_empty_loot` (loot.rs:352-354): no plain or quest
items at all (taken or not) and no gold. Unlike `isLooted`,
the counter does not enter. -/
def isEmptyLoot (s : LootState) : Bool :=
  s.items.isEmpty && s.questItems.isEmpty && s.gold = 0

/-- `IsAllowedLooter(guid, false)` (loot.rs:303-305): plain
allowed-list membership.
EXC-LOT-8 (personal arm shadowed): C++ `IsAllowedLooter`
with its default `doPersonalCheck = true` allows everyone
on personal loot (`LootMgr.cpp:539-542`; bones set
`m_personal` so "everyone can loot the corpse",
`Player.cpp:7859`). Rust only ever takes the `false` form,
so the personal allow-all arm never fires. Modeled as-is:
`personal` is not consulted here.
EXC-LOT-14 (play-time absent): no played-time condition
exists anywhere on the Rust loot-rights path; membership is
the whole test. Modeled as-is. -/
def isAllowedLooter (s : LootState) (guid : Nat) : Bool :=
  memNat guid s.allowedLooters

/-- `hasOverThresholdItem` (loot.rs:357-361): some plain
slot is unlooted, at/over threshold, and not free-for-all. -/
def hasOverThresholdItem (s : LootState) : Bool :=
  s.items.any (fun i => !i.isLooted && !i.isUnderthreshold && !i.freeforall)

/-- Any unlooted mark in a per-player list. -/
def anyMarkUnlooted (marks : List QuestMark) : Bool :=
  marks.any (fun q => !q.isLooted)

/-- `hasItemFor` (loot.rs:365-373): any unlooted
quest/FFA/conditional mark for the player.
EXC-LOT-7 (has_item_for marks-only, JEF-359): C++
`hasItemFor` checks the mark AND that the underlying item
is still present/unlooted (`LootMgr.cpp:1027-1069`); Rust
checks marks only, so a stale mark keeps the LOOTABLE
dynflag lit for that viewer. Modeled as-is. -/
def hasItemFor (s : LootState) (player : Nat) : Bool :=
  (lookupNat s.playerQuestItems player).any anyMarkUnlooted
    || (lookupNat s.playerFfaItems player).any anyMarkUnlooted
    || (lookupNat s.playerCondItems player).any anyMarkUnlooted

/-- `clear` (loot.rs:313-327): full content wipe that keeps
the entry alive (the entry is the `lootForBody` marker).
Rolls, `lootId`, `bodyProcessed`, and `lootForSkin` survive:
Rust's `clear` never owned them. `personal` is forced true. -/
def clearLoot (s : LootState) : LootState :=
  { s with
    playerQuestItems := [], questItems := [], playerFfaItems := [],
    playerCondItems := [], playersLooting := [], items := [],
    gold := 0, unlootedCount := 0, roundRobinPlayer := 0,
    allowedLooters := [], personal := true, team := 0,
    hasFfaQuestItems := false }

/-- `leave_only_quest_items` (loot.rs:335-346): the
pickpocket stale-viewer strip. Quest items and their
per-player marks survive; team also survives here (unlike
`clearLoot`). -/
def leaveOnlyQuestItems (s : LootState) : LootState :=
  { s with
    playerFfaItems := [], playerCondItems := [],
    playersLooting := [], items := [], gold := 0,
    unlootedCount := 0, roundRobinPlayer := 0,
    allowedLooters := [], personal := true,
    hasFfaQuestItems := false }

/-- Tap record (`LootTap`, loot.rs:381-384): the loot
recipient (possibly a pet guid) and its group at tap time. -/
structure Tap where
  recipient : Nat
  groupId : Option Nat
deriving DecidableEq

/-- A world position for the pinned distance formulas
(P-LOT-32), exact rationals (Rust `f32` positions). -/
structure Pos where
  x : Rat
  y : Rat
  z : Rat
deriving DecidableEq

end AzerothSpec.LootCore
