/-
Golden-TRACE generator over the aura stacking model (slice JEF-348).

`lake exe oracle aura-stack` prints one JSON object per line (JSONL) to
stdout. Each line pins one scripted holder-set transition to the model's
verdict and the full post-step holder list:

  {"id":0,"fn":"aura_stack_step",
   "in":{"trace":"apply-refresh","step":1,...},
   "lean":{"verdict":"refresh","landed":false,"holders":[...],...}}

Schema notes (the Rust DRT in
`vmangos-rs/crates/mangos-map/src/aura_stack_tests.rs` parses exactly
this shape; keep the two in sync):

* `"fn"` is always `aura_stack_step`.
* `"in"` carries the step inputs: `trace` (scenario name), `step`
  (0-based index within the trace), `victim` (unit index whose holders
  transition: 0 = player victim, 1 = creature victim), `action` (see
  below), plus per-action fields. Every trace opens with a `sync` step
  carrying the full fixture spell table (`spells`, shared with the Rust
  fixture by id), the rank-chain table (`chains`), and the spell-group
  table (`groups`); later steps name
  spells by id only.
* Spell rows are JSON objects with every gate-relevant field:
  `id`, `dispel`, `attr`, `ex`, `ex2`, `ex3`, `intr`, `auraintr`,
  `proc`, `base`, `stackamt`, `fx` (effect slots in slot order, each
  `{"effect","aura","bp","dice","ta","tb","trig"}`; slots past the end
  are the zero slot on both sides — the Rust fixture asserts its
  trailing slots are `SpellEffectData::default`), `visual`, `icon`,
  `activeicon`, `fam`, `famflags`, `prev`, `custom`, `durms`
  (precomputed `duration_ms(tables)`, cross-checked against the real
  DBC read). Chain rows are `{"spell","first","rank"}`. Group rows are
  `{"group","rule","members"}` (members in load order; negatives name
  nested groups).
* Holder lists are JSON arrays in holder order of
  `{"spell","caster","slot","pos","can","stack","dur","max","fx"}`,
  where `fx` is always 3 slots of `{"aura","misc"}` or `null`.
  Computed amounts, periods, and periodic timers are AU-seam state
  (timer DRT scope), not stacking state: the golden carries presence
  plus `(aura, misc)` only, and fixture spells use `misc_value = 0` on
  applied effects (cross-checked), so the Lean dummy state agrees.
* `"lean"` carries the verdict and the FULL post-step state:
  `verdict` (`refresh`, `fresh`, `displace`, `block:<reason>`,
  `suppressed`, or `na` for non-apply steps — reasons are the Lean
  `BlockReason` names: `buffRank`, `passiveRank`, `snareStrength`,
  `specRank`, `crossRank`, `noStackRank`, `groupChain`), `landed` (a fresh
  holder appended),
  `holders` (post-step holder list in order), `removed` (removed
  holders, funnel order, full snapshots), `conversions` (CD-9
  `{"caster","spell"}` fades in removal order), `save` (savable rows
  `{"caster","spell","stack","mask","dur","max"}` for `save` steps,
  else `[]`), `store` (the folded cooldown store as
  `{"caster","key","expiry","item","perm","cat","spell"}` rows for
  `seed_hold` and removal steps, else the carried store), and `chain`
  (`{"higher","lowers"}` for `chain_cmp` steps, else
  `{"higher":false,"lowers":[]}`).
* Remove modes render as the eleven C++ names (JEF-538; golden
  rows only use `default`/`cancel`/`dispel`/`expire`). The mode
  reaches only script seams in Rust; the DRT diffs holder outcomes
  per mode path (EXC-AUR-22 pin), with the mode itself code-pinned
  to its call site.

Branch intent: the traces below step every modeled behavior —
apply-pipeline verdicts (refresh, block with each reason, displace,
fresh coexistence, strongest-wins, duration suppression,
dead-victim suppression, construct suppression),
`chain_rank_compare`, pair/spell/all
removals, each funnel mode path (default/cancel/dispel/expire),
dispel masks/skips/resists, interrupt strips, aura-kind removal,
expiry sweep, death cleanup, CD-9 coupling on every path, the save
filter, and slot allocation including full-range null slots. Each
named EXC-AUR-* divergence has at least one pinning step asserting
the modeled Rust side; the Rust test records a hit per pin and fails
on an empty list. Duration/mod/count extractions arrive scripted and
are cross-checked against the real Rust computation before the step
runs, so fixture drift fails loudly.
-/

import AzerothSpec.StackGate
import AzerothSpec.RemovalFunnel
import AzerothSpec.Cooldown
import AzerothSpec.Gen

namespace AzerothSpec.AuraStackGen

open AzerothSpec.StackGate
open AzerothSpec.RemovalFunnel
open AzerothSpec.Cooldown
open AzerothSpec.Gen

/-! ## Fixture ids (shared with the Rust fixture) -/

/-- Buff rank chain. -/
def B1 : Nat := 9301
def B2 : Nat := 9302
/-- Buff carrying nonzero StackAmount/procCharges (the
both-shape reapply doses; EXC-AUR-1 and EXC-AUR-2 both
closed). -/
def B3 : Nat := 9303
/-- Damage DoT chain (EXC-AUR-7 same-caster coexist). -/
def D1 : Nat := 9310
def D2 : Nat := 9311
/-- HoT chain (P-AUR-9 promotion). -/
def H1 : Nat := 9320
def H2 : Nat := 9321
/-- Unchained HoT (promotion needs the chain). -/
def H3 : Nat := 9322
/-- Snares: weak / strong / equal pair (tiebreak). -/
def SN_W : Nat := 9330
def SN_S : Nat := 9331
def SN_E1 : Nat := 9332
def SN_E2 : Nat := 9333
/-- Caster-target buff-shaped snare chain (strip-block pin). -/
def CSN_LO : Nat := 9334
def CSN_NEW : Nat := 9335
/-- Seals. -/
def SEAL1 : Nat := 9340
def SEAL2 : Nat := 9341
/-- Blessings: chained pair + unchained. -/
def BL1 : Nat := 9350
def BL2 : Nat := 9351
def BLH : Nat := 9352
/-- Channeled DoT (P-AUR-1). -/
def CH1 : Nat := 9360
/-- Separate-per-caster / allow-stack customs. -/
def SP1 : Nat := 9361
def AS1 : Nat := 9362
/-- Energize without/with the ex3 stacking bit. -/
def EN1 : Nat := 9363
def EN2 : Nat := 9364
/-- Trigger-linked pair. -/
def TR1 : Nat := 9370
def TR2 : Nat := 9371
/-- Passives: low/high chain pair + DO_NOT_DISPLAY. -/
def PA_LO : Nat := 9382
def PA_HI : Nat := 9380
def PA_DND : Nat := 9383
/-- Chained passive DoT (passiveRank needs an unshaped new spell,
else the buff chain compare fires first). -/
def PA_DOT : Nat := 9384
/-- Chained curse DoTs (crossRank/specRank need unshaped pairs). -/
def CU_LO : Nat := 9354
def CU_HI : Nat := 9355
/-- Food / drink / both / well-fed. -/
def FOOD : Nat := 9390
def DRINK : Nat := 9391
def FD : Nat := 9392
def WELLFED : Nat := 9393
/-- Elixir-shaped (Rust-normal) pair. -/
def EL1 : Nat := 9394
def EL2 : Nat := 9395
/-- Channel-death-item shape. -/
def DI1 : Nat := 9396
/-- Stings / curse / aspect / shout / judgement / party aura. -/
def ST1 : Nat := 9397
def ST2 : Nat := 9398
def CU1 : Nat := 9399
def ASP1 : Nat := 9400
def SH1 : Nat := 9401
def JU1 : Nat := 9402
def AURA1 : Nat := 9403
/-- Tracker / warlock armor / mage armor / elem shield / poly. -/
def TRK1 : Nat := 9404
def TRK2 : Nat := 9405
def WA1 : Nat := 9406
def WA2 : Nat := 9407
def MA1 : Nat := 9408
def MA2 : Nat := 9409
def ES1 : Nat := 9410
def ES2 : Nat := 9411
def PO1 : Nat := 9412
def PO2 : Nat := 9413
/-- Negative-haste pair. -/
def NH_W : Nat := 9414
def NH_S : Nat := 9415
/-- Seal-shaped spell with no buildable effect (construct guard). -/
def SEAL_NB : Nat := 9416
/-- Dispel spells: all/magic/poison/seven/empty-masks. -/
def DIS_ALL : Nat := 9420
def DIS_MAGIC : Nat := 9421
def DIS_POI : Nat := 9422
def DIS_7 : Nat := 9423
def DIS_31 : Nat := 9424
def DIS_30 : Nat := 9425
/-- Held spell with dispel type >= 32 (never a candidate). -/
def DSP32 : Nat := 9426
/-- Mod sources (family/mask plumbing, Rust-side). -/
def RMOD : Nat := 9430
def DMOD : Nat := 9431
/-- Suppressed spell (DURATION mod target). -/
def SUPP : Nat := 9432
/-- Second well-fed spell (EXC-AUR-6 needs two). -/
def WF2 : Nat := 9433
/-- Cooldown-on-event spells: timed hold + category hold. -/
def CE_SPELL : Nat := 9440
def CE_CAT : Nat := 9441
/-- Interrupt-flag spells + unflagged. -/
def IF1 : Nat := 9442
def IF2 : Nat := 9443
def IF_NONE : Nat := 9444
/-- Sight-aura save veto. -/
def SIGHT : Nat := 9445
/-- Trigger-aura shape (JEF-575: same-spell displaces). -/
def TG1 : Nat := 9446
/-- Party-aura nonperiodic shape (JEF-576: same-spell displaces). -/
def AA1 : Nat := 9447
/-- IsNoStack tail pair (JEF-535 arm1: cross-caster displaces). -/
def NS1 : Nat := 9448
def NS2 : Nat := 9449
/-- Group veto/strip pair (JEF-535 arm2: powerful-chain). -/
def GP1 : Nat := 9450
def GP2 : Nat := 9451
/-- Group exclusive pair (JEF-535 arm2). -/
def EX1 : Nat := 9452
def EX2 : Nat := 9453
/-- Group trigger-strip pair (JEF-535 arm2). -/
def NT1 : Nat := 9454
def NT2 : Nat := 9455
/-- Spell-group ids (JEF-535 arm2 fixture groups). -/
def GROUP_GP : Nat := 9001
def GROUP_EX : Nat := 9002
def GROUP_NT : Nat := 9003
/-- Synthetic HoT rank group (JEF-408 GAT-21; shared with
the Rust fixture by id). -/
def GROUP_H : Nat := 9004
/-- Castable channeled spell (EXC-AUR-24 pin). -/
def CHCAST : Nat := 9460
/-- Positive slot fillers 9470..9501 + overflow. -/
def POS_BASE : Nat := 9470
def POS_X : Nat := 9502
/-- Negative slot fillers 9510..9525 + overflow. -/
def NEG_BASE : Nat := 9510
def NEG_X : Nat := 9526
/-- Unknown spell id (never in the store). -/
def UNKNOWN_SPELL : Nat := 9999

