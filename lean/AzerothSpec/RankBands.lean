import AzerothSpec.HonorCore

/-
Rank bands — Lean 4 model (JEF-331, slice 2).

Family (JEF-418 verdict): the pure rank/RP-band formulas —
rank init/info/calculation (P-HON-5), its DB-side lockstep
duplicate (P-HON-6), and the level RP cap (P-HON-21) — plus the
P-HON-9 `Update` field assembly and the P-HON-7 map-half
composition, which live here because they are where rank info
meets the core CP totals (the core file stays rank-free).

Pins: `agent-docs/spec-mapping.md` (P-HON-5/6/7/9/21). VMaNGOS C++ is
Tier 1 truth; definitions model the RUST behavior
branch-for-branch and divergences stay named exceptions.

Rust sources: `vmangos-rs/crates/mangos-entities/src/honor.rs`
(rank info, update), `vmangos-rs/crates/mangos-db/src/honor.rs`
(duplicate calculator, RP cap),
`vmangos-rs/crates/mangos-map/src/honor.rs` (map-half add).
C++ oracle: `vmangos/src/game/HonorMgr.cpp` / `HonorMgr.h`.

Idealizations: the `HonorCore` header applies. Rank bytes are
`Nat` and visual ranks `Int`; the arithmetic agrees on every
rank the calculators themselves produce (internal 0..18,
visual -4..14). A stored rank byte above that range (foreign
DB data) is out of that scope: the C++ `int8` band variable
(HonorMgr.cpp:909) and the Rust `i32` one
(entities/honor.rs:71-75) disagree there by overflow.
-/

namespace AzerothSpec.RankBands

open AzerothSpec.HonorCore

/-- `NEGATIVE_HONOR_RANK_COUNT` (entities/honor.rs:28;
HonorMgr.h:133). -/
def negativeHonorRankCount : Nat := 4

/-- `POSITIVE_HONOR_RANK_COUNT` (entities/honor.rs:30;
HonorMgr.h:134). -/
def positiveHonorRankCount : Nat := 15

/-- `HONOR_RANK_COUNT` (entities/honor.rs:32;
HonorMgr.h:135). -/
def honorRankCount : Nat := 19

/-- Honor rank info (Rust `HonorRankInfo`,
entities/honor.rs:37-43; C++ `HonorRankInfo`,
HonorMgr.h:118-127): internal rank, visualized rank, RP band,
sign side. RP values are exact `Rat`. -/
structure HonorRankInfo where
  /-- Internal rank, 0..18 by construction. -/
  rank : Nat
  /-- Visualized rank, -4..14 by construction. -/
  visualRank : Int
  /-- RP band top (a magnitude; the sign is `positive`). -/
  maxRp : Rat
  /-- RP band bottom (a magnitude). -/
  minRp : Rat
  /-- Which side of 0 the rank points sit on. -/
  positive : Bool
deriving DecidableEq

/-- P-HON-5 rank init (`HonorRankInfo::init`,
entities/honor.rs:54-62; C++ `InitRankInfo`,
HonorMgr.cpp:867-874): rank 0 with a 0..2000 positive band.
The bare C++ struct default (maxRP 0, HonorMgr.h:120) never
surfaces — every path runs `InitRankInfo` first. -/
def rankInfoInit : HonorRankInfo :=
  ⟨0, 0, 2000, 0, true⟩

