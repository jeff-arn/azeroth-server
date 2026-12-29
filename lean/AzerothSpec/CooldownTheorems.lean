import Mathlib.Tactic
import AzerothSpec.Cooldown

/-!
CD cooldown/GCD theorems (CD seam, slice CD3) — proven properties of
the model in `AzerothSpec.Cooldown` (reqs GCD-1..GCD-5, CD-1..CD-9,
`agent-docs/spec-mapping.md`).

Every theorem here is about the Lean model only. No result assumes
anything about Rust or C++ code: fidelity of the model to
`cooldown.rs`/`cast.rs` is established by the slice-CD4 golden-trace
diff, not by extra assumptions in this file. The axiom audit for
every theorem below lives in `AzerothSpec.CooldownAxiomAudit`
(`#print axioms`); this file contains zero stub proofs.

Scope note (`Nat` time): the model counts time in unbounded `Nat`
milliseconds and agrees with the Rust `u32` clock while every
`now + duration` stays below `u32Span` (see the model file header).
The boundary and monotonicity results below are `Nat` statements
and hold without restriction inside the model; reading them as Rust
statements needs that scope bound, which CD4 traces enforce.

Named exceptions stay named, never silently closed. Where Rust and
the C++ oracle diverge, the theorems pin the modeled (Rust) side
only and say so: `moddedDuration_floor_zero_pin` (EXC-CD-9).
EXC-CD-8 is CLOSED by JEF-558 (single-mod choosing + fade fold-in:
`addCooldowns_plain_category_single_mod_pin`,
`addCooldowns_category_lookup` raw arm,
`addCooldowns_category_modded_lookup` zero arm,
`startEventCooldown_*single_mod_*` fade arms). EXC-GCD-4 is
CLOSED by JEF-558 GCD-4 (map-update subtraction, `gcdDuration_*`
pins below); EXC-CD-5 is CLOSED by JEF-558 CD-5
(`armGcdCategory_*` + `rearmAfterPlain_*` pins below); EXC-CD-10
is CLOSED by JEF-558 CD-10 (`rangedBonus_*` + `rearmAfterItem_*`
+ plain/fade augmented-arm pins below).
EXC-GCD-3 is CLOSED by 557-GCD3 (haste-scale
plus [1000, 1500] clamp, pinned by the `gcdDuration_haste_*` and
`gcdHasteApplies_*` theorems below). EXC-GCD-1 is closed (W2b):
both sides arm the GCD at cast start, pinned by the
`onCastExecuted` shape theorems together with the split-phase pins
below (`onCastFinished_*`, `resetGcd_*`, `start_finish_*`).
EXC-GCD-2 CLOSED by 557-GCD2: per-category map + gate
(`armGcd` emplace, `gcdActiveCat`, `resetGcd` per-category erase,
`castGate` per-category; different-category allow + same-category
deny pins below). EXC-GCD-6 CLOSED not-a-bug inside 557-GCD2: both
sides record nothing for zero-time (`armGcd_of_startRecoveryTime_zero`
pins agreement, not divergence).
EXC-GATE-7 is closed (JEF-559): the `castGate_*` theorems below
pin the silent-23 code on aura-triggered and cooldown-on-event
denies plus the GCD-half guard that keeps by-aura GCD-only
denies at 60.

Proof methods follow `AzerothSpec.XpTheorems`: `unfold`/`simp` with
`omega` for `Nat` ordering, `norm_num` for the `Rat` arithmetic in
spell-mod composition (which kernel reduction cannot evaluate),
and `decide` only on `Nat`/`Bool` computations. The model file
stays import-free; only this proofs file depends on Mathlib tactics.
-/
namespace AzerothSpec.Cooldown

/-- Fixture: a Stealth-shaped cooldown-on-event spell (CD-6) with
zero spell recovery and a positive category recovery, so both add
paths take the category-only permanent hold. Attributes carry the
cooldown-on-event bit and not the passive bit. -/
def holdSpell : SpellCooldownInfo where
  id := 100
  category := 7
  attributes := 0x0200_0000
  attributesEx3 := 0
  recoveryTime := 0
  categoryRecoveryTime := 1000
  startRecoveryCategory := 0
  startRecoveryTime := 1500

/-- Fixture: an ordinary timed spell with both recoveries positive,
no passive bit, no cooldown-on-event bit. -/
def plainSpell : SpellCooldownInfo where
  id := 101
  category := 7
  attributes := 0
  attributesEx3 := 0
  recoveryTime := 2000
  categoryRecoveryTime := 3000
  startRecoveryCategory := 0
  startRecoveryTime := 1500

/-- Fixture: a global-category spell (133) with a 1500 ms base,
the only shape whose GCD hastes (`Player.cpp:21842`). `dmgClass`
0 is neither melee nor ranged; attributes carry neither
uses-ranged-slot nor is-ability. -/
def globalSpell : SpellCooldownInfo where
  id := 104
  category := 7
  attributes := 0
  attributesEx3 := 0
  recoveryTime := 2000
  categoryRecoveryTime := 3000
  startRecoveryCategory := 133
  startRecoveryTime := 1500

/-- Fixture: an ordinary timed spell with no category, so the
two-key check (CD-2) reads the spell key alone. -/
def noCatSpell : SpellCooldownInfo where
  id := 102
  category := 0
  attributes := 0
  attributesEx3 := 0
  recoveryTime := 2000
  categoryRecoveryTime := 0
  startRecoveryCategory := 0
  startRecoveryTime := 1500

/-- Fixture: a passive spell (CD-4), for the forced-add bypass. -/
def passiveSpell : SpellCooldownInfo where
  id := 103
  category := 0
  attributes := 0x40
  attributesEx3 := 0
  recoveryTime := 2000
  categoryRecoveryTime := 0
  startRecoveryCategory := 0
  startRecoveryTime := 0

/-- Fixture: plainSpell recast as category 351 (the sole
`SCF_COOLDOWN_IS_GLOBAL` category in 1.12.1), for the CD-5
re-arm pins. -/
def flaggedSpell : SpellCooldownInfo where
  id := 101
  category := 351
  attributes := 0
  attributesEx3 := 0
  recoveryTime := 2000
  categoryRecoveryTime := 3000
  startRecoveryCategory := 0
  startRecoveryTime := 1500

/-- Fixture: plainSpell recast as a ranged-slot spell (EXC-CD-10),
for the ranged-bonus pins. -/
def rangedSpell : SpellCooldownInfo where
  id := 101
  category := 7
  attributes := 0x2
  attributesEx3 := 0
  recoveryTime := 2000
  categoryRecoveryTime := 3000
  startRecoveryCategory := 0
  startRecoveryTime := 1500

/-! ## Recorded constants -/

/-- The gate failure code stays exactly `FAILED_NOT_READY = 60`
(GCD-5). -/
theorem failedNotReady_eq : failedNotReady = 60 := rfl

/-- EXC-GATE-7 CLOSED (JEF-559): the named `FAILED_DONT_REPORT
= 23` record, now unified with the gate result by the
`castGate_*` theorems below. -/
theorem excGate7FailedDontReport_eq : excGate7FailedDontReport = 23 := rfl

/-- The two spell-mod op ids (GCD-2): COOLDOWN 11 and
GLOBAL_COOLDOWN 21. -/
theorem spellmod_ids :
    spellmodCooldown = 11 ∧ spellmodGlobalCooldown = 21 := ⟨rfl, rfl⟩

/-- The `Nat`-time scope bound is 2^32 milliseconds. -/
theorem u32Span_eq : u32Span = 2 ^ 32 := by norm_num [u32Span]

/-- The category key tag is the high bit. -/
theorem categoryKeyTag_eq : categoryKeyTag = 0x8000_0000 := rfl

/-- A plain timed entry is never permanent and records no item,
category, or spell (Rust `CooldownEntry::timed`). -/
theorem timedEntry_fields (expiry : Nat) :
    timedEntry expiry = ⟨expiry, 0, false, 0, 0⟩ := rfl

/-! ## Store algebra (`lookup`/`insert`/`remove`) -/

/-- Lookup in the empty store finds nothing. -/
theorem lookup_emptyStore (c k : Nat) : lookup emptyStore c k = none := by
  simp [lookup, emptyStore]

/-- Lookup at the just-inserted key returns the inserted entry
(`HashMap::insert` then `get`). -/
theorem lookup_insert_self (s : Store) (c k : Nat) (e : Entry) :
    lookup (insert s c k e) c k = some e := by
  simp [lookup, insert]

/-- After removal the key is gone. -/
theorem lookup_remove_self (s : Store) (c k : Nat) :
    lookup (remove s c k) c k = none := by
  simp only [lookup, remove, Option.map_eq_none_iff, List.find?_eq_none,
    List.mem_filter]
  intro a ha hmatch
  simp_all

/-- Removal at one key does not change lookup at any other key:
the filter only drops the removed key, which the other lookup
never matches. -/
theorem lookup_remove_other (s : Store) (c k c' k' : Nat)
    (h : ¬(c' = c ∧ k' = k)) :
    lookup (remove s c k) c' k' = lookup s c' k' := by
  induction s with
  | nil => rfl
  | cons a t ih =>
      by_cases hrem : (a.1 == c && a.2.1 == k) = true
      · have hremP : a.1 = c ∧ a.2.1 = k := by simpa using hrem
        have hfindP : ¬(a.1 = c' ∧ a.2.1 = k') := by
          rintro ⟨h1, h2⟩
          exact h ⟨by rw [← h1, hremP.1], by rw [← h2, hremP.2]⟩
        have hfind : (a.1 == c' && a.2.1 == k') = false := by
          simpa using hfindP
        simp only [remove, List.filter_cons, hrem, Bool.not_true,
          lookup, List.find?_cons, hfind]
        exact ih
      · have hremF : (a.1 == c && a.2.1 == k) = false := by simp_all
        by_cases hfind : (a.1 == c' && a.2.1 == k') = true
        · simp only [remove, List.filter_cons, hremF, Bool.not_false,
            ite_true, lookup, List.find?_cons, hfind]
        · have hfindF : (a.1 == c' && a.2.1 == k') = false := by simp_all
          simp only [remove, List.filter_cons, hremF, Bool.not_false,
            ite_true, lookup, List.find?_cons, hfindF]
          exact ih

/-- Insertion at one key does not change lookup at any other key. -/
theorem lookup_insert_other (s : Store) (c k c' k' : Nat) (e : Entry)
    (h : ¬(c' = c ∧ k' = k)) :
    lookup (insert s c k e) c' k' = lookup s c' k' := by
  have hheadP : ¬(c = c' ∧ k = k') := by
    rintro ⟨h1, h2⟩
    exact h ⟨h1.symm, h2.symm⟩
  have hhead : (c == c' && k == k') = false := by simpa using hheadP
  simp only [insert, lookup, List.find?_cons, hhead]
  exact lookup_remove_other s c k c' k' h

/-- Overwrite, not max (store level): inserting twice at one key
keeps the second entry exactly, whatever expiries say. -/
theorem lookup_insert_insert (s : Store) (c k : Nat) (e1 e2 : Entry) :
    lookup (insert (insert s c k e1) c k e2) c k = some e2 :=
  lookup_insert_self _ _ _ _

/-- Login seeding drops the caster wholesale: no key of that caster
survives `dropCaster`. -/
theorem lookup_dropCaster (s : Store) (c k : Nat) :
    lookup (dropCaster s c) c k = none := by
  simp only [dropCaster, lookup, Option.map_eq_none_iff,
    List.find?_eq_none, List.mem_filter]
  intro a ha hmatch
  simp_all

/-- Every category key carries the high-bit tag, so it is at least
the tag value. -/
theorem categoryKeyTag_le_categoryKey (cat : Nat) :
    categoryKeyTag ≤ categoryKey cat := by
  simp only [categoryKey]
  exact Nat.right_le_or

/-- A spell id below the tag never collides with a category key.
Every 1.12.1 spell id satisfies this by a wide margin; the add-path
lookup theorems take the resulting disequality as a hypothesis. -/
theorem ne_categoryKey_of_lt_tag {id cat : Nat}
    (h : id < categoryKeyTag) : id ≠ categoryKey cat := by
  intro heq
  have hge := categoryKeyTag_le_categoryKey cat
  omega

/-! ## CD-1 boundary strictness: `entryActive` -/

/-- CD-1 characterization: active exactly when permanent or the
clock is still strictly before expiry. -/
theorem entryActive_eq_true_iff (now : Nat) (e : Entry) :
    entryActive now e = true ↔ e.permanent = true ∨ now < e.expiryMs := by
  simp [entryActive]

/-- CD-1 characterization, inactive side: not permanent and the
clock has reached expiry. -/
theorem entryActive_eq_false_iff (now : Nat) (e : Entry) :
    entryActive now e = false ↔
      e.permanent = false ∧ e.expiryMs ≤ now := by
  simp [entryActive]

/-- Permanent entries are always active, at every clock value,
in particular arbitrarily far past their recorded expiry (CD-1,
CD-6 holds). -/
theorem entryActive_of_permanent (now : Nat) (e : Entry)
    (h : e.permanent = true) : entryActive now e = true := by
  simp [entryActive, h]

/-- Before expiry every entry blocks, permanent or not. -/
theorem entryActive_of_lt_expiry {now : Nat} {e : Entry}
    (h : now < e.expiryMs) : entryActive now e = true := by
  simp [entryActive, h]

/-- At its own expiry instant an entry blocks exactly when it is
permanent: the timed half has already switched off. -/
theorem entryActive_at_own_expiry (e : Entry) :
    entryActive e.expiryMs e = e.permanent := by
  simp [entryActive]

/-- Boundary DENIED (timed entry): one millisecond before expiry
the entry still blocks. -/
theorem entryActive_expiry_sub_one {e : Entry}
    (hp : e.permanent = false) (he : 1 ≤ e.expiryMs) :
    entryActive (e.expiryMs - 1) e = true := by
  simp [entryActive, hp]
  omega

/-- Boundary ALLOWED (timed entry): at the expiry instant the
entry no longer blocks (strict `>`, CD-1). -/
theorem entryActive_at_expiry_of_not_permanent {e : Entry}
    (hp : e.permanent = false) :
    entryActive e.expiryMs e = false := by
  simp [entryActive, hp]

/-- Boundary pair for plain timed entries, stated on the entry
constructor CD4 traces step: expiry − 1 blocks, expiry does not. -/
theorem timedEntry_boundary (expiry : Nat) (h : 1 ≤ expiry) :
    entryActive (expiry - 1) (timedEntry expiry) = true ∧
      entryActive expiry (timedEntry expiry) = false := by
  constructor
  · simp [entryActive, timedEntry]
    omega
  · simp [entryActive, timedEntry]

/-- A missing entry never blocks (either lookup key). -/
theorem optionActive_none (now : Nat) : optionActive now none = false :=
  rfl

/-- A present permanent entry blocks through the lookup form, at
every clock value. -/
theorem optionActive_of_permanent (now : Nat) (e : Entry)
    (h : e.permanent = true) : optionActive now (some e) = true :=
  entryActive_of_permanent now e h

