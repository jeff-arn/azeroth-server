/-
Golden-TRACE generator over the threat-table model (slice JEF-386).

`lake exe oracle threat` prints one JSON object per line (JSONL) to stdout.
Each line pins one scripted threat op to the model's verdict and the FULL
post-step machine state:

  {"id":0,"fn":"thr_step",
   "in":{"side":"crate","trace":"calc-zero","step":0,"op":"calc",...},
   "lean":{"verdict":{...},"mgrs":[...],"hatedby":null}}

Schema notes (the Rust DRTs parse exactly this shape; keep them in sync):
`vmangos-rs/crates/mangos-threat/tests/threat_lean_oracle.rs` consumes the
`side = crate` lines; `vmangos-rs/crates/mangos-map/src/threat_trace_tests.rs`
consumes the `side = live` lines (one golden file, two harnesses — the SRP
slice's precedent, since the crate API is public but the live wiring is
`pub(crate)` in `mangos-map`).

* `"fn"` is always `thr_step`.
* `"in"` carries the step inputs. Common keys: `side` (`crate`/`live`),
  `trace` (scenario name), `step` (0-based index within the trace), `op`
  (operation name). Crate steps also carry `mgrs` (manager-owner roster),
  `hatedby` (hated-by owner, `-1` when the trace has no list), the full
  `host` descriptor (every `ThreatHost` answer fixed by lists plus the
  four modifier rationals, so the Rust `FakeHost` is built from the line
  itself — the harness asserts the host is identical on every step of a
  trace), and the op params. Live steps carry `units` (fixture snapshot),
  `holders` (aura-holder snapshot), `melee` (reach pairs), `factions`,
  and the op params; the harness cross-checks them against the real `Map`
  before running each op.
* Every `Rat` (inputs and outputs) uses `{"num": "I", "den": "D"}` with
  DECIMAL STRINGS (signed numerator, positive denominator). Every golden
  rational is exactly representable in `f32`, and every `f32` operation
  the Rust side performs on golden values is exact; the harnesses convert
  with an exact `num`/`den` → `f32` (`rat_to_f32_exact`, which fails loudly
  on an inexact value) and compare with `to_bits`. The one exception is
  named below.
* `"lean"` carries the verdict and the FULL post-step state: `verdict`
  (op-dependent: `{}` for pure transitions, `{"victim": N}` with `-1`
  for `none`, `{"rat": {...}}` for computed threat, query objects for
  lookups), `mgrs` (every trace manager: owner, current victim or `-1`,
  dirty flag, online/offline rows in list order with threat, temp
  modifier, online and accessible flags), and `hatedby` (owner plus
  attackers in link order, or `null`).
* Target `-1` means `none` wherever a victim is optional. Row order in
  `mgrs` follows the roster; row order inside a manager is list order
  (observable: creation appends, moves append, sort is stable).

Known divergence: IDEAL-THR-1. The model idealizes `f32` as exact `Rat`
(`Threat.lean` substrate: binary rounding is not modeled). At exact-integer
130% boundaries the `f32` product `1.3f32 * current` rounds to the float
just BELOW the integer, so Rust switches where the model continues the
scan. An integer sweep (currents 1..300, challengers 0..2*current) finds
exactly four such pairs, all on the ranged `> 1.3 * current` arm:
(90,117), (170,221), (180,234), (190,247). The `select-f32-130` trace
pins (90,117) as the allowlisted vector (model keeps the current victim,
Rust selects the challenger) with agreeing neighbors at 116 (both keep)
and 118 (both switch); the harness allowlists that single step by
predicate and fails if the divergence ever goes missing. The 11/10 arms
(keep, melee switch, coming-online dirty test) agree on the whole sweep,
as does the 100-current census (110/111/120/130/131). The other three
pairs share the mechanism and are documented here, not re-allowlisted.

