/-
Golden-vector generator over the honor model (JEF-331, slice JEF-421).

`lake exe oracle honor` prints one JSON object per line (JSONL) to stdout.
Each line pins one honor-formula input to the model's output:

  {"id":0,"side":"map","fn":"dk_points","in":{"level":30},"lean":{"num":"19","den":"1"}}

Schema notes (the Rust DRTs parse exactly this shape; keep them in sync):

* `"side"` routes the vector: `"map"` lines are diffed by
  `vmangos-rs/crates/mangos-map/tests/honor_lean_oracle.rs` (integration
  test over the public map/entity fns), `"db"` lines by
  `vmangos-rs/crates/mangos-db/src/honor_oracle_tests.rs` (in-crate
  test over the private weekly fns). Each test skips the other side's
  lines and asserts its own count (the threat `side` precedent).
* Map-side `"fn"`: `honor_gain`, `rank_arg`, `dk_points`, `rank_calc`.
* DB-side `"fn"`: `rank_calc_db`, `visual_of_rank`, `max_rp`,
  `rp_decay`, `round1`, `race_team`, `game_day`, `yesterday`,
  `gen_scores`, `rp_earning`.
* `Nat` outputs use `{"u32": N}` with a JSON number; signed `Int`
  outputs are raw JSON ints (`"visual"`); `Rat` outputs use
  `{"num": "I", "den": "D"}` with DECIMAL STRINGS.
* Every inexact `f32` INPUT is an object `{"bits": N, "num": "I",
  "den": "D", "label": "..."}` (the `Gen.jFloat` shape): `bits` is the
  IEEE-754 binary32 pattern, `num`/`den` the exact value of those bits
  (cross-checked by the test), `label` the canonical decimal (re-parsed
  by the test, so a wrong constant fails loudly).
* Integer-valued float inputs (RP points, CP values, decay earning/RP)
  travel as RAW JSON INTEGERS (the combat precedent): every value used
  is below 2^24, hence exactly representable, and the test asserts the
  `as f32` conversion round-trips before running.
* `rank_factor` (the `exp` oracle input, see below) is an f64 object
  `{"bits": N, "num": "I", "den": "D", "label": "..."}` with binary64
  bits; the test reconstructs the exact value and pins the factor
  against its own `exp` call within libm wobble (1e-15 relative).
* Standing lists and scaffolds use JSON arrays of the above shapes.
* No other JSON shapes appear: objects, arrays, strings, integers, and
  booleans only. Strings need no escaping.

The `exp` oracle input (HonorGain file header): the Lean gain takes the
evaluated `exp (rankExpArg vrank)` as an explicit `Rat` argument. Each
`honor_gain` line carries the victim rank (as `vrank`), the exact
exponent argument (`rank_arg`, verified by exact integer arithmetic in
the test), and the evaluated factor as f64 bits (literals below,
computed with Rust `f64::exp` on aarch64; the test re-verifies within
1e-15 so a typo'd literal fails loudly while cross-platform libm wobble
passes). No property of `exp` itself is used by the model.

Excluded by predicate (Rust-unrepresentable, the UNDERFLOW-1 precedent):

* HON-EXP-1: negative visual ranks in `honor_gain`. The `i8`-to-`u32`
  wrap makes the exponent argument ~2.29e8, so Rust's `exp` overflows to
  +inf (and to NaN when the same-victim factor is 0, via `0 * inf`).
  The model takes finite `Rat` factors only, so no single golden can pin
  the arm. The wrap itself IS pinned by `rank_arg` vectors (exact
  integer arithmetic, no `exp` call).
* ROUND1-KNIFE: one-decimal inputs whose `v * 10` sits within `f32`
  noise of a rounding boundary from the other side than the exact value
  (screened example: `123.45f32` — Rust rounds the rounded product to
  123.5, the model rounds the exact product to 123.4; verified with
  `rustc`, not just emulation). Vectors use integers, exact halves, and
  screened decimals only.
