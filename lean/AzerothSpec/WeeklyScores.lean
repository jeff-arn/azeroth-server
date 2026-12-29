import AzerothSpec.HonorCore
import AzerothSpec.RankBands
import AzerothSpec.HonorGain

/-
Weekly scores — Lean 4 model (JEF-331, slice 2).

Family (JEF-418 verdict): the set-oriented weekly maintenance
math — weekly-score aggregation (P-HON-16), standing lists
(P-HON-17), breakpoints and the FX/FY interpolation scaffold
(P-HON-18), RP earning (P-HON-19), RP decay (P-HON-20), and
the distribute/flush arithmetic (P-HON-22). SQL text, file
output (EXC-HON-12 HCR float formatting), and the
marker/boot scheduling (P-HON-23) stay out; rows and character
facts arrive as extraction inputs (Combat layering).

Pins: `agent-docs/spec-mapping.md` (P-HON-16..22). VMaNGOS C++ is
Tier 1 truth; definitions model the RUST behavior
branch-for-branch and divergences stay named exceptions.

Rust sources: `vmangos-rs/crates/mangos-db/src/honor.rs`
(whole maintenance), `vmangos-rs/crates/mangos-entities/src/honor.rs`
(kinds).
C++ oracle: `vmangos/src/game/HonorMgr.cpp` (maintenancer),
`vmangos/src/game/World.cpp` (min-kills default),
`vmangos/src/game/HonorMgr.h`.

Idealizations: the `HonorCore` header applies. The weekly
score map is a `List` in character-input order: C++ iterates
an `unordered_map` and Rust a `HashMap` when building standing
lists, so neither side's pre-sort order is observable — every
order-sensitive output below (standing numbers under CP ties)
is a function of the input order given here, exactly the
EXC-HON-8 surface.
-/

namespace AzerothSpec.WeeklyScores

open AzerothSpec.HonorCore
open AzerothSpec.RankBands
open AzerothSpec.HonorGain

/-- A `character_honor_cp` row as the weekly load reads it:
the core fields plus the owning character (db/honor.rs:331-346;
HonorMgr.cpp:68-86). -/
structure WeeklyCpRow where
  /-- Owning character GUID (low part). -/
  guid : Nat
  /-- `type`: 1 honorable, 2 dishonorable, else other CP. -/
  kind : Nat
  /-- `cp` contribution points. -/
  cp : Rat
  /-- `date` game day. -/
  date : Nat
deriving DecidableEq

/-- A `characters` row as the weekly load and flush read it
(db/honor.rs:347-365, :478-501; HonorMgr.cpp:94-104,
:229-245). -/
structure CharacterRow where
  guid : Nat
  level : Nat
  account : Nat
  race : Nat
  /-- `honor_rank_points` before the recompute. -/
  rankPoints : Rat
  /-- `honor_highest_rank` byte. -/
  highestRank : Nat
deriving DecidableEq

/-- One weekly score (Rust `WeeklyScore`, db/honor.rs:123-135;
C++ `WeeklyScore`, HonorMgr.h:30-44 — plus the Rust-only
`race` column the team resolution reads). `newRp`, `earning`,
and `standing` start at 0 and are filled by distribution. -/
structure WeeklyScore where
  guid : Nat
  level : Nat
  account : Nat
  race : Nat
  hk : Nat
  dk : Nat
  cp : Rat
  oldRp : Rat
  newRp : Rat
  earning : Rat
  standing : Nat
  highestRank : Nat
deriving DecidableEq

/-- One standing-list entry (db/honor.rs:139-142; C++
`HonorStanding`, HonorMgr.h:17-26 — its `operator<` orders
by descending CP). -/
structure Standing where
  guid : Nat
  cp : Rat
deriving DecidableEq

/-- In-window CP aggregation for one character: HK count
(kind 1), DK count (kind 2), CP sum over every kind except
dishonorable (see `weeklyScores`), and whether any in-window
row exists. -/
def weeklyAggregate (rows : List WeeklyCpRow) (guid weekBegin weekEnd :
    Nat) : Nat × Nat × Rat × Bool :=
  rows.foldl (fun acc r =>
    if r.guid == guid && weekBegin ≤ r.date && r.date ≤ weekEnd then
      ( if r.kind == honorTypeHonorable then acc.1 + 1 else acc.1
      , if r.kind == honorTypeDishonorable then acc.2.1 + 1 else acc.2.1
      , if r.kind != honorTypeDishonorable then acc.2.2.1 + r.cp
        else acc.2.2.1
      , true )
    else acc) (0, 0, 0, false)