/-! ## Fixture spell table -/

/-- Shorthand: one APPLY_AURA effect slot. -/
def aa (aura : Nat) (bp : Int) (ta : Nat) : EffectInfo :=
  ⟨effectApplyAura, aura, bp, 0, ta, 0, 0⟩

/-- A spell row with every gate field at zero except id, effects,
dispel 1, and the precomputed duration. (`StackGateTheorems`
has its own `baseSpell`, but that file imports Mathlib and the
generator must stay Mathlib-free.) -/
def baseRow (id : Nat) (fx : List EffectInfo) (dur : Int) : SpellInfo :=
  { id := id
    dispel := 1
    attributes := 0
    attributesEx := 0
    attributesEx2 := 0
    attributesEx3 := 0
    interruptFlags := 0
    auraInterruptFlags := 0
    procCharges := 0
    baseLevel := 0
    stackAmount := 0
    effects := fx
    spellVisual := 0
    spellIconId := 0
    activeIconId := 0
    spellFamilyName := 0
    spellFamilyFlags := 0
    preventionType := 0
    custom := 0
    durationMs := dur }

def fixtureSpells : List SpellInfo :=
  [ baseRow B1 [aa auraModStat 10 targetUnitCaster] 1000
  , baseRow B2 [aa auraModStat 20 targetUnitCaster] 1000
  , { baseRow B3 [aa auraModStat 10 targetUnitCaster] 1000 with
      procCharges := 3, stackAmount := 5 }
  , { baseRow D1
        [aa Aura.auraPeriodicDamage 10 targetUnitEnemy] 3000 with
      spellFamilyFlags := 0x1 }
  , baseRow D2
      [aa Aura.auraPeriodicDamage 20 targetUnitEnemy] 3000
  , baseRow H1
      [aa Aura.auraPeriodicHeal 10 targetUnitCaster] 3000
  , baseRow H2
      [aa Aura.auraPeriodicHeal 20 targetUnitCaster] 3000
  , baseRow H3
      [aa Aura.auraPeriodicHeal 15 targetUnitCaster] 3000
  , { baseRow SN_W
        [aa auraModDecreaseSpeed (-30) targetUnitEnemy] 1000 with
      dispel := 4, spellFamilyFlags := 0x1 }
  , { baseRow SN_S
        [aa auraModDecreaseSpeed (-50) targetUnitEnemy] 1000 with
      dispel := 4 }
  , baseRow SN_E1
      [aa auraModDecreaseSpeed (-30) targetUnitEnemy] 1000
  , baseRow SN_E2
      [aa auraModDecreaseSpeed (-30) targetUnitEnemy] 2000
  , baseRow CSN_LO
      [aa auraModDecreaseSpeed (-30) targetUnitCaster] 1000
  , baseRow CSN_NEW
      [aa auraModDecreaseSpeed (-10) targetUnitCaster] 1000
  , { baseRow SEAL1 [aa auraDummy 0 targetUnitCaster] 30000 with
      spellFamilyName := familyPaladin, spellFamilyFlags := 0x200 }
  , { baseRow SEAL2 [aa auraDummy 0 targetUnitCaster] 30000 with
      spellFamilyName := familyPaladin, spellFamilyFlags := 0x200 }
  , { baseRow BL1 [aa auraModStat 10 targetUnitCaster] 60000 with
      spellFamilyName := familyPaladin
      spellFamilyFlags := 0x10000100 }
  , { baseRow BL2 [aa auraModStat 10 targetUnitCaster] 60000 with
      spellFamilyName := familyPaladin
      spellFamilyFlags := 0x10000100 }
  , { baseRow BLH [aa auraModStat 20 targetUnitCaster] 60000 with
      spellFamilyName := familyPaladin
      spellFamilyFlags := 0x10000100 }
  , { baseRow CH1
        [aa Aura.auraPeriodicDamage 10 targetUnitEnemy] 3000 with
      attributesEx := 0x4 }
  , { baseRow SP1 [aa auraModStat 10 targetUnitCaster] 60000 with
      custom := customSeparateAuraPerCaster }
  , { baseRow AS1 [aa auraModStat 10 targetUnitCaster] 60000 with
      custom := customAllowStackBetweenCaster }
  , baseRow EN1
      [aa Aura.auraPeriodicEnergize 10 targetUnitEnemy] 3000
  , { baseRow EN2
        [aa Aura.auraPeriodicEnergize 10 targetUnitEnemy] 3000 with
      attributesEx3 := attrEx3DotStackingRule }
  , baseRow TR1
      [⟨effectApplyAura, auraModStat, 10, 0, targetUnitCaster, 0,
        TR2⟩] 60000
  , baseRow TR2 [aa auraModStat 10 targetUnitCaster] 60000
  , { baseRow PA_LO [aa auraModStat 10 targetUnitCaster] 60000 with
      attributes := StackGate.attrPassive }
  , { baseRow PA_HI [aa auraModStat 20 targetUnitCaster] 60000 with
      attributes := StackGate.attrPassive }
  , { baseRow PA_DND [aa auraModStat 10 targetUnitCaster] 60000 with
      attributes := attrDoNotDisplay }
  , { baseRow PA_DOT
        [aa Aura.auraPeriodicDamage 10 targetUnitEnemy] 3000 with
      attributes := StackGate.attrPassive }
  , { baseRow CU_LO
        [aa Aura.auraPeriodicDamage 10 targetUnitEnemy] 3000 with
      spellFamilyName := familyWarlock, dispel := 2 }
  , { baseRow CU_HI
        [aa Aura.auraPeriodicDamage 20 targetUnitEnemy] 3000 with
      spellFamilyName := familyWarlock, dispel := 2 }
  , { baseRow FOOD [aa auraModRegen 0 targetUnitCaster] 60000 with
      auraInterruptFlags := auraInterruptStandingCancels }
  , { baseRow DRINK [aa auraModPowerRegen 0 targetUnitCaster] 60000 with
      auraInterruptFlags := auraInterruptStandingCancels }
  , { baseRow FD [aa auraModRegen 0 targetUnitCaster,
        aa auraModPowerRegen 0 targetUnitCaster] 60000 with
      auraInterruptFlags := auraInterruptStandingCancels }
  , { baseRow WELLFED [aa auraModStat 10 targetUnitCaster] 60000 with
      attributesEx2 := attrEx2RetainItemCast }
  , baseRow EL1 [aa auraModStat 10 targetUnitCaster] 60000
  , baseRow EL2 [aa auraModStat 10 targetUnitCaster] 60000
  , baseRow DI1
      [aa auraChannelDeathItem 10 targetUnitEnemy] 3000
  , { baseRow ST1 [aa auraModStat 10 targetUnitEnemy] 30000 with
      spellFamilyName := familyHunter, dispel := 4 }
  , { baseRow ST2 [aa auraModStat 10 targetUnitEnemy] 30000 with
      spellFamilyName := familyHunter, dispel := 4 }
  , { baseRow CU1 [aa auraModStat 10 targetUnitEnemy] 30000 with
      spellFamilyName := familyWarlock, dispel := 2 }
  , { baseRow ASP1 [aa auraModStat 10 targetUnitCaster] 60000 with
      spellFamilyName := familyHunter, activeIconId := 122 }
  , { baseRow SH1 [aa auraModStat 10 targetUnitCaster] 60000 with
      spellFamilyName := familyWarrior
      spellFamilyFlags := 0x8000010000 }
  , { baseRow JU1 [aa auraModStat 10 targetUnitCaster] 60000 with
      spellFamilyName := familyPaladin
      spellFamilyFlags := 0x20180400
      baseLevel := 1 }
  , { baseRow AURA1
        [⟨effectApplyAreaAuraParty, auraDummy, 0, 0, targetUnitCaster,
          0, 0⟩] 60000 with
      spellFamilyName := familyPaladin }
  , { baseRow AA1
        [⟨effectApplyAreaAuraParty, auraModStat, 0, 0, targetUnitCaster,
          0, 0⟩] 60000 with
      spellFamilyName := familyPaladin }
  , { baseRow NS1 [aa auraModStat 10 targetUnitCaster] 60000 with
      spellFamilyName := familyUnused }
  , { baseRow NS2 [aa auraModStat 10 targetUnitCaster] 60000 with
      spellFamilyName := familyUnused }
  , baseRow GP1 [aa auraModStat 10 targetUnitCaster] 60000
  , baseRow GP2 [aa auraModStat 20 targetUnitCaster] 60000
  , baseRow EX1 [aa auraModStat 10 targetUnitCaster] 60000
  , baseRow EX2 [aa auraModStat 25 targetUnitCaster] 60000
  , baseRow NT1 [aa auraModStat 10 targetUnitCaster] 60000
  , baseRow NT2
      [⟨effectApplyAura, auraModStat, 20, 0, targetUnitCaster, 0,
        NT1⟩] 60000
  , { baseRow TRK1 [aa auraTrackCreatures 0 targetUnitCaster] 60000 with
      spellFamilyName := 1, attributesEx := attrExNoAutocastAi }
  , { baseRow TRK2 [aa auraTrackCreatures 0 targetUnitCaster] 60000 with
      spellFamilyName := 1, attributesEx := attrExNoAutocastAi }
  , { baseRow WA1 [aa auraModStat 10 targetUnitCaster] 60000 with
      spellFamilyName := 1, spellVisual := 130, spellIconId := 89 }
  , { baseRow WA2 [aa auraModStat 10 targetUnitCaster] 60000 with
      spellFamilyName := 1, spellVisual := 130, spellIconId := 89 }
  , { baseRow MA1 [aa auraModStat 10 targetUnitCaster] 60000 with
      spellFamilyName := familyMage, spellFamilyFlags := 0x12000000 }
  , { baseRow MA2 [aa auraModStat 10 targetUnitCaster] 60000 with
      spellFamilyName := familyMage, spellFamilyFlags := 0x12000000 }
  , { baseRow ES1 [aa auraModStat 10 targetUnitCaster] 60000 with
      spellFamilyName := familyShaman, spellFamilyFlags := 0x400 }
  , { baseRow ES2 [aa auraModStat 10 targetUnitCaster] 60000 with
      spellFamilyName := familyShaman, spellFamilyFlags := 0x400 }
  , { baseRow PO1 [aa auraModConfuse 0 targetUnitCaster] 60000 with
      spellFamilyName := familyMage, preventionType := 1 }
  , { baseRow PO2 [aa auraModConfuse 0 targetUnitCaster] 60000 with
      spellFamilyName := familyMage, preventionType := 1 }
  , baseRow NH_W
      [aa auraModMeleeHaste (-10) targetUnitEnemy] 30000
  , baseRow NH_S
      [aa auraModMeleeHaste (-20) targetUnitEnemy] 30000
  , { baseRow SEAL_NB
        [⟨effectHeal, 0, 0, 0, targetUnitCaster, 0, 0⟩] 30000 with
      spellFamilyName := familyPaladin, spellFamilyFlags := 0x200 }
  , baseRow DIS_ALL
      [⟨38, 0, 0, 0, targetUnitEnemy, 0, 0⟩] 0
  , baseRow DIS_MAGIC
      [⟨38, 0, 0, 0, targetUnitEnemy, 0, 0⟩] 0
  , baseRow DIS_POI
      [⟨38, 0, 0, 0, targetUnitEnemy, 0, 0⟩] 0
  , baseRow DIS_7
      [⟨38, 0, 0, 0, targetUnitEnemy, 0, 0⟩] 0
  , baseRow DIS_31
      [⟨38, 0, 0, 0, targetUnitEnemy, 0, 0⟩] 0
  , baseRow DIS_30
      [⟨38, 0, 0, 0, targetUnitEnemy, 0, 0⟩] 0
  -- NOTE on the DIS_* rows: effect 38 is `effect::DISPEL`; the
  -- Lean row carries no misc/count (the funnel takes both as
  -- extraction inputs). The enemy target mode keeps the effect on
  -- the passed victim (`apply_effects` retargets caster-mode
  -- effects to the caster). Base points 0 here is a placeholder:
  -- the sync cross-check skips `bp` on DIS_* rows, and each
  -- dispel step pins `misc`/`count` against the installed entry.
  , { baseRow DSP32 [aa auraModStat 10 targetUnitCaster] 60000 with
      dispel := 33 }
  , { baseRow RMOD [aa auraModStat 0 targetUnitCaster] 0 with
      spellFamilyFlags := 0x1 }
  , { baseRow DMOD [aa auraModStat 0 targetUnitCaster] 0 with
      spellFamilyName := 8, spellFamilyFlags := 0x1 }
  , { baseRow SUPP [aa auraModStat 10 targetUnitCaster] 1000 with
      spellFamilyName := 8, spellFamilyFlags := 0x1 }
  , { baseRow WF2 [aa auraModStat 10 targetUnitCaster] 60000 with
      attributesEx2 := attrEx2RetainItemCast }
  , { baseRow CE_SPELL [aa auraModStat 10 targetUnitCaster] 60000 with
      attributes := RemovalFunnel.attrCooldownOnEvent }
  , { baseRow CE_CAT [aa auraModStat 10 targetUnitCaster] 60000 with
      attributes := RemovalFunnel.attrCooldownOnEvent }
  , { baseRow IF1 [aa auraModStat 10 targetUnitCaster] 60000 with
      auraInterruptFlags := 0x4 }
  , { baseRow IF2 [aa auraModStat 10 targetUnitCaster] 60000 with
      auraInterruptFlags := 0x4 }
  , baseRow IF_NONE [aa auraModStat 10 targetUnitCaster] 60000
  , baseRow SIGHT [aa 6 0 targetUnitCaster] 60000
  , { baseRow CHCAST
        [aa Aura.auraPeriodicDamage 10 targetUnitEnemy] 3000 with
      attributesEx := 0x4 }
  , baseRow TG1
      [aa Aura.auraPeriodicTriggerSpell 10 targetUnitEnemy] 3000
  ]
  -- Positive slot fillers 9470..9501 (+ overflow 9502).
  ++ (List.range 32).map (fun k =>
    baseRow (POS_BASE + k) [aa auraModStat 10 targetUnitCaster] 60000)
  ++ [baseRow POS_X [aa auraModStat 10 targetUnitCaster] 60000]
  -- Negative slot fillers 9510..9525 (+ overflow 9526).
  ++ (List.range 16).map (fun k =>
    baseRow (NEG_BASE + k)
      [aa auraModStat 10 targetUnitEnemy] 60000)
  ++ [baseRow NEG_X [aa auraModStat 10 targetUnitEnemy] 60000]

