/-
Loot trace-DRT emitter over the LootCore/LootGen/LootRights/LootRolls/
LootWindow model (JEF-353 loot trace DRT slice).

`lake exe oracle loot` prints one JSON object per line (JSONL) to stdout.
Each line pins one scripted loot step to the model's verdict plus the
full folded post-step state:

  {"id":0,"fn":"loot_step","in":{...},"lean":{...}}

Schema notes (the Rust DRT in
`vmangos-rs/crates/mangos-map/src/loot_trace_tests.rs` parses exactly
this shape; keep the two in sync):

* `"fn"` is always `loot_step`.
* `"in"` carries `trace`, `step`, `seed`, `action`, plus per-action
  scripted inputs. Every random draw is an explicit input: `chance`
  draws are `F32Input` objects (`{"bits","num","den","label"}`), `pick`
  draws and dice are plain Nats. Extraction inputs (values the real
  code reads from live state: usability, condition outcomes, held
  counts, zone ids, precomputed float factors) are scripted in `in`
  and CROSS-CHECKED by the Rust side against the real reads; the
  golden step fails if they disagree.
* `"lean"` carries the model verdict plus the full folded post-step
  projection (all window states, taps, windows, deadlines, marks, GO
  runtimes, money, held counts, positions, death/stand rows, player
  rows, clock). Pure generation actions (`gen_money`, `gen_loot`,
  `gen_questdrop`) carry outcomes only: they run against scratch
  stores with no `Map`, so there is no folded state to project.
* Float discipline follows `AzerothSpec.Gen`: every `f32` on both
  sides is the exact value of identical bits (`f32ToRat` here,
  `f32::from_bits` there). Chances, rates, positions, rolls, and
  factors are all `F32Input`s. Rust intermediate roundings are kept
  exact by construction (rates in {0.5, 1, 1.5-exact, 2}, products
  that never round); the two precomputed factors (insignia
  levelFactor, vein chance) are author-computed `f32` bits whose
  transcription the Rust side re-verifies, with truncation margins
  checked at author time.
* Hash-ordered Rust collections (`allowed_looters`, `players_looting`,
  money near-sets, resend order) are compared as SORTED sets on both
  sides; order is not diffed (honest gap, see spec-mapping).
-/
import AzerothSpec.LootCore
import AzerothSpec.LootGen
import AzerothSpec.LootRights
import AzerothSpec.LootRolls
import AzerothSpec.LootWindow
import AzerothSpec.Gen

namespace AzerothSpec.LootTraceGen

open AzerothSpec.LootCore AzerothSpec.LootGen AzerothSpec.LootRights
  AzerothSpec.LootRolls AzerothSpec.LootWindow AzerothSpec.Gen

/-! ## f32 constants (bits verified against Rust `f32::from_bits`) -/

def f100 : F32Input := ⟨1120403456, "100"⟩
def f50 : F32Input := ⟨1112014848, "50"⟩
def f40 : F32Input := ⟨1109393408, "40"⟩
def f60 : F32Input := ⟨1114636288, "60"⟩
def f33 : F32Input := ⟨1107558400, "33"⟩
def f80 : F32Input := ⟨1117782016, "80"⟩
def f79 : F32Input := ⟨1117650944, "79"⟩
def f81 : F32Input := ⟨1117913088, "81"⟩
def f10 : F32Input := ⟨1092616192, "10"⟩
def f95 : F32Input := ⟨1119748096, "95"⟩
def f45 : F32Input := ⟨1110704128, "45"⟩
def f5 : F32Input := ⟨1084227584, "5"⟩
def f25 : F32Input := ⟨1103626240, "25"⟩
def f1 : F32Input := ⟨1065353216, "1"⟩
def f2 : F32Input := ⟨1073741824, "2"⟩
def f0_5 : F32Input := ⟨1056964608, "0.5"⟩
def f1_5 : F32Input := ⟨1069547520, "1.5"⟩
def f3 : F32Input := ⟨1077936128, "3"⟩
def f4 : F32Input := ⟨1082130432, "4"⟩
def f6 : F32Input := ⟨1086324736, "6"⟩
def f0 : F32Input := ⟨0, "0"⟩
def f20 : F32Input := ⟨1101004800, "20"⟩
def f30 : F32Input := ⟨1106247680, "30"⟩
def f74 : F32Input := ⟨1116995584, "74"⟩
def fVein74 : F32Input := ⟨1117030373, "vein74"⟩
def f220 : F32Input := ⟨1130102784, "220"⟩
def f224 : F32Input := ⟨1130364928, "224"⟩
def f150 : F32Input := ⟨1125515264, "150"⟩
def fHomeX : F32Input := ⟨3322662912, "-8948"⟩
def fHomeY : F32Input := ⟨3271688192, "-130"⟩
def fHomeZ : F32Input := ⟨1118240768, "83.5"⟩
def fLakeX : F32Input := ⟨3313413079, "-4074.74"⟩
def fLakeY : F32Input := ⟨3299113288, "-1315.79"⟩
def f7 : F32Input := ⟨1088421888, "7"⟩
def f12_5 : F32Input := ⟨1095237632, "12.5"⟩
def f62_5 : F32Input := ⟨1115291648, "62.5"⟩
def f37_5 : F32Input := ⟨1108738048, "37.5"⟩
def f99 : F32Input := ⟨1120272384, "99"⟩
def f9 : F32Input := ⟨1091567616, "9"⟩
def f16 : F32Input := ⟨1098907648, "16"⟩
def f36 : F32Input := ⟨1108344832, "36"⟩
def f28 : F32Input := ⟨1105199104, "28"⟩
def fInsig60 : F32Input := ⟨1085492741, "5.603274"⟩
def f389 : F32Input := ⟨1053240066, "0.389"⟩
def f74_3 : F32Input := ⟨1117034906, "74.3"⟩
def f75_5 : F32Input := ⟨1117192192, "75.5"⟩

def f32num (x : F32Input) : Rat := f32ToRat x.bits

/-! ## Fixture row types (one trace's static tables) -/

/-- A scripted position (exact f32 bits per axis). -/
structure LPos where
  x : F32Input
  y : F32Input
  z : F32Input

def homePos : LPos := ⟨fHomeX, fHomeY, fHomeZ⟩
def lakePos : LPos := ⟨fLakeX, fLakeY, fHomeZ⟩

def jPos (p : LPos) : String :=
  jObj [("x", jFloat p.x), ("y", jFloat p.y), ("z", jFloat p.z)]

def mkPosOf (p : LPos) : LootCore.Pos :=
  { x := f32num p.x, y := f32num p.y, z := f32num p.z }

def posDistSq (a b : LPos) : Rat :=
  let dx := f32num a.x - f32num b.x
  let dy := f32num a.y - f32num b.y
  let dz := f32num a.z - f32num b.z
  dx * dx + dy * dy + dz * dz

/-- Player fixture row. `group` is `none` for ungrouped. -/
structure PlayerRow where
  idx : Nat
  low : Nat
  race : Nat
  cls : Nat
  level : Nat
  group : Option Nat
  method : Nat
  threshold : Nat
  master : Nat
  pos : LPos
  money : Nat
  played : Nat

def jPlayerRow (r : PlayerRow) : String :=
  jObj [("idx", toString r.idx), ("low", toString r.low),
    ("race", toString r.race), ("cls", toString r.cls),
    ("level", toString r.level),
    ("group", match r.group with | none => "-1" | some g => toString g),
    ("method", toString r.method), ("threshold", toString r.threshold),
    ("master", toString r.master), ("pos", jPos r.pos),
    ("money", toString r.money), ("played", toString r.played)]

/-- Creature spawn fixture row. -/
structure SpawnRow where
  idx : Nat
  spawn : Nat
  entry : Nat
  loot : Nat
  goldMin : Nat
  goldMax : Nat
  pick : Nat
  skin : Nat
  ctype : Nat
  level : Nat
  rank : Nat
  static1 : Nat
  pos : LPos

def jSpawnRow (r : SpawnRow) : String :=
  jObj [("idx", toString r.idx), ("spawn", toString r.spawn),
    ("entry", toString r.entry), ("loot", toString r.loot),
    ("gold_min", toString r.goldMin), ("gold_max", toString r.goldMax),
    ("pick", toString r.pick), ("skin", toString r.skin),
    ("ctype", toString r.ctype), ("level", toString r.level),
    ("rank", toString r.rank), ("static1", toString r.static1),
    ("pos", jPos r.pos)]

/-- Item prototype fixture row (subset the loot seam reads). -/
structure ProtoRow where
  id : Nat
  quality : Nat
  flags : Nat
  startQuest : Nat
  extra : Nat
  clsMask : Nat
  raceMask : Nat
  maxCount : Nat
  stackable : Nat
  display : Nat

def jProtoRow (r : ProtoRow) : String :=
  jObj [("id", toString r.id), ("quality", toString r.quality),
    ("flags", toString r.flags), ("start_quest", toString r.startQuest),
    ("extra", toString r.extra), ("cls_mask", toString r.clsMask),
    ("race_mask", toString r.raceMask),
    ("max_count", toString r.maxCount),
    ("stackable", toString r.stackable),
    ("display", toString r.display)]

def stdProto (id quality : Nat) : ProtoRow :=
  ⟨id, quality, 0, 0, 0, 4294967295, 4294967295, 0, 20, id⟩

/-- Quest template fixture row. -/
structure QuestRow where
  id : Nat
  r1 : Nat
  c1 : Nat
  r2 : Nat
  c2 : Nat
  r3 : Nat
  c3 : Nat
  r4 : Nat
  c4 : Nat
  repeatable : Bool

def jQuestRow (r : QuestRow) : String :=
  jObj [("id", toString r.id),
    ("r1", toString r.r1), ("c1", toString r.c1),
    ("r2", toString r.r2), ("c2", toString r.c2),
    ("r3", toString r.r3), ("c3", toString r.c3),
    ("r4", toString r.r4), ("c4", toString r.c4),
    ("repeatable", jBool r.repeatable)]

structure QStatusRow where
  player : Nat
  quest : Nat
  status : Nat

def jQStatusRow (r : QStatusRow) : String :=
  jObj [("player", toString r.player), ("quest", toString r.quest),
    ("status", toString r.status)]

/-- Condition fixture row: type 0 (NONE, always true) or 6 (TEAM gate). -/
structure CondRow where
  id : Nat
  ctype : Nat
  team : Nat

def jCondRow (r : CondRow) : String :=
  jObj [("id", toString r.id), ("ctype", toString r.ctype),
    ("team", toString r.team)]

/-- Loot template fixture row. `store`: 0 creature, 1 gameobject,
2 fishing, 3 reference, 4 disenchant, 5 skinning, 6 pickpocket,
7 mail, 8 spell. -/
structure TemplateRow where
  store : Nat
  loot : Nat
  item : Nat
  chance : F32Input
  minref : Int
  group : Nat
  quest : Bool
  max : Nat
  cond : Nat

def jTemplateRow (r : TemplateRow) : String :=
  jObj [("store", toString r.store), ("loot", toString r.loot),
    ("item", toString r.item), ("chance", jFloat r.chance),
    ("minref", toString r.minref), ("group", toString r.group),
    ("quest", jBool r.quest), ("max", toString r.max),
    ("cond", toString r.cond)]

def stdRow (store loot item : Nat) : TemplateRow :=
  ⟨store, loot, item, f100, 1, 0, false, 1, 0⟩

/-- GameObject fixture row. -/
structure GoRow where
  idx : Nat
  entry : Nat
  gotype : Nat
  data : List Nat
  minMoney : Nat
  maxMoney : Nat
  pos : LPos
  spawnedDefault : Bool
  respawnDelay : Nat
  lootState : Nat
  owner : Nat := 0

def jGoRow (r : GoRow) : String :=
  jObj [("idx", toString r.idx), ("entry", toString r.entry),
    ("gotype", toString r.gotype),
    ("data", "[" ++ joinWith "," (r.data.map toString) ++ "]"),
    ("min_money", toString r.minMoney),
    ("max_money", toString r.maxMoney), ("pos", jPos r.pos),
    ("spawned_default", jBool r.spawnedDefault),
    ("respawn_delay", toString r.respawnDelay),
    ("loot_state", toString r.lootState),
    ("owner", toString r.owner)]

/-- Bones (corpse) fixture row. -/
structure BonesRow where
  idx : Nat
  low : Nat
  owner : Nat
  pos : LPos

def jBonesRow (r : BonesRow) : String :=
  jObj [("idx", toString r.idx), ("low", toString r.low),
    ("owner", toString r.owner), ("pos", jPos r.pos)]

structure PetRow where
  low : Nat
  owner : Nat

def jPetRow (r : PetRow) : String :=
  jObj [("low", toString r.low), ("owner", toString r.owner)]

structure AreaRow where
  id : Nat
  zone : Nat
  flag : Nat

def jAreaRow (r : AreaRow) : String :=
  jObj [("id", toString r.id), ("zone", toString r.zone),
    ("flag", toString r.flag)]

structure MapRow where
  id : Nat
  mtype : Nat

def jMapRow (r : MapRow) : String :=
  jObj [("id", toString r.id), ("mtype", toString r.mtype)]

/-! ## Fixture to model conversions -/

def entryOfRow (r : TemplateRow) : LootCore.StoreItem :=
  { itemid := r.item, chance := f32num r.chance,
    mincountOrRef := r.minref, group := r.group,
    needsQuest := r.quest, maxcount := r.max, conditionId := r.cond }

def rowsToStore (rows : List TemplateRow) (store : Nat) (_loot : Nat) :
    List (Nat × LootGen.Template) :=
  -- One template per loot id within the store (traces use one loot
  -- id per (store, step) except reference rows, which live in the
  -- reference store table).
  let loots := (rows.filter (fun r => r.store = store)).map (fun r => r.loot)
  let uniq := loots.foldl (fun (acc : List Nat) l =>
    if acc.contains l then acc else acc ++ [l]) []
  uniq.map (fun l =>
    (l, buildTemplate ((rows.filter (fun r => r.store = store && r.loot = l)).map entryOfRow)))

def refsOf (rows : List TemplateRow) : List (Nat × LootGen.Template) :=
  rowsToStore rows 3 0

def storeOf (rows : List TemplateRow) (store : Nat) : List (Nat × LootGen.Template) :=
  rowsToStore rows store 0

def protoOfRow (r : ProtoRow) : LootCore.Proto :=
  { itemid := r.id, quality := r.quality, flags := r.flags,
    startQuest := r.startQuest, extraFlags := r.extra }

def protosOf (rows : List ProtoRow) : List LootCore.Proto :=
  rows.map protoOfRow

def questOfRow (r : QuestRow) : LootRights.QuestTemplate :=
  { quest := r.id,
    reqItems := [(r.r1, r.c1), (r.r2, r.c2), (r.r3, r.c3), (r.r4, r.c4)],
    repeatable := r.repeatable }

def optNat (o : Option Nat) : String :=
  match o with | none => "-1" | some n => toString n

/-! ## Window identity, fold state, JSON -/

/-- Window identity: kind 0 creature, 1 GO, 2 bones; idx within kind. -/
structure WinId where
  kind : Nat
  id : Nat
deriving DecidableEq

def jWinId (w : WinId) : String :=
  jObj [("kind", toString w.kind), ("id", toString w.id)]

def jSlotItem (s : LootCore.SlotItem) : String :=
  jObj [("id", toString s.itemid), ("count", toString s.count),
    ("cond", toString s.conditionId),
    ("quest", jBool s.needsQuest), ("ffa", jBool s.freeforall),
    ("looted", jBool s.isLooted), ("blocked", jBool s.isBlocked),
    ("counted", jBool s.isCounted),
    ("under", jBool s.isUnderthreshold),
    ("owner", toString s.lootOwner)]

def jMark (m : LootCore.QuestMark) : String :=
  jObj [("idx", toString m.index), ("looted", jBool m.isLooted)]

def jMarkList (ms : List (Nat × List LootCore.QuestMark)) : String :=
  "[" ++ joinWith "," (ms.map (fun (p, l) =>
    jObj [("player", toString p),
      ("marks", "[" ++ joinWith "," (l.map jMark) ++ "]")])) ++ "]"

def jVote (v : Nat × Nat) : String :=
  jObj [("voter", toString v.1), ("choice", toString v.2)]

def jRoll (r : LootCore.RollState) : String :=
  jObj [("slot", toString r.itemSlot), ("item", toString r.itemid),
    ("count", toString r.count),
    ("votes", "[" ++ joinWith "," (r.votes.map jVote) ++ "]"),
    ("need", toString r.totalNeed), ("greed", toString r.totalGreed),
    ("pass", toString r.totalPass),
    ("deadline", toString r.deadlineMs)]

def jLootState (s : LootCore.LootState) : String :=
  jObj [("gold", toString s.gold),
    ("items", "[" ++ joinWith "," (s.items.map jSlotItem) ++ "]"),
    ("quest", "[" ++ joinWith "," (s.questItems.map jSlotItem) ++ "]"),
    ("unlooted", toString s.unlootedCount),
    ("team", toString s.team), ("rr", toString s.roundRobinPlayer),
    ("allowed", "[" ++ joinWith "," (s.allowedLooters.map toString) ++ "]"),
    ("looting", "[" ++ joinWith "," (s.playersLooting.map toString) ++ "]"),
    ("ffa_flag", jBool s.hasFfaQuestItems),
    ("loot_id", toString s.lootId),
    ("body", jBool s.bodyProcessed), ("skin", jBool s.lootForSkin),
    ("personal", jBool s.personal),
    ("rolls", "[" ++ joinWith "," (s.rolls.map jRoll) ++ "]"),
    ("qmarks", jMarkList s.playerQuestItems),
    ("fmarks", jMarkList s.playerFfaItems),
    ("cmarks", jMarkList s.playerCondItems)]

def jTap (t : LootCore.Tap) : String :=
  jObj [("recipient", toString t.recipient),
    ("group", optNat t.groupId)]

def jGenItem (g : LootCore.GeneratedItem) : String :=
  jObj [("id", toString g.itemid), ("count", toString g.count),
    ("cond", toString g.conditionId),
    ("quest", jBool g.needsQuest), ("ffa", jBool g.freeforall)]

def jGenerated (g : LootCore.Generated) : String :=
  jObj [("items", "[" ++ joinWith "," (g.items.map jGenItem) ++ "]"),
    ("quest", "[" ++ joinWith "," (g.questItems.map jGenItem) ++ "]"),
    ("ffa_flag", jBool g.hasFfaQuestItems)]

/-- Folded GO runtime (loot-relevant projection). -/
structure GoRt where
  lootState : Nat
  uses : Nat
  cooldown : Nat
  justDeactivated : Bool
deriving DecidableEq

def jGoRt (r : GoRt) : String :=
  jObj [("loot_state", toString r.lootState),
    ("uses", toString r.uses), ("cooldown", toString r.cooldown),
    ("just_deact", jBool r.justDeactivated)]

/-- Mutable per-player row (group/method/threshold/master mutate). -/
structure PRow where
  low : Nat
  group : Option Nat
  method : Nat
  threshold : Nat
  master : Nat
  offmap : Bool
  dead : Bool
  stand : Nat
  stun : Bool
deriving DecidableEq

def jPRow (idx : Nat) (r : PRow) : String :=
  jObj [("idx", toString idx), ("low", toString r.low),
    ("group", optNat r.group), ("method", toString r.method),
    ("threshold", toString r.threshold),
    ("master", toString r.master), ("offmap", jBool r.offmap),
    ("dead", jBool r.dead), ("stand", toString r.stand),
    ("stun", jBool r.stun)]

/-! ## Step and trace definitions -/

/-- One scripted step. Every field has a default; per-action smart
constructors below fill the relevant ones. `player`/`player2` are
player IDXs (0-based into the trace roster); `cidx`/`gidx`/`bidx`
are creature/GO/bones IDXs. -/
structure StepDef where
  action : String := "sync"
  player : Nat := 0
  player2 : Nat := 0
  cidx : Nat := 0
  gidx : Nat := 0
  bidx : Nat := 0
  wkind : Nat := 0
  wid : Nat := 0
  slot : Nat := 0
  choice : Nat := 0
  kind : Nat := 0
  chance : List F32Input := []
  pick : List Nat := []
  dice : List Nat := []
  dice2 : List Nat := []
  conditionOk : Bool := true
  hasQuestUsed : Bool := false
  protoKnown : Bool := true
  grantOk : Bool := true
  grant : Nat := 0
  usable : List Bool := []
  winnerOnMap : Bool := true
  winnerOnMap2 : Bool := true
  protoKnown2 : Bool := true
  grantOk2 : Bool := true
  zone : Nat := 0
  subzone : Nat := 0
  subHas : Bool := false
  zoneHas : Bool := false
  levelFactor : F32Input := f1
  reach : F32Input := f5
  veinChance : F32Input := f50
  veinRoll : F32Input := f10
  holeDraw : Nat := 0
  victim : Option Nat := none
  victimIsPet : Bool := false
  insignia : Bool := false
  pos : LPos := homePos
  group : Option Nat := none
  method : Nat := 3
  threshold : Nat := 2
  master : Nat := 0
  dead : Bool := false
  stand : Nat := 0
  stun : Bool := false
  skill : Nat := 0
  skillVal : Nat := 0
  quest : Nat := 0
  qstatus : Nat := 0
  nowMs : Nat := 0
  nowUnix : Nat := 0
  attackerKind : Nat := 0
  attackerId : Nat := 0
  victimKind : Nat := 0
  victimId : Nat := 0
  targetKind : Nat := 0
  targetId : Nat := 0
  stored : Nat := 0
  store : Nat := 0
  loot : Nat := 0
  team : Nat := 469
  qrates : List F32Input := []
  refRate : F32Input := f1
  moneyRate : F32Input := f1
  condTeams : List (Nat × Nat) := []
  genGroup : Nat := 0
  minAmount : Nat := 0
  maxAmount : Nat := 0
  which : Nat := 0
  otherGatesPass : Bool := false
  expectCode : Nat := 999
  installLoots : List (WinId × LootCore.LootState) := []
  installTaps : List (Nat × LootCore.Tap) := []
  installWindows : List (Nat × WinId) := []
  installDeadlines : List (Nat × Nat) := []
  installMarks : List Nat := []
  hostile : Bool := true
  useRange : Bool := true
  lake : Bool := false
  refLoot : Nat := 0
  skinFlag : Bool := true

def jWinLoot (w : WinId × LootCore.LootState) : String :=
  jObj [("win", jWinId w.1), ("state", jLootState w.2)]

def jTapRow (t : Nat × LootCore.Tap) : String :=
  jObj [("victim", toString t.1), ("tap", jTap t.2)]

def jWindowRow (w : Nat × WinId) : String :=
  jObj [("player", toString w.1), ("win", jWinId w.2)]

