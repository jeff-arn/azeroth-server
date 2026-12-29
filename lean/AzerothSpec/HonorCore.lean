/-
Honor shared core — Lean 4 model (JEF-331, slice 2).

Family verdict (JEF-418): shared core + 4 families, NOT one model.
This file is the shared core (CP rows, totals, game-day stamp, the
CP-record and PvP-credit field values); the families are
`HonorGain` (P-HON-1..4), `RankBands` (P-HON-5/6/21 + the
`Update` field assembly, P-HON-9), and `WeeklyScores`
(P-HON-16..20/22). Kill distribution (P-HON-10..15/24) is
call-site shape and stays OUT of the model as trace-DRT input;
P-HON-23 (boot/marker), P-HON-25 (CP persistence), and P-HON-26
(login refresh call) stay out as scheduling/persistence/call-site
pins. Pins are in `agent-docs/spec-mapping.md` (reqs P-HON-1..26);
VMaNGOS C++ is Tier 1 truth. This file models the RUST behavior
branch-for-branch; every Rust/C++ divergence stays a named
exception (EXC-HON-1..20) at the exact definition it touches.

Rust sources: `vmangos-rs/crates/mangos-entities/src/honor.rs`
(CP rows, totals), `vmangos-rs/crates/mangos-map/src/honor.rs`
(map half, credit packet), `vmangos-rs/crates/mangos-db/src/honor.rs`
(game-day, one-decimal rounding).
C++ oracle: `vmangos/src/game/HonorMgr.cpp` / `HonorMgr.h`,
`vmangos/src/game/ObjectGuid.h`, `vmangos/src/shared/Common.h`.

Idealizations, uniform across the honor family (XP precedent):

* `u32`/`u8` counts, levels, days, and victim ids are unbounded
  `Nat`; signed values are `Int`. The definitions agree wherever
  the fixed-width arithmetic does not overflow — in particular on
  every 1.12.1 level/day/count range. EXC-HON-11 (level > 255:
  Rust `u32` bands vs the C++ `uint8` `GetLevel` truncation,
  Unit.h:527) lives under this bullet.
* `f32`/`f64` CP/RP values are exact `Rat`. Decimal constants take
  their exact decimal value; binary rounding is not modeled
  (EXC-HON-20: the same-victim `f64` vs C++ float-division and
  final `f32` edges). `finite`/`finiteAlways` (Common.h:110) is
  the identity on `Rat`, which cannot form inf/NaN.
* GUID identity is an extraction input: victim kind/counter/entry
  arrive precomputed, as in `AzerothSpec.Combat`.
* The CP-row `state` byte (HonorMgr.h:108-116 NEW/UNCHANGED) is
  persistence architecture (P-HON-25), not formula state, and is
  not a field here — the Rust `HonorCpRow`
  (character_load.rs:122-128) has no such field either.

Out-of-model divergences named here because they touch this
file's surface without having a definition to sit on: EXC-HON-13
(C++ per-grant `LOG_HONOR` lines, HonorMgr.cpp:747-750, no Rust
sink), EXC-HON-15/16 (quest/GM honor `Add` callers with no Rust
counterpart — the `Add` arithmetic they would call IS modeled
below).
-/

namespace AzerothSpec.HonorCore

/-- Floor of a rational (`q.den` is always positive, so `Int`
division floors). Same definition as `AzerothSpec.Xp.ratFloor`,
kept honor-local so the core does not depend on the XP model. -/
def floorRatToInt (q : Rat) : Int :=
  q.num / (q.den : Int)

/-- Floor as an integer-valued `Rat` (C++ `floor(...)` returning
`float`; Rust `.floor()`). -/
def floorRat (q : Rat) : Rat :=
  (floorRatToInt q : Rat)

/-- The Rust `f32 as u32` / C++ `uint32(...)` truncating cast on
the values that reach it here: truncate toward zero, negatives
saturate to 0. On non-negative `q` this is the floor. -/
def truncRatToNat (q : Rat) : Nat :=
  (floorRatToInt q).toNat

/-- The Rust `f32 as i32` / C++ `int32(...)` truncating cast:
truncate toward zero. On negative `q` the floor is one lower
than the truncation, hence the sign split. -/
def truncRatToInt (q : Rat) : Int :=
  if q ≥ 0 then floorRatToInt q else -floorRatToInt (-q)

/-- Rust `f32::round` (half away from zero) as an `Int`. -/
def roundHalfAwayToInt (q : Rat) : Int :=
  if q ≥ 0 then floorRatToInt (q + 1 / 2)
  else -floorRatToInt (-q + 1 / 2)