Branch intent: the traces below step every modeled behavior with its
boundaries (clamp at zero, `-100` keeps / `-101` deletes, temp-modifier
zero asymmetry, taunt raise/fade roundtrips, offline appends, the exact
11/10 and 13/10 selection lines with and without melee reach, the
two-pass low-priority fallback, abort-before-validity, hated-by fan-outs
with missing tables, live liveness/positivity gates, heal class factors,
over-60 aura bumps, per-school products, the C'Thun newest-first head).
Each named EXC-THR-* divergence has at least one pinning step asserting
the modeled Rust side; the harnesses record a hit per pin and fail on an
empty list. No NaN appears anywhere (U-THR-1 stays out of the goldens).
-/

import AzerothSpec.Threat
import AzerothSpec.ExecuteGate
import AzerothSpec.Gen

namespace AzerothSpec.ThreatGen

open AzerothSpec.Threat
open AzerothSpec.ExecuteGate
open AzerothSpec.Gen

/-! ## JSON helpers (beyond `Gen`) -/

def jArr (xs : List String) : String :=
  "[" ++ joinWith "," xs ++ "]"

/-- `-1` renders `none`, a target renders itself. -/
def jOptNat : Option Nat → String
  | none => "-1"
  | some n => toString n

/-- A rational from an authored (numerator, denominator) pair.
Denominators are positive by authorship. -/
def qOf : Int × Nat → Rat
  | (n, d) => (n : Rat) / (d : Rat)

/-! ## Crate host descriptors -/

/-- Every `ThreatHost` answer fixed by finite data: gate lists (default
allow/open) plus the four modifier rationals. `spellmodAdd` adds to the
threat, `critMult` multiplies on crit, the total modifier maps `t` to
`t * totalMult + totalAdd`. -/
structure HostSpec where
  spellmodAdd : Int × Nat
  critMult : Int × Nat
  totalMult : Int × Nat
  totalAdd : Int × Nat
  reject : List Nat
  zeroed : List Nat
  directBlocked : List Nat
  gm : List Nat
  refreshOffline : List Nat
  petOwners : List (Nat × Nat)
  outOfArea : List Nat
  invalid : List Nat
  lowPriority : List Nat
  meleeReach : List Nat
  factions : List (Nat × Nat)

/-- The identity host: every gate open, every modifier neutral. -/
def idSpec : HostSpec :=
  { spellmodAdd := (0, 1), critMult := (1, 1),
    totalMult := (1, 1), totalAdd := (0, 1),
    reject := [], zeroed := [], directBlocked := [], gm := [],
    refreshOffline := [], petOwners := [], outOfArea := [],
    invalid := [], lowPriority := [], meleeReach := [],
    factions := [] }

def buildHost (s : HostSpec) : ThreatHost where
  spellmodThreat := fun _ _ t => t + qOf s.spellmodAdd
  critThreatMultiplier := fun _ _ => qOf s.critMult
  applyTotalThreatModifier :=
    fun _ t _ => t * qOf s.totalMult + qOf s.totalAdd
  addGate := fun _ victim isAssist =>
    if victim ∈ s.reject then .reject
    else if isAssist && victim ∈ s.zeroed then .zeroedAssist
    else .allow
  directGate := fun _ victim => !(victim ∈ s.directBlocked)
  isGamemasterPlayer := fun victim => victim ∈ s.gm
  refreshOnline := fun _ victim => !(victim ∈ s.refreshOffline)
  petOwners := s.petOwners
  outOfThreatArea := fun _ target => target ∈ s.outOfArea
  validAttackTarget := fun _ target => !(target ∈ s.invalid)
  lowPriorityTarget := fun _ target => target ∈ s.lowPriority
  canReachWithMelee := fun _ target => target ∈ s.meleeReach
  factionId := fun unit =>
    match s.factions.find? (fun row => row.1 = unit) with
    | some row => row.2
    | none => 0

def jPairList (xs : List (Nat × Nat)) : String :=
  jArr (xs.map fun p => "[" ++ toString p.1 ++ "," ++ toString p.2 ++ "]")

def jHost (s : HostSpec) : String :=
  jObj
    [ ("sa", jRat (qOf s.spellmodAdd)), ("cm", jRat (qOf s.critMult))
    , ("tm", jRat (qOf s.totalMult)), ("ta", jRat (qOf s.totalAdd))
    , ("reject", jArr (s.reject.map toString))
    , ("zeroed", jArr (s.zeroed.map toString))
    , ("direct_blocked", jArr (s.directBlocked.map toString))
    , ("gm", jArr (s.gm.map toString))
    , ("refresh_offline", jArr (s.refreshOffline.map toString))
    , ("pet_owners", jPairList s.petOwners)
    , ("out", jArr (s.outOfArea.map toString))
    , ("invalid", jArr (s.invalid.map toString))
    , ("low", jArr (s.lowPriority.map toString))
    , ("melee", jArr (s.meleeReach.map toString))
    , ("factions", jPairList s.factions) ]

/-! ## State rendering -/

def jRef (e : HostileRef) : String :=
  jObj
    [ ("target", toString e.target), ("threat", jRat e.threat)
    , ("temp", jRat e.tempModifier), ("online", jBool e.online)
    , ("accessible", jBool e.accessible) ]

def jManager (m : Manager) : String :=
  jObj
    [ ("owner", toString m.owner)
    , ("victim", jOptNat m.currentVictim)
    , ("dirty", jBool m.online.dirty)
    , ("online", jArr (m.online.entries.map jRef))
    , ("offline", jArr (m.offline.entries.map jRef)) ]

def jManagers (table : ManagerTable) : String :=
  jArr (table.map fun row => jManager row.2)

def jHatedByOpt : Option HatedBy → String
  | none => "null"
  | some h =>
      jObj
        [ ("owner", toString h.owner)
        , ("attackers", jArr (h.attackers.map toString)) ]

/-- Authored spell facts (`none` = no spell). -/
abbrev SpellOpt := Option ThreatSpell

def jSpellOpt : SpellOpt → String
  | none => "null"
  | some s =>
      jObj
        [ ("id", toString s.id), ("mask", toString s.schoolMask)
        , ("no_threat", jBool s.noThreat)
        , ("no_helpful", jBool s.noHelpfulThreat) ]

/-! ## Crate steps -/

/-- One crate op with its params. Amounts are authored (num, den)
pairs; `-1` victim means `none` where optional. -/
inductive CrateOp where
  | add (victim : Nat) (amt : Int × Nat) (crit : Bool)
    (mask : Nat) (spell : SpellOpt) (assist : Bool)
  | addSimple (victim : Nat) (amt : Int × Nat)
  | addDirect (victim : Nat) (amt : Int × Nat) (noNew : Bool)
  | pct (target : Nat) (percent : Int)
  | modifyPct (victim : Nat) (percent : Int)
  | setThreat (target : Nat) (level : Int × Nat)
  | setTemp (target : Nat) (level : Int × Nat)
  | setTempMod (target : Nat) (modifier : Int × Nat)
  | resetTemp (target : Nat)
  | taunt (taunter : Nat)
  | tauntFade (taunter : Nat)
  | setOnline (target : Nat) (online : Bool)
  | setAccess (target : Nat) (accessible : Bool)
  | refresh (target : Nat)
  | destroyed (target : Nat)
  | removeRef (target : Nat)
  | update
  | select
  | hostile
  | setVictim (victim : Option Nat)
  | setVictimIfCan (victim : Nat)
  | setDirty (dirty : Bool)
  | clear
  | calc (hated : Nat) (amt : Int × Nat) (crit : Bool)
    (mask : Nat) (spell : SpellOpt)
  | query (victim : Nat)
  | noteHater (attacker : Nat)
  | forgetHater (attacker : Nat)
  | assist (victim : Nat) (amt : Int × Nat) (spell : SpellOpt)
    (single : Bool)
  | pctAll (value : Int)
  | tempAll (amount : Int × Nat) (apply : Bool)
  | onlineAll (online : Bool)
  | onlineFor (attacker : Nat) (online : Bool)
  | updateTables
  | delRefs
  | delRefFor (attacker : Nat)
  | delRefFaction (faction : Nat)

def crateOpName : CrateOp → String
  | .add .. => "add"
  | .addSimple .. => "add_simple"
  | .addDirect .. => "add_direct"
  | .pct .. => "pct"
  | .modifyPct .. => "modify_pct"
  | .setThreat .. => "set"
  | .setTemp .. => "set_temp"
  | .setTempMod .. => "set_temp_mod"
  | .resetTemp .. => "reset_temp"
  | .taunt .. => "taunt"
  | .tauntFade .. => "taunt_fade"
  | .setOnline .. => "set_online"
  | .setAccess .. => "set_access"
  | .refresh .. => "refresh"
  | .destroyed .. => "destroyed"
  | .removeRef .. => "remove"
  | .update => "update"
  | .select => "select"
  | .hostile => "hostile"
  | .setVictim .. => "set_victim"
  | .setVictimIfCan .. => "set_victim_if_can"
  | .setDirty .. => "set_dirty"
  | .clear => "clear"
  | .calc .. => "calc"
  | .query .. => "query"
  | .noteHater .. => "note_hater"
  | .forgetHater .. => "forget_hater"
  | .assist .. => "assist"
  | .pctAll .. => "pct_all"
  | .tempAll .. => "temp_all"
  | .onlineAll .. => "online_all"
  | .onlineFor .. => "online_for"
  | .updateTables => "update_tables"
  | .delRefs => "del_refs"
  | .delRefFor .. => "del_ref_for"
  | .delRefFaction .. => "del_ref_faction"

structure CrateStep where
  mgr : Nat
  op : CrateOp

/-- Op params as JSON fields (the harness dispatches on `op`). -/
def jOpParams : CrateOp → List (String × String)
  | .add v a c m s as =>
      [ ("victim", toString v), ("amt", jRat (qOf a))
      , ("crit", jBool c), ("mask", toString m)
      , ("spell", jSpellOpt s), ("assist", jBool as) ]
  | .addSimple v a =>
      [("victim", toString v), ("amt", jRat (qOf a))]
  | .addDirect v a n =>
      [ ("victim", toString v), ("amt", jRat (qOf a))
      , ("no_new", jBool n) ]
  | .pct t p => [("target", toString t), ("percent", toString p)]
  | .modifyPct v p => [("victim", toString v), ("percent", toString p)]
  | .setThreat t l => [("target", toString t), ("level", jRat (qOf l))]
  | .setTemp t l => [("target", toString t), ("level", jRat (qOf l))]
  | .setTempMod t x => [("target", toString t), ("modifier", jRat (qOf x))]
  | .resetTemp t => [("target", toString t)]
  | .taunt t => [("taunter", toString t)]
  | .tauntFade t => [("taunter", toString t)]
  | .setOnline t o => [("target", toString t), ("online", jBool o)]
  | .setAccess t a => [("target", toString t), ("accessible", jBool a)]
  | .refresh t => [("target", toString t)]
  | .destroyed t => [("target", toString t)]
  | .removeRef t => [("target", toString t)]
  | .update => []
  | .select => []
  | .hostile => []
  | .setVictim v => [("victim", jOptNat v)]
  | .setVictimIfCan v => [("victim", toString v)]
  | .setDirty d => [("dirty", jBool d)]
  | .clear => []
  | .calc h a c m s =>
      [ ("hated", toString h), ("amt", jRat (qOf a))
      , ("crit", jBool c), ("mask", toString m)
      , ("spell", jSpellOpt s) ]
  | .query v => [("victim", toString v)]
  | .noteHater a => [("attacker", toString a)]
  | .forgetHater a => [("attacker", toString a)]
  | .assist v a s single =>
      [ ("victim", toString v), ("amt", jRat (qOf a))
      , ("spell", jSpellOpt s), ("single", jBool single) ]
  | .pctAll p => [("value", toString p)]
  | .tempAll a apply =>
      [("amount", jRat (qOf a)), ("apply", jBool apply)]
  | .onlineAll o => [("online", jBool o)]
  | .onlineFor a o => [("attacker", toString a), ("online", jBool o)]
  | .updateTables => []
  | .delRefs => []
  | .delRefFor a => [("attacker", toString a)]
  | .delRefFaction f => [("faction", toString f)]

/-! ## Crate fold -/

structure CrateState where
  table : ManagerTable
  hatedBy : Option HatedBy

def resolveManager (table : ManagerTable) (mgr : Nat) : Manager :=
  match lookupManager table mgr with
  | some m => m
  | none => newManager mgr

def jRefOpt : Option HostileRef → String
  | none => "null"
  | some e => jRef e

def jQueryVerdict (m : Manager) (victim : Nat) : String :=
  jObj
    [ ("threat_on", jRat (getThreat m victim false))
    , ("threat_off", jRat (getThreat m victim true))
    , ("ref_on", jRefOpt (referenceByTarget m victim))
    , ("ref_any", jRefOpt (findReference m victim))
    , ("most_hated",
        match mostHated m with | none => "-1" | some r => toString r.target)
    , ("empty", jBool (isThreatListEmpty m))
    , ("dirty", jBool (isDirty m)) ]

/-- One fold step: verdict JSON plus post-step state. Single-manager ops
run through `updateManager` on `step.mgr`; hated-by ops run on the
trace list (a missing list makes them a no-op, unreachable by
authorship). -/
def runCrateStep (host : ThreatHost) (st : CrateState)
    (step : CrateStep) : String × CrateState :=
  let onMgr (f : Manager → Manager) : CrateState :=
    { st with table := updateManager step.mgr f st.table }
  match step.op with
  | .add v a c m s as =>
      ("{}",
        onMgr fun mm =>
          addThreat host mm v (qOf a) c m s as)
  | .addSimple v a =>
      ("{}", onMgr fun mm => addThreatSimple host mm v (qOf a))
  | .addDirect v a n =>
      ("{}", onMgr fun mm => addThreatDirectly host mm v (qOf a) n)
  | .pct t p =>
      ("{}", onMgr fun mm => addThreatPercentTo host mm t p)
  | .modifyPct v p =>
      ("{}", onMgr fun mm => modifyThreatPercent host mm v p)
  | .setThreat t l =>
      ("{}", onMgr fun mm => setThreatOf host mm t (qOf l))
  | .setTemp t l =>
      ("{}", onMgr fun mm => setTempThreatOf host mm t (qOf l))
  | .setTempMod t x =>
      ("{}", onMgr fun mm => setTempModifierOf host mm t (qOf x))
  | .resetTemp t =>
      ("{}", onMgr fun mm => resetTempThreatOf host mm t)
  | .taunt t =>
      ("{}", onMgr fun mm => tauntApply host mm t)
  | .tauntFade t =>
      ("{}", onMgr fun mm => tauntFadeOut host mm t)
  | .setOnline t o =>
      ("{}", onMgr fun mm => setOnlineOfflineStateOf mm t o)
  | .setAccess t a =>
      ("{}", onMgr fun mm => setAccessibleStateOf mm t a)
  | .refresh t =>
      ("{}", onMgr fun mm => updateOnlineStatusOf host mm t)
  | .destroyed t =>
      ("{}", onMgr fun mm => onTargetDestroyed mm t)
  | .removeRef t =>
      ("{}", onMgr fun mm => removeReference mm t)
  | .update => ("{}", onMgr managerUpdate)
  | .select =>
      let v := selectNextVictim host (resolveManager st.table step.mgr)
      (jObj [("victim", jOptNat v)], st)
  | .hostile =>
      let (m', v) := getHostileTarget host (resolveManager st.table step.mgr)
      (jObj [("victim", jOptNat v)],
        { st with table := updateManager step.mgr (fun _ => m') st.table })
  | .setVictim v => ("{}", onMgr fun mm => setCurrentVictim mm v)
  | .setVictimIfCan v =>
      ("{}", onMgr fun mm => setCurrentVictimIfCan mm v)
  | .setDirty d => ("{}", onMgr fun mm => setDirty mm d)
  | .clear => ("{}", onMgr clearReferences)
  | .calc h a c m s =>
      (jObj [("rat", jRat (calcThreat host h (qOf a) c m s))], st)
  | .query v =>
      (jQueryVerdict (resolveManager st.table step.mgr) v, st)
  | .noteHater a =>
      ("{}",
        { st with
          hatedBy := st.hatedBy.map fun h => noteHater h a })
  | .forgetHater a =>
      ("{}",
        { st with
          hatedBy := st.hatedBy.map fun h => forgetHater h a })
  | .assist v a s single =>
      match st.hatedBy with
      | none => ("{}", st)
      | some h =>
          ("{}",
            { st with
              table :=
                hatedByThreatAssist host st.table h v (qOf a) s single })
  | .pctAll p =>
      match st.hatedBy with
      | none => ("{}", st)
      | some h =>
          ("{}",
            { st with
              table := addThreatPercentAll host st.table h p })
  | .tempAll a apply =>
      match st.hatedBy with
      | none => ("{}", st)
      | some h =>
          ("{}",
            { st with
              table := addTempThreatAll host st.table h (qOf a) apply })
  | .onlineAll o =>
      match st.hatedBy with
      | none => ("{}", st)
      | some h =>
          ("{}",
            { st with
              table := setOnlineOfflineStateAll st.table h o })
  | .onlineFor a o =>
      match st.hatedBy with
      | none => ("{}", st)
      | some h =>
          ("{}",
            { st with
              table := setOnlineOfflineStateFor st.table h a o })
  | .updateTables =>
      match st.hatedBy with
      | none => ("{}", st)
      | some h =>
          ("{}",
            { st with table := updateThreatTables host st.table h })
  | .delRefs =>
      match st.hatedBy with
      | none => ("{}", st)
      | some h =>
          let (t', h') := deleteReferences st.table h
          ("{}", { table := t', hatedBy := some h' })
  | .delRefFor a =>
      match st.hatedBy with
      | none => ("{}", st)
      | some h =>
          let (t', h') := deleteReferenceFor st.table h a
          ("{}", { table := t', hatedBy := some h' })
  | .delRefFaction f =>
      match st.hatedBy with
      | none => ("{}", st)
      | some h =>
          let (t', h') := deleteReferencesForFaction host st.table h f
          ("{}", { table := t', hatedBy := some h' })

structure CrateTrace where
  name : String
  mgrs : List Nat
  hatedBy : Option Nat
  host : HostSpec
  steps : List CrateStep

/-! ## Crate traces -/

/-- Manager owners and victim ids shared by the traces. -/
def MOB : Nat := 1
def VA : Nat := 10
def VB : Nat := 11
def VC : Nat := 12
def VD : Nat := 13
def M2 : Nat := 20
def M3 : Nat := 21
def M4 : Nat := 22

/-- Shorthand: a direct add on `MOB`. -/
def ad (victim : Nat) (amt : Int × Nat) : CrateStep :=
  ⟨MOB, .addDirect victim amt false⟩

/-- Shorthand: a simple add on `MOB`. -/
def as_ (victim : Nat) (amt : Int × Nat) : CrateStep :=
  ⟨MOB, .addSimple victim amt⟩

/-- Shorthand: a select verdict on `MOB`. -/
def sel : CrateStep := ⟨MOB, .select⟩

/-- Shorthand: a hostile select on `MOB`. -/
def hos : CrateStep := ⟨MOB, .hostile⟩

/-- No-threat spell facts (may only add to existing rows). -/
def spNT : SpellOpt :=
  some { id := 7, schoolMask := 32, noThreat := true, noHelpfulThreat := false }

/-- No-helpful-threat spell facts (assist fan-outs no-op). -/
def spNH : SpellOpt :=
  some { id := 7, schoolMask := 32, noThreat := false, noHelpfulThreat := true }

/-- Plain spell facts. -/
def spPl : SpellOpt :=
  some { id := 7, schoolMask := 32, noThreat := false, noHelpfulThreat := false }

/-- Modifier-rich host: spellmod +1, crit x2, total x1 +0 (the
`behaviour.rs` `FakeHost` shape, so order effects are visible). -/
def modSpec : HostSpec :=
  { idSpec with spellmodAdd := (1, 1), critMult := (2, 1) }

/-- Calculator host: spellmod +2, crit x2, total x2 +3 — every stage
observable in one result. -/
def calcSpec : HostSpec :=
  { idSpec with spellmodAdd := (2, 1), critMult := (2, 1), totalMult := (2, 1), totalAdd := (3, 1) }

def calcTraces : List CrateTrace :=
  [ { name := "calc-zero", mgrs := [MOB], hatedBy := none,
      host := calcSpec,
      steps :=
        [ ⟨MOB, .calc VA (0, 1) true 32 spPl⟩ ] }
  , { name := "calc-no-spell", mgrs := [MOB], hatedBy := none,
      host := calcSpec,
      -- No spell: total only, crit flag ignored: 10*2+3 = 23.
      steps :=
        [ ⟨MOB, .calc VA (10, 1) true 32 none⟩ ] }
  , { name := "calc-spell-nocrit", mgrs := [MOB], hatedBy := none,
      host := calcSpec,
      -- Spell, no crit: (10+2)*2+3 = 27.
      steps :=
        [ ⟨MOB, .calc VA (10, 1) false 32 spPl⟩ ] }
  , { name := "calc-spell-crit", mgrs := [MOB], hatedBy := none,
      host := calcSpec,
      -- Spell + crit: ((10+2)*2)*2+3 = 51; any other stage order
      -- gives a different value.
      steps :=
        [ ⟨MOB, .calc VA (10, 1) true 32 spPl⟩ ] }
  , { name := "calc-modshape", mgrs := [MOB], hatedBy := none,
      host := modSpec,
      -- FakeHost shape: spell+crit (10+1)*2 = 22, then identity
      -- total; plus the crit-ignored-without-spell arm.
      steps :=
        [ ⟨MOB, .calc VA (10, 1) true 32 spPl⟩
        , ⟨MOB, .calc VA (10, 1) true 32 none⟩ ] }
  ]

def entryTraces : List CrateTrace :=
  [ { name := "entry-clamp", mgrs := [MOB], hatedBy := none,
      host := idSpec,
      steps :=
        [ ad VA (10, 1), ad VA (-25, 1), ad VA (5, 1)
        , ⟨MOB, .query VA⟩ ] }
  , { name := "entry-missing", mgrs := [MOB], hatedBy := none,
      host := idSpec,
      -- Entry-scoped ops on a missing row are silent no-ops (the
      -- query verdict proves the table stayed empty).
      steps :=
        [ ⟨MOB, .pct VA 50⟩, ⟨MOB, .setThreat VA (9, 1)⟩
        , ⟨MOB, .setTemp VA (9, 1)⟩
        , ⟨MOB, .setTempMod VA (9, 1)⟩
        , ⟨MOB, .resetTemp VA⟩, ⟨MOB, .query VA⟩ ] }
  , { name := "entry-pet-chain", mgrs := [MOB], hatedBy := none,
      host := { idSpec with petOwners := [(VA, VB), (VB, VC)] },
      -- VA is VB's pet, VB is VC's pet: the positive add registers
      -- VB then VC at zero.
      steps :=
        [ ad VA (10, 1)
        , ⟨MOB, .query VB⟩, ⟨MOB, .query VC⟩ ] }
  , { name := "entry-pet-negative", mgrs := [MOB], hatedBy := none,
      host := { idSpec with petOwners := [(VA, VB)] },
      -- The negative add does not re-register the removed owner; the
      -- next positive add does.
      steps :=
        [ ad VA (10, 1), ⟨MOB, .removeRef VB⟩
        , ad VA (-5, 1), ⟨MOB, .query VB⟩
        , ad VA (5, 1), ⟨MOB, .query VB⟩ ] }
  , { name := "entry-pet-self-stop", mgrs := [MOB], hatedBy := none,
      host := { idSpec with petOwners := [(VA, MOB)] },
      -- The owner registers itself: the chain stops (no self row).
      steps := [ad VA (10, 1), ⟨MOB, .query MOB⟩] }
  , { name := "entry-pet-gm", mgrs := [MOB], hatedBy := none,
      host :=
        { idSpec with petOwners := [(VA, VB)], gm := [VB] },
      -- A created GM owner is forced offline after creation.
      steps := [ad VA (10, 1), ⟨MOB, .query VB⟩] }
  , { name := "entry-pet-reject", mgrs := [MOB], hatedBy := none,
      host :=
        { idSpec with petOwners := [(VA, VB)], reject := [VB] },
      -- A gate-rejected owner stops the chain (no VB row).
      steps := [ad VA (10, 1), ⟨MOB, .query VB⟩] }
  , { name := "dirty-quadrants", mgrs := [MOB], hatedBy := none,
      host := idSpec,
      steps :=
        [ ad VA (100, 1), ad VB (90, 1)
        , ⟨MOB, .setVictimIfCan VA⟩, ⟨MOB, .setDirty false⟩
        -- Raise current: clean.
        , ad VA (10, 1)
        -- Lower non-current: clean.
        , ad VB (-10, 1)
        -- Raise non-current: dirty.
        , ad VB (5, 1), ⟨MOB, .setDirty false⟩
        -- Lower current: dirty.
        , ad VA (-5, 1), ⟨MOB, .setDirty false⟩
        -- Zero delta: clean either way.
        , ad VB (0, 1), ad VA (0, 1) ] }
  , { name := "offline-refresh", mgrs := [MOB], hatedBy := none,
      host := idSpec,
      steps :=
        [ ad VA (50, 1), ad VB (40, 1)
        , ⟨MOB, .setOnline VA false⟩
        -- Refresh online: the add moves the row back (appended).
        , ad VA (10, 1) ] }
  , { name := "offline-stays", mgrs := [MOB], hatedBy := none,
      host := { idSpec with refreshOffline := [VA] },
      steps :=
        [ ad VA (50, 1), ad VB (40, 1)
        , ⟨MOB, .setOnline VA false⟩
        -- Refresh offline: threat applies, row stays offline.
        , ad VA (10, 1) ] }
  ]

def directTraces : List CrateTrace :=
  [ { name := "direct-create", mgrs := [MOB], hatedBy := none,
      host := idSpec,
      steps :=
        [ -- Negative first add still creates the row at clamped zero.
          ad VA (-30, 1)
          -- noNew: missing victims stay missing.
        , ⟨MOB, .addDirect VB (10, 1) true⟩
          -- Self and direct-blocked victims drop (blocked list is on
          -- the next trace; self drops here).
        , ⟨MOB, .addDirect MOB (10, 1) false⟩
        , ⟨MOB, .query VA⟩, ⟨MOB, .query VB⟩ ] }
  , { name := "direct-gates", mgrs := [MOB], hatedBy := none,
      host :=
        { idSpec with directBlocked := [VB], gm := [VC] },
      steps :=
        [ ⟨MOB, .addDirect VB (10, 1) false⟩
        , ⟨MOB, .addDirect VC (10, 1) false⟩
        , ⟨MOB, .query VB⟩, ⟨MOB, .query VC⟩ ] }
  , { name := "direct-offline-row", mgrs := [MOB], hatedBy := none,
      host := idSpec,
      -- The direct add finds the offline row (no creation, refresh
      -- moves it back online).
      steps :=
        [ ad VA (50, 1), ⟨MOB, .setOnline VA false⟩
        , ad VA (10, 1) ] }
  , { name := "gated-reject", mgrs := [MOB], hatedBy := none,
      host := { idSpec with reject := [VA] },
      steps :=
        [ as_ VA (100, 1)
        , ⟨MOB, .add VA (100, 1) false 0 none false⟩
        , ⟨MOB, .query VA⟩ ] }
  , { name := "gated-zeroed-assist", mgrs := [MOB], hatedBy := none,
      host := { idSpec with zeroed := [VA, VB] },
      steps :=
        [ -- Zeroed assist still CREATES the row at zero threat.
          ⟨MOB, .add VA (100, 1) false 0 none true⟩
          -- Without the assist flag the same victim proceeds fully.
        , ⟨MOB, .add VB (100, 1) false 0 none false⟩
        , ⟨MOB, .query VA⟩, ⟨MOB, .query VB⟩ ] }
  , { name := "gated-no-threat", mgrs := [MOB], hatedBy := none,
      host := modSpec,
      -- A no-threat spell cannot create a row but adds (with spell
      -- mods: 10+1) to an existing one.
      steps :=
        [ ⟨MOB, .add VA (10, 1) false 32 spNT false⟩
        , ⟨MOB, .query VA⟩
        , ad VA (5, 1)
        , ⟨MOB, .add VA (10, 1) false 32 spNT false⟩ ] }
  , { name := "gated-calc-compose", mgrs := [MOB], hatedBy := none,
      host := modSpec,
      -- The gated add threads calc: spell+crit (10+1)*2 = 22 lands
      -- in the created row.
      steps :=
        [ ⟨MOB, .add VA (10, 1) true 32 spPl false⟩
        , ⟨MOB, .query VA⟩ ] }
  , { name := "simple-defaults", mgrs := [MOB], hatedBy := none,
      host := modSpec,
      -- The simple add carries no spell: only the total modifier
      -- runs (identity here), even with crit-capable mods present.
      steps := [as_ VA (10, 1), ⟨MOB, .query VA⟩] }
  ]

def percentTraces : List CrateTrace :=
  [ { name := "pct-basic", mgrs := [MOB], hatedBy := none,
      host := idSpec,
      steps :=
        [ ad VA (100, 1)
        , ⟨MOB, .pct VA 50⟩
        , ⟨MOB, .pct VA (-50)⟩
        , ⟨MOB, .query VA⟩ ] }
  , { name := "pct-neg100", mgrs := [MOB], hatedBy := none,
      host := idSpec,
      -- Exactly -100 lands on exact zero and keeps the row.
      steps :=
        [ ad VA (100, 1), ⟨MOB, .pct VA (-100)⟩
        , ⟨MOB, .query VA⟩ ] }
  , { name := "pct-missing", mgrs := [MOB], hatedBy := none,
      host := idSpec,
      steps :=
        [ ⟨MOB, .pct VA (-200)⟩, ⟨MOB, .query VA⟩ ] }
  , { name := "modify-online-only", mgrs := [MOB], hatedBy := none,
      host := idSpec,
      -- Offline and missing victims are untouched at every percent.
      steps :=
        [ ad VA (100, 1), ⟨MOB, .setOnline VA false⟩
        , ⟨MOB, .modifyPct VA (-200)⟩
        , ⟨MOB, .modifyPct VB (-200)⟩
        , ⟨MOB, .query VA⟩ ] }
  , { name := "modify-delete", mgrs := [MOB], hatedBy := none,
      host := idSpec,
      -- Below -100 removes the online row (current forgotten,
      -- dirty); exactly -100 keeps it at zero.
      steps :=
        [ ad VA (100, 1), ad VB (50, 1)
        , ⟨MOB, .setVictimIfCan VA⟩, ⟨MOB, .setDirty false⟩
        , ⟨MOB, .modifyPct VA (-100)⟩
        , ⟨MOB, .modifyPct VB (-101)⟩
        , ⟨MOB, .query VA⟩, ⟨MOB, .query VB⟩ ] }
  ]

def tempTraces : List CrateTrace :=
  [ { name := "set-level", mgrs := [MOB], hatedBy := none,
      host := idSpec,
      -- Set-to-level clamps through the computed delta.
      steps :=
        [ ad VA (100, 1)
        , ⟨MOB, .setThreat VA (30, 1)⟩
        , ⟨MOB, .setThreat VA (-50, 1)⟩
        , ⟨MOB, .query VA⟩ ] }
  , { name := "set-temp-roundtrip", mgrs := [MOB], hatedBy := none,
      host := idSpec,
      steps :=
        [ ad VA (100, 1)
        , ⟨MOB, .setTemp VA (25, 1)⟩
        , ⟨MOB, .resetTemp VA⟩ ] }
  , { name := "set-temp-clamped", mgrs := [MOB], hatedBy := none,
      host := idSpec,
      -- The stored modifier keeps its pre-clamp value (-15), so the
      -- reset lands on 15, not the original 10.
      steps :=
        [ ad VA (10, 1)
        , ⟨MOB, .setTemp VA (-5, 1)⟩
        , ⟨MOB, .resetTemp VA⟩ ] }
  , { name := "temp-zero-asymmetry", mgrs := [MOB], hatedBy := none,
      host := { idSpec with petOwners := [(VA, VB)] },
      -- setTemp with a zero modifier skips the entry update: the
      -- offline row stays offline and no pet row appears. The raw
      -- setTempMod with zero RUNS the update: relink plus pet hook.
      -- (The opening add already registers VB once, so it is removed
      -- before the zero-modifier probes.)
      steps :=
        [ ad VA (10, 1), ⟨MOB, .removeRef VB⟩
        , ⟨MOB, .setOnline VA false⟩
        , ⟨MOB, .setTemp VA (10, 1)⟩
        , ⟨MOB, .query VA⟩, ⟨MOB, .query VB⟩
        , ⟨MOB, .setTempMod VA (0, 1)⟩
        , ⟨MOB, .query VA⟩, ⟨MOB, .query VB⟩ ] }
  , { name := "reset-zero-noop", mgrs := [MOB], hatedBy := none,
      host := { idSpec with petOwners := [(VA, VB)] },
      -- Reset with no stored modifier does nothing at all: the
      -- offline row stays offline and no pet row appears.
      steps :=
        [ ad VA (10, 1), ⟨MOB, .removeRef VB⟩
        , ⟨MOB, .setOnline VA false⟩
        , ⟨MOB, .resetTemp VA⟩
        , ⟨MOB, .query VA⟩, ⟨MOB, .query VB⟩ ] }
  ]

def tauntTraces : List CrateTrace :=
  [ { name := "taunt-raise", mgrs := [MOB], hatedBy := none,
      host := idSpec,
      steps :=
        [ ad VA (100, 1), ad VB (40, 1)
        , ⟨MOB, .setVictimIfCan VA⟩
        , ⟨MOB, .taunt VB⟩
        , ⟨MOB, .query VB⟩ ] }
  , { name := "taunt-second-noop", mgrs := [MOB], hatedBy := none,
      host := idSpec,
      -- A second taunt while one is active is a no-op even after the
      -- current victim grew past the taunter.
      steps :=
        [ ad VA (100, 1), ad VB (40, 1)
        , ⟨MOB, .setVictimIfCan VA⟩
        , ⟨MOB, .taunt VB⟩
        , ad VA (50, 1)
        , ⟨MOB, .taunt VB⟩
        , ⟨MOB, .query VB⟩ ] }
  , { name := "taunt-noops", mgrs := [MOB], hatedBy := none,
      host := idSpec,
      steps :=
        [ ad VA (100, 1), ad VB (40, 1)
        -- Missing row: no-op.
        , ⟨MOB, .taunt VC⟩
        -- No current victim: no-op.
        , ⟨MOB, .taunt VB⟩
        , ⟨MOB, .setVictimIfCan VA⟩
        -- Taunter already at/above the current level: no-op.
        , ⟨MOB, .taunt VA⟩
        -- Offline taunter (online lookup only): no-op.
        , ⟨MOB, .setOnline VB false⟩
        , ⟨MOB, .taunt VB⟩
        , ⟨MOB, .query VB⟩ ] }
  , { name := "taunt-fade-roundtrip", mgrs := [MOB], hatedBy := none,
      host := idSpec,
      steps :=
        [ ad VA (100, 1), ad VB (40, 1)
        , ⟨MOB, .setVictimIfCan VA⟩
        , ⟨MOB, .taunt VB⟩
        , ⟨MOB, .tauntFade VB⟩
        , ⟨MOB, .query VB⟩ ] }
  , { name := "taunt-fade-after-damage", mgrs := [MOB], hatedBy := none,
      host := idSpec,
      -- Intervening damage survives the fade (100 + 30 - 60 = 70).
      steps :=
        [ ad VA (100, 1), ad VB (40, 1)
        , ⟨MOB, .setVictimIfCan VA⟩
        , ⟨MOB, .taunt VB⟩
        , ad VB (30, 1)
        , ⟨MOB, .tauntFade VB⟩
        , ⟨MOB, .query VB⟩ ] }
  , { name := "taunt-fade-after-loss", mgrs := [MOB], hatedBy := none,
      host := idSpec,
      -- The clamped loss (100 - 150 -> 0) does not restore through
      -- the fade (0 - 60 clamps at 0); the temp clears regardless.
      steps :=
        [ ad VA (100, 1), ad VB (40, 1)
        , ⟨MOB, .setVictimIfCan VA⟩
        , ⟨MOB, .taunt VB⟩
        , ad VB (-150, 1)
        , ⟨MOB, .tauntFade VB⟩
        , ⟨MOB, .query VB⟩ ] }
  , { name := "taunt-fade-offline-noop", mgrs := [MOB], hatedBy := none,
      host := idSpec,
      -- Fade needs an online row: the offline taunter keeps its
      -- stored temp through the fade.
      steps :=
        [ ad VA (100, 1), ad VB (40, 1)
        , ⟨MOB, .setVictimIfCan VA⟩
        , ⟨MOB, .taunt VB⟩
        , ⟨MOB, .setOnline VB false⟩
        , ⟨MOB, .tauntFade VB⟩
        , ⟨MOB, .query VB⟩ ] }
  ]

def onlineTraces : List CrateTrace :=
  [ { name := "offline-move", mgrs := [MOB], hatedBy := none,
      host := idSpec,
      steps :=
        [ ad VA (100, 1), ad VB (90, 1), ad VC (80, 1)
        , ⟨MOB, .setVictimIfCan VA⟩, ⟨MOB, .setDirty false⟩
        -- Going offline forgets the current victim (dirty),
        -- appends to the offline end, and clears accessibility.
        , ⟨MOB, .setOnline VA false⟩
        , ⟨MOB, .setOnline VB false⟩
        , ⟨MOB, .query VA⟩ ] }
  , { name := "online-append", mgrs := [MOB], hatedBy := none,
      host := idSpec,
      steps :=
        [ ad VA (100, 1), ad VB (90, 1), ad VC (80, 1)
        , ⟨MOB, .setOnline VA false⟩
        , ⟨MOB, .setVictimIfCan VB⟩, ⟨MOB, .setDirty false⟩
        -- Coming online appends at the online end; 100 > 1.1 * 90
        -- marks dirty.
        , ⟨MOB, .setOnline VA true⟩ ] }
  , { name := "online-dirty-clean", mgrs := [MOB], hatedBy := none,
      host := idSpec,
      -- The coming-online dirty test is strict against 11/10 of the
      -- current victim: exactly 110 vs 100 stays clean.
      steps :=
        [ ad VA (100, 1), ad VB (110, 1)
        , ⟨MOB, .setOnline VB false⟩
        , ⟨MOB, .setVictimIfCan VA⟩, ⟨MOB, .setDirty false⟩
        , ⟨MOB, .setOnline VB true⟩ ] }
  , { name := "online-dirty-mark", mgrs := [MOB], hatedBy := none,
      host := idSpec,
      -- 111 vs 100 marks dirty.
      steps :=
        [ ad VA (100, 1), ad VB (111, 1)
        , ⟨MOB, .setOnline VB false⟩
        , ⟨MOB, .setVictimIfCan VA⟩, ⟨MOB, .setDirty false⟩
        , ⟨MOB, .setOnline VB true⟩ ] }
  , { name := "online-same-noop", mgrs := [MOB], hatedBy := none,
      host := idSpec,
      steps :=
        [ ad VA (100, 1), ⟨MOB, .setDirty false⟩
        , ⟨MOB, .setOnline VA true⟩
        , ⟨MOB, .setOnline VC true⟩ ] }
  , { name := "refresh-flags", mgrs := [MOB], hatedBy := none,
      host := idSpec,
      -- Refresh writes accessible=false even when the row stays
      -- online (P-THR-27).
      steps :=
        [ ad VA (100, 1)
        , ⟨MOB, .refresh VA⟩
        , ⟨MOB, .query VA⟩ ] }
  , { name := "refresh-missing", mgrs := [MOB], hatedBy := none,
      host := idSpec,
      steps :=
        [ ⟨MOB, .refresh VA⟩, ⟨MOB, .setAccess VA true⟩
        , ⟨MOB, .query VA⟩ ] }
  , { name := "destroyed-kept", mgrs := [MOB], hatedBy := none,
      host := idSpec,
      -- Destruction moves the row offline and keeps it.
      steps :=
        [ ad VA (100, 1), ad VB (90, 1)
        , ⟨MOB, .setVictimIfCan VA⟩
        , ⟨MOB, .destroyed VA⟩
        , ⟨MOB, .query VA⟩ ] }
  , { name := "remove-effects", mgrs := [MOB], hatedBy := none,
      host := idSpec,
      steps :=
        [ ad VA (100, 1), ad VB (50, 1), ad VC (25, 1)
        , ⟨MOB, .setVictimIfCan VA⟩, ⟨MOB, .setDirty false⟩
        -- Non-current removal: victim kept, clean.
        , ⟨MOB, .removeRef VB⟩
        -- Current removal from the OFFLINE container still forgets
        -- and dirties (the unchecked victim store re-arms the
        -- current victim while the row is offline).
        , ⟨MOB, .setOnline VA false⟩
        , ⟨MOB, .setVictim (some VA)⟩, ⟨MOB, .setDirty false⟩
        , ⟨MOB, .removeRef VA⟩
        -- Missing removal: no-op.
        , ⟨MOB, .removeRef VD⟩ ] }
  ]

def sortTraces : List CrateTrace :=
  [ { name := "sort-desc-stable", mgrs := [MOB], hatedBy := none,
      host := idSpec,
      -- Stable descending: C first, then the 50-tie in creation
      -- order (A, B, D).
      steps :=
        [ ad VA (50, 1), ad VB (50, 1)
        , ad VC (80, 1), ad VD (50, 1)
        , ⟨MOB, .setDirty true⟩, ⟨MOB, .update⟩ ] }
  , { name := "sort-clean-short", mgrs := [MOB], hatedBy := none,
      host := idSpec,
      steps :=
        [ ad VA (1, 1), ad VB (99, 1)
        -- Clean containers are untouched (order stays A, B).
        , ⟨MOB, .update⟩
        -- mostHated reads the raw head, not the max.
        , ⟨MOB, .query VA⟩
        -- A dirty single-row container clears without sorting.
        , ⟨MOB, .removeRef VB⟩, ⟨MOB, .setDirty true⟩
        , ⟨MOB, .update⟩ ] }
  ]

/-- Victim-selection census trace: current VA at 100, challenger VB at
`ch`, sorted before the verdict. -/
def vsTrace (name : String) (ch : Int × Nat) (melee : Bool) : CrateTrace :=
  { name := name, mgrs := [MOB], hatedBy := none,
    host :=
      if melee then { idSpec with meleeReach := [VB] } else idSpec,
    steps :=
      [ ad VA (100, 1), ad VB ch
      , ⟨MOB, .setVictimIfCan VA⟩, ⟨MOB, .update⟩, sel ] }

def selectTraces : List CrateTrace :=
  [ vsTrace "select-ranged-110" (110, 1) false
  , vsTrace "select-ranged-111" (111, 1) false
  , vsTrace "select-ranged-120" (120, 1) false
  , vsTrace "select-ranged-130" (130, 1) false
  , vsTrace "select-ranged-131" (131, 1) false
  , vsTrace "select-melee-110" (110, 1) true
  , vsTrace "select-melee-111" (111, 1) true
  , vsTrace "select-melee-120" (120, 1) true
  , vsTrace "select-melee-130" (130, 1) true
  , vsTrace "select-melee-131" (131, 1) true
  , { name := "select-unsorted-current-first", mgrs := [MOB],
      hatedBy := none, host := idSpec,
      -- No sort: the current row sits first and wins immediately,
      -- although VB threatens more.
      steps :=
        [ ad VA (100, 1), ad VB (140, 1)
        , ⟨MOB, .setVictimIfCan VA⟩, sel ] }
  , { name := "select-unsorted-challenger-first", mgrs := [MOB],
      hatedBy := none, host := idSpec,
      -- No sort: VB first at 140 wins at range without any update.
      steps :=
        [ ad VB (140, 1), ad VA (100, 1)
        , ⟨MOB, .setVictimIfCan VA⟩, sel ] }
  , { name := "select-no-current", mgrs := [MOB],
      hatedBy := none, host := idSpec,
      -- No current victim: the first valid row wins after the sort.
      steps :=
        [ ad VB (90, 1), ad VA (100, 1)
        , ⟨MOB, .update⟩, sel ] }
  , { name := "select-empty", mgrs := [MOB],
      hatedBy := none, host := idSpec, steps := [sel] }
  , { name := "select-invalid-current", mgrs := [MOB],
      hatedBy := none, host := { idSpec with invalid := [VA] },
      -- The invalid current drops mid-scan; VB wins freely.
      steps :=
        [ ad VA (100, 1), ad VB (90, 1)
        , ⟨MOB, .setVictimIfCan VA⟩, ⟨MOB, .update⟩, sel ] }
  , { name := "select-all-invalid", mgrs := [MOB],
      hatedBy := none, host := { idSpec with invalid := [VA, VB] },
      steps :=
        [ ad VA (100, 1), ad VB (90, 1)
        , ⟨MOB, .setVictimIfCan VA⟩, ⟨MOB, .update⟩, sel ] }
  , { name := "select-invalid-kept", mgrs := [MOB],
      hatedBy := none, host := { idSpec with invalid := [VB] },
      -- The invalid non-current is skipped; the current victim wins.
      steps :=
        [ ad VB (140, 1), ad VA (100, 1)
        , ⟨MOB, .setVictimIfCan VA⟩, ⟨MOB, .update⟩, sel ] }
  , { name := "select-low-skipped", mgrs := [MOB],
      hatedBy := none, host := { idSpec with lowPriority := [VA] },
      -- Low-priority top skipped on pass one; VB wins.
      steps :=
        [ ad VA (200, 1), ad VB (90, 1)
        , ⟨MOB, .update⟩, sel ] }
  , { name := "select-low-only", mgrs := [MOB],
      hatedBy := none, host := { idSpec with lowPriority := [VA] },
      -- The only row is low priority: pass two picks it.
      steps := [ad VA (200, 1), ⟨MOB, .update⟩, sel] }
  , { name := "select-low-current", mgrs := [MOB],
      hatedBy := none, host := { idSpec with lowPriority := [VA] },
      -- Low-priority current drops from comparison on pass one, so
      -- VB wins immediately instead of losing the 110% rule.
      steps :=
        [ ad VA (200, 1), ad VB (150, 1)
        , ⟨MOB, .setVictimIfCan VA⟩, ⟨MOB, .update⟩, sel ] }
  , { name := "select-abort", mgrs := [MOB],
      hatedBy := none, host := { idSpec with outOfArea := [VA] },
      -- The out-of-area front row aborts the whole selection.
      steps :=
        [ ad VA (100, 1), ad VB (90, 1)
        , ⟨MOB, .setVictimIfCan VB⟩, ⟨MOB, .update⟩, sel ] }
  , { name := "select-abort-before-validity", mgrs := [MOB],
      hatedBy := none,
      host := { idSpec with outOfArea := [VA], invalid := [VA] },
      -- The front row is both out-of-area and invalid: the area test
      -- runs first and aborts (a skip would have picked VB).
      steps :=
        [ ad VA (100, 1), ad VB (90, 1)
        , ⟨MOB, .update⟩, sel ] }
  , { name := "select-f32-116", mgrs := [MOB],
      hatedBy := none, host := idSpec,
      -- IDEAL-THR-1 neighbor: 116 vs 90 keeps on both sides.
      steps :=
        [ ad VA (90, 1), ad VB (116, 1)
        , ⟨MOB, .setVictimIfCan VA⟩, ⟨MOB, .update⟩, sel ] }
  , { name := "select-f32-130", mgrs := [MOB],
      hatedBy := none, host := idSpec,
      -- IDEAL-THR-1 allowlisted vector: the model keeps VA (117 is
      -- not strictly past exact 13/10 * 90); Rust switches to VB
      -- (1.3f32 * 90 rounds just below 117). The harness asserts the
      -- divergence and fails if it ever goes missing.
      steps :=
        [ ad VA (90, 1), ad VB (117, 1)
        , ⟨MOB, .setVictimIfCan VA⟩, ⟨MOB, .update⟩, sel ] }
  , { name := "select-f32-118", mgrs := [MOB],
      hatedBy := none, host := idSpec,
      -- IDEAL-THR-1 neighbor: 118 vs 90 switches on both sides.
      steps :=
        [ ad VA (90, 1), ad VB (118, 1)
        , ⟨MOB, .setVictimIfCan VA⟩, ⟨MOB, .update⟩, sel ] }
  , { name := "hostile-switch", mgrs := [MOB],
      hatedBy := none, host := idSpec,
      -- getHostileTarget sorts when dirty, selects, and remembers.
      steps :=
        [ ad VA (100, 1), ad VB (90, 1)
        , ⟨MOB, .setVictimIfCan VA⟩
        , ad VB (50, 1), hos
        , ⟨MOB, .query VB⟩ ] }
  , { name := "hostile-none", mgrs := [MOB],
      hatedBy := none, host := { idSpec with invalid := [VA, VB] },
      -- A `none` result is remembered too.
      steps :=
        [ ad VA (100, 1), ad VB (90, 1)
        , ⟨MOB, .setVictimIfCan VA⟩, hos ] }
  ]

def lookupTraces : List CrateTrace :=
  [ { name := "query-pins", mgrs := [MOB], hatedBy := none,
      host := idSpec,
      steps :=
        [ ad VA (1, 1), ad VB (99, 1)
        , ⟨MOB, .setOnline VB false⟩
        , ⟨MOB, .query VA⟩
        , ⟨MOB, .query VB⟩
        , ⟨MOB, .query VC⟩ ] }
  , { name := "victim-unchecked", mgrs := [MOB],
      hatedBy := none, host := idSpec,
      -- EXC-THR-15: any GUID stores, even one with no row anywhere.
      -- Selection then resolves it to no-current.
      steps :=
        [ ad VA (100, 1)
        , ⟨MOB, .setVictim (some VD)⟩, sel ] }
  , { name := "victim-if-can", mgrs := [MOB],
      hatedBy := none, host := idSpec,
      steps :=
        [ ad VA (100, 1), ⟨MOB, .setOnline VA false⟩
        -- Offline row: refused.
        , ⟨MOB, .setVictimIfCan VA⟩
        -- Missing row: refused.
        , ⟨MOB, .setVictimIfCan VB⟩
        -- Online row: stored.
        , ad VB (50, 1), ⟨MOB, .setVictimIfCan VB⟩ ] }
  , { name := "clear-keeps-dirty", mgrs := [MOB],
      hatedBy := none, host := idSpec,
      -- Clear empties both containers and forgets the victim but
      -- leaves the dirty flags untouched.
      steps :=
        [ ad VA (100, 1), ad VB (90, 1)
        , ⟨MOB, .setOnline VB false⟩
        , ⟨MOB, .setVictimIfCan VA⟩
        , ⟨MOB, .clear⟩ ] }
  ]

/-- Shorthand: seed a VA row on another manager. -/
def seed (mgr : Nat) (amt : Int × Nat) : CrateStep :=
  ⟨mgr, .addDirect VA amt false⟩

/-- Shorthand: a note-hater step (manager field unused). -/
def note (attacker : Nat) : CrateStep := ⟨MOB, .noteHater attacker⟩

def hatedByTraces : List CrateTrace :=
  [ { name := "hb-sync", mgrs := [M2, M3], hatedBy := some VA,
      host := idSpec,
      steps :=
        [ note M2, note M2, note M3
        , ⟨MOB, .forgetHater M2⟩
        , ⟨MOB, .forgetHater M4⟩ ] }
  , { name := "hb-assist-divide", mgrs := [M2, M3, M4],
      hatedBy := some VA, host := idSpec,
      steps :=
        [ seed M2 (10, 1), seed M3 (10, 1), seed M4 (10, 1)
        , note M2, note M3, note M4
        -- 90 split over 3 haters: VB +30 on each.
        , ⟨MOB, .assist VB (90, 1) none false⟩
        -- Single-target: no division, +90 on each.
        , ⟨MOB, .assist VB (90, 1) none true⟩ ] }
  , { name := "hb-assist-gates", mgrs := [M2, M3],
      hatedBy := some VA, host := idSpec,
      steps :=
        [ seed M2 (10, 1), seed M3 (10, 1)
        , note M2, note M3
        -- No-helpful-threat: nothing happens.
        , ⟨MOB, .assist VB (90, 1) spNH false⟩ ] }
  , { name := "hb-assist-empty", mgrs := [M2, M3],
      hatedBy := some VA, host := idSpec,
      -- An empty attacker list assists nothing (no VB rows).
      steps :=
        [ seed M2 (10, 1), seed M3 (10, 1)
        , ⟨MOB, .assist VB (90, 1) none false⟩ ] }
  , { name := "hb-assist-zero", mgrs := [M2, M3],
      hatedBy := some VA, host := idSpec,
      -- EXC-THR-13 crate side: a zero assist still LINKS the victim
      -- at zero threat on every hater.
      steps :=
        [ seed M2 (10, 1), seed M3 (10, 1)
        , note M2, note M3
        , ⟨MOB, .assist VC (0, 1) none false⟩ ] }
  , { name := "hb-assist-missing-table", mgrs := [M2, M3],
      hatedBy := some VA, host := idSpec,
      -- Attacker 99 has no table and is skipped silently.
      steps :=
        [ seed M2 (10, 1), seed M3 (10, 1)
        , note M2, note 99, note M3
        , ⟨MOB, .assist VB (90, 1) none false⟩ ] }
  , { name := "hb-pct-all", mgrs := [M2, M3],
      hatedBy := some VA, host := idSpec,
      steps :=
        [ seed M2 (20, 1), seed M3 (20, 1)
        , note M2, note M3
        , ⟨MOB, .pctAll 100⟩
        , ⟨MOB, .pctAll (-100)⟩ ] }
  , { name := "hb-temp-lifecycle", mgrs := [M2, M3],
      hatedBy := some VA, host := idSpec,
      steps :=
        [ seed M2 (20, 1), seed M3 (20, 1)
        , note M2, note M3
        , ⟨MOB, .tempAll (-5, 1) true⟩
        , ⟨MOB, .tempAll (-5, 1) true⟩
        , ⟨MOB, .tempAll (0, 1) false⟩ ] }
  , { name := "hb-online", mgrs := [M2, M3],
      hatedBy := some VA, host := idSpec,
      steps :=
        [ seed M2 (20, 1), seed M3 (20, 1)
        , note M2, note M3
        , ⟨MOB, .onlineAll false⟩
        , ⟨MOB, .onlineFor M2 true⟩ ] }
  , { name := "hb-update-tables", mgrs := [M2, M3],
      hatedBy := some VA, host := idSpec,
      steps :=
        [ seed M2 (20, 1), seed M3 (20, 1)
        , note M2, note M3
        , ⟨MOB, .onlineAll false⟩
        , ⟨MOB, .updateTables⟩
        , ⟨M2, .query VA⟩ ] }
  , { name := "hb-del-refs", mgrs := [M2, M3],
      hatedBy := some VA, host := idSpec,
      steps :=
        [ seed M2 (20, 1), seed M3 (20, 1)
        , note M2, note M3
        , ⟨MOB, .delRefs⟩ ] }
  , { name := "hb-del-ref-for", mgrs := [M2, M3],
      hatedBy := some VA, host := idSpec,
      -- Forgetting runs even for the table-less attacker 99.
      steps :=
        [ seed M2 (20, 1), seed M3 (20, 1)
        , note M2, note 99, note M3
        , ⟨MOB, .delRefFor 99⟩
        , ⟨MOB, .delRefFor M3⟩ ] }
  , { name := "hb-del-ref-faction", mgrs := [M2, M3, M4],
      hatedBy := some VA,
      host := { idSpec with factions := [(M2, 7), (99, 7)] },
      -- Faction 7: M2's row removed and forgotten; the table-less
      -- 99 still leaves the list; M3/M4 kept in order.
      steps :=
        [ seed M2 (20, 1), seed M3 (20, 1), seed M4 (20, 1)
        , note M2, note M3, note M4, note 99
        , ⟨MOB, .delRefFaction 7⟩ ] }
  ]

def crateTraces : List CrateTrace :=
  calcTraces ++ entryTraces ++ directTraces ++ percentTraces
    ++ tempTraces ++ tauntTraces ++ onlineTraces ++ sortTraces
    ++ selectTraces ++ lookupTraces ++ hatedByTraces

/-! ## Crate line assembly -/

def initCrateState (t : CrateTrace) : CrateState :=
  { table := t.mgrs.map fun o => (o, newManager o),
    hatedBy := t.hatedBy.map newHatedBy }

def crateStepLine (t : CrateTrace) (idx : Nat) (st : CrateState)
    (s : CrateStep) :
    (String × String × String) × CrateState :=
  let host := buildHost t.host
  let (verdict, st') := runCrateStep host st s
  let inj := jObj
    ([ ("side", jStr "crate"), ("trace", jStr t.name)
      , ("step", toString idx), ("mgr", toString s.mgr)
      , ("op", jStr (crateOpName s.op))
      , ("mgrs", jArr (t.mgrs.map toString))
      , ("hatedby", jOptNat t.hatedBy), ("host", jHost t.host) ]
      ++ jOpParams s.op)
  let outj := jObj
    [ ("verdict", verdict), ("mgrs", jManagers st'.table)
    , ("hatedby", jHatedByOpt st'.hatedBy) ]
  (("thr_step", inj, outj), st')

def crateLines : List CrateTrace → List (String × String × String)
  | [] => []
  | t :: rest =>
      let (_, lines, _) := t.steps.foldl
        (fun (acc : Nat × List (String × String × String) × CrateState) s =>
          let (idx, ls, st) := acc
          let (line, st') := crateStepLine t idx st s
          (idx + 1, ls ++ [line], st'))
        (0, [], initCrateState t)
      lines ++ crateLines rest

/-! ## Live fixtures -/

/-- One fixture unit as the live fold sees it. Positions are exact
integers (the harness spawns at these coords and cross-checks them);
`present = false` units are never spawned (no position, not alive —
the EXC-THR-6/7 position-absence arm). -/
structure LiveUnit where
  idx : Nat
  present : Bool
  isPlayer : Bool
  alive : Bool
  x : Int
  y : Int
  z : Int
  cls : Nat
  level : Nat
  faction : Nat
  basic : Bool

/-- One flattened holder effect (mirrors `HolderEffect`, authored per
step; the harness cross-checks installed holders field-for-field and
in order). -/
structure LiveEff where
  auraType : Nat
  misc : Int
  amount : Int

/-- One holder: spell, caster, effects in holder order. -/
structure LiveHolder where
  unit : Nat
  caster : Nat
  spell : Nat
  effects : List LiveEff

/-- The per-step fixture snapshot: units, holders (in install order),
melee-reach pairs (both directions authored), and the faction map
(redundant with `LiveUnit.faction`, cross-checked both ways). -/
structure LiveFix where
  units : List LiveUnit
  holders : List LiveHolder
  melee : List (Nat × Nat)

def jLiveUnit (u : LiveUnit) : String :=
  jObj
    [ ("idx", toString u.idx), ("present", jBool u.present)
    , ("player", jBool u.isPlayer), ("alive", jBool u.alive)
    , ("pos",
        "[" ++ toString u.x ++ "," ++ toString u.y ++ ","
          ++ toString u.z ++ "]")
    , ("class", toString u.cls), ("level", toString u.level)
    , ("faction", toString u.faction)
    , ("basic", jBool u.basic) ]

def jLiveEff (e : LiveEff) : String :=
  jObj
    [ ("type", toString e.auraType), ("misc", toString e.misc)
    , ("amount", toString e.amount) ]

def jLiveHolder (h : LiveHolder) : String :=
  jObj
    [ ("unit", toString h.unit), ("caster", toString h.caster)
    , ("spell", toString h.spell)
    , ("effects", jArr (h.effects.map jLiveEff)) ]

def jLiveFix (f : LiveFix) : String :=
  jObj
    [ ("units", jArr (f.units.map jLiveUnit))
    , ("holders", jArr (f.holders.map jLiveHolder))
    , ("melee", jPairList f.melee) ]

def fixUnits (f : LiveFix) (p : LiveUnit → Bool) : List Nat :=
  (f.units.filter p).map (·.idx)

def fixLevel (f : LiveFix) (u : Nat) : Nat :=
  match f.units.find? (fun x => x.idx = u) with
  | some x => x.level
  | none => 60

def fixClass (f : LiveFix) (u : Nat) : Nat :=
  match f.units.find? (fun x => x.idx = u) with
  | some x => x.cls
  | none => 1

def fixFaction (f : LiveFix) (u : Nat) : Nat :=
  match f.units.find? (fun x => x.idx = u) with
  | some x => x.faction
  | none => 0

/-- Holder effects of one unit as `HolderEffect` rows, in holder
order. Misc masks are non-negative by authorship (negative misc is
untested on both sides). -/
def fixEffects (f : LiveFix) (u : Nat) : List HolderEffect :=
  (f.holders.filter fun h => h.unit = u).flatMap fun h =>
    h.effects.map fun e =>
      { caster := h.caster, holderSpellId := h.spell,
        auraType := e.auraType, miscMask := e.misc.toNat,
        amount := e.amount }

/-- Non-negative misc bit test (fixtures keep misc ≥ 0). -/
def miscMatch (misc : Int) (mask : Nat) : Bool :=
  if misc < 0 then false else (misc.toNat &&& mask) != 0

/-- The crit multiplier the fixtures imply: the exact-Rat twin of
`total_aura_multiplier` over MOD_CRITICAL_THREAT effects whose misc
matches (fixtures use exact factors only, so `f32` agrees bit-wise). -/
def fixCritMult (f : LiveFix) (hated mask : Nat) : Rat :=
  (fixEffects f hated).foldl (fun acc e =>
    if e.auraType != auraModCriticalThreat then acc
    else
      let misc : Int := (e.miscMask : Int)
      if !miscMatch misc mask then acc
      else acc * ((100 + (e.amount : Rat)) / 100)) 1

/-- `LiveHostInputs` from the fixture snapshot. -/
def fixInputs (f : LiveFix) : LiveHostInputs where
  unitAlive := fun u => u ∈ fixUnits f (fun x => x.present && x.alive)
  unitHasPosition := fun u => u ∈ fixUnits f (·.present)
  guidIsPlayer := fun u => u ∈ fixUnits f (·.isPlayer)
  canReachMelee := fun a b => (a, b) ∈ f.melee
  critMultiplier := fun hated mask => fixCritMult f hated mask
  totalModifier := fun hated mask =>
    totalThreatModifier (hated ∈ fixUnits f (·.isPlayer)) mask
      (fixLevel f hated) (fixEffects f hated)
  factionOf := fun u => fixFaction f u

def fixHost (f : LiveFix) : ThreatHost := liveThreatHost (fixInputs f)

/-- Authored spell row: the fields the threat paths read. `positive`
is Rust's whole-spell predicate outcome (EXC-THR-14: an input to the
model, cross-checked against the real `is_positive_spell` by the
harness). -/
structure LiveSpell where
  id : Nat
  school : Nat
  attrEx : Nat
  attrEx4 : Nat
  dmgRanged : Bool
  positive : Bool
  attr : Nat
  effects : List (Nat × Nat × Nat)

def jLiveSpell (s : LiveSpell) : String :=
  jObj
    [ ("id", toString s.id), ("school", toString s.school)
    , ("ex", toString s.attrEx), ("ex4", toString s.attrEx4)
    , ("ranged", jBool s.dmgRanged), ("positive", jBool s.positive)
    , ("attr", toString s.attr)
    , ("effects",
        jArr (s.effects.map fun e =>
          "[" ++ toString e.1 ++ "," ++ toString e.2.1 ++ ","
            ++ toString e.2.2 ++ "]")) ]

def liveFacts (s : LiveSpell) : ThreatSpell :=
  threatSpellFor s.id s.school s.attrEx s.attrEx4

/-- Authored `spell_threat` row (or none). -/
abbrev ThreatRowOpt := Option SpellThreatEntry

def jThreatRowOpt : ThreatRowOpt → String
  | none => "null"
  | some e =>
      jObj
        [ ("threat", jRat e.threat), ("mult", jRat e.multiplier)
        , ("ap", jRat e.apBonus) ]

def rowMult : ThreatRowOpt → Rat
  | none => 1
  | some e => e.multiplier

/-- A dieless flat-threat spell: the effect value is exactly
`basePoints` (player caster, no mods, `bp = none`). The harness
cross-checks the real `effect_value_bp` against this value, so any
hidden term fails loudly instead of drifting. -/
structure FlatSpell where
  id : Nat
  school : Nat
  attrEx : Nat
  attrEx4 : Nat
  basePoints : Int

def jFlatSpell (s : FlatSpell) : String :=
  jObj
    [ ("id", toString s.id), ("school", toString s.school)
    , ("ex", toString s.attrEx), ("ex4", toString s.attrEx4)
    , ("bp", toString s.basePoints) ]

/-- A dieless execute-gate spell (JEF-564): like `FlatSpell`
plus the effect id (`eff`: 2 SCHOOL_DAMAGE, 10 HEAL, 30
ENERGIZE) and the effect misc value. The harness
cross-checks the real `effect_value_bp` against `basePoints`
and fails unknown effects loudly. -/
structure FlatExecSpell where
  id : Nat
  school : Nat
  attrEx : Nat
  attrEx4 : Nat
  basePoints : Int
  eff : Nat
  misc : Int

def jFlatExecSpell (s : FlatExecSpell) : String :=
  jObj
    [ ("id", toString s.id), ("school", toString s.school)
    , ("ex", toString s.attrEx), ("ex4", toString s.attrEx4)
    , ("bp", toString s.basePoints), ("eff", toString s.eff)
    , ("misc", toString s.misc) ]

/-! ## Live ops -/

inductive LiveOp where
  | hostProbe (owner attacker target : Nat) (sample : Int × Nat)
    (mask : Nat)
  | liveAdd (creature victim : Nat) (amount : Int × Nat)
  | liveAddFull (creature victim : Nat) (amount : Int × Nat)
    (crit : Bool) (spell : LiveSpell) (assist : Bool)
  | spellFacts (spell : LiveSpell) (crit : Bool)
  | spellThreatRow (spellId : Nat) (row : ThreatRowOpt)
  | heal (caster victim : Nat) (gain : Int × Nat) (spell : LiveSpell)
    (row : ThreatRowOpt)
  | periodic (caster victim : Nat) (gain : Int × Nat)
    (spell : LiveSpell) (row : ThreatRowOpt)
  | assist (healer victim : Nat) (threat : Int × Nat)
    (spell : LiveSpell)
  | damage (attacker victim : Nat) (dmg : Nat)
    (spell : Option LiveSpell) (crit : Bool) (row : ThreatRowOpt)
  | bonus (caster : Nat) (spell : LiveSpell) (row : ThreatRowOpt)
    (ap : Int × Nat) (victims : List Nat)
  | totalMod (hated mask : Nat)
  | critMult (hated mask : Nat)
  | fanoutTotal (victim caster : Nat) (amount : Int × Nat)
    (apply : Bool)
  | auraApply (caster victim : Nat) (spell : LiveSpell)
    (effects : List LiveEff)
  | auraRemove (victim : Nat) (caster : Nat) (spell : Nat)
    (effects : List LiveEff)
  | resetT (creature : Nat)
  | scriptPct (creature victim : Nat) (percent : Int)
  | purge (player : Nat)
  | kill (victim : Nat) (killer : Option Nat)
  | evade (creature : Nat)
  | deleteList (creature : Nat)
  | selectLive (creature : Nat) (targetable : List Nat)
  | tauntCasters (unit : Nat)
  | cthun (boss : Nat) (targetable : List Nat) (melee : List Nat)
  | flatEffect (caster victim : Nat) (spell : FlatSpell)
  | execGate (caster victim : Nat) (spell : FlatExecSpell)
  | groupFill (caster : Nat) (roster : List Nat) (radius spellLevel : Nat)
  | effectTaunt (caster victim : Nat) (alreadyOnCaster : Bool)
  | evadeCheck (creature : Nat) (targetable : List Nat)
  | tauntAuraApply (victim taunter : Nat) (alreadyOnTaunter : Bool)
    (taunterGM : Bool)
  | tauntAuraFade (victim taunter : Nat) (meleeIsTaunter : Bool)
    (taunterGM : Bool)

def liveOpName : LiveOp → String
  | .hostProbe .. => "host_probe"
  | .liveAdd .. => "live_add"
  | .liveAddFull .. => "live_add_full"
  | .spellFacts .. => "spell_facts"
  | .spellThreatRow .. => "spell_threat_row"
  | .heal .. => "heal"
  | .periodic .. => "periodic"
  | .assist .. => "assist"
  | .damage .. => "damage"
  | .bonus .. => "bonus"
  | .totalMod .. => "total_mod"
  | .critMult .. => "crit_mult"
  | .fanoutTotal .. => "fanout_total"
  | .auraApply .. => "aura_apply"
  | .auraRemove .. => "aura_remove"
  | .resetT .. => "reset"
  | .scriptPct .. => "script_pct"
  | .purge .. => "purge"
  | .kill .. => "kill"
  | .evade .. => "evade"
  | .deleteList .. => "delete_list"
  | .selectLive .. => "select_live"
  | .tauntCasters .. => "taunt_casters"
  | .cthun .. => "cthun"
  | .flatEffect .. => "flat_effect"
  | .execGate .. => "exec_gate"
  | .groupFill .. => "group_fill"
  | .effectTaunt .. => "effect_taunt"
  | .evadeCheck .. => "evade_check"
  | .tauntAuraApply .. => "taunt_aura_apply"
  | .tauntAuraFade .. => "taunt_aura_fade"

def jLiveOpParams : LiveOp → List (String × String)
  | .hostProbe o a t s m =>
      [ ("owner", toString o), ("attacker", toString a)
      , ("target", toString t), ("sample", jRat (qOf s))
      , ("mask", toString m) ]
  | .liveAdd c v a =>
      [ ("creature", toString c), ("victim", toString v)
      , ("amount", jRat (qOf a)) ]
  | .liveAddFull c v a crit s as =>
      [ ("creature", toString c), ("victim", toString v)
      , ("amount", jRat (qOf a)), ("crit", jBool crit)
      , ("spell", jLiveSpell s), ("assist", jBool as) ]
  | .spellFacts s c =>
      [("spell", jLiveSpell s), ("crit", jBool c)]
  | .spellThreatRow id row =>
      [("spell_id", toString id), ("row", jThreatRowOpt row)]
  | .heal c v g s row =>
      [ ("caster", toString c), ("victim", toString v)
      , ("gain", jRat (qOf g)), ("spell", jLiveSpell s)
      , ("row", jThreatRowOpt row) ]
  | .periodic c v g s row =>
      [ ("caster", toString c), ("victim", toString v)
      , ("gain", jRat (qOf g)), ("spell", jLiveSpell s)
      , ("row", jThreatRowOpt row) ]
  | .assist h v t s =>
      [ ("healer", toString h), ("victim", toString v)
      , ("threat", jRat (qOf t)), ("spell", jLiveSpell s) ]
  | .damage a v d s c row =>
      [ ("attacker", toString a), ("victim", toString v)
      , ("dmg", toString d)
      , ("spell", match s with | none => "null" | some x => jLiveSpell x)
      , ("crit", jBool c), ("row", jThreatRowOpt row) ]
  | .bonus c s row ap vs =>
      [ ("caster", toString c), ("spell", jLiveSpell s)
      , ("row", jThreatRowOpt row), ("ap", jRat (qOf ap))
      , ("victims", jArr (vs.map toString)) ]
  | .totalMod h m => [("hated", toString h), ("mask", toString m)]
  | .critMult h m => [("hated", toString h), ("mask", toString m)]
  | .fanoutTotal v c a apply =>
      [ ("victim", toString v), ("caster", toString c)
      , ("amount", jRat (qOf a)), ("apply", jBool apply) ]
  | .auraApply c v s effs =>
      [ ("caster", toString c), ("victim", toString v)
      , ("spell", jLiveSpell s)
      , ("effects", jArr (effs.map jLiveEff)) ]
  | .auraRemove v c s effs =>
      [ ("victim", toString v), ("caster", toString c)
      , ("spell", toString s)
      , ("effects", jArr (effs.map jLiveEff)) ]
  | .resetT c => [("creature", toString c)]
  | .scriptPct c v p =>
      [ ("creature", toString c), ("victim", toString v)
      , ("percent", toString p) ]
  | .purge p => [("player", toString p)]
  | .kill v k => [("victim", toString v), ("killer", jOptNat k)]
  | .evade c => [("creature", toString c)]
  | .deleteList c => [("creature", toString c)]
  | .selectLive c t =>
      [ ("creature", toString c)
      , ("targetable", jArr (t.map toString)) ]
  | .tauntCasters u => [("unit", toString u)]
  | .cthun b t m =>
      [ ("boss", toString b)
      , ("targetable", jArr (t.map toString))
      , ("melee", jArr (m.map toString)) ]
  | .flatEffect c v s =>
      [ ("caster", toString c), ("victim", toString v)
      , ("spell", jFlatSpell s) ]
  | .execGate c v s =>
      [ ("caster", toString c), ("victim", toString v)
      , ("spell", jFlatExecSpell s) ]
  | .groupFill c roster r sl =>
      [ ("caster", toString c)
      , ("roster", jArr (roster.map toString))
      , ("radius", toString r), ("spelllevel", toString sl) ]
  | .effectTaunt c v already =>
      [ ("caster", toString c), ("victim", toString v)
      , ("already_on_caster", jBool already) ]
  | .evadeCheck c t =>
      [ ("creature", toString c)
      , ("targetable", jArr (t.map toString)) ]
  | .tauntAuraApply v t already gm =>
      [ ("victim", toString v), ("taunter", toString t)
      , ("already_on_taunter", jBool already)
      , ("gm", jBool gm) ]
  | .tauntAuraFade v t meleeIs gm =>
      [ ("victim", toString v), ("taunter", toString t)
      , ("melee_is_taunter", jBool meleeIs)
      , ("gm", jBool gm) ]

structure LiveStep where
  fix : LiveFix
  op : LiveOp

structure LiveTrace where
  name : String
  steps : List LiveStep

/-! ## Live fold -/

def fixAlive (f : LiveFix) (u : Nat) : Bool :=
  u ∈ fixUnits f (fun x => x.present && x.alive)

def fixRowPresent (f : LiveFix) (u : Nat) : Bool :=
  u ∈ fixUnits f (fun x => x.present && !x.isPlayer)

def fixIsCreature (f : LiveFix) (u : Nat) : Bool :=
  u ∈ fixUnits f (fun x => !x.isPlayer)

def fixIsPlayer (f : LiveFix) (u : Nat) : Bool :=
  u ∈ fixUnits f (·.isPlayer)

def fixPresent (f : LiveFix) (u : Nat) : Bool :=
  u ∈ fixUnits f (·.present)

def fixBasic (f : LiveFix) (u : Nat) : Bool :=
  match f.units.find? (fun x => x.idx = u) with
  | some x => x.basic
  | none => false

def jAddDecision : AddDecision → String
  | .allow => jStr "allow"
  | .reject => jStr "reject"
  | .zeroedAssist => jStr "zeroed"

def jHostProbeVerdict (host : ThreatHost) (owner attacker target : Nat)
    (sample : Rat) (mask : Nat) : String :=
  jObj
    [ ("spellmod", jRat (host.spellmodThreat target 7 sample))
    , ("crit", jRat (host.critThreatMultiplier target mask))
    , ("total", jRat (host.applyTotalThreatModifier target sample mask))
    , ("add_f", jAddDecision (host.addGate owner target false))
    , ("add_t", jAddDecision (host.addGate owner target true))
    , ("direct", jBool (host.directGate owner target))
    , ("gm", jBool (host.isGamemasterPlayer target))
    , ("refresh", jBool (host.refreshOnline owner target))
    , ("pet", jOptNat (petOwnerToRegister host target))
    , ("out", jBool (host.outOfThreatArea attacker target))
    , ("valid", jBool (host.validAttackTarget attacker target))
    , ("low", jBool (host.lowPriorityTarget attacker target))
    , ("melee", jBool (host.canReachWithMelee attacker target))
    , ("faction", toString (host.factionId target)) ]

/-- Holder (caster, aura-type list) rows of one unit in holder order
(the `tauntAuraCasters` input shape). -/
def holderTypes (f : LiveFix) (u : Nat) : List (Nat × List Nat) :=
  (f.holders.filter fun h => h.unit = u).map fun h =>
    (h.caster, h.effects.map (·.auraType))

/-- Capture rows from authored holder effects. -/
def captureOf (caster spell : Nat) (effs : List LiveEff) :
    List HolderEffect :=
  effs.map fun e =>
    { caster := caster, holderSpellId := spell, auraType := e.auraType,
      miscMask := e.misc.toNat, amount := e.amount }

/-- Flattened holder effects on the kill victim in removal order
(`remove_all_auras` removes back-to-front, aura.rs:2035): holders
reversed, each holder's effects in order. The kill step captures
`MOD_TOTAL_THREAT` from this list; order is unobservable for
removals. -/
def victimEffects (f : LiveFix) (victim : Nat) : List HolderEffect :=
  ((f.holders.filter fun h => h.unit = victim).reverse.flatMap
    fun h => captureOf h.caster h.spell h.effects)

/-- The damage-threat arm gates (damage.rs:1879-1884), replicated in
the emitter over fixture facts: creature victim, not self, living
attacker, basic-AI kind. Every condition is cross-checked against the
real `Map` by the harness, so a wrong gate fails loudly. Amount and
add run through the model defs. -/
def damageGate (f : LiveFix) (attacker victim : Nat) : Bool :=
  fixIsCreature f victim && attacker != victim
    && fixAlive f attacker && fixBasic f victim

/-- Execute-gate verdict for one `execGate` step (JEF-564):
the `effects.rs` arm gate over fixture liveness facts.
Effect ids are the `mangos-spells` vocabulary (2
SCHOOL_DAMAGE, 10 HEAL, 30 ENERGIZE); anything else denies
(the harness fails unknown effects loudly). -/
def execGateVerdict (eff : Nat) (victimAlive : Bool) : String :=
  let allow := match eff with
    | 2 => schoolDamageGate victimAlive
    | 10 => healGate victimAlive
    | 30 => energizeGate victimAlive
    | _ => false
  if allow then "allow" else "deny"

/-- Fixture (x, y) of one unit (missing units read the
origin; every authored roster member is present). -/
def fixPos (f : LiveFix) (u : Nat) : Int × Int :=
  match f.units.find? (fun x => x.idx = u) with
  | some x => (x.x, x.y)
  | none => (0, 0)

/-- Group-fill verdict for one `groupFill` step (JEF-478):
the `group_fill_targets` grouped scan over fixture
facts. The roster rides the op (the harness installs
the group); the fold filters it through
`ExecuteGate.groupFillMember` over fixture hostility
(player-vs-creature kind, the Rust pair check),
the `level + 10 >= spellLevel` arm, and the radius
arm (exact-Int squared distance; the caster rides via
`withcaster`). Liveness is not a conjunct — dead
roster members fill, and the execute gates deny them
at arm time. Fixed probe shape: party (`raid =
false`), pets + caster riding, non-empty verdicts
only (the Rust empty-fallback push has no C++
counterpart and no trace pins it). -/
def groupFillVerdict (f : LiveFix) (caster : Nat) (roster : List Nat)
    (radius spellLevel : Nat) : List Nat :=
  roster.filter fun u =>
    let hostile := fixIsPlayer f caster != fixIsPlayer f u
    let levelOk := fixLevel f u + 10 >= spellLevel
    let inRadius :=
      if u = caster then true
      else
        let (ux, uy) := fixPos f u
        let (cx, cy) := fixPos f caster
        let dx := ux - cx
        let dy := uy - cy
        dx * dx + dy * dy <= (radius : Int) * radius
    groupFillMember (fixAlive f u) hostile levelOk inRadius

def runLiveStep (table : ManagerTable) (step : LiveStep) :
    String × ManagerTable :=
  let f := step.fix
  let host := fixHost f
  let aliveF := fixAlive f
  let rowPresentF := fixRowPresent f
  match step.op with
  | .hostProbe o a t s m =>
      (jHostProbeVerdict host o a t (qOf s) m, table)
  | .liveAdd c v a =>
      ("{}",
        liveAddThreat host table c v (qOf a) (fixRowPresent f c))
  | .liveAddFull c v a crit s as =>
      let facts := liveFacts s
      ( jObj [("facts", jSpellOpt (some facts))],
        liveAddThreatFull host table c v (qOf a) crit facts.schoolMask
          facts as (fixRowPresent f c))
  | .spellFacts s c =>
      let (facts, critOut) := spellThreatFacts s.id s.school s.attrEx
        s.attrEx4 c
      ( jObj
          [ ("facts", jSpellOpt (some facts))
          , ("crit", jBool critOut) ],
        table)
  | .spellThreatRow _ row =>
      ( jObj
          [ ("entry", jThreatRowOpt row)
          , ("multiplier", jRat (rowMult row)) ],
        table)
  | .heal c v g s row =>
      let mult := rowMult row
      let amt :=
        healThreatAmount (qOf g) (fixClass f c) mult (fun t => t)
      ("{}",
        liveAssistThreat host table c v amt (liveFacts s) aliveF
          rowPresentF)
  | .periodic c v g s row =>
      let mult := rowMult row
      let amt := periodicThreatAmount (qOf g) mult (fun t => t)
      ("{}",
        liveAssistThreat host table c v amt (liveFacts s) aliveF
          rowPresentF)
  | .assist h v t s =>
      ("{}",
        liveAssistThreat host table h v (qOf t) (liveFacts s) aliveF
          rowPresentF)
  | .damage a v d s c row =>
      if !damageGate f a v then ("{}", table)
      else
        let present := fixRowPresent f v
        match s with
        | none =>
            ("{}",
              liveAddThreat host table v a (d : Rat) present)
        | some sp =>
            let facts := liveFacts sp
            let amt :=
              spellDamageThreatAmount (d : Rat) (rowMult row)
                (fun t => t)
            ("{}",
              liveAddThreatFull host table v a amt c facts.schoolMask
                facts false present)
  | .bonus c s row ap vs =>
      let amt := bonusThreatAmount row (qOf ap) (fun t => t)
      ("{}",
        handleThreatSpellsStep host table c amt (liveFacts s)
          s.positive vs aliveF (fixIsCreature f) rowPresentF)
  | .totalMod h m =>
      ( jObj
          [ ("rat",
              jRat (host.applyTotalThreatModifier h 1 m)) ],
        table)
  | .critMult h m =>
      (jObj [("rat", jRat (host.critThreatMultiplier h m))], table)
  | .fanoutTotal v c a apply =>
      ("{}",
        totalThreatAuraFanout host table v c (qOf a) apply
          (fixIsPlayer f v) aliveF)
  | .auraApply c v s effs =>
      -- The spell row identifies the installed fixture (cross-check);
      -- the golden effects are the built holder's expected effects.
      let captured := totalThreatCapture (captureOf c s.id effs)
      ("{}",
        totalThreatEffectsStep host table v captured true
          (fixIsPlayer f v) aliveF)
  | .auraRemove v c _ effs =>
      let captured := totalThreatCapture (captureOf c 0 effs)
      ("{}",
        totalThreatEffectsStep host table v captured false
          (fixIsPlayer f v) aliveF)
  | .resetT c =>
      ("{}", updateManager c (resetThreat host) table)
  | .scriptPct c v p =>
      ("{}", modifyThreatPercentOf host table c v p)
  | .purge p => ("{}", bgPurgePlayerThreat table p)
  | .kill v _ =>
      ("{}",
        killUnitThreatStep host table v (victimEffects f v)
          (fixIsPlayer f v) aliveF)
  | .evade c =>
      ("{}", updateManager c (fun _ => evadeThreatWipe c) table)
  | .deleteList c =>
      ("{}", updateManager c clearReferences table)
  | .selectLive c targetable =>
      let casters := tauntAuraCasters (holderTypes f c)
      let isTarg := fun u => u ∈ targetable
      let (m', v) :=
        liveSelectVictim host (resolveManager table c) isTarg casters
      ( jObj [("victim", jOptNat v)],
        updateManager c (fun _ => m') table)
  | .tauntCasters u =>
      ( jObj
          [ ("casters",
              jArr ((tauntAuraCasters (holderTypes f u)).map toString)) ],
        table)
  | .cthun b targetable melee =>
      let casters := tauntAuraCasters (holderTypes f b)
      let isTarg := fun c => c ∈ targetable
      let isMelee := fun c => c ∈ melee
      let (m', winner) :=
        cthunTauntHead host (resolveManager table b) isTarg isMelee
          casters
      ( jObj
          [ ("winner", jOptNat winner)
          , ("ret", jBool winner.isSome) ],
        updateManager b (fun _ => m') table)
  | .flatEffect c v s =>
      let value : Rat := (s.basePoints : Rat)
      ("{}",
        effectThreatStep host table v c value (fixIsCreature f v)
          (fixAlive f v) (fixAlive f c) (fixRowPresent f v))
  | .execGate _ v s =>
      (jObj [("gate", jStr (execGateVerdict s.eff (fixAlive f v)))],
        table)
  | .groupFill c roster r sl =>
      (jObj [("filled", jArr ((groupFillVerdict f c roster r sl).map toString))],
        table)
  | .effectTaunt c v already =>
      (jObj [("reported",
        jBool (already && fixPresent f c && fixPresent f v))],
        effectTauntStep host table v c (fixIsCreature f v)
          (fixAlive f v) (fixPresent f c) already
          (fixRowPresent f v))
  | .evadeCheck c targetable =>
      let casters := tauntAuraCasters (holderTypes f c)
      let isTarg := fun u => u ∈ targetable
      let (m', v) :=
        liveSelectVictim host (resolveManager table c) isTarg casters
      let held := !casters.isEmpty
      let (m'', evaded) := callerEvadeStep m' v held
      ( jObj [("victim", jOptNat v), ("evaded", jBool evaded)],
        updateManager c (fun _ => m'') table)
  | .tauntAuraApply v t already gm =>
      ("{}",
        tauntAuraApplyStep host table v t (fixIsCreature f v)
          (fixAlive f v) (fixAlive f t) already gm)
  | .tauntAuraFade v t meleeIs gm =>
      let (t', evicted) := tauntAuraFadeStep host table v t
        (fixIsCreature f v) (fixAlive f v) (fixAlive f t)
        meleeIs gm
      (jObj [("evicted", jBool evicted)], t')

/-! ## Live traces -/

/-- Fixture roster: P0 warrior-60 near, P1 paladin-60 near, P2
warrior-70 near (over-60 bumps), P3 far (level 61: the bump
boundary), C0/C1 basic near, C2 basic far, C3 non-basic near (the
damage-threat kind gate), AX absent creature-kind, AP absent
player-kind. -/
def baseUnit (idx : Nat) : LiveUnit :=
  { idx := idx, present := true, isPlayer := false, alive := true,
    x := 0, y := 0, z := 0, cls := 1, level := 60, faction := 0,
    basic := false }

def U_P0 : LiveUnit := { baseUnit 0 with isPlayer := true }
def U_P1 : LiveUnit :=
  { baseUnit 1 with isPlayer := true, cls := 2 }
def U_P2 : LiveUnit :=
  { baseUnit 2 with isPlayer := true, level := 70 }
def U_P3 : LiveUnit :=
  { baseUnit 3 with isPlayer := true, x := 100, level := 61 }
def U_C0 : LiveUnit := { baseUnit 10 with basic := true }
def U_C1 : LiveUnit := { baseUnit 11 with basic := true }
def U_C2 : LiveUnit :=
  { baseUnit 12 with basic := true, x := -100 }
def U_C3 : LiveUnit := baseUnit 13
def U_AX : LiveUnit :=
  { baseUnit 99 with present := false, alive := false }
def U_AP : LiveUnit :=
  { baseUnit 98 with
    present := false, alive := false, isPlayer := true }

def nearUnits : List Nat := [0, 1, 2, 10, 11, 13]

def nearMelee : List (Nat × Nat) :=
  nearUnits.flatMap fun a =>
    (nearUnits.filter fun b => b != a).map fun b => (a, b)

def stdFix : LiveFix :=
  { units :=
      [U_P0, U_P1, U_P2, U_P3, U_C0, U_C1, U_C2, U_C3, U_AX, U_AP],
    holders := [], melee := nearMelee }

def withDead (f : LiveFix) (u : Nat) : LiveFix :=
  { f with
    units := f.units.map fun x =>
      if x.idx = u then { x with alive := false } else x }

def withHolders (f : LiveFix) (hs : List LiveHolder) : LiveFix :=
  { f with holders := hs }

def LS (f : LiveFix) (op : LiveOp) : LiveStep := ⟨f, op⟩

/-- One holder-effect shorthand. -/
def LE (t : Nat) (misc : Int) (amt : Int) : LiveEff :=
  { auraType := t, misc := misc, amount := amt }

/-- One holder shorthand. -/
def LH (unit caster spell : Nat) (effs : List LiveEff) : LiveHolder :=
  { unit := unit, caster := caster, spell := spell, effects := effs }

/-- Heal spell: holy school, positive, no gates. -/
def SP_HEAL : LiveSpell :=
  { id := 9001, school := 2, attrEx := 0, attrEx4 := 0,
    dmgRanged := false, positive := true, attr := 0,
    effects := [(10, 1, 0)] }

/-- Damage spell: fire school, negative. -/
def SP_DMG : LiveSpell :=
  { id := 9002, school := 3, attrEx := 0, attrEx4 := 0,
    dmgRanged := false, positive := false, attr := 0,
    effects := [(2, 6, 0)] }

/-- Second damage spell (carries the x2 threat row: spell identity
includes its row, so one id cannot serve both). -/
def SP_DMG2 : LiveSpell := { SP_DMG with id := 9009 }

/-- No-helpful-threat heal. -/
def SP_NH : LiveSpell :=
  { SP_HEAL with id := 9003, attrEx4 := 0x8 }

/-- No-threat spell. -/
def SP_NT : LiveSpell :=
  { SP_DMG with id := 9004, attrEx := 0x400 }

/-- Spell carrying the EXC-THR-10 bit (0x10): facts must ignore it. -/
def SP_EXC10 : LiveSpell :=
  { SP_DMG with id := 9005, attrEx4 := 0x10 }

/-- Mixed spell (positive + negative effects): the whole-spell
predicate says NOT positive (EXC-THR-14 documents the arm). -/
def SP_MIX : LiveSpell :=
  { SP_DMG with id := 9006, positive := false, effects := [(10, 1, 0), (2, 6, 0)] }

/-- Positive bonus-threat spell. -/
def SP_BPOS : LiveSpell :=
  { SP_HEAL with id := 9007 }

/-- Negative bonus-threat spell. -/
def SP_BNEG : LiveSpell :=
  { SP_DMG with id := 9008 }

/-- Total-threat aura spell (apply path). -/
def SP_TOT : LiveSpell :=
  { id := 9010, school := 0, attrEx := 0, attrEx4 := 0,
    dmgRanged := false, positive := true, attr := 0,
    effects := [(6, 1, 0)] }

/-- Two-effect total-threat aura spell (apply path). -/
def SP_TOT2 : LiveSpell :=
  { SP_TOT with id := 9011, effects := [(6, 1, 0), (6, 1, 0)] }

/-- Multiplier x2 threat row. -/
def ROW_X2 : ThreatRowOpt := some { threat := 0, multiplier := 2, apBonus := 0 }

/-- Flat-50 threat row. -/
def ROW_F50 : ThreatRowOpt :=
  some { threat := 50, multiplier := 1, apBonus := 0 }

/-- AP-bonus threat row (flat 10 + 1 x AP). -/
def ROW_AP : ThreatRowOpt :=
  some { threat := 10, multiplier := 1, apBonus := 1 }

/-- Both-zero threat row (no amount). -/
def ROW_Z : ThreatRowOpt := some { threat := 0, multiplier := 5, apBonus := 0 }

/-- Flat effect-63 spell: dieless, value exactly 30. -/
def SP_FLAT : FlatSpell :=
  { id := 9020, school := 0, attrEx := 0, attrEx4 := 0,
    basePoints := 30 }

/-- Execute-gate dieless spells (JEF-564): value exactly
100. Fire/holy/arcane schools dodge armor on the deny path;
the harness installs max health/power headroom so a missing
gate would write observably. -/
def SP_EXEC_DMG : FlatExecSpell :=
  { id := 9021, school := 2, attrEx := 0, attrEx4 := 0,
    basePoints := 100, eff := 2, misc := 0 }
def SP_EXEC_HEAL : FlatExecSpell :=
  { id := 9022, school := 1, attrEx := 0, attrEx4 := 0,
    basePoints := 100, eff := 10, misc := 0 }
def SP_EXEC_NRG : FlatExecSpell :=
  { id := 9023, school := 6, attrEx := 0, attrEx4 := 0,
    basePoints := 100, eff := 30, misc := 0 }

def hostAddTraces : List LiveTrace :=
  [ { name := "live-host-gates", steps :=
        [ LS stdFix (LiveOp.hostProbe 10 10 0 (7, 1) 1)
        , LS stdFix (LiveOp.hostProbe 10 10 99 (7, 1) 1)
        , LS stdFix (LiveOp.hostProbe 10 10 98 (7, 1) 1) ] }
  , { name := "live-host-dead", steps :=
        [ LS (withDead stdFix 0) (LiveOp.hostProbe 10 10 0 (7, 1) 1)
        , LS (withDead stdFix 0)
            (LiveOp.hostProbe 10 0 11 (7, 1) 1) ] }
  , { name := "live-host-melee", steps :=
        [ LS stdFix (LiveOp.hostProbe 10 10 0 (7, 1) 1)
        , LS stdFix (LiveOp.hostProbe 10 10 3 (7, 1) 1)
        , LS stdFix (LiveOp.hostProbe 11 10 11 (7, 1) 1) ] }
  , { name := "live-host-crit", steps :=
        [ LS (withHolders stdFix
            [LH 0 10 9030 [LE 183 1 100]])
            (LiveOp.hostProbe 10 10 0 (7, 1) 1) ] }
  , { name := "live-add-basic", steps :=
        [ LS stdFix (LiveOp.liveAdd 10 0 (50, 1))
        , LS stdFix (LiveOp.liveAdd 10 1 (25, 1))
        , LS stdFix (LiveOp.liveAdd 11 0 (10, 1)) ] }
  , { name := "live-add-gates", steps :=
        [ -- Absent creature row: no table, silent no-op.
          LS stdFix (LiveOp.liveAdd 99 0 (50, 1))
          -- Self add drops in the crate gate.
        , LS stdFix (LiveOp.liveAdd 10 10 (50, 1)) ] }
  , { name := "live-add-dead", steps :=
        [ -- Dead victim: rejected (EXC-THR-5: liveness only).
          LS (withDead stdFix 0) (LiveOp.liveAdd 10 0 (50, 1))
        , LS (withDead stdFix 0) (LiveOp.liveAdd 10 1 (50, 1)) ] }
  , { name := "live-add-full", steps :=
        [ LS stdFix
            (LiveOp.liveAddFull 10 0 (10, 1) false SP_DMG false)
        , LS stdFix
            (LiveOp.liveAddFull 10 1 (10, 1) false SP_NT false)
        , LS stdFix
            (LiveOp.liveAddFull 10 0 (10, 1) true SP_DMG true) ] }
  , { name := "live-spell-facts", steps :=
        [ LS stdFix (LiveOp.spellFacts SP_HEAL false)
        , LS stdFix (LiveOp.spellFacts SP_DMG true)
        , LS stdFix (LiveOp.spellFacts SP_NH false)
        , LS stdFix (LiveOp.spellFacts SP_NT false)
        , LS stdFix (LiveOp.spellFacts SP_EXC10 false) ] }
  , { name := "live-threat-rows", steps :=
        [ LS stdFix (LiveOp.spellThreatRow 9001 none)
        , LS stdFix (LiveOp.spellThreatRow 9007 ROW_X2)
        , LS stdFix (LiveOp.spellThreatRow 9008 ROW_F50) ] }
  ]

def healAssistTraces : List LiveTrace :=
  [ { name := "live-heal-half", steps :=
        [ LS stdFix (LiveOp.liveAdd 10 0 (10, 1))
        , LS stdFix (LiveOp.liveAdd 11 0 (10, 1))
        -- Warrior caster: 80 * 1/2 * 1 = 40, split 20/20 to P0.
        , LS stdFix (LiveOp.heal 0 0 (80, 1) SP_HEAL none) ] }
  , { name := "live-heal-paladin", steps :=
        [ LS stdFix (LiveOp.liveAdd 10 0 (10, 1))
        , LS stdFix (LiveOp.liveAdd 11 0 (10, 1))
        -- Paladin caster: 80 * 1/4 = 20, split 10/10 to P1.
        , LS stdFix (LiveOp.heal 1 0 (80, 1) SP_HEAL none) ] }
  , { name := "live-heal-mult", steps :=
        [ LS stdFix (LiveOp.liveAdd 10 0 (10, 1))
        , LS stdFix (LiveOp.liveAdd 11 0 (10, 1))
        -- x2 row: 80 * 1/2 * 2 = 80, split 40/40.
        , LS stdFix (LiveOp.heal 0 0 (80, 1) SP_HEAL ROW_X2) ] }
  , { name := "live-heal-gates", steps :=
        [ LS stdFix (LiveOp.liveAdd 10 0 (10, 1))
        , LS stdFix (LiveOp.heal 0 0 (0, 1) SP_HEAL none)
        , LS stdFix (LiveOp.heal 0 0 (80, 1) SP_NH none)
        -- Victim P3 is held by no table: no-op.
        , LS stdFix (LiveOp.heal 0 3 (80, 1) SP_HEAL none) ] }
  , { name := "live-heal-dead-caster", steps :=
        [ LS (withDead stdFix 1) (LiveOp.liveAdd 10 0 (10, 1))
        -- Dead caster: no-op.
        , LS (withDead stdFix 1)
            (LiveOp.heal 1 0 (80, 1) SP_HEAL none) ] }
  , { name := "live-heal-dead-victim", steps :=
        [ LS stdFix (LiveOp.liveAdd 10 0 (10, 1))
        , LS stdFix (LiveOp.liveAdd 11 0 (10, 1))
        -- The kill clears the victim's rows (EXC-THR-2,
        -- closed by JEF-389), so the heal no-op below pins
        -- the dead-victim gate over emptied hater sets.
        , LS stdFix (LiveOp.kill 0 none)
        , LS (withDead stdFix 0)
            (LiveOp.heal 0 0 (80, 1) SP_HEAL none) ] }
  , { name := "live-periodic", steps :=
        [ LS stdFix (LiveOp.liveAdd 10 0 (10, 1))
        , LS stdFix (LiveOp.liveAdd 11 0 (10, 1))
        -- Paladin caster, still flat half: 80/2 = 40, split 20/20.
        , LS stdFix (LiveOp.periodic 1 0 (80, 1) SP_HEAL none)
        , LS stdFix (LiveOp.periodic 1 0 (0, 1) SP_HEAL none) ] }
  , { name := "live-periodic-dead", steps :=
        [ LS (withDead stdFix 1) (LiveOp.liveAdd 10 0 (10, 1))
        -- No outer liveness gate on the periodic path, but the inner
        -- assist gate drops the dead caster.
        , LS (withDead stdFix 1)
            (LiveOp.periodic 1 0 (80, 1) SP_HEAL none) ] }
  , { name := "live-assist-divide", steps :=
        [ LS stdFix (LiveOp.liveAdd 10 0 (10, 1))
        , LS stdFix (LiveOp.liveAdd 11 0 (10, 1))
        -- 90 split over C0/C1, credited to P1.
        , LS stdFix (LiveOp.assist 1 0 (90, 1) SP_HEAL) ] }
  , { name := "live-assist-dead-hater", steps :=
        [ LS (withDead stdFix 10) (LiveOp.liveAdd 10 0 (10, 1))
        , LS (withDead stdFix 10) (LiveOp.liveAdd 11 0 (10, 1))
        -- EXC-THR-13 live side: the dead hater counts in the divisor
        -- (90/2 = 45) but is skipped for the add.
        , LS (withDead stdFix 10) (LiveOp.assist 1 0 (90, 1) SP_HEAL) ] }
  , { name := "live-assist-gates", steps :=
        [ LS stdFix (LiveOp.liveAdd 10 0 (10, 1))
        -- Non-positive threat links NOTHING (no zero-link live).
        , LS stdFix (LiveOp.assist 1 0 (0, 1) SP_HEAL)
        , LS stdFix (LiveOp.assist 1 0 (-5, 1) SP_HEAL)
        , LS stdFix (LiveOp.assist 1 0 (90, 1) SP_NH)
        -- Victim P3 held by none: no-op.
        , LS stdFix (LiveOp.assist 1 3 (90, 1) SP_HEAL) ] }
  , { name := "live-assist-dead-healer", steps :=
        [ LS (withDead stdFix 1) (LiveOp.liveAdd 10 0 (10, 1))
        -- Dead healer: no-op.
        , LS (withDead stdFix 1)
            (LiveOp.assist 1 0 (90, 1) SP_HEAL) ] }
  , { name := "live-assist-dead-victim", steps :=
        [ LS stdFix (LiveOp.liveAdd 10 0 (10, 1))
        , LS stdFix (LiveOp.liveAdd 11 0 (10, 1))
        , LS stdFix (LiveOp.kill 0 none)
        , LS (withDead stdFix 0)
            (LiveOp.assist 0 0 (90, 1) SP_HEAL) ] }
  ]

def damageBonusTraces : List LiveTrace :=
  [ { name := "live-dmg-white", steps :=
        [ LS stdFix (LiveOp.damage 0 10 40 none false none) ] }
  , { name := "live-dmg-spell", steps :=
        [ LS stdFix (LiveOp.damage 0 10 40 (some SP_DMG) false none)
        , LS stdFix
            (LiveOp.damage 0 11 40 (some SP_DMG2) false ROW_X2) ] }
  , { name := "live-dmg-crit", steps :=
        [ LS (withHolders stdFix [LH 0 10 9030 [LE 183 8 100]])
            (LiveOp.damage 0 10 40 (some SP_DMG) true none) ] }
  , { name := "live-dmg-gates", steps :=
        [ -- Self attack: no threat.
          LS stdFix (LiveOp.damage 10 10 40 none false none)
          -- Player victim: no threat (creature victims only).
        , LS stdFix (LiveOp.damage 0 1 40 none false none) ] }
  , { name := "live-dmg-dead", steps :=
        [ -- Dead attacker: no threat.
          LS (withDead stdFix 0)
            (LiveOp.damage 0 10 40 none false none) ] }
  , { name := "live-dmg-nonbasic", steps :=
        [ -- Non-basic AI kind: no threat.
          LS stdFix (LiveOp.damage 0 13 40 none false none) ] }
  , { name := "live-bonus-pos", steps :=
        [ LS stdFix (LiveOp.liveAdd 10 0 (10, 1))
        , LS stdFix (LiveOp.liveAdd 11 0 (10, 1))
        -- Positive: 50 assists per living victim (P0 held by two).
        , LS stdFix
            (LiveOp.bonus 1 SP_BPOS ROW_F50 (0, 1) [0]) ] }
  , { name := "live-bonus-neg", steps :=
        [ -- Negative: the caster adds directly to each living
          -- CREATURE victim (P0 skipped: not a creature).
          LS stdFix
            (LiveOp.bonus 1 SP_BNEG ROW_F50 (0, 1) [10, 0]) ] }
  , { name := "live-bonus-mixed", steps :=
        [ -- EXC-THR-14: the mixed spell is not positive, so it takes
          -- the direct arm — the arm the predicate picks.
          LS stdFix
            (LiveOp.bonus 1 SP_MIX ROW_F50 (0, 1) [10]) ] }
  , { name := "live-bonus-gates", steps :=
        [ -- No threat row: no-op.
          LS stdFix (LiveOp.bonus 1 SP_HEAL none (0, 1) [0])
          -- Both-zero row: no-op.
        , LS stdFix (LiveOp.bonus 1 SP_BPOS ROW_Z (0, 1) [0]) ] }
  , { name := "live-bonus-dead", steps :=
        [ LS (withDead stdFix 1) (LiveOp.liveAdd 10 0 (10, 1))
        -- Dead caster: no-op.
        , LS (withDead stdFix 1)
            (LiveOp.bonus 1 SP_BPOS ROW_F50 (0, 1) [0]) ] }
  , { name := "live-bonus-ap", steps :=
        [ -- Flat 10 + 1 x 100 AP = 110, direct to the creature.
          LS stdFix (LiveOp.bonus 1 SP_BNEG ROW_AP (100, 1) [10]) ] }
  ]

def modCritTraces : List LiveTrace :=
  [ { name := "live-totalmod-gates", steps :=
        [ -- Non-player hated: 1.
          LS stdFix (LiveOp.totalMod 10 1)
          -- Zero mask: 1.
        , LS stdFix (LiveOp.totalMod 0 0)
          -- First school 7: 1 (EXC-THR-16).
        , LS stdFix (LiveOp.totalMod 0 128)
          -- No matching holder: 1.
        , LS stdFix (LiveOp.totalMod 0 1) ] }
  , { name := "live-totalmod-single", steps :=
        [ LS (withHolders stdFix [LH 0 10 9050 [LE 10 1 (-50)]])
            (LiveOp.totalMod 0 1) ] }
  , { name := "live-totalmod-first-school", steps :=
        [ -- Mask 0b11: school 0 only (0.5); the school-1 effect
          -- (+100, would double) is ignored.
          LS (withHolders stdFix
            [LH 0 10 9050 [LE 10 1 (-50), LE 10 2 100]])
            (LiveOp.totalMod 0 3) ] }
  , { name := "live-totalmod-multi", steps :=
        [ -- Two holders multiply in holder order: 0.5 * 2.0 = 1.
          LS (withHolders stdFix
            [ LH 0 10 9050 [LE 10 1 (-50)]
            , LH 0 11 9051 [LE 10 1 100] ])
            (LiveOp.totalMod 0 1) ] }
  , { name := "live-totalmod-shroud", steps :=
        [ -- P2 is 70: Arcane Shroud -70 + 2*10 = -50 -> 0.5.
          LS (withHolders stdFix [LH 2 10 26400 [LE 10 1 (-70)]])
            (LiveOp.totalMod 2 1) ] }
  , { name := "live-totalmod-eye", steps :=
        [ -- Eye of Diminution -60 + 10 = -50 -> 0.5.
          LS (withHolders stdFix [LH 2 10 28862 [LE 10 1 (-60)]])
            (LiveOp.totalMod 2 1) ] }
  , { name := "live-totalmod-shroud61", steps :=
        [ -- Level 61: Shroud -52 + 2*1 = -50 -> 0.5 (the bump
          -- boundary is strict: over = 61 - 60 = 1).
          LS (withHolders stdFix [LH 3 10 26400 [LE 10 1 (-52)]])
            (LiveOp.totalMod 3 1) ] }
  , { name := "live-totalmod-nobump", steps :=
        [ -- Level 60: no bump (amount -50 reads as-is -> 0.5).
          LS (withHolders stdFix [LH 0 10 26400 [LE 10 1 (-50)]])
            (LiveOp.totalMod 0 1) ] }
  , { name := "live-totalmod-nobump-other", steps :=
        [ -- Other spells never bump at any level.
          LS (withHolders stdFix [LH 2 10 9050 [LE 10 1 (-50)]])
            (LiveOp.totalMod 2 1) ] }
  , { name := "live-totalmod-nomatch", steps :=
        [ -- Misc mismatch: 1.
          LS (withHolders stdFix [LH 0 10 9050 [LE 10 2 (-50)]])
            (LiveOp.totalMod 0 1) ] }
  , { name := "live-totalmod-wrongtype", steps :=
        [ -- Wrong aura type: 1.
          LS (withHolders stdFix [LH 0 10 9050 [LE 999 1 (-50)]])
            (LiveOp.totalMod 0 1) ] }
  , { name := "live-crit-none", steps :=
        [ LS stdFix (LiveOp.critMult 0 1) ] }
  , { name := "live-crit-single", steps :=
        [ LS (withHolders stdFix [LH 0 10 9030 [LE 183 1 100]])
            (LiveOp.critMult 0 1) ] }
  , { name := "live-crit-misc", steps :=
        [ -- Misc 0b10 against mask 0b01: excluded -> 1.
          LS (withHolders stdFix [LH 0 10 9030 [LE 183 2 100]])
            (LiveOp.critMult 0 1) ] }
  , { name := "live-crit-multi", steps :=
        [ -- 2.0 * 0.5 = 1 in holder order.
          LS (withHolders stdFix
            [ LH 0 10 9030 [LE 183 1 100]
            , LH 0 11 9031 [LE 183 1 (-50)] ])
            (LiveOp.critMult 0 1) ] }
  , { name := "live-crit-wrongtype", steps :=
        [ LS (withHolders stdFix [LH 0 10 9030 [LE 10 1 100]])
            (LiveOp.critMult 0 1) ] }
  ]

def fanoutAuraTraces : List LiveTrace :=
  [ { name := "live-fanout-lifecycle", steps :=
        [ LS stdFix (LiveOp.liveAdd 10 0 (30, 1))
        , LS stdFix (LiveOp.liveAdd 11 0 (30, 1))
        , LS stdFix (LiveOp.fanoutTotal 0 1 (-20, 1) true)
        -- Second apply: no-op (temp active).
        , LS stdFix (LiveOp.fanoutTotal 0 1 (-20, 1) true)
        , LS stdFix (LiveOp.fanoutTotal 0 1 (0, 1) false) ] }
  , { name := "live-fanout-nonplayer", steps :=
        [ LS stdFix (LiveOp.liveAdd 11 10 (30, 1))
        -- Creature victim: no-op, rows intact.
        , LS stdFix (LiveOp.fanoutTotal 10 0 (-20, 1) true) ] }
  , { name := "live-fanout-dead-victim", steps :=
        [ LS stdFix (LiveOp.liveAdd 10 0 (30, 1))
        , LS stdFix (LiveOp.kill 0 none)
        , LS (withDead stdFix 0)
            (LiveOp.fanoutTotal 0 1 (-20, 1) true) ] }
  , { name := "live-fanout-dead-caster", steps :=
        [ LS stdFix (LiveOp.liveAdd 10 0 (30, 1))
        , LS stdFix (LiveOp.kill 1 none)
        , LS (withDead stdFix 1)
            (LiveOp.fanoutTotal 0 1 (-20, 1) true) ] }
  , { name := "live-aura-apply", steps :=
        [ LS stdFix (LiveOp.liveAdd 10 0 (30, 1))
        , LS stdFix (LiveOp.liveAdd 11 0 (30, 1))
        -- Real aura apply: the single MOD_TOTAL_THREAT effect fans
        -- out (-20 on both: 30 -> 10, temp -20).
        , LS stdFix
            (LiveOp.auraApply 1 0 SP_TOT [LE 103 0 (-20)]) ] }
  , { name := "live-aura-apply-two", steps :=
        [ LS stdFix (LiveOp.liveAdd 10 0 (30, 1))
        -- Two effects fan out in order: -20 applies, then +5 finds
        -- a temp active and skips.
        , LS stdFix
            (LiveOp.auraApply 1 0 SP_TOT2
              [LE 103 0 (-20), LE 103 0 5]) ] }
  , { name := "live-aura-remove", steps :=
        [ LS stdFix (LiveOp.liveAdd 10 0 (30, 1))
        , LS stdFix (LiveOp.fanoutTotal 0 1 (-20, 1) true)
        -- Real aura removal of the fabricated holder resets the
        -- temp (10 -> 30).
        , LS stdFix (LiveOp.auraRemove 0 1 9010 [LE 103 0 (-20)]) ] }
  ]

def lifecycleTraces : List LiveTrace :=
  [ { name := "live-reset", steps :=
        [ LS stdFix (LiveOp.liveAdd 10 0 (30, 1))
        , LS stdFix (LiveOp.liveAdd 10 1 (0, 1))
        , LS stdFix (LiveOp.liveAdd 10 2 (20, 1))
        -- Every nonzero online row zeroed through -100, rows kept;
        -- the zero row skipped; C2 has no AI (silent no-op).
        , LS stdFix (LiveOp.resetT 10)
        , LS stdFix (LiveOp.resetT 12) ] }
  , { name := "live-script-pct", steps :=
        [ LS stdFix (LiveOp.liveAdd 10 0 (100, 1))
        , LS stdFix (LiveOp.scriptPct 10 0 50)
        , LS stdFix (LiveOp.scriptPct 10 0 (-100))
        -- Missing creature: no-op (the wrapper does not ensure).
        , LS stdFix (LiveOp.scriptPct 99 0 50)
        -- Missing victim: no-op.
        , LS stdFix (LiveOp.scriptPct 10 3 50)
        , LS stdFix (LiveOp.liveAdd 10 0 (10, 1))
        -- Below -100 deletes the online row.
        , LS stdFix (LiveOp.scriptPct 10 0 (-101)) ] }
  , { name := "live-purge", steps :=
        [ LS stdFix (LiveOp.liveAdd 10 0 (30, 1))
        , LS stdFix (LiveOp.liveAdd 10 1 (30, 1))
        , LS stdFix (LiveOp.liveAdd 11 0 (30, 1))
        , LS stdFix (LiveOp.purge 0)
        -- Absent player: silent no-op.
        , LS stdFix (LiveOp.purge 99) ] }
  , { name := "live-kill-victim", steps :=
        [ LS stdFix (LiveOp.liveAdd 10 0 (30, 1))
        , LS stdFix (LiveOp.liveAdd 11 0 (30, 1))
        -- EXC-THR-2, closed by JEF-389: a non-owner kill
        -- removes the victim's rows from every survivor
        -- (drop vacuous, removal fan-outs dead-gated).
        , LS stdFix (LiveOp.kill 0 none)
        , LS (withDead stdFix 0) (LiveOp.liveAdd 11 1 (5, 1)) ] }
  , { name := "live-kill-owner", steps :=
        [ LS stdFix (LiveOp.liveAdd 10 0 (30, 1))
        , LS stdFix (LiveOp.liveAdd 11 10 (20, 1))
        -- EXC-THR-2, closed by JEF-389: the kill drops C0's
        -- whole table with its AI entry (damage.rs:2062) and
        -- removes C1's row for C0 (survivor purge).
        , LS stdFix (LiveOp.kill 10 none)
        , LS (withDead stdFix 10) (LiveOp.liveAdd 11 0 (5, 1)) ] }
  , { name := "live-evade", steps :=
        [ LS stdFix (LiveOp.liveAdd 10 0 (30, 1))
        , LS stdFix (LiveOp.liveAdd 10 1 (20, 1))
        , LS stdFix (LiveOp.selectLive 10 [])
        -- Evade replaces the whole table (dirty resets too).
        , LS stdFix (LiveOp.evade 10) ] }
  , { name := "live-delete-list", steps :=
        [ LS stdFix (LiveOp.liveAdd 10 0 (30, 1))
        , LS stdFix (LiveOp.selectLive 10 [])
        -- Delete clears rows and victim but PRESERVES dirty.
        , LS stdFix (LiveOp.deleteList 10) ] }
  ]

def liveSelectTraces : List LiveTrace :=
  [ { name := "live-select-basic", steps :=
        [ LS stdFix (LiveOp.liveAdd 10 0 (100, 1))
        , LS stdFix (LiveOp.liveAdd 10 1 (90, 1))
        , LS stdFix (LiveOp.selectLive 10 [])
        , LS stdFix (LiveOp.liveAdd 10 1 (50, 1))
        , LS stdFix (LiveOp.selectLive 10 []) ] }
  , { name := "live-select-dead-front", steps :=
        [ LS stdFix (LiveOp.liveAdd 10 0 (100, 1))
        , LS stdFix (LiveOp.liveAdd 10 1 (90, 1))
        , LS stdFix (LiveOp.selectLive 10 [])
        , LS stdFix (LiveOp.kill 0 none)
        -- Post-JEF-389 the kill clears P0's row, so select
        -- picks live P1: this step now pins post-kill
        -- retarget, and the EXC-THR-1 dead-front abort arm
        -- is no longer exercised here (still pinned
        -- crate-side by `live_dead_front_aborts_exc1`).
        , LS (withDead stdFix 0) (LiveOp.selectLive 10 []) ] }
  , { name := "live-select-same-kind", steps :=
        [ -- Creature-vs-creature: invalid (EXC-THR-12), so none.
          LS stdFix (LiveOp.liveAdd 10 11 (100, 1))
        , LS stdFix (LiveOp.selectLive 10 []) ] }
  , { name := "live-select-taunt-preferred", steps :=
        [ LS (withHolders stdFix [LH 10 0 9040 [LE 11 0 0]])
            (LiveOp.liveAdd 10 0 (100, 1))
        , LS (withHolders stdFix [LH 10 0 9040 [LE 11 0 0]])
            (LiveOp.liveAdd 10 1 (140, 1))
        -- ARM D: P0's taunt aura wins the head over P1's higher
        -- threat; the table itself is untouched.
        , LS (withHolders stdFix [LH 10 0 9040 [LE 11 0 0]])
            (LiveOp.selectLive 10 [0]) ] }
  , { name := "live-select-taunt-no-table", steps :=
        [ -- ARM D: the head consults holders with no table gate —
          -- the taunter wins and no table is created.
          LS (withHolders stdFix [LH 10 0 9040 [LE 11 0 0]])
            (LiveOp.selectLive 10 [0]) ] }
  , { name := "live-select-taunt-dead", steps :=
        [ LS (withHolders (withDead stdFix 0)
            [LH 10 0 9040 [LE 11 0 0]])
            (LiveOp.liveAdd 10 1 (140, 1))
        -- ARM D: dead P0 is untargetable, so the head skips to
        -- the threat fallthrough (P1).
        , LS (withHolders (withDead stdFix 0)
            [LH 10 0 9040 [LE 11 0 0]])
            (LiveOp.selectLive 10 []) ] }
  , { name := "live-select-far-130", steps :=
        [ LS stdFix (LiveOp.liveAdd 10 0 (100, 1))
        , LS stdFix (LiveOp.selectLive 10 [])
        -- P3 is far: exactly 130 keeps P0 ...
        , LS stdFix (LiveOp.liveAdd 10 3 (130, 1))
        , LS stdFix (LiveOp.selectLive 10 [])
        -- ... and 131 switches to P3.
        , LS stdFix (LiveOp.liveAdd 10 3 (1, 1))
        , LS stdFix (LiveOp.selectLive 10 []) ] }
  , { name := "live-select-melee-111", steps :=
        [ LS stdFix (LiveOp.liveAdd 10 0 (100, 1))
        , LS stdFix (LiveOp.selectLive 10 [])
        -- P1 is near: 111 switches through the melee arm.
        , LS stdFix (LiveOp.liveAdd 10 1 (111, 1))
        , LS stdFix (LiveOp.selectLive 10 []) ] }
  , { name := "live-select-missing", steps :=
        [ -- No table: none, and none created.
          LS stdFix (LiveOp.selectLive 12 []) ] }
  , { name := "live-taunt-casters", steps :=
        [ LS (withHolders stdFix
            [ LH 10 0 9040 [LE 11 0 0]
            , LH 10 2 9041 [LE 29 0 0]
            , LH 10 1 9042 [LE 11 0 0, LE 29 0 0] ])
            (LiveOp.tauntCasters 10)
        , LS (withHolders stdFix
            [ LH 10 0 9040 [LE 11 0 0]
            , LH 10 2 9041 [LE 29 0 0]
            , LH 10 1 9042 [LE 11 0 0, LE 29 0 0] ])
            (LiveOp.tauntCasters 11) ] }
  ]

def cthunFlatTraces : List LiveTrace :=
  [ { name := "live-cthun-winner", steps :=
        [ LS (withHolders stdFix [LH 10 0 9040 [LE 11 0 0]])
            (LiveOp.liveAdd 10 0 (10, 1))
        -- The melee victim P3 is far, so the head runs; P0 is
        -- targetable and near, and wins outright.
        , LS (withHolders stdFix [LH 10 0 9040 [LE 11 0 0]])
            (LiveOp.cthun 10 [0] [0]) ] }
  , { name := "live-cthun-skip-far", steps :=
        [ LS (withHolders stdFix
            [ LH 10 0 9040 [LE 11 0 0]
            , LH 10 3 9040 [LE 11 0 0] ])
            (LiveOp.liveAdd 10 0 (10, 1))
        , LS (withHolders stdFix
            [ LH 10 0 9040 [LE 11 0 0]
            , LH 10 3 9040 [LE 11 0 0] ])
            (LiveOp.liveAdd 10 3 (50, 1))
        -- Newest-first: P3 (far) skipped and zeroed with its row
        -- kept, then P0 wins.
        , LS (withHolders stdFix
            [ LH 10 0 9040 [LE 11 0 0]
            , LH 10 3 9040 [LE 11 0 0] ])
            (LiveOp.cthun 10 [3, 0] [0]) ] }
  , { name := "live-cthun-skip-dead", steps :=
        [ LS (withHolders stdFix
            [ LH 10 0 9040 [LE 11 0 0]
            , LH 10 1 9040 [LE 11 0 0] ])
            (LiveOp.liveAdd 10 1 (50, 1))
        , LS (withHolders stdFix
            [ LH 10 0 9040 [LE 11 0 0]
            , LH 10 1 9040 [LE 11 0 0] ])
            (LiveOp.liveAdd 10 0 (10, 1))
        , LS (withHolders stdFix
            [ LH 10 0 9040 [LE 11 0 0]
            , LH 10 1 9040 [LE 11 0 0] ])
            (LiveOp.kill 1 none)
        -- Newest-first: dead P1 skipped (untargetable); its row
        -- is already gone via the kill purge (JEF-389), so the
        -- skip-zero arm no-ops, then P0 wins.
        , LS (withHolders (withDead stdFix 1)
            [ LH 10 0 9040 [LE 11 0 0]
            , LH 10 1 9040 [LE 11 0 0] ])
            (LiveOp.cthun 10 [0] [0, 1]) ] }
  , { name := "live-flat-creature", steps :=
        [ LS stdFix (LiveOp.flatEffect 0 10 SP_FLAT) ] }
  , { name := "live-flat-player", steps :=
        [ -- Non-creature victim: no-op.
          LS stdFix (LiveOp.flatEffect 0 1 SP_FLAT) ] }
  , { name := "live-flat-deadvictim", steps :=
        [ -- Dead creature victim: the arm gates, no threat.
          LS (withDead stdFix 10)
            (LiveOp.flatEffect 0 10 SP_FLAT) ] }
  , { name := "live-flat-deadcaster", steps :=
        [ -- Dead caster: the arm gates, no threat (the
          -- downstream add gate would reject the write
          -- anyway; this pins the arm itself).
          LS (withDead stdFix 0)
            (LiveOp.flatEffect 0 10 SP_FLAT) ] }
  ]

/-- Execute-gate deny traces (JEF-564): dead-victim steps
for the school-damage, heal, and energize arms. The fold
emits the gate verdict; the harness drives `apply_effects`
and diffs full unit identity (health, powers, flags) plus
the threat roster. -/
def execGateTraces : List LiveTrace :=
  [ { name := "live-exec-deaddmg", steps :=
        [ LS (withDead stdFix 10)
            (LiveOp.execGate 0 10 SP_EXEC_DMG) ] }
  , { name := "live-exec-deadheal", steps :=
        [ LS (withDead stdFix 10)
            (LiveOp.execGate 0 10 SP_EXEC_HEAL) ] }
  , { name := "live-exec-deadnrg", steps :=
        [ LS (withDead stdFix 10)
            (LiveOp.execGate 0 10 SP_EXEC_NRG) ] }
  ]

/-- Group-fill selection traces (JEF-478): the dead
member and the dead caster fill (both must-trip
against the old alive-only scan); the all-live
control, the far-member radius arm, and the
level-gate arm pin the passing shape. The fold emits
the filled roster; the harness drives the real
`group_fill_targets` and diffs the filled set. -/
def groupFillTraces : List LiveTrace :=
  [ { name := "live-fill-deadmember", steps :=
        [ LS (withDead stdFix 1)
            (LiveOp.groupFill 0 [0, 1, 2] 30 1) ] }
  , { name := "live-fill-deadcaster", steps :=
        [ LS (withDead stdFix 0)
            (LiveOp.groupFill 0 [0, 1, 2] 30 1) ] }
  , { name := "live-fill-alllive", steps :=
        [ LS stdFix
            (LiveOp.groupFill 0 [0, 1, 2] 30 1) ] }
  , { name := "live-fill-far", steps :=
        [ -- P3 sits at x = 100, past the 30 radius.
          LS stdFix
            (LiveOp.groupFill 0 [0, 3] 30 1) ] }
  , { name := "live-fill-level", steps :=
        [ -- spellLevel 71: P0 (60 + 10) misses, P2
          -- (70 + 10) rides.
          LS stdFix
            (LiveOp.groupFill 0 [0, 2] 30 71) ] }
  ]

/-- Effect-taunt live traces (P-THR-9, ARM A): the permanent
raise plus instant switch, the rowless seat, and the no-op
gates (no remembered victim, player victim, absent units).
Every step runs `alreadyOnCaster = false` — the dont-report
arm is state-identity by theorem
(`effectTauntStep_of_already`) and packet behavior by the
`fix_390_effect_taunt_dont_report_*` Rust tests; the harness
cross-checks the flag against the live melee state and fails
loudly on any mismatch. -/
def effectTauntTraces : List LiveTrace :=
  [ { name := "live-effect-taunt-raise", steps :=
        [ LS stdFix (LiveOp.liveAdd 10 1 (140, 1))
        , LS stdFix (LiveOp.liveAdd 10 0 (40, 1))
        , LS stdFix (LiveOp.selectLive 10 [])
        , LS stdFix (LiveOp.effectTaunt 0 10 false) ] }
  , { name := "live-effect-taunt-rowless", steps :=
        [ LS stdFix (LiveOp.liveAdd 10 1 (140, 1))
        , LS stdFix (LiveOp.selectLive 10 [])
        , LS stdFix (LiveOp.effectTaunt 0 10 false) ] }
  , { name := "live-effect-taunt-no-current", steps :=
        [ LS stdFix (LiveOp.liveAdd 10 1 (140, 1))
        , LS stdFix (LiveOp.liveAdd 10 0 (40, 1))
        , LS stdFix (LiveOp.effectTaunt 0 10 false) ] }
  , { name := "live-effect-taunt-player", steps :=
        [ LS stdFix (LiveOp.effectTaunt 1 0 false) ] }
  , { name := "live-effect-taunt-absent-victim", steps :=
        [ LS stdFix (LiveOp.effectTaunt 0 98 false) ] }
  , { name := "live-effect-taunt-absent-caster", steps :=
        [ LS stdFix (LiveOp.liveAdd 10 1 (140, 1))
        , LS stdFix (LiveOp.selectLive 10 [])
        , LS stdFix (LiveOp.effectTaunt 98 10 false) ] }
  ]

/-- Evade-check live traces (P-THR-9, ARM E over the ARM D
head). A same-kind-only row selects none
(`live-select-same-kind` shape) — but with a `MOD_TAUNT`
holder the head selects the taunter first, so the table is
kept via the some-arm; without a holder the none-arm
wipes. The third trace pins the some-arm with a live
threat row behind the holder. The harness sets the
in-combat precondition the AI loop guarantees, then
asserts the combat/evade flags match the verdict. -/
def evadeCheckTraces : List LiveTrace :=
  [ { name := "live-evade-check-held", steps :=
        [ LS (withHolders stdFix [LH 10 0 9040 [LE 11 0 0]])
            (LiveOp.liveAdd 10 11 (100, 1))
        , LS (withHolders stdFix [LH 10 0 9040 [LE 11 0 0]])
            (LiveOp.evadeCheck 10 [0]) ] }
  , { name := "live-evade-check-unheld", steps :=
        [ LS stdFix (LiveOp.liveAdd 10 11 (100, 1))
        , LS stdFix (LiveOp.evadeCheck 10 []) ] }
  , { name := "live-evade-check-selected", steps :=
        [ LS (withHolders stdFix [LH 10 0 9040 [LE 11 0 0]])
            (LiveOp.liveAdd 10 0 (100, 1))
        , LS (withHolders stdFix [LH 10 0 9040 [LE 11 0 0]])
            (LiveOp.evadeCheck 10 [0]) ] }
  ]

/-- Taunt-aura live traces (P-THR-9, ARM BC): the
wrapper round-trip and the empty-list evict. The first
trace raises P0 40 to the live 140 through temp, stacks
+30 intervening, then fades back to 70 with P1
re-seated and no evict. The second trace raises, wipes
the table through `deleteList` (melee stays on the
taunter — the list op never touches it), then fades
into the evict arm: fresh table, flag set. Both drive
the wrappers directly (no holders planted); the
adopted aura probes cover the holder-to-wrapper
funnel integration. -/
def tauntAuraTraces : List LiveTrace :=
  [ { name := "live-taunt-aura-apply-fade", steps :=
        [ LS stdFix (LiveOp.liveAdd 10 0 (40, 1))
        , LS stdFix (LiveOp.liveAdd 10 1 (140, 1))
        , LS stdFix (LiveOp.selectLive 10 [])
        , LS stdFix (LiveOp.tauntAuraApply 10 0 false false)
        , LS stdFix (LiveOp.liveAdd 10 0 (30, 1))
        , LS stdFix (LiveOp.tauntAuraFade 10 0 true false) ] }
  , { name := "live-taunt-aura-fade-evict", steps :=
        [ LS stdFix (LiveOp.liveAdd 10 0 (40, 1))
        , LS stdFix (LiveOp.liveAdd 10 1 (140, 1))
        , LS stdFix (LiveOp.selectLive 10 [])
        , LS stdFix (LiveOp.tauntAuraApply 10 0 false false)
        , LS stdFix (LiveOp.deleteList 10)
        , LS stdFix (LiveOp.tauntAuraFade 10 0 true false) ] }
  ]

def liveTraces : List LiveTrace :=
  hostAddTraces ++ healAssistTraces ++ damageBonusTraces
    ++ modCritTraces ++ fanoutAuraTraces ++ lifecycleTraces
    ++ liveSelectTraces ++ cthunFlatTraces ++ execGateTraces
    ++ groupFillTraces ++ effectTauntTraces ++ evadeCheckTraces
    ++ tauntAuraTraces

/-! ## Live line assembly -/

def liveStepLine (t : LiveTrace) (idx : Nat) (table : ManagerTable)
    (s : LiveStep) :
    (String × String × String) × ManagerTable :=
  let (verdict, table') := runLiveStep table s
  let inj := jObj
    ([ ("side", jStr "live"), ("trace", jStr t.name)
      , ("step", toString idx)
      , ("op", jStr (liveOpName s.op)), ("fix", jLiveFix s.fix) ]
      ++ jLiveOpParams s.op)
  let outj := jObj
    [ ("verdict", verdict), ("mgrs", jManagers table') ]
  (("thr_step", inj, outj), table')

def liveLines : List LiveTrace → List (String × String × String)
  | [] => []
  | t :: rest =>
      -- Summoned creatures arrive with (empty) AI entries, so every
      -- trace starts with a fresh table per present creature (the
      -- harness asserts the live table set equals this roster
      -- exactly, which is also what pins "no table created" arms).
      let init : ManagerTable := match t.steps with
        | [] => []
        | s :: _ =>
            ((s.fix.units.filter fun u => u.present && !u.isPlayer).map
              fun u => (u.idx, newManager u.idx))
      let (_, lines, _) := t.steps.foldl
        (fun (acc : Nat × List (String × String × String) × ManagerTable) s =>
          let (idx, ls, table) := acc
          let (line, table') := liveStepLine t idx table s
          (idx + 1, ls ++ [line], table'))
        (0, [], init)
      lines ++ liveLines rest

/-! ## Assembly -/

/-- The golden trace JSONL lines, IDs assigned sequentially from 0
(crate traces first, then live traces). -/
def threatGoldenLines : List String :=
  withIds 0 (crateLines crateTraces ++ liveLines liveTraces)

end AzerothSpec.ThreatGen