* Visual-rank bytes ≥ 132 (foreign DB data): Rust's `(rank - 4) as i8`
  wraps while the model stays mathematical (RankBands header scope
  note). `visual_of_rank` vectors cover 0..19 (the calculator range +1).

Branch intent: the enumerations below hit every feasible branch of the
pure honor fns — gray-kill cutoffs (±1 around each gray boundary),
killer-level coefficient bands, diminishing chains 0..11 under both
step counts (4/10) and both patch gates, exp-factor patch arms, DK
level bands with the level-60 cap crossing, rank crossings at
2000/5000-steps/60000 on both signs plus the modeled -15000 reset,
decay delta boundaries (0, halving, minus-2500 floor), breakpoint tables
pre/post-1.12 with pool shapes covering the top-fill arm, earning
scan stops and interpolation incl. exact-FX hits and the negative-CP
guard arm, max-RP level bands, and day-math boundaries; the 200-player
fixture covers the no-top-fill arm (`FX[14] = top CP`). The Rust tests
own the audited branch inventories with source line pins.

Stateful/out-of-vector scope (honest NOT-diffed, named in
`agent-docs/spec-mapping.md`, never smoothed): the `honorableKillPoints`
wrapper presence arms (need a live Map), `totalKillsToday`/`honorAdd`/
`honorTotals`/`honorUpdate` (need Player state), `pvpCredit` field bytes
(need a live Map + packet decode), and the weekly SQL/HashMap loops
(load scores, standing lists, distribute/flush/city — inline code and
SQL around the pinned building blocks).
-/

import AzerothSpec.HonorCore
import AzerothSpec.RankBands
import AzerothSpec.HonorGain
import AzerothSpec.WeeklyScores
import AzerothSpec.Gen

namespace AzerothSpec.HonorGen

open AzerothSpec.HonorCore
open AzerothSpec.RankBands
open AzerothSpec.HonorGain
open AzerothSpec.WeeklyScores
open AzerothSpec.Gen
open AzerothSpec.Xp

/-! ## Exact f64 input values (the `exp` oracle factor) -/

/-- Exact value of an IEEE-754 binary64 pattern as a `Rat`.
Total: exponent 2047 (inf/NaN) maps to 0, but no golden vector uses
non-finite bits — the Rust test rejects such vectors outright. -/
def f64ToRat (bits : Nat) : Rat :=
  let s : Nat := bits / 2 ^ 63 % 2
  let e : Nat := bits / 2 ^ 52 % 2048
  let f : Nat := bits % 2 ^ 52
  if e == 2047 then 0
  else
    let mant : Rat :=
      if e == 0 then (f : Rat) else (((2 ^ 52 + f : Nat)) : Rat)
    let shift : Int := if e == 0 then -1074 else (e : Int) - 1075
    let mag : Rat :=
      if shift < 0 then mant / (((2 ^ shift.natAbs : Nat)) : Rat)
      else mant * (((2 ^ shift.toNat : Nat)) : Rat)
    if s == 1 then -mag else mag

/-- A named f64 input: its bits plus the human label. -/
structure F64Input where
  bits : Nat
  label : String

/-- Evaluated `exp (0.05331 * vrank)` factors, one per victim visual
rank used by `honor_gain` vectors. Bits computed with Rust
`f64::exp` (`(0.05331f64 * vrank as f64).exp().to_bits()`, aarch64);
the Rust test re-verifies each within 1e-15 relative, so a typo'd
literal fails loudly while cross-platform libm wobble passes. -/
def fxRank0 : F64Input := ⟨4607182418800017408, "exp(0.05331*0)"⟩
def fxRank1 : F64Input := ⟨4607429020463671477, "exp(0.05331*1)"⟩
def fxRank5 : F64Input := ⟨4608558056188053462, "exp(0.05331*5)"⟩
def fxRank10 : F64Input := ⟨4610353885951064809, "exp(0.05331*10)"⟩
def fxRank14 : F64Input := ⟨4611932063492406744, "exp(0.05331*14)"⟩
def fxRank127 : F64Input := ⟨4650878192546529809, "exp(0.05331*127)"⟩