/-- P-HON-16 weekly scores (db/honor.rs:331-365) — C++
`LoadWeeklyScores` (HonorMgr.cpp:61-107). The 4-arm UNION
(honorable / dishonorable / other / rank-points-positive
characters) joined to `characters` becomes, per character: HK
= in-window honorable count, DK = in-window dishonorable
count, CP = in-window CP summed over the honorable and other
arms (the dishonorable arm contributes a literal 0 CP — hence
the kind-≠-dishonorable sum in `weeklyAggregate`). A character
is present iff it has any in-window CP row or positive rank
points; CP rows whose owner is not a character drop out in
the join. The Rust query additionally selects `race` for the
team resolution where C++ resolves team by GUID later — same
rows. Output order is character-input order (file header).
`weekEnd` is `weekBegin + 6` at every call site
(HonorMgr.h:77) and is passed explicitly to keep this a pure
fold. -/
def weeklyScores (chars : List CharacterRow) (rows : List WeeklyCpRow)
    (weekBegin weekEnd : Nat) : List WeeklyScore :=
  chars.filterMap fun c =>
    let (hk, dk, cp, anyRow) := weeklyAggregate rows c.guid weekBegin weekEnd
    if anyRow || c.rankPoints > (0 : Rat) then
      some
        { guid := c.guid
          level := c.level
          account := c.account
          race := c.race
          hk := hk
          dk := dk
          cp := cp
          oldRp := c.rankPoints
          newRp := 0
          earning := 0
          standing := 0
          highestRank := c.highestRank }
    else none

/-- P-HON-17 minimum HK default (db/honor.rs:368-372; C++
World.cpp:622-631 + HonorMgr.h:131-132): an unset (0) config
means 15 from patch 1.10 on, else 25; a set config wins. -/
def effectiveMinHonorKills (cfgMinHonorKills wowPatch : Nat) : Nat :=
  if cfgMinHonorKills == 0 then
    if wowPatch ≥ wowPatch110 then 15 else 25
  else cfgMinHonorKills

/-- EXC-HON-19 (unknown-race team): Rust team resolution is a
hardcoded vanilla race split — Alliance races 1/3/4/7, every
other race Horde (db/honor.rs:155-157), modeled here. C++
resolves through the ChrRaces DBC `TeamID`
(Player.cpp:6300-6316), where an unknown race errors toward
ALLIANCE while Rust sends it Horde; corrupt-data only
(U-HON-3: DBC bytes unread). -/
def raceIsAlliance (race : Nat) : Bool :=
  race == 1 || race == 3 || race == 4 || race == 7

/-- Stable descending insert by CP (Threat `insertDescending`
shape): an equal-CP newcomer lands AFTER the equals already
present, which is what makes the fold below a stable sort. -/
def insertStandingDesc (x : Standing) : List Standing → List Standing
  | [] => [x]
  | y :: ys =>
      if y.cp < x.cp then x :: y :: ys
      else y :: insertStandingDesc x ys

/-- EXC-HON-8 (standing ties): standing order is CP-descending
— Rust stable `sort_by` (db/honor.rs:389-393), modeled here,
vs C++ unstable `std::sort` under the descending `operator<`
(HonorMgr.cpp:135-136, HonorMgr.h:25). Equal-CP standing
NUMBERS can therefore differ; RP earning cannot (it reads CP
only). Both sides also feed the sort from hash-map iteration,
so the input order here is itself an extraction input (file
header). -/
def sortStandingsDesc (list : List Standing) : List Standing :=
  list.foldl (fun acc s => insertStandingDesc s acc) []

/-- P-HON-17 standing lists (db/honor.rs:373-393) — C++
`LoadStandingLists` (HonorMgr.cpp:109-139): below the HK
minimum or account 0 → inactive; else Alliance/Horde by race
(EXC-HON-19). Alliance and Horde come out CP-descending
(EXC-HON-8); inactive keeps input order. C++ resolves team by
player GUID where Rust pre-splits by the selected race — same
partition under EXC-HON-19. Returns (alliance, horde,
inactive). -/
def loadStandingLists (scores : List WeeklyScore) (minHk : Nat) :
    List Standing × List Standing × List Standing :=
  let parts := scores.foldl (fun acc s =>
    let standing : Standing := ⟨s.guid, s.cp⟩
    if s.hk < minHk || s.account == 0 then
      (acc.1, acc.2.1, acc.2.2 ++ [standing])
    else if raceIsAlliance s.race then
      (acc.1 ++ [standing], acc.2.1, acc.2.2)
    else
      (acc.1, acc.2.1 ++ [standing], acc.2.2))
    ([], [], [])
  (sortStandingsDesc parts.1, sortStandingsDesc parts.2.1, parts.2.2)