/-- EXC-HON-5 (rounding): one-decimal rounding for honor floats
on storage writes — Rust `(v * 10).round() / 10`, half AWAY from
zero (db/honor.rs:75-77; character_save.rs:462), modeled here.
C++ binds the same values with `%.1f` (HonorMgr.cpp:242-244,
:648, :689), whose tie behavior is the host printf rounding
(half-even assumed, U-HON-2): exact `x.x5` ties can store
differently. The Rust `finite` pre-wrap is the identity on
`Rat`. -/
def round1 (q : Rat) : Rat :=
  (roundHalfAwayToInt (q * 10) : Rat) / 10

/-- `finite` (db/honor.rs:70-72) / `finiteAlways`
(Common.h:110): non-finite becomes 0. The identity on `Rat`. -/
def finiteRat (q : Rat) : Rat :=
  q

/-- Rust `f32 as u8` saturating cast: below 0 gives 0, above 255
gives 255, otherwise truncates. -/
def saturateU8 (q : Rat) : Nat :=
  if q ≤ 0 then 0
  else if q ≥ 255 then 255
  else truncRatToNat q

/-- `HONOR_TYPE_HONORABLE` (entities/honor.rs:12; C++
`HONORABLE`, HonorMgr.h:95). -/
def honorTypeHonorable : Nat := 1

/-- `HONOR_TYPE_DISHONORABLE` (entities/honor.rs:14). -/
def honorTypeDishonorable : Nat := 2

/-- `HONOR_TYPE_BONUS` (entities/honor.rs:16). -/
def honorTypeBonus : Nat := 3

/-- `HONOR_TYPE_QUEST` (entities/honor.rs:18). -/
def honorTypeQuest : Nat := 4

/-- `HONOR_TYPE_OTHER` (entities/honor.rs:20). -/
def honorTypeOther : Nat := 5

/-- `HONOR_VICTIM_PLAYER` (entities/honor.rs:23; C++
`TYPEID_PLAYER`, ObjectGuid.h:39). -/
def honorVictimPlayer : Nat := 4

/-- `HONOR_VICTIM_UNIT` (entities/honor.rs:25; C++
`TYPEID_UNIT`, ObjectGuid.h:38). -/
def honorVictimUnit : Nat := 3

/-- `RACIAL_LEADER_HONOR` for the pinned 1.12.1 client
(mangos-map honor.rs:30; HonorMgr.h:140-144 — the pre-1.6.1
`500.0` arm is a client-build gate and unmodeled, JEF-418). -/
def racialLeaderHonor : Rat := 488

/-- The credit-packet rank written for a racial-leader victim
(mangos-map honor.rs:154; HonorMgr.cpp:1010). -/
def creditLeaderRank : Int := 19

/-- One contribution-point row (Rust `HonorCpRow`,
character_load.rs:122-128; C++ `HonorCP`, HonorMgr.h:108-116
minus the persistence `state` byte — see the file header). `cp`
is the exact-`Rat` image of the Rust/C++ `f32`. -/
structure CpRow where
  /-- `victim_type`: 0 self, 3 unit, 4 player. -/
  victimType : Nat
  /-- `victim_id`: player counter or creature entry. -/
  victimId : Nat
  /-- `cp` contribution points. -/
  cp : Rat
  /-- `date`: game day the row was recorded on. -/
  date : Nat
  /-- `type`/`kind`: 1 honorable .. 5 other. -/
  kind : Nat
deriving DecidableEq

/-- Whole days since the epoch (db/honor.rs:55-57, map
`game_day` mangos-map honor.rs:94-96; C++ `GetGameDay`): floor
division here vs the truncating `i64` division — they agree
whenever `nowUnix + tzOffsetSecs ≥ 0`, every real clock. The
weekday/marker/boot surface around it is P-HON-23, out of the
model (EXC-HON-9 weekday and EXC-HON-17 auto-restart live
there). -/
def gameDay (nowUnix : Nat) (tzOffsetSecs : Int) : Nat :=
  (((nowUnix : Int) + tzOffsetSecs) / 86400).toNat

/-- Yesterday's game day with the `u32` wraparound both sides
compute (Rust `wrapping_sub`, entities/honor.rs:258; C++
`today - 1`, HonorMgr.cpp:781). Exact under the header's
day-range scope. -/
def yesterdayOf (day : Nat) : Nat :=
  (day + 4294967295) % 4294967296

/-- P-HON-3 `honor_total_kills_today` (entities/honor.rs:203-211)
— C++ `CalculateTotalKills` counting half
(HonorMgr.cpp:898-900): today's rows of ANY kind for one
(victim type, victim id). The C++ victim-key extraction
(HonorMgr.cpp:876-896: null victim and non-player/non-unit
typeids give 0 kills before counting) is call-site shape; the
key arrives precomputed. Self rows (victim type 0) never match
a player/unit key. -/
def totalKillsToday (rows : List CpRow) (victimType victimId day : Nat) :
    Nat :=
  (rows.filter fun r =>
    r.victimType == victimType && r.victimId == victimId &&
      r.date == day).length