/-- Activity is antitone in the clock: an entry active at a later
time was active at every earlier time. -/
theorem entryActive_antitone_now {n1 n2 : Nat} (h : n1 ≤ n2) (e : Entry)
    (ht : entryActive n2 e = true) : entryActive n1 e = true := by
  rcases (entryActive_eq_true_iff n2 e).mp ht with hp | he
  · exact (entryActive_eq_true_iff n1 e).mpr (Or.inl hp)
  · exact (entryActive_eq_true_iff n1 e).mpr (Or.inr (by omega))

/-- Once inactive, forever inactive (same entry, clock only moves
forward): expiry is terminal. Contrapositive of antitonicity. -/
theorem entryActive_eq_false_mono_now {n1 n2 : Nat} (h : n1 ≤ n2)
    (e : Entry) (hf : entryActive n1 e = false) :
    entryActive n2 e = false := by
  cases h2 : entryActive n2 e with
  | false => rfl
  | true =>
      have h1 := entryActive_antitone_now h e h2
      rw [hf] at h1
      simp at h1

/-- Lookup-form antitonicity in the clock. -/
theorem optionActive_antitone_now {n1 n2 : Nat} (h : n1 ≤ n2)
    (o : Option Entry) (ht : optionActive n2 o = true) :
    optionActive n1 o = true := by
  cases o with
  | none => simp [optionActive] at ht
  | some e => exact entryActive_antitone_now h e ht

/-- Lookup-form terminal expiry. -/
theorem optionActive_eq_false_mono_now {n1 n2 : Nat} (h : n1 ≤ n2)
    (o : Option Entry) (hf : optionActive n1 o = false) :
    optionActive n2 o = false := by
  cases h2 : optionActive n2 o with
  | false => rfl
  | true =>
      have h1 := optionActive_antitone_now h o h2
      rw [hf] at h1
      simp at h1

/-- Activity is monotone in the expiry (same permanent flag):
pushing expiry later never unblocks a blocked attempt. -/
theorem entryActive_mono_expiry {n : Nat} {e1 e2 : Entry}
    (hp : e1.permanent = e2.permanent) (he : e1.expiryMs ≤ e2.expiryMs)
    (ht : entryActive n e1 = true) : entryActive n e2 = true := by
  rcases (entryActive_eq_true_iff n e1).mp ht with hp1 | he1
  · exact (entryActive_eq_true_iff n e2).mpr
      (Or.inl (by rw [← hp]; exact hp1))
  · exact (entryActive_eq_true_iff n e2).mpr (Or.inr (by omega))

/-! ## GCD counter boundary: `gcdActive` -/

/-- The GCD gate characterization: blocking exactly while the
clock is strictly before `gcd_until`. -/
theorem gcdActive_eq_true_iff (u now : Nat) :
    gcdActive u now = true ↔ now < u := by
  simp [gcdActive]

/-- Boundary ALLOWED for `gcd_until`: at `now = gcd_until` the
cast is allowed (strict `>`, `cast.rs:124-127`). -/
theorem gcdActive_self (u : Nat) : gcdActive u u = false := by
  simp [gcdActive]

/-- Boundary DENIED for `gcd_until`: one millisecond before, the
GCD still blocks. -/
theorem gcdActive_sub_one {u : Nat} (h : 1 ≤ u) :
    gcdActive u (u - 1) = true := by
  simp [gcdActive]
  omega

/-- At or past `gcd_until` the GCD never blocks. -/
theorem gcdActive_eq_false_of_le {u now : Nat} (h : u ≤ now) :
    gcdActive u now = false := by
  simp [gcdActive, h]

/-- The never-armed counter (`0`, the Rust default) never blocks. -/
theorem gcdActive_zero (now : Nat) : gcdActive 0 now = false := by
  simp [gcdActive]

/-- GCD blocking is antitone in the clock. -/
theorem gcdActive_antitone_now {n1 n2 u : Nat} (h : n1 ≤ n2)
    (ht : gcdActive u n2 = true) : gcdActive u n1 = true := by
  simp [gcdActive] at ht ⊢
  omega

/-- Once the GCD has lapsed it stays lapsed (fixed counter). -/
theorem gcdActive_eq_false_mono_now {n1 n2 u : Nat} (h : n1 ≤ n2)
    (hf : gcdActive u n1 = false) : gcdActive u n2 = false := by
  cases h2 : gcdActive u n2 with
  | false => rfl
  | true =>
      have h1 := gcdActive_antitone_now h h2
      rw [hf] at h1
      simp at h1

/-- GCD blocking is monotone in the counter: a later `gcd_until`
blocks whenever an earlier one does. -/
theorem gcdActive_mono_until {u1 u2 n : Nat} (h : u1 ≤ u2)
    (ht : gcdActive u1 n = true) : gcdActive u2 n = true := by
  simp [gcdActive] at ht ⊢
  omega

/-! ## GCD-2/GCD-4 spell-mod arithmetic: `moddedDuration` -/

/-- Spell-mod composition factors: flat adds first, then the
percent scales the shifted base, `(base + flat) * (1 + pct/100)`
(Rust `spell_mod_apply`). No monotonicity in `raw` is claimed from
this: at `pct < -100` the factor is negative, so a larger raw
duration can mod down further; only `now`-monotonicity of the
resulting expiries holds in general. -/
theorem spellModApply_factor (base : Rat) (flat pct : Int) :
    spellModApply base flat pct =
      (base + (flat : Rat)) * (1 + (pct : Rat) / 100) := by
  unfold spellModApply
  ring

/-- The truncating cast of a natural value is itself. -/
theorem truncToNat_natCast (n : Nat) : truncToNat (n : Rat) = n := by
  simp [truncToNat, ratFloor]

/-- GCD-4: a non-player caster gets the raw duration back, whatever
sums the caller collected. -/
theorem moddedDuration_of_not_player (sp : SpellCooldownInfo)
    (mods : SpellModSums) (raw : Nat) :
    moddedDuration false sp mods raw = raw := by
  simp [moddedDuration, truncToNat, ratFloor]

/-- The ignore-caster-modifiers bit also returns the raw duration,
for either caster kind. -/
theorem moddedDuration_of_ignoresCasterMods (sp : SpellCooldownInfo)
    (mods : SpellModSums) (raw : Nat) (ip : Bool)
    (h : ignoresCasterMods sp = true) :
    moddedDuration ip sp mods raw = raw := by
  simp [moddedDuration, h, truncToNat, ratFloor]

/-- Zero collected sums leave a player duration unchanged. -/
theorem moddedDuration_of_zero_mods (sp : SpellCooldownInfo) (raw : Nat) :
    moddedDuration true sp ⟨0, 0⟩ raw = raw := by
  simp [moddedDuration, spellModApply, truncToNat, ratFloor]

/-- Flat-mod pin by computation: `+100` flat on a 1000 ms raw value
gives 1100 for a player caster. This is the mod the hold asymmetry
pins below distinguish between applied and unapplied. -/
theorem moddedDuration_flat_pin :
    moddedDuration true holdSpell ⟨100, 0⟩ 1000 = 1100 := by
  norm_num [moddedDuration, holdSpell, ignoresCasterMods, spellModApply,
    truncToNat, ratFloor, attrEx3IgnoreCasterModifiers]

/-- EXC-CD-9 pin (Rust side only): a flat sum that drives the value
negative floors to `0` through the Rust-only `.max(0.0)` tail. C++
has no such floor on the cooldown path; this theorem asserts the
modeled Rust value and does not close that gap. -/
theorem moddedDuration_floor_zero_pin :
    moddedDuration true plainSpell ⟨-3000, 0⟩ 2000 = 0 := by
  norm_num [moddedDuration, plainSpell, ignoresCasterMods, spellModApply,
    truncToNat, ratFloor, attrEx3IgnoreCasterModifiers]

/-- GCD-2 for non-players: the GCD duration is the raw
`start_recovery_time`, whatever the haste reads — creatures ride
`SpellCaster::AddGCD` with no haste (`SpellCaster.cpp:2111-2118`). -/
theorem gcdDuration_of_not_player (sp : SpellCooldownInfo)
    (mods : SpellModSums) (haste : Rat) :
    gcdDuration false sp mods haste = sp.startRecoveryTime := by
  unfold gcdDuration gcdHasteApplies
  rw [moddedDuration_of_not_player]
  simp

/-- EXC-GCD-3 CLOSED (haste gate applies): global category, modded
1500, player, non-melee/ranged, no slot/ability bits. -/
theorem gcdHasteApplies_true_pin :
    gcdHasteApplies true globalSpell 1500 = true := by
  decide

/-- EXC-GCD-3 CLOSED (gate rejects non-global): a startcat-1 spell
never hastes, even at modded 1500. -/
theorem gcdHasteApplies_nonglobal_pin :
    gcdHasteApplies true plainSpell 1500 = false := by
  decide

/-- EXC-GCD-3 CLOSED (gate rejects creatures): a global spell on a
non-player never hastes. -/
theorem gcdHasteApplies_creature_pin :
    gcdHasteApplies false globalSpell 1500 = false := by
  decide

/-- EXC-GCD-3 CLOSED (gate rejects melee): a melee global spell
never hastes. -/
theorem gcdHasteApplies_melee_pin :
    gcdHasteApplies true { globalSpell with dmgClass := 2 } 1500 = false := by
  decide

/-- EXC-GCD-3 CLOSED (gate rejects uses-ranged-slot): a slotted
global spell never hastes. -/
theorem gcdHasteApplies_slot_pin :
    gcdHasteApplies true { globalSpell with attributes := 0x2 } 1500 = false := by
  decide

/-- EXC-GCD-3 CLOSED (gate reads the modded value): a modded 900
never hastes, even global. -/
theorem gcdHasteApplies_modded_pin :
    gcdHasteApplies true globalSpell 900 = false := by
  decide

/-- EXC-GCD-3 CLOSED (haste 0.5) + EXC-GCD-4 CLOSED (tick):
1500 scales to 750, clamped to the 1000 floor, minus the 100 ms
map-update tick. -/
theorem gcdDuration_haste_half_pin :
    gcdDuration true globalSpell ⟨0, 0⟩ (1/2) = 900 := by
  norm_num [gcdDuration, gcdHasteApplies, moddedDuration, globalSpell,
    spellModApply, truncToNat, ratFloor, ignoresCasterMods,
    attrEx3IgnoreCasterModifiers, spellcategoryGlobal, gcdHasteBase,
    gcdHasteMin, dmgClassMelee, dmgClassRanged, attrUsesRangedSlot,
    attrIsAbility, mapUpdateInterval]

/-- EXC-GCD-3 CLOSED (haste 2.0) + EXC-GCD-4 CLOSED (tick):
1500 scales to 3000, clamped to the 1500 ceiling, minus the
100 ms tick. -/
theorem gcdDuration_haste_double_pin :
    gcdDuration true globalSpell ⟨0, 0⟩ 2 = 1400 := by
  norm_num [gcdDuration, gcdHasteApplies, moddedDuration, globalSpell,
    spellModApply, truncToNat, ratFloor, ignoresCasterMods,
    attrEx3IgnoreCasterModifiers, spellcategoryGlobal, gcdHasteBase,
    gcdHasteMin, dmgClassMelee, dmgClassRanged, attrUsesRangedSlot,
    attrIsAbility, mapUpdateInterval]

/-- EXC-GCD-3 CLOSED (haste 1.0) + EXC-GCD-4 CLOSED (tick):
1500 stays 1500 through haste, minus the 100 ms tick. -/
theorem gcdDuration_haste_one_pin :
    gcdDuration true globalSpell ⟨0, 0⟩ 1 = 1400 := by
  norm_num [gcdDuration, gcdHasteApplies, moddedDuration, globalSpell,
    spellModApply, truncToNat, ratFloor, ignoresCasterMods,
    attrEx3IgnoreCasterModifiers, spellcategoryGlobal, gcdHasteBase,
    gcdHasteMin, dmgClassMelee, dmgClassRanged, attrUsesRangedSlot,
    attrIsAbility, mapUpdateInterval]

/-- EXC-GCD-3 CLOSED (non-global ignores haste) + EXC-GCD-4
CLOSED (tick): a startcat-1 1500-base spell ignores haste and
records 1400 (the `gcd-mod` golden shape mods to 900 instead,
800 after the tick; haste-independence is unaffected by the
subtraction). -/
theorem gcdDuration_nonglobal_ignores_haste_pin :
    gcdDuration true plainSpell ⟨0, 0⟩ (1/2) = 1400 := by
  norm_num [gcdDuration, gcdHasteApplies, moddedDuration, plainSpell,
    spellModApply, truncToNat, ratFloor, ignoresCasterMods,
    attrEx3IgnoreCasterModifiers, spellcategoryGlobal, gcdHasteBase,
    mapUpdateInterval]

/-- The map-update tick is the oracle `MapUpdateInterval` default
(`World.cpp:573`). -/
theorem mapUpdateInterval_eq : mapUpdateInterval = 100 := rfl

/-- EXC-GCD-4 CLOSED (player subtraction): a plain 1500-base
player GCD records 1400. -/
theorem gcdDuration_player_subtracts_pin :
    gcdDuration true plainSpell ⟨0, 0⟩ 1 = 1400 := by
  norm_num [gcdDuration, gcdHasteApplies, moddedDuration, plainSpell,
    spellModApply, truncToNat, ratFloor, ignoresCasterMods,
    attrEx3IgnoreCasterModifiers, spellcategoryGlobal, gcdHasteBase,
    mapUpdateInterval]

/-- EXC-GCD-4 CLOSED (creatures exempt): the same spell on a
non-player records the full 1500 (`SpellCaster::AddGCD` has no
subtraction). -/
theorem gcdDuration_creature_no_subtract_pin :
    gcdDuration false plainSpell ⟨0, 0⟩ 1 = 1500 := by
  norm_num [gcdDuration, gcdHasteApplies, moddedDuration, plainSpell,
    spellModApply, truncToNat, ratFloor, ignoresCasterMods,
    attrEx3IgnoreCasterModifiers, spellcategoryGlobal, gcdHasteBase,
    mapUpdateInterval]

/-- EXC-GCD-4 CLOSED (zero stays zero): a duration modded to zero
skips the subtraction (the C++ `< 1` early return,
`Player.cpp:21853-21854`), preserving the EXC-GCD-6 agreement. -/
theorem gcdDuration_zero_stays_zero_pin :
    gcdDuration true plainSpell ⟨-1500, 0⟩ 1 = 0 := by
  norm_num [gcdDuration, gcdHasteApplies, moddedDuration, plainSpell,
    spellModApply, truncToNat, ratFloor, ignoresCasterMods,
    attrEx3IgnoreCasterModifiers, spellcategoryGlobal, gcdHasteBase,
    mapUpdateInterval]