/-- The interpolation scaffold (Rust `HonorScores`,
db/honor.rs:146-150; C++ `HonorScores`, HonorMgr.h:10-15):
`fx`/`fy` carry 15 points (indices 0..14), `brk` the 14
floored breakpoint positions (indices 0..13) as integer-valued
`Rat`s. -/
structure HonorScores where
  fx : List Rat
  fy : List Rat
  brk : List Rat
deriving DecidableEq

/-- 0-based `Rat`-list read with the 0 default every consumer
here uses for a missing slot. Calculator-produced scaffolds
always have the full 15/15/14 entries. -/
def ratAt (l : List Rat) (n : Nat) : Rat :=
  (l.drop n).head?.getD 0

/-- P-HON-18 breakpoint fractions in index order 0..13
(db/honor.rs:171-181; C++ HonorMgr.cpp:410-444 assigns them
13-down-to-0 to the same array). Pre-1.12 table below patch
`WOW_PATCH_112`, post-1.12 from it on. Exact decimals. -/
def brkFractions (wowPatch : Nat) : List Rat :=
  if wowPatch < wowPatch112 then
    [1, 429/500, 143/200, 587/1000, 477/1000, 377/1000, 287/1000,
     207/1000, 137/1000, 77/1000, 37/1000, 17/1000, 7/1000, 1/500]
  else
    [1, 169/200, 697/1000, 283/500, 109/250, 327/1000, 57/250,
     159/1000, 1/10, 3/50, 7/200, 1/50, 1/125, 3/1000]

/-- P-HON-18 FY table (db/honor.rs:191-196;
HonorMgr.cpp:451-461): 0, 400, then `(i - 1) * 1000` for
indices 2..13, then 13000. -/
def fyTable : List Rat :=
  [0, 400, 1000, 2000, 3000, 4000, 5000, 6000, 7000, 8000, 9000,
   10000, 11000, 12000, 13000]

/-- CP at a 1-based standing position
(`standing_cp_by_position`, db/honor.rs:160-165; C++
`GetStandingCPByPosition`, HonorMgr.cpp:34-45): position 0
and past-the-end both give 0. The list is the sorted standing
list. -/
def standingCpByPosition (list : List Standing) (position : Nat) : Rat :=
  if position == 0 then 0
  else ((list.drop (position - 1)).head?.map Standing.cp).getD 0

/-- One FX middle step (indices 1..13): state is the reversed
FX prefix built so far (head = previous FX), plus the `top`
fill flag. -/
def fxStep (list : List Standing) (brk : List Rat) (firstCp : Rat) :
    (List Rat × Bool) → Nat → (List Rat × Bool)
  | (accRev, top), k =>
    let pos := truncRatToNat (ratAt brk (k + 1))
    let t1 := standingCpByPosition list pos
    let honor : Rat :=
      if t1 ≠ 0 then
        let t2 := standingCpByPosition list (pos + 1)
        if t2 ≠ 0 then t1 + t2 else t1
      else 0
    let fxI : Rat := if honor == 0 then 0 else honor / 2
    if !top && honor == 0 then
      let prev := accRev.head?.getD 0
      ((if prev == 0 then 0 else firstCp) :: accRev, true)
    else
      (fxI :: accRev, top)

/-- P-HON-18 score generation (`generate_scores`,
db/honor.rs:169-226) — C++ `GenerateScores`
(HonorMgr.cpp:403-501). Breakpoints scale by the pool (config
value, or the list length when unset) and floor at
`floor(frac * pool + 0.5)`. FX[0] = 0; FX[1..13] average the
CP at each breakpoint position and the next (a missing second
value halves the first alone — the `honor / 2` runs either
way); the first breakpoint with no CP at all fills from the
top scorer once (`top`), unless the previous FX is also 0;
FX[14] is the top CP when no fill happened, else 0. C++ reads
`standingList.begin()->cp` for the fill, which is undefined
on an empty list — unreachable there and in Rust
(`DistributeRankPoints` early-returns on empty), and 0 here.
The `as u32` on the floored breakpoint is `truncRatToNat` on
a non-negative integer value. -/
def generateScores (list : List Standing) (wowPatch poolSizeCfg : Nat) :
    HonorScores :=
  let pool : Rat :=
    if poolSizeCfg == 0 then (list.length : Rat) else (poolSizeCfg : Rat)
  let brk := (brkFractions wowPatch).map fun g => floorRat (g * pool + 1 / 2)
  let firstCp := (list.head?.map Standing.cp).getD 0
  let (midRev, top) :=
    (List.range 13).foldl (fxStep list brk firstCp) ([0], false)
  { fx := midRev.reverse ++ [if top then 0 else firstCp]
    fy := fyTable
    brk := brk }