/-- The per-player honor data the record/update formulas read
and write (Rust `Player` honor fields + deferred CP rows;
C++ `HonorMgr` members, HonorMgr.h:202-212). `totalHk`/
`totalDk` are derived by `honorUpdate` and cached here exactly
as both sides cache them. Stored HK/DK are the pre-week
lifetime base the weekly flush accumulates into; Rust clamps
them at 0 on read (`max(0)`, entities/honor.rs:260-261) where
C++ keeps `uint32` — same values, since flush only ever adds
kill counts. The current-rank cache is derived by
`AzerothSpec.RankBands.honorUpdate` and not stored. -/
structure HonorPlayerData where
  /-- CP rows in recording order. -/
  rows : List CpRow
  /-- Current rank points (can be negative after decay). -/
  rankPoints : Rat
  /-- Stored lifetime honorable kills before this week. -/
  storedHk : Nat
  /-- Stored lifetime dishonorable kills before this week. -/
  storedDk : Nat
  /-- Cached lifetime honorable kills (update-derived). -/
  totalHk : Nat
  /-- Cached lifetime dishonorable kills (update-derived). -/
  totalDk : Nat
  /-- Highest internal rank byte ever reached. -/
  highestRank : Nat
  /-- Last week's honorable kills (weekly flush output). -/
  lastWeekHk : Nat
  /-- Last week's contribution points (weekly flush output). -/
  lastWeekCp : Rat
  /-- Last week's standing (0 = unranked). -/
  standing : Nat
deriving DecidableEq

/-- P-HON-7 record half `honor_add` (entities/honor.rs:216-244)
— C++ `HonorMgr::Add` arithmetic (HonorMgr.cpp:719-766): zero
CP is rejected unchanged; a dishonorable row subtracts its CP
from the rank points immediately, floored at 0 (the strict `>`
keeps an exactly-covering balance at 0 via the else arm); the
row appends in recording order. Returns acceptance and the new
state. The C++ `!m_owner` rejection and the log lines
(EXC-HON-13) are call-site/sink shape and stay out; the credit
packet and the `Update` refresh that follow an accepted add are
`pvpCredit` below and `AzerothSpec.RankBands.honorUpdate`. -/
def honorAdd (d : HonorPlayerData) (cp : Rat) (kind victimType victimId
    day : Nat) : Bool × HonorPlayerData :=
  if cp == 0 then (false, d)
  else
    let rankPoints' :=
      if kind == honorTypeDishonorable then
        if d.rankPoints > cp then d.rankPoints - cp else 0
      else d.rankPoints
    (true, { d with
      rankPoints := rankPoints'
      rows := d.rows ++ [⟨victimType, victimId, cp, day, kind⟩] })

/-- The victim reference a CP row is recorded against, as the
map half derives it (mangos-map honor.rs:194-201; C++
HonorMgr.cpp:726-734): a player source gives its counter, a
creature source its original entry (0 when the creature record
is gone — formulation only; C++ `GetEntry` always has the
unit), and anything else — including no source — records a
self row (type 0, the owner's own counter; C++ reaches the same
pair through `source = m_owner` then the player arm). Creature
entry is immutable on both sides (JEF-418), so original entry
and entry agree. -/
inductive CpVictimSource where
  /-- Player source; payload is the GUID counter. -/
  | player (counter : Nat)
  /-- Creature source; payload is the original entry. -/
  | creature (originalEntry : Nat)
  /-- No source, or a source of any other kind. -/
  | selfOrOther
deriving DecidableEq

/-- P-HON-7 victim derivation: (victim type, victim id) for the
row. `ownerCounter` is the recording player's GUID counter. -/
def cpRowVictim (ownerCounter : Nat) :
    CpVictimSource → Nat × Nat
  | .player counter => (honorVictimPlayer, counter)
  | .creature entry => (honorVictimUnit, entry)
  | .selfOrOther => (0, ownerCounter)