/-- P-HON-5 band fill (`calculate_info`,
entities/honor.rs:65-99; C++ `CalculateRankInfo`,
HonorMgr.cpp:905-924): rank 0 re-inits (resetting `positive`
too). Otherwise the band index is `rank - 5` on the positive
side and `rank - 4` on the negative side; the band top is its
magnitude times 5000, the bottom is top − 5000 above 5000 and
2000 at or below it, and rank 5 is overridden to the 0..2000
band after that computation. The visual rank is `rank - 4`
above 4 and `-rank` at or below it. -/
def calculateInfo (rank : Nat) (positive : Bool) : HonorRankInfo :=
  if rank == 0 then rankInfoInit
  else
    let band : Int :=
      if positive then (rank : Int) - negativeHonorRankCount - 1
      else (rank : Int) - negativeHonorRankCount
    let maxRp : Rat := Int.natAbs band * 5000
    let minRp : Rat := if maxRp > 5000 then maxRp - 5000 else 2000
    let (maxRp, minRp) :=
      if rank == 5 then ((2000 : Rat), (0 : Rat)) else (maxRp, minRp)
    { rank := rank
      visualRank :=
        if rank > negativeHonorRankCount
        then (rank : Int) - negativeHonorRankCount
        else -(rank : Int)
      maxRp := maxRp
      minRp := minRp
      positive := positive }

/-- The internal-rank half shared by both rank calculators:
0 points give rank 0 before this is consulted by either
caller shape. Below 2000 RP the first rank of the sign side;
above `(rankCount - 1) * 5000` the last; between, whole
5000 steps — positive steps count up from rank 5 (plus one),
negative steps count down from rank 4. The `(rp / 5000)`
truncation matches the Rust/C++ `as u32` / `uint32()` cast on
the non-negative magnitude. -/
def rankOfPoints (rankPoints : Rat) : Nat × Bool :=
  let positive := rankPoints > 0
  let rp : Rat := if positive then rankPoints else -rankPoints
  let rankCount : Nat :=
    if positive then positiveHonorRankCount - 2 else negativeHonorRankCount
  let firstRank : Nat :=
    if positive then negativeHonorRankCount + 1 else 1
  let rank : Nat :=
    if rp < 2000 then
      if positive then firstRank else negativeHonorRankCount
    else if rp > ((rankCount - 1 : Nat) : Rat) * 5000 then
      if positive then honorRankCount - 1 else firstRank
    else
      let step := truncRatToNat (rp / 5000) + firstRank
      if positive then step + 1
      else (negativeHonorRankCount - step)
  (rank, positive)

/-- P-HON-5 rank from points (`HonorRankInfo::calculate`,
entities/honor.rs:104-147; C++ `CalculateRank`,
HonorMgr.cpp:926-958): 0 points give the init info; otherwise
`rankOfPoints` plus the band fill. The C++ `totalHK`
parameter (HonorMgr.h:164) is never read by either body and is
not an argument here. -/
def calculateRank (rankPoints : Rat) : HonorRankInfo :=
  if rankPoints == 0 then rankInfoInit
  else
    let (rank, positive) := rankOfPoints rankPoints
    calculateInfo rank positive

/-- P-HON-6 DB duplicate (`calculate_rank`, db/honor.rs:282-308):
the same rank math returning only (rank, visual rank). Kept as
its own definition because the Rust code is a second,
lockstep-by-hand implementation (db/honor.rs:4-7) — the DRT
diffs both call sites, and agreement with `calculateRank` is a
theorem-slice obligation, not a definition. The body mirrors
the DB file's literal constants (13/4/5/1/18) rather than the
named counts, as that file writes them. -/
def calculateRankDb (rankPoints : Rat) : Nat × Int :=
  if rankPoints == 0 then (0, 0)
  else
    let positive := rankPoints > 0
    let rp : Rat := if positive then rankPoints else -rankPoints
    let rankCount : Nat := if positive then 15 - 2 else 4
    let firstRank : Nat := if positive then 4 + 1 else 1
    let rank : Nat :=
      if rp < 2000 then
        if positive then firstRank else 4
      else if rp > ((rankCount - 1 : Nat) : Rat) * 5000 then
        if positive then 19 - 1 else firstRank
      else
        let r := truncRatToNat (rp / 5000) + firstRank
        if positive then r + 1 else 4 - r
    (rank, if rank > 4 then (rank : Int) - 4 else -(rank : Int))