/-- The `in` object fields for one step (schema contract with the Rust
DRT). Sync steps append the `fixture` tables. -/
def stepInFields (trace : String) (step seed : Nat) (sd : StepDef) :
    List (String × String) :=
  [("trace", jStr trace), ("step", toString step),
    ("seed", toString seed), ("action", jStr sd.action),
    ("player", toString sd.player), ("player2", toString sd.player2),
    ("cidx", toString sd.cidx), ("gidx", toString sd.gidx),
    ("bidx", toString sd.bidx), ("wkind", toString sd.wkind),
    ("wid", toString sd.wid), ("slot", toString sd.slot),
    ("choice", toString sd.choice), ("kind", toString sd.kind),
    ("chance", "[" ++ joinWith "," (sd.chance.map jFloat) ++ "]"),
    ("pick", "[" ++ joinWith "," (sd.pick.map toString) ++ "]"),
    ("dice", "[" ++ joinWith "," (sd.dice.map toString) ++ "]"),
    ("dice2", "[" ++ joinWith "," (sd.dice2.map toString) ++ "]"),
    ("condition_ok", jBool sd.conditionOk),
    ("has_quest_used", jBool sd.hasQuestUsed),
    ("proto_known", jBool sd.protoKnown),
    ("grant_ok", jBool sd.grantOk), ("grant", toString sd.grant),
    ("usable", "[" ++ joinWith "," (sd.usable.map jBool) ++ "]"),
    ("winner_on_map", jBool sd.winnerOnMap),
    ("winner_on_map2", jBool sd.winnerOnMap2),
    ("proto_known2", jBool sd.protoKnown2),
    ("grant_ok2", jBool sd.grantOk2),
    ("zone", toString sd.zone), ("subzone", toString sd.subzone),
    ("sub_has", jBool sd.subHas), ("zone_has", jBool sd.zoneHas),
    ("level_factor", jFloat sd.levelFactor),
    ("reach", jFloat sd.reach),
    ("vein_chance", jFloat sd.veinChance),
    ("vein_roll", jFloat sd.veinRoll),
    ("hole_draw", toString sd.holeDraw),
    ("victim", optNat sd.victim),
    ("victim_is_pet", jBool sd.victimIsPet),
    ("insignia", jBool sd.insignia),
    ("pos", jPos sd.pos), ("group", optNat sd.group),
    ("method", toString sd.method),
    ("threshold", toString sd.threshold),
    ("master", toString sd.master), ("dead", jBool sd.dead),
    ("stand", toString sd.stand), ("stun", jBool sd.stun),
    ("skill", toString sd.skill),
    ("skill_val", toString sd.skillVal),
    ("quest", toString sd.quest), ("qstatus", toString sd.qstatus),
    ("now_ms", toString sd.nowMs), ("now_unix", toString sd.nowUnix),
    ("attacker_kind", toString sd.attackerKind),
    ("attacker_id", toString sd.attackerId),
    ("victim_kind", toString sd.victimKind),
    ("victim_id", toString sd.victimId),
    ("target_kind", toString sd.targetKind),
    ("target_id", toString sd.targetId),
    ("stored", toString sd.stored), ("store", toString sd.store),
    ("loot", toString sd.loot), ("team", toString sd.team),
    ("qrates", "[" ++ joinWith "," (sd.qrates.map jFloat) ++ "]"),
    ("ref_rate", jFloat sd.refRate),
    ("money_rate", jFloat sd.moneyRate),
    ("cond_teams", "[" ++ joinWith ","
      (sd.condTeams.map (fun c =>
        jObj [("id", toString c.1), ("team", toString c.2)])) ++ "]"),
    ("gen_group", toString sd.genGroup),
    ("min_amount", toString sd.minAmount),
    ("max_amount", toString sd.maxAmount),
    ("which", toString sd.which),
    ("other_gates_pass", jBool sd.otherGatesPass),
    ("expect_code", toString sd.expectCode),
    ("install_loots", "[" ++ joinWith "," (sd.installLoots.map jWinLoot) ++ "]"),
    ("install_taps", "[" ++ joinWith "," (sd.installTaps.map jTapRow) ++ "]"),
    ("install_windows", "[" ++ joinWith "," (sd.installWindows.map jWindowRow) ++ "]"),
    ("install_deadlines", "[" ++ joinWith ","
      (sd.installDeadlines.map (fun d =>
        jObj [("victim", toString d.1), ("ms", toString d.2)])) ++ "]"),
    ("install_marks", "[" ++ joinWith "," (sd.installMarks.map toString) ++ "]"),
    ("hostile", jBool sd.hostile), ("use_range", jBool sd.useRange),
    ("lake", jBool sd.lake), ("ref_loot", toString sd.refLoot),
    ("skin_flag", jBool sd.skinFlag)]

def stepInJson (trace : String) (step seed : Nat) (sd : StepDef) : String :=
  jObj (stepInFields trace step seed sd)

/-- One trace: fixture tables plus scripted steps. -/
structure TraceDef where
  name : String
  seed : Nat
  players : List PlayerRow := []
  pets : List PetRow := []
  summons : List PetRow := []
  spawns : List SpawnRow := []
  protos : List ProtoRow := []
  quests : List QuestRow := []
  qstatus : List QStatusRow := []
  conds : List CondRow := []
  templates : List TemplateRow := []
  gos : List GoRow := []
  bones : List BonesRow := []
  areas : List AreaRow := []
  maps : List MapRow := []
  locks : List (Nat × Nat) := []
  disabled : List Nat := []
  steps : List StepDef := []

def traceSyncJson (tr : TraceDef) : String :=
  jObj [("name", jStr tr.name), ("seed", toString tr.seed),
    ("players", "[" ++ joinWith "," (tr.players.map jPlayerRow) ++ "]"),
    ("pets", "[" ++ joinWith "," (tr.pets.map jPetRow) ++ "]"),
    ("summons", "[" ++ joinWith "," (tr.summons.map jPetRow) ++ "]"),
    ("spawns", "[" ++ joinWith "," (tr.spawns.map jSpawnRow) ++ "]"),
    ("protos", "[" ++ joinWith "," (tr.protos.map jProtoRow) ++ "]"),
    ("quests", "[" ++ joinWith "," (tr.quests.map jQuestRow) ++ "]"),
    ("qstatus", "[" ++ joinWith "," (tr.qstatus.map jQStatusRow) ++ "]"),
    ("conds", "[" ++ joinWith "," (tr.conds.map jCondRow) ++ "]"),
    ("templates", "[" ++ joinWith "," (tr.templates.map jTemplateRow) ++ "]"),
    ("gos", "[" ++ joinWith "," (tr.gos.map jGoRow) ++ "]"),
    ("bones", "[" ++ joinWith "," (tr.bones.map jBonesRow) ++ "]"),
    ("areas", "[" ++ joinWith "," (tr.areas.map jAreaRow) ++ "]"),
    ("maps", "[" ++ joinWith "," (tr.maps.map jMapRow) ++ "]"),
    ("locks", "[" ++ joinWith ","
      (tr.locks.map (fun l =>
        jObj [("id", toString l.1),
          ("skill0", toString l.2)])) ++ "]"),
    ("disabled", "[" ++ joinWith "," (tr.disabled.map toString) ++ "]")]

/-- Sync step `in`: common fields plus the fixture tables. -/
def syncInJson (tr : TraceDef) (sd : StepDef) : String :=
  jObj (stepInFields tr.name 0 tr.seed sd ++
    [("fixture", traceSyncJson tr)])

/-! ## Per-action smart constructors -/

def stSync : StepDef := { action := "sync" }
def stGenMoney (mn mx : Nat) (rate : F32Input)
    (ch : List F32Input) (pk : List Nat) : StepDef :=
  { action := "gen_money", minAmount := mn, maxAmount := mx,
    moneyRate := rate, chance := ch, pick := pk }
def stGenLoot (store loot team : Nat) (qr : List F32Input)
    (rr mr : F32Input) (ct : List (Nat × Nat))
    (ch : List F32Input) (pk : List Nat) : StepDef :=
  { action := "gen_loot", store := store, loot := loot, team := team,
    qrates := qr, refRate := rr, moneyRate := mr, condTeams := ct,
    chance := ch, pick := pk }
def stGenQuestDrop (store loot group : Nat) : StepDef :=
  { action := "gen_questdrop", store := store, loot := loot,
    genGroup := group }
def stTap (vk vid ak aid : Nat) : StepDef :=
  { action := "tap", victimKind := vk, victimId := vid,
    attackerKind := ak, attackerId := aid }
def stDynflags (viewer victim stored : Nat) : StepDef :=
  { action := "dynflags", player := viewer, cidx := victim,
    stored := stored }
def stPermission (viewer victim : Nat) : StepDef :=
  { action := "permission", player := viewer, cidx := victim }
def stMayLoot (viewer victim : Nat) : StepDef :=
  { action := "may_loot", player := viewer, cidx := victim }
def stHasQuest (player item : Nat) : StepDef :=
  { action := "has_quest", player := player, slot := item }
def stAllowed (victim : Nat) (isQuest : Bool) (slot player : Nat) : StepDef :=
  { action := "allowed", cidx := victim,
    kind := if isQuest then 1 else 0, slot := slot, player := player }
def stXpDist (a b : Nat) : StepDef :=
  { action := "xp_dist", player := a, player2 := b }
def stGenCreature (victim : Nat) (killer : Option Nat)
    (ch : List F32Input) (pk : List Nat) : StepDef :=
  { action := "gen_creature", cidx := victim, victim := killer,
    chance := ch, pick := pk }
def stCloot (player tk ti : Nat) (ch : List F32Input)
    (pk : List Nat) : StepDef :=
  { action := "cloot", player := player, targetKind := tk,
    targetId := ti, chance := ch, pick := pk }
def stCopen (player victim kind : Nat) (ch : List F32Input)
    (pk : List Nat) : StepDef :=
  { action := "copen", player := player, cidx := victim, kind := kind,
    chance := ch, pick := pk }
def stGoOpen (player go : Nat) (ch : List F32Input)
    (pk : List Nat) : StepDef :=
  { action := "goopen", player := player, gidx := go,
    chance := ch, pick := pk }
def stFishOpen (player go zone sub : Nat) (sh zh : Bool)
    (ch : List F32Input) (pk : List Nat) : StepDef :=
  { action := "fishopen", player := player, gidx := go, zone := zone,
    subzone := sub, subHas := sh, zoneHas := zh, chance := ch,
    pick := pk }
def stBonesOpen (player bones : Nat) (victim : Option Nat)
    (insig : Bool) (lf : F32Input) (ch : List F32Input)
    (pk : List Nat) : StepDef :=
  { action := "bonesopen", player := player, bidx := bones,
    victim := victim, insignia := insig, levelFactor := lf,
    chance := ch, pick := pk }
def stTake (player slot : Nat) : StepDef :=
  { action := "take", player := player, slot := slot }
def stMoney (player : Nat) : StepDef :=
  { action := "money", player := player }
def stVote (player victim slot choice : Nat) : StepDef :=
  { action := "vote", player := player, cidx := victim, slot := slot,
    choice := choice }
def stTimeout : StepDef := { action := "timeout" }
def stResend (player : Nat) : StepDef :=
  { action := "resend", player := player }
def stRelease (player : Nat) : StepDef :=
  { action := "release", player := player }
def stMaster (giver slot target : Nat) : StepDef :=
  { action := "master", player := giver, slot := slot,
    player2 := target }
def stMasterBlock (victim : Nat) (isQuest : Bool) (slot : Nat)
    (kind giver target : Nat) : StepDef :=
  { action := "master_block", cidx := victim,
    wkind := if isQuest then 1 else 0, slot := slot, kind := kind,
    player := giver, player2 := target }
def stCastCheck (caster victim which : Nat) : StepDef :=
  { action := "castcheck", player := caster, cidx := victim,
    which := which }
def stStatePreds (victim viewer : Nat) : StepDef :=
  { action := "state_preds", cidx := victim, player := viewer }
def stMove (player : Nat) (p : LPos) : StepDef :=
  { action := "move", player := player, pos := p }
def stMoveSpawn (cidx : Nat) (p : LPos) : StepDef :=
  { action := "move_spawn", cidx := cidx, pos := p }
