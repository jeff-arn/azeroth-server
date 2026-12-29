/-
Golden-TRACE generator over the CD (GCD + cooldown) model (slice CD4).

`lake exe oracle trace` prints one JSON object per line (JSONL) to stdout.
Each line pins one scripted cast attempt to the model's verdict and the
full post-step machine state:

  {"id":0,"fn":"cd_step",
   "in":{"trace":"gcd-boundary","step":0,"now":0,...},
   "lean":{"gate":"allow","gcd":{"0":1500},"store":[...]}}

Schema notes (the Rust DRT in
`vmangos-rs/crates/mangos-map/src/cooldown_trace_tests.rs` parses exactly
this shape; keep the two in sync):

* `"fn"` is always `cd_step`.
* `"in"` carries the step inputs: `trace` (scenario name), `step`
  (0-based index within the trace), `now` (scripted `Map.now_ms`),
  `caster` (fixture caster index: 0 = player, 1 = creature),
  `isplayer`, `action` (`cast` = full `cast_spell` gate+execute,
  `proc` = forced `add_cooldowns` directly, `fade` = aura-fade
  conversion via the real removal funnel, `start` = gate + GCD arm
  only, `finish` = cooldown adds at finish time with the GCD
  untouched, `interrupt` = GCD reset with the store untouched,
  `equip` = the equip on-use lockout fold, JEF-475),
  `spell` (spell-table id),
  `fields` (the 8 `SpellCooldownInfo` inputs: `id`, `cat`, `attr`,
  `ex3`, `rec`, `catrec`, `startcat`, `startrec`), `triggered`,
  `item` (always an object: `{"entry":E,"rows":[...]}` with `E = 0`
  and `rows = []` when no cast item), `forced` (proc recovery; `0`
  unless `action = proc`), and the mod sums the Lean step folded
  with (`gcd_mods`/`cd_mods`, each `{"flat":F,"pct":P}`).
  Equip steps (`action = equip`) additionally carry `equip`
  (`{"entry":E,"flags":F,"rows":[{"spell":S,"trig":T},...]}`; every
  other action omits the key).
* Item rows are JSON arrays of
  `{"spell":S,"cd":C,"cat":K,"catcd":CC}`; `cd`/`catcd` are signed
  (`-1` = no-override sentinel), as are mod `flat`/`pct`. This
  extends the XP golden alphabet (which has no arrays or negatives).
* `"lean"` carries the verdict and the FULL post-step state: `gate`
  (`allow`, `deny:60`, or `na` for proc/fade/equip steps, which run
  no gate — the deny code is rendered from the model's own output, so a
  `23` here would fail the Rust exact-match loudly instead of
  drifting), `gcd` (per-trace-caster `gcd_until` object keyed by
  caster index string), and `store` (the whole `Store` as an array
  of `{"caster","key","expiry","item","perm","cat","spell"}` in fold
  order; the Rust side compares as a set).
* Every other value is a non-negative integer, bool, or string over
  the same safe alphabet as `AzerothSpec.Gen` (no escaping needed).