/-- P-HON-8 PvP credit field values (`send_pvp_credit`,
mangos-map honor.rs:137-179; C++ `SendPVPCredit`,
HonorMgr.cpp:990-1029). Packet bytes stay out; the three
fields are the values. The honor amount the map half passes is
`-cp` for dishonorable rows and `cp` otherwise
(mangos-map honor.rs:213-217; HonorMgr.cpp:738) — that sign
choice happens at the `honorAddPlayer` composition in
`AzerothSpec.RankBands`; here `honor` is already signed.
`rankWritten` records whether a rank field follows the GUID on
the wire. -/
structure PvpCredit where
  /-- `int32(honor)`: signed honor, truncated toward zero. -/
  honor : Int
  /-- Raw victim GUID (`GetObjectGuid` / `victim.raw()`); 0
  with no victim. -/
  victimGuid : Nat
  /-- Rank field value when written. -/
  rank : Int
  /-- Whether the rank field is on the wire at all. -/
  rankWritten : Bool
deriving DecidableEq

/-- How the credit victim classifies for the rank field:
creature (with its racial-leader flag), player (with its
internal rank byte), any other kind, or absent. -/
inductive CreditVictim where
  /-- No victim (self rows included). -/
  | none
  /-- Creature victim; `racialLeader` selects rank 19 vs 0. -/
  | creature (guid : Nat) (racialLeader : Bool)
  /-- Player victim; `internalRank` is the rank byte
  (0 displays as the first rank, 5). -/
  | player (guid : Nat) (internalRank : Nat)
  /-- A victim of any other kind. -/
  | other (guid : Nat)
deriving DecidableEq

/-- P-HON-8 credit fields. Rank 0 players display the first
rank: Rust writes the literal 5 (mangos-map honor.rs:163-166),
C++ computes `(HONOR_RANK_COUNT - POSITIVE_HONOR_RANK_COUNT)
+ 1` = 5 (HonorMgr.cpp:1022-1023). EXC-HON-10: for an `other`
victim Rust still writes a rank 0 (mangos-map honor.rs:170-173)
while C++ writes NO rank field (HonorMgr.cpp:1007-1025 has no
else) — modeled here as the Rust shape (`rankWritten = true`,
rank 0); unreachable through current callers, whose victims
are players, creatures, or absent. -/
def pvpCredit (honor : Rat) : CreditVictim → PvpCredit
  | .none => ⟨truncRatToInt honor, 0, 0, true⟩
  | .creature guid leader =>
      ⟨truncRatToInt honor, guid, if leader then creditLeaderRank else 0,
        true⟩
  | .player guid internalRank =>
      ⟨truncRatToInt honor, guid,
        if internalRank == 0 then 5 else (internalRank : Int), true⟩
  | .other guid => ⟨truncRatToInt honor, guid, 0, true⟩

/-- P-HON-9 totals (`honor_totals`, entities/honor.rs:249-302)
— C++ `Update` counting loop (HonorMgr.cpp:784-820). Today /
yesterday / this-week splits plus lifetime totals over the
stored base. Two asymmetries are load-bearing and kept exact:
lifetime HK grows only by this-week honorable rows (older
honorable rows already sit in the stored base), while lifetime
DK grows by EVERY dishonorable row still present; and the CP
sums take every non-dishonorable kind. A row dated in the
future of `today` still counts toward this-week when
`date ≥ weekBegin` — no upper date test exists on either
side. -/
structure HonorTotals where
  todayHk : Nat
  todayDk : Nat
  yesterdayKills : Nat
  thisWeekKills : Nat
  yesterdayCp : Rat
  thisWeekCp : Rat
  totalHk : Nat
  totalDk : Nat
deriving DecidableEq

/-- P-HON-9 `honor_totals`: see `HonorTotals`. -/
def honorTotals (rows : List CpRow) (storedHk storedDk today weekBegin :
    Nat) : HonorTotals :=
  let yesterday := yesterdayOf today
  rows.foldl (fun t r =>
    let t := if r.kind == honorTypeHonorable then
      { t with
        todayHk := if r.date == today then t.todayHk + 1 else t.todayHk
        yesterdayKills :=
          if r.date == yesterday then t.yesterdayKills + 1
          else t.yesterdayKills
        thisWeekKills :=
          if r.date ≥ weekBegin then t.thisWeekKills + 1
          else t.thisWeekKills
        totalHk := if r.date ≥ weekBegin then t.totalHk + 1 else t.totalHk }
    else t
    let t := if r.kind != honorTypeDishonorable then
      { t with
        yesterdayCp :=
          if r.date == yesterday then t.yesterdayCp + r.cp
          else t.yesterdayCp
        thisWeekCp :=
          if r.date ≥ weekBegin then t.thisWeekCp + r.cp else t.thisWeekCp }
    else t
    if r.kind == honorTypeDishonorable then
      { t with
        todayDk := if r.date == today then t.todayDk + 1 else t.todayDk
        totalDk := t.totalDk + 1 }
    else t)
    ⟨0, 0, 0, 0, 0, 0, storedHk, storedDk⟩

end AzerothSpec.HonorCore