/-- EXC-GCD-4 CLOSED (floor at 1): a 50 ms player duration bottoms
out at 1, never zero or negative (`Player.cpp:21859-21860`). -/
theorem gcdDuration_min_one_pin :
    gcdDuration true { plainSpell with startRecoveryTime := 50 } ⟨0, 0⟩ 1
      = 1 := by
  norm_num [gcdDuration, gcdHasteApplies, moddedDuration, plainSpell,
    spellModApply, truncToNat, ratFloor, ignoresCasterMods,
    attrEx3IgnoreCasterModifiers, spellcategoryGlobal, gcdHasteBase,
    mapUpdateInterval]

/-! ## GCD-1/GCD-3 arming: `armGcd` per-category emplace -/

/-- GCD-1: triggered casts skip the GCD entirely — the store is
returned unchanged, whatever the spell would have armed. -/
theorem armGcd_of_triggered (g : GcdStore) (c now : Nat) (ip : Bool)
    (sp : SpellCooldownInfo) (mods : SpellModSums) (haste : Rat) :
    armGcd g c now true ip sp mods haste = g := by
  simp [armGcd]

/-- EXC-GCD-6 CLOSED not-a-bug (agreement pin): a spell with
`start_recovery_time = 0` arms nothing, even untriggered, on both
sides (`SpellCaster.cpp:2111-2115` + `Player.cpp:21853-21854`
return pre-record; Rust `start_recovery_time > 0` gate agrees).
A `+flat` GCD mod on such a spell is discarded by this gate. -/
theorem armGcd_of_startRecoveryTime_zero (g : GcdStore) (c now : Nat)
    (ip : Bool) (sp : SpellCooldownInfo) (mods : SpellModSums)
    (haste : Rat) (h : sp.startRecoveryTime = 0) :
    armGcd g c now false ip sp mods haste = g := by
  simp [armGcd, h]

/-- GCD-1/GCD-3 armed value, absent-or-expired case: with no ACTIVE
same-category entry, the arm inserts `now + gcd` for that
category. -/
theorem armGcd_armed_absent (g : GcdStore) (c now : Nat) (ip : Bool)
    (sp : SpellCooldownInfo) (mods : SpellModSums) (haste : Rat)
    (h : sp.startRecoveryTime ≠ 0)
    (ha : getGcdCat g c sp.startRecoveryCategory ≤ now) :
    getGcdCat (armGcd g c now false ip sp mods haste) c sp.startRecoveryCategory =
      now + gcdDuration ip sp mods haste := by
  have hnot : ¬ now < getGcdCat g c sp.startRecoveryCategory := Nat.not_lt.mpr ha
  simp [armGcd, h, hnot]
  simp [getGcdCat]

/-- Emplace preservation (C++ `emplace` no-overwrite, pinned by
the GCD-4 latent pin): with an ACTIVE same-category entry, the
arm keeps the old expiry, never overwriting down (or up). -/
theorem armGcd_preserve_active (g : GcdStore) (c now : Nat) (ip : Bool)
    (sp : SpellCooldownInfo) (mods : SpellModSums) (haste : Rat)
    (h : sp.startRecoveryTime ≠ 0)
    (ha : now < getGcdCat g c sp.startRecoveryCategory) :
    armGcd g c now false ip sp mods haste = g := by
  simp [armGcd, h, ha]

/-- Ordering: an armed category expiry is never before the arming
instant (absent case inserts `now + dur`; active case preserves an
expiry `> now`). -/
theorem now_le_armGcd_armed (g : GcdStore) (c now : Nat) (ip : Bool)
    (sp : SpellCooldownInfo) (mods : SpellModSums) (haste : Rat)
    (h : sp.startRecoveryTime ≠ 0) :
    now ≤ getGcdCat (armGcd g c now false ip sp mods haste) c sp.startRecoveryCategory := by
  by_cases ha : now < getGcdCat g c sp.startRecoveryCategory
  · rw [armGcd_preserve_active g c now ip sp mods haste h ha]
    omega
  · have hale : getGcdCat g c sp.startRecoveryCategory ≤ now :=
      Nat.le_of_not_gt ha
    rw [armGcd_armed_absent g c now ip sp mods haste h hale]
    omega

/-- Ordering boundary, absent case: the armed category equals the
arming instant exactly when the duration modded to `0` — the cast
is then immediately re-castable (GCD-3 floor outcome). -/
theorem armGcd_armed_absent_eq_now_iff (g : GcdStore) (c now : Nat)
    (ip : Bool) (sp : SpellCooldownInfo) (mods : SpellModSums) (haste : Rat)
    (h : sp.startRecoveryTime ≠ 0)
    (ha : getGcdCat g c sp.startRecoveryCategory ≤ now) :
    getGcdCat (armGcd g c now false ip sp mods haste) c sp.startRecoveryCategory = now ↔
      gcdDuration ip sp mods haste = 0 := by
  rw [armGcd_armed_absent g c now ip sp mods haste h ha]
  omega

/-- With a positive modded duration, the just-armed category (absent
case) blocks an immediate same-category recast. -/
theorem gcdActiveCat_armGcd_of_pos (g : GcdStore) (c now : Nat)
    (ip : Bool) (sp : SpellCooldownInfo) (mods : SpellModSums) (haste : Rat)
    (hs : sp.startRecoveryTime ≠ 0)
    (ha : getGcdCat g c sp.startRecoveryCategory ≤ now)
    (h : 0 < gcdDuration ip sp mods haste) :
    gcdActiveCat (armGcd g c now false ip sp mods haste) c sp.startRecoveryCategory now = true := by
  rw [gcdActiveCat, gcdActive, armGcd_armed_absent g c now ip sp mods haste hs ha]
  simp
  omega

/-- With a zero modded duration, the absent-case insert leaves
`expiry = now`, which the strict gate reads as ready. -/
theorem gcdActiveCat_armGcd_of_zero (g : GcdStore) (c now : Nat)
    (ip : Bool) (sp : SpellCooldownInfo) (mods : SpellModSums) (haste : Rat)
    (hs : sp.startRecoveryTime ≠ 0)
    (ha : getGcdCat g c sp.startRecoveryCategory ≤ now)
    (h : gcdDuration ip sp mods haste = 0) :
    gcdActiveCat (armGcd g c now false ip sp mods haste) c
      sp.startRecoveryCategory now = false := by
  rw [gcdActiveCat, gcdActive, armGcd_armed_absent g c now ip sp mods haste hs ha, h]
  simp

/-- Emplace, not overwrite, pin (CLOSED GCD-2; emplace preserved
by the GCD-4 latent pin): an ACTIVE category at 10000 is
preserved by a fresh cast that would otherwise arm
`100 + 1400 = 1500` (never shrunk; old scalar
`armGcd_shrink_pin` falsified by the map). -/
theorem armGcd_preserve_pin :
    getGcdCat (armGcd [(0, 0, 10000)] 0 100 false false holdSpell ⟨0, 0⟩ 1) 0 0 = 10000 := by
  norm_num [armGcd, getGcdCat, gcdDuration, gcdHasteApplies, moddedDuration,
    holdSpell, truncToNat, ratFloor, spellcategoryGlobal, gcdHasteBase]

/-- Zero-duration absent pin: a `-1500` flat GCD mod on a 1500 ms
base inserts `now` when the category is absent. -/
theorem armGcd_zero_duration_absent_pin :
    getGcdCat (armGcd [] 0 5000 false true plainSpell ⟨-1500, 0⟩ 1) 0 0 = 5000 := by
  norm_num [armGcd, getGcdCat, gcdDuration, gcdHasteApplies, moddedDuration,
    plainSpell, spellModApply, truncToNat, ratFloor, ignoresCasterMods,
    attrEx3IgnoreCasterModifiers, spellcategoryGlobal, gcdHasteBase]

/-- Different categories do not interfere: arming category 2 leaves
a category-1 expiry untouched. -/
theorem armGcd_different_category_pin :
    getGcdCat (armGcd [(0, 1, 1500)] 0 1000 false true
      { plainSpell with startRecoveryCategory := 2 } ⟨0, 0⟩ 1) 0 1 = 1500 := by
  norm_num [armGcd, getGcdCat, gcdDuration, gcdHasteApplies, moddedDuration,
    plainSpell, truncToNat, ratFloor, ignoresCasterMods,
    attrEx3IgnoreCasterModifiers, spellcategoryGlobal, gcdHasteBase]

/-- EXC-GCD-3 CLOSED (arm with haste) + EXC-GCD-4 CLOSED
(tick): arming a global 1500-base spell at haste 0.5 inserts
`now + 900` (the clamped floor minus the map-update tick). -/
theorem armGcd_haste_half_pin :
    getGcdCat (armGcd [] 0 2000 false true globalSpell ⟨0, 0⟩ (1/2)) 0 133
      = 2900 := by
  norm_num [armGcd, getGcdCat, gcdDuration, gcdHasteApplies, moddedDuration,
    globalSpell, spellModApply, truncToNat, ratFloor, ignoresCasterMods,
    attrEx3IgnoreCasterModifiers, spellcategoryGlobal, gcdHasteBase,
    gcdHasteMin, dmgClassMelee, dmgClassRanged, attrUsesRangedSlot,
    attrIsAbility, mapUpdateInterval]

/-- The category flag constant (`SpellDefines.h:1235`). -/
theorem scfCooldownIsGlobal_eq : scfCooldownIsGlobal = 0x2 := rfl

/-- Exactly one 1.12.1 category carries the flag: 351 (first-hand
`SpellCategory.dbc` read: 166 rows, one flagged). -/
theorem spellCategoryFlags_351_pin :
    spellCategoryFlags 351 = scfCooldownIsGlobal := by decide

/-- Ordinary categories (e.g. 7) carry no flag: the C++ lookup
misses and no arm fires. -/
theorem spellCategoryFlags_other_pin :
    spellCategoryFlags 7 = 0 := by decide

/-- EXC-CD-5 CLOSED (flagged arm): a flagged category with a
recorded spell recovery emplaces the GLOBAL GCD — raw `recTime`
(`5000 + 2000`), never minus the map-update tick. -/
theorem armGcdCategory_flagged_arms_pin :
    getGcdCat (armGcdCategory [] 0 5000 true 351 2000) 0 133 = 7000 := by
  decide

/-- EXC-CD-5 CLOSED (unflagged skip): an unflagged category
records nothing. -/
theorem armGcdCategory_unflagged_skips_pin :
    armGcdCategory [] 0 5000 true 7 2000 = [] := by
  decide

/-- EXC-CD-5 CLOSED (player-only): the re-arm is a `Player`
tail — a non-player records nothing, matching
`SpellCaster::AddGCD` (no tail there). -/
theorem armGcdCategory_creature_skips_pin :
    armGcdCategory [] 0 5000 false 351 2000 = [] := by
  decide

/-- EXC-CD-5 CLOSED (needs a recorded recovery): zero `recTime`
(the add recorded no spell entry) records nothing. -/
theorem armGcdCategory_zero_rec_skips_pin :
    armGcdCategory [] 0 5000 true 351 0 = [] := by
  decide

/-- EXC-CD-5 CLOSED (emplace preserves): an ACTIVE 133 expiry is
kept, never overwritten down by the category re-arm. -/
theorem armGcdCategory_preserves_active_pin :
    armGcdCategory [(0, 133, 9000)] 0 5000 true 351 2000
      = [(0, 133, 9000)] := by
  decide

/-- EXC-CD-5 CLOSED (emplace inserts when expired): an expired
133 entry is replaced by `now + recTime`. -/
theorem armGcdCategory_overwrites_expired_pin :
    getGcdCat (armGcdCategory [(0, 133, 4000)] 0 5000 true 351 2000) 0 133
      = 7000 := by
  decide

/-- EXC-CD-5 CLOSED (no floor on this path): a 50 ms recorded
recovery arms `now + 50` exactly — the GCD-4 min-1 floor is an
`AddGCD`-only rule and never applies to the category re-arm. -/
theorem armGcdCategory_no_subtraction_pin :
    getGcdCat (armGcdCategory [] 0 5000 true 351 50) 0 133 = 5050 := by
  decide

/-- EXC-CD-5 CLOSED (plain-path fold): a flagged category with a
recorded spell recovery re-arms 133 through the add fold
(`2000` recorded, `0 + 2000`). -/
theorem rearmAfterPlain_flagged_arms_pin :
    getGcdCat (rearmAfterPlain [] emptyStore 0 0 true flaggedSpell
      ⟨0, 0⟩ none) 0 133 = 2000 := by
  norm_num [rearmAfterPlain, armGcdCategory, spellCategoryFlags,
    scfCooldownIsGlobal, spellcategoryGlobal, getGcdCat,
    unexpiredGuardBlocks, isPassive, cooldownOnEvent, lookup, emptyStore,
    moddedDuration, spellModApply, truncToNat, ratFloor, ignoresCasterMods,
    flaggedSpell, attrPassive, attrCooldownOnEvent,
    attrEx3IgnoreCasterModifiers]

/-- EXC-CD-5 CLOSED (plain-path fold, unflagged): an unflagged
category leaves the GCD store untouched. -/
theorem rearmAfterPlain_unflagged_no_arm_pin :
    rearmAfterPlain [] emptyStore 0 0 true plainSpell ⟨0, 0⟩ none = [] := by
  norm_num [rearmAfterPlain, armGcdCategory, spellCategoryFlags,
    scfCooldownIsGlobal, spellcategoryGlobal, getGcdCat,
    unexpiredGuardBlocks, isPassive, cooldownOnEvent, lookup, emptyStore,
    moddedDuration, spellModApply, truncToNat, ratFloor, ignoresCasterMods,
    plainSpell, attrPassive, attrCooldownOnEvent,
    attrEx3IgnoreCasterModifiers]

/-- EXC-CD-5 CLOSED (plain-path fold, passive): a passive add
records nothing and re-arms nothing. -/
theorem rearmAfterPlain_passive_skips_pin :
    rearmAfterPlain [] emptyStore 0 0 true passiveSpell ⟨0, 0⟩ none
      = [] := by
  norm_num [rearmAfterPlain, isPassive, passiveSpell, attrPassive]

/-- EXC-CD-5 CLOSED (plain-path fold, on-event): an unforced
cooldown-on-event add takes the permanent hold path (C++ returns
before the tail), so no re-arm fires. -/
theorem rearmAfterPlain_permanent_skips_pin :
    rearmAfterPlain [] emptyStore 0 0 true holdSpell ⟨0, 0⟩ none = [] := by
  norm_num [rearmAfterPlain, isPassive, unexpiredGuardBlocks,
    cooldownOnEvent, lookup, emptyStore, holdSpell, attrPassive,
    attrCooldownOnEvent]

/-- EXC-CD-5 CLOSED (plain-path fold, guard): a blocked add
re-arms nothing — the store (and the GCD) stays untouched. -/
theorem rearmAfterPlain_guard_blocks_pin :
    rearmAfterPlain [] (insert emptyStore 0 101 ⟨5000, 0, false, 7, 101⟩)
      0 0 true flaggedSpell ⟨0, 0⟩ none = [] := by
  norm_num [rearmAfterPlain, unexpiredGuardBlocks, isPassive, lookup,
    insert, emptyStore, flaggedSpell, attrPassive]

