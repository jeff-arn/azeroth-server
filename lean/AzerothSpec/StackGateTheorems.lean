import Mathlib.Tactic
import AzerothSpec.StackGate
import AzerothSpec.AuraTheorems

/-!
Aura stacking gate theorems (aura seam JEF-325, slice JEF-347) —
proven properties of the model in `AzerothSpec.StackGate`
(reqs P-AUR-1..P-AUR-10, P-AUR-14, P-AUR-15 in
`agent-docs/spec-mapping.md`).

Every theorem here is about the Lean model only. No result
assumes anything about Rust or C++ code: fidelity of the model
is established by the following golden-trace slice, not by extra
assumptions in this file. The audit for every theorem below lives
in `AzerothSpec.AuraStackAxiomAudit` (`#print axioms`).

Named exceptions `EXC-AUR-3..19, 25` stay named at their
model definitions and are never closed here. Where a theorem
pins one — elixirs never classified (EXC-AUR-13) — it
asserts the modeled Rust side only and says so. EXC-AUR-1
(no dose) and EXC-AUR-2 (refresh gates) are closed:
stacking reapplies dose (`doseHeld_pin`,
`gateStep_of_dose`), and the gate consults both shape
fields. EXC-AUR-23 (no slot/debuff-limit eviction) is
closed: the scan still reports the null slot on a full
input, but callers evict first (`limitEvict_pins`).
-/
namespace AzerothSpec.StackGate

/-- Fixture builder: an `APPLY_AURA` effect slot on a caster
target with the given aura type, base points, and base dice. -/
def aaEff (auraType : Nat) (basePoints : Int) (baseDice : Nat) :
    EffectInfo :=
  ⟨effectApplyAura, auraType, basePoints, baseDice,
    targetUnitCaster, 0, 0⟩

/-- Fixture builder: an `APPLY_AURA` effect slot on an enemy
target with the given aura type and base points. -/
def aaEffEnemy (auraType : Nat) (basePoints : Int) : EffectInfo :=
  ⟨effectApplyAura, auraType, basePoints, 0, targetUnitEnemy, 0, 0⟩

/-- Fixture builder: a spell row with every gate field at zero
except id, effects, and a 1000 ms precomputed duration. -/
def baseSpell (id : Nat) (effects : List EffectInfo) : SpellInfo where
  id := id
  dispel := 0
  attributes := 0
  attributesEx := 0
  attributesEx2 := 0
  attributesEx3 := 0
  interruptFlags := 0
  auraInterruptFlags := 0
  procCharges := 0
  baseLevel := 0
  stackAmount := 0
  effects := effects
  spellVisual := 0
  spellIconId := 0
  activeIconId := 0
  spellFamilyName := 0
  spellFamilyFlags := 0
  preventionType := 0
  custom := 0
  durationMs := 1000

/-- Fixture: rank-1 buff (MOD_STAT, base points 10). -/
def buffR1 : SpellInfo := baseSpell 100 [aaEff auraModStat 10 0]

/-- Fixture: rank-2 buff of the same chain (base points 20). -/
def buffR2 : SpellInfo := baseSpell 101 [aaEff auraModStat 20 0]

/-- Fixture: the rank chain over `buffR1`/`buffR2`. -/
def buffChains : List ChainNode := [⟨100, 100, 1⟩, ⟨101, 100, 2⟩]

/-- Fixture: a damage-over-time spell (PERIODIC_DAMAGE on an
enemy target), the P-AUR-10 coexistence shape. -/
def dotSpell : SpellInfo :=
  baseSpell 200 [aaEffEnemy Aura.auraPeriodicDamage 10]

/-- Fixture: a present held effect slot. The AU-seam state
content is irrelevant to the gate; only presence matters. -/
def fxHeld : Aura.EffectState := ⟨auraModStat, 0, 0, 0, 0, 0⟩

/-- Fixture: held effects with every slot present. -/
def heldAllPresent : List (Option Aura.EffectState) :=
  [some fxHeld, some fxHeld, some fxHeld]

/-- Fixture: held effects with no slot present (a partial /
effect-less holder). -/
def heldAllAbsent : List (Option Aura.EffectState) :=
  [none, none, none]

/-- Fixture: weak snare (MOD_DECREASE_SPEED -30). -/
def snareWeak : SpellInfo :=
  baseSpell 300 [aaEffEnemy auraModDecreaseSpeed (-30)]

/-- Fixture: strong snare (MOD_DECREASE_SPEED -50). -/
def snareStrong : SpellInfo :=
  baseSpell 301 [aaEffEnemy auraModDecreaseSpeed (-50)]

/-- Fixture: a paladin blessing (family 10, blessing flags). -/
def blessingSpell : SpellInfo :=
  { baseSpell 400 [aaEff auraModStat 10 0] with
    spellFamilyName := familyPaladin
    spellFamilyFlags := 0x10000100 }

/-- Fixture: a second paladin blessing of the same class. -/
def blessingSpell2 : SpellInfo :=
  { blessingSpell with id := 401 }

/-- Fixture: a paladin seal (family 10, seal flag). -/
def sealSpell : SpellInfo :=
  { baseSpell 410 [aaEff auraDummy 0 0] with
    spellFamilyName := familyPaladin
    spellFamilyFlags := 0x200 }

/-- Fixture: a second paladin seal. -/
def sealSpell2 : SpellInfo := { sealSpell with id := 411 }

/-- Fixture: a passive buff (PARTY-free), the JEF-536 arm-2 shape. -/
def passiveBuff : SpellInfo :=
  { baseSpell 500 [aaEff auraModStat 10 0] with
    attributes := attrPassive }

/-- Fixture: a seal-flagged death-item holder (JEF-536 arm-4 shape). -/
def deathSeal : SpellInfo :=
  { baseSpell 502 [aaEffEnemy auraChannelDeathItem 10] with
    spellFamilyName := familyPaladin
    spellFamilyFlags := 0x200 }

/-- Fixture: a spell store covering the fixtures above. -/
def gateStore : List SpellInfo :=
  [buffR1, buffR2, dotSpell, snareWeak, snareStrong, blessingSpell,
   blessingSpell2, sealSpell, sealSpell2, passiveBuff, deathSeal]

/-- Fixture builder: one held aura of `(spell, caster)` with a
single present effect, half its duration spent. -/
def mkHeld (spell caster : Nat) : Held where
  base := ⟨spell, caster, 500, 1000,
    [some ⟨Aura.auraPeriodicDamage, 10, 0, 100, 100, 0⟩]⟩
  slot := 0
  positive := true
  cancelable := true
  stack := 1
  affected := true
  score := 0
  applyTime := 0

/-! ## Recorded constants and bit tests -/

/-- The effect/aura ids, attribute bits, and slot bounds the
gate reads. -/
theorem gate_constants :
    effectApplyAura = 6 ∧ effectHeal = 10 ∧
      effectPersistentAreaAura = 27 ∧ effectApplyAreaAuraParty = 35 ∧
      auraModStat = 29 ∧ auraModDecreaseSpeed = 33 ∧
      auraChannelDeathItem = 86 ∧ attrPassive = 0x40 ∧
      attrDoNotDisplay = 0x80 ∧ attrEx3DotStackingRule = 0x80 ∧
      customAllowStackBetweenCaster = 0x1 ∧
      customSeparateAuraPerCaster = 0x1000 ∧
      maxPositiveAuras = 32 ∧ maxAuras = 48 ∧ nullAuraSlot = 0xFF ∧
      attrEx2AllowDeadTarget = 0x1 ∧ attrEx3OnlyOnGhosts = 0x1000 ∧
      attrEx3AllowAuraWhileDead = 0x100000 ∧
      deathOnlySpellId = 2584 ∧ effectDummy = 3 ∧
      auraAddFlatModifier = 107 ∧ auraAddPctModifier = 108 ∧
      attrExAuraUnique = 0x800 ∧
      resurrectionSicknessSpellId = 15007 ∧ familyUnused = 2 ∧
      familyDruid = 7 ∧ familyRogue = 8 ∧ familyPotion = 13 :=
  ⟨rfl, rfl, rfl, rfl, rfl, rfl, rfl, rfl, rfl, rfl, rfl, rfl, rfl,
   rfl, rfl, rfl, rfl, rfl, rfl, rfl, rfl, rfl, rfl, rfl, rfl,
   rfl, rfl, rfl⟩

/-- `hasBit` is exactly the nonzero masked-word test. -/
theorem hasBit_iff {flags mask : Nat} :
    hasBit flags mask = true ↔ flags &&& mask ≠ 0 := by
  simp [hasBit]

/-- A set bit reads true; a clear disjoint bit reads false. -/
theorem hasBit_pins :
    hasBit 0x42 attrPassive = true ∧ hasBit 0x42 attrDoNotDisplay =
      false ∧ hasBit 0 (0x42) = false ∧ hasBit 0x42 0 = false := by
  decide

/-- The combined-mask tests the gate uses are disjunctions of the
single-bit tests: a masked word is nonzero exactly when some
part is. -/
theorem hasBit_or {flags a b : Nat} :
    hasBit flags (a ||| b) = (hasBit flags a || hasBit flags b) := by
  unfold hasBit
  have h : (flags &&& (a ||| b)) = (flags &&& a) ||| (flags &&& b) :=
    Nat.and_or_distrib_left flags a b
  rw [h]
  cases ha : flags &&& a <;> cases hb : flags &&& b <;> simp_all

/-! ## Spell rows: slot reads and store lookup -/

/-- `specificCode` is injective: trace codes name one class
each. -/
theorem specificCode_injective :
    Function.Injective specificCode := by
  intro a b h
  cases a <;> cases b <;> simp_all [specificCode]

/-- `specificCode` boundary pins, including the 17/18 gap before
`wellFed`. -/
theorem specificCode_pins :
    specificCode .normal = 0 ∧ specificCode .flaskElixir = 16 ∧
      specificCode .wellFed = 19 ∧ specificCode .snare = 24 := by
  decide

/-- An in-range slot read returns that slot. -/
theorem effectAt_in_range {s : SpellInfo} {i : Nat} {e : EffectInfo}
    (h : s.effects[i]? = some e) : effectAt s i = e := by
  simp [effectAt, h]

/-- A slot read past the end is the zero slot (DBC zero fill). -/
theorem effectAt_past_end {s : SpellInfo} {i : Nat}
    (h : s.effects[i]? = none) : effectAt s i = zeroEffect := by
  simp [effectAt, h]

/-- A spell with no effects reads the zero slot everywhere. -/
theorem effectAt_of_no_effects {s : SpellInfo} (h : s.effects = [])
    (i : Nat) : effectAt s i = zeroEffect := by
  simp [effectAt, h]

/-- Store lookup finds the head row by its id. -/
theorem lookupSpell_head (s : SpellInfo) (rest : List SpellInfo) :
    lookupSpell (s :: rest) s.id = some s := by
  simp [lookupSpell]

/-- Store lookup skips a non-matching head row. -/
theorem lookupSpell_tail {s : SpellInfo} {sid : Nat}
    (rest : List SpellInfo) (h : s.id ≠ sid) :
    lookupSpell (s :: rest) sid = lookupSpell rest sid := by
  simp [lookupSpell, h]

/-- Store lookup on the empty store misses. -/
theorem lookupSpell_nil (sid : Nat) :
    lookupSpell [] sid = none := rfl

/-- A found row carries the requested id and sits in the
store. -/
theorem lookupSpell_some {store : List SpellInfo} {sid : Nat}
    {s : SpellInfo} (h : lookupSpell store sid = some s) :
    s.id = sid ∧ s ∈ store := by
  have hmem : s ∈ store :=
    List.mem_of_find?_eq_some h
  refine ⟨?_, hmem⟩
  have hp := List.find?_some h
  simpa using hp

/-- No row of that id in the store means lookup misses. -/
theorem lookupSpell_none_of_not_mem {store : List SpellInfo}
    {sid : Nat} (h : ∀ s ∈ store, s.id ≠ sid) :
    lookupSpell store sid = none := by
  simp only [lookupSpell, List.find?_eq_none]
  intro s hs
  simpa using h s hs

/-! ## Positivity: targets, effects, spells -/

/-- Enemy-target membership, the full six-mode list. -/
theorem isEnemyTarget_iff {t : Nat} :
    isEnemyTarget t = true ↔
      t = targetUnitEnemy ∨ t = 15 ∨ t = 16 ∨ t = 24 ∨ t = 28 ∨
        t = 53 := by
  simp [isEnemyTarget, or_assoc]

/-- Caster and neutral targets are not enemy-shaped. -/
theorem isEnemyTarget_pins :
    isEnemyTarget targetUnitCaster = false ∧ isEnemyTarget 0 = false ∧
      isEnemyTarget 22 = false ∧ isEnemyTarget 53 = true := by
  decide

/-- An enemy A mode is a negative target whatever B says. -/
theorem isPositiveTarget_of_enemy {a b : Nat}
    (h : isEnemyTarget a = true) : isPositiveTarget a b = false := by
  simp [isPositiveTarget, h]

/-- Mode 22 is positive exactly for the party/friend/script B
modes. -/
theorem isPositiveTarget_22 {b : Nat} :
    isPositiveTarget 22 b = (b = 33 || b = 30 || b = 7) := by
  simp [isPositiveTarget, isEnemyTarget, targetUnitEnemy]

/-- A nonzero B recurses once: positive exactly when B is not
enemy-shaped and not 22. -/
theorem isPositiveTarget_of_b_nonzero {a b : Nat}
    (ha : isEnemyTarget a = false) (ha22 : a ≠ 22) (hb : b ≠ 0) :
    isPositiveTarget a b =
      (!isEnemyTarget b && decide (b ≠ 22)) := by
  simp [isPositiveTarget, ha, ha22, hb]

/-- With no veto in play the target is positive. -/
theorem isPositiveTarget_default {a : Nat}
    (ha : isEnemyTarget a = false) (ha22 : a ≠ 22) :
    isPositiveTarget a 0 = true := by
  simp [isPositiveTarget, ha, ha22]

/-- Target pins: caster positive, enemy negative. -/
theorem isPositiveTarget_pins :
    isPositiveTarget targetUnitCaster 0 = true ∧
      isPositiveTarget targetUnitEnemy 0 = false ∧
      isPositiveTarget 22 30 = true ∧
      isPositiveTarget 22 6 = false := by
  decide

/-- `simpleValue` is base points plus base dice. -/
theorem simpleValue_eq (s : SpellInfo) (i : Nat) :
    simpleValue s i =
      (effectAt s i).basePoints + ((effectAt s i).baseDice : Int) :=
  rfl

/-- The custom positive override wins over every other arm,
the custom negative override next. -/
theorem isPositiveEffect_custom {s : SpellInfo} (i : Nat)
    (h : hasBit s.custom customPositive = true) :
    isPositiveEffect s i = true := by
  simp [isPositiveEffect, h]

/-- See `isPositiveEffect_custom`: with both custom bits set
the positive override still wins, since Rust tests it first. -/
theorem isPositiveEffect_custom_negative {s : SpellInfo} (i : Nat)
    (hpos : hasBit s.custom customPositive = false)
    (h : hasBit s.custom customNegative = true) :
    isPositiveEffect s i = false := by
  simp [isPositiveEffect, hpos, h]

/-- A HEAL effect is positive. -/
theorem isPositiveEffect_heal_pin :
    isPositiveEffect
      (baseSpell 1 [⟨effectHeal, 0, 0, 0, targetUnitEnemy, 0, 0⟩])
      0 = true := by
  decide

/-- A MOD_STAT effect with a negative simple value is negative;
the same slot at zero falls to the target test. -/
theorem isPositiveEffect_stat_pins :
    isPositiveEffect (baseSpell 1 [aaEff auraModStat (-5) 0]) 0 =
      false ∧
    isPositiveEffect (baseSpell 1 [aaEff auraModStat 0 0]) 0 =
      true := by
  decide

/-- The debuff-attribute veto: a positive-target effect of a
spell carrying AURA_IS_DEBUFF is negative. -/
theorem isPositiveEffect_debuff_veto_pin :
    isPositiveEffect
      ({ baseSpell 1 [aaEff auraModStat 5 0] with
          attributes := attrAuraIsDebuff }) 0 = false := by
  decide

/-- An enemy-target effect with no early arm is negative. -/
theorem isPositiveEffect_enemy_target_pin :
    isPositiveEffect dotSpell 0 = false := by
  decide

/-- A spell with no nonempty effect is positive (the `all` is
vacuous over empty slots). -/
theorem isPositiveSpell_of_no_effects {s : SpellInfo}
    (h : s.effects = []) : isPositiveSpell s = true := by
  simp [isPositiveSpell, effectAt_of_no_effects h, zeroEffect]

/-- The fixture buff is a positive spell; the fixture DoT is
not. -/
theorem isPositiveSpell_pins :
    isPositiveSpell buffR1 = true ∧ isPositiveSpell dotSpell =
      false := by
  decide

/-! ## Shape predicates -/

/-- Channeled reads either AttributesEx channeled bit. -/
theorem isChanneled_iff {s : SpellInfo} :
    isChanneled s = true ↔ hasBit s.attributesEx (0x4 ||| 0x40) =
      true := by
  simp [isChanneled]

/-- Channeled pins: each bit alone suffices; no bit, no channel. -/
theorem isChanneled_pins :
    isChanneled ({ baseSpell 1 [] with attributesEx := 0x4 }) =
      true ∧
    isChanneled ({ baseSpell 1 [] with attributesEx := 0x40 }) =
      true ∧
    isChanneled (baseSpell 1 []) = false := by
  decide

/-- `hasAuraType` tests the aura name on any slot. -/
theorem hasAuraType_iff {s : SpellInfo} {t : Nat} :
    hasAuraType s t = true ↔
      ∃ e ∈ s.effects, e.applyAuraName = t := by
  simp [hasAuraType, List.any_eq_true]

/-- A single-aura shape needs the type present and no other
APPLY_AURA type beside it. -/
theorem hasSingleAura_pins :
    hasSingleAura snareWeak auraModDecreaseSpeed = true ∧
    hasSingleAura (baseSpell 1
      [aaEffEnemy auraModDecreaseSpeed (-30),
       aaEffEnemy auraModRoot (-1)]) auraModDecreaseSpeed = false ∧
    hasSingleAura (baseSpell 1 []) auraModDecreaseSpeed = false := by
  decide

/-- Seal and elemental-shield shape pins (U-AUR-3: seal is
the Rust shape, uncompared against C++; the shield is the
C++ `IsElementalShield` shape — T2 proc 23552 or Lightning
Shield bit 10, family-blind). -/
theorem seal_and_shield_pins :
    isSealSpell sealSpell = true ∧ isSealSpell blessingSpell = false ∧
      isElementalShield (baseSpell 23552 []) = true ∧
      isElementalShield
        ({ baseSpell 500 [] with
          spellFamilyName := familyShaman
          spellFamilyFlags := 0x400 }) = true ∧
      isElementalShield
        ({ baseSpell 500 [] with spellFamilyFlags := 0x400 }) = true ∧
      isElementalShield
        ({ baseSpell 1064 [] with
          spellFamilyName := familyShaman
          spellFamilyFlags := 0x142 }) = false ∧
      isElementalShield (baseSpell 500 []) = false := by
  decide

/-! ## P-AUR-15 classification (`spellSpecific`) -/

