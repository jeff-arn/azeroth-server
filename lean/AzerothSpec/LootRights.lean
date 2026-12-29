/-
Loot rights — Lean 4 model (loot seam JEF-326, slice JEF-351).

Predicates over extraction-layer inputs: who tapped a
creature, who the loot recipient is, who may see the corpse
as lootable, which permission a window opens with, and
whether a concrete slot item is allowed for a concrete
player. Pins P-LOT-1, P-LOT-2, P-LOT-4, P-LOT-8, P-LOT-29,
P-LOT-30, P-LOT-32, P-LOT-33 in `agent-docs/spec-mapping.md` (the body-fill
half of P-LOT-3 lives in `LootWindow`; its looter resolution
is here).

Everything the map would look up in live registries arrives
as data (U3): on-map players as `PlayerProbe` rows, guid
kind facts and pet/summon ownership as tables in `GuidCtx`,
quest rows and held counts as lists, full condition
evaluation as one `Bool` per call. Script-hook loot arms
(`CanBeLooted`, script permission hooks) have no Rust
surface (recorded deviation at loot.rs:12-19) and no input
here.

Rust sources: `vmangos-rs/crates/mangos-map/src/loot.rs`,
`xp.rs:264-284` (reward distance), `scripts.rs:763-774`
(team ids in `LootCore`). C++ oracle: `Objects/Unit.cpp`,
`Objects/Creature.cpp`, `Objects/Player.cpp`,
`Objects/Object.cpp`, `Loot/LootMgr.cpp`, `Group/Group.h`.
-/

import AzerothSpec.LootCore

namespace AzerothSpec.LootRights

open AzerothSpec.LootCore

/-- The on-map player fields the rights paths read
(`players` entry mirror, player.rs:450-457): live group,
group loot method byte, threshold quality, master-looter
low. Presence in a probe list means on this map. -/
structure PlayerProbe where
  guid : Nat
  groupId : Option Nat
  lootMethod : Nat
  lootThreshold : Nat
  lootMasterLow : Nat
deriving DecidableEq

/-- On-map player lookup (Rust `players.get`). -/
def lookupPlayer : List PlayerProbe → Nat → Option PlayerProbe
  | [], _ => none
  | p :: rest, guid =>
      if p.guid = guid then some p else lookupPlayer rest guid

/-- Guid-kind and ownership facts (extraction inputs):
which guids are player-typed (`ObjectGuid::is_player`,
true even offline), pet -> owner, summon -> summoner, and
the on-map player rows. -/
structure GuidCtx where
  playerTypes : List Nat
  petOwners : List (Nat × Nat)
  summoners : List (Nat × Nat)
  players : List PlayerProbe
deriving DecidableEq

/-- Player-type guid test (`is_player`). -/
def isPlayerType (ctx : GuidCtx) (g : Nat) : Bool :=
  memNat g ctx.playerTypes

/-- Pet owner lookup (`pet_owner`). -/
def petOwnerOf (ctx : GuidCtx) (g : Nat) : Option Nat :=
  lookupNat ctx.petOwners g

/-- Pet test (`is_pet`): the guid is a registered pet. -/
def isPetGuid (ctx : GuidCtx) (g : Nat) : Bool :=
  (petOwnerOf ctx g).isSome

/-- On-map group of a player (Rust
`players.get(..).and_then(group_id)`). -/
def playerGroup (ctx : GuidCtx) (g : Nat) : Option Nat :=
  (lookupPlayer ctx.players g).bind (fun p => p.groupId)

/-- Player behind an attacker (loot.rs:390-401;
C++ `GetCharmerOrOwnerPlayerOrPlayerItself` subset): the
attacker itself when player-typed, else its pet owner when
player-typed, else its summoner when player-typed. -/
def affectingPlayer (ctx : GuidCtx) (attacker : Nat) : Option Nat :=
  if isPlayerType ctx attacker then some attacker
  else
    match petOwnerOf ctx attacker with
    | some owner => if isPlayerType ctx owner then some owner else none
    | none =>
        match lookupNat ctx.summoners attacker with
        | some summoner =>
            if isPlayerType ctx summoner then some summoner else none
        | none => none