/-- Bounding-radius setters for the 74-band pins. The radius
rides `chance[0]` (the step's float-input list) so no new
`StepDef` field churns existing goldens. -/
def stRadius (player : Nat) (r : F32Input) : StepDef :=
  { action := "set_radius", player := player, chance := [r] }
def stRadiusSpawn (cidx : Nat) (r : F32Input) : StepDef :=
  { action := "set_radius_spawn", cidx := cidx, chance := [r] }
def stGroup (player : Nat) (g : Option Nat) (m t ml : Nat) : StepDef :=
  { action := "set_group", player := player, group := g, method := m,
    threshold := t, master := ml }
def stTime (ms ux : Nat) : StepDef :=
  { action := "set_time", nowMs := ms, nowUnix := ux }
def stKill (cidx : Nat) (dead : Bool) : StepDef :=
  { action := "kill", cidx := cidx, dead := dead }
def stStand (player stand : Nat) (stun : Bool) : StepDef :=
  { action := "stand", player := player, stand := stand, stun := stun }
def stSkill (player skill val : Nat) : StepDef :=
  { action := "skill", player := player, skill := skill,
    skillVal := val }
def stQstatus (player quest status : Nat) : StepDef :=
  { action := "quest_status", player := player, quest := quest,
    qstatus := status }
def stLeave (player : Nat) : StepDef :=
  { action := "leave", player := player }
def stInstall : StepDef := { action := "install" }

/-! ## Fold state -/

/-- Folded trace state: everything the model functions read that can
change mid-trace. Fixture tables live on `TraceDef` and are passed
alongside. Player/spawn/GO/bones IDXs index the trace rosters. -/
structure FoldState where
  loots : List (WinId × LootCore.LootState)
  taps : List (Nat × LootCore.Tap)
  windows : List (Nat × WinId)
  deadlines : List (Nat × Nat)
  marks : List Nat
  goRt : List (Nat × GoRt)
  money : List (Nat × Nat)
  held : List (Nat × List (Nat × Nat))
  ppos : List (Nat × LPos)
  cpos : List (Nat × LPos)
  prad : List (Nat × F32Input)
  crad : List (Nat × F32Input)
  rows : List (Nat × PRow)
  skills : List (Nat × List (Nat × Nat))
  qstatus : List (Nat × List (Nat × Nat))
  cdead : List (Nat × Bool)
  cflag : List (Nat × Bool)
  bflag : List (Nat × Bool)
  looting : List (Nat × Bool)
  nowMs : Nat
  nowUnix : Nat

def foldEmpty : FoldState :=
  { loots := [], taps := [], windows := [], deadlines := [],
    marks := [], goRt := [], money := [], held := [], ppos := [],
    cpos := [], prad := [], crad := [], rows := [], skills := [],
    qstatus := [], cdead := [],
    cflag := [], bflag := [], looting := [], nowMs := 0,
    nowUnix := 0 }

def winEq (a b : WinId) : Bool := a.kind = b.kind && a.id = b.id

def lookupWin : List (WinId × LootCore.LootState) → WinId →
    Option LootCore.LootState
  | [], _ => none
  | (w, s) :: rest, k => if winEq w k then some s else lookupWin rest k

def upsertWin (l : List (WinId × LootCore.LootState)) (w : WinId)
    (s : LootCore.LootState) : List (WinId × LootCore.LootState) :=
  (l.filter (fun e => !winEq e.1 w)) ++ [(w, s)]

def removeWin (l : List (WinId × LootCore.LootState)) (w : WinId) :
    List (WinId × LootCore.LootState) :=
  l.filter (fun e => !winEq e.1 w)

def upsertNat {α : Type} (l : List (Nat × α)) (k : Nat) (v : α) :
    List (Nat × α) :=
  (l.filter (fun e => e.1 != k)) ++ [(k, v)]

def removeNatKey {α : Type} (l : List (Nat × α)) (k : Nat) :
    List (Nat × α) :=
  l.filter (fun e => e.1 != k)

def lookupRow (rows : List PlayerRow) (idx : Nat) : Option PlayerRow :=
  rows.find? (fun r => r.idx = idx)

def lookupSpawn (rows : List SpawnRow) (idx : Nat) : Option SpawnRow :=
  rows.find? (fun r => r.idx = idx)

def lookupGo (rows : List GoRow) (idx : Nat) : Option GoRow :=
  rows.find? (fun r => r.idx = idx)

def lookupBones (rows : List BonesRow) (idx : Nat) : Option BonesRow :=
  rows.find? (fun r => r.idx = idx)

def lookupProtoRow (rows : List ProtoRow) (id : Nat) : Option ProtoRow :=
  rows.find? (fun r => r.id = id)

def lookupQuestRow (rows : List QuestRow) (id : Nat) : Option QuestRow :=
  rows.find? (fun r => r.id = id)

def lookupCond (rows : List CondRow) (id : Nat) : Option CondRow :=
  rows.find? (fun r => r.id = id)

def mkPRowOf (p : PlayerRow) : PRow :=
  { low := p.low, group := p.group, method := p.method,
    threshold := p.threshold, master := p.master, offmap := false,
    dead := false, stand := 0, stun := false }

def mkGoRtOf (g : GoRow) : GoRt :=
  { lootState := g.lootState, uses := 0, cooldown := 0,
    justDeactivated := false }

def mkGroupRow (r : PRow) (g : Option Nat) (m t ml : Nat) : PRow :=
  { r with group := g, method := m, threshold := t, master := ml }

def mkStandRow (r : PRow) (stand : Nat) (stun : Bool) : PRow :=
  { r with stand := stand, stun := stun }

def mkOffmapRow (r : PRow) : PRow :=
  { r with offmap := true }

def foldInit (tr : TraceDef) : FoldState :=
  { foldEmpty with
    money := tr.players.map (fun p => (p.idx, p.money)),
    held := tr.players.map (fun p => (p.idx, [])),
    ppos := tr.players.map (fun p => (p.idx, p.pos)),
    cpos := tr.spawns.map (fun s => (s.idx, s.pos)),
    rows := tr.players.map (fun p => (p.idx, mkPRowOf p)),
    skills := tr.players.map (fun p => (p.idx, [])),
    qstatus := tr.players.map (fun p =>
      (p.idx, (tr.qstatus.filter (fun q => q.player = p.idx)).map
        (fun q => (q.quest, q.status)))),
    goRt := tr.gos.map (fun g => (g.idx, mkGoRtOf g)),
    cdead := tr.spawns.map (fun s => (s.idx, false)),
    cflag := tr.spawns.map (fun s => (s.idx, false)),
    bflag := tr.bones.map (fun b => (b.idx, false)),
    looting := tr.players.map (fun p => (p.idx, false)),
    nowMs := 0, nowUnix := 1800000000 }

def prowOf (st : FoldState) (idx : Nat) : Option PRow :=
  (LootCore.lookupNat st.rows idx)

/-- Folded bounding radius (unset reads 0, matching traces
that never set one). -/
def radOf (l : List (Nat × F32Input)) (idx : Nat) : Rat :=
  ((LootCore.lookupNat l idx).map f32num).getD 0

def plowOf (tr : TraceDef) (idx : Nat) : Nat :=
  match lookupRow tr.players idx with
  | some r => r.low
  | none => 0

/-- GuidCtx from the folded rows (off-map players drop out of the
on-map player list, matching Rust `players.get` misses). -/
def mkProbeOf (r : PRow) : LootRights.PlayerProbe :=
  { guid := r.low, groupId := r.group, lootMethod := r.method,
    lootThreshold := r.threshold, lootMasterLow := r.master }

def guidCtxOf (tr : TraceDef) (st : FoldState) : LootRights.GuidCtx :=
  let onmap := st.rows.filter (fun e => !e.2.offmap)
  { playerTypes := tr.players.map (fun p => p.low),
    petOwners := tr.pets.map (fun p => (p.low, p.owner)),
    summoners := tr.summons.map (fun s => (s.low, s.owner)),
    players := onmap.map (fun e => mkProbeOf e.2) }

def probeOf (st : FoldState) (idx : Nat) :
    Option LootRights.PlayerProbe :=
  match prowOf st idx with
  | none => none
  | some r => if r.offmap then none else some (mkProbeOf r)

/-- Quest status rows for `hasQuestForItem`. -/
def qrowsOf (st : FoldState) (idx : Nat) :
    List LootRights.QuestStatusRow :=
  match LootCore.lookupNat st.qstatus idx with
  | none => []
  | some l => l.map (fun e => { quest := e.1, status := e.2 })

def heldOf (st : FoldState) (idx : Nat) : List (Nat × Nat) :=
  (LootCore.lookupNat st.held idx).getD []

def addHeld (st : FoldState) (idx item count : Nat) : FoldState :=
  let cur := heldOf st idx
  let prev := (LootCore.lookupNat cur item).getD 0
  let inner := upsertNat cur item (prev + count)
  { st with held := upsertNat st.held idx inner }

/-- Condition team table for generation gates, from fixture rows:
TEAM rows map to their team, NONE rows to 0, missing rows absent. -/
def condTeamsOf (tr : TraceDef) : List (Nat × Nat) :=
  tr.conds.map (fun c =>
    (c.id, if c.ctype = 6 then c.team else 0))

/-- Generation context from fixture tables + scripted team/rates. -/
def mkRatesOf (qr : List F32Input) (rr : F32Input) :
    LootCore.Rates :=
  { byQuality := qr.map f32num, referenced := f32num rr,
    money := f32num f1 }

def genCtxOf (tr : TraceDef) (team : Nat) (qr : List F32Input)
    (rr : F32Input) : LootGen.GenCtx :=
  { protos := protosOf tr.protos, rates := mkRatesOf qr rr,
    team := team, condTeams := condTeamsOf tr }

/-- Full folded-state projection (the `lean` state block). -/
def projJson (st : FoldState) : List (String × String) :=
  [("loots", "[" ++ joinWith "," (st.loots.map jWinLoot) ++ "]"),
    ("taps", "[" ++ joinWith "," (st.taps.map jTapRow) ++ "]"),
    ("windows", "[" ++ joinWith "," (st.windows.map jWindowRow) ++ "]"),
    ("deadlines", "[" ++ joinWith ","
      (st.deadlines.map (fun d =>
        jObj [("victim", toString d.1), ("ms", toString d.2)])) ++ "]"),
    ("marks", "[" ++ joinWith "," (st.marks.map toString) ++ "]"),
    ("go_rt", "[" ++ joinWith ","
      (st.goRt.map (fun g =>
        jObj [("go", toString g.1), ("rt", jGoRt g.2)])) ++ "]"),
    ("money", "[" ++ joinWith ","
      (st.money.map (fun m =>
        jObj [("player", toString m.1),
          ("copper", toString m.2)])) ++ "]"),
    ("held", "[" ++ joinWith ","
      (st.held.map (fun h =>
        jObj [("player", toString h.1),
          ("items", "[" ++ joinWith ","
            (h.2.map (fun i =>
              jObj [("id", toString i.1),
                ("count", toString i.2)])) ++ "]")])) ++ "]"),
    ("ppos", "[" ++ joinWith ","
      (st.ppos.map (fun p =>
        jObj [("player", toString p.1),
          ("pos", jPos p.2)])) ++ "]"),
    ("cpos", "[" ++ joinWith ","
      (st.cpos.map (fun c =>
        jObj [("spawn", toString c.1), ("pos", jPos c.2)])) ++ "]"),
    ("rows", "[" ++ joinWith ","
      (st.rows.map (fun r => jPRow r.1 r.2)) ++ "]"),
    ("skills", "[" ++ joinWith ","
      (st.skills.map (fun s =>
        jObj [("player", toString s.1),
          ("rows", "[" ++ joinWith ","
            (s.2.map (fun r =>
              jObj [("skill", toString r.1),
                ("val", toString r.2)])) ++ "]")])) ++ "]"),
    ("qstatus", "[" ++ joinWith ","
      (st.qstatus.map (fun s =>
        jObj [("player", toString s.1),
          ("rows", "[" ++ joinWith ","
            (s.2.map (fun r =>
              jObj [("quest", toString r.1),
                ("status", toString r.2)])) ++ "]")])) ++ "]"),
    ("cdead", "[" ++ joinWith ","
      (st.cdead.map (fun c =>
        jObj [("spawn", toString c.1),
          ("dead", jBool c.2)])) ++ "]"),
    ("cflag", "[" ++ joinWith ","
      (st.cflag.map (fun c =>
        jObj [("spawn", toString c.1),
          ("lootable", jBool c.2)])) ++ "]"),
    ("bflag", "[" ++ joinWith ","
      (st.bflag.map (fun b =>
        jObj [("bones", toString b.1),
          ("lootable", jBool b.2)])) ++ "]"),
    ("looting", "[" ++ joinWith ","
      (st.looting.map (fun l =>
        jObj [("player", toString l.1),
          ("flag", jBool l.2)])) ++ "]"),
    ("now_ms", toString st.nowMs),
    ("now_unix", toString st.nowUnix)]

/-! ## Verdict JSON -/

def permJson : LootCore.Permission → String
  | .allPerm => jStr "all"
  | .groupPerm => jStr "group"
  | .masterPerm => jStr "master"
  | .roundRobinPerm => jStr "rr"
  | .ownerPerm => jStr "owner"
  | .nonePerm => jStr "none"

def takeVerdictJson : LootWindow.TakeVerdict → String
  | .taken => jStr "taken"
  | .releaseWindow => jStr "release"
  | .errDidntKill => jStr "didntkill"
  | .errTooFar => jStr "toofar"
  | .errAlreadyLooted => jStr "already"
  | .errGrant => jStr "grant"

def routeJson : LootWindow.RouteOutcome → String
  | .goWindow => jStr "go"
  | .creatureWindow => jStr "creature"
  | .bonesWindow => jStr "bones"
  | .errDidntKill => jStr "didntkill"
  | .errPlayerNotFound => jStr "notfound"
  | .errNotStanding => jStr "notstanding"
  | .errStunned => jStr "stunned"

def gateJson : LootWindow.OpenGateOutcome → String
  | .releaseOnly => jStr "release"
  | .errDidntKill => jStr "didntkill"
  | .errTooFar => jStr "toofar"
  | .proceed => jStr "proceed"

def goActionJson : LootWindow.GoOpenAction → String
  | .releaseOnly => jStr "release"
  | .fillFresh => jStr "fresh"
  | .fillDependentOnly => jStr "deponly"
  | .serveOnly => jStr "serve"

def moneyModeJson : LootWindow.MoneyMode → String
  | .soloFull => jStr "solo"
  | .groupSplit => jStr "split"

def masterJson : LootWindow.MasterGiveOutcome → String
  | .given => jStr "given"
  | .errDidntKill => jStr "didntkill"
  | .errPlayerNotFound => jStr "notfound"
  | .errMasterOther => jStr "other"
  | .errTooFar => jStr "toofar"
  | .releaseAndNotFound => jStr "releasenotfound"
  | .errMasterInvFull => jStr "invfull"
  | .errMasterUnique => jStr "unique"

def voteJson : LootRolls.VoteOutcome → String
  | .ignored => jStr "ignored"
  | .recorded false => jStr "recorded"
  | .recorded true => jStr "complete"

def resolveJson : LootRolls.ResolveOutcome → String
  | .needWin w b r => jObj [("kind", jStr "need"),
      ("winner", toString w), ("die", toString b),
      ("rolled", "[" ++ joinWith ","
        (r.map (fun e => jObj [("voter", toString e.1),
          ("die", toString e.2)])) ++ "]")]
  | .greedWin w b r => jObj [("kind", jStr "greed"),
      ("winner", toString w), ("die", toString b),
      ("rolled", "[" ++ joinWith ","
        (r.map (fun e => jObj [("voter", toString e.1),
          ("die", toString e.2)])) ++ "]")]
  | .allPassed => jObj [("kind", jStr "pass")]

def startJson : LootRolls.StartOutcome → String
  | .noVoters => jStr "novoters"
  | .singleWin w => jObj [("kind", jStr "single"),
      ("winner", toString w)]
  | .started => jStr "started"

def awardJson : LootRolls.AwardOutcome → String
  | .offlineNeedClaim => jStr "offneed"
  | .offlineNoop => jStr "offnoop"
  | .protoMissing => jStr "noprot"
  | .granted => jStr "granted"
  | .grantFailed => jStr "grantfail"

def lootedSlotD : LootCore.SlotItem :=
  { itemid := 0, count := 0, conditionId := 0, needsQuest := false,
    freeforall := false, isLooted := true, isBlocked := false,
    isCounted := false, isUnderthreshold := false, lootOwner := 0 }

def jShownSlot (tr : TraceDef) (s : LootCore.LootState)
    (sh : LootWindow.ShownSlot) : String :=
  let item := if sh.isQuest then
    LootCore.nthD s.questItems sh.index lootedSlotD
    else LootCore.nthD s.items sh.index lootedSlotD
  let display := match lookupProtoRow tr.protos item.itemid with
    | some p => p.display
    | none => 0
  jObj [("wire", toString sh.wireSlot),
    ("item", toString item.itemid), ("count", toString item.count),
    ("display", toString display),
    ("slot_type", toString sh.slotType)]

def jView (tr : TraceDef) (s : LootCore.LootState) (wire : Nat)
    (v : Nat × List LootWindow.ShownSlot) : String :=
  jObj [("wire", toString wire), ("gold", toString v.1),
    ("slots", "[" ++ joinWith ","
      ((v.2.map (jShownSlot tr s))) ++ "]")]

def grantOfNat : Nat → LootWindow.GrantErr
  | 1 => .bagFull
  | 2 => .unique
  | 3 => .other
  | _ => .ok

def kindOfNat : Nat → LootCore.CreatureKind
  | 1 => .pickpocket
  | 2 => .skinning
  | _ => .corpse

/-! ## Fold helpers: per-item allow, fills -/

/-- Condition outcome rule for fixture conditions (NONE true, TEAM
by member team, missing false). The Rust side re-evaluates every
one of these against the real `condition_satisfied`, so a wrong
rule fails loudly instead of drifting. -/
def condOkRule (tr : TraceDef) (condId playerLow : Nat) : Bool :=
  if condId = 0 then true
  else match lookupCond tr.conds condId with
    | none => false
    | some c =>
        if c.ctype = 6 then
          match tr.players.find? (fun p => p.low = playerLow) with
          | none => false
          | some p =>
              let team := if p.race = 2 || p.race = 5 || p.race = 6 ||
                  p.race = 8 then 67 else 469
              team = c.team
        else true

/-- Start-quest arm inputs for one prototype, from fixture tables +
folded quest status. -/
def startQuestInputs (tr : TraceDef) (st : FoldState) (player : Nat)
    (p : ProtoRow) : Bool × Bool × Bool :=
  if p.startQuest = 0 then (false, false, false)
  else
    let known := (lookupQuestRow tr.quests p.startQuest).isSome
    let rep := match lookupQuestRow tr.quests p.startQuest with
      | some q => q.repeatable
      | none => false
    let stt := match LootCore.lookupNat st.qstatus player with
      | none => 0
      | some l => (LootCore.lookupNat l p.startQuest).getD 0
    (known, rep, stt != 0)

/-- Full `allowedForPlayer` for one slot item and one player, from
folded + fixture inputs. -/
def allowFor (tr : TraceDef) (st : FoldState) (item : LootCore.SlotItem)
    (player : Nat) : Bool :=
  let low := plowOf tr player
  let condOk := condOkRule tr item.conditionId low
  let proto := match lookupProtoRow tr.protos item.itemid with
    | none => none
    | some r => some (protoOfRow r)
  let (known, rep, nonzero) :=
    match lookupProtoRow tr.protos item.itemid with
    | none => (false, false, false)
    | some r => startQuestInputs tr st player r
  let hasQ := LootRights.hasQuestForItem (qrowsOf st player)
    (tr.quests.map questOfRow) (heldOf st player) item.itemid
  LootRights.allowedForPlayer item low condOk proto known rep
    nonzero hasQ

/-- Team of a player low (fixture races: 2/5/6/8 horde). -/
def teamOfLow (tr : TraceDef) (low : Nat) : Nat :=
  match tr.players.find? (fun p => p.low = low) with
  | none => 0
  | some p =>
      if p.race = 2 || p.race = 5 || p.race = 6 || p.race = 8 then 67
      else 469

/-- Reward-distance scan: on-map group members of `group` within the
band of the victim, in roster order (the Rust side compares as a
set; only membership is diffed). -/
def rewardScan (tr : TraceDef) (st : FoldState) (group : Nat)
    (victim : Nat) (rank static1 : Nat) : List Nat :=
  let vpos := (LootCore.lookupNat st.cpos victim).getD homePos
  let (inst, raid) :=
    match tr.maps.find? (fun m => m.id = 0) with
    | none => (false, false)
    | some m => (m.mtype = 1 || m.mtype = 2 || m.mtype = 3,
        m.mtype = 2)
  let wb := rank = 3
  let crf := static1 = 1
  (tr.players.filter (fun p =>
    match prowOf st p.idx with
    | none => false
    | some r =>
        !r.offmap && r.group = some group &&
          match LootCore.lookupNat st.ppos p.idx with
          | none => false
          | some pp =>
              LootRights.atGroupRewardDistance inst raid crf wb
                (f32num f74) (radOf st.prad p.idx)
                (radOf st.crad victim) (mkPosOf pp)
                (mkPosOf vpos))).map
    (fun p => p.low)

/-- Looter group threshold from the folded rows (missing reads 2). -/
def thresholdOf (tr : TraceDef) (st : FoldState) (looter : Nat) : Nat :=
  match tr.players.find? (fun p => p.low = looter) with
  | none => 2
  | some p => match prowOf st p.idx with
    | none => 2
    | some r => r.threshold

def qualOf (tr : TraceDef) (id : Nat) : Nat :=
  match lookupProtoRow tr.protos id with
  | none => 0
  | some p => p.quality

/-- Dependent fills for one member over a filled state, in Rust
order (quest, FFA, conditional). -/
def fillFor (tr : TraceDef) (st : FoldState) (s : LootCore.LootState)
    (member : Nat) : LootCore.LootState :=
  let midx := match tr.players.find? (fun p => p.low = member) with
    | none => 0
    | some p => p.idx
  let qa := s.questItems.map (fun it =>
    allowFor tr st it midx && !it.isLooted)
  let ia := s.items.map (fun it =>
    allowFor tr st it midx && !it.isLooted)
  LootWindow.fillDependent s member qa ia

/-- Full fill composition: fresh state, generation, money, slotting,
dependent fills. Returns the state and the leftover draws. -/
def fillComposed (tr : TraceDef) (st : FoldState)
    (personal : Bool) (team lootId looter : Nat) (allowed : List Nat)
    (store : Nat) (moneyMin moneyMax : Nat) (d : LootGen.Draws)
    (dependent : Bool := true) :
    LootCore.LootState × LootGen.Draws :=
  let ctx := genCtxOf tr team [f1, f1, f1, f1, f1, f1, f1] f1
  let storeTab := storeOf tr.templates store
  let (genOpt, d1) := LootGen.generateLoot ctx storeTab
    (refsOf tr.templates) (store != 3) lootId 12 d
  let gen := genOpt.getD LootCore.generatedEmpty
  let (gold, d2) := LootGen.generateMoney (f32num f1) moneyMin
    moneyMax d1
  let s0 := LootWindow.freshWindowState personal team lootId looter
    allowed
  let quals := gen.items.map (fun it => qualOf tr it.itemid)
  let s1 := LootWindow.fillFromGenerated s0 genOpt gold
    (thresholdOf tr st looter) quals
  let s3 := if dependent then
      allowed.foldl (fun acc m => fillFor tr st acc m) s1
    else s1
  (s3, d2)

/-! ## Step application -/

def drawsOf (sd : StepDef) : LootGen.Draws :=
  { chance := sd.chance.map f32num, pick := sd.pick }

def usedJson (d0 d1 : LootGen.Draws) : List (String × String) :=
  [("used_chance",
      toString (d0.chance.length - d1.chance.length)),
    ("used_pick", toString (d0.pick.length - d1.pick.length))]

/-- Attacker guid low from the step's attacker descriptor. -/
def attackerLow (tr : TraceDef) (sd : StepDef) : Nat :=
  match sd.attackerKind with
  | 1 => match tr.pets[sd.attackerId]? with
    | some p => p.low
    | none => 0
  | 2 => match tr.summons[sd.attackerId]? with
    | some p => p.low
    | none => 0
  | 3 => sd.attackerId
  | _ => plowOf tr sd.attackerId

/-- Victim creature-ness + pet-ness for tap steps. Non-creature
victims keep the fold taps untouched (the tap key is meaningless
there; Rust no-ops too). -/
def tapVictim (tr : TraceDef) (sd : StepDef) : Bool × Bool × Nat :=
  match sd.victimKind with
  | 1 =>
      let low := plowOf tr sd.victimId
      (false, (tr.pets.any (fun p => p.low = low)), 0)
  | 2 => (false, (tr.pets.any (fun p => p.low = sd.victimId)),
      sd.victimId)
  -- Creature victims are spawn IDXs; victimKind 3 marks a spawn the
  -- Rust setup registered as a pet (pet-victim no-tap arm).
  | 3 => (true, true, sd.victimId)
  | _ => (true, false, sd.victimId)

/-- Step application, part 1: pure generation, setters, rights
probes. Returns the new fold state plus verdict fields (the caller
appends the projection). -/
def applyStep1 (tr : TraceDef) (st : FoldState) (sd : StepDef) :
    FoldState × List (String × String) × Bool :=
  match sd.action with
  | "sync" => (st, [("sync_ok", jBool true)], true)
  | "gen_money" =>
      let d0 := drawsOf sd
      let (gold, d1) := LootGen.generateMoney (f32num sd.moneyRate)
        sd.minAmount sd.maxAmount d0
      (st, [("gold", toString gold)] ++ usedJson d0 d1, false)
  | "gen_loot" =>
      let d0 := drawsOf sd
      let ctx : LootGen.GenCtx :=
        { protos := protosOf tr.protos,
          rates := mkRatesOf sd.qrates sd.refRate, team := sd.team,
          condTeams := sd.condTeams }
      let (genOpt, d1) := LootGen.generateLoot ctx
        (storeOf tr.templates sd.store) (refsOf tr.templates)
        (sd.store != 3) sd.loot 12 d0
      let gen := match genOpt with
        | none => "null"
        | some g => jGenerated g
      (st, [("generated", gen)] ++ usedJson d0 d1, false)
  | "gen_questdrop" =>
      let has := match LootCore.lookupNat (storeOf tr.templates sd.store) sd.loot with
        | none => false
        | some t => LootGen.hasQuestDrop (refsOf tr.templates) 12 t
            sd.genGroup
      (st, [("has", jBool has)], false)
  | "move" =>
      ( { st with ppos := upsertNat st.ppos sd.player sd.pos },
        [("ok", jBool true)], true)
  | "move_spawn" =>
      ( { st with cpos := upsertNat st.cpos sd.cidx sd.pos },
        [("ok", jBool true)], true)
  | "set_radius" =>
      let r := (sd.chance[0]?).getD f0
      ( { st with prad := upsertNat st.prad sd.player r },
        [("ok", jBool true)], true)
  | "set_radius_spawn" =>
      let r := (sd.chance[0]?).getD f0
      ( { st with crad := upsertNat st.crad sd.cidx r },
        [("ok", jBool true)], true)
  | "set_group" =>
      let st1 := match prowOf st sd.player with
        | none => st
        | some r =>
            let r1 := mkGroupRow r sd.group sd.method sd.threshold
              sd.master
            let rows1 := upsertNat st.rows sd.player r1
            { st with rows := rows1 }
      (st1, [("ok", jBool true)], true)
  | "set_time" =>
      ({ st with nowMs := sd.nowMs, nowUnix := sd.nowUnix },
        [("ok", jBool true)], true)
  | "kill" =>
      let cdead1 := upsertNat st.cdead sd.cidx sd.dead
      let st1 := { st with cdead := cdead1 }
      (st1, [("ok", jBool true)], true)
  | "stand" =>
      let st1 := match prowOf st sd.player with
        | none => st
        | some r =>
            let r1 := mkStandRow r sd.stand sd.stun
            let rows1 := upsertNat st.rows sd.player r1
            { st with rows := rows1 }
      (st1, [("ok", jBool true)], true)
  | "skill" =>
      let cur := (LootCore.lookupNat st.skills sd.player).getD []
      let inner := upsertNat cur sd.skill sd.skillVal
      let st1 := { st with skills := upsertNat st.skills sd.player inner }
      (st1, [("ok", jBool true)], true)
  | "quest_status" =>
      let cur := (LootCore.lookupNat st.qstatus sd.player).getD []
      let inner := upsertNat cur sd.quest sd.qstatus
      let st1 := { st with qstatus := upsertNat st.qstatus sd.player inner }
      (st1, [("ok", jBool true)], true)
  | "leave" =>
      let st1 := match prowOf st sd.player with
        | none => st
        | some r =>
            let rows1 := upsertNat st.rows sd.player (mkOffmapRow r)
            { st with rows := rows1 }
      (st1, [("ok", jBool true)], true)
  | "install" =>
      let st1 : FoldState :=
        { st with
          loots := sd.installLoots,
          windows := sd.installWindows,
          deadlines := sd.installDeadlines,
          marks := sd.installMarks,
          taps := sd.installTaps }
      (st1, [("ok", jBool true)], true)
  | "tap" =>
      let (isCreature, isPet, key) := tapVictim tr sd
      let atk := attackerLow tr sd
      let ctx := guidCtxOf tr st
      let cur := LootCore.lookupNat st.taps key
      let next := LootRights.tapStep ctx cur isCreature isPet atk
      let st1 := match next with
        | none => st
        | some t => { st with taps := upsertNat st.taps key t }
      (st1, [("tap", match next with
        | none => "null"
        | some t => jTap t)], true)
  | "dynflags" =>
      let low := plowOf tr sd.player
      let ctx := guidCtxOf tr st
      let tapOpt := LootCore.lookupNat st.taps sd.cidx
      let state := lookupWin st.loots ⟨0, sd.cidx⟩
      let probe := probeOf st sd.player
      let alive := !((LootCore.lookupNat st.cdead sd.cidx).getD false)
      let hasTap := tapOpt.isSome
      let tapped := match tapOpt with
        | none => false
        | some t => LootRights.isTappedBy ctx low t
      let allowed := LootRights.isAllowedToLoot alive state tapOpt
        probe low
      -- Mirror of `creature_dynamic_flags` composition from the two
      -- modeled parts (code pin on the bit constants).
      let cleared := if sd.stored % 2 = 1 && !allowed
        then sd.stored - 1 else sd.stored
      let noTapBits := cleared - (cleared / 4 % 2) * 4
      let noTap := noTapBits - (cleared / 8 % 2) * 8
      let withTap := if hasTap then noTap + 4 else noTap
      let flags := if hasTap && tapped then withTap + 8 else withTap
      (st, [("flags", toString flags),
        ("tapped", jBool tapped), ("allowed", jBool allowed)], true)
  | "permission" =>
      let low := plowOf tr sd.player
      let perm := LootRights.lootPermission (guidCtxOf tr st)
        (LootCore.lookupNat st.taps sd.cidx) low
      (st, [("perm", permJson perm)], true)
  | "may_loot" =>
      let low := plowOf tr sd.player
      let alive :=
        !((LootCore.lookupNat st.cdead sd.cidx).getD false)
      let ok := LootRights.isAllowedToLoot alive
        (lookupWin st.loots ⟨0, sd.cidx⟩)
        (LootCore.lookupNat st.taps sd.cidx)
        (probeOf st sd.player) low
      (st, [("allowed", jBool ok)], true)
  | "has_quest" =>
      let has := LootRights.hasQuestForItem (qrowsOf st sd.player)
        (tr.quests.map questOfRow) (heldOf st sd.player) sd.slot
      let held := (LootCore.lookupNat (heldOf st sd.player)
        sd.slot).getD 0
      (st, [("has", jBool has), ("held", toString held)], true)
  | "allowed" =>
      let state := lookupWin st.loots ⟨0, sd.cidx⟩
      let item := match state with
        | none => none
        | some s => if sd.kind = 1 then s.questItems[sd.slot]?
            else s.items[sd.slot]?
      let ok := match item with
        | none => false
        | some it => allowFor tr st it sd.player
      (st, [("allowed", jBool ok),
        ("missing", jBool item.isNone)], true)
  | "xp_dist" =>
      let raid := match tr.maps.find? (fun m => m.id = 0) with
        | none => false
        | some m => m.mtype = 2
      let pa := (LootCore.lookupNat st.ppos sd.player).getD homePos
      let pb := (LootCore.lookupNat st.ppos sd.player2).getD homePos
      let ra := radOf st.prad sd.player
      let rb := radOf st.prad sd.player2
      let within := LootRights.withinLootXpDist raid (f32num f74)
        ra rb (mkPosOf pa) (mkPosOf pb)
      (st, [("within", jBool within)], true)
  | _ => (st, [("unhandled", jStr sd.action)], false)

/-! ## Step application, part 2: generation, opens, takes, money -/

/-- Kill-time body generation shared by the `gen_creature` step.
Mirrors `generate_creature_loot` exactly: pet-victim silent return;
mark clear; flag when loot/gold exist; disabled-map return;
resolve + synth tap; fresh fill + dependent fills. -/
def doGenCreature (tr : TraceDef) (st : FoldState) (cidx : Nat)
    (killer : Option Nat) (d0 : LootGen.Draws) (markPetVictim : Bool) :
    FoldState × LootGen.Draws × Bool × Bool :=
  if markPetVictim then (st, d0, false, false)
  else
    match lookupSpawn tr.spawns cidx with
    | none => (st, d0, false, false)
    | some sp =>
        let st0 := { st with
          marks := st.marks.filter (fun m => m != cidx) }
        let flagSet := sp.loot != 0 || sp.goldMax > 0
        let oldFlag := (LootCore.lookupNat st0.cflag cidx).getD false
        let cflag1 := upsertNat st0.cflag cidx (oldFlag || flagSet)
        let st1 := { st0 with cflag := cflag1 }
        if tr.disabled.contains 0 then (st1, d0, false, flagSet)
        else
          let ctx := guidCtxOf tr st1
          let tapOpt := LootCore.lookupNat st1.taps cidx
          let killerLow := killer.map (plowOf tr)
          let (looter, tap2) :=
            LootRights.resolveBodyLooter ctx tapOpt killerLow
          let st2 := match tap2 with
            | none => st1
            | some t => { st1 with
                taps := upsertNat st1.taps cidx t }
          match looter with
          | none => (st2, d0, false, flagSet)
          | some l =>
              let team := teamOfLow tr l
              let lgroup := match tr.players.find?
                  (fun p => p.low = l) with
                | none => none
                | some p => match prowOf st2 p.idx with
                  | none => none
                  | some r => if r.offmap then none else r.group
              let (personal, allowed) := match lgroup with
                | none => (true, [l])
                | some g => (false,
                    rewardScan tr st2 g cidx sp.rank sp.static1)
              let (s, d1) := fillComposed tr st2 personal team
                sp.loot l allowed 0 sp.goldMin sp.goldMax d0
              let st3 := { st2 with
                loots := upsertWin st2.loots ⟨0, cidx⟩ s }
              (st3, d1, true, flagSet)

def mkAtReward (inst raid : Bool) (rank static1 : Nat) (pp vpos : LPos)
    (ra rb : Rat) : Bool :=
  LootRights.atGroupRewardDistance inst raid (static1 = 1)
    (rank = 3) (f32num f74) ra rb (mkPosOf pp) (mkPosOf vpos)

def mkInstRaid : Option MapRow → Bool × Bool
  | none => (false, false)
  | some m => (m.mtype = 1 || m.mtype = 2 || m.mtype = 3, m.mtype = 2)

def threshOfLow (tr : TraceDef) (st : FoldState) (low : Nat) : Nat :=
  let prow := tr.players.find? (fun p => p.low = low)
  match prow with
  | none => 2
  | some p => match prowOf st p.idx with
    | none => 2
    | some r => r.threshold

def mkVoter (guid : Nat) (inGroup usable allowedItem allowedLooter
    atRew : Bool) : LootRolls.VoterCandidate :=
  { guid := guid, inTapGroup := inGroup, usable := usable,
    allowedForItem := allowedItem, allowedLooter := allowedLooter,
    atReward := atRew }

/-- One voter candidate for a start slot (usability scripted). -/
def mkCandOf (tr : TraceDef) (st : FoldState)
    (s1 : LootCore.LootState) (tapGroup : Option Nat) (inst raid : Bool)
    (rank static1 : Nat) (vpos : LPos) (usable : List Bool) (slot : Nat)
    (cidx pidx plow : Nat) : Option LootRolls.VoterCandidate :=
  match prowOf st pidx with
  | none => none
  | some r =>
      if r.offmap then none
      else
        let item := LootRolls.slotItemD s1 slot
        let usableP := (usable[pidx]?).getD true
        let inGroup := match tapGroup, r.group with
          | some a, some b => a = b
          | _, _ => false
        let allowedItem := allowFor tr st item pidx
        let allowedLooter := LootCore.isAllowedLooter s1 plow
        let atRew := match LootCore.lookupNat st.ppos pidx with
          | none => false
          | some pp => mkAtReward inst raid rank static1 pp vpos
              (radOf st.prad pidx) (radOf st.crad cidx)
        some (mkVoter plow inGroup usableP allowedItem allowedLooter
          atRew)

/-- Roll-start block shared by corpse/skinning opens: plan, voter
selection per start slot (usability scripted, everything else
folded), starts in slot order. Returns the state, per-slot
summaries, and held grants for single wins. -/
def doStartRolls (tr : TraceDef) (st : FoldState)
    (s : LootCore.LootState) (cidx : Nat) (nbg : Bool)
    (usable : List Bool) (nowMs : Nat) :
    LootCore.LootState × List String × List (Nat × Nat × Nat) :=
  let tapOpt := LootCore.lookupNat st.taps cidx
  let tapGroup := match tapOpt with
    | none => none
    | some t => t.groupId
  -- Roll threshold reads the FIRST allowed looter (hash order in
  -- Rust!); traces use uniform group thresholds so the value is
  -- order-independent, plus one empty-allowed default-2 pin.
  let looterThresh := match s.allowedLooters with
    | [] => 2
    | l :: _ => threshOfLow tr st l
  let quals : List (Option Nat) := s.items.map (fun it =>
    match lookupProtoRow tr.protos it.itemid with
    | none => none
    | some p => some p.quality)
  let (items1, starts) :=
    LootRolls.planRollStarts looterThresh s.items quals
  let s1 := { s with items := items1 }
  let vpos := (LootCore.lookupNat st.cpos cidx).getD homePos
  let (inst, raid, rank, static1) :=
    match lookupSpawn tr.spawns cidx with
    | none => (false, false, 0, 0)
    | some sp =>
        let mapRow : Option MapRow := tr.maps.find?
          (fun (m : MapRow) => m.id = 0)
        let (i, r) := mkInstRaid mapRow
        (i, r, sp.rank, sp.static1)
  let candsOf (slot : Nat) : List LootRolls.VoterCandidate :=
    tr.players.filterMap (fun p => mkCandOf tr st s1 tapGroup inst raid rank static1 vpos usable slot cidx p.idx p.low)
  let (s2, outs, grants) := starts.foldl
    (fun (acc : LootCore.LootState × List String ×
        List (Nat × Nat × Nat)) slot =>
      let (sa, oa, ga) := acc
      let voters := LootRolls.selectVoters nbg (candsOf slot)
      let (sb, out) := LootRolls.startOneRoll sa slot voters nowMs
        true true true
      let gb := match out with
        | .singleWin w =>
            let item := LootRolls.slotItemD sa slot
            let prow := tr.players.find? (fun p => p.low = w)
            let midx := match prow with
              | none => 0
              | some p => p.idx
            ga ++ [(midx, item.itemid, item.count)]
        | _ => ga
      let oj := jObj [("slot", toString slot),
        ("voters", "[" ++ joinWith ","
          (voters.map toString) ++ "]"),
        ("outcome", startJson out)]
      (sb, oa ++ [oj], gb)) (s1, [], [])
  (s2, outs, grants)

/-- View composition: permission + per-item allow + plan + wire. -/
def doView (tr : TraceDef) (st : FoldState) (s : LootCore.LootState)
    (viewer : Nat) (perm : LootCore.Permission) (wire : Nat) :
    String × List Bool :=
  let allowed := s.items.map (fun it => allowFor tr st it viewer)
  let plan := LootWindow.viewPlan s (plowOf tr viewer) perm allowed
  (jView tr s wire plan, allowed)

def goInfoOf (g : GoRow) : LootWindow.GoInfo :=
  let d := fun n => (g.data[n]?).getD 0
  { isChest := g.gotype = 3,
    isHole := g.gotype = 25,
    isFishingNode := g.gotype = 17,
    spawnedByDefault := g.spawnedDefault,
    respawnDelay := g.respawnDelay,
    veinMin := d 4, veinMax := d 5, holeMin := d 2, holeMax := d 3,
    restockSecs := d 2, consumable := d 3 != 0 }

def goRtD : GoRt :=
  { lootState := 0, uses := 0, cooldown := 0,
    justDeactivated := false }

def mkModelRt (rt : GoRt) : LootWindow.GoRuntime :=
  { lootState := rt.lootState, uses := rt.uses,
    cooldownUntil := rt.cooldown }

def mkFoldRt (rt : GoRt) (m : LootWindow.GoRuntime)
    (sched : Bool) : GoRt :=
  { lootState := m.lootState, uses := m.uses,
    cooldown := m.cooldownUntil,
    justDeactivated := rt.justDeactivated || sched }

/-- Vein lock requirement + miner skill (extraction echoes: the
Rust side re-reads both from the real stores/rows). -/
def veinReqSkill (tr : TraceDef) (st : FoldState) (g : GoRow)
    (player : Nat) : Nat × Nat :=
  let d := fun n => (g.data[n]?).getD 0
  let req := (LootCore.lookupNat tr.locks (d 0)).getD 175
  let mining := match LootCore.lookupNat st.skills player with
    | none => 0
    | some l => (LootCore.lookupNat l 186).getD 0
  (req, mining)

def bonesReleaseJson (full : Bool)
    (state : Option LootCore.LootState) : List (String × String) :=
  let kept := match state with
    | none => "null"
    | some s => jLootState (LootCore.clearLoot s)
  [("kind", jStr "bones"), ("full", jBool full),
    ("entry_kept", jBool true), ("state", kept)]
def doReleaseBones (tr : TraceDef) (st : FoldState) (player : Nat)
    (w : WinId) (low : Nat) :
    FoldState × List (String × String) :=
  let _ := tr
  let _ := player
  let state := lookupWin st.loots w
  let full := match state with
    | none => true
    | some s => LootCore.isLooted s
  -- The flag clears only on the looted arm (C++ +
  -- Rust clear conditionally); partials keep it lit.
  let (st2, cleared) := match state with
    | none => (st, true)
    | some s =>
        let (s1, c) := LootWindow.bonesRelease s low
        ({ st with loots := upsertWin st.loots w s1 }, c)
  let kept := (LootCore.lookupNat st2.bflag w.id).getD false
  let bflag1 := upsertNat st2.bflag w.id (if cleared then false else kept)
  let st3 := { st2 with bflag := bflag1 }
  (st3, bonesReleaseJson full state)


def creatureReleaseJson (full removed : Bool) (rr : Nat) :
    List (String × String) :=
  [("kind", jStr "creature"), ("full", jBool full),
    ("entry_removed", jBool removed), ("rr_out", toString rr)]

def mkRemovedRelease (st : FoldState) (w : WinId) : FoldState :=
  let dl := upsertNat st.deadlines w.id (st.nowMs + 5000)
  let cf := upsertNat st.cflag w.id false
  let st1 := { st with deadlines := dl }
  { st1 with cflag := cf }

def mkKeptRelease (st : FoldState) (w : WinId)
    (s1 : LootCore.LootState) (removed : Bool) : FoldState :=
  if removed then
    let loots1 := removeWin st.loots w
    let st1 := { st with loots := loots1 }
    mkRemovedRelease st1 w
  else
    let loots1 := upsertWin st.loots w s1
    { st with loots := loots1 }

def mkIsMasterMethod (tr : TraceDef) (st : FoldState)
    (player : Nat) : Bool :=
  let _ := tr
  match prowOf st player with
  | none => false
  | some r => r.group.isSome && r.method = 2

def doReleaseCreature (tr : TraceDef) (st : FoldState) (player : Nat)
    (w : WinId) (low : Nat) :
    FoldState × List (String × String) :=
  let state := lookupWin st.loots w
  let tapOpt := LootCore.lookupNat st.taps w.id
  let grouped := match tapOpt with
    | none => false
    | some t => t.groupId.isSome
  let groupedMaster := grouped && mkIsMasterMethod tr st player
  match state with
  | none =>
      let (_, fx) := LootWindow.creatureRelease LootCore.lootStateDefault
        low groupedMaster st.nowMs
      let st1 := mkRemovedRelease st w
      (st1, creatureReleaseJson true fx.entryRemoved 0)
  | some s =>
      let (s1, fx) := LootWindow.creatureRelease s low groupedMaster
        st.nowMs
      let st1 := mkKeptRelease st w s1 fx.entryRemoved
      let rr := s1.roundRobinPlayer
      (st1, creatureReleaseJson (LootCore.isLooted s)
        fx.entryRemoved rr)


def goReleaseJson (tr : TraceDef) (st : FoldState) (g : GoRow)
    (player : Nat) (fx : LootWindow.GoReleaseFx) :
    List (String × String) :=
  let (req, skill) := veinReqSkill tr st g player
  [("kind", jStr "go"),
    ("entry_removed", jBool fx.entryRemoved),
    ("loot_state", toString fx.runtime.lootState),
    ("uses", toString fx.runtime.uses),
    ("cooldown", toString fx.runtime.cooldownUntil),
    ("despawn", jBool fx.scheduleDespawn),
    ("vein_req", toString req), ("vein_skill", toString skill)]

/-- Window release shared by `release` and the open prelude.
/// Returns the state plus a summary. Vein/hole draws are scripted
/// (the Rust side shadow-verifies them when consumed). -/def mkGoState (st : FoldState)
    (loots1 : List (WinId × LootCore.LootState))
    (goRt1 : List (Nat × GoRt)) : FoldState :=
  let st1 := { st with loots := loots1 }
  { st1 with goRt := goRt1 }

def mkGoLoots (st : FoldState) (w : WinId) (removed : Bool) :
    List (WinId × LootCore.LootState) :=
  if removed then removeWin st.loots w else st.loots

def doReleaseGo (tr : TraceDef) (st : FoldState) (player : Nat)
    (w : WinId) (veinChance veinRoll : Rat) (holeDraw : Nat) :
    FoldState × List (String × String) :=
  match lookupGo tr.gos w.id with
  | none => (st, [("kind", jStr "gone")])
  | some g =>
      let info := goInfoOf g
      let state := lookupWin st.loots w
      let rt0 := (LootCore.lookupNat st.goRt w.id).getD goRtD
      let fx := LootWindow.goRelease (mkModelRt rt0) info state
        st.nowUnix veinChance veinRoll holeDraw
      let loots1 := mkGoLoots st w fx.entryRemoved
      let rt1 := mkFoldRt rt0 fx.runtime fx.scheduleDespawn
      let goRt1 := upsertNat st.goRt w.id rt1
      let st1 := mkGoState st loots1 goRt1
      (st1, goReleaseJson tr st g player fx)


def doReleaseWin (tr : TraceDef) (st : FoldState) (player : Nat)
    (w : WinId) (veinChance veinRoll : Rat) (holeDraw : Nat) :
    FoldState × List (String × String) :=
  let low := plowOf tr player
  let st0 : FoldState :=
    { st with windows := removeNatKey st.windows player }
  let st1 : FoldState :=
    { st0 with looting := upsertNat st0.looting player false }
  match w.kind with
  | 2 => doReleaseBones tr st1 player w low
  | 1 => doReleaseGo tr st1 player w veinChance veinRoll holeDraw
  | _ => doReleaseCreature tr st1 player w low

/-- Loot-range check from folded positions (missing reads home). -/
def posInRange (st : FoldState) (player cidx : Nat)
    (reach : F32Input) : Bool :=
  let pa := (LootCore.lookupNat st.ppos player).getD homePos
  let pc := (LootCore.lookupNat st.cpos cidx).getD homePos
  LootRights.withinLootRange (mkPosOf pa) (mkPosOf pc)
    (f32num reach)

/-- Open prelude: release the player's prior window when held. -/
def releasePrior (tr : TraceDef) (st : FoldState) (sd : StepDef) :
    FoldState :=
  match LootCore.lookupNat st.windows sd.player with
  | none => st
  | some w =>
      (doReleaseWin tr st sd.player w (f32num sd.veinChance)
        (f32num sd.veinRoll) sd.holeDraw).1

/-- `CMSG_LOOT` route probe: target kind plus folded alive/stand/stun. -/
def doCloot (_tr : TraceDef) (st : FoldState) (sd : StepDef) :
    List (String × String) :=
  let tgt := match sd.targetKind with
    | 0 => LootWindow.LootTarget.gameObject
    | 1 => LootWindow.LootTarget.creature
    | 2 => LootWindow.LootTarget.playerGuid
    | 3 => LootWindow.LootTarget.corpseBones
    | _ => LootWindow.LootTarget.other
  let alive := !((prowOf st sd.player).map
    (fun r => r.dead)).getD true
  let standing := ((prowOf st sd.player).map
    (fun r => r.stand)).getD 1 = 0
  let stunned := ((prowOf st sd.player).map
    (fun r => r.stun)).getD true
  [("route", routeJson (LootWindow.handleLootRoute tgt alive
    standing stunned))]

/-- Creature-open wire byte (skin remapped to pickpocket). -/
def wireOfKind : LootCore.CreatureKind → Nat
  | .corpse => 1
  | _ => 2

/-- Folded group method of a player low (missing reads 3). -/
def methodOfLow (tr : TraceDef) (st : FoldState) (low : Nat) : Nat :=
  match tr.players.find? (fun p => p.low = low) with
  | none => 3
  | some p => match prowOf st p.idx with
    | none => 3
    | some r => r.method

/-- Corpse open arm: body block, roll starts, ladder view, join. -/
def doCopenCorpse (tr : TraceDef) (st : FoldState) (sd : StepDef)
    (w : WinId) (low : Nat) (d0 : LootGen.Draws) :
    FoldState × List (String × String) × Bool :=
  let tapOpt := LootCore.lookupNat st.taps sd.cidx
  let stored := lookupWin st.loots w
  match stored with
  | none =>
      let perm := LootRights.lootPermission (guidCtxOf tr st)
        tapOpt low
      let (viewj, _) := doView tr st LootCore.lootStateDefault
        sd.player perm 1
      let st1 := { st with
        windows := upsertNat st.windows sd.player w,
        looting := upsertNat st.looting sd.player true }
      (st1, [("gate", gateJson .proceed),
        ("perm", permJson perm), ("view", viewj)], true)
  | some s =>
      let grouped := match tapOpt with
        | none => false
        | some t => t.groupId.isSome
      let recip := LootRights.lootRecipientPlayer (guidCtxOf tr st)
        tapOpt
      let method := match recip with
        | none => 3
        | some r => methodOfLow tr st r
      let (sb, wantsRolls, nbg) :=
        LootWindow.bodyBlock s grouped method
      let (sr, starts, grants) := if wantsRolls then
          doStartRolls tr st sb sd.cidx nbg sd.usable st.nowMs
        else (sb, [], [])
      let stg := grants.foldl (fun acc g =>
        addHeld acc g.1 g.2.1 g.2.2) st
      let perm := LootRights.lootPermission (guidCtxOf tr stg)
        tapOpt low
      let (viewj, _) := doView tr stg sr sd.player perm 1
      let sj := LootWindow.joinWindow sr low perm
      let st1 := { stg with
        loots := upsertWin stg.loots w sj,
        windows := upsertNat stg.windows sd.player w,
        looting := upsertNat stg.looting sd.player true }
      (st1, [("gate", gateJson .proceed),
        ("perm", permJson perm), ("view", viewj),
        ("starts", "[" ++ joinWith "," starts ++ "]")] ++
        usedJson d0 d0, true)

/-- Caster allowed set for spell fills: the caster's live group at
reward distance, or the solo caster (mirrors
`generate_window_state`). -/
def casterAllowed (tr : TraceDef) (st : FoldState) (caster : Nat)
    (cidx : Nat) : Bool × List Nat :=
  match prowOf st caster with
  | none => (true, [plowOf tr caster])
  | some r => match r.group with
    | none => (true, [plowOf tr caster])
    | some g =>
        let rank := match lookupSpawn tr.spawns cidx with
          | none => 0
          | some sp => sp.rank
        let s1 := match lookupSpawn tr.spawns cidx with
          | none => 0
          | some sp => sp.static1
        (false, rewardScan tr st g cidx rank s1)

/-- Pickpocket open arm: first fill, quest refill, or serve. -/
def doCopenPick (tr : TraceDef) (st : FoldState) (sd : StepDef)
    (w : WinId) (low : Nat) (d0 : LootGen.Draws) :
    FoldState × List (String × String) × Bool :=
  let stored := lookupWin st.loots w
  let marked := st.marks.contains sd.cidx
  let act := LootWindow.pickpocketAction marked stored low
  match act with
  | .serveExisting =>
      match stored with
      | none => (st, [("gate", gateJson .proceed),
          ("pp_action", jStr "serve-none")], true)
      | some s =>
          let (viewj, _) := doView tr st s sd.player
            .ownerPerm 2
          let sj := LootWindow.joinWindow s low .ownerPerm
          let st1 := { st with
            loots := upsertWin st.loots w sj,
            windows := upsertNat st.windows sd.player w,
            looting := upsertNat st.looting sd.player false }
          (st1, [("gate", gateJson .proceed),
            ("pp_action", jStr "serve"),
            ("view", viewj)] ++ usedJson d0 d0, true)
  | .questRefill =>
      let sp := lookupSpawn tr.spawns sd.cidx
      let tpl := match sp with | none => 0 | some r => r.pick
      let old := stored.getD LootCore.lootStateDefault
      let team := teamOfLow tr low
      let (personal, allowed) :=
        casterAllowed tr st sd.player sd.cidx
      let (fresh, d1) := fillComposed tr st personal team tpl
        low allowed 6 0 0 d0 false
      let rq := LootCore.leaveOnlyQuestItems fresh
      let s := { rq with bodyProcessed := true, rolls := old.rolls }
      let (viewj, _) := doView tr st s sd.player
        .ownerPerm 2
      let sj := LootWindow.joinWindow s low .ownerPerm
      let st1 := { st with
        loots := upsertWin st.loots w sj,
        windows := upsertNat st.windows sd.player w,
        looting := upsertNat st.looting sd.player false }
      (st1, [("gate", gateJson .proceed),
        ("pp_action", jStr "refill"), ("view", viewj)] ++
        usedJson d0 d1, true)
  | .firstFill =>
      let sp := lookupSpawn tr.spawns sd.cidx
      let tpl := match sp with | none => 0 | some r => r.pick
      let old := stored.getD LootCore.lootStateDefault
      let team := teamOfLow tr low
      let (personal, allowed) :=
        casterAllowed tr st sd.player sd.cidx
      let (fresh, d1) := fillComposed tr st personal team tpl
        low allowed 6 0 0 d0
      let (extra, d2) := LootGen.pickpocketExtraMoney
        (f32num sd.moneyRate) d1
      let s0 := { fresh with gold := fresh.gold + extra }
      let s1 := { s0 with bodyProcessed := true }
      let s := { s1 with rolls := old.rolls }
      let (viewj, _) := doView tr st s sd.player
        .ownerPerm 2
      let sj := LootWindow.joinWindow s low .ownerPerm
      let st1 := { st with
        loots := upsertWin st.loots w sj,
        windows := upsertNat st.windows sd.player w,
        looting := upsertNat st.looting sd.player false,
        marks := st.marks ++ [sd.cidx] }
      (st1, [("gate", gateJson .proceed),
        ("pp_action", jStr "first"),
        ("extra", toString extra), ("view", viewj)] ++
        usedJson d0 d2, true)

/-- Skinning open arm: body block, one-shot skin fill, relight. -/
def doCopenSkin (tr : TraceDef) (st : FoldState) (sd : StepDef)
    (w : WinId) (low : Nat) (d0 : LootGen.Draws) :
    FoldState × List (String × String) × Bool :=
  let tapOpt := LootCore.lookupNat st.taps sd.cidx
  let stored := lookupWin st.loots w
  let base := LootWindow.skinningBodyState stored
  let grouped := match tapOpt with
    | none => false
    | some t => t.groupId.isSome
  let recip := LootRights.lootRecipientPlayer (guidCtxOf tr st)
    tapOpt
  let method := match recip with
    | none => 3
    | some r => methodOfLow tr st r
  let (sb, wantsRolls, nbg) :=
    LootWindow.bodyBlock base grouped method
  let (sb2, starts, grants) := if wantsRolls then
      doStartRolls tr st sb sd.cidx nbg sd.usable st.nowMs
    else (sb, [], [])
  let (sr, d1) :=
    if LootWindow.skinningFillNeeded stored then
      let sp := lookupSpawn tr.spawns sd.cidx
      let tpl := match sp with | none => 0 | some r => r.skin
      let team := teamOfLow tr low
      let (personal, allowed) :=
        casterAllowed tr st sd.player sd.cidx
      let (fresh, dx) := fillComposed tr st personal team tpl
        low allowed 5 0 0 d0
      let s0 := { fresh with bodyProcessed := true }
      let s1 := { s0 with lootForSkin := true }
      let s := { s1 with rolls := sb2.rolls }
      (s, dx)
    else (sb2, d0)
  let stg := grants.foldl (fun acc g =>
    addHeld acc g.1 g.2.1 g.2.2) st
  let relight := LootWindow.skinningRelights sr
  let sth := { stg with
    cflag := upsertNat stg.cflag sd.cidx
      ((LootCore.lookupNat stg.cflag sd.cidx).getD false ||
        relight) }
  let (viewj, _) := doView tr sth sr sd.player .ownerPerm 2
  let sj := LootWindow.joinWindow sr low .ownerPerm
  let st1 := { sth with
    loots := upsertWin sth.loots w sj,
    windows := upsertNat sth.windows sd.player w,
    looting := upsertNat sth.looting sd.player false }
  (st1, [("gate", gateJson .proceed),
    ("skin_fill", jBool (LootWindow.skinningFillNeeded stored)),
    ("relight", jBool relight), ("view", viewj),
    ("starts", "[" ++ joinWith "," starts ++ "]")] ++
    usedJson d0 d1, true)

/-- On-map group members in roster order (no distance filter). -/
def groupOnMap (tr : TraceDef) (st : FoldState) (g : Nat) : List Nat :=
  (tr.players.filter (fun p =>
    match prowOf st p.idx with
    | none => false
    | some r => !r.offmap && r.group = some g)).map
    (fun p => p.low)

/-- GO chest open: gates, lazy fill, ALL view, join. -/
def doGoOpen (tr : TraceDef) (st : FoldState) (sd : StepDef) :
    FoldState × List (String × String) × Bool :=
  let st0 := releasePrior tr st sd
  let low := plowOf tr sd.player
  let w : WinId := ⟨1, sd.gidx⟩
  let g := lookupGo tr.gos sd.gidx
  let missing := g.isNone
  let chest := match g with
    | none => false
    | some r => r.gotype = 3
  let d := fun n => match g with
    | none => 0
    | some r => (r.data[n]?).getD 0
  let plevel := match tr.players.find? (fun p => p.idx = sd.player) with
    | none => 0
    | some p => p.level
  let over := chest && d 9 > plevel + 10
  let spawned := match g with
    | none => false
    | some r => r.spawnedDefault
  let rt := match LootCore.lookupNat st0.goRt sd.gidx with
    | none => match g with
      | none => goRtD
      | some r => mkGoRtOf r
    | some r => r
  let act := LootWindow.openGoAction (tr.disabled.contains 0)
    (!missing) sd.useRange over spawned rt.lootState
  match act with
  | .releaseOnly => (st0, [("go_action", goActionJson act)], true)
  | _ =>
      let d0 := drawsOf sd
      let grouped := match prowOf st0 sd.player with
        | none => false
        | some r => r.group.isSome
      let rules := chest && d 15 != 0 && grouped
      let wantFill := act = .fillFresh
      let lootId := if chest then d 1 else 0
      let doFill := wantFill && lootId != 0
      let allowed := if rules then
          match prowOf st0 sd.player with
          | none => [low]
          | some r => match r.group with
            | none => [low]
            | some gr => groupOnMap tr st0 gr
        else [low]
      let team := teamOfLow tr low
      let minMax := match g with
        | none => (0, 0)
        | some r => (r.minMoney, r.maxMoney)
      let (sNew, d1) := if doFill then
          fillComposed tr st0 (!rules) team lootId low allowed
            1 minMax.1 minMax.2 d0
        else
          (LootCore.lootStateDefault, d0)
      let stored := lookupWin st0.loots w
      let sBase := if doFill then sNew else
        stored.getD LootCore.lootStateDefault
      let sDep := if act = .fillDependentOnly then
          match stored with
          | none => sBase
          | some _ => fillFor tr st0 sBase low
        else sBase
      let (viewj, _) := doView tr st0 sDep sd.player
        .allPerm 2
      let sj := LootWindow.joinWindow sDep low .allPerm
      let ls1 := LootWindow.goStateAfterOpen act rt.lootState
      let rt1 := { rt with lootState := ls1 }
      let loots1 := if doFill || stored.isSome then
          upsertWin st0.loots w sj
        else st0.loots
      let win1 := upsertNat st0.windows sd.player w
      let go1 := upsertNat st0.goRt sd.gidx rt1
      let sa := { st0 with loots := loots1 }
      let sb := { sa with windows := win1 }
      let st1 := { sb with goRt := go1 }
      (st1, [("go_action", goActionJson act),
        ("view", viewj)] ++ usedJson d0 d1, true)

/-- Fishing open: bypass gates, kind fill, ALL view, join. -/
def doFishOpen (tr : TraceDef) (st : FoldState) (sd : StepDef) :
    FoldState × List (String × String) × Bool :=
  let st0 := releasePrior tr st sd
  let low := plowOf tr sd.player
  let w : WinId := ⟨1, sd.gidx⟩
  let g := lookupGo tr.gos sd.gidx
  let owned := match g with
    | none => false
    | some r => r.owner != 0 && r.owner = low
  let bypass := sd.kind = 1 ||
    ((sd.kind = 0 || sd.kind = 2) && owned)
  let spawned := match g with
    | none => false
    | some r => r.spawnedDefault
  let rt := match LootCore.lookupNat st0.goRt sd.gidx with
    | none => match g with
      | none => goRtD
      | some r => mkGoRtOf r
    | some r => r
  let act := LootWindow.openFishingAction (tr.disabled.contains 0)
    (g.isSome) sd.useRange bypass spawned rt.lootState
  match act with
  | .releaseOnly => (st0, [("go_action", goActionJson act)], true)
  | _ =>
      let d0 := drawsOf sd
      let team := teamOfLow tr low
      let choice := LootWindow.fishChoice sd.lake sd.subHas
        sd.zoneHas (sd.subzone = sd.zone)
      let fishLoot := match choice with
        | .subzone => sd.subzone
        | .zone => sd.zone
        | _ => 0
      let holeId := match g with
        | none => 0
        | some r => (r.data[1]?).getD 0
      let minMax := match g with
        | none => (0, 0)
        | some r => (r.minMoney, r.maxMoney)
      let wantFill := act = .fillFresh
      let (sNew, haveNew, d1) :=
        if !wantFill then
          (LootCore.lootStateDefault, false, d0)
        else if sd.kind = 2 then
          let (s, dx) := fillComposed tr st0 true team 0 low
            [low] 2 0 0 d0
          (s, true, dx)
        else if sd.kind = 1 then
          if holeId = 0 then
            (LootCore.lootStateDefault, false, d0)
          else
            let (s, dx) := fillComposed tr st0 true team holeId
              low [low] 1 minMax.1 minMax.2 d0
            (s, true, dx)
        else match choice with
          | .noState => (LootCore.lootStateDefault, false, d0)
          | .emptyState =>
              let (s, dx) := fillComposed tr st0 true team
                fishLoot low [low] 2 0 0 d0
              (s, true, dx)
          | _ =>
              let (s, dx) := fillComposed tr st0 true team
                fishLoot low [low] 2 0 0 d0
              (s, true, dx)
      let stored := lookupWin st0.loots w
      let sBase := if haveNew then sNew else
        stored.getD LootCore.lootStateDefault
      let sDep := if act = .fillDependentOnly then
          match stored with
          | none => sBase
          | some _ => fillFor tr st0 sBase low
        else sBase
      let (viewj, _) := doView tr st0 sDep sd.player
        .allPerm 3
      let sj := LootWindow.joinWindow sDep low .allPerm
      let ls1 := LootWindow.goStateAfterOpen act rt.lootState
      let rt1 := { rt with lootState := ls1 }
      let loots1 := if haveNew || stored.isSome then
          upsertWin st0.loots w sj
        else st0.loots
      let win1 := upsertNat st0.windows sd.player w
      let go1 := upsertNat st0.goRt sd.gidx rt1
      let sa := { st0 with loots := loots1 }
      let sb := { sa with windows := win1 }
      let st1 := { sb with goRt := go1 }
      (st1, [("go_action", goActionJson act),
        ("view", viewj)] ++ usedJson d0 d1, true)

/-- Bones open: fill-once insignia, ALL view, join. -/
def doBonesOpen (tr : TraceDef) (st : FoldState) (sd : StepDef) :
    FoldState × List (String × String) × Bool :=
  let st0 := releasePrior tr st sd
  let low := plowOf tr sd.player
  let w : WinId := ⟨2, sd.bidx⟩
  let haveBones := (lookupBones tr.bones sd.bidx).isSome
  let stored := lookupWin st0.loots w
  let (proceed, fill, flag) := LootWindow.openBones
    (tr.disabled.contains 0) haveBones stored.isSome sd.insignia
  if !proceed then
    (st0, [("bones_open", jBool false)], true)
  else
    let d0 := drawsOf sd
    let team := teamOfLow tr low
    let vlevel := match sd.victim with
      | none => 0
      | some v => match tr.players.find? (fun p => p.idx = v) with
        | none => 0
        | some p => p.level
    let haveRef := (LootCore.lookupNat
      (storeOf tr.templates 3) sd.refLoot).isSome
    let (sNew, d1) :=
      if !fill then (stored.getD LootCore.lootStateDefault, d0)
      else
        let (gold, dx) := LootGen.insigniaGold (f32num f1)
          (f32num sd.levelFactor) (vlevel > 0) d0
        let doGen := sd.victim.isSome && sd.refLoot != 0 &&
          haveRef
        let (genOpt, dy) := if doGen then
            LootGen.generateLoot (genCtxOf tr team [] f1)
              (storeOf tr.templates 3) (refsOf tr.templates)
              false sd.refLoot 12 dx
          else (none, dx)
        let gen := genOpt.getD LootCore.generatedEmpty
        let quals := gen.items.map
          (fun it => qualOf tr it.itemid)
        let s0 := LootWindow.freshWindowState true team
          sd.refLoot low [low]
        let s1 := LootWindow.fillFromGenerated s0 genOpt gold 2
          quals
        let s2 := fillFor tr st0 s1 low
        (s2, dy)
    let sBase := if fill then sNew else
      stored.getD LootCore.lootStateDefault
    let wire := if sd.insignia then 2 else 1
    let (viewj, _) := doView tr st0 sBase sd.player
      .allPerm wire
    let sj := LootWindow.joinWindow sBase low .allPerm
    let st1 := { st0 with
      loots := upsertWin st0.loots w sj,
      windows := upsertNat st0.windows sd.player w,
      bflag := upsertNat st0.bflag sd.bidx true,
      looting := upsertNat st0.looting sd.player flag }
    (st1, [("bones_open", jBool true),
      ("view", viewj)] ++ usedJson d0 d1, true)

/-- Item take through the player's open window, by window kind. -/
def doTake (tr : TraceDef) (st : FoldState) (sd : StepDef) :
    FoldState × List (String × String) × Bool :=
  match LootCore.lookupNat st.windows sd.player with
  | none => (st, [("take", jStr "nowindow")], true)
  | some w =>
      let low := plowOf tr sd.player
      let s := (lookupWin st.loots w).getD
        LootCore.lootStateDefault
      let resolved := LootWindow.slotResolve s sd.slot low
      let allowed := match resolved with
        | none => false
        | some (it, _) => allowFor tr st it sd.player
      let verdict := match w.kind with
        | 1 =>
            let goEx := (lookupGo tr.gos w.id).isSome
            let al := LootCore.isAllowedLooter s low && allowed
            LootWindow.goTakeVerdict goEx sd.useRange al
              sd.protoKnown sd.grantOk resolved
        | 2 =>
            let bEx := (lookupBones tr.bones w.id).isSome
            LootWindow.bonesTakeVerdict bEx allowed
              sd.protoKnown sd.grantOk resolved
        | _ =>
            let haveSpawn :=
              (lookupSpawn tr.spawns w.id).isSome
            let alive :=
              !((LootCore.lookupNat st.cdead w.id).getD false)
            let marked := st.marks.contains w.id
            let inR := posInRange st sd.player w.id sd.reach
            let tapOpt := LootCore.lookupNat st.taps w.id
            let perm := LootRights.lootPermission
              (guidCtxOf tr st) tapOpt low
            let livePP := alive && marked
            let permitted :=
              LootWindow.autostoreCreaturePermitted livePP
                s.lootForSkin perm
            let inMG := match prowOf st sd.player with
              | none => false
              | some r =>
                  r.group.isSome && r.method = 2
            LootWindow.creatureTakeVerdictFull haveSpawn alive
              marked inR permitted allowed sd.protoKnown
              sd.grantOk resolved inMG
      match verdict with
      | .taken =>
          match resolved with
          | none => (st, [("take", jStr "taken-none")], true)
          | some (it, kd) =>
              let s1 := LootWindow.applyTakeMarks s low
                sd.slot it kd
              let loots1 := upsertWin st.loots w s1
              let st1 := { st with loots := loots1 }
              let st2 := addHeld st1 sd.player it.itemid
                it.count
              (st2, [("take", takeVerdictJson verdict),
                ("item", toString it.itemid),
                ("count", toString it.count)], true)
      | _ => (st, [("take", takeVerdictJson verdict)], true)

/-- Money take through the player's open window. Near members
reuse the `usable` flags by roster index (echoed and
cross-checked per member). -/
def doMoney (tr : TraceDef) (st : FoldState) (sd : StepDef) :
    FoldState × List (String × String) × Bool :=
  match LootCore.lookupNat st.windows sd.player with
  | none => (st, [("mode", jStr "nowindow")], true)
  | some w =>
      match lookupWin st.loots w with
      | none => (st, [("mode", jStr "nostate")], true)
      | some s =>
          let low := plowOf tr sd.player
          let alive := if w.kind = 0 then
              !((LootCore.lookupNat st.cdead w.id).getD false)
            else false
          let marked := if w.kind = 0 then
              st.marks.contains w.id
            else false
          let inBand := match w.kind with
            | 1 => sd.useRange &&
                (lookupGo tr.gos w.id).isSome
            | 2 =>
                match lookupBones tr.bones w.id with
                | none => false
                | some b =>
                    let pp := (LootCore.lookupNat st.ppos
                      sd.player).getD homePos
                    posDistSq pp b.pos <= 25
            | _ =>
                (lookupSpawn tr.spawns w.id).isSome &&
                  posInRange st sd.player w.id sd.reach
          let targetEx := match w.kind with
            | 1 => (lookupGo tr.gos w.id).isSome
            | 2 => (lookupBones tr.bones w.id).isSome
            | _ => (lookupSpawn tr.spawns w.id).isSome
          if !LootWindow.moneyAllowed targetEx inBand alive
              marked then
            (st, [("mode", jStr "denied")], true)
          else
            let grp := match prowOf st sd.player with
              | none => none
              | some r => r.group
            let ppTake := alive && marked
            let mode := if grp.isNone || ppTake then
                LootWindow.MoneyMode.soloFull
              else LootWindow.MoneyMode.groupSplit
            let near := match grp with
              | none => []
              | some g => (tr.players.filter (fun p =>
                  match prowOf st p.idx with
                  | none => false
                  | some r =>
                      !r.offmap && r.group = some g &&
                        (sd.usable[p.idx]?).getD true)).map
                  (fun p => p.low)
            let (s1, payouts) := LootWindow.takeMoney s low
              mode near
            let loots1 := upsertWin st.loots w s1
            let st1 := { st with loots := loots1 }
            let st2 := payouts.foldl (fun acc pay =>
              let midx := match tr.players.find?
                  (fun p => p.low = pay.1) with
                | none => sd.player
                | some p => p.idx
              let prev := (LootCore.lookupNat acc.money
                midx).getD 0
              let inner := upsertNat acc.money midx
                (prev + pay.2)
              { acc with money := inner }) st1
            (st2, [("mode", moneyModeJson mode),
              ("payouts", "[" ++ joinWith ","
                (payouts.map (fun p => jObj
                  [("low", toString p.1),
                    ("copper", toString p.2)])) ++ "]")],
              true)

/-- Vote echo bytes by choice (pass/need/greed). -/
def voteEcho : Nat → Nat × Nat
  | 0 => (128, 128)
  | 1 => (0, 0)
  | _ => (128, 2)

/-- Resolve one roll: outcome, state, award, winner held delta. -/
def doOneResolve (s : LootCore.LootState) (roll : LootCore.RollState)
    (dice : List Nat) (wom pk go : Bool) :
    LootCore.LootState × LootRolls.ResolveOutcome × List Nat ×
      LootRolls.AwardOutcome × Option (Nat × Nat × Nat) :=
  let (out, rest) := LootRolls.resolveOutcome roll dice
  let s1 := LootRolls.applyResolve s roll out wom pk go
  match out with
  | .allPassed => (s1, out, rest,
      LootRolls.AwardOutcome.granted, none)
  | .needWin w _ _ =>
      let item := LootRolls.slotItemD s roll.itemSlot
      let (_, award) := LootRolls.awardRollItem s roll.itemSlot
        w true wom pk go
      let held := match award with
        | .granted => some (w, item.itemid, item.count)
        | _ => none
      (s1, out, rest, award, held)
  | .greedWin w _ _ =>
      let item := LootRolls.slotItemD s roll.itemSlot
      let (_, award) := LootRolls.awardRollItem s roll.itemSlot
        w false wom pk go
      let held := match award with
        | .granted => some (w, item.itemid, item.count)
        | _ => none
      (s1, out, rest, award, held)

/-- Add a winner held delta (winner low mapped to roster idx). -/
def addWinHeld (tr : TraceDef) (st : FoldState)
    (h : Nat × Nat × Nat) : FoldState :=
  let midx := match tr.players.find? (fun p => p.low = h.1) with
    | none => 0
    | some p => p.idx
  addHeld st midx h.2.1 h.2.2

/-- Roll vote: record, echo, complete-and-resolve. -/
def doVote (tr : TraceDef) (st : FoldState) (sd : StepDef) :
    FoldState × List (String × String) × Bool :=
  let low := plowOf tr sd.player
  let w : WinId := ⟨0, sd.cidx⟩
  match lookupWin st.loots w with
  | none => (st, [("vote", jStr "nostate")], true)
  | some s =>
      match LootRolls.findRollAtSlot s.rolls sd.slot with
      | none => (st, [("vote", jStr "noroll")], true)
      | some (pos, roll) =>
          let grouped := match prowOf st sd.player with
            | none => false
            | some r => r.group.isSome
          let nonEmpty := !s.items.isEmpty
          let (roll2, out) := LootRolls.castVote roll low
            sd.choice grouped nonEmpty
          match out with
          | .ignored => (st, [("vote", voteJson out)], true)
          | .recorded complete =>
              let (num, knd) := voteEcho sd.choice
              if !complete then
                let s1 := { s with rolls :=
                  LootRolls.setRollAt s.rolls pos roll2 }
                let st1 := { st with
                  loots := upsertWin st.loots w s1 }
                (st1, [("vote", voteJson out),
                  ("echo", jObj [("n", toString num),
                    ("k", toString knd)])], true)
              else
                let sNo := { s with rolls :=
                  LootRolls.removeRollAt s.rolls pos }
                let (s1, res, rest, award, held) :=
                  doOneResolve sNo roll2 sd.dice
                    sd.winnerOnMap sd.protoKnown sd.grantOk
                let st1 := { st with
                  loots := upsertWin st.loots w s1 }
                let st2 := match held with
                  | none => st1
                  | some h => addWinHeld tr st1 h
                let used := sd.dice.length - rest.length
                (st2, [("vote", voteJson out),
                  ("echo", jObj [("n", toString num),
                    ("k", toString knd)]),
                  ("resolve", resolveJson res),
                  ("award", awardJson award),
                  ("used_dice", toString used)], true)

/-- Timeout sweep: every due corpse resolves all its rolls. -/
def doTimeout (tr : TraceDef) (st : FoldState) (sd : StepDef) :
    FoldState × List (String × String) × Bool :=
  let now := st.nowMs
  let inits : List Nat × List String ×
      List (WinId × LootCore.LootState) ×
      List (Nat × Nat × Nat) :=
    (sd.dice, [], st.loots, [])
  let (_, outs, loots1, helds) := st.loots.foldl
    (fun (acc : List Nat × List String ×
        List (WinId × LootCore.LootState) ×
        List (Nat × Nat × Nat)) (wl : WinId × LootCore.LootState) =>
      let (dice, os, ls, hs) := acc
      let (w, s) := wl
      if !LootRolls.rollsDue now s then (dice, os, ls, hs)
      else
        let (sBare, rolls) := LootRolls.takeAllRolls s
        let (dice1, s1, ros, hs1, _) :=
          rolls.foldl
            (fun (bcc : List Nat × LootCore.LootState ×
                List String × List (Nat × Nat × Nat) × Nat)
              (roll : LootCore.RollState) =>
              let (dc, sc, oc, hc, n) := bcc
              let wom := if n = 0 then sd.winnerOnMap
                else if n = 1 then sd.winnerOnMap2 else true
              let pk := if n = 0 then sd.protoKnown
                else if n = 1 then sd.protoKnown2 else true
              let go := if n = 0 then sd.grantOk
                else if n = 1 then sd.grantOk2 else true
              let (sc1, res, rest, award, held) :=
                doOneResolve sc roll dc wom pk go
              let oj := jObj [("slot",
                toString roll.itemSlot),
                ("resolve", resolveJson res),
                ("award", awardJson award)]
              let hc1 := match held with
                | none => hc
                | some h => hc ++ [h]
              (rest, sc1, oc ++ [oj], hc1, n + 1))
            (dice, sBare, [], hs, 0)
        let ls1 := upsertWin ls w s1
        let wo := jObj [("win", jWinId w),
          ("rolls", "[" ++ joinWith "," ros ++ "]")]
        (dice1, os ++ [wo], ls1, hs1))
    inits
  let st1 := { st with loots := loots1 }
  let st2 := helds.foldl (fun acc h => addWinHeld tr acc h)
    st1
  (st2, [("timeout", jBool true),
    ("swept", "[" ++ joinWith "," outs ++ "]")], true)

/-- Pending-roll resend probe (pure). -/
def doResend (tr : TraceDef) (st : FoldState) (sd : StepDef) :
    FoldState × List (String × String) × Bool :=
  let low := plowOf tr sd.player
  let now := st.nowMs
  let rows := st.loots.foldl
    (fun (acc : List String) (wl : WinId × LootCore.LootState) =>
      let (w, s) := wl
      let pend := LootRolls.pendingForPlayer now low s.rolls
      let pj := pend.map (fun pr =>
        jObj [("slot", toString pr.1.itemSlot),
          ("left", toString pr.2)])
      acc ++ [jObj [("win", jWinId w),
        ("pending", "[" ++ joinWith "," pj ++ "]")]]) []
  (st, [("resend", "[" ++ joinWith "," rows ++ "]")], true)

/-- Window release through the shared release helper. -/
def doRelease (tr : TraceDef) (st : FoldState) (sd : StepDef) :
    FoldState × List (String × String) × Bool :=
  match LootCore.lookupNat st.windows sd.player with
  | none => (st, [("release", jStr "nowindow")], true)
  | some w =>
      let (st1, summ) := doReleaseWin tr st sd.player w
        (f32num sd.veinChance) (f32num sd.veinRoll)
        sd.holeDraw
      (st1, [("release", jStr "ok")] ++ summ, true)

/-- Master give off the giver's open window. -/
def doMaster (tr : TraceDef) (st : FoldState) (sd : StepDef) :
    FoldState × List (String × String) × Bool :=
  let giverLow := plowOf tr sd.player
  let targetLow := plowOf tr sd.player2
  match LootCore.lookupNat st.windows sd.player with
  | none => (st, [("master", jStr "nowindow")], true)
  | some w =>
      let s := (lookupWin st.loots w).getD
        LootCore.lootStateDefault
      let grow := prowOf st sd.player
      let trow := prowOf st sd.player2
      let masterOk := match grow with
        | none => false
        | some r => r.group.isSome && r.method = 2 &&
            r.master = giverLow
      let targetOnMap := match trow with
        | none => false
        | some r => !r.offmap
      let sameGroup := match grow, trow with
        | some a, some b =>
            a.group.isSome && a.group = b.group
        | _, _ => false
      let isCreature := w.kind = 0
      let atReward := if !isCreature then true
        else
          let gp := (LootCore.lookupNat st.ppos
            sd.player).getD homePos
          let vp := (LootCore.lookupNat st.cpos
            w.id).getD homePos
          let sp := lookupSpawn tr.spawns w.id
          let rank := match sp with
            | none => 0
            | some r => r.rank
          let s1 := match sp with
            | none => 0
            | some r => r.static1
          let (inst, raid) :=
            match tr.maps.find? (fun m => m.id = 0) with
            | none => (false, false)
            | some m => (m.mtype = 1 || m.mtype = 2 ||
                m.mtype = 3, m.mtype = 2)
          LootRights.atGroupRewardDistance inst raid
            (s1 = 1) (rank = 3) (f32num f74)
            (radOf st.prad sd.player) (radOf st.crad w.id)
            (mkPosOf gp) (mkPosOf vp)
      let slotEx := sd.slot < s.items.length
      let targetAllowed :=
        LootCore.isAllowedLooter s targetLow
      let verdict := LootWindow.masterGiveVerdict masterOk
        targetOnMap sameGroup true isCreature atReward slotEx
        targetAllowed sd.protoKnown (grantOfNat sd.grant)
      match verdict with
      | .given =>
          let item := LootRolls.slotItemD s sd.slot
          let s1 := LootWindow.applyMasterGive s sd.slot
          let loots1 := upsertWin st.loots w s1
          let st1 := { st with loots := loots1 }
          let st2 := addHeld st1 sd.player2 item.itemid
            item.count
          (st2, [("master", masterJson verdict),
            ("item", toString item.itemid)], true)
      | _ => (st, [("master", masterJson verdict)], true)

/-- Master-guard probe (pure). -/
def doMasterBlock (_tr : TraceDef) (st : FoldState) (sd : StepDef) :
    FoldState × List (String × String) × Bool :=
  let w : WinId := ⟨0, sd.cidx⟩
  let s := (lookupWin st.loots w).getD
    LootCore.lootStateDefault
  let item := if sd.wkind = 1 then s.questItems[sd.slot]?
    else s.items[sd.slot]?
  let kind := match sd.kind with
    | 1 => LootCore.SlotKind.quest sd.slot
    | 2 => LootCore.SlotKind.ffa sd.slot
    | 3 => LootCore.SlotKind.cond sd.slot
    | _ => LootCore.SlotKind.plain
  let inMG := match prowOf st sd.player with
    | none => false
    | some r => r.group.isSome && r.method = 2
  let blocked := match item with
    | none => false
    | some it => LootWindow.masterBlocked it kind inMG
  (st, [("blocked", jBool blocked),
    ("missing", jBool item.isNone)], true)

/-- Skin/PP cast-gate check with scripted seam inputs. -/
def doCastCheck (tr : TraceDef) (st : FoldState) (sd : StepDef) :
    FoldState × List (String × String) × Bool :=
  let sp := lookupSpawn tr.spawns sd.cidx
  if sd.which = 1 then
    let haveSpawn := sp.isSome
    let pockets := match sp with
      | none => false
      | some r =>
          LootRights.pickpocketHasPockets r.pick r.ctype
    let code := if !haveSpawn then 10
      else if sd.victimIsPet then 10
      else if !pockets then 114
      else 0
    (st, [("code", toString code),
      ("pockets", jBool pockets)], true)
  else
    let haveSpawn := sp.isSome
    let tapOpt := LootCore.lookupNat st.taps sd.cidx
    let dl := LootCore.lookupNat st.deadlines sd.cidx
    let low := plowOf tr sd.player
    let skinnable := LootRights.isSkinnableBy (guidCtxOf tr st)
      tapOpt dl st.nowMs low
    let skill := match LootCore.lookupNat st.skills
        sd.player with
      | none => 0
      | some l => (LootCore.lookupNat l 393).getD 0
    let level := match sp with
      | none => 0
      | some r => r.level
    -- Rust/C++ `int32` math (`loot.rs` wraps: levels
    -- below 10 go negative and pass the gate).
    let req : Int := if skill < 100 then
        ((level : Int) - 10) * 10
      else (level : Int) * 5
    let ctype := match sp with
      | none => 0
      | some r => r.ctype
    let w : WinId := ⟨0, sd.cidx⟩
    let stored := lookupWin st.loots w
    let skinned := match stored with
      | none => false
      | some s => s.lootForSkin
    let looted := match stored with
      | none => true
      | some s => LootCore.isLooted s
    let roll : Nat := (sd.dice[0]?).getD 0
    let orange := sd.which != 2 && skill < 300 &&
      req > (roll : Int)
    let code := if !haveSpawn then 10
      else if !sd.skinFlag then 116
      else if !skinnable then 112
      else if req > (skill : Int) then 44
      else if ctype != 8 && (skinned || !looted) then 112
      else if orange then 122
      else 0
    (st, [("code", toString code), ("req", toString req),
      ("roll", toString roll), ("skill", toString skill),
      ("max_skill", toString 300)], true)

/-- Loot-state predicates probe (pure). -/
def doStatePreds (tr : TraceDef) (st : FoldState) (sd : StepDef) :
    FoldState × List (String × String) × Bool :=
  let w : WinId := ⟨0, sd.cidx⟩
  let stored := lookupWin st.loots w
  let low := plowOf tr sd.player
  match stored with
  | none => (st, [("present", jBool false)], true)
  | some s =>
      (st, [("present", jBool true),
        ("is_looted", jBool (LootCore.isLooted s)),
        ("is_empty", jBool (LootCore.isEmptyLoot s)),
        ("allowed", jBool (LootCore.isAllowedLooter s low)),
        ("gold", toString s.gold),
        ("unlooted", toString s.unlootedCount)], true)

/-- Creature open dispatcher: prelude release, gates, kind arm. -/
def doCopen (tr : TraceDef) (st : FoldState) (sd : StepDef) :
    FoldState × List (String × String) × Bool :=
  let st0 := releasePrior tr st sd
  let low := plowOf tr sd.player
  let kind := kindOfNat sd.kind
  let w : WinId := ⟨0, sd.cidx⟩
  let alive :=
    !((LootCore.lookupNat st0.cdead sd.cidx).getD false)
  let haveSpawn := (lookupSpawn tr.spawns sd.cidx).isSome
  let inR := posInRange st0 sd.player sd.cidx sd.reach
  let tapOpt := LootCore.lookupNat st0.taps sd.cidx
  let recip := LootRights.lootRecipientPlayer (guidCtxOf tr st0)
    tapOpt
  let gate := LootWindow.openCreatureGate
    (tr.disabled.contains 0) true haveSpawn alive inR sd.hostile
    recip kind
  match gate with
  | .proceed =>
      let d0 := drawsOf sd
      match kind with
      | .corpse => doCopenCorpse tr st0 sd w low d0
      | .pickpocket => doCopenPick tr st0 sd w low d0
      | .skinning => doCopenSkin tr st0 sd w low d0
  | _ => (st0, [("gate", gateJson gate)], true)

def applyStep2 (tr : TraceDef) (st : FoldState) (sd : StepDef) :
    FoldState × List (String × String) × Bool :=
  match sd.action with
  | "gen_creature" =>
      let d0 := drawsOf sd
      let (st1, d1, gen, flag) := doGenCreature tr st sd.cidx
        sd.victim d0 sd.victimIsPet
      let state := match lookupWin st1.loots ⟨0, sd.cidx⟩ with
        | none => "null"
        | some s => jLootState s
      (st1, [("generated", jBool gen),
        ("flag", jBool flag), ("state", state)] ++
        usedJson d0 d1, true)
  | "cloot" => (st, doCloot tr st sd, true)
  | "copen" => doCopen tr st sd
  | "goopen" => doGoOpen tr st sd
  | "fishopen" => doFishOpen tr st sd
  | "bonesopen" => doBonesOpen tr st sd
  | "take" => doTake tr st sd
  | "money" => doMoney tr st sd
  | "vote" => doVote tr st sd
  | "timeout" => doTimeout tr st sd
  | "resend" => doResend tr st sd
  | "release" => doRelease tr st sd
  | "master" => doMaster tr st sd
  | "master_block" => doMasterBlock tr st sd
  | "castcheck" => doCastCheck tr st sd
  | "state_preds" => doStatePreds tr st sd
  | _ => (st, [("unhandled", jStr sd.action)], false)

/-- Full step application: part 1 first, part 2 for the rest. -/
def applyStep (tr : TraceDef) (st : FoldState) (sd : StepDef) :
    FoldState × List (String × String) × Bool :=
  let (st1, v1, proj1) := applyStep1 tr st sd
  match v1 with
  | [("unhandled", _)] => applyStep2 tr st sd
  | _ => (st1, v1, proj1)

/-! ## Trace builders -/

def mkPl (idx low race level : Nat) : PlayerRow :=
  ⟨idx, low, race, 1, level, none, 3, 2, 0, homePos, 0, 0⟩

def mkSp (idx entry loot : Nat) : SpawnRow :=
  ⟨idx, idx, entry, loot, 0, 0, 0, 0, 7, 10, 0, 0, homePos⟩

def mkGo (idx entry gotype : Nat) (data : List Nat) : GoRow :=
  ⟨idx, entry, gotype, data, 0, 0, homePos, true, 0, 1, 0⟩

def mkBo (idx low owner : Nat) : BonesRow :=
  ⟨idx, low, owner, homePos⟩

def mkTr (name : String) (seed : Nat) : TraceDef :=
  { name := name, seed := seed }

def mkCond (id ctype team : Nat) : CondRow := ⟨id, ctype, team⟩

def mkQuest (id req count : Nat) : QuestRow :=
  ⟨id, req, count, 0, 0, 0, 0, 0, 0, false⟩

def mkPos (x y z : F32Input) : LPos := ⟨x, y, z⟩

def farPos : LPos := ⟨f100, f100, f100⟩
def originPos : LPos := ⟨f0, f0, f0⟩
def bandInPos : LPos := ⟨f74_3, f0, f0⟩
def bandOutPos : LPos := ⟨f75_5, f0, f0⟩

/-! ## Traces, batch 2: taps, kill generation, rights -/

def trTapSolo : TraceDef :=
  let t0 := mkTr "tap_solo" 21
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let t2 := { t1 with spawns := [mkSp 0 1001 5] }
  { t2 with steps := [stSync, stTap 0 0 0 0, stPermission 0 0,
    stMayLoot 0 0] }

def trTapGroup : TraceDef :=
  let t0 := mkTr "tap_group" 22
  let ps : List PlayerRow :=
    [{ mkPl 0 101 1 60 with group := some 7 },
      { mkPl 1 102 1 60 with group := some 7 }]
  let t1 := { t0 with players := ps }
  let t2 := { t1 with spawns := [mkSp 0 1001 5] }
  { t2 with steps := [stSync, stTap 0 0 0 0, stPermission 0 0,
    stPermission 1 0, stMayLoot 1 0, stGroup 1 (some 7) 0 2 0,
    stPermission 1 0] }

def trTapPet : TraceDef :=
  let t0 := mkTr "tap_pet" 23
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let t2 := { t1 with spawns := [mkSp 0 1001 5] }
  let t3 := { t2 with pets := [⟨201, 101⟩] }
  { t3 with steps := [stSync, stTap 0 0 1 0, stPermission 0 0] }

def trTapNonCreature : TraceDef :=
  let t0 := mkTr "tap_noncreature" 24
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let t2 := { t1 with spawns := [mkSp 0 1001 5] }
  { t2 with steps := [stSync, stTap 1 0 0 0, stPermission 0 0] }

def trGenCreatureSolo : TraceDef :=
  let t0 := mkTr "gen_creature_solo" 25
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let sp := { mkSp 0 1001 5 with goldMin := 10, goldMax := 50 }
  let t2 := { t1 with spawns := [sp] }
  let t3 := { t2 with templates := [stdRow 0 5 101,
    stdRow 0 5 102] }
  let t4 := { t3 with protos := [stdProto 101 1, stdProto 102 1] }
  { t4 with steps := [stSync, stTap 0 0 0 0, stKill 0 true,
    stGenCreature 0 (some 0) [] [1, 1, 30]] }

def trGenCreatureGroup : TraceDef :=
  let t0 := mkTr "gen_creature_group" 26
  let ps : List PlayerRow :=
    [{ mkPl 0 101 1 60 with group := some 7 },
      { mkPl 1 102 1 60 with group := some 7 }]
  let t1 := { t0 with players := ps }
  let t2 := { t1 with spawns := [mkSp 0 1001 5] }
  let t3 := { t2 with templates := [{ stdRow 0 5 101 with max := 5 }] }
  let t4 := { t3 with protos := [stdProto 101 2] }
  { t4 with steps := [stSync, stTap 0 0 0 0, stKill 0 true,
    stGenCreature 0 (some 0) [] [2]] }

def trGenCreatureFar : TraceDef :=
  let t0 := mkTr "gen_creature_far" 27
  let ps : List PlayerRow :=
    [{ mkPl 0 101 1 60 with group := some 7 },
      { mkPl 1 102 1 60 with group := some 7, pos := farPos }]
  let t1 := { t0 with players := ps }
  let t2 := { t1 with spawns := [mkSp 0 1001 5] }
  let t3 := { t2 with templates := [stdRow 0 5 101] }
  let t4 := { t3 with protos := [stdProto 101 2] }
  { t4 with steps := [stSync, stTap 0 0 0 0, stKill 0 true,
    stGenCreature 0 (some 0) [] [1]] }

def trGenCreaturePet : TraceDef :=
  let t0 := mkTr "gen_creature_pet" 28
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let t2 := { t1 with spawns := [mkSp 0 1001 5] }
  let t3 := { t2 with templates := [stdRow 0 5 101] }
  let t4 := { t3 with protos := [stdProto 101 1] }
  { t4 with steps := [stSync, stTap 0 0 0 0,
    { stGenCreature 0 (some 0) [] [1] with victimIsPet := true }] }

def trGenCreatureDisabled : TraceDef :=
  let t0 := mkTr "gen_creature_disabled" 29
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let t2 := { t1 with spawns := [mkSp 0 1001 5] }
  let t3 := { t2 with templates := [stdRow 0 5 101] }
  let t4 := { t3 with protos := [stdProto 101 1] }
  let t5 := { t4 with disabled := [0] }
  { t5 with steps := [stSync, stTap 0 0 0 0, stKill 0 true,
    stGenCreature 0 (some 0) [] [1]] }

def trGenCreatureNoTap : TraceDef :=
  let t0 := mkTr "gen_creature_notap" 30
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let t2 := { t1 with spawns := [mkSp 0 1001 5] }
  let t3 := { t2 with templates := [stdRow 0 5 101] }
  let t4 := { t3 with protos := [stdProto 101 1] }
  { t4 with steps := [stSync, stKill 0 true,
    stGenCreature 0 none [] [1]] }

def trRightsXpDist : TraceDef :=
  let t0 := mkTr "rights_xpdist" 31
  let ps : List PlayerRow :=
    [mkPl 0 101 1 60,
      { mkPl 1 102 1 60 with pos := farPos }]
  let t1 := { t0 with players := ps }
  -- s5-s11 pin the radii-widened band (JEF-488): both radii
  -- 0.389, so 74.3 is in (bound 74.778) and 75.5 is out.
  { t1 with steps := [stSync, stXpDist 0 0, stXpDist 0 1,
    stMove 1 homePos, stXpDist 0 1,
    stRadius 0 f389, stRadius 1 f389,
    stMove 0 originPos, stMove 1 bandInPos, stXpDist 0 1,
    stMove 1 bandOutPos, stXpDist 0 1] }

def trRightsDynflags : TraceDef :=
  let t0 := mkTr "rights_dynflags" 32
  let ps : List PlayerRow := [mkPl 0 101 1 60, mkPl 1 102 2 60]
  let t1 := { t0 with players := ps }
  let t2 := { t1 with spawns := [mkSp 0 1001 5] }
  { t2 with steps := [stSync, stDynflags 0 0 13,
    stTap 0 0 0 0, stDynflags 0 0 13, stDynflags 1 0 13] }

def trRightsQuest : TraceDef :=
  let t0 := mkTr "rights_quest" 33
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let t2 := { t1 with quests := [mkQuest 501 122 3] }
  let t3 := { t2 with qstatus := [⟨0, 501, 3⟩] }
  { t3 with steps := [stSync, stHasQuest 0 122,
    stQstatus 0 501 0, stHasQuest 0 122] }

/-! ## Traces, batch 1: generation probes -/

def trGenMoney : TraceDef :=
  let t0 := mkTr "gen_money" 11
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  { t1 with steps := [stSync, stGenMoney 10 50 f1 [] [30],
    stGenMoney 25 25 f1 [] [], stGenMoney 0 0 f1 [] []] }

def trGenMoneyWide : TraceDef :=
  let t0 := mkTr "gen_money_wide" 12
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  { t1 with steps := [stSync, stGenMoney 0 40000 f1 [] [100],
    stGenMoney 100 200 f2 [] [150]] }

def trGenLootEntries : TraceDef :=
  let t0 := mkTr "gen_loot_entries" 13
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let rows : List TemplateRow :=
    [stdRow 0 5 101,
      { stdRow 0 5 102 with chance := f50, max := 5 },
      { stdRow 0 5 103 with chance := f50 },
      { stdRow 0 5 104 with max := 5 }]
  let t2 := { t1 with templates := rows }
  let t3 := { t2 with protos :=
    [stdProto 101 1, stdProto 102 1, stdProto 103 1,
      stdProto 104 1] }
  { t3 with steps := [stSync,
    stGenLoot 0 5 469 [] f1 f1 [] [f10, f60] [1, 2, 4]] }

def trGenLootGroups : TraceDef :=
  let t0 := mkTr "gen_loot_groups" 14
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let rows : List TemplateRow :=
    [{ stdRow 0 6 111 with chance := f30, group := 1 },
      { stdRow 0 6 112 with chance := f30, group := 1 },
      { stdRow 0 6 113 with chance := f0, group := 2 },
      { stdRow 0 6 114 with chance := f0, group := 2, max := 5 }]
  let t2 := { t1 with templates := rows }
  let t3 := { t2 with protos :=
    [stdProto 111 1, stdProto 112 1, stdProto 113 1,
      stdProto 114 1] }
  { t3 with steps := [stSync,
    stGenLoot 0 6 469 [] f1 f1 [] [f10] [1, 1, 2]] }

def trGenLootGroupFall : TraceDef :=
  let t0 := mkTr "gen_loot_group_fall" 15
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let rows : List TemplateRow :=
    [{ stdRow 0 6 111 with chance := f30, group := 1 },
      { stdRow 0 6 112 with chance := f30, group := 1 },
      { stdRow 0 6 113 with chance := f0, group := 2 },
      { stdRow 0 6 114 with chance := f0, group := 2, max := 5 }]
  let t2 := { t1 with templates := rows }
  let t3 := { t2 with protos :=
    [stdProto 111 1, stdProto 112 1, stdProto 113 1,
      stdProto 114 1] }
  { t3 with steps := [stSync,
    stGenLoot 0 6 469 [] f1 f1 [] [f80] [1, 2]] }

def trGenLootQuest : TraceDef :=
  let t0 := mkTr "gen_loot_quest" 16
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let rows : List TemplateRow :=
    [stdRow 0 7 121,
      { stdRow 0 7 122 with quest := true, max := 5 }]
  let t2 := { t1 with templates := rows }
  let t3 := { t2 with protos := [stdProto 121 1, stdProto 122 1] }
  { t3 with steps := [stSync,
    stGenLoot 0 7 469 [] f1 f1 [] [] [1, 3]] }

def trGenLootRef : TraceDef :=
  let t0 := mkTr "gen_loot_ref" 17
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let rows : List TemplateRow :=
    [{ stdRow 0 8 0 with minref := -9, max := 2 },
      { stdRow 3 9 131 with max := 5 }, { stdRow 3 9 132 with max := 5 }]
  let t2 := { t1 with templates := rows }
  let t3 := { t2 with protos := [stdProto 131 1, stdProto 132 1] }
  { t3 with steps := [stSync,
    stGenLoot 0 8 469 [] f1 f1 [] [] [2, 1, 1, 3]] }

def trGenLootMissing : TraceDef :=
  let t0 := mkTr "gen_loot_missing" 18
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  { t1 with steps := [stSync,
    stGenLoot 0 99 469 [] f1 f1 [] [] []] }

def trGenQuestDrop : TraceDef :=
  let t0 := mkTr "gen_questdrop" 19
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let rows : List TemplateRow :=
    [{ stdRow 0 7 122 with quest := true },
      { stdRow 3 9 141 with quest := true, group := 1 },
      { stdRow 0 8 0 with minref := -9, max := 1 }]
  let t2 := { t1 with templates := rows }
  { t2 with steps := [stSync, stGenQuestDrop 0 7 0,
    stGenQuestDrop 0 8 0, stGenQuestDrop 0 7 3] }

/-! ## Traces, batch 3: creature opens -/

def trCopenSolo : TraceDef :=
  let t0 := mkTr "copen_solo" 41
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let t2 := { t1 with spawns := [mkSp 0 1001 5] }
  let t3 := { t2 with templates := [stdRow 0 5 101,
    stdRow 0 5 102] }
  let t4 := { t3 with protos := [stdProto 101 1, stdProto 102 1] }
  { t4 with steps := [stSync, stTap 0 0 0 0, stKill 0 true,
    stGenCreature 0 (some 0) [] [1, 1], stCopen 0 0 0 [] []] }

def trCopenDisabled : TraceDef :=
  let t0 := mkTr "copen_disabled" 42
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let t2 := { t1 with spawns := [mkSp 0 1001 5] }
  let t3 := { t2 with templates := [stdRow 0 5 101] }
  let t4 := { t3 with protos := [stdProto 101 1] }
  let t5 := { t4 with disabled := [0] }
  { t5 with steps := [stSync, stTap 0 0 0 0, stKill 0 true,
    stCopen 0 0 0 [] []] }

def trCopenFar : TraceDef :=
  let t0 := mkTr "copen_far" 43
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let t2 := { t1 with spawns := [mkSp 0 1001 5] }
  let t3 := { t2 with templates := [stdRow 0 5 101] }
  let t4 := { t3 with protos := [stdProto 101 1] }
  { t4 with steps := [stSync, stTap 0 0 0 0, stKill 0 true,
    stGenCreature 0 (some 0) [] [1], stMove 0 farPos,
    stCopen 0 0 0 [] []] }

def trCopenNoTap : TraceDef :=
  let t0 := mkTr "copen_notap" 44
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let t2 := { t1 with spawns := [mkSp 0 1001 5] }
  let t3 := { t2 with templates := [stdRow 0 5 101] }
  let t4 := { t3 with protos := [stdProto 101 1] }
  { t4 with steps := [stSync, stKill 0 true, stCopen 0 0 0 [] []] }

def trCopenEmpty : TraceDef :=
  let t0 := mkTr "copen_empty" 45
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let t2 := { t1 with spawns := [mkSp 0 1001 5] }
  { t2 with steps := [stSync, stTap 0 0 0 0, stKill 0 true,
    stCopen 0 0 0 [] []] }

def trCopenSecond : TraceDef :=
  let t0 := mkTr "copen_second" 46
  let ps : List PlayerRow := [mkPl 0 101 1 60, mkPl 1 102 1 60]
  let t1 := { t0 with players := ps }
  let t2 := { t1 with spawns := [mkSp 0 1001 5] }
  let t3 := { t2 with templates := [stdRow 0 5 101] }
  let t4 := { t3 with protos := [stdProto 101 1] }
  { t4 with steps := [stSync, stTap 0 0 0 0, stKill 0 true,
    stGenCreature 0 (some 0) [] [1], stCopen 0 0 0 [] [],
    stCopen 1 0 0 [] []] }

def trCopenGroupRolls : TraceDef :=
  let t0 := mkTr "copen_group_rolls" 47
  let ps : List PlayerRow :=
    [{ mkPl 0 101 1 60 with group := some 7 },
      { mkPl 1 102 1 60 with group := some 7 }]
  let t1 := { t0 with players := ps }
  let t2 := { t1 with spawns := [mkSp 0 1001 5] }
  let t3 := { t2 with templates := [stdRow 0 5 101,
    stdRow 0 5 102] }
  let t4 := { t3 with protos := [stdProto 101 1, stdProto 102 3] }
  { t4 with steps := [stSync, stTap 0 0 0 0, stKill 0 true,
    stGenCreature 0 (some 0) [] [1, 1], stCopen 0 0 0 [] []] }

def trCopenSingleWin : TraceDef :=
  let t0 := mkTr "copen_single_win" 48
  let ps : List PlayerRow :=
    [{ mkPl 0 101 1 60 with group := some 7, method := 4 },
      { mkPl 1 102 1 60 with group := some 7, method := 4, cls := 2 }]
  let t1 := { t0 with players := ps }
  let t2 := { t1 with spawns := [mkSp 0 1001 5] }
  let t3 := { t2 with templates := [stdRow 0 5 102] }
  let t4 := { t3 with protos := [{ stdProto 102 3 with clsMask := 1 }] }
  { t4 with steps := [stSync, stTap 0 0 0 0, stKill 0 true,
    stGenCreature 0 (some 0) [] [1],
    { stCopen 0 0 0 [] [] with usable := [true, false] }] }

def trCopenVoterFar : TraceDef :=
  let t0 := mkTr "copen_voter_far" 49
  let ps : List PlayerRow :=
    [{ mkPl 0 101 1 60 with group := some 7 },
      { mkPl 1 102 1 60 with group := some 7 }]
  let t1 := { t0 with players := ps }
  let t2 := { t1 with spawns := [mkSp 0 1001 5] }
  let t3 := { t2 with templates := [stdRow 0 5 102] }
  let t4 := { t3 with protos := [stdProto 102 3] }
  { t4 with steps := [stSync, stTap 0 0 0 0, stKill 0 true,
    stGenCreature 0 (some 0) [] [1], stMove 1 farPos,
    stCopen 0 0 0 [] []] }

def trCopenNoVoters : TraceDef :=
  let t0 := mkTr "copen_no_voters" 50
  let ps : List PlayerRow :=
    [{ mkPl 0 101 1 60 with group := some 7, method := 4 },
      { mkPl 1 102 1 60 with group := some 7, method := 4 }]
  let t1 := { t0 with players := ps }
  let t2 := { t1 with spawns := [mkSp 0 1001 5] }
  let t3 := { t2 with templates := [stdRow 0 5 102] }
  let t4 := { t3 with protos := [{ stdProto 102 3 with clsMask := 0 }] }
  { t4 with steps := [stSync, stTap 0 0 0 0, stKill 0 true,
    stGenCreature 0 (some 0) [] [1],
    { stCopen 0 0 0 [] [] with usable := [false, false] },
    stTake 0 0] }

def trClootRoutes : TraceDef :=
  let t0 := mkTr "cloot_routes" 51
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  { t1 with steps := [stSync, stCloot 0 0 0 [] [],
    stCloot 0 1 0 [] [], stCloot 0 2 0 [] [],
    stCloot 0 3 0 [] [], stCloot 0 9 0 [] [],
    stStand 0 1 false, stCloot 0 1 0 [] [],
    stStand 0 0 true, stCloot 0 1 0 [] []] }

def trPpFirst : TraceDef :=
  let t0 := mkTr "pp_first" 52
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let sp := { mkSp 0 1001 5 with pick := 50 }
  let t2 := { t1 with spawns := [sp] }
  let t3 := { t2 with templates := [{ stdRow 6 50 161 with max := 5 }] }
  let t4 := { t3 with protos := [stdProto 161 1] }
  { t4 with steps := [stSync, stCopen 0 0 1 [] [2, 3, 20]] }

/-- PP ignores taps (the friendly-release arm is dead: player
creature pairs are structurally hostile). -/
def trPpFriendly : TraceDef :=
  let t0 := mkTr "pp_tapped" 53
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let sp := { mkSp 0 1001 5 with pick := 50 }
  let t2 := { t1 with spawns := [sp] }
  let t3 := { t2 with templates := [{ stdRow 6 50 161 with max := 5 }] }
  let t4 := { t3 with protos := [stdProto 161 1] }
  { t4 with steps := [stSync, stTap 0 0 0 0, stCopen 0 0 1 [] [2, 3,
    20]] }

def trPpDead : TraceDef :=
  let t0 := mkTr "pp_dead" 54
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let sp := { mkSp 0 1001 5 with pick := 50 }
  let t2 := { t1 with spawns := [sp] }
  let t3 := { t2 with templates := [stdRow 6 50 161] }
  let t4 := { t3 with protos := [stdProto 161 1] }
  { t4 with steps := [stSync, stKill 0 true, stCopen 0 0 1 [] []] }

def trPpRefill : TraceDef :=
  let t0 := mkTr "pp_refill" 55
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let sp := { mkSp 0 1001 5 with pick := 50 }
  let t2 := { t1 with spawns := [sp] }
  let t3 := { t2 with templates := [stdRow 6 50 161,
    { stdRow 6 50 162 with quest := true }] }
  let t4 := { t3 with protos := [stdProto 161 1, stdProto 162 1] }
  let t5 := { t4 with quests := [mkQuest 501 162 1] }
  let t6 := { t5 with qstatus := [⟨0, 501, 3⟩] }
  { t6 with steps := [stSync, stCopen 0 0 1 [] [1, 1, 2, 10],
    stTake 0 0, stTake 0 1, stMoney 0, stRelease 0,
    stCopen 0 0 1 [] [1, 1]] }

def trPpServe : TraceDef :=
  let t0 := mkTr "pp_serve" 56
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let sp := { mkSp 0 1001 5 with pick := 50 }
  let t2 := { t1 with spawns := [sp] }
  let t3 := { t2 with templates := [{ stdRow 6 50 161 with max := 5 }] }
  let t4 := { t3 with protos := [stdProto 161 1] }
  { t4 with steps := [stSync, stCopen 0 0 1 [] [2, 3, 20],
    stRelease 0, stCopen 0 0 1 [] []] }

def trSkin : TraceDef :=
  let t0 := mkTr "skin_fill" 57
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let sp := { mkSp 0 1001 0 with skin := 60 }
  let t2 := { t1 with spawns := [sp] }
  let t3 := { t2 with templates := [{ stdRow 5 60 171 with max := 5 }] }
  let t4 := { t3 with protos := [stdProto 171 1] }
  { t4 with steps := [stSync, stTap 0 0 0 0, stKill 0 true,
    stGenCreature 0 (some 0) [] [], stCopen 0 0 2 [] [2]] }

def trSkinFar : TraceDef :=
  let t0 := mkTr "skin_far" 58
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let sp := { mkSp 0 1001 0 with skin := 60 }
  let t2 := { t1 with spawns := [sp] }
  let t3 := { t2 with templates := [{ stdRow 5 60 171 with max := 5 }] }
  let t4 := { t3 with protos := [stdProto 171 1] }
  { t4 with steps := [stSync, stTap 0 0 0 0, stKill 0 true,
    stGenCreature 0 (some 0) [] [], stMove 0 farPos,
    stCopen 0 0 2 [] [2]] }

def trSkinAlive : TraceDef :=
  let t0 := mkTr "skin_alive" 59
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let sp := { mkSp 0 1001 0 with skin := 60 }
  let t2 := { t1 with spawns := [sp] }
  let t3 := { t2 with templates := [stdRow 5 60 171] }
  let t4 := { t3 with protos := [stdProto 171 1] }
  { t4 with steps := [stSync, stCopen 0 0 2 [] []] }

def trSkinReskin : TraceDef :=
  let t0 := mkTr "skin_reskin" 60
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let sp := { mkSp 0 1001 0 with skin := 60 }
  let t2 := { t1 with spawns := [sp] }
  let t3 := { t2 with templates := [{ stdRow 5 60 171 with max := 5 }] }
  let t4 := { t3 with protos := [stdProto 171 1] }
  { t4 with steps := [stSync, stTap 0 0 0 0, stKill 0 true,
    stGenCreature 0 (some 0) [] [], stCopen 0 0 2 [] [2],
    stRelease 0, stCopen 0 0 2 [] []] }

/-! ## Traces, batch 4: GO, fishing, bones opens -/

def chestData (loot refLvl rules : Nat) : List Nat :=
  [0, loot, 0, 0, 0, 0, 0, 0, 0, refLvl, 0, 0, 0, 0, 0, rules]

def trGoSolo : TraceDef :=
  let t0 := mkTr "go_solo" 61
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let g0 := { mkGo 0 2001 3 (chestData 70 0 0) with minMoney := 5 }
  let g := { g0 with maxMoney := 25 }
  let t2 := { t1 with gos := [g] }
  let t3 := { t2 with templates := [{ stdRow 1 70 181 with max := 5 }] }
  let t4 := { t3 with protos := [stdProto 181 1] }
  { t4 with steps := [stSync, stGoOpen 0 0 [] [2, 15]] }

def trGoGroupRules : TraceDef :=
  let t0 := mkTr "go_group_rules" 62
  let ps : List PlayerRow :=
    [{ mkPl 0 101 1 60 with group := some 7 },
      { mkPl 1 102 1 60 with group := some 7 }]
  let t1 := { t0 with players := ps }
  let t2 := { t1 with gos := [mkGo 0 2001 3 (chestData 70 0 1)] }
  let t3 := { t2 with templates := [stdRow 1 70 181] }
  let t4 := { t3 with protos := [stdProto 181 1] }
  { t4 with steps := [stSync, stGoOpen 0 0 [] [1]] }

def trGoSecond : TraceDef :=
  let t0 := mkTr "go_second" 63
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let t2 := { t1 with gos := [mkGo 0 2001 3 (chestData 70 0 0)] }
  let t3 := { t2 with templates := [stdRow 1 70 181] }
  let t4 := { t3 with protos := [stdProto 181 1] }
  { t4 with steps := [stSync, stGoOpen 0 0 [] [1], stRelease 0,
    stGoOpen 0 0 [] []] }

def trGoOver : TraceDef :=
  let t0 := mkTr "go_overlevel" 64
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let t2 := { t1 with gos := [mkGo 0 2001 3 (chestData 70 75 0)] }
  let t3 := { t2 with templates := [stdRow 1 70 181] }
  let t4 := { t3 with protos := [stdProto 181 1] }
  { t4 with steps := [stSync, stGoOpen 0 0 [] []] }

def trGoFar : TraceDef :=
  let t0 := mkTr "go_far" 65
  let t1 := { t0 with players :=
    [{ mkPl 0 101 1 60 with pos := farPos }] }
  let t2 := { t1 with gos := [mkGo 0 2001 3 (chestData 70 0 0)] }
  let t3 := { t2 with templates := [stdRow 1 70 181] }
  let t4 := { t3 with protos := [stdProto 181 1] }
  { t4 with steps := [stSync,
    { stGoOpen 0 0 [] [] with useRange := false }] }

def trGoNoLoot : TraceDef :=
  let t0 := mkTr "go_noloot" 66
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let t2 := { t1 with gos := [mkGo 0 2001 3 (chestData 0 0 0)] }
  { t2 with steps := [stSync, stGoOpen 0 0 [] []] }

def trGoNonChest : TraceDef :=
  let t0 := mkTr "go_nonchest" 67
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let t2 := { t1 with gos := [mkGo 0 2002 10 (chestData 70 0 0)] }
  let t3 := { t2 with templates := [stdRow 1 70 181] }
  let t4 := { t3 with protos := [stdProto 181 1] }
  { t4 with steps := [stSync, stGoOpen 0 0 [] []] }

def trFishSub : TraceDef :=
  let t0 := mkTr "fish_sub" 68
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let t2 := { t1 with gos := [mkGo 0 2003 17 []] }
  let t3 := { t2 with templates := [stdRow 2 300 191] }
  let t4 := { t3 with protos := [stdProto 191 1] }
  let t5 := { t4 with areas := [⟨300, 100, 0⟩] }
  { t5 with steps := [stSync,
    stFishOpen 0 0 100 300 true false [] [1]] }

def trFishZone : TraceDef :=
  let t0 := mkTr "fish_zone" 69
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let t2 := { t1 with gos := [mkGo 0 2003 17 []] }
  let t3 := { t2 with templates := [stdRow 2 100 192] }
  let t4 := { t3 with protos := [stdProto 192 1] }
  let t5 := { t4 with areas := [⟨300, 100, 0⟩] }
  { t5 with steps := [stSync,
    stFishOpen 0 0 100 300 false true [] [1]] }

def trFishLake : TraceDef :=
  let t0 := mkTr "fish_lake" 70
  let t1 := { t0 with players := [{ mkPl 0 101 1 60 with pos := lakePos }] }
  let t2 := { t1 with gos := [{ mkGo 0 2003 17 [] with pos := lakePos }] }
  let t3 := { t2 with templates := [stdRow 2 300 191] }
  let t4 := { t3 with protos := [stdProto 191 1] }
  let t5 := { t4 with areas := [⟨11, 100, 0⟩] }
  { t5 with steps := [stSync,
    { stFishOpen 0 0 100 11 false false [] [] with lake := true }] }

def trFishJunk : TraceDef :=
  let t0 := mkTr "fish_junk" 71
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let t2 := { t1 with gos := [mkGo 0 2003 17 []] }
  let t3 := { t2 with templates := [stdRow 2 0 199] }
  let t4 := { t3 with protos := [stdProto 199 0] }
  { t4 with steps := [stSync,
    { stFishOpen 0 0 100 300 true true [] [1] with kind := 2 }] }

def trFishHole : TraceDef :=
  let t0 := mkTr "fish_hole" 72
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let t2 := { t1 with gos := [mkGo 0 2004 25 (chestData 71 0 0)] }
  let t3 := { t2 with templates := [{ stdRow 1 71 182 with max := 5 }] }
  let t4 := { t3 with protos := [stdProto 182 1] }
  { t4 with steps := [stSync,
    { stFishOpen 0 0 100 300 true true [] [2] with kind := 1 }] }

def trFishHoleEmpty : TraceDef :=
  let t0 := mkTr "fish_hole_empty" 73
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let t2 := { t1 with gos := [mkGo 0 2004 25 (chestData 0 0 0)] }
  { t2 with steps := [stSync,
    { stFishOpen 0 0 100 300 true true [] [] with kind := 1 }] }

def trFishOwned : TraceDef :=
  let t0 := mkTr "fish_owned" 74
  let t1 := { t0 with players :=
    [{ mkPl 0 101 1 60 with pos := farPos }] }
  let g := { mkGo 0 2003 17 [] with owner := 101 }
  let t2 := { t1 with gos := [g] }
  let t3 := { t2 with templates := [stdRow 2 300 191] }
  let t4 := { t3 with protos := [stdProto 191 1] }
  let t5 := { t4 with areas := [⟨300, 100, 0⟩] }
  { t5 with steps := [stSync,
    { stFishOpen 0 0 100 300 true false [] [1] with useRange := false }] }

def trFishFar : TraceDef :=
  let t0 := mkTr "fish_far" 75
  let t1 := { t0 with players :=
    [{ mkPl 0 101 1 60 with pos := farPos }] }
  let t2 := { t1 with gos := [mkGo 0 2003 17 []] }
  let t3 := { t2 with templates := [stdRow 2 300 191] }
  let t4 := { t3 with protos := [stdProto 191 1] }
  { t4 with steps := [stSync,
    { stFishOpen 0 0 100 300 true true [] [] with useRange := false }] }

def trBonesPlain : TraceDef :=
  let t0 := mkTr "bones_plain" 76
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let t2 := { t1 with bones := [mkBo 0 301 101] }
  { t2 with steps := [stSync,
    stBonesOpen 0 0 none false f1 [] []] }

def trBonesInsignia : TraceDef :=
  let t0 := mkTr "bones_insignia" 77
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let t2 := { t1 with bones := [mkBo 0 301 101] }
  let t3 := { t2 with templates := [stdRow 3 80 183] }
  let t4 := { t3 with protos := [stdProto 183 2] }
  { t4 with steps := [stSync,
    { stBonesOpen 0 0 (some 0) true fInsig60 [] [120, 1] with refLoot := 80 }] }

def trBonesReopen : TraceDef :=
  let t0 := mkTr "bones_reopen" 78
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let t2 := { t1 with bones := [mkBo 0 301 101] }
  let t3 := { t2 with templates := [stdRow 3 80 183] }
  let t4 := { t3 with protos := [stdProto 183 2] }
  { t4 with steps := [stSync,
    { stBonesOpen 0 0 (some 0) true fInsig60 [] [120, 1] with refLoot := 80 },
    stTake 0 0, stMoney 0, stRelease 0,
    stBonesOpen 0 0 none false f1 [] []] }

/-! ## Traces, batch 5: takes and money -/

def trTakePlain : TraceDef :=
  let t0 := mkTr "take_plain" 81
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let t2 := { t1 with spawns := [mkSp 0 1001 5] }
  let t3 := { t2 with templates := [{ stdRow 0 5 201 with max := 5 },
    stdRow 0 5 202] }
  let t4 := { t3 with protos := [stdProto 201 1, stdProto 202 1] }
  { t4 with steps := [stSync, stTap 0 0 0 0, stKill 0 true,
    stGenCreature 0 (some 0) [] [2, 1], stCopen 0 0 0 [] [],
    stTake 0 0, stStatePreds 0 0] }

def trTakeAgain : TraceDef :=
  let t0 := mkTr "take_again" 82
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let t2 := { t1 with spawns := [mkSp 0 1001 5] }
  let t3 := { t2 with templates := [stdRow 0 5 201] }
  let t4 := { t3 with protos := [stdProto 201 1] }
  { t4 with steps := [stSync, stTap 0 0 0 0, stKill 0 true,
    stGenCreature 0 (some 0) [] [1], stCopen 0 0 0 [] [],
    stTake 0 0, stTake 0 0] }

def trTakeQuest : TraceDef :=
  let t0 := mkTr "take_quest" 83
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let t2 := { t1 with spawns := [mkSp 0 1001 5] }
  let t3 := { t2 with templates := [stdRow 0 5 201,
    { stdRow 0 5 122 with quest := true, max := 5 }] }
  let t4 := { t3 with protos := [stdProto 201 1, stdProto 122 1] }
  let t5 := { t4 with quests := [mkQuest 501 122 3] }
  let t6 := { t5 with qstatus := [⟨0, 501, 3⟩] }
  { t6 with steps := [stSync, stTap 0 0 0 0, stKill 0 true,
    stGenCreature 0 (some 0) [] [1, 2], stCopen 0 0 0 [] [],
    stTake 0 1] }

def trTakeQuestDenied : TraceDef :=
  let t0 := mkTr "take_quest_denied" 84
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let t2 := { t1 with spawns := [mkSp 0 1001 5] }
  let t3 := { t2 with templates := [stdRow 0 5 201,
    { stdRow 0 5 122 with quest := true, max := 5 }] }
  let t4 := { t3 with protos := [stdProto 201 1, stdProto 122 1] }
  let t5 := { t4 with quests := [mkQuest 501 122 3] }
  { t5 with steps := [stSync, stTap 0 0 0 0, stKill 0 true,
    stGenCreature 0 (some 0) [] [1, 2], stCopen 0 0 0 [] [],
    stTake 0 1] }

def trTakeFfa : TraceDef :=
  let t0 := mkTr "take_ffa" 85
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let t2 := { t1 with spawns := [mkSp 0 1001 5] }
  let t3 := { t2 with templates := [{ stdRow 0 5 211 with max := 5 }] }
  let p := { stdProto 211 1 with flags := 1 }
  let t4 := { t3 with protos := [p] }
  { t4 with steps := [stSync, stTap 0 0 0 0, stKill 0 true,
    stGenCreature 0 (some 0) [] [3], stCopen 0 0 0 [] [],
    stTake 0 0, stTake 0 0] }

def trTakeCond : TraceDef :=
  let t0 := mkTr "take_cond" 86
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let t2 := { t1 with spawns := [mkSp 0 1001 5] }
  let t3 := { t2 with templates :=
    [{ stdRow 0 5 212 with cond := 7 }] }
  let t4 := { t3 with protos := [stdProto 212 1] }
  let t5 := { t4 with conds := [mkCond 7 6 469] }
  { t5 with steps := [stSync, stTap 0 0 0 0, stKill 0 true,
    stGenCreature 0 (some 0) [] [1], stCopen 0 0 0 [] [],
    stTake 0 0] }

def trTakeCondDenied : TraceDef :=
  let t0 := mkTr "take_cond_denied" 87
  let t1 := { t0 with players := [mkPl 0 101 2 60] }
  let t2 := { t1 with spawns := [mkSp 0 1001 5] }
  let t3 := { t2 with templates :=
    [{ stdRow 0 5 212 with cond := 7 }] }
  let t4 := { t3 with protos := [stdProto 212 1] }
  let t5 := { t4 with conds := [mkCond 7 6 469] }
  { t5 with steps := [stSync, stTap 0 0 0 0, stKill 0 true,
    stGenCreature 0 (some 0) [] [1], stCopen 0 0 0 [] [],
    stTake 0 0] }

def trTakeBlocked : TraceDef :=
  let t0 := mkTr "take_blocked" 88
  let ps : List PlayerRow :=
    [{ mkPl 0 101 1 60 with group := some 7 },
      { mkPl 1 102 1 60 with group := some 7 }]
  let t1 := { t0 with players := ps }
  let t2 := { t1 with spawns := [mkSp 0 1001 5] }
  let t3 := { t2 with templates := [stdRow 0 5 102] }
  let t4 := { t3 with protos := [stdProto 102 3] }
  { t4 with steps := [stSync, stTap 0 0 0 0, stKill 0 true,
    stGenCreature 0 (some 0) [] [1], stCopen 0 0 0 [] [],
    stTake 0 0] }

def trTakeMaster : TraceDef :=
  let t0 := mkTr "take_master" 89
  let ps : List PlayerRow :=
    [{ mkPl 0 101 1 60 with group := some 7, method := 2 },
      { mkPl 1 102 1 60 with group := some 7, method := 2 }]
  let t1 := { t0 with players := ps }
  let t2 := { t1 with spawns := [mkSp 0 1001 5] }
  let t3 := { t2 with templates := [stdRow 0 5 221,
    { stdRow 0 5 222 with quest := true },
    stdRow 0 5 223, { stdRow 0 5 224 with cond := 7 }] }
  let pf := { stdProto 223 3 with flags := 1 }
  let t4 := { t3 with protos := [stdProto 221 3, stdProto 222 3,
    pf, stdProto 224 3] }
  let t5 := { t4 with conds := [mkCond 7 6 469] }
  let t6 := { t5 with quests := [mkQuest 501 222 1] }
  let t7 := { t6 with qstatus := [⟨0, 501, 3⟩] }
  { t7 with steps := [stSync, stTap 0 0 0 0, stKill 0 true,
    stGenCreature 0 (some 0) [] [1, 1, 1, 1],
    stCopen 0 0 0 [] [], stTake 0 0, stMasterBlock 0 false 0 0 0 1,
    stMasterBlock 0 false 2 3 0 1, stMasterBlock 0 true 0 1 0 1,
    stMasterBlock 0 false 1 2 0 1] }

def trTakeFar : TraceDef :=
  let t0 := mkTr "take_far" 90
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let t2 := { t1 with spawns := [mkSp 0 1001 5] }
  let t3 := { t2 with templates := [stdRow 0 5 201] }
  let t4 := { t3 with protos := [stdProto 201 1] }
  { t4 with steps := [stSync, stTap 0 0 0 0, stKill 0 true,
    stGenCreature 0 (some 0) [] [1], stCopen 0 0 0 [] [],
    stMove 0 farPos, stTake 0 0] }

def trTakeNoPerm : TraceDef :=
  let t0 := mkTr "take_noperm" 91
  let ps : List PlayerRow := [mkPl 0 101 1 60, mkPl 1 102 1 60]
  let t1 := { t0 with players := ps }
  let t2 := { t1 with spawns := [mkSp 0 1001 5] }
  let t3 := { t2 with templates := [stdRow 0 5 201] }
  let t4 := { t3 with protos := [stdProto 201 1] }
  { t4 with steps := [stSync, stTap 0 0 0 0, stKill 0 true,
    stGenCreature 0 (some 0) [] [1], stCopen 1 0 0 [] [],
    stTake 1 0] }

def trTakeGrant : TraceDef :=
  let t0 := mkTr "take_grant" 92
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let t2 := { t1 with spawns := [mkSp 0 1001 5] }
  let t3 := { t2 with templates := [stdRow 0 5 201] }
  let t4 := { t3 with protos := [stdProto 201 1] }
  -- No protoKnown=false take: the silent proto-missing
  -- no-op arm is unreachable (every arm runs the
  -- proto-needing allowed gate first), so that input
  -- combination cannot occur.
  { t4 with steps := [stSync, stTap 0 0 0 0, stKill 0 true,
    stGenCreature 0 (some 0) [] [1], stCopen 0 0 0 [] [],
    { stTake 0 0 with grantOk := false }, stTake 0 0] }

def trTakeGo : TraceDef :=
  let t0 := mkTr "take_go" 93
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let t2 := { t1 with gos := [mkGo 0 2001 3 (chestData 70 0 0)] }
  let t3 := { t2 with templates := [{ stdRow 1 70 181 with max := 5 }] }
  let t4 := { t3 with protos := [stdProto 181 1] }
  { t4 with steps := [stSync, stGoOpen 0 0 [] [2], stTake 0 0,
    stTake 0 0] }

def trTakeBones : TraceDef :=
  let t0 := mkTr "take_bones" 94
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let t2 := { t1 with bones := [mkBo 0 301 101] }
  let t3 := { t2 with templates := [stdRow 3 80 183] }
  let t4 := { t3 with protos := [stdProto 183 2] }
  { t4 with steps := [stSync,
    { stBonesOpen 0 0 (some 0) true fInsig60 [] [120, 1] with refLoot := 80 },
    stTake 0 0, stTake 0 0] }

def trMoneySolo : TraceDef :=
  let t0 := mkTr "money_solo" 95
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let sp := { mkSp 0 1001 5 with goldMin := 10, goldMax := 50 }
  let t2 := { t1 with spawns := [sp] }
  let t3 := { t2 with templates := [stdRow 0 5 201] }
  let t4 := { t3 with protos := [stdProto 201 1] }
  { t4 with steps := [stSync, stTap 0 0 0 0, stKill 0 true,
    stGenCreature 0 (some 0) [] [1, 30], stCopen 0 0 0 [] [],
    stMoney 0, stMoney 0] }

def trMoneySplit : TraceDef :=
  let t0 := mkTr "money_split" 96
  let ps : List PlayerRow :=
    [{ mkPl 0 101 1 60 with group := some 7 },
      { mkPl 1 102 1 60 with group := some 7 },
      { mkPl 2 103 1 60 with group := some 7 }]
  let t1 := { t0 with players := ps }
  let sp := { mkSp 0 1001 5 with goldMin := 100, goldMax := 100 }
  let t2 := { t1 with spawns := [sp] }
  let t3 := { t2 with templates := [stdRow 0 5 201] }
  let t4 := { t3 with protos := [stdProto 201 1] }
  { t4 with steps := [stSync, stTap 0 0 0 0, stKill 0 true,
    stGenCreature 0 (some 0) [] [1], stCopen 0 0 0 [] [],
    stMoney 0] }

def trMoneyNear : TraceDef :=
  let t0 := mkTr "money_near" 97
  -- Member 2 starts far (real geometry backs `usable`);
  -- member 1 walks far mid-trace. The taker is always
  -- near themselves, so usable[0] stays true.
  let ps : List PlayerRow :=
    [{ mkPl 0 101 1 60 with group := some 7 },
      { mkPl 1 102 1 60 with group := some 7 },
      { mkPl 2 103 1 60 with group := some 7, pos := farPos }]
  let t1 := { t0 with players := ps }
  let sp := { mkSp 0 1001 5 with goldMin := 100, goldMax := 100 }
  let sp1 := { mkSp 1 1001 5 with goldMin := 100, goldMax := 100 }
  let t2 := { t1 with spawns := [sp, sp1] }
  let t3 := { t2 with templates := [stdRow 0 5 201] }
  let t4 := { t3 with protos := [stdProto 201 1] }
  { t4 with steps := [stSync, stTap 0 0 0 0, stKill 0 true,
    stGenCreature 0 (some 0) [] [1], stCopen 0 0 0 [] [],
    { stMoney 0 with usable := [true, true, false] },
    stTap 0 1 0 0, stKill 1 true, stGenCreature 1 (some 0) [] [1],
    stCopen 0 1 0 [] [], stMove 1 farPos,
    { stMoney 0 with usable := [true, false, false] }] }

def trMoneyPP : TraceDef :=
  let t0 := mkTr "money_pp" 98
  let ps : List PlayerRow :=
    [{ mkPl 0 101 1 60 with group := some 7 },
      { mkPl 1 102 1 60 with group := some 7 }]
  let t1 := { t0 with players := ps }
  let sp := { mkSp 0 1001 5 with pick := 50 }
  let t2 := { t1 with spawns := [sp] }
  let t3 := { t2 with templates := [stdRow 6 50 161] }
  let t4 := { t3 with protos := [stdProto 161 1] }
  { t4 with steps := [stSync, stCopen 0 0 1 [] [1, 2, 10],
    stMoney 0] }

def trMoneyGo : TraceDef :=
  let t0 := mkTr "money_go" 99
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let g0 := { mkGo 0 2001 3 (chestData 70 0 0) with minMoney := 5 }
  let g := { g0 with maxMoney := 25 }
  let t2 := { t1 with gos := [g] }
  let t3 := { t2 with templates := [stdRow 1 70 181] }
  let t4 := { t3 with protos := [stdProto 181 1] }
  { t4 with steps := [stSync, stGoOpen 0 0 [] [1, 20], stMoney 0,
    { stMoney 0 with useRange := false }] }

def trMoneyBones : TraceDef :=
  let t0 := mkTr "money_bones" 100
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let t2 := { t1 with bones := [mkBo 0 301 101] }
  let t3 := { t2 with templates := [stdRow 3 80 183] }
  let t4 := { t3 with protos := [stdProto 183 2] }
  { t4 with steps := [stSync,
    { stBonesOpen 0 0 (some 0) true fInsig60 [] [120, 1] with refLoot := 80 },
    stMove 0 farPos, stMoney 0, stMove 0 homePos, stMoney 0] }

/-! ## Traces, batch 6a: votes, timeout, resend -/

def trVoteNeed : TraceDef :=
  let t0 := mkTr "vote_need" 101
  let ps : List PlayerRow :=
    [{ mkPl 0 101 1 60 with group := some 7 },
      { mkPl 1 102 1 60 with group := some 7 }]
  let t1 := { t0 with players := ps }
  let t2 := { t1 with spawns := [mkSp 0 1001 5] }
  let t3 := { t2 with templates := [stdRow 0 5 231] }
  let t4 := { t3 with protos := [stdProto 231 3] }
  { t4 with steps := [stSync, stTap 0 0 0 0, stKill 0 true,
    stGenCreature 0 (some 0) [] [1], stCopen 0 0 0 [] [],
    stVote 0 0 0 1, { stVote 1 0 0 1 with dice := [10, 20] }] }

def trVoteTie : TraceDef :=
  let t0 := mkTr "vote_tie" 102
  let ps : List PlayerRow :=
    [{ mkPl 0 101 1 60 with group := some 7 },
      { mkPl 1 102 1 60 with group := some 7 }]
  let t1 := { t0 with players := ps }
  let t2 := { t1 with spawns := [mkSp 0 1001 5] }
  let t3 := { t2 with templates := [stdRow 0 5 231] }
  let t4 := { t3 with protos := [stdProto 231 3] }
  { t4 with steps := [stSync, stTap 0 0 0 0, stKill 0 true,
    stGenCreature 0 (some 0) [] [1], stCopen 0 0 0 [] [],
    stVote 1 0 0 1, { stVote 0 0 0 1 with dice := [15, 15] }] }

def trVoteGreed : TraceDef :=
  let t0 := mkTr "vote_greed" 103
  let ps : List PlayerRow :=
    [{ mkPl 0 101 1 60 with group := some 7 },
      { mkPl 1 102 1 60 with group := some 7 }]
  let t1 := { t0 with players := ps }
  let t2 := { t1 with spawns := [mkSp 0 1001 5] }
  let t3 := { t2 with templates := [stdRow 0 5 231] }
  let t4 := { t3 with protos := [stdProto 231 3] }
  { t4 with steps := [stSync, stTap 0 0 0 0, stKill 0 true,
    stGenCreature 0 (some 0) [] [1], stCopen 0 0 0 [] [],
    stVote 0 0 0 2, { stVote 1 0 0 2 with dice := [70, 60] }] }

def trVoteMixed : TraceDef :=
  let t0 := mkTr "vote_mixed" 104
  let ps : List PlayerRow :=
    [{ mkPl 0 101 1 60 with group := some 7 },
      { mkPl 1 102 1 60 with group := some 7 }]
  let t1 := { t0 with players := ps }
  let t2 := { t1 with spawns := [mkSp 0 1001 5] }
  let t3 := { t2 with templates := [stdRow 0 5 231] }
  let t4 := { t3 with protos := [stdProto 231 3] }
  { t4 with steps := [stSync, stTap 0 0 0 0, stKill 0 true,
    stGenCreature 0 (some 0) [] [1], stCopen 0 0 0 [] [],
    stVote 1 0 0 0, { stVote 0 0 0 1 with dice := [55] }] }

def trVoteAllPass : TraceDef :=
  let t0 := mkTr "vote_allpass" 105
  let ps : List PlayerRow :=
    [{ mkPl 0 101 1 60 with group := some 7 },
      { mkPl 1 102 1 60 with group := some 7 }]
  let t1 := { t0 with players := ps }
  let t2 := { t1 with spawns := [mkSp 0 1001 5] }
  let t3 := { t2 with templates := [stdRow 0 5 231] }
  let t4 := { t3 with protos := [stdProto 231 3] }
  { t4 with steps := [stSync, stTap 0 0 0 0, stKill 0 true,
    stGenCreature 0 (some 0) [] [1], stCopen 0 0 0 [] [],
    stVote 0 0 0 0, stVote 1 0 0 0, stTake 0 0] }

def trVoteDedup : TraceDef :=
  let t0 := mkTr "vote_dedup" 106
  let ps : List PlayerRow :=
    [{ mkPl 0 101 1 60 with group := some 7 },
      { mkPl 1 102 1 60 with group := some 7 }]
  let t1 := { t0 with players := ps }
  let t2 := { t1 with spawns := [mkSp 0 1001 5] }
  let t3 := { t2 with templates := [stdRow 0 5 231] }
  let t4 := { t3 with protos := [stdProto 231 3] }
  { t4 with steps := [stSync, stTap 0 0 0 0, stKill 0 true,
    stGenCreature 0 (some 0) [] [1], stCopen 0 0 0 [] [],
    stVote 0 0 0 1, stVote 0 0 0 2,
    { stVote 1 0 0 1 with dice := [10, 20] }] }

def trVoteBad : TraceDef :=
  let t0 := mkTr "vote_bad" 107
  let ps : List PlayerRow :=
    [{ mkPl 0 101 1 60 with group := some 7 },
      { mkPl 1 102 1 60 with group := some 7 },
      { mkPl 2 103 1 60 with group := some 7 }, mkPl 3 104 1 60]
  let t1 := { t0 with players := ps }
  let t2 := { t1 with spawns := [mkSp 0 1001 5] }
  let t3 := { t2 with templates := [stdRow 0 5 231] }
  let t4 := { t3 with protos := [stdProto 231 3] }
  { t4 with steps := [stSync, stTap 0 0 0 0, stKill 0 true,
    stGenCreature 0 (some 0) [] [1], stCopen 0 0 0 [] [],
    stVote 0 0 0 3, stGroup 1 none 3 2 0, stVote 1 0 0 1,
    stGroup 3 (some 7) 3 2 0, stVote 3 0 0 1, stVote 0 0 0 1,
    stVote 2 0 0 1] }

def trVoteOffline : TraceDef :=
  let t0 := mkTr "vote_offline" 108
  -- Three voters: the winner votes, really leaves, then the
  -- last vote completes into the off-map award. (A two-voter
  -- roll completes before anyone can leave.)
  let ps : List PlayerRow :=
    [{ mkPl 0 101 1 60 with group := some 7 },
      { mkPl 1 102 1 60 with group := some 7 },
      { mkPl 2 103 1 60 with group := some 7 }]
  let t1 := { t0 with players := ps }
  let t2 := { t1 with spawns := [mkSp 0 1001 5] }
  let t3 := { t2 with templates := [stdRow 0 5 231] }
  let t4 := { t3 with protos := [stdProto 231 3] }
  { t4 with steps := [stSync, stTap 0 0 0 0, stKill 0 true,
    stGenCreature 0 (some 0) [] [1], stCopen 0 0 0 [] [],
    stVote 0 0 0 1, stVote 1 0 0 1, stLeave 1,
    { stVote 2 0 0 1 with dice := [10, 90, 20], winnerOnMap := false }] }

def trVoteOfflineGreed : TraceDef :=
  let t0 := mkTr "vote_offline_greed" 109
  let ps : List PlayerRow :=
    [{ mkPl 0 101 1 60 with group := some 7 },
      { mkPl 1 102 1 60 with group := some 7 },
      { mkPl 2 103 1 60 with group := some 7 }]
  let t1 := { t0 with players := ps }
  let t2 := { t1 with spawns := [mkSp 0 1001 5] }
  let t3 := { t2 with templates := [stdRow 0 5 231] }
  let t4 := { t3 with protos := [stdProto 231 3] }
  { t4 with steps := [stSync, stTap 0 0 0 0, stKill 0 true,
    stGenCreature 0 (some 0) [] [1], stCopen 0 0 0 [] [],
    stVote 0 0 0 2, stVote 1 0 0 2, stLeave 1,
    { stVote 2 0 0 2 with dice := [60, 95, 70], winnerOnMap := false }] }

def trVoteGrantFail : TraceDef :=
  let t0 := mkTr "vote_grantfail" 110
  let ps : List PlayerRow :=
    [{ mkPl 0 101 1 60 with group := some 7 },
      { mkPl 1 102 1 60 with group := some 7 }]
  let t1 := { t0 with players := ps }
  let t2 := { t1 with spawns := [mkSp 0 1001 5] }
  let t3 := { t2 with templates := [stdRow 0 5 231,
    stdRow 0 5 232] }
  let t4 := { t3 with protos := [stdProto 231 3, stdProto 232 3] }
  { t4 with steps := [stSync, stTap 0 0 0 0, stKill 0 true,
    stGenCreature 0 (some 0) [] [1, 1], stCopen 0 0 0 [] [],
    stVote 0 0 0 1,
    { stVote 1 0 0 1 with dice := [10, 20], grantOk := false },
    stVote 0 0 1 2,
    { stVote 1 0 1 2 with dice := [70, 60], grantOk := false }] }

def trVoteProtoMissing : TraceDef :=
  let t0 := mkTr "vote_protmissing" 111
  let ps : List PlayerRow :=
    [{ mkPl 0 101 1 60 with group := some 7 },
      { mkPl 1 102 1 60 with group := some 7 }]
  let t1 := { t0 with players := ps }
  let t2 := { t1 with spawns := [mkSp 0 1001 5] }
  let t3 := { t2 with templates := [stdRow 0 5 231] }
  let t4 := { t3 with protos := [stdProto 231 3] }
  { t4 with steps := [stSync, stTap 0 0 0 0, stKill 0 true,
    stGenCreature 0 (some 0) [] [1], stCopen 0 0 0 [] [],
    stVote 0 0 0 1,
    { stVote 1 0 0 1 with dice := [10, 20], protoKnown := false }] }

def trTimeoutDue : TraceDef :=
  let t0 := mkTr "timeout_due" 112
  let ps : List PlayerRow :=
    [{ mkPl 0 101 1 60 with group := some 7 },
      { mkPl 1 102 1 60 with group := some 7 }]
  let t1 := { t0 with players := ps }
  let t2 := { t1 with spawns := [mkSp 0 1001 5] }
  let t3 := { t2 with templates := [stdRow 0 5 231,
    stdRow 0 5 232] }
  let t4 := { t3 with protos := [stdProto 231 3, stdProto 232 3] }
  { t4 with steps := [stSync, stTap 0 0 0 0, stKill 0 true,
    stGenCreature 0 (some 0) [] [1, 1], stCopen 0 0 0 [] [],
    stVote 0 0 0 1, stTime 60001 1800000060,
    { stTimeout with dice := [40] }] }

def trTimeoutNone : TraceDef :=
  let t0 := mkTr "timeout_none" 113
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let t2 := { t1 with spawns := [mkSp 0 1001 5] }
  let t3 := { t2 with templates := [stdRow 0 5 201] }
  let t4 := { t3 with protos := [stdProto 201 1] }
  { t4 with steps := [stSync, stTap 0 0 0 0, stKill 0 true,
    stGenCreature 0 (some 0) [] [1], stCopen 0 0 0 [] [],
    stTime 60001 1800000060, stTimeout] }

def trResend : TraceDef :=
  let t0 := mkTr "resend" 114
  let ps : List PlayerRow :=
    [{ mkPl 0 101 1 60 with group := some 7 },
      { mkPl 1 102 1 60 with group := some 7 }]
  let t1 := { t0 with players := ps }
  let t2 := { t1 with spawns := [mkSp 0 1001 5] }
  let t3 := { t2 with templates := [stdRow 0 5 231] }
  let t4 := { t3 with protos := [stdProto 231 3] }
  { t4 with steps := [stSync, stTap 0 0 0 0, stKill 0 true,
    stGenCreature 0 (some 0) [] [1], stCopen 0 0 0 [] [],
    stVote 0 0 0 1, stTime 1000 1800000001, stResend 0,
    stResend 1, stTime 70000 1800000070, stResend 1] }

/-! ## Traces, batch 6b: master give, release, castcheck -/

def trMasterGiven : TraceDef :=
  let t0 := mkTr "master_given" 121
  let ps : List PlayerRow :=
    [{ mkPl 0 101 1 60 with group := some 7, method := 2, master := 101 },
      { mkPl 1 102 1 60 with group := some 7, method := 2, master := 101 }]
  let t1 := { t0 with players := ps }
  let t2 := { t1 with spawns := [mkSp 0 1001 5] }
  let t3 := { t2 with templates := [stdRow 0 5 241] }
  let t4 := { t3 with protos := [stdProto 241 1] }
  { t4 with steps := [stSync, stTap 0 0 0 0, stKill 0 true,
    stGenCreature 0 (some 0) [] [1], stCopen 0 0 0 [] [],
    stMaster 0 0 1, stMaster 0 0 1] }

def trMasterGates : TraceDef :=
  let t0 := mkTr "master_gates" 122
  let ps : List PlayerRow :=
    [{ mkPl 0 101 1 60 with group := some 7, method := 2, master := 101 },
      { mkPl 1 102 1 60 with group := some 7, method := 2, master := 101 },
      { mkPl 2 103 1 60 with group := some 7, method := 2, master := 101 }]
  let t1 := { t0 with players := ps }
  let t2 := { t1 with spawns := [mkSp 0 1001 5] }
  let t3 := { t2 with gos := [mkGo 0 2001 3 (chestData 70 0 0)] }
  let t4 := { t3 with templates := [stdRow 0 5 241,
    stdRow 1 70 181] }
  let t5 := { t4 with protos := [stdProto 241 1, stdProto 181 1] }
  { t5 with steps := [stSync, stTap 0 0 0 0, stKill 0 true,
    stGenCreature 0 (some 0) [] [1], stCopen 0 0 0 [] [],
    stMaster 1 0 0, stLeave 1, stMaster 0 0 1,
    stGroup 1 (some 8) 2 2 101, stMaster 0 0 1,
    stGoOpen 0 0 [] [1], stMaster 0 0 2, stCopen 0 0 0 [] [],
    stMove 0 farPos, stMaster 0 0 2, stMove 0 homePos,
    stMaster 0 9 2] }

def trMasterGrants : TraceDef :=
  let t0 := mkTr "master_grants" 123
  let ps : List PlayerRow :=
    [{ mkPl 0 101 1 60 with group := some 7, method := 2, master := 101 },
      { mkPl 1 102 1 60 with group := some 7, method := 2, master := 101 },
      { mkPl 2 103 1 60 with group := some 7, method := 2, master := 101, pos := farPos }]
  let t1 := { t0 with players := ps }
  let t2 := { t1 with spawns := [mkSp 0 1001 5] }
  let t3 := { t2 with templates := [stdRow 0 5 241] }
  -- Unique item (maxCount 1) backs the grant=2 arm; the
  -- pre-held copy is ephemeral (removed before s10).
  let t4 := { t3 with protos := [{ stdProto 241 1 with maxCount := 1 }] }
  { t4 with steps := [stSync, stTap 0 0 0 0, stKill 0 true,
    stGenCreature 0 (some 0) [] [1], stCopen 0 0 0 [] [],
    stMaster 0 0 2, { stMaster 0 0 1 with protoKnown := false },
    { stMaster 0 0 1 with grant := 1 },
    { stMaster 0 0 1 with grant := 2 },
    { stMaster 0 0 1 with grant := 3 }, stMaster 0 0 1] }

def trReleaseFull : TraceDef :=
  let t0 := mkTr "release_full" 124
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let sp := { mkSp 0 1001 5 with goldMin := 10, goldMax := 10 }
  let t2 := { t1 with spawns := [sp] }
  let t3 := { t2 with templates := [stdRow 0 5 201] }
  let t4 := { t3 with protos := [stdProto 201 1] }
  { t4 with steps := [stSync, stTap 0 0 0 0, stKill 0 true,
    stGenCreature 0 (some 0) [] [1], stCopen 0 0 0 [] [],
    stTake 0 0, stMoney 0, stRelease 0, stStatePreds 0 0] }

def trReleasePartial : TraceDef :=
  let t0 := mkTr "release_partial" 125
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let t2 := { t1 with spawns := [mkSp 0 1001 5] }
  let t3 := { t2 with templates := [stdRow 0 5 201,
    stdRow 0 5 202] }
  let t4 := { t3 with protos := [stdProto 201 1, stdProto 202 1] }
  { t4 with steps := [stSync, stTap 0 0 0 0, stKill 0 true,
    stGenCreature 0 (some 0) [] [1, 1], stCopen 0 0 0 [] [],
    stTake 0 0, stRelease 0, stStatePreds 0 0,
    stCopen 0 0 0 [] []] }

def trReleaseMulti : TraceDef :=
  let t0 := mkTr "release_multi" 126
  let ps : List PlayerRow :=
    [{ mkPl 0 101 1 60 with group := some 7 },
      { mkPl 1 102 1 60 with group := some 7 }]
  let t1 := { t0 with players := ps }
  let sp := { mkSp 0 1001 5 with goldMin := 10, goldMax := 10 }
  let t2 := { t1 with spawns := [sp] }
  let t3 := { t2 with templates := [stdRow 0 5 201] }
  let t4 := { t3 with protos := [stdProto 201 1] }
  { t4 with steps := [stSync, stTap 0 0 0 0, stKill 0 true,
    stGenCreature 0 (some 0) [] [1], stCopen 0 0 0 [] [],
    stCopen 1 0 0 [] [], stTake 0 0, stMoney 0, stRelease 0,
    stStatePreds 0 1] }

def trReleaseBones : TraceDef :=
  let t0 := mkTr "release_bones" 127
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let t2 := { t1 with bones := [mkBo 0 301 101] }
  let t3 := { t2 with templates := [stdRow 3 80 183] }
  let t4 := { t3 with protos := [stdProto 183 2] }
  { t4 with steps := [stSync,
    { stBonesOpen 0 0 (some 0) true fInsig60 [] [120, 1] with refLoot := 80 },
    stRelease 0,
    stBonesOpen 0 0 none false f1 [] [],
    stTake 0 0, stMoney 0, stRelease 0,
    stBonesOpen 0 0 none false f1 [] []] }

def trReleaseGo : TraceDef :=
  let t0 := mkTr "release_go" 128
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let t2 := { t1 with gos := [mkGo 0 2001 3 (chestData 70 0 0),
    mkGo 1 2001 3 (chestData 70 0 0)] }
  let t3 := { t2 with templates := [stdRow 1 70 181] }
  let t4 := { t3 with protos := [stdProto 181 1] }
  { t4 with steps := [stSync, stGoOpen 0 0 [] [1], stTake 0 0,
    stRelease 0, stGoOpen 0 1 [] [1], stRelease 0] }

def trReleaseVein : TraceDef :=
  let t0 := mkTr "release_vein" 129
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let vd : List Nat := [0, 70, 0, 0, 1, 3, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0]
  let t2 := { t1 with gos := [mkGo 0 2001 3 vd] }
  let t3 := { t2 with templates := [stdRow 1 70 181] }
  let t4 := { t3 with protos := [stdProto 181 1] }
  -- Transcribed vein chance for uses=1 min=1 max=3 req=175
  -- skill=0 (bit-checked by the DRT against Rust's formula).
  { t4 with steps := [stSync, stGoOpen 0 0 [] [1], stTake 0 0,
    { stRelease 0 with veinChance := fVein74, veinRoll := f10 }] }

def trReleaseHole : TraceDef :=
  let t0 := mkTr "release_hole" 130
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let g := { mkGo 0 2004 25 (chestData 71 0 0) with respawnDelay := 300 }
  let t2 := { t1 with gos := [g] }
  let t3 := { t2 with templates := [stdRow 1 71 182] }
  let t4 := { t3 with protos := [stdProto 182 1] }
  -- Degenerate hole draw (min=max=0): the forced 0 is
  -- the default; the delay-300 retire matches Rust.
  { t4 with steps := [stSync,
    { stFishOpen 0 0 100 300 true true [] [1] with kind := 1 },
    stTake 0 0, stRelease 0] }

def trReleaseHoleStatic : TraceDef :=
  let t0 := mkTr "release_hole_static" 138
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  -- Spawned delayless hole: the model (matching C++)
  -- retires on deplete, but Rust re-arms READY (fenced
  -- in the DRT, reported for its own issue).
  let g := mkGo 0 2004 25 (chestData 71 0 0)
  let t2 := { t1 with gos := [g] }
  let t3 := { t2 with templates := [stdRow 1 71 182] }
  let t4 := { t3 with protos := [stdProto 182 1] }
  { t4 with steps := [stSync,
    { stFishOpen 0 0 100 300 true true [] [1] with kind := 1 },
    stTake 0 0, stRelease 0] }

def trReleaseNode : TraceDef :=
  let t0 := mkTr "release_node" 131
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let t2 := { t1 with gos := [mkGo 0 2003 17 []] }
  let t3 := { t2 with templates := [stdRow 2 300 191] }
  let t4 := { t3 with protos := [stdProto 191 1] }
  let t5 := { t4 with areas := [⟨300, 100, 0⟩] }
  { t5 with steps := [stSync,
    stFishOpen 0 0 100 300 true false [] [1], stTake 0 0,
    stRelease 0] }

def trReleaseNone : TraceDef :=
  let t0 := mkTr "release_none" 132
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  { t1 with steps := [stSync, stRelease 0] }

def trReleaseTemp : TraceDef :=
  let t0 := mkTr "release_temp" 133
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  -- Unspawned temp chest: `respawnDelay` 1 makes
  -- `is_spawned()` false alongside `spawnedDefault` false.
  let g0 := { mkGo 0 2001 3 (chestData 70 0 0) with spawnedDefault := false, respawnDelay := 1 }
  let t2 := { t1 with gos := [g0] }
  let t3 := { t2 with templates :=
    [{ stdRow 1 70 251 with quest := true }] }
  let pf := { stdProto 251 1 with flags := 1 }
  let t4 := { t3 with protos := [pf] }
  let t5 := { t4 with quests := [mkQuest 501 251 1] }
  let t6 := { t5 with qstatus := [⟨0, 501, 3⟩] }
  { t6 with steps := [stSync, stGoOpen 0 0 [] [1], stTake 0 0,
    stRelease 0] }

def trCastPP : TraceDef :=
  let t0 := mkTr "cast_pp" 134
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let sp0 := { mkSp 0 1001 5 with pick := 50 }
  let sp1 := mkSp 1 1002 5
  let sp2 := { mkSp 2 1003 5 with ctype := 1 }
  let t2 := { t1 with spawns := [sp0, sp1, sp2] }
  { t2 with steps := [stSync, stCastCheck 0 0 1, stCastCheck 0 1 1,
    stCastCheck 0 2 1,
    { stCastCheck 0 0 1 with victimIsPet := true },
    stCastCheck 0 9 1] }

def trCastSkinGates : TraceDef :=
  let t0 := mkTr "cast_skin_gates" 135
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let sp0 := mkSp 0 1001 5
  let sp1 := { mkSp 1 1002 5 with level := 20 }
  let sp2 := { mkSp 2 1003 5 with ctype := 8 }
  let t2 := { t1 with spawns := [sp0, sp1, sp2] }
  let t3 := { t2 with templates := [stdRow 0 5 201] }
  let t4 := { t3 with protos := [stdProto 201 1] }
  { t4 with steps := [stSync, stTap 0 0 0 0, stKill 0 true,
    stGenCreature 0 (some 0) [] [1], stTap 0 1 0 0,
    stKill 1 true, stGenCreature 1 (some 0) [] [1],
    stTap 0 2 0 0, stKill 2 true,
    stGenCreature 2 (some 0) [] [1], stSkill 0 393 50,
    stCopen 0 0 0 [] [], stCastCheck 0 0 2, stTake 0 0,
    stCastCheck 0 0 2, stCastCheck 0 1 2,
    { stCastCheck 0 0 2 with skinFlag := false },
    stCastCheck 0 2 2, stCastCheck 0 9 2] }

def trCastSkinOrange : TraceDef :=
  let t0 := mkTr "cast_skin_orange" 136
  let t1 := { t0 with players := [mkPl 0 101 1 60] }
  let sp := { mkSp 0 1001 5 with level := 15 }
  let t2 := { t1 with spawns := [sp] }
  let t3 := { t2 with templates := [stdRow 0 5 201] }
  let t4 := { t3 with protos := [stdProto 201 1] }
  { t4 with steps := [stSync, stTap 0 0 0 0, stKill 0 true,
    stGenCreature 0 (some 0) [] [1], stSkill 0 393 50,
    stCopen 0 0 0 [] [], stTake 0 0,
    { stCastCheck 0 0 0 with dice := [30] },
    { stCastCheck 0 0 0 with dice := [80] }] }

def trCastSkinDeadline : TraceDef :=
  let t0 := mkTr "cast_skin_deadline" 137
  let ps : List PlayerRow := [mkPl 0 101 1 60, mkPl 1 102 1 60]
  let t1 := { t0 with players := ps }
  let t2 := { t1 with spawns := [mkSp 0 1001 5] }
  let t3 := { t2 with templates := [stdRow 0 5 201] }
  let t4 := { t3 with protos := [stdProto 201 1] }
  { t4 with steps := [stSync, stTap 0 0 0 0, stKill 0 true,
    stGenCreature 0 (some 0) [] [1], stCopen 0 0 0 [] [],
    stTake 0 0, stRelease 0, stCastCheck 1 0 2,
    stCastCheck 0 0 2] }

def lootTraces : List TraceDef :=
  [trGenMoney, trGenMoneyWide, trGenLootEntries, trGenLootGroups,
    trGenLootGroupFall, trGenLootQuest, trGenLootRef,
    trGenLootMissing, trGenQuestDrop, trTapSolo, trTapGroup,
    trTapPet, trTapNonCreature, trGenCreatureSolo,
    trGenCreatureGroup, trGenCreatureFar, trGenCreaturePet,
    trGenCreatureDisabled, trGenCreatureNoTap, trRightsXpDist,
    trRightsDynflags, trRightsQuest, trCopenSolo, trCopenDisabled,
    trCopenFar, trCopenNoTap, trCopenEmpty, trCopenSecond,
    trCopenGroupRolls, trCopenSingleWin, trCopenVoterFar,
    trCopenNoVoters, trClootRoutes, trPpFirst, trPpFriendly,
    trPpDead, trPpRefill, trPpServe, trSkin, trSkinFar,
    trSkinAlive, trSkinReskin, trGoSolo, trGoGroupRules,
    trGoSecond, trGoOver, trGoFar, trGoNoLoot, trGoNonChest,
    trFishSub, trFishZone, trFishLake, trFishJunk, trFishHole,
    trFishHoleEmpty, trFishOwned, trFishFar, trBonesPlain,
    trBonesInsignia, trBonesReopen, trTakePlain, trTakeAgain,
    trTakeQuest, trTakeQuestDenied, trTakeFfa, trTakeCond,
    trTakeCondDenied, trTakeBlocked, trTakeMaster, trTakeFar,
    trTakeNoPerm, trTakeGrant, trTakeGo, trTakeBones, trMoneySolo,
    trMoneySplit, trMoneyNear, trMoneyPP, trMoneyGo, trMoneyBones,
    trVoteNeed, trVoteTie, trVoteGreed, trVoteMixed, trVoteAllPass,
    trVoteDedup, trVoteBad, trVoteOffline, trVoteOfflineGreed,
    trVoteGrantFail, trVoteProtoMissing, trTimeoutDue,
    trTimeoutNone, trResend, trMasterGiven, trMasterGates,
    trMasterGrants, trReleaseFull, trReleasePartial,
    trReleaseMulti, trReleaseBones, trReleaseGo, trReleaseVein,
    trReleaseHole, trReleaseHoleStatic, trReleaseNode, trReleaseNone, trReleaseTemp,
    trCastPP, trCastSkinGates, trCastSkinOrange,
    trCastSkinDeadline]

def runTrace (tr : TraceDef) :
    List (String × String × String) :=
  let (_, _, lines) := tr.steps.foldl
    (fun (acc : FoldState × Nat × List (String × String × String))
        (sd : StepDef) =>
      let (st, n, ls) := acc
      let (st1, verdict, proj) := applyStep tr st sd
      let inj := if n = 0 then syncInJson tr sd
        else stepInJson tr.name n tr.seed sd
      let outj := jObj (verdict ++
        (if proj then projJson st1 else []))
      (st1, n + 1, ls ++ [("loot_step", inj, outj)]))
    (foldInit tr, 0, [])
  lines

def lootGoldenLines : List String :=
  withIds 0 (lootTraces.foldl (fun acc tr => acc ++ runTrace tr) [])

def lootTraceCount : Nat := lootTraces.length

end AzerothSpec.LootTraceGen