/-- Victim-rank/factor pairs: the gain enumeration draws from this
table so a factor can never mismatch its rank. -/
def vrankFactors : List (Int × F64Input) :=
  [(0, fxRank0), (1, fxRank1), (5, fxRank5), (10, fxRank10),
    (14, fxRank14), (127, fxRank127)]

/-! ## JSON helpers (arrays + f64 over `Gen`) -/

def jArr (xs : List String) : String :=
  "[" ++ joinWith "," xs ++ "]"

/-- An f64 input as JSON: bits plus the exact `num`/`den` of
`f64ToRat bits` (cross-checked by the test) plus the label. -/
def jF64 (x : F64Input) : String :=
  let q := f64ToRat x.bits
  jObj [("bits", toString x.bits), ("num", jStr (toString q.num)),
    ("den", jStr (toString q.den)), ("label", jStr x.label)]

/-- A `Rat` list as a JSON array of `{"num","den"}` objects. -/
def jRatList (qs : List Rat) : String :=
  jArr (qs.map jRat)

/-- A CP standing list as a JSON array of integer CPs (guids are
1-based positions, reconstructed identically on both sides). -/
def jCpList (cps : List Nat) : String :=
  jArr (cps.map toString)

/-- Model standings for a CP list: 1-based guids in list order. -/
def standingsOfAux : Nat → List Nat → List Standing
  | _, [] => []
  | i, cp :: rest => ⟨i, (cp : Rat)⟩ :: standingsOfAux (i + 1) rest

def standingsOf (cps : List Nat) : List Standing :=
  standingsOfAux 1 cps

/-! ## Inexact f32 inputs (honest bits; labels re-parsed by the tests) -/

def h0_0 : F32Input := ⟨0, "0.0"⟩
def h1_0 : F32Input := ⟨1065353216, "1.0"⟩
def hneg1_0 : F32Input := ⟨3212836864, "-1.0"⟩
def h2_5 : F32Input := ⟨1075838976, "2.5"⟩
def hneg2_5 : F32Input := ⟨3223322624, "-2.5"⟩
def h0_05 : F32Input := ⟨1028443341, "0.05"⟩
def h0_15 : F32Input := ⟨1041865114, "0.15"⟩
def hneg0_05 : F32Input := ⟨3175926989, "-0.05"⟩
def h488 : F32Input := ⟨1140064256, "488.0"⟩
def h65000 : F32Input := ⟨1199433728, "65000.0"⟩
def h100 : F32Input := ⟨1120403456, "100.0"⟩
def hneg100 : F32Input := ⟨3267887104, "-100.0"⟩
def h3_25 : F32Input := ⟨1078984704, "3.25"⟩
def h0_2 : F32Input := ⟨1045220557, "0.2"⟩

/-! ## Map-side vectors -/

/-- One `honor_gain` case: patch gates, levels, the victim rank with
its oracle factor (drawn jointly from `vrankFactors`), the
same-victim today count, and the group divisor. -/
structure GainCase where
  patch : Nat
  accurate : Bool
  killer : Nat
  victim : Nat
  vrank : Int
  factor : F64Input
  kills : Nat
  group : Nat

def gainPayload (c : GainCase) : (String × String × String × String) :=
  let out :=
    honorGainFull c.patch c.accurate c.killer c.victim
      (f64ToRat c.factor.bits) c.kills c.group
  ("map", "honor_gain",
    jObj [("patch", toString c.patch), ("accurate", jBool c.accurate),
      ("killer", toString c.killer), ("victim", toString c.victim),
      ("vrank", toString c.vrank), ("kills", toString c.kills),
      ("group", toString c.group), ("rank_arg", jRat (rankExpArg c.vrank)),
      ("rank_factor", jF64 c.factor)],
    jRat out)