/-- P-LOT-1 tap step (`SetLootRecipient` from damage,
loot.rs:408-446; C++ `Unit.cpp:773-794` +
`Creature.cpp:1485-1514`). Returns the tap state after one
damaging hit: non-creature victims and pet victims never
tap; a hit with no affecting player changes nothing; the
first tap wins except that a pet recipient is replaced
when its owner (or a member of the tap group) lands a
player hit. The stored recipient is the pet guid itself
when the tapping attacker is the affecting player's own
pet. -/
def tapStep (ctx : GuidCtx) (current : Option Tap)
    (victimIsCreature victimIsPet : Bool) (attacker : Nat) : Option Tap :=
  if !victimIsCreature || victimIsPet then current
  else
    match affectingPlayer ctx attacker with
    | none => current
    | some player =>
        let replace := match current with
          | none => true
          | some tap =>
              !isPlayerType ctx tap.recipient
                && isPlayerType ctx attacker
                && (petOwnerOf ctx tap.recipient = some player
                    || (tap.groupId.isSome
                        && playerGroup ctx player = tap.groupId))
        if !replace then current
        else
          let recipient :=
            if !isPlayerType ctx attacker && isPetGuid ctx attacker
                && petOwnerOf ctx attacker = some player then attacker
            else player
          some { recipient := recipient,
                 groupId := playerGroup ctx player }

/-- `IsTappedBy` (loot.rs:536-551): the recipient itself,
the owner of a pet recipient, or any member of the tap
group. The battleground-group arm has no Rust surface
(recorded deviation, loot.rs:543) and no arm here. -/
def isTappedBy (ctx : GuidCtx) (player : Nat) (tap : Tap) : Bool :=
  player = tap.recipient
    || (tap.recipient != guidEmpty
        && petOwnerOf ctx tap.recipient = some player)
    || (match tap.groupId with
        | none => false
        | some g => playerGroup ctx player = some g)

/-- P-LOT-2 recipient resolution (`GetLootRecipient` to an
on-map player, loot.rs:556-575; C++
`Creature.cpp:1456-1480`): the original recipient when
on-map and still in the tap group, else the first on-map
member of the tap group. Rust iterates its player hash map
for the fallback, so the fallback member is whichever the
map yields first; here it is the first matching probe row.
The definitions agree on membership, not on which member
an unordered map happens to yield. -/
def lootRecipientPlayer (ctx : GuidCtx) (tapOpt : Option Tap) : Option Nat :=
  match tapOpt with
  | none => none
  | some tap =>
      let recipientOk :=
        isPlayerType ctx tap.recipient
          && (lookupPlayer ctx.players tap.recipient).isSome
          && (match tap.groupId with
              | none => true
              | some g => playerGroup ctx tap.recipient = some g)
      if recipientOk then some tap.recipient
      else
        match tap.groupId with
        | none => none
        | some g =>
            (ctx.players.find? (fun p => p.groupId = some g)).map
              (fun p => p.guid)

/-- Kill-time body looter (`resolve_body_looter`,
loot.rs:768-792): the tap recipient when player-typed and
on-map (no still-grouped test and no group fallback here,
unlike `lootRecipientPlayer`); a pet-guid tap resolves to
nobody; otherwise the killer's affecting player. When no
tap existed and a looter is found, a tap is synthesized.
Returns the looter and the tap state after the call. -/
def resolveBodyLooter (ctx : GuidCtx) (tapOpt : Option Tap)
    (killer : Option Nat) : Option Nat × Option Tap :=
  let looter := match tapOpt with
    | some tap =>
        if isPlayerType ctx tap.recipient
            && (lookupPlayer ctx.players tap.recipient).isSome then
          some tap.recipient
        else if !isPlayerType ctx tap.recipient then none
        else killer.bind (affectingPlayer ctx)
    | none => killer.bind (affectingPlayer ctx)
  match tapOpt, looter with
  | none, some l =>
      (some l, some { recipient := l, groupId := playerGroup ctx l })
  | _, _ => (looter, tapOpt)

