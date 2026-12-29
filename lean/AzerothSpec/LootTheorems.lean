import Mathlib.Tactic
import AzerothSpec.LootCore
import AzerothSpec.LootGen
import AzerothSpec.LootRights
import AzerothSpec.LootRolls
import AzerothSpec.LootWindow

/-!
Loot theorems (loot seam JEF-326, slice JEF-352) — proven
properties of the model in `AzerothSpec.LootCore`,
`AzerothSpec.LootGen`, `AzerothSpec.LootRights`,
`AzerothSpec.LootRolls`, and `AzerothSpec.LootWindow`
(reqs P-LOT-1..P-LOT-32, `agent-docs/spec-mapping.md`).

Every theorem here is about the Lean model only. No result
assumes anything about Rust or C++ code: fidelity of the model
to the Rust loot paths is established by the following
golden-trace slice, not by extra assumptions in this file.
The audit for every theorem below lives in
`AzerothSpec.LootAxiomAudit` (`#print axioms`).

Centerpieces, per the slice brief:

* Exactly-once award: a granted roll award, a plain take, a
  master give, and an item-container take each mark their
  slot looted, after which the same slot resolves to nothing
  (`award_then_slotResolve_none`, `take_then_slotResolve_none`,
  `masterGive_then_slotResolve_none`,
  `markItemSlotTaken_then_itemSlotIn_none`); the dependent
  fill runs at most once per player (`fillDependent_once`);
  money pays out once (`takeMoney_twice_pays_zero`).
* Rights never widen silently: every non-NONE permission and
  every positive may-loot verdict traces to explicit ladder
  inputs (the `lootPermission_*` arm characterizations and
  `isAllowedToLoot_true_*` necessary conditions), and
  `AllowedForPlayer` is monotone in its condition and quest
  inputs (`allowedForPlayer_mono_*`).
* Money floor split: the group split pays `gold / n` to each
  near member, the payouts sum to `n * (gold / n)`, and the
  remainder `gold % n` is destroyed
  (`takeMoney_group_sum`, `takeMoney_group_split_eq`).
* Vote machine: the earliest (lowest-low) maximal die wins,
  ties included (`pickWinner_*`); a single voter is a forced
  need win with no stored roll (`startOneRoll_single_*`);
  repeat votes change nothing (`castVote_dedup`); one due
  roll takes every roll on the corpse (`takeAllRolls_all`).

Named exceptions EXC-LOT-1..EXC-LOT-17 stay named at their
model definitions and are never closed here. Where a theorem
pins one — the vote dedup (EXC-LOT-2, fixed Rust side), the
lowest-low tie break (EXC-LOT-3), the NONE-take refusal
(EXC-LOT-1, fixed Rust side), the personal-arm shadow
(EXC-LOT-8) — it asserts the modeled side only and says so.
-/
namespace AzerothSpec.Loot

open AzerothSpec.LootCore
open AzerothSpec.LootGen
open AzerothSpec.LootRights
open AzerothSpec.LootRolls
open AzerothSpec.LootWindow

/-! ## Fixtures -/

/-- Fixture builder: a plain unlooted slot item. -/
def plainSlot (itemid : Nat) : SlotItem :=
  slotOfGenerated
    { itemid := itemid, count := 1, conditionId := 0,
      needsQuest := false, freeforall := false }

/-- Fixture builder: a free-for-all unlooted slot item. -/
def ffaSlot (itemid : Nat) : SlotItem :=
  { plainSlot itemid with freeforall := true }

/-- Fixture: a two-slot corpse state with gold, one counted
unlooted plain slot each, player 5 allowed and round-robin. -/
def corpseTwo : LootState :=
  { lootStateDefault with
    items := [plainSlot 100, plainSlot 200], gold := 101,
    unlootedCount := 2, roundRobinPlayer := 5,
    allowedLooters := [5, 9] }

/-- Fixture builder: a stored roll over the given votes and
totals. -/
def mkRoll (votes : List (Nat × Nat)) (need greed pass : Nat) :
    RollState :=
  { itemSlot := 0, itemid := 100, count := 1, votes := votes,
    totalNeed := need, totalGreed := greed, totalPass := pass,
    deadlineMs := 60000 }

/-- Fixture builder: an on-map player probe. -/
def mkProbe (guid : Nat) (groupId : Option Nat) (method : Nat) :
    PlayerProbe :=
  { guid := guid, groupId := groupId, lootMethod := method,
    lootThreshold := 2, lootMasterLow := 0 }

/-- Fixture builder: a guid context from rows. -/
def mkCtx (types : List Nat) (pets : List (Nat × Nat))
    (players : List PlayerProbe) : GuidCtx :=
  { playerTypes := types, petOwners := pets, summoners := [],
    players := players }

/-- Fixture builder: a template row. -/
def mkRow (itemid : Nat) (chance : Rat) (mincountOrRef : Int)
    (group : Nat) (needsQuest : Bool) : StoreItem :=
  { itemid := itemid, chance := chance,
    mincountOrRef := mincountOrRef, group := group,
    needsQuest := needsQuest, maxcount := 1, conditionId := 0 }

/-- Fixture: unit rates. -/
def unitRates : Rates :=
  { byQuality := [1, 1, 1, 1, 1, 1, 1], referenced := 1, money := 1 }

/-- Fixture builder: a generation context. -/
def mkGenCtx (protos : List Proto) (team : Nat)
    (condTeams : List (Nat × Nat)) : GenCtx :=
  { protos := protos, rates := unitRates, team := team,
    condTeams := condTeams }

/-! ## Recorded constants -/

/-- The capacity, timeout, method-byte, vote-byte, and team
constants every loot submodel reads. -/
theorem loot_constants :
    guidEmpty = 0 ∧ maxNrLootItems = 16 ∧ maxNrQuestItems = 32 ∧
      lootRollTimeoutMs = 60000 ∧ methodFreeForAll = 0 ∧
      methodRoundRobin = 1 ∧ methodMasterLoot = 2 ∧
      methodGroupLoot = 3 ∧ methodNeedBeforeGreed = 4 ∧
      votePass = 0 ∧ voteNeed = 1 ∧ voteGreed = 2 ∧
      voteNotEmitted = 3 ∧ teamAlliance = 469 ∧ teamHorde = 67 :=
  ⟨rfl, rfl, rfl, rfl, rfl, rfl, rfl, rfl, rfl, rfl, rfl, rfl, rfl,
   rfl, rfl⟩

/-- The valid vote bytes are exactly the three recorded
choices below `voteNotEmitted`. -/
theorem vote_bytes_distinct :
    votePass ≠ voteNeed ∧ votePass ≠ voteGreed ∧
      voteNeed ≠ voteGreed ∧ votePass < 3 ∧ voteNeed < 3 ∧
      voteGreed < 3 ∧ voteNotEmitted = 3 :=
  ⟨by decide, by decide, by decide, by decide, by decide, by decide,
   rfl⟩

/-! ## LootCore list helpers -/

/-- First-match lookup finds the head entry. -/
theorem lookupNat_head {α : Type} (k : Nat) (v : α)
    (rest : List (Nat × α)) : lookupNat ((k, v) :: rest) k = some v := by
  simp [lookupNat]

/-- First-match lookup skips a non-matching head entry. -/
theorem lookupNat_tail {α : Type} {k key : Nat} (v : α)
    (rest : List (Nat × α)) (h : k ≠ key) :
    lookupNat ((k, v) :: rest) key = lookupNat rest key := by
  simp [lookupNat, h]

/-- Lookup on the empty list misses. -/
theorem lookupNat_nil {α : Type} (key : Nat) :
    lookupNat ([] : List (Nat × α)) key = none := rfl

/-- A successful lookup's key is in the list. -/
theorem lookupNat_some_mem {α : Type} {l : List (Nat × α)} {k : Nat}
    {v : α} (h : lookupNat l k = some v) : (k, v) ∈ l := by
  induction l with
  | nil => simp [lookupNat] at h
  | cons hd tl ih =>
      simp only [lookupNat] at h
      by_cases hk : hd.1 = k
      · rw [ite_eq_left hk] at h
        simp only [Option.some.injEq] at h
        subst hk; subst h; exact List.mem_cons_self
      · rw [ite_eq_right hk] at h
        exact List.mem_cons_of_mem _ (ih h)

/-- Membership reads true at the head. -/
theorem memNat_head (x : Nat) (rest : List Nat) :
    memNat x (x :: rest) = true := by simp [memNat]

/-- Membership is exactly list membership. -/
theorem memNat_iff {x : Nat} {l : List Nat} :
    memNat x l = true ↔ x ∈ l := by
  induction l with
  | nil => simp [memNat]
  | cons y rest ih =>
      simp only [memNat, Bool.or_eq_true, decide_eq_true_eq,
        List.mem_cons]
      rw [ih]

/-- Membership survives appending on the right. -/
theorem memNat_append_left {x : Nat} {l : List Nat} (r : List Nat)
    (h : memNat x l = true) : memNat x (l ++ r) = true := by
  rw [memNat_iff] at h ⊢
  exact List.mem_append_left _ h

/-- Inserting makes the element a member. -/
theorem memNat_insertNat (x : Nat) (l : List Nat) :
    memNat x (insertNat x l) = true := by
  unfold insertNat
  by_cases h : memNat x l = true
  · simp [h]
  · simp [h, memNat]

/-- Insert is idempotent. -/
theorem insertNat_idem (x : Nat) (l : List Nat) :
    insertNat x (insertNat x l) = insertNat x l := by
  unfold insertNat
  by_cases h : memNat x l = true
  · simp [h]
  · simp [h, memNat]

/-- Removing deletes every occurrence. -/
theorem memNat_removeNat (x : Nat) (l : List Nat) :
    memNat x (removeNat x l) = false := by
  unfold removeNat
  rw [Bool.eq_false_iff, Ne, memNat_iff]
  intro h
  simp only [List.mem_filter] at h
  exact absurd h.2 (by simp)

/-- Indexed read at the head. -/
theorem nthD_zero {α : Type} (a : α) (rest : List α) (d : α) :
    nthD (a :: rest) 0 d = a := rfl

/-- Indexed read past the end is the default. -/
theorem nthD_past_end {α : Type} {l : List α} {n : Nat} (d : α)
    (h : l.length ≤ n) : nthD l n d = d := by
  induction l generalizing n with
  | nil => cases n <;> rfl
  | cons a rest ih =>
      cases n with
      | zero => simp at h
      | succ m =>
          simp only [nthD]
          exact ih (by simpa using h)

/-- `modifyAt` preserves length. -/
theorem modifyAt_length {α : Type} (f : α → α) (l : List α)
    (n : Nat) : (modifyAt f l n).length = l.length := by
  induction l generalizing n with
  | nil => rfl
  | cons a rest ih =>
      cases n with
      | zero => rfl
      | succ m => simp [modifyAt, ih]

/-- An in-range modified slot reads back transformed. -/
theorem nthD_modifyAt_self {α : Type} (f : α → α) (l : List α)
    (n : Nat) (d : α) (h : n < l.length) :
    nthD (modifyAt f l n) n d = f (nthD l n d) := by
  induction l generalizing n with
  | nil => simp at h
  | cons a rest ih =>
      cases n with
      | zero => rfl
      | succ m =>
          simp only [modifyAt, nthD]
          exact ih _ (by simpa using h)

/-- Every other slot reads back untouched by `modifyAt`. -/
theorem nthD_modifyAt_ne {α : Type} (f : α → α) (l : List α)
    (m n : Nat) (d : α) (h : m ≠ n) :
    nthD (modifyAt f l m) n d = nthD l n d := by
  induction l generalizing m n with
  | nil => cases n <;> rfl
  | cons a rest ih =>
      cases m with
      | zero =>
          cases n with
          | zero => exact absurd rfl h
          | succ k => rfl
      | succ m =>
          cases n with
          | zero => rfl
          | succ k =>
              simp only [modifyAt, nthD]
              exact ih _ _ (by omega)

/-- Out-of-range `modifyAt` is the identity. -/
theorem modifyAt_past_end {α : Type} (f : α → α) (l : List α)
    (n : Nat) (h : l.length ≤ n) : modifyAt f l n = l := by
  induction l generalizing n with
  | nil => cases n <;> rfl
  | cons a rest ih =>
      cases n with
      | zero => simp at h
      | succ m =>
          simp only [modifyAt]
          rw [ih _ (by simpa using h)]

/-! ## LootCore state predicates -/

/-- Truncation pins: integers survive, fractions floor toward
zero through `Int.toNat`, negatives saturate to `0`. -/
theorem truncRatToNat_pins :
    truncRatToNat (7 / 2 : Rat) = 3 ∧ truncRatToNat (5 : Rat) = 5 ∧
      truncRatToNat (-3 : Rat) = 0 ∧ truncRatToNat (1 / 3 : Rat) = 0 := by
  refine ⟨?_, ?_, ?_, ?_⟩ <;> norm_num [truncRatToNat]

/-- A fresh slot copies the generated fields and starts with
every runtime flag clear and no owner. -/
theorem slotOfGenerated_fields (g : GeneratedItem) :
    (slotOfGenerated g).itemid = g.itemid ∧
      (slotOfGenerated g).count = g.count ∧
      (slotOfGenerated g).isLooted = false ∧
      (slotOfGenerated g).isBlocked = false ∧
      (slotOfGenerated g).isCounted = false ∧
      (slotOfGenerated g).isUnderthreshold = false ∧
      (slotOfGenerated g).lootOwner = guidEmpty :=
  ⟨rfl, rfl, rfl, rfl, rfl, rfl, rfl⟩

/-- `isLooted` is exactly the two-part counter test. -/
theorem isLooted_iff (s : LootState) :
    isLooted s = true ↔ s.gold = 0 ∧ s.unlootedCount = 0 := by
  simp [isLooted]

/-- The default state is looted and empty. -/
theorem lootStateDefault_looted :
    isLooted lootStateDefault = true ∧
      isEmptyLoot lootStateDefault = true := by decide

/-- `isEmptyLoot` is the three-part emptiness test. -/
theorem isEmptyLoot_iff (s : LootState) :
    isEmptyLoot s = true ↔
      s.items = [] ∧ s.questItems = [] ∧ s.gold = 0 := by
  simp [isEmptyLoot, List.isEmpty_iff, and_assoc]

/-- Allowed-looter is plain membership; the `personal` flag
never enters (EXC-LOT-8, personal arm shadowed, modeled
side only). -/
theorem isAllowedLooter_iff (s : LootState) (g : Nat) :
    isAllowedLooter s g = true ↔ g ∈ s.allowedLooters := by
  simp [isAllowedLooter, memNat_iff]

/-- Flipping `personal` alone never changes allowed-looter:
rights do not widen through the personal flag (EXC-LOT-8). -/
theorem isAllowedLooter_personal_irrel (s : LootState) (g : Nat)
    (p : Bool) :
    isAllowedLooter { s with personal := p } g = isAllowedLooter s g :=
  rfl

/-- An over-threshold witness makes the test true. -/
theorem hasOverThresholdItem_of_mem {s : LootState} {i : SlotItem}
    (hmem : i ∈ s.items) (h1 : i.isLooted = false)
    (h2 : i.isUnderthreshold = false) (h3 : i.freeforall = false) :
    hasOverThresholdItem s = true := by
  simp only [hasOverThresholdItem, List.any_eq_true]
  exact ⟨i, hmem, by simp [h1, h2, h3]⟩

/-- With no plain items nothing is over threshold. -/
theorem hasOverThresholdItem_nil (s : LootState) (h : s.items = []) :
    hasOverThresholdItem s = false := by simp [hasOverThresholdItem, h]

/-- `hasItemFor` needs an unlooted mark in some list; with no
mark lists at all it is false. -/
theorem hasItemFor_no_marks (p : Nat) :
    hasItemFor lootStateDefault p = false := by
  simp [hasItemFor, lootStateDefault, lookupNat]

/-- An unlooted quest mark makes `hasItemFor` true
(marks-only test, EXC-LOT-7 modeled side). -/
theorem hasItemFor_of_quest_mark (s : LootState) (p : Nat)
    (idx : Nat)
    (h : lookupNat s.playerQuestItems p =
      some [{ index := idx, isLooted := false }]) :
    hasItemFor s p = true := by
  simp [hasItemFor, h, anyMarkUnlooted]