/-- Rank chains, `{"spell","first","rank"}` rows. -/
def auraChains : List ChainNode :=
  [ ⟨B1, B1, 1⟩, ⟨B2, B1, 2⟩
  , ⟨D1, D1, 1⟩, ⟨D2, D1, 2⟩
  , ⟨H1, H1, 1⟩, ⟨H2, H1, 2⟩
  , ⟨BL1, BL1, 1⟩, ⟨BLH, BL1, 2⟩
  , ⟨PA_LO, PA_LO, 1⟩, ⟨PA_HI, PA_LO, 2⟩
  , ⟨CSN_LO, CSN_LO, 1⟩, ⟨CSN_NEW, CSN_LO, 2⟩
  , ⟨PA_DOT, PA_LO, 1⟩
  , ⟨CU_LO, CU_LO, 1⟩, ⟨CU_HI, CU_LO, 2⟩ ]

/-- Spell groups, `{"group","rule","members"}` rows (JEF-535
arm2; shared with the Rust fixture by id). -/
def auraGroups : List SpellGroup :=
  [⟨GROUP_GP, [(GP1 : Int), (GP2 : Int)]⟩,
   ⟨GROUP_EX, [(EX1 : Int), (EX2 : Int)]⟩,
   ⟨GROUP_NT, [(NT1 : Int), (NT2 : Int)]⟩,
   ⟨GROUP_H, [(H1 : Int), (H2 : Int)]⟩]

/-- Stack rules over `auraGroups` (`(group, rule)` rows). -/
def auraGroupRules : List (Nat × Nat) :=
  [(GROUP_GP, groupStackRulePowerfulChain),
   (GROUP_EX, groupStackRuleExclusive),
   (GROUP_NT, groupStackRulePowerfulChain),
   (GROUP_H, groupStackRulePowerfulChain)]

/-- Spell lookup in the fixture table. -/
def spellRow (id : Nat) : SpellInfo :=
  (lookupSpell fixtureSpells id).getD (baseRow id [] 0)