/-- The family arms never return an elixir class: every `some`
leaf of `specificByFamily` names a non-elixir constructor. -/
theorem specificByFamily_ne_elixir {s : SpellInfo}
    {x : SpellSpecific} (hf : specificByFamily s = some x) :
    x ≠ .battleElixir ∧ x ≠ .guardianElixir ∧
      x ≠ .flaskElixir := by
  unfold specificByFamily at hf
  by_cases h0 : s.spellFamilyName = familyGeneric
  · rw [ite_eq_left h0] at hf
    by_cases h1 : s.id = 13161
    · rw [ite_eq_left h1] at hf
      cases hf
      exact ⟨by decide, by decide, by decide⟩
    · rw [ite_eq_right h1] at hf
      by_cases h2 : hasBit s.auraInterruptFlags
          auraInterruptStandingCancels = true
      · rw [ite_eq_left h2] at hf
        dsimp only at hf
        by_cases h3 : (s.effects.any (fun eff =>
              eff.applyAuraName = auraModRegen ||
              eff.applyAuraName = auraObsModHealth) &&
            s.effects.any (fun eff =>
              eff.applyAuraName = auraModPowerRegen ||
              eff.applyAuraName = auraObsModMana)) = true
        · rw [ite_eq_left h3] at hf
          cases hf
          exact ⟨by decide, by decide, by decide⟩
        · rw [ite_eq_right h3] at hf
          by_cases h4 : s.effects.any (fun eff =>
              eff.applyAuraName = auraModRegen ||
              eff.applyAuraName = auraObsModHealth) = true
          · rw [ite_eq_left h4] at hf
            cases hf
            exact ⟨by decide, by decide, by decide⟩
          · rw [ite_eq_right h4] at hf
            by_cases h5 : s.effects.any (fun eff =>
                eff.applyAuraName = auraModPowerRegen ||
                eff.applyAuraName = auraObsModMana) = true
            · rw [ite_eq_left h5] at hf
              cases hf
              exact ⟨by decide, by decide, by decide⟩
            · rw [ite_eq_right h5] at hf
              cases hf
      · rw [ite_eq_right h2] at hf
        by_cases h3 : hasBit s.attributesEx2
            attrEx2RetainItemCast = true
        · rw [ite_eq_left h3] at hf
          cases hf
          exact ⟨by decide, by decide, by decide⟩
        · rw [ite_eq_right h3] at hf
          cases hf
  · rw [ite_eq_right h0] at hf
    by_cases h1 : s.spellFamilyName = familyMage
    · rw [ite_eq_left h1] at hf
      by_cases h2 : hasBit s.spellFamilyFlags 0x12000000 = true
      · rw [ite_eq_left h2] at hf
        cases hf
        exact ⟨by decide, by decide, by decide⟩
      · rw [ite_eq_right h2] at hf
        by_cases h3 : ((effectAt s 0).applyAuraName =
            auraModConfuse && s.preventionType = 1) = true
        · rw [ite_eq_left h3] at hf
          cases hf
          exact ⟨by decide, by decide, by decide⟩
        · rw [ite_eq_right h3] at hf
          cases hf
    · rw [ite_eq_right h1] at hf
      by_cases h2 : s.spellFamilyName = familyWarrior
      · rw [ite_eq_left h2] at hf
        by_cases h3 : hasBit s.spellFamilyFlags
            0x8000010000 = true
        · rw [ite_eq_left h3] at hf
          cases hf
          exact ⟨by decide, by decide, by decide⟩
        · rw [ite_eq_right h3] at hf
          cases hf
      · rw [ite_eq_right h2] at hf
        by_cases h3 : s.spellFamilyName = familyWarlock
        · rw [ite_eq_left h3] at hf
          by_cases h4 : s.dispel = 2
          · rw [ite_eq_left h4] at hf
            cases hf
            exact ⟨by decide, by decide, by decide⟩
          · rw [ite_eq_right h4] at hf
            cases hf
        · rw [ite_eq_right h3] at hf
          by_cases h4 : s.spellFamilyName = familyPriest
          · rw [ite_eq_left h4] at hf
            by_cases h5 : (hasBit s.attributes
                attrAllowWhileSitting &&
              hasBit s.interruptFlags interruptFlagCombat &&
              (s.spellIconId = 52 || s.spellIconId = 79)) = true
            · rw [ite_eq_left h5] at hf
              cases hf
              exact ⟨by decide, by decide, by decide⟩
            · rw [ite_eq_right h5] at hf
              cases hf
          · rw [ite_eq_right h4] at hf
            by_cases h5 : s.spellFamilyName = familyHunter
            · rw [ite_eq_left h5] at hf
              by_cases h6 : s.dispel = 4
              · rw [ite_eq_left h6] at hf
                cases hf
                exact ⟨by decide, by decide, by decide⟩
              · rw [ite_eq_right h6] at hf
                by_cases h7 : (s.activeIconId = 122 &&
                    s.id ≠ 75) = true
                · rw [ite_eq_left h7] at hf
                  cases hf
                  exact ⟨by decide, by decide, by decide⟩
                · rw [ite_eq_right h7] at hf
                  cases hf
            · rw [ite_eq_right h5] at hf
              by_cases h6 : s.spellFamilyName = familyPaladin
              · rw [ite_eq_left h6] at hf
                by_cases h7 : isSealSpell s = true
                · rw [ite_eq_left h7] at hf
                  cases hf
                  exact ⟨by decide, by decide, by decide⟩
                · rw [ite_eq_right h7] at hf
                  by_cases h8 : hasBit s.spellFamilyFlags
                      0x10000100 = true
                  · rw [ite_eq_left h8] at hf
                    cases hf
                    exact ⟨by decide, by decide, by decide⟩
                  · rw [ite_eq_right h8] at hf
                    by_cases h9 : (hasBit s.spellFamilyFlags
                        0x20180400 && s.baseLevel ≠ 0) = true
                    · rw [ite_eq_left h9] at hf
                      cases hf
                      exact ⟨by decide, by decide, by decide⟩
                    · rw [ite_eq_right h9] at hf
                      by_cases h10 : (s.spellIconId = 561 &&
                          s.spellVisual = 5652) = true
                      · rw [ite_eq_left h10] at hf
                        cases hf
                        exact ⟨by decide, by decide, by decide⟩
                      · rw [ite_eq_right h10] at hf
                        by_cases h11 : s.effects.any (fun eff =>
                            eff.effect =
                              effectApplyAreaAuraParty) = true
                        · rw [ite_eq_left h11] at hf
                          cases hf
                          exact ⟨by decide, by decide, by decide⟩
                        · rw [ite_eq_right h11] at hf
                          cases hf
              · rw [ite_eq_right h6] at hf
                by_cases h7 : (s.spellFamilyName = familyShaman &&
                    isElementalShield s) = true
                · rw [ite_eq_left h7] at hf
                  cases hf
                  exact ⟨by decide, by decide, by decide⟩
                · rw [ite_eq_right h7] at hf
                  cases hf

/-- EXC-AUR-13 pin (modeled Rust side): no spell ever classifies
as an elixir — the `spell_elixir` table is never loaded, so the
three elixir classes are unreachable. -/
theorem spellSpecific_ne_elixir (s : SpellInfo) :
    spellSpecific s ≠ .battleElixir ∧
      spellSpecific s ≠ .guardianElixir ∧
      spellSpecific s ≠ .flaskElixir := by
  rw [spellSpecific]
  cases hf : specificByFamily s with
  | some x => exact specificByFamily_ne_elixir hf
  | none =>
    by_cases h0 : (s.spellVisual = 130 && s.spellIconId = 89) = true
    · rw [ite_eq_left h0]
      exact ⟨by decide, by decide, by decide⟩
    · rw [ite_eq_right h0]
      by_cases h1 : ((hasAuraType s auraTrackCreatures ||
          hasAuraType s auraTrackResources ||
          hasAuraType s auraTrackStealthed) &&
        (hasBit s.attributesEx attrExNoAutocastAi ||
          hasBit s.attributes attrAllowWhileMounted)) = true
      · rw [ite_eq_left h1]
        exact ⟨by decide, by decide, by decide⟩
      · rw [ite_eq_right h1]
        by_cases h2 : (hasSingleAura s auraModMeleeHaste &&
            s.effects.any (fun eff =>
              eff.applyAuraName = auraModMeleeHaste &&
              eff.basePoints < 0)) = true
        · rw [ite_eq_left h2]
          exact ⟨by decide, by decide, by decide⟩
        · rw [ite_eq_right h2]
          by_cases h3 : (hasSingleAura s auraModDecreaseSpeed &&
              !hasBit s.attributesEx attrExPreventsAnim) = true
          · rw [ite_eq_left h3]
            exact ⟨by decide, by decide, by decide⟩
          · rw [ite_eq_right h3]
            exact ⟨by decide, by decide, by decide⟩

/-- Family-arm pins, generic family: Aspect of the Beast,
food/drink by regen shapes under the standing-cancel bit, and
the retain-item-cast wellFed arm. -/
theorem spellSpecific_generic_pins :
    spellSpecific (baseSpell 13161 []) = .aspect ∧
    spellSpecific
      ({ baseSpell 1 [aaEff auraModRegen 0 0] with
        auraInterruptFlags := auraInterruptStandingCancels }) =
      .food ∧
    spellSpecific
      ({ baseSpell 1 [aaEff auraModPowerRegen 0 0] with
        auraInterruptFlags := auraInterruptStandingCancels }) =
      .drink ∧
    spellSpecific
      ({ baseSpell 1 [aaEff auraModRegen 0 0,
          aaEff auraModPowerRegen 0 0] with
        auraInterruptFlags := auraInterruptStandingCancels }) =
      .foodAndDrink ∧
    spellSpecific
      ({ baseSpell 1 [] with
        attributesEx2 := attrEx2RetainItemCast }) = .wellFed := by
  decide

/-- Family-arm pins, class families: mage armor and polymorph,
warrior shout, warlock curse, priest wellFed, hunter sting and
aspect. -/
theorem spellSpecific_family_pins :
    spellSpecific
      ({ baseSpell 1 [] with
        spellFamilyName := familyMage
        spellFamilyFlags := 0x12000000 }) = .mageArmor ∧
    spellSpecific
      ({ baseSpell 1 [aaEff auraModConfuse 0 0] with
        spellFamilyName := familyMage
        preventionType := 1 }) = .magePolymorph ∧
    spellSpecific
      ({ baseSpell 1 [] with
        spellFamilyName := familyWarrior
        spellFamilyFlags := 0x8000010000 }) = .positiveShout ∧
    spellSpecific
      ({ baseSpell 1 [] with
        spellFamilyName := familyWarlock
        dispel := 2 }) = .curse ∧
    spellSpecific
      ({ baseSpell 1 [] with
        spellFamilyName := familyPriest
        attributes := attrAllowWhileSitting
        interruptFlags := interruptFlagCombat
        spellIconId := 52 }) = .wellFed ∧
    spellSpecific
      ({ baseSpell 1 [] with
        spellFamilyName := familyHunter
        dispel := 4 }) = .sting ∧
    spellSpecific
      ({ baseSpell 1 [] with
        spellFamilyName := familyHunter
        activeIconId := 122 }) = .aspect := by
  decide

/-- Family-arm pins, paladin and shaman: seal before blessing
before judgement before party aura; the elemental shield. -/
theorem spellSpecific_paladin_shaman_pins :
    spellSpecific sealSpell = .seal ∧
    spellSpecific blessingSpell = .blessing ∧
    spellSpecific
      ({ baseSpell 1 [] with
        spellFamilyName := familyPaladin
        spellFamilyFlags := 0x20180400
        baseLevel := 1 }) = .judgement ∧
    spellSpecific
      ({ baseSpell 1 [⟨effectApplyAreaAuraParty, auraDummy, 0, 0,
          targetUnitCaster, 0, 0⟩] with
        spellFamilyName := familyPaladin }) = .aura ∧
    spellSpecific
      ({ baseSpell 23552 [] with
        spellFamilyName := familyShaman }) = .elementalShield := by
  decide

/-- Family-blind tail pins: warlock armor visual pair, tracker,
single negative haste, single snare, and the normal default. -/
theorem spellSpecific_tail_pins :
    spellSpecific
      ({ baseSpell 1 [] with
        spellFamilyName := 1
        spellVisual := 130
        spellIconId := 89 }) = .warlockArmor ∧
    spellSpecific
      ({ baseSpell 1 [aaEff auraTrackCreatures 0 0] with
        spellFamilyName := 1
        attributesEx := attrExNoAutocastAi }) = .tracker ∧
    spellSpecific
      (baseSpell 1 [aaEffEnemy auraModMeleeHaste (-10)]) =
      .negativeHaste ∧
    spellSpecific snareWeak = .snare ∧
    spellSpecific (baseSpell 1 []) = .normal ∧
    spellSpecific buffR1 = .normal := by
  decide

/-- The snare tail test is vetoed by PREVENTS_ANIM: the same
snare shape with the bit set stays normal. -/
theorem spellSpecific_snare_veto_pin :
    spellSpecific
      ({ snareWeak with attributesEx := attrExPreventsAnim }) =
      .normal := by
  decide

/-! ## P-AUR-6/P-AUR-7 exclusivity tables -/

/-- The per-target table is symmetric: the displacement
relation between two classes does not depend on which side is
new. -/
theorem isSingleFromPerTarget_comm (a b : SpellSpecific) :
    isSingleFromPerTarget a b = isSingleFromPerTarget b a := by
  cases a <;> cases b <;> rfl

/-- Per-target self-pairs: a class gates against itself exactly
for the fifteen listed classes. -/
theorem isSingleFromPerTarget_self (a : SpellSpecific) :
    isSingleFromPerTarget a a = true ↔
      a ∈ ([.seal, .tracker, .warlockArmor, .mageArmor,
        .elementalShield, .magePolymorph, .wellFed,
        .negativeHaste, .snare, .battleElixir, .guardianElixir,
        .flaskElixir, .food, .drink, .foodAndDrink] :
        List SpellSpecific) := by
  cases a <;> simp [isSingleFromPerTarget]

/-- EXC-AUR-6 pin (closed by the JEF-534 arm 1 fix):
`wellFed` gates against itself, and never against food
(`SpellEntry.h:153-168` — the cross arms are absent). -/
theorem isSingleFromPerTarget_wellFed :
    isSingleFromPerTarget .wellFed .wellFed = true ∧
    isSingleFromPerTarget .wellFed .food = false ∧
    isSingleFromPerTarget .wellFed .drink = false ∧
    isSingleFromPerTarget .food .wellFed = false := by
  decide

/-- The normal class never gates per-target. -/
theorem isSingleFromPerTarget_normal (b : SpellSpecific) :
    isSingleFromPerTarget .normal b = false := rfl

/-- Elixir cross-pairs (unreachable classes, EXC-AUR-13, but the
ported C++ table shape): flask displaces both elixir kinds; the
two elixir kinds do not displace each other. -/
theorem isSingleFromPerTarget_elixir_pins :
    isSingleFromPerTarget .battleElixir .flaskElixir = true ∧
    isSingleFromPerTarget .battleElixir .guardianElixir = false ∧
    isSingleFromPerTarget .flaskElixir .guardianElixir = true := by
  decide

/-- Food cross-pairs: eating and drinking coexist, and
food-and-drink displaces both. -/
theorem isSingleFromPerTarget_food_pins :
    isSingleFromPerTarget .food .drink = false ∧
    isSingleFromPerTarget .food .foodAndDrink = true ∧
    isSingleFromPerTarget .foodAndDrink .drink = true := by
  decide

/-- The per-target-per-caster table is symmetric. -/
theorem isSingleFromPerTargetPerCaster_comm (a b : SpellSpecific) :
    isSingleFromPerTargetPerCaster a b =
      isSingleFromPerTargetPerCaster b a := by
  cases a <;> cases b <;> rfl

/-- Per-caster self-pairs: the seven listed classes. -/
theorem isSingleFromPerTargetPerCaster_self (a : SpellSpecific) :
    isSingleFromPerTargetPerCaster a a = true ↔
      a ∈ ([.blessing, .aura, .sting, .curse, .aspect,
        .positiveShout, .judgement] : List SpellSpecific) := by
  cases a <;> simp [isSingleFromPerTargetPerCaster]

/-- Per-caster pairs are same-class only: two different listed
classes never gate against each other. -/
theorem isSingleFromPerTargetPerCaster_cross_pin :
    isSingleFromPerTargetPerCaster .blessing .curse = false ∧
    isSingleFromPerTargetPerCaster .seal .seal = false := by
  decide

/-- The ranks-per-target table is symmetric. -/
theorem isSingleRanksPerTarget_comm (a b : SpellSpecific) :
    isSingleRanksPerTarget a b = isSingleRanksPerTarget b a := by
  cases a <;> cases b <;> rfl

/-- Ranks self-pairs: the five listed classes. Sting and
positiveShout are per-caster classes but not ranks classes, so
their cross-caster holders coexist. -/
theorem isSingleRanksPerTarget_self (a : SpellSpecific) :
    isSingleRanksPerTarget a a = true ↔
      a ∈ ([.blessing, .aura, .curse, .aspect, .judgement] :
        List SpellSpecific) := by
  cases a <;> simp [isSingleRanksPerTarget]

/-- See `isSingleRanksPerTarget_self`. -/
theorem isSingleRanksPerTarget_sting_shout_pins :
    isSingleRanksPerTarget .sting .sting = false ∧
    isSingleRanksPerTarget .positiveShout .positiveShout = false ∧
    isSingleFromPerTargetPerCaster .sting .sting = true := by
  decide

/-! ## Rank and strength compares -/

/-- Same spell: rank difference is zero. -/
theorem compareAuraRanks_self (s : SpellInfo) :
    compareAuraRanks s s = 0 := by
  simp [compareAuraRanks]

/-- Same id on different rows: still zero — the compare never
looks at effects. -/
theorem compareAuraRanks_same_id {a b : SpellInfo}
    (h : a.id = b.id) : compareAuraRanks a b = 0 := by
  simp [compareAuraRanks, h]

/-- Buff rank pins: rank 2 over rank 1 reads +10, the reverse
-10 (first shared slot, base-points difference). -/
theorem compareAuraRanks_buff_pins :
    compareAuraRanks buffR2 buffR1 = 10 ∧
      compareAuraRanks buffR1 buffR2 = -10 := by
  decide

/-- Debuff ranks flip: with both simple values negative, the
more negative base reads stronger (+10 for -20 over -10). -/
theorem compareAuraRanks_negative_flip_pin :
    compareAuraRanks (baseSpell 500 [aaEff auraModStat (-20) 0])
        (baseSpell 501 [aaEff auraModStat (-10) 0]) = 10 ∧
    compareAuraRanks (baseSpell 501 [aaEff auraModStat (-10) 0])
        (baseSpell 500 [aaEff auraModStat (-20) 0]) = -10 := by
  decide

/-- Only the FIRST shared slot decides: a stronger second slot
cannot rescue a weaker first slot. -/
theorem compareAuraRanks_first_slot_pin :
    compareAuraRanks
        (baseSpell 500 [aaEff auraModStat 5 0,
          aaEff auraModStat 100 0])
        (baseSpell 501 [aaEff auraModStat 10 0,
          aaEff auraModStat 0 0]) = -5 := by
  decide

/-- A first slot with different effect ids is skipped; the
second shared slot decides. -/
theorem compareAuraRanks_skip_slot_pin :
    compareAuraRanks
        (baseSpell 500 [⟨effectHeal, 0, 0, 0, targetUnitCaster, 0, 0⟩,
          aaEff auraModStat 30 0])
        (baseSpell 501 [aaEff auraModStat 10 0,
          aaEff auraModStat 10 0]) = 20 := by
  decide

/-- No shared nonempty effect slot: zero (unranked against each
other — no gate can block on this compare). -/
theorem compareAuraRanks_no_shared_pin :
    compareAuraRanks
        (baseSpell 500 [⟨effectHeal, 0, 0, 0, targetUnitCaster, 0, 0⟩])
        (baseSpell 501 [aaEff auraModStat 10 0]) = 0 := by
  decide

/-- The rank scan over no slots finds nothing. -/
theorem rankDiffAt_nil (a b : SpellInfo) :
    rankDiffAt a b [] = none := rfl

/-- The same spell never wins the strength compare. -/
theorem compareSpellSpecificAuras_self (s : SpellInfo) :
    compareSpellSpecificAuras s s = false := by
  simp [compareSpellSpecificAuras]

/-- Snare strength pins: -50 displaces -30; -30 cannot displace
-50. -/
theorem compareSpellSpecificAuras_snare_pins :
    compareSpellSpecificAuras snareStrong snareWeak = true ∧
      compareSpellSpecificAuras snareWeak snareStrong = false := by
  decide

/-- Equal strength falls to the duration tiebreak: at least the
held duration qualifies, strictly less does not. -/
theorem compareSpellSpecificAuras_duration_tiebreak_pins :
    compareSpellSpecificAuras
        ({ snareWeak with id := 302, durationMs := 2000 })
        snareWeak = true ∧
    compareSpellSpecificAuras
        ({ snareWeak with id := 302, durationMs := 500 })
        snareWeak = false ∧
    compareSpellSpecificAuras
        ({ snareWeak with id := 302 }) snareWeak = true := by
  decide

/-- Against a nonnegative held base, larger wins and smaller
loses. -/
theorem compareSpellSpecificAuras_nonneg_pins :
    compareSpellSpecificAuras
        (baseSpell 500 [aaEff auraModStat 20 0])
        (baseSpell 501 [aaEff auraModStat 10 0]) = true ∧
    compareSpellSpecificAuras
        (baseSpell 500 [aaEff auraModStat 5 0])
        (baseSpell 501 [aaEff auraModStat 10 0]) = false := by
  decide

/-- A shared slot needs the same APPLY_AURA aura type on both
sides; different types never qualify. -/
theorem compareSpellSpecificAuras_type_mismatch_pin :
    compareSpellSpecificAuras
        (baseSpell 500 [aaEffEnemy auraModRoot (-50)])
        snareWeak = false := by
  decide

/-! ## Rank chains -/

/-- Chain lookup finds fixture rows and misses unknown ids. -/
theorem chainNode_pins :
    chainNode buffChains 100 = some ⟨100, 100, 1⟩ ∧
      chainNode buffChains 101 = some ⟨101, 100, 2⟩ ∧
      chainNode buffChains 999 = none := by
  decide

/-- Identical ids are chained outright, chain table or not. -/
theorem sameChain_refl (chains : List ChainNode) (a : Nat) :
    sameChain chains a a = true := by
  simp [sameChain]

/-- Same-chain pins: shared head chains; EXC-AUR-8 (modeled Rust
side) two ids with no chain rows are unrelated however their
rows look. -/
theorem sameChain_pins :
    sameChain buffChains 100 101 = true ∧
      sameChain buffChains 100 999 = false ∧
      sameChain [] 100 101 = false := by
  decide

/-- The chain relation is symmetric. -/
theorem sameChain_comm (chains : List ChainNode) (a b : Nat) :
    sameChain chains a b = sameChain chains b a := by
  unfold sameChain
  by_cases h : a = b
  · subst h
    simp
  · have hba : b ≠ a := fun hb => h hb.symm
    simp only [h, hba, ite_false]
    cases chainNode chains a <;> cases chainNode chains b <;>
      simp [eq_comm]

/-! ## P-AUR-8 buff shape, P-AUR-3 stacking list, triggers, HoT -/

/-- Buff-shape pins: the fixture buff qualifies; a periodic-only
positive spell and an effect-free spell do not (EXC-AUR-7: their
rank chains never enter the buff compare). -/
theorem isRankReplacementShaped_pins :
    isRankReplacementShaped buffR1 = true ∧
    isRankReplacementShaped dotSpell = false ∧
    isRankReplacementShaped
      (baseSpell 1 [aaEff Aura.auraPeriodicHeal 10 0]) = false ∧
    isRankReplacementShaped (baseSpell 1 []) = false := by
  decide