/-- Killer-level coefficient bands (P-HON-1 `levelCoeff` arms), one
axis varied off the live-config base. -/
def gainKiller : List GainCase :=
  [1, 19, 20, 29, 30, 39, 40, 49, 50, 59, 60].map fun k =>
    ⟨10, true, k, 60, 5, fxRank5, 0, 1⟩

/-- Gray-kill cutoffs: victim at gray-1/gray/gray+1 for three killer
levels (gray and below earn 0 via XP-3, gray+1 earns). Gray levels come
from the shared `Xp.grayLevel` both implementations call. -/
def gainGray : List GainCase :=
  [1, 10, 60].flatMap fun k =>
    let g := grayLevel k
    let vs := if g == 0 then [g, g + 1] else [g - 1, g, g + 1]
    vs.map fun v => ⟨10, true, k, v, 5, fxRank5, 0, 1⟩

/-- Above-level victims: the +4 diff cap arms (`victim - killer`
0..4+). -/
def gainAbove : List GainCase :=
  [60, 61, 64, 65, 70].map fun v =>
    ⟨10, true, 60, v, 5, fxRank5, 0, 1⟩

/-- Diminishing same-victim chains: full 0..11 chains under the live
10-step rule, the pre-1.12 4-step rule, and the inaccurate-rewards
10-step rule. -/
def gainChains : List GainCase :=
  (List.range 12).map (fun k => ⟨10, true, 60, 60, 5, fxRank5, k, 1⟩)
    ++ [0, 3, 4, 5].map (fun k => ⟨9, true, 60, 60, 5, fxRank5, k, 1⟩)
    ++ [0, 9, 10, 11].map (fun k => ⟨10, false, 60, 60, 5, fxRank5, k, 1⟩)

/-- Group divisor arms: 0 (`max(1)`, EXC-HON-3 model side), 1, and
several. -/
def gainGroup : List GainCase :=
  [0, 1, 2, 5].map fun g =>
    ⟨10, true, 60, 60, 5, fxRank5, 0, g⟩

/-- Victim-rank sweep: every rank with a pinned oracle factor (0, 1,
5, 10, 14, and wide-positive 127). Negative ranks are HON-EXP-1
(excluded from gains; pinned by `rank_arg` vectors instead). -/
def gainRanks : List GainCase :=
  vrankFactors.map fun (v, f) => ⟨10, true, 60, 60, v, f, 0, 1⟩

/-- Patch/accuracy gate matrix: live, pre-1.12, pre-1.8
(`expFactor` 157.4 arm), the 1.8 boundary, and both inaccurate
combos. -/
def gainPatches : List GainCase :=
  [(10, true), (9, true), (5, true), (6, true), (10, false),
    (5, false)].map fun (p, a) => ⟨p, a, 60, 60, 5, fxRank5, 0, 1⟩

def gainPayloads : List (String × String × String × String) :=
  (gainKiller ++ gainGray ++ gainAbove ++ gainChains ++ gainGroup
    ++ gainRanks ++ gainPatches).map gainPayload

/-- `rank_arg` vectors: the exact exponent argument `rankExpArg`
(incl. the negative-rank `u32` wrap HON-EXP-1 keeps out of gains).
Verified by exact integer arithmetic in the test (no `exp` call). -/
def argPayloads : List (String × String × String × String) :=
  ([-128, -4, -1, 0, 1, 5, 10, 14, 127] : List Int).map fun v =>
    ("map", "rank_arg", jObj [("vrank", toString v)],
      jRat (rankExpArg v))

/-- `dk_points` vectors: every DK level band with ±1 boundaries, the
level-60 cap crossing (59/60/61), and the `u8` edges. -/
def dkLevels : List Nat :=
  [0, 1, 29, 30, 31, 34, 35, 36, 37, 40, 41, 42, 43, 49, 50, 51, 52,
    59, 60, 61, 100, 255]