Branch intent: the 27 traces below step every modeled behavior with
its boundaries (expiry-1 DENIED / expiry ALLOWED for spell entries,
category entries, and `gcd_until`), permanent holds past their
would-be expiry, aura-fade conversion, triggered-cast GCD skip with
guard no-refresh, overwrite after expiry, forced proc adds (passive
bypass, permanent overwrite), the item duration pick (override /
fall-through / sentinel arms), single- vs double-mod selection, the
players-only mod gate, decoy-holder ignoring, two-caster
isolation, (W2b) the start/finish split: GCD armed at start,
cooldowns stamped at finish, reset on interrupt, and (JEF-475) the
equip on-use lockout: 30 s expiry boundary, the `0x80` flag skip,
the empty/non-on-use/unknown skips, multi-row seeding, and the
untouched guard on re-equip. Each named EXC-*
divergence (see `agent-docs/spec-mapping.md`) has at least one pinning
step asserting the modeled Rust side; the Rust test records a hit
per EXC and fails on an empty list. Time stays far below `u32Span`
on every step (the `Nat`-time idealization's scope bound); wrap
behavior is out of scope.
-/

import AzerothSpec.Cooldown
import AzerothSpec.Gen

namespace AzerothSpec.CooldownGen

open AzerothSpec.Cooldown
open AzerothSpec.Gen

/-! ## Spell table (shared with the Rust fixture by id) -/

/-- GCD-only probe (category 1). -/
def s1 : SpellCooldownInfo := ⟨9501, 0, 0, 0, 0, 0, 0, 1, 1500, 0⟩
/-- Pure spell-cooldown probe. -/
def s2 : SpellCooldownInfo := ⟨9502, 0, 0, 0, 0, 8000, 0, 0, 0, 0⟩
/-- Category-only probe (Stealth shape, non-event). -/
def s3 : SpellCooldownInfo := ⟨9503, 38, 0, 0, 0, 0, 10000, 0, 0, 0⟩
/-- Both keys + GCD (category 2, unlike `s1`). -/
def s4 : SpellCooldownInfo := ⟨9504, 7, 0, 0, 0, 8000, 20000, 2, 1500, 0⟩
/-- Cooldown-on-event hold (timed shape). -/
def s5 : SpellCooldownInfo := ⟨9505, 0, 0x0200_0000, 0, 0, 6000, 0, 1, 1500, 0⟩
/-- Cooldown-on-event category-only hold. -/
def s6 : SpellCooldownInfo := ⟨9506, 38, 0x0200_0000, 0, 0, 0, 10000, 0, 0, 0⟩
/-- Passive probe. -/
def s7 : SpellCooldownInfo := ⟨9507, 0, 0x40, 0, 0, 8000, 0, 1, 1500, 0⟩
/-- Double-mod probe (mirrors the CD3 7100/8100 pins at +100 flat). -/
def s8 : SpellCooldownInfo := ⟨9508, 9, 0, 0, 0, 7000, 8000, 1, 1500, 0⟩
/-- GCD-mod probe. -/
def s9 : SpellCooldownInfo := ⟨9509, 0, 0, 0, 0, 0, 0, 1, 1500, 0⟩
/-- Zero-GCD-base probe (EXC-GCD-6). -/
def s10 : SpellCooldownInfo := ⟨9510, 0, 0, 0, 0, 0, 0, 0, 0, 0⟩
/-- Ignore-caster-mods probe. -/
def s11 : SpellCooldownInfo := ⟨9511, 0, 0, 0, 0x2000_0000, 7000, 0, 1, 1500, 0⟩
/-- Item-path probe. -/
def s12 : SpellCooldownInfo := ⟨9512, 5, 0, 0, 0, 5000, 9000, 0, 0, 0⟩
/-- Timed probe (W2b): S4's cooldown shape with a real 500 ms cast
on the Rust side (the Lean fold scripts start/finish times
directly; cast timers themselves are W3 scope). -/
def s13 : SpellCooldownInfo := ⟨9513, 7, 0, 0, 0, 8000, 20000, 2, 1500, 0⟩

def spellById : Nat → SpellCooldownInfo
  | 9501 => s1
  | 9502 => s2
  | 9503 => s3
  | 9504 => s4
  | 9505 => s5
  | 9506 => s6
  | 9507 => s7
  | 9508 => s8
  | 9509 => s9
  | 9510 => s10
  | 9511 => s11
  | 9512 => s12
  | 9513 => s13
  | _ => s1

/-! ## Item table (shared with the Rust fixture by entry) -/

def itemRows : Nat → List ItemSpellRow
  | 9601 => [⟨9512, 3000, 6, 12000⟩]
  | 9602 => [⟨9999, 1111, 22, 2222⟩]
  | 9603 => [⟨9512, -1, 0, -1⟩]
  | _ => []

/-! ## Equip table (shared with the Rust fixture by entry, JEF-475) -/

/-- Known spell ids: the DBC lookup `spellOfId` resolves exactly
these (an equip row naming any other id skips, as the
missing-`SpellEntry` continue). -/
def knownSpellIds : List Nat :=
  [9501, 9502, 9503, 9504, 9505, 9506, 9507, 9508, 9509, 9510, 9511,
    9512, 9513]

def spellOfId (id : Nat) : Option SpellCooldownInfo :=
  if knownSpellIds.contains id then some (spellById id) else none

/-- Equip-item flags by entry: 9612 carries
`ITEM_FLAG_NO_EQUIP_COOLDOWN` (`0x80`), the rest are unflagged. -/
def equipFlags : Nat → Nat
  | 9612 => 0x80
  | _ => 0

/-- Equip-item spell rows by entry (spell id plus trigger): 9611
the basic on-use lockout, 9612 its flagged twin, 9613 every skip
in one item (empty row, on-equip trigger, chance-on-hit trigger,
unknown spell), 9614 two on-use rows, 9615/9616 the guard pair
(same on-use spell on two items). -/
def equipRows : Nat → List EquipSpellRow
  | 9611 => [⟨9510, 0⟩]
  | 9612 => [⟨9510, 0⟩]
  | 9613 => [⟨0, 0⟩, ⟨9510, 1⟩, ⟨9502, 2⟩, ⟨9999, 0⟩]
  | 9614 => [⟨9510, 0⟩, ⟨9502, 0⟩]
  | 9615 => [⟨9510, 0⟩]
  | 9616 => [⟨9510, 0⟩]
  | _ => []

/-! ## Trace scripts -/

/-- Step actions: `cast` runs gate then (on allow) execute; `proc`
runs a forced plain add with no gate; `fade` runs aura-fade
conversion with no gate; `start` runs gate then (on allow) the GCD
arm only; `finish` runs the cooldown adds at finish time with the
GCD untouched; `interrupt` runs the GCD reset with the store
untouched. Start/finish/interrupt steps pair by script order —
the fold keeps no pending-cast state (cast timers are W3 scope);
the Rust replay holds the real slot, so a mispaired script fails
the post-state diff. `equip` runs the equip on-use lockout fold
with no gate (JEF-475). -/
inductive StepAction where
  | cast
  | proc
  | fade
  | start
  | finish
  | interrupt
  | equip
deriving DecidableEq

def actionName : StepAction → String
  | .cast => "cast"
  | .proc => "proc"
  | .fade => "fade"
  | .start => "start"
  | .finish => "finish"
  | .interrupt => "interrupt"
  | .equip => "equip"

structure StepDef where
  now : Nat
  caster : Nat
  isPlayer : Bool
  action : StepAction
  spellId : Nat
  triggered : Bool
  item : Option Nat
  forced : Nat
  equip : Option Nat

structure TraceDef where
  name : String
  casters : List (Nat × Bool)
  gcdMods : SpellModSums
  cdMods : SpellModSums
  steps : List StepDef

def noMods : SpellModSums := ⟨0, 0⟩

/-- Fixture-default ranged attack time in ms (players materialize
2000.0, `player.rs:2357`; creatures default 2000.0): the
`rangedBonus` read for every golden step. No golden stages a
ranged spell, so the value is verdict-inert here; the ranged arm
is pinned synthetically (`rangedBonus_*` pins). -/
def rangedDefault : Nat := 2000

/-- Shorthand: a plain cast step for the player caster. -/
def pc (now spellId : Nat) : StepDef :=
  ⟨now, 0, true, .cast, spellId, false, none, 0, none⟩

/-- Shorthand: a plain cast step with explicit trigger/item. -/
def pci (now spellId : Nat) (triggered : Bool) (item : Option Nat) : StepDef :=
  ⟨now, 0, true, .cast, spellId, triggered, item, 0, none⟩

/-- Shorthand: an equip step for the player caster. `spell` is the
step's fixture-cross-check spell id (a real spell: the DRT looks
it up); the seeded spells come from the item's rows. -/
def pe (now entry spell : Nat) : StepDef :=
  ⟨now, 0, true, .equip, spell, false, none, 0, some entry⟩