/-- Whole-spell positivity is not the shape test: a buff
carrying a hostile DUMMY leg is buff-shaped although the spell
is not positive. -/
theorem isRankReplacementShaped_dummy_leg_pin :
    isRankReplacementShaped
        (baseSpell 1 [aaEff auraModStat 10 0,
          aaEffEnemy auraDummy 0]) = true ∧
    isPositiveSpell
        (baseSpell 1 [aaEff auraModStat 10 0,
          aaEffEnemy auraDummy 0]) = false := by
  decide

/-- The periodic exclusion list has eleven members, heal and
damage among them. -/
theorem rankShapePeriodicAuras_record :
    rankShapePeriodicAuras.length = 11 ∧
      Aura.auraPeriodicHeal ∈ rankShapePeriodicAuras ∧
      auraModStat ∉ rankShapePeriodicAuras := by
  decide

/-- The DoT stacking list: ten types. PERIODIC_HEAL is on it
(EXC-AUR-9 closed by JEF-589: the list still gates
`sameSpellReplaces` to false; same-spell HoTs displace ahead
of that test via the `hasHot` arm in `scanOne`);
PERIODIC_TRIGGER_SPELL is off it (EXC-AUR-28 closed by
JEF-575: trigger shapes replace); MOD_STAT is not. -/
theorem dotStackAuras_record :
    dotStackAuras.length = 10 ∧
      Aura.auraPeriodicHeal ∈ dotStackAuras ∧
      auraChannelDeathItem ∈ dotStackAuras ∧
      Aura.auraPeriodicTriggerSpell ∉ dotStackAuras ∧
      auraModStat ∉ dotStackAuras := by
  decide

/-- P-AUR-3 pins: a DoT shape does not replace another caster's
holder; a buff shape does; a non-aura effect alone does not.
Held effects are all present, so shape alone decides. -/
theorem sameSpellReplaces_pins :
    sameSpellReplaces dotSpell heldAllPresent = false ∧
    sameSpellReplaces buffR1 heldAllPresent = true ∧
    sameSpellReplaces
      (baseSpell 1 [⟨effectHeal, 0, 0, 0, targetUnitCaster, 0, 0⟩])
      heldAllPresent =
      false ∧
    sameSpellReplaces (baseSpell 1 []) heldAllPresent = false := by
  decide

/-- P-AUR-3 energize gate: PERIODIC_ENERGIZE replaces only
while the AttributesEx3 DoT-stacking bit is clear. -/
theorem sameSpellReplaces_energize_pins :
    sameSpellReplaces
      (baseSpell 1 [aaEffEnemy Aura.auraPeriodicEnergize 10])
      heldAllPresent =
      true ∧
    sameSpellReplaces
      ({ baseSpell 1 [aaEffEnemy Aura.auraPeriodicEnergize 10] with
        attributesEx3 := attrEx3DotStackingRule })
      heldAllPresent = false := by
  decide

/-- EXC-AUR-17 pin (modeled Rust side): the channel-death-item
skip reads the NEW spell's effects — such a spell never
replaces. -/
theorem sameSpellReplaces_death_item_pin :
    sameSpellReplaces
      (baseSpell 1 [aaEffEnemy auraChannelDeathItem 10])
      heldAllPresent = false := by
  decide

/-- EXC-AUR-4 presence pins: a buff shape coexists with an
effect-less held holder (no index holds on both sides), and
presence must align per index — held presence away from the
new effect still coexists. -/
theorem sameSpellReplaces_held_absent_pins :
    sameSpellReplaces buffR1 heldAllAbsent = false ∧
    sameSpellReplaces buffR1 [none, some fxHeld, none] =
      false := by
  decide

/-- EXC-AUR-4 new-side pin: an `APPLY_AURA` effect with the
`NONE` (0) aura name builds no new-holder effect, so it
coexists even against a presence-holding held holder. -/
theorem sameSpellReplaces_none_new_pin :
    sameSpellReplaces (baseSpell 1 [aaEff 0 10 0])
      heldAllPresent = false := by
  decide

/-- EXC-AUR-28 CLOSED (JEF-575): a trigger-aura new spell
replaces the other caster's same-spell holder -- C++
`Unit.cpp:3396-3415` never lists PERIODIC_TRIGGER_SPELL,
so it falls to default (stop). -/
theorem sameSpellReplaces_trigger_pin :
    sameSpellReplaces
      (baseSpell 1 [aaEffEnemy Aura.auraPeriodicTriggerSpell 10])
      heldAllPresent = true := by
  decide

/-- JEF-575 U3 residual sub-pin (modeled Rust side): an
Ex3-carrying default-arm new spell (`MOD_STAT`) still
replaces -- the `else` arm ignores AttributesEx3. C++ would
coexist (`Unit.cpp:3410-3413`: default sets
`stop = !DOT_STACKING_RULE`). Pinned, not fixed: no DBC
census of Ex3-carrying default-arm spells. -/
theorem sameSpellReplaces_ex3_default_pin :
    sameSpellReplaces
      ({ baseSpell 1 [aaEff auraModStat 10 0] with
        attributesEx3 := attrEx3DotStackingRule })
      heldAllPresent = true := by
  decide

/-- EXC-AUR-4 CLOSED (JEF-576): a PARTY-effect new spell with
a nonperiodic aura replaces the other caster's same-spell
holder — C++ `Unit.cpp:3390` scans every present index
regardless of effect, and the construct builds PARTY slots. -/
theorem sameSpellReplaces_area_party_pin :
    sameSpellReplaces
      (baseSpell 1
        [⟨effectApplyAreaAuraParty, auraModStat, 10, 0,
          targetUnitCaster, 0, 0⟩])
      heldAllPresent = true := by
  decide

/-- JEF-576 scope pin (modeled Rust side): the unbuilt area
effects (PET/FRIEND/ENEMY/RAID) never count as new-side
present — the construct builds no slot for them, so a
cross-caster same-spell pair coexists. They ride the guard
for C++ `IsAreaAuraEffect` fidelity; the arms are vacuous
until a construct slice ports them. -/
theorem sameSpellReplaces_area_unbuilt_coexists_pins :
    sameSpellReplaces
      (baseSpell 1
        [⟨effectApplyAreaAuraPet, auraModStat, 10, 0,
          targetUnitCaster, 0, 0⟩])
      heldAllPresent = false ∧
    sameSpellReplaces
      (baseSpell 1
        [⟨effectApplyAreaAuraFriend, auraModStat, 10, 0,
          targetUnitCaster, 0, 0⟩])
      heldAllPresent = false ∧
    sameSpellReplaces
      (baseSpell 1
        [⟨effectApplyAreaAuraEnemy, auraModStat, 10, 0,
          targetUnitCaster, 0, 0⟩])
      heldAllPresent = false ∧
    sameSpellReplaces
      (baseSpell 1
        [⟨effectApplyAreaAuraRaid, auraModStat, 10, 0,
          targetUnitCaster, 0, 0⟩])
      heldAllPresent = false := by
  decide

/-- JEF-576 scope pin (modeled Rust side, EXC-AUR-14
re-home): a PERSISTENT-effect new spell never counts as
new-side present — 27 stays out of the guard, so a
cross-caster same-spell persistent pair coexists, matching
the C++ `Unit.cpp:3339` persistent-scan-skip outcome. The
skip itself is EXC-AUR-14's (JEF-536). -/
theorem sameSpellReplaces_area_persistent_coexists_pin :
    sameSpellReplaces
      (baseSpell 1
        [⟨effectPersistentAreaAura, auraModStat, 10, 0,
          targetUnitCaster, 0, 0⟩])
      heldAllPresent = false := by
  decide

/-- `triggersOf` keeps nonzero trigger spells in slot order. -/
theorem triggersOf_pin :
    triggersOf (baseSpell 1
      [⟨effectApplyAura, auraDummy, 0, 0, 0, 0, 77⟩,
       ⟨effectApplyAura, auraDummy, 0, 0, 0, 0, 0⟩,
       ⟨effectApplyAura, auraDummy, 0, 0, 0, 0, 88⟩]) = [77, 88] := by
  decide

/-- HoT shape pins: PERIODIC_HEAL and OBS_MOD_HEALTH apply-aura
effects qualify; damage and a non-apply effect do not. -/
theorem hasHot_pins :
    hasHot (baseSpell 1 [aaEff Aura.auraPeriodicHeal 10 0]) = true ∧
    hasHot (baseSpell 1 [aaEff auraObsModHealth 10 0]) = true ∧
    hasHot dotSpell = false ∧
    hasHot (baseSpell 1
      [⟨effectPersistentAreaAura, Aura.auraPeriodicHeal, 10, 0, 0, 0,
        0⟩]) = false := by
  decide

/-! ## Held holders: identity, refresh, construction -/

/-- The held-pair projections. -/
theorem held_projections (h : Held) :
    heldSpell h = h.base.spellId ∧ heldCaster h = h.base.caster ∧
      heldPair h = (h.base.spellId, h.base.caster) :=
  ⟨rfl, rfl, rfl⟩

/-- A present pair refreshes field-wise: the fresh modifier
(aura name, amount, misc) lands on the held period, and the
periodic phase restarts (EXC-TMR-21 CLOSED by JEF-498) —
zero ticks and a full-period timer. -/
theorem refreshEffect_fields (o f : Aura.EffectState) :
    ∃ r, refreshEffect (some o) (some f) = some r ∧
      r.auraType = f.auraType ∧ r.amount = f.amount ∧
      r.miscValue = f.miscValue ∧ r.periodMs = o.periodMs ∧
      r.periodicTimer = (o.periodMs : Int) ∧
      r.periodicTicks = 0 := by
  exact ⟨_, rfl, rfl, rfl, rfl, rfl, rfl, rfl⟩

/-- Absence on either side keeps the held slot. -/
theorem refreshEffect_absent_pins (o f : Option Aura.EffectState)
    (h : o = none ∨ f = none) :
    refreshEffect o f = o := by
  rcases h with rfl | rfl
  · cases f <;> rfl
  · cases o <;> rfl

/-- One slot refreshed twice is refreshed once. -/
theorem refreshEffect_idem (o f : Option Aura.EffectState) :
    refreshEffect (refreshEffect o f) f = refreshEffect o f := by
  cases o <;> cases f <;> rfl

/-- Slot-wise refresh is idempotent in its fresh list. -/
theorem refreshEffects_idem (os fs : List (Option Aura.EffectState)) :
    refreshEffects (refreshEffects os fs) fs =
      refreshEffects os fs := by
  induction os generalizing fs with
  | nil => cases fs <;> rfl
  | cons o os ih =>
      cases fs with
      | nil => simp [refreshEffects, ih]
      | cons f fs => simp [refreshEffects, refreshEffect_idem, ih]

/-- Refresh takes the reapply's fresh duration (remaining and
max) and fresh effects, and touches nothing else: spell,
caster, slot, positivity, cancelability, stack, and
apply-time all ride along (EXC-AUR-5 closed). -/
theorem refreshHeld_fields (h : Held) (d : Int)
    (fx : List (Option Aura.EffectState)) :
    (refreshHeld h d fx).base.durationMs = d ∧
      (refreshHeld h d fx).base.maxDurationMs = d ∧
      (refreshHeld h d fx).base.spellId = h.base.spellId ∧
      (refreshHeld h d fx).base.caster = h.base.caster ∧
      (refreshHeld h d fx).base.effects =
        refreshEffects h.base.effects fx ∧
      (refreshHeld h d fx).slot = h.slot ∧
      (refreshHeld h d fx).positive = h.positive ∧
      (refreshHeld h d fx).cancelable = h.cancelable ∧
      (refreshHeld h d fx).stack = h.stack ∧
      (refreshHeld h d fx).affected = h.affected ∧
      (refreshHeld h d fx).score = h.score ∧
      (refreshHeld h d fx).applyTime = h.applyTime :=
  ⟨rfl, rfl, rfl, rfl, rfl, rfl, rfl, rfl, rfl, rfl, rfl, rfl⟩

/-- Refreshing twice with the same fresh values is
refreshing once. -/
theorem refreshHeld_idem (h : Held) (d : Int)
    (fx : List (Option Aura.EffectState)) :
    refreshHeld (refreshHeld h d fx) d fx =
      refreshHeld h d fx := by
  simp [refreshHeld, refreshEffects_idem]

/-- Refresh on the empty list finds nothing. -/
theorem refreshFirstHeld_nil (sid caster : Nat) (d : Int)
    (fx : List (Option Aura.EffectState)) :
    refreshFirstHeld [] sid caster d fx = none := rfl

/-- A matching head refreshes in place, tail untouched. -/
theorem refreshFirstHeld_head_match {h : Held}
    {rest : List Held} {sid caster : Nat} {d : Int}
    {fx : List (Option Aura.EffectState)}
    (hs : h.base.spellId = sid) (hc : h.base.caster = caster) :
    refreshFirstHeld (h :: rest) sid caster d fx =
      some (refreshHeld h d fx :: rest) := by
  unfold refreshFirstHeld
  simp [hs, hc]

/-- A non-matching head is kept and the search continues. -/
theorem refreshFirstHeld_head_no_match {h : Held}
    {rest : List Held} {sid caster : Nat} {d : Int}
    {fx : List (Option Aura.EffectState)}
    (hm : ¬ (h.base.spellId = sid ∧ h.base.caster = caster)) :
    refreshFirstHeld (h :: rest) sid caster d fx =
      (refreshFirstHeld rest sid caster d fx).map
        (fun tail => h :: tail) := by
  have hcond : ¬ ((decide (h.base.spellId = sid) &&
      decide (h.base.caster = caster)) = true) := by
    simpa using hm
  rw [refreshFirstHeld.eq_2, ite_eq_right hcond]

/-- If no holder matches the pair, refresh finds nothing — the
gate continues to the rank compare and the scan. -/
theorem refreshFirstHeld_none_of_no_match {hs : List Held}
    {sid caster : Nat} {d : Int}
    {fx : List (Option Aura.EffectState)}
    (h : ∀ x ∈ hs,
      ¬ (x.base.spellId = sid ∧ x.base.caster = caster)) :
    refreshFirstHeld hs sid caster d fx = none := by
  induction hs with
  | nil => rfl
  | cons y ys ih =>
      rw [refreshFirstHeld_head_no_match (h y (by simp))]
      rw [ih (fun x hx => h x (by simp [hx]))]
      rfl

/-- A successful refresh preserves the holder count. -/
theorem refreshFirstHeld_length {hs out : List Held}
    {sid caster : Nat} {d : Int}
    {fx : List (Option Aura.EffectState)}
    (h : refreshFirstHeld hs sid caster d fx = some out) :
    out.length = hs.length := by
  induction hs generalizing out with
  | nil => simp [refreshFirstHeld] at h
  | cons y ys ih =>
      by_cases hm : y.base.spellId = sid ∧ y.base.caster = caster
      · rw [refreshFirstHeld_head_match hm.1 hm.2] at h
        injection h with h
        subst h
        simp
      · rw [refreshFirstHeld_head_no_match hm] at h
        cases hrec : refreshFirstHeld ys sid caster d fx with
        | none => simp [hrec] at h
        | some tail =>
            simp only [hrec, Option.map_some, Option.some.injEq] at h
            subst h
            have := ih hrec
            simp [this]

/-- First-match pin: with two holders of the pair only the first
refreshes (in-place only — the stacking shape doses through
`doseFirstHeld` instead). -/
theorem refreshFirstHeld_first_only_pin :
    refreshFirstHeld
        [{ mkHeld 42 9 with slot := 1 },
         { mkHeld 42 9 with slot := 2 }] 42 9 1000
        [some ⟨Aura.auraPeriodicDamage, 99, 0, 0, 0, 0⟩] =
      some [{ refreshHeld (mkHeld 42 9) 1000
          [some ⟨Aura.auraPeriodicDamage, 99, 0, 0, 0, 0⟩] with
          slot := 1 },
            { mkHeld 42 9 with slot := 2 }] := by
  decide

/-- Dose pin: the stack rises by one, the clock restores
from max, effects and every other field ride along. -/
theorem doseHeld_pin :
    doseHeld (mkHeld 5 1) 5 =
      { mkHeld 5 1 with
        base := ⟨5, 1, 1000, 1000,
          [some ⟨Aura.auraPeriodicDamage, 10, 0, 100, 100, 0⟩]⟩,
        stack := 2 } := by
  decide

/-- Dose pin at cap: the stack holds, the clock still
restores. -/
theorem doseHeld_at_cap_pin :
    doseHeld { mkHeld 5 1 with stack := 5 } 5 =
      { mkHeld 5 1 with
        base := ⟨5, 1, 1000, 1000,
          [some ⟨Aura.auraPeriodicDamage, 10, 0, 100, 100, 0⟩]⟩,
        stack := 5 } := by
  decide

/-- First-match dose pin: with two holders of the pair
only the first doses; a wrong spell or caster leaves the
list unchanged. -/
theorem doseFirstHeld_pins :
    doseFirstHeld
        [{ mkHeld 5 1 with slot := 1 }, { mkHeld 5 1 with slot := 2 }]
        5 1 5 =
      [{ mkHeld 5 1 with
          base := ⟨5, 1, 1000, 1000,
            [some ⟨Aura.auraPeriodicDamage, 10, 0, 100, 100, 0⟩]⟩,
          slot := 1, stack := 2 },
       { mkHeld 5 1 with slot := 2 }] ∧
    doseFirstHeld [mkHeld 5 1] 6 1 5 = [mkHeld 5 1] ∧
    doseFirstHeld [mkHeld 5 1] 5 2 5 = [mkHeld 5 1] := by
  decide

/-- Routing: a nonzero stack amount takes the dose branch,
whatever the charges. -/
theorem refreshRoute_eq_dose (s : SpellInfo) :
    refreshRoute s = .dose ↔ s.stackAmount ≠ 0 := by
  unfold refreshRoute
  by_cases h1 : s.stackAmount = 0 <;>
    by_cases h2 : s.procCharges = 0 <;> simp [ne_eq, h1, h2]

/-- Routing: charged-only spells rebuild. -/
theorem refreshRoute_eq_rebuild (s : SpellInfo) :
    refreshRoute s = .rebuild ↔
      s.stackAmount = 0 ∧ s.procCharges ≠ 0 := by
  unfold refreshRoute
  by_cases h1 : s.stackAmount = 0 <;>
    by_cases h2 : s.procCharges = 0 <;> simp [ne_eq, h1, h2]

/-- Routing: spells with neither shape refresh in place. -/
theorem refreshRoute_eq_inPlace (s : SpellInfo) :
    refreshRoute s = .inPlace ↔
      s.stackAmount = 0 ∧ s.procCharges = 0 := by
  unfold refreshRoute
  by_cases h1 : s.stackAmount = 0 <;>
    by_cases h2 : s.procCharges = 0 <;> simp [ne_eq, h1, h2]