/-- The earning scan index: advance while `i < 14`, the
breakpoint is positive, and `FX[i] ≤ cp` (db/honor.rs:231-233;
HonorMgr.cpp:507-508). Fifteen fold steps cover the fourteen
possible advances; once the guard fails the index stays. -/
def earningIndex (sc : HonorScores) (cp : Rat) : Nat :=
  (List.range 15).foldl (fun i _ =>
    if i < 14 && ratAt sc.brk i > 0 && ratAt sc.fx i ≤ cp
    then i + 1 else i) 0

/-- P-HON-19 RP earning (`calculate_rp_earning`,
db/honor.rs:229-239) — C++ `CalculateRpEarning`
(HonorMgr.cpp:503-516): linear interpolation between the
FX/FY points bounding `cp`, else the FY at the scan stop. The
interpolation guard `FX[i] > cp ≥ FX[i-1]` keeps the divisor
positive. EXC-HON-4: at `i = 0` the C++ guard reads
`FX[i - 1]` with `uint8` wraparound (out of bounds when
`cp < 0`); Rust guards `i > 0` first (db/honor.rs:234),
modeled here — Rust safer, unreachable at `cp ≥ 0` where
FX[0] = 0 always advances or the FY[0] arm agrees. -/
def rpEarning (cp : Rat) (sc : HonorScores) : Rat :=
  let i := earningIndex sc cp
  if i > 0 && ratAt sc.fx i > cp && cp ≥ ratAt sc.fx (i - 1) then
    (ratAt sc.fy i - ratAt sc.fy (i - 1)) * (cp - ratAt sc.fx (i - 1)) /
      (ratAt sc.fx i - ratAt sc.fx (i - 1)) + ratAt sc.fy (i - 1)
  else ratAt sc.fy i

/-- P-HON-20 RP decay (`calculate_rp_decay`,
db/honor.rs:242-252) — C++ `CalculateRpDecay`
(HonorMgr.cpp:518-532): decay is `floor(mult * rp + 0.5)`;
the delta against earning halves when negative and floors at
-2500. The multiplier is the `RpDecay` config (default 0.2,
World.cpp:633), threaded as an argument as in Rust. No lower
bound on the result — RP can go negative. -/
def rpDecay (rpEarning rp decayMultiplier : Rat) : Rat :=
  let decay := floorRat (decayMultiplier * rp + 1 / 2)
  let delta₀ := rpEarning - decay
  let delta₁ := if delta₀ < 0 then delta₀ / 2 else delta₀
  let delta := if delta₁ < -2500 then -2500 else delta₁
  rp + delta

/-- Update the first score with `guid`, if present (the map
lookup both distribution loops perform, db/honor.rs:403,
:416; HonorMgr.cpp:153-155, :179-181). -/
def updateScoreByGuid (scores : List WeeklyScore) (guid : Nat)
    (f : WeeklyScore → WeeklyScore) : List WeeklyScore :=
  match scores with
  | [] => []
  | s :: rest =>
      if s.guid == guid then f s :: rest
      else s :: updateScoreByGuid rest guid f

/-- Whether a score with `guid` exists. -/
def hasScore (scores : List WeeklyScore) (guid : Nat) : Bool :=
  scores.any fun s => s.guid == guid

/-- P-HON-22 distribution over one team's standing list
(db/honor.rs:396-412) — C++ `DistributeRankPoints`
(HonorMgr.cpp:141-173): per standing in list order, earning
from the score CP, new RP from decay against the old RP
capped by level (P-HON-21), standing number from a 1-based
counter. A standing with no score row is skipped WITHOUT
advancing the counter (both sides `continue` before the
increment; unreachable when the lists are built from the same
scores). An empty list is the identity (both sides
early-return). Run per team with that team's `generateScores`
output. -/
def distributeRankPoints (scores : List WeeklyScore)
    (list : List Standing) (sc : HonorScores) (decayMultiplier : Rat) :
    List WeeklyScore :=
  (list.foldl (fun acc st =>
    let (scores, position) := acc
    if hasScore scores st.guid then
      (updateScoreByGuid scores st.guid fun s =>
        let earning := rpEarning s.cp sc
        { s with
          earning := earning
          newRp := min (rpDecay earning s.oldRp decayMultiplier)
            (maximumRpAtLevel s.level)
          standing := position }
      , position + 1)
    else acc) (scores, 1)).1