def dkPayloads : List (String × String × String × String) :=
  dkLevels.map fun l =>
    ("map", "dk_points", jObj [("level", toString l)],
      jRat (dishonorableKillPoints l))

/-- Rank-point sweep shared by both rank calculators: 0, ±1, the 2000
crossing, 5000-step boundaries, the 60000 top crossing, above-cap, and
the modeled -15000 reset with its ±1 witnesses. All values are
f32-exact integers traveling raw (test asserts exact conversion). -/
def rankPoints : List Int :=
  [0, 1, 100, 1999, 2000, 2001, 5000, 6999, 7000, 7001, 10000, 15000,
    59999, 60000, 60001, 65000, 70000, -1, -100, -1999, -2000, -2001,
    -5999, -6000, -6001, -14999, -15000, -15001, -15002, -65000]

/-- `rank_calc` vectors (entities `HonorRankInfo::calculate`): rank,
visual, exact RP band, and sign side. -/
def rankPayloads : List (String × String × String × String) :=
  rankPoints.map fun rp =>
    let info := calculateRank (Int.cast rp)
    ("map", "rank_calc", jObj [("rp", toString rp)],
      jObj [("rank", toString info.rank),
        ("visual", toString info.visualRank),
        ("max_rp", jRat info.maxRp), ("min_rp", jRat info.minRp),
        ("positive", jBool info.positive)])

/-! ## DB-side vectors -/

/-- `rank_calc_db` vectors (DB lockstep duplicate): same sweep as
`rank_calc`, rank + visual only. -/
def rankDbPayloads : List (String × String × String × String) :=
  rankPoints.map fun rp =>
    let (rank, visual) := calculateRankDb (Int.cast rp)
    ("db", "rank_calc_db", jObj [("rp", toString rp)],
      jObj [("rank", toString rank), ("visual", toString visual)])

/-- `visual_of_rank` vectors: every calculator rank byte plus the
first foreign byte (bytes ≥ 132 wrap in Rust and are out of scope —
see the file header). -/
def visualPayloads : List (String × String × String × String) :=
  (List.range 20).map fun r =>
    ("db", "visual_of_rank", jObj [("rank", toString r)],
      jObj [("visual", toString (visualOfRank r))])

/-- `max_rp` vectors: every RP-cap level band with ±1 boundaries and
the `u8` edges. -/
def maxRpLevels : List Nat :=
  [0, 1, 29, 30, 31, 35, 36, 39, 40, 43, 44, 52, 53, 60, 61, 100, 255]

def maxRpPayloads : List (String × String × String × String) :=
  maxRpLevels.map fun l =>
    ("db", "max_rp", jObj [("level", toString l)],
      jRat (maximumRpAtLevel l))

/-- One `rp_decay` case: earning, current RP (integers, f32-exact),
and the decay multiplier (honest bits — 0.2 is inexact). -/
structure DecayCase where
  earning : Int
  rp : Int
  mult : F32Input

/-- `rp_decay` vectors: the Rust unit-test pins, the zero-delta
boundary (2000/1999 earning at 10000 RP), the -2500 floor arm and its
approach, negative RP, and multiplier 0/0.2/1. -/
def decayCases : List DecayCase :=
  [⟨0, 10000, h0_2⟩, ⟨0, 60000, h0_2⟩, ⟨3000, 10000, h0_2⟩,
    ⟨0, 0, h0_2⟩, ⟨2000, 10000, h0_2⟩, ⟨1999, 10000, h0_2⟩,
    ⟨0, -1000, h0_2⟩, ⟨0, 20000, h0_2⟩, ⟨0, 30000, h0_2⟩,
    ⟨13000, 65000, h0_2⟩, ⟨0, 10000, h0_0⟩, ⟨0, 10000, h1_0⟩,
    ⟨500, 100, h0_2⟩]

