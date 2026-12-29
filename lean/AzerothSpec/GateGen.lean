/-
Golden-TRACE generator over the cast-gating model (slice JEF-403).

`lake exe oracle gate` prints one JSON object per line (JSONL) to stdout.
Each line pins one scripted cast attempt to the model's verdict:

  {"id":0,"fn":"gate_step",
   "in":{"trace":"dead","step":0,"now":0,...},
   "lean":{"gate":"deny:19"}}

Schema notes (the Rust DRT in
`vmangos-rs/crates/mangos-map/src/gate_trace_tests.rs` parses exactly
this shape; keep the two in sync):

* `"fn"` is always `gate_step`.
* `"in"` carries the step inputs: `trace` (scenario name), `step`
  (0-based index within the trace), `now` (scripted `Map.now_ms`),
  `req` (requested spell: `{"id":S,"row":{...}}` with the full
  `SpellInfo` echo; `id = 0` with the zero row means no requested
  row, the P-GAT-1 unknown arm), `caster` (casting body:
  `{"idx":I,"row":{...}}` with the full `CasterInfo` echo),
  `target` (request target: `{"kind":"self"|"unit"|"dest"|"corpse"|
  "item","unit":V,"x":X,"y":Y,"z":Z} — `unit` is the victim body
  index for `unit`, coords carry the `Dest` point), `victim` (full
  `UnitTargetInfo` echo for the target body), `opts` (full
  `CastOptions` echo), `store` (input cooldown rows as an array of
  `{"caster","key","expiry","item","perm","cat","spell"}` — caster is
  the body index, mapped to the guid on both sides), `ctx` (full
  `GateContext` echo: `spellTable` as the id list shared with the
  fixture, `lookrows` as full `SpellInfo` echoes for the rows the
  step's lookups can touch — downrank chain members plus the
  triggered-by master row — and every other field echoed), and
  `stance` (Rust-side arrangement: `{"co":"0"|"pi","v":[X,Y,Z,"o"]|
  null,"dest":[X,Y,Z]|null,"corpse":[X,Y,Z]|null,"pet":[X,Y,Z]|null}`
  — integer coords with orientations on the x axis only; the
  caster always stands at (0,0,10) and the wall spot (20,0,10)
  is an ordinary stance point).
* Guids are SYMBOLIC on both sides of this file (`Nat`): 11/12 are
  the players, 21..26 the creatures, 51 the corpse, 91/92 the
  unknown-caster/unknown-victim stand-ins. The Rust test maps each
  symbol to its fixture guid before installing and maps back when
  cross-checking, so only equality (never the value) drives a
  verdict. `Option` guids use 0 for none; `formFlags1` and
  `scriptVerdict` echo as `Int` with -1 for none.
* `"lean"` carries the verdict only: `gate` is `allow` (the model
  says `started`), `deny:NN` (the model says `failed NN`, rendered
  from the model's own output so a wrong code fails loudly), or
  `unknown` (the model says `unknownSpell`). Execution is OUT of
  this seam, so no post-state travels: every step is installed fresh
  on the Rust side from its `in` block.
* Every value is an integer, bool, string, or array/object over the
  same safe alphabet as `AzerothSpec.Gen` (no escaping needed, no
  floats, no nulls).

Branch intent: the traces below step every prepare-chain gate with
its fail codes, every target arm with both polarities, and the
boundary pairs the model pins exactly (GCD/cooldown expiry-1
DENIED / expiry ALLOWED through the full pipeline, reactive
deadline strictness, the 19%/20% health split, skill-requirement
splits, power cost-1 fail / cost pass, the downrank level+10 walk).
Each named EXC-GAT-* divergence (see `agent-docs/spec-mapping.md`) has at
least one pinning step asserting the modeled Rust side; the Rust
test records a hit per EXC and fails on an empty list.
Deliberately NOT stepped here (no callable arrangement; see the
DRT cells): the live orange-roll draw (RNG input — only the
roll-skipped and pre-roll arms step), the EXC-GAT-27 charm
fallback (no Rust runtime to arrange), and the GCD-missing-unit
read (unreachable past the dead gate — theorems only).
-/

import AzerothSpec.Gate
import AzerothSpec.Cooldown
import AzerothSpec.Gen

namespace AzerothSpec.GateGen

open AzerothSpec.Gate
open AzerothSpec.Cooldown
open AzerothSpec.Gen

/-! ## Symbolic bodies -/

/-- Player caster. -/
def symP1 : Nat := 11
/-- Player victim. -/
def symP2 : Nat := 12
/-- Humanoid creature. -/
def symHum : Nat := 21
/-- Beast creature (also the creature caster). -/
def symBeast : Nat := 22
/-- Undead creature. -/
def symUnd : Nat := 23
/-- Critter creature. -/
def symCrit : Nat := 24
/-- Immune-mask creature. -/
def symImm : Nat := 25
/-- Shredder-entry creature (AV pet body). -/
def symShred : Nat := 26
/-- Pockets-beast creature (pickpocket loot id 5). -/
def symPockets : Nat := 28
/-- Corpse object. -/
def symCorpse : Nat := 51
/-- Unknown caster stand-in. -/
def symUnknownCaster : Nat := 91
/-- Unknown victim stand-in. -/
def symUnknownVictim : Nat := 92

/-- Body index to symbolic guid (victim slot 0 = self, resolved
by the test to the casting body; 9 = unknown stand-in). -/
def symOfVictimIdx : Nat → Nat
  | 0 => symP1
  | 1 => symP2
  | 2 => symHum
  | 3 => symBeast
  | 4 => symUnd
  | 5 => symCrit
  | 6 => symImm
  | 7 => symShred
  | 8 => symPockets
  | _ => symUnknownVictim

/-- Caster index to symbolic guid (0 = player, 1 = beast
creature, else the unknown stand-in). -/
def symOfCasterIdx : Nat → Nat
  | 0 => symP1
  | 1 => symBeast
  | _ => symUnknownCaster

/-- Category store key (`categoryKeyTag`). -/
def catKey (c : Nat) : Nat := 0x8000_0000 + c

/-! ## Spell table (shared with the Rust fixture by id) -/

/-- All-quiet probe: no effects, no cost, no flags. `isPositive`
is true (vacuous: every zero slot is skipped by
`is_positive_spell`). -/
def gQuiet : SpellInfo :=
  { id := 91001, category := 0, attributes := 0
    attributesEx := 0, attributesEx2 := 0, attributesEx3 := 0
    custom := 0, preventionType := 0, stances := 0
    stancesNot := 0, targets := 0, targetAuraState := 0, powerType := 0
    manaCost := 0, manaCostPerLevel := 0, baseLevel := 0
    manaCostPercentage := 0, rangeIndex := 77
    targetCreatureType := 0, recoveryTime := 0
    categoryRecoveryTime := 0, startRecoveryCategory := 0
    startRecoveryTime := 0, spellLevel := 0, talentCost := 0
    rangeMinPositive := false, isPositive := true
    effects := [], reagents := [], totems := [] }

/-- Silence-prevention probe. -/
def gPrevSilence : SpellInfo := { gQuiet with id := 91002, preventionType := 1 }

/-- Pacify-prevention probe. -/
def gPrevPacify : SpellInfo := { gQuiet with id := 91003, preventionType := 2 }

/-- One effect-slot shorthand. -/
def fx (effect a b : Nat) (pos : Bool) : EffectInfo :=
  { effect := effect, implicitTargetA := a
    implicitTargetB := b, positive := pos }

/-- Explicit-enemy mode probe (A=6 reads non-positive). -/
def gEnemy : SpellInfo :=
  { gQuiet with id := 91004, isPositive := false, effects := [fx 2 6 0 false] }

/-- Explicit-friend mode probe. -/
def gFriend : SpellInfo :=
  { gQuiet with id := 91005, effects := [fx 2 21 0 true] }

/-- Explicit-unit mode probe. -/
def gUnit25 : SpellInfo :=
  { gQuiet with id := 91006, effects := [fx 2 25 0 true] }

/-- Chain-heal mode probe. -/
def gChain45 : SpellInfo :=
  { gQuiet with id := 91007, effects := [fx 2 45 0 true] }

/-- Raid mode probe. -/
def gRaid57 : SpellInfo :=
  { gQuiet with id := 91008, effects := [fx 2 57 0 true] }

/-- Raid-and-class mode probe. -/
def gRaid61 : SpellInfo :=
  { gQuiet with id := 91009, effects := [fx 2 61 0 true] }

/-- Script-near-caster unit mode probe (38). -/
def gMode38 : SpellInfo :=
  { gQuiet with id := 91010, effects := [fx 2 38 0 true] }

/-- Caster-target-position mode probe (53, non-positive). -/
def gMode53 : SpellInfo :=
  { gQuiet with id := 91011, isPositive := false, effects := [fx 2 53 0 false] }

/-- Location-script-near-caster mode probe (46). -/
def gMode46 : SpellInfo :=
  { gQuiet with id := 91012, effects := [fx 2 46 0 true] }

/-- Gameobject-script-near-caster mode probe (40). -/
def gMode40 : SpellInfo :=
  { gQuiet with id := 91013, effects := [fx 2 40 0 true] }

/-- Destination mode probe (16, non-positive). -/
def gDest16 : SpellInfo :=
  { gQuiet with id := 91014, isPositive := false, effects := [fx 2 16 0 false] }

/-- Destination script-AoE mode probe (8). -/
def gDest8 : SpellInfo :=
  { gQuiet with id := 91015, effects := [fx 2 8 0 true] }

/-- Unlisted mode probe (99 → `failedUnknown`). -/
def gMode99 : SpellInfo :=
  { gQuiet with id := 91016, effects := [fx 2 99 0 true] }

/-- Mode-0 probe (behaves caster-targeted). -/
def gMode0 : SpellInfo :=
  { gQuiet with id := 91017, effects := [fx 2 0 0 true] }

/-- EXC-GAT-34 probe (CLOSED: per-effect dispatch): caster-mode
effect 0 plus a unit-mode effect 1 (non-positive overall).
A non-caster unit target routes to the explicit-unit arm;
a friendly victim denies `BAD_TARGETS`, a hostile in-range
one allows. -/
def gCollapse : SpellInfo :=
  { gQuiet with id := 91018, isPositive := false, effects := [fx 2 1 0 true, fx 2 6 0 false] }

/-- First-nonzero-mode probe: zero effect 0, unit-mode
effect 1 (non-positive overall). -/
def gFirstNZ : SpellInfo :=
  { gQuiet with id := 91019, isPositive := false, effects := [fx 0 0 0 true, fx 2 6 0 false] }

/-- Flat-cost probe (100 mana, level 50: unranked-keep
proof, never the fast case at low victim levels). -/
def gCostly : SpellInfo :=
  { gQuiet with id := 91020, manaCost := 100, spellLevel := 50 }

/-- Use-all-mana probe. -/
def gUseAll : SpellInfo :=
  { gQuiet with id := 91021, attributesEx := attrExUseAllMana }

/-- Use-all-health probe. -/
def gUseAllHlth : SpellInfo :=
  { gQuiet with id := 91022, attributesEx := attrExUseAllMana, powerType := AzerothSpec.Cast.powerHealth }

/-- Mana-percent probe (50% of create mana). -/
def gPctMana : SpellInfo :=
  { gQuiet with id := 91023, manaCostPercentage := 50 }

/-- Health-percent probe (50% of create health). -/
def gPctHlth : SpellInfo :=
  { gQuiet with id := 91024, manaCostPercentage := 50, powerType := AzerothSpec.Cast.powerHealth }

/-- Rage-percent probe (50% of max power). -/
def gPctRage : SpellInfo :=
  { gQuiet with id := 91025, manaCostPercentage := 50, powerType := 1 }

/-- Per-level probe: flat 50 + 10 × (-3) = 20 (EXC-GAT-14
rank-0 form). -/
def gPerLevel : SpellInfo :=
  { gQuiet with id := 91026, manaCost := 50, manaCostPerLevel := 10, baseLevel := 3 }

/-- Negative-flat probe: 10 + 10 × (-3) floors at 0. -/
def gNegFlat : SpellInfo :=
  { gQuiet with id := 91027, manaCost := 10, manaCostPerLevel := 10, baseLevel := 3 }

/-- Unknown-power probe (pool reads 0). -/
def gUnknownPow : SpellInfo :=
  { gQuiet with id := 91028, powerType := 99, manaCost := 10 }

/-- Health-pool cost probe (30). -/
def gHealthCost : SpellInfo :=
  { gQuiet with id := 91029, manaCost := 30, powerType := AzerothSpec.Cast.powerHealth }

/-- Reagent probe (2 × item 91601). -/
def gReagent : SpellInfo :=
  { gQuiet with id := 91030, reagents := [(91601, 2)] }

/-- Totem probe (item 91602). -/
def gTotem : SpellInfo :=
  { gQuiet with id := 91031, totems := [91602] }

/-- Triggered-by master with a stocked slot 0 (triggered
casts ignore their own reagents). -/
def gMasterFull : SpellInfo :=
  { gQuiet with id := 91032, reagents := [(91601, 1)] }

/-- Triggered-by master with an empty slot 0 (triggered
casts pay their own). All-zero reagents. -/
def gMasterEmpty : SpellInfo :=
  { gQuiet with id := 91033, reagents := [(0, 0)] }

/-- Finisher probe (combo bit, explicit-enemy effect 0). -/
def gFinisher : SpellInfo :=
  { gQuiet with id := 91034, attributesEx := 0x0010_0000, isPositive := false, effects := [fx 2 6 0 false] }

/-- Finisher on the party mode (35: combo gate runs, mode
dispatch starts). -/
def gFinisher35 : SpellInfo :=
  { gQuiet with id := 91035, attributesEx := 0x0010_0000, effects := [fx 2 35 0 true] }

/-- Aura-state-20 probe. -/
def gAura20 : SpellInfo :=
  { gQuiet with id := 91036, targetAuraState := auraStateHealthless20 }

/-- Behind-only probe, exact ex shape, on the enemy mode
(proves behind-before-targets against the target arms). -/
def gBehindEx : SpellInfo :=
  { gQuiet with id := 91037, attributesEx := attrExBehindBit, attributesEx2 := attrEx2BehindExact, isPositive := false, effects := [fx 2 6 0 false] }

/-- Behind-only probe, custom-flag shape. -/
def gBehindCus : SpellInfo :=
  { gQuiet with id := 91038, custom := customBehindTarget }

/-- Near-behind probe: exact ex2 value WITHOUT the ex bit
(not from-behind-only). -/
def gBehindOff : SpellInfo :=
  { gQuiet with id := 91039, attributesEx2 := attrEx2BehindExact }

/-- Faces-caster probe: exact attributes on the mode-38
shape (38 rides explicit-unit but skips the combo gate the
0x100000 bit would otherwise arm). -/
def gFaceAttr : SpellInfo :=
  { gQuiet with id := 91040, attributes := facesCasterAttributes, effects := [fx 2 38 0 true] }

/-- Curse of Doom shape (real id 603, widened mask). -/
def gDoom : SpellInfo :=
  { gQuiet with id := 603, isPositive := false, effects := [fx 2 6 0 false] }

/-- Dismiss Pet shape (real id 2641, cleared mask). -/
def gDismiss : SpellInfo :=
  { gQuiet with id := 2641, isPositive := false, effects := [fx 2 6 0 false] }

/-- Taming Lesson shape (real id 23356, cleared mask). -/
def gTame : SpellInfo :=
  { gQuiet with id := 23356, isPositive := false, effects := [fx 2 6 0 false] }

/-- Beast-only mask probe (type 1 → mask 1). -/
def gTypeBeast : SpellInfo :=
  { gQuiet with id := 91041, targetCreatureType := 1, isPositive := false, effects := [fx 2 6 0 false] }

/-- Positive probe (custom-positive). Fixture contract: the
Rust row carries school 1, mechanic 1 (the Lean row has no
school/mechanic fields; the immunity votes travel as
extraction inputs and the test cross-checks them live, which
pins the fixture school/mechanic on every vector). -/
def gPositive : SpellInfo :=
  { gQuiet with id := 91042, custom := 0x004, effects := [fx 2 6 0 true] }

/-- Non-positive probe. Fixture contract: school 1,
mechanic 1 (votes read true on the mask body, but the arm
skips non-positive spells). -/
def gNonPos : SpellInfo :=
  { gQuiet with id := 91043, isPositive := false, effects := [fx 2 6 0 false] }

/-- Positive probe with zero school/mechanic (votes read
false even on the mask body). -/
def gPosS0M0 : SpellInfo :=
  { gQuiet with id := 91044, custom := 0x004, effects := [fx 2 6 0 true] }

/-- Positive probe with the NO_IMMUNITIES bit (votes read
false everywhere). Fixture contract: school 1, mechanic 1. -/
def gNoImm : SpellInfo :=
  { gQuiet with id := 91045, custom := 0x004, attributes := 0x2000_0000, effects := [fx 2 6 0 true] }

/-- Bounce-chain rank 1 probe (positive aura, enemy
mode, level 50: ranked-but-unshaped keep proof — target 6
is not rank-shaped). -/
def gBounce : SpellInfo :=
  { gQuiet with id := 91046, custom := 0x004, spellLevel := 50, effects := [fx 6 6 0 true] }

/-- Bounce-chain rank 2 probe (the held higher rank). -/
def gBounceHi : SpellInfo :=
  { gQuiet with id := 91047, custom := 0x004, effects := [fx 6 6 0 true] }

/-- Downrank chain rank 1 (rank-shaped, level 10, cost 10). -/
def gRank1 : SpellInfo :=
  { gQuiet with id := 91048, custom := 0x004, spellLevel := 10, manaCost := 10, effects := [fx 6 21 0 true] }

/-- Downrank chain rank 2 (level 20, cost 50). -/
def gRank2 : SpellInfo :=
  { gQuiet with id := 91049, custom := 0x004, spellLevel := 20, manaCost := 50, effects := [fx 6 21 0 true] }

/-- Downrank chain rank 3 (level 30, cost 100). -/
def gRank3 : SpellInfo :=
  { gQuiet with id := 91050, custom := 0x004, spellLevel := 30, manaCost := 100, effects := [fx 6 21 0 true] }

/-- Passive high-level probe (passive keeps, no LOWLEVEL). -/
def gPassive99 : SpellInfo :=
  { gQuiet with id := 91051, attributes := attrPassiveBit, spellLevel := 99, manaCost := 10 }

/-- Allow-low-level-bit probe (keeps, no LOWLEVEL). -/
def gAllowBit : SpellInfo :=
  { gQuiet with id := 91052, attributesEx2 := attrEx2AllowLowLevelBuff, spellLevel := 99, manaCost := 10 }

/-- Stances probe (form 2 passes). -/
def gStances : SpellInfo :=
  { gQuiet with id := 91053, stances := 0x2 }

/-- StancesNot probe (form 2 fails 61). -/
def gStancesNot : SpellInfo :=
  { gQuiet with id := 91054, stancesNot := 0x2 }

/-- Not-shapeshift-attribute probe. -/
def gNoShift : SpellInfo :=
  { gQuiet with id := 91055, attributes := attrNotShapeshift }

/-- Stances probe with the allow-while-unshifted ex2 bit. -/
def gStanceEx2 : SpellInfo :=
  { gQuiet with id := 91056, stances := 0x2, attributesEx2 := attrEx2AllowWhileNotShapeshifted }

/-- Talent-learn probe (stance bypass via talent cost;
fixture installs `talent_spell_pos[91057] = rank 0`). -/
def gTalent : SpellInfo :=
  { gQuiet with id := 91057, talentCost := 1, stances := 0x2, effects := [fx 36 1 0 true] }

/-- GCD-shape probe (1500 ms, category 1). -/
def gGCD : SpellInfo :=
  { gQuiet with id := 91058, startRecoveryTime := 1500, startRecoveryCategory := 1 }

/-- Spell-cooldown-shape probe (8000 ms). -/
def gCD : SpellInfo :=
  { gQuiet with id := 91059, recoveryTime := 8000 }

/-- Category-shape probe (38 / 10000 ms). -/
def gCat : SpellInfo :=
  { gQuiet with id := 91060, category := 38, categoryRecoveryTime := 10000 }

/-- Cooldown-on-event probe (EXC-GATE-7 CLOSED by
JEF-559: on-event denies carry 23). -/
def gOnEvent : SpellInfo :=
  { gQuiet with id := 91061, attributes := 0x0200_0000, startRecoveryTime := 1500, startRecoveryCategory := 1 }

/-- Item-cooldown probe (5 / 5000 / 9000). -/
def gItemCD : SpellInfo :=
  { gQuiet with id := 91062, category := 5, recoveryTime := 5000, categoryRecoveryTime := 9000 }

/-- Skinning probe. -/
def gSkin : SpellInfo :=
  { gQuiet with id := 91063, isPositive := false, effects := [fx 95 6 0 false] }

/-- Pickpocket probe. -/
def gPick : SpellInfo :=
  { gQuiet with id := 91064, isPositive := false, effects := [fx 71 6 0 false] }

/-- Insignia probe. -/
def gInsignia : SpellInfo :=
  { gQuiet with id := 91065, isPositive := false, effects := [fx 116 6 0 false] }

/-- Triple-loot probe (insignia wins dispatch). -/
def gLootAll : SpellInfo :=
  { gQuiet with id := 91066, isPositive := false, effects := [fx 116 6 0 false, fx 71 6 0 false, fx 95 6 0 false] }

/-- Resurrect probe on the explicit-unit shape (proves the
corpse arm against the generic arm). -/
def gRes : SpellInfo :=
  { gQuiet with id := 91067, effects := [fx 18 25 0 true] }

/-- Resurrect-new probe. -/
def gResNew : SpellInfo :=
  { gQuiet with id := 91068, isPositive := false, effects := [fx 113 6 0 false] }

/-- Pet-head probe on the enemy mode (pet pass falls
through to dispatch). -/
def gPet6 : SpellInfo :=
  { gQuiet with id := 91069, isPositive := false, effects := [fx 2 6 0 false, fx 2 5 0 true] }

/-- Pet-head probe on the pet mode (pass starts). -/
def gPet5 : SpellInfo :=
  { gQuiet with id := 91070, effects := [fx 2 5 0 true] }

/-- Holy-shock script probe (fixture `script_name`). -/
def gHolyShock : SpellInfo :=
  { gQuiet with id := 91071, isPositive := false, effects := [fx 2 6 0 false] }

/-- Conflagrate script probe. -/
def gConflag : SpellInfo :=
  { gQuiet with id := 91072, isPositive := false, effects := [fx 2 6 0 false] }

/-- Healthstone script probe (real id 5699: the rank table
matches on it). -/
def gHealthstone : SpellInfo :=
  { gQuiet with id := 5699, isPositive := false, effects := [fx 2 6 0 false] }

/-- Immolate faux-row (holder-only: the conflagrate scan
reads family 5 + flag 0x4 off the fixture row; never
requested, inert in the model table). -/
def gImmolateFaux : SpellInfo :=
  { gQuiet with id := 94001 }

/-- COST-mod faux-source (holder-only: family 8 like the
modded probe; never requested, inert in the model table). -/
def gModSrc : SpellInfo :=
  { gQuiet with id := 94002 }

/-- AV shredder probe, alliance (real id 21565). -/
def gShredA : SpellInfo :=
  { gQuiet with id := 21565, effects := [fx 2 1 0 true] }

/-- AV shredder probe, horde (real id 21544). -/
def gShredH : SpellInfo :=
  { gQuiet with id := 21544, effects := [fx 2 1 0 true] }

/-- Enemy probe on the combat range index. -/
def gEnemyCR : SpellInfo :=
  { gQuiet with id := 91074, rangeIndex := 2, isPositive := false, effects := [fx 2 6 0 false] }

/-- Face-target-custom probe (non-combat range). -/
def gFaceCus : SpellInfo :=
  { gQuiet with id := 91075, custom := customFaceTarget, isPositive := false, effects := [fx 2 6 0 false] }

/-- Next-swing probe on the combat range index. -/
def gSwing : SpellInfo :=
  { gQuiet with id := 91076, attributes := attrOnNextSwing, rangeIndex := 2, isPositive := false, effects := [fx 2 6 0 false] }

/-- Min-range probe (index 78: min 5, max 30). -/
def gMinRange : SpellInfo :=
  { gQuiet with id := 91077, rangeIndex := 78, rangeMinPositive := true, isPositive := false, effects := [fx 2 6 0 false] }

/-- Ignore-LOS probe. -/
def gIgnoreLOS : SpellInfo :=
  { gQuiet with id := 91078, attributesEx2 := attrEx2IgnoreLineOfSight, isPositive := false, effects := [fx 2 6 0 false] }

/-- High chain rank 1 (rank-shaped, level 40, cost 10). -/
def gRankH1 : SpellInfo :=
  { gQuiet with id := 91079, custom := 0x004, spellLevel := 40, manaCost := 10, effects := [fx 6 21 0 true] }

/-- High chain rank 2 (level 50, cost 50). -/
def gRankH2 : SpellInfo :=
  { gQuiet with id := 91080, custom := 0x004, spellLevel := 50, manaCost := 50, effects := [fx 6 21 0 true] }

/-- Stances probe for form 3 (mask 0x4). -/
def gStances4 : SpellInfo :=
  { gQuiet with id := 91081, stances := 0x4 }

/-- Passive reagent probe (passive skips the reagent arm). -/
def gPassiveReag : SpellInfo :=
  { gQuiet with id := 91082, attributes := attrPassiveBit, reagents := [(91601, 1)] }

/-- Allow-while-dead probe (dead-gate bypass, EXC-GAT-9
CLOSED by 406-GAT-9). Staged via request rows only, not the
installed table, so the `table` echo — and every existing
golden line — stays byte-identical. -/
def gAllowDead : SpellInfo :=
  { gQuiet with id := 91083, attributes := attrAllowCastWhileDead }

/-- Rowless script-near unit probe (38 without script rows). -/
def gMode38Rowless : SpellInfo :=
  { gQuiet with id := 91084, effects := [fx 2 38 0 true] }

/-- Rowless script-near-GO probe (40 without script rows). -/
def gMode40Rowless : SpellInfo :=
  { gQuiet with id := 91085, effects := [fx 2 40 0 true] }

/-- Spell table lookup (mirrors the fixture install). -/
def spellById : Nat → SpellInfo
  | 91001 => gQuiet
  | 91002 => gPrevSilence
  | 91003 => gPrevPacify
  | 91004 => gEnemy
  | 91005 => gFriend
  | 91006 => gUnit25
  | 91007 => gChain45
  | 91008 => gRaid57
  | 91009 => gRaid61
  | 91010 => gMode38
  | 91011 => gMode53
  | 91012 => gMode46
  | 91013 => gMode40
  | 91014 => gDest16
  | 91015 => gDest8
  | 91016 => gMode99
  | 91017 => gMode0
  | 91018 => gCollapse
  | 91019 => gFirstNZ
  | 91020 => gCostly
  | 91021 => gUseAll
  | 91022 => gUseAllHlth
  | 91023 => gPctMana
  | 91024 => gPctHlth
  | 91025 => gPctRage
  | 91026 => gPerLevel
  | 91027 => gNegFlat
  | 91028 => gUnknownPow
  | 91029 => gHealthCost
  | 91030 => gReagent
  | 91031 => gTotem
  | 91032 => gMasterFull
  | 91033 => gMasterEmpty
  | 91034 => gFinisher
  | 91035 => gFinisher35
  | 91036 => gAura20
  | 91037 => gBehindEx
  | 91038 => gBehindCus
  | 91039 => gBehindOff
  | 91040 => gFaceAttr
  | 603 => gDoom
  | 2641 => gDismiss
  | 23356 => gTame
  | 91041 => gTypeBeast
  | 91042 => gPositive
  | 91043 => gNonPos
  | 91044 => gPosS0M0
  | 91045 => gNoImm
  | 91046 => gBounce
  | 91047 => gBounceHi
  | 91048 => gRank1
  | 91049 => gRank2
  | 91050 => gRank3
  | 91051 => gPassive99
  | 91052 => gAllowBit
  | 91053 => gStances
  | 91054 => gStancesNot
  | 91055 => gNoShift
  | 91056 => gStanceEx2
  | 91057 => gTalent
  | 91058 => gGCD
  | 91059 => gCD
  | 91060 => gCat
  | 91061 => gOnEvent
  | 91062 => gItemCD
  | 91063 => gSkin
  | 91064 => gPick
  | 91065 => gInsignia
  | 91066 => gLootAll
  | 91067 => gRes
  | 91068 => gResNew
  | 91069 => gPet6
  | 91070 => gPet5
  | 91071 => gHolyShock
  | 91072 => gConflag
  | 5699 => gHealthstone
  | 94001 => gImmolateFaux
  | 94002 => gModSrc
  | 21565 => gShredA
  | 21544 => gShredH
  | 91074 => gEnemyCR
  | 91075 => gFaceCus
  | 91076 => gSwing
  | 91077 => gMinRange
  | 91078 => gIgnoreLOS
  | 91079 => gRankH1
  | 91080 => gRankH2
  | 91081 => gStances4
  | 91082 => gPassiveReag
  | 91083 => gAllowDead
  | 91084 => gMode38Rowless
  | 91085 => gMode40Rowless
  | _ => gQuiet

/-- Installed table ids (echoed per step; the test asserts
set equality with its fixture). -/
def tableIds : List Nat :=
  [91001, 91002, 91003, 91004, 91005, 91006, 91007, 91008,
   91009, 91010, 91011, 91012, 91013, 91014, 91015, 91016,
   91017, 91018, 91019, 91020, 91021, 91022, 91023, 91024,
   91025, 91026, 91027, 91028, 91029, 91030, 91031, 91032,
   91033, 91034, 91035, 91036, 91037, 91038, 91039, 91040,
   603, 2641, 23356, 91041, 91042, 91043, 91044, 91045,
   91046, 91047, 91048, 91049, 91050, 91051, 91052, 91053,
   91054, 91055, 91056, 91057, 91058, 91059, 91060, 91061,
   91062, 91063, 91064, 91065, 91066, 91067, 91068, 91069,
   91070, 91071, 91072, 5699, 21565, 21544, 91074, 91075,
   91076, 91077, 91078, 91079, 91080, 94001, 94002,
   91081, 91082, 91084, 91085]

/-- Full installed table (the `GateContext.spellTable` on
every step, as the real stores hold every row). -/
def fullSpellTable : List SpellInfo := tableIds.map spellById

/-- Chain table (bounce pair + downrank chains). -/
def chainTable : List (Nat × ChainNode) :=
  [ (91046, ⟨0, 91046, 1, 0⟩)
  , (91047, ⟨91046, 91046, 2, 0⟩)
  , (91048, ⟨0, 91048, 1, 0⟩)
  , (91049, ⟨91048, 91048, 2, 0⟩)
  , (91050, ⟨91049, 91048, 3, 0⟩)
  , (91079, ⟨0, 91079, 1, 0⟩)
  , (91080, ⟨91079, 91079, 2, 0⟩)
  , (91051, ⟨0, 91051, 1, 0⟩)
  , (91052, ⟨0, 91052, 1, 0⟩) ]

/-- Chain members of one id (echoed as lookup rows on
downrank steps). -/
def chainMembers : Nat → List Nat
  | 91048 => [91048, 91049, 91050]
  | 91049 => [91048, 91049, 91050]
  | 91050 => [91048, 91049, 91050]
  | 91079 => [91079, 91080]
  | 91080 => [91079, 91080]
  | 91051 => [91051]
  | 91052 => [91052]
  | _ => []

/-! ## Cast-item rows (shared with the fixture by entry) -/

/-- Item 91603 carries a CD row for `gItemCD`; 91604 is a
rowless cast item (power/known skips without a pick). -/
def itemRows : Nat → List ItemSpellRow
  | 91603 => [⟨91062, 3000, 6, 12000⟩]
  | _ => []

/-! ## Base records (every gate passes) -/

/-- Quiet caster: alive player P1, taught, free slot, no
GCD, full pools, non-warrior, stocked reagents. -/
def baseCaster : CasterInfo where
  guid := symP1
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
  classId := 8
  comboTarget := symP2
  reactiveVictim := none
  reactiveDeadline := 0
  itemCounts := [(91601, 10), (91602, 1)]

/-- Quiet victim: positioned living creature in arc, in
LOS, faced, in range. -/
def baseVictim : UnitTargetInfo where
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

/-- Quiet options: plain non-triggered player cast. -/
def baseOpts : CastOptions where
  triggered := false
  triggeredByAura := false
  skipKnown := false
  castItemEntry := none
  castItemRows := []
  triggeredByAuraSpell := 0
  triggeredBySpell := 0

/-- Quiet context: full tables, no pet/corpse/script/BG,
skinning loot-ready, pickpocket pockets. -/
def baseCtx : GateContext where
  spellTable := fullSpellTable
  chainTable := chainTable
  pet := none
  petAlive := false
  petLosClear := true
  corpseExists := false
  corpseLosClear := true
  corpseRangePositive := true
  corpseDistExceeds := false
  destDistExceeds := false
  destLosClear := true
  destCoordsSet := true
  destDistBelowMin := false
  scriptRowsEmpty := true
  skinVictimIsCreature := true
  skinIsSkinnableBy := true
  skinningSkill := 300
  maxSkill := 300
  skinSkinned := false
  skinLooted := true
  skinTryAgainRoll := 0
  skinDistExceeds := false
  pickCreatureExists := true
  pickVictimPlayerOwnedPet := false
  pickLootId := 0
  pickCreatureType := 7
  scriptVerdict := none
  inAlteracBG := false
  avOwners := []
  avOwnerPetEntries := []

/-! ## Steps, stances, holders -/

/-- One aura holder to install (spell id, holder caster
symbol, one effect shape). The test builds the holder from
this spec; votes derived from holders are cross-checked
live. -/
structure HolderSpec where
  spell : Nat
  casterSym : Nat
  auraType : Nat
  amount : Int
  misc : Int
deriving DecidableEq

/-- Rust-side arrangement: caster orientation plus the
points for the target body, destination, corpse, and pet.
Integer coords; orientations face +x (`false`) or -x
(`true`). `victim = none` leaves the target body parked
(self and non-unit targets). -/
structure Stance where
  casterO : Bool
  victim : Option (Int × Int × Int × Bool)
  dest : Option (Int × Int × Int)
  corpse : Option (Int × Int × Int)
  pet : Option (Int × Int × Int)
deriving DecidableEq

/-- Quiet stance: caster faces +x, target body at (5,0,10)
facing the caster, nothing else placed. -/
def baseStance : Stance where
  casterO := false
  victim := some (5, 0, 10, true)
  dest := none
  corpse := none
  pet := none

/-- One scripted cast attempt: the full model input plus
the Rust-side arrangement and holder installs. `reqId = 0`
means no requested row (P-GAT-1). `targetKind`: 0 self, 1
unit, 2 dest, 3 corpse, 4 item. `victimIdx`: 0 self (the
casting body), 1 P2, 2..7 creatures, 9 unknown. -/
structure StepDef where
  now : Nat
  casterIdx : Nat
  caster : CasterInfo
  reqId : Nat
  targetKind : Nat
  victimIdx : Nat
  victim : UnitTargetInfo
  opts : CastOptions
  store : Store
  ctx : GateContext
  stance : Stance
  holdersCaster : List HolderSpec
  holdersVictim : List HolderSpec
deriving DecidableEq

/-- The quiet step: P1 casts `gQuiet` at P2, everything
passes, verdict `allow`. -/
def quietStep : StepDef where
  now := 0
  casterIdx := 0
  caster := baseCaster
  reqId := 91001
  targetKind := 1
  victimIdx := 1
  victim := { baseVictim with isPlayer := true, isCreatureRecord := false }
  opts := baseOpts
  store := []
  ctx := baseCtx
  stance := baseStance
  holdersCaster := []
  holdersVictim := []

/-- P1-consistent victim block for self-target steps (the
victim body IS the caster; shared fields agree). -/
def selfVictim : UnitTargetInfo where
  positioned := true
  alive := true
  isPlayer := true
  isCreatureRecord := false
  level := 60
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

/-- Quiet self step (gQuiet at self). -/
def quietSelfStep : StepDef where
  now := 0
  casterIdx := 0
  caster := baseCaster
  reqId := 91001
  targetKind := 0
  victimIdx := 0
  victim := selfVictim
  opts := baseOpts
  store := []
  ctx := baseCtx
  stance := { baseStance with victim := none }
  holdersCaster := []
  holdersVictim := []

/-- Target-kind tag names. -/
def kindName : Nat → String
  | 0 => "self"
  | 1 => "unit"
  | 2 => "dest"
  | 3 => "corpse"
  | _ => "item"

/-- Build the model target from a step (Rat coords from
the integer stance point; the item guid is a dummy — the
chain reads only the variant). -/
def stepTarget (s : StepDef) : CastTarget :=
  match s.targetKind with
  | 0 => .selfCast
  | 1 =>
      let g := if s.victimIdx == 0 then s.caster.guid
        else symOfVictimIdx s.victimIdx
      .unit g
  | 2 =>
      let (x, y, z) := s.stance.dest.getD (0, 0, 0)
      .dest (x : Rat) (y : Rat) (z : Rat)
  | 3 => .corpse symCorpse
  | _ => .item 7701

/-- Requested row (`none` for id 0). -/
def stepRequested (s : StepDef) : Option SpellInfo :=
  if s.reqId == 0 then none else some (spellById s.reqId)

/-! ## JSONL rendering -/

def jNatList (xs : List Nat) : String :=
  "[" ++ joinWith "," (xs.map toString) ++ "]"

def jIntList (xs : List Int) : String :=
  "[" ++ joinWith "," (xs.map toString) ++ "]"

def jEffect (e : EffectInfo) : String :=
  jObj [("e", toString e.effect),
    ("a", toString e.implicitTargetA),
    ("b", toString e.implicitTargetB),
    ("pos", jBool e.positive)]

def jReagent (p : Int × Nat) : String :=
  jObj [("id", toString p.1), ("count", toString p.2)]

def jSpellInfo (s : SpellInfo) : String :=
  jObj [("id", toString s.id),
    ("cat", toString s.category),
    ("attr", toString s.attributes),
    ("ex", toString s.attributesEx),
    ("ex2", toString s.attributesEx2),
    ("ex3", toString s.attributesEx3),
    ("custom", toString s.custom),
    ("prev", toString s.preventionType),
    ("stances", toString s.stances),
    ("stancesNot", toString s.stancesNot),
    ("aurastate", toString s.targetAuraState),
    ("pow", toString s.powerType),
    ("cost", toString s.manaCost),
    ("perlvl", toString s.manaCostPerLevel),
    ("base", toString s.baseLevel),
    ("pct", toString s.manaCostPercentage),
    ("range", toString s.rangeIndex),
    ("ctype", toString s.targetCreatureType),
    ("rec", toString s.recoveryTime),
    ("catrec", toString s.categoryRecoveryTime),
    ("startcat", toString s.startRecoveryCategory),
    ("startrec", toString s.startRecoveryTime),
    ("lvl", toString s.spellLevel),
    ("talent", toString s.talentCost),
    ("minpos", jBool s.rangeMinPositive),
    ("pos", jBool s.isPositive),
    ("effects", "[" ++ joinWith "," (s.effects.map jEffect) ++ "]"),
    ("reagents", "[" ++ joinWith "," (s.reagents.map jReagent) ++ "]"),
    ("totems", jNatList s.totems)]

def jZeroSpell : String := jSpellInfo
  { gQuiet with id := 0, effects := [], reagents := [], totems := [] }

def jCaster (c : CasterInfo) : String :=
  let counts := c.itemCounts.map fun p =>
    jObj [("item", toString p.1), ("count", toString p.2)]
  jObj [("guid", toString c.guid),
    ("isplayer", jBool c.isPlayerGuid),
    ("hasplayer", jBool c.hasPlayerRecord),
    ("present", jBool c.unitPresent),
    ("alive", jBool c.unitAlive),
    ("flags", toString c.unitFlags),
    ("knows", jBool c.knowsRequested),
    ("slot", jBool c.slotOccupied),
    ("gcd", toString c.gcdUntil),
    ("form", toString c.form),
    ("formflags", toString ((c.formFlags1.map (Int.ofNat)).getD (-1))),
    ("power", toString c.powerForSpell),
    ("maxpower", toString c.maxPowerForSpell),
    ("health", toString c.health),
    ("createmana", toString c.createMana),
    ("createhealth", toString c.createHealth),
    ("modflat", toString c.costMods.totalFlat),
    ("modpct", toString c.costMods.totalPct),
    ("class", toString c.classId),
    ("combo", toString c.comboTarget),
    ("reactive", toString (c.reactiveVictim.getD 0)),
    ("deadline", toString c.reactiveDeadline),
    ("items", "[" ++ joinWith "," counts ++ "]")]

def jVictim (v : UnitTargetInfo) : String :=
  jObj [("positioned", jBool v.positioned),
    ("alive", jBool v.alive),
    ("isplayer", jBool v.isPlayer),
    ("iscreature", jBool v.isCreatureRecord),
    ("level", toString v.level),
    ("health", toString v.health),
    ("maxhealth", toString v.maxHealth),
    ("flags", toString v.flags),
    ("cannotreact", jBool v.cannotReact),
    ("melee", toString (v.meleeVictim.getD 0)),
    ("casting", jBool v.casting),
    ("inarc", jBool v.inArcCaster),
    ("los", jBool v.losClear),
    ("aura8179", jBool v.hasAura8179),
    ("playerowned", jBool v.playerOwned),
    ("ctype", toString v.creatureType),
    ("spellimmune", jBool v.spellImmune),
    ("damageimmune", jBool v.damageImmune),
    ("chainhigher", jBool v.chainHigherHeld),
    ("faced", jBool v.casterFacingVictim),
    ("rangeout", jBool v.rangeExceeded),
    ("tooclose", jBool v.distBelowMin)]

def jItemRow (r : ItemSpellRow) : String :=
  jObj [("spell", toString r.spellId),
    ("cd", toString r.cooldown),
    ("cat", toString r.category),
    ("catcd", toString r.categoryCooldown)]

def jOpts (o : CastOptions) : String :=
  jObj [("triggered", jBool o.triggered),
    ("byaura", jBool o.triggeredByAura),
    ("skipknown", jBool o.skipKnown),
    ("itementry", toString (o.castItemEntry.getD 0)),
    ("itemrows", "[" ++ joinWith "," (o.castItemRows.map jItemRow) ++ "]"),
    ("byauraspell", toString o.triggeredByAuraSpell),
    ("byspell", toString o.triggeredBySpell)]

def jChain (p : Nat × ChainNode) : String :=
  jObj [("id", toString p.1),
    ("prev", toString p.2.prev),
    ("first", toString p.2.first),
    ("rank", toString p.2.rank),
    ("req", toString p.2.req)]

def jCtx (c : GateContext) (lookups : List Nat) : String :=
  let petEntries := c.avOwnerPetEntries.map fun o =>
    toString ((o.map (Int.ofNat)).getD (-1))
  jObj [("table", jNatList (c.spellTable.map fun s => s.id)),
    ("lookrows", "[" ++ joinWith ","
      ((lookups.map spellById).map jSpellInfo) ++ "]"),
    ("chains", "[" ++ joinWith "," (c.chainTable.map jChain) ++ "]"),
    ("pet", toString (c.pet.getD 0)),
    ("petalive", jBool c.petAlive),
    ("petlos", jBool c.petLosClear),
    ("corpse", jBool c.corpseExists),
    ("corpselos", jBool c.corpseLosClear),
    ("corpserange", jBool c.corpseRangePositive),
    ("corpsedist", jBool c.corpseDistExceeds),
    ("destdist", jBool c.destDistExceeds),
    ("destlos", jBool c.destLosClear),
    ("destset", jBool c.destCoordsSet),
    ("destbelowmin", jBool c.destDistBelowMin),
    ("scriptrows", jBool c.scriptRowsEmpty),
    ("skinvictim", jBool c.skinVictimIsCreature),
    ("skinnableby", jBool c.skinIsSkinnableBy),
    ("skinskill", toString c.skinningSkill),
    ("maxskill", toString c.maxSkill),
    ("skinned", jBool c.skinSkinned),
    ("looted", jBool c.skinLooted),
    ("skinroll", toString c.skinTryAgainRoll),
    ("skindist", jBool c.skinDistExceeds),
    ("pickexists", jBool c.pickCreatureExists),
    ("pickowned", jBool c.pickVictimPlayerOwnedPet),
    ("pickloot", toString c.pickLootId),
    ("picktype", toString c.pickCreatureType),
    ("script", toString ((c.scriptVerdict.map (Int.ofNat)).getD (-1))),
    ("av", jBool c.inAlteracBG),
    ("avowners", jNatList c.avOwners),
    ("avpets", "[" ++ joinWith "," petEntries ++ "]")]

def jStoreRow (p : Nat × Nat × Entry) : String :=
  jObj [("caster", toString p.1),
    ("key", toString p.2.1),
    ("expiry", toString p.2.2.expiryMs),
    ("item", toString p.2.2.itemId),
    ("perm", jBool p.2.2.permanent),
    ("cat", toString p.2.2.category),
    ("spell", toString p.2.2.spellId)]

def jTarget (s : StepDef) : String :=
  let (x, y, z) := s.stance.dest.getD (0, 0, 0)
  jObj [("kind", jStr (kindName s.targetKind)),
    ("unit", toString s.victimIdx),
    ("x", toString x), ("y", toString y), ("z", toString z)]

def jOrient (o : Bool) : String := jStr (if o then "pi" else "0")

def jPoint3 (p : Int × Int × Int) : String :=
  jObj [("x", toString p.1),
    ("y", toString p.2.1), ("z", toString p.2.2)]

def jPoint4 (p : Int × Int × Int × Bool) : String :=
  jObj [("x", toString p.1),
    ("y", toString p.2.1), ("z", toString p.2.2.1),
    ("o", jOrient p.2.2.2)]

def jStance (st : Stance) : String :=
  let jv := match st.victim with | some p => jPoint4 p | none => "0"
  let jd := match st.dest with | some p => jPoint3 p | none => "0"
  let jc := match st.corpse with | some p => jPoint3 p | none => "0"
  let jp := match st.pet with | some p => jPoint3 p | none => "0"
  jObj [("co", jOrient st.casterO),
    ("v", jv), ("dest", jd), ("corpse", jc), ("pet", jp)]

def jHolder (h : HolderSpec) : String :=
  jObj [("spell", toString h.spell),
    ("caster", toString h.casterSym),
    ("aura", toString h.auraType),
    ("amount", toString h.amount),
    ("misc", toString h.misc)]

def jHolders (hs : List HolderSpec) : String :=
  "[" ++ joinWith "," (hs.map jHolder) ++ "]"

/-! ## Verdict + trace emission -/

structure TraceDef where
  name : String
  steps : List StepDef

/-- Lookup rows a step's stores can touch: downrank chain
members of the requested id plus the triggered-by master. -/
def stepLookups (s : StepDef) : List Nat :=
  let masters := if s.opts.triggeredBySpell == 0 then []
    else [s.opts.triggeredBySpell]
  chainMembers s.reqId ++ masters

def runStep (s : StepDef) : String :=
  match checkCast s.ctx s.caster (stepRequested s) (stepTarget s)
    s.victim s.opts s.now s.store with
  | .started => "allow"
  | .failed code => s!"deny:{code}"
  | .unknownSpell => "unknown"

def stepLine (t : TraceDef) (idx : Nat) (s : StepDef) :
    String × String × String :=
  let verdict := runStep s
  let effId := match stepRequested s with
    | none => 0
    | some r => (resolveDownrank s.ctx s.caster s.opts
        (stepTarget s) s.victim.level r).1.id
  let reqj := jObj
    [("id", toString s.reqId),
     ("eff", toString effId),
     ("row", if s.reqId == 0 then jZeroSpell
       else jSpellInfo (spellById s.reqId))]
  let casterj := jObj
    [("idx", toString s.casterIdx), ("row", jCaster s.caster)]
  let inj := jObj
    [ ("trace", jStr t.name), ("step", toString idx)
    , ("now", toString s.now)
    , ("req", reqj), ("caster", casterj)
    , ("target", jTarget s), ("victim", jVictim s.victim)
    , ("opts", jOpts s.opts)
    , ("store", "[" ++ joinWith "," (s.store.map jStoreRow) ++ "]")
    , ("ctx", jCtx s.ctx (stepLookups s))
    , ("stance", jStance s.stance)
    , ("holdcaster", jHolders s.holdersCaster)
    , ("holdvictim", jHolders s.holdersVictim) ]
  ("gate_step", inj, jObj [("gate", jStr verdict)])

def traceLines : List TraceDef → List (String × String × String)
  | [] => []
  | t :: rest =>
      let lines := (t.steps.zipIdx.map fun (s, i) =>
        stepLine t i s)
      lines ++ traceLines rest

/-! ## Traces -/

/-- L1 smoke: quiet allow, unknown, dead, control, known,
slot, and the GCD boundary pair. IDX9 INVARIANT (405-GAT-2):
step 4's recordless caster (`casterIdx := 9`) carries
`knowsRequested := false` — Rust reads a recordless
player-guid caster as unknown (`player_knows_spell` finds
no record), so a recordless vector must never carry dead
`knows` data; `knows := true` here is unstageable (masked
pre-split by dead-first, unmasked by known-before-dead). -/
def smokeSteps : List StepDef :=
  [ quietStep
  , { quietStep with reqId := 0 }
  , { quietStep with caster := { baseCaster with unitAlive := false } }
  , { quietStep with caster := { baseCaster with unitAlive := false }, opts := { baseOpts with triggered := true } }
  , { quietStep with casterIdx := 9, caster := { baseCaster with guid := symUnknownCaster, hasPlayerRecord := false, unitPresent := false, unitAlive := false, knowsRequested := false }, victim := { baseVictim with isPlayer := true, isCreatureRecord := false, inArcCaster := false, casterFacingVictim := false, losClear := false } }
  , { quietStep with caster := { baseCaster with unitFlags := unitFlagStunned } }
  , { quietStep with caster := { baseCaster with unitFlags := unitFlagStunned }, opts := { baseOpts with triggered := true } }
  , { quietStep with reqId := 91002, caster := { baseCaster with unitFlags := unitFlagSilenced } }
  , { quietStep with caster := { baseCaster with unitFlags := unitFlagSilenced } }
  , { quietStep with caster := { baseCaster with knowsRequested := false } }
  , { quietStep with caster := { baseCaster with knowsRequested := false }, opts := { baseOpts with skipKnown := true } }
  , { quietStep with caster := { baseCaster with slotOccupied := true } }
  , { quietStep with now := 1499, caster := { baseCaster with gcdUntil := 1500 } }
  , { quietStep with now := 1500, caster := { baseCaster with gcdUntil := 1500 } }
  ]

/-- Batch A, dead precedence (EXC-GAT-2 CLOSED):
dead:0 denies 19 (dead beats an active GCD); dead:1
denies 97 (an occupied slot beats dead). -/
def deadSteps : List StepDef :=
  [ { quietStep with now := 0, caster := { baseCaster with unitAlive := false, gcdUntil := 1500 } }
  , { quietStep with now := 0, reqId := 91020, caster := { baseCaster with unitAlive := false, slotOccupied := true, gcdUntil := 1500, powerForSpell := 0 } }
  ]

/-- Batch A, control matrix: each flag, order pins, the
prevention-type gate, and cooldown-before-control
(EXC-GAT-3 CLOSED: step 7 reads 60). -/
def controlSteps : List StepDef :=
  [ { quietStep with caster := { baseCaster with unitFlags := unitFlagFleeing } }
  , { quietStep with caster := { baseCaster with unitFlags := unitFlagStunned + unitFlagFleeing } }
  , { quietStep with reqId := 91003, caster := { baseCaster with unitFlags := unitFlagConfused + unitFlagPacified } }
  , { quietStep with reqId := 91002, caster := { baseCaster with unitFlags := unitFlagStunned + unitFlagSilenced } }
  , { quietStep with reqId := 91002, caster := { baseCaster with unitFlags := unitFlagFleeing + unitFlagSilenced } }
  , { quietStep with reqId := 91003, caster := { baseCaster with unitFlags := unitFlagPacified + unitFlagSilenced } }
  , { quietStep with caster := { baseCaster with unitFlags := unitFlagSilenced } }
  , { quietStep with caster := { baseCaster with unitFlags := unitFlagStunned, gcdUntil := 1500 } }
  , { quietStep with reqId := 91003, caster := { baseCaster with unitFlags := unitFlagPacified } }
  , { quietStep with caster := { baseCaster with unitFlags := unitFlagConfused } }
  ]

/-- Batch A, known paths: cast-item bypass, creature-caster
pass, and the triggered skip (EXC-GAT-10 unknown-drop
CLOSED — triggered unknown allows). -/
def knownSteps : List StepDef :=
  [ { quietStep with caster := { baseCaster with knowsRequested := false }, opts := { baseOpts with castItemEntry := some 91604, castItemRows := [] } }
  , { quietStep with casterIdx := 1, caster := { baseCaster with guid := symBeast, isPlayerGuid := false, hasPlayerRecord := false } }
  , { quietStep with caster := { baseCaster with knowsRequested := false }, opts := { baseOpts with triggered := true } }
  ]

/-- Batch A, slot skip: occupancy blocks, triggered passes. -/
def slotSteps : List StepDef :=
  [ { quietStep with caster := { baseCaster with slotOccupied := true }, opts := { baseOpts with triggered := true } } ]

/-- Batch A, GCD/cooldown keys: boundaries, EXC-GATE-7 pins
(on-event carries 23; by-aura GCD-only stays 60 — CLOSED by
JEF-559), creature gating
(EXC-GATE-11), the passive no-exemption (EXC-GAT-13;
gcdcd:8 now drops silent at the 407b handler gate before
reaching GCD), and the item-row pick. -/
def gcdcdSteps : List StepDef :=
  [ { quietStep with now := 7999, reqId := 91059, store := [(symP1, 91059, { expiryMs := 8000, itemId := 0, permanent := false, category := 0, spellId := 0 })] }
  , { quietStep with now := 8000, reqId := 91059, store := [(symP1, 91059, { expiryMs := 8000, itemId := 0, permanent := false, category := 0, spellId := 0 })] }
  , { quietStep with now := 9999, reqId := 91060, store := [(symP1, catKey 38, { expiryMs := 10000, itemId := 0, permanent := false, category := 38, spellId := 91060 })] }
  , { quietStep with now := 10000, reqId := 91060, store := [(symP1, catKey 38, { expiryMs := 10000, itemId := 0, permanent := false, category := 38, spellId := 91060 })] }
  , { quietStep with now := 0, reqId := 91061, caster := { baseCaster with gcdUntil := 1500 } }
  , { quietStep with now := 0, reqId := 91058, caster := { baseCaster with gcdUntil := 1500 }, opts := { baseOpts with triggeredByAura := true } }
  , { quietStep with now := 0, reqId := 91058, caster := { baseCaster with gcdUntil := 1500 }, opts := { baseOpts with triggered := true } }
  , { quietStep with now := 0, reqId := 91058, casterIdx := 1, caster := { baseCaster with guid := symBeast, isPlayerGuid := false, hasPlayerRecord := false, gcdUntil := 1500 } }
  , { quietStep with now := 0, reqId := 91051, caster := { baseCaster with gcdUntil := 1500 } }
  , { quietStep with now := 0, reqId := 91062, opts := { baseOpts with castItemEntry := some 91603, castItemRows := [⟨91062, 3000, 6, 12000⟩] }, store := [(symP1, catKey 6, { expiryMs := 12000, itemId := 91603, permanent := false, category := 6, spellId := 91062 })] }
  , { quietStep with now := 0, reqId := 91062, opts := { baseOpts with castItemEntry := some 91603, castItemRows := [⟨91062, 3000, 6, 12000⟩] } }
  , { quietStep with now := 0, reqId := 91059, caster := { baseCaster with gcdUntil := 1500 }, store := [(symP1, 91059, { expiryMs := 8000, itemId := 0, permanent := false, category := 0, spellId := 0 })] }
  , { quietStep with now := 1500, reqId := 91059, caster := { baseCaster with gcdUntil := 1500 }, store := [(symP1, 91059, { expiryMs := 8000, itemId := 0, permanent := false, category := 0, spellId := 0 })] }
  ]

/-- Batch B, shapeshift matrix: mask hit/miss, unknown
form, act-as-shifted arms, stance-form ex2 bypass,
unshifted 86, talent-learn bypass, triggered skip. -/
def shapeSteps : List StepDef :=
  [ { quietStep with reqId := 91053, caster := { baseCaster with form := 2, formFlags1 := some 0 } }
  , { quietStep with reqId := 91054, caster := { baseCaster with form := 2, formFlags1 := some 0 } }
  , { quietStep with reqId := 91053, caster := { baseCaster with form := 9, formFlags1 := none } }
  , { quietStep with reqId := 91055, caster := { baseCaster with form := 2, formFlags1 := some 0 } }
  , { quietStep with reqId := 91053, caster := { baseCaster with form := 3, formFlags1 := some 1 } }
  , { quietStep with reqId := 91081, caster := { baseCaster with form := 2, formFlags1 := some 0 } }
  , { quietStep with reqId := 91056, caster := { baseCaster with form := 3, formFlags1 := some 1 } }
  , { quietStep with reqId := 91053 }
  , { quietStep with reqId := 91056 }
  , { quietStep with reqId := 91057, caster := { baseCaster with form := 3, formFlags1 := some 1 } }
  , { quietStep with reqId := 91053, caster := { baseCaster with form := 3, formFlags1 := some 1 }, opts := { baseOpts with triggered := true } }
  ]

/-- Batch B, power costs: boundaries, use-all, percents,
per-level, floor, unknown type, COST mods, item/triggered
skips. -/
def powerSteps : List StepDef :=
  [ { quietStep with reqId := 91020, caster := { baseCaster with powerForSpell := 99 } }
  , { quietStep with reqId := 91020, caster := { baseCaster with powerForSpell := 100 } }
  , { quietStep with reqId := 91021, caster := { baseCaster with powerForSpell := 60 } }
  , { quietStep with reqId := 91022, caster := { baseCaster with powerForSpell := 50, maxPowerForSpell := 100, health := 50 } }
  , { quietStep with reqId := 91023, caster := { baseCaster with powerForSpell := 49 } }
  , { quietStep with reqId := 91023, caster := { baseCaster with powerForSpell := 50 } }
  , { quietStep with reqId := 91024, caster := { baseCaster with powerForSpell := 39, maxPowerForSpell := 80, health := 39, createHealth := 80 } }
  , { quietStep with reqId := 91024, caster := { baseCaster with powerForSpell := 40, maxPowerForSpell := 80, health := 40, createHealth := 80 } }
  , { quietStep with reqId := 91025, caster := { baseCaster with powerForSpell := 49 } }
  , { quietStep with reqId := 91025, caster := { baseCaster with powerForSpell := 60 } }
  , { quietStep with reqId := 91026, caster := { baseCaster with powerForSpell := 19 } }
  , { quietStep with reqId := 91026, caster := { baseCaster with powerForSpell := 20 } }
  , { quietStep with reqId := 91027, caster := { baseCaster with powerForSpell := 0 } }
  , { quietStep with reqId := 91028, caster := { baseCaster with powerForSpell := 0, maxPowerForSpell := 0 } }
  , { quietStep with reqId := 91020, caster := { baseCaster with powerForSpell := 149, maxPowerForSpell := 200, costMods := ⟨50, 0⟩ }, holdersCaster := [{ spell := 94002, casterSym := symP1, auraType := 107, amount := 50, misc := 14 }] }
  , { quietStep with reqId := 91020, caster := { baseCaster with powerForSpell := 150, maxPowerForSpell := 200, costMods := ⟨50, 0⟩ }, holdersCaster := [{ spell := 94002, casterSym := symP1, auraType := 107, amount := 50, misc := 14 }] }
  , { quietStep with reqId := 91020, caster := { baseCaster with powerForSpell := 49, costMods := ⟨0, -50⟩ }, holdersCaster := [{ spell := 94002, casterSym := symP1, auraType := 108, amount := -50, misc := 14 }] }
  , { quietStep with reqId := 91020, caster := { baseCaster with powerForSpell := 50, costMods := ⟨0, -50⟩ }, holdersCaster := [{ spell := 94002, casterSym := symP1, auraType := 108, amount := -50, misc := 14 }] }
  , { quietStep with reqId := 91020, caster := { baseCaster with powerForSpell := 0 }, opts := { baseOpts with castItemEntry := some 91604, castItemRows := [] } }
  , { quietStep with reqId := 91020, caster := { baseCaster with powerForSpell := 0 }, opts := { baseOpts with triggered := true } }
  , { quietStep with reqId := 91021, caster := { baseCaster with powerForSpell := 60, costMods := ⟨50, 0⟩ }, holdersCaster := [{ spell := 94002, casterSym := symP1, auraType := 107, amount := 50, misc := 14 }] }
  ]

/-- Batch B, reagents and totems: counts, passive/creature
skips (reagent:4 now drops silent at the 407b handler gate
before reaching reagents), the triggered master rules,
slot-0 zero. -/
def reagentSteps : List StepDef :=
  [ { quietStep with reqId := 91030, caster := { baseCaster with itemCounts := [(91601, 1)] } }
  , { quietStep with reqId := 91030, caster := { baseCaster with itemCounts := [(91601, 2)] } }
  , { quietStep with reqId := 91031, caster := { baseCaster with itemCounts := [] } }
  , { quietStep with reqId := 91031 }
  , { quietStep with reqId := 91082, caster := { baseCaster with itemCounts := [] } }
  , { quietStep with reqId := 91030, casterIdx := 1, caster := { baseCaster with guid := symBeast, isPlayerGuid := false, hasPlayerRecord := false } }
  , { quietStep with reqId := 91030, caster := { baseCaster with itemCounts := [] }, opts := { baseOpts with triggered := true, triggeredBySpell := 91032 } }
  , { quietStep with reqId := 91030, caster := { baseCaster with itemCounts := [] }, opts := { baseOpts with triggered := true, triggeredBySpell := 91033 } }
  , { quietStep with reqId := 91030, caster := { baseCaster with itemCounts := [] }, opts := { baseOpts with triggered := true, triggeredBySpell := 0 } }
  , { quietStep with reqId := 91033, caster := { baseCaster with itemCounts := [] } }
  ]

/-- Batch B, combo points: skips, match/mismatch, warrior
split, mark-only warrior reads (410-GAT-6: the reactive
inputs are unread, expiry clearing owns the window).
Finisher vectors ride the humanoid victim (hostile to
the player caster for the enemy mode). -/
def comboSteps : List StepDef :=
  [ { quietStep with reqId := 91034, casterIdx := 1, caster := { baseCaster with guid := symBeast, isPlayerGuid := false, hasPlayerRecord := false } }
  , { quietStep with caster := { baseCaster with comboTarget := symP1 } }
  , { quietStep with reqId := 91035, caster := { baseCaster with comboTarget := symP1 } }
  , { quietStep with reqId := 91034, victimIdx := 2, victim := baseVictim, caster := { baseCaster with comboTarget := symHum } }
  , { quietStep with reqId := 91034, victimIdx := 2, victim := baseVictim, caster := { baseCaster with comboTarget := symP2 } }
  , { quietStep with reqId := 91034, victimIdx := 2, victim := baseVictim, caster := { baseCaster with comboTarget := symP2, classId := 1 } }
  , { quietStep with now := 50, reqId := 91034, victimIdx := 2, victim := baseVictim, caster := { baseCaster with comboTarget := symHum, classId := 1, reactiveVictim := some symHum, reactiveDeadline := 100 } }
  , { quietStep with now := 50, reqId := 91034, victimIdx := 2, victim := baseVictim, caster := { baseCaster with comboTarget := symHum, classId := 1, reactiveVictim := some symP2, reactiveDeadline := 100 } }
  , { quietStep with now := 50, reqId := 91034, victimIdx := 2, victim := baseVictim, caster := { baseCaster with comboTarget := symHum, classId := 1, reactiveVictim := some symHum, reactiveDeadline := 50 } }
  , { quietStep with now := 50, reqId := 91034, victimIdx := 2, victim := baseVictim, caster := { baseCaster with comboTarget := symHum, classId := 1, reactiveVictim := some symHum, reactiveDeadline := 51 } }
  , { quietStep with reqId := 91034, victimIdx := 2, victim := baseVictim, caster := { baseCaster with comboTarget := symP2 }, opts := { baseOpts with triggered := true } }
  , { quietStep with reqId := 91034, caster := { baseCaster with comboTarget := symP1 } }
  ]

/-- Batch B, aura-state 20%: skip, live split, zero max,
non-unit, triggered no-skip. -/
def aura20Steps : List StepDef :=
  [ quietStep
  , { quietStep with reqId := 91036, victim := { baseVictim with isPlayer := true, isCreatureRecord := false, health := 19 } }
  , { quietStep with reqId := 91036, victim := { baseVictim with isPlayer := true, isCreatureRecord := false, health := 20 } }
  , { quietStep with reqId := 91036, victim := { baseVictim with isPlayer := true, isCreatureRecord := false, health := 0, maxHealth := 0 } }
  , { quietSelfStep with reqId := 91036 }
  , { quietStep with reqId := 91036, victim := { baseVictim with isPlayer := true, isCreatureRecord := false, health := 20 }, opts := { baseOpts with triggered := true } }
  ]

/-- Batch B, behind-only: skip, arc split, creature-facing
rule, incapacitation outs, shape census, pre-target order
(EXC-GAT-8: 51 beats the hostile-pair 10). -/
def behindSteps : List StepDef :=
  [ quietStep
  , { quietStep with reqId := 91037, victimIdx := 2, victim := baseVictim }
  , { quietStep with reqId := 91037, victimIdx := 2, victim := { baseVictim with inArcCaster := false }, stance := { baseStance with victim := some (5, 0, 10, false) } }
  , { quietStep with reqId := 91037, victimIdx := 2, victim := { baseVictim with inArcCaster := false, meleeVictim := some symP1 }, stance := { baseStance with victim := some (5, 0, 10, false) } }
  , { quietStep with reqId := 91037, victimIdx := 2, victim := { baseVictim with inArcCaster := false, meleeVictim := some symP1, flags := unitFlagStunned }, stance := { baseStance with victim := some (5, 0, 10, false) } }
  , { quietStep with reqId := 91037, victimIdx := 2, victim := { baseVictim with inArcCaster := false, meleeVictim := some symP1, casting := true }, stance := { baseStance with victim := some (5, 0, 10, false) } }
  , { quietStep with reqId := 91037, victimIdx := 2, victim := { baseVictim with inArcCaster := false, meleeVictim := some symP1, cannotReact := true }, stance := { baseStance with victim := some (5, 0, 10, false) } }
  , { quietStep with reqId := 91038, victimIdx := 2, victim := baseVictim }
  , { quietStep with reqId := 91039, victimIdx := 2, victim := baseVictim }
  , { quietStep with reqId := 91037, victimIdx := 2, victim := { baseVictim with inArcCaster := false, meleeVictim := some symP1, flags := unitFlagPossessed }, stance := { baseStance with victim := some (5, 0, 10, false) } }
  , { quietStep with reqId := 91037, victim := { baseVictim with isPlayer := true, isCreatureRecord := false } }
  ]

/-- Batch B, downrank: swap proof, keep proofs (fast,
passive — downrank:2 now drops silent at the 407b handler
gate before reaching downrank — allow-bit, unranked,
unshaped), triggered/item/non-unit keeps, LOWLEVEL
in-block (EXC-GAT-11 CLOSED), mid-walk basis. -/
def downrankSteps : List StepDef :=
  [ { quietStep with reqId := 91050, victim := { baseVictim with isPlayer := true, isCreatureRecord := false, level := 5 }, caster := { baseCaster with powerForSpell := 60 } }
  , { quietStep with reqId := 91050, victim := { baseVictim with isPlayer := true, isCreatureRecord := false, level := 25 }, caster := { baseCaster with powerForSpell := 60 } }
  , { quietStep with reqId := 91051, victim := { baseVictim with isPlayer := true, isCreatureRecord := false, level := 1 }, caster := { baseCaster with powerForSpell := 60 } }
  , { quietStep with reqId := 91052, victim := { baseVictim with isPlayer := true, isCreatureRecord := false, level := 1 }, caster := { baseCaster with powerForSpell := 60 } }
  , { quietStep with reqId := 91020, victim := { baseVictim with isPlayer := true, isCreatureRecord := false, level := 1 }, caster := { baseCaster with powerForSpell := 60 } }
  , { quietStep with reqId := 91046, victimIdx := 2, victim := { baseVictim with level := 1 } }
  , { quietStep with reqId := 91050, victim := { baseVictim with isPlayer := true, isCreatureRecord := false, level := 1 }, opts := { baseOpts with triggered := true } }
  , { quietStep with reqId := 91050, victim := { baseVictim with isPlayer := true, isCreatureRecord := false, level := 1 }, opts := { baseOpts with castItemEntry := some 91604, castItemRows := [] } }
  , { quietSelfStep with reqId := 91050, caster := { baseCaster with powerForSpell := 60 } }
  , { quietStep with reqId := 91080, victim := { baseVictim with isPlayer := true, isCreatureRecord := false, level := 5 }, caster := { baseCaster with powerForSpell := 60 } }
  , { quietStep with reqId := 91080, victimIdx := 2, victim := { baseVictim with level := 5 } }
  , { quietStep with reqId := 91050, victim := { baseVictim with isPlayer := true, isCreatureRecord := false, level := 12 }, caster := { baseCaster with powerForSpell := 40 } }
  ]

/-- Batch C, explicit unit arm: script rows, dead, LOS,
creature type, immunity, faces-caster, xor census, non-unit
shapes, dispatch census (61/0/99/40/46), self-unit skips. -/
def explicitSteps : List StepDef :=
  [ { quietStep with reqId := 91010, victimIdx := 2, victim := baseVictim, ctx := { baseCtx with scriptRowsEmpty := false } }
  , { quietStep with reqId := 91084, victimIdx := 2, victim := baseVictim }
  , { quietStep with reqId := 91004, victimIdx := 2, victim := { baseVictim with alive := false, health := 0 } }
  , { quietStep with reqId := 91004, victimIdx := 2, victim := { baseVictim with losClear := false }, stance := { baseStance with victim := some (20, 0, 10, true) } }
  , { quietStep with reqId := 91004, victimIdx := 2, victim := { baseVictim with losClear := false }, stance := { baseStance with victim := some (20, 0, 10, true) }, opts := { baseOpts with triggered := true } }
  , { quietStep with reqId := 91078, victimIdx := 2, victim := { baseVictim with losClear := false }, stance := { baseStance with victim := some (20, 0, 10, true) } }
  , { quietStep with reqId := 91041, victimIdx := 2, victim := baseVictim }
  , { quietStep with reqId := 91041 }
  , { quietStep with reqId := 91041, victimIdx := 3, victim := { baseVictim with creatureType := 1 } }
  , { quietStep with reqId := 91041, victimIdx := 2, victim := { baseVictim with hasAura8179 := true }, holdersVictim := [{ spell := 8179, casterSym := symP1, auraType := 0, amount := 0, misc := 0 }] }
  , { quietStep with reqId := 603, victimIdx := 2, victim := { baseVictim with playerOwned := true } }
  , { quietStep with reqId := 603, victimIdx := 2, victim := baseVictim }
  , { quietStep with reqId := 91042, victimIdx := 6, victim := { baseVictim with creatureType := 1, spellImmune := true, damageImmune := true } }
  , { quietStep with reqId := 91042, victimIdx := 2, victim := baseVictim }
  , { quietStep with reqId := 91045, victimIdx := 6, victim := { baseVictim with creatureType := 1 } }
  , { quietStep with reqId := 91044, victimIdx := 6, victim := { baseVictim with creatureType := 1 } }
  , { quietStep with reqId := 91040, victimIdx := 2, victim := { baseVictim with inArcCaster := false }, stance := { baseStance with victim := some (5, 0, 10, false) }, ctx := { baseCtx with scriptRowsEmpty := false } }
  , { quietStep with reqId := 91040, victimIdx := 2, victim := baseVictim, ctx := { baseCtx with scriptRowsEmpty := false } }
  , { quietStep with reqId := 91004 }
  , { quietStep with reqId := 91005, victimIdx := 2, victim := baseVictim }
  , { quietStep with reqId := 91005 }
  , { quietStep with reqId := 91006, victimIdx := 2, victim := baseVictim }
  , { quietStep with reqId := 91007, victimIdx := 2, victim := baseVictim }
  , { quietStep with reqId := 91008, victimIdx := 2, victim := baseVictim }
  , { quietStep with reqId := 91011, victimIdx := 2, victim := baseVictim }
  , { quietStep with reqId := 91010, ctx := { baseCtx with scriptRowsEmpty := false } }
  , { quietStep with reqId := 91004, targetKind := 0, victimIdx := 0, victim := selfVictim, stance := { baseStance with victim := none } }
  , { quietStep with reqId := 91004, targetKind := 2, victimIdx := 9, stance := { baseStance with victim := none, dest := some (5, 0, 10) } }
  , { quietStep with reqId := 91004, targetKind := 3, victimIdx := 9, stance := { baseStance with victim := none, corpse := some (5, 0, 10) }, ctx := { baseCtx with corpseExists := true } }
  , { quietStep with reqId := 91009, victimIdx := 2, victim := baseVictim }
  , { quietStep with reqId := 91017, victimIdx := 2, victim := baseVictim }
  , { quietStep with reqId := 91016, victimIdx := 2, victim := baseVictim }
  , { quietStep with reqId := 91013, victimIdx := 2, victim := baseVictim, ctx := { baseCtx with scriptRowsEmpty := false } }
  , { quietStep with reqId := 91085, victimIdx := 2, victim := baseVictim }
  , { quietStep with reqId := 91012, victimIdx := 2, victim := baseVictim, ctx := { baseCtx with scriptRowsEmpty := false } }
  , { quietStep with reqId := 91041, victimIdx := 0, victim := selfVictim, stance := { baseStance with victim := none } }
  , { quietStep with reqId := 91004, victimIdx := 0, victim := selfVictim, stance := { baseStance with victim := none } }
  ]

/-- Batch C, facing/range tail: combat face-first order,
generic max, min gate, custom-face shape, triggered/
creature skips, next-swing bypass. -/
def rangeSteps : List StepDef :=
  [ { quietStep with reqId := 91074, victimIdx := 2, victim := baseVictim }
  , { quietStep with reqId := 91074, victimIdx := 2, victim := { baseVictim with casterFacingVictim := false }, stance := { baseStance with casterO := true } }
  , { quietStep with reqId := 91074, victimIdx := 2, victim := { baseVictim with rangeExceeded := true }, stance := { baseStance with victim := some (9, 0, 10, true) }, ctx := { baseCtx with skinDistExceeds := true } }
  , { quietStep with reqId := 91074, victimIdx := 2, victim := { baseVictim with casterFacingVictim := false, rangeExceeded := true }, stance := { baseStance with casterO := true, victim := some (9, 0, 10, true) }, ctx := { baseCtx with skinDistExceeds := true } }
  , { quietStep with reqId := 91004, victimIdx := 2, victim := { baseVictim with rangeExceeded := true }, stance := { baseStance with casterO := true, victim := some (-35, 0, 10, false) }, ctx := { baseCtx with skinDistExceeds := true } }
  , { quietStep with reqId := 91077, victimIdx := 2, victim := { baseVictim with distBelowMin := true }, stance := { baseStance with victim := some (3, 0, 10, true) } }
  , { quietStep with reqId := 91077, victimIdx := 2, victim := baseVictim, stance := { baseStance with victim := some (9, 0, 10, true) } }
  , { quietStep with reqId := 91075, victimIdx := 2, victim := { baseVictim with casterFacingVictim := false }, stance := { baseStance with casterO := true } }
  , { quietStep with reqId := 91075, victimIdx := 2, victim := { baseVictim with casterFacingVictim := false }, stance := { baseStance with casterO := true }, opts := { baseOpts with triggered := true } }
  , { quietStep with reqId := 91075, casterIdx := 1, caster := { baseCaster with guid := symBeast, isPlayerGuid := false, hasPlayerRecord := false }, victim := { baseVictim with isPlayer := true, isCreatureRecord := false, casterFacingVictim := false }, stance := { baseStance with casterO := true } }
  , { quietStep with reqId := 91076, victimIdx := 2, victim := { baseVictim with casterFacingVictim := false, rangeExceeded := true }, stance := { baseStance with casterO := true, victim := some (9, 0, 10, true) }, ctx := { baseCtx with skinDistExceeds := true } }
  ]

/-- Batch C, spell loot: skinning matrix, pickpocket matrix,
insignia skip-all and dispatch order. -/
def lootSteps : List StepDef :=
  [ { quietStep with reqId := 91063, victimIdx := 2, victim := { baseVictim with alive := false, health := 0, flags := unitFlagSkinnable } }
  , { quietStep with reqId := 91063, victimIdx := 2, victim := { baseVictim with alive := false, health := 0 } }
  , { quietStep with reqId := 91063, victimIdx := 2, victim := { baseVictim with alive := false, health := 0, flags := unitFlagSkinnable }, ctx := { baseCtx with skinIsSkinnableBy := false } }
  , { quietStep with reqId := 91063, victimIdx := 2, victim := { baseVictim with alive := false, health := 0, flags := unitFlagSkinnable, level := 20 }, ctx := { baseCtx with skinningSkill := 0 } }
  , { quietStep with reqId := 91063, victimIdx := 2, victim := { baseVictim with alive := false, health := 0, flags := unitFlagSkinnable }, ctx := { baseCtx with skinSkinned := true } }
  , { quietStep with reqId := 91063, victimIdx := 2, victim := { baseVictim with alive := false, health := 0, flags := unitFlagSkinnable }, ctx := { baseCtx with skinLooted := false } }
  , { quietStep with reqId := 91063, victimIdx := 2, victim := { baseVictim with alive := false, health := 0, flags := unitFlagSkinnable, losClear := false, rangeExceeded := true }, stance := { baseStance with victim := some (35, 0, 10, true) }, ctx := { baseCtx with skinDistExceeds := true } }
  , { quietStep with reqId := 91063, victimIdx := 2, victim := { baseVictim with alive := false, health := 0, flags := unitFlagSkinnable }, ctx := { baseCtx with skinningSkill := 0 }, opts := { baseOpts with triggered := true } }
  , { quietStep with reqId := 91063, ctx := { baseCtx with skinVictimIsCreature := false } }
  , { quietStep with reqId := 91063, casterIdx := 1, caster := { baseCaster with guid := symBeast, isPlayerGuid := false, hasPlayerRecord := false }, victimIdx := 2, victim := { baseVictim with alive := false, health := 0 } }
  , { quietStep with reqId := 91064, victimIdx := 2, victim := baseVictim }
  , { quietStep with reqId := 91064, ctx := { baseCtx with pickCreatureExists := false } }
  , { quietStep with reqId := 91064, victimIdx := 3, victim := { baseVictim with creatureType := 1 }, ctx := { baseCtx with pickCreatureType := 1 } }
  , { quietStep with reqId := 91064, victimIdx := 8, victim := { baseVictim with creatureType := 1 }, ctx := { baseCtx with pickCreatureType := 1, pickLootId := 5 } }
  , { quietStep with reqId := 91064, victimIdx := 2, victim := { baseVictim with playerOwned := true }, ctx := { baseCtx with pickVictimPlayerOwnedPet := true } }
  , { quietStep with reqId := 91065, victimIdx := 2, victim := { baseVictim with alive := false, health := 0 } }
  , { quietStep with reqId := 91065, targetKind := 0, victimIdx := 0, victim := selfVictim, stance := { baseStance with victim := none } }
  , { quietStep with reqId := 91066, victimIdx := 2, victim := { baseVictim with alive := false, health := 0 } }
  , { quietStep with reqId := 91066, targetKind := 0, victimIdx := 0, victim := selfVictim, stance := { baseStance with victim := none }, ctx := { baseCtx with skinVictimIsCreature := false, pickCreatureExists := false } }
  ]

/-- Batch C, resurrect corpse arm: presence,
range-votes-ignored (LOS decides), LOS, unit
fallthrough, effect-113 shape, non-resurrect pass. -/
def resurrectSteps : List StepDef :=
  [ { quietStep with reqId := 91067, targetKind := 3, victimIdx := 9, stance := { baseStance with victim := none, corpse := some (5, 0, 10) }, ctx := { baseCtx with corpseExists := true } }
  , { quietStep with reqId := 91067, targetKind := 3, victimIdx := 9, stance := { baseStance with victim := none } }
  , { quietStep with reqId := 91067, targetKind := 3, victimIdx := 9, stance := { baseStance with victim := none, corpse := some (35, 0, 10) }, ctx := { baseCtx with corpseExists := true, corpseDistExceeds := true, corpseLosClear := false } }
  , { quietStep with reqId := 91067, targetKind := 3, victimIdx := 9, stance := { baseStance with victim := none, corpse := some (20, 0, 10) }, ctx := { baseCtx with corpseExists := true, corpseLosClear := false } }
  , { quietStep with reqId := 91067, victimIdx := 2, victim := baseVictim }
  , { quietStep with reqId := 91067 }
  , { quietStep with reqId := 91068, targetKind := 3, victimIdx := 9, stance := { baseStance with victim := none, corpse := some (5, 0, 10) }, ctx := { baseCtx with corpseExists := true } }
  , { quietStep with reqId := 91068, victimIdx := 2, victim := { baseVictim with alive := false, health := 0 } }
  , { quietStep with reqId := 91001, targetKind := 3, victimIdx := 9, stance := { baseStance with victim := none, corpse := some (5, 0, 10) }, ctx := { baseCtx with corpseExists := true } }
  ]

/-- Batch C, pet arm: missing/dead/LOS, by-aura 23s, the
any-effect shape, triggered no-exemption, mode-5 pass. -/
def petSteps : List StepDef :=
  [ { quietStep with reqId := 91070 }
  , { quietStep with reqId := 91070, opts := { baseOpts with triggeredByAura := true } }
  , { quietStep with reqId := 91070, ctx := { baseCtx with pet := some symBeast, petAlive := false } }
  , { quietStep with reqId := 91070, ctx := { baseCtx with pet := some symBeast, petAlive := false }, opts := { baseOpts with triggeredByAura := true } }
  , { quietStep with reqId := 91070, stance := { baseStance with pet := some (5, 5, 10) }, ctx := { baseCtx with pet := some symBeast, petAlive := true } }
  , { quietStep with reqId := 91070, stance := { baseStance with pet := some (20, 0, 10) }, ctx := { baseCtx with pet := some symBeast, petAlive := true, petLosClear := false } }
  , { quietStep with reqId := 91069 }
  , { quietStep with reqId := 91069, victimIdx := 2, victim := baseVictim, stance := { baseStance with pet := some (5, 5, 10) }, ctx := { baseCtx with pet := some symBeast, petAlive := true } }
  , { quietStep with reqId := 91070, opts := { baseOpts with triggered := true } }
  ]

/-- Batch C, destination arm (EXC-GAT-24 CLOSED):
all stances are y=0-only, hence oracle-unset
(`Spell.cpp:7017`) — range/LOS votes planted but
skipped, verdicts allow; non-dest shape, second mode,
triggered/creature rules. The min gate is pinned by
Rust probes (no dest+MIN5 spell row exists in the
shared driver stores). -/
def destSteps : List StepDef :=
  [ { quietStep with reqId := 91014, targetKind := 2, victimIdx := 9, stance := { baseStance with victim := none, dest := some (5, 0, 10) }, ctx := { baseCtx with destCoordsSet := false } }
  , { quietStep with reqId := 91014, targetKind := 2, victimIdx := 9, stance := { baseStance with victim := none, dest := some (35, 0, 10) }, ctx := { baseCtx with destDistExceeds := true, destLosClear := false, destCoordsSet := false } }
  , { quietStep with reqId := 91014, targetKind := 2, victimIdx := 9, stance := { baseStance with victim := none, dest := some (20, 0, 10) }, ctx := { baseCtx with destLosClear := false, destCoordsSet := false } }
  , { quietStep with reqId := 91014, targetKind := 2, victimIdx := 9, stance := { baseStance with victim := none, dest := some (1, 0, 10) }, ctx := { baseCtx with destCoordsSet := false } }
  , { quietStep with reqId := 91014, victimIdx := 2, victim := baseVictim }
  , { quietStep with reqId := 91015, targetKind := 2, victimIdx := 9, stance := { baseStance with victim := none, dest := some (5, 0, 10) }, ctx := { baseCtx with destCoordsSet := false } }
  , { quietStep with reqId := 91015, targetKind := 2, victimIdx := 9, stance := { baseStance with victim := none, dest := some (35, 0, 10) }, ctx := { baseCtx with destDistExceeds := true, destLosClear := false, destCoordsSet := false } }
  , { quietStep with reqId := 91014, targetKind := 2, victimIdx := 9, stance := { baseStance with victim := none, dest := some (20, 0, 10) }, ctx := { baseCtx with destLosClear := false, destCoordsSet := false }, opts := { baseOpts with triggered := true } }
  , { quietStep with reqId := 91014, casterIdx := 1, caster := { baseCaster with guid := symBeast, isPlayerGuid := false, hasPlayerRecord := false }, targetKind := 2, victimIdx := 9, stance := { baseStance with victim := none, dest := some (20, 0, 10) }, ctx := { baseCtx with destLosClear := false, destCoordsSet := false } }
  ]

/-- Batch C, aura bounce: no-holder pass, higher-held fire,
triggered fire (EXC-GAT-21 CLOSED), xor-before-bounce order.
Victims ride L25: the L50 bounce row fast-keeps there (L10
would pend into LOWLEVEL and confound the pins). -/
def bounceSteps : List StepDef :=
  [ { quietStep with reqId := 91046, victimIdx := 2, victim := { baseVictim with level := 25 } }
  , { quietStep with reqId := 91046, victimIdx := 2, victim := { baseVictim with level := 25, chainHigherHeld := true }, holdersVictim := [{ spell := 91047, casterSym := symP1, auraType := 0, amount := 0, misc := 0 }] }
  , { quietStep with reqId := 91046, victimIdx := 2, victim := { baseVictim with level := 25, chainHigherHeld := true }, holdersVictim := [{ spell := 91047, casterSym := symP1, auraType := 0, amount := 0, misc := 0 }], opts := { baseOpts with triggered := true } }
  , { quietStep with reqId := 91046, victim := { baseVictim with isPlayer := true, isCreatureRecord := false, level := 25, chainHigherHeld := true }, holdersVictim := [{ spell := 91047, casterSym := symP1, auraType := 0, amount := 0, misc := 0 }] }
  ]

/-- Batch C, mode census: per-effect collapse dispatch
(EXC-GAT-34 CLOSED: 91018 denies on friendly unit victims,
allows on hostile in-range ones), skip-NONE, combo+mode-35,
mode-53 friendly. -/
def modesSteps : List StepDef :=
  [ { quietStep with reqId := 91018 }
  , { quietStep with reqId := 91018, victimIdx := 2, victim := baseVictim }
  , { quietStep with reqId := 91019 }
  , { quietStep with reqId := 91019, victimIdx := 2, victim := baseVictim }
  , { quietStep with reqId := 91035, caster := { baseCaster with comboTarget := symP2 } }
  , { quietStep with reqId := 91011 }
  ]

/-- Batch D, script hook: holy-shock facing/friendly,
conflagrate immolate, healthstone store/talent/owner, the
targets-beat-script order. -/
def scriptSteps : List StepDef :=
  [ { quietStep with reqId := 91071, victimIdx := 2, victim := { baseVictim with casterFacingVictim := false }, stance := { baseStance with casterO := true }, ctx := { baseCtx with scriptVerdict := some 124 } }
  , { quietStep with reqId := 91071, victimIdx := 2, victim := baseVictim }
  , { quietStep with reqId := 91071, victim := { baseVictim with isPlayer := true, isCreatureRecord := false, casterFacingVictim := false }, stance := { baseStance with casterO := true } }
  , { quietStep with reqId := 91072, victimIdx := 2, victim := baseVictim, ctx := { baseCtx with scriptVerdict := some 103 } }
  , { quietStep with reqId := 91072, victimIdx := 2, victim := baseVictim, holdersVictim := [{ spell := 94001, casterSym := symP1, auraType := 3, amount := 0, misc := 0 }] }
  , { quietStep with reqId := 5699, victimIdx := 2, victim := baseVictim }
  , { quietStep with reqId := 5699, casterIdx := 1, caster := { baseCaster with guid := symBeast, isPlayerGuid := false, hasPlayerRecord := false } }
  , { quietStep with reqId := 5699, victimIdx := 2, victim := baseVictim, caster := { baseCaster with itemCounts := [(5509, 1)] }, ctx := { baseCtx with scriptVerdict := some 23 } }
  , { quietStep with reqId := 91071, victimIdx := 2, victim := { baseVictim with alive := false, health := 0 } }
  ]

/-- Batch D, Alterac gate: BG presence, owner/pet/entry
gates, team index, triggered/by-aura exemptions
(EXC-GAT-28 CLOSED: skips), non-player and
non-shredder passes. -/
def avSteps : List StepDef :=
  [ { quietStep with reqId := 21565 }
  , { quietStep with reqId := 21565, ctx := { baseCtx with inAlteracBG := true, avOwners := [0, 0], avOwnerPetEntries := [none, none] } }
  , { quietStep with reqId := 21565, ctx := { baseCtx with inAlteracBG := true, avOwners := [symP2, 0], avOwnerPetEntries := [some 13378, none] } }
  , { quietStep with reqId := 21565, ctx := { baseCtx with inAlteracBG := true, avOwners := [symP2, 0], avOwnerPetEntries := [some 91702, none] } }
  , { quietStep with reqId := 21565, ctx := { baseCtx with inAlteracBG := true, avOwners := [symP2, 0], avOwnerPetEntries := [none, none] } }
  , { quietStep with reqId := 21544, ctx := { baseCtx with inAlteracBG := true, avOwners := [symP2, 0], avOwnerPetEntries := [some 13378, none] } }
  , { quietStep with reqId := 21544, ctx := { baseCtx with inAlteracBG := true, avOwners := [0, symP2], avOwnerPetEntries := [none, some 13378] } }
  , { quietStep with reqId := 21565, ctx := { baseCtx with inAlteracBG := true, avOwners := [symP2, 0], avOwnerPetEntries := [some 13378, none] }, opts := { baseOpts with triggered := true } }
  , { quietStep with reqId := 21565, ctx := { baseCtx with inAlteracBG := true, avOwners := [symP2, 0], avOwnerPetEntries := [some 13378, none] }, opts := { baseOpts with triggeredByAura := true } }
  , { quietStep with reqId := 21565, casterIdx := 1, caster := { baseCaster with guid := symBeast, isPlayerGuid := false, hasPlayerRecord := false }, ctx := { baseCtx with inAlteracBG := true, avOwners := [symP2, 0], avOwnerPetEntries := [some 13378, none] } }
  , { quietStep with reqId := 91004, victimIdx := 2, victim := baseVictim, ctx := { baseCtx with inAlteracBG := true, avOwners := [symP2, 0], avOwnerPetEntries := [some 13378, none] } }
  , { quietStep with reqId := 21565, ctx := { baseCtx with inAlteracBG := true, avOwners := [symP2, 0], avOwnerPetEntries := [some 13416, none] } }
  ]

/-- Batch D, pipeline precedence: each adjacent pair with
both gates failing, the earlier wins. -/
def precedenceSteps : List StepDef :=
  [ { quietStep with targetKind := 0, victimIdx := 0, victim := { selfVictim with alive := false, flags := unitFlagStunned }, stance := { baseStance with victim := none }, caster := { baseCaster with unitAlive := false, unitFlags := unitFlagStunned } }
  , { quietStep with targetKind := 0, victimIdx := 0, victim := { selfVictim with flags := unitFlagStunned }, stance := { baseStance with victim := none }, caster := { baseCaster with unitFlags := unitFlagStunned, knowsRequested := false } }
  , { quietStep with targetKind := 0, victimIdx := 0, victim := { selfVictim with casting := true }, stance := { baseStance with victim := none }, caster := { baseCaster with knowsRequested := false, slotOccupied := true } }
  , { quietStep with targetKind := 0, victimIdx := 0, victim := { selfVictim with casting := true }, stance := { baseStance with victim := none }, caster := { baseCaster with slotOccupied := true, gcdUntil := 1500 } }
  , { quietStep with reqId := 91054, targetKind := 0, victimIdx := 0, victim := selfVictim, stance := { baseStance with victim := none }, caster := { baseCaster with gcdUntil := 1500, form := 2, formFlags1 := some 0 } }
  , { quietStep with reqId := 91080, caster := { baseCaster with slotOccupied := true } }
  , { quietStep with reqId := 91020, caster := { baseCaster with gcdUntil := 1500, powerForSpell := 0 } }
  , { quietStep with reqId := 91071, victimIdx := 2, victim := { baseVictim with casterFacingVictim := false }, stance := { baseStance with casterO := true }, caster := { baseCaster with gcdUntil := 1500 }, ctx := { baseCtx with scriptVerdict := some 124 } }
  ]

/-- Batch D, item casts: known/power/downrank skips, the
GCD/shape/slot/reagent non-skips, item-target shapes. -/
def itemcastSteps : List StepDef :=
  [ { quietStep with reqId := 91030, caster := { baseCaster with itemCounts := [] }, opts := { baseOpts with castItemEntry := some 91604, castItemRows := [] } }
  , { quietStep with targetKind := 0, victimIdx := 0, victim := selfVictim, stance := { baseStance with victim := none }, caster := { baseCaster with knowsRequested := false }, opts := { baseOpts with castItemEntry := some 91604, castItemRows := [] } }
  , { quietStep with targetKind := 0, victimIdx := 0, victim := selfVictim, stance := { baseStance with victim := none }, caster := { baseCaster with gcdUntil := 1500 }, opts := { baseOpts with castItemEntry := some 91604, castItemRows := [] } }
  , { quietStep with reqId := 91054, targetKind := 0, victimIdx := 0, victim := selfVictim, stance := { baseStance with victim := none }, caster := { baseCaster with form := 2, formFlags1 := some 0 }, opts := { baseOpts with castItemEntry := some 91604, castItemRows := [] } }
  , { quietStep with targetKind := 0, victimIdx := 0, victim := { selfVictim with casting := true }, stance := { baseStance with victim := none }, caster := { baseCaster with slotOccupied := true }, opts := { baseOpts with castItemEntry := some 91604, castItemRows := [] } }
  , { quietStep with reqId := 91001, targetKind := 4, victimIdx := 9, stance := { baseStance with victim := none } }
  , { quietStep with reqId := 91004, targetKind := 4, victimIdx := 9, stance := { baseStance with victim := none } }
  , { quietStep with reqId := 91065, targetKind := 4, victimIdx := 9, stance := { baseStance with victim := none } }
  , { quietStep with reqId := 91067, targetKind := 4, victimIdx := 9, stance := { baseStance with victim := none } }
  ]

/-- Batch D, triggered matrix: known skips (EXC-GAT-10
unknown-drop CLOSED), behind/script no-exemptions, the
dead-gate skip. -/
def triggeredSteps : List StepDef :=
  [ { quietStep with targetKind := 0, victimIdx := 0, victim := selfVictim, stance := { baseStance with victim := none }, caster := { baseCaster with knowsRequested := false }, opts := { baseOpts with triggered := true } }
  , { quietStep with reqId := 91037, victimIdx := 2, victim := baseVictim, opts := { baseOpts with triggered := true } }
  , { quietStep with targetKind := 0, victimIdx := 0, victim := { selfVictim with alive := false }, stance := { baseStance with victim := none }, caster := { baseCaster with unitAlive := false }, opts := { baseOpts with triggered := true } }
  , { quietStep with reqId := 91071, victimIdx := 2, victim := { baseVictim with casterFacingVictim := false }, stance := { baseStance with casterO := true }, opts := { baseOpts with triggered := true }, ctx := { baseCtx with scriptVerdict := some 124 } }
  ]

/-- Batch D+1, dead-gate bypass matrix (EXC-GAT-9 CLOSED by
406-GAT-9; appended last so earlier ids never shift):
deadgate:0 denies 23 (dead aura-triggered), deadgate:1
drops silent (dead passive client-path hits the 407b
handler passive drop; the dead-bypass pin lives in the
live 406-GAT-9b test, restaged to `skip_known`),
deadgate:2 allows (dead allow-while-dead). -/
def deadgateSteps : List StepDef :=
  [ { quietStep with caster := { baseCaster with unitAlive := false }, opts := { baseOpts with triggered := true, triggeredByAura := true } }
  , { quietStep with reqId := 91051, caster := { baseCaster with unitAlive := false } }
  , { quietStep with reqId := 91083, caster := { baseCaster with unitAlive := false } }
  ]

def traces : List TraceDef :=
  [ { name := "smoke", steps := smokeSteps }
  , { name := "dead", steps := deadSteps }
  , { name := "control", steps := controlSteps }
  , { name := "known", steps := knownSteps }
  , { name := "slot", steps := slotSteps }
  , { name := "gcdcd", steps := gcdcdSteps }
  , { name := "shape", steps := shapeSteps }
  , { name := "power", steps := powerSteps }
  , { name := "reagent", steps := reagentSteps }
  , { name := "combo", steps := comboSteps }
  , { name := "aura20", steps := aura20Steps }
  , { name := "behind", steps := behindSteps }
  , { name := "downrank", steps := downrankSteps }
  , { name := "explicit", steps := explicitSteps }
  , { name := "range", steps := rangeSteps }
  , { name := "loot", steps := lootSteps }
  , { name := "resurrect", steps := resurrectSteps }
  , { name := "pet", steps := petSteps }
  , { name := "dest", steps := destSteps }
  , { name := "bounce", steps := bounceSteps }
  , { name := "modes", steps := modesSteps }
  , { name := "script", steps := scriptSteps }
  , { name := "av", steps := avSteps }
  , { name := "precedence", steps := precedenceSteps }
  , { name := "itemcast", steps := itemcastSteps }
  , { name := "triggered", steps := triggeredSteps }
  , { name := "deadgate", steps := deadgateSteps }
  ]

/-- The golden trace JSONL lines, IDs assigned sequentially from 0. -/
def gateGoldenLines : List String := withIds 0 (traceLines traces)

end AzerothSpec.GateGen