def traces : List TraceDef :=
  [ { name := "gcd-boundary", casters := [(0, true)],
      gcdMods := noMods, cdMods := noMods,
      steps := [pc 0 9501, pc 1499 9501, pc 1500 9501] }
  , { name := "cd-boundary", casters := [(0, true)],
      gcdMods := noMods, cdMods := noMods,
      steps := [pc 0 9502, pc 7999 9502, pc 8000 9502] }
  , { name := "cat-boundary", casters := [(0, true)],
      gcdMods := noMods, cdMods := noMods,
      steps := [pc 0 9503, pc 9999 9503, pc 10000 9503] }
  , { name := "gcd-twocat", casters := [(0, true)],
      gcdMods := noMods, cdMods := noMods,
      steps := [pc 0 9501, pc 1000 9504, pc 1500 9504] }
  , { name := "triggered-guard", casters := [(0, true)],
      gcdMods := noMods, cdMods := noMods,
      steps :=
        [ pc 0 9504, pci 1000 9504 true none, pc 1499 9504, pc 1500 9504
        , pc 7999 9504, pc 8000 9504, pc 19999 9504, pc 20000 9504 ] }
  , { name := "overwrite", casters := [(0, true)],
      gcdMods := noMods, cdMods := noMods,
      steps := [pc 0 9502, pc 8000 9502, pc 8000 9501, pc 9500 9501] }
  , { name := "permanent-fade", casters := [(0, true)],
      gcdMods := noMods, cdMods := noMods,
      steps :=
        [ pc 0 9505, pc 5999 9505, pc 6000 9505, pc 999999 9505
        , ⟨1000000, 0, true, .fade, 9505, false, none, 0, none⟩
        , pc 1005999 9505, pc 1006000 9505 ] }
  , { name := "cathold-fade", casters := [(0, true)],
      gcdMods := noMods, cdMods := noMods,
      steps :=
        [ pc 0 9506, pc 50000 9506
        , ⟨50000, 0, true, .fade, 9506, false, none, 0, none⟩
        , pc 59999 9506, pc 60000 9506 ] }
  , { name := "passive-forced", casters := [(0, true)],
      gcdMods := noMods, cdMods := noMods,
      steps :=
        [ pc 0 9507, pc 1000 9507, pc 1500 9507
        , ⟨1500, 0, true, .proc, 9507, false, none, 4000, none⟩
        , pc 5499 9507, pc 5500 9507 ] }
  , { name := "double-mod", casters := [(0, true)],
      gcdMods := noMods, cdMods := ⟨100, 0⟩,
      steps := [pc 0 9508, pc 1500 9508, pc 7100 9508, pc 8100 9508] }
  , { name := "item-single", casters := [(0, true)],
      gcdMods := noMods, cdMods := ⟨100, 0⟩,
      steps :=
        [ pci 0 9512 false (some 9601), pci 12000 9512 false (some 9602)
        , pci 21000 9512 false (some 9603) ] }
  , { name := "gcd-mod", casters := [(0, true)],
      gcdMods := ⟨-600, 0⟩, cdMods := noMods,
      steps := [pc 0 9509, pc 899 9509, pc 900 9509] }
  , { name := "gcd-zero", casters := [(0, true)],
      gcdMods := ⟨500, 0⟩, cdMods := noMods,
      steps := [pc 0 9510, pc 0 9510] }
  , { name := "ignore-mods", casters := [(0, true)],
      gcdMods := ⟨-600, 0⟩, cdMods := ⟨100, 0⟩,
      steps := [pc 0 9511] }
  , { name := "creature", casters := [(1, false)],
      gcdMods := ⟨-600, 0⟩, cdMods := ⟨100, 0⟩,
      steps :=
        [ ⟨0, 1, false, .cast, 9508, false, none, 0, none⟩
        , ⟨7000, 1, false, .cast, 9508, false, none, 0, none⟩
        , ⟨8000, 1, false, .cast, 9508, false, none, 0, none⟩ ] }
  , { name := "decoy", casters := [(0, true)],
      gcdMods := noMods, cdMods := ⟨100, 0⟩,
      steps := [pc 0 9508] }
  , { name := "pct", casters := [(0, true)],
      gcdMods := noMods, cdMods := ⟨0, 50⟩,
      steps := [pc 0 9502, pc 12000 9503, pc 26999 9503, pc 27000 9503] }
  , { name := "proc-overwrite", casters := [(0, true)],
      gcdMods := noMods, cdMods := noMods,
      steps :=
        [ pc 0 9505
        , ⟨1000, 0, true, .proc, 9505, false, none, 4000, none⟩
        , pc 4999 9505, pc 5000 9505 ] }
  , { name := "twocaster", casters := [(0, true), (1, false)],
      gcdMods := noMods, cdMods := noMods,
      steps :=
        [ ⟨0, 0, true, .cast, 9502, false, none, 0, none⟩
        , ⟨0, 1, false, .cast, 9502, false, none, 0, none⟩
        , ⟨7999, 0, true, .cast, 9502, false, none, 0, none⟩
        , ⟨7999, 1, false, .cast, 9502, false, none, 0, none⟩
        , ⟨8000, 0, true, .cast, 9502, false, none, 0, none⟩
        , ⟨8000, 1, false, .cast, 9502, false, none, 0, none⟩ ] }
  , { name := "cdfloor", casters := [(0, true)],
      gcdMods := noMods, cdMods := ⟨-8000, 0⟩,
      steps := [pc 0 9508, pc 1500 9508] }
  , { name := "gcd-timed-start", casters := [(0, true)],
      gcdMods := noMods, cdMods := noMods,
      -- The 500 ms cast finishes inside its start-stamped GCD
      -- window: the deny at 1000 and the boundary allow at 1500
      -- both read the START stamp through the modeled gate (a
      -- second start mid-cast would hit the unmodeled slot gate,
      -- W3 scope, so the trace never scripts one).
      steps :=
        [ ⟨0, 0, true, .start, 9513, false, none, 0, none⟩
        , ⟨500, 0, true, .finish, 9513, false, none, 0, none⟩
        , ⟨1000, 0, true, .start, 9501, false, none, 0, none⟩
        , ⟨1500, 0, true, .start, 9501, false, none, 0, none⟩ ] }
  , { name := "gcd-interrupt", casters := [(0, true)],
      gcdMods := noMods, cdMods := noMods,
      steps :=
        [ ⟨0, 0, true, .start, 9513, false, none, 0, none⟩
        , ⟨1000, 0, true, .interrupt, 9513, false, none, 0, none⟩
        , ⟨1000, 0, true, .start, 9501, false, none, 0, none⟩ ] }
  , { name := "equip-lockout", casters := [(0, true)],
      gcdMods := noMods, cdMods := noMods,
      steps := [pe 0 9611 9510, pc 29999 9510, pc 30000 9510] }
  , { name := "equip-exempt-flag", casters := [(0, true)],
      gcdMods := noMods, cdMods := noMods,
      steps := [pe 0 9612 9510, pc 0 9510] }
  , { name := "equip-exempt-rows", casters := [(0, true)],
      gcdMods := noMods, cdMods := noMods,
      steps := [pe 0 9613 9510, pc 0 9510, pc 0 9502] }
  , { name := "equip-multi", casters := [(0, true)],
      gcdMods := noMods, cdMods := noMods,
      steps :=
        [ pe 0 9614 9510, pc 29999 9502, pc 30000 9502
        , pc 30000 9510 ] }
  , { name := "equip-guard", casters := [(0, true)],
      gcdMods := noMods, cdMods := noMods,
      steps :=
        [ pe 0 9615 9510, pe 1000 9616 9510
        , pc 29999 9510, pc 30000 9510 ] }
  ]

