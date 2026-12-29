import Mathlib.Tactic
import AzerothSpec.Gate
import AzerothSpec.CooldownTheorems

/-!
Spell cast gating precedence theorems (gating seam JEF-330,
slice JEF-402) — proven properties of the model in
`AzerothSpec.Gate` (reqs P-GAT-1..P-GAT-21,
`agent-docs/spec-mapping.md`).

Every theorem here is about the Lean model only. No result
assumes anything about Rust or C++ code: fidelity of the
model to `cast_spell`/`check_target` is established by the
timed trace DRT (a later slice), not by extra assumptions in
this file. The axiom audit for every theorem below lives in
`AzerothSpec.GateAxiomAudit` (`#print axioms`); this file
contains zero stub proofs.

Centerpiece, precedence totality: every input combination
yields exactly one recorded verdict. `checkCast_cases`
states the trichotomy (`started`, one `failed` code, or
`unknownSpell`) with pairwise disjointness at
`checkCast_disjoint`; `checkCast_unknown_iff`,
`checkCast_started_iff`, and `checkCast_failed_iff`
characterize each verdict by the gate outcomes that produce
it, and `gatesAfterSlot_none_iff` plus the eleven
`gatesAfterSlot_first_*` lemmas pin first-failure-wins order
gate by gate, so no second verdict can hide behind the
first. The same discipline covers the target body: the
dispatch census (`casterModes_length`, `destModes_length`,
`explicitUnitModes_length`, `mode_lists_disjoint`,
`mode_total`) behind the `checkTarget` branch lemmas, and
the explicit-unit arm pinned step by step in written order
(`checkExplicitUnit_*_pin`).

Per-gate verdict characterizations fill the middle of the
file: for each prepare-chain and target gate, the exact
condition under which it fails, the single code (or code
set) it can return, and its triggered-cast behavior. The
GCD/cooldown gate is proven by composition with the
cooldown seam (`gateGcdCooldown_eq_castGate` and its
corollaries reuse `AzerothSpec.CooldownTheorems` verbatim,
and the split arms `gateSpellCooldown`/`gateGcd` sequence
its `hasCooldown`/`gcdActive` halves around the dead gate);
nothing about the proven GCD/cooldown machine is remodeled.

Named exceptions stay named, never closed. Where Rust and
the C++ oracle diverge (EXC-GAT-1..EXC-GAT-34 plus the
cooldown-seam pair EXC-GATE-7/11), the theorems pin the
modeled Rust side only and say so at the theorem: the
triggered control-flag skip (EXC-GAT-1 CLOSED), the
spellCD-dead-GCD split (EXC-GAT-2 CLOSED) with power
precedence still open (EXC-GAT-4; control rides post-power,
EXC-GAT-3 CLOSED), triggered combo (EXC-GAT-5 CLOSED),
the overpower
window (EXC-GAT-6 CLOSED), the live-20% predicate (EXC-GAT-7),
behind position (EXC-GAT-8 CLOSED), dead bypasses (EXC-GAT-9), the
known-spell code (EXC-GAT-10), the in-block LOWLEVEL
miss (EXC-GAT-11 CLOSED), slot shape (EXC-GAT-12),
readiness shape
(EXC-GAT-13), power-cost rank (EXC-GAT-14), power arms
(EXC-GAT-15), the CheckItems remainder (EXC-GAT-16),
explicit-unit arms (EXC-GAT-17..EXC-GAT-23), the dest arm
(EXC-GAT-24), added range gates (EXC-GAT-25), insignia
(EXC-GAT-26), the charm fallback (EXC-GAT-27), the AV code
(EXC-GAT-28), packet suppression and code values
(EXC-GAT-29 CLOSED), the unmodeled C++ arms and landing re-check
(EXC-GAT-30/31/32/33, named at the totality theorems: the
pipeline starts exactly when the modeled gates pass, so no
hidden arm can fire), and per-effect collapse dispatch
(EXC-GAT-34 CLOSED). Unresolved U-GAT-1..U-GAT-5 stay open at
their model definitions; no theorem here settles them.

Proof methods follow the earlier seams: `decide` only on
`Nat`/`Bool` computations, `simp`/`unfold` with `omega` for
gate characterizations, and `norm_num` for the exact-`Rat`
spell-mod composition reached through `gatePower` (kernel
reduction stalls there, so concrete power pins carry zero
mod sums and evaluate through `norm_num`). The model file
stays import-free; only this proofs file depends on Mathlib
tactics.
-/

namespace AzerothSpec.Gate

open AzerothSpec.Cooldown

/-! ## Fixtures (theorem-side records)

One quiet baseline per record (every gate passes), varied
with structure updates. Concrete pins evaluate against
these; general characterizations quantify over all records. -/

/-- Baseline spell: id 100, no flags, no effects, no cost. -/
def fxSpell : SpellInfo where
  id := 100
  category := 0
  attributes := 0
  attributesEx := 0
  attributesEx2 := 0
  attributesEx3 := 0
  custom := 0
  preventionType := 0
  stances := 0
  stancesNot := 0
  targets := 0
  targetAuraState := 0
  powerType := 0
  manaCost := 0
  manaCostPerLevel := 0
  baseLevel := 0
  manaCostPercentage := 0
  rangeIndex := 0
  targetCreatureType := 0
  recoveryTime := 0
  categoryRecoveryTime := 0
  startRecoveryCategory := 0
  startRecoveryTime := 0
  spellLevel := 0
  talentCost := 0
  rangeMinPositive := false
  isPositive := false
  effects := []
  reagents := []
  totems := []

/-- Baseline caster: alive player, knows the spell, no
flags, free slot, no GCD, full power, combo victim 2. -/
def fxCaster : CasterInfo where
  guid := 1
  isPlayerGuid := true
  hasPlayerRecord := true
  unitPresent := true
  unitAlive := true
  unitFlags := 0
  knowsRequested := true
  slotOccupied := false
  slotHolderChanneled := false
  originalCasterIsGO := false
  gcdUntil := 0
  form := 0
  formFlags1 := none
  powerForSpell := 100
  maxPowerForSpell := 100
  health := 100
  createMana := 100
  createHealth := 100
  costMods := ⟨0, 0⟩
  classId := 0
  comboTarget := 2
  reactiveVictim := none
  reactiveDeadline := 0
  itemCounts := []

/-- Baseline victim: positioned, alive creature, in arc, in
LOS, faced, in range. -/
def fxVictim : UnitTargetInfo where
  positioned := true
  alive := true
  isPlayer := false
  isCreatureRecord := true
  level := 10
  health := 100
  maxHealth := 100
  flags := 0
  cannotReact := false
  meleeVictim := none
  casting := false
  inArcCaster := true
  losClear := true
  hasAura8179 := false
  playerOwned := false
  creatureType := 7
  spellImmune := false
  damageImmune := false
  chainHigherHeld := false
  casterFacingVictim := true
  rangeExceeded := false
  distBelowMin := false

/-- Baseline options: plain non-triggered player cast. -/
def fxOpts : CastOptions where
  triggered := false
  triggeredByAura := false
  skipKnown := false
  castItemEntry := none
  castItemRows := []
  triggeredByAuraSpell := 0
  triggeredBySpell := 0

/-- Baseline context: empty stores, every arm quiet. -/
def fxCtx : GateContext where
  spellTable := []
  chainTable := []
  pet := none
  petAlive := false
  petLosClear := true
  corpseExists := false
  corpseLosClear := true
  corpseRangePositive := false
  corpseDistExceeds := false
  destDistExceeds := false
  destLosClear := true
  destCoordsSet := true
  destDistBelowMin := false
  scriptRowsEmpty := true
  skinVictimIsCreature := true
  skinIsSkinnableBy := true
  skinningSkill := 0
  maxSkill := 0
  skinSkinned := false
  skinLooted := true
  skinTryAgainRoll := 0
  skinDistExceeds := false
  pickCreatureExists := true
  pickVictimPlayerOwnedPet := false
  pickLootId := 1
  pickCreatureType := 7
  scriptVerdict := none
  inAlteracBG := false
  avOwners := []
  avOwnerPetEntries := []

/-- One live enemy-targeted effect (mode 6). -/
def fxEnemyEffect : EffectInfo where
  effect := 2
  implicitTargetA := 6
  implicitTargetB := 0
  positive := false

/-- Baseline spell with one enemy-targeted effect. -/
def fxUnitSpell : SpellInfo :=
  { fxSpell with effects := [fxEnemyEffect] }

/-- One dispel effect with a positive zero-argument projection
(positive-fallback target mode, e.g. UNIT). -/
def fxDispelEffect : EffectInfo where
  effect := effectDispel
  implicitTargetA := 25
  implicitTargetB := 0
  positive := true

/-! ## Failure-code values (GAT-29 census)

Each pin records the enum-counted 1.12.1 value the model
carries; the values themselves are the recorded verdicts the
totality theorems quantify over. -/

/-- `SPELL_FAILED_ALREADY_AT_FULL_HEALTH = 1`. -/
theorem failedAlreadyAtFullHealth_eq :
    failedAlreadyAtFullHealth = 1 := rfl

/-- `SPELL_FAILED_ALREADY_AT_FULL_POWER = 2`. -/
theorem failedAlreadyAtFullPower_eq :
    failedAlreadyAtFullPower = 2 := rfl

/-- `SPELL_FAILED_AURA_BOUNCED = 7`. -/
theorem failedAuraBounced_eq : failedAuraBounced = 7 := rfl

/-- `SPELL_FAILED_BAD_IMPLICIT_TARGETS = 9`. -/
theorem failedBadImplicitTargets_eq :
    failedBadImplicitTargets = 9 := rfl

/-- `SPELL_FAILED_BAD_TARGETS = 10`. -/
theorem failedBadTargets_eq : failedBadTargets = 10 := rfl

/-- `SPELL_FAILED_CASTER_AURASTATE = 18`. -/
theorem failedCasterAurastate_eq : failedCasterAurastate = 18 := rfl

/-- `SPELL_FAILED_CASTER_DEAD = 19`. -/
theorem failedCasterDead_eq : failedCasterDead = 19 := rfl

/-- `SPELL_FAILED_CONFUSED = 22`. -/
theorem failedConfused_eq : failedConfused = 22 := rfl

/-- `SPELL_FAILED_FLEEING = 30`. -/
theorem failedFleeing_eq : failedFleeing = 30 := rfl

/-- `SPELL_FAILED_ITEM_GONE = 38`. -/
theorem failedItemGone_eq : failedItemGone = 38 := rfl

/-- `SPELL_FAILED_ITEM_NOT_READY = 40`. -/
theorem failedItemNotReady_eq : failedItemNotReady = 40 := rfl

/-- `SPELL_FAILED_LINE_OF_SIGHT = 42`. -/
theorem failedLineOfSight_eq : failedLineOfSight = 42 := rfl

/-- `SPELL_FAILED_LOWLEVEL = 43`. -/
theorem failedLowlevel_eq : failedLowlevel = 43 := rfl

/-- `SPELL_FAILED_LOW_CASTLEVEL = 44`. -/
theorem failedLowCastlevel_eq : failedLowCastlevel = 44 := rfl

/-- `SPELL_FAILED_NOT_BEHIND = 51`. -/
theorem failedNotBehind_eq : failedNotBehind = 51 := rfl

/-- `SPELL_FAILED_NOT_INFRONT = 54`. -/
theorem failedNotInfront_eq : failedNotInfront = 54 := rfl

/-- `SPELL_FAILED_NOT_KNOWN = 56`, the recorded-but-unused
code (GAT-10: the known-spell gate silences; `failedUnknown`
is still sent by the unlisted-mode fallthrough). -/
theorem failedNotKnown_eq : failedNotKnown = 56 := rfl

/-- The P-GAT-7 code is the cooldown seam's
`FAILED_NOT_READY = 60` verbatim. -/
theorem failedNotReadyCode_eq : failedNotReadyCode = 60 := rfl

/-- `SPELL_FAILED_NOT_SHAPESHIFT = 61`. -/
theorem failedNotShapeshift_eq : failedNotShapeshift = 61 := rfl

/-- `SPELL_FAILED_NO_COMBO_POINTS = 70`. -/
theorem failedNoComboPoints_eq : failedNoComboPoints = 70 := rfl

/-- `SPELL_FAILED_NO_PET = 76`. -/
theorem failedNoPet_eq : failedNoPet = 76 := rfl

/-- `SPELL_FAILED_NO_POWER = 77`. -/
theorem failedNoPower_eq : failedNoPower = 77 := rfl

/-- `SPELL_FAILED_ONLY_SHAPESHIFT = 86`. -/
theorem failedOnlyShapeshift_eq : failedOnlyShapeshift = 86 := rfl

/-- `SPELL_FAILED_OUT_OF_RANGE = 89`. -/
theorem failedOutOfRange_eq : failedOutOfRange = 89 := rfl

/-- `SPELL_FAILED_PACIFIED = 90`. -/
theorem failedPacified_eq : failedPacified = 90 := rfl

/-- `SPELL_FAILED_REQUIRES_SPELL_FOCUS = 94` (410-GAT-16c:
the spell-focus arm, `Spell.cpp:7300-7313`). -/
theorem failedRequiresSpellFocus_eq :
    failedRequiresSpellFocus = 94 := rfl

/-- `SPELL_FAILED_SILENCED = 96`. -/
theorem failedSilenced_eq : failedSilenced = 96 := rfl

/-- `SPELL_FAILED_SPELL_IN_PROGRESS = 97`. -/
theorem failedSpellInProgress_eq :
    failedSpellInProgress = 97 := rfl

/-- `SPELL_FAILED_SPELL_UNAVAILABLE = 99` (EXC-GAT-28
CLOSED: the AV shredder-gate code). -/
theorem failedSpellUnavailable_eq :
    failedSpellUnavailable = 99 := rfl

/-- `SPELL_FAILED_STUNNED = 100`. -/
theorem failedStunned_eq : failedStunned = 100 := rfl

/-- `SPELL_FAILED_TARGETS_DEAD = 101`. -/
theorem failedTargetsDead_eq : failedTargetsDead = 101 := rfl

/-- `SPELL_FAILED_TARGET_NOT_DEAD = 110`. -/
theorem failedTargetNotDead_eq : failedTargetNotDead = 110 := rfl

/-- `SPELL_FAILED_TARGET_AURASTATE = 103`. -/
theorem failedTargetAurastate_eq :
    failedTargetAurastate = 103 := rfl

/-- `SPELL_FAILED_TARGET_IS_PLAYER = 109`. -/
theorem failedTargetIsPlayer_eq : failedTargetIsPlayer = 109 := rfl

/-- `SPELL_FAILED_TARGET_NOT_LOOTED = 112`. -/
theorem failedTargetNotLooted_eq :
    failedTargetNotLooted = 112 := rfl

/-- `SPELL_FAILED_TARGET_NO_POCKETS = 114`. -/
theorem failedTargetNoPockets_eq :
    failedTargetNoPockets = 114 := rfl

/-- `SPELL_FAILED_TARGET_UNSKINNABLE = 116`. -/
theorem failedTargetUnskinnable_eq :
    failedTargetUnskinnable = 116 := rfl

/-- `SPELL_FAILED_TOO_CLOSE = 118`. -/
theorem failedTooClose_eq : failedTooClose = 118 := rfl

/-- `SPELL_FAILED_TRY_AGAIN = 122`. -/
theorem failedTryAgain_eq : failedTryAgain = 122 := rfl

/-- `SPELL_FAILED_UNIT_NOT_INFRONT = 124`. -/
theorem failedUnitNotInfront_eq : failedUnitNotInfront = 124 := rfl

/-- `SPELL_FAILED_UNKNOWN = 145`. -/
theorem failedUnknown_eq : failedUnknown = 145 := rfl

/-- The skinning skill code and the downrank code are
distinct recorded verdicts (44 against 43). -/
theorem failedLowCastlevel_ne_failedLowlevel :
    failedLowCastlevel ≠ failedLowlevel := by decide

/-- The target-faces-caster code and the caster-facing code
are distinct recorded verdicts (54 against 124). -/
theorem failedNotInfront_ne_failedUnitNotInfront :
    failedNotInfront ≠ failedUnitNotInfront := by decide

/-- EXC-GAT-10 substrate: the recorded `NOT_KNOWN` value is
not the `UNKNOWN` value the gate sends. -/
theorem failedNotKnown_ne_failedUnknown :
    failedNotKnown ≠ failedUnknown := by decide

/-! ## Gate vocabulary and `hasBit` -/

/-- Unit-flag bits the loss-of-control and behind gates read. -/
theorem unit_flag_values :
    unitFlagSilenced = 0x0000_2000
      ∧ unitFlagPacified = 0x0002_0000
      ∧ unitFlagStunned = 0x0004_0000
      ∧ unitFlagConfused = 0x0040_0000
      ∧ unitFlagFleeing = 0x0080_0000
      ∧ unitFlagPossessed = 0x0100_0000
      ∧ unitFlagSkinnable = 0x0400_0000 :=
  ⟨rfl, rfl, rfl, rfl, rfl, rfl, rfl⟩

/-- The seven unit flags are pairwise distinct bits. -/
theorem unit_flags_pairwise_ne :
    unitFlagStunned ≠ unitFlagConfused
      ∧ unitFlagStunned ≠ unitFlagFleeing
      ∧ unitFlagStunned ≠ unitFlagSilenced
      ∧ unitFlagStunned ≠ unitFlagPacified
      ∧ unitFlagConfused ≠ unitFlagFleeing
      ∧ unitFlagSilenced ≠ unitFlagPacified := by decide

/-- Prevention types: silence 1, pacify 2, and distinct. -/
theorem prevention_values :
    preventionSilence = 1 ∧ preventionPacify = 2
      ∧ preventionSilence ≠ preventionPacify := by decide

/-- Attribute and custom bits the chain branches on. -/
theorem attribute_bit_values :
    attrNotShapeshift = 0x0001_0000
      ∧ attrOnNextSwing = 0x0000_0400
      ∧ attrOnNextSwingNoDamage = 0x0000_0004
      ∧ attrExUseAllMana = 0x0000_0002
      ∧ attrExNeedsComboMask = 0x0050_0000
      ∧ attrExBehindBit = 0x0000_0200
      ∧ attrEx2BehindExact = 0x0010_0000
      ∧ attrEx2AllowLowLevelBuff = 0x0000_0008
      ∧ attrEx2IgnoreLineOfSight = 0x0000_0004
      ∧ attrEx2AllowWhileNotShapeshifted = 0x0008_0000
      ∧ customBehindTarget = 0x040
      ∧ customFaceTarget = 0x080
      ∧ shapeshiftFlagStance = 0x0000_0001
      ∧ spellRangeIdxCombat = 2
      ∧ facesCasterAttributes = 0x0015_0010 := by decide

/-- Effect ids the chain branches on. -/
theorem effect_id_values :
    effectNone = 0 ∧ effectApplyAura = 6
      ∧ effectLearnSpell = 36 ∧ effectApplyAreaAuraParty = 35
      ∧ effectResurrect = 18 ∧ effectResurrectNew = 113
      ∧ effectSkinning = 95 ∧ effectPickpocket = 71
      ∧ effectSkinPlayerCorpse = 116 ∧ effectDispel = 38 := by decide

/-- Power, aura-state, class, skill, and creature-type ids. -/
theorem misc_id_values :
    powerMana = 0 ∧ auraStateHealthless20 = 2
      ∧ classWarrior = 1 ∧ skillSkinning = 393
      ∧ creatureTypeUndead = 6 ∧ creatureTypeHumanoid = 7
      ∧ creatureTypeCritter = 8 := by decide

/-- Shredder spell and NPC ids (P-GAT-21). -/
theorem shredder_id_values :
    spellSummonShredderH2 = 21544
      ∧ spellSummonShredderA2 = 21565
      ∧ npcShredderA2 = 13416 ∧ npcShredderH2 = 13378
      ∧ spellSummonShredderA2 ≠ spellSummonShredderH2 := by decide

/-- Target-vocabulary ids the discharge branches on. -/
theorem target_id_values :
    tgtNone = 0 ∧ tgtUnitCaster = 1 ∧ tgtUnitCasterPet = 5
      ∧ tgtUnitEnemy = 6 ∧ tgtUnitFriend = 21 ∧ tgtUnit = 25
      ∧ tgtUnitPartyId = 35 ∧ tgtUnitScriptNearCaster = 38
      ∧ tgtGameobjectScriptNearCaster = 40
      ∧ tgtUnitFriendChainHeal = 45
      ∧ tgtLocationScriptNearCaster = 46
      ∧ tgtLocationCasterTargetPosition = 53
      ∧ tgtUnitRaid = 57 ∧ tgtUnitRaidAndClass = 61 := by decide

/-- `hasBit` unfolds to the Rust `flags & mask != 0` test. -/
theorem hasBit_eq (flags mask : Nat) :
    hasBit flags mask = (flags &&& mask != 0) := rfl

/-- No bit of the zero word is set. -/
theorem hasBit_zero_flags (mask : Nat) :
    hasBit 0 mask = false := by simp [hasBit]

/-- The zero mask is never set. -/
theorem hasBit_zero_mask (flags : Nat) :
    hasBit flags 0 = false := by simp [hasBit]

/-- A nonzero word carries its own bit. -/
theorem hasBit_self {m : Nat} (hm : m ≠ 0) :
    hasBit m m = true := by
  simp [hasBit, Nat.and_self, hm]

/-- `hasBit` holds exactly when the masked word is nonzero. -/
theorem hasBit_eq_true_iff (flags mask : Nat) :
    hasBit flags mask = true ↔ flags &&& mask ≠ 0 := by
  simp [hasBit]

/-- Concrete control-flag pins: each flag word tests set for
itself and clear for the next flag. -/
theorem hasBit_control_pins :
    hasBit unitFlagStunned unitFlagStunned = true
      ∧ hasBit unitFlagStunned unitFlagConfused = false
      ∧ hasBit unitFlagConfused unitFlagFleeing = false
      ∧ hasBit unitFlagSilenced unitFlagPacified = false
      ∧ hasBit (unitFlagStunned ||| unitFlagConfused)
          unitFlagConfused = true := by decide

/-- Concrete shapeshift-flag pins. -/
theorem hasBit_stance_pins :
    hasBit shapeshiftFlagStance shapeshiftFlagStance = true
      ∧ hasBit 0 shapeshiftFlagStance = false
      ∧ hasBit 0x0000_0002 shapeshiftFlagStance = false := by decide

/-! ## Substrate records and lookups -/

/-- Caster liveness is present-and-alive. -/
theorem casterAlive_eq (c : CasterInfo) :
    casterAlive c = (c.unitPresent && c.unitAlive) := rfl

/-- A missing unit record is dead, whatever the alive flag. -/
theorem casterAlive_of_not_present {c : CasterInfo}
    (h : c.unitPresent = false) : casterAlive c = false := by
  simp [casterAlive, h]

/-- Baseline caster lives. -/
theorem casterAlive_fx : casterAlive fxCaster = true := rfl

/-- The cooldown composition copies the same spell row. -/
theorem cooldownInfo_fields (s : SpellInfo) :
    (cooldownInfo s).id = s.id
      ∧ (cooldownInfo s).category = s.category
      ∧ (cooldownInfo s).attributes = s.attributes
      ∧ (cooldownInfo s).attributesEx2 = s.attributesEx2
      ∧ (cooldownInfo s).attributesEx3 = s.attributesEx3
      ∧ (cooldownInfo s).recoveryTime = s.recoveryTime
      ∧ (cooldownInfo s).categoryRecoveryTime
          = s.categoryRecoveryTime
      ∧ (cooldownInfo s).startRecoveryCategory
          = s.startRecoveryCategory
      ∧ (cooldownInfo s).startRecoveryTime
          = s.startRecoveryTime :=
  ⟨rfl, rfl, rfl, rfl, rfl, rfl, rfl, rfl, rfl⟩

/-- Only the unit target carries a unit guid. -/
theorem unitTargetOf_unit (g : Nat) :
    unitTargetOf (.unit g) = some g := rfl

/-- Non-unit targets carry no unit guid. -/
theorem unitTargetOf_non_unit :
    unitTargetOf .selfCast = none
      ∧ unitTargetOf (.dest 0 0 0) = none
      ∧ unitTargetOf (.corpse 7) = none
      ∧ unitTargetOf (.item 7) = none :=
  ⟨rfl, rfl, rfl, rfl⟩

/-- Past the end, effect slots read as the zero slot. -/
theorem effectAt_empty (i : Nat) :
    effectAt fxSpell i = zeroEffect := by
  simp [effectAt, fxSpell]

/-- The zero slot is effect 0, targets 0, positive. -/
theorem zeroEffect_fields :
    zeroEffect.effect = 0 ∧ zeroEffect.implicitTargetA = 0
      ∧ zeroEffect.implicitTargetB = 0
      ∧ zeroEffect.positive = true :=
  ⟨rfl, rfl, rfl, rfl⟩

/-- Effect-presence tests on the empty spell. -/
theorem hasEffect_fxSpell (e : Nat) :
    hasEffect fxSpell e = false := by simp [hasEffect, fxSpell]

/-- Target-presence tests on the empty spell. -/
theorem hasTargetA_fxSpell (t : Nat) :
    hasTargetA fxSpell t = false := by
  simp [hasTargetA, fxSpell]

/-- Presence pins on the enemy-effect fixture. -/
theorem hasEffect_fxUnitSpell :
    hasEffect fxUnitSpell 2 = true
      ∧ hasTargetA fxUnitSpell 6 = true
      ∧ hasEffect fxUnitSpell 6 = false := by
  simp [hasEffect, hasTargetA, fxUnitSpell, fxEnemyEffect,
    fxSpell]

/-- Empty-store lookups miss. -/
theorem lookupSpell_nil (id : Nat) :
    lookupSpell [] id = none := rfl

/-- First match wins in the spell store. -/
theorem lookupSpell_first (a b : SpellInfo) (id : Nat)
    (h : a.id = id) : lookupSpell [a, b] id = some a := by
  simp [lookupSpell, h]

/-- Empty-chain lookups miss. -/
theorem chainNodeOf_nil (id : Nat) :
    chainNodeOf [] id = none := rfl

/-- Unranked spells read rank 0. -/
theorem spellRankOf_nil (id : Nat) :
    spellRankOf [] id = 0 := by simp [spellRankOf, chainNodeOf]

/-- Rank reads the first matching chain node. -/
theorem spellRankOf_first (n m : ChainNode) (id : Nat) :
    spellRankOf [(id, n), (id, m)] id = n.rank := by
  simp [spellRankOf, chainNodeOf]

/-- Absent items count zero. -/
theorem itemCount_nil (item : Nat) :
    itemCount [] item = 0 := by simp [itemCount]

/-- First match wins for item counts. -/
theorem itemCount_first (item k1 k2 : Nat) :
    itemCount [(item, k1), (item, k2)] item = k1 := by
  simp [itemCount]

/-- Bounded list reads: head hit and past-end default. -/
theorem listGetD_pins :
    listGetD [7, 8] 0 99 = 7 ∧ listGetD [7, 8] 5 99 = 99
      ∧ listGetD ([] : List Nat) 0 99 = 99 := by decide

/-! ## Spell-shape helpers -/

/-- Combo need is the finishing-move mask test. -/
theorem needsComboPoints_eq (s : SpellInfo) :
    needsComboPoints s
      = hasBit s.attributesEx attrExNeedsComboMask := rfl

/-- Baseline spell needs no combo. -/
theorem needsComboPoints_fx :
    needsComboPoints fxSpell = false := by
  simp [needsComboPoints, fxSpell, hasBit]

/-- Either finishing-move bit alone needs combo. -/
theorem needsComboPoints_bits :
    needsComboPoints
        { fxSpell with attributesEx := 0x0010_0000 } = true
      ∧ needsComboPoints
          { fxSpell with attributesEx := 0x0040_0000 } = true
      ∧ needsComboPoints
          { fxSpell with attributesEx := 0x0000_0001 } = false := by
  decide

/-- Behind-only: exact-ex2-plus-bit shape, or the custom flag. -/
theorem isFromBehindOnly_eq (s : SpellInfo) :
    isFromBehindOnly s
      = ((s.attributesEx2 == attrEx2BehindExact
          && hasBit s.attributesEx attrExBehindBit)
        || hasBit s.custom customBehindTarget) := rfl

/-- Behind-only attribute arm fires on the exact shape. -/
theorem isFromBehindOnly_attr_pin :
    isFromBehindOnly { fxSpell with
      attributesEx2 := 0x0010_0000,
      attributesEx := 0x0000_0200 } = true := by decide

/-- Behind-only needs both attribute halves. -/
theorem isFromBehindOnly_half_pins :
    isFromBehindOnly { fxSpell with
        attributesEx2 := 0x0010_0000 } = false
      ∧ isFromBehindOnly { fxSpell with
          attributesEx := 0x0000_0200 } = false := by decide

/-- Behind-only custom arm fires alone. -/
theorem isFromBehindOnly_custom_pin :
    isFromBehindOnly { fxSpell with custom := 0x040 } = true := by
  decide

/-- LOS ignore is the ex2 bit test. -/
theorem ignoreLineOfSight_eq (s : SpellInfo) :
    ignoreLineOfSight s
      = hasBit s.attributesEx2 attrEx2IgnoreLineOfSight := rfl

/-- LOS-ignore pins. -/
theorem ignoreLineOfSight_pins :
    ignoreLineOfSight fxSpell = false
      ∧ ignoreLineOfSight
          { fxSpell with attributesEx2 := 0x0000_0004 } = true := by
  decide

/-- The fifteen area-effect target ids all test true. -/
theorem isAreaEffectTarget_true_ids :
    isAreaEffectTarget 7 = true ∧ isAreaEffectTarget 8 = true
      ∧ isAreaEffectTarget 15 = true
      ∧ isAreaEffectTarget 16 = true
      ∧ isAreaEffectTarget 20 = true
      ∧ isAreaEffectTarget 24 = true
      ∧ isAreaEffectTarget 28 = true
      ∧ isAreaEffectTarget 30 = true
      ∧ isAreaEffectTarget 31 = true
      ∧ isAreaEffectTarget 33 = true
      ∧ isAreaEffectTarget 34 = true
      ∧ isAreaEffectTarget 37 = true
      ∧ isAreaEffectTarget 52 = true
      ∧ isAreaEffectTarget 56 = true
      ∧ isAreaEffectTarget 61 = true := by decide

/-- Neighboring ids are not area-effect targets. -/
theorem isAreaEffectTarget_false_pins :
    isAreaEffectTarget 0 = false ∧ isAreaEffectTarget 6 = false
      ∧ isAreaEffectTarget 25 = false
      ∧ isAreaEffectTarget 62 = false
      ∧ isAreaEffectTarget 1000 = false := by decide

/-- Explicit-positive census: 21/35/45/57/61. -/
theorem isExplicitPositiveTarget_census :
    isExplicitPositiveTarget 21 = true
      ∧ isExplicitPositiveTarget 35 = true
      ∧ isExplicitPositiveTarget 45 = true
      ∧ isExplicitPositiveTarget 57 = true
      ∧ isExplicitPositiveTarget 61 = true
      ∧ isExplicitPositiveTarget 6 = false
      ∧ isExplicitPositiveTarget 25 = false := by decide

/-- Area-positive census: 20/30/31/33/34/37/56/61. -/
theorem isAreaPositiveTarget_census :
    isAreaPositiveTarget 20 = true
      ∧ isAreaPositiveTarget 30 = true
      ∧ isAreaPositiveTarget 31 = true
      ∧ isAreaPositiveTarget 33 = true
      ∧ isAreaPositiveTarget 34 = true
      ∧ isAreaPositiveTarget 37 = true
      ∧ isAreaPositiveTarget 56 = true
      ∧ isAreaPositiveTarget 61 = true
      ∧ isAreaPositiveTarget 21 = false
      ∧ isAreaPositiveTarget 7 = false := by decide

/-- Explicit-combo census (P-GAT-11): 6/21/25/35/45/53/57/61. -/
theorem isExplicitComboTarget_census :
    isExplicitComboTarget 6 = true
      ∧ isExplicitComboTarget 21 = true
      ∧ isExplicitComboTarget 25 = true
      ∧ isExplicitComboTarget 35 = true
      ∧ isExplicitComboTarget 45 = true
      ∧ isExplicitComboTarget 53 = true
      ∧ isExplicitComboTarget 57 = true
      ∧ isExplicitComboTarget 61 = true
      ∧ isExplicitComboTarget 1 = false
      ∧ isExplicitComboTarget 38 = false := by decide

/-- Hostile pair is player-versus-creature xor
(EXC-GAT-20 substrate; the gate pins live at
`checkExplicitUnit`). -/
theorem isHostilePair_table :
    isHostilePair true false = true
      ∧ isHostilePair false true = true
      ∧ isHostilePair true true = false
      ∧ isHostilePair false false = false :=
  ⟨rfl, rfl, rfl, rfl⟩

/-- The hostile test is symmetric. -/
theorem isHostilePair_comm (a b : Bool) :
    isHostilePair a b = isHostilePair b a := by
  cases a <;> cases b <;> rfl

/-- Creature-type masks: players read humanoid, type 0 zero. -/
theorem creatureTypeMask_pins :
    creatureTypeMask true 0 = 64
      ∧ creatureTypeMask false 0 = 0
      ∧ creatureTypeMask false 1 = 1
      ∧ creatureTypeMask false 7 = 64
      ∧ creatureTypeMask false 6 = 32 := by decide

/-- Type-0 victims always read mask 0 off the player path. -/
theorem creatureTypeMask_zero :
    creatureTypeMask false 0 = 0 := rfl

/-- Creature-type gate: aura 8179 always exempts. -/
theorem checkTargetCreatureType_of_aura8179
    (s : SpellInfo) (v : UnitTargetInfo)
    (h : v.hasAura8179 = true) :
    checkTargetCreatureType s v = true := by
  simp [checkTargetCreatureType, h]

/-- Creature-type gate: spell 603 refuses player-owned. -/
theorem checkTargetCreatureType_603_owned_pin :
    checkTargetCreatureType { fxSpell with id := 603 }
      { fxVictim with playerOwned := true } = false := by decide

/-- Creature-type gate: zero spell mask passes. -/
theorem checkTargetCreatureType_zero_mask_pin :
    checkTargetCreatureType fxSpell fxVictim = true := by decide