/-- `clearLoot` drains gold, counter, items, and viewers and
forces `personal`, so the cleared state reads looted. -/
theorem clearLoot_fields (s : LootState) :
    (clearLoot s).gold = 0 ∧ (clearLoot s).unlootedCount = 0 ∧
      (clearLoot s).items = [] ∧ (clearLoot s).questItems = [] ∧
      (clearLoot s).playersLooting = [] ∧
      (clearLoot s).allowedLooters = [] ∧
      (clearLoot s).personal = true ∧ isLooted (clearLoot s) = true :=
  ⟨rfl, rfl, rfl, rfl, rfl, rfl, rfl, rfl⟩

/-- Rolls survive `clearLoot` (Rust's clear never owned them). -/
theorem clearLoot_rolls (s : LootState) :
    (clearLoot s).rolls = s.rolls := rfl

/-- Clearing twice is clearing once. -/
theorem clearLoot_idem (s : LootState) :
    clearLoot (clearLoot s) = clearLoot s := by
  simp [clearLoot]

/-- `leaveOnlyQuestItems` keeps quest items and team while
draining plain items and gold. -/
theorem leaveOnlyQuestItems_fields (s : LootState) :
    (leaveOnlyQuestItems s).questItems = s.questItems ∧
      (leaveOnlyQuestItems s).team = s.team ∧
      (leaveOnlyQuestItems s).items = [] ∧
      (leaveOnlyQuestItems s).gold = 0 ∧
      (leaveOnlyQuestItems s).personal = true :=
  ⟨rfl, rfl, rfl, rfl, rfl⟩

/-! ## Vote tables (`insertVoter`, `mkVotes`, `setVote`) -/

/-- Inserting a voter puts the key in the table. -/
theorem voteOf_insertVoter_self (low : Nat)
    (votes : List (Nat × Nat)) :
    (voteOf (insertVoter low votes) low).isSome = true := by
  induction votes with
  | nil => simp [insertVoter, voteOf, lookupNat]
  | cons hd tl ih =>
      simp only [insertVoter]
      by_cases hlt : low < hd.1
      · rw [ite_eq_left hlt]; simp [voteOf, lookupNat]
      · rw [ite_eq_right hlt]
        by_cases heq : low = hd.1
        · rw [ite_eq_left heq]; simp [voteOf, lookupNat, heq]
        · rw [ite_eq_right heq]
          simp only [voteOf, lookupNat]
          rw [ite_eq_right (fun h => heq h.symm)]
          exact ih

/-- A fresh insert records `voteNotEmitted` on the empty
table. -/
theorem insertVoter_nil (low : Nat) :
    insertVoter low [] = [(low, voteNotEmitted)] := rfl

/-- Re-inserting a present key keeps the table (dedup at
insert). -/
theorem insertVoter_present (k v : Nat) (rest : List (Nat × Nat)) :
    insertVoter k ((k, v) :: rest) = (k, v) :: rest := by
  simp [insertVoter]

/-- Rows of an inserted table are old rows or the inserted
row itself. -/
theorem insertVoter_mem {x k v : Nat} {votes : List (Nat × Nat)}
    (h : (k, v) ∈ insertVoter x votes) :
    (k, v) ∈ votes ∨ (k, v) = (x, voteNotEmitted) := by
  induction votes with
  | nil =>
      simp only [insertVoter, List.mem_singleton, Prod.mk.injEq] at h
      exact Or.inr (Prod.ext h.1 h.2)
  | cons hd tl ih =>
      simp only [insertVoter] at h
      by_cases hlt : x < hd.1
      · rw [ite_eq_left hlt] at h
        rcases List.mem_cons.mp h with he | hm
        · exact Or.inr he
        · exact Or.inl hm
      · rw [ite_eq_right hlt] at h
        by_cases heq : x = hd.1
        · rw [ite_eq_left heq] at h; exact Or.inl h
        · rw [ite_eq_right heq] at h
          rcases List.mem_cons.mp h with he | hm
          · rw [he]; exact Or.inl List.mem_cons_self
          · rcases ih hm with h1 | h2
            · exact Or.inl (List.mem_cons_of_mem _ h1)
            · exact Or.inr h2

/-- Inserting a different key never changes a lookup. -/
theorem voteOf_insertVoter_ne {x low : Nat}
    (votes : List (Nat × Nat)) (h : x ≠ low) :
    voteOf (insertVoter x votes) low = voteOf votes low := by
  induction votes with
  | nil => simp [insertVoter, voteOf, lookupNat, h]
  | cons hd tl ih =>
      obtain ⟨a, b⟩ := hd
      by_cases hlt : x < a
      · have hi : insertVoter x ((a, b) :: tl) =
            (x, voteNotEmitted) :: (a, b) :: tl := by
          simp [insertVoter, hlt]
        rw [hi]; simp [voteOf, lookupNat, h]
      · by_cases heq : x = a
        · have hi : insertVoter x ((a, b) :: tl) = (a, b) :: tl := by
            simp [insertVoter, heq]
          rw [hi]
        · have hi : insertVoter x ((a, b) :: tl) =
              (a, b) :: insertVoter x tl := by
            simp [insertVoter, hlt, heq]
          rw [hi]
          by_cases hk : a = low
          · simp [voteOf, lookupNat, hk]
          · simp only [voteOf, lookupNat, hk, ↓reduceIte]
            exact ih

/-- Inserting into an all-un-emitted table reads un-emitted
at the inserted key (the fresh-table invariant `mkVotes`
maintains). -/
theorem voteOf_insertVoter_self_of_all (low : Nat)
    (votes : List (Nat × Nat))
    (hall : ∀ k v, (k, v) ∈ votes → v = voteNotEmitted) :
    voteOf (insertVoter low votes) low = some voteNotEmitted := by
  have hs := voteOf_insertVoter_self low votes
  rcases hv : voteOf (insertVoter low votes) low with _ | w
  · simp [hv] at hs
  · have hmem := lookupNat_some_mem hv
    rcases insertVoter_mem hmem with hold | hnew
    · rw [hall _ _ hold]
    · have : w = voteNotEmitted := congrArg Prod.snd hnew
      rw [this]

/-- `mkVotes` sorts ascending and dedups (pins; the
`BTreeMap` order behind EXC-LOT-3). -/
theorem mkVotes_pins :
    mkVotes [9, 5, 7] = [(5, voteNotEmitted), (7, voteNotEmitted),
      (9, voteNotEmitted)] ∧
    mkVotes [5, 5] = [(5, voteNotEmitted)] ∧
    mkVotes [] = [] ∧
    mkVotes [3] = [(3, voteNotEmitted)] := by decide

/-- Every key in a fresh vote table is a listed voter. -/
theorem mkVotes_key_mem {voters : List Nat} {k v : Nat}
    (h : (k, v) ∈ mkVotes voters) : k ∈ voters := by
  have hgen : ∀ (rest : List Nat) (acc : List (Nat × Nat)),
      (k, v) ∈ rest.foldl (fun a low => insertVoter low a) acc →
      (k, v) ∈ acc ∨ k ∈ rest := by
    intro rest
    induction rest with
    | nil => intro acc hh; exact Or.inl hh
    | cons low tail ih =>
        intro acc hh
        simp only [List.foldl_cons] at hh
        rcases ih _ hh with hacc | htail
        · rcases insertVoter_mem hacc with h1 | h2
          · exact Or.inl h1
          · have hk : k = low := congrArg Prod.fst h2
            exact Or.inr (hk ▸ List.mem_cons_self)
        · exact Or.inr (List.mem_cons_of_mem _ htail)
  rcases hgen voters [] (by simpa [mkVotes] using h) with h0 | h1
  · simp at h0
  · exact h1

/-- Every listed voter is in the fresh table, un-emitted. -/
theorem voteOf_mkVotes {voters : List Nat} {low : Nat}
    (h : low ∈ voters) :
    voteOf (mkVotes voters) low = some voteNotEmitted := by
  have hgen : ∀ (rest : List Nat) (acc : List (Nat × Nat)),
      (∀ k v, (k, v) ∈ acc → v = voteNotEmitted) →
      (low ∈ rest ∨ voteOf acc low = some voteNotEmitted) →
      voteOf (rest.foldl (fun a l => insertVoter l a) acc) low =
        some voteNotEmitted := by
    intro rest
    induction rest with
    | nil =>
        intro acc _ hm
        rcases hm with hnil | hacc
        · simp at hnil
        · exact hacc
    | cons x tail ih =>
        intro acc hall hm
        simp only [List.foldl_cons]
        have hall' : ∀ k v, (k, v) ∈ insertVoter x acc →
            v = voteNotEmitted := by
          intro k v hv
          rcases insertVoter_mem hv with hold | hnew
          · exact hall _ _ hold
          · exact congrArg Prod.snd hnew
        apply ih _ hall'
        rcases hm with hmem | hacc
        · rcases List.mem_cons.mp hmem with he | ht
          · right
            subst he
            exact voteOf_insertVoter_self_of_all _ _ hall
          · exact Or.inl ht
        · right
          by_cases hx : x = low
          · subst hx
            exact voteOf_insertVoter_self_of_all _ _ hall
          · rw [voteOf_insertVoter_ne _ hx]; exact hacc
  exact hgen voters [] (by simp) (Or.inl h)

/-- `setVote` records the choice for a present voter. -/
theorem setVote_present (k old choice : Nat)
    (rest : List (Nat × Nat)) :
    setVote k choice ((k, old) :: rest) = (k, choice) :: rest := by
  simp [setVote]

/-- `setVote` preserves table length. -/
theorem setVote_length (low choice : Nat)
    (votes : List (Nat × Nat)) :
    (setVote low choice votes).length = votes.length := by
  induction votes with
  | nil => rfl
  | cons hd tl ih =>
      by_cases hk : hd.1 = low <;> simp [setVote, hk, ih]

/-- `setVote` on an absent key is the identity. -/
theorem setVote_absent {low choice : Nat} {votes : List (Nat × Nat)}
    (h : voteOf votes low = none) :
    setVote low choice votes = votes := by
  induction votes with
  | nil => rfl
  | cons hd tl ih =>
      simp only [voteOf, lookupNat] at h
      by_cases hk : hd.1 = low
      · rw [ite_eq_left hk] at h; simp at h
      · rw [ite_eq_right hk] at h
        simp [setVote, hk, ih h]

/-- After `setVote`, the voter reads back the choice. -/
theorem voteOf_setVote {low choice : Nat} {votes : List (Nat × Nat)}
    (h : (voteOf votes low).isSome = true) :
    voteOf (setVote low choice votes) low = some choice := by
  induction votes with
  | nil => simp [voteOf, lookupNat] at h
  | cons hd tl ih =>
      simp only [voteOf, lookupNat] at h ⊢
      by_cases hk : hd.1 = low
      · simp [setVote, hk, lookupNat]
      · rw [ite_eq_right hk] at h
        have hrec := ih h
        simp only [setVote, hk, ↓reduceIte, lookupNat]
        exact hrec

/-! ## LootGen draws and chances (P-LOT-6) -/

/-- An exhausted chance stream draws `0` and stops shrinking. -/
theorem nextChance_exhausted (picks : List Nat) :
    nextChance ⟨[], picks⟩ = (0, ⟨[], picks⟩) := rfl

/-- A chance draw consumes exactly the head. -/
theorem nextChance_cons (c : Rat) (cs : List Rat) (picks : List Nat) :
    nextChance ⟨c :: cs, picks⟩ = (c, ⟨cs, picks⟩) := rfl

/-- An exhausted pick stream draws `0`. -/
theorem nextPick_exhausted (chances : List Rat) :
    nextPick ⟨chances, []⟩ = (0, ⟨chances, []⟩) := rfl

/-- Chances at or over `100` succeed without consuming a draw. -/
theorem rollChance_ge_100 (chance : Rat) (d : Draws)
    (h : chance ≥ 100) : rollChance chance d = (true, d) := by
  simp [rollChance, h]

/-- Below `100`, the draw strictly below the chance decides. -/
theorem rollChance_draw (chance draw : Rat) (cs : List Rat)
    (picks : List Nat) (h : ¬ chance ≥ 100) :
    rollChance chance ⟨draw :: cs, picks⟩ =
      (decide (draw < chance), ⟨cs, picks⟩) := by
  unfold rollChance
  rw [ite_eq_right h]
  simp only [nextChance]
  rfl

/-- Chance `0` never succeeds on an in-range draw (draws are
non-negative percents; the pin uses draw `0`). -/
theorem rollChance_zero_pin (cs : List Rat) (picks : List Nat) :
    rollChance 0 ⟨0 :: cs, picks⟩ = (false, ⟨cs, picks⟩) := by
  simp [rollChance, nextChance]

/-- Generation team gate: unconditional rows always pass. -/
theorem allowedForTeam_unconditional (ctx : GenCtx) (item : StoreItem)
    (h : item.conditionId = 0) : allowedForTeam ctx item = true := by
  simp [allowedForTeam, h]

/-- Unknown conditions fail the generation gate. -/
theorem allowedForTeam_unknown (ctx : GenCtx) (item : StoreItem)
    (h1 : item.conditionId ≠ 0)
    (h2 : lookupNat ctx.condTeams item.conditionId = none) :
    allowedForTeam ctx item = false := by
  simp [allowedForTeam, h1, h2]

/-- Known non-team conditions pass the generation gate
(EXC-LOT-12, narrowed gate, modeled side). -/
theorem allowedForTeam_nonteam (ctx : GenCtx) (item : StoreItem)
    (h1 : item.conditionId ≠ 0)
    (h2 : lookupNat ctx.condTeams item.conditionId = some 0) :
    allowedForTeam ctx item = true := by
  simp [allowedForTeam, h1, h2]

/-- Crossfaction team `0` passes every known condition. -/
theorem allowedForTeam_crossfaction (ctx : GenCtx) (item : StoreItem)
    (t : Nat) (h1 : item.conditionId ≠ 0) (hteam : ctx.team = 0)
    (h2 : lookupNat ctx.condTeams item.conditionId = some t) :
    allowedForTeam ctx item = true := by
  cases t <;> simp [allowedForTeam, h1, h2, hteam]

/-- A mismatched nonzero team fails a team condition. -/
theorem allowedForTeam_mismatch (ctx : GenCtx) (item : StoreItem)
    (t : Nat) (h1 : item.conditionId ≠ 0) (ht : t ≠ 0)
    (h2 : lookupNat ctx.condTeams item.conditionId = some t)
    (h3 : ctx.team ≠ 0) (h4 : ctx.team ≠ t) :
    allowedForTeam ctx item = false := by
  simp [allowedForTeam, h1, h2, h3, h4]

/-- Rows at or over `100` chance roll true draw-free at the
template level too. -/
theorem itemRoll_ge_100 (ctx : GenCtx) (item : StoreItem)
    (rate : Bool) (d : Draws) (h : item.chance ≥ 100) :
    itemRoll ctx item rate d = (true, d) := by
  simp [itemRoll, h]

/-- `addItem` counts clamp to `255`. -/
theorem addItem_count_clamped :
    (addItem (mkGenCtx [] 0 []) (mkRow 7 100 1 0 false) generatedEmpty
      ⟨[], [300]⟩).1.items.map (fun g => g.count) = [255] := by decide

/-- `addItem` appends one plain item under the cap. -/
theorem addItem_plain_pin :
    (addItem (mkGenCtx [] 0 []) (mkRow 7 100 1 0 false) generatedEmpty
      ⟨[], [2]⟩).1.items =
      [{ itemid := 7, count := 2, conditionId := 0, needsQuest := false,
         freeforall := false }] := by decide

/-- Quest rows land in the quest list under its cap. -/
theorem addItem_quest_pin :
    (addItem (mkGenCtx [] 0 []) (mkRow 7 100 1 0 true) generatedEmpty
      ⟨[], [2]⟩).1.questItems.length = 1 ∧
    (addItem (mkGenCtx [] 0 []) (mkRow 7 100 1 0 true) generatedEmpty
      ⟨[], [2]⟩).1.items = [] := by decide

/-- The party-loot prototype bit makes generated items
free-for-all, and a quest FFA row sets the has-FFA flag even
before the capacity test. -/
/- Fixture: a party-loot prototype for item 7. -/
def protoParty7 : Proto :=
  { itemid := 7, quality := 0, flags := 1, startQuest := 0,
    extraFlags := 0 }

theorem addItem_ffa_flag_pin :
    (addItem (mkGenCtx [protoParty7] 0 [])
      (mkRow 7 100 1 0 true) generatedEmpty ⟨[], [1]⟩).1.hasFfaQuestItems
        = true := by decide

/-- Chance-`0` rows join the equal-chanced list; others join
the explicit list. -/
theorem groupAddEntry_arms :
    (groupAddEntry groupEmpty (mkRow 1 0 1 0 false)).equalChanced.length
        = 1 ∧
    (groupAddEntry groupEmpty (mkRow 1 50 1 0 false)).explicitlyChanced.length
        = 1 ∧
    (groupAddEntry groupEmpty (mkRow 1 0 1 0 false)).hasConditionalEqual
        = false := by decide

/-- A conditioned equal row raises `hasConditionalEqual`. -/
theorem groupAddEntry_conditional :
    (groupAddEntry groupEmpty
      { mkRow 1 0 1 0 false with conditionId := 9 }).hasConditionalEqual
        = true := by decide

/-- Group `0` never resolves. -/
theorem groupAt_zero (t : Template) : groupAt t 0 = none := rfl

/-- The built template routes grouped plain rows to groups
and reference rows to entries. -/
theorem buildTemplate_routing :
    (buildTemplate [mkRow 1 50 1 1 false]).entries = [] ∧
    (buildTemplate [mkRow 1 50 1 1 false]).groups.length = 1 ∧
    (buildTemplate [mkRow 1 50 (-3) 1 false]).entries.length = 1 ∧
    (buildTemplate [mkRow 1 50 1 0 false]).entries.length = 1 := by
  refine ⟨by decide, ?_, by decide, by decide⟩
  have hpad : padGroups [] 1 = [groupEmpty] := by simp [padGroups]
  have h1 : buildTemplate [mkRow 1 50 1 1 false] =
      templateAddEntry templateEmpty (mkRow 1 50 1 1 false) := rfl
  rw [h1]
  simp only [templateAddEntry, mkRow, templateEmpty]
  simp [hpad, AzerothSpec.LootCore.modifyAt]

/-- Zero fuel finds no quest drop. -/
theorem hasQuestDrop_zero_fuel (refs : List (Nat × Template))
    (t : Template) (g : Nat) : hasQuestDrop refs 0 t g = false := by
  simp [hasQuestDrop]

/-- The explicit walk skips blocked rows without subtracting
(pin: the allowed row behind a blocked row still wins). -/
theorem explicitWalk_skips_blocked :
    explicitWalk (mkGenCtx [] 469 [(9, 67)]) 10
      [{ mkRow 1 50 1 0 false with conditionId := 9 },
       mkRow 2 50 1 0 false] = some (mkRow 2 50 1 0 false) := by
  norm_num [explicitWalk, allowedForTeam, mkGenCtx, mkRow, lookupNat]

/-- An empty group rolls nothing and consumes nothing. -/
theorem groupRoll_empty (ctx : GenCtx) (d : Draws) :
    groupRoll ctx groupEmpty d = (none, d) := by
  simp [groupRoll, groupEmpty]

/-- Zero fuel processes nothing. -/
theorem processTemplate_zero_fuel (ctx : GenCtx)
    (refs : List (Nat × Template)) (rate : Bool) (g : Nat)
    (t : Template) (d : Draws) (out : Generated) :
    processTemplate ctx refs rate g t 0 d out = (out, d) := by
  simp [processTemplate]

/-- A missing template generates nothing and draws nothing. -/
theorem generateLoot_missing (ctx : GenCtx)
    (refs : List (Nat × Template)) (rate : Bool) (lootId fuel : Nat)
    (d : Draws) :
    generateLoot ctx [] refs rate lootId fuel d = (none, d) := by
  simp [generateLoot, lookupNat]

/-- An empty template generates empty output. -/
theorem generateLoot_empty_template (d : Draws) :
    generateLoot (mkGenCtx [] 0 []) [(1, templateEmpty)] [] true 1 3 d =
      (some generatedEmpty, d) := by
  simp [generateLoot, lookupNat, processTemplate, templateEmpty]

/-! ## LootGen money (P-LOT-5; P-LOT-23/28 money halves) -/

/-- `max = 0` pays nothing and draws nothing. -/
theorem generateMoney_max_zero (rate : Rat) (mn : Nat) (d : Draws) :
    generateMoney rate mn 0 d = (0, d) := by simp [generateMoney]

/-- `max ≤ min` pays the truncated scaled max draw-free. -/
theorem generateMoney_max_le_min (d : Draws) :
    generateMoney 1 10 7 d = (7, d) ∧
    generateMoney 2 10 7 d = (14, d) := by
  refine ⟨?_, ?_⟩ <;> norm_num [generateMoney, truncRatToNat]

/-- Narrow spans draw once and truncate the scaled draw. -/
theorem generateMoney_narrow (cs : List Rat) (ps : List Nat) :
    generateMoney 1 10 20 ⟨cs, 15 :: ps⟩ = (15, ⟨cs, ps⟩) ∧
    generateMoney (1 / 2 : Rat) 10 20 ⟨cs, 15 :: ps⟩ =
      (7, ⟨cs, ps⟩) := by
  refine ⟨?_, ?_⟩ <;> norm_num [generateMoney, nextPick, truncRatToNat]

/-- Wide spans shift back by `* 256`, so low bits are zero. -/
theorem generateMoney_wide (cs : List Rat) (ps : List Nat) :
    generateMoney 1 0 40000 ⟨cs, 3 :: ps⟩ = (768, ⟨cs, ps⟩) := by
  norm_num [generateMoney, nextPick, truncRatToNat]

/-- The wide-band boundary: span `32699` is narrow, span
`32700` is wide. -/
theorem generateMoney_band_boundary (cs : List Rat) (ps : List Nat) :
    generateMoney 1 0 32699 ⟨cs, 5 :: ps⟩ = (5, ⟨cs, ps⟩) ∧
    generateMoney 1 0 32700 ⟨cs, 5 :: ps⟩ = (1280, ⟨cs, ps⟩) := by
  norm_num [generateMoney, nextPick, truncRatToNat]

/-- Pickpocket extra money draws twice, victim first. -/
theorem pickpocketExtraMoney_pin (cs : List Rat) (ps : List Nat) :
    pickpocketExtraMoney 1 ⟨cs, 3 :: 4 :: ps⟩ = (70, ⟨cs, ps⟩) := by
  norm_num [pickpocketExtraMoney, nextPick, truncRatToNat]

/-- No victim pays no insignia gold and draws nothing. -/
theorem insigniaGold_no_victim (rate factor : Rat) (d : Draws) :
    insigniaGold rate factor false d = (0, d) := by
  simp [insigniaGold]

/-- Insignia gold truncates the scaled draw. -/
theorem insigniaGold_pin (cs : List Rat) (ps : List Nat) :
    insigniaGold 1 1 true ⟨cs, 100 :: ps⟩ = (100, ⟨cs, ps⟩) := by
  norm_num [insigniaGold, nextPick, truncRatToNat]

/-! ## Rights: tap and recipient (P-LOT-1, P-LOT-2, P-LOT-4) -/

/-- A player-typed attacker affects itself. -/
theorem affectingPlayer_self (ctx : GuidCtx) (a : Nat)
    (h : isPlayerType ctx a = true) :
    affectingPlayer ctx a = some a := by simp [affectingPlayer, h]

/-- A pet attacker affects its player-typed owner. -/
theorem affectingPlayer_pet_owner :
    affectingPlayer (mkCtx [9] [(7, 9)] []) 7 = some 9 := by decide

/-- An attacker with no player behind it affects nobody. -/
theorem affectingPlayer_none_pin :
    affectingPlayer (mkCtx [] [] []) 7 = none := by decide

/-- Non-creature victims and pet victims never tap. -/
theorem tapStep_never (ctx : GuidCtx) (cur : Option Tap) (a : Nat) :
    tapStep ctx cur false true a = cur ∧
    tapStep ctx cur true true a = cur ∧
    tapStep ctx cur false false a = cur := by
  simp [tapStep]

/-- A hit with no affecting player changes nothing. -/
theorem tapStep_no_player (cur : Option Tap) :
    tapStep (mkCtx [] [] []) cur true false 7 = cur := by
  simp [tapStep, affectingPlayer, isPlayerType, petOwnerOf, mkCtx,
    memNat, lookupNat]

/-- The first player tap lands with the tapper's group. -/
theorem tapStep_first_pin :
    tapStep (mkCtx [5] [] [mkProbe 5 (some 3) 3]) none true false 5 =
      some { recipient := 5, groupId := some 3 } := by decide

/-- A later hit never replaces a player recipient (first tap
wins). -/
theorem tapStep_first_wins_pin :
    tapStep (mkCtx [5, 9] [] [mkProbe 5 none 3, mkProbe 9 none 3])
      (some { recipient := 5, groupId := none }) true false 9 =
      some { recipient := 5, groupId := none } := by decide

/-- A pet tap stores the pet guid itself. -/
theorem tapStep_pet_stores_pet_pin :
    tapStep (mkCtx [9] [(7, 9)] [mkProbe 9 none 3]) none true false 7 =
      some { recipient := 7, groupId := none } := by decide

/-- The owner landing a player hit replaces its pet tap. -/
theorem tapStep_pet_replaced_pin :
    tapStep (mkCtx [9] [(7, 9)] [mkProbe 9 none 3])
      (some { recipient := 7, groupId := none }) true false 9 =
      some { recipient := 9, groupId := none } := by decide

/-- `IsTappedBy` covers recipient, pet owner, and group. -/
theorem isTappedBy_pins :
    isTappedBy (mkCtx [9] [(7, 9)] [mkProbe 9 (some 3) 3,
      mkProbe 11 (some 3) 3]) 7 { recipient := 7, groupId := some 3 }
        = true ∧
    isTappedBy (mkCtx [9] [(7, 9)] [mkProbe 9 (some 3) 3,
      mkProbe 11 (some 3) 3]) 9 { recipient := 7, groupId := some 3 }
        = true ∧
    isTappedBy (mkCtx [9] [(7, 9)] [mkProbe 9 (some 3) 3,
      mkProbe 11 (some 3) 3]) 11 { recipient := 7, groupId := some 3 }
        = true ∧
    isTappedBy (mkCtx [9] [(7, 9)] [mkProbe 9 (some 3) 3,
      mkProbe 11 (some 3) 3]) 13 { recipient := 7, groupId := some 3 }
        = false := by decide

/-- No tap resolves to no recipient. -/
theorem lootRecipientPlayer_none (ctx : GuidCtx) :
    lootRecipientPlayer ctx none = none := rfl

/-- An on-map still-grouped recipient resolves to itself. -/
theorem lootRecipientPlayer_self_pin :
    lootRecipientPlayer (mkCtx [5] [] [mkProbe 5 (some 3) 3])
      (some { recipient := 5, groupId := some 3 }) = some 5 := by decide

/-- A departed recipient falls back to a tap-group member. -/
theorem lootRecipientPlayer_fallback_pin :
    lootRecipientPlayer (mkCtx [5, 9] [] [mkProbe 9 (some 3) 3])
      (some { recipient := 5, groupId := some 3 }) = some 9 := by decide

/-- A solo departed recipient resolves to nobody. -/
theorem lootRecipientPlayer_solo_gone_pin :
    lootRecipientPlayer (mkCtx [5] [] [])
      (some { recipient := 5, groupId := none }) = none := by decide

/-- A pet-guid tap resolves to nobody at kill time. -/
theorem resolveBodyLooter_pet_tap_pin :
    resolveBodyLooter (mkCtx [9] [(7, 9)] [mkProbe 9 none 3])
      (some { recipient := 7, groupId := none }) (some 9) =
      (none, some { recipient := 7, groupId := none }) := by decide

/-- With no tap, the killer's affecting player loots and a
tap is synthesized. -/
theorem resolveBodyLooter_synthesize_pin :
    resolveBodyLooter (mkCtx [9] [] [mkProbe 9 none 3]) none (some 9) =
      (some 9, some { recipient := 9, groupId := none }) := by decide

/-- The lootable-at-death flag is set from the template
alone. -/
theorem setsLootableFlag_iff (lootId goldMax : Nat) :
    setsLootableFlag lootId goldMax = true ↔
      lootId ≠ 0 ∨ goldMax > 0 := by
  simp [setsLootableFlag]

/-- Body generation needs a non-pet victim, an enabled map,
and a resolved looter — each one necessary. -/
theorem bodyLootGenerated_iff (pet disabled : Bool)
    (looter : Option Nat) :
    bodyLootGenerated pet disabled looter = true ↔
      pet = false ∧ disabled = false ∧ looter.isSome = true := by
  simp [bodyLootGenerated]
  cases looter <;> simp

/-! ## Rights ladder: P-LOT-8 permission (never widens silently) -/

/-- No tap means NONE permission. -/
theorem lootPermission_no_tap (ctx : GuidCtx) (p : Nat) :
    lootPermission ctx none p = Permission.nonePerm := by
  simp [lootPermission]

/-- An unknown viewer means NONE permission. -/
theorem lootPermission_unknown_viewer (tap : Tap) (p : Nat) :
    lootPermission (mkCtx [] [] []) (some tap) p =
      Permission.nonePerm := by
  simp [lootPermission, lookupPlayer, mkCtx]

/-- A grouped viewer outside the tap group is NONE. -/
theorem lootPermission_group_mismatch_pin :
    lootPermission (mkCtx [5] [] [mkProbe 5 (some 4) 3])
      (some { recipient := 5, groupId := some 3 }) 5 =
      Permission.nonePerm := by decide

/-- Solo viewers are OWNER exactly when they resolve as the
recipient; otherwise NONE — the full solo arm. -/
theorem lootPermission_solo_pins :
    lootPermission (mkCtx [5] [] [mkProbe 5 none 3])
      (some { recipient := 5, groupId := none }) 5 =
      Permission.ownerPerm ∧
    lootPermission (mkCtx [5, 9] [] [mkProbe 5 none 3,
      mkProbe 9 none 3]) (some { recipient := 5, groupId := none }) 9 =
      Permission.nonePerm := by decide

/-- Grouped method bytes map to the ladder, unknowns to
GROUP. -/
theorem lootPermission_method_pins :
    lootPermission (mkCtx [5] [] [mkProbe 5 (some 3) 0])
      (some { recipient := 5, groupId := some 3 }) 5 =
      Permission.allPerm ∧
    lootPermission (mkCtx [5] [] [mkProbe 5 (some 3) 1])
      (some { recipient := 5, groupId := some 3 }) 5 =
      Permission.roundRobinPerm ∧
    lootPermission (mkCtx [5] [] [mkProbe 5 (some 3) 2])
      (some { recipient := 5, groupId := some 3 }) 5 =
      Permission.masterPerm ∧
    lootPermission (mkCtx [5] [] [mkProbe 5 (some 3) 3])
      (some { recipient := 5, groupId := some 3 }) 5 =
      Permission.groupPerm ∧
    lootPermission (mkCtx [5] [] [mkProbe 5 (some 3) 99])
      (some { recipient := 5, groupId := some 3 }) 5 =
      Permission.groupPerm := by decide

/-- ALL permission only from the free-for-all method byte in
the tap group. -/
theorem lootPermission_all_implies (ctx : GuidCtx) (tap : Tap)
    (probe : PlayerProbe) (p : Nat)
    (hctx : lookupPlayer ctx.players p = some probe)
    (hg : probe.groupId = tap.groupId) (hgg : probe.groupId.isSome = true) :
    lootPermission ctx (some tap) p = Permission.allPerm →
      probe.lootMethod = methodFreeForAll := by
  intro h
  by_cases hm : probe.lootMethod = methodFreeForAll
  · exact hm
  · exfalso
    unfold lootPermission at h
    rw [hctx] at h
    dsimp only at h
    cases hpg : probe.groupId with
    | none => rw [hpg] at hgg; simp at hgg
    | some g =>
        rw [hpg] at h
        dsimp only at h
        have htg : tap.groupId = some g := by rw [← hg, hpg]
        have hb : ¬ ((tap.groupId != some g) = true) := by simp [htg]
        rw [ite_eq_right hb, ite_eq_right hm] at h
        split at h
        · simp at h
        · split at h <;> simp at h

theorem lootPermission_ne_none_implies (ctx : GuidCtx)
    (tapOpt : Option Tap) (p : Nat)
    (h : lootPermission ctx tapOpt p ≠ Permission.nonePerm) :
    tapOpt.isSome ∧ (lookupPlayer ctx.players p).isSome := by
  cases tapOpt with
  | none => simp [lootPermission_no_tap] at h
  | some tap =>
      refine ⟨rfl, ?_⟩
      rcases hl : lookupPlayer ctx.players p with _ | probe
      · simp [lootPermission, hl] at h
      · rfl

/-- OWNER only for solo viewers, and only the resolved
recipient. -/
theorem lootPermission_owner_implies (ctx : GuidCtx) (tap : Tap)
    (p : Nat)
    (h : lootPermission ctx (some tap) p = Permission.ownerPerm) :
    lootRecipientPlayer ctx (some tap) = some p ∧
      (lookupPlayer ctx.players p).bind (fun pr => pr.groupId) =
        none := by
  unfold lootPermission at h
  rcases hl : lookupPlayer ctx.players p with _ | probe
  · rw [hl] at h; dsimp only at h; simp at h
  · rw [hl] at h
    dsimp only at h
    cases hpg : probe.groupId with
    | none =>
        rw [hpg] at h
        dsimp only at h
        by_cases hr : lootRecipientPlayer ctx (some tap) = some p
        · exact ⟨hr, by simp [hpg]⟩
        · simp [hr] at h
    | some g =>
        rw [hpg] at h
        dsimp only at h
        by_cases hg : tap.groupId = some g
        · simp [hg] at h
          split at h
          · simp at h
          · split at h
            · simp at h
            · split at h <;> simp at h
        · have hb : (tap.groupId != some g) = true := by
            simp [hg]
          simp [hb] at h

theorem lootPermission_extra_rows_irrel (types : List Nat)
    (pets : List (Nat × Nat)) (probe : PlayerProbe)
    (extra : List PlayerProbe) (tap : Tap)
    (hlookup : lootRecipientPlayer
        (mkCtx types pets (probe :: extra)) (some tap) =
      lootRecipientPlayer (mkCtx types pets [probe]) (some tap)) :
    lootPermission (mkCtx types pets (probe :: extra)) (some tap)
        probe.guid =
      lootPermission (mkCtx types pets [probe]) (some tap)
        probe.guid := by
  have h1 : lookupPlayer (mkCtx types pets (probe :: extra)).players
        probe.guid = some probe := by simp [mkCtx, lookupPlayer]
  have h2 : lookupPlayer (mkCtx types pets [probe]).players
        probe.guid = some probe := by simp [mkCtx, lookupPlayer]
  unfold lootPermission
  rw [h1, h2, hlookup]

/-! ## Rights ladder: P-LOT-29 may-loot (necessary conditions) -/

/-- Live victims are never lootable. -/
theorem isAllowedToLoot_alive (s : Option LootState)
    (tap : Option Tap) (probe : Option PlayerProbe) (p : Nat) :
    isAllowedToLoot true s tap probe p = false := by
  simp [isAllowedToLoot]

/-- Missing state is never lootable. -/
theorem isAllowedToLoot_no_state (tap : Option Tap)
    (probe : Option PlayerProbe) (p : Nat) :
    isAllowedToLoot false none tap probe p = false := by
  simp [isAllowedToLoot]

/-- A fully looted corpse is never lootable. -/
theorem isAllowedToLoot_looted (s : LootState) (tap : Option Tap)
    (probe : Option PlayerProbe) (p : Nat) (h : isLooted s = true) :
    isAllowedToLoot false (some s) tap probe p = false := by
  simp [isAllowedToLoot, h]

/-- A viewer outside the allowed set is never lootable. -/
theorem isAllowedToLoot_not_allowed (s : LootState)
    (tap : Option Tap) (probe : Option PlayerProbe) (p : Nat)
    (hl : isLooted s = false) (h : isAllowedLooter s p = false) :
    isAllowedToLoot false (some s) tap probe p = false := by
  simp [isAllowedToLoot, hl, h]

/-- Positive may-loot forces every ladder input: dead
victim, present unlooted state, allowed membership, tap,
and viewer row. -/
theorem isAllowedToLoot_true_necessary (alive : Bool)
    (sOpt : Option LootState) (tapOpt : Option Tap)
    (probe : Option PlayerProbe) (p : Nat)
    (h : isAllowedToLoot alive sOpt tapOpt probe p = true) :
    alive = false ∧ sOpt.isSome ∧ tapOpt.isSome ∧ probe.isSome ∧
      (∀ s, sOpt = some s → isLooted s = false ∧
        isAllowedLooter s p = true) := by
  have halive : alive = false := by
    cases alive with
    | false => rfl
    | true => simp [isAllowedToLoot] at h
  subst halive
  cases sOpt with
  | none => simp [isAllowedToLoot] at h
  | some s =>
      have hloot : isLooted s = false := by
        cases hb : isLooted s with
        | false => rfl
        | true => simp [isAllowedToLoot, hb] at h
      have hall : isAllowedLooter s p = true := by
        cases hb : isAllowedLooter s p with
        | true => rfl
        | false => simp [isAllowedToLoot, hloot, hb] at h
      cases tapOpt with
      | none => simp [isAllowedToLoot, hloot, hall] at h
      | some tap =>
          cases probe with
          | none => simp [isAllowedToLoot, hloot, hall] at h
          | some pr =>
              exact ⟨rfl, rfl, rfl, rfl, fun s' hs' => by
                injection hs' with hs''
                subst hs''
                exact ⟨hloot, hall⟩⟩

theorem isAllowedToLoot_solo (s : LootState) (tap : Tap)
    (pr : PlayerProbe) (p : Nat) (hl : isLooted s = false)
    (ha : isAllowedLooter s p = true) (hg : pr.groupId = none) :
    isAllowedToLoot false (some s) (some tap) (some pr) p =
      decide (p = tap.recipient) := by
  simp [isAllowedToLoot, hl, ha, hg]

/-- Free-for-all grouped viewers in the tap group always
may loot (given the shared gates). -/
theorem isAllowedToLoot_ffa (s : LootState) (tap : Tap)
    (pr : PlayerProbe) (p : Nat) (hl : isLooted s = false)
    (ha : isAllowedLooter s p = true) (g : Nat)
    (hg : pr.groupId = some g) (ht : tap.groupId = some g)
    (hm : pr.lootMethod = methodFreeForAll) :
    isAllowedToLoot false (some s) (some tap) (some pr) p = true := by
  simp [isAllowedToLoot, hl, ha, hg, ht, hm]

/-- A grouped viewer outside the tap group never may loot. -/
theorem isAllowedToLoot_group_mismatch (s : LootState) (tap : Tap)
    (pr : PlayerProbe) (p : Nat) (hl : isLooted s = false)
    (ha : isAllowedLooter s p = true) (g : Nat)
    (hg : pr.groupId = some g) (ht : tap.groupId ≠ some g) :
    isAllowedToLoot false (some s) (some tap) (some pr) p = false := by
  simp [isAllowedToLoot, hl, ha, hg, ht]

/-- Adding a viewer to the allowed set is the only way the
allowed gate opens: membership after append is membership
before or equality with an appended guid. -/
theorem isAllowedLooter_append (s : LootState) (p : Nat)
    (extra : List Nat) :
    isAllowedLooter { s with
        allowedLooters := s.allowedLooters ++ extra } p = true ↔
      isAllowedLooter s p = true ∨ p ∈ extra := by
  simp [isAllowedLooter_iff, List.mem_append]

/-! ## Rights: AllowedForPlayer (P-LOT-30) and monotonicity -/

/-- A failed condition refuses conditioned items. -/
theorem allowedForPlayer_condition_fail (i : SlotItem) (p : Nat)
    (proto : Option Proto) (a b c q : Bool)
    (h : i.conditionId ≠ 0) :
    allowedForPlayer i p false proto a b c q = false := by
  simp [allowedForPlayer, h]

/-- Unknown prototypes refuse. -/
theorem allowedForPlayer_no_proto (i : SlotItem) (p : Nat)
    (cond a b c q : Bool) :
    allowedForPlayer i p cond none a b c q = false := by
  simp [allowedForPlayer]

theorem allowedForPlayer_needs_quest (i : SlotItem) (p : Nat)
    (pr : Proto) (a b c : Bool) (h : i.needsQuest = true)
    (hc : i.conditionId = 0) :
    allowedForPlayer i p true (some pr) a b c false = false := by
  simp [allowedForPlayer, h, hc]

/-- An owner-locked item allows only its owner. -/
theorem allowedForPlayer_owner_lock (i : SlotItem) (p : Nat)
    (pr : Proto) (a b c q : Bool) (hc : i.conditionId = 0)
    (hn : i.needsQuest = false) (hs : pr.startQuest = 0)
    (ho : i.lootOwner ≠ guidEmpty) :
    allowedForPlayer i p true (some pr) a b c q =
      decide (p = i.lootOwner) := by
  have hb : (i.lootOwner != guidEmpty) = true := by simp [ho]
  simp [allowedForPlayer, hc, hn, hs, hb]

/- Fixtures: quest-starting prototypes, plain and
ignore-quest-status flagged. -/
def protoStartQuest : Proto :=
  { itemid := 7, quality := 0, flags := 0, startQuest := 42,
    extraFlags := 0 }

def protoStartQuestIgn : Proto :=
  { itemid := 7, quality := 0, flags := 0, startQuest := 42,
    extraFlags := 2 }

/-- The start-quest refusal arm fires exactly on its six
inputs (pin); the ignore-quest-status flag disarms it. -/
theorem allowedForPlayer_start_quest_pin :
    allowedForPlayer (plainSlot 7) 5 true
      (some protoStartQuest) true false true false = false ∧
    allowedForPlayer (plainSlot 7) 5 true
      (some protoStartQuestIgn) true false true false = true := by
  decide

theorem allowedForPlayer_mono_condition (i : SlotItem) (p : Nat)
    (proto : Option Proto) (a b c q : Bool)
    (h : allowedForPlayer i p false proto a b c q = true) :
    allowedForPlayer i p true proto a b c q = true := by
  by_cases hc : i.conditionId ≠ 0
  · simp [allowedForPlayer, hc] at h
  · have hc0 : i.conditionId = 0 := not_ne_iff.mp hc
    unfold allowedForPlayer at h ⊢
    rw [ite_eq_right (by simp [hc0] : ¬ ((i.conditionId != 0 &&
      !(false : Bool)) = true))] at h
    rw [ite_eq_right (by simp [hc0] : ¬ ((i.conditionId != 0 &&
      !(true : Bool)) = true))]
    exact h

/-- Monotone in the quest input: gaining the quest never
revokes an allowance. -/
theorem allowedForPlayer_mono_hasQuest (i : SlotItem) (p : Nat)
    (cond : Bool) (proto : Option Proto) (a b c : Bool)
    (h : allowedForPlayer i p cond proto a b c false = true) :
    allowedForPlayer i p cond proto a b c true = true := by
  cases proto with
  | none => simp [allowedForPlayer] at h
  | some pr =>
      unfold allowedForPlayer at h ⊢
      dsimp only at h ⊢
      by_cases h1 : (i.conditionId != 0 && !cond) = true
      · rw [ite_eq_left h1] at h; simp at h
      · rw [ite_eq_right h1] at h ⊢
        by_cases h2 : (i.needsQuest && !(false : Bool)) = true
        · rw [ite_eq_left h2] at h; simp at h
        · rw [ite_eq_right h2] at h
          have h2' : ¬ ((i.needsQuest && !(true : Bool)) = true) := by
            simp
          rw [ite_eq_right h2']
          by_cases h3 : (!i.needsQuest && pr.startQuest != 0 && a &&
              !b && c && !(false : Bool) &&
              decide (pr.extraFlags &&& itemExtraIgnoreQuestStatus
                = 0)) = true
          · rw [ite_eq_left h3] at h; simp at h
          · rw [ite_eq_right h3] at h
            have h3' : ¬ ((!i.needsQuest && pr.startQuest != 0 && a &&
                !b && c && !(true : Bool) &&
                decide (pr.extraFlags &&& itemExtraIgnoreQuestStatus
                  = 0)) = true) := by simp
            rw [ite_eq_right h3']
            exact h

theorem hasQuestForItem_pins :
    hasQuestForItem [{ quest := 1, status := 3 }]
      [{ quest := 1, reqItems := [(7, 3)], repeatable := false }]
      [(7, 2)] 7 = true ∧
    hasQuestForItem [{ quest := 1, status := 3 }]
      [{ quest := 1, reqItems := [(7, 3)], repeatable := false }]
      [(7, 3)] 7 = false ∧
    hasQuestForItem [{ quest := 1, status := 1 }]
      [{ quest := 1, reqItems := [(7, 3)], repeatable := false }]
      [] 7 = false := by decide

/-! ## Rights: distances (P-LOT-32) -/

/-- Zero distance to self. -/
theorem distSq_self (a : Pos) :
    distSq2d a a = 0 ∧ distSq3d a a = 0 := by
  simp [distSq2d, distSq3d]

/-- Squared distance is symmetric. -/
theorem distSq2d_symm (a b : Pos) : distSq2d a b = distSq2d b a := by
  unfold distSq2d
  have e1 : (a.x - b.x) * (a.x - b.x) = (b.x - a.x) * (b.x - a.x) := by
    ring
  have e2 : (a.y - b.y) * (a.y - b.y) = (b.y - a.y) * (b.y - a.y) := by
    ring
  rw [e1, e2]

/-- Squared distance is non-negative. -/
theorem distSq2d_nonneg (a b : Pos) : 0 ≤ distSq2d a b := by
  unfold distSq2d
  have h1 : (0 : Rat) ≤ (a.x - b.x) * (a.x - b.x) := by
    have := sq_nonneg (a.x - b.x)
    simpa [sq] using this
  have h2 : (0 : Rat) ≤ (a.y - b.y) * (a.y - b.y) := by
    have := sq_nonneg (a.y - b.y)
    simpa [sq] using this
  exact add_nonneg h1 h2

/-- Standing on the corpse is in loot range for any positive
reach; reach `0` never reaches. -/
theorem withinLootRange_self (a : Pos) (reach : Rat)
    (h : 0 < reach) : withinLootRange a a reach = true := by
  simp [withinLootRange, distSq_self, mul_pos h h]

/-- JEF-565 pin: an absent victim contributes 0.0,
so owner 3.0 reads 3 + 0 + 4/3 = 13/3, floored at
5.0 (Rust `probe_565_absent_victim_zeroes`). -/
theorem reachBetween_absent_victim_zeroes :
    reachBetween 3 false 0 = 5 := by
  unfold reachBetween flooredReach
  norm_num

/-- Present pairs compose floored endpoints exactly
as before: owner 3.0 with a present 0.0-reach
victim reads 3 + 3/2 + 4/3 = 35/6 (Rust
`probe_565_present_zero_victim_still_floors`). -/
theorem reachBetween_present_pair_composes :
    reachBetween 3 true 0 = 35 / 6 := by
  unfold reachBetween flooredReach
  norm_num

/-- JEF-569 pin: a player-involved pair with both
endpoints moving gains the full 2.66 bonus. -/
theorem leewayBonus_grants :
    leewayBonus true true true = 133 / 50 := by
  simp [leewayBonus]

/-- JEF-569 pin: creature-vs-creature pairs get no
leeway even when both move. -/
theorem leewayBonus_denies_creature_pair :
    leewayBonus false true true = 0 := by
  simp [leewayBonus]

/-- JEF-569 pin: a stationary endpoint denies the
bonus in either order. -/
theorem leewayBonus_denies_stationary :
    leewayBonus true true false = 0 ∧ leewayBonus true false true = 0 := by
  simp [leewayBonus]

/-- JEF-569 pin: the with-leeway composition adds the
bonus after the floor — owner 3.0 with a present
0.0-reach victim reads 35/6 + 133/50 = 637/75 (Rust
`probe_569_leeway_extends_melee_reach`). -/
theorem reachBetweenLeeway_extends :
    reachBetweenLeeway 3 true 0 true true true = 637 / 75 := by
  unfold reachBetweenLeeway
  rw [reachBetween_present_pair_composes, leewayBonus_grants]
  norm_num

/-- JEF-572 pin: a player-involved pair with both XZ
speeds above 4.97 gains the full 2.66 ability bonus
(Rust `probe_572_combat_range_speed_gated` fast leg). -/
theorem leewayBonusAbility_grants :
    leewayBonusAbility true (63 / 10) (63 / 10) = 133 / 50 := by
  norm_num [leewayBonusAbility]

/-- JEF-572 pin: the grant side starts just above the
edge — 4.98 speeds grant (Rust boundary pin). -/
theorem leewayBonusAbility_grants_near_edge :
    leewayBonusAbility true (249 / 50) (249 / 50) = 133 / 50 := by
  norm_num [leewayBonusAbility]

/-- JEF-572 pin: the gate is strict — exactly-4.97
speeds deny (Rust exact-edge boundary pin). -/
theorem leewayBonusAbility_denies_edge :
    leewayBonusAbility true (497 / 100) (497 / 100) = 0 := by
  norm_num [leewayBonusAbility]

/-- JEF-572 pin: a slow endpoint denies in either
order — the gate reads both speeds (Rust snared
legs, both configs). -/
theorem leewayBonusAbility_denies_below :
    leewayBonusAbility true (49 / 10) (63 / 10) = 0 ∧
    leewayBonusAbility true (63 / 10) (49 / 10) = 0 := by
  refine ⟨?_, ?_⟩ <;> norm_num [leewayBonusAbility]

/-- JEF-572 pin: creature-vs-creature pairs get no
ability leeway even when both are fast (Rust
creature-pair control). -/
theorem leewayBonusAbility_denies_creature_pair :
    leewayBonusAbility false (63 / 10) (63 / 10) = 0 := by
  norm_num [leewayBonusAbility]

/-- JEF-572 pin: stationary endpoints (XZ speed 0)
deny in either order (Rust stationary control). -/
theorem leewayBonusAbility_denies_stationary :
    leewayBonusAbility true 0 (63 / 10) = 0 ∧
    leewayBonusAbility true (63 / 10) 0 = 0 := by
  refine ⟨?_, ?_⟩ <;> norm_num [leewayBonusAbility]

/-- JEF-572 pin: the ability composition adds the
bonus after the floor — owner 3.0 with a present
0.0-reach victim and fast XZ speeds reads
35/6 + 133/50 = 637/75. -/
theorem reachBetweenLeewayAbility_extends :
    reachBetweenLeewayAbility 3 true 0 true (63 / 10) (63 / 10) = 637 / 75 := by
  unfold reachBetweenLeewayAbility
  rw [reachBetween_present_pair_composes, leewayBonusAbility_grants]
  norm_num

/-- Raid maps always share money distance. -/
theorem withinLootXpDist_raid (d ra rb : Rat) (a b : Pos) :
    withinLootXpDist true d ra rb a b = true := by
  simp [withinLootXpDist]

/-- The XP band is a strict comparison: at exactly the band
edge it fails (pin). -/
theorem withinLootXpDist_strict_pin :
    withinLootXpDist false 10 0 0 ⟨0, 0, 0⟩ ⟨10, 0, 0⟩ = false ∧
    withinLootXpDist false 10 0 0 ⟨0, 0, 0⟩ ⟨9, 0, 0⟩ = true := by
  norm_num [withinLootXpDist, distSq2d]

/-- Both bounding radii widen the XP band: at radii 1 + 1
the bound is 12, so distance 12 stays out (strict edge)
while distance 11 flips in (pin). -/
theorem withinLootXpDist_radii_pin :
    withinLootXpDist false 10 0 0 ⟨0, 0, 0⟩ ⟨12, 0, 0⟩ = false ∧
    withinLootXpDist false 10 1 1 ⟨0, 0, 0⟩ ⟨12, 0, 0⟩ = false ∧
    withinLootXpDist false 10 1 1 ⟨0, 0, 0⟩ ⟨11, 0, 0⟩ = true := by
  norm_num [withinLootXpDist, distSq2d]

/-- Instanceable raid maps always count for reward distance. -/
theorem atGroupRewardDistance_raid (cf wb : Bool) (d ra rb : Rat)
    (a b : Pos) :
    atGroupRewardDistance true true cf wb d ra rb a b = true := by
  simp [atGroupRewardDistance]

/-- Skinning opens to anyone after the deadline, and to
tappers before it. -/
theorem isSkinnableBy_pins :
    isSkinnableBy (mkCtx [] [] []) none none 100 5 = true ∧
    isSkinnableBy (mkCtx [] [] []) none (some 50) 100 5 = true ∧
    isSkinnableBy (mkCtx [] [] [])
      (some { recipient := 5, groupId := none }) (some 1000) 100 5
        = true ∧
    isSkinnableBy (mkCtx [] [] [])
      (some { recipient := 5, groupId := none }) (some 1000) 100 9
        = false := by decide

/-- Pickpocket pockets: template id or humanoid/undead. -/
theorem pickpocketHasPockets_pins :
    pickpocketHasPockets 3 1 = true ∧ pickpocketHasPockets 0 7 = true ∧
    pickpocketHasPockets 0 6 = true ∧ pickpocketHasPockets 0 1 = false :=
  by decide

/-! ## Rolls: voter selection and slot classification (P-LOT-16) -/

/-- Every selected voter passed every filter input. -/
theorem selectVoters_mem {nbg : Bool} {cs : List VoterCandidate}
    {g : Nat} (h : g ∈ selectVoters nbg cs) :
    ∃ c ∈ cs, c.guid = g ∧ c.inTapGroup = true ∧
      (nbg = false ∨ c.usable = true) ∧ c.allowedForItem = true ∧
      c.allowedLooter = true ∧ c.atReward = true := by
  simp only [selectVoters, List.mem_map, List.mem_filter] at h
  rcases h with ⟨c, ⟨hmem, hf⟩, rfl⟩
  refine ⟨c, hmem, rfl, ?_, ?_, ?_, ?_, ?_⟩ <;>
    simp only [Bool.and_eq_true] at hf
  · exact hf.1.1.1.1
  · cases nbg with
    | false => exact Or.inl rfl
    | true => exact Or.inr hf.1.1.1.2
  · exact hf.1.1.2
  · exact hf.1.2
  · exact hf.2

/-- Selection never yields more voters than candidates. -/
theorem selectVoters_length_le (nbg : Bool)
    (cs : List VoterCandidate) :
    (selectVoters nbg cs).length ≤ cs.length := by
  unfold selectVoters
  rw [List.length_map]
  exact List.length_filter_le _ _

/-- Slot classification arms (pins): FFA and prototype-less
slots skip; at/over threshold starts; below marks under. -/
theorem classifySlot_pins :
    classifySlot 2 (ffaSlot 7) (some 5) = SlotAction.skip ∧
    classifySlot 2 (plainSlot 7) none = SlotAction.skip ∧
    classifySlot 2 (plainSlot 7) (some 2) = SlotAction.start ∧
    classifySlot 2 (plainSlot 7) (some 1) = SlotAction.markUnder := by
  decide

/-- Roll planning marks under-threshold slots and lists
start slots in order (pin). -/
theorem planRollStarts_pin :
    planRollStarts 2 [plainSlot 1, plainSlot 2, plainSlot 3]
      [some 1, some 4, some 1] =
      ([{ plainSlot 1 with isUnderthreshold := true }, plainSlot 2,
        { plainSlot 3 with isUnderthreshold := true }], [1]) := by
  decide

/-- No items plans no rolls. -/
theorem planRollStarts_nil (t : Nat) (qs : List (Option Nat)) :
    planRollStarts t [] qs = ([], []) := rfl

/-! ## Rolls: winner grant (P-LOT-18 award half, exactly-once base) -/

/-- A successful grant marks the slot looted and decrements
the counter (saturating). -/
theorem awardRollItem_granted (s : LootState) (slot winner : Nat)
    (need : Bool) :
    awardRollItem s slot winner need true true true =
      ({ s with
          items := modifyAt (fun i => { i with isLooted := true })
            s.items slot,
          unlootedCount := s.unlootedCount - 1 },
        AwardOutcome.granted) := by
  simp [awardRollItem]

/-- The granted slot reads back looted in range. -/
theorem awardRollItem_granted_loots (s : LootState) (slot : Nat)
    (d : SlotItem) (h : slot < s.items.length) :
    (nthD (awardRollItem s slot 5 true true true true).1.items slot d).isLooted = true := by
  rw [awardRollItem_granted]
  dsimp
  rw [nthD_modifyAt_self _ _ _ _ h]

/-- Granting never raises the unlooted counter, on any arm. -/
theorem awardRollItem_count_le (s : LootState) (slot winner : Nat)
    (need onMap proto grant : Bool) :
    (awardRollItem s slot winner need onMap proto grant).1.unlootedCount ≤ s.unlootedCount := by
  unfold awardRollItem
  cases onMap <;> cases need <;> cases proto <;> cases grant <;>
    simp

/-- Only the granted arm moves the counter; every other arm
keeps it. -/
theorem awardRollItem_count_of_not_granted (s : LootState)
    (slot winner : Nat) (need onMap proto grant : Bool)
    (h : (awardRollItem s slot winner need onMap proto grant).2 ≠
      AwardOutcome.granted) :
    (awardRollItem s slot winner need onMap proto grant).1.unlootedCount = s.unlootedCount := by
  unfold awardRollItem at h ⊢
  cases onMap <;> cases need <;> cases proto <;> cases grant <;>
    simp_all

/-- An offline greed winner changes nothing at all. -/
theorem awardRollItem_offline_greed_noop (s : LootState)
    (slot winner : Nat) (proto grant : Bool) :
    awardRollItem s slot winner false false proto grant =
      (s, AwardOutcome.offlineNoop) := by
  simp [awardRollItem]

/-- An offline need winner claims through `lootOwner` only:
counter, blocked flag, and looted flag all stay. -/
theorem awardRollItem_offline_need_claim (s : LootState)
    (slot winner : Nat) (proto grant : Bool) :
    awardRollItem s slot winner true false proto grant =
      ({ s with
          items := modifyAt (fun i => { i with lootOwner := winner })
            s.items slot },
        AwardOutcome.offlineNeedClaim) := by
  simp [awardRollItem]

/-- A missing prototype changes nothing. -/
theorem awardRollItem_proto_missing (s : LootState)
    (slot winner : Nat) (need grant : Bool) :
    awardRollItem s slot winner need true false grant =
      (s, AwardOutcome.protoMissing) := by
  simp [awardRollItem]

/-- A failed grant unblocks; only need sets the owner. -/
theorem awardRollItem_grant_failed (s : LootState)
    (slot winner : Nat) (need : Bool) :
    awardRollItem s slot winner need true true false =
      ({ s with
          items := modifyAt (fun i => { i with
              isBlocked := false,
              lootOwner := if need then winner else i.lootOwner })
            s.items slot },
        AwardOutcome.grantFailed) := by
  simp [awardRollItem]

/-- Awards never touch gold, quest items, or the roll list. -/
theorem awardRollItem_gold_rolls (s : LootState)
    (slot winner : Nat) (need onMap proto grant : Bool) :
    (awardRollItem s slot winner need onMap proto grant).1.gold =
        s.gold ∧
      (awardRollItem s slot winner need onMap proto grant).1.questItems = s.questItems ∧
      (awardRollItem s slot winner need onMap proto grant).1.rolls =
        s.rolls ∧
      (awardRollItem s slot winner need onMap proto grant).1.items.length = s.items.length := by
  unfold awardRollItem
  cases onMap <;> cases need <;> cases proto <;> cases grant <;>
    simp [modifyAt_length]

/-! ## Rolls: start (P-LOT-16) and single voter (P-LOT-17) -/

/-- No voters: state untouched, slot not blocked. -/
theorem startOneRoll_no_voters (s : LootState) (slot nowMs : Nat)
    (a b c : Bool) :
    startOneRoll s slot [] nowMs a b c = (s, StartOutcome.noVoters) :=
  rfl

/-- Single voter: forced need win through the award path,
no stored roll (P-LOT-17). -/
theorem startOneRoll_single_forced_need (s : LootState)
    (slot only nowMs : Nat) (onMap proto grant : Bool) :
    startOneRoll s slot [only] nowMs onMap proto grant =
      ((awardRollItem s slot only true onMap proto grant).1,
        StartOutcome.singleWin only) := by
  simp [startOneRoll]

/-- The single-voter path stores no roll and blocks nothing
through the roll list: rolls are exactly as before. -/
theorem startOneRoll_single_no_roll (s : LootState)
    (slot only nowMs : Nat) (onMap proto grant : Bool) :
    (startOneRoll s slot [only] nowMs onMap proto grant).1.rolls =
      s.rolls := by
  rw [startOneRoll_single_forced_need]
  exact (awardRollItem_gold_rolls s slot only true onMap proto
    grant).2.2.1

/-- Multiple voters: slot blocked, one roll appended with
the 60s deadline and a fresh un-emitted table. -/
theorem startOneRoll_multi (s : LootState) (slot nowMs : Nat)
    (v1 v2 : Nat) (rest : List Nat) (a b c : Bool) :
    (startOneRoll s slot (v1 :: v2 :: rest) nowMs a b c).2 =
        StartOutcome.started ∧
      (startOneRoll s slot (v1 :: v2 :: rest) nowMs a b c).1.rolls.length = s.rolls.length + 1 ∧
      ((nthD (startOneRoll s slot (v1 :: v2 :: rest) nowMs a b
            c).1.items slot (plainSlot 0)).isBlocked = true ∨
        s.items.length ≤ slot) := by
  refine ⟨by simp [startOneRoll], by simp [startOneRoll], ?_⟩
  by_cases h : slot < s.items.length
  · left
    have he : (startOneRoll s slot (v1 :: v2 :: rest) nowMs a b c).1.items =
        modifyAt (fun i => { i with isBlocked := true }) s.items
          slot := by
      simp [startOneRoll]
    rw [he, nthD_modifyAt_self _ _ _ _ h]
  · right; omega

theorem startOneRoll_deadline_pin :
    (startOneRoll corpseTwo 0 [9, 5] 1000 true true true).1.rolls =
      [{ itemSlot := 0, itemid := 100, count := 1,
         votes := [(5, voteNotEmitted), (9, voteNotEmitted)],
         totalNeed := 0, totalGreed := 0, totalPass := 0,
         deadlineMs := 1000 + lootRollTimeoutMs }] := by decide

/-! ## Rolls: voting (P-LOT-19, dedup) -/

/-- Fixture: a fresh two-voter roll. -/
def rollTwo : RollState := mkRoll (mkVotes [5, 9]) 0 0 0

/-- Choices at or over `3` are ignored with state intact. -/
theorem castVote_bad_choice (r : RollState) (v c : Nat)
    (g ne : Bool) (h : c ≥ 3) :
    castVote r v c g ne = (r, VoteOutcome.ignored) := by
  simp [castVote, h]

/-- Ungrouped voters are ignored. -/
theorem castVote_ungrouped (r : RollState) (v c : Nat) (ne : Bool) :
    castVote r v c false ne = (r, VoteOutcome.ignored) := by
  simp [castVote]

/-- Voters outside the roll are ignored. -/
theorem castVote_non_voter (r : RollState) (v c : Nat) (ne : Bool)
    (h2 : voteOf r.votes v = none) :
    castVote r v c true ne = (r, VoteOutcome.ignored) := by
  simp [castVote, h2]

/-- Votes against an item-less corpse are ignored. -/
theorem castVote_no_items (r : RollState) (v c : Nat)
    (h1 : c < 3) (h2 : (voteOf r.votes v).isSome = true) :
    castVote r v c true false = (r, VoteOutcome.ignored) := by
  simp only [castVote]
  rw [ite_eq_right (by omega : ¬ c ≥ 3)]
  simp only [Bool.not_true]
  rcases hv : voteOf r.votes v with _ | w
  · simp [hv] at h2
  · simp

/-- Dedup (EXC-LOT-2, fixed Rust side): a recorded vote is
final — any repeat is ignored with the roll byte-identical. -/
theorem castVote_dedup (r : RollState) (v c w : Nat)
    (h2 : voteOf r.votes v = some w)
    (h3 : w ≠ voteNotEmitted) :
    castVote r v c true true = (r, VoteOutcome.ignored) := by
  simp [castVote, h2, h3]

/-- A recorded need vote bumps only the need total and
records the choice (pin). -/
theorem castVote_need_pin :
    castVote rollTwo 5 voteNeed true true =
      ({ rollTwo with
          votes := [(5, voteNeed), (9, voteNotEmitted)],
          totalNeed := 1 }, VoteOutcome.recorded false) := by decide

/-- The completing vote reports completion (pin). -/
theorem castVote_complete_pin :
    castVote (mkRoll [(5, voteNeed), (9, voteNotEmitted)] 1 0 0) 9
        votePass true true =
      ({ mkRoll [(5, voteNeed), (9, voteNotEmitted)] 1 0 0 with
          votes := [(5, voteNeed), (9, votePass)],
          totalPass := 1 },
       VoteOutcome.recorded true) := by decide

/-- Voting twice counts once: the second vote after a
recorded first is ignored and totals do not move (pin,
EXC-LOT-2). -/
theorem castVote_twice_counts_once :
    (castVote (castVote rollTwo 5 voteNeed true true).1 5 voteGreed
      true true) =
      ((castVote rollTwo 5 voteNeed true true).1,
        VoteOutcome.ignored) ∧
    (castVote (castVote rollTwo 5 voteNeed true true).1 5 voteGreed
      true true).1.totalNeed = 1 ∧
    (castVote (castVote rollTwo 5 voteNeed true true).1 5 voteGreed
      true true).1.totalGreed = 0 := by decide

/-- A recorded vote raises the class-total sum by exactly
one, records the choice, and keeps the voter count. -/
theorem castVote_recorded_sum (r r' : RollState) (v c : Nat)
    (done : Bool)
    (h : castVote r v c true true =
      (r', VoteOutcome.recorded done)) :
    r'.totalPass + r'.totalNeed + r'.totalGreed =
        r.totalPass + r.totalNeed + r.totalGreed + 1 ∧
      voteOf r'.votes v = some c ∧ r'.votes.length = r.votes.length := by
  unfold castVote at h
  split at h
  · simp at h
  · split at h
    · simp at h
    · split at h
      · simp at h
      · split at h
        · simp at h
        · split at h <;>
            first
              | (simp at h; done)
              | (dsimp at h
                 simp only [Prod.mk.injEq] at h
                 obtain ⟨h1, -⟩ := h
                 subst h1
                 refine ⟨?_, ?_, ?_⟩
                 · (try split) <;> dsimp <;> omega
                 · (try split) <;> exact voteOf_setVote (by simp_all)
                 · (try split) <;> exact setVote_length _ _ _)

theorem findRemove_pins :
    findRollAtSlot [mkRoll [] 0 0 0,
      { mkRoll [] 0 0 0 with itemSlot := 2 }] 2 =
      some (1, { mkRoll [] 0 0 0 with itemSlot := 2 }) ∧
    findRollAtSlot [mkRoll [] 0 0 0] 2 = none ∧
    removeRollAt [mkRoll [] 0 0 0,
      { mkRoll [] 0 0 0 with itemSlot := 2 }] 0 =
      [{ mkRoll [] 0 0 0 with itemSlot := 2 }] := by decide

/-- Removing a found roll shortens the list by one. -/
theorem removeRollAt_length (rolls : List RollState) (pos : Nat)
    (h : pos < rolls.length) :
    (removeRollAt rolls pos).length = rolls.length - 1 := by
  induction rolls generalizing pos with
  | nil => simp at h
  | cons hd tl ih =>
      cases pos with
      | zero => simp [removeRollAt]
      | succ m =>
          have hrec := ih m (by simpa using h)
          have hstep : removeRollAt (hd :: tl) (m + 1) =
              hd :: removeRollAt tl m := rfl
          rw [hstep]
          simp only [List.length_cons] at h ⊢
          omega

/-! ## Rolls: resolution (P-LOT-18, lowest low wins) -/

/-- No class voters: no dice consumed, initializer stands
(pin; dice are explicit inputs). -/
theorem pickWinner_no_class (dice : List Nat) :
    pickWinner [(5, votePass), (9, voteGreed)] voteNeed dice =
      (5, 0, [], dice) := rfl

/-- Empty vote table: winner `0`, dice untouched. -/
theorem pickWinner_nil (cls : Nat) (dice : List Nat) :
    pickWinner [] cls dice = (0, 0, [], dice) := rfl

/-- A single class voter wins with its die (in-range die). -/
theorem pickWinner_single (d : Nat) (h : 0 < d) (rest : List Nat) :
    pickWinner [(7, voteNeed)] voteNeed (d :: rest) =
      (7, d, [(7, d)], rest) := by
  simp [pickWinner, pickWinner.go, voteNeed, h]

/-- Tie: equal dice keep the earlier (lowest-low) voter —
the `BTreeMap` order pin (EXC-LOT-3, modeled side). -/
theorem pickWinner_tie_first_wins (d : Nat) (h : 0 < d) :
    pickWinner [(5, voteNeed), (9, voteNeed)] voteNeed [d, d] =
      (5, d, [(5, d), (9, d)], []) := by
  simp [pickWinner, pickWinner.go, voteNeed, h]

/-- A strictly higher later die displaces the leader. -/
theorem pickWinner_higher_later_wins (d1 d2 : Nat) (h1 : 0 < d1)
    (h2 : d1 < d2) :
    pickWinner [(5, voteNeed), (9, voteNeed)] voteNeed [d1, d2] =
      (9, d2, [(5, d1), (9, d2)], []) := by
  simp [pickWinner, pickWinner.go, voteNeed, h1, h2]

/-- A lower-or-equal later die never displaces the leader. -/
theorem pickWinner_lower_later_loses (d1 d2 : Nat) (h1 : 0 < d1)
    (h2 : d2 ≤ d1) :
    pickWinner [(5, voteNeed), (9, voteNeed)] voteNeed [d1, d2] =
      (5, d1, [(5, d1), (9, d2)], []) := by
  simp [pickWinner, pickWinner.go, voteNeed, h1, h2]

/-- Only class voters consume dice, in stored order (pin
with a passer between two need voters). -/
theorem pickWinner_skips_other_classes :
    pickWinner [(5, voteNeed), (7, votePass), (9, voteNeed)]
        voteNeed [30, 40] =
      (9, 40, [(5, 30), (9, 40)], []) := by decide

/-- Three-way tie goes to the lowest low (pin). -/
theorem pickWinner_three_way_tie :
    pickWinner [(3, voteGreed), (5, voteGreed), (9, voteGreed)]
        voteGreed [88, 88, 88] =
      (3, 88, [(3, 88), (5, 88), (9, 88)], []) := by decide

/-- Need dice roll before greed is even considered: any
need total selects the need class. -/
theorem resolveOutcome_need_priority (r : RollState)
    (dice : List Nat) (h : r.totalNeed > 0) :
    resolveOutcome r dice =
      (ResolveOutcome.needWin (pickWinner r.votes voteNeed dice).1
        (pickWinner r.votes voteNeed dice).2.1
        (pickWinner r.votes voteNeed dice).2.2.1,
       (pickWinner r.votes voteNeed dice).2.2.2) := by
  simp [resolveOutcome, h]

/-- With no need votes, greed rolls. -/
theorem resolveOutcome_greed_pin :
    resolveOutcome (mkRoll [(5, voteGreed), (9, votePass)] 0 1 1)
        [42] =
      (ResolveOutcome.greedWin 5 42 [(5, 42)], []) := by decide

/-- Everyone passed: no dice consumed. -/
theorem resolveOutcome_all_passed (r : RollState) (dice : List Nat)
    (h1 : r.totalNeed = 0) (h2 : r.totalGreed = 0) :
    resolveOutcome r dice = (ResolveOutcome.allPassed, dice) := by
  simp [resolveOutcome, h1, h2]

/-- Un-emitted votes neither roll nor count: a roll where
nobody voted resolves as all-passed (the timeout shape). -/
theorem resolveOutcome_unemitted_all_passed :
    resolveOutcome rollTwo [50, 60] =
      (ResolveOutcome.allPassed, [50, 60]) := by decide

/-- Applying a win awards through the grant path; all-pass
unblocks. -/
theorem applyResolve_arms (s : LootState) (r : RollState)
    (w b : Nat) (rolled : List (Nat × Nat)) (x y z : Bool) :
    applyResolve s r (ResolveOutcome.needWin w b rolled) x y z =
        (awardRollItem s r.itemSlot w true x y z).1 ∧
      applyResolve s r (ResolveOutcome.greedWin w b rolled) x y z =
        (awardRollItem s r.itemSlot w false x y z).1 ∧
      applyResolve s r ResolveOutcome.allPassed x y z =
        { s with
            items := modifyAt (fun i => { i with isBlocked := false })
              s.items r.itemSlot } :=
  ⟨rfl, rfl, rfl⟩

/-! ## Rolls: timeout and resend (P-LOT-20, P-LOT-21) -/

/-- No rolls are never due. -/
theorem rollsDue_no_rolls (now : Nat) (s : LootState)
    (h : s.rolls = []) : rollsDue now s = false := by
  simp [rollsDue, h]

/-- The deadline boundary: due at the deadline, not one
tick before. -/
theorem rollsDue_boundary :
    rollsDue 60000 { lootStateDefault with rolls := [rollTwo] } =
        true ∧
      rollsDue 59999 { lootStateDefault with rolls := [rollTwo] } =
        false := by decide

/-- Timeout takes ALL rolls: one due roll on a corpse takes
the undue ones too — the taken list is the whole roll list
and the state keeps none. -/
theorem takeAllRolls_all (s : LootState) :
    (takeAllRolls s).1.rolls = [] ∧ (takeAllRolls s).2 = s.rolls ∧
      (takeAllRolls s).1.items = s.items ∧
      (takeAllRolls s).1.gold = s.gold :=
  ⟨rfl, rfl, rfl, rfl⟩

/-- Timeout-all pin: an undue roll rides along with a due
one. -/
theorem takeAllRolls_undue_rides_pin :
    (takeAllRolls { lootStateDefault with
        rolls := [rollTwo, { rollTwo with deadlineMs := 999999 }] }).2.length = 2 ∧
      rollsDue 60000 { lootStateDefault with
        rolls := [rollTwo, { rollTwo with deadlineMs := 999999 }] } =
        true := by decide

/-- Pending resends: only unvoted, unexpired rolls, with the
remaining countdown. -/
theorem pendingForPlayer_pins :
    pendingForPlayer 1000 5 [rollTwo] = [(rollTwo, 59000)] ∧
    pendingForPlayer 1000 5
      [(castVote rollTwo 5 voteNeed true true).1] = [] ∧
    pendingForPlayer 60000 5 [rollTwo] = [] ∧
    pendingForPlayer 1000 42 [rollTwo] = [] := by decide

/-! ## Window: views (P-LOT-10) -/

/-- NONE permission serves gold `0` and no slots, whatever
the corpse holds. -/
theorem viewPlan_none (s : LootState) (viewer : Nat)
    (allowed : List Bool) :
    viewPlan s viewer Permission.nonePerm allowed = (0, []) := rfl

/-- Every other permission serves the state's gold. -/
theorem viewPlan_gold (s : LootState) (viewer : Nat)
    (allowed : List Bool) (perm : Permission)
    (h : perm ≠ Permission.nonePerm) :
    (viewPlan s viewer perm allowed).1 = s.gold := by
  cases perm <;> simp_all [viewPlan]

/-- Shared slot type arms (pins). -/
theorem sharedSlotType_pins :
    sharedSlotType { plainSlot 7 with isLooted := true }
        Permission.allPerm true true = slotHidden ∧
      sharedSlotType (ffaSlot 7) Permission.allPerm true true =
        slotHidden ∧
      sharedSlotType (plainSlot 7) Permission.allPerm false true =
        slotHidden ∧
      sharedSlotType (plainSlot 7) Permission.allPerm true true =
        slotAllowLoot ∧
      sharedSlotType (plainSlot 7) Permission.masterPerm true true =
        slotMaster ∧
      sharedSlotType { plainSlot 7 with isUnderthreshold := true }
          Permission.masterPerm true true = slotAllowLoot ∧
      sharedSlotType (plainSlot 7) Permission.groupPerm true true =
        slotRollOngoing ∧
      sharedSlotType { plainSlot 7 with isBlocked := true }
          Permission.groupPerm true true = slotAllowLoot ∧
      sharedSlotType (plainSlot 7) Permission.roundRobinPerm true true =
        slotHidden ∧
      sharedSlotType (plainSlot 7) Permission.nonePerm true true =
        slotHidden := by decide

/-- The item-container view serves gold and hides looted
slots (pin). -/
theorem itemViewPlan_pin :
    itemViewPlan corpseTwo =
      (101, [{ wireSlot := 0, index := 0, isQuest := false, slotType := slotAllowLoot },
        { wireSlot := 1, index := 1, isQuest := false, slotType := slotAllowLoot }]) := by decide

/-! ## Window: fills (P-LOT-3, P-LOT-7) -/

/-- Plain counted items raise the counter at slotting; FFA
and conditioned items do not. -/
theorem lootAddItem_count_arms (g : GeneratedItem) :
    (lootAddItem lootStateDefault
      { g with conditionId := 0, freeforall := false } 2 0).unlootedCount = 1 ∧
    (lootAddItem lootStateDefault
      { g with conditionId := 0, freeforall := true } 2 0).unlootedCount = 0 ∧
    (lootAddItem lootStateDefault
      { g with conditionId := 9, freeforall := false } 2 0).unlootedCount = 0 := by
  simp [lootAddItem, lootStateDefault]

/-- Under-threshold marking at slotting needs a non-personal
fill and quality below threshold. -/
theorem lootAddItem_underthreshold (g : GeneratedItem) :
    (nthD (lootAddItem lootStateDefault g 2 1).items 0 (plainSlot 0)).isUnderthreshold = true ∧
      (nthD (lootAddItem lootStateDefault g 2 2).items 0
          (plainSlot 0)).isUnderthreshold = false ∧
      (nthD (lootAddItem { lootStateDefault with personal := true } g
          2 1).items 0 (plainSlot 0)).isUnderthreshold = false := by
  simp [lootAddItem, lootStateDefault, nthD, slotOfGenerated]

/-- A missing template leaves an itemless state that still
carries its gold. -/
theorem fillFromGenerated_none (s : LootState) (gold t : Nat)
    (qs : List Nat) :
    fillFromGenerated s none gold t qs = { s with gold := gold } :=
  rfl

/-- Mark replacement reads back at its player key. -/
theorem lookupNat_setMarks (player : Nat) (marks : List QuestMark)
    (tbl : List (Nat × List QuestMark)) :
    lookupNat (setMarks player marks tbl) player = some marks := by
  induction tbl with
  | nil => simp [setMarks, lookupNat]
  | cons hd tl ih =>
      obtain ⟨k, v⟩ := hd
      by_cases hk : k = player
      · simp [setMarks, lookupNat, hk]
      · simp [setMarks, lookupNat, hk, ih]

/-- The dependent fill runs at most once per player:
applying it twice is applying it once (exactly-once fill). -/
theorem fillDependent_key_present (s : LootState) (player : Nat)
    (qa ia : List Bool) :
    (lookupNat (fillDependent s player qa ia).playerQuestItems
      player).isSome = true := by
  unfold fillDependent
  by_cases h : (lookupNat s.playerQuestItems player).isSome = true
  · rw [ite_eq_left h]; exact h
  · rw [ite_eq_right h]
    simp [lookupNat_setMarks]

/-- The dependent fill runs at most once per player:
applying it twice is applying it once (exactly-once fill). -/
theorem fillDependent_once (s : LootState) (player : Nat)
    (qa ia : List Bool) :
    fillDependent (fillDependent s player qa ia) player qa ia =
      fillDependent s player qa ia := by
  set s1 := fillDependent s player qa ia with hs1
  have hk := fillDependent_key_present s player qa ia
  rw [← hs1] at hk
  unfold fillDependent
  rw [ite_eq_left hk]

/-- A fresh window parks the round-robin pointer on the
looter for group fills and clears it for personal fills. -/
theorem freshWindowState_rr (team lootId looter : Nat)
    (allowed : List Nat) :
    (freshWindowState false team lootId looter allowed).roundRobinPlayer = looter ∧
      (freshWindowState true team lootId looter allowed).roundRobinPlayer = 0 ∧
      (freshWindowState false team lootId looter allowed).allowedLooters = allowed :=
  ⟨rfl, rfl, rfl⟩

/-- Refills keep old rolls and force body processing. -/
theorem replaceWithFill_fields (old : Option LootState)
    (fresh : LootState) (skin : Bool) :
    (replaceWithFill old fresh skin).bodyProcessed = true ∧
      (replaceWithFill old fresh skin).lootForSkin = skin ∧
      (replaceWithFill old fresh skin).rolls =
        (old.map (fun o => o.rolls)).getD [] :=
  ⟨rfl, rfl, rfl⟩

/-- Pickpocket decisions (pins): first fill, quest refill on
empty or foreign windows, serve otherwise. -/
theorem pickpocketAction_pins :
    pickpocketAction false (some corpseTwo) 5 =
        PickpocketAction.firstFill ∧
      pickpocketAction true none 5 = PickpocketAction.questRefill ∧
      pickpocketAction true (some corpseTwo) 5 =
        PickpocketAction.serveExisting ∧
      pickpocketAction true (some corpseTwo) 42 =
        PickpocketAction.questRefill ∧
      pickpocketAction true (some lootStateDefault) 5 =
        PickpocketAction.questRefill := by decide

/-- Skinning fill runs until the skin flag lands; non-empty
skin loot relights. -/
theorem skinning_pins :
    skinningFillNeeded none = true ∧
      skinningFillNeeded (some lootStateDefault) = true ∧
      skinningFillNeeded
          (some { lootStateDefault with lootForSkin := true }) =
        false ∧
      skinningRelights corpseTwo = true ∧
      skinningRelights lootStateDefault = false := by decide

/-- GO allowed sets: group-rule takes the on-map group,
solo takes the opener (EXC-LOT-5b modeled side). -/
theorem goAllowed_arms (opener : Nat) (members : List Nat) :
    goAllowed true opener members = members ∧
      goAllowed false opener members = [opener] :=
  ⟨rfl, rfl⟩

/-- Fishing choices (pins): hidden lake, subzone, zone
fallback, empty state. -/
theorem fishChoice_pins :
    fishChoice true true true false = FishChoice.noState ∧
      fishChoice false true true true = FishChoice.subzone ∧
      fishChoice false false true false = FishChoice.zone ∧
      fishChoice false false true true = FishChoice.emptyState ∧
      fishChoice false false false false = FishChoice.emptyState := by
  decide

/-! ## Window: opens and routing (P-LOT-9, P-LOT-25, P-LOT-27, P-LOT-28) -/

/-- Routing (pins): gameobjects to chests even on the loot
opcode (EXC-LOT-15 modeled side), junk guids refused, then
the alive/standing/stun chain. -/
theorem handleLootRoute_pins :
    handleLootRoute LootTarget.gameObject false false true =
        RouteOutcome.goWindow ∧
      handleLootRoute LootTarget.other true true false =
        RouteOutcome.errDidntKill ∧
      handleLootRoute LootTarget.creature false true false =
        RouteOutcome.errPlayerNotFound ∧
      handleLootRoute LootTarget.creature true false false =
        RouteOutcome.errNotStanding ∧
      handleLootRoute LootTarget.creature true true true =
        RouteOutcome.errStunned ∧
      handleLootRoute LootTarget.creature true true false =
        RouteOutcome.creatureWindow ∧
      handleLootRoute LootTarget.corpseBones true true false =
        RouteOutcome.bonesWindow := by decide

/-- Creature open gates (pins): disabled maps and recipient
absence release, range refuses except skinning, alive XOR
pickpocket. -/
theorem openCreatureGate_pins :
    openCreatureGate true true true false true true (some 5)
        CreatureKind.corpse = OpenGateOutcome.releaseOnly ∧
      openCreatureGate false false true false true true (some 5)
          CreatureKind.corpse = OpenGateOutcome.releaseOnly ∧
      openCreatureGate false false true false true true (some 5)
          CreatureKind.pickpocket = OpenGateOutcome.errDidntKill ∧
      openCreatureGate false true true true true true (some 5)
          CreatureKind.corpse = OpenGateOutcome.errDidntKill ∧
      openCreatureGate false true true false false true (some 5)
          CreatureKind.corpse = OpenGateOutcome.errTooFar ∧
      openCreatureGate false true true false false true (some 5)
          CreatureKind.skinning = OpenGateOutcome.proceed ∧
      openCreatureGate false true true false true true none
          CreatureKind.corpse = OpenGateOutcome.releaseOnly ∧
      openCreatureGate false true true false true true (some 5)
          CreatureKind.corpse = OpenGateOutcome.proceed := by decide

/-- Only the corpse wire byte sets the looting flag. -/
theorem creatureOpenSetsLootingFlag_pins :
    creatureOpenSetsLootingFlag CreatureKind.corpse = true ∧
      creatureOpenSetsLootingFlag CreatureKind.pickpocket = false ∧
      creatureOpenSetsLootingFlag CreatureKind.skinning = false := by
  decide

/-- The body block runs once (processed flag) and starts
rolls only for tap-grouped GROUP/NEED methods. -/
theorem bodyBlock_arms (s : LootState) (h : s.bodyProcessed = true) :
    bodyBlock s true methodGroupLoot = (s, false, false) := by
  simp [bodyBlock, h]

/-- Body block pins for the first open. -/
theorem bodyBlock_pins :
    bodyBlock corpseTwo true methodGroupLoot =
        ({ corpseTwo with bodyProcessed := true }, true, false) ∧
      bodyBlock corpseTwo true methodNeedBeforeGreed =
        ({ corpseTwo with bodyProcessed := true }, true, true) ∧
      bodyBlock corpseTwo true methodRoundRobin =
        ({ corpseTwo with bodyProcessed := true }, false, false) ∧
      bodyBlock corpseTwo false methodGroupLoot =
        ({ corpseTwo with bodyProcessed := true }, false, false) := by
  decide

/-- NONE-permission viewers never join the looter set;
others join once (insert is idempotent). -/
theorem joinWindow_arms (s : LootState) (v : Nat) :
    joinWindow s v Permission.nonePerm = s ∧
      (joinWindow (joinWindow s v Permission.allPerm) v
        Permission.allPerm) = joinWindow s v Permission.allPerm := by
  refine ⟨rfl, ?_⟩
  simp [joinWindow, insertNat_idem]

/-- Chest open arms (pins, EXC-LOT-13 lazy fill modeled). -/
theorem openGoAction_pins :
    openGoAction true true true false true goReady =
        GoOpenAction.releaseOnly ∧
      openGoAction false true true false true goReady =
        GoOpenAction.fillFresh ∧
      openGoAction false true true false false goReady =
        GoOpenAction.serveOnly ∧
      openGoAction false true true false true goActivated =
        GoOpenAction.fillDependentOnly ∧
      openGoAction false true true true true goReady =
        GoOpenAction.releaseOnly := by decide

/-- Fishing bypasses range for holes and owned bobbers. -/
theorem openFishingAction_bypass :
    openFishingAction false true false true true goReady =
        GoOpenAction.fillFresh ∧
      openFishingAction false true false false true goReady =
        GoOpenAction.releaseOnly := by decide

/-- Fresh-fill opens flip the GO word to ACTIVATED. -/
theorem goStateAfterOpen_pins (w : Nat) :
    goStateAfterOpen GoOpenAction.fillFresh w = goActivated ∧
      goStateAfterOpen GoOpenAction.serveOnly w = w :=
  ⟨rfl, rfl⟩

/-- Bones open has no distance gate; first open fills. -/
theorem openBones_pins :
    openBones true true true false = (false, false, false) ∧
      openBones false false true false = (false, false, false) ∧
      openBones false true false false = (true, true, true) ∧
      openBones false true true true = (true, false, false) := by
  decide

/-! ## Window: slot resolution and takes (P-LOT-11..13) -/

/-- A plain unlooted slot resolves plain; a looted one
resolves to nothing. -/
theorem slotResolve_plain (s : LootState) (p : Nat)
    (items : List SlotItem) (h : s.items = plainSlot 7 :: items) :
    slotResolve s 0 p = some (plainSlot 7, SlotKind.plain) := by
  simp [slotResolve, h, plainSlot, slotOfGenerated, nthD]

/-- Looted plain slots never resolve (exactly-once read
side). -/
theorem slotResolve_looted_none (items : List SlotItem) (p : Nat) :
    slotResolve
        { lootStateDefault with
            items := { plainSlot 7 with isLooted := true } :: items }
        0 p = none := by
  simp [slotResolve, plainSlot, slotOfGenerated, nthD]

/-- The no-mark FFA quirk: an FFA item with no mark for the
viewer resolves as PLAIN (modeled as-is). -/
theorem slotResolve_ffa_no_mark_quirk (items : List SlotItem)
    (p : Nat) :
    slotResolve
        { lootStateDefault with items := ffaSlot 7 :: items } 0 p =
      some (ffaSlot 7, SlotKind.plain) := by
  simp [slotResolve, ffaSlot, plainSlot, slotOfGenerated, nthD,
    lookupNat, lootStateDefault]

/-- With an unlooted FFA mark the slot resolves as FFA; with
the mark looted it resolves to nothing for that viewer. -/
theorem slotResolve_ffa_mark_pins :
    slotResolve
        { lootStateDefault with
            items := [ffaSlot 7],
            playerFfaItems :=
              [(5, [{ index := 0, isLooted := false }])] } 0 5 =
        some (ffaSlot 7, SlotKind.ffa 0) ∧
      slotResolve
          { lootStateDefault with
              items := [ffaSlot 7],
              playerFfaItems :=
                [(5, [{ index := 0, isLooted := true }])] } 0 5 =
          none := by decide

/-- Quest-tail slots resolve through the viewer's marks by
position (pin). -/
theorem slotResolve_quest_pin :
    slotResolve
        { lootStateDefault with
            items := [plainSlot 1],
            questItems := [plainSlot 7],
            playerQuestItems :=
              [(5, [{ index := 0, isLooted := false }])] } 1 5 =
      some (plainSlot 7, SlotKind.quest 0) := by decide

/-- Take marks: plain non-FFA takes mark the shared slot
looted and decrement saturating; FFA takes never mark the
shared slot. -/
theorem applyTakeMarks_plain (s : LootState) (p slot : Nat) :
    (applyTakeMarks s p slot (plainSlot 7) SlotKind.plain).unlootedCount = s.unlootedCount - 1 ∧
        (applyTakeMarks s p slot (plainSlot 7) SlotKind.plain).items =
          modifyAt (fun q => { q with isLooted := true }) s.items
            slot := by
  simp [applyTakeMarks, plainSlot, slotOfGenerated]

/-- FFA takes leave the shared items untouched. -/
theorem applyTakeMarks_ffa_shared (s : LootState) (p slot : Nat) :
    (applyTakeMarks s p slot (ffaSlot 7) (SlotKind.ffa slot)).items =
      s.items := by
  simp [applyTakeMarks, ffaSlot, plainSlot, slotOfGenerated]

/-- The counter saturates at zero: taking from an empty
counter stays at zero. -/
theorem applyTakeMarks_saturates (p : Nat) :
    (applyTakeMarks lootStateDefault p 0 (plainSlot 7)
      SlotKind.plain).unlootedCount = 0 := by
  simp [applyTakeMarks, plainSlot, slotOfGenerated, lootStateDefault]

/-- Exactly-once, plain take: after a plain take, the same
slot resolves to nothing for every viewer. -/
theorem take_then_slotResolve_none (items : List SlotItem)
    (p viewer : Nat) :
    slotResolve
        (applyTakeMarks
          { lootStateDefault with
              items := plainSlot 7 :: items,
              unlootedCount := 3 }
          p 0 (plainSlot 7) SlotKind.plain) 0 viewer = none := by
  simp [applyTakeMarks, slotResolve, plainSlot, slotOfGenerated,
    modifyAt, nthD]

/-- Exactly-once, roll award: after a granted award on a
plain in-range slot, the slot resolves to nothing. -/
theorem award_then_slotResolve_none (items : List SlotItem)
    (viewer : Nat) :
    slotResolve
        (awardRollItem
          { lootStateDefault with
              items := plainSlot 7 :: items,
              unlootedCount := 3 }
          0 5 true true true true).1 0 viewer = none := by
  rw [awardRollItem_granted]
  simp [slotResolve, plainSlot, slotOfGenerated, modifyAt, nthD]

/-- Item-container resolution and its exactly-once take. -/
theorem itemSlotIn_pins :
    itemSlotIn corpseTwo 0 = some (plainSlot 100, false) ∧
      itemSlotIn corpseTwo 5 = none ∧
      itemSlotIn (markItemSlotTaken corpseTwo 0 false) 0 = none ∧
      (markItemSlotTaken corpseTwo 0 false).unlootedCount = 1 := by
  decide

/-- NONE takes refuse except pickpocket/skinning windows
(EXC-LOT-1, fixed Rust side). -/
theorem autostoreCreaturePermitted_pins :
    autostoreCreaturePermitted false false Permission.nonePerm =
        false ∧
      autostoreCreaturePermitted true false Permission.nonePerm =
        true ∧
      autostoreCreaturePermitted false true Permission.nonePerm =
        true ∧
      autostoreCreaturePermitted false false Permission.groupPerm =
        true := by decide

/-- Master steal guard blocks plain AND conditional kinds
(EXC-LOT-6 modeled side); quest/FFA kinds are exempt. -/
theorem masterBlocked_pins :
    masterBlocked (plainSlot 7) SlotKind.plain true = true ∧
      masterBlocked (plainSlot 7) (SlotKind.cond 0) true = true ∧
      masterBlocked (plainSlot 7) (SlotKind.quest 0) true = false ∧
      masterBlocked (plainSlot 7) (SlotKind.ffa 0) true = false ∧
      masterBlocked { plainSlot 7 with isUnderthreshold := true }
          SlotKind.plain true = false ∧
      masterBlocked (plainSlot 7) SlotKind.plain false = false := by
  decide

/-- Creature take gate order (pins): range, permission,
resolution, allowed, blocked, grant. -/
theorem creatureTakeVerdict_pins :
    creatureTakeVerdict false false false true true true true true
        (some (plainSlot 7, SlotKind.plain)) =
      TakeVerdict.errDidntKill ∧
    creatureTakeVerdict true false false false true true true true
        (some (plainSlot 7, SlotKind.plain)) =
      TakeVerdict.errTooFar ∧
    creatureTakeVerdict true false false true false true true true
        (some (plainSlot 7, SlotKind.plain)) =
      TakeVerdict.errDidntKill ∧
    creatureTakeVerdict true false false true true true true true
        none = TakeVerdict.errAlreadyLooted ∧
    creatureTakeVerdict true false false true true true false true
        (some (plainSlot 7, SlotKind.plain)) =
      TakeVerdict.errGrant ∧
    creatureTakeVerdict true false false true true true true true
        (some (plainSlot 7, SlotKind.plain)) =
      TakeVerdict.taken ∧
    creatureTakeVerdict true false false true true true true true
        (some ({ plainSlot 7 with isBlocked := true },
          SlotKind.quest 0)) = TakeVerdict.taken := by decide

/-- The master guard fires inside the full creature take
(pin). -/
theorem creatureTakeVerdictFull_master_pin :
    creatureTakeVerdictFull true false false true true true true
        true (some (plainSlot 7, SlotKind.plain)) true =
      TakeVerdict.errDidntKill ∧
    creatureTakeVerdictFull true false false true true true true
        true (some (plainSlot 7, SlotKind.plain)) false =
      TakeVerdict.taken := by decide

/-- GO take gates (pins, EXC-LOT-5a allowed gate modeled). -/
theorem goTakeVerdict_pins :
    goTakeVerdict false true true true true
        (some (plainSlot 7, SlotKind.plain)) =
      TakeVerdict.errDidntKill ∧
    goTakeVerdict true false true true true
        (some (plainSlot 7, SlotKind.plain)) =
      TakeVerdict.errTooFar ∧
    goTakeVerdict true true false true true
        (some (plainSlot 7, SlotKind.plain)) =
      TakeVerdict.errDidntKill ∧
    goTakeVerdict true true true true true
        (some (plainSlot 7, SlotKind.plain)) =
      TakeVerdict.taken := by decide

/-- Bones take has no distance or permission gates (pins). -/
theorem bonesTakeVerdict_pins :
    bonesTakeVerdict false true true true
        (some (plainSlot 7, SlotKind.plain)) =
      TakeVerdict.releaseWindow ∧
    bonesTakeVerdict true true true true
        (some (plainSlot 7, SlotKind.plain)) =
      TakeVerdict.taken := by decide

/-- Item take releases on a missing entry (pins). -/
theorem itemTakeVerdict_pins :
    itemTakeVerdict false true true (some (plainSlot 7, false)) =
        TakeVerdict.releaseWindow ∧
      itemTakeVerdict true true true (some (plainSlot 7, false)) =
        TakeVerdict.taken ∧
      itemTakeVerdict true true true none =
        TakeVerdict.errAlreadyLooted := by decide

/-! ## Window: releases (P-LOT-14, P-LOT-26, P-LOT-31) -/

/-- A fully-looted creature release removes the entry and
arms the 5s skinning head-start; the releaser leaves. -/
theorem creatureRelease_looted (s : LootState) (player : Nat)
    (gm : Bool) (now : Nat) (h : isLooted s = true) :
    creatureRelease s player gm now =
      ({ s with
          playersLooting := removeNat player s.playersLooting },
        { entryRemoved := true,
          skinningDeadline := some (now + skinningForOthersMs),
          rrCleared := false }) := by
  simp [creatureRelease, h]

/-- The skinning head-start is exactly 5 seconds. -/
theorem skinning_headstart : skinningForOthersMs = 5000 := rfl

/-- The round-robin releaser clears the pointer unless
grouped under master loot (EXC-LOT-11 silent clear). -/
theorem creatureRelease_rr (s : LootState) (player : Nat)
    (now : Nat) (h1 : isLooted s = false)
    (h2 : s.roundRobinPlayer = player) (h3 : player ≠ 0) :
    creatureRelease s player false now =
        ({ s with
            playersLooting := removeNat player s.playersLooting,
            roundRobinPlayer := 0 },
          { entryRemoved := false, skinningDeadline := none,
            rrCleared := true }) ∧
      (creatureRelease s player true now).2.rrCleared = false ∧
      (creatureRelease s player true now).1.roundRobinPlayer =
        player := by
  simp [creatureRelease, h1, h2, h3]

/-- Every creature release removes the releaser from the
looter set. -/
theorem creatureRelease_leaves (s : LootState) (player : Nat)
    (gm : Bool) (now : Nat) :
    memNat player
        (creatureRelease s player gm now).1.playersLooting =
      false := by
  unfold creatureRelease
  by_cases h : isLooted s = true
  · simp [h, memNat_removeNat]
  · by_cases hrr : s.roundRobinPlayer != 0 &&
        s.roundRobinPlayer = player && !gm
    · simp [h, hrr, memNat_removeNat]
    · simp [h, hrr, memNat_removeNat]

/-- Bones release clears in place when fully looted (the
entry survives as the body marker) and reports the flag. -/
theorem bonesRelease_looted (s : LootState) (player : Nat)
    (h : isLooted s = true) :
    bonesRelease s player =
      ({ clearLoot s with
          playersLooting :=
            removeNat player (clearLoot s).playersLooting }, true) := by
  simp [bonesRelease, h]

/-- A partial bones release only removes the viewer. -/
theorem bonesRelease_partial (s : LootState) (player : Nat)
    (h : isLooted s = false) :
    bonesRelease s player =
      ({ s with
          playersLooting := removeNat player s.playersLooting },
        false) := by
  simp [bonesRelease, h]

/-- Skinning materializes a personal empty state when the
body left no entry. -/
theorem skinningBodyState_arms (s : LootState) :
    skinningBodyState (some s) = s ∧
      skinningBodyState none =
        { lootStateDefault with personal := true } :=
  ⟨rfl, rfl⟩

/- Fixtures: GO runtime and template rows. -/
def goRt : GoRuntime :=
  { lootState := goActivated, uses := 0, cooldownUntil := 0 }

def goInfoChest : GoInfo :=
  { isChest := true, isHole := false, isFishingNode := false,
    spawnedByDefault := true, respawnDelay := 60, veinMin := 0,
    veinMax := 0, holeMin := 0, holeMax := 0, restockSecs := 0,
    consumable := false }

def goInfoHole : GoInfo :=
  { goInfoChest with isChest := false, isHole := true }

/-- Vein verdicts: maxed depletes, below-min re-arms, the
roll decides between. -/
theorem veinReleaseState_arms :
    veinReleaseState 5 2 5 50 10 = goJustDeactivated ∧
      veinReleaseState 1 2 5 50 99 = goReady ∧
      veinReleaseState 3 2 5 50 10 = goReady ∧
      veinReleaseState 3 2 5 50 90 = goJustDeactivated := by decide

/-- Deactivation scheduling: restock chests cool down,
delay-less statics re-arm, delayed statics despawn. -/
theorem goScheduleDeactivation_arms :
    goScheduleDeactivation goRt
        { goInfoChest with restockSecs := 120 } 1000 =
      ({ goRt with cooldownUntil := 1120, lootState := goNotReady },
        false) ∧
    goScheduleDeactivation goRt
        { goInfoChest with respawnDelay := 0 } 1000 =
      ({ goRt with lootState := goReady }, false) ∧
    goScheduleDeactivation goRt goInfoChest 1000 =
      ({ goRt with lootState := goJustDeactivated }, true) := by
  decide

/-- Hole release: uses increment; at threshold dynamic
pools deactivate while delay-less statics re-arm. -/
theorem goHoleRelease_arms :
    goHoleRelease goRt { goInfoHole with spawnedByDefault := false }
        1 =
      ({ goRt with uses := 1, lootState := goJustDeactivated },
        true) ∧
    goHoleRelease goRt
        { goInfoHole with respawnDelay := 0 } 1 =
      ({ goRt with uses := 1, lootState := goReady }, false) ∧
    goHoleRelease goRt goInfoHole 5 =
      ({ goRt with uses := 1, lootState := goReady }, false) := by
  decide

/-- The FFA temp-chest exception: unlooted FFA quest items
on a dynamic chest keep the entry and re-arm READY. -/
theorem goRelease_ffa_exception :
    goRelease goRt { goInfoChest with spawnedByDefault := false }
        (some { corpseTwo with hasFfaQuestItems := true }) 1000 50 10
        3 =
      { runtime := { goRt with lootState := goReady },
        entryRemoved := false, scheduleDespawn := false } := by
  decide

/-- A partial chest stays ACTIVATED with the 5-minute
cooldown and keeps its entry. -/
theorem goRelease_partial_chest :
    goRelease goRt goInfoChest (some corpseTwo) 1000 50 10 3 =
      { runtime := { goRt with
            lootState := goActivated,
            cooldownUntil := 1000 + chestPartialCooldownSecs },
        entryRemoved := false, scheduleDespawn := false } ∧
      chestPartialCooldownSecs = 300 := by decide

/-- A missing state on a plain (non-chest non-hole) window
deactivates and removes the entry. -/
theorem goRelease_missing_plain :
    goRelease goRt
        { goInfoChest with isChest := false } none 1000 50 10 3 =
      { runtime := { goRt with lootState := goJustDeactivated },
        entryRemoved := true, scheduleDespawn := false } := by decide

/-- Item release verdicts (pins): missing container rows
suppress the trailing packet, unknown bag slots keep,
temporary and fully-looted non-bag containers destroy. -/
theorem itemReleaseVerdict_pins :
    itemReleaseVerdict false true false false false =
        ItemReleaseVerdict.noTrailingRelease ∧
      itemReleaseVerdict true false false false false =
        ItemReleaseVerdict.keepContainer ∧
      itemReleaseVerdict true true false true true =
        ItemReleaseVerdict.destroyContainer ∧
      itemReleaseVerdict true true false true false =
        ItemReleaseVerdict.keepContainer ∧
      itemReleaseVerdict true true false false true =
        ItemReleaseVerdict.destroyContainer ∧
      itemReleaseVerdict true true true false true =
        ItemReleaseVerdict.keepContainer ∧
      itemReleaseVerdict true true false false false =
        ItemReleaseVerdict.keepContainer := by decide

/-! ## Window: money (P-LOT-15, floor split) -/

/-- Money needs an existing in-band target; live victims
pay only out of a pickpocket window. -/
theorem moneyAllowed_arms (a b c d : Bool) :
    moneyAllowed a b c d = (a && b && (!c || d)) := rfl

/-- Positive money permission forces target, band, and the
alive/pickpocket disjunction. -/
theorem moneyAllowed_true (a b c d : Bool)
    (h : moneyAllowed a b c d = true) :
    a = true ∧ b = true ∧ (c = false ∨ d = true) := by
  cases a <;> cases b <;> cases c <;> cases d <;> revert h <;> decide

/-- Solo money pays everything and zeroes the corpse. -/
theorem takeMoney_solo (s : LootState) (taker : Nat)
    (near : List Nat) :
    takeMoney s taker MoneyMode.soloFull near =
      ({ s with gold := 0 }, [(taker, s.gold)]) := by
  simp [takeMoney]

/-- Group money with nobody near pays nothing but still
zeroes the corpse. -/
theorem takeMoney_group_empty (s : LootState) (taker : Nat) :
    takeMoney s taker MoneyMode.groupSplit [] =
      ({ s with gold := 0 }, []) := by
  simp [takeMoney]

/-- Every group payout is the floor share to a listed near
member. -/
theorem takeMoney_group_per (s : LootState) (taker : Nat)
    (near : List Nat) (h : near ≠ []) (m amt : Nat)
    (hmem : (m, amt) ∈
      (takeMoney s taker MoneyMode.groupSplit near).2) :
    m ∈ near ∧ amt = s.gold / near.length := by
  simp only [takeMoney, List.isEmpty_iff, h, ↓reduceIte] at hmem
  simp only [List.mem_map] at hmem
  rcases hmem with ⟨x, hx, hpair⟩
  have h1 : m = x := congrArg Prod.fst hpair.symm
  subst h1
  exact ⟨hx, congrArg Prod.snd hpair.symm⟩

/-- The group payout list has one entry per near member. -/
theorem takeMoney_group_length (s : LootState) (taker : Nat)
    (near : List Nat) (h : near ≠ []) :
    (takeMoney s taker MoneyMode.groupSplit near).2.length =
      near.length := by
  simp [takeMoney, List.isEmpty_iff, h]

/-- Constant-map sums (helper for the split equation). -/
theorem sum_map_const (l : List Nat) (c : Nat) :
    (l.map (fun _ => c)).sum = l.length * c := by
  induction l with
  | nil => simp
  | cons a rest ih =>
      simp only [List.map_cons, List.sum_cons, List.length_cons, ih]
      ring

/-- The group split pays out exactly `n * (gold / n)`. -/
theorem takeMoney_group_sum (s : LootState) (taker : Nat)
    (near : List Nat) (h : near ≠ []) :
    ((takeMoney s taker MoneyMode.groupSplit near).2.map
        Prod.snd).sum = near.length * (s.gold / near.length) := by
  simp only [takeMoney, List.isEmpty_iff, h, ↓reduceIte, List.map_map]
  exact sum_map_const near _

/-- The remainder is destroyed: gold equals payouts plus
`gold % n`, and the corpse keeps none of it. -/
theorem takeMoney_group_split_eq (s : LootState) (taker : Nat)
    (near : List Nat) (h : near ≠ []) :
    s.gold =
        ((takeMoney s taker MoneyMode.groupSplit near).2.map
            Prod.snd).sum + s.gold % near.length ∧
      (takeMoney s taker MoneyMode.groupSplit near).1.gold = 0 ∧
      ((takeMoney s taker MoneyMode.groupSplit near).2.map
            Prod.snd).sum ≤ s.gold := by
  have hsum := takeMoney_group_sum s taker near h
  refine ⟨?_, by simp [takeMoney, List.isEmpty_iff, h], ?_⟩
  · rw [hsum]
    exact (Nat.div_add_mod s.gold near.length).symm
  · rw [hsum, Nat.mul_comm]
    exact Nat.div_mul_le_self _ _

/-- Zero gold pays zero shares (the `gold = 0` arm). -/
theorem takeMoney_group_zero_gold (taker : Nat)
    (near : List Nat) :
    ((takeMoney lootStateDefault taker MoneyMode.groupSplit near).2.map Prod.snd).sum = 0 ∧
      ∀ p ∈ (takeMoney lootStateDefault taker MoneyMode.groupSplit
          near).2, p.2 = 0 := by
  cases near with
  | nil => simp [takeMoney_group_empty]
  | cons a rest =>
      refine ⟨?_, ?_⟩
      · rw [takeMoney_group_sum _ _ _ (by simp)]
        simp [lootStateDefault]
      · intro p hp
        have hper := (takeMoney_group_per lootStateDefault taker
          (a :: rest) (by simp) p.1 p.2 (by simpa using hp)).2
        have hg : lootStateDefault.gold = 0 := rfl
        rw [hg, Nat.zero_div] at hper
        exact hper

/-- Money pays exactly once: taking from a zeroed corpse
pays zero (solo and group pins). -/
theorem takeMoney_twice_pays_zero (s : LootState) (taker : Nat) :
    (takeMoney (takeMoney s taker MoneyMode.soloFull []).1 taker
        MoneyMode.soloFull []).2 = [(taker, 0)] ∧
      ∀ p ∈ (takeMoney (takeMoney s taker
          MoneyMode.groupSplit [5, 9]).1 taker
          MoneyMode.groupSplit [5, 9]).2, p.2 = 0 := by
  refine ⟨by simp [takeMoney], ?_⟩
  intro p hp
  have hzero : (takeMoney s taker MoneyMode.groupSplit [5, 9]).1.gold
      = 0 := by simp [takeMoney]
  have hper := (takeMoney_group_per _ taker [5, 9] (by simp) p.1 p.2
    (by simpa using hp)).2
  rw [hzero] at hper
  simpa using hper

/-- Concrete split pin: `101` copper over two near members
pays `50` each and destroys `1`. -/
theorem takeMoney_split_pin :
    takeMoney corpseTwo 5 MoneyMode.groupSplit [5, 9] =
      ({ corpseTwo with gold := 0 }, [(5, 50), (9, 50)]) := by decide

/-! ## Window: master give (P-LOT-22) -/

/-- Master-give gate chain (pins, Rust order): master,
on-map, same group, window, creature target (EXC-LOT-4 GO
rejection modeled), reward distance, slot, allowed,
prototype, grant mapping. -/
theorem masterGiveVerdict_pins :
    masterGiveVerdict true true true true true true true true true
        GrantErr.ok = MasterGiveOutcome.given ∧
      masterGiveVerdict false true true true true true true true true
          GrantErr.ok = MasterGiveOutcome.errDidntKill ∧
      masterGiveVerdict true false true true true true true true true
          GrantErr.ok = MasterGiveOutcome.errPlayerNotFound ∧
      masterGiveVerdict true true false true true true true true true
          GrantErr.ok = MasterGiveOutcome.errMasterOther ∧
      masterGiveVerdict true true true false true true true true true
          GrantErr.ok = MasterGiveOutcome.errDidntKill ∧
      masterGiveVerdict true true true true false true true true true
          GrantErr.ok = MasterGiveOutcome.errDidntKill ∧
      masterGiveVerdict true true true true true false true true true
          GrantErr.ok = MasterGiveOutcome.errTooFar ∧
      masterGiveVerdict true true true true true true false true true
          GrantErr.ok = MasterGiveOutcome.releaseAndNotFound ∧
      masterGiveVerdict true true true true true true true false true
          GrantErr.ok = MasterGiveOutcome.errMasterOther ∧
      masterGiveVerdict true true true true true true true true true
          GrantErr.bagFull = MasterGiveOutcome.errMasterInvFull ∧
      masterGiveVerdict true true true true true true true true true
          GrantErr.unique = MasterGiveOutcome.errMasterUnique ∧
      masterGiveVerdict true true true true true true true true true
          GrantErr.other = MasterGiveOutcome.errMasterOther := by
  decide

/-- A master give zeroes the count, loots the slot, and
decrements saturating; gold is untouched. -/
theorem applyMasterGive_fields (s : LootState) (slot : Nat)
    (d : SlotItem) (h : slot < s.items.length) :
    (nthD (applyMasterGive s slot).items slot d).count = 0 ∧
      (nthD (applyMasterGive s slot).items slot d).isLooted = true ∧
      (applyMasterGive s slot).unlootedCount =
        s.unlootedCount - 1 ∧
      (applyMasterGive s slot).gold = s.gold := by
  unfold applyMasterGive
  refine ⟨?_, ?_, rfl, rfl⟩
  · dsimp
    rw [nthD_modifyAt_self _ _ _ _ h]
  · dsimp
    rw [nthD_modifyAt_self _ _ _ _ h]

/-- Exactly-once, master give: after a give on a plain
in-range slot, the slot resolves to nothing. -/
theorem masterGive_then_slotResolve_none (items : List SlotItem)
    (viewer : Nat) :
    slotResolve
        (applyMasterGive
          { lootStateDefault with
              items := plainSlot 7 :: items,
              unlootedCount := 3 }
          0) 0 viewer = none := by
  simp [applyMasterGive, slotResolve, plainSlot, slotOfGenerated,
    modifyAt, nthD]

end AzerothSpec.Loot