/-- P-LOT-4 lootable-at-death flag (loot.rs:821-823; C++
`Unit.cpp:1185-1187`): the stored LOOTABLE dynflag is set
from the template alone — a loot id or any gold range —
before generation gates run, so a corpse can show lootable
with no generated state behind it. -/
def setsLootableFlag (lootId goldMax : Nat) : Bool :=
  lootId != 0 || goldMax > 0

/-- Body generation gate (loot.rs:803-836): pets never
generate, disabled maps generate nothing (the flag above
is already set), and generation needs a resolved looter. -/
def bodyLootGenerated (victimIsPet mapDisabled : Bool)
    (looter : Option Nat) : Bool :=
  !victimIsPet && !mapDisabled && looter.isSome

/-- P-LOT-29 may-loot (`is_allowed_to_loot`, loot.rs:580-624;
C++ `Player::IsAllowedToLoot`, `Player.cpp:15144-15200`):
the per-viewer dynflag gate, in Rust's order — dead victim,
state present and unlooted, was-there-at-the-kill allowed
list, tap present, viewer present; solo viewers must be
the tap recipient itself (a pet tap therefore never passes
here for its owner, but pet taps never generate loot);
grouped viewers follow the method arms. Method `2` with an
over-threshold item is always allowed and otherwise falls
into the round-robin arm. C++'s battleground-group
allow-all arm has no Rust counterpart (loot.rs has no BG
group test) and no arm here. -/
def isAllowedToLoot (victimAlive : Bool) (state : Option LootState)
    (tapOpt : Option Tap) (probe : Option PlayerProbe)
    (player : Nat) : Bool :=
  if victimAlive then false
  else
    match state with
    | none => false
    | some s =>
        if isLooted s then false
        else if !isAllowedLooter s player then false
        else
          match tapOpt, probe with
          | some tap, some p =>
              match p.groupId with
              | none => player = tap.recipient
              | some g =>
                  if tap.groupId != some g then false
                  else
                    let rrIsPlayer :=
                      s.roundRobinPlayer = 0 || s.roundRobinPlayer = player
                    if p.lootMethod = methodFreeForAll then true
                    else if p.lootMethod = methodMasterLoot
                        && hasOverThresholdItem s then true
                    else if p.lootMethod = methodRoundRobin
                        || p.lootMethod = methodMasterLoot then
                      rrIsPlayer || hasItemFor s player
                    else
                      rrIsPlayer || hasOverThresholdItem s
                        || hasItemFor s player
          | _, _ => false