/-- Creature-type gate: Dismiss Pet clears the mask. -/
theorem checkTargetCreatureType_dismiss_pin :
    checkTargetCreatureType
      { fxSpell with id := 2641, targetCreatureType := 1 }
      { fxVictim with creatureType := 7 } = true := by decide

/-- Creature-type gate: matching mask passes, missing fails. -/
theorem checkTargetCreatureType_mask_pins :
    checkTargetCreatureType
        { fxSpell with targetCreatureType := 64 } fxVictim = true
      ∧ checkTargetCreatureType
          { fxSpell with targetCreatureType := 1 } fxVictim
          = false := by decide

/-! ## Power cost (P-GAT-9 body) -/

/-- EXC-GAT-14 rank + 14b + 14c + 14d arms CLOSED
(410-GAT-14a/b/c/d, named at `powerCost`): the flat arm
is the ranked form `manaCost + manaCostPerLevel *
(spellRank / 5 - baseLevel)` (`Spell.cpp:7051`) plus
the school flat modifier (`Spell.cpp:7080`), on the
non-use-all-mana, no-percentage, scaling-unset,
zero-mult branch. -/
theorem powerCost_flat_eq (s : SpellInfo) (c : CasterInfo)
    (hall : hasBit s.attributesEx attrExUseAllMana = false)
    (hpct : s.manaCostPercentage = 0)
    (hscale : hasBit s.attributes attrScalesWithCreatureLevel
      = false)
    (hmult : c.powerCostPctMult = 0) :
    powerCost s c
      = (if (s.manaCost : Int)
            + (s.manaCostPerLevel : Int)
              * (((spellRank s c / 5 : Nat) : Int)
                - (s.baseLevel : Int))
            + c.powerCostFlatMod
            < 0 then 0
          else ((s.manaCost : Int)
            + (s.manaCostPerLevel : Int)
              * (((spellRank s c / 5 : Nat) : Int)
                - (s.baseLevel : Int))
            + c.powerCostFlatMod).toNat) := by
  unfold powerCost
  simp [hall, hpct, hscale, hmult]

/-- Use-all-mana on health power drains the health value. -/
theorem powerCost_use_all_health_pin :
    powerCost { fxSpell with
      attributesEx := 0x0000_0002,
      powerType := AzerothSpec.Cast.powerHealth } fxCaster
      = 100 := by decide

/-- Use-all-mana off health drains the current pool. -/
theorem powerCost_use_all_pool_pin :
    powerCost { fxSpell with attributesEx := 0x0000_0002 }
      { fxCaster with powerForSpell := 77 } = 77 := by decide

/-- Baseline cost is zero. -/
theorem powerCost_fx_zero : powerCost fxSpell fxCaster = 0 := by
  decide

/-- Flat cost passes through at base level 0. -/
theorem powerCost_flat_pin :
    powerCost { fxSpell with manaCost := 50 } fxCaster = 50 := by
  decide

/-- Rank-0 player read pin (14a-closed shape): per-level
term at base level 10, `100 + 5 * (0 - 10) = 50`. -/
theorem powerCost_per_level_pin :
    powerCost { fxSpell with
      manaCost := 100, manaCostPerLevel := 5,
      baseLevel := 10 } fxCaster = 50 := by decide

/-- Negative totals floor at zero. -/
theorem powerCost_floor_pin :
    powerCost { fxSpell with
      manaCost := 10, manaCostPerLevel := 5,
      baseLevel := 10 } fxCaster = 0 := by decide

/-- Percentage arm on mana reads create mana (`200*25/100`). -/
theorem powerCost_pct_mana_pin :
    powerCost { fxSpell with manaCostPercentage := 25 }
      { fxCaster with createMana := 200 } = 50 := by decide

/-- Percentage arm on health reads create health. -/
theorem powerCost_pct_health_pin :
    powerCost { fxSpell with
      manaCostPercentage := 10,
      powerType := AzerothSpec.Cast.powerHealth }
      { fxCaster with createHealth := 300 } = 30 := by decide

/-- Percentage arm off mana/health reads max power. -/
theorem powerCost_pct_other_pin :
    powerCost { fxSpell with
      manaCostPercentage := 50, powerType := 3 }
      { fxCaster with maxPowerForSpell := 80 } = 40 := by decide

/-- Flat and percentage arms add (`5 + 100*10/100 = 15`). -/
theorem powerCost_flat_plus_pct_pin :
    powerCost { fxSpell with
      manaCost := 5, manaCostPercentage := 10 } fxCaster
      = 15 := by decide

/-- EXC-GAT-14a: players read rank 0 at any level (the C++
skill value is unmodeled). -/
theorem spellRank_player_eq_zero (s : SpellInfo)
    (c : CasterInfo) (h : c.isPlayerGuid = true) :
    spellRank s c = 0 := by
  unfold spellRank
  simp [h]

/-- EXC-GAT-14a: creatures read the caster level uncapped
(`maxLevel` 0 disables the cap). -/
theorem spellRank_creature_level_pin :
    spellRank { fxSpell with maxSpellLevel := 0 }
      { fxCaster with
        isPlayerGuid := false, casterLevel := 10 }
      = 10 := by decide

/-- EXC-GAT-14a: the `maxLevel * 5` cap clamps high levels. -/
theorem spellRank_creature_cap_pin :
    spellRank { fxSpell with maxSpellLevel := 10 }
      { fxCaster with
        isPlayerGuid := false, casterLevel := 60 }
      = 50 := by decide

/-- EXC-GAT-14a: levels below the cap pass through. -/
theorem spellRank_creature_below_cap_pin :
    spellRank { fxSpell with maxSpellLevel := 10 }
      { fxCaster with
        isPlayerGuid := false, casterLevel := 10 }
      = 10 := by decide

/-- EXC-GAT-14a: the 91026 shape at creature rank 10 costs
40 (`50 + 10 * (10 / 5 - 3)`); the probe asserts the gate
denies a 39 pool. -/
theorem powerCost_creature_rank_pin :
    powerCost { fxSpell with
      manaCost := 50, manaCostPerLevel := 10,
      baseLevel := 3, maxSpellLevel := 0 }
      { fxCaster with
        isPlayerGuid := false, casterLevel := 10 }
      = 40 := by decide

/-- EXC-GAT-14a: the 91026 shape at player rank 0 costs 20
(`50 + 10 * (0 - 3)`); golden power:10/11 pin this read. -/
theorem powerCost_player_rank_zero_pin :
    powerCost { fxSpell with
      manaCost := 50, manaCostPerLevel := 10,
      baseLevel := 3, maxSpellLevel := 0 }
      fxCaster = 20 := by decide

/-- EXC-GAT-14a: a capped rank flows through the cost
equation (`maxLevel` 1 clamps rank 60 to 5:
`50 + 10 * (5 / 5 - 3) = 30`). -/
theorem powerCost_rank_cap_pin :
    powerCost { fxSpell with
      manaCost := 50, manaCostPerLevel := 10,
      baseLevel := 3, maxSpellLevel := 1 }
      { fxCaster with
        isPlayerGuid := false, casterLevel := 60 }
      = 30 := by decide

/-- EXC-GAT-14b: the 91020 shape with a +50 school flat
modifier costs 150 (`100 + 50`); the probe asserts the
gate denies a 100 pool. -/
theorem powerCost_flat_mod_pin :
    powerCost { fxSpell with manaCost := 100 }
      { fxCaster with powerCostFlatMod := 50 } = 150 := by
  decide

/-- EXC-GAT-14b: the read is signed — a -30 modifier cuts
a 100 cost to 70. -/
theorem powerCost_flat_mod_negative_pin :
    powerCost { fxSpell with manaCost := 100 }
      { fxCaster with powerCostFlatMod := -30 } = 70 := by
  decide

/-- EXC-GAT-14b: the floor applies after the modifier —
10 - 50 pays 0. -/
theorem powerCost_flat_mod_floor_pin :
    powerCost { fxSpell with manaCost := 10 }
      { fxCaster with powerCostFlatMod := -50 } = 0 := by
  decide

/-- EXC-GAT-14b: the use-all-mana drain returns before the
flat modifier — pool 77 with +50 still pays 77. -/
theorem powerCost_flat_mod_use_all_ignores_pin :
    powerCost { fxSpell with
      attributesEx := 0x0000_0002, manaCost := 100 }
      { fxCaster with
        powerForSpell := 77, powerCostFlatMod := 50 }
      = 77 := by decide

/-- EXC-GAT-14c: the 91980 probe shape at caster level 10
costs 47 (`100 / 2.1013`, truncated); the probe asserts
the gate starts a 50 pool. Player caster: scaling reads
`GetLevel` on any unit kind. -/
theorem powerCost_creature_scale_pin :
    powerCost { fxSpell with
      attributes := 0x0008_0000, manaCost := 100,
      spellLevel := 20 }
      { fxCaster with casterLevel := 10 } = 47 := by
  norm_num [powerCost, spellRank, hasBit,
    attrScalesWithCreatureLevel, attrExUseAllMana,
    ratTrunc, ratFloor, fxSpell, fxCaster]

/-- EXC-GAT-14c: truncation direction, not rounding — 105
quotients 49.97 and pays 49. -/
theorem powerCost_creature_scale_trunc_pin :
    powerCost { fxSpell with
      attributes := 0x0008_0000, manaCost := 105,
      spellLevel := 20 }
      { fxCaster with casterLevel := 10 } = 49 := by
  norm_num [powerCost, spellRank, hasBit,
    attrScalesWithCreatureLevel, attrExUseAllMana,
    ratTrunc, ratFloor, fxSpell, fxCaster]

/-- EXC-GAT-14c: caster level 0 (a missing Rust record)
pins the Rust `f32` fallthrough 0. -/
theorem powerCost_creature_scale_level_zero_pin :
    powerCost { fxSpell with
      attributes := 0x0008_0000, manaCost := 100,
      spellLevel := 20 }
      { fxCaster with casterLevel := 0 } = 0 := by
  decide

/-- EXC-GAT-14c: the attribute gates the scaling — unset
pays the full 100 at the same levels. -/
theorem powerCost_creature_scale_unset_pin :
    powerCost { fxSpell with
      manaCost := 100, spellLevel := 20 }
      { fxCaster with casterLevel := 10 } = 100 := by
  decide

/-- EXC-GAT-14d: the 91020 probe shape with a 0.5 school
percent multiplier costs 150 (`100 * 1.5`); the probe
asserts the gate denies a 100 pool. -/
theorem powerCost_pct_mult_pin :
    powerCost { fxSpell with manaCost := 100 }
      { fxCaster with powerCostPctMult := (1 / 2 : Rat) }
      = 150 := by
  norm_num [powerCost, spellRank, hasBit,
    attrScalesWithCreatureLevel, attrExUseAllMana,
    ratTrunc, ratFloor, fxSpell, fxCaster]

/-- EXC-GAT-14d: truncation direction, not rounding —
`100 * 1.037 = 103.7` pays 103. -/
theorem powerCost_pct_mult_trunc_pin :
    powerCost { fxSpell with manaCost := 100 }
      { fxCaster with
        powerCostPctMult := (37 / 1000 : Rat) }
      = 103 := by
  norm_num [powerCost, spellRank, hasBit,
    attrScalesWithCreatureLevel, attrExUseAllMana,
    ratTrunc, ratFloor, fxSpell, fxCaster]

/-- EXC-GAT-14d: the floor applies after the
multiplier — a -2.0 field drives cost 100 to -100,
which pays 0. -/
theorem powerCost_pct_mult_floor_pin :
    powerCost { fxSpell with manaCost := 100 }
      { fxCaster with powerCostPctMult := (-2 : Rat) }
      = 0 := by
  norm_num [powerCost, spellRank, hasBit,
    attrScalesWithCreatureLevel, attrExUseAllMana,
    ratTrunc, ratFloor, fxSpell, fxCaster]

/-- EXC-GAT-14d: a discounting field cuts the cost —
a -0.5 field on cost 100 pays 50. -/
theorem powerCost_pct_mult_discount_pin :
    powerCost { fxSpell with manaCost := 100 }
      { fxCaster with
        powerCostPctMult := (-1 / 2 : Rat) }
      = 50 := by
  norm_num [powerCost, spellRank, hasBit,
    attrScalesWithCreatureLevel, attrExUseAllMana,
    ratTrunc, ratFloor, fxSpell, fxCaster]

/-! ## Shapeshift body (P-GAT-8) -/

/-- Shapeshift verdicts stay inside pass / 61 / 86. -/
theorem shapeshiftCastError_code_set (c : CasterInfo)
    (s : SpellInfo) :
    shapeshiftCastError c s = none
      ∨ shapeshiftCastError c s = some failedNotShapeshift
      ∨ shapeshiftCastError c s = some failedOnlyShapeshift := by
  have hgen : ∀ v : Option Nat, shapeshiftCastError c s = v →
      v = none ∨ v = some failedNotShapeshift
        ∨ v = some failedOnlyShapeshift := by
    intro v hv
    unfold shapeshiftCastError at hv
    cases hff : c.formFlags1 <;> rw [hff] at hv <;>
      dsimp only at hv <;> split_ifs at hv <;> simp_all
  exact hgen _ rfl

/-- Learn-spell effect fixture (talent bypass arm). -/
def fxLearnEffect : EffectInfo where
  effect := 36
  implicitTargetA := 0
  implicitTargetB := 0
  positive := false

/-- Talent-learn bypass passes even in a forbidden form. -/
theorem shapeshiftCastError_talent_pin :
    shapeshiftCastError { fxCaster with form := 1 }
      { fxSpell with
        talentCost := 1, stancesNot := 1,
        effects := [fxLearnEffect] } = none := by decide

/-- Forbidden stance fails `NOT_SHAPESHIFT` (form 1 vs mask 1). -/
theorem shapeshiftCastError_stancesNot_pin :
    shapeshiftCastError { fxCaster with form := 1 }
      { fxSpell with stancesNot := 1 }
      = some failedNotShapeshift := by decide

/-- Required stance passes (form 1 vs mask 1). -/
theorem shapeshiftCastError_stances_pin :
    shapeshiftCastError { fxCaster with form := 1 }
      { fxSpell with stances := 1 } = none := by decide

/-- Stance mask scales with the form byte (form 3, mask 4). -/
theorem shapeshiftCastError_form3_pin :
    shapeshiftCastError { fxCaster with form := 3 }
      { fxSpell with stancesNot := 4 }
      = some failedNotShapeshift := by decide

/-- Unknown form row passes. -/
theorem shapeshiftCastError_unknown_form_pin :
    shapeshiftCastError { fxCaster with form := 2 } fxSpell
      = none := by decide

/-- Act-as-shifted with `NOT_SHAPESHIFT` fails 61. -/
theorem shapeshiftCastError_shifted_not_pin :
    shapeshiftCastError
      { fxCaster with form := 2, formFlags1 := some 0 }
      { fxSpell with attributes := 0x0001_0000 }
      = some failedNotShapeshift := by decide

/-- Act-as-shifted with stance requirement fails 86. -/
theorem shapeshiftCastError_shifted_only_pin :
    shapeshiftCastError
      { fxCaster with form := 2, formFlags1 := some 0 }
      { fxSpell with stances := 1 }
      = some failedOnlyShapeshift := by decide

/-- Stance form without the ex2 pass bit fails 86. -/
theorem shapeshiftCastError_stance_only_pin :
    shapeshiftCastError
      { fxCaster with form := 2, formFlags1 := some 1 }
      { fxSpell with stances := 1 }
      = some failedOnlyShapeshift := by decide

/-- The ex2 pass bit clears the stance requirement. -/
theorem shapeshiftCastError_stance_ex2_pin :
    shapeshiftCastError
      { fxCaster with form := 2, formFlags1 := some 1 }
      { fxSpell with
        stances := 1, attributesEx2 := 0x0008_0000 }
      = none := by decide

/-- Unshifted caster, stance spell, no ex2 bit: 86. -/
theorem shapeshiftCastError_unshifted_pin :
    shapeshiftCastError fxCaster { fxSpell with stances := 1 }
      = some failedOnlyShapeshift := by decide

/-! ## Rank selection (P-GAT-5) -/

/-- Rank-shaped effect fixture: apply-aura, friend target,
positive. -/
def fxRankEffect : EffectInfo where
  effect := 6
  implicitTargetA := 21
  implicitTargetB := 0
  positive := true

/-- Two-rank chain fixture: 100 (level 50) over 90 (level 20). -/
def fxRankSpells : List SpellInfo :=
  [{ fxSpell with
     id := 100, spellLevel := 50, effects := [fxRankEffect] },
   { fxSpell with
     id := 90, spellLevel := 20, effects := [fxRankEffect] }]

/-- Chain fixture: 100 prev 90 rank 2; 90 first rank 1. -/
def fxRankChains : List (Nat × ChainNode) :=
  [(100, ⟨90, 90, 2, 0⟩), (90, ⟨0, 90, 1, 0⟩)]

/-- Rank shape fires on apply-aura positive friend effect. -/
theorem rankShaped_fx : rankShaped fxRankEffect = true := by
  decide

/-- Non-positive effects are never rank-shaped. -/
theorem rankShaped_of_not_positive (e : EffectInfo)
    (h : e.positive = false) : rankShaped e = false := by
  simp [rankShaped, h]

/-- Area-aura-party effect fixture (rank shape). -/
def fxAreaEffect : EffectInfo where
  effect := 35
  implicitTargetA := 0
  implicitTargetB := 0
  positive := true

/-- Area-aura-party effects are rank-shaped when positive. -/
theorem rankShaped_area_pin :
    rankShaped fxAreaEffect = true := by decide

/-- Enemy-targeted apply-aura is not rank-shaped. -/
theorem rankShaped_enemy_pin :
    rankShaped { fxRankEffect with implicitTargetA := 6 }
      = false := by decide

/-- Zero fuel walks nowhere. -/
theorem selectRankWalk_zero (spells : List SpellInfo)
    (chains : List (Nat × ChainNode)) (lvl cur : Nat) :
    selectRankWalk spells chains lvl 0 cur = none := rfl

/-- A missing cursor row ends the walk with `none`. -/
theorem selectRankWalk_missing_pin :
    selectRankWalk [] fxRankChains 60 3 100 = none := by decide

/-- The walk qualifies the cursor at `level + 10 ≥ spellLevel`
(boundary included: 40 + 10 = 50). -/
theorem selectRankWalk_qualify_pin :
    selectRankWalk fxRankSpells fxRankChains 40 3 100
      = some 100 := by decide

/-- The walk steps to `prev` and qualifies there
(10 + 10 = 20). -/
theorem selectRankWalk_step_pin :
    selectRankWalk fxRankSpells fxRankChains 10 3 100
      = some 90 := by decide

/-- The walk ends `none` past the chain head (9 + 10 < 20). -/
theorem selectRankWalk_end_pin :
    selectRankWalk fxRankSpells fxRankChains 9 3 100
      = none := by decide

/-- Fast case keeps the requested rank. -/
theorem selectAuraRankForLevel_fast_pin :
    selectAuraRankForLevel fxRankSpells fxRankChains 100 40
      = some 100 := by decide

/-- Downrank picks the lower qualifying rank. -/
theorem selectAuraRankForLevel_down_pin :
    selectAuraRankForLevel fxRankSpells fxRankChains 100 10
      = some 90 := by decide

/-- No qualifying rank reads `none` (arms P-GAT-19). -/
theorem selectAuraRankForLevel_none_pin :
    selectAuraRankForLevel fxRankSpells fxRankChains 100 9
      = none := by decide

/-- Missing requested row reads `none`. -/
theorem selectAuraRankForLevel_missing_pin :
    selectAuraRankForLevel fxRankSpells fxRankChains 777 60
      = none := by decide

/-- Passive spells keep their rank at any target level. -/
theorem selectAuraRankForLevel_passive_pin :
    selectAuraRankForLevel
      [{ fxSpell with
         id := 100, spellLevel := 50,
         attributes := attrPassive,
         effects := [fxRankEffect] }] fxRankChains 100 0
      = some 100 := by decide

/-- Unranked spells (rank 0) keep their rank. -/
theorem selectAuraRankForLevel_unranked_pin :
    selectAuraRankForLevel fxRankSpells [] 100 0 = some 100 := by
  decide

/-- Unshaped spells keep their rank. -/
theorem selectAuraRankForLevel_unshaped_pin :
    selectAuraRankForLevel
      [{ fxSpell with id := 100, spellLevel := 50 }]
      fxRankChains 100 0 = some 100 := by decide

/-! ## P-GAT-1 unknown spell and GAT-29 packet emission -/

/-- P-GAT-1: a missing row is the unknown-spell drop. -/
theorem gateUnknownSpell_none :
    gateUnknownSpell none = true := rfl

/-- P-GAT-1: a resolved row passes. -/
theorem gateUnknownSpell_some (s : SpellInfo) :
    gateUnknownSpell (some s) = false := rfl

/-- P-GAT-1 characterization: unknown exactly on `none`. -/
theorem gateUnknownSpell_iff (r : Option SpellInfo) :
    gateUnknownSpell r = true ↔ r = none := by
  cases r <;> simp [gateUnknownSpell]

/-- EXC-GAT-29 CLOSED (named at `emitsFailurePacket`):
failure packets are emitted for every cast, triggered or
not — C++ silences ONLY `OK + triggered`. -/
theorem emitsFailurePacket_always (o : CastOptions) :
    emitsFailurePacket o = true := rfl

/-- EXC-GAT-29 CLOSED pin: triggered failures send. -/
theorem emitsFailurePacket_triggered_pin :
    emitsFailurePacket { fxOpts with triggered := true }
      = true := rfl

/-! ## P-GAT-2 dead caster -/

/-- P-GAT-2: dead, non-bypassed, non-triggered fails
`CASTER_DEAD` (EXC-GAT-9 CLOSED by 406-GAT-9). -/
theorem gateDeadCaster_of_dead (c : CasterInfo)
    (s : SpellInfo) (o : CastOptions)
    (h1 : casterAlive c = false)
    (hp : hasBit s.attributes attrPassiveBit = false)
    (ha : hasBit s.attributes attrAllowCastWhileDead = false)
    (h2 : o.triggered = false)
    (hb : o.triggeredByAura = false) :
    gateDeadCaster c s o = some failedCasterDead := by
  simp [gateDeadCaster, h1, hp, ha, h2, hb]

/-- P-GAT-2: a dead aura-triggered cast fails `DONT_REPORT`
(EXC-GAT-9 CLOSED by 406-GAT-9). -/
theorem gateDeadCaster_of_triggered_byaura (c : CasterInfo)
    (s : SpellInfo) (o : CastOptions)
    (h1 : casterAlive c = false)
    (hp : hasBit s.attributes attrPassiveBit = false)
    (ha : hasBit s.attributes attrAllowCastWhileDead = false)
    (hb : o.triggeredByAura = true) :
    gateDeadCaster c s o = some excGate7FailedDontReport := by
  simp [gateDeadCaster, h1, hp, ha, hb]

/-- P-GAT-2: a living caster passes. -/
theorem gateDeadCaster_of_alive (c : CasterInfo)
    (s : SpellInfo) (o : CastOptions)
    (h : casterAlive c = true) :
    gateDeadCaster c s o = none := by
  simp [gateDeadCaster, h]

/-- P-GAT-2: passive spells bypass the dead gate
(EXC-GAT-9 CLOSED by 406-GAT-9). -/
theorem gateDeadCaster_of_passive (c : CasterInfo)
    (s : SpellInfo) (o : CastOptions)
    (hp : hasBit s.attributes attrPassiveBit = true) :
    gateDeadCaster c s o = none := by
  simp [gateDeadCaster, hp]

/-- P-GAT-2: allow-while-dead spells bypass the dead gate
(EXC-GAT-9 CLOSED by 406-GAT-9). -/
theorem gateDeadCaster_of_allow_while_dead (c : CasterInfo)
    (s : SpellInfo) (o : CastOptions)
    (ha : hasBit s.attributes attrAllowCastWhileDead = true) :
    gateDeadCaster c s o = none := by
  simp [gateDeadCaster, ha]

/-- P-GAT-2 (EXC-GAT-9 CLOSED by 406-GAT-9): only a dead
triggered NON-`byaura` cast proceeds past this gate. -/
theorem gateDeadCaster_of_triggered (c : CasterInfo)
    (s : SpellInfo) (o : CastOptions) (h : o.triggered = true)
    (hb : o.triggeredByAura = false) :
    gateDeadCaster c s o = none := by
  simp [gateDeadCaster, h, hb]

/-- P-GAT-2 characterization: the gate fails 19 exactly on
dead, non-bypassed, non-triggered, non-`byaura`. -/
theorem gateDeadCaster_eq_some_iff (c : CasterInfo)
    (s : SpellInfo) (o : CastOptions) :
    gateDeadCaster c s o = some failedCasterDead
      ↔ (casterAlive c = false
        ∧ hasBit s.attributes attrPassiveBit = false
        ∧ hasBit s.attributes attrAllowCastWhileDead = false
        ∧ o.triggered = false ∧ o.triggeredByAura = false) := by
  unfold gateDeadCaster
  split_ifs with h <;> simp_all [excGate7FailedDontReport, failedCasterDead]

/-- P-GAT-2 characterization: the gate fails `DONT_REPORT`
exactly on dead, non-bypassed, `byaura` (`byaura` unsets
the triggered skip whatever `triggered` reads). -/
theorem gateDeadCaster_eq_some_dontReport_iff (c : CasterInfo)
    (s : SpellInfo) (o : CastOptions) :
    gateDeadCaster c s o = some excGate7FailedDontReport
      ↔ (casterAlive c = false
        ∧ hasBit s.attributes attrPassiveBit = false
        ∧ hasBit s.attributes attrAllowCastWhileDead = false
        ∧ o.triggeredByAura = true) := by
  unfold gateDeadCaster
  split_ifs with h <;> simp_all [excGate7FailedDontReport, failedCasterDead]

/-- P-GAT-2 concrete pins: dead baseline fails 19, dead
`byaura` fails 23, passive and allow-while-dead pass,
alive passes. -/
theorem gateDeadCaster_pins :
    gateDeadCaster { fxCaster with unitAlive := false } fxSpell fxOpts
        = some failedCasterDead
      ∧ gateDeadCaster { fxCaster with unitAlive := false } fxSpell
          { fxOpts with triggered := true, triggeredByAura := true }
        = some excGate7FailedDontReport
      ∧ gateDeadCaster { fxCaster with unitAlive := false }
          { fxSpell with attributes := attrPassiveBit } fxOpts = none
      ∧ gateDeadCaster { fxCaster with unitAlive := false }
          { fxSpell with attributes := attrAllowCastWhileDead } fxOpts
        = none
      ∧ gateDeadCaster fxCaster fxSpell fxOpts = none := by decide

/-! ## P-GAT-3 loss of control -/

/-- P-GAT-3: stun dominates every later flag on a
non-triggered cast (EXC-GAT-1 CLOSED: triggered casts skip
the gate). -/
theorem gateLossOfControl_of_stunned (c : CasterInfo)
    (s : SpellInfo) (o : CastOptions)
    (h : hasBit c.unitFlags unitFlagStunned = true)
    (ht : o.triggered = false) :
    gateLossOfControl c s o = some failedStunned := by
  simp [gateLossOfControl, h, ht]

/-- P-GAT-3: triggered casts skip the control flags
(EXC-GAT-1 CLOSED). -/
theorem gateLossOfControl_of_triggered (c : CasterInfo)
    (s : SpellInfo) (o : CastOptions) (h : o.triggered = true) :
    gateLossOfControl c s o = none := by
  simp [gateLossOfControl, h]

/-- P-GAT-3 order pin: stun beats confuse and flee. -/
theorem gateLossOfControl_stun_first_pin :
    gateLossOfControl
      { fxCaster with
        unitFlags := 0x0004_0000 ||| 0x0040_0000 ||| 0x0080_0000 }
      fxSpell fxOpts = some failedStunned := by decide

/-- P-GAT-3 order pin: confuse beats flee. -/
theorem gateLossOfControl_confuse_pin :
    gateLossOfControl
      { fxCaster with
        unitFlags := 0x0040_0000 ||| 0x0080_0000 } fxSpell fxOpts
      = some failedConfused := by decide

/-- P-GAT-3: flee alone fails `FLEEING`. -/
theorem gateLossOfControl_flee_pin :
    gateLossOfControl
      { fxCaster with unitFlags := 0x0080_0000 } fxSpell fxOpts
      = some failedFleeing := by decide

/-- P-GAT-3: silence needs prevention type 1 and the flag. -/
theorem gateLossOfControl_silence_pin :
    gateLossOfControl
      { fxCaster with unitFlags := 0x0000_2000 }
      { fxSpell with preventionType := 1 } fxOpts
      = some failedSilenced := by decide

/-- P-GAT-3: the silence flag alone (wrong type) passes. -/
theorem gateLossOfControl_silence_type_pin :
    gateLossOfControl
      { fxCaster with unitFlags := 0x0000_2000 } fxSpell fxOpts
      = none := by decide

/-- P-GAT-3: pacify needs prevention type 2 and the flag. -/
theorem gateLossOfControl_pacify_pin :
    gateLossOfControl
      { fxCaster with unitFlags := 0x0002_0000 }
      { fxSpell with preventionType := 2 } fxOpts
      = some failedPacified := by decide

/-- P-GAT-3: flag-free casters pass. -/
theorem gateLossOfControl_clean_pin :
    gateLossOfControl fxCaster
      { fxSpell with preventionType := 1 } fxOpts = none := by decide

/-- P-GAT-3 code set: only 100/22/30/96/90 or pass. -/
theorem gateLossOfControl_code_set (c : CasterInfo)
    (s : SpellInfo) (o : CastOptions) :
    gateLossOfControl c s o = none
      ∨ gateLossOfControl c s o = some failedStunned
      ∨ gateLossOfControl c s o = some failedConfused
      ∨ gateLossOfControl c s o = some failedFleeing
      ∨ gateLossOfControl c s o = some failedSilenced
      ∨ gateLossOfControl c s o = some failedPacified := by
  unfold gateLossOfControl
  split_ifs <;> simp_all

/-! ## P-GAT-4 known spell -/

/-- EXC-GAT-10 unknown-drop CLOSED (named at
`gateKnownSpell`): a non-triggered client-path cast of an
untaught spell hits the handler-miss marker (`failedUnknown`,
145); `checkCast` maps it to silent `.unknownSpell`. -/
theorem gateKnownSpell_of_unknown (c : CasterInfo) (s : SpellInfo)
    (o : CastOptions) (h0 : o.triggered = false)
    (h1 : o.skipKnown = false)
    (h2 : o.castItemEntry = none)
    (h3 : c.knowsRequested = false) :
    gateKnownSpell c s o = some failedUnknown := by
  simp [gateKnownSpell, h0, h1, h2, h3]

/-- EXC-GAT-10 passive half CLOSED (named at
`gateKnownSpell`): a non-triggered client-path cast of a
passive spell by a player hits the handler-miss marker,
even when taught (C++ drops `IsPassiveSpell()` in the
same handler `||`). -/
theorem gateKnownSpell_of_passive (c : CasterInfo) (s : SpellInfo)
    (o : CastOptions) (h0 : o.triggered = false)
    (h1 : o.skipKnown = false)
    (h2 : o.castItemEntry = none)
    (h3 : c.isPlayerGuid = true)
    (h4 : hasBit s.attributes attrPassiveBit = true) :
    gateKnownSpell c s o = some failedUnknown := by
  simp [gateKnownSpell, h0, h1, h2, h3, h4]

/-- P-GAT-4: triggered casts skip the handler check (no
known/passive check in C++ `CheckCast`). -/
theorem gateKnownSpell_of_triggered (c : CasterInfo) (s : SpellInfo)
    (o : CastOptions) (h : o.triggered = true) :
    gateKnownSpell c s o = none := by
  simp [gateKnownSpell, h]

/-- P-GAT-4: `skip_known` passes. -/
theorem gateKnownSpell_of_skip (c : CasterInfo) (s : SpellInfo)
    (o : CastOptions) (h : o.skipKnown = true) :
    gateKnownSpell c s o = none := by
  simp [gateKnownSpell, h]

/-- P-GAT-4: item casts pass. -/
theorem gateKnownSpell_of_item (c : CasterInfo) (s : SpellInfo)
    (o : CastOptions) (e : Nat)
    (h : o.castItemEntry = some e) :
    gateKnownSpell c s o = none := by
  simp [gateKnownSpell, h]

/-- P-GAT-4: known non-passive spells pass. -/
theorem gateKnownSpell_of_known (c : CasterInfo) (s : SpellInfo)
    (o : CastOptions) (h : c.knowsRequested = true)
    (hp : hasBit s.attributes attrPassiveBit = false) :
    gateKnownSpell c s o = none := by
  simp [gateKnownSpell, h, hp]

/-- P-GAT-4: creatures pass the passive arm (the C++
handler is player-only; creatures cast direct). -/
theorem gateKnownSpell_of_creature_passive (c : CasterInfo) (s : SpellInfo)
    (o : CastOptions) (h : c.isPlayerGuid = false)
    (hk : c.knowsRequested = true) :
    gateKnownSpell c s o = none := by
  simp [gateKnownSpell, h, hk]

/-- EXC-GAT-10 (CLOSED in full by the 407c arm
below): the gate never returns the recorded `NOT_KNOWN`
code. -/
theorem gateKnownSpell_ne_notKnown (c : CasterInfo) (s : SpellInfo)
    (o : CastOptions) :
    gateKnownSpell c s o ≠ some failedNotKnown := by
  unfold gateKnownSpell
  split_ifs <;> simp [failedUnknown, failedNotKnown]

/-- EXC-GAT-10 self-negative half CLOSED (named at
`gateSelfNegative`): a non-triggered client-path cast by
a player of a negative explicit-unit spell at the
caster's own unit fails `BAD_TARGETS` (10). -/
theorem gateSelfNegative_of_self_negative (c : CasterInfo)
    (s : SpellInfo) (t : CastTarget) (v : UnitTargetInfo)
    (o : CastOptions) (h0 : o.triggered = false)
    (h1 : o.skipKnown = false)
    (h2 : o.castItemEntry = none)
    (h3 : c.isPlayerGuid = true)
    (h4 : t = .unit c.guid)
    (h5 : isExplicitComboTarget (effectAt s 0).implicitTargetA
        = true)
    (h6 : isPositiveSpellFor c v s = false) :
    gateSelfNegative c s t v o = some failedBadTargets := by
  simp [gateSelfNegative, h0, h1, h2, h3, h4, h5, h6]