/-- P-HON-20/22 inactive decay (db/honor.rs:415-419) — C++
`InactiveDecayRankPoints` (HonorMgr.cpp:175-187): decay at
zero earning, wrapped in `finite` (the identity on `Rat`) —
the ONLY distribution arm either side finite-wraps before
the flush writes. Missing score rows are skipped. -/
def inactiveDecay (scores : List WeeklyScore) (inactive : List Standing)
    (decayMultiplier : Rat) : List WeeklyScore :=
  inactive.foldl (fun scores st =>
    updateScoreByGuid scores st.guid fun s =>
      { s with
        newRp := finiteRat (rpDecay 0 s.oldRp decayMultiplier) }) scores

/-- One character's flush column values (db/honor.rs:485-501;
HonorMgr.cpp:242-244). Stored HK/DK accumulate in SQL
(`stored = stored + hk`); the adds are carried here so the
stored-column update stays a pure sum. RP/CP values pass
`round1` (EXC-HON-5) and the finite wrap. -/
structure FlushUpdate where
  guid : Nat
  highestRank : Nat
  rankPoints : Rat
  standing : Nat
  lastWeekHk : Nat
  storedHkAdd : Nat
  storedDkAdd : Nat
  lastWeekCp : Rat
deriving DecidableEq

/-- P-HON-22 flush row: highest rank rises only on a strictly
greater positive visual — Rust compares `calculateRankDb` /
`visualOfRank` (db/honor.rs:479-484), C++ the full
`CalculateRank` infos (HonorMgr.cpp:233-240); the two
calculators agree (theorem-slice obligation), and the DB-side
shapes are used here as the Rust flush writes them. -/
def flushUpdateFor (s : WeeklyScore) : FlushUpdate :=
  let (curRank, curVisual) := calculateRankDb s.newRp
  { guid := s.guid
    highestRank :=
      if curVisual > 0 && curVisual > visualOfRank s.highestRank
      then curRank else s.highestRank
    rankPoints := round1 (finiteRat s.newRp)
    standing := s.standing
    lastWeekHk := s.hk
    storedHkAdd := s.hk
    storedDkAdd := s.dk
    lastWeekCp := round1 (finiteRat s.cp) }

/-- A city-protector candidate row as the selection query
reads it: (guid, race, honor standing) from `characters`
(db/honor.rs:453-458; HonorMgr.cpp:199). -/
structure CityCandidate where
  guid : Nat
  race : Nat
  standing : Nat
deriving DecidableEq

/-- City protector for one race: the smallest positive
standing (`ORDER BY honor_standing ASC LIMIT 1`). Tied
standings resolve in input order here; the SQL leaves the tie
order to the engine on both sides. -/
def cityProtectorForRace (race : Nat) (cands : List CityCandidate) :
    Option Nat :=
  (cands.foldl (fun best c =>
    if c.race == race && c.standing > 0 then
      match best with
      | none => some c
      | some b => if c.standing < b.standing then some c else best
    else best) none).map CityCandidate.guid

/-- P-HON-22 city protectors (db/honor.rs:447-471) — C++
`SetCityRanks` (HonorMgr.cpp:189-222): one GUID per vanilla
race 1..8 with a positive standing, read BEFORE the flush
overwrites standings (the city-before-flush order,
HonorMgr.cpp:269-276; the flag-bit writes themselves are SQL
and stay out, as does the `city_protector` config gate around
the call). -/
def cityProtectorGuids (cands : List CityCandidate) : List Nat :=
  ((List.range 8).map fun k => cityProtectorForRace (k + 1) cands).filterMap
    id

/-- P-HON-22 CP retention after the flush delete
(db/honor.rs:503-506) — `DELETE FROM character_honor_cp
WHERE date < weekEnd` (HonorMgr.cpp:247-248): rows dated at
or after `weekEnd` survive — the weekend day itself is kept
for the honor tab's Yesterday group. The global standing
reset ahead of the per-character flush writes
(db/honor.rs:474-477; HonorMgr.cpp:227) is a characters-table
-write and stays out with the rest of the SQL. -/
def retainedCpRows (rows : List WeeklyCpRow) (weekEnd : Nat) :
    List WeeklyCpRow :=
  rows.filter fun r => r.date ≥ weekEnd

end AzerothSpec.WeeklyScores