/-- Rebuild pin: a lone charged holder is stripped and
rebuilt with the fresh durations and effects, a re-allotted
slot, and stack reset to 1 (the scripted stack 5 does not
survive the remove, like C++'s fresh construct). -/
theorem rebuildRefresh_pin :
    rebuildRefresh [{ mkHeld 42 9 with slot := 3, stack := 5 }]
        { buffR1 with id := 42 } 9 1000
        [some ⟨Aura.auraPeriodicDamage, 99, 0, 0, 0, 0⟩] =
      [{ mkHeld 42 9 with
        base := ⟨42, 9, 1000, 1000,
          [some ⟨Aura.auraPeriodicDamage, 99, 0, 100, 100, 0⟩]⟩,
        slot := 0, stack := 1 }] := by
  decide

/-- Rebuild pin: the first match is stripped and rebuilt
last (Rust `auras.push`), with the slot re-allotted over
the survivors (slot 0 is free once the head leaves). -/
theorem rebuildRefresh_first_last_pin :
    rebuildRefresh [{ mkHeld 42 9 with slot := 0 },
          { mkHeld 43 9 with slot := 5 }]
        { buffR1 with id := 42 } 9 1000
        [some ⟨Aura.auraPeriodicDamage, 99, 0, 0, 0, 0⟩] =
      [{ mkHeld 43 9 with slot := 5 },
        { mkHeld 42 9 with
          base := ⟨42, 9, 1000, 1000,
            [some ⟨Aura.auraPeriodicDamage, 99, 0, 100, 100, 0⟩]⟩,
          slot := 0, stack := 1 }] := by
  decide

/-- A suppressed duration builds no fresh holder. -/
theorem freshHeld_of_none_duration (hs : List Held) (v c : Nat)
    (ch : List ChainNode) (s : SpellInfo)
    (effs : List (Option Aura.EffectState)) (now : Nat) :
    freshHeld hs v c ch s none effs now = none := by
  simp [freshHeld, Aura.newHolder_of_none]

/-- An all-absent effect list builds no fresh holder. -/
theorem freshHeld_of_all_absent (hs : List Held) (v c : Nat)
    (ch : List ChainNode) (s : SpellInfo) (d : Int)
    (effs : List (Option Aura.EffectState)) (now : Nat)
    (h : effs.all Option.isNone = true) :
    freshHeld hs v c ch s (some d) effs now = none := by
  simp [freshHeld, Aura.newHolder_of_all_none _ _ _ _ h]

/-- A built fresh holder: timer fields from `Aura.newHolder`,
positivity from the spell, cancelable adds NO_AURA_CANCEL, the
slot from `allocSlot` over surviving slots, and stack exactly 1
(fresh lands at 1; the dose arm raises only on reapply). -/
theorem freshHeld_fields {hs : List Held} {v c : Nat}
    {ch : List ChainNode} {s : SpellInfo}
    {d : Int} {effs : List (Option Aura.EffectState)} {held : Held}
    {now : Nat}
    (h : freshHeld hs v c ch s (some d) effs now = some held) :
    held.base.spellId = s.id ∧ held.base.caster = c ∧
      held.base.durationMs = d ∧ held.base.maxDurationMs = d ∧
      held.base.effects = effs ∧
      held.slot = allocSlot (isPositiveSpell s)
        (hs.map (fun x => x.slot)) ∧
      held.positive = isPositiveSpell s ∧
      held.cancelable = (isPositiveSpell s &&
        !hasBit s.attributes attrNoAuraCancel) ∧
      held.stack = 1 := by
  unfold freshHeld at h
  cases hbase : Aura.newHolder s.id c (some d) effs with
  | none => simp [hbase] at h
  | some base =>
      rw [hbase] at h
      injection h with h
      subst h
      have hall : effs.all Option.isNone = false := by
        cases hall : effs.all Option.isNone with
        | false => rfl
        | true =>
            rw [Aura.newHolder_of_all_none _ _ _ _ hall] at hbase
            cases hbase
      obtain ⟨h1, h2, h3, h4, h5⟩ :=
        Aura.newHolder_of_some hall hbase
      exact ⟨h4, h5, h1, h2, h3, rfl, rfl, rfl, rfl⟩

/-- A built fresh holder carries the limit stamp: `affected`
from `needSlot`, the polarity score, and `applyTime` from
the step clock. -/
theorem freshHeld_limit_fields {hs : List Held} {v c : Nat}
    {ch : List ChainNode} {s : SpellInfo}
    {d : Int} {effs : List (Option Aura.EffectState)} {held : Held}
    {now : Nat}
    (h : freshHeld hs v c ch s (some d) effs now = some held) :
    held.affected = needSlot s v c false (passiveOf s) effs ∧
      held.applyTime = now ∧
      held.score = (if !(needSlot s v c false (passiveOf s)
          effs) then 0
        else if isPositiveSpell s then buffScore
          (held.base.maxDurationMs = -1
            || (passiveOf s && s.spellVisual = 0))
          (c == v) false
        else debuffScore s (chainFirst ch s.id) false) := by
  unfold freshHeld at h
  cases hbase : Aura.newHolder s.id c (some d) effs with
  | none => simp [hbase] at h
  | some base =>
      rw [hbase] at h
      injection h with h
      subst h
      exact ⟨rfl, rfl, rfl⟩

/-- Fresh-construction pin: the fixture fresh holder lands at
stack 1 in slot 0, positive and cancelable. -/
theorem freshHeld_pin :
    freshHeld [] 7 7 [] buffR1 (some 500)
        [some ⟨Aura.auraPeriodicDamage, 10, 0, 100, 100, 0⟩]
        0 =
      some
        { base := ⟨100, 7, 500, 500,
            [some ⟨Aura.auraPeriodicDamage, 10, 0, 100, 100, 0⟩]⟩
          slot := 0
          positive := true
          cancelable := true
          stack := 1
          affected := true
          score := 0
          applyTime := 0 } := by
  decide

/-- A NO_AURA_CANCEL positive holder is not cancelable; a
negative holder never is. -/
theorem freshHeld_cancelable_pins :
    (freshHeld [] 7 7 []
        ({ buffR1 with attributes := attrNoAuraCancel }) (some 500)
        [some ⟨Aura.auraPeriodicDamage, 10, 0, 100, 100, 0⟩]
        0).map Held.cancelable = some false ∧
    (freshHeld [] 7 7 [] dotSpell (some 500)
        [some ⟨Aura.auraPeriodicDamage, 10, 0, 100, 100, 0⟩]
        0).map Held.cancelable = some false := by
  decide

/-! ## P-AUR-14 slots -/

/-- Slot windows: positive `0..32`, negative `32..48`. -/
theorem slotRange_pins :
    slotRange true = (0, 32) ∧ slotRange false = (32, 48) := by
  decide

/-- The allocation is the first unoccupied slot of the range, or
the null slot when the range is full. -/
theorem allocSlot_eq (p : Bool) (occ : List Nat) :
    allocSlot p occ =
      (((List.range (slotRange p).2).filter
        (fun s => (slotRange p).1 ≤ s)).find?
        (fun s => !occ.contains s)).getD nullAuraSlot := rfl

/-- An allocated non-null slot lies in range and is unoccupied. -/
theorem allocSlot_spec (p : Bool) (occ : List Nat) :
    allocSlot p occ = nullAuraSlot ∨
      ((slotRange p).1 ≤ allocSlot p occ ∧
        allocSlot p occ < (slotRange p).2 ∧
        occ.contains (allocSlot p occ) = false) := by
  rw [allocSlot_eq]
  cases hfind : ((List.range (slotRange p).2).filter
      (fun s => (slotRange p).1 ≤ s)).find?
      (fun s => !occ.contains s) with
  | none => exact Or.inl rfl
  | some s =>
      right
      have hmem := List.mem_of_find?_eq_some hfind
      have hpred := List.find?_some hfind
      simp only [List.mem_filter, List.mem_range] at hmem
      simp only [Option.getD_some]
      exact ⟨of_decide_eq_true hmem.2, hmem.1, by simpa using hpred⟩

/-- First-free pins: allocation scans from the range start. -/
theorem allocSlot_pins :
    allocSlot true [] = 0 ∧ allocSlot true [0, 1] = 2 ∧
      allocSlot false [] = 32 ∧ allocSlot false [32] = 33 ∧
      allocSlot true [nullAuraSlot] = 0 := by
  decide

/-- Scan fact (EXC-AUR-23 closed around it): the pure scan
still reports the null slot on a full input — but callers
evict first, so a participant never sees one. -/
theorem allocSlot_full_pins :
    allocSlot true (List.range 32) = nullAuraSlot ∧
    allocSlot false
      ((List.range 48).filter (fun s => 32 ≤ s)) = nullAuraSlot := by
  decide

/-- Construct-filter pins: APPLY_AURA, party, and persistent
slots with a nonzero aura type build holder effects. -/
theorem presentEffectSlots_pins :
    presentEffectSlots buffR1 = [0] ∧
    presentEffectSlots (baseSpell 1
      [⟨effectHeal, auraModStat, 0, 0, 0, 0, 0⟩,
       ⟨effectApplyAura, 0, 0, 0, 0, 0, 0⟩,
       ⟨effectPersistentAreaAura, auraDummy, 0, 0, 0, 0, 0⟩]) = [2] ∧
    presentEffectSlots (baseSpell 1
      [⟨effectApplyAreaAuraParty, auraDummy, 0, 0, 0, 0, 0⟩]) =
      [0] := by
  decide

/-! ## Set-stack write -/

/-- Set-stack on the empty list. -/
theorem setStackAmount_nil (sid stack : Nat) :
    setStackAmount [] sid stack = [] := rfl

/-- A matching head takes the new stack, floored at 1,
restoring its clock from max when the new stack covers
the old. -/
theorem setStackAmount_head_match {h : Held} {rest : List Held}
    {stack : Nat} :
    setStackAmount (h :: rest) h.base.spellId stack =
      ({ h with
        base :=
          if max stack 1 >= h.stack then
            { h.base with durationMs := h.base.maxDurationMs }
          else h.base
        stack := max stack 1 } :: rest) := by
  simp [setStackAmount]

/-- First-holder-only pin, with the floor at 1: writing 3
restores the clock, writing 0 leaves stack 1 (the floored
write still covers, so the clock restores too), and the
second holder of the spell is untouched. -/
theorem setStackAmount_pins :
    setStackAmount
        [{ mkHeld 5 1 with slot := 1 }, { mkHeld 5 1 with slot := 2 }]
        5 3 =
      [{ mkHeld 5 1 with
          base := ⟨5, 1, 1000, 1000,
            [some ⟨Aura.auraPeriodicDamage, 10, 0, 100, 100, 0⟩]⟩,
          slot := 1, stack := 3 },
       { mkHeld 5 1 with slot := 2 }] ∧
    setStackAmount [mkHeld 5 1] 5 0 =
      [{ mkHeld 5 1 with
        base := ⟨5, 1, 1000, 1000,
          [some ⟨Aura.auraPeriodicDamage, 10, 0, 100, 100, 0⟩]⟩ }] ∧
    setStackAmount [mkHeld 5 1] 6 3 = [mkHeld 5 1] := by
  decide

/-- A write down keeps the held clock: the new stack does
not cover the old, so only the stack moves. -/
theorem setStackAmount_no_restore_on_decrease_pin :
    setStackAmount [{ mkHeld 5 1 with stack := 3 }] 5 1 =
      [{ mkHeld 5 1 with stack := 1 }] := by
  decide

/-- Set-stack preserves the holder count. -/
theorem setStackAmount_length (hs : List Held) (sid stack : Nat) :
    (setStackAmount hs sid stack).length = hs.length := by
  induction hs with
  | nil => rfl
  | cons y ys ih =>
      by_cases hm : y.base.spellId = sid <;>
        simp [setStackAmount, hm, ih]

/-- With no holder of the spell, set-stack is the identity. -/
theorem setStackAmount_of_no_match {hs : List Held} {sid : Nat}
    (stack : Nat) (h : ∀ x ∈ hs, x.base.spellId ≠ sid) :
    setStackAmount hs sid stack = hs := by
  induction hs with
  | nil => rfl
  | cons y ys ih =>
      simp [setStackAmount, h y (by simp),
        ih (fun x hx => h x (by simp [hx]))]

/-! ## Displacement splits -/

/-- Survivors of a split are exactly the holders the predicate
keeps. -/
theorem splitRemove_survivor_mem {hs : List Held}
    {gone : Held → Bool} {h : Held} :
    h ∈ (splitRemove hs gone).1 ↔ h ∈ hs ∧ gone h = false := by
  simp [splitRemove]

/-- Removed of a split are exactly the holders the predicate
drops. -/
theorem splitRemove_removed_mem {hs : List Held}
    {gone : Held → Bool} {h : Held} :
    h ∈ (splitRemove hs gone).2 ↔ h ∈ hs ∧ gone h = true := by
  simp [splitRemove]

/-- A split partitions the holder list: survivors plus removed
is everyone. -/
theorem splitRemove_lengths (hs : List Held) (gone : Held → Bool) :
    (splitRemove hs gone).1.length +
      (splitRemove hs gone).2.length = hs.length := by
  induction hs with
  | nil => rfl
  | cons y ys ih =>
      simp only [splitRemove] at ih ⊢
      cases hg : gone y <;> simp [hg] <;> omega

/-- Pair removal: no survivor carries the pair, every removed
holder does. -/
theorem removePair_mem {hs : List Held} {sid caster : Nat}
    {h : Held} :
    (h ∈ (removePair hs sid caster).1 ↔
      h ∈ hs ∧ ¬ (h.base.spellId = sid ∧ h.base.caster = caster)) ∧
    (h ∈ (removePair hs sid caster).2 ↔
      h ∈ hs ∧ h.base.spellId = sid ∧ h.base.caster = caster) := by
  simp [removePair, splitRemove_survivor_mem, splitRemove_removed_mem]

/-- Spell removal: no survivor carries the spell, every removed
holder does. -/
theorem removeAllOfSpell_mem {hs : List Held} {sid : Nat}
    {h : Held} :
    (h ∈ (removeAllOfSpell hs sid).1 ↔
      h ∈ hs ∧ h.base.spellId ≠ sid) ∧
    (h ∈ (removeAllOfSpell hs sid).2 ↔
      h ∈ hs ∧ h.base.spellId = sid) := by
  simp [removeAllOfSpell, splitRemove_survivor_mem,
    splitRemove_removed_mem]

/-- Pair-removal pin: a same-spell holder from another caster
and a same-caster holder of another spell both survive. -/
theorem removePair_pin :
    removePair [mkHeld 100 1, mkHeld 100 2, mkHeld 101 1] 100 1 =
      ([mkHeld 100 2, mkHeld 101 1], [mkHeld 100 1]) := by
  decide

/-! ## P-AUR-8 chain rank compare -/

/-- The chain scan over no holders finds nothing. -/
theorem chainScan_nil (store : List SpellInfo)
    (chains : List ChainNode) (node : ChainNode) (s : SpellInfo) :
    chainScan store chains node s [] = (false, []) := rfl

/-- An unchained new spell never enters the compare
(EXC-AUR-8). -/
theorem chainRankCompare_of_unchained {chains : List ChainNode}
    {s : SpellInfo} (store : List SpellInfo) (hs : List Held)
    (h : chainNode chains s.id = none) :
    chainRankCompare store chains hs s = (false, []) := by
  simp [chainRankCompare, h]

/-- A non-buff-shaped new spell never enters the compare
(EXC-AUR-7 mechanism: non-buff rank chains coexist freely). -/
theorem chainRankCompare_of_not_shaped {s : SpellInfo}
    (store : List SpellInfo) (chains : List ChainNode)
    (hs : List Held) (h : isRankReplacementShaped s = false) :
    chainRankCompare store chains hs s = (false, []) := by
  unfold chainRankCompare
  cases chainNode chains s.id <;> simp [h]

/-- A higher held buff rank blocks; nothing is listed for
removal. -/
theorem chainRankCompare_higher_pin :
    chainRankCompare gateStore buffChains [mkHeld 101 7] buffR1 =
      (true, []) := by
  decide

/-- A lower held buff rank is listed for displacement, once per
spell id however many casters hold it. -/
theorem chainRankCompare_lower_pins :
    chainRankCompare gateStore buffChains [mkHeld 100 7] buffR2 =
      (false, [100]) ∧
    chainRankCompare gateStore buffChains
        [mkHeld 100 7, mkHeld 100 8] buffR2 = (false, [100]) := by
  decide

/-- The same spell is skipped (it rides refresh); an unchained
held spell never participates. -/
theorem chainRankCompare_skip_pins :
    chainRankCompare gateStore buffChains [mkHeld 100 7] buffR1 =
      (false, []) ∧
    chainRankCompare gateStore buffChains [mkHeld 999 7] buffR2 =
      (false, []) := by
  decide

/-- A chained held spell with no store row never participates. -/
theorem chainRankCompare_missing_proto_pin :
    chainRankCompare gateStore [⟨100, 100, 1⟩, ⟨102, 100, 3⟩]
        [mkHeld 102 7] buffR1 = (false, []) := by
  decide

/-- A chained held spell that is not buff-shaped never
participates, even at a higher rank. -/
theorem chainRankCompare_held_not_shaped_pin :
    chainRankCompare [buffR2, { dotSpell with id := 102 }]
        [⟨101, 100, 2⟩, ⟨102, 100, 3⟩] [mkHeld 102 7] buffR2 =
      (false, []) := by
  decide

/-! ## Exclusivity scan: one holder (`scanOne`) -/

/-- Same spell, same caster: allowed with no displacement (the
refresh path already handled this pair; the scan arm is a
no-op). -/
theorem scanOne_same_spell_same_caster {store : List SpellInfo}
    {chains : List ChainNode} {caster : Nat} {new : SpellInfo}
    {h : Held} (hId : h.base.spellId = new.id)
    (hCaster : h.base.caster = caster) :
    scanOne store chains caster new h = .allows [] := by
  simp [scanOne, hId, hCaster]

/-- P-AUR-1: a channeled new spell never displaces another
caster's holder of the same spell (ALLOW displaces ahead of
this arm, JEF-588). -/
theorem scanOne_same_spell_channeled {store : List SpellInfo}
    {chains : List ChainNode} {caster : Nat} {new : SpellInfo}
    {h : Held} (hId : h.base.spellId = new.id)
    (hCaster : h.base.caster ≠ caster)
    (hAllow : hasBit new.custom customAllowStackBetweenCaster = false)
    (hCh : isChanneled new = true) :
    scanOne store chains caster new h = .allows [] := by
  simp [scanOne, hId, hCaster, hAllow, hCh]

/-- P-AUR-2: with the separate-per-caster custom bit set,
another caster's holder of the same spell is independent
(EXC-AUR-3 CLOSED by JEF-588: the allow-stack bit displaces). -/
theorem scanOne_same_spell_separate {store : List SpellInfo}
    {chains : List ChainNode} {caster : Nat} {new : SpellInfo}
    {h : Held} (hId : h.base.spellId = new.id)
    (hCaster : h.base.caster ≠ caster)
    (hAllow : hasBit new.custom customAllowStackBetweenCaster = false)
    (hCust : hasBit new.custom customSeparateAuraPerCaster = true) :
    scanOne store chains caster new h = .allows [] := by
  simp [scanOne, hId, hCaster, hAllow, hCust]

/-- EXC-AUR-3 (CLOSED by JEF-588): with the allow-stack custom
bit set, another caster's holder of the same spell is displaced
(C++ `Unit.cpp:3347`). -/
theorem scanOne_same_spell_allow_displaces {store : List SpellInfo}
    {chains : List ChainNode} {caster : Nat} {new : SpellInfo}
    {h : Held} (hId : h.base.spellId = new.id)
    (hCaster : h.base.caster ≠ caster)
    (hCust : hasBit new.custom customAllowStackBetweenCaster = true) :
    scanOne store chains caster new h =
      .allows [(new.id, h.base.caster)] := by
  simp [scanOne, hId, hCaster, hCust]

/-- P-AUR-3: a replacing same-spell shape displaces the other
caster's holder. -/
theorem scanOne_same_spell_replaces {store : List SpellInfo}
    {chains : List ChainNode} {caster : Nat} {new : SpellInfo}
    {h : Held} (hId : h.base.spellId = new.id)
    (hCaster : h.base.caster ≠ caster)
    (hAllow : hasBit new.custom customAllowStackBetweenCaster = false)
    (hCh : isChanneled new = false)
    (hCust : hasBit new.custom customSeparateAuraPerCaster = false)
    (hPass : passiveCrossCasterPass store new new.id = false)
    (hAttr : hasBit new.attributes
      (attrPassive ||| attrDoNotDisplay) = false)
    (hBol : isBlessingOfLight new.id = false)
    (hHot : hasHot new = false)
    (hRep : sameSpellReplaces new h.base.effects = true) :
    scanOne store chains caster new h =
      .allows [(new.id, h.base.caster)] := by
  simp [scanOne, hId, hCaster, hAllow, hCh, hCust, hPass, hAttr, hBol,
    hHot, hRep]

/-- P-AUR-3/P-AUR-10: a stacking same-spell shape (a DoT) leaves
the other caster's holder standing (non-HoT: same-spell HoTs
displace via the JEF-589 `hasHot` arm; ALLOW displaces via the
JEF-588 arm). -/
theorem scanOne_same_spell_stacks {store : List SpellInfo}
    {chains : List ChainNode} {caster : Nat} {new : SpellInfo}
    {h : Held} (hId : h.base.spellId = new.id)
    (hCaster : h.base.caster ≠ caster)
    (hAllow : hasBit new.custom customAllowStackBetweenCaster = false)
    (hCh : isChanneled new = false)
    (hCust : hasBit new.custom customSeparateAuraPerCaster = false)
    (hPass : passiveCrossCasterPass store new new.id = false)
    (hBol : isBlessingOfLight new.id = false)
    (hHot : hasHot new = false)
    (hRep : sameSpellReplaces new h.base.effects = false) :
    scanOne store chains caster new h = .allows [] := by
  simp [scanOne, hId, hCaster, hAllow, hCh, hCust, hPass, hBol, hHot,
    hRep]

/-- A held spell with no store row is invisible to the scan. -/
theorem scanOne_diff_missing_proto {store : List SpellInfo}
    {chains : List ChainNode} {caster : Nat} {new : SpellInfo}
    {h : Held} (hId : h.base.spellId ≠ new.id)
    (hLook : lookupSpell store h.base.spellId = none) :
    scanOne store chains caster new h = .allows [] := by
  simp [scanOne, hId, hLook]

/-- P-AUR-4: the new spell triggering the held spell skips it. -/
theorem scanOne_trigger_new_to_held {store : List SpellInfo}
    {chains : List ChainNode} {caster : Nat} {new : SpellInfo}
    {h : Held} {proto : SpellInfo} (hId : h.base.spellId ≠ new.id)
    (hLook : lookupSpell store h.base.spellId = some proto)
    (hTrig : h.base.spellId ∈ triggersOf new) :
    scanOne store chains caster new h = .allows [] := by
  simp [scanOne, hId, hLook, hTrig]

/-- P-AUR-4: the held spell triggering the new spell skips it
too — the link is mutual. -/
theorem scanOne_trigger_held_to_new {store : List SpellInfo}
    {chains : List ChainNode} {caster : Nat} {new : SpellInfo}
    {h : Held} {proto : SpellInfo} (hId : h.base.spellId ≠ new.id)
    (hLook : lookupSpell store h.base.spellId = some proto)
    (hTrig2 : proto.effects.any
      (fun eff => eff.triggerSpell = new.id) = true) :
    scanOne store chains caster new h = .allows [] := by
  simp [scanOne, hId, hLook, hTrig2]

/-- P-AUR-5: a held passive from another caster is out of play
when neither side carries a party-aura effect (C++
`:3649-3651`, JEF-536 arm 2; PARTY-involved pairs consult
ranks under JEF-533 arm 3). -/
theorem scanOne_passive_diff_caster {store : List SpellInfo}
    {chains : List ChainNode} {caster : Nat} {new : SpellInfo}
    {h : Held} {proto : SpellInfo} (hId : h.base.spellId ≠ new.id)
    (hLook : lookupSpell store h.base.spellId = some proto)
    (hPass : hasBit proto.attributes
      (attrPassive ||| attrDoNotDisplay) = true)
    (hCaster : h.base.caster ≠ caster)
    (hParty : (new.effects.any
      (fun eff => eff.effect = effectApplyAreaAuraParty)
        || proto.effects.any
      (fun eff => eff.effect = effectApplyAreaAuraParty)) = false) :
    scanOne store chains caster new h = .allows [] := by
  simp [scanOne, hId, hLook, hPass, hCaster, hParty]