def decayPayloads : List (String × String × String × String) :=
  decayCases.map fun c =>
    ("db", "rp_decay",
      jObj [("earning", toString c.earning), ("rp", toString c.rp),
        ("mult", jFloat c.mult)],
      jRat (rpDecay (c.earning : Rat) (c.rp : Rat) (f32ToRat c.mult.bits)))

/-- `round1` vectors: integers, exact halves (ties away from zero on
both signs), screened decimals, and the pinned magnitudes. `123.45`
is ROUND1-KNIFE (excluded — see the file header). -/
def round1Cases : List F32Input :=
  [h0_0, h1_0, hneg1_0, h2_5, hneg2_5, h0_05, h0_15, hneg0_05, h488,
    h65000, h100, hneg100, h3_25]

def round1Payloads : List (String × String × String × String) :=
  round1Cases.map fun v =>
    ("db", "round1", jObj [("v", jFloat v)], jRat (round1 (f32ToRat v.bits)))

/-- `race_team` vectors: every vanilla race plus unknown/corrupt ids
(EXC-HON-19: unknown goes Horde on the modeled side). -/
def racePayloads : List (String × String × String × String) :=
  [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 100, 255].map fun r =>
    ("db", "race_team", jObj [("race", toString r)],
      jObj [("alliance", jBool (raceIsAlliance r))])

/-- One `game_day` case: unix clock plus zone offset (raw integers;
the test checks the non-negative-clock scope). -/
structure DayCase where
  now : Nat
  tz : Int

/-- `game_day` vectors: the theorem day-boundary pins plus a
production-magnitude clock with several offsets. -/
def dayCases : List DayCase :=
  [⟨0, 0⟩, ⟨86399, 0⟩, ⟨86400, 0⟩, ⟨86400, -3600⟩, ⟨90000, -3600⟩,
    ⟨1793000000, 0⟩, ⟨1793000000, 3600⟩, ⟨1793000000, -18000⟩]

def dayPayloads : List (String × String × String × String) :=
  dayCases.map fun c =>
    ("db", "game_day",
      jObj [("now", toString c.now), ("tz", toString c.tz)],
      jObj [("day", toString (gameDay c.now c.tz))])

/-- `yesterday` vectors: the day-0 wraparound, small days, and the
`u32` top edge. -/
def yesterdayPayloads : List (String × String × String × String) :=
  [0, 1, 2, 100, 4294967295].map fun d =>
    ("db", "yesterday", jObj [("day", toString d)],
      jObj [("yesterday", toString (yesterdayOf d))])

/-- Standing-list fixtures (CP-descending, as the sorted-list inputs
arrive): empty, singleton, quartet, the 100-player unit-test shape,
an equal-CP tie list, a short list, and an odd-hundreds average
check. -/
def cpsEmpty : List Nat := []
def cpsSingle : List Nat := [4880]
def cpsFour : List Nat := [10000, 7500, 5000, 2500]
def cps100 : List Nat := (List.range 100).map fun i => (100 - i) * 100
/-- 200-player list (CP 20000..100): the only fixture whose pool keeps
every breakpoint ≥ 1 with CP present, covering the no-top-fill arm
(`FX[14] = top CP`, top earning `FY[14] = 13000`). -/
def cps200 : List Nat := (List.range 200).map fun i => (200 - i) * 100
def cpsTies : List Nat := [5000, 5000, 5000, 3000, 3000, 1000]
def cpsShort : List Nat := [10000, 9000]
def cpsOdd : List Nat := [1000, 300]

/-- One `gen_scores` case: CP list, patch table selector, and the
pool-size config (0 = list length). -/
structure ScoresCase where
  cps : List Nat
  patch : Nat
  pool : Nat