/-- P-HON-6 stored-rank visual (`visual_of_rank`,
db/honor.rs:313-321): visual rank of a stored rank byte under
the fresh positive info shape. Rank 0 gives 0 either way, so
this agrees with the `calculateInfo` visual on every byte. -/
def visualOfRank (rank : Nat) : Int :=
  if rank == 0 then 0
  else if rank > 4 then (rank : Int) - 4
  else -(rank : Int)

/-- Highest-rank info from the stored byte
(`honor_highest_rank_info`, entities/honor.rs:194-199; C++
flush side HonorMgr.cpp:234-237): a fresh `calculateInfo` over
the byte with the init's positive side. The Rust clamp to a
byte is formulation — the stored value is already a rank
byte; values above the calculator range fall under the file
header's scope note. -/
def highestRankInfo (highestRank : Nat) : HonorRankInfo :=
  calculateInfo highestRank true

/-- P-HON-21 level RP cap (`maximum_rp_at_level`,
db/honor.rs:256-273; C++ `MaximumRpAtLevel`,
HonorMgr.cpp:534-549): six linear bands, 65000 above 60. The
band arithmetic is over the level as an exact value (Rust
`f32`, C++ integer-valued float — identical at these
magnitudes). -/
def maximumRpAtLevel (level : Nat) : Rat :=
  if level ≤ 29 then 6500
  else if level ≤ 35 then 7150 + 975 * ((level : Rat) - 30)
  else if level ≤ 39 then 12025 + 1300 * ((level : Rat) - 35)
  else if level ≤ 43 then 17225 + 1625 * ((level : Rat) - 39)
  else if level ≤ 52 then 23725 + 2275 * ((level : Rat) - 43)
  else if level ≤ 60 then 44200 + 2600 * ((level : Rat) - 52)
  else 65000

/-- P-HON-9 client field values (`honor_update`,
entities/honor.rs:314-411; C++ `Update`,
HonorMgr.cpp:768-865). Object-field slots and byte offsets
stay out (update-field seam); these are the VALUES written,
with the casts already applied. -/
structure HonorFields where
  /-- Highest-rank byte (PLAYER_FIELD_BYTES byte 3). -/
  highestRankByte : Nat
  /-- Current-rank byte (PLAYER_BYTES_3 byte 3). -/
  rankByte : Nat
  /-- Honor-bar byte (PLAYER_FIELD_BYTES2 byte 0). -/
  honorBar : Nat
  /-- Today HK session kills (u16, clamped — EXC-HON-6). -/
  todayHk16 : Nat
  /-- Today DK session kills (u16, clamped — EXC-HON-6). -/
  todayDk16 : Nat
  /-- Yesterday kills field. -/
  yesterdayKills : Nat
  /-- Yesterday contribution field (positive CP truncated,
  else 0). -/
  yesterdayContribution : Nat
  /-- This-week kills field. -/
  thisWeekKills : Nat
  /-- This-week contribution field. -/
  thisWeekContribution : Nat
  /-- Last-week kills field (stored scalar, clamped at 0 on
  read in Rust; a `Nat` here). -/
  lastWeekKills : Nat
  /-- Last-week contribution field. -/
  lastWeekContribution : Nat
  /-- Last-week rank (standing) field. -/
  lastWeekRank : Nat
  /-- Lifetime honorable-kills field. -/
  lifetimeHonorableKills : Nat
  /-- Lifetime dishonorable-kills field (the C++ field name
  keeps its DISHONORBALE spelling on both sides). -/
  lifetimeDishonorableKills : Nat
deriving DecidableEq