/-- P-GAT-4: triggered casts skip the self-negative arm
(internal self-negative casts stay legal). -/
theorem gateSelfNegative_of_triggered (c : CasterInfo)
    (s : SpellInfo) (t : CastTarget) (v : UnitTargetInfo)
    (o : CastOptions) (h : o.triggered = true) :
    gateSelfNegative c s t v o = none := by
  simp [gateSelfNegative, h]

/-- P-GAT-4: `skip_known` passes the self-negative arm. -/
theorem gateSelfNegative_of_skip (c : CasterInfo)
    (s : SpellInfo) (t : CastTarget) (v : UnitTargetInfo)
    (o : CastOptions) (h : o.skipKnown = true) :
    gateSelfNegative c s t v o = none := by
  simp [gateSelfNegative, h]

/-- P-GAT-4: item casts pass the self-negative arm. -/
theorem gateSelfNegative_of_item (c : CasterInfo)
    (s : SpellInfo) (t : CastTarget) (v : UnitTargetInfo)
    (o : CastOptions) (e : Nat)
    (h : o.castItemEntry = some e) :
    gateSelfNegative c s t v o = none := by
  simp [gateSelfNegative, h]

/-- P-GAT-4: creatures pass the self-negative arm (both
C++ sites are client-opcode handlers; creatures cast
direct). -/
theorem gateSelfNegative_of_creature (c : CasterInfo)
    (s : SpellInfo) (t : CastTarget) (v : UnitTargetInfo)
    (o : CastOptions) (h : c.isPlayerGuid = false) :
    gateSelfNegative c s t v o = none := by
  simp [gateSelfNegative, h]

/-- P-GAT-4: positive spells pass the self-negative arm. -/
theorem gateSelfNegative_of_positive (c : CasterInfo)
    (s : SpellInfo) (t : CastTarget) (v : UnitTargetInfo)
    (o : CastOptions)
    (h : isPositiveSpellFor c v s = true) :
    gateSelfNegative c s t v o = none := by
  simp [gateSelfNegative, h]

/-- P-GAT-4: non-explicit modes pass the self-negative
arm. -/
theorem gateSelfNegative_of_nonexplicit (c : CasterInfo)
    (s : SpellInfo) (t : CastTarget) (v : UnitTargetInfo)
    (o : CastOptions)
    (h : isExplicitComboTarget (effectAt s 0).implicitTargetA
        = false) :
    gateSelfNegative c s t v o = none := by
  simp [gateSelfNegative, h]

/-- P-GAT-4: a unit target other than the caster passes
the self-negative arm. -/
theorem gateSelfNegative_of_other_unit (c : CasterInfo)
    (s : SpellInfo) (t : CastTarget) (v : UnitTargetInfo)
    (o : CastOptions) (g : Nat) (h : t = .unit g)
    (hne : (g == c.guid) = false) :
    gateSelfNegative c s t v o = none := by
  simp [gateSelfNegative, h, hne]

/-- P-GAT-4: non-unit targets pass the self-negative arm
(the C++ arm needs a unit target from the packet). -/
theorem gateSelfNegative_of_nonunit (c : CasterInfo)
    (s : SpellInfo) (t : CastTarget) (v : UnitTargetInfo)
    (o : CastOptions) (h : ∀ g, t ≠ .unit g) :
    gateSelfNegative c s t v o = none := by
  cases ht : t with
  | selfCast => simp [gateSelfNegative]
  | unit g => exact ((h g) ht).elim
  | dest x y z => simp [gateSelfNegative]
  | corpse g => simp [gateSelfNegative]
  | item g => simp [gateSelfNegative]

/-! ## P-GAT-5 downrank resolution -/

/-- P-GAT-5: non-player casters keep the requested row. -/
theorem resolveDownrank_of_not_player (ctx : GateContext)
    (c : CasterInfo) (o : CastOptions) (t : CastTarget)
    (lvl : Nat) (r : SpellInfo) (h : c.isPlayerGuid = false) :
    resolveDownrank ctx c o t lvl r = (r, false) := by
  simp [resolveDownrank, h]

/-- P-GAT-5: triggered casts keep the requested row. -/
theorem resolveDownrank_of_triggered (ctx : GateContext)
    (c : CasterInfo) (o : CastOptions) (t : CastTarget)
    (lvl : Nat) (r : SpellInfo) (h : o.triggered = true) :
    resolveDownrank ctx c o t lvl r = (r, false) := by
  simp [resolveDownrank, h]

/-- P-GAT-5: non-unit targets keep the requested row. -/
theorem resolveDownrank_self_pin :
    resolveDownrank fxCtx fxCaster fxOpts .selfCast 10 fxSpell
      = (fxSpell, false) := by decide

/-- P-GAT-5: the allow-low-level bit keeps the requested row. -/
theorem resolveDownrank_allow_low_pin :
    resolveDownrank fxCtx fxCaster fxOpts (.unit 2) 0
      { fxSpell with attributesEx2 := 0x0000_0008 }
      = ({ fxSpell with attributesEx2 := 0x0000_0008 }, false) := by
  decide

/-- P-GAT-5: a qualifying lower rank swaps the effective row. -/
theorem resolveDownrank_swap_pin :
    (resolveDownrank
      { fxCtx with
        spellTable := fxRankSpells, chainTable := fxRankChains }
      fxCaster fxOpts (.unit 2) 10
      { fxSpell with
        id := 100, spellLevel := 50,
        effects := [fxRankEffect] }).1.id = 90 := by decide

/-- P-GAT-5 + P-GAT-19: no qualifying rank keeps the row and
arms the in-block flag (EXC-GAT-11 CLOSED). -/
theorem resolveDownrank_pending_pin :
    (resolveDownrank
      { fxCtx with
        spellTable := fxRankSpells, chainTable := fxRankChains }
      fxCaster fxOpts (.unit 2) 9
      { fxSpell with
        id := 100, spellLevel := 50,
        effects := [fxRankEffect] }).2 = true := by decide

/-- JEF-579 arm B: a self unit-cast never arms the
in-block flag, even when no rank qualifies (C++
:5611-5613 gates the :5630-5635 miss on
non_caster_target). -/
theorem resolveDownrank_self_unit_pin :
    (resolveDownrank
      { fxCtx with
        spellTable := fxRankSpells, chainTable := fxRankChains }
      fxCaster fxOpts (.unit 1) 9
      { fxSpell with
        id := 100, spellLevel := 50,
        effects := [fxRankEffect] })
      = ({ fxSpell with
        id := 100, spellLevel := 50,
        effects := [fxRankEffect] }, false) := by decide

/-- JEF-579 arm B: the swap half still runs for a self
unit-cast (C++ handler :331 selects for every unit
target) — only the miss arming is self-gated. -/
theorem resolveDownrank_self_swap_pin :
    (resolveDownrank
      { fxCtx with
        spellTable := fxRankSpells, chainTable := fxRankChains }
      fxCaster fxOpts (.unit 1) 10
      { fxSpell with
        id := 100, spellLevel := 50,
        effects := [fxRankEffect] }).1.id = 90 := by decide

/-! ## P-GAT-6 cast slot -/

/-- P-GAT-6 (EXC-GAT-12 CLOSED): a non-channeled
holder fails a non-triggered, non-GO cast with
`SPELL_IN_PROGRESS`. -/
theorem gateCastSlot_of_occupied (c : CasterInfo)
    (o : CastOptions) (h1 : o.triggered = false)
    (h2 : c.slotOccupied = true)
    (h3 : c.slotHolderChanneled = false)
    (h4 : c.originalCasterIsGO = false) :
    gateCastSlot c o = some failedSpellInProgress := by
  simp [gateCastSlot, h1, h2, h3, h4]

/-- P-GAT-6 (EXC-GAT-12 CLOSED): a channeled holder
never blocks a non-triggered cast. -/
theorem gateCastSlot_of_channeled (c : CasterInfo)
    (o : CastOptions) (h1 : o.triggered = false)
    (h2 : c.slotOccupied = true)
    (h3 : c.slotHolderChanneled = true) :
    gateCastSlot c o = none := by
  simp [gateCastSlot, h1, h2, h3]

/-- P-GAT-6 (EXC-GAT-12 CLOSED): a GO original caster
exempts the cast from occupancy. -/
theorem gateCastSlot_of_goCaster (c : CasterInfo)
    (o : CastOptions) (h1 : o.triggered = false)
    (h2 : c.slotOccupied = true)
    (h3 : c.originalCasterIsGO = true) :
    gateCastSlot c o = none := by
  simp [gateCastSlot, h1, h2, h3]

/-- P-GAT-6: triggered casts ignore the slot. -/
theorem gateCastSlot_of_triggered (c : CasterInfo)
    (o : CastOptions) (h : o.triggered = true) :
    gateCastSlot c o = none := by
  simp [gateCastSlot, h]

/-- P-GAT-6: a free slot passes. -/
theorem gateCastSlot_of_free (c : CasterInfo)
    (o : CastOptions) (h : c.slotOccupied = false) :
    gateCastSlot c o = none := by
  simp [gateCastSlot, h]

/-! ## P-GAT-7 GCD plus cooldown (composition) -/

/-- P-GAT-7 is exactly the cooldown seam's `castGate` over
`cooldownInfo`, with a missing unit record reading GCD 0
(EXC-GCD-2 CLOSED: scalar as single-entry per-category map). -/
theorem gateGcdCooldown_eq_castGate (c : CasterInfo)
    (s : SpellInfo) (o : CastOptions) (now : Nat)
    (store : Store) :
    gateGcdCooldown c s o now store
      = castGate (gcdStoreOf c (cooldownInfo s).startRecoveryCategory) now
          o.triggered c.isPlayerGuid o.triggeredByAura store c.guid
          (cooldownInfo s) o.castItemEntry o.castItemRows := rfl

/-- P-GAT-7: a missing unit record reads the GCD as ready. -/
theorem gateGcdCooldown_missing_unit (c : CasterInfo)
    (s : SpellInfo) (o : CastOptions) (now : Nat)
    (store : Store) (h : c.unitPresent = false) :
    gateGcdCooldown c s o now store
      = castGate [] now o.triggered c.isPlayerGuid o.triggeredByAura
          store c.guid (cooldownInfo s) o.castItemEntry
          o.castItemRows := by
  simp [gateGcdCooldown, gcdStoreOf, h]

/-- P-GAT-7 two codes, by composition: any denial is
`FAILED_NOT_READY` or the silent `DONT_REPORT` (cooldown seam
`castGate_some_code`; EXC-GATE-7 CLOSED by JEF-559). -/
theorem gateGcdCooldown_some_code (c : CasterInfo)
    (s : SpellInfo) (o : CastOptions) (now : Nat)
    (store : Store) (x : Nat)
    (h : gateGcdCooldown c s o now store = some x) :
    x = failedNotReady ∨ x = excGate7FailedDontReport := by
  rw [gateGcdCooldown_eq_castGate] at h
  exact castGate_some_code _ _ _ _ _ _ _ _ _ _ _ h

/-- EXC-GATE-7 CLOSED (JEF-559) iff, by composition: the joint
gate denies `DONT_REPORT` exactly on a firing gate with a live
spell-CD half plus aura origin, or a cooldown-on-event spell
(EXC-GCD-2 CLOSED: GCD half per-category). -/
theorem gateGcdCooldown_eq_some_dontReport_iff (c : CasterInfo)
    (s : SpellInfo) (o : CastOptions) (now : Nat)
    (store : Store) :
    gateGcdCooldown c s o now store = some excGate7FailedDontReport ↔
      (!o.triggered && (gcdActiveCat (gcdStoreOf c (cooldownInfo s).startRecoveryCategory)
          c.guid (cooldownInfo s).startRecoveryCategory now ||
        (c.isPlayerGuid && !(hasBit s.attributes attrPassiveBit) &&
          !(isAutoRepeatRanged (cooldownInfo s)) &&
          hasCooldown store now c.guid (cooldownInfo s)
            o.castItemEntry o.castItemRows))) = true ∧
      (((o.triggeredByAura && (c.isPlayerGuid &&
        !(hasBit s.attributes attrPassiveBit) &&
          !(isAutoRepeatRanged (cooldownInfo s)) &&
          hasCooldown store now c.guid (cooldownInfo s)
            o.castItemEntry o.castItemRows)) ||
        cooldownOnEvent (cooldownInfo s))) = true := by
  rw [gateGcdCooldown_eq_castGate]
  exact castGate_eq_some_dontReport_iff _ _ _ _ _ _ _ _ _ _

/-- EXC-GATE-7 CLOSED: an on-event spell with an active GCD
denies 23 through the joint gate (golden `gcdcd:4` shape). -/
theorem gateGcdCooldown_onEvent_pin :
    gateGcdCooldown { fxCaster with gcdUntil := 1500 }
      { fxSpell with attributes := 0x0200_0000 } fxOpts 1499
      emptyStore = some excGate7FailedDontReport := by decide

/-- EXC-GATE-7 GCD-half guard CLOSED: a by-aura non-on-event
cast denied on GCD alone stays 60 through the joint gate (the
GCD half has no by-aura term; golden `gcdcd:5` shape). -/
theorem gateGcdCooldown_byAura_gcd_only_pin :
    gateGcdCooldown { fxCaster with gcdUntil := 1500 } fxSpell
      { fxOpts with triggeredByAura := true } 1499
      emptyStore = some failedNotReady := by decide

/-- P-GAT-7: triggered casts bypass, by composition. -/
theorem gateGcdCooldown_of_triggered (c : CasterInfo)
    (s : SpellInfo) (o : CastOptions) (now : Nat)
    (store : Store) (h : o.triggered = true) :
    gateGcdCooldown c s o now store = none := by
  rw [gateGcdCooldown_eq_castGate, h]
  exact castGate_of_triggered _ _ _ _ _ _ _ _ _

/-- P-GAT-7 boundary, by composition: `now = gcd_until`
passes on an empty store (strict CD-1). -/
theorem gateGcdCooldown_boundary_pin :
    gateGcdCooldown { fxCaster with gcdUntil := 1500 } fxSpell
      fxOpts 1500 emptyStore = none := by decide

/-- P-GAT-7 boundary, by composition: `now = gcd_until - 1`
fails with code 60. -/
theorem gateGcdCooldown_before_boundary_pin :
    gateGcdCooldown { fxCaster with gcdUntil := 1500 } fxSpell
      fxOpts 1499 emptyStore = some failedNotReady := by decide

/-- EXC-GATE-11 GCD half (CLOSED by JEF-560): the GCD arm
keeps no player-only scoping — a creature caster with an
active GCD still fails, matching C++ (`Spell.cpp:5497-5502`
gates every caster). -/
theorem gateGcdCooldown_creature_pin :
    gateGcdCooldown
      { fxCaster with
        isPlayerGuid := false, gcdUntil := 1500 } fxSpell fxOpts
      1499 emptyStore = some failedNotReady := by decide

/-- EXC-GATE-11 player-only half (CLOSED by JEF-560): a
creature caster with a live spell cooldown passes the joint
gate, GCD ready. -/
theorem gateGcdCooldown_creature_cd_pin :
    gateGcdCooldown { fxCaster with isPlayerGuid := false }
      fxSpell fxOpts 7999
      [(1, 100, timedEntry 8000)] = none := by decide

/-- EXC-GATE-11 autorepeat half (CLOSED by JEF-560): a player
casting an autorepeat spell with a live cooldown passes the
joint gate. -/
theorem gateGcdCooldown_autorepeat_cd_pin :
    gateGcdCooldown fxCaster
      { fxSpell with attributes := 0x2, attributesEx2 := 0x20 }
      fxOpts 7999
      [(1, 100, timedEntry 8000)] = none := by decide

/-- EXC-GAT-13 (named at `gateGcdCooldown`): passive spells
get no readiness exemption at this gate. -/
theorem gateGcdCooldown_passive_pin :
    gateGcdCooldown { fxCaster with gcdUntil := 1500 }
      { fxSpell with attributes := attrPassive } fxOpts 1499
      emptyStore = some failedNotReady := by decide

/-! ## P-GAT-7 arms (EXC-GAT-2 CLOSED split) -/

/-- P-GAT-7 spell-CD arm two codes (EXC-GATE-7 CLOSED):
any denial is `FAILED_NOT_READY` or the silent `DONT_REPORT`. -/
theorem gateSpellCooldown_some_code (c : CasterInfo)
    (s : SpellInfo) (o : CastOptions) (now : Nat)
    (store : Store) (x : Nat)
    (h : gateSpellCooldown c s o now store = some x) :
    x = failedNotReady ∨ x = excGate7FailedDontReport := by
  unfold gateSpellCooldown at h
  split_ifs at h <;> simp_all

/-- EXC-GATE-7 CLOSED: an on-event spell with a live spell
cooldown denies 23 on the spell-CD arm (`Spell.cpp:5485`). -/
theorem gateSpellCooldown_onEvent_pin :
    gateSpellCooldown fxCaster
      { fxSpell with attributes := 0x0200_0000 } fxOpts 7999
      [(1, 100, timedEntry 8000)] = some excGate7FailedDontReport := by
  decide

/-- EXC-GATE-7 CLOSED: an aura-triggered cast with a live
spell cooldown denies 23 on the spell-CD arm
(`Spell.cpp:5485`). -/
theorem gateSpellCooldown_byAura_pin :
    gateSpellCooldown fxCaster fxSpell
      { fxOpts with triggeredByAura := true } 7999
      [(1, 100, timedEntry 8000)] = some excGate7FailedDontReport := by
  decide

/-- P-GAT-7 spell-CD arm: triggered casts bypass. -/
theorem gateSpellCooldown_of_triggered (c : CasterInfo)
    (s : SpellInfo) (o : CastOptions) (now : Nat)
    (store : Store) (h : o.triggered = true) :
    gateSpellCooldown c s o now store = none := by
  simp [gateSpellCooldown, h]

/-- P-GAT-7 spell-CD arm pin: an empty store passes. -/
theorem gateSpellCooldown_empty_store_pin :
    gateSpellCooldown fxCaster fxSpell fxOpts 0
      emptyStore = none := by decide

/-- P-GAT-7 spell-CD arm: passive spells bypass (GAT-13
passive half CLOSED by 406-GAT-9). -/
theorem gateSpellCooldown_of_passive (c : CasterInfo)
    (s : SpellInfo) (o : CastOptions) (now : Nat)
    (store : Store)
    (hp : hasBit s.attributes attrPassiveBit = true) :
    gateSpellCooldown c s o now store = none := by
  simp [gateSpellCooldown, hp]

/-- P-GAT-7 spell-CD arm: creature casters bypass
(EXC-GATE-11 player-only half CLOSED by JEF-560). -/
theorem gateSpellCooldown_of_creature (c : CasterInfo)
    (s : SpellInfo) (o : CastOptions) (now : Nat)
    (store : Store) (hc : c.isPlayerGuid = false) :
    gateSpellCooldown c s o now store = none := by
  simp [gateSpellCooldown, hc]

/-- P-GAT-7 spell-CD arm: autorepeat spells bypass
(EXC-GATE-11 autorepeat half CLOSED by JEF-560). -/
theorem gateSpellCooldown_of_autorepeat (c : CasterInfo)
    (s : SpellInfo) (o : CastOptions) (now : Nat)
    (store : Store)
    (har : isAutoRepeatRanged (cooldownInfo s) = true) :
    gateSpellCooldown c s o now store = none := by
  simp [gateSpellCooldown, har]

/-- P-GAT-7 GCD arm two codes (EXC-GATE-7 CLOSED): any
denial is `FAILED_NOT_READY` or the silent `DONT_REPORT`. -/
theorem gateGcd_some_code (c : CasterInfo) (s : SpellInfo)
    (o : CastOptions) (now : Nat) (x : Nat)
    (h : gateGcd c s o now = some x) :
    x = failedNotReady ∨ x = excGate7FailedDontReport := by
  unfold gateGcd at h
  split_ifs at h <;> simp_all

/-- P-GAT-7 GCD arm: triggered casts bypass. -/
theorem gateGcd_of_triggered (c : CasterInfo) (s : SpellInfo)
    (o : CastOptions) (now : Nat) (h : o.triggered = true) :
    gateGcd c s o now = none := by
  simp [gateGcd, h]

/-- P-GAT-7 GCD arm boundary: `now = gcd_until` passes
(strict CD-1). -/
theorem gateGcd_boundary_pin :
    gateGcd { fxCaster with gcdUntil := 1500 } fxSpell fxOpts
      1500 = none := by decide

/-- P-GAT-7 GCD arm boundary: `now = gcd_until - 1` fails
with code 60 (`fxSpell` carries no on-event bit). -/
theorem gateGcd_before_boundary_pin :
    gateGcd { fxCaster with gcdUntil := 1500 } fxSpell fxOpts
      1499 = some failedNotReady := by decide

/-- EXC-GATE-7 CLOSED: an on-event spell with an active GCD
denies 23 on the GCD arm (`Spell.cpp:5502`). -/
theorem gateGcd_onEvent_pin :
    gateGcd { fxCaster with gcdUntil := 1500 }
      { fxSpell with attributes := 0x0200_0000 } fxOpts
      1499 = some excGate7FailedDontReport := by decide

/-- EXC-GATE-7 GCD-half guard CLOSED: an aura-triggered
non-on-event cast denied on GCD alone stays 60 on the GCD
arm (no by-aura term, `Spell.cpp:5502`). -/
theorem gateGcd_byAura_gcd_only_pin :
    gateGcd { fxCaster with gcdUntil := 1500 } fxSpell
      { fxOpts with triggeredByAura := true }
      1499 = some failedNotReady := by decide

/-! ## P-GAT-8 shapeshift call-site gate -/

/-- P-GAT-8: triggered casts skip the shapeshift gate. -/
theorem gateShapeshift_of_triggered (c : CasterInfo)
    (s : SpellInfo) (o : CastOptions) (h : o.triggered = true) :
    gateShapeshift c s o = none := by
  simp [gateShapeshift, h]

/-- P-GAT-8: non-triggered casts run the body verbatim. -/
theorem gateShapeshift_of_not_triggered (c : CasterInfo)
    (s : SpellInfo) (o : CastOptions)
    (h : o.triggered = false) :
    gateShapeshift c s o = shapeshiftCastError c s := by
  simp [gateShapeshift, h]

/-! ## P-GAT-9 power gate -/

/-- P-GAT-9: triggered casts skip the power check. -/
theorem gatePower_of_triggered (c : CasterInfo) (s : SpellInfo)
    (o : CastOptions) (h : o.triggered = true) :
    gatePower c s o = none := by
  simp [gatePower, h]

/-- P-GAT-9: item casts are free. -/
theorem gatePower_of_item (c : CasterInfo) (s : SpellInfo)
    (o : CastOptions) (e : Nat) (h : o.castItemEntry = some e) :
    gatePower c s o = none := by
  simp [gatePower, h]

/-- P-GAT-9 three codes (580 replaces the two-code form,
EXC-GAT-15 CLOSED): a denial is `NO_POWER` (short pool),
`DONT_REPORT` (unknown type), or `CASTER_AURASTATE`
(short health). -/
theorem gatePower_some_code (c : CasterInfo) (s : SpellInfo)
    (o : CastOptions) (x : Nat)
    (h : gatePower c s o = some x) :
    x = failedNoPower ∨ x = excGate7FailedDontReport
      ∨ x = failedCasterAurastate := by
  unfold gatePower at h
  split_ifs at h <;> simp_all