/-! ## Fold + JSONL rendering -/

structure TraceState where
  gcd : GcdStore
  store : Store

def initState : TraceState := ⟨[], emptyStore⟩

/-- Legacy scalar observability for golden emission: the map max
per caster (single-category traces emit exactly the old scalar). -/
def getGcd : GcdStore → Nat → Nat
  | g, q => getGcdMax g q

def jArr (xs : List String) : String :=
  "[" ++ joinWith "," xs ++ "]"

def jRow (r : ItemSpellRow) : String :=
  jObj [("spell", toString r.spellId), ("cd", toString r.cooldown),
    ("cat", toString r.category), ("catcd", toString r.categoryCooldown)]

def jItem (item : Option Nat) : String :=
  match item with
  | some e => jObj [("entry", toString e), ("rows", jArr ((itemRows e).map jRow))]
  | none => jObj [("entry", "0"), ("rows", "[]")]

def jEquipRow (r : EquipSpellRow) : String :=
  jObj [("spell", toString r.spellId), ("trig", toString r.trigger)]

def jEquip (equip : Option Nat) : String :=
  match equip with
  | some e => jObj [("entry", toString e),
      ("flags", toString (equipFlags e)),
      ("rows", jArr ((equipRows e).map jEquipRow))]
  | none => jObj [("entry", "0"), ("flags", "0"), ("rows", "[]")]