/-- P-HON-9 `honor_update` (entities/honor.rs:314-411) — C++
`HonorMgr::Update` (HonorMgr.cpp:768-865): totals from the
core fold, rank/highest refresh, then the field values.
Highest rises only on a strictly greater POSITIVE visual
(entities/honor.rs:340-342; HonorMgr.cpp:823-824 — C++ copies
the whole info, Rust stores the rank byte and recomputes; same
byte observable). The honor bar truncates the RP magnitude to
an integer first, then takes the signed band fraction times
±255 into a byte: Rust's cast saturates (`as u8`,
entities/honor.rs:359, modeled by `saturateU8`); the C++
`uint8(...)` float conversion (HonorMgr.cpp:835) does not
saturate in the same way for the negative-side fractions —
the bar denominator is never 0 on calculator-produced bands
(theorem-slice obligation). EXC-HON-6: today HK/DK clamp at
65535 (entities/honor.rs:364-370) where C++ writes the `u32`
through a `u16` field setter (HonorMgr.cpp:842-843), wrapping
mod 65536; unreachable at daily-kill magnitudes, modeled
as the Rust clamp. -/
def honorUpdate (d : HonorPlayerData) (today weekBegin : Nat) :
    HonorPlayerData × HonorRankInfo × HonorFields :=
  let t := honorTotals d.rows d.storedHk d.storedDk today weekBegin
  let rank := calculateRank d.rankPoints
  let highestRank' :=
    if rank.visualRank > 0 && rank.visualRank >
        (highestRankInfo d.highestRank).visualRank
    then rank.rank else d.highestRank
  let highest := highestRankInfo highestRank'
  let barAbs : Rat :=
    truncRatToNat (if d.rankPoints ≥ 0 then d.rankPoints else -d.rankPoints)
  let bar : Rat :=
    (barAbs - rank.minRp) / (rank.maxRp - rank.minRp) *
      (if rank.positive then 255 else -255)
  let d' := { d with
    totalHk := t.totalHk
    totalDk := t.totalDk
    highestRank := highestRank' }
  let fields : HonorFields :=
    { highestRankByte := highest.rank
      rankByte := rank.rank
      honorBar := saturateU8 bar
      todayHk16 := min t.todayHk 65535
      todayDk16 := min t.todayDk 65535
      yesterdayKills := t.yesterdayKills
      yesterdayContribution :=
        if t.yesterdayCp > 0 then truncRatToNat t.yesterdayCp else 0
      thisWeekKills := t.thisWeekKills
      thisWeekContribution :=
        if t.thisWeekCp > 0 then truncRatToNat t.thisWeekCp else 0
      lastWeekKills := d.lastWeekHk
      lastWeekContribution :=
        if d.lastWeekCp > 0 then truncRatToNat d.lastWeekCp else 0
      lastWeekRank := d.standing
      lifetimeHonorableKills := t.totalHk
      lifetimeDishonorableKills := t.totalDk }
  (d', rank, fields)

/-- P-HON-7 map-half composition `honor_add_player`
(mangos-map honor.rs:184-225) — the C++ `Add` tail
(HonorMgr.cpp:760-766): derive the row victim, record via
`honorAdd`, emit the credit with the dishonorable sign flip
(honor = `-cp` for DK rows, else `cp`), then refresh via
`honorUpdate`. A rejected add (zero CP, or `playerPresent =
false` for the missing-player early-out at honor.rs:205-207)
yields `none` with the state untouched — the `false` return.
The credit victim classification (guids, racial-leader flag,
victim rank byte) is an extraction input; `realSource` keeps
an absent source absent in the packet even though the row
records self (honor.rs:218-220). The row-side and credit-side
victim shapes are separate inputs because they are separate
extractions of the same source unit. -/
def honorAddPlayer (d : HonorPlayerData) (playerPresent : Bool)
    (cp : Rat) (kind : Nat) (ownerCounter : Nat)
    (rowVictim : CpVictimSource) (creditVictim : CreditVictim)
    (day weekBegin : Nat) :
    Option (HonorPlayerData × PvpCredit × HonorRankInfo × HonorFields) :=
  if cp == 0 then none
  else if !playerPresent then none
  else
    let (victimType, victimId) := cpRowVictim ownerCounter rowVictim
    let (added, d₁) := honorAdd d cp kind victimType victimId day
    if !added then none
    else
      let honor := if kind == honorTypeDishonorable then -cp else cp
      let credit := pvpCredit honor creditVictim
      let (d₂, rank, fields) := honorUpdate d₁ day weekBegin
      some (d₂, credit, rank, fields)

end AzerothSpec.RankBands