/-- `gen_scores` vectors: pool shapes covering the empty scaffold,
the top-fill arm (short list, oversized pool), pre/post-1.12 tables,
ties, and the 100-player census. -/
def scoresCases : List ScoresCase :=
  [⟨cpsEmpty, 10, 0⟩, ⟨cpsSingle, 10, 0⟩, ⟨cpsFour, 10, 0⟩,
    ⟨cpsFour, 10, 50⟩, ⟨cps100, 10, 0⟩, ⟨cps100, 9, 0⟩,
    ⟨cpsTies, 10, 0⟩, ⟨cpsShort, 10, 0⟩, ⟨cpsOdd, 10, 0⟩,
    ⟨cps100, 10, 200⟩, ⟨cps200, 10, 0⟩]

def scoresPayloads : List (String × String × String × String) :=
  scoresCases.map fun c =>
    let sc := generateScores (standingsOf c.cps) c.patch c.pool
    ("db", "gen_scores",
      jObj [("cps", jCpList c.cps), ("patch", toString c.patch),
        ("pool", toString c.pool)],
      jObj [("fx", jRatList sc.fx), ("fy", jRatList sc.fy),
        ("brk", jRatList sc.brk)])

/-- One `rp_earning` case: standing list + scaffold selectors + the CP
to earn on (integer, f32-exact). -/
structure EarningCase where
  cps : List Nat
  patch : Nat
  pool : Nat
  cp : Int

/-- `rp_earning` vectors: the negative-CP guard arm (EXC-HON-4 model
side), zero, exact-FX hits, interpolation midpoints, the top scorer,
above-top, the empty scaffold, and the pre-1.12 table. -/
def earningCases : List EarningCase :=
  [⟨cps100, 10, 0, -100⟩, ⟨cps100, 10, 0, 0⟩, ⟨cps100, 10, 0, 1550⟩,
    ⟨cps100, 10, 0, 2000⟩, ⟨cps100, 10, 0, 5000⟩,
    ⟨cps100, 10, 0, 9950⟩, ⟨cps100, 10, 0, 10000⟩,
    ⟨cps100, 10, 0, 20000⟩, ⟨cpsFour, 10, 0, 0⟩,
    ⟨cpsFour, 10, 0, 5000⟩, ⟨cpsFour, 10, 0, 10000⟩,
    ⟨cpsEmpty, 10, 0, 0⟩, ⟨cpsEmpty, 10, 0, 5000⟩,
    ⟨cps100, 9, 0, 5000⟩, ⟨cpsTies, 10, 0, 3000⟩,
    ⟨cps200, 10, 0, 20000⟩, ⟨cps200, 10, 0, 10000⟩]

def earningPayloads : List (String × String × String × String) :=
  earningCases.map fun c =>
    let sc := generateScores (standingsOf c.cps) c.patch c.pool
    ("db", "rp_earning",
      jObj [("cps", jCpList c.cps), ("patch", toString c.patch),
        ("pool", toString c.pool), ("cp", toString c.cp)],
      jRat (rpEarning (c.cp : Rat) sc))

/-! ## Assembly -/

def allPayloads : List (String × String × String × String) :=
  gainPayloads ++ argPayloads ++ dkPayloads ++ rankPayloads
    ++ rankDbPayloads ++ visualPayloads ++ maxRpPayloads
    ++ decayPayloads ++ round1Payloads ++ racePayloads ++ dayPayloads
    ++ yesterdayPayloads ++ scoresPayloads ++ earningPayloads

def withIds : Nat → List (String × String × String × String) → List String
  | _, [] => []
  | n, (side, fn, inj, outj) :: rest =>
    jObj [("id", toString n), ("side", jStr side), ("fn", jStr fn),
      ("in", inj), ("lean", outj)] :: withIds (n + 1) rest

/-- The golden JSONL lines, IDs assigned sequentially from 0. -/
def honorGoldenLines : List String := withIds 0 allPayloads

end AzerothSpec.HonorGen