/-- P-AUR-5: a held passive from the same caster but off-chain
is also out of play (the `:3655` gate is `IsRank`, JEF-533
arm 3). -/
theorem scanOne_passive_unchained {store : List SpellInfo}
    {chains : List ChainNode} {caster : Nat} {new : SpellInfo}
    {h : Held} {proto : SpellInfo} (hId : h.base.spellId ≠ new.id)
    (hLook : lookupSpell store h.base.spellId = some proto)
    (hPass : hasBit proto.attributes
      (attrPassive ||| attrDoNotDisplay) = true)
    (hCaster : h.base.caster = caster)
    (hRank : isRankSpellDueToSpell chains new proto = false) :
    scanOne store chains caster new h = .allows [] := by
  simp [scanOne, hId, hLook, hPass, hCaster, hRank]

/-- P-AUR-5: a weaker new rank against an `IsRank` same-caster
passive blocks with `passiveRank` (the `:3655` gate is
`IsRank`, chain or generic shape, JEF-533 arm 3). -/
theorem scanOne_passive_weaker_blocks {store : List SpellInfo}
    {chains : List ChainNode} {caster : Nat} {new : SpellInfo}
    {h : Held} {proto : SpellInfo} (hId : h.base.spellId ≠ new.id)
    (hLook : lookupSpell store h.base.spellId = some proto)
    (hTrig : h.base.spellId ∉ triggersOf new)
    (hTrig2 : proto.effects.any
      (fun eff => eff.triggerSpell = new.id) = false)
    (hPass : hasBit proto.attributes
      (attrPassive ||| attrDoNotDisplay) = true)
    (hCaster : h.base.caster = caster)
    (hRank : isRankSpellDueToSpell chains new proto = true)
    (hCmp : compareAuraRanks new proto < 0) :
    scanOne store chains caster new h = .blockedBy .passiveRank := by
  simp [scanOne, hId, hLook, hTrig, hTrig2, hPass, hCaster, hRank,
    hCmp]

/-- Fixture: a stronger blessing of the `blessingSpell` chain
(base points 20). -/
def blessingHi : SpellInfo :=
  { blessingSpell with
    id := 402
    effects := [aaEff auraModStat 20 0] }

/-- Fixture: the rank chain over the two blessings. -/
def blessChains : List ChainNode := [⟨400, 400, 1⟩, ⟨402, 400, 2⟩]

/-- Fixture: a heal-over-time spell (PERIODIC_HEAL). -/
def hotSpell : SpellInfo :=
  baseSpell 600 [aaEff Aura.auraPeriodicHeal 10 0]

/-- Fixture: a second rank of the HoT. -/
def hotSpell2 : SpellInfo := { hotSpell with id := 601 }

/-- Fixture: the rank chain over the two HoTs. -/
def hotChains : List ChainNode := [⟨600, 600, 1⟩, ⟨601, 600, 2⟩]

/-- P-AUR-6 per-target pin: a second seal displaces the first
seal on the target, across casters. -/
theorem scanOne_seal_displaces_pin :
    scanOne gateStore [] 9 sealSpell2 (mkHeld 410 7) =
      .allows [(410, 7)] := by
  decide

/-- P-AUR-6 per-caster pin: a second blessing from the same
caster displaces the first; from another caster with no chain
rows it coexists (EXC-AUR-8: the ranks gate needs the chain). -/
theorem scanOne_blessing_pins :
    scanOne gateStore [] 7 blessingSpell2 (mkHeld 400 7) =
      .allows [(400, 7)] ∧
    scanOne gateStore [] 9 blessingSpell2 (mkHeld 400 7) =
      .allows [] := by
  decide

/-- Fixture: a Blessing-of-Light rank (DUMMY aura, listed id). -/
def bolSpell : SpellInfo :=
  baseSpell 19977 [aaEff auraDummy 10 0]

/-- EXC-AUR-10 pin (JEF-534 arm 3): exactly the four
`Unit.cpp:3676-3680` ranks list as Blessing of Light. -/
theorem isBlessingOfLight_pins :
    isBlessingOfLight 19977 = true ∧
    isBlessingOfLight 19978 = true ∧
    isBlessingOfLight 19979 = true ∧
    isBlessingOfLight 25890 = true ∧
    isBlessingOfLight 19976 = false ∧
    isBlessingOfLight 25891 = false := by
  decide

/-- EXC-AUR-10 pin (JEF-534 arm 3): a listed Blessing-of-Light
rank displaces its same-spell cross-caster holder, bypassing
`sameSpellReplaces` (which would allow the DUMMY pair). -/
theorem scanOne_bol_displaces_pin :
    scanOne gateStore [] 9 bolSpell (mkHeld 19977 7) =
      .allows [(19977, 7)] := by
  decide

/-- EXC-AUR-9 pin (JEF-589): a same-spell HoT from another
caster displaces via the `hasHot` arm ahead of
`sameSpellReplaces` (C++ `Unit.cpp:3668-3672`), which alone
would stack it (`dotStackAuras` keeps PERIODIC_HEAL). -/
theorem scanOne_same_spell_hot_displaces_pin :
    scanOne [hotSpell] [] 9 hotSpell (mkHeld 600 7) =
      .allows [(600, 7)] := by
  decide

/-- Fixture: a same-spell ALLOW buff (MOD_STAT with the 0x001
custom bit, JEF-588 shape). -/
def allowSpell : SpellInfo :=
  { buffR1 with custom := customAllowStackBetweenCaster }

/-- EXC-AUR-3 pin (JEF-588): a same-spell ALLOW pair from another
caster displaces (C++ `Unit.cpp:3347`), where the SEPARATE bit
would coexist it. -/
theorem scanOne_same_spell_allow_displaces_pin :
    scanOne [] [] 9 allowSpell (mkHeld 100 7) =
      .allows [(100, 7)] := by
  decide

/-- JEF-536 arm-2 pin: a passive PARTY-free pair from another
caster coexists (C++ `Unit.cpp:3646-3666`). -/
theorem scanOne_passive_cross_caster_pin :
    scanOne gateStore [] 9 passiveBuff (mkHeld 500 7) =
      .allows [] := by
  decide

/-- Fixture: a party-aura effect slot with a `SPELL_AURA_NONE`
aura name (area auras build no slot, like the harness rows),
the JEF-533 arm-3 PARTY-involved shape. -/
def partySlot : EffectInfo where
  effect := effectApplyAreaAuraParty
  applyAuraName := 0
  basePoints := 0
  baseDice := 0
  implicitTargetA := targetUnitCaster
  implicitTargetB := 0
  triggerSpell := 0

/-- Fixture: a passive buff carrying the party-aura effect. -/
def passiveParty : SpellInfo :=
  { passiveBuff with
    id := 501
    effects := passiveBuff.effects ++ [partySlot] }

/-- JEF-533 arm-3 pin: a same-spell passive PARTY-involved pair
from another caster coexists (`Unit.cpp:3664` else arm;
`IsRank` is vacuous for identical ids). -/
theorem scanOne_same_spell_passive_pin :
    scanOne (gateStore ++ [passiveParty]) [] 9 passiveParty
        (mkHeld 501 7) = .allows [] := by
  decide

/-- JEF-533 arm-2 pin: periodic-damage ranks from different
casters for the same chain coexist (C++
`Unit.cpp:3762-3766` carve-out). -/
theorem scanOne_dot_carveout_pin :
    scanOne [dotSpell, { dotSpell with id := 201 }]
        [⟨200, 200, 1⟩, ⟨201, 200, 2⟩] 9
        ({ dotSpell with id := 201 }) (mkHeld 200 7) =
      .allows [] := by
  decide

/-- JEF-536 arm-4 pin: a held death-item aura survives a
displacing seal (C++ `Unit.cpp:3702`). -/
theorem scanOne_death_item_held_pin :
    scanOne gateStore [] 7 sealSpell2 (mkHeld 502 7) =
      .allows [] := by
  decide

/-- P-AUR-6 snare pins: the weaker snare is blocked by the
stronger held snare; the stronger displaces the weaker. -/
theorem scanOne_snare_pins :
    scanOne gateStore [] 9 snareWeak (mkHeld 301 7) =
      .blockedBy .snareStrength ∧
    scanOne gateStore [] 9 snareStrong (mkHeld 300 7) =
      .allows [(300, 7)] := by
  decide

/-- P-AUR-6 rank pin: a weaker chained blessing from the same
caster blocks with `specRank`. -/
theorem scanOne_specRank_pin :
    scanOne (gateStore ++ [blessingHi]) blessChains 7 blessingSpell
        (mkHeld 402 7) = .blockedBy .specRank := by
  decide

/-- P-AUR-7 pins: across casters on a chain the stronger rank
wins — the weaker new blessing blocks with `crossRank`, the
stronger displaces. -/
theorem scanOne_crossRank_pins :
    scanOne (gateStore ++ [blessingHi]) blessChains 9 blessingSpell
        (mkHeld 402 7) = .blockedBy .crossRank ∧
    scanOne (gateStore ++ [blessingHi]) blessChains 9 blessingHi
        (mkHeld 400 7) = .allows [(400, 7)] := by
  decide

/-- P-AUR-9 pins: a HoT-shaped new spell promotes a chained pair
into the per-target gate and displaces; without chain rows the
same pair coexists. -/
theorem scanOne_hot_promotion_pins :
    scanOne [hotSpell, hotSpell2] hotChains 9 hotSpell
        (mkHeld 601 7) = .allows [(601, 7)] ∧
    scanOne [hotSpell, hotSpell2] [] 9 hotSpell (mkHeld 601 7) =
      .allows [] := by
  decide

/-- P-AUR-10 pins: a damage DoT beside another caster's holder
of the same spell, and beside an unrelated buff, fires no gate. -/
theorem scanOne_dot_coexists_pins :
    scanOne [dotSpell] [] 9 dotSpell (mkHeld 200 7) = .allows [] ∧
    scanOne gateStore [] 9 dotSpell (mkHeld 100 7) = .allows [] := by
  decide

/-- Fixture: an IsNoStack tail spell (unused family 2, MOD_STAT). -/
def nsSpell : SpellInfo :=
  { baseSpell 700 [aaEff auraModStat 10 0] with
    spellFamilyName := familyUnused }

/-- Fixture: the tail pair's second spell. -/
def nsSpell2 : SpellInfo := { nsSpell with id := 701 }

/-- Fixture: the veto pair's weaker rank (base points 10). -/
def nsVetoLo : SpellInfo :=
  { baseSpell 710 [aaEff auraModStat 10 0] with
    spellFamilyName := familyUnused }

/-- Fixture: the veto pair's stronger rank (base points 20). -/
def nsVetoHi : SpellInfo :=
  { baseSpell 711 [aaEff auraModStat 20 0] with
    spellFamilyName := familyUnused }

/-- Fixture: the rank chain over the veto pair. -/
def nsVetoChains : List ChainNode := [⟨710, 710, 1⟩, ⟨711, 710, 2⟩]

/-- Fixture: a concentration-aura paladin spell. -/
def concSpell : SpellInfo :=
  { baseSpell 720 [aaEff auraModStat 10 0] with
    spellFamilyName := familyPaladin
    spellIconId := 1487 }

/-- Fixture: a second concentration aura. -/
def concSpell2 : SpellInfo := { concSpell with id := 721 }

/-- Fixture: Thunderfury-shaped generic spell (icon shapes that
would fire the generic-icon arm, isolating the id special). -/
def tfSpell : SpellInfo :=
  { baseSpell 21992 [aaEff auraModStat 10 0] with
    spellIconId := 777
    spellVisual := 5 }

/-- Fixture: the Thunderfury pair's second spell. -/
def tfSpell2 : SpellInfo := { tfSpell with id := 27648 }

/-- Fixture: the Thunderfury control (ids broken, arm silent). -/
def tfControl : SpellInfo := { tfSpell with id := 21993 }

/-- Fixture: a same-icon mage spell. -/
def iconSpell : SpellInfo :=
  { baseSpell 730 [aaEff auraModStat 10 0] with
    spellFamilyName := familyMage
    spellIconId := 50
    spellVisual := 7 }

/-- Fixture: the same-icon pair's second spell. -/
def iconSpell2 : SpellInfo := { iconSpell with id := 731 }

/-- Fixture: an icon-1 mage spell. -/
def icon1Spell : SpellInfo :=
  { iconSpell with
    id := 732
    spellIconId := 1 }

/-- Fixture: the icon-1 pair's second spell (shape differs, so
only the icon rule can stack them). -/
def icon1Spell2 : SpellInfo :=
  { baseSpell 733 [aaEff auraModDecreaseSpeed 10 0] with
    spellFamilyName := familyMage
    spellIconId := 1
    spellVisual := 7 }

/-- Fixture: an icon-516 mage spell. -/
def sprintSpell : SpellInfo :=
  { icon1Spell with
    id := 734
    spellIconId := 516 }

/-- Fixture: the icon-516 pair's second spell. -/
def sprintSpell2 : SpellInfo :=
  { icon1Spell2 with
    id := 735
    spellIconId := 516 }

/-- Fixture: a Blink-shaped mage spell (flag side). -/
def blinkSpell : SpellInfo :=
  { baseSpell 740 [aaEff auraModStat 10 0] with
    spellFamilyName := familyMage
    spellFamilyFlags := 0x1_0000 }

/-- Fixture: an Improved-Blink shape (visual/icon side). -/
def blinkImpSpell : SpellInfo :=
  { baseSpell 741 [aaEff auraModStat 10 0] with
    spellFamilyName := familyMage
    spellVisual := 72
    spellIconId := 1499 }

/-- Fixture: a Windfury-shaped shaman spell (mask half). -/
def wfSpell : SpellInfo :=
  { baseSpell 742 [aaEff auraModStat 10 0] with
    spellFamilyName := familyShaman
    spellIconId := 220
    spellFamilyFlags := 0x1 }

/-- Fixture: the Windfury pair's second spell (disjoint mask). -/
def wfSpell2 : SpellInfo :=
  { wfSpell with
    id := 743
    spellFamilyFlags := 0x2 }

/-- P-AUR-17 predicate pins: the NS tail pair refuses stacking
in both orders. -/
theorem isNoStack_tail_pins :
    isNoStackSpellDueToSpell nsSpell nsSpell2 = true ∧
    isNoStackSpellDueToSpell nsSpell2 nsSpell = true := by
  decide

/-- P-AUR-17 head pins: same-spell AURA_UNIQUE decides;
resurrection-sickness and passive mismatches stack. -/
theorem isNoStack_head_pins :
    isNoStackSpellDueToSpell
        { nsSpell with attributesEx := attrExAuraUnique }
        { nsSpell with attributesEx := attrExAuraUnique } = true ∧
    isNoStackSpellDueToSpell nsSpell nsSpell = false ∧
    isNoStackSpellDueToSpell
        { nsSpell with id := resurrectionSicknessSpellId }
        nsSpell2 = false ∧
    isNoStackSpellDueToSpell
        { nsSpell with attributes := attrPassive }
        nsSpell2 = false := by
  decide

/-- P-AUR-17 tail-gate pins: family 0, family mismatch,
positivity mismatch, potions, shape difference, and
dummy-only pairs all stack. -/
theorem isNoStack_tail_false_pins :
    isNoStackSpellDueToSpell nsSpell
        { nsSpell with
          id := 703
          spellFamilyName := familyGeneric } = false ∧
    isNoStackSpellDueToSpell nsSpell
        { nsSpell with
          id := 704
          spellFamilyName := familyMage } = false ∧
    isNoStackSpellDueToSpell nsSpell
        { nsSpell with
          id := 702
          effects := [aaEffEnemy auraModStat 10] } = false ∧
    isNoStackSpellDueToSpell
        { nsSpell with
          id := 705
          spellFamilyName := familyPotion }
        { nsSpell with
          id := 706
          spellFamilyName := familyPotion } = false ∧
    isNoStackSpellDueToSpell nsSpell
        { nsSpell with
          id := 707
          effects := [aaEff auraModDecreaseSpeed 10 0] } = false ∧
    isNoStackSpellDueToSpell
        { nsSpell with
          id := 708
          effects :=
            [⟨effectDummy, auraDummy, 0, 0, targetUnitCaster, 0, 0⟩] }
        { nsSpell with
          id := 709
          effects :=
            [⟨effectDummy, auraDummy, 0, 0, targetUnitCaster, 0, 0⟩] } =
      false := by
  decide

/-- P-AUR-17 special pins: seals refuse; concentration,
Thunderfury (isolated via icon shapes), Blink, and Windfury
stack. -/
theorem isNoStack_special_pins :
    isNoStackSpellDueToSpell sealSpell sealSpell2 = true ∧
    isNoStackSpellDueToSpell concSpell concSpell2 = false ∧
    isNoStackSpellDueToSpell tfSpell tfSpell2 = false ∧
    isNoStackSpellDueToSpell tfControl tfSpell2 = true ∧
    isNoStackSpellDueToSpell blinkSpell blinkImpSpell = false ∧
    isNoStackSpellDueToSpell blinkImpSpell blinkSpell = false ∧
    isNoStackSpellDueToSpell wfSpell wfSpell2 = false := by
  decide

/-- P-AUR-17 generic-icon pins: the same-icon arm fires; a
modifier, icon 1, and icon 516 all defeat it. -/
theorem isNoStack_generic_icon_pins :
    isNoStackSpellDueToSpell iconSpell iconSpell2 = true ∧
    isNoStackSpellDueToSpell iconSpell
        { iconSpell2 with
          effects := [aaEff auraAddPctModifier 10 0] } = false ∧
    isNoStackSpellDueToSpell icon1Spell icon1Spell2 = false ∧
    isNoStackSpellDueToSpell sprintSpell sprintSpell2 = false := by
  decide

/-- P-AUR-17 scan pin: the NS tail pair displaces cross-caster. -/
theorem scanOne_noStack_displaces_pin :
    scanOne [nsSpell, nsSpell2] [] 9 nsSpell2 (mkHeld 700 7) =
      .allows [(700, 7)] := by
  decide

/-- P-AUR-17 exclusion pin: per-caster-spec pairs never reach
the arm (the golden id=59 twin: blessings coexist). -/
theorem scanOne_noStack_perCaster_excluded_pin :
    scanOne gateStore [] 9 blessingSpell2 (mkHeld 400 7) =
      .allows [] := by
  decide

/-- P-AUR-17 veto pins: a chained weaker newcomer blocks with
`noStackRank`; the stronger displaces. -/
theorem scanOne_noStackRank_veto_pins :
    scanOne [nsVetoLo, nsVetoHi] nsVetoChains 9 nsVetoLo
        (mkHeld 711 7) = .blockedBy .noStackRank ∧
    scanOne [nsVetoLo, nsVetoHi] nsVetoChains 9 nsVetoHi
        (mkHeld 710 7) = .allows [(710, 7)] := by
  decide

set_option linter.flexible false in
-- The JEF-533 fallthrough equation is inaccessible, so the
-- proof below reverts the holder to split it; that sequence
-- trips the flexible-tactic linter, silenced for this theorem
-- only.
set_option maxHeartbeats 800000 in
-- Heartbeat budget: JEF-588 adds one more same-spell branch
-- (ALLOW displaces ahead of channeled), so the split needs
-- more heartbeats — no theorem split, no further raise.
/-- Scan shape: an allowing `scanOne` displaces nothing or
exactly the scanned holder's own pair. This is what makes the
holder-set exclusivity corollaries below go through: a holder
that survives displacement was allowed with no pair. -/
theorem scanOne_allows_shape {store : List SpellInfo}
    {chains : List ChainNode} {caster : Nat} {new : SpellInfo}
    {h : Held} {pairs : List (Nat × Nat)}
    (hh : scanOne store chains caster new h = .allows pairs) :
    pairs = [] ∨ pairs = [heldPair h] := by
  unfold scanOne at hh
  dsimp only at hh
  split_ifs at hh
  all_goals repeat' split at hh
  all_goals cases hh
  all_goals simp_all [heldPair]
  -- The restructured passive gate (JEF-533 arm 3) leaves its
  -- branch tree in an inaccessible fallthrough equation;
  -- revert the holder to reintroduce that equation accessibly,
  -- then split it.
  revert h
  intro h hne htrig hlook hgate
  obtain ⟨hA, hITE⟩ := hgate
  split at hITE
  all_goals simp_all
  split at hITE
  all_goals simp_all

/-! ## Spell groups (P-AUR-18, JEF-535 arm2) -/

/-- Fixture: the group pair's weaker member (MOD_STAT 10). -/
def gpSpell : SpellInfo := baseSpell 750 [aaEff auraModStat 10 0]

/-- Fixture: the group pair's stronger member (MOD_STAT 20). -/
def gpSpell2 : SpellInfo := baseSpell 751 [aaEff auraModStat 20 0]

/-- Fixture: the exclusive pair's first member. -/
def exSpell : SpellInfo := baseSpell 752 [aaEff auraModStat 10 0]

/-- Fixture: the exclusive pair's second member. -/
def exSpell2 : SpellInfo := baseSpell 753 [aaEff auraModStat 25 0]

/-- Fixture: the trigger pair's held member. -/
def ntSpell : SpellInfo := baseSpell 754 [aaEff auraModStat 10 0]