/-- Per-category activity pins: same category active blocks,
different category does not (the CLOSED GCD-2 shape). -/
theorem gcdActiveCat_same_active_pin :
    gcdActiveCat [(0, 1, 1500)] 0 1 1000 = true := by decide
theorem gcdActiveCat_different_inactive_pin :
    gcdActiveCat [(0, 1, 1500)] 0 2 1000 = false := by decide

/-! ## CD-2 two-key check: `hasCooldown` -/

/-- The empty store blocks nothing, through either key. -/
theorem hasCooldown_emptyStore (now c : Nat) (sp : SpellCooldownInfo)
    (ie : Option Nat) (rows : List ItemSpellRow) :
    hasCooldown emptyStore now c sp ie rows = false := by
  simp [hasCooldown, optionActive, lookup, emptyStore]

/-- An active spell-key entry blocks, whatever the category key
says. -/
theorem hasCooldown_of_spell_active (s : Store) (now c : Nat)
    (sp : SpellCooldownInfo) (ie : Option Nat) (rows : List ItemSpellRow)
    (ht : optionActive now (lookup s c sp.id) = true) :
    hasCooldown s now c sp ie rows = true := by
  simp [hasCooldown, ht]

/-- An active entry under a nonzero effective category blocks,
whatever the spell key says. The effective category is the CD-3
picked one. -/
theorem hasCooldown_of_category_active (s : Store) (now c : Nat)
    (sp : SpellCooldownInfo) (ie : Option Nat) (rows : List ItemSpellRow)
    (hcat : (cooldownDurations sp ie rows).category ≠ 0)
    (ht : optionActive now
      (lookup s c (categoryKey (cooldownDurations sp ie rows).category)) =
        true) :
    hasCooldown s now c sp ie rows = true := by
  simp [hasCooldown, ht, hcat]

/-- Both keys inactive (or no effective category) means no block. -/
theorem hasCooldown_eq_false_of_inactive (s : Store) (now c : Nat)
    (sp : SpellCooldownInfo) (ie : Option Nat) (rows : List ItemSpellRow)
    (h1 : optionActive now (lookup s c sp.id) = false)
    (h2 : (cooldownDurations sp ie rows).category = 0 ∨
      optionActive now
        (lookup s c (categoryKey (cooldownDurations sp ie rows).category)) =
          false) :
    hasCooldown s now c sp ie rows = false := by
  rcases h2 with hc | hc <;> simp [hasCooldown, h1, hc]

/-- The two-key check is antitone in the clock for a fixed store:
blocking later implies blocking earlier, through whichever key
blocked. -/
theorem hasCooldown_antitone_now {n1 n2 : Nat} (h : n1 ≤ n2)
    (s : Store) (c : Nat) (sp : SpellCooldownInfo) (ie : Option Nat)
    (rows : List ItemSpellRow)
    (ht : hasCooldown s n2 c sp ie rows = true) :
    hasCooldown s n1 c sp ie rows = true := by
  simp only [hasCooldown] at ht ⊢
  cases hsp : optionActive n2 (lookup s c sp.id) with
  | true =>
      have h1 := optionActive_antitone_now h (lookup s c sp.id) hsp
      simp [h1]
  | false =>
      simp only [hsp, Bool.false_or, Bool.and_eq_true] at ht
      obtain ⟨hcat, hact⟩ := ht
      have hcatP : (cooldownDurations sp ie rows).category ≠ 0 :=
        of_decide_eq_true hcat
      have h1 := optionActive_antitone_now h _ hact
      simp [hcatP, h1]

/-- Once the two-key check passes for a fixed store, it keeps
passing as the clock advances. -/
theorem hasCooldown_eq_false_mono_now {n1 n2 : Nat} (h : n1 ≤ n2)
    (s : Store) (c : Nat) (sp : SpellCooldownInfo) (ie : Option Nat)
    (rows : List ItemSpellRow)
    (hf : hasCooldown s n1 c sp ie rows = false) :
    hasCooldown s n2 c sp ie rows = false := by
  cases h2 : hasCooldown s n2 c sp ie rows with
  | false => rfl
  | true =>
      have h1 := hasCooldown_antitone_now h s c sp ie rows h2
      rw [hf] at h1
      simp at h1

/-- A permanent entry at the spell key blocks at every clock
value: the permanent half of CD-1 lifted through CD-2. -/
theorem hasCooldown_insert_permanent (s : Store) (now c : Nat)
    (sp : SpellCooldownInfo) (ie : Option Nat) (rows : List ItemSpellRow)
    (e : Entry) (hp : e.permanent = true) :
    hasCooldown (insert s c sp.id e) now c sp ie rows = true := by
  apply hasCooldown_of_spell_active
  rw [lookup_insert_self]
  exact optionActive_of_permanent now e hp

/-! ## GCD-5 cast gate: `castGate` per-category -/

/-- Triggered casts bypass the gate entirely, whatever both
stores say. -/
theorem castGate_of_triggered (g : GcdStore) (now : Nat) (ip ba : Bool)
    (s : Store) (c : Nat) (sp : SpellCooldownInfo) (ie : Option Nat)
    (rows : List ItemSpellRow) :
    castGate g now true ip ba s c sp ie rows = none := by
  simp [castGate]