/-- Cooldown seed info for the on-event spells (scripted twins of
the installed entries' recovery fields, cross-checked at seed). -/
def seedInfo (spellId : Nat) : SpellCooldownInfo :=
  if spellId = CE_SPELL then ⟨CE_SPELL, 0, RemovalFunnel.attrCooldownOnEvent, 0, 0, 6000, 0, 0, 0, 0⟩
  else ⟨CE_CAT, 38, RemovalFunnel.attrCooldownOnEvent, 0, 0, 0, 10000, 0, 0, 0⟩

/-! ## Trace scripts -/

/-- Unit indices: 0 = player victim, 1 = creature (victim or
caster), 2/3 = player casters B/C, 4 = dead player victim
(U-AUR-2: the Rust fixture kills it at setup; every other
victim stays alive). -/
def VICTIM_PLAYER : Nat := 0
def CREATURE : Nat := 1
def CASTER_B : Nat := 2
def CASTER_C : Nat := 3
def VICTIM_DEAD : Nat := 4

/-- Step actions. `channel_cast` folds as a plain apply; the Rust
side opens a real channel via `cast_spell` and additionally pins
the open channel (EXC-AUR-24). -/
inductive StepAction where
  | sync
  | apply
  | fab
  | remove_at
  | remove_spell
  | remove_all
  | remove_pair_twin
  | cancel
  | dispel
  | interrupt_strip
  | causing_aura
  | set_stack
  | save
  | chain_cmp
  | seed_hold
  | expire_tick
  | death
  | channel_cast
  | mod_on
  | mod_off
deriving DecidableEq

def actionName : StepAction → String
  | .sync => "sync"
  | .apply => "apply"
  | .fab => "fab"
  | .remove_at => "remove_at"
  | .remove_spell => "remove_spell"
  | .remove_all => "remove_all"
  | .remove_pair_twin => "remove_pair_twin"
  | .cancel => "cancel"
  | .dispel => "dispel"
  | .interrupt_strip => "interrupt_strip"
  | .causing_aura => "causing_aura"
  | .set_stack => "set_stack"
  | .save => "save"
  | .chain_cmp => "chain_cmp"
  | .seed_hold => "seed_hold"
  | .expire_tick => "expire_tick"
  | .death => "death"
  | .channel_cast => "channel_cast"
  | .mod_on => "mod_on"
  | .mod_off => "mod_off"

/-- One scripted step: the union of per-action inputs. -/
structure StepDef where
  victim : Nat
  action : StepAction
  caster : Nat
  spell : Nat
  dur : Int
  maxdur : Int
  supp : Bool
  slot : Nat
  pos : Bool
  can : Bool
  stack : Nat
  fx : List (Option (Nat × Int))
  index : Nat
  mode : RemoveMode
  misc : Int
  count : Nat
  friendly : Bool
  resisted : List Bool
  flags : Nat
  except : Nat
  kind : Nat
  diff : Nat
  now : Nat
  moddur : Int
  modop : Nat
  modamt : Int
  modflat : Bool

structure TraceDef where
  name : String
  victim : Nat
  steps : List StepDef

/-- Default step skeleton. -/
def step (victim : Nat) (action : StepAction) : StepDef :=
  ⟨victim, action, 0, 0, 0, 0, false, 0, true, true, 1, [], 0,
    .default, 0, 0, true, [], 0, 0, 0, 0, 0, 0, 0, 0, true⟩

/-- Apply step: caster applies spell; `dur` is the final holder
duration (`supp` = duration suppression, folds `none`). -/
def ap (victim caster spell : Nat) (dur : Int) : StepDef :=
  { step victim .apply with caster := caster, spell := spell, dur := dur }

/-- Suppressed apply: `moddur` is the expected modded duration
(cross-checked against the real spellmod scan; must be ≤ 0). -/
def apSupp (victim caster spell : Nat) (moddur : Int) : StepDef :=
  { step victim .apply with
    caster := caster
    spell := spell
    supp := true
    moddur := moddur }

/-- Mod-holder install/remove on a caster unit (Rust setup ops;
the Lean fold passes state through; `resisted`/`supp` inputs
carry the modeled effect). -/
def modOn (victim caster source op : Nat) (amt : Int)
    (flat : Bool) : StepDef :=
  { step victim .mod_on with
    caster := caster
    spell := source
    modop := op
    modamt := amt
    modflat := flat }
def modOff (victim caster : Nat) : StepDef :=
  { step victim .mod_off with caster := caster }

/-- Fabricated holder step. -/
def fab (victim spell caster slot : Nat) (pos can : Bool) (stack : Nat)
    (dur maxdur : Int) (fx : List (Option (Nat × Int))) : StepDef :=
  { step victim .fab with
    spell := spell
    caster := caster
    slot := slot
    pos := pos
    can := can
    stack := stack
    dur := dur
    maxdur := maxdur
    fx := fx }

/-- One present fabricated effect. -/
def fx1 (aura : Nat) : Option (Nat × Int) := some (aura, 0)

/-- Removal / query shorthands. -/
def rat (victim index : Nat) (mode : RemoveMode) (now : Nat) : StepDef :=
  { step victim .remove_at with index := index, mode := mode, now := now }
def rsp (victim spell now : Nat) : StepDef :=
  { step victim .remove_spell with spell := spell, now := now }
def rall (victim now : Nat) : StepDef :=
  { step victim .remove_all with now := now }
def rtw (victim spell caster now : Nat) : StepDef :=
  { step victim .remove_pair_twin with
    spell := spell
    caster := caster
    now := now }
def cancl (victim spell now : Nat) : StepDef :=
  { step victim .cancel with spell := spell, now := now }
def disp (victim caster spell : Nat) (misc : Int) (count : Nat)
    (friendly : Bool) (resisted : List Bool) (now : Nat) : StepDef :=
  { step victim .dispel with
    caster := caster
    spell := spell
    misc := misc
    count := count
    friendly := friendly
    resisted := resisted
    now := now }
def istrip (victim flags except now : Nat) : StepDef :=
  { step victim .interrupt_strip with
    flags := flags
    except := except
    now := now }
def caura (victim kind now : Nat) : StepDef :=
  { step victim .causing_aura with kind := kind, now := now }
def sstack (victim spell stack : Nat) : StepDef :=
  { step victim .set_stack with spell := spell, stack := stack }
def save (victim : Nat) : StepDef :=
  step victim .save
def ccmp (victim spell : Nat) : StepDef :=
  { step victim .chain_cmp with spell := spell }
def shold (victim caster spell now : Nat) : StepDef :=
  { step victim .seed_hold with caster := caster, spell := spell, now := now }
def etick (victim diff now : Nat) : StepDef :=
  { step victim .expire_tick with diff := diff, now := now }
def dth (victim now : Nat) : StepDef :=
  { step victim .death with now := now }

def traces : List TraceDef :=
  [ { name := "apply-refresh", victim := VICTIM_PLAYER,
      steps :=
        [ step VICTIM_PLAYER .sync
        , ap VICTIM_PLAYER CASTER_B B1 1000
        , etick VICTIM_PLAYER 500 0
        , ap VICTIM_PLAYER CASTER_B B1 1000
        , ap VICTIM_PLAYER CASTER_B B3 1000 ] }
  , { name := "apply-refresh-fab", victim := VICTIM_PLAYER,
      steps :=
        [ step VICTIM_PLAYER .sync
        -- EXC-AUR-5 CLOSED (refresh recompute): the odd
        -- stack still rides on a non-stacking reapply
        -- (correct in-place behavior); max now takes the
        -- fresh value (equal here, so no flip).
        , fab VICTIM_PLAYER B1 CASTER_B 0 true true 5 500 1000
            [fx1 auraModStat, none, none]
        , ap VICTIM_PLAYER CASTER_B B1 1000
        -- EXC-AUR-1/EXC-AUR-2 CLOSED (dose): the
        -- both-shape B3 reapply doses 1->2 under the
        -- refresh verdict; charged-only would rebuild.
        , fab VICTIM_PLAYER B3 CASTER_C 1 true true 1 500 1000
            [fx1 auraModStat, none, none]
        , ap VICTIM_PLAYER CASTER_C B3 1000 ] }
  , { name := "apply-buffrank-block", victim := VICTIM_PLAYER,
      steps :=
        [ step VICTIM_PLAYER .sync
        , ap VICTIM_PLAYER CASTER_C B2 1000
        , ap VICTIM_PLAYER CASTER_B B1 1000 ] }
  , { name := "apply-buffrank-displace", victim := VICTIM_PLAYER,
      steps :=
        [ step VICTIM_PLAYER .sync
        , ap VICTIM_PLAYER CASTER_C B1 1000
        , ap VICTIM_PLAYER CASTER_B B2 1000 ] }
  , { name := "apply-strip-block", victim := VICTIM_PLAYER,
      steps :=
        [ step VICTIM_PLAYER .sync
        , ap VICTIM_PLAYER CASTER_C CSN_LO 1000
        -- Strong outsider fabricated: a real apply would displace
        -- the chain lower first. No landing follows (block), so the
        -- stale slot mirror is harmless.
        , fab VICTIM_PLAYER SN_S CASTER_B 32 false false 1 1000 1000
            [fx1 auraModDecreaseSpeed, none, none]
        , ap VICTIM_PLAYER VICTIM_PLAYER CSN_NEW 1000 ] }
  , { name := "apply-samespell-replace", victim := VICTIM_PLAYER,
      steps :=
        [ step VICTIM_PLAYER .sync
        , ap VICTIM_PLAYER CASTER_C B1 1000
        , ap VICTIM_PLAYER CASTER_B B1 1000 ] }
  , { name := "apply-dot-coexist", victim := VICTIM_PLAYER,
      steps :=
        [ step VICTIM_PLAYER .sync
        , ap VICTIM_PLAYER CASTER_B B1 1000
        , ap VICTIM_PLAYER CASTER_C D1 3000
        , ap VICTIM_PLAYER CASTER_B D1 3000 ] }
  , { name := "apply-energize", victim := VICTIM_PLAYER,
      steps :=
        [ step VICTIM_PLAYER .sync
        , ap VICTIM_PLAYER CASTER_C EN1 3000
        , ap VICTIM_PLAYER CASTER_B EN1 3000
        , ap VICTIM_PLAYER CASTER_C EN2 3000
        , ap VICTIM_PLAYER CASTER_B EN2 3000 ] }
  , { name := "apply-channeled", victim := VICTIM_PLAYER,
      steps :=
        [ step VICTIM_PLAYER .sync
        , ap VICTIM_PLAYER CASTER_C CH1 3000
        , ap VICTIM_PLAYER CASTER_B CH1 3000 ] }
  , { name := "apply-separate", victim := VICTIM_PLAYER,
      steps :=
        [ step VICTIM_PLAYER .sync
        , ap VICTIM_PLAYER CASTER_C SP1 60000
        , ap VICTIM_PLAYER CASTER_B SP1 60000
        , ap VICTIM_PLAYER CASTER_C AS1 60000
        , ap VICTIM_PLAYER CASTER_B AS1 60000 ] }
  , { name := "apply-trigger", victim := VICTIM_PLAYER,
      steps :=
        [ step VICTIM_PLAYER .sync
        , ap VICTIM_PLAYER CASTER_C TR2 60000
        , ap VICTIM_PLAYER CASTER_B TR1 60000
        , ap VICTIM_PLAYER CASTER_B TR2 60000
        , ap VICTIM_PLAYER CASTER_C TR2 60000 ] }
  , { name := "apply-passive", victim := VICTIM_PLAYER,
      steps :=
        [ step VICTIM_PLAYER .sync
        , ap VICTIM_PLAYER CASTER_C PA_HI 60000
        -- Held passive from another caster: out of play.
        , ap VICTIM_PLAYER CASTER_B PA_DND 60000
        -- Same-caster unchained passive: out of play.
        , ap VICTIM_PLAYER CASTER_C BL1 60000
        -- Chained weaker vs same-caster passive: passiveRank.
        , ap VICTIM_PLAYER CASTER_C PA_DOT 3000
        -- EXC-AUR-14: passive self reapply refreshes.
        , ap VICTIM_PLAYER CASTER_C PA_HI 60000 ] }
  , { name := "apply-seal", victim := VICTIM_PLAYER,
      steps :=
        [ step VICTIM_PLAYER .sync
        , ap VICTIM_PLAYER CASTER_C SEAL1 30000
        , ap VICTIM_PLAYER CASTER_B SEAL2 30000
        , ap VICTIM_PLAYER CASTER_C SEAL1 30000
        -- Seal-shaped but effectless: displaces, lands nothing.
        , ap VICTIM_PLAYER CASTER_B SEAL_NB 30000 ] }
  , { name := "apply-blessing", victim := VICTIM_PLAYER,
      steps :=
        [ step VICTIM_PLAYER .sync
        , ap VICTIM_PLAYER CASTER_B BL2 60000
        , ap VICTIM_PLAYER CASTER_B BL1 60000
        , ap VICTIM_PLAYER CASTER_C BL2 60000 ] }
  , { name := "apply-snare", victim := VICTIM_PLAYER,
      steps :=
        [ step VICTIM_PLAYER .sync
        , ap VICTIM_PLAYER CASTER_C SN_S 1000
        , ap VICTIM_PLAYER CASTER_B SN_W 1000
        , ap VICTIM_PLAYER CASTER_C SN_W 1000
        , ap VICTIM_PLAYER CASTER_B SN_S 1000 ] }
  , { name := "apply-snare-tiebreak", victim := VICTIM_PLAYER,
      steps :=
        [ step VICTIM_PLAYER .sync
        , ap VICTIM_PLAYER CASTER_C SN_E1 1000
        , ap VICTIM_PLAYER CASTER_B SN_E2 2000
        , ap VICTIM_PLAYER CASTER_C SN_E1 1000 ] }
  , { name := "apply-specranks", victim := VICTIM_PLAYER,
      steps :=
        [ step VICTIM_PLAYER .sync
        , ap VICTIM_PLAYER CASTER_C BL1 60000
        -- Buff-shaped chained pairs ride the chain compare:
        -- lower displaced, higher blocks.
        , ap VICTIM_PLAYER CASTER_B BLH 60000
        , ap VICTIM_PLAYER CASTER_B BL1 60000
        -- Unshaped chained pairs reach the scan rank gates.
        , ap VICTIM_PLAYER CASTER_C CU_LO 3000
        -- Cross-caster chained stronger: ranks displace.
        , ap VICTIM_PLAYER CASTER_B CU_HI 3000
        -- Cross-caster chained weaker: crossRank block.
        , ap VICTIM_PLAYER CASTER_B CU_LO 3000
        -- Same-caster chained weaker: specRank block.
        , ap VICTIM_PLAYER CASTER_C CU_LO 3000 ] }
  , { name := "apply-food", victim := VICTIM_PLAYER,
      steps :=
        [ step VICTIM_PLAYER .sync
        , ap VICTIM_PLAYER CASTER_B FOOD 60000
        , ap VICTIM_PLAYER CASTER_B DRINK 60000
        , ap VICTIM_PLAYER CASTER_B FD 60000
        , ap VICTIM_PLAYER CASTER_B WELLFED 60000
        , ap VICTIM_PLAYER CASTER_C WF2 60000
        , ap VICTIM_PLAYER CASTER_C EL1 60000
        , ap VICTIM_PLAYER CASTER_B EL1 60000
        , ap VICTIM_PLAYER CASTER_B EL2 60000 ] }
  , { name := "apply-hot", victim := VICTIM_PLAYER,
      steps :=
        [ step VICTIM_PLAYER .sync
        , ap VICTIM_PLAYER CASTER_C H1 3000
        -- HoT-promoted chained stronger: displace.
        , ap VICTIM_PLAYER CASTER_B H2 3000
        -- HoT-promoted chained weaker: specRank block.
        , ap VICTIM_PLAYER CASTER_C H1 3000
        -- Unchained HoT pair coexists.
        , ap VICTIM_PLAYER CASTER_C H3 3000 ] }
  , { name := "apply-hot-samespell", victim := VICTIM_PLAYER,
      steps :=
        [ step VICTIM_PLAYER .sync
        -- EXC-AUR-9 (CLOSED by JEF-589): same-spell HoT from
        -- another caster displaces (C++ `Unit.cpp:3668-3672`).
        , ap VICTIM_PLAYER CASTER_C H1 3000
        , ap VICTIM_PLAYER CASTER_B H1 3000 ] }
  , { name := "apply-nonbuff-ranks", victim := VICTIM_PLAYER,
      steps :=
        [ step VICTIM_PLAYER .sync
        -- Same-caster non-buff ranks coexist (EXC-AUR-7).
        , ap VICTIM_PLAYER CASTER_B D1 3000
        , ap VICTIM_PLAYER CASTER_B D2 3000 ] }
  , { name := "apply-classes", victim := VICTIM_PLAYER,
      steps :=
        [ step VICTIM_PLAYER .sync
        -- Per-target sweep: second of class displaces, any caster.
        , ap VICTIM_PLAYER CASTER_C TRK1 60000
        , ap VICTIM_PLAYER CASTER_B TRK2 60000
        , ap VICTIM_PLAYER CASTER_C WA1 60000
        , ap VICTIM_PLAYER CASTER_B WA2 60000
        , ap VICTIM_PLAYER CASTER_C MA1 60000
        , ap VICTIM_PLAYER CASTER_B MA2 60000
        , ap VICTIM_PLAYER CASTER_C ES1 60000
        , ap VICTIM_PLAYER CASTER_B ES2 60000
        , ap VICTIM_PLAYER CASTER_C PO1 60000
        , ap VICTIM_PLAYER CASTER_B PO2 60000
        -- Per-caster sweep: same caster displaces ...
        , ap VICTIM_PLAYER CASTER_B ST1 30000
        , ap VICTIM_PLAYER CASTER_B ST2 30000
        , ap VICTIM_PLAYER CASTER_B CU1 30000
        , ap VICTIM_PLAYER CASTER_B ASP1 60000
        , ap VICTIM_PLAYER CASTER_B SH1 60000
        , ap VICTIM_PLAYER CASTER_B JU1 60000
        , ap VICTIM_PLAYER CASTER_B AURA1 60000
        -- ... while cross-caster stings coexist (not a ranks class).
        , ap VICTIM_PLAYER CASTER_C ST1 30000
        -- Negative haste: weaker blocks, stronger displaces.
        , ap VICTIM_PLAYER CASTER_C NH_S 30000
        , ap VICTIM_PLAYER CASTER_B NH_W 30000
        , ap VICTIM_PLAYER CASTER_B NH_S 30000 ] }
  , { name := "apply-slots-pos", victim := VICTIM_PLAYER,
      steps :=
        [ step VICTIM_PLAYER .sync ]
        ++ (List.range 32).map (fun k =>
          ap VICTIM_PLAYER CASTER_B (POS_BASE + k) 60000)
        ++ [ap VICTIM_PLAYER CASTER_B POS_X 60000] }
  , { name := "apply-slots-neg", victim := VICTIM_PLAYER,
      steps :=
        [ step VICTIM_PLAYER .sync ]
        ++ (List.range 16).map (fun k =>
          ap VICTIM_PLAYER CASTER_B (NEG_BASE + k) 60000)
        ++ [ ap VICTIM_PLAYER CASTER_B NEG_X 60000
           , ap VICTIM_PLAYER CASTER_B B1 1000 ] }
  , { name := "apply-suppressed", victim := VICTIM_PLAYER,
      steps :=
        [ step VICTIM_PLAYER .sync
        -- The DURATION mod (-200%) is installed on both casters
        -- in setup: every apply here suppresses.
        , apSupp VICTIM_PLAYER CASTER_B SUPP (-1000)
        -- Suppression precedes even refresh: the held pair sits
        -- spent and stays spent.
        , fab VICTIM_PLAYER SUPP CASTER_B 0 true true 1 500 1000
            [fx1 auraModStat, none, none]
        , apSupp VICTIM_PLAYER CASTER_B SUPP (-1000)
        , apSupp VICTIM_PLAYER CASTER_C SUPP (-1000) ] }
  , { name := "apply-single-target", victim := VICTIM_PLAYER,
      steps :=
        [ step VICTIM_PLAYER .sync
        -- EXC-AUR-25: no apply-side displacement beyond the
        -- ordinary same-spell rule for single-target shapes.
        , ap VICTIM_PLAYER CASTER_C B1 1000
        , ap VICTIM_PLAYER CASTER_B B1 1000
        -- EXC-AUR-17: death-item shape never replaces.
        , ap VICTIM_PLAYER CASTER_C DI1 3000
        , ap VICTIM_PLAYER CASTER_B DI1 3000 ] }
  , { name := "apply-area-refresh", victim := VICTIM_PLAYER,
      steps :=
        [ step VICTIM_PLAYER .sync
        -- EXC-AUR-15: area aura from the same caster refreshes
        -- like any other (no caster exception).
        , ap VICTIM_PLAYER CASTER_B AURA1 60000
        , etick VICTIM_PLAYER 500 0
        , ap VICTIM_PLAYER CASTER_B AURA1 60000 ] }
  , { name := "apply-partial", victim := VICTIM_PLAYER,
      steps :=
        [ step VICTIM_PLAYER .sync
        -- EXC-AUR-4 (CLOSED by JEF-576): the held holder
        -- carries no MOD_STAT effect, so the same-spell buff
        -- coexists with it (held-side presence gates the
        -- replace test); the area-family remainder now
        -- displaces (`apply-area-displace` s2).
        , fab VICTIM_PLAYER B1 CASTER_C 0 true true 1 1000 1000
            [none, none, none]
        , ap VICTIM_PLAYER CASTER_B B1 1000 ] }
  , { name := "chain-cmp", victim := VICTIM_PLAYER,
      steps :=
        [ step VICTIM_PLAYER .sync
        , ap VICTIM_PLAYER CASTER_C B1 1000
        , ccmp VICTIM_PLAYER B2
        , ap VICTIM_PLAYER CASTER_B D1 3000
        , ccmp VICTIM_PLAYER D2
        , ccmp VICTIM_PLAYER BL2
        , ccmp VICTIM_PLAYER B1 ] }
  , { name := "remove-spell", victim := VICTIM_PLAYER,
      steps :=
        [ step VICTIM_PLAYER .sync
        , fab VICTIM_PLAYER B1 CASTER_B 0 true false 1 1000 1000
            [fx1 auraModStat, none, none]
        , fab VICTIM_PLAYER B1 CASTER_C 1 true true 1 1000 1000
            [fx1 auraModStat, none, none]
        , fab VICTIM_PLAYER D1 CASTER_B 2 false false 1 3000 3000
            [fx1 Aura.auraPeriodicDamage, none, none]
        , rsp VICTIM_PLAYER B1 0 ] }
  , { name := "remove-all", victim := VICTIM_PLAYER,
      steps :=
        [ step VICTIM_PLAYER .sync
        , fab VICTIM_PLAYER B1 CASTER_B 0 true true 1 1000 1000
            [fx1 auraModStat, none, none]
        , fab VICTIM_PLAYER D1 CASTER_C 32 false false 1 3000 3000
            [fx1 Aura.auraPeriodicDamage, none, none]
        , rall VICTIM_PLAYER 0
        , rall VICTIM_PLAYER 0 ] }
  , { name := "remove-modes", victim := VICTIM_PLAYER,
      steps :=
        [ step VICTIM_PLAYER .sync
        -- EXC-AUR-20: two-effect holder removed atomically.
        , fab VICTIM_PLAYER B1 CASTER_B 0 true true 1 1000 1000
            [fx1 auraModStat, fx1 auraDummy, none]
        , fab VICTIM_PLAYER D1 CASTER_C 32 false false 1 3000 3000
            [fx1 Aura.auraPeriodicDamage, none, none]
        , rat VICTIM_PLAYER 0 .default 0
        , fab VICTIM_PLAYER B1 CASTER_B 0 true true 1 1000 1000
            [fx1 auraModStat, none, none]
        , rat VICTIM_PLAYER 1 .cancel 0
        , fab VICTIM_PLAYER D1 CASTER_C 32 false false 1 3000 3000
            [fx1 Aura.auraPeriodicDamage, none, none]
        , rat VICTIM_PLAYER 1 .dispel 0
        , fab VICTIM_PLAYER D1 CASTER_C 32 false false 1 3000 3000
            [fx1 Aura.auraPeriodicDamage, none, none]
        , rat VICTIM_PLAYER 5 .expire 0
        , rat VICTIM_PLAYER 1 .expire 0 ] }
  , { name := "remove-pair-twin", victim := VICTIM_PLAYER,
      steps :=
        [ step VICTIM_PLAYER .sync
        , fab VICTIM_PLAYER B1 CASTER_B 0 true true 1 1000 1000
            [fx1 auraModStat, none, none]
        , fab VICTIM_PLAYER B1 CASTER_C 1 true true 1 1000 1000
            [fx1 auraModStat, none, none]
        , fab VICTIM_PLAYER B1 CASTER_B 2 true true 1 1000 1000
            [fx1 auraModStat, none, none]
        , rtw VICTIM_PLAYER B1 CASTER_B 0 ] }
  , { name := "remove-cancel", victim := VICTIM_PLAYER,
      steps :=
        [ step VICTIM_PLAYER .sync
        , fab VICTIM_PLAYER B1 CASTER_B 0 true true 1 1000 1000
            [fx1 auraModStat, none, none]
        , fab VICTIM_PLAYER B1 CASTER_C 1 true false 1 1000 1000
            [fx1 auraModStat, none, none]
        , fab VICTIM_PLAYER D1 CASTER_B 32 false false 1 3000 3000
            [fx1 Aura.auraPeriodicDamage, none, none]
        , cancl VICTIM_PLAYER B1 0
        , cancl VICTIM_PLAYER D1 0 ] }
  , { name := "dispel-friendly", victim := VICTIM_PLAYER,
      steps :=
        [ step VICTIM_PLAYER .sync
        -- Negative MAGIC dispelled; positive MAGIC stays.
        , fab VICTIM_PLAYER B1 CASTER_B 0 true true 1 60000 60000
            [fx1 auraModStat, none, none]
        , fab VICTIM_PLAYER D1 CASTER_B 32 false false 1 60000 60000
            [fx1 Aura.auraPeriodicDamage, none, none]
        , disp VICTIM_PLAYER CASTER_C DIS_MAGIC 1 2 true [false, false] 0
        -- Count cap: one of two candidates.
        , fab VICTIM_PLAYER D1 CASTER_B 32 false false 1 60000 60000
            [fx1 Aura.auraPeriodicDamage, none, none]
        , fab VICTIM_PLAYER SN_W CASTER_B 33 false false 1 60000 60000
            [fx1 auraModDecreaseSpeed, none, none]
        , disp VICTIM_PLAYER CASTER_C DIS_ALL (-1) 1 true
            [false, false, false] 0
        -- Resisted holder skipped (mod installed, then removed).
        , modOn VICTIM_PLAYER CASTER_B RMOD 28 200 true
        , disp VICTIM_PLAYER CASTER_C DIS_ALL (-1) 5 true
            [false, true] 0
        , modOff VICTIM_PLAYER CASTER_B
        , rsp VICTIM_PLAYER SN_W 0
        -- Unknown spell + dispel-33 holders never candidates.
        , fab VICTIM_PLAYER UNKNOWN_SPELL CASTER_B 1 true true 1 60000 60000
            [fx1 auraModStat, none, none]
        , fab VICTIM_PLAYER DSP32 CASTER_B 2 true true 1 60000 60000
            [fx1 auraModStat, none, none]
        , disp VICTIM_PLAYER CASTER_C DIS_ALL (-1) 5 true
            [false, false, false] 0 ] }
  , { name := "dispel-hostile", victim := VICTIM_PLAYER,
      steps :=
        [ step VICTIM_PLAYER .sync
        -- Hostile (creature caster): positive MAGIC dispelled,
        -- negative MAGIC stays.
        , fab VICTIM_PLAYER B1 CASTER_B 0 true true 1 60000 60000
            [fx1 auraModStat, none, none]
        , fab VICTIM_PLAYER D1 CASTER_B 32 false false 1 60000 60000
            [fx1 Aura.auraPeriodicDamage, none, none]
        , disp VICTIM_PLAYER CREATURE DIS_MAGIC 1 2 false
            [false, false] 0
        -- POISON on hostile: negative stays.
        , fab VICTIM_PLAYER SN_W CASTER_B 33 false false 1 60000 60000
            [fx1 auraModDecreaseSpeed, none, none]
        , disp VICTIM_PLAYER CREATURE DIS_POI 4 2 false
            [false, false] 0
        -- Misc 7 means mask-all, but the polarity skips persist:
        -- only the unpolar CURSE leaves.
        , fab VICTIM_PLAYER CU1 CASTER_B 34 false false 1 60000 60000
            [fx1 auraModStat, none, none]
        , disp VICTIM_PLAYER CREATURE DIS_7 7 5 false
            [false, false, false] 0 ] }
  , { name := "dispel-masks", victim := VICTIM_PLAYER,
      steps :=
        [ step VICTIM_PLAYER .sync
        , fab VICTIM_PLAYER D1 CASTER_B 32 false false 1 60000 60000
            [fx1 Aura.auraPeriodicDamage, none, none]
        , disp VICTIM_PLAYER CASTER_C DIS_31 31 5 true [false] 0
        , disp VICTIM_PLAYER CASTER_C DIS_30 30 5 true [false] 0
        , disp VICTIM_PLAYER CASTER_C DIS_ALL (-1) 0 true [false] 0 ] }
  , { name := "dispel-order", victim := VICTIM_PLAYER,
      steps :=
        [ step VICTIM_PLAYER .sync
        -- EXC-AUR-21 (stack-1 arm): the single-stack
        -- two-effect holder goes whole; removals run
        -- back-to-front.
        , fab VICTIM_PLAYER D1 CASTER_B 32 false false 1 60000 60000
            [fx1 Aura.auraPeriodicDamage, fx1 auraDummy, none]
        , fab VICTIM_PLAYER SN_W CASTER_C 33 false false 1 60000 60000
            [fx1 auraModDecreaseSpeed, none, none]
        , disp VICTIM_PLAYER CASTER_B DIS_ALL (-1) 5 true
            [false, false] 0 ] }
  , { name := "interrupt-strip", victim := VICTIM_PLAYER,
      steps :=
        [ step VICTIM_PLAYER .sync
        , fab VICTIM_PLAYER IF1 CASTER_B 0 true true 1 60000 60000
            [fx1 auraModStat, none, none]
        , fab VICTIM_PLAYER IF2 CASTER_B 1 true true 1 60000 60000
            [fx1 auraModStat, none, none]
        , fab VICTIM_PLAYER IF_NONE CASTER_B 2 true true 1 60000 60000
            [fx1 auraModStat, none, none]
        -- Excepted spell survives flagged; unflagged stays.
        , istrip VICTIM_PLAYER 0x4 IF1 0
        , istrip VICTIM_PLAYER 0x4 UNKNOWN_SPELL 0 ] }
  , { name := "causing-aura", victim := VICTIM_PLAYER,
      steps :=
        [ step VICTIM_PLAYER .sync
        , fab VICTIM_PLAYER B1 CASTER_B 0 true true 1 60000 60000
            [fx1 auraModStat, none, none]
        , fab VICTIM_PLAYER D1 CASTER_C 32 false false 1 60000 60000
            [fx1 Aura.auraPeriodicDamage, none, none]
        , fab VICTIM_PLAYER B3 CASTER_B 1 true true 1 60000 60000
            [none, none, none]
        , caura VICTIM_PLAYER auraModStat 0
        , caura VICTIM_PLAYER 99 0 ] }
  , { name := "expire-tick", victim := VICTIM_PLAYER,
      steps :=
        [ step VICTIM_PLAYER .sync
        , fab VICTIM_PLAYER B1 CASTER_B 0 true true 1 1000 1000
            [fx1 auraModStat, none, none]
        , fab VICTIM_PLAYER D1 CASTER_C 32 false false 1 3000 3000
            [fx1 Aura.auraPeriodicDamage, none, none]
        , fab VICTIM_PLAYER B3 CASTER_B 1 true true 1 (-1) (-1)
            [fx1 auraModStat, none, none]
        , etick VICTIM_PLAYER 1000 0
        , etick VICTIM_PLAYER 2000 0 ] }
  , { name := "death", victim := CREATURE,
      steps :=
        [ step CREATURE .sync
        , fab CREATURE B1 CASTER_B 0 true true 1 60000 60000
            [fx1 auraModStat, none, none]
        , fab CREATURE D1 CASTER_C 32 false false 1 60000 60000
            [fx1 Aura.auraPeriodicDamage, none, none]
        , dth CREATURE 0 ] }
  , { name := "cd9-default", victim := VICTIM_PLAYER,
      steps :=
        [ step VICTIM_PLAYER .sync
        , shold VICTIM_PLAYER CASTER_B CE_SPELL 0
        , shold VICTIM_PLAYER CASTER_B CE_CAT 0
        , fab VICTIM_PLAYER CE_SPELL CASTER_B 0 true true 1 60000 60000
            [fx1 auraModStat, none, none]
        , fab VICTIM_PLAYER CE_CAT CASTER_B 1 true true 1 60000 60000
            [fx1 auraModStat, none, none]
        , fab VICTIM_PLAYER B1 CASTER_B 2 true true 1 60000 60000
            [fx1 auraModStat, none, none]
        , rat VICTIM_PLAYER 0 .default 1000
        , rat VICTIM_PLAYER 0 .default 2000 ] }
  , { name := "cd9-modes", victim := VICTIM_PLAYER,
      steps :=
        [ step VICTIM_PLAYER .sync
        -- Cancel path converts (hold -> timed 7000).
        , shold VICTIM_PLAYER CASTER_B CE_SPELL 0
        , fab VICTIM_PLAYER CE_SPELL CASTER_B 0 true true 1 60000 60000
            [fx1 auraModStat, none, none]
        , cancl VICTIM_PLAYER CE_SPELL 1000
        -- Dispel path converts (re-seed past expiry 7000;
        -- hostile caster so the positive MAGIC is a candidate).
        , shold VICTIM_PLAYER CASTER_B CE_SPELL 8000
        , fab VICTIM_PLAYER CE_SPELL CASTER_B 0 true false 1 60000 60000
            [fx1 auraModStat, none, none]
        , disp VICTIM_PLAYER CREATURE DIS_ALL (-1) 1 false [false] 9000
        -- Expire path converts (re-seed past expiry 15000).
        , shold VICTIM_PLAYER CASTER_B CE_SPELL 16000
        , fab VICTIM_PLAYER CE_SPELL CASTER_B 0 true true 1 500 500
            [fx1 auraModStat, none, none]
        , etick VICTIM_PLAYER 500 17000 ] }
  , { name := "save-rows", victim := VICTIM_PLAYER,
      steps :=
        [ step VICTIM_PLAYER .sync
        -- Own buff saves; other-caster single-target does not.
        , fab VICTIM_PLAYER B1 VICTIM_PLAYER 0 true true 1 500 1000
            [fx1 auraModStat, none, none]
        , fab VICTIM_PLAYER B1 CASTER_B 1 true true 1 500 1000
            [fx1 auraModStat, none, none]
        -- Non-single-target shape from another caster saves.
        , fab VICTIM_PLAYER D1 CASTER_B 32 false false 1 500 3000
            [fx1 Aura.auraPeriodicDamage, none, none]
        -- Passive / channeled never save; DO_NOT_DISPLAY does.
        , fab VICTIM_PLAYER PA_HI CASTER_B 2 true true 1 500 60000
            [fx1 auraModStat, none, none]
        , fab VICTIM_PLAYER CH1 CASTER_B 33 false false 1 500 3000
            [fx1 Aura.auraPeriodicDamage, none, none]
        , fab VICTIM_PLAYER PA_DND VICTIM_PLAYER 3 true true 1 500 60000
            [fx1 auraModStat, none, none]
        -- Sight veto; no-present-effect; unknown spell.
        , fab VICTIM_PLAYER SIGHT CASTER_B 4 true true 3 500 60000
            [fx1 6, none, none]
        , fab VICTIM_PLAYER B3 VICTIM_PLAYER 5 true true 1 500 1000
            [none, none, none]
        , fab VICTIM_PLAYER UNKNOWN_SPELL VICTIM_PLAYER 6 true true 1 500 1000
            [fx1 auraModStat, none, none]
        , save VICTIM_PLAYER ] }
  , { name := "set-stack", victim := VICTIM_PLAYER,
      steps :=
        [ step VICTIM_PLAYER .sync
        , fab VICTIM_PLAYER B1 CASTER_B 0 true true 1 60000 60000
            [fx1 auraModStat, none, none]
        , fab VICTIM_PLAYER B1 CASTER_C 1 true true 1 60000 60000
            [fx1 auraModStat, none, none]
        , sstack VICTIM_PLAYER B1 3
        , sstack VICTIM_PLAYER B1 0
        , sstack VICTIM_PLAYER D1 7 ] }
  , { name := "channel-funnel", victim := CREATURE,
      steps :=
        [ step CREATURE .sync
        -- Real channel cast; the funnel step must leave it open.
        , { step CREATURE .channel_cast with
            caster := CASTER_B, spell := CHCAST, dur := 3000 }
        , rat CREATURE 0 .default 0 ] }
  -- Last: appended here (not with the apply group) so the
  -- golden grows by pure addition — a mid-list insert
  -- would renumber every following step id.
  , { name := "apply-dead-victim", victim := VICTIM_DEAD,
      steps :=
        [ step VICTIM_DEAD .sync
        -- U-AUR-2: a normal buff on a dead victim
        -- suppresses (C++ `:1611` backstop).
        , ap VICTIM_DEAD CASTER_B B1 1000
        -- A DoT likewise lands nothing.
        , ap VICTIM_DEAD CASTER_B D1 3000
        -- The backstop precedes even refresh: the held
        -- pair sits spent and stays spent.
        , fab VICTIM_DEAD B1 CASTER_B 0 true true 1 500 1000
            [fx1 auraModStat, none, none]
        , ap VICTIM_DEAD CASTER_B B1 1000 ] }
  -- JEF-575 (EXC-AUR-28 closed): a cross-caster same-spell
  -- trigger-aura pair displaces -- trigger is absent from the
  -- C++ allow-list (`Unit.cpp:3396-3415`), so it falls to
  -- default (stop). Appended last so the golden grows by
  -- pure addition.
  , { name := "apply-trigger-displace", victim := VICTIM_PLAYER,
      steps :=
        [ step VICTIM_PLAYER .sync
        , ap VICTIM_PLAYER CASTER_C TG1 3000
        , ap VICTIM_PLAYER CASTER_B TG1 3000 ] }
  -- JEF-576 (EXC-AUR-4 closed): a cross-caster same-spell
  -- PARTY+nonperiodic pair displaces -- C++ `Unit.cpp:3390`
  -- scans every present index regardless of effect.
  -- Appended last so the golden grows by pure addition.
  , { name := "apply-area-displace", victim := VICTIM_PLAYER,
      steps :=
        [ step VICTIM_PLAYER .sync
        , ap VICTIM_PLAYER CASTER_C AA1 60000
        , ap VICTIM_PLAYER CASTER_B AA1 60000 ] }
  -- JEF-535 arm1 (EXC-AUR-11 closed): a cross-caster
  -- Normal-spec tail pair displaces -- C++
  -- `IsNoStackSpellDueToSpell` returns TRUE (same nonzero
  -- family, identical 3-index shapes, same positivity) and
  -- the `Unit.cpp:3769` spec guards pass.
  -- Appended last so the golden grows by pure addition.
  , { name := "apply-isnostack", victim := VICTIM_PLAYER,
      steps :=
        [ step VICTIM_PLAYER .sync
        , ap VICTIM_PLAYER CASTER_B NS1 60000
        , ap VICTIM_PLAYER CASTER_C NS2 60000 ] }
  -- JEF-535 arm2 (EXC-AUR-12 closed): the spell-group arms.
  -- GP1-newcomer under held GP2 vetoes at the scan
  -- (`POWERFULL_CHAIN`, held stronger).
  -- Appended last so the golden grows by pure addition.
  , { name := "apply-groupchain-veto", victim := VICTIM_PLAYER,
      steps :=
        [ step VICTIM_PLAYER .sync
        , ap VICTIM_PLAYER CASTER_B GP2 60000
        , ap VICTIM_PLAYER CASTER_C GP1 60000 ] }
  -- GP2-newcomer under held GP1 lands and strips GP1.
  , { name := "apply-groupchain-strip", victim := VICTIM_PLAYER,
      steps :=
        [ step VICTIM_PLAYER .sync
        , ap VICTIM_PLAYER CASTER_B GP1 60000
        , ap VICTIM_PLAYER CASTER_C GP2 60000 ] }
  -- EX2-newcomer under held EX1 displaces (order-blind).
  , { name := "apply-groupchain-exclusive", victim := VICTIM_PLAYER,
      steps :=
        [ step VICTIM_PLAYER .sync
        , ap VICTIM_PLAYER CASTER_B EX1 60000
        , ap VICTIM_PLAYER CASTER_C EX2 60000 ] }
  -- NT2-newcomer (triggers NT1) under held NT1 lands; the
  -- in-loop scan skips the trigger-linked pair but the
  -- post-loop strip removes NT1.
  , { name := "apply-groupchain-triggerstrip", victim := VICTIM_PLAYER,
      steps :=
        [ step VICTIM_PLAYER .sync
        , ap VICTIM_PLAYER CASTER_B NT1 60000
        , ap VICTIM_PLAYER CASTER_C NT2 60000 ] }
  -- JEF-535 arm3 (EXC-AUR-18 closed): an exclusive MOD_STAT
  -- pair coexists -- suppression lives at the modifier layer,
  -- not the holder gate, so both land fresh (the probe pins
  -- the max-only stat; the golden pins the holders).
  -- Appended last so the golden grows by pure addition.
  , { name := "apply-exclusive-suppress", victim := VICTIM_PLAYER,
      steps :=
        [ step VICTIM_PLAYER .sync
        , ap VICTIM_PLAYER CASTER_B B2 1000
        , ap VICTIM_PLAYER CASTER_B EL1 60000 ] }
  ]

/-! ## Fold + JSONL rendering -/

structure TraceState where
  holders : List Held
  store : Store

def initState : TraceState := ⟨[], emptyStore⟩

def onEventOf : Nat → Bool := cooldownOnEventOf fixtureSpells

def dispelOf : Nat → Option Nat :=
  fun s => (lookupSpell fixtureSpells s).map SpellInfo.dispel

/-- Stacking cap extraction for the dispel narrow (JEF-537
arm 2): the fixture spell's `stackAmount`, zero when the row
is missing — the whole-remove arm, as in C++
`ModStackAmount`. -/
def stackCapOf : Nat → Nat :=
  fun s => ((lookupSpell fixtureSpells s).map
    SpellInfo.stackAmount).getD 0

def interruptFlagsOf : Nat → Nat :=
  fun s => ((lookupSpell fixtureSpells s).map
    SpellInfo.auraInterruptFlags).getD 0

def isPlayerUnit : Nat → Bool := fun u => u ≠ CREATURE

def noMods : SpellModSums := ⟨0, 0⟩

/-- Apply CD-9 fades to the folded cooldown store, in order. -/
def applyFades (store : Store) (now : Nat)
    (convs : List (Nat × Nat)) : Store :=
  convs.foldl (fun st q =>
    startEventCooldown st now q.1 (isPlayerUnit q.1)
      (seedInfo q.2) noMods []) store

/-- Dummy AU-seam effect state for a present apply-built slot:
presence + `(aura, misc)` agree with Rust; amounts/periods are
AU-seam state outside the stacking diff. Fixture applied effects
all use `misc_value = 0` (cross-checked). -/
def dummyState (aura : Nat) : Aura.EffectState :=
  ⟨aura, 0, 0, 0, 0, 0⟩

/-- Fresh-effect inputs for one application, 3 slots. -/
def freshInputs (spell : SpellInfo) : List (Option Aura.EffectState) :=
  [0, 1, 2].map (fun i =>
    if (presentEffectSlots spell).contains i then
      some (dummyState (effectAt spell i).applyAuraName)
    else none)

/-- Take the first holder of a pair out of a pool (multiset match
for funnel-order removed snapshots). -/
def takePair : List Held → Nat × Nat → List Held × Option Held
  | [], _ => ([], none)
  | h :: t, q =>
    if heldPair h == q then (t, some h)
    else let (rest, found) := takePair t q; (h :: rest, found)

/-- Removed pre-images in verdict (funnel) order. -/
def removedInOrder (pre : List Held) (pairs : List (Nat × Nat)) :
    List Held :=
  (pairs.foldl (fun (pool, acc) q =>
    let (pool', found) := takePair pool q
    (pool', acc ++ found.toList)) (pre, [])).2

/-- Rebase survivors onto post-tick holder bodies, in order. -/
def rebase : List Held → List Aura.Holder → List Held
  | h :: hs, b :: bs => { h with base := b } :: rebase hs bs
  | _, _ => []

def modeName : RemoveMode → String
  | .default => "default"
  | .stack => "stack"
  | .cancel => "cancel"
  | .dispel => "dispel"
  | .death => "death"
  | .delete => "delete"
  | .shieldBreak => "shield_break"
  | .expire => "expire"
  | .channel => "channel"
  | .range => "range"
  | .group => "group"

def verdictName : Verdict → String
  | .refresh => "refresh"
  | .fresh => "fresh"
  | .displace _ => "displace"
  | .block .buffRank _ => "block:buffRank"
  | .block .passiveRank _ => "block:passiveRank"
  | .block .snareStrength _ => "block:snareStrength"
  | .block .specRank _ => "block:specRank"
  | .block .crossRank _ => "block:crossRank"
  | .block .noStackRank _ => "block:noStackRank"
  | .block .groupChain _ => "block:groupChain"

def jArr (xs : List String) : String :=
  "[" ++ joinWith "," xs ++ "]"

def jFxSlot : Option (Nat × Int) → String
  | none => "null"
  | some (aura, misc) =>
    jObj [("aura", toString aura), ("misc", toString misc)]

def jStateSlot : Option Aura.EffectState → String
  | none => "null"
  | some e =>
    jObj [("aura", toString e.auraType),
      ("misc", toString e.miscValue)]

def pad3 (xs : List String) : List String :=
  (xs ++ ["null", "null", "null"]).take 3

def jHeld (h : Held) : String :=
  jObj [("spell", toString h.base.spellId),
    ("caster", toString h.base.caster),
    ("slot", toString h.slot),
    ("pos", jBool h.positive),
    ("can", jBool h.cancelable),
    ("stack", toString h.stack),
    ("dur", toString h.base.durationMs),
    ("max", toString h.base.maxDurationMs),
    ("fx", jArr (pad3 (h.base.effects.map jStateSlot)))]

def jConv (q : Nat × Nat) : String :=
  jObj [("caster", toString q.1), ("spell", toString q.2)]

def jRow (r : SavableRow) : String :=
  jObj [("caster", toString r.caster), ("spell", toString r.spell),
    ("stack", toString r.stack), ("mask", toString r.effectMask),
    ("dur", toString r.durationMs), ("max", toString r.maxDurationMs)]

def jStoreRow (p : Nat × Nat × Entry) : String :=
  jObj [("caster", toString p.1), ("key", toString p.2.1),
    ("expiry", toString p.2.2.expiryMs),
    ("item", toString p.2.2.itemId),
    ("perm", jBool p.2.2.permanent),
    ("cat", toString p.2.2.category),
    ("spell", toString p.2.2.spellId)]

def jEffect (e : EffectInfo) : String :=
  jObj [("effect", toString e.effect),
    ("aura", toString e.applyAuraName),
    ("bp", toString e.basePoints),
    ("dice", toString e.baseDice),
    ("ta", toString e.implicitTargetA),
    ("tb", toString e.implicitTargetB),
    ("trig", toString e.triggerSpell)]

def jSpell (s : SpellInfo) : String :=
  jObj [("id", toString s.id),
    ("dispel", toString s.dispel),
    ("attr", toString s.attributes),
    ("ex", toString s.attributesEx),
    ("ex2", toString s.attributesEx2),
    ("ex3", toString s.attributesEx3),
    ("intr", toString s.interruptFlags),
    ("auraintr", toString s.auraInterruptFlags),
    ("proc", toString s.procCharges),
    ("base", toString s.baseLevel),
    ("stackamt", toString s.stackAmount),
    ("fx", jArr (s.effects.map jEffect)),
    ("visual", toString s.spellVisual),
    ("icon", toString s.spellIconId),
    ("activeicon", toString s.activeIconId),
    ("fam", toString s.spellFamilyName),
    ("famflags", toString s.spellFamilyFlags),
    ("prev", toString s.preventionType),
    ("custom", toString s.custom),
    ("durms", toString s.durationMs)]

def jChain (c : ChainNode) : String :=
  jObj [("spell", toString c.spellId), ("first", toString c.first),
    ("rank", toString c.rank)]

def jGroup (g : SpellGroup) (rules : List (Nat × Nat)) : String :=
  jObj [("group", toString g.groupId),
    ("rule", toString ((ruleOf rules g.groupId).getD 0)),
    ("members", jArr (g.members.map toString))]

/-- One fold step: rendered verdict triple plus post-step state. -/
def runStep (st : TraceState) (s : StepDef) :
    (String × Bool × List Held × List Held × List (Nat × Nat)
      × List SavableRow × List Nat × Bool × List Nat)
    × TraceState :=
  match s.action with
  | .sync => (("na", false, [], [], [], [], [], false, []), st)
  | .apply | .channel_cast =>
    let spell := spellRow s.spell
    let dur := if s.supp then none else some s.dur
    -- Victim 4 is the dead player; every other apply
    -- victim is alive (death steps are trace-terminal;
    -- the Rust DRT asserts the contract per apply).
    let alive := s.victim != VICTIM_DEAD
    match applyAura fixtureSpells auraChains st.holders s.victim
        s.caster alive spell dur (freshInputs spell) s.now auraGroups
        auraGroupRules with
    | none =>
      (("suppressed", false, st.holders, [], [], [], [], false, []), st)
    | some r =>
      let pairs := match r.verdict with
        | .displace ps => ps
        | .block _ ps => ps
        | _ => []
      -- The evicted pair joins last (it never coincides
      -- with a gate pair: gate pairs already left). A
      -- combined gate-plus-eviction step would want
      -- pre-order here; no trace produces one.
      let pairs := match r.evicted with
        | none => pairs
        | some q => pairs ++ [q]
      let removed := removedInOrder st.holders pairs
      ((verdictName r.verdict, r.landed, r.holders, removed, [], [],
        [], false, []), { st with holders := r.holders })
  | .fab =>
    let effs := s.fx.map (fun oe => oe.map (fun p =>
      { dummyState p.1 with miscValue := p.2 }))
    let base : Aura.Holder :=
      ⟨s.spell, s.caster, s.dur, s.maxdur, effs⟩
    -- Fabricated holders derive the limit stamp from the
    -- spell row (unknown rows fail open); no trace evicts
    -- through one, so this is model hygiene only.
    let (aff, sco) : Bool × Nat :=
      match lookupSpell fixtureSpells s.spell with
      | none => (true, 0)
      | some row =>
        let passive := passiveOf row
        let aff :=
          needSlot row s.victim s.caster false passive effs
        let sco := if !aff then 0
          else if s.pos then
            buffScore (s.maxdur == -1
              || (passive && row.spellVisual = 0))
              (s.caster == s.victim) false
          else debuffScore row (chainFirst auraChains s.spell)
            false
        (aff, sco)
    let h : Held :=
      ⟨base, s.slot, s.pos, s.can, s.stack, aff, sco, s.now⟩
    let holders := st.holders ++ [h]
    ((("na", false, holders, [], [], [], [], false, [])),
      { st with holders := holders })
  | .remove_at =>
    let r := removeAtMode st.holders s.index s.mode onEventOf
    let store := applyFades st.store s.now r.conversions
    ((("na", false, r.survivors, r.removed, r.conversions, [], [],
      false, [])),
      ⟨r.survivors, store⟩)
  | .remove_spell =>
    let r := removeAllBySpell st.holders s.spell onEventOf
    let store := applyFades st.store s.now r.conversions
    ((("na", false, r.survivors, r.removed, r.conversions, [], [],
      false, [])),
      ⟨r.survivors, store⟩)
  | .remove_all =>
    let r := removeAllHolders st.holders onEventOf
    let store := applyFades st.store s.now r.conversions
    ((("na", false, r.survivors, r.removed, r.conversions, [], [],
      false, [])),
      ⟨r.survivors, store⟩)
  | .remove_pair_twin =>
    let r := removeByCasterSpell st.holders s.spell s.caster onEventOf
    -- The cast.rs twin removes back-to-front: same survivors,
    -- reversed removal order (and fades in that order).
    let removed := r.removed.reverse
    let convs := eventConversions removed onEventOf
    let store := applyFades st.store s.now convs
    ((("na", false, r.survivors, removed, convs, [], [], false, [])),
      ⟨r.survivors, store⟩)
  | .cancel =>
    let r := cancelBySpell st.holders s.spell onEventOf
    let store := applyFades st.store s.now r.conversions
    ((("na", false, r.survivors, r.removed, r.conversions, [], [],
      false, [])),
      ⟨r.survivors, store⟩)
  | .dispel =>
    let resistedAt := fun i => (s.resisted[i]?).getD false
    let r := dispelByMask st.holders s.count s.misc s.friendly
      dispelOf resistedAt stackCapOf onEventOf
    let store := applyFades st.store s.now r.conversions
    ((("na", false, r.survivors, r.removed, r.conversions, [], [],
      false, [])),
      ⟨r.survivors, store⟩)
  | .interrupt_strip =>
    let r := removeWithInterruptFlags st.holders s.flags s.except
      interruptFlagsOf onEventOf
    let store := applyFades st.store s.now r.conversions
    ((("na", false, r.survivors, r.removed, r.conversions, [], [],
      false, [])),
      ⟨r.survivors, store⟩)
  | .causing_aura =>
    let r := removeSpellsCausingAura st.holders s.kind onEventOf
    let store := applyFades st.store s.now r.conversions
    ((("na", false, r.survivors, r.removed, r.conversions, [], [],
      false, [])),
      ⟨r.survivors, store⟩)
  | .set_stack =>
    let holders := setStackAmount st.holders s.spell s.stack
    ((("na", false, holders, [], [], [], [], false, [])),
      { st with holders := holders })
  | .save =>
    let rows := savableRows fixtureSpells s.victim st.holders
    ((("na", false, st.holders, [], [], rows, [], false, []), st))
  | .chain_cmp =>
    let cmp := chainRankCompare fixtureSpells auraChains st.holders
      (spellRow s.spell)
    ((("na", false, st.holders, [], [], [], [], cmp.1, cmp.2), st))
  | .seed_hold =>
    let store := addCooldowns st.store s.now s.caster
      (isPlayerUnit s.caster) (seedInfo s.spell) noMods none
    ((("na", false, st.holders, [], [], [], [], false, [])),
      { st with store := store })
  | .expire_tick =>
    let ustep := Aura.updateUnitAuras s.victim true
      (st.holders.map Held.base) s.diff
    let sweep := sweepRemove st.holders ustep.removalOrder .expire
      onEventOf
    let surv := rebase sweep.survivors ustep.holders
    let removed := sweep.removed.map (fun h =>
      { h with base := { h.base with durationMs :=
        (AzerothSpec.Timer.gatedTickInt h.base.durationMs
          s.diff).1 } })
    let r : Removal :=
      { mode := .expire, survivors := surv, removed := removed,
        conversions := eventConversions removed onEventOf }
    let store := applyFades st.store s.now r.conversions
    ((("na", false, r.survivors, r.removed, r.conversions, [], [],
      false, [])),
      ⟨r.survivors, store⟩)
  | .death =>
    let r := removeAllHolders st.holders onEventOf
    let store := applyFades st.store s.now r.conversions
    ((("na", false, r.survivors, r.removed, r.conversions, [], [],
      false, [])),
      ⟨r.survivors, store⟩)
  | .mod_on | .mod_off =>
    ((("na", false, st.holders, [], [], [], [], false, []), st))

def stepLine (t : TraceDef) (idx : Nat) (st : TraceState)
    (s : StepDef) :
    (String × String × String) × TraceState :=
  let (out, st') := runStep st s
  let (verdict, landed, holders, removed, convs, rows, _, higher,
    lowers) := out
  let inj := jObj
    ([ ("trace", jStr t.name), ("step", toString idx)
     , ("victim", toString s.victim)
     , ("action", jStr (actionName s.action))
     , ("caster", toString s.caster), ("spell", toString s.spell)
     , ("dur", toString s.dur), ("maxdur", toString s.maxdur)
     , ("supp", jBool s.supp)
     , ("slot", toString s.slot), ("pos", jBool s.pos)
     , ("can", jBool s.can), ("stack", toString s.stack)
     , ("fx", jArr (pad3 (s.fx.map jFxSlot)))
     , ("index", toString s.index)
     , ("mode", jStr (modeName s.mode))
     , ("misc", toString s.misc), ("count", toString s.count)
     , ("friendly", jBool s.friendly)
     , ("resisted", jArr (s.resisted.map jBool))
     , ("flags", toString s.flags), ("except", toString s.except)
     , ("kind", toString s.kind), ("diff", toString s.diff)
     , ("now", toString s.now)
     , ("moddur", toString s.moddur)
     , ("modop", toString s.modop), ("modamt", toString s.modamt)
     , ("modflat", jBool s.modflat) ]
      ++ (match s.action with
        | .sync =>
          [ ("spells", jArr (fixtureSpells.map jSpell))
          , ("chains", jArr (auraChains.map jChain))
          , ("groups",
              jArr (auraGroups.map (fun g => jGroup g auraGroupRules))) ]
        | _ => []))
  let outj := jObj
    [ ("verdict", jStr verdict), ("landed", jBool landed)
    , ("holders", jArr (holders.map jHeld))
    , ("removed", jArr (removed.map jHeld))
    , ("conversions", jArr (convs.map jConv))
    , ("save", jArr (rows.map jRow))
    , ("store", jArr (st'.store.map jStoreRow))
    , ("chain", jObj [("higher", jBool higher),
        ("lowers", jArr (lowers.map toString))]) ]
  (("aura_stack_step", inj, outj), st')

def stackLines : Nat → List TraceDef → List (String × String × String)
  | _, [] => []
  | _, t :: rest =>
      let (_, lines, _) := t.steps.foldl
        (fun (acc : Nat × List (String × String × String) × TraceState) s =>
          let (idx, ls, st) := acc
          let (line, st') := stepLine t idx st s
          (idx + 1, ls ++ [line], st'))
        (0, [], initState)
      lines ++ stackLines 0 rest

/-- The golden trace JSONL lines, IDs assigned sequentially from 0. -/
def auraStackGoldenLines : List String := withIds 0 (stackLines 0 traces)

end AzerothSpec.AuraStackGen