/-- Fixture: the trigger pair's newcomer (triggers 754). -/
def ntSpell2 : SpellInfo :=
  baseSpell 755 [{ aaEff auraModStat 20 0 with triggerSpell := 754 }]

/-- Fixture: a powerful-chain group over the GP pair. -/
def gpGroup : SpellGroup := ⟨801, [750, 751]⟩

/-- Fixture: an exclusive group over the EX pair. -/
def exGroup : SpellGroup := ⟨802, [752, 753]⟩

/-- Fixture: a powerful-chain group over the NT pair. -/
def ntGroup : SpellGroup := ⟨803, [754, 755]⟩

/-- Fixture: the group table over all three pairs. -/
def gpGroups : List SpellGroup := [gpGroup, exGroup, ntGroup]

/-- Fixture: the stack rules over the group table. -/
def gpRules : List (Nat × Nat) :=
  [(801, groupStackRulePowerfulChain), (802, groupStackRuleExclusive),
   (803, groupStackRulePowerfulChain)]

/-- Fixture: the spell store over the group pairs. -/
def gpStore : List SpellInfo :=
  [gpSpell, gpSpell2, exSpell, exSpell2, ntSpell, ntSpell2]

/-- Fixture: a nested group (member -805 names `innerGroup`). -/
def outerGroup : SpellGroup := ⟨804, [760, -805]⟩

/-- Fixture: the nested group's target. -/
def innerGroup : SpellGroup := ⟨805, [761, 762]⟩

/-- P-AUR-18 rule pins: the GP pair shares the
powerful-chain group (order-blind); the EX pair shares
the exclusive group; same-chain pairs collapse to `none`;
ungrouped pairs read `none`. -/
theorem checkSpellGroupStackRules_pins :
    checkSpellGroupStackRules [] gpGroups gpRules 751 750 =
      some (groupStackRulePowerfulChain, 801) ∧
    checkSpellGroupStackRules [] gpGroups gpRules 750 751 =
      some (groupStackRulePowerfulChain, 801) ∧
    checkSpellGroupStackRules [] gpGroups gpRules 752 753 =
      some (groupStackRuleExclusive, 802) ∧
    checkSpellGroupStackRules nsVetoChains gpGroups gpRules 711 710 =
      none ∧
    checkSpellGroupStackRules [] gpGroups gpRules 750 752 = none := by
  decide

/-- P-AUR-18 order pins: the later member outranks, not
vice versa; an explicit `DEFAULT` entry on the lower
common group does not stop the search. -/
theorem isMorePowerfulSpell_pins :
    isMorePowerfulSpell gpGroups 751 750 801 = true ∧
    isMorePowerfulSpell gpGroups 750 751 801 = false ∧
    checkSpellGroupStackRules [] [⟨800, [750, 751]⟩, gpGroup]
        [(800, groupStackRuleDefault),
         (801, groupStackRulePowerfulChain)] 750 751 =
      some (groupStackRulePowerfulChain, 801) := by
  decide

/-- P-AUR-18 list pins: `ListMore`/`ListLess` over the GP
group; heads/tails list nothing; exclusive groups never
list; unlisted spells list nothing; a nested member after
the target wraps mod 2^32 like the C++ `push_back`. -/
theorem listPowerfulSpells_pins :
    listMorePowerfulSpells gpGroups gpRules 750 = [751] ∧
    listMorePowerfulSpells gpGroups gpRules 751 = [] ∧
    listLessPowerfulSpells gpGroups gpRules 751 = [750] ∧
    listLessPowerfulSpells gpGroups gpRules 750 = [] ∧
    listMorePowerfulSpells gpGroups gpRules 752 = [] ∧
    listLessPowerfulSpells gpGroups gpRules 753 = [] ∧
    listMorePowerfulSpells gpGroups gpRules 999 = [] ∧
    listMorePowerfulSpells [⟨809, [770, -810]⟩]
        [(809, groupStackRulePowerfulChain)] 770 =
      [4294966486] := by
  decide

/-- P-AUR-18 nesting pins: the outer group resolves
through the nested ref; a reference cycle terminates
with the members found (none here). -/
theorem resolveGroupSpells_pins :
    (resolveGroupSpells [outerGroup, innerGroup] 804).contains 760 =
      true ∧
    (resolveGroupSpells [outerGroup, innerGroup] 804).contains 761 =
      true ∧
    (resolveGroupSpells [outerGroup, innerGroup] 804).contains 762 =
      true ∧
    resolveGroupSpells [⟨806, [-807]⟩, ⟨807, [-806]⟩] 806 = [] := by
  decide

/-- P-AUR-18 `:868` pins: the NS tail pair
(predicate-true) goes false under a shared group; bare
it reads true. -/
theorem isNoStack_group_precheck_pins :
    isNoStackSpellDueToSpell nsSpell nsSpell2 = true ∧
    isNoStackSpellDueToSpell nsSpell nsSpell2 [] [⟨810, [700, 701]⟩]
        [(810, groupStackRulePowerfulChain)] = false := by
  decide

/-- P-AUR-18 scan pins: the weaker group newcomer blocks
with `groupChain` (the same pair allows with no groups —
the group arm decides first); the stronger displaces;
the exclusive rule displaces order-blind. -/
theorem scanOne_groupChain_pins :
    scanOne [gpSpell, gpSpell2] [] 9 gpSpell (mkHeld 751 7)
        [gpGroup] [(801, groupStackRulePowerfulChain)] =
      .blockedBy .groupChain ∧
    scanOne [gpSpell, gpSpell2] [] 9 gpSpell (mkHeld 751 7) =
      .allows [] ∧
    scanOne [gpSpell, gpSpell2] [] 9 gpSpell2 (mkHeld 750 7)
        [gpGroup] [(801, groupStackRulePowerfulChain)] =
      .allows [(750, 7)] ∧
    scanOne [exSpell, exSpell2] [] 9 exSpell2 (mkHeld 752 7)
        [exGroup] [(802, groupStackRuleExclusive)] =
      .allows [(752, 7)] := by
  decide

/-- P-AUR-18 strip pins: the stronger group newcomer
strips the weaker through `stackGate` (displace); the
trigger-linked pair strips even though the in-loop scan
skips it (isolating the post-loop strip). -/
theorem stackGate_groupChain_strip_pins :
    stackGate [gpSpell, gpSpell2] [] [mkHeld 750 7] 9 gpSpell2 1000 []
        [gpGroup] [(801, groupStackRulePowerfulChain)] =
      .displace [(750, 7)] ∧
    stackGate [ntSpell, ntSpell2] [] [mkHeld 754 7] 9 ntSpell2 1000 []
        [ntGroup] [(803, groupStackRulePowerfulChain)] =
      .displace [(754, 7)] := by
  decide

/-- P-AUR-18 veto pin: the weaker group newcomer blocks at
the gate with no removals. -/
theorem stackGate_groupChain_veto_pin :
    stackGate [gpSpell, gpSpell2] [] [mkHeld 751 7] 9 gpSpell 1000 []
        [gpGroup] [(801, groupStackRulePowerfulChain)] =
      .block .groupChain [] := by
  decide

/-! ## Exclusivity scan: the holder list (`exclusivityScan`) -/

/-- One scan step: the cons case of `exclusivityScan`. -/
theorem exclusivityScan_cons (store : List SpellInfo)
    (chains : List ChainNode) (caster : Nat) (new : SpellInfo)
    (y : Held) (ys : List Held) :
    exclusivityScan store chains caster new (y :: ys) =
      match scanOne store chains caster new y with
      | .blockedBy r => .blockedBy r
      | .allows pushed =>
        match exclusivityScan store chains caster new ys with
        | .blockedBy r => .blockedBy r
        | .allows more => .allows (pushed ++ more) := rfl

/-- The scan over no holders allows, displacing nothing. -/
theorem exclusivityScan_nil (store : List SpellInfo)
    (chains : List ChainNode) (caster : Nat) (new : SpellInfo) :
    exclusivityScan store chains caster new [] = .allows [] := rfl

/-- If the scan allows, every holder was allowed on its own, and
the pairs it named are among the scan's pairs. -/
theorem exclusivityScan_allows_scanOne {store : List SpellInfo}
    {chains : List ChainNode} {caster : Nat} {new : SpellInfo}
    {hs : List Held} {pairs : List (Nat × Nat)}
    (hscan : exclusivityScan store chains caster new hs =
      .allows pairs) :
    ∀ h ∈ hs, ∃ p, scanOne store chains caster new h = .allows p ∧
      p ⊆ pairs := by
  induction hs generalizing pairs with
  | nil => intro h hm; simp at hm
  | cons y ys ih =>
      intro h hm
      rw [exclusivityScan_cons] at hscan
      cases h1 : scanOne store chains caster new y with
      | blockedBy r => rw [h1] at hscan; cases hscan
      | allows p1 =>
          rw [h1] at hscan
          cases h2 : exclusivityScan store chains caster new ys with
          | blockedBy r => rw [h2] at hscan; cases hscan
          | allows p2 =>
              rw [h2] at hscan
              injection hscan with hscan
              subst hscan
              rcases List.mem_cons.mp hm with rfl | hm
              · exact ⟨p1, h1,
                  fun q hq => List.mem_append_left p2 hq⟩
              · obtain ⟨p, hp, hsub⟩ := ih h2 h hm
                exact ⟨p, hp,
                  fun q hq => List.mem_append_right p1 (hsub hq)⟩

/-- If the scan blocks, some holder blocks with that very
reason. -/
theorem exclusivityScan_blocked_scanOne {store : List SpellInfo}
    {chains : List ChainNode} {caster : Nat} {new : SpellInfo}
    {hs : List Held} {r : BlockReason}
    (hscan : exclusivityScan store chains caster new hs =
      .blockedBy r) :
    ∃ h ∈ hs, scanOne store chains caster new h = .blockedBy r := by
  induction hs with
  | nil => simp [exclusivityScan_nil] at hscan
  | cons y ys ih =>
      rw [exclusivityScan_cons] at hscan
      cases h1 : scanOne store chains caster new y with
      | blockedBy r' =>
          rw [h1] at hscan
          injection hscan with hscan
          subst hscan
          exact ⟨y, by simp, h1⟩
      | allows p1 =>
          rw [h1] at hscan
          cases h2 : exclusivityScan store chains caster new ys with
          | blockedBy r' =>
              rw [h2] at hscan
              injection hscan with hscan
              subst hscan
              obtain ⟨h, hm, hh⟩ := ih h2
              exact ⟨h, by simp [hm], hh⟩
          | allows p2 => rw [h2] at hscan; cases hscan

/-- If every holder is allowed with no pair, the scan allows
with no pairs. -/
theorem exclusivityScan_allows_nil_of_all_nil
    {store : List SpellInfo} {chains : List ChainNode}
    {caster : Nat} {new : SpellInfo} {hs : List Held}
    (h : ∀ x ∈ hs, scanOne store chains caster new x = .allows []) :
    exclusivityScan store chains caster new hs = .allows [] := by
  induction hs with
  | nil => rfl
  | cons y ys ih =>
      rw [exclusivityScan_cons, h y (by simp),
        ih (fun x hx => h x (by simp [hx]))]
      rfl

/-! ## Displacement execution (`displacePairs`, `displaceSpells`) -/

/-- Displacing no pairs changes nothing. -/
theorem displacePairs_nil (hs : List Held) :
    displacePairs hs [] = (hs, []) := rfl

/-- Displacing no spells changes nothing. -/
theorem displaceSpells_nil (hs : List Held) :
    displaceSpells hs [] = (hs, []) := rfl

/-- One pair-displacement step strips that pair, then continues
on the survivors. -/
theorem displacePairs_cons (hs : List Held) (sid caster : Nat)
    (rest : List (Nat × Nat)) :
    (displacePairs hs ((sid, caster) :: rest)).1 =
      (displacePairs (removePair hs sid caster).1 rest).1 := rfl

/-- One spell-displacement step strips that spell, then
continues on the survivors. -/
theorem displaceSpells_cons (hs : List Held) (sid : Nat)
    (rest : List Nat) :
    (displaceSpells hs (sid :: rest)).1 =
      (displaceSpells (removeAllOfSpell hs sid).1 rest).1 := rfl

/-- A pair-displacement survivor was held and its pair was not
displaced. -/
theorem displacePairs_survivor_mem {hs : List Held}
    {pairs : List (Nat × Nat)} {h : Held}
    (hm : h ∈ (displacePairs hs pairs).1) :
    h ∈ hs ∧ heldPair h ∉ pairs := by
  induction pairs generalizing hs with
  | nil => exact ⟨hm, by simp⟩
  | cons pr rest ih =>
      obtain ⟨sid, caster⟩ := pr
      rw [displacePairs_cons] at hm
      obtain ⟨hmid, hrest⟩ := ih hm
      have hmid := (removePair_mem).1.mp hmid
      refine ⟨hmid.1, ?_⟩
      simp only [List.mem_cons, not_or]
      refine ⟨?_, hrest⟩
      intro heq
      apply hmid.2
      exact Prod.ext_iff.mp heq

/-- A spell-displacement survivor was held and its spell was not
displaced. -/
theorem displaceSpells_survivor_mem {hs : List Held}
    {ids : List Nat} {h : Held}
    (hm : h ∈ (displaceSpells hs ids).1) :
    h ∈ hs ∧ h.base.spellId ∉ ids := by
  induction ids generalizing hs with
  | nil => exact ⟨hm, by simp⟩
  | cons sid rest ih =>
      rw [displaceSpells_cons] at hm
      obtain ⟨hmid, hrest⟩ := ih hm
      have hmid := (removeAllOfSpell_mem).1.mp hmid
      exact ⟨hmid.1, by
        simp only [List.mem_cons, not_or]
        exact ⟨hmid.2, hrest⟩⟩

/-- Every pair a pair-displacement reports was requested and was
actually held. -/
theorem displacePairs_removed_mem {hs : List Held}
    {pairs : List (Nat × Nat)} {q : Nat × Nat}
    (hm : q ∈ (displacePairs hs pairs).2) :
    q ∈ pairs ∧ ∃ h ∈ hs, heldPair h = q := by
  induction pairs generalizing hs with
  | nil => rw [displacePairs_nil] at hm; simp at hm
  | cons pr rest ih =>
      obtain ⟨sid, caster⟩ := pr
      have hstep : (displacePairs hs ((sid, caster) :: rest)).2 =
          ((removePair hs sid caster).2.map heldPair) ++
            (displacePairs (removePair hs sid caster).1 rest).2 :=
        rfl
      rw [hstep, List.mem_append] at hm
      cases hm with
      | inl hm =>
          rw [List.mem_map] at hm
          obtain ⟨h, hm, rfl⟩ := hm
          have hm := (removePair_mem).2.mp hm
          exact ⟨by simp [heldPair, hm.2.1, hm.2.2], h, hm.1, rfl⟩
      | inr hm =>
          obtain ⟨hq, h, hmem, rfl⟩ := ih hm
          refine ⟨by simp [hq], h, ?_, rfl⟩
          have hmem := (removePair_mem).1.mp hmem
          exact hmem.1

/-- Every pair a spell-displacement reports names a requested
spell and was actually held. -/
theorem displaceSpells_removed_mem {hs : List Held}
    {ids : List Nat} {q : Nat × Nat}
    (hm : q ∈ (displaceSpells hs ids).2) :
    q.1 ∈ ids ∧ ∃ h ∈ hs, heldPair h = q := by
  induction ids generalizing hs with
  | nil => rw [displaceSpells_nil] at hm; simp at hm
  | cons sid rest ih =>
      have hstep : (displaceSpells hs (sid :: rest)).2 =
          ((removeAllOfSpell hs sid).2.map heldPair) ++
            (displaceSpells (removeAllOfSpell hs sid).1 rest).2 :=
        rfl
      rw [hstep, List.mem_append] at hm
      cases hm with
      | inl hm =>
          rw [List.mem_map] at hm
          obtain ⟨h, hm, rfl⟩ := hm
          have hm := (removeAllOfSpell_mem).2.mp hm
          exact ⟨by simp [heldPair, hm.2], h, hm.1, rfl⟩
      | inr hm =>
          obtain ⟨hq, h, hmem, rfl⟩ := ih hm
          refine ⟨by simp [hq], h, ?_, rfl⟩
          have hmem := (removeAllOfSpell_mem).1.mp hmem
          exact hmem.1

/-! ## The gate step (`gateStep`, `stackGate`) -/

/-- If the pair is held, refresh finds it. -/
theorem refreshFirstHeld_some_of_mem {hs : List Held}
    {sid caster : Nat} {h : Held} (hmem : h ∈ hs)
    (hId : h.base.spellId = sid) (hCaster : h.base.caster = caster)
    {d : Int} {fx : List (Option Aura.EffectState)} :
    ∃ out, refreshFirstHeld hs sid caster d fx = some out := by
  induction hs with
  | nil => simp at hmem
  | cons y ys ih =>
      by_cases hm : y.base.spellId = sid ∧ y.base.caster = caster
      · exact ⟨refreshHeld y d fx :: ys,
          refreshFirstHeld_head_match hm.1 hm.2⟩
      · rw [refreshFirstHeld_head_no_match hm]
        rcases List.mem_cons.mp hmem with rfl | hmem
        · exact absurd ⟨hId, hCaster⟩ hm
        · obtain ⟨out, hout⟩ := ih hmem
          exact ⟨y :: out, by simp [hout]⟩

/-- Refresh precedence: a held pair of a plain spell
refreshes in place and nothing else runs — except the
charged-only shape, which rebuilds
(`gateStep_of_charged_rebuild`), and the stacking shape,
which doses (`gateStep_of_dose`). -/
theorem gateStep_of_refresh {store : List SpellInfo}
    {chains : List ChainNode} {hs : List Held} {caster : Nat}
    {new : SpellInfo} {out : List Held} {d : Int}
    {fx : List (Option Aura.EffectState)}
    (h : refreshFirstHeld hs new.id caster d fx = some out)
    (hRoute : refreshRoute new = .inPlace)
    (hSkip : passiveSelfStackSkipsRefresh new = false) :
    gateStep store chains hs caster new d fx = (.refresh, out) := by
  simp [gateStep, hSkip, h, hRoute]

/-- Charged-only precedence: a held pair of a charged-only
spell rebuilds through `rebuildRefresh` under the same
`refresh` verdict. -/
theorem gateStep_of_charged_rebuild {store : List SpellInfo}
    {chains : List ChainNode} {hs : List Held} {caster : Nat}
    {new : SpellInfo} {out : List Held} {d : Int}
    {fx : List (Option Aura.EffectState)}
    (h : refreshFirstHeld hs new.id caster d fx = some out)
    (hRoute : refreshRoute new = .rebuild)
    (hSkip : passiveSelfStackSkipsRefresh new = false) :
    gateStep store chains hs caster new d fx =
      (.refresh, rebuildRefresh hs new caster d fx) := by
  simp [gateStep, hSkip, h, hRoute]

/-- Stacking precedence: a held pair of a stacking spell
doses through `doseFirstHeld` under the same `refresh`
verdict (the pair persists with a full clock and an
empty removed list, which is exactly what the DRT
inference reads as `refresh`). -/
theorem gateStep_of_dose {store : List SpellInfo}
    {chains : List ChainNode} {hs : List Held} {caster : Nat}
    {new : SpellInfo} {out : List Held} {d : Int}
    {fx : List (Option Aura.EffectState)}
    (h : refreshFirstHeld hs new.id caster d fx = some out)
    (hRoute : refreshRoute new = .dose)
    (hSkip : passiveSelfStackSkipsRefresh new = false) :
    gateStep store chains hs caster new d fx =
      (.refresh,
        doseFirstHeld hs new.id caster new.stackAmount) := by
  simp [gateStep, hSkip, h, hRoute]

/-- A higher held buff rank blocks before any removal: holders
untouched, nothing removed. -/
theorem gateStep_of_buff_block {store : List SpellInfo}
    {chains : List ChainNode} {hs : List Held} {caster : Nat}
    {new : SpellInfo} {d : Int}
    {fx : List (Option Aura.EffectState)}
    (hRef : refreshFirstHeld hs new.id caster d fx = none)
    (hCmp : (chainRankCompare store chains hs new).1 = true)
    (hSkip : passiveSelfStackSkipsRefresh new = false) :
    gateStep store chains hs caster new d fx =
      (.block .buffRank [], hs) := by
  simp [gateStep, hSkip, hRef, hCmp]

/-- `stackGate` is the verdict projection of `gateStep`. -/
theorem stackGate_eq (store : List SpellInfo)
    (chains : List ChainNode) (hs : List Held) (caster : Nat)
    (new : SpellInfo) (d : Int)
    (fx : List (Option Aura.EffectState)) :
    stackGate store chains hs caster new d fx =
      (gateStep store chains hs caster new d fx).1 := rfl