/-- P-LOT-8 permission ladder (`loot_permission`,
loot.rs:693-730; C++ `Player.cpp:8005-8033`, enums at
`Group.h:64-70`): no tap or unknown viewer is NONE; solo
viewers are OWNER exactly when they resolve as the loot
recipient; grouped viewers in the tap group get ALL /
ROUND_ROBIN / MASTER / GROUP by method byte, with every
unknown byte landing on GROUP (Rust's `_` arm). Every
group viewer gets MASTER under master loot; who the master
looter is gets enforced at give time instead. -/
def lootPermission (ctx : GuidCtx) (tapOpt : Option Tap)
    (player : Nat) : Permission :=
  match tapOpt, lookupPlayer ctx.players player with
  | some tap, some probe =>
      match probe.groupId with
      | none =>
          if lootRecipientPlayer ctx tapOpt = some player then
            Permission.ownerPerm
          else Permission.nonePerm
      | some g =>
          if tap.groupId != some g then Permission.nonePerm
          else if probe.lootMethod = methodFreeForAll then Permission.allPerm
          else if probe.lootMethod = methodRoundRobin then
            Permission.roundRobinPerm
          else if probe.lootMethod = methodMasterLoot then
            Permission.masterPerm
          else Permission.groupPerm
  | _, _ => Permission.nonePerm

/-- One quest-status row (extraction input): quest id and
status byte; only status `3` (incomplete) counts
(loot.rs:636-637). -/
structure QuestStatusRow where
  quest : Nat
  status : Nat
deriving DecidableEq

/-- One quest template's loot-relevant fields: required
(item, count) pairs (Rust reads four fixed slots,
loot.rs:643-650) and repeatability. -/
structure QuestTemplate where
  quest : Nat
  reqItems : List (Nat × Nat)
  repeatable : Bool
deriving DecidableEq

/-- Quest template lookup by quest id. -/
def lookupQuest : List QuestTemplate → Nat → Option QuestTemplate
  | [], _ => none
  | t :: rest, quest =>
      if t.quest = quest then some t else lookupQuest rest quest

/-- `HasQuestForItem` (loot.rs:631-652): some incomplete
quest requires the item and the held count (extraction
table, absent = `0`) is below the required count. -/
def hasQuestForItem (rows : List QuestStatusRow)
    (templates : List QuestTemplate) (held : List (Nat × Nat))
    (itemId : Nat) : Bool :=
  rows.any (fun row =>
    row.status = 3
      && (lookupQuest templates row.quest).any (fun t =>
          t.reqItems.any (fun req =>
            req.1 = itemId
              && (lookupNat held itemId).getD 0 < req.2)))

/-- P-LOT-30 `AllowedForPlayer` (`loot_allowed_for_player`,
loot.rs:655-689; C++ `LootMgr.cpp:370-400`), in Rust's
order: a conditioned item needs the full condition result
(`conditionOk`, evaluated map-side per viewer — contrast
the generation-time team gate, EXC-LOT-12); unknown
prototypes refuse; quest items need `hasQuest`; a
quest-starting item refuses when its known, non-repeatable
quest already has a status, the item is not itself
quest-required, and the ignore-quest-status extra flag is
clear; an owner-locked item (roll-loser protection) allows
only its owner. -/
def allowedForPlayer (item : SlotItem) (player : Nat)
    (conditionOk : Bool) (proto : Option Proto)
    (startQuestKnown startQuestRepeatable questStatusNonzero : Bool)
    (hasQuest : Bool) : Bool :=
  if item.conditionId != 0 && !conditionOk then false
  else
    match proto with
    | none => false
    | some p =>
        if item.needsQuest && !hasQuest then false
        else if !item.needsQuest && p.startQuest != 0 && startQuestKnown
            && !startQuestRepeatable && questStatusNonzero && !hasQuest
            && p.extraFlags &&& itemExtraIgnoreQuestStatus = 0 then false
        else if item.lootOwner != guidEmpty then player = item.lootOwner
        else true

/-- Squared 2D distance (P-LOT-32 formulas are all
strict squared comparisons, so no root is taken). -/
def distSq2d (a b : Pos) : Rat :=
  (a.x - b.x) * (a.x - b.x) + (a.y - b.y) * (a.y - b.y)

/-- Squared 3D distance. -/
def distSq3d (a b : Pos) : Rat :=
  distSq2d a b + (a.z - b.z) * (a.z - b.z)

/-- P-LOT-32 per-endpoint melee floor
(`combat_reach_for_melee`, motion.rs:2713-2715;
C++ `GetCombatReach(true)`,
`Unit.cpp:10418-10422`): raw mirror reach floored
at 1.5. Exact `Rat` (the `f32`-as-`Rat`
convention; binary rounding is not modeled). -/
def flooredReach (raw : Rat) : Rat :=
  if raw < 3 / 2 then 3 / 2 else raw

/-- P-LOT-32 no-leeway reach composition
(`reach_between`, motion.rs:2743-2755; C++
`GetCombatReachToTarget` no-leeway arm,
`Unit.cpp:10426-10432`): floored owner reach +
victim term + base offset, floored at 5.0. The
victim term is 0 when the victim has no record
(absent guid; C++ `pVictim &&
pVictim->IsInWorld()`, `:10426`) and the floored
victim reach otherwise; the owner term floors
unconditionally. Victim presence is an explicit
input (every Rust caller passes present
endpoints, so the zeroing arm is
defensive-dead). The base offset reads 4/3 (the
`f32`-as-`Rat` convention: the 1.333_333_4 bit
pattern is not modeled bit-exactly). -/
def reachBetween (ownerRaw : Rat) (victimPresent : Bool)
    (victimRaw : Rat) : Rat :=
  let victim := if victimPresent then flooredReach victimRaw else 0
  let reach := flooredReach ownerRaw + victim + 4 / 3
  if reach < 5 then 5 else reach

/-- P-LOT-32 melee-leeway bonus (`leeway_bonus_range`,
motion.rs:2765-2782; C++ `GetLeewayBonusRange`
auto-attack arm, `Object.cpp:1752-1772`): 2.66 when a
player is involved and both endpoints are moving but
not walking (`IsMovingButNotWalking`,
`Object.h:649-653`); 0 otherwise (creature-vs-creature
pairs, stationary endpoints). The speed gate
(`:1754-1755`) is the ability arm only — this arm
checks flags alone. Each endpoint's moving predicate
enters as a plain input. Exact `Rat` (the
`f32`-as-`Rat` convention: the 2.66 bit pattern is
not modeled bit-exactly). -/
def leewayBonus (playerInvolved aMoving bMoving : Bool) : Rat :=
  if playerInvolved && aMoving && bMoving then 133 / 50 else 0

/-- P-LOT-32 with-leeway reach composition
(`reach_between_with_leeway`, motion.rs:2844-2846;
C++ `GetCombatReachToTarget` leeway arm,
`Unit.cpp:10437-10440`): the no-leeway composition
plus the auto-attack leeway bonus, added after the
5.0 floor. Only `can_reach_melee` reads this; loot,
attack-point, and chase-distance readers stay on
`reachBetween` (C++ `ignoreLeeway=true`,
`Player.cpp:15204`, `Unit.cpp:10348`,
`Unit.cpp:10999`). -/
def reachBetweenLeeway (ownerRaw : Rat) (victimPresent : Bool)
    (victimRaw : Rat) (playerInvolved aMoving bMoving : Bool) : Rat :=
  reachBetween ownerRaw victimPresent victimRaw
    + leewayBonus playerInvolved aMoving bMoving

/-- P-LOT-33 melee-leeway ability bonus (`leeway_bonus_range_ability`,
motion.rs:2814-2833; C++ `GetLeewayBonusRange` ability arm,
`Object.cpp:1752-1755`, plus the player-involved pairing `:1761-1772`):
2.66 when a player is involved and BOTH endpoints' XZ-flag speeds
strictly exceed 4.97 (`LEEWAY_MIN_MOVE_SPEED`, `ObjectDefines.h:56`,
motion.rs:75); 0 otherwise (creature-vs-creature pairs, slow or
stationary endpoints). Each endpoint's XZ speed enters as a plain
input — the flag-to-speed reader (`xz_flag_based_speed`,
motion.rs:2784-2812; C++ `Unit.cpp:7233-7260`) is Rust-probe-pinned,
not modeled. Exact `Rat` (the `f32`-as-`Rat` convention: the 4.97
and 2.66 bit patterns are not modeled bit-exactly). -/
def leewayBonusAbility (playerInvolved : Bool) (aSpeed bSpeed : Rat) : Rat :=
  if playerInvolved && aSpeed > 497 / 100 && bSpeed > 497 / 100 then 133 / 50 else 0

/-- P-LOT-33 with-leeway ability reach composition
(`reach_between_with_leeway_ability`, motion.rs:2866-2874;
C++ `GetCombatReachToTarget` with `ability=true`,
`Unit.cpp:10426-10440`): the no-leeway composition plus the
speed-gated ability bonus, added after the 5.0 floor. Only
`can_reach_melee_spell` reads this. -/
def reachBetweenLeewayAbility (ownerRaw : Rat) (victimPresent : Bool)
    (victimRaw : Rat) (playerInvolved : Bool) (aSpeed bSpeed : Rat) : Rat :=
  reachBetween ownerRaw victimPresent victimRaw
    + leewayBonusAbility playerInvolved aSpeed bSpeed

/-- P-LOT-32 loot range (`within_loot_range`,
loot.rs:735-745; C++ `Player.cpp:15202-15206`
(`GetMaxLootDistance` → no-leeway
`GetCombatReachToTarget`) + `Unit.cpp:10418-10435`
(per-endpoint 1.5 floor + sum + base offset + 5.0
floor, with the victim-absent zeroing of `:10426`
in `reachBetween`)): center 3D distance strictly
below the no-leeway combat reach. Missing positions refuse
in Rust; callers pass that as the surrounding verdict.
EXC-LOT-9 (ghost-corpse live-pos): both endpoints read the
live unit world position (`unit_position`), corpses
included — there is no separate corpse-object position on
this path. Modeled as-is: positions are plain inputs. -/
def withinLootRange (playerPos creaturePos : Pos) (reach : Rat) : Bool :=
  distSq3d playerPos creaturePos < reach * reach

/-- P-LOT-32 money-split band
(`within_loot_xp_dist_players`, loot.rs:753-768): raid
maps always share; otherwise the 2D center distance is
strictly below the configured group XP distance plus both
bounding radii (`ra`, `rb`; C++ `IsWithinDist` default
`SizeFactor::BoundingRadius`, `Object.cpp:1613`). -/
def withinLootXpDist (mapIsRaid : Bool) (maxDist : Rat)
    (ra rb : Rat) (a b : Pos) : Bool :=
  mapIsRaid || distSq2d a b < (maxDist + ra + rb) * (maxDist + ra + rb)

/-- P-LOT-32 reward distance (`at_group_reward_distance`,
xp.rs:268-293): instanceable raid maps (or corpse-raid
flagged victims on instanceable maps) always count;
worldboss victims widen the band by `150`; the comparison
is strict 2D center distance below the band plus both
bounding radii (`ra`, `rb`; C++ `Object.cpp:1613`).
`victimRank`/`staticFlags1` enter only through the two
flags. -/
def atGroupRewardDistance (mapInstanceable mapIsRaid
    corpseRaidFlag isWorldboss : Bool) (maxDist : Rat)
    (ra rb : Rat) (memberPos victimPos : Pos) : Bool :=
  if mapInstanceable && (mapIsRaid || corpseRaidFlag) then true
  else
    let dist := if isWorldboss then maxDist + 150 else maxDist
    distSq2d memberPos victimPos < (dist + ra + rb) * (dist + ra + rb)

/-- `IsSkinnableBy` (loot.rs:1099-1111): anyone once the
head-start deadline has passed (or was never set), else
only tappers. The skinning skill gates around this check
are out of scope with skill-ups. -/
def isSkinnableBy (ctx : GuidCtx) (tapOpt : Option Tap)
    (deadline : Option Nat) (nowMs player : Nat) : Bool :=
  match deadline with
  | some dl =>
      if nowMs >= dl then true
      else (match tapOpt with
            | some tap => isTappedBy ctx player tap
            | none => false)
  | none => true

/-- `CREATURE_TYPE_HUMANOID` (creature_template.rs:38). -/
def creatureTypeHumanoid : Nat := 7

/-- `CREATURE_TYPE_UNDEAD` (creature_template.rs:36). -/
def creatureTypeUndead : Nat := 6

/-- Pickpocket pockets test (`pickpocket_cast_error` core,
loot.rs:1151-1160): pockets need a pickpocket template id
or a humanoid/undead type. The rest of the cast gate
(target kind, owner, alive/range) stays in the cast seam. -/
def pickpocketHasPockets (pickpocketLootId creatureType : Nat) : Bool :=
  pickpocketLootId != 0 || creatureType = creatureTypeHumanoid
    || creatureType = creatureTypeUndead

end AzerothSpec.LootRights