/-- An active same-category GCD alone denies a non-triggered
non-on-event cast with `FAILED_NOT_READY` (the GCD half reads
only the on-event bit, never the aura flag: `Spell.cpp:5502`;
EXC-GCD-2 CLOSED: only the spell's own category blocks). -/
theorem castGate_denied_of_gcd (g : GcdStore) (now : Nat) (ip ba : Bool)
    (s : Store) (c : Nat) (sp : SpellCooldownInfo) (ie : Option Nat)
    (rows : List ItemSpellRow)
    (h : gcdActiveCat g c sp.startRecoveryCategory now = true)
    (ho : cooldownOnEvent sp = false) (hba : ba = false) :
    castGate g now false ip ba s c sp ie rows = some failedNotReady := by
  simp [castGate, h, ho, hba]

/-- An active cooldown alone denies a non-triggered
non-passive, non-aura, non-on-event cast with `FAILED_NOT_READY`
(GAT-13 passive half CLOSED by 406-GAT-9: passives skip this
half; EXC-GATE-7 CLOSED: aura/on-event denies take 23 below). -/
theorem castGate_denied_of_cooldown (g : GcdStore) (now : Nat) (ip ba : Bool)
    (s : Store) (c : Nat) (sp : SpellCooldownInfo) (ie : Option Nat)
    (rows : List ItemSpellRow) (hip : ip = true)
    (hp : isPassive sp = false)
    (har : isAutoRepeatRanged sp = false)
    (h : hasCooldown s now c sp ie rows = true)
    (hba : ba = false) (ho : cooldownOnEvent sp = false) :
    castGate g now false ip ba s c sp ie rows = some failedNotReady := by
  simp [castGate, hip, hp, har, h, hba, ho, gcdActiveCat]

/-- EXC-GATE-11 player-only half (CLOSED by JEF-560): a
creature caster with a live cooldown passes this gate, GCD
ready (empty map). -/
theorem castGate_creature_pin :
    castGate [] 7999 false false false
      (insert emptyStore 42 102 (timedEntry 8000)) 42 noCatSpell none
      [] = none := by decide

/-- EXC-GATE-11 autorepeat half (CLOSED by JEF-560): a player
casting an autorepeat spell (`USES_RANGED_SLOT` +
`AUTO_REPEAT` Ex2) with a live cooldown passes this gate. -/
theorem castGate_autorepeat_pin :
    castGate [] 7999 false true false
      (insert emptyStore 42 102 (timedEntry 8000)) 42
      { noCatSpell with attributes := 0x2, attributesEx2 := 0x20 } none
      [] = none := by decide

/-- Both halves inactive means the gate passes (`none`; other cast
gates are outside the seam). -/
theorem castGate_allowed_of_inactive (g : GcdStore) (now : Nat) (ip ba : Bool)
    (s : Store) (c : Nat) (sp : SpellCooldownInfo) (ie : Option Nat)
    (rows : List ItemSpellRow)
    (hg : gcdActiveCat g c sp.startRecoveryCategory now = false)
    (hc : hasCooldown s now c sp ie rows = false) :
    castGate g now false ip ba s c sp ie rows = none := by
  simp [castGate, hg, hc]

/-- CLOSED GCD-2 different-category allow pin: a live category-1
GCD does not block a category-2 cast (no cooldown). -/
theorem castGate_different_category_allow_pin :
    castGate [(42, 1, 1500)] 1000 false true false emptyStore 42
      { noCatSpell with startRecoveryCategory := 2 } none [] = none := by decide

/-- CLOSED GCD-2 same-category deny pin: the same live category-1
GCD blocks a category-1 cast with 60. -/
theorem castGate_same_category_deny_pin :
    castGate [(42, 1, 1500)] 1000 false true false emptyStore 42
      { noCatSpell with startRecoveryCategory := 1 } none [] =
      some failedNotReady := by decide

/-- GCD-5 two-code property (EXC-GATE-7 CLOSED): any denial this
gate produces is `FAILED_NOT_READY` or the silent
`FAILED_DONT_REPORT`, and no other code. -/
theorem castGate_some_code (g : GcdStore) (now : Nat) (tr ip ba : Bool)
    (s : Store) (c x : Nat) (sp : SpellCooldownInfo) (ie : Option Nat)
    (rows : List ItemSpellRow)
    (h : castGate g now tr ip ba s c sp ie rows = some x) :
    x = failedNotReady ∨ x = excGate7FailedDontReport := by
  unfold castGate at h
  split_ifs at h <;> simp_all

/-- EXC-GATE-7 CLOSED (JEF-559) iff: the gate denies
`DONT_REPORT` exactly on a firing gate with a live spell-CD
half plus aura origin, or a cooldown-on-event spell. -/
theorem castGate_eq_some_dontReport_iff (g : GcdStore) (now : Nat)
    (tr ip ba : Bool) (s : Store) (c : Nat) (sp : SpellCooldownInfo)
    (ie : Option Nat) (rows : List ItemSpellRow) :
    castGate g now tr ip ba s c sp ie rows
        = some excGate7FailedDontReport ↔
      (!tr && (gcdActiveCat g c sp.startRecoveryCategory now ||
        (ip && !isPassive sp && !isAutoRepeatRanged sp
          && hasCooldown s now c sp ie rows))) = true ∧
      (((ba && (ip && !isPassive sp && !isAutoRepeatRanged sp
        && hasCooldown s now c sp ie rows)) || cooldownOnEvent sp)) = true := by
  by_cases hg : (!tr && (gcdActiveCat g c sp.startRecoveryCategory now ||
      (ip && !isPassive sp && !isAutoRepeatRanged sp
        && hasCooldown s now c sp ie rows))) = true <;>
    by_cases hc2 : ((ba && (ip && !isPassive sp && !isAutoRepeatRanged sp
        && hasCooldown s now c sp ie rows)) || cooldownOnEvent sp) = true <;>
    simp [castGate, failedNotReady, excGate7FailedDontReport, hg, hc2]

/-- EXC-GATE-7 CLOSED: an on-event spell with an active GCD
denies silent 23. -/
theorem castGate_onEvent_pin :
    castGate [(42, 0, 1500)] 0 false true false emptyStore 42
      { noCatSpell with attributes := 0x0200_0000 } none [] =
      some excGate7FailedDontReport := by decide

/-- EXC-GATE-7 CLOSED: an aura-triggered cast with a live spell
cooldown denies silent 23 (`Spell.cpp:5485`). -/
theorem castGate_byAura_cooldown_pin :
    castGate [] 7999 false true true
      (insert emptyStore 42 102 (timedEntry 8000)) 42 noCatSpell none [] =
      some excGate7FailedDontReport := by decide

/-- EXC-GATE-7 GCD-half guard (CLOSED): the GCD arm has no
by-aura term (`Spell.cpp:5502`), so an aura-triggered
non-on-event cast denied on GCD alone still denies 60. -/
theorem castGate_byAura_gcd_only_pin :
    castGate [(42, 0, 1500)] 0 false true true emptyStore 42 noCatSpell none [] =
      some failedNotReady := by decide

/-- Gate boundary DENIED on the GCD category alone (empty store):
at `expiry - 1` the same-category cast fails. Non-on-event only. -/
theorem castGate_gcd_boundary_denied (e c : Nat) (sp : SpellCooldownInfo)
    (ie : Option Nat) (rows : List ItemSpellRow) (he : 1 ≤ e)
    (ho : cooldownOnEvent sp = false) :
    castGate [(c, sp.startRecoveryCategory, e)] (e - 1) false true false
      emptyStore c sp ie rows = some failedNotReady := by
  simp [castGate, gcdActiveCat, gcdActive, getGcdCat, ho]
  omega

/-- Gate boundary ALLOWED on the GCD category alone (empty store):
at `expiry` the same-category cast passes. -/
theorem castGate_gcd_boundary_allowed (e c : Nat) (sp : SpellCooldownInfo)
    (ie : Option Nat) (rows : List ItemSpellRow) :
    castGate [(c, sp.startRecoveryCategory, e)] e false true false
      emptyStore c sp ie rows = none := by
  simp [castGate, gcdActiveCat, gcdActive, getGcdCat, hasCooldown,
    optionActive, lookup, emptyStore]

/-- Gate boundary DENIED on a timed entry: with empty GCD map and
one timed spell-key entry, an attempt at `expiry - 1` fails.
`noCatSpell` carries no on-event bit, so the code stays 60. -/
theorem castGate_entry_boundary_denied (expiry : Nat) (h : 1 ≤ expiry) :
    castGate [] (expiry - 1) false true false
        (insert emptyStore 42 102 (timedEntry expiry)) 42 noCatSpell none
        [] = some failedNotReady := by
  have ho : cooldownOnEvent noCatSpell = false := by decide
  unfold castGate
  rw [ho]
  simp [gcdActiveCat, gcdActive, getGcdCat, hasCooldown, optionActive,
    entryActive, timedEntry, cooldownDurations, noCatSpell, lookup,
    insert, remove, emptyStore, isPassive, attrPassive,
    isAutoRepeatRanged, attrUsesRangedSlot]
  omega

/-- Gate boundary ALLOWED on a timed entry: the same attempt at
`expiry` passes this gate (strict CD-1 inequality, end to end). -/
theorem castGate_entry_boundary_allowed (expiry : Nat) :
    castGate [] expiry false true false
        (insert emptyStore 42 102 (timedEntry expiry)) 42 noCatSpell none
        [] = none := by
  simp [castGate, gcdActiveCat, gcdActive, getGcdCat, hasCooldown,
    optionActive, entryActive, timedEntry, cooldownDurations, noCatSpell,
    lookup, insert, remove, emptyStore]

/-! ## CD-5 unexpired guard: no refresh -/

/-- With no spell-key entry the guard never blocks. -/
theorem unexpiredGuardBlocks_of_none (s : Store) (now c sid : Nat)
    (h : lookup s c sid = none) :
    unexpiredGuardBlocks s now c sid = false := by
  simp [unexpiredGuardBlocks, h]

/-- A non-permanent spell-key entry whose own expiry is still in
the future blocks the add (CD-5, spell half). -/
theorem unexpiredGuardBlocks_of_unexpired (s : Store) (now c sid : Nat)
    (e : Entry) (h : lookup s c sid = some e) (hp : e.permanent = false)
    (he : now < e.expiryMs) :
    unexpiredGuardBlocks s now c sid = true := by
  simp [unexpiredGuardBlocks, h, hp, he]

/-- A non-permanent spell-key entry whose recorded category is
still active blocks the add (CD-5, category half, full CD-1 test). -/
theorem unexpiredGuardBlocks_of_category_active (s : Store) (now c sid : Nat)
    (e : Entry) (h : lookup s c sid = some e) (hp : e.permanent = false)
    (hc : e.category ≠ 0)
    (ha : optionActive now (lookup s c (categoryKey e.category)) = true) :
    unexpiredGuardBlocks s now c sid = true := by
  simp [unexpiredGuardBlocks, h, hp, hc, ha]

/-- A permanent spell-key hold never blocks the add: the guard only
protects running timed entries. -/
theorem unexpiredGuardBlocks_of_permanent (s : Store) (now c sid : Nat)
    (e : Entry) (h : lookup s c sid = some e) (hp : e.permanent = true) :
    unexpiredGuardBlocks s now c sid = false := by
  simp [unexpiredGuardBlocks, h, hp]

/-- An expired spell-key entry with no live recorded category does
not block: the add may proceed and overwrite. -/
theorem unexpiredGuardBlocks_of_expired (s : Store) (now c sid : Nat)
    (e : Entry) (h : lookup s c sid = some e) (hp : e.permanent = false)
    (he : e.expiryMs ≤ now)
    (h2 : e.category = 0 ∨
      optionActive now (lookup s c (categoryKey e.category)) = false) :
    unexpiredGuardBlocks s now c sid = false := by
  rcases h2 with hc | hc <;> simp [unexpiredGuardBlocks, h, hp, he, hc]

/-- Guard no-refresh, plain path: when the guard blocks, the add
returns the store untouched (for any forced value; the passive
branch returns `s` too). A triggered recast therefore never
refreshes its own running cooldown. -/
theorem addCooldowns_eq_self_of_guard (s : Store) (now c : Nat) (ip : Bool)
    (sp : SpellCooldownInfo) (cm : SpellModSums) (f : Option Nat)
    (h : unexpiredGuardBlocks s now c sp.id = true) :
    addCooldowns s now c ip sp cm f = s := by
  unfold addCooldowns
  split_ifs <;> simp_all

/-- Guard no-refresh, item path. -/
theorem addCooldownsItem_eq_self_of_guard (s : Store) (now c : Nat)
    (ip : Bool) (sp : SpellCooldownInfo) (ie : Nat)
    (rows : List ItemSpellRow) (cm : SpellModSums)
    (h : unexpiredGuardBlocks s now c sp.id = true) :
    addCooldownsItem s now c ip sp ie rows cm = s := by
  unfold addCooldownsItem
  split_ifs <;> simp_all

/-- No-refresh made concrete at the guarded key: the running entry
(and thus its expiry) is identical after the blocked add attempt. -/
theorem lookup_addCooldowns_of_guard (s : Store) (now c c' k : Nat)
    (ip : Bool) (sp : SpellCooldownInfo) (cm : SpellModSums)
    (f : Option Nat) (h : unexpiredGuardBlocks s now c sp.id = true) :
    lookup (addCooldowns s now c ip sp cm f) c' k = lookup s c' k := by
  rw [addCooldowns_eq_self_of_guard s now c ip sp cm f h]

/-- CD-4: an unforced add of a passive spell records nothing. -/
theorem addCooldowns_eq_self_of_passive (s : Store) (now c : Nat)
    (ip : Bool) (sp : SpellCooldownInfo) (cm : SpellModSums)
    (h : isPassive sp = true) :
    addCooldowns s now c ip sp cm none = s := by
  simp [addCooldowns, h]

/-- CD-4: the item add of a passive spell records nothing. -/
theorem addCooldownsItem_eq_self_of_passive (s : Store) (now c : Nat)
    (ip : Bool) (sp : SpellCooldownInfo) (ie : Nat)
    (rows : List ItemSpellRow) (cm : SpellModSums)
    (h : isPassive sp = true) :
    addCooldownsItem s now c ip sp ie rows cm = s := by
  simp [addCooldownsItem, h]

/-- CD-4 forced bypass pin: a forced add of a passive spell does
record, timed (`permanent = false`) with the forced recovery in
place of the spell's own. -/
theorem addCooldowns_forced_passive_pin :
    lookup (addCooldowns emptyStore 5000 42 false passiveSpell ⟨0, 0⟩
        (some 4000)) 42 103 = some ⟨9000, 0, false, 0, 103⟩ := by
  norm_num [addCooldowns, passiveSpell, isPassive, cooldownOnEvent,
    unexpiredGuardBlocks, lookup, emptyStore, moddedDuration, spellModApply,
    truncToNat, ratFloor, ignoresCasterMods, insert, remove, categoryKey,
    categoryKeyTag, attrPassive, attrCooldownOnEvent,
    attrEx3IgnoreCasterModifiers]

/-- The same passive spell unforced records nothing at all. -/
theorem addCooldowns_passive_pin :
    addCooldowns emptyStore 5000 42 false passiveSpell ⟨0, 0⟩ none =
      emptyStore := by
  norm_num [addCooldowns, passiveSpell, isPassive, attrPassive]

/-! ## CD-3 duration pick: `cooldownDurations` -/

/-- With no cast item the pick is exactly the spell's own fields,
item id `0`. -/
theorem cooldownDurations_of_none (sp : SpellCooldownInfo)
    (rows : List ItemSpellRow) :
    cooldownDurations sp none rows =
      ⟨sp.recoveryTime, sp.category, sp.categoryRecoveryTime, 0⟩ := by
  simp [cooldownDurations]

/-- With a cast item but no matching item-spell row, the pick falls
through to the spell's own fields and discards the item id too. -/
theorem cooldownDurations_of_no_row (sp : SpellCooldownInfo) (ie : Nat)
    (rows : List ItemSpellRow) (h : pickItemSpellRow rows sp.id = none) :
    cooldownDurations sp (some ie) rows =
      ⟨sp.recoveryTime, sp.category, sp.categoryRecoveryTime, 0⟩ := by
  simp [cooldownDurations, h]

/-- Item overrides pin: nonnegative item cooldown and category
cooldown and a nonzero item category all override the spell. -/
theorem cooldownDurations_item_pin :
    cooldownDurations plainSpell (some 999) [⟨101, 500, 9, 600⟩] =
      ⟨500, 9, 600, 999⟩ := by
  norm_num [cooldownDurations, pickItemSpellRow, plainSpell]

/-- No-override sentinels pin: negative item cooldowns and a zero
item category leave the spell fields in place (item id kept). -/
theorem cooldownDurations_item_sentinels_pin :
    cooldownDurations plainSpell (some 999) [⟨101, -1, 0, -1⟩] =
      ⟨2000, 7, 3000, 999⟩ := by
  norm_num [cooldownDurations, pickItemSpellRow, plainSpell]

/-- A row for a different spell does not match: full fall-through,
item id discarded. -/
theorem cooldownDurations_other_row_pin :
    cooldownDurations plainSpell (some 999) [⟨55, 500, 9, 600⟩] =
      ⟨2000, 7, 3000, 0⟩ := by
  norm_num [cooldownDurations, pickItemSpellRow, plainSpell]

/-! ## Add-path expiries: `expiry = now + duration` -/

/-- With the default read the augmented base is the raw base: the
CD-10 arm is identity on `rangedMs = 0`, whatever the gate says.
Lets the pre-CD-10 generic pins below unfold the new arm without
restating (their calls elaborate the default). -/
theorem augmented_base_of_zero_ms (n : Nat) (c : Prop) [Decidable c]
    (ip : Bool) (sp : SpellCooldownInfo) :
    n + (if c then rangedBonus ip sp 0 else 0) = n := by
  have h0 : rangedBonus ip sp 0 = 0 := by simp [rangedBonus]
  rw [h0]
  simp

/-- Plain add, spell entry: with the add not blocked and both the
raw and modded recoveries positive, the spell key holds exactly
`now + moddedDuration recovery` afterwards, permanent exactly for
cooldown-on-event spells. In particular the written expiry is
`now` plus a `now`-independent duration — the `now`-monotonicity
of written expiries. The key disequality hypothesis keeps the
later category insert off the spell key. -/
theorem addCooldowns_spell_lookup (s : Store) (now c : Nat) (ip : Bool)
    (sp : SpellCooldownInfo) (cm : SpellModSums)
    (hpass : isPassive sp = false)
    (hguard : unexpiredGuardBlocks s now c sp.id = false)
    (hrec : 0 < sp.recoveryTime)
    (hmod : 0 < moddedDuration ip sp cm sp.recoveryTime)
    (hkey : sp.id ≠ categoryKey sp.category) :
    lookup (addCooldowns s now c ip sp cm none) c sp.id =
      some ⟨now + moddedDuration ip sp cm sp.recoveryTime, 0,
        cooldownOnEvent sp, sp.category, sp.id⟩ := by
  have hrecne : sp.recoveryTime ≠ 0 := Nat.ne_of_gt hrec
  unfold addCooldowns
  simp only [Option.isNone_none, hpass, hguard, hrec, hmod, hrecne,
    augmented_base_of_zero_ms,
    ne_eq, gt_iff_lt, decide_not, decide_true, decide_false,
    decide_eq_true_eq, decide_eq_false_iff_not,
    Bool.and_false, Bool.false_eq_true, Bool.and_self,
    Bool.and_self_right, Bool.and_eq_true, Bool.true_and,
    Bool.false_and, Bool.not_eq_eq_eq_not, Bool.not_true,
    ↓reduceIte]
  have hne' : ¬(c = c ∧ sp.id = categoryKey sp.category) :=
    fun hh => hkey hh.2
  split
  · rw [lookup_insert_other _ _ _ _ _ _ hne']
    exact lookup_insert_self _ _ _ _
  · exact lookup_insert_self _ _ _ _

/-- Plain add, category entry, spell-nonzero arm (EXC-CD-8
CLOSED choosing): when the spell recovery is nonzero the single
allowed mod lands on the spell half, so the tagged key holds the
RAW `now + categoryRecoveryTime` with no item and no recorded
category. No key hypothesis is needed. -/
theorem addCooldowns_category_lookup (s : Store) (now c : Nat) (ip : Bool)
    (sp : SpellCooldownInfo) (cm : SpellModSums)
    (hpass : isPassive sp = false)
    (hguard : unexpiredGuardBlocks s now c sp.id = false)
    (hrec : 0 < sp.recoveryTime)
    (hcat : sp.category ≠ 0) (hcatrec : 0 < sp.categoryRecoveryTime) :
    lookup (addCooldowns s now c ip sp cm none) c (categoryKey sp.category) =
      some ⟨now + sp.categoryRecoveryTime, 0,
        cooldownOnEvent sp, 0, sp.id⟩ := by
  unfold addCooldowns
  simp only [Option.isNone_none, hpass, hguard, hrec, hcat, hcatrec,
    augmented_base_of_zero_ms,
    ne_eq, gt_iff_lt, not_false_eq_true, decide_true,
    decide_eq_true_eq, Bool.and_false, Bool.false_eq_true,
    Bool.and_self, Bool.true_and, Bool.and_true, Bool.and_eq_true,
    ↓reduceIte]
  exact lookup_insert_self _ _ _ _

/-- Plain add, category entry, spell-zero arm (EXC-CD-8 CLOSED
choosing): when the spell recovery is zero the single allowed mod
lands on the category half, so the tagged key holds
`now + moddedDuration categoryRecovery`. -/
theorem addCooldowns_category_modded_lookup (s : Store) (now c : Nat) (ip : Bool)
    (sp : SpellCooldownInfo) (cm : SpellModSums)
    (hpass : isPassive sp = false)
    (hguard : unexpiredGuardBlocks s now c sp.id = false)
    (hrec : sp.recoveryTime = 0)
    (hcat : sp.category ≠ 0) (hcatrec : 0 < sp.categoryRecoveryTime)
    (hmod : 0 < moddedDuration ip sp cm sp.categoryRecoveryTime) :
    lookup (addCooldowns s now c ip sp cm none) c (categoryKey sp.category) =
      some ⟨now + moddedDuration ip sp cm sp.categoryRecoveryTime, 0,
        cooldownOnEvent sp, 0, sp.id⟩ := by
  unfold addCooldowns
  simp only [Option.isNone_none, hpass, hguard, hrec, hcat, hcatrec,
    hmod, augmented_base_of_zero_ms,
    ne_eq, gt_iff_lt, lt_self_iff_false, not_false_eq_true,
    decide_true, decide_false, Bool.and_false, Bool.false_eq_true,
    Bool.and_self, Bool.true_and, Bool.and_true, ↓reduceIte]
  exact lookup_insert_self _ _ _ _

/-- Monotonicity of the written spell expiry in `now`: the same
unblocked plain add at a later clock writes a no-earlier spell
expiry. Both sides instantiate `addCooldowns_spell_lookup`; the
guard hypothesis is per-clock because guard state is. -/
theorem addCooldowns_spell_expiry_mono_now (s : Store) (c : Nat) (ip : Bool)
    (sp : SpellCooldownInfo) (cm : SpellModSums) {n1 n2 : Nat}
    (hn : n1 ≤ n2)
    (hpass : isPassive sp = false)
    (hguard1 : unexpiredGuardBlocks s n1 c sp.id = false)
    (hguard2 : unexpiredGuardBlocks s n2 c sp.id = false)
    (hrec : 0 < sp.recoveryTime)
    (hmod : 0 < moddedDuration ip sp cm sp.recoveryTime)
    (hkey : sp.id ≠ categoryKey sp.category) :
    ∃ e1 e2 : Entry,
      lookup (addCooldowns s n1 c ip sp cm none) c sp.id = some e1 ∧
        lookup (addCooldowns s n2 c ip sp cm none) c sp.id = some e2 ∧
          e1.expiryMs ≤ e2.expiryMs := by
  refine ⟨_, _,
    addCooldowns_spell_lookup s n1 c ip sp cm hpass hguard1 hrec hmod hkey,
    addCooldowns_spell_lookup s n2 c ip sp cm hpass hguard2 hrec hmod hkey,
    Nat.add_le_add_right hn _⟩

/-! ## CD-6 category-only holds: the kept asymmetry

The two hold theorems are stated side by side on purpose. The
plain path records the *unmodded* category recovery as the hold's
would-be expiry; the item path records the *post-selection* value,
which in this zero-recovery case is the category-modded recovery.
They diverge whenever the mod moves the category recovery. This
is pinned, not smoothed: the numerical pins below assert both
values at identical inputs. -/

/-- Plain category-only hold: permanent, with expiry
`now + categoryRecoveryTime` — the raw category recovery, spell
mods NOT applied, even though the same add mods the category entry
itself (`addCooldowns_category_lookup`). -/
theorem addCooldowns_hold_lookup (s : Store) (now c : Nat) (ip : Bool)
    (sp : SpellCooldownInfo) (cm : SpellModSums)
    (hpass : isPassive sp = false)
    (hguard : unexpiredGuardBlocks s now c sp.id = false)
    (hperm : cooldownOnEvent sp = true)
    (hrec : sp.recoveryTime = 0) (hcatrec : 0 < sp.categoryRecoveryTime)
    (hkey : sp.id ≠ categoryKey sp.category) :
    lookup (addCooldowns s now c ip sp cm none) c sp.id =
      some ⟨now + sp.categoryRecoveryTime, 0, true, sp.category, sp.id⟩ := by
  unfold addCooldowns
  simp only [Option.isNone_none, hpass, hguard, hrec, hcatrec, hperm,
    ne_eq, gt_iff_lt, lt_self_iff_false, decide_not, decide_true,
    decide_false, decide_eq_true_eq, decide_eq_false_iff_not,
    ite_not, Bool.and_false, Bool.false_eq_true, Bool.and_self,
    Bool.and_true, Bool.and_eq_true, Bool.not_eq_eq_eq_not,
    Bool.not_true, ↓reduceIte]
  have hne' : ¬(c = c ∧ sp.id = categoryKey sp.category) :=
    fun hh => hkey hh.2
  -- CD-8: the choosing rule nests `moddedDuration` (itself an
  -- `isPlayer` if) inside the outer category-arm if, so bare
  -- `split` attacks the inner if. Decide the inner `sp.category
  -- = 0` ifs first, then case on the modded bound.
  by_cases hcat : sp.category = 0
  · simp only [hcat, ite_true, not_true_eq_false, false_and,
      ite_false]
    exact lookup_insert_self _ _ _ _
  · simp only [hcat, not_false_eq_true, true_and, ite_false]
    by_cases hC : 0 < moddedDuration ip sp cm sp.categoryRecoveryTime
    · rw [ite_eq_left hC, lookup_insert_other _ _ _ _ _ _ hne']
      exact lookup_insert_self _ _ _ _
    · rw [ite_eq_right hC]
      exact lookup_insert_self _ _ _ _

/-- Item category-only hold: permanent, with expiry
`now + moddedDuration pickedCategoryRecovery` — the post-selection
(CD-8) value. In this branch the picked spell recovery is `0`, so
the single allowed mod lands on the category recovery, and the
hold inherits the modded value. Compare
`addCooldowns_hold_lookup`. -/
theorem addCooldownsItem_hold_lookup (s : Store) (now c : Nat) (ip : Bool)
    (sp : SpellCooldownInfo) (ie : Nat) (rows : List ItemSpellRow)
    (cm : SpellModSums)
    (hpass : isPassive sp = false)
    (hguard : unexpiredGuardBlocks s now c sp.id = false)
    (hperm : cooldownOnEvent sp = true)
    (hrec : (cooldownDurations sp (some ie) rows).recovery = 0)
    (hcat : (cooldownDurations sp (some ie) rows).category ≠ 0)
    (hcatrec : 0 < (cooldownDurations sp (some ie) rows).categoryRecovery)
    (hmod : 0 < moddedDuration ip sp cm
      (cooldownDurations sp (some ie) rows).categoryRecovery)
    (hkey : sp.id ≠
      categoryKey (cooldownDurations sp (some ie) rows).category) :
    lookup (addCooldownsItem s now c ip sp ie rows cm) c sp.id =
      some ⟨now + moddedDuration ip sp cm
          (cooldownDurations sp (some ie) rows).categoryRecovery,
        (cooldownDurations sp (some ie) rows).itemId, true,
        (cooldownDurations sp (some ie) rows).category, sp.id⟩ := by
  unfold addCooldownsItem
  split_ifs with h1 h2
  · simp_all only [Bool.true_eq_false]
  · simp_all only [Bool.true_eq_false]
  · simp_all only [ne_eq, Bool.not_eq_true, not_false_eq_true, decide_true,
      gt_iff_lt, lt_self_iff_false, ↓reduceIte, Bool.and_self]
    have hne' : ¬(c = c ∧ sp.id =
        categoryKey (cooldownDurations sp (some ie) rows).category) :=
      fun hh => hkey hh.2
    rw [lookup_insert_other _ _ _ _ _ _ hne', lookup_insert_self]

/-! ## Add-path pins by computation -/

/-- Baseline plain add pin (non-player, so raw durations): spell
expiry `5000 + 2000`, timed, effective category recorded. -/
theorem addCooldowns_plain_spell_pin :
    lookup (addCooldowns emptyStore 5000 42 false plainSpell ⟨0, 0⟩ none)
        42 101 = some ⟨7000, 0, false, 7, 101⟩ := by
  norm_num [addCooldowns, plainSpell, isPassive, cooldownOnEvent,
    unexpiredGuardBlocks, lookup, emptyStore, moddedDuration, spellModApply,
    truncToNat, ratFloor, ignoresCasterMods, insert, remove, categoryKey,
    categoryKeyTag, attrPassive, attrCooldownOnEvent,
    attrEx3IgnoreCasterModifiers]

/-- Baseline plain add pin, category key: `5000 + 3000`, timed. -/
theorem addCooldowns_plain_category_pin :
    lookup (addCooldowns emptyStore 5000 42 false plainSpell ⟨0, 0⟩ none)
        42 (categoryKey 7) = some ⟨8000, 0, false, 0, 101⟩ := by
  norm_num [addCooldowns, plainSpell, isPassive, cooldownOnEvent,
    unexpiredGuardBlocks, lookup, emptyStore, moddedDuration, spellModApply,
    truncToNat, ratFloor, ignoresCasterMods, insert, remove, categoryKey,
    categoryKeyTag, attrPassive, attrCooldownOnEvent,
    attrEx3IgnoreCasterModifiers]

/-- EXC-CD-8 pin, plain path spell key: with `+100` flat for a
player, the plain add mods the spell recovery (`2000 → 2100`). -/
theorem addCooldowns_plain_spell_mod_pin :
    lookup (addCooldowns emptyStore 5000 42 true plainSpell ⟨100, 0⟩ none)
        42 101 = some ⟨7100, 0, false, 7, 101⟩ := by
  norm_num [addCooldowns, plainSpell, isPassive, cooldownOnEvent,
    unexpiredGuardBlocks, lookup, emptyStore, moddedDuration, spellModApply,
    truncToNat, ratFloor, ignoresCasterMods, insert, remove, categoryKey,
    categoryKeyTag, attrPassive, attrCooldownOnEvent,
    attrEx3IgnoreCasterModifiers]

/-- EXC-CD-8 CLOSED (JEF-558), plain path category key: with
`+100` flat the single allowed mod is spent on the spell half
(`2000 → 2100`), so the category recovery stays raw (`3000`,
expiry 8000, not 8100). Matches the C++ single-mod shape
(`Player.cpp:21933-21937`) and the item pin just below. -/
theorem addCooldowns_plain_category_single_mod_pin :
    lookup (addCooldowns emptyStore 5000 42 true plainSpell ⟨100, 0⟩ none)
        42 (categoryKey 7) = some ⟨8000, 0, false, 0, 101⟩ := by
  norm_num [addCooldowns, plainSpell, isPassive, cooldownOnEvent,
    unexpiredGuardBlocks, lookup, emptyStore, moddedDuration, spellModApply,
    truncToNat, ratFloor, ignoresCasterMods, insert, remove, categoryKey,
    categoryKeyTag, attrPassive, attrCooldownOnEvent,
    attrEx3IgnoreCasterModifiers]

/-- CD-8 item selection pin, spell key: identical inputs on the
item path give the same modded spell expiry (`2000 → 2100`). -/
theorem addCooldownsItem_spell_mod_pin :
    lookup (addCooldownsItem emptyStore 5000 42 true plainSpell 999 []
        ⟨100, 0⟩) 42 101 = some ⟨7100, 0, false, 7, 101⟩ := by
  norm_num [addCooldownsItem, plainSpell, isPassive, cooldownOnEvent,
    unexpiredGuardBlocks, lookup, emptyStore, cooldownDurations,
    pickItemSpellRow, moddedDuration, spellModApply, truncToNat, ratFloor,
    ignoresCasterMods, insert, remove, categoryKey, categoryKeyTag,
    attrPassive, attrCooldownOnEvent, attrEx3IgnoreCasterModifiers]

/-- CD-8 item selection pin, category key: because the spell
recovery is nonzero, the single allowed mod is spent there and the
category recovery stays raw (`3000`, expiry 8000, not 8100). This
side matches the C++ single-mod shape. -/
theorem addCooldownsItem_category_raw_pin :
    lookup (addCooldownsItem emptyStore 5000 42 true plainSpell 999 []
        ⟨100, 0⟩) 42 (categoryKey 7) = some ⟨8000, 0, false, 0, 101⟩ := by
  norm_num [addCooldownsItem, plainSpell, isPassive, cooldownOnEvent,
    unexpiredGuardBlocks, lookup, emptyStore, cooldownDurations,
    pickItemSpellRow, moddedDuration, spellModApply, truncToNat, ratFloor,
    ignoresCasterMods, insert, remove, categoryKey, categoryKeyTag,
    attrPassive, attrCooldownOnEvent, attrEx3IgnoreCasterModifiers]

/-- A duration modded down to `0` inserts nothing at the spell
key: `-3000` flat erases the 2000 ms recovery entirely. -/
theorem addCooldowns_modded_zero_pin :
    lookup (addCooldowns emptyStore 5000 42 true plainSpell ⟨-3000, 0⟩ none)
      42 101 = none := by
  norm_num [addCooldowns, plainSpell, isPassive, cooldownOnEvent,
    unexpiredGuardBlocks, lookup, emptyStore, moddedDuration, spellModApply,
    truncToNat, ratFloor, ignoresCasterMods, insert, remove, categoryKey,
    categoryKeyTag, attrPassive, attrCooldownOnEvent,
    attrEx3IgnoreCasterModifiers]

/-- Hold asymmetry pin, plain spell key: expiry `5000 + 1000` —
the raw category recovery, `+100` flat NOT applied, permanent. -/
theorem addCooldowns_hold_plain_pin :
    lookup (addCooldowns emptyStore 5000 42 true holdSpell ⟨100, 0⟩ none)
        42 100 = some ⟨6000, 0, true, 7, 100⟩ := by
  norm_num [addCooldowns, holdSpell, isPassive, cooldownOnEvent,
    unexpiredGuardBlocks, lookup, emptyStore, moddedDuration, spellModApply,
    truncToNat, ratFloor, ignoresCasterMods, insert, remove, categoryKey,
    categoryKeyTag, attrPassive, attrCooldownOnEvent,
    attrEx3IgnoreCasterModifiers]

/-- The plain hold equation at a variable clock and caster: expiry
is `now + 1000` for every `now` (unmodded, hence monotone). -/
theorem addCooldowns_hold_plain_var (now c : Nat) :
    lookup (addCooldowns emptyStore now c true holdSpell ⟨100, 0⟩ none)
        c 100 = some ⟨now + 1000, 0, true, 7, 100⟩ := by
  norm_num [addCooldowns, holdSpell, isPassive, cooldownOnEvent,
    unexpiredGuardBlocks, lookup, emptyStore, moddedDuration, spellModApply,
    truncToNat, ratFloor, ignoresCasterMods, insert, remove, categoryKey,
    categoryKeyTag, attrPassive, attrCooldownOnEvent,
    attrEx3IgnoreCasterModifiers]

/-- Hold contrast inside the same plain add: the category entry
written alongside the hold IS modded (`5000 + 1100`, permanent), so
the plain hold expiry and its own category expiry differ. -/
theorem addCooldowns_hold_category_pin :
    lookup (addCooldowns emptyStore 5000 42 true holdSpell ⟨100, 0⟩ none)
        42 (categoryKey 7) = some ⟨6100, 0, true, 0, 100⟩ := by
  norm_num [addCooldowns, holdSpell, isPassive, cooldownOnEvent,
    unexpiredGuardBlocks, lookup, emptyStore, moddedDuration, spellModApply,
    truncToNat, ratFloor, ignoresCasterMods, insert, remove, categoryKey,
    categoryKeyTag, attrPassive, attrCooldownOnEvent,
    attrEx3IgnoreCasterModifiers]

/-- Hold asymmetry pin, item spell key: at identical spell, clock,
caster and sums, the item path writes `5000 + 1100` — the
post-selection category-modded value. -/
theorem addCooldownsItem_hold_modded_pin :
    lookup (addCooldownsItem emptyStore 5000 42 true holdSpell 999 []
        ⟨100, 0⟩) 42 100 = some ⟨6100, 0, true, 7, 100⟩ := by
  norm_num [addCooldownsItem, holdSpell, isPassive, cooldownOnEvent,
    unexpiredGuardBlocks, lookup, emptyStore, cooldownDurations,
    pickItemSpellRow, moddedDuration, spellModApply, truncToNat, ratFloor,
    ignoresCasterMods, insert, remove, categoryKey, categoryKeyTag,
    attrPassive, attrCooldownOnEvent, attrEx3IgnoreCasterModifiers]

/-- The asymmetry as a disequality: the two hold entries at
identical inputs are different entries (6000 vs 6100). Smoothing
either side to match the other would falsify the model. -/
theorem hold_asymmetry_ne :
    lookup (addCooldowns emptyStore 5000 42 true holdSpell ⟨100, 0⟩ none)
        42 100 ≠
      lookup (addCooldownsItem emptyStore 5000 42 true holdSpell 999 []
        ⟨100, 0⟩) 42 100 := by
  rw [addCooldowns_hold_plain_pin, addCooldownsItem_hold_modded_pin]
  norm_num

/-! ## CD-7 one cast execution: `onCastExecuted`

EXC-GCD-1 is CLOSED by these shape theorems together with the
split-phase pins below: the GCD arms at cast start on both sides,
and the instant combined step is exactly start-then-finish at one
`now` (`start_finish_eq_onCastExecuted`). -/

/-- The GCD half of a cast execution is exactly `armGcd`: no add
path touches the store (also the EXC-CD-5 absence — no category
route back into the GCD exists in the model). -/
theorem onCastExecuted_fst (g : GcdStore) (c now : Nat) (s : Store)
    (tr ip : Bool) (sp : SpellCooldownInfo) (gm : SpellModSums)
    (haste : Rat) (cm : SpellModSums)
    (ci : Option Nat) (rows : List ItemSpellRow) :
    (onCastExecuted g c now s tr ip sp gm haste cm ci rows).1 =
      armGcd g c now tr ip sp gm haste := by
  simp [onCastExecuted]

/-- Without a cast item, the store half is the plain unforced add,
for either `triggered` value. -/
theorem onCastExecuted_snd_none (g : GcdStore) (c now : Nat) (s : Store)
    (tr ip : Bool) (sp : SpellCooldownInfo) (gm : SpellModSums)
    (haste : Rat) (cm : SpellModSums)
    (rows : List ItemSpellRow) :
    (onCastExecuted g c now s tr ip sp gm haste cm none rows).2 =
      addCooldowns s now c ip sp cm none := by
  simp [onCastExecuted]

/-- With a cast item, the store half is the item add. -/
theorem onCastExecuted_snd_some (g : GcdStore) (c now : Nat) (s : Store)
    (tr ip : Bool) (sp : SpellCooldownInfo) (gm : SpellModSums)
    (haste : Rat) (cm : SpellModSums)
    (ie : Nat) (rows : List ItemSpellRow) :
    (onCastExecuted g c now s tr ip sp gm haste cm (some ie) rows).2 =
      addCooldownsItem s now c ip sp ie rows cm := by
  simp [onCastExecuted]

/-- CD-7 ordering against the triggered skip: a triggered cast
leaves the GCD store unchanged while its store half is still the
add — cooldowns are added for triggered casts, only the GCD arm
skips. -/
theorem onCastExecuted_triggered_fst (g : GcdStore) (c now : Nat) (s : Store)
    (ip : Bool) (sp : SpellCooldownInfo) (gm : SpellModSums)
    (haste : Rat) (cm : SpellModSums)
    (ci : Option Nat) (rows : List ItemSpellRow) :
    (onCastExecuted g c now s true ip sp gm haste cm ci rows).1 = g := by
  rw [onCastExecuted_fst]
  exact armGcd_of_triggered g c now ip sp gm haste

/-! ## W2b split-phase pins: `onCastFinished`, `resetGcd`, start/finish bridge

The finish half passes the GCD store through untouched, the
interrupt half erases the spell's own category, and start-then-finish
at one `now` is exactly the instant combined step. -/

/-- The finish half never touches the GCD store. -/
theorem onCastFinished_fst (g : GcdStore) (now : Nat) (s : Store) (c : Nat)
    (ip : Bool) (sp : SpellCooldownInfo) (cm : SpellModSums)
    (ci : Option Nat) (rows : List ItemSpellRow) :
    (onCastFinished g now s c ip sp cm ci rows).1 = g := by
  simp [onCastFinished]

/-- Without a cast item, the finish store half is the plain unforced add. -/
theorem onCastFinished_snd_none (g : GcdStore) (now : Nat) (s : Store)
    (c : Nat) (ip : Bool) (sp : SpellCooldownInfo) (cm : SpellModSums)
    (rows : List ItemSpellRow) :
    (onCastFinished g now s c ip sp cm none rows).2 =
      addCooldowns s now c ip sp cm none := by
  simp [onCastFinished]

/-- With a cast item, the finish store half is the item add. -/
theorem onCastFinished_snd_some (g : GcdStore) (now : Nat) (s : Store)
    (c : Nat) (ip : Bool) (sp : SpellCooldownInfo) (cm : SpellModSums)
    (ie : Nat) (rows : List ItemSpellRow) :
    (onCastFinished g now s c ip sp cm (some ie) rows).2 =
      addCooldownsItem s now c ip sp ie rows cm := by
  simp [onCastFinished]

/-- Interrupting a preparing non-triggered cast with a GCD base
erases its own category (EXC-GCD-2 CLOSED per-category erase pin). -/
theorem resetGcd_erases_pin :
    getGcdCat (resetGcd [(42, 1, 1500)] 42 false
      { noCatSpell with startRecoveryCategory := 1 }) 42 1 = 0 := by decide

/-- Per-category erase preserves other categories: erasing
category 1 leaves category 2 untouched. -/
theorem resetGcd_preserves_other_pin :
    getGcdCat (resetGcd [(42, 1, 1500), (42, 2, 2500)] 42 false
      { noCatSpell with startRecoveryCategory := 1 }) 42 2 = 2500 := by decide

/-- A triggered cast armed nothing, so interrupting it clears nothing. -/
theorem resetGcd_of_triggered (g : GcdStore) (c : Nat)
    (sp : SpellCooldownInfo) :
    resetGcd g c true sp = g := by
  simp [resetGcd]

/-- A zero-base spell armed nothing, so interrupting it clears nothing. -/
theorem resetGcd_of_startRecoveryTime_zero (g : GcdStore) (c : Nat)
    (sp : SpellCooldownInfo) (h : sp.startRecoveryTime = 0) :
    resetGcd g c false sp = g := by
  simp [resetGcd, h]

/-- Start-then-finish at one `now` is exactly the instant combined
step: the proven pin closing EXC-GCD-1. -/
theorem start_finish_eq_onCastExecuted (g : GcdStore) (c now : Nat) (s : Store)
    (tr ip : Bool) (sp : SpellCooldownInfo)
    (gm : SpellModSums) (haste : Rat) (cm : SpellModSums) (ci : Option Nat)
    (rows : List ItemSpellRow) :
    onCastFinished (armGcd g c now tr ip sp gm haste) now s c ip sp cm ci rows =
      onCastExecuted g c now s tr ip sp gm haste cm ci rows := by
  simp [onCastFinished, onCastExecuted]

/-- The GCD half of a start/finish pair uses START time only: the
finish instant cannot move the stamp, however late it lands. -/
theorem start_finish_gcd_uses_start (g : GcdStore) (c n1 n2 : Nat) (s : Store)
    (tr ip : Bool) (sp : SpellCooldownInfo)
    (gm : SpellModSums) (haste : Rat) (cm : SpellModSums) (ci : Option Nat)
    (rows : List ItemSpellRow) :
    (onCastFinished (armGcd g c n1 tr ip sp gm haste) n2 s c ip sp cm ci rows).1 =
      armGcd g c n1 tr ip sp gm haste := by
  simp [onCastFinished]

/-! ## CD-9 aura-fade conversion: `startEventCooldown` -/

/-- With no spell-key hold at all, conversion is a no-op. -/
theorem startEventCooldown_of_none (s : Store) (now c : Nat) (ip : Bool)
    (sp : SpellCooldownInfo) (cm : SpellModSums)
    (rows : List ItemSpellRow) (h : lookup s c sp.id = none) :
    startEventCooldown s now c ip sp cm rows = s := by
  simp [startEventCooldown, h]

/-- On the empty store, conversion is a no-op. -/
theorem startEventCooldown_emptyStore (now c : Nat) (ip : Bool)
    (sp : SpellCooldownInfo) (cm : SpellModSums)
    (rows : List ItemSpellRow) :
    startEventCooldown emptyStore now c ip sp cm rows = emptyStore := by
  simp [startEventCooldown, lookup, emptyStore]

/-- With only a timed (non-permanent) spell entry present,
conversion is a no-op: only permanent holds convert. -/
theorem startEventCooldown_of_not_permanent (s : Store) (now c : Nat)
    (ip : Bool) (sp : SpellCooldownInfo) (cm : SpellModSums)
    (rows : List ItemSpellRow) (e : Entry)
    (h : lookup s c sp.id = some e) (hp : e.permanent = false) :
    startEventCooldown s now c ip sp cm rows = s := by
  simp [startEventCooldown, h, hp]

/-- Conversion pin, category side: fading the aura behind the
category-only hold starts the timed category cooldown from the
fade instant (`8000 + 1000`, permanent cleared, no item). -/
theorem startEventCooldown_conversion_category_pin :
    lookup (startEventCooldown
        (insert emptyStore 42 100 ⟨6000, 0, true, 7, 100⟩) 8000 42 false
        holdSpell ⟨0, 0⟩ []) 42 (categoryKey 7) =
      some ⟨9000, 0, false, 0, 100⟩ := by
  norm_num [startEventCooldown, holdSpell, lookup, insert, remove, emptyStore,
    cooldownDurations, pickItemSpellRow, moddedDuration, spellModApply,
    truncToNat, ratFloor, ignoresCasterMods, categoryKey, categoryKeyTag,
    timedEntry, attrEx3IgnoreCasterModifiers]

/-- Conversion pin, spell side: the permanent hold itself is gone
after conversion, and no timed spell entry replaces it (the
re-picked spell recovery is `0` for this spell). -/
theorem startEventCooldown_conversion_spell_pin :
    lookup (startEventCooldown
        (insert emptyStore 42 100 ⟨6000, 0, true, 7, 100⟩) 8000 42 false
        holdSpell ⟨0, 0⟩ []) 42 100 = none := by
  norm_num [startEventCooldown, holdSpell, lookup, insert, remove, emptyStore,
    cooldownDurations, pickItemSpellRow, moddedDuration, spellModApply,
    truncToNat, ratFloor, ignoresCasterMods, categoryKey, categoryKeyTag,
    timedEntry, attrEx3IgnoreCasterModifiers]

/-- EXC-CD-8 CLOSED fade fold-in, spell-nonzero arm: a permanent
hold of a dual-recovery spell converts with the spell half modded
(`2000 → 2100`) and the category half RAW (`3000`, expiry 11000,
not 11100). -/
theorem startEventCooldown_single_mod_spell_pin :
    lookup (startEventCooldown
        (insert emptyStore 42 101 ⟨5000, 0, true, 7, 101⟩) 8000 42 true
        plainSpell ⟨100, 0⟩ []) 42 101 =
      some ⟨10100, 0, false, 7, 101⟩ := by
  norm_num [startEventCooldown, plainSpell, lookup, insert, remove, emptyStore,
    cooldownDurations, pickItemSpellRow, moddedDuration, spellModApply,
    truncToNat, ratFloor, ignoresCasterMods, categoryKey, categoryKeyTag,
    timedEntry, attrEx3IgnoreCasterModifiers]

/-- EXC-CD-8 CLOSED fade fold-in, spell-nonzero arm, category side:
same conversion leaves the category raw (`8000 + 3000 = 11000`). -/
theorem startEventCooldown_single_mod_category_pin :
    lookup (startEventCooldown
        (insert emptyStore 42 101 ⟨5000, 0, true, 7, 101⟩) 8000 42 true
        plainSpell ⟨100, 0⟩ []) 42 (categoryKey 7) =
      some ⟨11000, 0, false, 0, 101⟩ := by
  norm_num [startEventCooldown, plainSpell, lookup, insert, remove, emptyStore,
    cooldownDurations, pickItemSpellRow, moddedDuration, spellModApply,
    truncToNat, ratFloor, ignoresCasterMods, categoryKey, categoryKeyTag,
    timedEntry, attrEx3IgnoreCasterModifiers]

/-- EXC-CD-8 CLOSED fade fold-in, spell-zero arm: a `+100` flat mod
on the category-only hold does NOT create a timed spell entry —
the spell half stays raw `0` (old double-mod inserted `8100`). -/
theorem startEventCooldown_single_mod_zero_spell_pin :
    lookup (startEventCooldown
        (insert emptyStore 42 100 ⟨6000, 0, true, 7, 100⟩) 8000 42 true
        holdSpell ⟨100, 0⟩ []) 42 100 = none := by
  norm_num [startEventCooldown, holdSpell, lookup, insert, remove, emptyStore,
    cooldownDurations, pickItemSpellRow, moddedDuration, spellModApply,
    truncToNat, ratFloor, ignoresCasterMods, categoryKey, categoryKeyTag,
    timedEntry, attrEx3IgnoreCasterModifiers]

/-- EXC-CD-8 CLOSED fade fold-in, spell-zero arm, category side:
the single allowed mod lands on the category (`1000 → 1100`,
expiry 9100). -/
theorem startEventCooldown_single_mod_zero_category_pin :
    lookup (startEventCooldown
        (insert emptyStore 42 100 ⟨6000, 0, true, 7, 100⟩) 8000 42 true
        holdSpell ⟨100, 0⟩ []) 42 (categoryKey 7) =
      some ⟨9100, 0, false, 0, 100⟩ := by
  norm_num [startEventCooldown, holdSpell, lookup, insert, remove, emptyStore,
    cooldownDurations, pickItemSpellRow, moddedDuration, spellModApply,
    truncToNat, ratFloor, ignoresCasterMods, categoryKey, categoryKeyTag,
    timedEntry, attrEx3IgnoreCasterModifiers]

/-! ## Login seeding: `seedCooldowns` -/

/-- Seeding with no rows is exactly the wholesale caster drop. -/
theorem seedCooldowns_nil (s : Store) (now c : Nat) :
    seedCooldowns s now c [] = dropCaster s c := by
  simp [seedCooldowns]

/-- Seeded spell expiry pin: `now + spell_remaining`, timed, with
the row's item and category recorded. -/
theorem seedCooldowns_spell_pin :
    lookup (seedCooldowns emptyStore 5000 42 [⟨101, 55, 7, 2000, 3000⟩])
        42 101 = some ⟨7000, 55, false, 7, 101⟩ := by
  norm_num [seedCooldowns, dropCaster, lookup, insert, remove, emptyStore,
    categoryKey, categoryKeyTag, timedEntry]

/-- Seeded category expiry pin: `now + category_remaining`, timed,
carrying the row's spell. -/
theorem seedCooldowns_category_pin :
    lookup (seedCooldowns emptyStore 5000 42 [⟨101, 55, 7, 2000, 3000⟩])
        42 (categoryKey 7) = some ⟨8000, 0, false, 0, 101⟩ := by
  norm_num [seedCooldowns, dropCaster, lookup, insert, remove, emptyStore,
    categoryKey, categoryKeyTag, timedEntry]

/-- The reload is authoritative pin: seeding (even with no rows)
erases a pre-existing entry of the same caster. -/
theorem seedCooldowns_drops_existing_pin (now : Nat) :
    lookup (seedCooldowns (insert emptyStore 7 55 ⟨9000, 0, false, 0, 55⟩)
      now 7 []) 7 55 = none := by
  simp [seedCooldowns, dropCaster, lookup, insert, remove, emptyStore]

/-! ## Equip on-use lockout: `applyEquipCooldown` (JEF-475) -/

/-- The no-equip-cooldown flag bit stays exactly `0x80`. -/
theorem flagNoEquipCooldown_eq : flagNoEquipCooldown = 0x80 := rfl

/-- The on-use trigger stays exactly `0`. -/
theorem triggerOnUse_eq : triggerOnUse = 0 := rfl

/-- The equip lockout stays exactly 30 s. -/
theorem equipLockoutMs_eq : equipLockoutMs = 30000 := rfl

/-- A flagged item leaves the store untouched, whatever its rows. -/
theorem applyEquipCooldown_of_flagged (s : Store) (now c : Nat)
    (ip : Bool) (flags : Nat) (rows : List EquipSpellRow)
    (spellOf : Nat → Option SpellCooldownInfo) (cm : SpellModSums)
    (h : flags &&& flagNoEquipCooldown ≠ 0) :
    applyEquipCooldown s now c ip flags rows spellOf cm = s := by
  simp [applyEquipCooldown, h]

/-- No rows, no lockout. -/
theorem applyEquipCooldown_nil (s : Store) (now c : Nat) (ip : Bool)
    (flags : Nat) (spellOf : Nat → Option SpellCooldownInfo)
    (cm : SpellModSums) :
    applyEquipCooldown s now c ip flags [] spellOf cm = s := by
  unfold applyEquipCooldown
  split
  · rfl
  · simp

/-- A row with an empty spell id seeds nothing: consing it is the
same as leaving it off. -/
theorem applyEquipCooldown_cons_skip_empty (s : Store) (now c : Nat)
    (ip : Bool) (flags : Nat) (row : EquipSpellRow)
    (rows : List EquipSpellRow)
    (spellOf : Nat → Option SpellCooldownInfo) (cm : SpellModSums)
    (hflag : flags &&& flagNoEquipCooldown = 0)
    (hempty : row.spellId = 0) :
    applyEquipCooldown s now c ip flags (row :: rows) spellOf cm =
      applyEquipCooldown s now c ip flags rows spellOf cm := by
  unfold applyEquipCooldown
  simp [hflag, hempty]

/-- A non-`ON_USE` row seeds nothing: consing it is the same as
leaving it off. -/
theorem applyEquipCooldown_cons_skip_trigger (s : Store) (now c : Nat)
    (ip : Bool) (flags : Nat) (row : EquipSpellRow)
    (rows : List EquipSpellRow)
    (spellOf : Nat → Option SpellCooldownInfo) (cm : SpellModSums)
    (hflag : flags &&& flagNoEquipCooldown = 0)
    (htrig : row.trigger ≠ triggerOnUse) :
    applyEquipCooldown s now c ip flags (row :: rows) spellOf cm =
      applyEquipCooldown s now c ip flags rows spellOf cm := by
  unfold applyEquipCooldown
  simp [hflag, htrig]

/-- A row whose spell does not resolve seeds nothing: consing it is
the same as leaving it off. -/
theorem applyEquipCooldown_cons_skip_unknown (s : Store) (now c : Nat)
    (ip : Bool) (flags : Nat) (row : EquipSpellRow)
    (rows : List EquipSpellRow)
    (spellOf : Nat → Option SpellCooldownInfo) (cm : SpellModSums)
    (hflag : flags &&& flagNoEquipCooldown = 0)
    (hmiss : spellOf row.spellId = none) :
    applyEquipCooldown s now c ip flags (row :: rows) spellOf cm =
      applyEquipCooldown s now c ip flags rows spellOf cm := by
  unfold applyEquipCooldown
  simp [hflag, hmiss]

/-- A single on-use row for a known spell seeds exactly the 30 s
forced entry (here `5000 + 30000 = 35000`). -/
theorem applyEquipCooldown_single_pin :
    lookup (applyEquipCooldown emptyStore 5000 42 true 0
      [{ spellId := 102, trigger := 0 }]
      (fun id => if id == 102 then some noCatSpell else none) ⟨0, 0⟩)
      42 102 = some ⟨35000, 0, false, 0, 102⟩ := by
  norm_num [applyEquipCooldown, noCatSpell, addCooldowns, isPassive,
    cooldownOnEvent, unexpiredGuardBlocks, lookup, emptyStore,
    moddedDuration, spellModApply, truncToNat, ratFloor,
    ignoresCasterMods, insert, remove, categoryKey, categoryKeyTag,
    attrPassive, attrCooldownOnEvent, attrEx3IgnoreCasterModifiers,
    flagNoEquipCooldown, triggerOnUse, equipLockoutMs]

/-! ## EXC-CD-10 CLOSED (JEF-558 CD-10): ranged-slot recovery bonus
+ item-tail re-arm -/

/-- The no-reset Ex2 bit (`SpellDefines.h:870`). -/
theorem attrEx2DoNotResetCombatTimers_eq :
    attrEx2DoNotResetCombatTimers = 0x0002_0000 := rfl

/-- EXC-CD-10 CLOSED (bonus gate applies): a player ranged-slot
spell without the no-reset bit takes the full read. -/
theorem rangedBonus_applies_pin :
    rangedBonus true { plainSpell with attributes := 0x2 } 2000
      = 2000 := by
  decide

/-- EXC-CD-10 CLOSED (player-only): a creature reads 0, matching
`Creature::AddCooldown` (no such term there). -/
theorem rangedBonus_creature_skips_pin :
    rangedBonus false { plainSpell with attributes := 0x2 } 2000
      = 0 := by
  decide

/-- EXC-CD-10 CLOSED (non-ranged): no slot bit, no bonus. -/
theorem rangedBonus_nonranged_skips_pin :
    rangedBonus true plainSpell 2000 = 0 := by
  decide

/-- EXC-CD-10 CLOSED (no-reset): autoshoot shapes skip the bonus. -/
theorem rangedBonus_ex2_skips_pin :
    rangedBonus true
      { rangedSpell with attributesEx2 := 0x0002_0000 } 2000
      = 0 := by
  decide

/-- EXC-CD-10 CLOSED (plain arm): a player ranged-slot spell
records recovery + ranged (here `2000 + 2000`). -/
theorem addCooldowns_ranged_adds_pin :
    lookup (addCooldowns emptyStore 0 42 true
      { plainSpell with attributes := 0x2 } ⟨0, 0⟩ none 2000)
      42 101 = some ⟨4000, 0, false, 7, 101⟩ := by
  norm_num [addCooldowns, plainSpell, isPassive, cooldownOnEvent,
    unexpiredGuardBlocks, lookup, emptyStore, moddedDuration,
    spellModApply, truncToNat, ratFloor, ignoresCasterMods, insert,
    remove, categoryKey, categoryKeyTag, rangedBonus,
    attrUsesRangedSlot, attrEx2DoNotResetCombatTimers, attrPassive,
    attrCooldownOnEvent, attrEx3IgnoreCasterModifiers]

/-- EXC-CD-10 CLOSED (forced verbatim): a forced add takes the
forced duration with no ranged term. -/
theorem addCooldowns_ranged_forced_skips_pin :
    lookup (addCooldowns emptyStore 0 42 true
      { plainSpell with attributes := 0x2 } ⟨0, 0⟩ (some 1000)
      2000) 42 101 = some ⟨1000, 0, false, 7, 101⟩ := by
  norm_num [addCooldowns, plainSpell, isPassive, cooldownOnEvent,
    unexpiredGuardBlocks, lookup, emptyStore, moddedDuration,
    spellModApply, truncToNat, ratFloor, ignoresCasterMods, insert,
    remove, categoryKey, categoryKeyTag, rangedBonus,
    attrUsesRangedSlot, attrEx2DoNotResetCombatTimers, attrPassive,
    attrCooldownOnEvent, attrEx3IgnoreCasterModifiers]

/-- EXC-CD-10 CLOSED (zero-base arm): a zero-recovery ranged-slot
spell records the ranged time alone (C++ adds before the nonzero
test, `Player.cpp:21929-21931`). -/
theorem addCooldowns_ranged_zero_rec_arms_pin :
    lookup (addCooldowns emptyStore 0 42 true
      { noCatSpell with attributes := 0x2, recoveryTime := 0 } ⟨0, 0⟩
      none 2000) 42 102 = some ⟨2000, 0, false, 0, 102⟩ := by
  norm_num [addCooldowns, noCatSpell, isPassive, cooldownOnEvent,
    unexpiredGuardBlocks, lookup, emptyStore, moddedDuration,
    spellModApply, truncToNat, ratFloor, ignoresCasterMods, insert,
    remove, categoryKey, categoryKeyTag, rangedBonus,
    attrUsesRangedSlot, attrEx2DoNotResetCombatTimers, attrPassive,
    attrCooldownOnEvent, attrEx3IgnoreCasterModifiers]

/-- EXC-CD-10 CLOSED (item arm): the picked spell recovery takes
the ranged bonus (here `1000 + 2000`); the category half stays
raw. -/
theorem addCooldownsItem_ranged_adds_pin :
    lookup (addCooldownsItem emptyStore 0 42 true
      { plainSpell with attributes := 0x2 } 999
      [⟨101, 1000, 7, 3000⟩] ⟨0, 0⟩ 2000) 42 101 =
      some ⟨3000, 999, false, 7, 101⟩ := by
  norm_num [addCooldownsItem, plainSpell, isPassive, cooldownOnEvent,
    unexpiredGuardBlocks, lookup, emptyStore, cooldownDurations,
    pickItemSpellRow, moddedDuration, spellModApply, truncToNat,
    ratFloor, ignoresCasterMods, insert, remove, categoryKey,
    categoryKeyTag, rangedBonus, attrUsesRangedSlot,
    attrEx2DoNotResetCombatTimers, attrPassive, attrCooldownOnEvent,
    attrEx3IgnoreCasterModifiers]

/-- EXC-CD-10 CLOSED (fade arm): the aura-fade conversion re-adds
the re-picked spell recovery with the ranged bonus (here
`8000 + 2000 + 2000`). -/
theorem startEventCooldown_ranged_adds_pin :
    lookup (startEventCooldown
        (insert emptyStore 42 101 ⟨5000, 0, true, 7, 101⟩) 8000 42 true
        { plainSpell with attributes := 0x2 } ⟨0, 0⟩ [] 2000) 42 101 =
      some ⟨12000, 0, false, 7, 101⟩ := by
  norm_num [startEventCooldown, plainSpell, lookup, insert, remove,
    emptyStore, cooldownDurations, pickItemSpellRow, moddedDuration,
    spellModApply, truncToNat, ratFloor, ignoresCasterMods,
    categoryKey, categoryKeyTag, timedEntry, rangedBonus,
    attrUsesRangedSlot, attrEx2DoNotResetCombatTimers,
    attrEx3IgnoreCasterModifiers]

/-- EXC-CD-5 item tail LANDS (flagged arm): a flagged category
with a recorded spell recovery re-arms 133 through the item
fold. -/
theorem rearmAfterItem_flagged_arms_pin :
    getGcdCat (rearmAfterItem [] emptyStore 0 0 true flaggedSpell 999
      [⟨101, 2000, 351, 3000⟩] ⟨0, 0⟩) 0 133 = 2000 := by
  norm_num [rearmAfterItem, armGcdCategory, spellCategoryFlags,
    scfCooldownIsGlobal, spellcategoryGlobal, getGcdCat,
    unexpiredGuardBlocks, isPassive, cooldownOnEvent, lookup,
    emptyStore, cooldownDurations, pickItemSpellRow, moddedDuration,
    spellModApply, truncToNat, ratFloor, ignoresCasterMods,
    flaggedSpell, rangedBonus, attrUsesRangedSlot,
    attrEx2DoNotResetCombatTimers, attrPassive, attrCooldownOnEvent,
    attrEx3IgnoreCasterModifiers]

/-- EXC-CD-5 item tail LANDS (unflagged skip): an unflagged
category leaves the GCD store untouched. -/
theorem rearmAfterItem_unflagged_no_arm_pin :
    rearmAfterItem [] emptyStore 0 0 true plainSpell 999
      [⟨101, 2000, 7, 3000⟩] ⟨0, 0⟩ = [] := by
  norm_num [rearmAfterItem, armGcdCategory, spellCategoryFlags,
    scfCooldownIsGlobal, spellcategoryGlobal, getGcdCat,
    unexpiredGuardBlocks, isPassive, cooldownOnEvent, lookup,
    emptyStore, cooldownDurations, pickItemSpellRow, moddedDuration,
    spellModApply, truncToNat, ratFloor, ignoresCasterMods,
    plainSpell, rangedBonus, attrUsesRangedSlot,
    attrEx2DoNotResetCombatTimers, attrPassive, attrCooldownOnEvent,
    attrEx3IgnoreCasterModifiers]

/-- EXC-CD-5 item tail LANDS (augmented arm): a ranged flagged
spell re-arms 133 with recovery + ranged (here `2000 + 1000`),
proving the tail reads the augmented value. -/
theorem rearmAfterItem_ranged_augmented_pin :
    getGcdCat (rearmAfterItem [] emptyStore 0 0 true
      { flaggedSpell with attributes := 0x2 } 999
      [⟨101, 2000, 351, 3000⟩] ⟨0, 0⟩ 1000) 0 133 = 3000 := by
  norm_num [rearmAfterItem, armGcdCategory, spellCategoryFlags,
    scfCooldownIsGlobal, spellcategoryGlobal, getGcdCat,
    unexpiredGuardBlocks, isPassive, cooldownOnEvent, lookup,
    emptyStore, cooldownDurations, pickItemSpellRow, moddedDuration,
    spellModApply, truncToNat, ratFloor, ignoresCasterMods,
    flaggedSpell, rangedBonus, attrUsesRangedSlot,
    attrEx2DoNotResetCombatTimers, attrPassive, attrCooldownOnEvent,
    attrEx3IgnoreCasterModifiers]

/-- EXC-CD-5 item tail LANDS (guard): a blocked add re-arms
nothing. -/
theorem rearmAfterItem_guard_blocks_pin :
    rearmAfterItem [] (insert emptyStore 0 101 ⟨5000, 0, false, 7, 101⟩)
      0 0 true flaggedSpell 999 [⟨101, 2000, 351, 3000⟩] ⟨0, 0⟩
      = [] := by
  norm_num [rearmAfterItem, unexpiredGuardBlocks, isPassive, lookup,
    insert, emptyStore, flaggedSpell, attrPassive]

/-- EXC-CD-5 item tail LANDS (on-event): a cooldown-on-event
item add takes the permanent hold path, so no re-arm fires. -/
theorem rearmAfterItem_permanent_skips_pin :
    rearmAfterItem [] emptyStore 0 0 true holdSpell 999
      [⟨100, 0, 7, 1000⟩] ⟨0, 0⟩ = [] := by
  norm_num [rearmAfterItem, isPassive, unexpiredGuardBlocks,
    cooldownOnEvent, lookup, emptyStore, holdSpell, attrPassive,
    attrCooldownOnEvent]

/-- EXC-CD-10 CLOSED (plain re-arm augmented): the plain tail
re-arms with recovery + ranged (here `2000 + 1000`). -/
theorem rearmAfterPlain_ranged_augmented_pin :
    getGcdCat (rearmAfterPlain [] emptyStore 0 0 true
      { flaggedSpell with attributes := 0x2 } ⟨0, 0⟩ none 1000)
      0 133 = 3000 := by
  norm_num [rearmAfterPlain, armGcdCategory, spellCategoryFlags,
    scfCooldownIsGlobal, spellcategoryGlobal, getGcdCat,
    unexpiredGuardBlocks, isPassive, cooldownOnEvent, lookup,
    emptyStore, moddedDuration, spellModApply, truncToNat, ratFloor,
    ignoresCasterMods, flaggedSpell, rangedBonus, attrUsesRangedSlot,
    attrEx2DoNotResetCombatTimers, attrPassive, attrCooldownOnEvent,
    attrEx3IgnoreCasterModifiers]

end AzerothSpec.Cooldown