/-- The landed shape of a gate step: refresh found nothing, no
higher buff rank is held, the scan over the chain-lower
survivors allows with pairs, the output is exactly the pairwise
displacement of those survivors, and the verdict is fresh or
displaces exactly the stripped lowers plus the scan pairs. -/
theorem gateStep_landed_shape {store : List SpellInfo}
    {chains : List ChainNode} {hs : List Held} {caster : Nat}
    {new : SpellInfo} {v : Verdict} {out : List Held} {d : Int}
    {fx : List (Option Aura.EffectState)}
    (hstep : gateStep store chains hs caster new d fx = (v, out))
    (hv : v = .fresh ∨ ∃ r, v = .displace r)
    (hSkip : passiveSelfStackSkipsRefresh new = false) :
    refreshFirstHeld hs new.id caster d fx = none ∧
    (chainRankCompare store chains hs new).1 = false ∧
    ∃ pairs,
      exclusivityScan store chains caster new
          (displaceSpells hs
            (chainRankCompare store chains hs new).2).1 =
        .allows pairs ∧
      out = (displacePairs
          (displaceSpells hs
            (chainRankCompare store chains hs new).2).1 pairs).1 ∧
      (v = .fresh ∨
        v = .displace
          ((displaceSpells hs
              (chainRankCompare store chains hs new).2).2 ++
            (displacePairs
              (displaceSpells hs
                (chainRankCompare store chains hs new).2).1
              pairs).2)) := by
  unfold gateStep at hstep
  simp only [hSkip] at hstep
  cases hRef : refreshFirstHeld hs new.id caster d fx with
  | some out' =>
      rw [hRef] at hstep
      cases hr : refreshRoute new <;> rw [hr] at hstep <;>
        injection hstep with hv' _ <;> rw [← hv'] at hv <;>
        (rcases hv with h | ⟨r, h⟩ <;> cases h)
  | none =>
      rw [hRef] at hstep
      by_cases hCmp :
          (chainRankCompare store chains hs new).1 = true
      · rw [ite_eq_left hCmp] at hstep
        injection hstep with hv' _
        rw [← hv'] at hv
        rcases hv with h | ⟨r, h⟩ <;> cases h
      · have hCmpF :
            (chainRankCompare store chains hs new).1 = false := by
          cases hcv : (chainRankCompare store chains hs new).1 with
          | false => rfl
          | true => exact absurd hcv hCmp
        rw [ite_eq_right hCmp] at hstep
        cases hScan : exclusivityScan store chains caster new
            (displaceSpells hs
              (chainRankCompare store chains hs new).2).1 with
        | blockedBy r =>
            rw [hScan] at hstep
            injection hstep with hv' _
            rw [← hv'] at hv
            rcases hv with h | ⟨r', h⟩ <;> cases h
        | allows pairs =>
            rw [hScan] at hstep
            dsimp only at hstep
            -- The strip is vacuous with no groups: reduce it
            -- away so the funnel equation below is the old one.
            have hStrip : listLessPowerfulSpells [] [] new.id = [] := rfl
            simp only [hStrip, displaceSpells, List.append_nil] at hstep
            cases hEmp : ((displaceSpells hs
                (chainRankCompare store chains hs new).2).2 ++
              (displacePairs (displaceSpells hs
                  (chainRankCompare store chains hs new).2).1
                pairs).2).isEmpty with
            | true =>
                rw [ite_eq_left hEmp] at hstep
                injection hstep with hv' hout
                exact ⟨rfl, hCmpF, pairs, rfl, hout.symm,
                  Or.inl hv'.symm⟩
            | false =>
                have hNE : ¬ (((displaceSpells hs
                    (chainRankCompare store chains hs new).2).2 ++
                  (displacePairs (displaceSpells hs
                      (chainRankCompare store chains hs new).2).1
                    pairs).2).isEmpty = true) := by
                  simp [hEmp]
                rw [ite_eq_right hNE] at hstep
                injection hstep with hv' hout
                exact ⟨rfl, hCmpF, pairs, rfl, hout.symm,
                  Or.inr hv'.symm⟩

/-- Holder-set exclusivity, gate half: after a landed gate step
(fresh or displace), every surviving holder is non-conflicting
with the new application — its scan allows with no pair. With
the fresh holder appended by `applyAura`, no exclusive group
(the per-target, per-caster, ranks, HoT-promoted, passive, and
same-spell arms of `scanOne`) then contains two holders. -/
theorem gateStep_landed_no_conflict {store : List SpellInfo}
    {chains : List ChainNode} {hs : List Held} {caster : Nat}
    {new : SpellInfo} {v : Verdict} {out : List Held} {d : Int}
    {fx : List (Option Aura.EffectState)}
    (hstep : gateStep store chains hs caster new d fx = (v, out))
    (hv : v = .fresh ∨ ∃ r, v = .displace r)
    (hSkip : passiveSelfStackSkipsRefresh new = false) :
    ∀ h ∈ out, scanOne store chains caster new h = .allows [] := by
  obtain ⟨_, _, pairs, hScan, hout, _⟩ :=
    gateStep_landed_shape hstep hv hSkip
  intro h hm
  rw [hout] at hm
  obtain ⟨hmid, hpair⟩ := displacePairs_survivor_mem hm
  obtain ⟨p, hp, hsub⟩ :=
    exclusivityScan_allows_scanOne hScan h hmid
  cases scanOne_allows_shape hp with
  | inl hp0 => rwa [hp0] at hp
  | inr hp1 =>
      exfalso
      apply hpair
      apply hsub
      rw [hp1]
      simp

/-- After a landed gate step, no survivor carries the new
application's own pair: the pair is held at most by the holder
about to land. -/
theorem gateStep_landed_no_same_pair {store : List SpellInfo}
    {chains : List ChainNode} {hs : List Held} {caster : Nat}
    {new : SpellInfo} {v : Verdict} {out : List Held} {d : Int}
    {fx : List (Option Aura.EffectState)}
    (hstep : gateStep store chains hs caster new d fx = (v, out))
    (hv : v = .fresh ∨ ∃ r, v = .displace r)
    (hSkip : passiveSelfStackSkipsRefresh new = false) :
    ∀ h ∈ out,
      ¬ (h.base.spellId = new.id ∧ h.base.caster = caster) := by
  obtain ⟨hRef, _, pairs, _, hout, _⟩ :=
    gateStep_landed_shape hstep hv hSkip
  intro h hm hpair
  rw [hout] at hm
  obtain ⟨hmid, _⟩ := displacePairs_survivor_mem hm
  obtain ⟨hmem, _⟩ := displaceSpells_survivor_mem hmid
  obtain ⟨out', hout'⟩ :=
    refreshFirstHeld_some_of_mem hmem hpair.1 hpair.2
  rw [hRef] at hout'
  cases hout'

/-- Every pair a displace verdict reports was actually held
before the step. -/
theorem gateStep_displace_removed_mem {store : List SpellInfo}
    {chains : List ChainNode} {hs : List Held} {caster : Nat}
    {new : SpellInfo} {removed : List (Nat × Nat)}
    {out : List Held} {q : Nat × Nat} {d : Int}
    {fx : List (Option Aura.EffectState)}
    (hstep : gateStep store chains hs caster new d fx =
      (.displace removed, out)) (hm : q ∈ removed)
    (hSkip : passiveSelfStackSkipsRefresh new = false) :
    ∃ h ∈ hs, heldPair h = q := by
  obtain ⟨_, _, pairs, _, _, hv⟩ :=
    gateStep_landed_shape hstep (Or.inr ⟨removed, rfl⟩) hSkip
  cases hv with
  | inl hv => cases hv
  | inr hv =>
      injection hv with hv
      rw [hv, List.mem_append] at hm
      cases hm with
      | inl hm =>
          obtain ⟨_, h, hmem, hq⟩ := displaceSpells_removed_mem hm
          exact ⟨h, hmem, hq⟩
      | inr hm =>
          obtain ⟨_, h, hmem, hq⟩ := displacePairs_removed_mem hm
          obtain ⟨hmem2, _⟩ := displaceSpells_survivor_mem hmem
          exact ⟨h, hmem2, hq⟩

/-- Verdict pins through the full gate: refresh (even with a
higher buff rank held by another caster — refresh runs first),
buff-rank block, lower-rank displacement, and the empty-target
fresh landing. -/
theorem stackGate_pins :
    stackGate gateStore buffChains [mkHeld 100 7] 7 buffR1 1000 [] =
      .refresh ∧
    stackGate gateStore buffChains [mkHeld 100 7, mkHeld 101 8] 7
        buffR1 1000 [] = .refresh ∧
    stackGate gateStore buffChains [mkHeld 101 8] 7 buffR1 1000 [] =
      .block .buffRank [] ∧
    stackGate gateStore buffChains [mkHeld 100 8] 7 buffR2 1000 [] =
      .displace [(100, 8)] ∧
    stackGate [] [] [] 7 buffR1 1000 [] = .fresh := by
  decide

/-- Strongest-wins pins through the full gate: the weak snare
blocks against the strong held snare with nothing removed; the
strong snare displaces the weak. A seal displaces per-target. -/
theorem stackGate_strongest_wins_pins :
    stackGate gateStore [] [mkHeld 301 8] 7 snareWeak 1000 [] =
      .block .snareStrength [] ∧
    stackGate gateStore [] [mkHeld 300 8] 7 snareStrong 1000 [] =
      .displace [(300, 8)] ∧
    stackGate gateStore [] [mkHeld 410 8] 7 sealSpell2 1000 [] =
      .displace [(410, 8)] := by
  decide

/-- P-AUR-10 pin: a DoT lands fresh beside another caster's
holder of the same spell. -/
theorem stackGate_coexist_pins :
    stackGate [dotSpell] [] [mkHeld 200 8] 7 dotSpell 3000 [] =
        .fresh := by
  decide

/-- EXC-AUR-7 pin (JEF-533 arm 2): a same-caster higher rank of
a non-buff chain displaces the lower rank (C++
`Unit.cpp:3769-3786` via the `IsRank` disjunct); the
lower-rank shape rides the golden `apply-nonbuff-ranks`
step. -/
theorem stackGate_samecaster_rank_displaces :
    stackGate [dotSpell, { dotSpell with id := 201 }]
        [⟨200, 200, 1⟩, ⟨201, 200, 2⟩] [mkHeld 200 7] 7
        ({ dotSpell with id := 201 }) 3000 [] =
        .displace [(200, 7)] := by
  decide

/-- Fixture: a caster-target snare, rank 1 (buff-shaped, so its
chain enters the rank compare; snare-classed, so the scan
strength test applies). -/
def cSnareLow : SpellInfo :=
  baseSpell 700 [aaEff auraModDecreaseSpeed (-30) 0]

/-- Fixture: rank 2 of the caster-target snare chain, weaker in
magnitude than the held enemy snare below. -/
def cSnareNew : SpellInfo :=
  baseSpell 701 [aaEff auraModDecreaseSpeed (-10) 0]

/-- Fixture: a strong enemy snare outside the chain. -/
def cSnareStrong : SpellInfo :=
  baseSpell 702 [aaEffEnemy auraModDecreaseSpeed (-50)]

/-- Block-after-strip pin: the chain lower is stripped first,
then the scan blocks on snare strength — the block verdict
carries the already-removed pair and the stripped holder stays
gone. -/
theorem gateStep_block_after_strip_pin :
    gateStep [cSnareLow, cSnareNew, cSnareStrong]
        [⟨700, 700, 1⟩, ⟨701, 700, 2⟩]
        [mkHeld 700 8, mkHeld 702 9] 7 cSnareNew 1000 [] =
      (.block .snareStrength [(700, 8)], [mkHeld 702 9]) := by
  decide

/-! ## Full application (`applyAura`) -/

/-- Suppression precedes everything: a `none` duration applies
nothing — not even a refresh of a held pair. -/
theorem applyAura_none_duration (store : List SpellInfo)
    (chains : List ChainNode) (hs : List Held) (victim caster : Nat)
    (alive : Bool)
    (new : SpellInfo) (effs : List (Option Aura.EffectState))
    (now : Nat) :
    applyAura store chains hs victim caster alive new none effs now =
      none :=
  rfl

/-! ## Dead-victim backstop (U-AUR-2) -/

/-- A live victim always takes the aura. -/
theorem deadVictimTakes_alive (spell : SpellInfo) :
    deadVictimTakes spell true = true := by
  simp [deadVictimTakes]

/-- Dead-target eligibility suffices for a dead victim. -/
theorem deadVictimTakes_of_canTargetDead {spell : SpellInfo}
    {alive : Bool} (h : canTargetDeadTarget spell = true) :
    deadVictimTakes spell alive = true := by
  simp [deadVictimTakes, h]

/-- Death persistence suffices for a dead victim. -/
theorem deadVictimTakes_of_persistent {spell : SpellInfo}
    {alive : Bool} (h : isDeathPersistentSpell spell = true) :
    deadVictimTakes spell alive = true := by
  simp [deadVictimTakes, h]

/-- A dead victim with neither arm takes nothing. -/
theorem deadVictimTakes_dead_plain {spell : SpellInfo}
    (hcan : canTargetDeadTarget spell = false)
    (hper : isDeathPersistentSpell spell = false) :
    deadVictimTakes spell false = false := by
  simp [deadVictimTakes, hcan, hper]

/-- The backstop suppresses before the gate: a failing
`takes` verdict applies nothing — not even a refresh. -/
theorem applyAura_backstopped (store : List SpellInfo)
    (chains : List ChainNode) (hs : List Held) (victim caster : Nat)
    (alive : Bool) (new : SpellInfo) (d : Int)
    (effs : List (Option Aura.EffectState)) (now : Nat)
    (ht : deadVictimTakes new alive = false) :
    applyAura store chains hs victim caster alive new (some d) effs now =
      none := by
  simp [applyAura, ht]

/-- A dead victim that takes the aura sees exactly the live
result: liveness only gates, never reshapes. -/
theorem applyAura_dead_takes_congr (store : List SpellInfo)
    (chains : List ChainNode) (hs : List Held) (victim caster : Nat)
    (new : SpellInfo) (d : Int)
    (effs : List (Option Aura.EffectState)) (now : Nat)
    (ht : deadVictimTakes new false = true) :
    applyAura store chains hs victim caster false new (some d) effs now =
      applyAura store chains hs victim caster true new (some d) effs now := by
  simp [applyAura, ht, deadVictimTakes_alive]

/-- Fixture: death-persistent buff (EX3
allow-aura-while-dead). -/
def persistentBuff : SpellInfo :=
  { buffR1 with attributesEx3 := attrEx3AllowAuraWhileDead }

/-- Fixture: allow-dead-target buff (EX2 bit). -/
def allowDeadBuff : SpellInfo :=
  { buffR1 with attributesEx2 := attrEx2AllowDeadTarget }

/-- Predicate pins: the allow arms read their bits, the
hardcoded 2584 reads death-only, and a plain buff reads
neither. -/
theorem deadTarget_predicate_pins :
    isDeathPersistentSpell persistentBuff = true ∧
      isDeathPersistentSpell buffR1 = false ∧
      canTargetDeadTarget allowDeadBuff = true ∧
      canTargetDeadTarget buffR1 = false ∧
      canTargetDeadTarget { buffR1 with id := deathOnlySpellId } =
        true := by
  decide

/-- A plain buff on a dead victim suppresses (Rust
probe_486). -/
theorem applyAura_dead_plain_skips_pin :
    applyAura [] [] [] 9 7 false buffR1 (some 1000) [] 0 = none := by
  decide

/-- Death-persistent and allow-dead buffs land on a dead
victim (Rust negative control). -/
theorem applyAura_dead_allow_lands_pins :
    (applyAura [] [] [] 9 7 false persistentBuff (some 1000) [] 0).isSome =
        true ∧
      (applyAura [] [] [] 9 7 false allowDeadBuff (some 1000) [] 0).isSome =
        true := by
  decide

/-- A refresh verdict passes through with no landing. -/
theorem applyAura_of_refresh {store : List SpellInfo}
    {chains : List ChainNode} {hs : List Held} {victim caster : Nat}
    {alive : Bool}
    {new : SpellInfo} {out : List Held} (d : Int)
    (effs : List (Option Aura.EffectState)) {now : Nat}
    (htakes : deadVictimTakes new alive = true)
    (hstep : gateStep store chains hs caster new d effs =
      (.refresh, out)) :
    applyAura store chains hs victim caster alive new (some d) effs now =
      some
        { verdict := .refresh
          holders := out
          landed := false
          evicted := none } := by
  simp [applyAura, htakes, hstep]

/-- A block verdict passes through with no landing (any pairs it
carries were already removed by the gate step). -/
theorem applyAura_of_block {store : List SpellInfo}
    {chains : List ChainNode} {hs : List Held} {victim caster : Nat}
    {alive : Bool}
    {new : SpellInfo} {out : List Held} {r : BlockReason}
    {rem : List (Nat × Nat)} (d : Int)
    (effs : List (Option Aura.EffectState)) {now : Nat}
    (htakes : deadVictimTakes new alive = true)
    (hstep : gateStep store chains hs caster new d effs =
      (.block r rem, out)) :
    applyAura store chains hs victim caster alive new (some d) effs now =
      some
        { verdict := .block r rem
          holders := out
          landed := false
          evicted := none } := by
  simp [applyAura, htakes, hstep]

/-- A landed verdict with a built holder and no eviction
appends it last. -/
theorem applyAura_of_landed {store : List SpellInfo}
    {chains : List ChainNode} {hs : List Held} {victim caster : Nat}
    {alive : Bool}
    {new : SpellInfo} {v : Verdict} {out : List Held} (d : Int)
    (effs : List (Option Aura.EffectState)) {held : Held} {now : Nat}
    (htakes : deadVictimTakes new alive = true)
    (hstep : gateStep store chains hs caster new d effs = (v, out))
    (hv : v = .fresh ∨ ∃ r, v = .displace r)
    (hfresh : freshHeld out victim caster chains new (some d) effs now =
      some held)
    (hevict : limitEvictPair (out ++ [held]) held.positive
        (if held.positive then maxPositiveAuras
          else debuffLimit) = none) :
    applyAura store chains hs victim caster alive new (some d) effs now =
      some
        { verdict := v
          holders := out ++ [held]
          landed := true
          evicted := none } := by
  cases hv with
  | inl hv => subst hv; simp [applyAura, htakes, hstep, hfresh, hevict]
  | inr hv =>
      obtain ⟨r, hv⟩ := hv
      subst hv
      simp [applyAura, htakes, hstep, hfresh, hevict]

/-- A landed verdict whose holder cannot be built (all effects
absent) lands nothing, but the displacements stand. -/
theorem applyAura_of_suppressed_build {store : List SpellInfo}
    {chains : List ChainNode} {hs : List Held} {victim caster : Nat}
    {alive : Bool}
    {new : SpellInfo} {v : Verdict} {out : List Held} (d : Int)
    (effs : List (Option Aura.EffectState)) {now : Nat}
    (htakes : deadVictimTakes new alive = true)
    (hstep : gateStep store chains hs caster new d effs = (v, out))
    (hv : v = .fresh ∨ ∃ r, v = .displace r)
    (hfresh : freshHeld out victim caster chains new (some d) effs now =
      none) :
    applyAura store chains hs victim caster alive new (some d) effs now =
      some
        { verdict := v
          holders := out
          landed := false
          evicted := none } := by
  cases hv with
  | inl hv => subst hv; simp [applyAura, htakes, hstep, hfresh]
  | inr hv =>
      obtain ⟨r, hv⟩ := hv
      subst hv
      simp [applyAura, htakes, hstep, hfresh]

/-- The landed shape of a full application without
eviction: the result's holders are the gate step's survivors
plus exactly the built holder, appended last. -/
theorem applyAura_landed_shape {store : List SpellInfo}
    {chains : List ChainNode} {hs : List Held} {victim caster : Nat}
    {alive : Bool}
    {new : SpellInfo} {d : Int}
    {effs : List (Option Aura.EffectState)} {res : ApplyResult}
    {now : Nat}
    (h : applyAura store chains hs victim caster alive new (some d) effs now =
      some res) (hl : res.landed = true) (he : res.evicted = none) :
    ∃ out held,
      gateStep store chains hs caster new d effs =
        (res.verdict, out) ∧
      (res.verdict = .fresh ∨ ∃ r, res.verdict = .displace r) ∧
      freshHeld out victim caster chains new (some d) effs now =
        some held ∧
      res.holders = out ++ [held] := by
  -- A `some` result means the backstop passed.
  have htakes : deadVictimTakes new alive = true := by
    cases ht : deadVictimTakes new alive with
    | true => rfl
    | false =>
        have hnone := applyAura_backstopped store chains hs victim caster
          alive new d effs now ht
        rw [hnone] at h
        simp at h
  obtain ⟨v, out, hstep⟩ :
      ∃ v out, gateStep store chains hs caster new d effs = (v, out) :=
    ⟨_, _, rfl⟩
  unfold applyAura at h
  rw [htakes] at h
  simp only [ite_true] at h
  rw [hstep] at h
  cases v with
  | block r rem =>
      simp only [] at h
      injection h with h
      subst h
      simp at hl
  | refresh =>
      simp only [] at h
      injection h with h
      subst h
      simp at hl
  | fresh =>
      simp only [] at h
      cases hf : freshHeld out victim caster chains new (some d)
          effs now with
      | none =>
          rw [hf] at h
          injection h with h
          subst h
          simp at hl
      | some held =>
          rw [hf] at h
          cases hev : limitEvictPair (out ++ [held]) held.positive
              (if held.positive then maxPositiveAuras
                else debuffLimit) with
          | none =>
              simp only [hev] at h
              injection h with h
              subst h
              exact ⟨out, held, hstep, Or.inl rfl, hf, rfl⟩
          | some q =>
              simp only [hev] at h
              by_cases hq : q = heldPair held
              · rw [ite_eq_left hq] at h
                injection h with h
                subst h
                simp at hl
              · rw [ite_eq_right hq] at h
                injection h with h
                subst h
                simp at he
  | displace rem =>
      simp only [] at h
      cases hf : freshHeld out victim caster chains new (some d)
          effs now with
      | none =>
          rw [hf] at h
          injection h with h
          subst h
          simp at hl
      | some held =>
          rw [hf] at h
          cases hev : limitEvictPair (out ++ [held]) held.positive
              (if held.positive then maxPositiveAuras
                else debuffLimit) with
          | none =>
              simp only [hev] at h
              injection h with h
              subst h
              exact ⟨out, held, hstep, Or.inr ⟨rem, rfl⟩, hf, rfl⟩
          | some q =>
              simp only [hev] at h
              by_cases hq : q = heldPair held
              · rw [ite_eq_left hq] at h
                injection h with h
                subst h
                simp at hl
              · rw [ite_eq_right hq] at h
                injection h with h
                subst h
                simp at he

/-- At most one holder per pair: after a landed application,
exactly one holder carries the application's `(spell, caster)`
pair. -/
theorem applyAura_landed_pair_unique {store : List SpellInfo}
    {chains : List ChainNode} {hs : List Held} {victim caster : Nat}
    {alive : Bool}
    {new : SpellInfo} {d : Int}
    {effs : List (Option Aura.EffectState)} {res : ApplyResult}
    {now : Nat}
    (h : applyAura store chains hs victim caster alive new (some d) effs now =
      some res) (hl : res.landed = true) (he : res.evicted = none)
    (hSkip : passiveSelfStackSkipsRefresh new = false) :
    (res.holders.filter (fun x =>
      x.base.spellId = new.id && x.base.caster = caster)).length =
      1 := by
  obtain ⟨out, held, hstep, hv, hf, hholders⟩ :=
    applyAura_landed_shape h hl he
  have hnone := gateStep_landed_no_same_pair hstep hv hSkip
  have hfields := freshHeld_fields hf
  rw [hholders, List.filter_append]
  have hOut : out.filter (fun x =>
      x.base.spellId = new.id && x.base.caster = caster) = [] := by
    rw [List.filter_eq_nil_iff]
    intro x hx
    simp only [Bool.and_eq_true, decide_eq_true_eq]
    exact hnone x hx
  have hHeld : [held].filter (fun x =>
      x.base.spellId = new.id && x.base.caster = caster) =
      [held] := by
    simp [hfields.1, hfields.2.1]
  rw [hOut, hHeld]
  rfl

/-- Holder-set exclusivity, apply half: after a landed
application, every holder on the target either is
non-conflicting with the new spell under `scanOne`, or is the
new application's own pair — and by
`applyAura_landed_pair_unique` at most one holder is the
latter. -/
theorem applyAura_landed_no_conflict {store : List SpellInfo}
    {chains : List ChainNode} {hs : List Held} {victim caster : Nat}
    {alive : Bool}
    {new : SpellInfo} {d : Int}
    {effs : List (Option Aura.EffectState)} {res : ApplyResult}
    {now : Nat}
    (h : applyAura store chains hs victim caster alive new (some d) effs now =
      some res) (hl : res.landed = true) (he : res.evicted = none)
    (hSkip : passiveSelfStackSkipsRefresh new = false) :
    ∀ x ∈ res.holders,
      scanOne store chains caster new x = .allows [] ∨
        heldPair x = (new.id, caster) := by
  obtain ⟨out, held, hstep, hv, hf, hholders⟩ :=
    applyAura_landed_shape h hl he
  have hnc := gateStep_landed_no_conflict hstep hv hSkip
  have hfields := freshHeld_fields hf
  intro x hx
  rw [hholders, List.mem_append] at hx
  cases hx with
  | inl hx => exact Or.inl (hnc x hx)
  | inr hx =>
      rw [List.mem_singleton] at hx
      subst hx
      right
      simp [heldPair, hfields.1, hfields.2.1]

/-- A landed application without eviction grows the holder
list by exactly one over the gate survivors, and the
appended holder is the new pair at stack 1 (fresh lands
at 1; dose only on reapply). -/
theorem applyAura_landed_length_stack {store : List SpellInfo}
    {chains : List ChainNode} {hs : List Held} {victim caster : Nat}
    {alive : Bool}
    {new : SpellInfo} {d : Int}
    {effs : List (Option Aura.EffectState)} {res : ApplyResult}
    {now : Nat}
    (h : applyAura store chains hs victim caster alive new (some d) effs now =
      some res) (hl : res.landed = true) (he : res.evicted = none) :
    ∃ out held, res.holders = out ++ [held] ∧
      res.holders.length = out.length + 1 ∧
      heldPair held = (new.id, caster) ∧ held.stack = 1 := by
  obtain ⟨out, held, _, _, hf, hholders⟩ :=
    applyAura_landed_shape h hl he
  have hfields := freshHeld_fields hf
  refine ⟨out, held, hholders, ?_, ?_, hfields.2.2.2.2.2.2.2.2⟩
  · rw [hholders, List.length_append]
    simp
  · simp [heldPair, hfields.1, hfields.2.1]

/-! ## Limit eviction (EXC-AUR-23 closed) -/

/-- Buff-score arms: permanent 3, other-caster 2, item 1,
self 0. -/
theorem buffScore_pins :
    buffScore true true true = 3 ∧
      buffScore false false false = 2 ∧
      buffScore false true true = 1 ∧
      buffScore false true false = 0 := by
  decide

/-- Debuff-score family arms (first hit wins, C++ order):
Gouge 1, Sunder Armor 3, Demoralizing Shout 4. -/
theorem debuffScore_family_pins :
    debuffScore ({ baseSpell 5000 [] with spellFamilyName := 8, spellFamilyFlags := 2 ^ 3 }) 5000
          false = 1 ∧
      debuffScore ({ baseSpell 5001 [] with spellFamilyName := 4, spellFamilyFlags := 2 ^ 14 }) 5001
          false = 3 ∧
      debuffScore ({ baseSpell 5002 [] with spellFamilyName := 4, spellFamilyFlags := 2 ^ 17 }) 5002
          false = 4 := by
  decide

/-- Debuff-score first-rank arms: Deep Wound 0, Mind Vision
1, Curse of Agony 2, Taunt 3, Chill 4. -/
theorem debuffScore_rank_pins :
    debuffScore (baseSpell 1 []) 1604 false = 0 ∧
      debuffScore (baseSpell 1 []) 2096 false = 1 ∧
      debuffScore (baseSpell 1 []) 980 false = 2 ∧
      debuffScore (baseSpell 1 []) 355 false = 3 ∧
      debuffScore (baseSpell 1 []) 6136 false = 4 := by
  decide

/-- Debuff-score fallback arms: stun 4, periodic damage 1,
channeled floor 1, triggered clamp 2. -/
theorem debuffScore_fallback_pins :
    debuffScore (baseSpell 6000 [aaEff auraModStun 10 0]) 6000
          false = 4 ∧
      debuffScore
          (baseSpell 6001 [aaEff auraPeriodicDamage 10 0]) 6001
          false = 1 ∧
      debuffScore
          ({ baseSpell 6002 [] with attributesEx := 4 }) 6002
          false = 1 ∧
      debuffScore (baseSpell 6003 [aaEff auraModStun 10 0]) 6003
          true = 2 := by
  decide

/-- Need-slot arms: passive false, visual true, plain true,
damage-only persistent false. -/
theorem needSlot_pins :
    needSlot ({ baseSpell 7000 [] with attributes := attrPassive })
          0 7 false true [] = false ∧
      needSlot ({ baseSpell 7001 [] with spellVisual := 5 }) 0 7
          false false [] = true ∧
      needSlot (baseSpell 7002 []) 0 7 false false [] = true ∧
      needSlot
          (baseSpell 7003 [⟨effectPersistentAreaAura,
            auraPeriodicDamage, 0, 0, 0, 0, 0⟩]) 0 7 false
          false [] = false := by
  decide

/-- Limit counts participating same-polarity holders only. -/
theorem limitCount_pins :
    limitCount [mkHeld 1 7, mkHeld 2 7] true = 2 ∧
      limitCount [mkHeld 1 7, mkHeld 2 7] false = 0 ∧
      limitCount [{ mkHeld 1 7 with affected := false },
          mkHeld 2 7] true = 1 ∧
      limitCount [mkHeld 1 7,
          { mkHeld 2 7 with positive := false }] true = 1 := by
  decide

/-- Eviction selection: past the buff limit the lowest
spell id loses the all-tie; past the debuff limit likewise;
lower score beats higher; older beats newer; the
newcomer survives those ties. -/
theorem limitEvict_pins :
    limitEvictPair
          ((List.range 33).map fun k =>
            { mkHeld (9470 + k) 2 with slot := k })
          true 32 = some (9470, 2) ∧
      limitEvictPair ((List.range 17).map fun k =>
            { mkHeld (9510 + k) 2 with positive := false, slot := 32 + k }) false 16 =
          some (9510, 2) ∧
      limitEvictPair [{ mkHeld 100 7 with score := 3 },
          { mkHeld 101 7 with score := 0 }] true 1 =
        some (101, 7) ∧
      limitEvictPair [{ mkHeld 100 7 with applyTime := 5 },
          { mkHeld 101 7 with applyTime := 3 }] true 1 =
        some (101, 7) ∧
      limitEvictPair [mkHeld 100 7, mkHeld 101 7] true 2 =
        none := by
  decide

/-- Pair removal drops the first match only. -/
theorem removeFirstPair_pins :
    removeFirstPair [mkHeld 1 7, mkHeld 2 7] (1, 7) =
        [mkHeld 2 7] ∧
      removeFirstPair [mkHeld 1 7] (9, 9) = [mkHeld 1 7] := by
  decide

/-- A landed verdict whose eviction names the newcomer lands
nothing: the survivors stand. -/
theorem applyAura_of_newcomer_evicted {store : List SpellInfo}
    {chains : List ChainNode} {hs : List Held} {victim caster : Nat}
    {alive : Bool}
    {new : SpellInfo} {v : Verdict} {out : List Held} (d : Int)
    (effs : List (Option Aura.EffectState)) {held : Held} {now : Nat}
    (htakes : deadVictimTakes new alive = true)
    (hstep : gateStep store chains hs caster new d effs = (v, out))
    (hv : v = .fresh ∨ ∃ r, v = .displace r)
    (hfresh : freshHeld out victim caster chains new (some d) effs now =
      some held)
    (hevict : limitEvictPair (out ++ [held]) held.positive
        (if held.positive then maxPositiveAuras
          else debuffLimit) = some (heldPair held)) :
    applyAura store chains hs victim caster alive new (some d) effs now =
      some
        { verdict := v
          holders := out
          landed := false
          evicted := none } := by
  cases hv with
  | inl hv => subst hv; simp [applyAura, htakes, hstep, hfresh, hevict]
  | inr hv =>
      obtain ⟨r, hv⟩ := hv
      subst hv
      simp [applyAura, htakes, hstep, hfresh, hevict]

/-- A landed verdict whose eviction names another holder
removes it and re-allots the newcomer over the survivors. -/
theorem applyAura_of_other_evicted {store : List SpellInfo}
    {chains : List ChainNode} {hs : List Held} {victim caster : Nat}
    {alive : Bool}
    {new : SpellInfo} {v : Verdict} {out : List Held} (d : Int)
    (effs : List (Option Aura.EffectState)) {held : Held} {now : Nat}
    {q : Nat × Nat}
    (htakes : deadVictimTakes new alive = true)
    (hstep : gateStep store chains hs caster new d effs = (v, out))
    (hv : v = .fresh ∨ ∃ r, v = .displace r)
    (hfresh : freshHeld out victim caster chains new (some d) effs now =
      some held)
    (hevict : limitEvictPair (out ++ [held]) held.positive
        (if held.positive then maxPositiveAuras
          else debuffLimit) = some q)
    (hne : q ≠ heldPair held) :
    applyAura store chains hs victim caster alive new (some d) effs now =
      some
        { verdict := v
          holders := removeFirstPair out q ++
            [reallot held (removeFirstPair out q)]
          landed := true
          evicted := some q } := by
  cases hv with
  | inl hv => subst hv; simp [applyAura, htakes, hstep, hfresh, hevict, hne]
  | inr hv =>
      obtain ⟨r, hv⟩ := hv
      subst hv
      simp [applyAura, htakes, hstep, hfresh, hevict, hne]

/-! ## Exclusive-aura suppression overlay (P-AUR-19) -/

/-- Fixture: an exclusive-shaped big buff (MOD_STAT, bp 20). -/
def exclBig : SpellInfo := baseSpell 750 [aaEff auraModStat 20 0]

/-- Fixture: an exclusive-shaped small buff (MOD_STAT, bp 10). -/
def exclSmall : SpellInfo := baseSpell 751 [aaEff auraModStat 10 0]

/-- Fixture: a tied exclusive buff (MOD_STAT, bp 20). -/
def exclBig2 : SpellInfo := { exclBig with id := 752 }

/-- Fixture: a negative exclusive buff (MOD_STAT, bp -20). -/
def exclNeg : SpellInfo := baseSpell 753 [aaEff auraModStat (-20) 0]

/-- Fixture builder: one held exclusive effect of the given
aura with a zero dummy amount (the overlay reads amounts
from spell rows, never the dummy — the pins prove it). -/
def mkExclHeld (spell caster aura : Nat) : Held where
  base := ⟨spell, caster, 60000, 60000,
    [some ⟨aura, 0, 0, 0, 0, 0⟩]⟩
  slot := 0
  positive := true
  cancelable := true
  stack := 1
  affected := true
  score := 0
  applyTime := 0

/-- P-AUR-19 flag pins: generic MOD_STAT buffs flag. -/
theorem exclusiveFlag_modStat_pin :
    computeExclusive exclBig 0 auraModStat = true ∧
    computeExclusive exclSmall 0 auraModStat = true := by
  decide

/-- P-AUR-19 exclusion pins: raid area auras, exception
ids, food, passive holders, and unlisted auras never
flag. -/
theorem exclusiveFlag_exclusions_pin :
    computeExclusive
        { exclBig with
          effects :=
            [⟨effectApplyAreaAuraRaid, auraModStat, 20, 0,
              targetUnitCaster, 0, 0⟩] }
        0 auraModStat = false ∧
    computeExclusive { exclBig with id := 24932 } 0 auraModStat
      = false ∧
    computeExclusive
        { exclBig with attributesEx2 := attrEx2RetainItemCast }
        0 auraModStat = false ∧
    computeExclusive { exclBig with attributes := attrPassive }
        0 auraModStat = false ∧
    computeExclusive exclBig 0 auraModResistance = false ∧
    computeExclusive exclBig 0 auraModResistanceExclusive
      = false := by
  decide

/-- P-AUR-19 family pins: the five family-mask arms stack; a
matching mask under the wrong family stays live. -/
theorem exclusiveFlag_family_pins :
    computeExclusive
        { exclBig with
          spellFamilyName := familyWarlock
          spellFamilyFlags := 2 ^ cfWarlockImpBuffs }
        0 auraModStat = false ∧
    computeExclusive
        { exclBig with
          spellFamilyName := familyShaman
          spellFamilyFlags := 2 ^ cfShamanStrengthOfEarth }
        0 auraModStat = false ∧
    computeExclusive
        { exclBig with
          spellFamilyName := familyWarrior
          spellFamilyFlags := 2 ^ cfWarriorBattleShout }
        0 auraModStat = false ∧
    computeExclusive
        { exclBig with
          spellFamilyName := familyPaladin
          spellFamilyFlags := 2 ^ cfPaladinBlessingOfMight }
        0 auraModStat = false ∧
    computeExclusive
        { exclBig with
          spellFamilyName := familyPaladin
          spellFamilyFlags := 2 ^ cfPaladinBlessings }
        0 auraModStat = false ∧
    computeExclusive
        { exclBig with
          spellFamilyName := familyHunter
          spellFamilyFlags := 2 ^ cfHunterAspectOfTheHawk }
        0 auraModStat = false ∧
    computeExclusive
        { exclBig with
          spellFamilyFlags := 2 ^ cfHunterAspectOfTheHawk }
        0 auraModStat = true := by
  decide

/-- P-AUR-19 aura pins: the flat-true arms join; the
conditioned arms read family and base points at their
edges. -/
theorem exclusiveFlag_aura_pins :
    computeExclusive exclBig 0 auraModDamageDone = true ∧
    computeExclusive exclBig 0 auraModAttackPower = true ∧
    computeExclusive exclBig 0 auraModAttackPowerPct = true ∧
    computeExclusive exclBig 0 auraModRangedAttackPower = true ∧
    computeExclusive exclBig 0 auraModRangedAttackPowerPct
      = true ∧
    computeExclusive exclBig 0 auraModPowerRegen = true ∧
    computeExclusive exclBig 0 auraModDamagePercentTaken = true ∧
    computeExclusive exclBig 0 auraWaterBreathing = true ∧
    computeExclusive exclBig 0 auraModSpellCritChance = true ∧
    computeExclusive exclBig 0 auraModHealingDone = true ∧
    computeExclusive exclBig 0 auraModAttackerSpellCritChance
      = true ∧
    computeExclusive { exclBig with spellFamilyName := familyMage }
        0 auraModAttackerSpellCritChance = false ∧
    computeExclusive
        { exclBig with
          effects := [aaEff auraModHealingPct (-1) 0] }
        0 auraModHealingPct = false ∧
    computeExclusive
        { exclBig with effects := [aaEff auraModHealingPct 0 0] }
        0 auraModHealingPct = true ∧
    computeExclusive
        { exclBig with spellFamilyName := familyShaman }
        0 auraModResistancePct = false ∧
    computeExclusive exclBig 0 auraModResistancePct = true ∧
    computeExclusive exclBig 0 auraModMeleeHaste = false ∧
    computeExclusive
        { exclBig with
          effects := [aaEff auraModMeleeHaste (-1) 0] }
        0 auraModMeleeHaste = true ∧
    computeExclusive exclBig 0 auraModDecreaseSpeed = false ∧
    computeExclusive
        { exclBig with
          effects := [aaEff auraModDecreaseSpeed (-30) 0] }
        0 auraModDecreaseSpeed = true := by
  decide

/-- P-AUR-19 comparison pins: positive amounts race upward,
negative amounts race downward, ties read 1, and aura /
misc / sign mismatches read 0. -/
theorem checkExclusiveWith_pins :
    checkExclusiveWith ⟨auraModStat, 0, 10⟩ ⟨auraModStat, 0, 20⟩
      = 2 ∧
    checkExclusiveWith ⟨auraModStat, 0, 20⟩ ⟨auraModStat, 0, 10⟩
      = 1 ∧
    checkExclusiveWith ⟨auraModStat, 0, -30⟩
        ⟨auraModStat, 0, -10⟩ = 1 ∧
    checkExclusiveWith ⟨auraModStat, 0, -10⟩
        ⟨auraModStat, 0, -30⟩ = 2 ∧
    checkExclusiveWith ⟨auraModStat, 0, 20⟩ ⟨auraModStat, 0, 20⟩
      = 1 ∧
    checkExclusiveWith ⟨auraModStat, 0, 20⟩ ⟨auraModStat, 1, 20⟩
      = 0 ∧
    checkExclusiveWith ⟨auraModStat, 0, 20⟩
        ⟨auraModDamageDone, 0, 20⟩ = 0 ∧
    checkExclusiveWith ⟨auraModStat, 0, 20⟩ ⟨auraModStat, 0, -20⟩
      = 0 := by
  decide

/-- P-AUR-19 lookup pins: empty seeds nothing, the sole
candidate seeds, the max wins, and `except` skips. -/
theorem mostImportantAfter_pins :
    mostImportantAfter [] ⟨auraModStat, 0, 5⟩ none = none ∧
    mostImportantAfter
        [{ spell := 750, caster := 2, slot := 0,
            key := ⟨auraModStat, 0, 20⟩ }]
        ⟨auraModStat, 0, 5⟩ none
      = some
        { spell := 750, caster := 2, slot := 0,
          key := ⟨auraModStat, 0, 20⟩ } ∧
    mostImportantAfter
        [{ spell := 751, caster := 2, slot := 0,
            key := ⟨auraModStat, 0, 10⟩ },
          { spell := 750, caster := 2, slot := 0,
            key := ⟨auraModStat, 0, 20⟩ }]
        ⟨auraModStat, 0, 5⟩ none
      = some
        { spell := 750, caster := 2, slot := 0,
          key := ⟨auraModStat, 0, 20⟩ } ∧
    mostImportantAfter
        [{ spell := 750, caster := 2, slot := 0,
            key := ⟨auraModStat, 0, 20⟩ },
          { spell := 751, caster := 2, slot := 0,
            key := ⟨auraModStat, 0, 10⟩ }]
        ⟨auraModStat, 0, 5⟩ (some (750, 2, 0))
      = some
        { spell := 751, caster := 2, slot := 0,
          key := ⟨auraModStat, 0, 10⟩ } := by
  decide

/-- P-AUR-19 overlay pins: a lone holder suppresses nothing;
the small half of an exclusive pair suppresses. -/
theorem suppressedOverlay_maxOnly_pin :
    suppressedOverlay [exclBig, exclSmall]
        [mkExclHeld 750 2 auraModStat] = [] ∧
    suppressedOverlay [exclBig, exclSmall]
        [mkExclHeld 750 2 auraModStat,
          mkExclHeld 751 2 auraModStat] = [(751, 2, 0)] := by
  decide

/-- P-AUR-19 overlay pins: ties suppress the earlier holder
(the newcomer wins); opposite signs never share a
category. -/
theorem suppressedOverlay_tie_sign_pins :
    suppressedOverlay [exclBig, exclBig2]
        [mkExclHeld 750 2 auraModStat,
          mkExclHeld 752 2 auraModStat] = [(750, 2, 0)] ∧
    suppressedOverlay [exclBig, exclNeg]
        [mkExclHeld 750 2 auraModStat,
          mkExclHeld 753 2 auraModStat] = [] := by
  decide

end AzerothSpec.StackGate