/-- P-GAT-9 pin: pool above cost passes (100 vs 50, zero mods
through the cooldown seam's exact composition). -/
theorem gatePower_enough_pin :
    gatePower fxCaster { fxSpell with manaCost := 50 } fxOpts
      = none := by
  norm_num [gatePower, powerCost, moddedDuration,
    ignoresCasterMods, spellModApply, truncToNat, ratFloor,
    attrEx3IgnoreCasterModifiers, cooldownInfo, hasBit,
    attrExUseAllMana, powerMana, AzerothSpec.Cast.powerHealth,
    fxCaster, fxSpell, fxOpts]

/-- P-GAT-9 pin: pool below cost fails `NO_POWER` (49 vs 50). -/
theorem gatePower_short_pin :
    gatePower { fxCaster with powerForSpell := 49 }
      { fxSpell with manaCost := 50 } fxOpts
      = some failedNoPower := by
  norm_num [gatePower, powerCost, moddedDuration,
    ignoresCasterMods, spellModApply, truncToNat, ratFloor,
    attrEx3IgnoreCasterModifiers, cooldownInfo, hasBit,
    attrExUseAllMana, powerMana, AzerothSpec.Cast.powerHealth,
    fxCaster, fxSpell, fxOpts]

/-- EXC-GAT-15 CLOSED (580): health-power casts fail
`CASTER_AURASTATE` on `≤`, so health equal to cost
denies (golden power:3/7 shape, probe 580a1/a3). -/
theorem gatePower_health_exact_pin :
    gatePower { fxCaster with powerForSpell := 50, health := 50 }
      { fxSpell with
        manaCost := 50,
        powerType := AzerothSpec.Cast.powerHealth } fxOpts
      = some failedCasterAurastate := by
  norm_num [gatePower, powerCost, moddedDuration,
    ignoresCasterMods, spellModApply, truncToNat, ratFloor,
    attrEx3IgnoreCasterModifiers, cooldownInfo, hasBit,
    attrExUseAllMana, powerMana, AzerothSpec.Cast.powerHealth,
    failedCasterAurastate, fxCaster, fxSpell, fxOpts]

/-- EXC-GAT-15 CLOSED (580): health-power one short fails
`CASTER_AURASTATE`, never `NO_POWER` (golden power:6,
probe 580a2). -/
theorem gatePower_health_short_pin :
    gatePower { fxCaster with powerForSpell := 49, health := 49 }
      { fxSpell with
        manaCost := 50,
        powerType := AzerothSpec.Cast.powerHealth } fxOpts
      = some failedCasterAurastate := by
  norm_num [gatePower, powerCost, moddedDuration,
    ignoresCasterMods, spellModApply, truncToNat, ratFloor,
    attrEx3IgnoreCasterModifiers, cooldownInfo, hasBit,
    attrExUseAllMana, powerMana, AzerothSpec.Cast.powerHealth,
    failedCasterAurastate, fxCaster, fxSpell, fxOpts]

/-- EXC-GAT-15 CLOSED (580): health-power one above cost
passes (probe 580a4 guard). -/
theorem gatePower_health_above_pin :
    gatePower { fxCaster with powerForSpell := 51, health := 51 }
      { fxSpell with
        manaCost := 50,
        powerType := AzerothSpec.Cast.powerHealth } fxOpts
      = none := by
  norm_num [gatePower, powerCost, moddedDuration,
    ignoresCasterMods, spellModApply, truncToNat, ratFloor,
    attrEx3IgnoreCasterModifiers, cooldownInfo, hasBit,
    attrExUseAllMana, powerMana, AzerothSpec.Cast.powerHealth,
    failedCasterAurastate, fxCaster, fxSpell, fxOpts]

/-- EXC-GAT-15 CLOSED (580): a non-pet creature with no
create-mana skips the mana amount check (probe 580b1;
probe-only — no golden stages a short creature caster,
GAT-4b precedent). -/
theorem gatePower_creature_mana_exempt_pin :
    gatePower { fxCaster with
      isPlayerGuid := false, hasPlayerRecord := false,
      powerForSpell := 0, createMana := 0 }
      { fxSpell with manaCost := 100 } fxOpts
      = none := by
  norm_num [gatePower, powerCost, moddedDuration,
    ignoresCasterMods, spellModApply, truncToNat, ratFloor,
    attrEx3IgnoreCasterModifiers, cooldownInfo, hasBit,
    attrExUseAllMana, powerMana, AzerothSpec.Cast.powerHealth,
    failedCasterAurastate, fxCaster, fxSpell, fxOpts]

/-- EXC-GAT-15 CLOSED (580): a non-pet creature skips the
amount check for non-mana powers regardless of pools
(probe 580b2; probe-only, GAT-4b precedent). -/
theorem gatePower_creature_rage_exempt_pin :
    gatePower { fxCaster with
      isPlayerGuid := false, hasPlayerRecord := false,
      powerForSpell := 0 }
      { fxSpell with powerType := 1, manaCost := 50 } fxOpts
      = none := by
  norm_num [gatePower, powerCost, moddedDuration,
    ignoresCasterMods, spellModApply, truncToNat, ratFloor,
    attrEx3IgnoreCasterModifiers, cooldownInfo, hasBit,
    attrExUseAllMana, powerMana, AzerothSpec.Cast.powerHealth,
    failedCasterAurastate, fxCaster, fxSpell, fxOpts]

/-- EXC-GAT-15 CLOSED (580): a registered pet short on
mana still fails `NO_POWER` (probe 580b3 guard;
probe-only, GAT-4b precedent). -/
theorem gatePower_pet_short_pin :
    gatePower { fxCaster with
      isPlayerGuid := false, hasPlayerRecord := false,
      isPet := true, powerForSpell := 0, createMana := 0 }
      { fxSpell with manaCost := 100 } fxOpts
      = some failedNoPower := by
  norm_num [gatePower, powerCost, moddedDuration,
    ignoresCasterMods, spellModApply, truncToNat, ratFloor,
    attrEx3IgnoreCasterModifiers, cooldownInfo, hasBit,
    attrExUseAllMana, powerMana, AzerothSpec.Cast.powerHealth,
    failedCasterAurastate, fxCaster, fxSpell, fxOpts]

/-- EXC-GAT-15 CLOSED (580): a create-mana creature short
on mana still fails `NO_POWER` (probe 580b4 guard;
probe-only, GAT-4b precedent). -/
theorem gatePower_creature_manapool_short_pin :
    gatePower { fxCaster with
      isPlayerGuid := false, hasPlayerRecord := false,
      powerForSpell := 0 }
      { fxSpell with manaCost := 100 } fxOpts
      = some failedNoPower := by
  norm_num [gatePower, powerCost, moddedDuration,
    ignoresCasterMods, spellModApply, truncToNat, ratFloor,
    attrEx3IgnoreCasterModifiers, cooldownInfo, hasBit,
    attrExUseAllMana, powerMana, AzerothSpec.Cast.powerHealth,
    failedCasterAurastate, fxCaster, fxSpell, fxOpts]

/-- EXC-GAT-15 unknown-power half CLOSED (406-GAT-15): an
unknown type (99) with positive cost fails `DONT_REPORT`
before any amount check (golden power:13). -/
theorem gatePower_unknown_dont_report_pin :
    gatePower fxCaster
      { fxSpell with powerType := 99, manaCost := 10 } fxOpts
      = some excGate7FailedDontReport := by
  norm_num [gatePower, AzerothSpec.Cast.powerHealth,
    excGate7FailedDontReport, fxCaster, fxSpell, fxOpts]

/-- EXC-GAT-15 unknown-power half CLOSED (406-GAT-15): a
zero-cost unknown type still fails `DONT_REPORT` — the
validity arm fires regardless of cost (Rust probe-only,
no golden row: sequential ids forbid a churn-free insert,
GAT-4b precedent). -/
theorem gatePower_unknown_zero_cost_dont_report_pin :
    gatePower fxCaster
      { fxSpell with powerType := 99, manaCost := 0 } fxOpts
      = some excGate7FailedDontReport := by
  norm_num [gatePower, AzerothSpec.Cast.powerHealth,
    excGate7FailedDontReport, fxCaster, fxSpell, fxOpts]

/-- EXC-GAT-15 unknown-power half CLOSED (406-GAT-15):
`MAX_POWERS` boundary — type 5 (the first unknown) fails
`DONT_REPORT`. -/
theorem gatePower_unknown_boundary_pin :
    gatePower fxCaster
      { fxSpell with powerType := 5, manaCost := 0 } fxOpts
      = some excGate7FailedDontReport := by
  norm_num [gatePower, AzerothSpec.Cast.powerHealth,
    excGate7FailedDontReport, fxCaster, fxSpell, fxOpts]

/-! ## P-GAT-10 reagents and totems -/

/-- Non-triggered casts never ignore item requirements. -/
theorem ignoreItemRequirements_of_not_triggered
    (spells : List SpellInfo) (o : CastOptions)
    (h : o.triggered = false) :
    ignoreItemRequirements spells o = false := by
  simp [ignoreItemRequirements, h]

/-- Triggered with no master spell ignores requirements. -/
theorem ignoreItemRequirements_no_master_pin :
    ignoreItemRequirements []
      { fxOpts with triggered := true } = true := by decide

/-- Triggered by a master with an empty first reagent slot
pays its own (does not ignore). -/
theorem ignoreItemRequirements_pays_own_pin :
    ignoreItemRequirements
      [{ fxSpell with id := 7, reagents := [(0, 1)] }]
      { fxOpts with triggered := true, triggeredBySpell := 7 }
      = false := by decide

/-- Triggered by a missing master still ignores. -/
theorem ignoreItemRequirements_missing_master_pin :
    ignoreItemRequirements []
      { fxOpts with triggered := true, triggeredBySpell := 7 }
      = true := by decide

/-- P-GAT-10: passive spells skip the reagent gate. -/
theorem gateReagents_of_passive (spells : List SpellInfo)
    (c : CasterInfo) (s : SpellInfo) (t : CastTarget)
    (v : UnitTargetInfo) (o : CastOptions)
    (h : hasBit s.attributes attrPassiveBit = true) :
    gateReagents spells c s t v o = none := by
  simp [gateReagents, h]

/-- P-GAT-10: non-player casters with a passing
creature-disarm arm skip the reagent gate
(`Spell.cpp:7163-7178`): the player arms below never run
for them, and the disarm arm already returned `none`. -/
theorem gateReagents_of_no_record (spells : List SpellInfo)
    (c : CasterInfo) (s : SpellInfo) (t : CastTarget)
    (v : UnitTargetInfo) (o : CastOptions)
    (h : c.hasPlayerRecord = false)
    (hd : creatureDisarmDeny c s = none) :
    gateReagents spells c s t v o = none := by
  simp [gateReagents, h, hd]

/-- P-GAT-10 pin: a missing reagent fails `ITEM_NOT_READY`. -/
theorem gateReagents_missing_pin :
    gateReagents [] fxCaster
      { fxSpell with reagents := [(5, 2)] } (.unit 0) fxVictim fxOpts
      = some failedItemNotReady := by decide

/-- P-GAT-10 pin: stocked reagents pass. -/
theorem gateReagents_stocked_pin :
    gateReagents []
      { fxCaster with itemCounts := [(5, 2)] }
      { fxSpell with reagents := [(5, 2)] } (.unit 0) fxVictim fxOpts
      = none := by decide

/-- P-GAT-10 pin: non-positive reagent slots are skipped. -/
theorem gateReagents_nonpos_pin :
    gateReagents [] fxCaster
      { fxSpell with reagents := [(0, 5), (-3, 5)] } (.unit 0) fxVictim fxOpts
      = none := by decide

/-- P-GAT-10 pin: a missing totem fails `ITEM_GONE`. -/
theorem gateReagents_totem_pin :
    gateReagents [] fxCaster
      { fxSpell with totems := [9] } (.unit 0) fxVictim fxOpts
      = some failedItemGone := by decide

/-- EXC-GAT-16 NARROWED by 410-GAT-16a (named at
`gateReagents`): an item-less cast with neither reagent nor
totem passes. -/
theorem gateReagents_empty_pin :
    gateReagents [] fxCaster fxSpell (.unit 0) fxVictim fxOpts
      = none := by decide

/-- GAT-16a pin: a cast item whose entry is absent from
inventory fails `ITEM_NOT_READY`. -/
theorem gateReagents_castItem_absent_pin :
    gateReagents [] fxCaster fxSpell (.unit 0) fxVictim
      { fxOpts with castItemEntry := some 3 } = some failedItemNotReady := by decide

/-- GAT-16a pin: a trade-window cast item fails `ITEM_GONE`,
even when the entry is stocked. -/
theorem gateReagents_castItem_trade_pin :
    gateReagents [] { fxCaster with itemCounts := [(3, 1)] } fxSpell
      (.unit 0) fxVictim
      { fxOpts with castItemEntry := some 3, castItemInTrade := true }
      = some failedItemGone := by decide

/-- GAT-16a pin: a stocked cast item with a missing prototype
fails `ITEM_NOT_READY`. -/
theorem gateReagents_castItem_noProto_pin :
    gateReagents [] { fxCaster with itemCounts := [(3, 1)] } fxSpell
      (.unit 0) fxVictim
      { fxOpts with castItemEntry := some 3 } = some failedItemNotReady := by decide

/-- GAT-16a pin: a charged prototype slot reading zero on the
instance fails `NO_CHARGES_REMAIN`. -/
theorem gateReagents_castItem_noCharges_pin :
    gateReagents [] { fxCaster with itemCounts := [(3, 1)] } fxSpell
      (.unit 0) fxVictim
      { { { fxOpts with castItemEntry := some 3 }
        with castItemProto := some [5, 0, 0, 0, 0] }
        with castItemCharges := [0, 0, 0, 0, 0] }
      = some failedNoChargesRemain := by decide

/-- GAT-16a pin: a charged prototype slot reading nonzero on
the instance passes the head (reagentless, so the gate
passes). -/
theorem gateReagents_castItem_charged_ok_pin :
    gateReagents [] { fxCaster with itemCounts := [(3, 1)] } fxSpell
      (.unit 0) fxVictim
      { { { fxOpts with castItemEntry := some 3 }
        with castItemProto := some [5, 0, 0, 0, 0] }
        with castItemCharges := [5, 0, 0, 0, 0] }
      = none := by decide

/-- GAT-16a pin: a cast item that is also its own reagent
bumps the required count while its negative-charge slot is
nearly spent, failing `ITEM_NOT_READY` before any take. -/
theorem gateReagents_castItem_reagentBump_pin :
    gateReagents []
      { fxCaster with itemCounts := [(91803, 2)] }
      { fxSpell with reagents := [(91803, 2)] }
      (.unit 0) fxVictim
      { { { fxOpts with castItemEntry := some 91803 }
        with castItemProto := some [-1, 0, 0, 0, 0] }
        with castItemCharges := [1, 0, 0, 0, 0] }
      = some failedItemNotReady := by decide

/-- GAT-16a pin: the bumped requirement met in full passes
the gate (take itself is OUT). -/
theorem gateReagents_castItem_reagentBump_stocked_pin :
    gateReagents []
      { fxCaster with itemCounts := [(91803, 3)] }
      { fxSpell with reagents := [(91803, 2)] }
      (.unit 0) fxVictim
      { { { fxOpts with castItemEntry := some 91803 }
        with castItemProto := some [-1, 0, 0, 0, 0] }
        with castItemCharges := [1, 0, 0, 0, 0] }
      = none := by decide

/-- Consumable-scan register values: the last-full scan
only ever records nothing, 1, or 2. -/
theorem consumableLastFull_cases (fx : List EffectInfo)
    (victim : UnitTargetInfo) :
    consumableLastFull fx victim = none
      ∨ consumableLastFull fx victim = some failedAlreadyAtFullHealth
      ∨ consumableLastFull fx victim = some failedAlreadyAtFullPower := by
  induction fx with
  | nil => simp [consumableLastFull]
  | cons e rest ih =>
    rcases ih with h|h|h <;>
      simp only [consumableLastFull, h] <;>
      split_ifs <;> simp_all

/-- Consumable-gate values: skip, pass, 1, or 2. -/
theorem consumableDeny_cases (s : SpellInfo) (t : CastTarget)
    (v : UnitTargetInfo) (o : CastOptions) :
    consumableDeny s t v o = none
      ∨ consumableDeny s t v o = some failedAlreadyAtFullHealth
      ∨ consumableDeny s t v o = some failedAlreadyAtFullPower := by
  unfold consumableDeny
  split_ifs
  · exact Or.inl rfl
  · exact Or.inl rfl
  · rcases consumableLastFull_cases s.effects v with h|h|h <;> simp [h]

/-- Target-item arm cases: none, 38, 25, 45, or 23. -/
theorem targetItemDeny_cases (s : SpellInfo) (t : CastTarget)
    (o : CastOptions) :
    targetItemDeny s t o = none
      ∨ targetItemDeny s t o = some failedItemGone
      ∨ targetItemDeny s t o = some failedEquippedItemClass
      ∨ targetItemDeny s t o = some failedMainhandEmpty
      ∨ targetItemDeny s t o = some excGate7FailedDontReport := by
  cases t with
  | selfCast => exact Or.inl rfl
  | unit g => exact Or.inl rfl
  | dest x y z => exact Or.inl rfl
  | corpse g => exact Or.inl rfl
  | item guid =>
    simp only [targetItemDeny]
    by_cases h1 : s.equippedItemClass == -1
    · simp_all
    · cases o.itemTargetRow with
      | none =>
        simp only [h1]
        by_cases hs : o.triggered && !o.itemTargetInTrade
        · simp_all
        · simp_all
      | some row =>
        simp only [h1]
        by_cases hf : !itemFitsSpellRequirements s row
        · by_cases hs : o.triggered && !o.itemTargetInTrade
          · simp_all
          · simp_all
        · by_cases hh : hasBit s.attributes attrHeldItemOnly
            && row.slot != slotMainhand
          · by_cases hs : o.triggered && !o.itemTargetInTrade
            · simp_all
            · simp_all
          · simp_all

/-- Equipped-item arm cases: none, 25, 26, 27, or 23. -/
theorem equippedItemDeny_cases (s : SpellInfo) (c : CasterInfo)
    (o : CastOptions) :
    equippedItemDeny s c o = none
      ∨ equippedItemDeny s c o = some failedEquippedItemClass
      ∨ equippedItemDeny s c o = some failedEquippedMainhand
      ∨ equippedItemDeny s c o = some failedEquippedOffhand
      ∨ equippedItemDeny s c o = some excGate7FailedDontReport := by
  simp only [equippedItemDeny]
  by_cases hf : equippedFitExists s c
  · simp_all
  · by_cases ht : o.triggered
    · simp_all
    · by_cases hm : hasBit s.attributesEx3
        attrEx3RequiresMainHandWeapon
      · simp_all
      · by_cases ho : hasBit s.attributesEx3
          attrEx3RequiresOffhandWeapon
        · simp_all
        · simp_all

/-- Item-block cases: none, 38, 25, 26, 27, 45,
or 23. -/
theorem gateItemArms_cases (s : SpellInfo) (t : CastTarget)
    (c : CasterInfo) (o : CastOptions) :
    gateItemArms s t c o = none
      ∨ gateItemArms s t c o = some failedItemGone
      ∨ gateItemArms s t c o = some failedEquippedItemClass
      ∨ gateItemArms s t c o = some failedEquippedMainhand
      ∨ gateItemArms s t c o = some failedEquippedOffhand
      ∨ gateItemArms s t c o = some failedMainhandEmpty
      ∨ gateItemArms s t c o = some excGate7FailedDontReport := by
  cases t with
  | selfCast =>
    rcases equippedItemDeny_cases s c o with h|h|h|h|h <;>
      simp only [gateItemArms, h] <;> simp_all
  | unit g =>
    rcases equippedItemDeny_cases s c o with h|h|h|h|h <;>
      simp only [gateItemArms, h] <;> simp_all
  | dest x y z =>
    rcases equippedItemDeny_cases s c o with h|h|h|h|h <;>
      simp only [gateItemArms, h] <;> simp_all
  | corpse g =>
    rcases equippedItemDeny_cases s c o with h|h|h|h|h <;>
      simp only [gateItemArms, h] <;> simp_all
  | item guid =>
    rcases targetItemDeny_cases s (.item guid) o with h|h|h|h|h <;>
      simp only [gateItemArms, h] <;> simp_all

/-- GAT-16c: the focus arm is a none-or-94 gate. -/
theorem focusDeny_cases (s : SpellInfo) (c : CasterInfo) :
    focusDeny s c = none
      ∨ focusDeny s c = some failedRequiresSpellFocus := by
  unfold focusDeny
  split_ifs <;> simp_all

/-- Reagent/totem tail cases: none, 40, or 38. -/
theorem gateReagentTail_cases (spells : List SpellInfo)
    (c : CasterInfo) (s : SpellInfo) (o : CastOptions) :
    gateReagentTail spells c s o = none
      ∨ gateReagentTail spells c s o = some failedItemNotReady
      ∨ gateReagentTail spells c s o = some failedItemGone := by
  unfold gateReagentTail
  split_ifs <;> simp_all

/-- GAT-16d: the create-item arm is a none-or-10-or-23
gate. -/
theorem createItemDeny_cases (s : SpellInfo) (t : CastTarget)
    (c : CasterInfo) (v : UnitTargetInfo) (o : CastOptions) :
    createItemDeny s t c v o = none
      ∨ createItemDeny s t c v o = some failedBadTargets
      ∨ createItemDeny s t c v o
        = some excGate7FailedDontReport := by
  unfold createItemDeny
  by_cases htr : o.triggered
  · simp [htr]
  · by_cases heff : (effectAt s 0).effect != effectCreateItem
    · simp [htr, heff]
    · by_cases hB : ((effectAt s 0).implicitTargetB == tgtUnitCaster) = true
      · by_cases hb : c.bagFitsCreate <;> simp [htr, heff, hB, hb]
      · cases t with
        | selfCast =>
          by_cases hb : c.bagFitsCreate <;> simp [htr, heff, hB, hb]
        | unit g =>
          by_cases hv : v.isPlayer
          · by_cases hb : c.bagFitsCreate <;> simp [htr, heff, hB, hv, hb]
          · simp [htr, heff, hB, hv]
        | dest x y z => simp [htr, heff, hB]
        | corpse g => simp [htr, heff, hB]
        | item g => simp [htr, heff, hB]

/-- GAT-16e: the enchant trade-slot block is a
none-or-63-or-28 gate. -/
theorem enchantTradeDeny_cases (s : SpellInfo) (o : CastOptions) :
    enchantTradeDeny s o = none
      ∨ enchantTradeDeny s o = some failedNotTradeable
      ∨ enchantTradeDeny s o = some failedError := by
  unfold enchantTradeDeny
  by_cases he : hasBit s.attributesEx2 attrEx2EnchantOwnItemOnly
  · simp [he]
  · by_cases ht : o.itemTargetInTrade
    · by_cases hk : o.enchantKnown
      · by_cases hs : o.enchantSoulbound <;> simp_all
      · simp_all
    · simp_all

/-- GAT-16e: one enchant slot is a none-or-43-or-63-or-28
gate. -/
theorem enchantSlotDeny_cases (s : SpellInfo) (row : ItemTargetRow)
    (o : CastOptions) (i : Nat) :
    enchantSlotDeny s row o i = none
      ∨ enchantSlotDeny s row o i = some failedLowlevel
      ∨ enchantSlotDeny s row o i = some failedNotTradeable
      ∨ enchantSlotDeny s row o i = some failedError := by
  simp only [enchantSlotDeny]
  by_cases h53 : (effectAt s i).effect == effectEnchantItem
  · by_cases hl : row.itemLevel < s.baseLevel
    · simp_all
    · rcases enchantTradeDeny_cases s o with h|h|h <;> simp_all
  · by_cases h54 : (effectAt s i).effect == effectEnchantItemTemporary
    · rcases enchantTradeDeny_cases s o with h|h|h <;> simp_all
    · simp_all

/-- GAT-16e: the enchant arm is a
none-or-38-or-43-or-63-or-28 gate. Split on the two
effect kinds separately: a disjunctive hypothesis
normalizes the gate's negated `||` into implication
residues `simp_all` cannot close, while single-kind
hypotheses rewrite the gate's `hasEffect` subterms
verbatim. -/
theorem enchantDeny_cases (s : SpellInfo) (t : CastTarget)
    (o : CastOptions) :
    enchantDeny s t o = none
      ∨ enchantDeny s t o = some failedItemGone
      ∨ enchantDeny s t o = some failedLowlevel
      ∨ enchantDeny s t o = some failedNotTradeable
      ∨ enchantDeny s t o = some failedError := by
  simp only [enchantDeny]
  by_cases h53 : hasEffect s effectEnchantItem
  · cases t with
    | selfCast => simp_all
    | unit g => simp_all
    | dest x y z => simp_all
    | corpse g => simp_all
    | item guid =>
      cases ho : o.itemTargetRow with
      | none => simp_all
      | some row =>
        rcases enchantSlotDeny_cases s row o 0 with h0|h0|h0|h0 <;>
        rcases enchantSlotDeny_cases s row o 1 with h1|h1|h1|h1 <;>
        rcases enchantSlotDeny_cases s row o 2 with h2|h2|h2|h2 <;>
        simp_all
  · by_cases h54 : hasEffect s effectEnchantItemTemporary
    · cases t with
      | selfCast => simp_all
      | unit g => simp_all
      | dest x y z => simp_all
      | corpse g => simp_all
      | item guid =>
        cases ho : o.itemTargetRow with
        | none => simp_all
        | some row =>
          rcases enchantSlotDeny_cases s row o 0 with h0|h0|h0|h0 <;>
          rcases enchantSlotDeny_cases s row o 1 with h1|h1|h1|h1 <;>
          rcases enchantSlotDeny_cases s row o 2 with h2|h2|h2|h2 <;>
          simp_all
    · simp_all

/-- GAT-16e pin: a missing enchant item target fails
`ITEM_GONE` (38). -/
theorem gateReagents_enchant_missing_pin :
    gateReagents [] fxCaster
      { fxSpell with
        effects := [{ fxRankEffect with effect := effectEnchantItem }] }
      (.item 7999) fxVictim fxOpts
      = some failedItemGone := by decide

/-- GAT-16e pin: an under-level permanent enchant fails
`LOWLEVEL` (43, `item_level` 1 below `base_level` 10). -/
theorem gateReagents_enchant_underlevel_pin :
    gateReagents [] fxCaster
      { fxSpell with
        effects := [{ fxRankEffect with effect := effectEnchantItem }],
        baseLevel := 10 }
      (.item 7002) fxVictim
      { fxOpts with itemTargetRow := some { itemLevel := 1 } }
      = some failedLowlevel := by decide

/-- GAT-16e pin: the temporary variant skips the level
check, so an under-level temporary enchant passes. -/
theorem gateReagents_enchant_temp_open_pin :
    gateReagents [] fxCaster
      { fxSpell with
        effects := [{ fxRankEffect with effect := effectEnchantItemTemporary }],
        baseLevel := 10 }
      (.item 7002) fxVictim
      { fxOpts with itemTargetRow := some { itemLevel := 1 } }
      = none := by decide

/-- GAT-16e pin: an owned present item under the
own-item-only bit fails `NOT_TRADEABLE` (63, present
stands in for the trade slot — trade plumbing
unmodeled). -/
theorem gateReagents_enchant_owned_ex2_pin :
    gateReagents [] fxCaster
      { { fxSpell with
          effects := [{ fxRankEffect with effect := effectEnchantItem }] }
        with attributesEx2 := attrEx2EnchantOwnItemOnly }
      (.item 7003) fxVictim
      { fxOpts with itemTargetRow := some { itemLevel := 20 } }
      = some failedNotTradeable := by decide

/-- GAT-16e pin: the trade-marked twin of the own-item-only
shape fails 63 as well. -/
theorem gateReagents_enchant_trade_ex2_pin :
    gateReagents [] fxCaster
      { { fxSpell with
          effects := [{ fxRankEffect with effect := effectEnchantItem }] }
        with attributesEx2 := attrEx2EnchantOwnItemOnly }
      (.item 7003) fxVictim
      { { fxOpts with itemTargetInTrade := true }
        with itemTargetRow := some { itemLevel := 20 } }
      = some failedNotTradeable := by decide

/-- GAT-16e pin: a trade-marked enchant past the
own-item-only bit with an unknown misc id fails `ERROR`
(28). -/
theorem gateReagents_enchant_trade_unknown_pin :
    gateReagents [] fxCaster
      { fxSpell with
        effects := [{ fxRankEffect with effect := effectEnchantItem }],
        baseLevel := 10 }
      (.item 7003) fxVictim
      { { { fxOpts with itemTargetInTrade := true }
          with itemTargetRow := some { itemLevel := 20 } }
        with enchantKnown := false }
      = some failedError := by decide

/-- GAT-16e pin: a trade-marked enchant past the
own-item-only bit with a known soulbound slot fails 63. -/
theorem gateReagents_enchant_trade_soulbound_pin :
    gateReagents [] fxCaster
      { fxSpell with
        effects := [{ fxRankEffect with effect := effectEnchantItem }],
        baseLevel := 10 }
      (.item 7003) fxVictim
      { { { fxOpts with itemTargetInTrade := true }
          with itemTargetRow := some { itemLevel := 20 } }
        with enchantSoulbound := true }
      = some failedNotTradeable := by decide

/-- GAT-16e pin: a trade-marked enchant past the
own-item-only bit with a known non-soulbound slot passes. -/
theorem gateReagents_enchant_trade_open_pin :
    gateReagents [] fxCaster
      { fxSpell with
        effects := [{ fxRankEffect with effect := effectEnchantItem }],
        baseLevel := 10 }
      (.item 7003) fxVictim
      { { fxOpts with itemTargetInTrade := true }
        with itemTargetRow := some { itemLevel := 20 } }
      = none := by decide

/-- GAT-16e pin: a held-item effect (92) carries no gate,
so the request passes. -/
theorem gateReagents_enchant_held_off_pin :
    gateReagents [] fxCaster
      { fxSpell with
        effects := [{ fxRankEffect with effect := effectEnchantHeldItem }] }
      CastTarget.selfCast fxVictim fxOpts
      = none := by decide

/-- GAT-16f: the disenchant arm is a none-or-12 gate. -/
theorem disenchantDeny_cases (s : SpellInfo) (t : CastTarget)
    (o : CastOptions) :
    disenchantDeny s t o = none
      ∨ disenchantDeny s t o = some failedCantBeDisenchanted := by
  simp only [disenchantDeny]
  by_cases h : hasEffect s effectDisenchant
  · cases t with
    | selfCast => simp_all
    | unit g => simp_all
    | dest x y z => simp_all
    | corpse g => simp_all
    | item guid =>
      cases ho : o.itemTargetRow with
      | none => simp_all
      | some row =>
        by_cases hl : row.hasGeneratedLoot
        · simp_all
        · by_cases ht : o.itemTargetInTrade
          · simp_all
          · by_cases hi : row.disenchantId == 0 || row.noDisenchant
            · simp_all
            · simp_all
  · simp_all

/-- GAT-16f pin: a missing disenchant item target fails
`CANT_BE_DISENCHANTED` (12). -/
theorem gateReagents_disenchant_missing_pin :
    gateReagents [] fxCaster
      { fxSpell with
        effects := [{ fxRankEffect with effect := effectDisenchant }] }
      (.item 7004) fxVictim fxOpts
      = some failedCantBeDisenchanted := by decide

/-- GAT-16f pin: a non-item target for a disenchant effect
fails 12 (oracle `getItemTarget` null). -/
theorem gateReagents_disenchant_nonitem_pin :
    gateReagents [] fxCaster
      { fxSpell with
        effects := [{ fxRankEffect with effect := effectDisenchant }] }
      CastTarget.selfCast fxVictim fxOpts
      = some failedCantBeDisenchanted := by decide

/-- GAT-16f pin: a loot-disabled instance fails 12
(`HasGeneratedLoot`). -/
theorem gateReagents_disenchant_loot_pin :
    gateReagents [] fxCaster
      { fxSpell with
        effects := [{ fxRankEffect with effect := effectDisenchant }] }
      (.item 7004) fxVictim
      { fxOpts with
        itemTargetRow := some { disenchantId := 1, hasGeneratedLoot := true } }
      = some failedCantBeDisenchanted := by decide

/-- GAT-16f pin: a trade-slot item fails 12 (owner
mismatch). -/
theorem gateReagents_disenchant_trade_pin :
    gateReagents [] fxCaster
      { fxSpell with
        effects := [{ fxRankEffect with effect := effectDisenchant }] }
      (.item 7005) fxVictim
      { { fxOpts with itemTargetInTrade := true }
        with itemTargetRow := some { disenchantId := 1 } }
      = some failedCantBeDisenchanted := by decide

/-- GAT-16f pin: an item with no `DisenchantID` fails 12
(Rust probe 7004 twin). -/
theorem gateReagents_disenchant_no_id_pin :
    gateReagents [] fxCaster
      { fxSpell with
        effects := [{ fxRankEffect with effect := effectDisenchant }] }
      (.item 7004) fxVictim
      { fxOpts with itemTargetRow := some { disenchantId := 0 } }
      = some failedCantBeDisenchanted := by decide

/-- GAT-16f pin: a `NO_DISENCHANT`-flagged template fails
12 even with a nonzero id. -/
theorem gateReagents_disenchant_no_flag_pin :
    gateReagents [] fxCaster
      { fxSpell with
        effects := [{ fxRankEffect with effect := effectDisenchant }] }
      (.item 7004) fxVictim
      { fxOpts with
        itemTargetRow := some { disenchantId := 1, noDisenchant := true } }
      = some failedCantBeDisenchanted := by decide

/-- GAT-16f pin: a valid disenchant target passes. -/
theorem gateReagents_disenchant_open_pin :
    gateReagents [] fxCaster
      { fxSpell with
        effects := [{ fxRankEffect with effect := effectDisenchant }] }
      (.item 7004) fxVictim
      { fxOpts with itemTargetRow := some { disenchantId := 1 } }
      = none := by decide

/-- GAT-16g: the firing arm admits only pass,
no-ammo, and exotic-ammo. Split on single-kind
hypotheses (the `enchantDeny_cases` precedent: a
disjunctive hypothesis normalizes a negated `||` into
implication residues `simp_all` cannot close, while
single-kind hypotheses rewrite the gate's subterms
verbatim). -/
theorem ammoFireDeny_cases (s : SpellInfo) (c : CasterInfo)
    (weaponSub : Nat) :
    ammoFireDeny s c weaponSub = none
      ∨ ammoFireDeny s c weaponSub = some failedNoAmmo
      ∨ ammoFireDeny s c weaponSub
        = some failedNeedExoticAmmo := by
  simp only [ammoFireDeny]
  by_cases ha : c.ammoId == 0
  · simp_all
  · cases hp : c.ammoProto with
    | none => simp_all
    | some ammo =>
      by_cases hx : hasBit s.attributes attrNeedExoticAmmo
      · by_cases hxe : ammo.exotic
        · by_cases hcl : ammo.protoClass != itemClassProjectile
          · simp_all
          · by_cases hco :
                !ammoCompat weaponSub ammo.protoSubClass
            · simp_all
            · by_cases hcn : itemCount c.itemCounts c.ammoId == 0
              · simp_all
              · simp_all
        · simp_all
      · by_cases hcl : ammo.protoClass != itemClassProjectile
        · simp_all
        · by_cases hco :
              !ammoCompat weaponSub ammo.protoSubClass
          · simp_all
          · by_cases hcn : itemCount c.itemCounts c.ammoId == 0
            · simp_all
            · simp_all

/-- GAT-16g: the per-weapon arm admits only pass and
no-ammo. The firing subclasses share one lemma call
each; single-kind subclass hypotheses rewrite verbatim. -/
theorem ammoRowDeny_cases (s : SpellInfo) (c : CasterInfo)
    (row : EquippedRow) :
    ammoRowDeny s c row = none
      ∨ ammoRowDeny s c row = some failedNoAmmo
      ∨ ammoRowDeny s c row = some failedNeedExoticAmmo := by
  simp only [ammoRowDeny]
  by_cases ht : row.itemSubClass == subclassThrown
  · by_cases hc : itemCount c.itemCounts row.itemId == 0
    · simp_all
    · simp_all
  · by_cases hg : row.itemSubClass == subclassGun
    · rcases ammoFireDeny_cases s c row.itemSubClass with h|h|h <;>
        simp_all
    · by_cases hb : row.itemSubClass == subclassBow
      · rcases ammoFireDeny_cases s c row.itemSubClass with h|h|h <;>
          simp_all
      · by_cases hx : row.itemSubClass == subclassCrossbow
        · rcases ammoFireDeny_cases s c row.itemSubClass with h|h|h <;>
            simp_all
        · simp_all

/-- GAT-16g: the ammo arm admits only pass, missing
weapon, no-ammo, and exotic-ammo. The effect kinds split
separately (the `enchantDeny_cases` precedent), and the
ranged gate splits on the damage class and the
auto-repeat bit separately. -/
theorem ammoDeny_cases (s : SpellInfo) (c : CasterInfo) :
    ammoDeny s c = none
      ∨ ammoDeny s c = some failedEquippedItem
      ∨ ammoDeny s c = some failedNoAmmo
      ∨ ammoDeny s c = some failedNeedExoticAmmo := by
  simp only [ammoDeny]
  by_cases he58 : hasEffect s effectWeaponDamage
  · by_cases hr : s.dmgClass == dmgClassRanged
    · cases hf : c.equippedRows.find? fun r => r.slot == slotRanged with
      | none => simp_all
      | some row =>
        rcases ammoRowDeny_cases s c row with h|h|h <;> simp_all
    · by_cases hr2 : hasBit s.attributesEx2 attrEx2AutoRepeat
      · cases hf : c.equippedRows.find? fun r => r.slot == slotRanged with
        | none => simp_all
        | some row =>
          rcases ammoRowDeny_cases s c row with h|h|h <;> simp_all
      · simp_all
  · by_cases he17 : hasEffect s effectWeaponDamageNoschool
    · by_cases hr : s.dmgClass == dmgClassRanged
      · cases hf : c.equippedRows.find? fun r => r.slot == slotRanged with
        | none => simp_all
        | some row =>
          rcases ammoRowDeny_cases s c row with h|h|h <;> simp_all
      · by_cases hr2 : hasBit s.attributesEx2 attrEx2AutoRepeat
        · cases hf : c.equippedRows.find? fun r => r.slot == slotRanged with
          | none => simp_all
          | some row =>
            rcases ammoRowDeny_cases s c row with h|h|h <;> simp_all
        · simp_all
    · simp_all

/-- Ranged weapon row fixtures (GAT-16g pins): slot-17
rows with template entries. Single-line records: a
newline after a comma inside a list element does not
parse as a continued record. -/
def fxBowRow : EquippedRow :=
  { slot := slotRanged, itemClass := itemClassWeapon,
    itemSubClass := subclassBow, itemId := 91810 }

def fxWandRow : EquippedRow :=
  { slot := slotRanged, itemClass := itemClassWeapon,
    itemSubClass := 19, itemId := 91812 }

def fxThrownRow : EquippedRow :=
  { slot := slotRanged, itemClass := itemClassWeapon,
    itemSubClass := subclassThrown, itemId := 91810 }

def fxGunRow : EquippedRow :=
  { slot := slotRanged, itemClass := itemClassWeapon,
    itemSubClass := subclassGun, itemId := 91810 }

/-- Ranged weapon-damage fixture (GAT-16g pins): bow
equipped at slot 17. -/
def fxBowCaster : CasterInfo :=
  { fxCaster with equippedRows := [fxBowRow] }

/-- Wand/gun row fixtures (GAT-16g pins). -/
def fxWandCaster : CasterInfo :=
  { fxCaster with equippedRows := [fxWandRow] }

def fxThrownCaster : CasterInfo :=
  { fxCaster with equippedRows := [fxThrownRow] }

def fxGunCaster : CasterInfo :=
  { fxCaster with equippedRows := [fxGunRow] }

/-- GAT-16g pin: a bow with no ammo selected fails
`NO_AMMO` (67, Rust probe 91827 twin). -/
theorem gateReagents_ammo_missing_pin :
    gateReagents [] fxBowCaster
      { fxSpell with
        effects := [{ fxRankEffect with effect := effectWeaponDamage }],
        dmgClass := dmgClassRanged }
      (.unit 2) fxVictim fxOpts
      = some failedNoAmmo := by decide

/-- GAT-16g pin: a non-projectile ammo template fails 67
(class arm fires ahead of the count — staged with count
1 to pin the class arm specifically). -/
theorem gateReagents_ammo_wrong_class_pin :
    gateReagents []
      { { { fxBowCaster with ammoId := 91811 }
        with ammoProto := some { protoClass := 0, protoSubClass := 0 } }
        with itemCounts := [(91811, 1)] }
      { fxSpell with
        effects := [{ fxRankEffect with effect := effectWeaponDamage }],
        dmgClass := dmgClassRanged }
      (.unit 2) fxVictim fxOpts
      = some failedNoAmmo := by decide

/-- GAT-16g pin: a wand weapon-damage cast passes (the
exempt shape, Rust wand probe twin). -/
theorem gateReagents_ammo_wand_open_pin :
    gateReagents [] fxWandCaster
      { fxSpell with
        effects := [{ fxRankEffect with effect := effectWeaponDamage }],
        dmgClass := dmgClassRanged }
      (.unit 2) fxVictim fxOpts
      = none := by decide

/-- GAT-16g pin: a thrown weapon with its own entry in
stock passes. -/
theorem gateReagents_ammo_thrown_open_pin :
    gateReagents []
      { fxThrownCaster with itemCounts := [(91810, 1)] }
      { fxSpell with
        effects := [{ fxRankEffect with effect := effectWeaponDamage }],
        dmgClass := dmgClassRanged }
      (.unit 2) fxVictim fxOpts
      = none := by decide

/-- GAT-16g pin: a thrown weapon with zero own-entry
count fails 67. -/
theorem gateReagents_ammo_thrown_deny_pin :
    gateReagents [] fxThrownCaster
      { fxSpell with
        effects := [{ fxRankEffect with effect := effectWeaponDamage }],
        dmgClass := dmgClassRanged }
      (.unit 2) fxVictim fxOpts
      = some failedNoAmmo := by decide

/-- GAT-16g pin: an exotic-gated spell on non-exotic
ammo fails `NEED_EXOTIC_AMMO` (49). -/
theorem gateReagents_ammo_exotic_pin :
    gateReagents []
      { { { fxBowCaster with ammoId := 91811 }
        with ammoProto :=
          some { protoClass := itemClassProjectile, protoSubClass := subclassArrow } }
        with itemCounts := [(91811, 1)] }
      { fxSpell with
        effects := [{ fxRankEffect with effect := effectWeaponDamage }],
        dmgClass := dmgClassRanged, attributes := attrNeedExoticAmmo }
      (.unit 2) fxVictim fxOpts
      = some failedNeedExoticAmmo := by decide

/-- GAT-16g pin: a gun with a stocked bullet passes (the
compatibility arm). -/
theorem gateReagents_ammo_compat_open_pin :
    gateReagents []
      { { { fxGunCaster with ammoId := 91811 }
        with ammoProto :=
          some { protoClass := itemClassProjectile, protoSubClass := subclassBullet } }
        with itemCounts := [(91811, 1)] }
      { fxSpell with
        effects := [{ fxRankEffect with effect := effectWeaponDamage }],
        dmgClass := dmgClassRanged }
      (.unit 2) fxVictim fxOpts
      = none := by decide

/-- GAT-16g pin: a ranged weapon-damage cast with no
weapon equipped fails `EQUIPPED_ITEM` (24). -/
theorem gateReagents_ammo_missing_weapon_pin :
    gateReagents [] fxCaster
      { fxSpell with
        effects := [{ fxRankEffect with effect := effectWeaponDamage }],
        dmgClass := dmgClassRanged }
      (.unit 2) fxVictim fxOpts
      = some failedEquippedItem := by decide

/-- GAT-16h: the creature-disarm arm admits only pass and
`EQUIPPED_ITEM`. Split on single-kind hypotheses (the
`enchantDeny_cases` precedent: a disjunctive hypothesis
normalizes a negated `||` into implication residues
`simp_all` cannot close, while single-kind hypotheses
rewrite the gate's subterms verbatim). -/
theorem creatureDisarmDeny_cases (c : CasterInfo) (s : SpellInfo) :
    creatureDisarmDeny c s = none
      ∨ creatureDisarmDeny c s = some failedEquippedItem := by
  simp only [creatureDisarmDeny]
  by_cases hnp : !c.isPlayerGuid
  · by_cases hup : c.unitPresent
    · by_cases hw : c.creatureHasWeapon
      · by_cases hd : hasBit c.unitFlags unitFlagDisarmed
        · by_cases he58 : hasEffect s effectWeaponDamage
          · simp_all
          · by_cases he17 : hasEffect s effectWeaponDamageNoschool
            · simp_all
            · simp_all
        · simp_all
      · simp_all
    · simp_all
  · simp_all

/-- Disarmed-creature fixture (GAT-16h pins): a weaponed
non-player present caster reading disarmed. -/
def fxDisarmedCreature : CasterInfo :=
  { fxCaster with
    isPlayerGuid := false,
    hasPlayerRecord := false,
    creatureHasWeapon := true,
    unitFlags := unitFlagDisarmed }

/-- GAT-16h pin: a disarmed weaponed creature casting
weapon-damage fails `EQUIPPED_ITEM` (24, Rust probe twin). -/
theorem gateReagents_creature_disarm_deny_pin :
    gateReagents [] fxDisarmedCreature
      { fxSpell with
        effects := [{ fxRankEffect with effect := effectWeaponDamage }] }
      (.unit 2) fxVictim fxOpts
      = some failedEquippedItem := by decide

/-- GAT-16h pin: the same disarmed weaponed creature casting
a non-weapon spell starts (the effect gate, Rust control
twin). -/
theorem gateReagents_creature_disarm_nonweapon_open_pin :
    gateReagents [] fxDisarmedCreature fxSpell
      (.unit 2) fxVictim fxOpts
      = none := by decide

/-- GAT-16h pin: a disarmed creature with no weapon passes
(the `HasWeapon` conjunct, `Creature.cpp:4081`). -/
theorem gateReagents_creature_disarm_unarmed_open_pin :
    gateReagents []
      { fxDisarmedCreature with creatureHasWeapon := false }
      { fxSpell with
        effects := [{ fxRankEffect with effect := effectWeaponDamage }] }
      (.unit 2) fxVictim fxOpts
      = none := by decide

/-- GAT-16h pin: a weaponed creature that reads undis armed
passes (the `CanUseEquippedWeapon` conjunct,
`Unit.h:976-990`). -/
theorem gateReagents_creature_disarm_undisarmed_open_pin :
    gateReagents []
      { fxDisarmedCreature with unitFlags := 0 }
      { fxSpell with
        effects := [{ fxRankEffect with effect := effectWeaponDamage }] }
      (.unit 2) fxVictim fxOpts
      = none := by decide

set_option maxHeartbeats 2000000 in
-- Heartbeat budget: the seven-arm head (hc, hi, hf, hdis
-- + mid triple htl, hci, he; 84 combos) with the 45-leaf
-- tail (3 x 3 x 5) fits this bound; the end pair
-- (disenchant x ammo) splits only on paths that reach
-- it — no raise, restructure only (16h adds the 2-way
-- disarm split to the head; the 16e-era suffix factoring
-- stays abandoned, see below).
set_option maxHeartbeats 2000000 in
-- Heartbeat budget: the seven-arm head (84 combos) with
-- the 45-leaf tail split only on paths that reach it
-- fits this bound — no theorem split, no raise (16h adds
-- the 2-way disarm split to the head). A factored suffix
-- lemma was tried first and abandoned: the whole-match
-- rewrite misses after `split_ifs` destructures the match.
-- See the 16e report.
/-- P-GAT-10 code set: only 40, 38, 68, 1, 2, 25,
26, 27, 45, 94, 10, 23, 43, 63, 28, 12, 24, 67, 49, or
pass. -/
theorem gateReagents_code_set (spells : List SpellInfo)
    (c : CasterInfo) (s : SpellInfo) (t : CastTarget)
    (v : UnitTargetInfo) (o : CastOptions) :
    gateReagents spells c s t v o = none
      ∨ gateReagents spells c s t v o = some failedItemNotReady
      ∨ gateReagents spells c s t v o = some failedItemGone
      ∨ gateReagents spells c s t v o = some failedNoChargesRemain
      ∨ gateReagents spells c s t v o = some failedAlreadyAtFullHealth
      ∨ gateReagents spells c s t v o = some failedAlreadyAtFullPower
      ∨ gateReagents spells c s t v o = some failedEquippedItemClass
      ∨ gateReagents spells c s t v o = some failedEquippedMainhand
      ∨ gateReagents spells c s t v o = some failedEquippedOffhand
      ∨ gateReagents spells c s t v o = some failedMainhandEmpty
      ∨ gateReagents spells c s t v o = some failedRequiresSpellFocus
      ∨ gateReagents spells c s t v o = some failedBadTargets
      ∨ gateReagents spells c s t v o = some failedLowlevel
      ∨ gateReagents spells c s t v o = some failedNotTradeable
      ∨ gateReagents spells c s t v o = some failedError
      ∨ gateReagents spells c s t v o = some failedCantBeDisenchanted
      ∨ gateReagents spells c s t v o
        = some excGate7FailedDontReport
      ∨ gateReagents spells c s t v o = some failedEquippedItem
      ∨ gateReagents spells c s t v o = some failedNoAmmo
      ∨ gateReagents spells c s t v o = some failedNeedExoticAmmo := by
  have hc := consumableDeny_cases s t v o
  have hi := gateItemArms_cases s t c o
  have hf := focusDeny_cases s c
  have hdis := creatureDisarmDeny_cases c s
  have htl := gateReagentTail_cases spells c s o
  have hci := createItemDeny_cases s t c v o
  have he := enchantDeny_cases s t o
  have hd := disenchantDeny_cases s t o
  have ham := ammoDeny_cases s c
  simp only [gateReagents]
  -- Phase 1: the head triple (consumable, item, focus).
  -- `split_ifs` is the last step here so the `simp_all`
  -- below stays chain-final (flexible-tactic lint).
  rcases hc with hc1|hc1|hc1 <;>
    rcases hi with hi1|hi1|hi1|hi1|hi1|hi1|hi1 <;>
    rcases hf with hf1|hf1 <;>
    rcases hdis with hdis1|hdis1 <;>
    simp only [hc1, hi1, hf1, hdis1] <;>
    split_ifs
  -- Phase 2: close every leaf, all goals (`all_goals`:
  -- a bare tactic would close only the first leaf).
  -- Decided gates strip `False` disjuncts (`false_or`) down
  -- to a reflexive equality that `simp only` closes by
  -- `rfl` (`true_or` covers a surfaced `True`); the
  -- pass-through shape sees no progress and falls through
  -- to the tail cases. The tail splits in two phases —
  -- mid triple first (most leaves close at the mid simp),
  -- then the end pair only on paths that reach it — so the
  -- added ammo arm costs no extra heartbeat budget
  -- (restructure, not a raise). `simp only` throughout:
  -- the flexible-tactic lint forbids `simp_all` mid-chain,
  -- and `simp only` mirrors the existing `simp only [.., h]`
  -- case-lemma uses above.
  all_goals (first
    | simp only [true_or, false_or, or_true]
    | (rcases htl with htl1|htl1|htl1 <;>
        rcases hci with hci1|hci1|hci1 <;>
        rcases he with he1|he1|he1|he1|he1 <;>
        simp only [htl1, hci1, he1] <;>
        first
          | simp only [true_or, or_true]
          | (rcases hd with hd1|hd1 <;>
              rcases ham with ham1|ham1|ham1|ham1 <;>
              simp only [hd1, ham1] <;>
              simp only [true_or, or_true])))

/-- GAT-16b pin: a heal-effect consumable on a full-health
unit target fails `ALREADY_AT_FULL_HEALTH`. -/
theorem gateReagents_consumable_heal_full_pin :
    gateReagents [] { fxCaster with itemCounts := [(91804, 1)] }
      { fxSpell with
        effects := [{ fxRankEffect with effect := effectHeal }] }
      (.unit 2) fxVictim
      { { { { fxOpts with castItemEntry := some 91804 }
        with castItemClass := some itemClassConsumable }
        with castItemProto := some [-1, 0, 0, 0, 0] }
        with castItemCharges := [1, 0, 0, 0, 0] }
      = some failedAlreadyAtFullHealth := by decide

/-- GAT-16b pin: the same heal consumable passes a wounded
unit target. -/
theorem gateReagents_consumable_heal_open_pin :
    gateReagents [] { fxCaster with itemCounts := [(91804, 1)] }
      { fxSpell with
        effects := [{ fxRankEffect with effect := effectHeal }] }
      (.unit 2) { fxVictim with health := 50 }
      { { { { fxOpts with castItemEntry := some 91804 }
        with castItemClass := some itemClassConsumable }
        with castItemProto := some [-1, 0, 0, 0, 0] }
        with castItemCharges := [1, 0, 0, 0, 0] }
      = none := by decide

/-- GAT-16b pin: an energize-effect consumable on a
full-power unit target fails `ALREADY_AT_FULL_POWER`. -/
theorem gateReagents_consumable_energize_full_pin :
    gateReagents [] { fxCaster with itemCounts := [(91804, 1)] }
      { fxSpell with
        effects := [{ fxRankEffect with effect := effectEnergize }] }
      (.unit 2) { fxVictim with victimPower := 100, victimMaxPower := 100 }
      { { { { fxOpts with castItemEntry := some 91804 }
        with castItemClass := some itemClassConsumable }
        with castItemProto := some [-1, 0, 0, 0, 0] }
        with castItemCharges := [1, 0, 0, 0, 0] }
      = some failedAlreadyAtFullPower := by decide

/-- GAT-16b pin: the same energize consumable passes a
half-power unit target. -/
theorem gateReagents_consumable_energize_open_pin :
    gateReagents [] { fxCaster with itemCounts := [(91804, 1)] }
      { fxSpell with
        effects := [{ fxRankEffect with effect := effectEnergize }] }
      (.unit 2) { fxVictim with victimPower := 50, victimMaxPower := 100 }
      { { { { fxOpts with castItemEntry := some 91804 }
        with castItemClass := some itemClassConsumable }
        with castItemProto := some [-1, 0, 0, 0, 0] }
        with castItemCharges := [1, 0, 0, 0, 0] }
      = none := by decide

/-- GAT-16b pin: an out-of-range misc fails full-power
without reading a pool. -/
theorem gateReagents_consumable_energize_badMisc_pin :
    gateReagents [] { fxCaster with itemCounts := [(91804, 1)] }
      { fxSpell with
        effects := [{ { fxRankEffect with effect := effectEnergize }
          with miscValue := 5 }] }
      (.unit 2) { fxVictim with victimPower := 50, victimMaxPower := 100 }
      { { { { fxOpts with castItemEntry := some 91804 }
        with castItemClass := some itemClassConsumable }
        with castItemProto := some [-1, 0, 0, 0, 0] }
        with castItemCharges := [1, 0, 0, 0, 0] }
      = some failedAlreadyAtFullPower := by decide

/-- GAT-16b pin: a pet-aimed heal slot is skipped, so a
full-health victim passes. -/
theorem gateReagents_consumable_pet_skip_pin :
    gateReagents [] { fxCaster with itemCounts := [(91804, 1)] }
      { fxSpell with
        effects := [{ { fxRankEffect with effect := effectHeal }
          with implicitTargetA := tgtUnitCasterPet }] }
      (.unit 2) fxVictim
      { { { { fxOpts with castItemEntry := some 91804 }
        with castItemClass := some itemClassConsumable }
        with castItemProto := some [-1, 0, 0, 0, 0] }
        with castItemCharges := [1, 0, 0, 0, 0] }
      = none := by decide

/-- GAT-16b pin: a full heal plus a half-power energize
allows (the open arm passes the whole gate). -/
theorem gateReagents_consumable_one_not_full_pin :
    gateReagents [] { fxCaster with itemCounts := [(91804, 1)] }
      { fxSpell with
        effects := [{ fxRankEffect with effect := effectHeal },
          { fxRankEffect with effect := effectEnergize }] }
      (.unit 2) { fxVictim with victimPower := 50, victimMaxPower := 100 }
      { { { { fxOpts with castItemEntry := some 91804 }
        with castItemClass := some itemClassConsumable }
        with castItemProto := some [-1, 0, 0, 0, 0] }
        with castItemCharges := [1, 0, 0, 0, 0] }
      = none := by decide

/-- GAT-16b pin: the last full code wins (heal full then
energize full fails 2). -/
theorem gateReagents_consumable_last_full_pin :
    gateReagents [] { fxCaster with itemCounts := [(91804, 1)] }
      { fxSpell with
        effects := [{ fxRankEffect with effect := effectHeal },
          { fxRankEffect with effect := effectEnergize }] }
      (.unit 2) { fxVictim with victimPower := 100, victimMaxPower := 100 }
      { { { { fxOpts with castItemEntry := some 91804 }
        with castItemClass := some itemClassConsumable }
        with castItemProto := some [-1, 0, 0, 0, 0] }
        with castItemCharges := [1, 0, 0, 0, 0] }
      = some failedAlreadyAtFullPower := by decide

/-- GAT-16b pin: a non-consumable class passes the scan
even at full health. -/
theorem gateReagents_consumable_nonConsumable_pin :
    gateReagents [] { fxCaster with itemCounts := [(91804, 1)] }
      { fxSpell with
        effects := [{ fxRankEffect with effect := effectHeal }] }
      (.unit 2) fxVictim
      { { { { fxOpts with castItemEntry := some 91804 }
        with castItemClass := some 2 }
        with castItemProto := some [-1, 0, 0, 0, 0] }
        with castItemCharges := [1, 0, 0, 0, 0] }
      = none := by decide

/-- GAT-16b pin: a wrong-class item target fails
`EQUIPPED_ITEM_CLASS` (25). -/
theorem gateReagents_target_item_wrong_class_pin :
    gateReagents []
      fxCaster
      { fxSpell with equippedItemClass := 2 }
      (.item 7001) fxVictim
      { fxOpts with
        itemTargetRow := some { itemClass := 0, slot := 5 } }
      = some failedEquippedItemClass := by decide

/-- GAT-16b pin: the triggered twin of the wrong-class
shape fails silent `DONT_REPORT` (23). -/
theorem gateReagents_target_item_triggered_pin :
    gateReagents []
      fxCaster
      { fxSpell with equippedItemClass := 2 }
      (.item 7001) fxVictim
      { { fxOpts with triggered := true }
        with itemTargetRow := some { itemClass := 0, slot := 5 } }
      = some excGate7FailedDontReport := by decide

/-- GAT-16b pin: the triggered twin with the trade-slot bit
set reports the fit failure (25) instead of silence. -/
theorem gateReagents_target_item_triggered_trade_pin :
    gateReagents []
      fxCaster
      { fxSpell with equippedItemClass := 2 }
      (.item 7001) fxVictim
      { { { fxOpts with triggered := true }
        with itemTargetInTrade := true }
        with itemTargetRow := some { itemClass := 0, slot := 5 } }
      = some failedEquippedItemClass := by decide

/-- GAT-16b pin: an unresolvable item guid fails
`ITEM_GONE` (38). -/
theorem gateReagents_target_item_missing_pin :
    gateReagents []
      fxCaster
      { fxSpell with equippedItemClass := 2 }
      (.item 7999) fxVictim
      fxOpts
      = some failedItemGone := by decide

/-- GAT-16b pin: a fitting non-mainhand item under
`HELD_ITEM_ONLY` fails `MAINHAND_EMPTY` (45). -/
theorem gateReagents_target_item_held_off_main_pin :
    gateReagents []
      fxCaster
      { { fxSpell with equippedItemClass := 2 }
        with attributes := attrHeldItemOnly }
      (.item 7001) fxVictim
      { fxOpts with
        itemTargetRow := some { itemClass := 2, slot := 5 } }
      = some failedMainhandEmpty := by decide

/-- GAT-16b pin: nothing equipped fails
`EQUIPPED_ITEM_CLASS` (25). -/
theorem gateReagents_equipped_missing_pin :
    gateReagents []
      fxCaster
      { fxSpell with equippedItemClass := 2 }
      (.unit 2) fxVictim
      fxOpts
      = some failedEquippedItemClass := by decide

/-- GAT-16b pin: no fitting item under
`EX3_REQUIRES_MAIN_HAND_WEAPON` fails 26 (1.12.1 live). -/
theorem gateReagents_equipped_ex3_mainhand_pin :
    gateReagents []
      fxCaster
      { { fxSpell with equippedItemClass := 2 }
        with attributesEx3 := attrEx3RequiresMainHandWeapon }
      (.unit 2) fxVictim
      fxOpts
      = some failedEquippedMainhand := by decide

/-- GAT-16b pin: no fitting item under
`EX3_REQUIRES_OFFHAND_WEAPON` fails 27 (1.12.1 live). -/
theorem gateReagents_equipped_ex3_offhand_pin :
    gateReagents []
      fxCaster
      { { fxSpell with equippedItemClass := 2 }
        with attributesEx3 := attrEx3RequiresOffhandWeapon }
      (.unit 2) fxVictim
      fxOpts
      = some failedEquippedOffhand := by decide

/-- GAT-16b pin: a demand-less spell passes an item target
(`itemcast:5` id264 shape guard). -/
theorem gateReagents_target_item_no_demand_pin :
    gateReagents []
      fxCaster
      fxSpell
      (.item 7001) fxVictim
      fxOpts
      = none := by decide

/-- GAT-16b pin: a fitting mainhand item target passes. -/
theorem gateReagents_target_item_fitted_mainhand_pin :
    gateReagents []
      fxCaster
      { fxSpell with equippedItemClass := 2 }
      (.item 7001) fxVictim
      { fxOpts with
        itemTargetRow := some { itemClass := 2, slot := 15 } }
      = none := by decide

/-- GAT-16b pin: a fitting equipped weapon passes the scan. -/
theorem gateReagents_equipped_fitted_weapon_pin :
    gateReagents []
      { fxCaster with
        equippedRows :=
          [{ slot := 15, guid := 7001, itemClass := 2 }] }
      { fxSpell with equippedItemClass := 2 }
      (.unit 2) fxVictim
      fxOpts
      = none := by decide

/-- GAT-16c pin: a focus-0 spell skips the arm silently,
even with a matching GO staged (the oracle `if` is
false). -/
theorem gateReagents_focus_zero_skip_pin :
    gateReagents []
      { fxCaster with
        focusGos :=
          [{ focusId := 1, maxDist := 10, dist := 0,
             spawned := true, isFocusType := true }] }
      fxSpell
      (.unit 2) fxVictim
      fxOpts
      = none := by decide

/-- GAT-16c pin: a focus spell with no staged GO fails
`REQUIRES_SPELL_FOCUS`. -/
theorem gateReagents_focus_absent_pin :
    gateReagents []
      fxCaster
      { fxSpell with requiresSpellFocus := 1 }
      (.unit 2) fxVictim
      fxOpts
      = some failedRequiresSpellFocus := by decide

/-- GAT-16c pin: a matching spawned focus GO in range
passes the arm. -/
theorem gateReagents_focus_present_pin :
    gateReagents []
      { fxCaster with
        focusGos :=
          [{ focusId := 1, maxDist := 10, dist := 0,
             spawned := true, isFocusType := true }] }
      { fxSpell with requiresSpellFocus := 1 }
      (.unit 2) fxVictim
      fxOpts
      = none := by
  norm_num [gateReagents, hasBit, attrPassiveBit, attrPassive,
    consumableDeny, gateItemArms, equippedItemDeny, equippedFitExists,
    itemClassWeapon, itemClassArmor, dmgClassRanged,
    attrEx2AutoRepeat, attrEx3RequiresOffhandWeapon,
    focusDeny, gateReagentTail, ignoreItemRequirements,
    createItemDeny, effectAt, zeroEffect, effectCreateItem,
    enchantDeny, hasEffect, effectEnchantItem, effectEnchantItemTemporary,
    disenchantDeny, effectDisenchant,
    ammoDeny, effectWeaponDamage, effectWeaponDamageNoschool,
    failedRequiresSpellFocus, fxCaster, fxSpell, fxVictim, fxOpts]

/-- GAT-16c pin: a different focus id does not satisfy
the arm. -/
theorem gateReagents_focus_wrong_id_pin :
    gateReagents []
      { fxCaster with
        focusGos :=
          [{ focusId := 2, maxDist := 10, dist := 0,
             spawned := true, isFocusType := true }] }
      { fxSpell with requiresSpellFocus := 1 }
      (.unit 2) fxVictim
      fxOpts
      = some failedRequiresSpellFocus := by decide

/-- GAT-16c pin: the range bound is strict — a GO at
exactly its own `dist` fails. -/
theorem gateReagents_focus_far_pin :
    gateReagents []
      { fxCaster with
        focusGos :=
          [{ focusId := 1, maxDist := 10, dist := 10,
             spawned := true, isFocusType := true }] }
      { fxSpell with requiresSpellFocus := 1 }
      (.unit 2) fxVictim
      fxOpts
      = some failedRequiresSpellFocus := by
  norm_num [gateReagents, hasBit, attrPassiveBit, attrPassive,
    consumableDeny, gateItemArms, equippedItemDeny, equippedFitExists,
    itemClassWeapon, itemClassArmor, dmgClassRanged,
    attrEx2AutoRepeat, attrEx3RequiresOffhandWeapon,
    focusDeny, gateReagentTail, ignoreItemRequirements,
    createItemDeny, effectAt, zeroEffect, effectCreateItem,
    enchantDeny, hasEffect, effectEnchantItem, effectEnchantItemTemporary,
    disenchantDeny, effectDisenchant,
    ammoDeny, effectWeaponDamage, effectWeaponDamageNoschool,
    failedRequiresSpellFocus, fxCaster, fxSpell, fxVictim, fxOpts]

/-- GAT-16c pin: a despawned matching GO does not satisfy
the arm. -/
theorem gateReagents_focus_despawned_pin :
    gateReagents []
      { fxCaster with
        focusGos :=
          [{ focusId := 1, maxDist := 10, dist := 0,
             spawned := false, isFocusType := true }] }
      { fxSpell with requiresSpellFocus := 1 }
      (.unit 2) fxVictim
      fxOpts
      = some failedRequiresSpellFocus := by decide

/-- GAT-16c pin: a non-focus-type GO does not satisfy the
arm, even with a matching id in range. -/
theorem gateReagents_focus_wrong_type_pin :
    gateReagents []
      { fxCaster with
        focusGos :=
          [{ focusId := 1, maxDist := 10, dist := 0,
             spawned := true, isFocusType := false }] }
      { fxSpell with requiresSpellFocus := 1 }
      (.unit 2) fxVictim
      fxOpts
      = some failedRequiresSpellFocus := by decide

/-- GAT-16c pin (JEF-582 arm 2): a GO past the GO's own
`dist` but inside the radii-widened band passes — center
distance 110 clears 100 + 10 + 10. RED vs the old
center-only check. -/
theorem gateReagents_focus_radii_allow_pin :
    gateReagents []
      { fxCaster with
        focusGos :=
          [{ focusId := 1, maxDist := 100, dist := 110,
             casterRadius := 10, goRadius := 10,
             spawned := true, isFocusType := true }] }
      { fxSpell with requiresSpellFocus := 1 }
      (.unit 2) fxVictim
      fxOpts
      = none := by
  norm_num [gateReagents, hasBit, attrPassiveBit, attrPassive,
    consumableDeny, gateItemArms, equippedItemDeny, equippedFitExists,
    itemClassWeapon, itemClassArmor, dmgClassRanged,
    attrEx2AutoRepeat, attrEx3RequiresOffhandWeapon,
    focusDeny, gateReagentTail, ignoreItemRequirements,
    createItemDeny, effectAt, zeroEffect, effectCreateItem,
    enchantDeny, hasEffect, effectEnchantItem, effectEnchantItemTemporary,
    disenchantDeny, effectDisenchant,
    ammoDeny, effectWeaponDamage, effectWeaponDamageNoschool,
    failedRequiresSpellFocus, fxCaster, fxSpell, fxVictim, fxOpts]

/-- GAT-16c pin (JEF-582 arm 2): just inside the
radii-sum boundary passes — 119 clears 100 + 10 + 10.
RED vs the old center-only check. -/
theorem gateReagents_focus_radii_boundary_allow_pin :
    gateReagents []
      { fxCaster with
        focusGos :=
          [{ focusId := 1, maxDist := 100, dist := 119,
             casterRadius := 10, goRadius := 10,
             spawned := true, isFocusType := true }] }
      { fxSpell with requiresSpellFocus := 1 }
      (.unit 2) fxVictim
      fxOpts
      = none := by
  norm_num [gateReagents, hasBit, attrPassiveBit, attrPassive,
    consumableDeny, gateItemArms, equippedItemDeny, equippedFitExists,
    itemClassWeapon, itemClassArmor, dmgClassRanged,
    attrEx2AutoRepeat, attrEx3RequiresOffhandWeapon,
    focusDeny, gateReagentTail, ignoreItemRequirements,
    createItemDeny, effectAt, zeroEffect, effectCreateItem,
    enchantDeny, hasEffect, effectEnchantItem, effectEnchantItemTemporary,
    disenchantDeny, effectDisenchant,
    ammoDeny, effectWeaponDamage, effectWeaponDamageNoschool,
    failedRequiresSpellFocus, fxCaster, fxSpell, fxVictim, fxOpts]

/-- GAT-16c pin (JEF-582 arm 2): the radii-sum boundary
is strict — center distance exactly 100 + 10 + 10 fails.
Green on both the old and the new check. -/
theorem gateReagents_focus_radii_boundary_deny_pin :
    gateReagents []
      { fxCaster with
        focusGos :=
          [{ focusId := 1, maxDist := 100, dist := 120,
             casterRadius := 10, goRadius := 10,
             spawned := true, isFocusType := true }] }
      { fxSpell with requiresSpellFocus := 1 }
      (.unit 2) fxVictim
      fxOpts
      = some failedRequiresSpellFocus := by
  norm_num [gateReagents, hasBit, attrPassiveBit, attrPassive,
    consumableDeny, gateItemArms, equippedItemDeny, equippedFitExists,
    itemClassWeapon, itemClassArmor, dmgClassRanged,
    attrEx2AutoRepeat, attrEx3RequiresOffhandWeapon,
    focusDeny, gateReagentTail, ignoreItemRequirements,
    createItemDeny, effectAt, zeroEffect, effectCreateItem,
    enchantDeny, hasEffect, effectEnchantItem, effectEnchantItemTemporary,
    disenchantDeny, effectDisenchant,
    ammoDeny, effectWeaponDamage, effectWeaponDamageNoschool,
    failedRequiresSpellFocus, fxCaster, fxSpell, fxVictim, fxOpts]

/-- Create-item spell fixture: slot-0 create effect,
unit-caster A, non-caster B, staged created entry. -/
def fxCreateEffect : EffectInfo where
  effect := effectCreateItem
  implicitTargetA := 1
  implicitTargetB := 0
  positive := true
  itemType := 91807

/-- GAT-16d pin: a slot-0 non-triggered create with a full
staged bag fails silent `DONT_REPORT`. -/
theorem gateReagents_create_full_pin :
    gateReagents []
      { fxCaster with bagFitsCreate := false }
      { fxSpell with effects := [fxCreateEffect] }
      .selfCast fxVictim
      fxOpts
      = some excGate7FailedDontReport := by decide

/-- GAT-16d pin: the same create with space passes the
arm. -/
theorem gateReagents_create_space_pin :
    gateReagents []
      fxCaster
      { fxSpell with effects := [fxCreateEffect] }
      .selfCast fxVictim
      fxOpts
      = none := by decide

/-- GAT-16d pin: a triggered create skips the arm
silently, even with a full staged bag. -/
theorem gateReagents_create_triggered_pin :
    gateReagents []
      { fxCaster with bagFitsCreate := false }
      { fxSpell with effects := [fxCreateEffect] }
      .selfCast fxVictim
      { fxOpts with triggered := true }
      = none := by decide

/-- GAT-16d pin: a create aimed at an explicit non-player
unit fails `BAD_TARGETS`. -/
theorem gateReagents_create_nonplayer_pin :
    gateReagents []
      fxCaster
      { fxSpell with effects := [fxCreateEffect] }
      (.unit 2) fxVictim
      fxOpts
      = some failedBadTargets := by decide

/-- GAT-16d pin: a caster-aimed (`B` = unit-caster) create
on a self cast reads the player caster — full bag fails
silent. -/
theorem gateReagents_create_casteraimed_pin :
    gateReagents []
      { fxCaster with bagFitsCreate := false }
      { fxSpell with
        effects := [{ fxCreateEffect with
          implicitTargetB := tgtUnitCaster }] }
      .selfCast fxVictim
      fxOpts
      = some excGate7FailedDontReport := by decide

/-- GAT-16d pin: a create effect past slot 0 never arms —
slot 0 reads a different effect. -/
theorem gateReagents_create_idx1_pin :
    gateReagents []
      { fxCaster with bagFitsCreate := false }
      { fxSpell with effects := [fxRankEffect, fxCreateEffect] }
      .selfCast fxVictim
      fxOpts
      = none := by decide

/-- GAT-16d pin: a dest target carries no unit and skips
the arm, even with a full staged bag. -/
theorem gateReagents_create_dest_skip_pin :
    gateReagents []
      { fxCaster with bagFitsCreate := false }
      { fxSpell with effects := [fxCreateEffect] }
      (.dest 0 0 0) fxVictim
      fxOpts
      = none := by decide

/-- GAT-16d pin: a create for another player reads the
staged victim — full staged bag fails silent. -/
theorem gateReagents_create_unit_player_full_pin :
    gateReagents []
      { fxCaster with bagFitsCreate := false }
      { fxSpell with effects := [fxCreateEffect] }
      (.unit 2) { fxVictim with isPlayer := true }
      fxOpts
      = some excGate7FailedDontReport := by decide

/-! ## P-GAT-11 combo points -/

/-- Combo spell fixture: enemy effect, finishing-move bit. -/
def fxComboSpell : SpellInfo :=
  { fxUnitSpell with attributesEx := 0x0010_0000 }

/-- P-GAT-11: non-player casters skip the combo gate. -/
theorem gateCombo_of_not_player_pin :
    gateCombo { fxCaster with isPlayerGuid := false }
      fxComboSpell (.unit 3) fxOpts = none := by decide

/-- P-GAT-11: spells without the combo mask skip. -/
theorem gateCombo_of_no_need_pin :
    gateCombo fxCaster fxUnitSpell (.unit 3) fxOpts
      = none := by decide

/-- P-GAT-11: non-explicit first targets skip (effect 0 only). -/
theorem gateCombo_of_nonexplicit_pin :
    gateCombo fxCaster
      { fxComboSpell with
        effects := [{ fxEnemyEffect with
          implicitTargetA := 1 }] } (.unit 3) fxOpts
      = none := by decide

/-- EXC-GAT-5 CLOSED (410-GAT-5): a wrong combo victim
fails for non-triggered casts: `NO_COMBO_POINTS`
off-warrior (golden combo:2/4 shape). -/
theorem gateCombo_wrong_victim_pin :
    gateCombo fxCaster fxComboSpell (.unit 3) fxOpts
      = some failedNoComboPoints := by decide

/-- EXC-GAT-5 CLOSED (410-GAT-5): a triggered finisher
off the combo target skips the gate (golden combo:10 /
id95 shape, probe 410-GAT-5). -/
theorem gateCombo_of_triggered_pin :
    gateCombo fxCaster fxComboSpell (.unit 3)
      { fxOpts with triggered := true } = none := by decide

/-- EXC-GAT-5 CLOSED (410-GAT-5): the guard is
`!triggered` ONLY, so a non-triggered by-aura cast
still runs the gate (C++ checks `m_IsTriggeredSpell`
alone). Model-only pin: no golden stages by-aura +
combo. -/
theorem gateCombo_byaura_still_denies_pin :
    gateCombo fxCaster fxComboSpell (.unit 3)
      { fxOpts with triggeredByAura := true }
      = some failedNoComboPoints := by decide

/-- P-GAT-11: warriors get `BAD_TARGETS` on the same miss. -/
theorem gateCombo_warrior_pin :
    gateCombo { fxCaster with classId := 1 } fxComboSpell
      (.unit 3) fxOpts = some failedBadTargets := by decide

/-- P-GAT-11: the combo victim with a live window passes. -/
theorem gateCombo_right_victim_pin :
    gateCombo fxCaster fxComboSpell (.unit 2) fxOpts
      = none := by decide

/-- EXC-GAT-6 CLOSED (410-GAT-6): a warrior on his
combo victim with NO reactive mark passes — the raw
mark alone enables the finisher (probe 410-GAT-6
gate shape). -/
theorem gateCombo_warrior_raw_mark_pin :
    gateCombo { fxCaster with classId := 1 } fxComboSpell
      (.unit 2) fxOpts = none := by decide

/-- EXC-GAT-6 CLOSED (410-GAT-6): the reactive inputs
are unread — a mismatched mark (golden combo:7 /
id92) and a stale-deadline mark (golden combo:8 /
id93) both pass on the combo victim. -/
theorem gateCombo_warrior_mark_ignored_pin :
    gateCombo
        { fxCaster with
          classId := 1, reactiveVictim := some 3,
          reactiveDeadline := 100 } fxComboSpell
        (.unit 2) fxOpts = none
      ∧ gateCombo
          { fxCaster with
            classId := 1, reactiveVictim := some 2,
            reactiveDeadline := 0 } fxComboSpell
          (.unit 2) fxOpts = none := by
  decide

/-! ## P-GAT-12 aura-state 20% -/

/-- Below-20% is the exact strict integer test. -/
theorem below20Pct_iff (v : UnitTargetInfo) :
    below20Pct v = true
      ↔ (0 < v.maxHealth ∧ v.health * 5 < v.maxHealth) := by
  simp [below20Pct]

/-- Below-20% boundary pins: 19/100 in, 20/100 out, 0-max out
(flag substrate: alive-and-below). -/
theorem below20Pct_pins :
    below20Pct { fxVictim with health := 19 } = true
      ∧ below20Pct { fxVictim with health := 20 } = false
      ∧ below20Pct
          { fxVictim with health := 0, maxHealth := 0 } = false
      ∧ below20Pct fxVictim = false := by decide

/-- P-GAT-12: spells without the aura-state skip. -/
theorem gateAuraState20_of_other_state_pin :
    gateAuraState20 fxSpell .selfCast fxVictim = none := by decide

/-- P-GAT-12 (EXC-GAT-7 CLOSED): the maintained flag
decides — an alive unit victim at 19% passes. -/
theorem gateAuraState20_below_pin :
    gateAuraState20 { fxSpell with targetAuraState := 2 }
      (.unit 2) { fxVictim with health := 19 } = none := by decide

/-- P-GAT-12: an alive unit victim at 20% fails `BAD_TARGETS`. -/
theorem gateAuraState20_at_pin :
    gateAuraState20 { fxSpell with targetAuraState := 2 }
      (.unit 2) { fxVictim with health := 20 }
      = some failedBadTargets := by decide

/-- P-GAT-12: non-unit targets fail `BAD_IMPLICIT_TARGETS`. -/
theorem gateAuraState20_nonunit_pin :
    gateAuraState20 { fxSpell with targetAuraState := 2 }
      .selfCast fxVictim = some failedBadImplicitTargets := by
  decide

/-- P-GAT-12 (EXC-GAT-7 CLOSED): a dead victim fails
`BAD_TARGETS` — death clears the flag (`Unit.cpp:7463`),
so below-threshold health never passes. -/
theorem gateAuraState20_dead_pin :
    gateAuraState20 { fxSpell with targetAuraState := 2 }
      (.unit 2) { fxVictim with alive := false, health := 0 }
      = some failedBadTargets := by decide

/-- P-GAT-12 (EXC-GAT-7 CLOSED): a dead victim at 19%
fails `BAD_TARGETS` — the alive gate in the flag, not
the health value, decides. -/
theorem gateAuraState20_dead_below_pin :
    gateAuraState20 { fxSpell with targetAuraState := 2 }
      (.unit 2) { fxVictim with alive := false, health := 19 }
      = some failedBadTargets := by decide

/-! ## P-GAT-13 behind-only -/

/-- A creature meleeing the caster faces it (not behind). -/
theorem isBehind_facing_pin :
    isBehind 1 { fxVictim with meleeVictim := some 1 }
      = false := by decide

/-- Casting victims do not count as facing; arc decides. -/
theorem isBehind_casting_pin :
    isBehind 1
      { fxVictim with
        meleeVictim := some 1, casting := true } = false := by
  decide

/-- Out of arc with no facing rule is behind. -/
theorem isBehind_arc_pin :
    isBehind 1 { fxVictim with inArcCaster := false } = true := by
  decide

/-- Incapacitation drops the facing rule; arc decides. -/
theorem isBehind_incapacitated_pin :
    isBehind 1
      { fxVictim with
        meleeVictim := some 1, flags := 0x0004_0000,
        inArcCaster := false } = true := by decide

/-- P-GAT-13: non-behind spells skip. -/
theorem gateBehind_of_not_behind (c : CasterInfo)
    (s : SpellInfo) (t : CastTarget) (v : UnitTargetInfo)
    (h : isFromBehindOnly s = false) :
    gateBehind c s t v = none := by
  simp [gateBehind, h]

/-- Behind-only spell fixture (custom flag arm). -/
def fxBehindSpell : SpellInfo :=
  { fxSpell with custom := 0x040 }

/-- P-GAT-13 pin: behind the victim passes. -/
theorem gateBehind_behind_pin :
    gateBehind fxCaster fxBehindSpell (.unit 2)
      { fxVictim with inArcCaster := false } = none := by decide

/-- P-GAT-13 pin: in front fails `NOT_BEHIND`. -/
theorem gateBehind_front_pin :
    gateBehind fxCaster fxBehindSpell (.unit 2) fxVictim
      = some failedNotBehind := by decide

/-- P-GAT-13 pin: non-unit targets pass silently. -/
theorem gateBehind_nonunit_pin :
    gateBehind fxCaster fxBehindSpell .selfCast fxVictim
      = none := by decide

/-! ## P-GAT-15 spell-loot arms -/

/-- Skinning requirement: low-skill and high-skill formulas. -/
theorem skinningRequired_pins :
    skinningRequired 50 20 = 100 ∧ skinningRequired 150 20 = 100
      ∧ skinningRequired 50 5 = -50
      ∧ skinningRequired 100 10 = 50 := by decide

/-- Orange attempt fails exactly when the clamped
requirement beats the roll (ties pass). -/
theorem skinningTryAgainFails_pins :
    skinningTryAgainFails 10 5 = true
      ∧ skinningTryAgainFails 10 10 = false
      ∧ skinningTryAgainFails (-5) (-1) = true
      ∧ skinningTryAgainFails (-5) 0 = false := by decide

/-- Skinnable-flag victim fixture. -/
def fxSkinVictim : UnitTargetInfo :=
  { fxVictim with flags := 0x0400_0000 }

/-- Skinning: non-player casters fail `BAD_TARGETS`. -/
theorem skinningCastError_not_player_pin :
    skinningCastError fxCtx
      { fxCaster with isPlayerGuid := false } fxSkinVictim false
      = some failedBadTargets := by decide

/-- Skinning: no skinnable flag fails `UNSKINNABLE`. -/
theorem skinningCastError_unskinnable_pin :
    skinningCastError fxCtx fxCaster fxVictim false
      = some failedTargetUnskinnable := by decide

/-- Skinning: not skinnable-by fails `TARGET_NOT_LOOTED`. -/
theorem skinningCastError_not_by_pin :
    skinningCastError { fxCtx with skinIsSkinnableBy := false }
      fxCaster fxSkinVictim false
      = some failedTargetNotLooted := by decide

/-- Skinning: short skill fails `LOW_CASTLEVEL`. -/
theorem skinningCastError_low_skill_pin :
    skinningCastError { fxCtx with skinningSkill := 50 }
      fxCaster { fxSkinVictim with level := 20 } false
      = some failedLowCastlevel := by decide

/-- Skinning: unlooted non-critter body fails `NOT_LOOTED`. -/
theorem skinningCastError_unlooted_pin :
    skinningCastError
      { fxCtx with
        skinningSkill := 300, maxSkill := 300,
        skinLooted := false } fxCaster fxSkinVictim false
      = some failedTargetNotLooted := by decide

/-- Skinning: critters bypass the looted test. -/
theorem skinningCastError_critter_pin :
    skinningCastError
      { fxCtx with
        skinningSkill := 300, maxSkill := 300,
        skinLooted := false } fxCaster
      { fxSkinVictim with creatureType := 8 } false
      = none := by decide

/-- Skinning: a lost orange roll fails `TRY_AGAIN`. -/
theorem skinningCastError_try_again_pin :
    skinningCastError
      { fxCtx with
        skinningSkill := 100, maxSkill := 200,
        skinTryAgainRoll := 10 } fxCaster fxSkinVictim false
      = some failedTryAgain := by decide

/-- Skinning: a won orange roll passes. -/
theorem skinningCastError_pass_pin :
    skinningCastError
      { fxCtx with
        skinningSkill := 100, maxSkill := 200,
        skinTryAgainRoll := 60 } fxCaster fxSkinVictim false
      = none := by decide

/-- Pickpocket: baseline victim passes. -/
theorem pickpocketCastError_pass_pin :
    pickpocketCastError fxCtx = none := by decide

/-- Pickpocket: no creature record fails `BAD_TARGETS`. -/
theorem pickpocketCastError_no_creature_pin :
    pickpocketCastError { fxCtx with pickCreatureExists := false }
      = some failedBadTargets := by decide

/-- Pickpocket: player-owned pets fail `BAD_TARGETS`. -/
theorem pickpocketCastError_owned_pin :
    pickpocketCastError
      { fxCtx with pickVictimPlayerOwnedPet := true }
      = some failedBadTargets := by decide

/-- Pickpocket: pocketless types fail `NO_POCKETS`. -/
theorem pickpocketCastError_no_pockets_pin :
    pickpocketCastError
      { fxCtx with pickLootId := 0, pickCreatureType := 1 }
      = some failedTargetNoPockets := by decide

/-- Pickpocket: humanoids and undead always have pockets. -/
theorem pickpocketCastError_types_pin :
    pickpocketCastError
        { fxCtx with pickLootId := 0, pickCreatureType := 7 }
        = none
      ∧ pickpocketCastError
          { fxCtx with pickLootId := 0, pickCreatureType := 6 }
          = none := by decide

/-- Insignia spell fixture (skin-player-corpse effect). -/
def fxInsigniaSpell : SpellInfo :=
  { fxSpell with
    effects := [{ fxEnemyEffect with effect := 116 }] }

/-- Pickpocket spell fixture. -/
def fxPickSpell : SpellInfo :=
  { fxSpell with
    effects := [{ fxEnemyEffect with effect := 71 }] }

/-- Skinning spell fixture. -/
def fxSkinSpell : SpellInfo :=
  { fxSpell with
    effects := [{ fxEnemyEffect with effect := 95 }] }

/-- Insignia: no corpse-skin effect falls through. -/
theorem checkInsigniaTarget_fallthrough_pin :
    checkInsigniaTarget fxSpell (.unit 2) = .fallthrough := by
  decide

/-- EXC-GAT-26 (named at `checkInsigniaTarget`): any unit
target starts the cast, skipping every generic gate. -/
theorem checkInsigniaTarget_started_pin :
    checkInsigniaTarget fxInsigniaSpell (.unit 2)
      = .started := by decide

/-- Insignia: non-unit targets fail `BAD_TARGETS`. -/
theorem checkInsigniaTarget_nonunit_pin :
    checkInsigniaTarget fxInsigniaSpell .selfCast
      = .failed failedBadTargets := by decide

/-- Pickpocket branch: passing victims fall through. -/
theorem checkPickpocketTarget_fallthrough_pin :
    checkPickpocketTarget fxCtx fxPickSpell (.unit 2)
      = .fallthrough := by decide

/-- Pickpocket branch: failing victims fail here. -/
theorem checkPickpocketTarget_failed_pin :
    checkPickpocketTarget
      { fxCtx with pickCreatureExists := false } fxPickSpell
      (.unit 2) = .failed failedBadTargets := by decide

/-- Pickpocket branch: non-unit targets fail `BAD_TARGETS`. -/
theorem checkPickpocketTarget_nonunit_pin :
    checkPickpocketTarget fxCtx fxPickSpell .selfCast
      = .failed failedBadTargets := by decide

/-- Skinning branch: non-skinning spells fall through. -/
theorem checkSkinningTarget_na_pin :
    checkSkinningTarget fxCtx fxCaster fxSpell (.unit 2)
      fxSkinVictim false = .fallthrough := by decide

/-- Skinning branch: unpositioned victims fail `BAD_TARGETS`. -/
theorem checkSkinningTarget_unpositioned_pin :
    checkSkinningTarget fxCtx fxCaster fxSkinSpell (.unit 2)
      { fxSkinVictim with positioned := false } false
      = .failed failedBadTargets := by decide

/-- EXC-GAT-25 CLOSED (named at `checkSkinningTarget`):
the corrected range arm fails `OUT_OF_RANGE` on the
planted vote. -/
theorem checkSkinningTarget_range_pin :
    checkSkinningTarget { fxCtx with skinDistExceeds := true }
      fxCaster fxSkinSpell (.unit 2) fxSkinVictim false
      = .failed failedOutOfRange := by decide

/-- Skinning branch: a passing victim starts outright. -/
theorem checkSkinningTarget_started_pin :
    checkSkinningTarget
      { fxCtx with skinningSkill := 100, maxSkill := 100 }
      fxCaster fxSkinSpell (.unit 2) fxSkinVictim false
      = .started := by decide

/-- Skinning branch: non-unit targets fail `BAD_TARGETS`. -/
theorem checkSkinningTarget_nonunit_pin :
    checkSkinningTarget fxCtx fxCaster fxSkinSpell .selfCast
      fxSkinVictim false
      = .failed failedBadTargets := by decide

/-- EXC-GAT-17 CLOSED (named at `checkSkinningTarget`):
a death-only skinning shape on a living victim fails
`TARGET_NOT_DEAD` (`:5593` ahead of the loot arm;
mirrors the restaged 17c probe). -/
theorem checkSkinningTarget_deathOnly_live_pin :
    checkSkinningTarget fxCtx fxCaster
      { fxSkinSpell with targets := 0x402 } (.unit 2)
      fxSkinVictim false = .failed failedTargetNotDead := by
  decide

/-- EXC-GAT-17 CLOSED: the triggered death-only skinning
shape fails `BAD_TARGETS` (`:5706`). -/
theorem checkSkinningTarget_deathOnly_triggered_live_pin :
    checkSkinningTarget fxCtx fxCaster
      { fxSkinSpell with attributesEx3 := 0x1000 } (.unit 2)
      fxSkinVictim true = .failed failedBadTargets := by
  decide

/-- P-GAT-15 precedence: insignia beats pickpocket failure. -/
theorem checkSpellLootTarget_insignia_first_pin :
    checkSpellLootTarget
      { fxCtx with pickCreatureExists := false } fxCaster
      { fxSpell with
        effects := [{ fxEnemyEffect with effect := 116 },
          { fxEnemyEffect with effect := 71 }] }
      (.unit 2) fxVictim false = .started := by decide

/-- P-GAT-15 precedence: pickpocket pass falls to skinning,
which falls through without its effect. -/
theorem checkSpellLootTarget_fallthrough_pin :
    checkSpellLootTarget fxCtx fxCaster fxPickSpell (.unit 2)
      fxVictim false = .fallthrough := by decide

/-! ## P-GAT-16 resurrect corpse arm -/

/-- Resurrect spell fixture. -/
def fxResSpell : SpellInfo :=
  { fxSpell with
    effects := [{ fxEnemyEffect with effect := 18 }] }

/-- P-GAT-16: no resurrect effect, arm does not apply. -/
theorem gateResurrectCorpse_na_pin :
    gateResurrectCorpse fxCtx fxSpell (.corpse 9) = none := by
  decide

/-- P-GAT-16: missing corpse fails `BAD_TARGETS`. -/
theorem gateResurrectCorpse_missing_pin :
    gateResurrectCorpse fxCtx fxResSpell (.corpse 9)
      = some (some failedBadTargets) := by decide

/-- EXC-GAT-25 CLOSED (named at `gateResurrectCorpse`):
the deleted range arm's planted votes are ignored — a
present corpse under clear LOS passes. -/
theorem gateResurrectCorpse_range_ignored_pin :
    gateResurrectCorpse
      { fxCtx with
        corpseExists := true, corpseRangePositive := true,
        corpseDistExceeds := true } fxResSpell (.corpse 9)
      = some none := by decide

/-- P-GAT-16: blocked LOS fails `LINE_OF_SIGHT`. -/
theorem gateResurrectCorpse_los_pin :
    gateResurrectCorpse
      { fxCtx with
        corpseExists := true, corpseLosClear := false }
      fxResSpell (.corpse 9)
      = some (some failedLineOfSight) := by decide

/-- P-GAT-16: clear corpse passes the arm (`some none`). -/
theorem gateResurrectCorpse_pass_pin :
    gateResurrectCorpse { fxCtx with corpseExists := true }
      fxResSpell (.corpse 9) = some none := by decide

/-- P-GAT-16: unit targets keep the generic arms. -/
theorem gateResurrectCorpse_unit_pin :
    gateResurrectCorpse fxCtx fxResSpell (.unit 2) = none := by
  decide

/-! ## P-GAT-17 pet presence -/

/-- Pet-target spell fixture (`UNIT_CASTER_PET` mode). -/
def fxPetSpell : SpellInfo :=
  { fxSpell with
    effects := [{ fxEnemyEffect with implicitTargetA := 5 }] }

/-- P-GAT-17: non-pet spells skip. -/
theorem gatePetTarget_skip_pin :
    gatePetTarget fxCtx fxSpell fxOpts = none := by decide

/-- EXC-GAT-27 (named at `gatePetTarget`): no pet fails
`NO_PET`; no charm fallback input exists to consult. -/
theorem gatePetTarget_no_pet_pin :
    gatePetTarget fxCtx fxPetSpell fxOpts
      = some failedNoPet := by decide

/-- P-GAT-17: aura-triggered no-pet is `DONT_REPORT` here
(the one arm where Rust does send it). -/
theorem gatePetTarget_no_pet_aura_pin :
    gatePetTarget fxCtx fxPetSpell
      { fxOpts with triggeredByAura := true }
      = some excGate7FailedDontReport := by decide

/-- P-GAT-17: a dead pet fails `TARGETS_DEAD`. -/
theorem gatePetTarget_dead_pin :
    gatePetTarget { fxCtx with pet := some 7 } fxPetSpell fxOpts
      = some failedTargetsDead := by decide

/-- P-GAT-17: blocked pet LOS fails `LINE_OF_SIGHT`. -/
theorem gatePetTarget_los_pin :
    gatePetTarget
      { fxCtx with
        pet := some 7, petAlive := true, petLosClear := false }
      fxPetSpell fxOpts = some failedLineOfSight := by decide

/-- P-GAT-17: a live pet in LOS passes. -/
theorem gatePetTarget_pass_pin :
    gatePetTarget
      { fxCtx with pet := some 7, petAlive := true } fxPetSpell
      fxOpts = none := by decide

/-! ## P-GAT-14 mode dispatch census -/

/-- Effect-free spells read the caster mode. -/
theorem spellMode_empty_pin : spellMode fxSpell = 1 := by decide

/-- The first live effect supplies the mode (zero slots skip). -/
theorem spellMode_first_live_pin :
    spellMode
      { fxSpell with effects := [zeroEffect, fxEnemyEffect] }
      = 6 := by decide

/-- All-NONE effect lists read the caster mode. -/
theorem spellMode_all_none_pin :
    spellMode { fxSpell with effects := [zeroEffect] } = 1 := by
  decide

/-- EXC-GAT-34 (named at `spellMode`, CLOSED by the
per-effect dispatch): the collapse still reads 1 for a
caster-mode first effect — but the dispatch (`dispatchMode`)
no longer hides the later unit-mode effect from a
non-caster unit target. -/
theorem spellMode_collapse_pin :
    spellMode
      { fxSpell with
        effects := [{ fxEnemyEffect with implicitTargetA := 1 },
          fxEnemyEffect] } = 1 := by decide

/-- EXC-GAT-34 CLOSED: the first live explicit-unit mode is
found past a caster-mode effect 0. -/
theorem firstExplicitMode_collapse_pin :
    firstExplicitMode
      { fxSpell with
        effects := [{ fxEnemyEffect with implicitTargetA := 1 },
          fxEnemyEffect] } = some 6 := by decide

/-- Effect-free spells carry no explicit mode. -/
theorem firstExplicitMode_none_pin :
    firstExplicitMode fxSpell = none := by decide

/-- EXC-GAT-34 CLOSED: a non-caster unit target takes the
first explicit-unit mode, not the collapse. -/
theorem dispatchMode_collapse_unit_pin :
    dispatchMode
      { fxSpell with
        effects := [{ fxEnemyEffect with implicitTargetA := 1 },
          fxEnemyEffect] }
      fxCaster (.unit 2) = 6 := by decide

/-- A self unit target keeps the collapse (C++
`non_caster_target` skip, `:5611`). -/
theorem dispatchMode_collapse_self_pin :
    dispatchMode
      { fxSpell with
        effects := [{ fxEnemyEffect with implicitTargetA := 1 },
          fxEnemyEffect] }
      fxCaster (.unit 1) = 1 := by decide

/-- Non-unit targets keep the collapse. -/
theorem dispatchMode_collapse_nonunit_pin :
    dispatchMode
      { fxSpell with
        effects := [{ fxEnemyEffect with implicitTargetA := 1 },
          fxEnemyEffect] }
      fxCaster .selfCast = 1 := by decide

/-- EXC-GAT-34 CLOSED, golden `modes:0` shape: the collapse
spell at a friendly unit victim denies `BAD_TARGETS` (the
explicit-negative vote fires where the collapse allowed). -/
theorem checkTarget_collapse_friendly_pin :
    checkTarget fxCtx fxCaster
      { fxSpell with
        effects := [{ fxEnemyEffect with implicitTargetA := 1 },
          fxEnemyEffect] } (.unit 2)
      { fxVictim with isPlayer := true } fxOpts false
      = some failedBadTargets := by decide

/-- EXC-GAT-34 CLOSED, golden `modes:1` shape: the collapse
spell at a hostile in-range unit victim allows. -/
theorem checkTarget_collapse_hostile_pin :
    checkTarget fxCtx fxCaster
      { fxSpell with
        effects := [{ fxEnemyEffect with implicitTargetA := 1 },
          fxEnemyEffect] } (.unit 2)
      fxVictim fxOpts false = none := by decide

/-- EXC-GAT-34 named residual: an enemy-first mixed spell
allows at a hostile victim — votes read the routed (first
explicit) mode, so a later friendly effect casts no vote
(C++ `:5726-5748` votes every effect; no staged shape
distinguishes, U-GAT-2 owns the real-spell scan). -/
theorem checkExplicitUnit_mixed_first_mode_pin :
    checkExplicitUnit fxCtx fxCaster
      { fxSpell with
        effects := [fxEnemyEffect,
          { fxEnemyEffect with implicitTargetA := 21 }] }
      (.unit 2) fxVictim fxOpts 6 false
      = none := by decide

/-- Dispatch census: 33 caster modes (35 rides the
explicit arm, EXC-GAT-20 CLOSED). -/
theorem casterModes_length : casterModes.length = 33 := rfl

/-- Dispatch census: 9 destination modes. -/
theorem destModes_length : destModes.length = 9 := rfl

/-- Dispatch census: 9 explicit-unit modes (35 joins,
EXC-GAT-20 CLOSED). -/
theorem explicitUnitModes_length :
    explicitUnitModes.length = 9 := rfl

/-- Dispatch census sums to 51 listed modes. -/
theorem mode_counts_sum :
    casterModes.length + destModes.length
      + explicitUnitModes.length = 51 := rfl

/-- No dispatch list repeats a mode. -/
theorem mode_lists_nodup :
    casterModes.Nodup ∧ destModes.Nodup
      ∧ explicitUnitModes.Nodup := by decide

/-- Dispatch membership is list membership. -/
theorem inModes_iff_mem (l : List Nat) (m : Nat) :
    inModes l m = true ↔ m ∈ l := by
  simp [inModes, List.any_eq_true]

/-- The three dispatch lists are pairwise disjoint. -/
theorem mode_lists_disjoint :
    (∀ m ∈ casterModes, m ∉ destModes)
      ∧ (∀ m ∈ casterModes, m ∉ explicitUnitModes)
      ∧ (∀ m ∈ destModes, m ∉ explicitUnitModes) := by decide

/-- Script-near modes are exactly 40 and 46. -/
theorem isScriptNearMode_iff (m : Nat) :
    isScriptNearMode m = true
      ↔ (m = tgtLocationScriptNearCaster
        ∨ m = tgtGameobjectScriptNearCaster) := by
  simp [isScriptNearMode]

/-- Script-near modes sit in no dispatch list. -/
theorem scriptNear_not_listed :
    inModes casterModes 46 = false
      ∧ inModes casterModes 40 = false
      ∧ inModes destModes 46 = false
      ∧ inModes explicitUnitModes 46 = false
      ∧ inModes explicitUnitModes 40 = false := by decide

/-- Dispatch totality: every mode lands in exactly the arm
`checkTarget` tests in order — caster, dest, script-near,
explicit, or the `failedUnknown` fallthrough. -/
theorem mode_total (m : Nat) :
    inModes casterModes m = true
      ∨ inModes destModes m = true
      ∨ isScriptNearMode m = true
      ∨ inModes explicitUnitModes m = true
      ∨ (inModes casterModes m = false
        ∧ inModes destModes m = false
        ∧ isScriptNearMode m = false
        ∧ inModes explicitUnitModes m = false) := by
  cases h1 : inModes casterModes m <;>
    cases h2 : inModes destModes m <;>
    cases h3 : isScriptNearMode m <;>
    cases h4 : inModes explicitUnitModes m <;> simp_all

/-! ## P-GAT-18 destination arm -/

/-- P-GAT-18: non-destination targets skip. -/
theorem gateDest_non_dest_pin :
    gateDest fxCtx fxCaster fxSpell .selfCast fxOpts = none := by decide

/-- P-GAT-18: out-of-range destinations fail `OUT_OF_RANGE`. -/
theorem gateDest_range_pin :
    gateDest { fxCtx with destDistExceeds := true } fxCaster
      fxSpell (.dest 0 0 0) fxOpts = some failedOutOfRange := by decide

/-- P-GAT-18: player destination LOS fails `LINE_OF_SIGHT`. -/
theorem gateDestLos_pin :
    gateDestLos { fxCtx with destLosClear := false } fxCaster
      fxSpell (.dest 0 0 0) = some failedLineOfSight := by decide

/-- P-GAT-18: the LOS arm is player-only —
creature casters pass blocked destinations. -/
theorem gateDestLos_creature_pin :
    gateDestLos { fxCtx with destLosClear := false }
      { fxCaster with isPlayerGuid := false } fxSpell
      (.dest 0 0 0) = none := by decide

/-- P-GAT-18: LOS-ignoring spells pass blocked destinations. -/
theorem gateDestLos_ignore_pin :
    gateDestLos { fxCtx with destLosClear := false } fxCaster
      { fxSpell with attributesEx2 := 0x0000_0004 }
      (.dest 0 0 0) = none := by decide

/-- JEF-578: non-destination targets skip the LOS arm. -/
theorem gateDestLos_non_dest_pin :
    gateDestLos fxCtx fxCaster fxSpell .selfCast = none := by decide

/-- P-GAT-18 (EXC-GAT-24 close): unset dests skip every
arm — out-of-range AND blocked votes still pass. -/
theorem gateDest_unset_skip_pin :
    gateDest { fxCtx with destCoordsSet := false, destDistExceeds := true, destLosClear := false }
      fxCaster fxSpell (.dest 0 0 0) fxOpts = none := by decide

/-- P-GAT-18 (EXC-GAT-24 close): below-min dests fail
`TOO_CLOSE`. -/
theorem gateDest_min_pin :
    gateDest { fxCtx with destDistBelowMin := true }
      fxCaster fxSpell (.dest 0 0 0) fxOpts
      = some failedTooClose := by decide

/-- P-GAT-18 (EXC-GAT-24 close): max beats min
(`:7019` precedes `:7021`). -/
theorem gateDest_max_before_min_pin :
    gateDest { fxCtx with destDistExceeds := true, destDistBelowMin := true } fxCaster fxSpell
      (.dest 0 0 0) fxOpts = some failedOutOfRange := by decide

/-- P-GAT-18 (EXC-GAT-24 close): unset dests skip the
LOS arm (`:5797` nonzero condition). -/
theorem gateDestLos_unset_skip_pin :
    gateDestLos { fxCtx with destCoordsSet := false, destLosClear := false } fxCaster fxSpell
      (.dest 0 0 0) = none := by decide

/-- JEF-577: triggered dest casts skip the max arm
(`Spell.cpp:5833-5835`). -/
theorem gateDest_triggered_range_pin :
    gateDest { fxCtx with destDistExceeds := true } fxCaster
      fxSpell (.dest 0 0 0) { fxOpts with triggered := true }
      = none := by decide

/-- JEF-577: by-aura dest casts skip the max arm
(`Spell.cpp:5833-5835`). -/
theorem gateDest_byaura_range_pin :
    gateDest { fxCtx with destDistExceeds := true } fxCaster
      fxSpell (.dest 0 0 0) { fxOpts with triggeredByAura := true }
      = none := by decide

/-- JEF-577: triggered dest casts skip the min arm too. -/
theorem gateDest_triggered_min_pin :
    gateDest { fxCtx with destDistBelowMin := true } fxCaster
      fxSpell (.dest 0 0 0) { fxOpts with triggered := true }
      = none := by decide

/-! ## Dest geometry pins (EXC-GAT-24 close) -/

/-- Unset verdict: all-nonzero coords are set. -/
theorem destCoordsSet_set_pin :
    destCoordsSet 2 1 10 = true := by
  norm_num [destCoordsSet]

/-- Unset verdict: a zero in ANY slot is unset (the
y=0-only shape skips). -/
theorem destCoordsSet_unset_pin :
    destCoordsSet 2 0 10 = false := by
  norm_num [destCoordsSet]

/-- Dest max: strict-`<` fails equality (1024 = 32²
with max 30 + bonus 5/4 + radius 3/4). -/
theorem destRangeExceeded_boundary_pin :
    destRangeExceeded 1024 30 (5 / 4) (3 / 4) = true := by
  norm_num [destRangeExceeded]

/-- Dest max: just inside passes. -/
theorem destRangeExceeded_inside_pin :
    destRangeExceeded 1023 30 (5 / 4) (3 / 4) = false := by
  norm_num [destRangeExceeded]

/-- Dest min: inside min+radius fails (dist²=4 vs
(5+1/2)²). -/
theorem destTooClose_fires_pin :
    destTooClose 4 5 (1 / 2) = true := by
  norm_num [destTooClose]

/-- Dest min: equality passes ((5+1/2)² is not
below-min). -/
theorem destTooClose_at_min_pin :
    destTooClose (121 / 4) 5 (1 / 2) = false := by
  norm_num [destTooClose]

/-- Dest min: min 0 never fires. -/
theorem destTooClose_min_zero_pin :
    destTooClose 0 0 (1 / 2) = false := by
  norm_num [destTooClose]

/-- Dest min: the (min, min+radius) window fails
(dist²=27 vs (5+1/2)² — the literal `IsWithinDist3d`
reading). -/
theorem destTooClose_radius_window_pin :
    destTooClose 27 5 (1 / 2) = true := by
  norm_num [destTooClose]

/-! ## P-GAT-14 explicit-unit arm (written order) -/

/-- Baseline explicit-unit cast passes every arm. -/
theorem checkExplicitUnit_pass_pin :
    checkExplicitUnit fxCtx fxCaster fxUnitSpell (.unit 2)
      fxVictim fxOpts 6 false = none := by decide

/-- Arm 1: rowless script-near casts fail closed. -/
theorem checkExplicitUnit_script38_pin :
    checkExplicitUnit fxCtx fxCaster fxUnitSpell (.unit 2)
      fxVictim fxOpts 38 false = some failedBadTargets := by decide

/-- EXC-GAT-18 NARROWED (named at `checkExplicitUnit`): a
non-triggered missing unit target is a mask failure
(`BAD_TARGETS`). -/
theorem checkExplicitUnit_nonunit_pin :
    checkExplicitUnit fxCtx fxCaster fxUnitSpell .selfCast
      fxVictim fxOpts 6 false
      = some failedBadTargets := by decide

/-- EXC-GAT-18 NARROWED: triggered null-unit shapes skip
both guards and run items next (no reagents: pass). -/
theorem checkExplicitUnit_nonunit_triggered_pin :
    checkExplicitUnit fxCtx fxCaster fxUnitSpell .selfCast
      fxVictim { fxOpts with triggered := true } 6 false
      = none := by decide

/-- EXC-GAT-18 NARROWED: dest shapes are mask failures. -/
theorem checkExplicitUnit_dest_pin :
    checkExplicitUnit fxCtx fxCaster fxUnitSpell (.dest 0 0 0)
      fxVictim fxOpts 6 false
      = some failedBadTargets := by decide

/-- EXC-GAT-18 NARROWED: item shapes are mask failures. -/
theorem checkExplicitUnit_item_pin :
    checkExplicitUnit fxCtx fxCaster fxUnitSpell (.item 7)
      fxVictim fxOpts 6 false
      = some failedBadTargets := by decide

/-- EXC-GAT-18 (friendly-self half, untouched): a friendly
self cast skips to items (no reagents: pass). -/
theorem checkExplicitUnit_friendly_self_pin :
    checkExplicitUnit fxCtx fxCaster fxUnitSpell .selfCast
      fxVictim fxOpts 21 false
      = none := by decide

/-- Arm: unpositioned victims fail `BAD_TARGETS`. -/
theorem checkExplicitUnit_unpositioned_pin :
    checkExplicitUnit fxCtx fxCaster fxUnitSpell (.unit 2)
      { fxVictim with positioned := false } fxOpts 6 false
      = some failedBadTargets := by decide

/-- EXC-GAT-17 CLOSED (named at `checkExplicitUnit`):
dead victims of a plain spell fail `BAD_TARGETS`
(`:5706`, after LOS). -/
theorem checkExplicitUnit_dead_pin :
    checkExplicitUnit fxCtx fxCaster fxUnitSpell (.unit 2)
      { fxVictim with alive := false } fxOpts 6 false
      = some failedBadTargets := by decide

/-- EXC-GAT-17 CLOSED: a non-triggered death-only spell
on a living victim fails `TARGET_NOT_DEAD` (`:5593`,
ahead of LOS). -/
theorem checkExplicitUnit_deathOnly_live_pin :
    checkExplicitUnit fxCtx fxCaster
      { fxUnitSpell with attributesEx3 := 0x1000 } (.unit 2)
      fxVictim fxOpts 6 false
      = some failedTargetNotDead := by decide

/-- EXC-GAT-17 CLOSED: the dead-target `Targets` mask
arm is death-only too (real 8613 carries
`UNIT|UNIT_DEAD`). -/
theorem checkExplicitUnit_deathOnly_targets_live_pin :
    checkExplicitUnit fxCtx fxCaster
      { fxUnitSpell with targets := 0x402 } (.unit 2)
      fxVictim fxOpts 6 false
      = some failedTargetNotDead := by decide

/-- EXC-GAT-17 CLOSED: a triggered death-only cast on a
living victim fails `BAD_TARGETS` (`:5706`; `:5593`
skips triggered casts). -/
theorem checkExplicitUnit_triggered_deathOnly_live_pin :
    checkExplicitUnit fxCtx fxCaster
      { fxUnitSpell with attributesEx3 := 0x1000 } (.unit 2)
      fxVictim { fxOpts with triggered := true } 6 false
      = some failedBadTargets := by decide

/-- EXC-GAT-17 CLOSED: allow-dead shapes still pass on
dead victims (the 3bedfaef sub-arm). -/
theorem checkExplicitUnit_dead_allowDead_pin :
    checkExplicitUnit fxCtx fxCaster
      { fxUnitSpell with attributesEx2 := 0x1 } (.unit 2)
      { fxVictim with alive := false } fxOpts 6 false
      = none := by decide

/-- EXC-GAT-17 CLOSED: death-only shapes pass on dead
victims (the `CanTargetAliveState` inversion). -/
theorem checkExplicitUnit_dead_deathOnly_pin :
    checkExplicitUnit fxCtx fxCaster
      { fxUnitSpell with attributesEx3 := 0x1000 } (.unit 2)
      { fxVictim with alive := false } fxOpts 6 false
      = none := by decide

/-- Arm: blocked LOS fails `LINE_OF_SIGHT`. -/
theorem checkExplicitUnit_los_pin :
    checkExplicitUnit fxCtx fxCaster fxUnitSpell (.unit 2)
      { fxVictim with losClear := false } fxOpts 6 false
      = some failedLineOfSight := by decide

/-- Arm: self-targets skip the LOS test. -/
theorem checkExplicitUnit_self_pin :
    checkExplicitUnit fxCtx fxCaster fxUnitSpell (.unit 1)
      { fxVictim with losClear := false } fxOpts 6 false
      = none := by decide

/-- Arm: creature-type mismatch fails `BAD_TARGETS`. -/
theorem checkExplicitUnit_ctype_pin :
    checkExplicitUnit fxCtx fxCaster
      { fxUnitSpell with targetCreatureType := 1 } (.unit 2)
      fxVictim fxOpts 6 false = some failedBadTargets := by decide

/-- Arm: the same mismatch on a player is `TARGET_IS_PLAYER`. -/
theorem checkExplicitUnit_ctype_player_pin :
    checkExplicitUnit fxCtx fxCaster
      { fxUnitSpell with targetCreatureType := 1 } (.unit 2)
      { fxVictim with isPlayer := true } fxOpts 25 false
      = some failedTargetIsPlayer := by decide

/-- EXC-GAT-19 (named at `checkExplicitUnit`): spell immunity
on a positive spell fails `TARGET_AURASTATE` at check time. -/
theorem checkExplicitUnit_immune_pin :
    checkExplicitUnit fxCtx fxCaster
      { fxUnitSpell with isPositive := true } (.unit 2)
      { fxVictim with spellImmune := true } fxOpts 25 false
      = some failedTargetAurastate := by decide

/-- EXC-GAT-19 CLOSED: damage immunity alone no longer fires
the arm (the check-time OR is gone; damage immunity misses
at execution, Spell.cpp:1174/:1724) — the cast falls through
to allow. -/
theorem checkExplicitUnit_damage_immune_pin :
    checkExplicitUnit fxCtx fxCaster
      { fxUnitSpell with isPositive := true } (.unit 2)
      { fxVictim with damageImmune := true } fxOpts 25 false
      = none := by decide

/-- EXC-GAT-19 CLOSED: the arm runs even on self (C++
`Unit.cpp:5604` ignores `castOnSelf`) — a self-cast positive
spell on a spell-immune caster fails `TARGET_AURASTATE`. -/
theorem checkExplicitUnit_self_spell_immune_pin :
    checkExplicitUnit fxCtx fxCaster
      { fxUnitSpell with isPositive := true } (.unit 1)
      { fxVictim with spellImmune := true } fxOpts 25 false
      = some failedTargetAurastate := by decide

/-- EXC-GAT-19 CLOSED: a hostile dispel reads negative
(pair-aware) despite its positive projection — the arm skips
and the cast falls through to allow even on a spell-immune
victim. -/
theorem checkExplicitUnit_hostile_dispel_starts_pin :
    checkExplicitUnit fxCtx fxCaster
      { fxUnitSpell with isPositive := true, effects := [fxDispelEffect] } (.unit 2)
      { fxVictim with spellImmune := true } fxOpts 25 false
      = none := by decide

/-- EXC-GAT-19 CLOSED: a friendly dispel reads positive — on a
spell-immune victim the arm fires `TARGET_AURASTATE`. -/
theorem checkExplicitUnit_friendly_dispel_immune_pin :
    checkExplicitUnit fxCtx fxCaster
      { fxUnitSpell with isPositive := true, effects := [fxDispelEffect] } (.unit 2)
      { fxVictim with isPlayer := true, spellImmune := true } fxOpts 25 false
      = some failedTargetAurastate := by decide

/-- EXC-GAT-19 CLOSED: spells without a dispel effect keep the
`isPositive` projection verbatim (both polarities) — the
zero-flip mechanism for the golden set. -/
theorem isPositiveSpellFor_passthrough_pin :
    isPositiveSpellFor fxCaster fxVictim fxUnitSpell = false
      ∧ isPositiveSpellFor fxCaster fxVictim
        { fxUnitSpell with isPositive := true } = true := by decide

/-- Arm: faces-caster shape out of arc fails `NOT_INFRONT`. -/
theorem checkExplicitUnit_faces_pin :
    checkExplicitUnit fxCtx fxCaster
      { fxUnitSpell with attributes := 0x0015_0010 } (.unit 2)
      { fxVictim with inArcCaster := false } fxOpts 25 false
      = some failedNotInfront := by decide

/-- P-GAT-19 (EXC-GAT-11 CLOSED): a pending downrank miss
fails `LOWLEVEL` once the earlier arms pass. -/
theorem checkExplicitUnit_lowlevel_pin :
    checkExplicitUnit fxCtx fxCaster fxUnitSpell (.unit 2)
      fxVictim fxOpts 6 true = some failedLowlevel := by decide

/-- P-GAT-19 (EXC-GAT-11 CLOSED): the pending miss beats
the hostile-pair gate — the golden downrank:10 shape
(friend mode, cross-side victim) denies 43, not 10. -/
theorem checkExplicitUnit_lowlevel_before_hostile_pin :
    checkExplicitUnit fxCtx fxCaster fxUnitSpell (.unit 2)
      fxVictim fxOpts 21 true = some failedLowlevel := by decide

/-- JEF-579 arm A: the pending miss beats the alive-state
gate — a dead victim denies 43, not 10. -/
theorem checkExplicitUnit_lowlevel_before_dead_pin :
    checkExplicitUnit fxCtx fxCaster fxUnitSpell (.unit 2)
      { fxVictim with alive := false } fxOpts 6 true
      = some failedLowlevel := by decide

/-- JEF-579 arm A: the pending miss beats the creature-type
gate — a ctype mismatch denies 43. -/
theorem checkExplicitUnit_lowlevel_before_ctype_pin :
    checkExplicitUnit fxCtx fxCaster
      { fxUnitSpell with targetCreatureType := 1 } (.unit 2)
      fxVictim fxOpts 6 true = some failedLowlevel := by decide

/-- JEF-579 arm A: the pending miss beats the immunity
gate — a spell-immune victim denies 43, not 103. -/
theorem checkExplicitUnit_lowlevel_before_immune_pin :
    checkExplicitUnit fxCtx fxCaster
      { fxUnitSpell with isPositive := true } (.unit 2)
      { fxVictim with spellImmune := true } fxOpts 25 true
      = some failedLowlevel := by decide

/-- JEF-579 arm A: the pending miss beats the faces-caster
gate — an out-of-arc victim denies 43, not 54. -/
theorem checkExplicitUnit_lowlevel_before_faces_pin :
    checkExplicitUnit fxCtx fxCaster
      { fxUnitSpell with attributes := 0x0015_0010 } (.unit 2)
      { fxVictim with inArcCaster := false } fxOpts 25 true
      = some failedLowlevel := by decide

/-- EXC-GAT-20 CLOSED: enemy mode on a same-side
victim fails by the player-xor alone. -/
theorem checkExplicitUnit_enemy_friendly_pin :
    checkExplicitUnit fxCtx fxCaster fxUnitSpell (.unit 2)
      { fxVictim with isPlayer := true } fxOpts 6 false
      = some failedBadTargets := by decide

/-- EXC-GAT-20 CLOSED: friend mode on a cross-side victim
fails. -/
theorem checkExplicitUnit_friend_hostile_pin :
    checkExplicitUnit fxCtx fxCaster fxUnitSpell (.unit 2)
      fxVictim fxOpts 21 false = some failedBadTargets := by decide

/-- EXC-GAT-20 CLOSED: friend mode on a same-side victim
passes — the allow direction of the helpful vote. -/
theorem checkExplicitUnit_friend_friendly_pin :
    checkExplicitUnit fxCtx fxCaster fxUnitSpell (.unit 2)
      { fxVictim with isPlayer := true } fxOpts 21 false
      = none := by decide

/-- EXC-GAT-20 CLOSED: mode 53 checks as explicit-negative
(`SpellEntry.h:250-262`) — a friendly victim fails. -/
theorem checkExplicitUnit_enemy53_friendly_pin :
    checkExplicitUnit fxCtx fxCaster fxUnitSpell (.unit 2)
      { fxVictim with isPlayer := true } fxOpts 53 false
      = some failedBadTargets := by decide

/-- EXC-GAT-20 CLOSED: mode 53 passes a cross-side victim —
the allow direction of the 53 vote (golden `explicit:24`). -/
theorem checkExplicitUnit_enemy53_hostile_pin :
    checkExplicitUnit fxCtx fxCaster fxUnitSpell (.unit 2)
      fxVictim fxOpts 53 false = none := by decide

/-- EXC-GAT-20 CLOSED: mode 35 checks as explicit-positive
(`SpellEntry.h:233-248`) — a cross-side victim fails. -/
theorem checkExplicitUnit_friend35_hostile_pin :
    checkExplicitUnit fxCtx fxCaster fxUnitSpell (.unit 2)
      fxVictim fxOpts 35 false = some failedBadTargets := by decide

/-- EXC-GAT-20 CLOSED: mode 35 passes a same-side victim —
the allow direction of the 35 vote (golden `modes:4`). -/
theorem checkExplicitUnit_friend35_friendly_pin :
    checkExplicitUnit fxCtx fxCaster fxUnitSpell (.unit 2)
      { fxVictim with isPlayer := true } fxOpts 35 false
      = none := by decide

/-- EXC-GAT-20 CLOSED: a mode-35 self cast skips to items
(no reagents: pass) — 35 joins the friendly-self skip. -/
theorem checkExplicitUnit_friendly35_self_pin :
    checkExplicitUnit fxCtx fxCaster fxUnitSpell .selfCast
      fxVictim fxOpts 35 false
      = none := by decide

/-- EXC-GAT-20 CLOSED (pet rule, `Spell.cpp:5752-5762`):
an owned/charmed caster (`casterPet`) with a positive
non-explicit-mode spell fails on a hostile victim. -/
theorem checkExplicitUnit_pet_positive_hostile_pin :
    checkExplicitUnit fxCtx fxCaster
      { fxUnitSpell with isPositive := true } (.unit 2)
      fxVictim fxOpts 25 false true
      = some failedBadTargets := by decide

/-- EXC-GAT-20 CLOSED (pet rule, `Spell.cpp:5763-5766`):
an owned/charmed caster with a negative non-explicit-mode
spell fails on a friendly victim. -/
theorem checkExplicitUnit_pet_negative_friendly_pin :
    checkExplicitUnit fxCtx fxCaster fxUnitSpell (.unit 2)
      { fxVictim with isPlayer := true } fxOpts 25 false true
      = some failedBadTargets := by decide

/-- P-GAT-13 (EXC-GAT-8 CLOSED): a behind-only cast from
the front fails `NOT_BEHIND` once xor and bounce pass. -/
theorem checkExplicitUnit_behind_pin :
    checkExplicitUnit fxCtx fxCaster fxBehindSpell (.unit 2)
      fxVictim fxOpts 6 false = some failedNotBehind := by decide

/-- P-GAT-13 (EXC-GAT-8 CLOSED): the hostile-pair gate
beats the behind arm — the golden behind:10 shape
(front, same-side victim) denies 10, not 51. -/
theorem checkExplicitUnit_xor_before_behind_pin :
    checkExplicitUnit fxCtx fxCaster fxBehindSpell (.unit 2)
      { fxVictim with isPlayer := true } fxOpts 6 false
      = some failedBadTargets := by decide

/-- Apply-aura positive spell fixture (bounce arm). -/
def fxBounceSpell : SpellInfo :=
  { fxUnitSpell with
    isPositive := true,
    effects := [{ fxEnemyEffect with effect := 6 }] }

/-- EXC-GAT-21 (named at `checkExplicitUnit`): a higher held
rank bounces a positive apply-aura cast (`AURA_BOUNCED`). -/
theorem checkExplicitUnit_bounced_pin :
    checkExplicitUnit fxCtx fxCaster fxBounceSpell (.unit 2)
      { fxVictim with chainHigherHeld := true } fxOpts 25 false
      = some failedAuraBounced := by decide

/-- EXC-GAT-21 CLOSED: triggered casts take the bounce
vote too (`:5581` has no exemption). -/
theorem checkExplicitUnit_bounced_triggered_pin :
    checkExplicitUnit fxCtx fxCaster fxBounceSpell (.unit 2)
      { fxVictim with chainHigherHeld := true }
      { fxOpts with triggered := true } 25 false
      = some failedAuraBounced := by decide

/-- EXC-GAT-21 CLOSED: the group-list vote alone bounces
(no chain vote; HoT shape). -/
theorem checkExplicitUnit_bounced_group_pin :
    checkExplicitUnit fxCtx fxCaster fxBounceSpell (.unit 2)
      { fxVictim with groupHigherHeld := true }
      fxOpts 25 false = some failedAuraBounced := by decide

/-- EXC-GAT-21 CLOSED: with neither vote held the bounce
scope passes through. -/
theorem checkExplicitUnit_bounced_neither_pin :
    checkExplicitUnit fxCtx fxCaster fxBounceSpell (.unit 2)
      fxVictim fxOpts 25 false = none := by decide

/-- EXC-GAT-21 CLOSED: a shapeshift-flagged aura on a
shifted victim fails `BAD_TARGETS` (`:5585-5587`). -/
theorem checkExplicitUnit_bounced_shapeshift_pin :
    checkExplicitUnit fxCtx fxCaster
      { fxBounceSpell with
        auraInterruptFlags := auraInterruptShapeshiftingCancels }
      (.unit 2)
      { fxVictim with shapeshifted := true }
      fxOpts 25 false = some failedBadTargets := by decide

/-- EXC-GAT-21 CLOSED: a mount-flagged aura on a mounted
victim fails `BAD_TARGETS` (`:5588-5590`). -/
theorem checkExplicitUnit_bounced_mount_pin :
    checkExplicitUnit fxCtx fxCaster
      { fxBounceSpell with
        auraInterruptFlags := auraInterruptMountCancels }
      (.unit 2)
      { fxVictim with mounted := true }
      fxOpts 25 false = some failedBadTargets := by decide

/-- EXC-GAT-21 CLOSED: a mounted victim passes an
unflagged aura (no votes either). -/
theorem checkExplicitUnit_bounced_unflagged_mounted_pin :
    checkExplicitUnit fxCtx fxCaster fxBounceSpell (.unit 2)
      { fxVictim with mounted := true }
      fxOpts 25 false = none := by decide

/-- EXC-GAT-21 CLOSED: the bounce vote fires ahead of the
interrupt arms (oracle order). -/
theorem checkExplicitUnit_bounced_vote_before_interrupt_pin :
    checkExplicitUnit fxCtx fxCaster
      { fxBounceSpell with
        auraInterruptFlags := auraInterruptMountCancels }
      (.unit 2)
      { fxVictim with chainHigherHeld := true, mounted := true }
      fxOpts 25 false = some failedAuraBounced := by decide

/-- EXC-GAT-21 CLOSED: positivity gates only the bounce
arm — a NON-positive flagged aura still fails 10 on a
shifted victim (`:5578` scope, `:5585-5587`). -/
theorem checkExplicitUnit_bounced_nonpositive_shift_pin :
    checkExplicitUnit fxCtx fxCaster
      { fxBounceSpell with
        isPositive := false,
        auraInterruptFlags := auraInterruptShapeshiftingCancels }
      (.unit 2)
      { fxVictim with shapeshifted := true }
      fxOpts 25 false = some failedBadTargets := by decide

/-- EXC-GAT-21 CLOSED: a non-positive unflagged aura on a
shifted victim passes through. -/
theorem checkExplicitUnit_bounced_nonpositive_unflagged_pin :
    checkExplicitUnit fxCtx fxCaster
      { fxBounceSpell with isPositive := false }
      (.unit 2)
      { fxVictim with shapeshifted := true }
      fxOpts 25 false = none := by decide

/-- Tail: combat-range facing fails first (`UNIT_NOT_INFRONT`
before range, combat order). -/
theorem checkExplicitUnit_combat_face_pin :
    checkExplicitUnit fxCtx fxCaster
      { fxUnitSpell with rangeIndex := 2 } (.unit 2)
      { fxVictim with
        casterFacingVictim := false, rangeExceeded := true }
      fxOpts 6 false = some failedUnitNotInfront := by decide

/-- EXC-GAT-22 (named at `checkExplicitUnit`): the range
verdict is the predicate input verbatim (`OUT_OF_RANGE`). -/
theorem checkExplicitUnit_range_pin :
    checkExplicitUnit fxCtx fxCaster fxUnitSpell (.unit 2)
      { fxVictim with rangeExceeded := true } fxOpts 6 false
      = some failedOutOfRange := by decide

/-- EXC-GAT-23 (named at `checkExplicitUnit`): combat-range
spells take the same generic range arm. -/
theorem checkExplicitUnit_combat_range_pin :
    checkExplicitUnit fxCtx fxCaster
      { fxUnitSpell with rangeIndex := 2 } (.unit 2)
      { fxVictim with rangeExceeded := true } fxOpts 6 false
      = some failedOutOfRange := by decide

/-- Tail: below minimum range fails `TOO_CLOSE`. -/
theorem checkExplicitUnit_too_close_pin :
    checkExplicitUnit fxCtx fxCaster
      { fxUnitSpell with rangeMinPositive := true } (.unit 2)
      { fxVictim with distBelowMin := true } fxOpts 6 false
      = some failedTooClose := by decide

/-- Tail: non-combat custom facing fails `UNIT_NOT_INFRONT`. -/
theorem checkExplicitUnit_custom_face_pin :
    checkExplicitUnit fxCtx fxCaster
      { fxUnitSpell with custom := 0x080 } (.unit 2)
      { fxVictim with casterFacingVictim := false } fxOpts 6 false
      = some failedUnitNotInfront := by decide

/-- Tail: next-swing spells skip facing, range, and min. -/
theorem checkExplicitUnit_next_swing_pin :
    checkExplicitUnit fxCtx fxCaster
      { fxUnitSpell with
        attributes := 0x0000_0400, rangeMinPositive := true }
      (.unit 2)
      { fxVictim with
        casterFacingVictim := false, rangeExceeded := true,
        distBelowMin := true } fxOpts 6 false = none := by decide

/-- JEF-577: triggered casts skip the generic max arm
(`Spell.cpp:5833-5835`; the combat reach arm rides the
same vote). -/
theorem checkExplicitUnit_triggered_range_pin :
    checkExplicitUnit fxCtx fxCaster fxUnitSpell (.unit 2)
      { fxVictim with rangeExceeded := true }
      { fxOpts with triggered := true } 6 false
      = none := by decide

/-- JEF-577: by-aura casts skip the generic max arm
(`Spell.cpp:5833-5835`). -/
theorem checkExplicitUnit_byaura_range_pin :
    checkExplicitUnit fxCtx fxCaster fxUnitSpell (.unit 2)
      { fxVictim with rangeExceeded := true }
      { fxOpts with triggeredByAura := true } 6 false
      = none := by decide

/-- JEF-577: triggered casts skip the generic min arm too. -/
theorem checkExplicitUnit_triggered_min_pin :
    checkExplicitUnit fxCtx fxCaster
      { fxUnitSpell with rangeMinPositive := true } (.unit 2)
      { fxVictim with distBelowMin := true }
      { fxOpts with triggered := true } 6 false
      = none := by decide

/-- JEF-577: by-aura casts skip combat facing via the
extended `needFace` (`:5835`; pre-fix this shape denied
124). -/
theorem checkExplicitUnit_byaura_combat_face_pin :
    checkExplicitUnit fxCtx fxCaster
      { fxUnitSpell with rangeIndex := 2 } (.unit 2)
      { fxVictim with casterFacingVictim := false }
      { fxOpts with triggeredByAura := true } 6 false
      = none := by decide

/-- JEF-577: the faces-caster arm stays unguarded — a
triggered out-of-arc shape still fails `NOT_INFRONT`
(`:5780` sits outside the `:5833` skip, so 54 fires
for triggered casts in both engines). -/
theorem checkExplicitUnit_triggered_faces_pin :
    checkExplicitUnit fxCtx fxCaster
      { fxUnitSpell with attributes := 0x0015_0010 } (.unit 2)
      { fxVictim with inArcCaster := false }
      { fxOpts with triggered := true } 25 false
      = some failedNotInfront := by decide

/-! ## Range geometry pins (EXC-GAT-22/23 close) -/

/-- Strict bonus: player casters read +1.25. -/
theorem strictRangeBonus_player :
    strictRangeBonus true = 5 / 4 := by
  norm_num [strictRangeBonus]

/-- Strict bonus: creature casters read +0. -/
theorem strictRangeBonus_creature :
    strictRangeBonus false = 0 := by
  norm_num [strictRangeBonus]

/-- 3D combat distance: Z-only separation counts (the
22-Z shape: center 50 reads 47 past 1.5 + 1.5
reaches). -/
theorem combatDist_z_separation_pin :
    combatDist 50 (3 / 2) (3 / 2) = 47 := by
  norm_num [combatDist]

/-- 3D combat distance: overlap floors at 0. -/
theorem combatDist_overlap_floor_pin :
    combatDist 1 (3 / 2) (3 / 2) = 0 := by
  norm_num [combatDist]

/-- Generic max: the +1.25 bonus covers the 22-bonus
edge (combat 30.6 vs max 30). -/
theorem unitRangeExceeded_bonus_edge_pin :
    unitRangeExceeded (153 / 5) 30 (5 / 4) 0 = false := by
  norm_num [unitRangeExceeded]

/-- Generic max: without the bonus the same edge fails
(the bonus is load-bearing). -/
theorem unitRangeExceeded_no_bonus_pin :
    unitRangeExceeded (153 / 5) 30 0 0 = true := by
  norm_num [unitRangeExceeded]

/-- Generic min: RAW, no radii (combat 3 vs min 5). -/
theorem unitTooClose_raw_min_pin :
    unitTooClose 3 5 = true := by
  norm_num [unitTooClose]

/-- Generic min: strict at the boundary. -/
theorem unitTooClose_at_min_pin :
    unitTooClose 5 5 = false := by
  norm_num [unitTooClose]

/-! ## Landing range pins (EXC-GAT-33 close) -/

/-- Landing bonus: player casters read +6.25 (strict +1.25
plus the player-only +5.0 give). -/
theorem landingRangeBonus_player :
    landingRangeBonus true = 25 / 4 := by
  norm_num [landingRangeBonus]

/-- Landing bonus: creature casters read +2.25. -/
theorem landingRangeBonus_creature :
    landingRangeBonus false = 9 / 4 := by
  norm_num [landingRangeBonus]

/-- Landing window, player: combat 32 clears max 30 with
the landing bonus (the 415 window leg: dist 32 lands). -/
theorem unitRangeExceeded_landing_window_pin :
    unitRangeExceeded 32 30 (25 / 4) 0 = false := by
  norm_num [unitRangeExceeded]

/-- The give is load-bearing: the same point fails with
the strict bonus (dist 32 vs max 31.25). -/
theorem unitRangeExceeded_strict_deny_pin :
    unitRangeExceeded 32 30 (5 / 4) 0 = true := by
  norm_num [unitRangeExceeded]

/-- Landing window, creature: combat 31 clears max 30
with the +2.25 bonus (the 415 creature window leg). -/
theorem unitRangeExceeded_landing_creature_window_pin :
    unitRangeExceeded 31 30 (9 / 4) 0 = false := by
  norm_num [unitRangeExceeded]

/-- Split pin: combat 34 denies for a creature (past
32.25) while a player lands (inside 36.25) — the 415
creature trip leg. -/
theorem unitRangeExceeded_landing_creature_trip_pin :
    unitRangeExceeded 34 30 (9 / 4) 0 = true := by
  norm_num [unitRangeExceeded]

/-- Split pin, player side: combat 34 with the player
bonus still lands. -/
theorem unitRangeExceeded_landing_player_trip_pass_pin :
    unitRangeExceeded 34 30 (25 / 4) 0 = false := by
  norm_num [unitRangeExceeded]

/-- Combat reach: flat 1.0 lands pre-floor (the 23
shape: 1.5 + 5 + 1.0 + 4/3 = 53/6, stationary). -/
theorem meleeSpellReach_flat_pin :
    meleeSpellReach (3 / 2) 5 1 true true 0 0 = 53 / 6 := by
  norm_num [meleeSpellReach, AzerothSpec.LootRights.flooredReach,
    AzerothSpec.LootRights.leewayBonusAbility]

/-- Combat verdict: 2D 7.0 below the 23 reach starts. -/
theorem meleeSpellInReach_23_pin :
    meleeSpellInReach ⟨0, 0, 10⟩ ⟨7, 0, 10⟩ (53 / 6) = true := by
  norm_num [meleeSpellInReach, AzerothSpec.LootRights.distSq2d]

/-! ## Whole target validation (dispatch arms) -/

/-- Loot-started short-circuits the target check to pass. -/
theorem checkTarget_loot_started_pin :
    checkTarget fxCtx fxCaster fxInsigniaSpell (.unit 2)
      fxVictim fxOpts false = none := by decide

/-- Loot-failed short-circuits with its code. -/
theorem checkTarget_loot_failed_pin :
    checkTarget fxCtx fxCaster fxInsigniaSpell .selfCast
      fxVictim fxOpts false = some failedBadTargets := by decide

/-- Caster-mode spells need no target check. -/
theorem checkTarget_caster_mode_pin :
    checkTarget fxCtx fxCaster fxSpell .selfCast fxVictim fxOpts false
      = none := by decide

/-- Dest-mode spells run the destination arm. -/
theorem checkTarget_dest_mode_pin :
    checkTarget { fxCtx with destDistExceeds := true } fxCaster
      { fxSpell with
        effects := [{ fxEnemyEffect with
          implicitTargetA := 16 }] } (.dest 0 0 0) fxVictim
      fxOpts false = some failedOutOfRange := by decide

/-- JEF-578: dest LOS beats max range — a past-range blocked
destination fails `LINE_OF_SIGHT` (`:5797` precedes `:5837`). -/
theorem checkTarget_dest_los_before_range_pin :
    checkTarget
      { fxCtx with destDistExceeds := true, destLosClear := false }
      fxCaster
      { fxSpell with
        effects := [{ fxEnemyEffect with
          implicitTargetA := 16 }] } (.dest 0 0 0) fxVictim
      fxOpts false = some failedLineOfSight := by decide

/-- JEF-578: dest LOS beats the min gate too. -/
theorem checkTarget_dest_los_before_min_pin :
    checkTarget
      { fxCtx with destDistBelowMin := true, destLosClear := false }
      fxCaster
      { fxSpell with
        effects := [{ fxEnemyEffect with
          implicitTargetA := 16 }] } (.dest 0 0 0) fxVictim
      fxOpts false = some failedLineOfSight := by decide

/-- JEF-578: dest LOS beats reagents — a reagent-missing blocked
destination fails `LINE_OF_SIGHT`, not `ITEM_NOT_READY`
(`:5797` precedes `CheckItems` at `:5826`). -/
theorem checkTarget_dest_los_before_reagents_pin :
    checkTarget { fxCtx with destLosClear := false } fxCaster
      { fxSpell with
        effects := [{ fxEnemyEffect with
          implicitTargetA := 16 }],
        reagents := [(5, 2)] } (.dest 0 0 0) fxVictim
      fxOpts false = some failedLineOfSight := by decide

/-- JEF-578: reagents still beat dest range — items-before-range
(EXC-GAT-4) is preserved by the reorder. -/
theorem checkTarget_dest_reagents_before_range_pin :
    checkTarget { fxCtx with destDistExceeds := true } fxCaster
      { fxSpell with
        effects := [{ fxEnemyEffect with
          implicitTargetA := 16 }],
        reagents := [(5, 2)] } (.dest 0 0 0) fxVictim
      fxOpts false = some failedItemNotReady := by decide

/-- JEF-578 (replaces `gateDest_triggered_los_pin` at the
pipeline): the dest LOS arm stays unguarded — a triggered cast
at a blocked destination still fails `LINE_OF_SIGHT`. -/
theorem checkTarget_dest_triggered_los_pin :
    checkTarget { fxCtx with destLosClear := false } fxCaster
      { fxSpell with
        effects := [{ fxEnemyEffect with
          implicitTargetA := 16 }] } (.dest 0 0 0) fxVictim
      { fxOpts with triggered := true } false
      = some failedLineOfSight := by decide

/-- Script-near without rows fails closed. -/
theorem checkTarget_script_near_pin :
    checkTarget fxCtx fxCaster
      { fxSpell with
        effects := [{ fxEnemyEffect with
          implicitTargetA := 46 }] } .selfCast fxVictim fxOpts false
      = some failedBadTargets := by decide

/-- Script-near with rows passes. -/
theorem checkTarget_script_rows_pin :
    checkTarget { fxCtx with scriptRowsEmpty := false } fxCaster
      { fxSpell with
        effects := [{ fxEnemyEffect with
          implicitTargetA := 46 }] } .selfCast fxVictim fxOpts false
      = none := by decide

/-- Explicit modes run the explicit-unit arm (EXC-GAT-17
CLOSED: dead plain victims fail `BAD_TARGETS`). -/
theorem checkTarget_explicit_pin :
    checkTarget fxCtx fxCaster fxUnitSpell (.unit 2)
      { fxVictim with alive := false } fxOpts false
      = some failedBadTargets := by decide

/-- Unlisted modes fail `failedUnknown` (dispatch fallthrough;
mode totality's fifth arm). -/
theorem checkTarget_unknown_mode_pin :
    checkTarget fxCtx fxCaster
      { fxSpell with
        effects := [{ fxEnemyEffect with
          implicitTargetA := 99 }] } .selfCast fxVictim fxOpts false
      = some failedUnknown := by decide

/-- P-GAT-13 (G) (EXC-GAT-8 CLOSED): a behind-only cast
from the front with a non-explicit mode fails
`NOT_BEHIND` before the mode dispatch — the golden
behind:7 shape (mode 1, custom flag). -/
theorem checkTarget_behind_caster_pin :
    checkTarget fxCtx fxCaster fxBehindSpell (.unit 2)
      fxVictim fxOpts false = some failedNotBehind := by decide

/-- P-GAT-13 (G): behind the victim the (G) gate passes
through to the dispatch (caster mode, no items). -/
theorem checkTarget_behind_behind_pass_pin :
    checkTarget fxCtx fxCaster fxBehindSpell (.unit 2)
      { fxVictim with inArcCaster := false } fxOpts false
      = none := by decide

/-- P-GAT-13 (G): non-unit targets skip the (G) gate. -/
theorem checkTarget_behind_nonunit_pin :
    checkTarget fxCtx fxCaster fxBehindSpell .selfCast
      fxVictim fxOpts false = none := by decide

/-- P-GAT-13 (EXC-GAT-8 CLOSED): explicit modes skip the
(G) gate — the golden behind:10 shape (enemy mode,
front, same-side victim) denies 10 via xor. -/
theorem checkTarget_behind_explicit_xor_pin :
    checkTarget fxCtx fxCaster
      { fxBehindSpell with effects := [fxEnemyEffect] } (.unit 2)
      { fxVictim with isPlayer := true } fxOpts false
      = some failedBadTargets := by decide

/-- Target dispatch: loot `started` passes the whole check
once items pass (round-trip: reagents run before the loot
pass, so the later arms never see it). -/
theorem checkTarget_of_loot_started (ctx : GateContext)
    (c : CasterInfo) (s : SpellInfo) (t : CastTarget)
    (v : UnitTargetInfo) (o : CastOptions) (p : Bool)
    (h : checkSpellLootTarget ctx c s t v o.triggered
        = .started)
    (hr : gateReagents ctx.spellTable c s t v o = none) :
    checkTarget ctx c s t v o p = none := by
  simp [checkTarget, h, hr]

/-- Target dispatch: loot failure is the whole-check failure. -/
theorem checkTarget_of_loot_failed (ctx : GateContext)
    (c : CasterInfo) (s : SpellInfo) (t : CastTarget)
    (v : UnitTargetInfo) (o : CastOptions) (p : Bool)
    (code : Nat)
    (h : checkSpellLootTarget ctx c s t v o.triggered
        = .failed code) :
    checkTarget ctx c s t v o p = some code := by
  simp [checkTarget, h]

/-! ## Post-target gates (P-GAT-20..P-GAT-21) -/

/-- P-GAT-20 dispatch census: fifteen script arms. -/
theorem scriptCheckCastNames_length :
    scriptCheckCastNames.length = 15 := rfl

/-- P-GAT-20: the hook is the verdict input verbatim. -/
theorem gateScriptHook_eq (ctx : GateContext) :
    gateScriptHook ctx = ctx.scriptVerdict := rfl

/-- P-GAT-21 team pick: A2 to 0, H2 to 1, else no AV gate. -/
theorem avTeamIndex_pins :
    avTeamIndex 21565 = some 0 ∧ avTeamIndex 21544 = some 1
      ∧ avTeamIndex 100 = none := by decide

/-- P-GAT-21: non-shredder spells always allow. -/
theorem avAllowed_of_not_shredder (ctx : GateContext)
    (c : CasterInfo) (id : Nat) (h : avTeamIndex id = none) :
    avAllowed ctx c id = true := by
  simp [avAllowed, h]

/-- P-GAT-21: no recorded owner allows. -/
theorem avAllowed_no_owner_pin :
    avAllowed fxCtx fxCaster 21565 = true := by decide

/-- P-GAT-21: a live shredder pet blocks the second summon. -/
theorem avAllowed_blocked_pin :
    avAllowed
      { fxCtx with
        avOwners := [9], avOwnerPetEntries := [some 13416] }
      fxCaster 21565 = false := by decide

/-- P-GAT-21: non-player casters always allow. -/
theorem avAllowed_creature_pin :
    avAllowed
      { fxCtx with
        avOwners := [9], avOwnerPetEntries := [some 13416] }
      { fxCaster with isPlayerGuid := false } 21565
      = true := by decide

/-- P-GAT-21 stamp: allowed shredder checks record the caster. -/
theorem avStampedOwner_pins :
    avStampedOwner fxCaster 21565 = some 1
      ∧ avStampedOwner fxCaster 100 = none := by decide

/-- P-GAT-21: outside Alterac Valley the gate passes
(the `false` arm of the exhaustive virtual dispatch). -/
theorem gateBattleground_of_not_bg (ctx : GateContext)
    (c : CasterInfo) (s : SpellInfo) (o : CastOptions)
    (h : ctx.inAlteracBG = false) :
    gateBattleground ctx c s o = none := by
  simp [gateBattleground, h]

/-- EXC-GAT-28 CLOSED: a blocked AV summon fails 99. -/
theorem gateBattleground_blocked_pin :
    gateBattleground
      { fxCtx with
        inAlteracBG := true, avOwners := [9],
        avOwnerPetEntries := [some 13416] } fxCaster
      { fxSpell with id := 21565 } fxOpts
      = some failedSpellUnavailable := by decide

/-- EXC-GAT-28 CLOSED: triggered casts skip the AV gate
(`Spell.cpp:5833`). -/
theorem gateBattleground_of_triggered (ctx : GateContext)
    (c : CasterInfo) (s : SpellInfo) (o : CastOptions)
    (h : o.triggered = true) :
    gateBattleground ctx c s o = none := by
  simp [gateBattleground, h]

/-- EXC-GAT-28 CLOSED: by-aura casts skip the AV gate
(`Spell.cpp:5835`). -/
theorem gateBattleground_of_triggeredByAura
    (ctx : GateContext) (c : CasterInfo) (s : SpellInfo)
    (o : CastOptions) (h : o.triggeredByAura = true) :
    gateBattleground ctx c s o = none := by
  simp [gateBattleground, h]

/-! ## Composed pipeline: first-failure order

`gatesAfterSlot` reads the resolved row. Each
`first_*` lemma fixes one position in written order:
earlier gates pass, this one decides. Together with
`gatesAfterSlot_none_iff` they are the per-gate half of
precedence totality past the slot check. -/

/-- Position 1 (P-GAT-7): GCD/cooldown decides first. -/
theorem gatesAfterSlot_first_gcd (ctx : GateContext)
    (c : CasterInfo) (s : SpellInfo) (t : CastTarget)
    (v : UnitTargetInfo) (o : CastOptions) (now : Nat)
    (store : Store) (p : Bool) (code : Nat)
    (h : gateGcd c s o now = some code) :
    gatesAfterSlot ctx c s t v o now store p = some code := by
  simp [gatesAfterSlot, h]

/-- Position 2 (P-GAT-8): shapeshift after readiness. -/
theorem gatesAfterSlot_first_shapeshift (ctx : GateContext)
    (c : CasterInfo) (s : SpellInfo) (t : CastTarget)
    (v : UnitTargetInfo) (o : CastOptions) (now : Nat)
    (store : Store) (p : Bool) (code : Nat)
    (h1 : gateGcd c s o now = none)
    (h2 : gateShapeshift c s o = some code) :
    gatesAfterSlot ctx c s t v o now store p = some code := by
  simp [gatesAfterSlot, h1, h2]

/-- Position 3 (target body, with P-GAT-10 reagents,
the P-GAT-19 LOWLEVEL miss, and the P-GAT-13 behind
arms inside): targets before battleground
(EXC-GAT-28 CLOSED), power/control/aura-state/combo
(EXC-GAT-4 CLOSED), and script
(EXC-GAT-11 CLOSED; EXC-GAT-8 CLOSED). -/
theorem gatesAfterSlot_first_target (ctx : GateContext)
    (c : CasterInfo) (s : SpellInfo) (t : CastTarget)
    (v : UnitTargetInfo) (o : CastOptions) (now : Nat)
    (store : Store) (p : Bool) (code : Nat)
    (h1 : gateGcd c s o now = none)
    (h2 : gateShapeshift c s o = none)
    (h3 : checkTarget ctx c s t v o p = some code) :
    gatesAfterSlot ctx c s t v o now store p = some code := by
  simp [gatesAfterSlot, h1, h2, h3]

/-- Position 4 (P-GAT-21): battleground after targets,
before power (EXC-GAT-28 CLOSED: mid-chain `:5840`). -/
theorem gatesAfterSlot_first_battleground
    (ctx : GateContext)
    (c : CasterInfo) (s : SpellInfo) (t : CastTarget)
    (v : UnitTargetInfo) (o : CastOptions) (now : Nat)
    (store : Store) (p : Bool) (code : Nat)
    (h1 : gateGcd c s o now = none)
    (h2 : gateShapeshift c s o = none)
    (h3 : checkTarget ctx c s t v o p = none)
    (h4 : gateBattleground ctx c s o = some code) :
    gatesAfterSlot ctx c s t v o now store p = some code := by
  simp [gatesAfterSlot, h1, h2, h3, h4]

/-- Position 5 (P-GAT-9): power after targets and the
battleground gate (EXC-GAT-4 CLOSED; EXC-GAT-28
CLOSED). -/
theorem gatesAfterSlot_first_power (ctx : GateContext)
    (c : CasterInfo) (s : SpellInfo) (t : CastTarget)
    (v : UnitTargetInfo) (o : CastOptions) (now : Nat)
    (store : Store) (p : Bool) (code : Nat)
    (h1 : gateGcd c s o now = none)
    (h2 : gateShapeshift c s o = none)
    (h3 : checkTarget ctx c s t v o p = none)
    (h4 : gateBattleground ctx c s o = none)
    (h5 : gatePower c s o = some code) :
    gatesAfterSlot ctx c s t v o now store p = some code := by
  simp [gatesAfterSlot, h1, h2, h3, h4, h5]

/-- Position 6 (P-GAT-3): control right after power
(EXC-GAT-3 CLOSED: post-power, adjacent to the power gate;
EXC-GAT-4 CLOSED: post-target with power). -/
theorem gatesAfterSlot_first_control (ctx : GateContext)
    (c : CasterInfo) (s : SpellInfo) (t : CastTarget)
    (v : UnitTargetInfo) (o : CastOptions) (now : Nat)
    (store : Store) (p : Bool) (code : Nat)
    (h1 : gateGcd c s o now = none)
    (h2 : gateShapeshift c s o = none)
    (h3 : checkTarget ctx c s t v o p = none)
    (h4 : gateBattleground ctx c s o = none)
    (h5 : gatePower c s o = none)
    (h6 : gateLossOfControl c s o = some code) :
    gatesAfterSlot ctx c s t v o now store p = some code := by
  simp [gatesAfterSlot, h1, h2, h3, h4, h5, h6]

/-- Position 7 (P-GAT-12): aura-state after control
(EXC-GAT-7 CLOSED: post-chain, after power and
loss-of-control). -/
theorem gatesAfterSlot_first_aura20 (ctx : GateContext)
    (c : CasterInfo) (s : SpellInfo) (t : CastTarget)
    (v : UnitTargetInfo) (o : CastOptions) (now : Nat)
    (store : Store) (p : Bool) (code : Nat)
    (h1 : gateGcd c s o now = none)
    (h2 : gateShapeshift c s o = none)
    (h3 : checkTarget ctx c s t v o p = none)
    (h4 : gateBattleground ctx c s o = none)
    (h5 : gatePower c s o = none)
    (h6 : gateLossOfControl c s o = none)
    (h7 : gateAuraState20 s t v = some code) :
    gatesAfterSlot ctx c s t v o now store p = some code := by
  simp [gatesAfterSlot, h1, h2, h3, h4, h5, h6, h7]

/-- Position 8 (P-GAT-11): combo after targets, the
battleground gate, control, and aura-state (EXC-GAT-4
CLOSED; EXC-GAT-28 CLOSED). -/
theorem gatesAfterSlot_first_combo (ctx : GateContext)
    (c : CasterInfo) (s : SpellInfo) (t : CastTarget)
    (v : UnitTargetInfo) (o : CastOptions) (now : Nat)
    (store : Store) (p : Bool) (code : Nat)
    (h1 : gateGcd c s o now = none)
    (h2 : gateShapeshift c s o = none)
    (h3 : checkTarget ctx c s t v o p = none)
    (h4 : gateBattleground ctx c s o = none)
    (h5 : gatePower c s o = none)
    (h6 : gateLossOfControl c s o = none)
    (h7 : gateAuraState20 s t v = none)
    (h8 : gateCombo c s t o = some code) :
    gatesAfterSlot ctx c s t v o now store p = some code := by
  simp [gatesAfterSlot, h1, h2, h3, h4, h5, h6, h7, h8]

/-- Position 9 (P-GAT-20): the script verdict decides last
(EXC-GAT-28 CLOSED: the battleground gate runs ahead of
it). -/
theorem gatesAfterSlot_last_script (ctx : GateContext)
    (c : CasterInfo) (s : SpellInfo) (t : CastTarget)
    (v : UnitTargetInfo) (o : CastOptions) (now : Nat)
    (store : Store) (p : Bool)
    (h1 : gateGcd c s o now = none)
    (h2 : gateShapeshift c s o = none)
    (h3 : checkTarget ctx c s t v o p = none)
    (h4 : gateBattleground ctx c s o = none)
    (h5 : gatePower c s o = none)
    (h6 : gateLossOfControl c s o = none)
    (h7 : gateAuraState20 s t v = none)
    (h8 : gateCombo c s t o = none) :
    gatesAfterSlot ctx c s t v o now store p
      = gateScriptHook ctx := by
  simp [gatesAfterSlot, h1, h2, h3, h4, h5, h6, h7, h8]

/-- Past-slot pass characterization: the tail passes exactly
when all nine of its gates pass (reagents, the LOWLEVEL
miss, and the behind arms ride inside `checkTarget`). -/
theorem gatesAfterSlot_none_iff (ctx : GateContext)
    (c : CasterInfo) (s : SpellInfo) (t : CastTarget)
    (v : UnitTargetInfo) (o : CastOptions) (now : Nat)
    (store : Store) (p : Bool) :
    gatesAfterSlot ctx c s t v o now store p = none
      ↔ (gateGcd c s o now = none
        ∧ gateShapeshift c s o = none
        ∧ checkTarget ctx c s t v o p = none
        ∧ gateBattleground ctx c s o = none
        ∧ gatePower c s o = none
        ∧ gateLossOfControl c s o = none
        ∧ gateAuraState20 s t v = none
        ∧ gateCombo c s t o = none
        ∧ gateScriptHook ctx = none) := by
  constructor
  · intro h
    have h1 : gateGcd c s o now = none := by
      cases hc : gateGcd c s o now with
      | none => rfl
      | some code =>
          have hf := gatesAfterSlot_first_gcd ctx c s t v o
            now store p code hc
          rw [h] at hf
          simp at hf
    have h2 : gateShapeshift c s o = none := by
      cases hc : gateShapeshift c s o with
      | none => rfl
      | some code =>
          have hf := gatesAfterSlot_first_shapeshift ctx c s t v
            o now store p code h1 hc
          rw [h] at hf
          simp at hf
    have h3 : checkTarget ctx c s t v o p = none := by
      cases hc : checkTarget ctx c s t v o p with
      | none => rfl
      | some code =>
          have hf := gatesAfterSlot_first_target ctx c s t v o
            now store p code h1 h2 hc
          rw [h] at hf
          simp at hf
    have h4 : gateBattleground ctx c s o = none := by
      cases hc : gateBattleground ctx c s o with
      | none => rfl
      | some code =>
          have hf := gatesAfterSlot_first_battleground ctx c s
            t v o now store p code h1 h2 h3 hc
          rw [h] at hf
          simp at hf
    have h5 : gatePower c s o = none := by
      cases hc : gatePower c s o with
      | none => rfl
      | some code =>
          have hf := gatesAfterSlot_first_power ctx c s t v o
            now store p code h1 h2 h3 h4 hc
          rw [h] at hf
          simp at hf
    have h6 : gateLossOfControl c s o = none := by
      cases hc : gateLossOfControl c s o with
      | none => rfl
      | some code =>
          have hf := gatesAfterSlot_first_control ctx c s t v o
            now store p code h1 h2 h3 h4 h5 hc
          rw [h] at hf
          simp at hf
    have h7 : gateAuraState20 s t v = none := by
      cases hc : gateAuraState20 s t v with
      | none => rfl
      | some code =>
          have hf := gatesAfterSlot_first_aura20 ctx c s t v o
            now store p code h1 h2 h3 h4 h5 h6 hc
          rw [h] at hf
          simp at hf
    have h8 : gateCombo c s t o = none := by
      cases hc : gateCombo c s t o with
      | none => rfl
      | some code =>
          have hf := gatesAfterSlot_first_combo ctx c s t v o
            now store p code h1 h2 h3 h4 h5 h6 h7 hc
          rw [h] at hf
          simp at hf
    have h9 : gateScriptHook ctx = none := by
      have heq := gatesAfterSlot_last_script ctx c s t
        v o now store p h1 h2 h3 h4 h5 h6 h7 h8
      rw [h] at heq
      exact heq.symm
    exact ⟨h1, h2, h3, h4, h5, h6, h7, h8, h9⟩
  · rintro ⟨h1, h2, h3, h4, h5, h6, h7, h8, h9⟩
    simp [gatesAfterSlot, h1, h2, h3, h4, h5, h6, h7, h8,
      h9]

/-! ## Composed pipeline: `checkCast` totality -/

/-- Unknown spells are the missing-row verdict plus the
silent handler-miss (EXC-GAT-10 CLOSED in full): no later
gate returns silent. -/
theorem checkCast_unknown_iff (ctx : GateContext)
    (c : CasterInfo) (req : Option SpellInfo) (t : CastTarget)
    (v : UnitTargetInfo) (o : CastOptions) (now : Nat)
    (store : Store) :
    checkCast ctx c req t v o now store = .unknownSpell
      ↔ match req with
        | none => True
        | some r => (gateKnownSpell c r o).isSome := by
  cases req with
  | none => simp [checkCast]
  | some r =>
      cases hk : gateKnownSpell c r o with
      | some code =>
          simp [checkCast, hk]
      | none =>
          obtain ⟨s, p, hres⟩ : ∃ s p,
              resolveDownrank ctx c o t v.level r = (s, p) :=
            ⟨_, _, rfl⟩
          cases hsn : gateSelfNegative c r t v o with
          | some code => simp [checkCast, hk, hsn]
          | none =>
              simp [checkCast, hk, hsn, hres]
              cases gateCastSlot c o <;>
                cases gateSpellCooldown c s o now store <;>
                cases gateDeadCaster c s o <;>
                cases gatesAfterSlot ctx c s t v o now store p <;> simp

/-- Head of chain: a dead-caster failure is the verdict
(EXC-GAT-2 CLOSED: dead runs after the slot check and the
spell-cooldown arm, before the GCD arm). -/
theorem checkCast_failed_of_dead (ctx : GateContext)
    (c : CasterInfo) (r s : SpellInfo) (t : CastTarget)
    (v : UnitTargetInfo) (o : CastOptions) (now : Nat)
    (store : Store) (p : Bool) (code : Nat)
    (hres : resolveDownrank ctx c o t v.level r = (s, p))
    (h1 : gateKnownSpell c r o = none)
    (hsn : gateSelfNegative c r t v o = none)
    (h2 : gateCastSlot c o = none)
    (h3 : gateSpellCooldown c s o now store = none)
    (h : gateDeadCaster c s o = some code) :
    checkCast ctx c (some r) t v o now store
      = .failed code := by
  simp [checkCast, hres, h1, hsn, h2, h3, h]

/-- Head of chain: the handler miss drops silently
(EXC-GAT-10 CLOSED in full; EXC-GAT-3
CLOSED: control moved post-power, so the handler gate now
beats it; EXC-GAT-2 CLOSED: handler beats dead, matching
the C++ handler). -/
theorem checkCast_unknown_of_known (ctx : GateContext)
    (c : CasterInfo) (r : SpellInfo) (t : CastTarget)
    (v : UnitTargetInfo) (o : CastOptions) (now : Nat)
    (store : Store) (code : Nat)
    (h : gateKnownSpell c r o = some code) :
    checkCast ctx c (some r) t v o now store
      = .unknownSpell := by
  simp [checkCast, h]

/-- Head of chain: the self-negative failure follows the
silent-drop gate (EXC-GAT-10 self-negative half CLOSED:
an untaught self-negative cast drops silent instead). -/
theorem checkCast_failed_of_selfneg (ctx : GateContext)
    (c : CasterInfo) (r : SpellInfo) (t : CastTarget)
    (v : UnitTargetInfo) (o : CastOptions) (now : Nat)
    (store : Store) (code : Nat)
    (h1 : gateKnownSpell c r o = none)
    (h : gateSelfNegative c r t v o = some code) :
    checkCast ctx c (some r) t v o now store
      = .failed code := by
  simp [checkCast, h1, h]

/-- Head of chain: the slot failure follows downranking. -/
theorem checkCast_failed_of_slot (ctx : GateContext)
    (c : CasterInfo) (r : SpellInfo) (t : CastTarget)
    (v : UnitTargetInfo) (o : CastOptions) (now : Nat)
    (store : Store) (code : Nat)
    (h1 : gateKnownSpell c r o = none)
    (hsn : gateSelfNegative c r t v o = none)
    (h2 : gateCastSlot c o = some code) :
    checkCast ctx c (some r) t v o now store
      = .failed code := by
  obtain ⟨s, p, hres⟩ : ∃ s p,
      resolveDownrank ctx c o t v.level r = (s, p) := ⟨_, _, rfl⟩
  simp [checkCast, h1, hsn, h2]

/-- Head of chain: the spell-cooldown failure follows the
slot check (EXC-GAT-2 CLOSED: spell-CD beats dead). -/
theorem checkCast_failed_of_spellcd (ctx : GateContext)
    (c : CasterInfo) (r s : SpellInfo) (t : CastTarget)
    (v : UnitTargetInfo) (o : CastOptions) (now : Nat)
    (store : Store) (p : Bool) (code : Nat)
    (hres : resolveDownrank ctx c o t v.level r = (s, p))
    (h1 : gateKnownSpell c r o = none)
    (hsn : gateSelfNegative c r t v o = none)
    (h2 : gateCastSlot c o = none)
    (h3 : gateSpellCooldown c s o now store = some code) :
    checkCast ctx c (some r) t v o now store
      = .failed code := by
  simp [checkCast, hres, h1, hsn, h2, h3]

/-- Past the dead gate, the tail's first failure is the verdict. -/
theorem checkCast_failed_of_tail (ctx : GateContext)
    (c : CasterInfo) (r s : SpellInfo) (t : CastTarget)
    (v : UnitTargetInfo) (o : CastOptions) (now : Nat)
    (store : Store) (p : Bool) (code : Nat)
    (hres : resolveDownrank ctx c o t v.level r = (s, p))
    (h1 : gateKnownSpell c r o = none)
    (hsn : gateSelfNegative c r t v o = none)
    (h2 : gateCastSlot c o = none)
    (h3 : gateSpellCooldown c s o now store = none)
    (h4 : gateDeadCaster c s o = none)
    (h5 : gatesAfterSlot ctx c s t v o now store p
        = some code) :
    checkCast ctx c (some r) t v o now store
      = .failed code := by
  simp [checkCast, hres, h1, hsn, h2, h3, h4, h5]

/-- Started characterization: the cast starts exactly when
the row resolves and the whole chain passes. EXC-GAT-30,
EXC-GAT-31, EXC-GAT-32 (named at `checkCast`): no other
prepare arm exists in the pipeline — this iff is the whole
prepare check, with no hidden state/effect/aura gate.
EXC-GAT-33 CLOSED by 415-GAT-33: the landing re-check runs
after this iff, in execution (`landingRangeBonus` plus Rust
probes) — a `Started` cast can still interrupt at landing. -/
theorem checkCast_started_iff (ctx : GateContext)
    (c : CasterInfo) (req : Option SpellInfo) (t : CastTarget)
    (v : UnitTargetInfo) (o : CastOptions) (now : Nat)
    (store : Store) :
    checkCast ctx c req t v o now store = .started
      ↔ ∃ r s p, req = some r
          ∧ resolveDownrank ctx c o t v.level r = (s, p)
          ∧ gateKnownSpell c r o = none
          ∧ gateSelfNegative c r t v o = none
          ∧ gateCastSlot c o = none
          ∧ gateSpellCooldown c s o now store = none
          ∧ gateDeadCaster c s o = none
          ∧ gatesAfterSlot ctx c s t v o now store p = none := by
  cases req with
  | none => simp [checkCast]
  | some r =>
      obtain ⟨s, p, hres⟩ : ∃ s p,
          resolveDownrank ctx c o t v.level r = (s, p) :=
        ⟨_, _, rfl⟩
      simp only [Option.some.injEq]
      constructor
      · intro h
        have h1 : gateKnownSpell c r o = none := by
          cases hd : gateKnownSpell c r o with
          | none => rfl
          | some code =>
              have hf := checkCast_unknown_of_known ctx c r t v o
                now store code hd
              rw [h] at hf
              simp at hf
        have hsn : gateSelfNegative c r t v o = none := by
          cases hd : gateSelfNegative c r t v o with
          | none => rfl
          | some code =>
              have hf := checkCast_failed_of_selfneg ctx c r t v o
                now store code h1 hd
              rw [h] at hf
              simp at hf
        have h2 : gateCastSlot c o = none := by
          cases hd : gateCastSlot c o with
          | none => rfl
          | some code =>
              have hf := checkCast_failed_of_slot ctx c r t v o
                now store code h1 hsn hd
              rw [h] at hf
              simp at hf
        have h3 : gateSpellCooldown c s o now store = none := by
          cases hd : gateSpellCooldown c s o now store with
          | none => rfl
          | some code =>
              have hf := checkCast_failed_of_spellcd ctx c r s
                t v o now store p code hres h1 hsn h2 hd
              rw [h] at hf
              simp at hf
        have h4 : gateDeadCaster c s o = none := by
          cases hd : gateDeadCaster c s o with
          | none => rfl
          | some code =>
              have hf := checkCast_failed_of_dead ctx c r s t v o
                now store p code hres h1 hsn h2 h3 hd
              rw [h] at hf
              simp at hf
        have h5 : gatesAfterSlot ctx c s t v o now store p
            = none := by
          cases hd : gatesAfterSlot ctx c s t v o now store p with
          | none => rfl
          | some code =>
              have hf := checkCast_failed_of_tail ctx c r s t v o
                now store p code hres h1 hsn h2 h3 h4 hd
              rw [h] at hf
              simp at hf
        exact ⟨r, s, p, rfl, hres, h1, hsn, h2, h3, h4, h5⟩
      · rintro ⟨r', s', p', hr, hres', h1, hsn, h2, h3, h4, h5⟩
        have hr2 : r' = r := hr.symm
        subst hr2
        have hpair : (s', p') = (s, p) := by rw [← hres, hres']
        injection hpair with hs hp
        subst hs
        subst hp
        simp [checkCast, hres, h1, hsn, h2, h3, h4, h5]

/-- Started, fully expanded: every modeled gate by name.
This is precedence totality's pass side — the cast starts
iff all fourteen recorded gates pass (reagents, the
LOWLEVEL miss, and the behind arms ride inside
`checkTarget`; EXC-GAT-30/31/32: nothing else can
intervene at prepare — the EXC-GAT-33 landing re-check
rides after, in execution). -/
theorem checkCast_started_all_gates (ctx : GateContext)
    (c : CasterInfo) (req : Option SpellInfo) (t : CastTarget)
    (v : UnitTargetInfo) (o : CastOptions) (now : Nat)
    (store : Store) :
    checkCast ctx c req t v o now store = .started
      ↔ ∃ r s p, req = some r
          ∧ resolveDownrank ctx c o t v.level r = (s, p)
          ∧ gateKnownSpell c r o = none
          ∧ gateSelfNegative c r t v o = none
          ∧ gateCastSlot c o = none
          ∧ gateSpellCooldown c s o now store = none
          ∧ gateDeadCaster c s o = none
          ∧ gateGcd c s o now = none
          ∧ gateShapeshift c s o = none
          ∧ checkTarget ctx c s t v o p = none
          ∧ gateBattleground ctx c s o = none
          ∧ gatePower c s o = none
          ∧ gateLossOfControl c s o = none
          ∧ gateAuraState20 s t v = none
          ∧ gateCombo c s t o = none
          ∧ gateScriptHook ctx = none := by
  rw [checkCast_started_iff]
  constructor
  · rintro ⟨r, s, p, h1, h2, h3, hsn, h4, h5, h6, h7⟩
    rw [gatesAfterSlot_none_iff] at h7
    exact ⟨r, s, p, h1, h2, h3, hsn, h4, h5, h6, h7.1, h7.2.1,
      h7.2.2.1, h7.2.2.2.1, h7.2.2.2.2.1, h7.2.2.2.2.2.1,
      h7.2.2.2.2.2.2.1, h7.2.2.2.2.2.2.2.1,
      h7.2.2.2.2.2.2.2.2⟩
  · rintro ⟨r, s, p, h1, h2, h3, hsn, h4, h5, h6, h7, h8, h9,
      h10, h11, h12, h13, h14, h15⟩
    exact ⟨r, s, p, h1, h2, h3, hsn, h4, h5, h6,
      (gatesAfterSlot_none_iff ctx c s t v o now store p).mpr
        ⟨h7, h8, h9, h10, h11, h12, h13, h14,
          h15⟩⟩

/-- Trichotomy: every input combination yields a verdict in
exactly the recorded vocabulary — started, one failure
code, or the silent unknown-spell drop. -/
theorem checkCast_cases (ctx : GateContext) (c : CasterInfo)
    (req : Option SpellInfo) (t : CastTarget)
    (v : UnitTargetInfo) (o : CastOptions) (now : Nat)
    (store : Store) :
    checkCast ctx c req t v o now store = .started
      ∨ (∃ code, checkCast ctx c req t v o now store
          = .failed code)
      ∨ checkCast ctx c req t v o now store = .unknownSpell := by
  cases h : checkCast ctx c req t v o now store with
  | started => exact Or.inl rfl
  | failed code => exact Or.inr (Or.inl ⟨code, rfl⟩)
  | unknownSpell => exact Or.inr (Or.inr rfl)

/-- The three verdicts are pairwise disjoint. -/
theorem checkCast_disjoint (ctx : GateContext) (c : CasterInfo)
    (req : Option SpellInfo) (t : CastTarget)
    (v : UnitTargetInfo) (o : CastOptions) (now : Nat)
    (store : Store) (code : Nat) :
    (checkCast ctx c req t v o now store = .started
      → checkCast ctx c req t v o now store ≠ .failed code)
      ∧ (checkCast ctx c req t v o now store = .started
        → checkCast ctx c req t v o now store ≠ .unknownSpell)
      ∧ (checkCast ctx c req t v o now store = .failed code
        → checkCast ctx c req t v o now store
            ≠ .unknownSpell) := by
  refine ⟨?_, ?_, ?_⟩ <;> intro h1 h2 <;> rw [h1] at h2 <;> simp at h2

/-- Exactly one recorded verdict per input combination: one
of the three shapes holds and the other two fail. This is
the brief's precedence totality. -/
theorem checkCast_exactly_one (ctx : GateContext)
    (c : CasterInfo) (req : Option SpellInfo) (t : CastTarget)
    (v : UnitTargetInfo) (o : CastOptions) (now : Nat)
    (store : Store) :
    (checkCast ctx c req t v o now store = .started
      ∧ (∀ code, checkCast ctx c req t v o now store
          ≠ .failed code)
      ∧ checkCast ctx c req t v o now store ≠ .unknownSpell)
    ∨ (∃ code, checkCast ctx c req t v o now store
        = .failed code
        ∧ checkCast ctx c req t v o now store ≠ .started
        ∧ checkCast ctx c req t v o now store ≠ .unknownSpell)
    ∨ (checkCast ctx c req t v o now store = .unknownSpell
      ∧ checkCast ctx c req t v o now store ≠ .started
      ∧ (∀ code, checkCast ctx c req t v o now store
          ≠ .failed code)) := by
  rcases checkCast_cases ctx c req t v o now store with
    h | ⟨code, h⟩ | h
  · exact Or.inl ⟨h, fun c0 h0 => by rw [h] at h0; simp at h0,
      by rw [h]; simp⟩
  · exact Or.inr (Or.inl ⟨code, h, by rw [h]; simp,
      by rw [h]; simp⟩)
  · exact Or.inr (Or.inr ⟨h, by rw [h]; simp,
      fun c0 h0 => by rw [h] at h0; simp at h0⟩)

/-- Failure existence is the remaining shape: a failed
verdict exists exactly when the cast neither started nor
dropped as unknown. -/
theorem checkCast_failed_iff (ctx : GateContext)
    (c : CasterInfo) (req : Option SpellInfo) (t : CastTarget)
    (v : UnitTargetInfo) (o : CastOptions) (now : Nat)
    (store : Store) :
    (∃ code, checkCast ctx c req t v o now store
        = .failed code)
      ↔ (checkCast ctx c req t v o now store ≠ .started
        ∧ checkCast ctx c req t v o now store
            ≠ .unknownSpell) := by
  constructor
  · rintro ⟨code, h⟩
    exact ⟨by rw [h]; simp, by rw [h]; simp⟩
  · intro h
    rcases checkCast_cases ctx c req t v o now store with
      h1 | h1 | h1
    · exact absurd h1 h.1
    · exact h1
    · exact absurd h1 h.2

/-- Baseline cast starts: every gate passes on the fixtures. -/
theorem checkCast_started_pin :
    checkCast fxCtx fxCaster (some fxSpell) .selfCast fxVictim
      fxOpts 0 emptyStore = .started := by
  have hpow : gatePower fxCaster fxSpell fxOpts = none := by
    norm_num [gatePower, powerCost, moddedDuration,
      ignoresCasterMods, spellModApply, truncToNat, ratFloor,
      attrEx3IgnoreCasterModifiers, cooldownInfo, hasBit,
      attrExUseAllMana, powerMana, AzerothSpec.Cast.powerHealth,
      fxCaster, fxSpell, fxOpts]
  have hdead : gateDeadCaster fxCaster fxSpell fxOpts = none :=
    gateDeadCaster_pins.2.2.2.2
  have hres := resolveDownrank_self_pin
  have htgt := checkTarget_caster_mode_pin
  have hloc : gateLossOfControl fxCaster fxSpell fxOpts = none := by
    decide
  have hknown : gateKnownSpell fxCaster fxSpell fxOpts = none :=
    gateKnownSpell_of_known _ _ _ rfl rfl
  have hselfneg : gateSelfNegative fxCaster fxSpell .selfCast
      fxVictim fxOpts = none := by decide
  have hslot : gateCastSlot fxCaster fxOpts = none :=
    gateCastSlot_of_free _ _ rfl
  have hspellcd : gateSpellCooldown fxCaster fxSpell fxOpts 0
      emptyStore = none := by decide
  have hgcd : gateGcd fxCaster fxSpell fxOpts 0 = none := by decide
  have hshape : gateShapeshift fxCaster fxSpell fxOpts
      = none := by decide
  have hcombo : gateCombo fxCaster fxSpell .selfCast fxOpts
      = none := by decide
  have haura : gateAuraState20 fxSpell .selfCast fxVictim
      = none := gateAuraState20_of_other_state_pin
  have hbg : gateBattleground fxCtx fxCaster fxSpell fxOpts
      = none := gateBattleground_of_not_bg _ _ _ _ rfl
  have hscript : gateScriptHook fxCtx = none := rfl
  have hlevel : fxVictim.level = 10 := rfl
  simp [checkCast, gatesAfterSlot, hlevel, hres, hdead, hloc,
    hknown, hselfneg, hslot, hspellcd, hgcd, hshape, hpow,
    hcombo, haura, htgt, hbg, hscript]

/-- Precedence pin (EXC-GAT-2 CLOSED): dead beats
stunned — the dead verdict is recorded, not the control
code. -/
theorem checkCast_dead_first_pin :
    checkCast fxCtx
      { fxCaster with
        unitAlive := false, unitFlags := 0x0004_0000 }
      (some fxSpell) .selfCast fxVictim fxOpts 0 emptyStore
      = .failed failedCasterDead := by decide

/-- Precedence pin (EXC-GAT-2 CLOSED): a live spell
cooldown beats dead — `failedNotReady` is recorded, not
the dead code. -/
theorem checkCast_spellcd_before_dead_pin :
    checkCast fxCtx { fxCaster with unitAlive := false }
      (some fxSpell) .selfCast fxVictim fxOpts 0
      [(1, 100, timedEntry 8000)] = .failed failedNotReady := by
  decide

/-- Precedence pin (EXC-GAT-2 CLOSED): dead beats a live
GCD — `failedCasterDead` is recorded, not the cooldown
code. -/
theorem checkCast_dead_before_gcd_pin :
    checkCast fxCtx
      { fxCaster with unitAlive := false, gcdUntil := 1500 }
      (some fxSpell) .selfCast fxVictim fxOpts 0 emptyStore
      = .failed failedCasterDead := by decide

/-- Precedence pin (EXC-GAT-3 CLOSED, EXC-GAT-10
unknown-drop CLOSED): unknown beats stunned — silent
`.unknownSpell` is recorded, not the control code, since
the known gate runs before post-power control. -/
theorem checkCast_known_before_control_pin :
    checkCast fxCtx
      { fxCaster with
        unitFlags := 0x0004_0000, knowsRequested := false }
      (some fxSpell) .selfCast fxVictim fxOpts 0 emptyStore
      = .unknownSpell := by decide

/-- Reagent-carrying unit spell fixture (precedence pin). -/
def fxReagentSpell : SpellInfo :=
  { fxUnitSpell with reagents := [(5, 2)] }

/-- Precedence pin (EXC-GAT-4 CLOSED): a dead target beats
a missing reagent — targets are checked before items. The
requested row is seeded so the downrank lookup keeps
(an empty table would miss and arm a pending LOWLEVEL
that fires first post-579A, confounding the pin). -/
theorem checkCast_reagents_before_target_pin :
    checkCast { fxCtx with spellTable := [fxReagentSpell] } fxCaster
      (some fxReagentSpell)
      (.unit 2) { fxVictim with alive := false } fxOpts 0
      emptyStore = .failed failedBadTargets := by decide

end AzerothSpec.Gate