def jSums (m : SpellModSums) : String :=
  jObj [("flat", toString m.totalFlat), ("pct", toString m.totalPct)]

def jFields (info : SpellCooldownInfo) : String :=
  jObj [("id", toString info.id), ("cat", toString info.category),
    ("attr", toString info.attributes), ("ex3", toString info.attributesEx3),
    ("rec", toString info.recoveryTime),
    ("catrec", toString info.categoryRecoveryTime),
    ("startcat", toString info.startRecoveryCategory),
    ("startrec", toString info.startRecoveryTime)]

def jEntry (p : Nat × Nat × Entry) : String :=
  jObj [("caster", toString p.1), ("key", toString p.2.1),
    ("expiry", toString p.2.2.expiryMs), ("item", toString p.2.2.itemId),
    ("perm", jBool p.2.2.permanent), ("cat", toString p.2.2.category),
    ("spell", toString p.2.2.spellId)]

/-- One fold step: verdict string plus post-step state (per-category
GCD map + gate, EXC-GCD-2 CLOSED). -/
def runStep (t : TraceDef) (st : TraceState) (s : StepDef) :
    String × TraceState :=
  let info := spellById s.spellId
  match s.action with
  | .cast =>
      let rows := match s.item with | some e => itemRows e | none => []
      -- No cd-trace step stages an aura-triggered cast (`StepDef`
      -- carries no by-aura field), so `false` is exact here.
      match castGate st.gcd s.now s.triggered s.isPlayer false st.store s.caster info s.item rows with
      | some code => (s!"deny:{code}", st)
      | none =>
          -- No cd-trace step stages haste: the default 1.0 read is
          -- exact (players materialize 1.0; the gate needs 133).
          let (g', store') := onCastExecuted st.gcd s.caster s.now st.store
            s.triggered s.isPlayer info t.gcdMods 1 t.cdMods s.item rows
            rangedDefault
          -- EXC-CD-5: the plain path re-arms the GCD from the
          -- recorded spell recovery; the item path re-arms through
          -- `rearmAfterItem` (landed JEF-558 CD-10).
          let g'' :=
            match s.item with
            | none => rearmAfterPlain g' st.store s.now s.caster s.isPlayer
                info t.cdMods none rangedDefault
            | some itemEntry => rearmAfterItem g' st.store s.now s.caster
                s.isPlayer info itemEntry rows t.cdMods rangedDefault
          ("allow", ⟨g'', store'⟩)
  | .start =>
      let rows := match s.item with | some e => itemRows e | none => []
      -- As above: no staged by-aura casts, `false` is exact.
      match castGate st.gcd s.now s.triggered s.isPlayer false st.store s.caster info s.item rows with
      | some code => (s!"deny:{code}", st)
      | none =>
          let g' := armGcd st.gcd s.caster s.now s.triggered s.isPlayer info t.gcdMods 1
          ("allow", ⟨g', st.store⟩)
  | .finish =>
      let rows := match s.item with | some e => itemRows e | none => []
      let (g', store') := onCastFinished st.gcd s.now st.store s.caster
        s.isPlayer info t.cdMods s.item rows rangedDefault
      let g'' :=
        match s.item with
        | none => rearmAfterPlain g' st.store s.now s.caster s.isPlayer
            info t.cdMods none rangedDefault
        | some itemEntry => rearmAfterItem g' st.store s.now s.caster
            s.isPlayer info itemEntry rows t.cdMods rangedDefault
      ("na", ⟨g'', store'⟩)
  | .interrupt =>
      let g' := resetGcd st.gcd s.caster s.triggered info
      ("na", ⟨g', st.store⟩)
  | .proc =>
      let store' := addCooldowns st.store s.now s.caster s.isPlayer info
        t.cdMods (some s.forced)
      let g' := rearmAfterPlain st.gcd st.store s.now s.caster s.isPlayer
        info t.cdMods (some s.forced)
      ("na", ⟨g', store'⟩)
  | .fade =>
      let heldRows :=
        match lookup st.store s.caster s.spellId with
        | some held => itemRows held.itemId
        | none => []
      let store' := startEventCooldown st.store s.now s.caster s.isPlayer
        info t.cdMods heldRows rangedDefault
      ("na", { st with store := store' })
  | .equip =>
      -- Named residual: the Rust forced adds inside the equip fold
      -- would re-arm a globally-flagged category, but no golden
      -- equip spell carries a category, so the fold is GCD-silent
      -- here (see `rearmAfterPlain`).
      let entry := match s.equip with | some e => e | none => 0
      let store' := applyEquipCooldown st.store s.now s.caster s.isPlayer
        (equipFlags entry) (equipRows entry) spellOfId t.cdMods
      ("na", { st with store := store' })

def stepLine (t : TraceDef) (idx : Nat) (st : TraceState) (s : StepDef) :
    (String × String × String) × TraceState :=
  let info := spellById s.spellId
  let (verdict, st') := runStep t st s
  -- Equip steps carry their inputs in a dedicated `equip` object;
  -- every other action omits the key, so the pre-JEF-475 lines
  -- render byte-identically.
  let base :=
    [ ("trace", jStr t.name), ("step", toString idx)
    , ("now", toString s.now), ("caster", toString s.caster)
    , ("isplayer", jBool s.isPlayer), ("action", jStr (actionName s.action))
    , ("spell", toString s.spellId), ("fields", jFields info)
    , ("triggered", jBool s.triggered), ("item", jItem s.item)
    , ("forced", toString s.forced)
    , ("gcd_mods", jSums t.gcdMods), ("cd_mods", jSums t.cdMods) ]
  let inj := jObj (match s.action with
    | .equip => base ++ [("equip", jEquip s.equip)]
    | _ => base)
  let gcdj := jObj (t.casters.map fun (c, _) =>
    (toString c, toString (getGcd st'.gcd c)))
  let outj := jObj
    [ ("gate", jStr verdict), ("gcd", gcdj)
    , ("store", jArr (st'.store.map jEntry)) ]
  (("cd_step", inj, outj), st')

def traceLines : Nat → List TraceDef → List (String × String × String)
  | _, [] => []
  | _, t :: rest =>
      let (_, lines, _) := t.steps.foldl
        (fun (acc : Nat × List (String × String × String) × TraceState) s =>
          let (idx, ls, st) := acc
          let (line, st') := stepLine t idx st s
          (idx + 1, ls ++ [line], st'))
        (0, [], initState)
      lines ++ traceLines 0 rest

/-- The golden trace JSONL lines, IDs assigned sequentially from 0. -/
def traceGoldenLines : List String := withIds 0 (traceLines 0 traces)

end AzerothSpec.CooldownGen
