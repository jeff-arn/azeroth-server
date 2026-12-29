# Spec mapping — Lean verification pilot (P-JEF-11)

Tracking doc for Lean 4 verification of azeroth-server. Linear is tracking
only; this file plus `lean/` is the spec.

Settled decision: VMaNGOS C++ is Tier 1 parity truth. Each Lean model pins to
a named C++ file:line and must match it. Known-wrong cases become named
exceptions here, never silent drift.

## T1 XP formulas (Phase 0)

Rust source: `vmangos-rs/crates/mangos-map/src/xp.rs`
C++ oracle: `vmangos/src/game/Formulas.h` (repo path; the Linear project text
cites a different path — the repo wins, content re-validated 2026-12-12).

| Req | Rust (xp.rs) | C++ oracle | Lean def | Theorems | Axioms | DRT |
|-----|--------------|------------|----------|----------|--------|-----|
| XP-1 | `gray_level`:49 | `GetGrayLevel` Formulas.h:43 | `AzerothSpec.Xp.grayLevel` (`lean/AzerothSpec/Xp.lean`) | `grayLevel_*` in `lean/AzerothSpec/XpTheorems.lean` (branch equations, `grayLevel_le/lt`, `grayLevel_eq_zero_iff`, monotonicity, boundaries, ≤47 on 0--60) | clean (`XpAxiomAudit.lean`) | slice 5 |
| XP-2 | `zero_difference`:61 | `GetZeroDifference` Formulas.h:67 | `AzerothSpec.Xp.zeroDifference` (`lean/AzerothSpec/Xp.lean`) | `zeroDifference_*` (bounds [5,17], positivity incl. `Rat` cast, =17/=5 characterizations, monotonicity) + XP-1/XP-2 gap invariant & level-100 counterexample | clean (`XpAxiomAudit.lean`) | slice 5 |
| XP-3 | `base_gain_level_factor`:81 | `BaseGainLevelFactor` Formulas.h:94 | `AzerothSpec.Xp.baseGainLevelFactor` (`lean/AzerothSpec/Xp.lean`) | `baseGainLevelFactor_*` (branch equations, above bounds [1,6/5] + cap, mid positivity & <1, non-negativity, gray-cutoff iff, victim monotonicity; client-range `pl<61` where needed) | clean (`XpAxiomAudit.lean`) | slice 5 |
| XP-4 | `base_gain`:96 | `BaseGain` Formulas.h:115 | `AzerothSpec.Xp.baseGain` (`lean/AzerothSpec/Xp.lean`) | `baseGain_*` (gray zero, equal-level prefactor, non-negativity, mob monotonicity, above ≤6/5·prefactor) | clean (`XpAxiomAudit.lean`) | slice 5 |
| XP-5 | `xp_in_group_rate`:104 | `xp_in_group_rate` Formulas.h:175 | `AzerothSpec.Xp.xpInGroupRate` (`lean/AzerothSpec/Xp.lean`) | `xpInGroupRate_*` (values 0--5, tail equation, bounds [1/100,7/5], floor at ≥20, small-range monotonicity, tail antitonicity) | clean (`XpAxiomAudit.lean`) | slice 5 |
| XP-6 | `creature_xp_gain`:126 | `Gain` Formulas.h:121 (PARTIAL: gaps (a)-(d) below; EXC-1 closed by W2a) | `AzerothSpec.Xp.creatureXpGain` (`lean/AzerothSpec/Xp.lean`) | `creatureXpGain_*` (pet-parametric spell/flag/gray zero cases, non-pet baseline pin 95, elite-dungeon rounding pin 238, pet pins 71/142/178 + pet-gray 0) + `roundTiesEven_ties` | clean (`XpAxiomAudit.lean`) | slice 5 + W2a (276 vectors, 48/48 branches) |
| XP-7 | `exploration_xp`:178 | `Player::CheckAreaExploreAndOutdoor` Player.cpp:6271-6290 (NOT in Formulas.h; Rust matches incl. arg-split of the two GetBaseXP reads) | `AzerothSpec.Xp.explorationXp` (`lean/AzerothSpec/Xp.lean`) | `explorationXp_*` (far-below/mid branch equations, rate-0 collapse, 25-above cutoff, branch pins) | clean (`XpAxiomAudit.lean`) | slice 5 + W2a (ids shifted +9, outputs unchanged) |

Slice 4 (XP theorems) landed 63 theorems in `lean/AzerothSpec/XpTheorems.lean`,
zero `sorry`, `lake build` green. Axiom audit
(`lean/AzerothSpec/XpAxiomAudit.lean`, `#print axioms` for all 63): every
theorem depends only on `propext`/`Classical.choice`/`Quot.sound` (48), a
subset without `Classical.choice` (11), or no axioms (4). No theorem assumes
anything about unverified Rust/C++ code; model fidelity is slice 5's DRT.
Client-range caveat proven in-model: `p - grayLevel p ≤ zeroDifference p`
holds for `p < 61` and fails at `p = 100`, so XP-3 positivity/cutoff/
monotonicity carry `pl < 61`. EXC-1 stays named and unclosed (baseline pin
asserts the Rust value only).

W2a (JEF-314) closed EXC-1: `victim_is_pet` threaded through every
`creature_xp_gain` caller via `Map::is_pet`, `0.75` applied after the
elite step in C++ order (xp.rs:154-158); model + 9 pet goldens
(xp.jsonl ids 243-251) + 4 new theorems (`creatureXpGain_pet_*`, 67
total, axiom audit clean); DRT 276 vectors / 48-48 branches green, no
new knife-edges. XP-6 stays PARTIAL on gaps (a)-(d).

XP-1..XP-5 verified exact, branch-for-branch (JEF-303).

`reward_quest_xp`:1097 is OUT of T1 formula scope: it is a
`GiveXP(xp, nullptr)` call-site from `RewardQuest` (Player.cpp:13049-13052),
not a formula. Rust `rested=false` (:1105) matches C++ `restedBonusXP`
(Player.cpp:3074).

## GCD + cooldown counters (CD seam)

Rust sources: `vmangos-rs/crates/mangos-map/src/spells/cast.rs`
(GCD arm at start :380-396, interrupt reset :1188-1199, gate :123-130),
`vmangos-rs/crates/mangos-map/src/spells/cooldown.rs`
(entries/add/active/conversion :135-447, mods :564-576),
`vmangos-rs/crates/mangos-map/src/spells/map.rs:663-690`,
DBC loader `vmangos-rs/crates/mangos-world-data/src/spell_template.rs`
(:29-33 query, :148-149 fields 20/21, :179-180 fields 133/134).
C++ oracle: `vmangos/src/game/Spells/Spell.cpp`,
`SpellCaster.cpp`, `Objects/SpellCaster.h`, `Spells/SpellDefines.h`,
`Spells/SpellEntry.h`, `game/Objects/Player.cpp`, `game/Spells/SpellMgr.cpp`,
`game/Spells/SpellAuras.cpp` (exact lines per pin below; JEF-308).

| Req | Rust | C++ oracle | Lean def | Theorems | Axioms | DRT |
|-----|------|------------|----------|----------|--------|-----|
| GCD-1 | triggered skip + `start_recovery_time > 0` gate + interrupt reset, cast.rs:380-396/:1188-1199 | `!m_IsTriggeredSpell` Spell.cpp:3587-3594 (arm) + `ResetGCD` :3632 (PREPARING reset) | `AzerothSpec.Cooldown.armGcd` + `resetGcd` (`lean/AzerothSpec/Cooldown.lean`) | `armGcd_*` + `resetGcd_*` in `lean/AzerothSpec/CooldownTheorems.lean` (triggered skip, armed equation, `now`-monotonicity, overwrite independence + shrink pins, reset-to-0 + triggered/zero-base no-ops) | clean (`CooldownAxiomAudit.lean`) | CD4 green + W2b (triggered-skip pin + start-time arm equation on 24 unmodded allows — 20 `cast`, 4 `start`; `gcd-timed-start` in-window deny + boundary allow; `gcd-interrupt` reset) |
| GCD-2 | GLOBAL_COOLDOWN mod (21), COOLDOWN (11), cast.rs map arm/gate; defines.rs:383,402 | SPELLMOD_GLOBAL_COOLDOWN=21 SpellDefines.h:586; COOLDOWN=11 :577 | `GcdStore`, `getGcdCat`/`getGcdMax`, `gcdDuration`, `moddedDuration`, `spellmodGlobalCooldown`/`spellmodCooldown` (`lean/AzerothSpec/Cooldown.lean`) | `spellmod_ids`, `spellModApply_factor`, `moddedDuration_*` pins, `gcdDuration_*` + `gcdHasteApplies_*` + `gcdActiveCat_*` + `armGcd_*` per-category + `castGate_different/same_category_*` pins + `armGcdCategory_*`/`rearmAfterPlain_*` (CD-5) + single-mod choosing + fade/category-hold pins (CD-8) (`CooldownTheorems.lean`, 201 thms) | clean (`CooldownAxiomAudit.lean`) | CD4 green (op 11/21 routing; then-shared counter across startcat 1/2, EXC-GCD-2 pin) + 557-GCD2 (4 oracle-true golden flips inputs-identical: gcd-twocat:1 deny:60→allow + :2 allow→deny:60, gcd-timed-start:2 deny:60→allow + :3 allow→deny:60; scalar `gcd` shows map max, stores add on allows; EXC-GCD-2 CLOSED in full) + 558-CD5/GCD-4 (4 oracle-true cd-golden verdict flips inputs-identical as 2 paired deny-allow cascades: gcd-boundary 1/2 + gcd-mod 1/2; 50 gcd-duration moves: 46x -100 tick + 4 cascade re-arms incl 2x -101 cross-step; 0 store moves; EXC-CD-5 + EXC-GCD-4 CLOSED in full; Cooldown 159->179) + 558-CD8 (5 oracle-true cd-golden store moves inputs-identical: double-mod 42/43/44/58 cat 8100->8000 raw + 45 re-arm 16200->16100; cdfloor 73 cat empty->8000 + 74 allow->deny:60 via the now-active category, spell half stays empty per CD-9 saturation; 2 probes RED-before live (exec 6000/7000, fade 6000/7000) then green (6000/8000 both); EXC-CD-8 CLOSED in full, EXC-CD-9 NARROWED to the spell half; Cooldown 179->184) + 558-CD10 (0 cd-golden flips: 98 rows byte-identical, still EXPECTED_STEPS 98 (no ranged-slotted golden, no flagged-category item golden); 2 probes: banked 558-CD10 ranged-arm adopted + FLIPPED inputs-identical, RED-before live (spell-key Some(1000)) to green (Some(3000) = 1000 + 2000 RANGEDATTACKTIME), plus new item-tail probe green (flagged 351 item-category re-arms GCD to 2000; RED-before derived first-hand, the pre-fix item path performed zero GCD writes); EXC-CD-10 CLOSED in full (ranged bonus on plain/item/fade adds + item-tail re-arm landed), item-path CD-5 residual CLOSED; Lean +17 pins (rangedBonus gate x4 + add arms plain/forced/zero-base/item/fade x5 + rearmAfterItem flagged/unflagged/augmented/guard/permanent x5 + rearmAfterPlain augmented x1 + augmented_base_of_zero_ms + attrEx2 const); Cooldown 184->201) |
| GCD-3 | haste-scale + `[1000, 1500]` clamp in the GCD arm, cast.rs:727-784 (haste block :739-770) | haste gate + scale + clamp Player.cpp:21842-21851; `gcdDuration < 1` return :21853-21854 (same observable outcome as the `.max(0.0)` floor) | `gcdDuration` haste + `gcdHasteApplies` + `armGcd` (`now + gcd`, emplace) + `dmgClass` field (fields[140]) (`lean/AzerothSpec/Cooldown.lean`) | `gcdHasteApplies_*` (6 gate pins) + `gcdDuration_haste_*` (half/double/one + nonglobal-ignore) + `armGcd_haste_half_pin` + `gcdDuration_of_not_player` (haste-inert for creatures) + `armGcd_armed*`, `now_le_armGcd_armed`, `gcdActive_armGcd_*` (`CooldownTheorems.lean`) | clean (`CooldownAxiomAudit.lean`) | CD4 green (gcd-mod 900 pin holds: startcat 1 never hastes) + 557-GCD3 (1 oracle-true probe flip inputs-identical: haste-0.5 until 3500→3000 via clamped 1000; haste-2.0 holds 1500; 0 cd-golden flips, 98 rows byte-identical; EXC-GCD-3 CLOSED in full) |
| GCD-4 | players-only mods (cooldown.rs:574-576 early-return) | mod only in `Player::AddGCD` :21839; creature `SpellCaster::AddGCD` has no mod (SpellCaster.cpp:2111-2118) | `moddedDuration.isPlayer` gate (+ `ignoresCasterMods`) (`lean/AzerothSpec/Cooldown.lean`) | `moddedDuration_of_not_player`, `moddedDuration_of_ignoresCasterMods`, `gcdDuration_of_not_player` (`CooldownTheorems.lean`) | clean (`CooldownAxiomAudit.lean`) | CD4 green (ignore-bit + creature-caster traces fully unmodded) |
| GCD-5 | gate FAILED_NOT_READY (cast.rs:120-122 + :143-154) | CheckCast `HasGCD` -> NOT_READY Spell.cpp:5497-5502 (modulo E2/E7) + passive CD-skip :5482 | `castGate`, `gcdActive`, `failedNotReady` (`lean/AzerothSpec/Cooldown.lean`) | `gcdActive_*` + `castGate_*` (`CooldownTheorems.lean`: strict boundary pairs at expiry−1/expiry for both `gcd_until` and entries, triggered bypass, passive CD-half bypass (GAT-13 passive half CLOSED by 406-GAT-9), two codes + dontReport iff + on-event/byaura pins + GCD-half guard, EXC-GATE-7 CLOSED by 559) | clean (`CooldownAxiomAudit.lean`) | CD4 green (gcd 1499 deny / 1500 allow; plain denies carry code 60, on-event/byaura denies carry 23) + 406-GAT-9 (2 oracle-true flips: passive-forced:4 deny:60→allow, :5 allow→deny:60 via the armed GCD; passive still takes the GCD deny) + 559 (cd goldens 7 oracle-true moves deny:60→deny:23 on on-event rows, inputs-identical) |
| CD-1 | active `permanent \|\| expiry_ms > now` strict (cooldown.rs:196 + :232-237 + :326-331) | `IsSpellCDExpired` / `IsCatCDExpired` (SpellCaster.h:123-143) | `entryActive` (strict), `optionActive` (`lean/AzerothSpec/Cooldown.lean`) | `entryActive_*`, `optionActive_*`, `timedEntry_boundary` (`CooldownTheorems.lean`: =true/=false iffs, expiry−1 DENIED / expiry ALLOWED, permanent always active, clock antitonicity + terminal expiry) | clean (`CooldownAxiomAudit.lean`) | CD4 green (spell/cat/gcd expiry-1 deny + expiry allow; permanent always denies) |
| CD-2 | spell + category two-key check (:197-206) | `FindBySpellId` + `FindByCategory` w/ item override (SpellCaster.cpp:2202-2229) | `hasCooldown`, `categoryKey`, `lookup` (`lean/AzerothSpec/Cooldown.lean`) | `lookup_*` store algebra + `hasCooldown_*` (`CooldownTheorems.lean`: spell/category sufficiency, both-inactive, clock antitonicity, permanent insert; category keys ≥ tag, no collision below tag) | clean (`CooldownAxiomAudit.lean`) | CD4 green (two-key checks incl. cat-key blocks past spell expiry) |
| CD-3 | item overrides (:135-169) | `pickCooldowns` lambda Player.cpp:21878-21894 | `cooldownDurations`, `pickItemSpellRow`, `ItemSpellRow` (`lean/AzerothSpec/Cooldown.lean`) | `cooldownDurations_*` (`CooldownTheorems.lean`: none/no-row fall-through discarding item id, override + sentinel pins) | clean (`CooldownAxiomAudit.lean`) | CD4 green (item override / fall-through / sentinel arms + recorded item ids) |
| CD-4 | passive gate ATTR 0x40 (:219-222) | `SendSpellCooldown` PASSIVE return Spell.cpp:4090-4092 | `isPassive` gate in `addCooldowns`/`addCooldownsItem` (forced bypass) (`lean/AzerothSpec/Cooldown.lean`) | `addCooldowns*_eq_self_of_passive` + forced/passive pins (`CooldownTheorems.lean`) | clean (`CooldownAxiomAudit.lean`) | CD4 green (passive casts arm GCD but record nothing; forced proc adds) |
| CD-5 | unexpired guard silent return (:228-240, :323-334) | log-error + return Player.cpp:21902-21915 | `unexpiredGuardBlocks` (`lean/AzerothSpec/Cooldown.lean`) | `unexpiredGuardBlocks_*`, `addCooldowns*_eq_self_of_guard`, `lookup_addCooldowns_of_guard` (`CooldownTheorems.lean`: guard cases both ways, blocked add = store unchanged, no refresh) | clean (`CooldownAxiomAudit.lean`) | CD4 green (guard-no-refresh pin: triggered recast leaves store untouched) |
| CD-6 | permanent-on-event (cooldown.rs:247) | `AddCooldown(..., COOLDOWN_ON_EVENT)` Spell.cpp:4098 | `cooldownOnEvent` permanent flag in `addCooldowns`/`addCooldownsItem` incl. category-only holds (`lean/AzerothSpec/Cooldown.lean`) | `addCooldowns_hold_lookup` (plain hold expiry UNMODDED `now+catRec`) vs `addCooldownsItem_hold_lookup` (item hold `now+` post-selection modded catRec) + 6000/6100 pins & `hold_asymmetry_ne` (`CooldownTheorems.lean`; asymmetry pinned, not smoothed) | clean (`CooldownAxiomAudit.lean`) | CD4 green (holds deny past would-be expiry; category-only hold shape) |
| CD-7 | cooldowns added for every cast incl. triggered (cast.rs:2010-2014) | `SendSpellCooldown()` inside `cast()` after `!triggered` block Spell.cpp:3778,3798 | `onCastExecuted` (instant arm-then-add) + `onCastFinished` (finish adds, GCD passthrough) (`lean/AzerothSpec/Cooldown.lean`) | `onCastExecuted_*` + `onCastFinished_*` + `start_finish_*` (`CooldownTheorems.lean`: `.1 = armGcd` exactly, triggered leaves `gcd_until` unchanged while store half still adds; finish passes GCD through; start+finish at one `now` = instant step — EXC-GCD-1 closed) | clean (`CooldownAxiomAudit.lean`) | CD4 green + W2b (triggered attempts Started and add while GCD stays skipped; `gcd-timed-start` finish stamps 8500/20500 with GCD kept at 1500) |
| CD-8 | blizzlike mod choosing on every path: exactly one of (rec, catRec) takes the COOLDOWN mod — rec when nonzero, else cat when present (plain `add_cooldowns` + item `add_cooldowns_item` + fade `start_event_cooldown`, cooldown.rs) | `if (recTime) mod rec; else if (cat&&catRec) mod cat` Player.cpp:21933-21937 | choosing in `addCooldowns`/`addCooldownsItem`/`startEventCooldown` (`lean/AzerothSpec/Cooldown.lean`) | single-mod choosing pins (`CooldownTheorems.lean`: plain 7100 spell + 8000 raw cat; item single-mod 3100/12000 kept; fade 6000/8000; category-only hold asymmetry spell-raw vs item-post-selection + `addCooldowns_spell/category_lookup` expiry equations) | clean (`CooldownAxiomAudit.lean`) | CD4 green (double-mod 42-45 cat 8100->8000 + decoy 58 same + cdfloor 73-74 cascade, 2 probes RED-before then green: exec + fade 6000/7000 -> 6000/8000) |
| CD-9 | aura-fade -> event cooldown (:398-447; aura.rs:2014-2019) | SpellAuras.cpp:6752-6758 + SMSG_COOLDOWN_EVENT Player.cpp:21950-21971 (packet coupling differs, see U1) | `startEventCooldown` (`lean/AzerothSpec/Cooldown.lean`) | `startEventCooldown_*` (`CooldownTheorems.lean`: missing/non-permanent no-ops, conversion pins: hold→timed category `fade+1000`, spell hold gone) + `seedCooldowns_*` login pins | clean (`CooldownAxiomAudit.lean`) | CD4 green (fade converts hold to timed via the real removal funnel) |
| DBC-1 | `SELECT *` loader (spell_template.rs:29-33) | identical PQuery SpellMgr.cpp:3550 | `SpellCooldownInfo` inputs (`lean/AzerothSpec/Cooldown.lean`) | — | — | CD4 n/a (trace inputs mirror loader columns verbatim; loader SQL untested by design) |
| DBC-2 | fields 20/21/133/134 (:148-149, :179-180) | fields[20]/[21] (SpellMgr.cpp:3651-3652), fields[133]/[134] (:3766-3767); DBC+1 offset from leading `entry` col (SpellEntry.h:602-603,662-663) | `SpellCooldownInfo` fields (`recoveryTime` 20, `categoryRecoveryTime` 21, `startRecoveryCategory` 133, `startRecoveryTime` 134) (`lean/AzerothSpec/Cooldown.lean`) | — | — | CD4 n/a (trace inputs carry cols 20/21/133/134 verbatim; loader SQL untested by design) |

W2b (JEF-315) closed EXC-GCD-1: the GCD arm moved from
`execute_cast` to successful cast start (cast.rs:380-396, single arm
for instants, triggered still skipped) with `gcd_until_ms = 0` reset
when a preparing cast is interrupted (:1188-1199; channeling casts
keep their GCD via `end_channel`). Model split into start
(`armGcd`, unchanged equation, start-time doc) + finish
(`onCastFinished`, GCD passthrough) + `resetGcd`, with 8 new
theorems (129 total, axiom audit clean) and 2 new traces
(`gcd-timed-start`, `gcd-interrupt`; 82 steps). Timed casts now
stamp GCD at start and cooldowns at finish; interrupts clear.

Slice CD3 (cooldown theorems) landed 121 theorems in
`lean/AzerothSpec/CooldownTheorems.lean`, zero sorry, `lake build` green
(6386 jobs). Axiom audit (`lean/AzerothSpec/CooldownAxiomAudit.lean`,
`#print axioms` for all 121): every theorem depends only on
`propext`/`Classical.choice`/`Quot.sound` (70), a subset of those (45:
31 with `propext` alone, 14 with `propext`/`Quot.sound`), or no axioms
(6). Boundary strictness is proven end to end (attempt at `expiry-1`
DENIED, at `expiry` ALLOWED, for both entries and `gcd_until`, through
`entryActive`/`gcdActive`, `hasCooldown`, and `castGate`), as are
expiry `now`-monotonicity (`armGcd_mono_now`, `expiry = now + duration`
add equations), permanent-always-active, triggered-skip ordering,
overwrite-not-max, and guard no-refresh. The CD2-flagged hold asymmetry
is pinned, not smoothed: the plain category-only hold expiry is the
UNMODDED category recovery (`addCooldowns_hold_lookup`, 6000 pin) while
the item-path hold is the post-selection modded value
(`addCooldownsItem_hold_lookup`, 6100 pin, `hold_asymmetry_ne`). All
EXC-* stay named and unclosed; divergence theorems assert the modeled
Rust side only. No theorem assumes anything about unverified Rust/C++
code; model fidelity is slice CD4's trace DRT.

Slice CD4 (trace oracle + Rust trace-diff) landed 20 scripted traces
(75 steps) in `lean/AzerothSpec/CooldownGen.lean`, emitted by
`lake exe oracle trace` and checked in at `lean/goldens/cd.jsonl`.
The Rust side (`vmangos-rs/crates/mangos-map/src/cooldown_trace_tests.rs`,
in-crate `#[cfg(test)]` since the machine state has no public
getters) replays every step through the real machine — `cast_spell`
for attempts, `add_cooldowns` for forced proc adds, `remove_aura_at`
for aura-fade conversion — with scripted `now_ms`, and diffs the
verdict plus the FULL post-step state (both casters' `gcd_until_ms`
and the whole cooldown map) at every step: 75/75 agree, oracle
re-emission byte-identical. All 11 EXC-* pins assert the modeled Rust
side with exact predicates and non-empty hit lists (25 deny-state
pins for EXC-GCD-4, 20 execution-time arm equations for EXC-GCD-1 —
full start-vs-execution discrimination needs cast timers, out of
scope). No Lean-vs-Rust divergence was found, so no allowlist excuses
any step. Production Rust/C++ unchanged (one `#[cfg(test)]` mod line;
the `Main.lean` `trace` mode keeps the default/`gen` emission
byte-identical).

GCD/CD named exceptions (JEF-308, E-series; never silent drift;
EXC-GCD-1 closed by W2b, see below):
- EXC-GCD-1 CLOSED by W2b (JEF-315): GCD arming moved from cast
  execution to successful cast start (cast.rs:380-396) with reset on
  interrupting a preparing cast (:1188-1199), matching C++
  (Spell.cpp:3593, :3632). Proven pin: `start_finish_eq_onCastExecuted`
  (start+finish at one `now` = instant step) + `start_finish_gcd_uses_start`
  (stamp uses start time) + `resetGcd_armed` + `gcd-timed-start` /
  `gcd-interrupt` goldens (82 steps, all EXC pins non-empty).
- EXC-GCD-2 CLOSED by 557-GCD2 (E2 per-category collapse): C++ GCD map keyed by StartRecoveryCategory (`SpellCaster.cpp:2111-2118`, `HasGCD` `:2120-2129`, `ResetGCD` `:2273-2283`); Rust now arms/gates per category (`cast.rs` map + gate, `unit.rs` `gcd_map`, legacy `gcd_until_ms` tracks map max for holdout staging + golden observability).
- EXC-GCD-3 CLOSED by 557-GCD3 (E3 haste clamp): C++ haste-scale + 1500ms clamp [1000,1500] (Player.cpp:21842-21851); Rust now matches (cast.rs GCD arm :739-770, haste `GetFloatValue(UNIT_MOD_CAST_SPEED)` at 1.12.1, gate exactly per C++; Lean `gcdDuration`/`gcdHasteApplies` + 11 pins; 1 oracle-true probe flip, 0 golden flips).
- EXC-GCD-4 CLOSED by JEF-558 GCD-4 (E4 map-update subtraction): C++ `gcd -= interval`, min 1 (Player.cpp:21856-21860); Rust now subtracts the pinned 100 ms oracle default (`MAP_UPDATE_INTERVAL_MS`, `cast.rs`), players-only, min 1, zero stays zero; Lean `gcdDuration` + `mapUpdateInterval` + 5 pins, goldens re-emitted.
- EXC-CD-5 CLOSED by JEF-558 CD-5 (E5 category=>GCD route): C++ SCF_COOLDOWN_IS_GLOBAL (= 0x2, `SpellDefines.h:1235`) re-arms GCD (Player.cpp:21974-21981); Rust `add_cooldowns` now emplaces the GLOBAL GCD the same way (plain path; item tail rides CD-8/CD-10 follow-ups, named residual); Lean `armGcdCategory` + `rearmAfterPlain` + 15 pins; sole flagged category is 351 (first-hand 1.12.1 `SpellCategory.dbc` read, 166 rows; Shoot 1485/5019/19881 all zero-recovery, so the route is unreachable on real data and pinned synthetically).
- EXC-GCD-6 CLOSED not-a-bug inside 557-GCD2 (E6 zero-base edge): filed claim FALSE first-hand — C++ records nothing for zero-time (`SpellCaster::AddGCD` returns on `!gcdRecTime` `:2111-2115`, `Player::AddGCD` returns on `gcdDuration < 1` `:21853-21854`); Rust agrees (`start_recovery_time > 0` gate); probe pins agreement (stays 0).
- EXC-GATE-7 CLOSED by 559 (E7 DONT_REPORT): C++ returns DONT_REPORT for aura-triggered or on-event spells on GCD/CD fail (Spell.cpp:5485,5502); Rust now matches (cast.rs spell-CD arm `byaura || on-event`, GCD arm `on-event` only; Lean `castGate`/Gate trio + iff + pins; 8 oracle-true golden flips inputs-identical, probes 559 + 414-L3/L3b to Failed(23) + 6-byte shape).
- EXC-CD-8 CLOSED by JEF-558 CD-8 (E8 double-mod): C++ mods exactly one of (rec,catRec) on all paths (Player.cpp:21933-21937); Rust plain `add_cooldowns` + fade `start_event_cooldown` now do the same (item path already did — verified first-hand, no change); Lean choosing in all three adds + restated hold theorems + 5 new pins (Cooldown 179->184); goldens re-emitted with the enumerated flip set (double-mod cat 8100->8000 raw + cdfloor cascade).
- EXC-CD-9 NARROWED by JEF-558 CD-8 (E9 post-mod floor): the saturation precedent stands for the SPELL half only (a recovery floored to 0 inserts no spell entry — C++ would wrap uint32, the project keeps saturation by prior agreement); the CATEGORY half now records the raw recovery whenever the mod selected the (floored) spell side, matching C++ `AddCooldown` (category branch always ran). Rust strictly safer on the spell half, faithful on the category half.
- EXC-CD-10 CLOSED by JEF-558 CD-10 (E10 ranged-slot + item-tail): C++ adds RANGEDATTACKTIME for USES_RANGED_SLOT spells without the EX2 no-reset bit when unforced (Player.cpp:21929-21931; forced takes the duration verbatim, permanent returns before, creatures ride Creature::AddCooldown with no such term); the shared tail re-arms the GCD for item casts too (Player.cpp:21974-21981). Rust spells/cooldown.rs now adds the ranged term on all three adds (plain add_cooldowns, item add_cooldowns_item, fade start_event_cooldown) and the item tail emplaces GLOBAL 133 the same way (player-only, flagged 351, recorded rec>0, preserve-active + scalar max). Lean rangedBonus/rearmAfterItem + 17 pins (Cooldown 184->201). Probes: banked 558-CD10 ranged-arm adopted + FLIPPED inputs-identical (RED-before live Some(1000), green Some(3000)); new item-tail probe green (GCD 2000; RED-before derived first-hand: the pre-fix item path performed zero GCD writes). Goldens: 0 cd flips (98 rows byte-identical), 0 gate flips (275 rows byte-identical).
- EXC-GATE-11 CLOSED by 560 (E11 scoping): C++ CD gate player-only + autorepeat-exempt; Rust gate keyed any caster guid pre-fix — the spell-CD arm is now player-only + autorepeat-exempt in Rust (`cast.rs`), Lean `castGate`/`gateSpellCooldown`/`gateGcdCooldown`, with creature + autorepeat pins in both seams.

Unresolved (JEF-308, U-series): U1 cooldown packet emission [JEF-335 verdict JEF-467: SPLIT — per-cast silence + login INITIAL_SPELLS confirmed pins; edge sends (309 starts, 176 equip, 308 switch/charm) filed as JEF-472]; U2 swing/cast/aura timers out of scope [JEF-335 verdict: retired-superseded, W3 seam landed SW/CS/AU rows]; U3 real-data check for E8 [JEF-335 verdict JEF-467: still open — needs data-holding machine, mechanism verified both sides]; U4 cooldown.rs:624-935 [JEF-335 verdict JEF-467: reconciled-close — state file verified; :624-683 CBT-12 covered, :685-708 remove_exhausted routine pin, :714-729 AU-3 input, :731-836 bot Host API out-of-scope, :844-873 GAT input, :875-936 P-GAT-8 covered; no new EXC/issue].

## Timers seam (W3)

Rust sources: swing timers `vmangos-rs/crates/mangos-map/src/ai.rs` (attack_timers [u32;2], :1985-1988, :2097-2099, :2773-2825, :2847-2857, spells/immunity.rs:503-523), cast timers `spells/cast.rs` (init :347-351, pushback :1377+:1420-1428, channel :1416+:1461-1467, tick :1500+:1543-1568, interrupt :1188-1199, range :2432+:2454-2490, drain :2464+:2491-2529), aura timers `spells/aura.rs` (tick :2863-2878, gate :2892-2893, refresh :2448-2463, sweep :2900-2905). C++ oracle: `vmangos/src/game/Objects/Unit.cpp`, `Spells/Spell.cpp`, `Spells/SpellAuras.cpp`, `Spells/SpellEntry.cpp` (JEF-316; paths corrected in W3-s2 to the files read).

| Req | Rust | C++ oracle | Lean def | Theorems | Axioms | DRT |
|-----|------|------------|----------|----------|--------|-----|
| SW-1 | decrement saturating_sub both timers (ai.rs:2097-2099) | Unit.cpp:303-310 conditional subtract (3 timers) | `AzerothSpec.Swing.tickTimers` over `Timer.tickNat` (`lean/AzerothSpec/Swing.lean`) | `tickTimers_*` + `mainReady/offReady_tickTimers_iff` in `lean/AzerothSpec/SwingTheorems.lean` (component equations, composition, exact/pred schedule boundaries, pair monotonicity; core `Timer.tickNat_*`) | clean (`TimerAxiomAudit.lean`) | W3-s4 green (swing-decrement 1999→1→0 + saturation; decrement verified on every tick step) |
| SW-2 | reset from BASEATTACKTIME, 0→2000 (ai.rs:2847-2857) | Unit.h:421 field nets; 2000 default (UnitDefines.h:73) | `AzerothSpec.Swing.swingTimeMs` + `updateMelee` resets + `swapReset` weapon-swap reset (`lean/AzerothSpec/Swing.lean`) | `swingTimeMs_*`, `updateMelee_*`, `updateAiStep_exact/pred_schedule` in `SwingTheorems.lean` (default/truncation, reset values, both-separate EXC-TMR-2-CLOSED pin, JEF-321 `updateMelee_offhand_independent` + both-unready/unarmed idle pins) + `swapReset_*` (main/off exact resets, out-of-combat + zero-Delay + ranged/other-slot keeps, hasted-scale pin) | clean (`TimerAxiomAudit.lean`, 344 timer theorems) | W3-s4 green + JEF-321 (swing-basic reset + 1999/1 boundary; swing-offhand both-ready same-tick EXC-TMR-2 + off-only/main-only independence steps; swing-trunc 1999.5→1999 + 0→2000; swing-reach out-of-range idle; swing-entry zero-main/keep-off EXC-TMR-5; PIN-321 independence pin) + JEF-561 (weapon-swap swing reset MAIN/OFF via `apply_weapon_swap_reset` at 6 equip sites, Delay*pct combat-gated; 2 probes RED-before 1500-vs-2000/1200-vs-1500 GREEN-after inputs-identical; 0 tmr/cd/gate golden moves; Timer 333->340; ranged residual EXC-TMR-1) + 495 (probe RED-before main-zeroed GREEN-after [1500,1500] kept-main; 2 oracle-true tmr flips inputs-identical on swing-entry: enter-new + enter-switch main 0->1234, off holds 567; 0 gate flips, 275 rows byte-identical; EXC-TMR-5 CLOSED for fresh entry, switch-victim off-hand delay named residual; Timer 340->341) + 496 (probe RED-before stays-0 GREEN-after [100,0] no-swing; 3 oracle-true tmr flips inputs-identical on swing-reach: steps 1-2 main 0->100, step 3 main 2000/swung->100/unswung on return to range, off holds 0; 0 gate flips, 275 rows byte-identical; EXC-TMR-6 NARROWED (out-of-range push-out landed, facing/cant-attack arms stay unmodeled, EXC-TMR-7 open); Timer 341->343) + 493 (probe RED-before stays-1500 GREEN-after 700 (precondition repaired: swings>=1); 0 tmr flips: re-emission byte-identical, parry stages no goldens; 0 gate flips, 275 rows byte-identical; EXC-TMR-3 NARROWED (Rust parry-haste landed, Lean step unmodeled); Timer 343 unchanged) + 542 (dual-wield probe rewritten: off-hand equip + per-recipient swing count (broadcast delivers per recipient); RED-before both-swing GREEN-after [2000,200] single-swing; switch probe new GREEN (off 0->1500 full, main untouched); 3 oracle-true tmr flips inputs-identical on swing-offhand/trunc: id6 off 1500->200 + offSwung true->false, id9 off 2000->200 + offSwung true->false, id10 off 1->200; 0 gate flips, 275 rows byte-identical; EXC-TMR-2 CLOSED (push-out + re-check; DRT hit + pin-list entry removed); 495 residual (1) CLOSED (switch now delays off-hand); Timer 343->344) + 494 (probe RED-before E0599-no-API GREEN-after legs 1/1/2 (queue 0/1/0, BASE reset 2000, normal swing preempted; off-hand tick never drains; queued pair drains as exactly two extras, no recursion); 0 tmr flips: re-emission byte-identical, no golden stages extras; 0 gate flips, 275 rows byte-identical; EXC-TMR-4 NARROWED (Rust extra-attack queue+drain landed on the main-hand swing, Lean step unmodeled); Timer 344 unchanged) + 474 (slot + main-only non-extra fire + suppression + death/interrupt cancel; probe RED-before instant-exec GREEN-after all legs a-d: queue Started hp 500, off/extra 0 GO slot kept, main fires 497->468 1 GO 0 white slot empty, re-queue Started + death clears; 0 tmr flips: re-emission byte-identical, next-swing stages no goldens (id173 verdict still allow, harness packet pin exempted — queue emits no cast-result, close rides fire); 0 gate flips, 275 rows byte-identical; Lean unmodeled, no EXC opened, no census change; Timer 344 unchanged) + 492 (Opt-3 scalar only: ranged_attack_timer u32 beside the melee pair, same-tick saturating decrement in update_ai + reset/ready helpers from the RANGEDATTACKTIME field; E0599 stub sharpened in-hunk: RED-before quoted, GREEN unhasted 2000->1998 same-tick as melee [0,1000]->[0,998], hasted reset 1500, zero reads ready; 0 tmr flips: re-emission byte-identical, no golden stages ranged timing; 0 gate flips, 275 rows byte-identical; Lean unmodeled (EXC-TMR-1/JEF-561 ranged residual home untouched), no auto-shot machine, no census change; Timer 344 unchanged) + 476 (kill clears GCD slot: `kill_unit` now interrupts the victim's preparing cast via the `cancel_cast` mirror (`Unit::SetDeathState` → `InterruptNonMeleeSpells(false)` → PREPARING `cancel` → per-category `ResetGCD`, `Spell.cpp:3632`); probe RED-before slot-persists/gcd-stays-1500/corpse-Started GREEN-after slot-gone/gcd-0/corpse-Failed(10); RED sharpened in-hunk: kill via `kill_unit` through the real kill path, faithful GCD arming on 91061 cat-1 map+scalar, unit-targeted corpse shape 91004 (bare 91001 routes caster-mode and cannot discriminate the alive gate); 0 tmr flips: re-emission byte-identical, no golden stages kill-with-armed-caster (sole killT row id104 kills a slot-less target); 0 cd flips: re-emission byte-identical, no kill actions staged; 0 gate flips: 275 rows byte-identical, kills install alive directly; Lean unmodeled (no death step in Cast/Cooldown), no EXC opened, no census change; Timer 344 unchanged) |
| SW-3 | haste rescale recompute pct (immunity.rs:503-523) | ApplyAttackTimePercentMod Unit.cpp:9740-9762 | `AzerothSpec.Swing.hasteFactor`, `hastePcts`, `refreshAttackTimes` (`lean/AzerothSpec/Swing.lean`) | `hasteFactor_*`, `hastePcts_*`, `hasteStep_*`, `rescaleSlot_*`, `refreshAttackTimes_*` in `SwingTheorems.lean` (factor bounds (0,1)/>1, positivity, antitonicity in amount, slot routing/skips) | clean (`TimerAxiomAudit.lean`) | W3-s4 green (haste-basic/routing/slow/ranged/zero exact-binary pct+field match; haste-apply-remove recompute-from-scratch; no-drift) + 546 (verify-first, no prod-code change: aura apply 140 amount-20 live 2000->1666.67 GREEN first-hand via `probe_tmr_546_ranged_haste`; removal + every non-aura route GREEN first-hand at bodies + runtime — 9/138/140/141 slot routing, equip/materialize Delay×pct slot-2, form-apply skip, cast ranged-ability consumer + non-ability independence, PPM/cooldown/damage readers, 492 tick/reset/ready, slow/zero arms; residuals named not verdicts: ranged swap-timer reset skipped → EXC-TMR-1/JEF-561 standing ruling, unshift mid-form edge → recorded snapshot class, 141 ammo-gate unreachable in prod; EXC-TMR-14 stays CLOSED — scaling present on all routes, cast half per 544; 0 tmr flips, 0 gate flips, census unchanged) |
| SW-4 | swing blocked while casts slot occupied (ai.rs:2805-2808) | IsNonMeleeSpellCasted Unit.cpp:392 (+SpellCaster.cpp:1727-1745) | `AzerothSpec.Swing.updateMelee` (`castOccupied` gate) (`lean/AzerothSpec/Swing.lean`) | `updateMelee_of_castOccupied` + all `updateMelee_*` gate branches in `SwingTheorems.lean` (cast slot blocks, timers untouched by the step) | clean (`TimerAxiomAudit.lean`) | W3-s4 green (swing-blocked-cast: occupied blocks, timers tick underneath; swing-stop death clears victim; creature AI-toggle/flee arm: theorems + code pin ai.rs:2811-2818 only) |
| CS-1 | cast-time base + scaling + init (cast.rs:701-776: ranked base `cast_time_ms_for_rank` + spellmod, post-mod haste/ranged scaling, ranged-slot +500, then remaining=total init) | ReSetTimer Spell.h:423 + prepare Spell.cpp:3532,3541 | `AzerothSpec.Cast.newCast` (+ `dbcCastTime`, `moddedCastTime`, `scaledCastTime`) (`lean/AzerothSpec/Cast.lean`; Rust `entry.rs:336-346`, `cast.rs:701-759`) | `dbcCastTime_*`, `moddedCastTime_*`, `newCast_fields` in `lean/AzerothSpec/CastTheorems.lean` (min floor branches, rank-carrying raw-cast-time monotonicity, init fields) | clean (`TimerAxiomAudit.lean`) | W3-s4 green (cast-init-tick/perlevel: total==row incl. 2000+100 per-level term; EXC-TMR-9/10/14 unscaled + ranged-haste-independent) + JEF-544 (probe RED-before rank-0-5000/unscaled GREEN-after inputs-identical 4800/2500/8000/5500 per :480-482 rank, :496-499 haste, :501-504 ranged pct, :508-509 +500; 0 tmr flips: re-emission byte-identical, traces thread neutral rank-0/factor-1 inputs; 0 gate flips: 275 rows byte-identical; coordinator repaired stale cl_tests ranged START 3000->3500 oracle-true; EXC-TMR-9/10/12/14 CLOSED, EXC-TMR-11/13 kept; Timer 344 unchanged, Gate 606 unchanged) + 545 (probe RED-before charges-3→2 GREEN-after charges-[3] out-0/applied-[] inputs-identical; 0 tmr flips: re-emission byte-identical, 155 rows, no zero-base flat cast-time mod staged (78 cast_step rows, 0 with base 0; schema carries no charges key); 0 cd flips: re-emission byte-identical, 98 cd_step rows, none zero-base-with-mods; 0 gate flips: 275 rows byte-identical; EXC-TMR-13 CLOSED in full, EXC-TMR-11 kept; Timer 344 unchanged, Gate 606 unchanged) |
| CS-2 | delay schedule 1000/800/600/400/200, count<5 (spells.rs:440-448) | Spell.h:525-526 | `AzerothSpec.Cast.nextDelay` (`lean/AzerothSpec/Cast.lean`) | `nextDelay_*` in `CastTheorems.lean` (1000/800/600/400/200 pins, delay bounds [200,1000], counter cap, 200 ms step-down) | clean (`TimerAxiomAudit.lean`) | W3-s4 green (cast-schedule full 1000/800/600/400/200 + capped 6th push at count 5) |
| CS-3 | pushback extend-to-total (cast.rs:1420-1428) | Spell.cpp:7554-7562 | `AzerothSpec.Cast.pushbackPreparing` over `Timer.extendCapped` (`lean/AzerothSpec/Cast.lean`) | `pushbackPreparing_*` + `delayAtDamage_preparing_*` in `CastTheorems.lean` over `Timer.extendCapped_*` (cap at total, effective delay = gain, full-remaining zero, first-hit/clamped pins) | clean (`TimerAxiomAudit.lean`) | W3-s4 green (cast-pushback-clamp: +1000 clamped at total eff 500, at-full zero-delay push) |
| CS-4 | channel shorten-to-zero (cast.rs:1461-1467, removal :2582-2589) | Spell.cpp:7586-7594 + :7618 → cancel :3646-3658 | `AzerothSpec.Cast.shortenChannelCast` over `Timer.shortenFloored` (`lean/AzerothSpec/Cast.lean`) + `AzerothSpec.Aura.removeHoldersByCasterSpell` (`lean/AzerothSpec/Aura.lean`, interrupted-end removal) | `shortenChannelCast_*` + `delayAtDamage_channel_shortened*` in `CastTheorems.lean` over `Timer.shortenFloored_*` (floor at zero, cut = loss, to-zero boundary, pins) + `removeHoldersByCasterSpell_*` + `shortenThenRemove_ended_pin` in `AuraTheorems.lean` (survivor characterization, decoy/other-caster pins, shorten-then-remove pin) | clean (`TimerAxiomAudit.lean`) | W3-s4 green + JEF-323 (cast-channel-shorten 3000→2000→1200; cast-channel-shorten-zero now carries a holder per unit + a decoy: 4 shortens, then shortened-ended removes the matching pair while the decoy survives; PIN-323) |
| CS-5 | resist roll modded+RESIST_PUSHBACK-100 > irand(0,99) (cast.rs:1348-1367) | Spell.cpp:7547-7552 + Util.h:110 roll_chance_i | `AzerothSpec.Cast.pushbackResistChance`, `pushbackResisted` (`lean/AzerothSpec/Cast.lean`) | `pushbackResistChance_identity`, `pushbackResisted_*` + resisted dispatch arms in `CastTheorems.lean` (strict boundary, chance ≤0 never / ≥100 always over the draw range, monotonicity) | clean (`TimerAxiomAudit.lean`) | W3-s4 green (cast-resist: no-flag / resist-100 / creature-caster ignored arms; roll-independent extremes only, middle chances by theorems + cast.rs:1366) |
| CS-6 | preparing tick decrement, fire at ≤0 (cast.rs:1543-1568) | Spell.cpp:4179-4208 | `AzerothSpec.Cast.tickPreparing` over `Timer.tickInt` (`lean/AzerothSpec/Cast.lean`) | `tickPreparing_*` in `CastTheorems.lean` (execute iff, exact-at/zero-left and one-short/one-left boundaries, zero-tick arms, execution monotonicity in diff) | clean (`TimerAxiomAudit.lean`) | W3-s4 green (cast-init-tick 1999→1→executed + empty-tick; cast-twophase prepare→execute) |
| CS-7 | triggered off-slot ticking (:2749-2771) | Spell.cpp:3605-3607 | `AzerothSpec.Cast.placement`, `updatePendingTriggered` (`lean/AzerothSpec/Cast.lean`) | `placement_*`, `updatePendingTriggered_*`, `delayedHitStep_*` in `CastTheorems.lean` (slot placement, absent-drop, due/casting singles) | clean (`TimerAxiomAudit.lean`) | W3-s4 green (cast-pending: triggered→pending, 999→1→executed, instant-triggered executeNow; EXC-TMR-11; absent-owner drop by theorems only) |
| CS-8 | channel timer = duration (:2402-2408) | Spell.cpp:5093 | `AzerothSpec.Cast.startChannel` (`lean/AzerothSpec/Cast.lean`) | `startChannel_*` in `CastTheorems.lean` (nonpositive/dead none, entry fields, counter carries over) | clean (`TimerAxiomAudit.lean`) | W3-s4 green (instant channels enter at start; cast-twophase timed→channel→natural; dead-caster/nonpositive arms by theorems only) |
| CS-9 | holder shorten + modulo realign (:1498-1539) | Unit.cpp:4196-4217 + SpellAuras.cpp:7236-7248,503-519 | `AzerothSpec.Cast.shortenTargets` + `AzerothSpec.Aura.delayAuraHolders` over `Timer.realignTimer` (`lean/AzerothSpec/Cast.lean`, `Aura.lean`) | `shortenTargets_*` in `CastTheorems.lean` + `shortenHolder_*`, `delayAuraHolders_*` in `lean/AzerothSpec/AuraTheorems.lean` over `Timer.realignTimer_*` (routing order, realign residue/bounds, permanent skip) | clean (`TimerAxiomAudit.lean`) | W3-s4 green (cast-channel-shorten: victim+caster shortened + modulo realign, decoy untouched EXC-TMR-15) |
| CS-10 | per-second drain, health never pays last, fizzle (:2491-2529) | SpellAuras.cpp:7146-7176 (ctor 6501) | `AzerothSpec.Cast.drainAmount`, `canPayDrain`, `updateChannel` over `Timer.perSecondStep` (`lean/AzerothSpec/Cast.lean`) | `drainAmount_*`, `canPayDrain_*`, `updateChannel_*` in `CastTheorems.lean` over `Timer.perSecondStep_*` (health strict/exact vs non-health exact/one-short, paid/fizzle/zero-drain pins, drain-before-decrement order, JEF-322 nodist drain pin) | clean (`TimerAxiomAudit.lean`) | W3-s4 green + JEF-322 (cast-channel-drain 999/1 clock boundary, pay-10, fizzle at 0; drain-health strict 10-vs-10 fizzle; cast-channel-nodist pay-10 at unlimited range) |
| CS-11 | channel range hostile x1.33 / else +1.25 (:2454-2490) | SpellAuras.cpp:7199-7218 | `AzerothSpec.Cast.channelToleranceRange`, `moddedChannelRange`, `updateChannel` (`lean/AzerothSpec/Cast.lean`) | `channelToleranceRange_*`, `moddedChannelRange_*`, `updateChannel_range/out` in `CastTheorems.lean` (x1.33/+1.25 branches, base monotonicity, at-range survives strict test, JEF-322 `updateChannel_noDistLimit_ticks` + `_ignores_distance` fixed-shape pins) | clean (`TimerAxiomAudit.lean`) | W3-s4 green + JEF-322 (cast-channel-range 11-in/12-out; range-exact 11.25-at survives/11.5-out; hostile 39/40 margin; nodist drain + far-100 range-skip PIN-322; dead-target interrupt) |
| AU-1 | periodic fire at ≤0 + anti-drift, ticks+=1 (aura.rs:2869-2878) | Aura::Update SpellAuras.cpp:528-546 | `AzerothSpec.Aura.tickEffect` over `Timer.periodicStep` (`lean/AzerothSpec/Aura.lean`) | `tickEffect_*` in `AuraTheorems.lean` over `Timer.periodicStep_*`/`periodicRun_*` (ticked iff, fresh exact/pred, at-most-one +1, deep-overshoot clamp, modulo anti-drift) | clean (`TimerAxiomAudit.lean`) | W3-s4 green (aura-periodic 1999/1 boundary + rearm; aura-overshoot within-period + deep clamp; inert non-periodic/dummy never tick) |
| AU-2 | duration gate above 0 only (:2892-2893) | SpellAuras.cpp:7140-7142 | `AzerothSpec.Aura.tickHolder` over `Timer.gatedTickInt` (`lean/AzerothSpec/Aura.lean`) | `tickHolder_*` in `AuraTheorems.lean` over `Timer.gatedTickInt_*` (expired iff, fixture 99/100 boundary pair, permanent freeze, expiry mono/anti) | clean (`TimerAxiomAudit.lean`) | W3-s4 green (aura-expiry 499→1→expired; aura-expire-tick + aura-short-duration tick-and-expire via heal delta; aura-permanent raw-0 and raw--1 freeze) |
| AU-3 | ACTIVATION_TIME then period (:2640-2665) | SpellAuras.cpp:7909-7914 + 7939 | `AzerothSpec.Aura.newEffectState` (`lean/AzerothSpec/Aura.lean`) | `newEffectState_*` + periodicity pins in `AuraTheorems.lean` (haunt/mod-regen/periodic/inert arms, full-period start) | clean (`TimerAxiomAudit.lean`) | W3-s4 green (aura-apply-shapes: haunt-5000, periodic, non-periodic-0, dummy-0, ACTIVATION-modded 2500, suppressed A12 EXC-TMR-25, timer-0-listed 8145 EXC-TMR-26) + JEF-463 fix (`MOD_REGEN` joins both periodic lists, 0->5000 default at apply+reload; timer/aura-stack goldens invariant — no 84 vectors; Rust-side pinned by fresh-food/reload/is-periodic tests) |
| AU-4 | ticks then back-to-front Expire sweep (:2900-2905) | Unit.cpp:2909-2936 | `AzerothSpec.Aura.updateUnitAuras`, `updateAuras` (`lean/AzerothSpec/Aura.lean`) | `tickHolder_expires_and_ticks_pin`, `updateUnitAuras_*`, `orphanSweep_*`, `sweepOrder_*`, `updateAuras_*` in `AuraTheorems.lean` (ticks before sweep, back-to-front [1,0], perm/length/mem + pairwise-descending, removal count sum) | clean (`TimerAxiomAudit.lean`) | W3-s4 green (aura-sweep expired set + survivors; orphan pre-pass removes before tick; expired/orphan sets compared, order by theorems + code order; aura-channeled-pass EXC-TMR-18) |
| AU-5 | refresh duration only (:2452-2454) | RefreshHolder SpellAuras.cpp:7223-7227 (duration half) | `AzerothSpec.Aura.refreshHolder`, `refreshFirst` (`lean/AzerothSpec/Aura.lean`) | `refreshHolder_*`, `refreshFirst_*` in `AuraTheorems.lean` (duration-only restore, effects/phase preserved EXC-TMR-21 pin, first-match only, length preserved) | clean (`TimerAxiomAudit.lean`) | W3-s4 green (aura-refresh duration restored, timer phase kept EXC-TMR-21) |
| AU-6 | ticks order casts-then-auras (map.rs:2877/2905) | _UpdateSpells Unit.cpp:2894-2936 | `AzerothSpec.Aura.mapTickPhaseOrder` (`lean/AzerothSpec/Aura.lean`) | `mapTickPhaseOrder_eq` in `AuraTheorems.lean` (swing < casts < auras) | clean (`TimerAxiomAudit.lean`) | W3-s4 green (phase-order via full Map::tick: executing cast blocks its tick's swing, applied aura ticks same tick) |

Cast pins revalidated post-W2b (revalidation child): all P-CS-1..11 CONFIRMED unchanged (line shifts only); PROVISIONAL lifted. Deltas D1-D7 (start ordering, slot-gate-before-GCD-gate, interrupt funnel, death-path GCD residue, charge-at-start timing, logout/despawn, TMR no-change) alter no pin statement.

Slice W3-s2 (timer model) landed the shared countdown core
`lean/AzerothSpec/Timer.lean` (unsigned saturating and signed
overshooting decrements, extend/shorten clamps, periodic
anti-drift rearm, per-second drain clock, gated duration step,
modulo realign; 21 core lemmas, audit in
`TimerAxiomAudit.lean` — 16 on [propext, Quot.sound], 5 on the
full set, zero forbidden axioms) plus total family definitions
for all 21 rows in `Swing.lean` / `Cast.lean` / `Aura.lean`, no
Mathlib imports. Timing inputs that Rust computes through
spell-mod scans, RNG, positions, or hash-map iteration arrive as
explicit arguments (collected sums, resist roll, distance,
unit list order), as in the cooldown seam. Two parity candidates
found while modeling, kept as-is for their own issues: (1) the
off-hand swing is gated on main-hand readiness (ai.rs:2819-2824
against Unit.cpp:395-428 independent hands); (2) an
unlimited-range channel on another unit freezes — the
no-distance-limit branch returns before drain and decrement
(cast.rs:2467-2469 against SpellAuras.cpp:7199-7201). Family
theorems W3-s3, traces W3-s4, gate extension W3-s5.

Slice W3-s3 (timer theorems) landed 301 theorems over that model
in `TimerTheorems.lean` (74: exact/pred scheduling for `tickNat`
and `tickInt`, extend/shorten clamp algebra, periodic anti-drift
including the modulo-period congruence and the iterated
`periodicRun` exact schedule, drain-clock and gated-duration
boundaries), `SwingTheorems.lean` (48), `CastTheorems.lean`
(101), and `AuraTheorems.lean` (78) — the full build prints 322
audited timer theorems including the 21 W3-s2 core lemmas.
Axiom audit (`TimerAxiomAudit.lean`, `#print axioms` for all
322): 92 on the full set [propext, Classical.choice, Quot.sound],
113 on [propext, Quot.sound], 72 on [propext], 45 on none. No
theorem assumes anything about unverified Rust/C++ code; all
`EXC-TMR-*` stay named and unclosed. The two W3-s2 parity
candidates are proven as modeled, not smoothed:
`updateMelee_offhand_gated_by_main` (off-hand needs a main swing)
and `updateChannel_frozen_noDistLimit` (unlimited-range channel
never drains or finishes). No new parity candidates surfaced
while proving. Traces are W3-s4, gate extension W3-s5.

Timer named exceptions (JEF-316; never silent drift): EXC-TMR-1 no ranged timer/auto-shot; -2 no 200ms main/off separation; -3 no parry haste; -4 no extra-attack queue; -5 offhand arming inverted on combat entry; -6 no DelayAutoAttacks; -7 no facing gate; -8 creature offhand dead; -9 no UNIT_MOD_CAST_SPEED; -10 no ranged-slot +500ms; -11 triggered keeps DBC cast time; -12 no rank cast-time term; -13 flat mods consume charges on zero-base casts; -14 no ranged-haste scaling; -15 channel pushback single-target + no dynobj; -16 immediate channel-field reset; -17 channel duration at execute vs prepare; -18 channeled holders in general pass; -19 zero-duration gives permanent; -20 no sub-200ms→300ms clamp; -21 refresh keeps periodic timers; -22 no combo duration scaling; -23 no heartbeat break; -24 death over-strip + corpse freeze; -25 modded duration at ≤0 suppresses; -26 totem/trap passive timer-0 exception missing; -27 expire-mode combo removal missing.

Unresolved: U4 movement-interrupt path [JEF-335 verdict JEF-467: NEW EXC over-cancel, filed JEF-473; triggered off-slot immune confirmed pin; 473 slice (T2): triggered exemption landed (apply_movement_impl skips cancel when slot.triggered per Spell.cpp:4152; restaged probe GREEN survives=>true; 0 flips all goldens; Lean unmodeled, no census change) — channeled/MOVEMENT-flag/drift/timer arms stay open]; U5 next-melee-swing queue [verdict: NEW EXC no-queue, filed JEF-474; distinct from EXC-TMR-4]; U6 totem pulse ownership [verdict: confirmed PIN]; U7 non-channeled manaPerSecond DBC scan [verdict: still open — needs data machine]; U8 equip-time reset [verdict JEF-475: equip on-use 30s lockout LANDED, store + gate (SMSG_ITEM_COOLDOWN send stays JEF-472); swing-no-reset PIN narrowed per claim-2 split, holds only for non-weapon/out-of-combat equips (weapon-swap swing reset filed JEF-561)]; U-R1 C++ death-cancel GCD [verdict: filed JEF-476]; U-R2 C++ GCD-mod charge timing [verdict: filed JEF-477; 477 pins-close (T2, fork A): cooldown-start engagement pin GREEN (charges [2] kept, Started, coordinator-verified) — stays OPEN, exactly: (1) GCD consumption still replaces by GCD category rather than the unmodified cooldown; (2) spellmod charges: only this cooldown-start pin consumed one charge, GCD-start charges not examined; (3) duration-start, cancel-sweep, Grace arms still unverified, engine probes never staged. No fix; fix sites cast.rs/cooldown.rs untouched]. Parity-bug candidates for own issues: TMR-1,3,4,5,6,19,21,22,24.

Slice W3-s4 (timer traces) landed 151 golden steps
(`lean/goldens/tmr.jsonl` via `oracle timer-trace`) over
`swing_step` / `haste_step` / `cast_step` / `aura_step` /
`phase_step`, replayed green at every step including boundaries
by `vmangos-rs/crates/mangos-map/src/timer_trace_tests.rs`
(in-crate, production unchanged). Behavioral pins: EXC-TMR-1/2/5/6/7
(swing structure, same-tick, entry, no push-out, victim behind),
-9/10/14 (cast time unscaled), -11 (triggered pending), -15
(shorten routing + decoy), -18/19/20/21/25/26 (aura arms),
schedule purity (-3/-4), corpse freeze (-24); JEF-321/322 proven as
pins. Compared as sets (order by theorems): sweep/orphan removal
order. By theorems + code pins only: resist middle chances (RNG),
pending absent-owner drop, dead-caster/nonpositive channel entry,
creature AI-toggle melee block, rank cast-time term (no chain
data), zero-base charge drop, duration read point, combo arms,
heartbeat absence, channel field-reset visibility, death over-strip
(death seam). New finding for its own issue (not fixed, not
smoothed): on shortened-to-zero the model keeps shortened holders
while Rust `end_channel(interrupted=true)` removes them
(cast.rs:1461-1467 → :2577-2584); the DRT pins the holder-free end
only. Gate extension is W3-s5.

JEF-321 closed the W3-s2 off-hand gating parity candidate: Rust
`update_melee_attacking` (ai.rs:2758) now arms `main_ready` and
`off_ready` independently and idles only when both hands are
unready or the victim is out of reach, matching C++
`Unit.cpp:395-428`; the redundant second reach check in the
off-hand arm folded into the single upfront check. Lean
`updateMelee` models the fixed shape (divergence history kept in
its doc comment); the `updateMelee_offhand_gated_by_main` pin was
replaced by `updateMelee_offhand_independent` (off-only swing
resets the off timer, leaves main untouched) plus
`updateMelee_of_both_unready` and
`updateMelee_of_unarmed_off_ready` idle pins (324 timer theorems,
axiom audit clean). Goldens: only `swing-offhand` steps 1-2
changed (off-only [500,1500], then main-only [2000,1000]; 151
steps total). DRT PIN-321 now proves independence, and the
focused `offhand_swings_while_main_on_cooldown` test fails
before / passes after.

JEF-322 closed the W3-s2 unlimited-range channel freeze parity
candidate: Rust `update_channel` (cast.rs:2454-2497) now skips
only the range re-check under `CHAN_NO_DIST_LIMIT` while the
per-second drain and the remaining-time decrement still run,
matching C++ (`SpellAuras.cpp:7140-7176` decrements duration +
drain clock before the `:7199-7201` unlimited-range return,
which skips just the distance test). Lean `updateChannel`
models the fixed shape (divergence history kept in its doc
comment; the `frozen` field stays, always `false`, so a
regression still emits a `frozen` outcome); the
`updateChannel_frozen_noDistLimit` pin was replaced by
`updateChannel_noDistLimit_ticks` (due drain pays, remaining
5000→3500) and `updateChannel_noDistLimit_ignores_distance`
(distance 1000 steps exactly like 0) over a new
`nodistDrainInputs` fixture (325 timer theorems, axiom audit
clean). Goldens: `cast-channel-freeze` became
`cast-channel-nodist` (T12 gained a 10-mana per-second cost in
both `fxT12` and the Rust row; steps drain 100→90 then tick at
dx 100, far past the 1.25 friendly tolerance; 152 steps total).
DRT PIN-322 now proves drain+decrement, and the focused
`nodist_channel_drains_and_decrements` test fails before /
passes after.

JEF-323 closed the W3-s4 with-holders finding (shortened-to-zero
kept shortened holders in the model while Rust removed them):
Rust `delay_channel` (cast.rs:1459-1491) was already right — it
shortens the holders, then `end_channel(interrupted=true)`
(:2574-2589) removes the matching pair, matching C++
(`DelayedChannel` shortens then interrupts, Spell.cpp:7598-7618;
`cancel` strips the hit targets' auras, :3646-3658, plus
`SendChannelUpdate(0, true)`), so only the Lean side changed.
New `Aura.removeHoldersByCasterSpell` models the removal
predicate (divergence history kept in its doc comment);
`castPush` applies shorten-then-remove on the `shortenedEnded`
arm. Seven new theorems (`removeHoldersByCasterSpell_*`
characterization + decoy/other-caster pins +
`shortenThenRemove_ended_pin`; 332 timer theorems, axiom audit
clean: 2 propext-only, 1 propext+Quot, 4 none). Goldens:
`cast-channel-shorten-zero` gained 3 fab steps (a holder per
unit + a decoy; 155 steps total); step 8 ends holder-free
except the decoy. DRT PIN-323 proves removal + decoy survival,
and the focused `shortened_channel_to_zero_removes_holders`
test locks the Rust side (it passes throughout — Rust was
already right; the DRT trace extension is the
fails-before/passes-after leg).

## Combat chance formulas (JEF-324)

Rust sources: `vmangos-rs/crates/mangos-map/src/spells/damage.rs`
(hit/crit/resist), `spells/cast.rs` (resist roll, reflect, melee dispatch,
pushback), `spells.rs`, `ai.rs` (white swing), `spells/cooldown.rs` + entry
(spellmods), `procs.rs`. C++ oracle: `StatSystem.cpp`, `Unit.cpp`,
`SpellCaster.cpp`, `Spell.cpp`, `SpellAuras.cpp`, `SpellMgr.cpp`
(JEF-336; key below).

| Req | Rust | C++ oracle | Lean def | Theorems | Axioms | DRT |
|-----|------|------------|----------|----------|--------|-----|
| CBT-1 | weapon hit chance D:587-622, fit gate D:468-500 | StatSystem.cpp:473-496 (player) / :949-968 (creature), Item.cpp:939-967, Player.cpp:8464-8493 | `equippedWeaponFits`, `attackSlot`, `weaponHitChance` | combat thms | combat audit | JEF-339 green: `swing_hit` (12: fits/unfits/empty/creature/offhand/decoy/multi/negative) + `weapon_fit` (13: slots, class/sub/inv, noitem, creature) |
| CBT-2 | white-swing hit A:2589-2621 | Unit.cpp:2613-2689 | `meleeMissChance` | combat thms | combat audit | JEF-339 green: `melee_miss` (24: clamp-hi/lo, deep/shallow + 10/15 boundaries, dual, lowlevel, bonus auras incl. neg184, player-arm, uphill) |
| CBT-3 | melee-spell miss D:2466-2517 | SpellCaster.cpp:321-372 | `meleeSpellMiss`, `meleeSpellHitChance` | combat thms | combat audit | JEF-339 green: `melee_spell_hit` (30: always, clamp-hi/lo, deep + 10/15 boundaries, sitting/stand7, weapon fit/nofit, aura184/185 ±ignored, decoy, mods, ignore-mods, creature) |
| CBT-4 | melee-spell outcome A:3161-3304 | SpellCaster.cpp:375-491 + Unit.cpp:2515-2533 | `meleeSpellOutcome`, `spellBlockChance100` | combat thms | combat audit | JEF-339 green: `melee_spell_outcome` (124: band edges incl. cb-edges, behind pve/pvp/creature, canparry/canblock + flag gates, ranged ±behind, sitting, mech ±mismatch, coins, composed) |
| CBT-5 | magic hit D:2373-2450 | SpellCaster.cpp:516-601 | `magicHitChance100`, `magicOutcome` | combat thms | combat audit | JEF-339 green: `magic_hit` (59: always, clamp-hi/lo, kink3, diff0/1/2, floor22, steep, mech ±mismatch, debuff ±mismatch, mods, ignore-mods, creature, vic186 ±unmasked, aoe-*) |
| CBT-6 | binary S:519-542 | SpellMgr.cpp:3173-3226 | `spellIsBinary` | combat thms | combat audit | JEF-339 green: `mag-binary-*` (26 pins in `magic_hit`: auras 7/12/14/22/25/26/27/33/67, clamphi/lo, id/id2, interrupt, knockback, melee, phys, pvp, scales, vuln, zerores) + `rd-binary-skip/vuln` |
| CBT-7 | AoE ids E:357-362 | SpellEntry.h:374-398 + SpellDefines.h | `isAreaEffectTarget`, `isAreaOfEffectSpell` | combat thms | combat audit | JEF-339 green: `area_target` (74: all 15 true ids 7/8/15/16/20/24/28/30/31/33/34/37/52/56/61 + false incl. 100/255/1000) |
| CBT-8 | resist D:2216-2245 | SpellCaster.cpp:603-646 | `spellResistChance` | combat thms | combat audit | JEF-339 green: `resist_damage` (20: buckets, interp, clamp-hi, vuln ±clamp, innate hi/neg/zero, masked22, player-noinnate, zero, ex4-skip, dot-exempt/tenth, binary-skip/vuln) + JEF-449 fix (caster divisor, C++ adjudicated caster-effective at bodies; id604 mag-binary-vuln flips resist -1/4 -> -15/52, hit100 3500 -> 3607; all `resist_damage` invariant) |
| CBT-9 | partial table S:547-621 (31 rows) | Unit.cpp:1789-1831 + :2536-2598 | `partialResistRow`, `partialResistOutcome` | combat thms | combat audit | JEF-339 green: partial rows via `resist_damage` buckets (`rd-bucket-0/25/50/75`) + interp (`rd-interp-0/75`) |
| CBT-10 | resistance D:2263-2272 | Unit.h:393 + StatSystem.cpp:116-125 | `unitResistance` | combat thms | combat audit | JEF-339 green + JEF-448 (patch-1.9 floor; all 6 `resist_read` invariant: armor, field-only, masked/unmasked, multi, decoy, negative) + JEF-517 fix (holy reads 0 for every victim kind before composition+clamp, the `:120`/`:748` ternaries as a read gate; Lean `unitResistance`/`composedResistRead`/`rustResistanceRead`/`rustResistChance` gain the school input; `resist_read` 6 -> 9 with `res-holy-masked/field/unmasked`, 6/6 old vectors content-invariant; derived `resist_chance` goldens byte-identical at representative fire) |
| CBT-11 | crit intellect unit.rs:853-915 (store update) + roll D:2549-2570 (mod-over-store order) | Unit.cpp:2831-2864 | `critData`, `spellCritFromIntellect`, `rustSpellCritPercent` | combat thms | combat audit | JEF-339 green: `spell_crit_pct` (26: classes 0-11 + clamp12/255, creature ±modsskip, level1/60, floors, mods, aura52, negfinal) + `damage_crit` (14: gates, rolls, 52, mods7, creature, level1) + `heal_crit` (11: gates, noclassgate, rolls, 52, mods7, creature, level1); vectors plant production int words and replay through the maintained store (DRV-14, goldens byte-identical) |
| CBT-12 | spellmod E:743-745 + cooldown.rs:564-681 | Player.cpp:22149-22199 + :17493-17509 + :17641-17657 | `ModSums`, `spellModApply`, `moddedValue` | combat thms | combat audit | JEF-339 green: `mod_apply` (13: zero/flat/pct/composed incl. negatives) + `spell_mod` (4: nosource, twoflat, twopct, combined) + per-vector mod scans (decoy-op, nomatch-fam/mask, ignores, creature) |
| CBT-13 | reflect C:2109-2119 | SpellCaster.cpp:198-211 + Spell.cpp:1118-1146 | `isReflectableSpell`, `reflectChance`, `reflectOutcome` | combat thms | combat audit | JEF-339 green: `dispatch` reflect arms (reflect-yes/no, melee-noreflect, reflectability gates via immune/noimm/positive/melee/ranged/none) |
| CBT-14 | pushback C:1334-1366 | Spell.cpp:7535-7584 | `pushbackResistChance`, `pushbackResisted` | combat thms | combat audit | JEF-339 green: `pushback` (14: base/flat/pct delay + resist, always, ignore, cancel + cancel-order, trunc, creature, nopush, pb-149-*) |
| CBT-15 | white bands A:2871-2970 | Unit.cpp:2206-2414 | `whiteOutcome` (+ band widths) | combat thms | combat audit | JEF-339 green: `white_outcome` (244: crush ±edge/zero, glance ±cap/pvp/zero, block player/small/no-block, miss clamp/zero, crit-field, evade, casting ±player, dual, totem, lowlevel, player-vic) + JEF-512 fix: `white_outcome` (254: prior 244 unmoved + `white-elemblock` 10, FIRE-template attacker, block band out, block-band rolls crit) |
| CBT-16 | m_modSpellHitChance live-sum | SpellAuras.cpp:4907 + Unit.cpp:142 | `magicHitChance100` (attackerSpellHit input) | combat thms | combat audit | JEF-339 green: `mag-att55/att55-neg/clamp-hi` in `magic_hit` (aura-55 live-sum +6/-3/+10 into clamp) |
| CBT-17 | standing UEnt:912-914 | Unit.cpp:9351-9355 | `isStandingUp` | combat thms | combat audit | JEF-339 green: `standing` (10: down, up-0, up-7) |
| CBT-18 | arc P:2087-2101 | Object.cpp:1803-1828 | extraction `fromBehind` Bool (`MeleeSpellInputs`) | combat thms | combat audit | NOT diffed (honest gap): no Lean arc model; facing fixture-asserted (front) in `melee_spell_hit/outcome` + nested melee of `dispatch`/`heal_crit` |
| CBT-19 | ALWAYS_HIT D:2473-2475/D:2380 | SpellCaster.cpp:391 + :518-519 | `meleeSpellHitChance`, `magicHitChance100` (alwaysHit) | combat thms | combat audit | JEF-339 green: `hit-always` (`melee_spell_hit`) + `mag-always` (`magic_hit`) + `pb-always` (`pushback`) |

Combat named exceptions (JEF-336; never silent drift): EXC-CBT-1 no skill
system (level*5 always); -2 no boss +3; -3 white sitting missing; -4 white
behind missing; -5 spell crit wrong aura + missing terms; -6 CLOSED
(penetration aura 123 now summed live into the resist chance on
the `resist_damage` path, `rd-pen*` vectors; `magic_hit` still
fixes 0 — no pen input there yet); -7 melee-spell crit absent;
-8 CLOSED by the magic auto-hit fix (was: dead/`IGNORE_RESISTANCES`/
`NO_SPELL_DEFENSE` gates absent on the magic path, `none`-class and
self casts rolled; now the gates run pre-roll in C++ order per
`SpellCaster.cpp:493-504`, `none` class hits per `:215-216`, self
casts hit per `:179-180`; Lean `spellHitDispatch` gains the
victimAlive/ignoreResist/noDefense inputs +
`spellHitDispatch_magic_gates`/`_self`/`_none_class` pins,
`dispatch` 25 -> 30 with 5 miss-band trap vectors, 25/25 old
vectors output-invariant);
-9 CLOSED by the evade-gate fix (was: spell EVADE gate absent at launch;
now the gate runs first in the victim loop per `SpellCaster.cpp:169-171`
— creature + `is_in_evade_mode`, no self exclusion, miss byte 6 —
with the delayed-landing arm already present; Lean `spellHitDispatch`
gains the evading input + `spellHitDispatch_evading*` priority pins,
`dispatch` 19 -> 25 with `disp-evade-*` 6, 19/19 old vectors
output-invariant); -10 creature avoidances ignore auras+stun;
-11 melee crit omits victim auras; -12 CLOSED by the 512 fix (was:
elemental mob melee blockable; now the attacker-school conjunct
on the shared DRV-23 `melee_damage_school` thread refuses the
white block band for elemental creature melee (`Unit.cpp:2343`),
pets/players still block via the NORMAL carve-out, and
`melee_spell_outcome` is untouched — the C++ melee-spell block
path has no school gate; Lean `WhiteInputs`/`WhiteCase` gain the
school input through the kept `excCbt12CppMeleeBlockable`
contrast, `whiteOutcome_band_thresholds` unmoved,
`whiteOutcome_elemblock_pins` added, 10 `white-elemblock`
vectors green with 244/244 old white vectors unmoved);
-13 crushing flags (pets crush, no ALWAYS/NO_CRUSHING); -14 target-agnostic
positivity; -15 GO-caster reflect hits caster; -16 float edges (f32
hundredths, band order, block coin domain — model ints in Lean);
-17 SPLIT (slot half SUPERSEDED by EXC-DRV-12, closed — the 83/142/101/143
slots compose at the Rust read now; holy half CLOSED by the 517 fix — holy
reads 0 for every victim kind before composition+clamp, the universal
`:120`/`:748` gate; REMAINDER open as accepted variance: C++ refreshes the
field while Rust composes at read, no rework scheduled — full rework is a
maintained 4-slot x 7-school group project; U6 DBC holy-bit scan still
owned here, needs a data machine); -18 missing
per-effect mechanic roll; -19 attackerWeaponSkill gate unmodeled;
-20 creature virtual-item weapon fit unmodeled.

Unresolved: U1 AoE-victim liveness [verdict: CLOSED by the 478 fill fix — party/raid fill dead-inclusive (C++ `FillRaidOrPartyTargets` :8229 has no alive check; Rust `usable` := !hostile, pets ride the same arm) with the 486/564 execute gates as backstop (dead fills, takes nothing: aura/damage/heal/energize/threat legs green end-to-end through fill+execute); cast-side dead-target-spell exception adjudicated in (`Spell.cpp:5706` `CanTargetDeadTarget`, rez-corpse path untouched); Lean `ExecuteGate` gains fill preds + `fill_exec_dead_compose` (6→9 theorems); threat goldens 0 flips 5 adds (`live-fill-*`, deadmember/deadcaster must-trip 2/5 pre-fix); script-row pins held per triage; GO-caster fallback push stays a named needs-data residual]; U2 NORMAL-school MAGIC spell in DBC [verdict: open-data, mechanism PIN, no issue]; U3
creature MOD_HIT_CHANCE with EquippedItemClass [verdict: open-data, EXC-CBT-20 owns]; U4 BLOCK_CRIT reachability [verdict: PIN dead-arm parity];
U5 percentage field maintenance [verdict: CLOSED by the cascade fix — the five fields refresh on every level/stat/skill/equip/aura trigger with the C++ `StatSystem.cpp:505-631` arms (0.04/pt deltas, aura-totals seam, parry/block gates); targeted Rust tests probe_drv5 + 4 drv5_* green, Lean `combatPercentages` extended + `playerRefreshOrder` gains the phase]; U6 resistance aura DBC usage [verdict: open-data, EXC-CBT-17 owns]; U7 level-0
caster reachability [verdict: PIN unreachable-by-construction].

## Aura stacking and exclusivity (JEF-325)

Inventory JEF-345 (t17m): 19 pins P-AUR-1..19, 26 divergences EXC-AUR-1..26 (+ EXC-AUR-27 named at U-AUR-4; + EXC-AUR-28 CLOSED by JEF-575).
Verdict: submodels (StackGate verdict pipeline + mode-indexed RemovalFunnel;
DoseStack built, EXC-AUR-1 closed). R = aura.rs unless noted.

| ID | Rust | C++ | Lean def | Theorems | Axioms | DRT |
| P-AUR-1 | same-spell diff-caster channeled skip :2233-2235 | Unit.cpp:3378-3380 | `AzerothSpec.StackGate.scanOne` (same-spell arm) via `stackGate`/`gateStep` (`lean/AzerothSpec/StackGate.lean`) | `scanOne_same_spell_channeled` (`StackGateTheorems.lean`) | clean (`AuraStackAxiomAudit.lean`) | `apply-channeled` s1-2: cross-caster channeled pair lands fresh+fresh. Finding: match. |
| P-AUR-2 | SEPARATE_AURA_PER_CASTER skip :2236-2241 | Unit.cpp:3382-3383 | `AzerothSpec.StackGate.scanOne` + `customSeparateAuraPerCaster` (`lean/AzerothSpec/StackGate.lean`) | `scanOne_same_spell_separate`, `scanOne_same_spell_separate_bits` (`StackGateTheorems.lean`) | clean (`AuraStackAxiomAudit.lean`) | `apply-separate` s1-2: cross-caster custom-bit pair lands fresh+fresh. Finding: match. |
| P-AUR-3 | same-spell DoT-stack list + ENERGIZE/ex3 gate + held/new presence per index :4010-4064 | Unit.cpp:3390 + :3396-3415 | `AzerothSpec.StackGate.sameSpellReplaces` (held-fx input) + `dotStackAuras` + `presentEffectSlots` (`lean/AzerothSpec/StackGate.lean`) | `sameSpellReplaces_*`, `sameSpellReplaces_held_absent_pins`, `sameSpellReplaces_none_new_pin`, `sameSpellReplaces_trigger_pin`, `sameSpellReplaces_ex3_default_pin`, `sameSpellReplaces_area_party_pin`, `sameSpellReplaces_area_unbuilt_coexists_pins`, `sameSpellReplaces_area_persistent_coexists_pin`, `dotStackAuras_record`, `scanOne_same_spell_replaces`/`_stacks` (`StackGateTheorems.lean`) | clean (`AuraStackAxiomAudit.lean`) | `apply-samespell-replace` s2 (buff displace), `apply-dot-coexist` s3 (DoT fresh), `apply-energize` s2 (no-ex3 displace) + s4 (ex3 fresh), `apply-partial` s2 (effect-less held now coexists: displace->fresh flip), `apply-trigger-displace` s2 (trigger pair displaces: 11->10 allow-list), `apply-area-displace` s2 (PARTY pair displaces: area-family guard). Finding: match. |
| P-AUR-4 | trigger-link mutual skip :2277-2288 | Unit.cpp:3632-3644 | `AzerothSpec.StackGate.scanOne` + `triggersOf` (`lean/AzerothSpec/StackGate.lean`) | `scanOne_trigger_new_to_held`, `scanOne_trigger_held_to_new`, `triggersOf_pin` (`StackGateTheorems.lean`) | clean (`AuraStackAxiomAudit.lean`) | `apply-trigger` s2 (new-triggers-held skip) + s3-4 (held-triggers-new survives while the same-spell pair displaces). Finding: match. |
| P-AUR-5 | passive per-caster rank gate :2291-2302 | Unit.cpp:3647-3666 | `AzerothSpec.StackGate.scanOne` (passive gate, `BlockReason.passiveRank`) + `compareAuraRanks` (`lean/AzerothSpec/StackGate.lean`) | `scanOne_passive_diff_caster`/`_unchained`/`_weaker_blocks`, `compareAuraRanks_*` (`StackGateTheorems.lean`) | clean (`AuraStackAxiomAudit.lean`) | `apply-passive` s2 (diff-caster skip) + s4 (`block:passiveRank` via an unshaped chained new spell; buff-shaped pairs preempt at the chain compare). Finding: match. |
| P-AUR-6 | spec per-target/per-caster displace + tables entry.rs:1501-1597 | SpellEntry.h:109-172, SpellEntry.cpp:171-218 | `AzerothSpec.StackGate.isSingleFromPerTarget`, `isSingleFromPerTargetPerCaster`, `compareSpellSpecificAuras`, `scanOne` (`lean/AzerothSpec/StackGate.lean`) | `isSingleFromPerTarget_*`, `isSingleFromPerTargetPerCaster_*`, `compareSpellSpecificAuras_*`, `scanOne_seal_displaces_pin`, `scanOne_blessing_pins`, `scanOne_snare_pins`, `scanOne_specRank_pin` (`StackGateTheorems.lean`) | clean (`AuraStackAxiomAudit.lean`) | Seal swap (`apply-seal` s2), snare weak-block/strong-displace + duration tiebreak (`apply-snare` s2/s4, `apply-snare-tiebreak` s2-3), blessing same-caster displace (`apply-blessing` s2), per-target sweep (`apply-classes` s1-10). Finding: match. |
| P-AUR-7 | cross-caster rank strongest-wins :2325-2333 | Unit.cpp:3741-3760 | `AzerothSpec.StackGate.isSingleRanksPerTarget` + `scanOne` (`BlockReason.crossRank`) (`lean/AzerothSpec/StackGate.lean`) | `isSingleRanksPerTarget_*`, `scanOne_crossRank_pins` (`StackGateTheorems.lean`) | clean (`AuraStackAxiomAudit.lean`) | `apply-specranks` s5 (cross-caster chained stronger displaces) + s6-7 (`block:crossRank`/`block:specRank` via an unshaped chained curse pair). Finding: match. |
| P-AUR-8 | cross-caster buff-rank replace :2369-2405 | Unit.cpp:3769-3786 via SpellMgr.cpp:1203-1207 | `AzerothSpec.StackGate.chainRankCompare` + `isRankReplacementShaped` + `displaceSpells` in `gateStep` (`lean/AzerothSpec/StackGate.lean`) | `chainRankCompare_*`, `isRankReplacementShaped_*`, `gateStep_of_buff_block`, `gateStep_block_after_strip_pin` (`StackGateTheorems.lean`) | clean (`AuraStackAxiomAudit.lean`) | `apply-buffrank-block` s2, `apply-buffrank-displace` s2, `apply-strip-block` s3 (lowers stripped, then `block:snareStrength`), `chain-cmp` s1-6 (lowers, higher, unshaped + unchained negatives). Finding: match. |
| P-AUR-9 | HoT-per-target promotion :2189-2193+2304 | Unit.cpp:3594-3599+3713-3714 | `AzerothSpec.StackGate.hasHot` promotion in `scanOne` (`lean/AzerothSpec/StackGate.lean`) | `hasHot_pins`, `scanOne_hot_promotion_pins` (`StackGateTheorems.lean`) | clean (`AuraStackAxiomAudit.lean`) | `apply-hot` s2 (promoted displace) + s3 (weaker `block:specRank`) + s4 (unchained coexist). Finding: match. |
| P-AUR-10 | dmg-DoT cross-caster coexist (no gate fires) | Unit.cpp:3762-3766 | `AzerothSpec.StackGate.stackGate` = `Verdict.fresh` (no `scanOne` arm fires; `sameSpellReplaces` false) (`lean/AzerothSpec/StackGate.lean`) | `scanOne_dot_coexists_pins`, `stackGate_coexist_pins`, `gateStep_landed_no_conflict`, `applyAura_landed_no_conflict`/`_pair_unique` (`StackGateTheorems.lean`) | clean (`AuraStackAxiomAudit.lean`) | `apply-dot-coexist` s2-3 (DoT beside a buff, then same-spell coexist). Finding: match. |
| P-AUR-11 | remove-by-(caster,spell) :2344-2361 | Unit.cpp:3817-3831 | `AzerothSpec.RemovalFunnel.removeByCasterSpell` (`lean/AzerothSpec/RemovalFunnel.lean`); survivors `AzerothSpec.Aura.removeHoldersByCasterSpell` (CS-4) | `removeByCasterSpell_mem`, `removeByCasterSpell_survivors_base` (cross-model CS-4 agreement) (`RemovalFunnelTheorems.lean`) | clean (`AuraStackAxiomAudit.lean`) | Displacement through the private singular (`apply-samespell-replace` s2) + the cast.rs twin order relationship (`remove-pair-twin` s4: survivors agree, removed reversed). Finding: match. |
| P-AUR-12 | remove-all-by-spell loop :2069-2079 | Unit.cpp:3914-3928 | `AzerothSpec.RemovalFunnel.removeAllBySpell` (`lean/AzerothSpec/RemovalFunnel.lean`) | `removeAllBySpell_mem`, `displacement_pins` (`RemovalFunnelTheorems.lean`) | clean (`AuraStackAxiomAudit.lean`) | `remove-spell` s4 (multi-caster incl. non-cancelable removed, other spell stays). Finding: match. |
| P-AUR-13 | funnel shape :1848-2033 | Unit.cpp:4023-4084 | `AzerothSpec.RemovalFunnel.removeAtMode`/`removeAt` + `removeCore` + `eventConversions` (CD-9, consumer `AzerothSpec.Cooldown.startEventCooldown`) (`lean/AzerothSpec/RemovalFunnel.lean`) | `removeAtMode_*` (take/drop + singleton removed), `removeCore_fields`, `removeCore_mode_blind`, `funnel_conversions_all`, `eventConversions_*` (`RemovalFunnelTheorems.lean`) | clean (`AuraStackAxiomAudit.lean`) | Mode paths: `remove-modes` s3/s5/s7/s10, `remove-cancel` s4, `dispel-order` s3, `expire-tick` s4, `death` s3; conversions with exact expiries: `cd9-default` s6-7, `cd9-modes` s3/s6/s9. Finding: match. |
| P-AUR-14 | slot ranges 0..32/32..48 + limit eviction: need-slot/score stamp :978-1275, check :1429-1458, post-limit scan :1468-1486, apply :3166; `DebuffLimit` map.rs:303 + mangosd lib.rs:242+712 (0->16) | Unit.cpp:3495-3521 + :3539-3560, SpellAuras.cpp:6910-6974 (need arms) + :7412-7424 (buff) + :7436-7880 (debuff), World.cpp:980-989 (limit 16) | `AzerothSpec.StackGate.slotRange` + `allocSlot` + `needSlot`/`passiveOf` + `buffScore`/`debuffScore`/`chainFirst`/`fitFamily` + `limitCount`/`limitEvictPair`/`evictBest`/`removeFirstPair`/`reallot` + `freshHeld`/`applyAura` (`evicted`) (`lean/AzerothSpec/StackGate.lean`) | `slotRange_pins`, `allocSlot_eq`/`_spec`/`_full_pins` (scan fact), `freshHeld_fields`/`_limit_fields`, `buffScore_pins`, `debuffScore_{family,rank,fallback}_pins`, `needSlot_pins`, `limitCount_pins`, `limitEvict_pins`, `removeFirstPair_pins`, `applyAura_of_{landed,suppressed_build,newcomer_evicted,other_evicted}` + `_landed_{shape,pair_unique,no_conflict,length_stack}` (`StackGateTheorems.lean`) | clean (`AuraStackAxiomAudit.lean`) | `apply-slots-pos` s33 (9470 evicted, 9502 takes slot 0), `apply-slots-neg` s17 (9510 evicted, 9526 takes slot 32) + s18 cascade; goldens 3 flips 0 adds. Finding: match (JEF-539 closed EXC-AUR-23). |
| P-AUR-15 | spec classification entry.rs:1308-1456 | SpellEntry.cpp:13-169 | `AzerothSpec.StackGate.spellSpecific` + `specificByFamily` + `SpellSpecific`/`specificCode` (`lean/AzerothSpec/StackGate.lean`) | `spellSpecific_*_pins`, `specificByFamily_ne_elixir`, `spellSpecific_ne_elixir`, `specificCode_injective` (`StackGateTheorems.lean`) | clean (`AuraStackAxiomAudit.lean`) | Classification observed through displacement in `apply-classes`: tracker/warlock/mage-armor/elemshield/poly per-target, sting/curse/aspect/shout/judgement/aura per-caster + sting cross-caster coexist, neghaste weak/strong. Finding: match. |
| P-AUR-16 | single-target save filter :150-207 | Unit.cpp:3974-3988 | `AzerothSpec.RemovalFunnel.savable`/`savableRows` + `singleTargetShape` + `effectMaskOf` (`lean/AzerothSpec/RemovalFunnel.lean`) | `savable_eq`, `savable_*_pins`, `savableRows_*`, `singleTargetShape_iff`, `effectMaskOf_*` (`RemovalFunnelTheorems.lean`) | clean (`AuraStackAxiomAudit.lean`) | `save-rows` s10: 3 rows; own/other-caster, passive, channeled, sight, mask, and unknown-spell arms all exercised. Finding: match. |
| P-AUR-17 | IsNoStack scan arm in `exclusivity_allows` (aura.rs) + `is_no_stack_spell_due_to_spell` (entry.rs) | Unit.cpp:3769-3786 via SpellMgr.cpp:865-1241 (reading B: no `IsRank` disjunct :1203-1207; group pre-check :868 landed with JEF-535 arm2) | `AzerothSpec.StackGate.isNoStackSpellDueToSpell` + `isNoStackSeals`/`isNoStackFamilyStacks`/`isNoStackGeneric` + `tailShapesEqual`/`tailDummyOnly` + `.noStackRank` in `scanOne` (`lean/AzerothSpec/StackGate.lean`) | `isNoStack_*_pins`, `scanOne_noStack_*`, `scanOne_noStackRank_veto_pins` (`StackGateTheorems.lean`) | clean (`AuraStackAxiomAudit.lean`) | `apply-isnostack` s2 (NS pair displaces, NS1 removed); id=59 stays fresh (per-caster-spec exclusion); veto Rust-unit-pinned (no golden emits `block:noStackRank`). Finding: match. |
| P-AUR-18 | group scan arm + post-loop less-powerful strip in `exclusivity_allows` (aura.rs) + `spell_group`/`spell_group_stack_rules` loads + `check_spell_group_stack_rules`/`is_more_powerful_spell`/`list_more_powerful_spells`/`list_less_powerful_spells` + `:868` pre-check in `is_no_stack_spell_due_to_spell` (entry.rs) + shared `has_more_powerful_spell_active` lookup (JEF-408 GAT-21 consumed; EXC-GAT-21 CLOSED) | Unit.cpp:3688-3700 + :3792-3795 + SpellMgr.cpp:868 via SpellMgr.cpp:620-698 + SpellMgr.h:292-364 | `AzerothSpec.StackGate.checkSpellGroupStackRules` + `isMorePowerfulSpell` + `listMorePowerfulSpells`/`listLessPowerfulSpells` + `resolveGroupSpells` + `powerfulRankOf` + `.groupChain` in `scanOne`/`gateStep` (`lean/AzerothSpec/StackGate.lean`) | `checkSpellGroupStackRules_pins`, `isMorePowerfulSpell_pins`, `listPowerfulSpells_pins`, `resolveGroupSpells_pins`, `isNoStack_group_precheck_pins`, `scanOne_groupChain_pins`, `stackGate_groupChain_strip_pins`, `stackGate_groupChain_veto_pin` (`StackGateTheorems.lean`) | clean (`AuraStackAxiomAudit.lean`) | `apply-groupchain-veto` s2 (`block:groupChain`), `apply-groupchain-strip` s2 + `apply-groupchain-exclusive` s2 + `apply-groupchain-triggerstrip` s2 (displace, held removed); cast BOUNCED consumer landed JEF-408 (EXC-GAT-21 CLOSED; synthetic GROUP_H fixture, live-DB pairing a standing residual). Finding: match. |
| P-AUR-19 | exclusive-aura system at the modifier layer: per-effect `compute_exclusive` + `is_exclusive_spell_aura` (entry.rs) + `check_exclusive_with` + `most_important_aura_after` + add/remove/refresh/dose suppression loops (aura.rs) | SpellAuras.cpp:8007-8164 + :8166-8173 + :884-914 + :8202-8238 + :8240-8261 + :8179-8200 + Unit.cpp:10628-10672 (EXACT) | `AzerothSpec.StackGate.computeExclusive` + `checkExclusiveWith` + `mostImportantAfter` + `suppressedOverlay` (`lean/AzerothSpec/StackGate.lean`) | `exclusiveFlag_modStat_pin`, `exclusiveFlag_exclusions_pin`, `exclusiveFlag_family_pins`, `exclusiveFlag_aura_pins`, `checkExclusiveWith_pins`, `mostImportantAfter_pins`, `suppressedOverlay_maxOnly_pin`, `suppressedOverlay_tie_sign_pins` (`StackGateTheorems.lean`) | clean (`AuraStackAxiomAudit.lean`, 325 aura theorems) | `apply-exclusive-suppress` s2 (B2+EL1 coexist fresh+fresh; suppression is stat-level so holders never move) + adopted `probe_535_arm3_exclusive_stat_suppresses` (max-only 20) + 6 arm3 probes (order flip, unapply restore, refresh skip, negative race, food co-apply, sibling order) + `exclusive_overlay_seam_closed` (item-0 + live-equals-base + no DND+dur21). Finding: match. |

Aura named exceptions (JEF-345; never silent drift): EXC-AUR-1
CLOSED by the dose fix (same-caster stacking reapply doses:
stack +1 capped at StackAmount, per-effect rescale to
new_stack x per-dose, clock restored from max; goldens 1
flip (`apply-refresh-fab` s4 stack 1->2) 0 adds,
probe-pinned); -2 CLOSED (procCharges half by the JEF-532
charges fix — charged-only reapply strips the pair and
rebuilds fresh, reseeding charges — plus the StackAmount
half by the dose fix; the gate consults both fields;
goldens 0 flips 0 adds on the charges half, probe-pinned);
-3 ALLOW_STACK treated as separate holders;
-4 CLOSED by the JEF-576 fix (area-family new-side
presence: guard 6|35|119|128|132|129, PARTY pair displaces;
goldens 0 flips 3 adds (`apply-area-displace` s0-2),
probe-pinned; 27 re-homed to EXC-AUR-14); -5 CLOSED by the
JEF-532 refresh fix (same-caster refresh recomputes fresh
duration/max/amounts through unapply+reapply with temp recompute;
goldens 0 flips 0 adds, probe-pinned); -6 WellFed omitted from
per-target gate; -7 same-caster
non-buff rank chains coexist; -8 chain relation chain-table-only; -9
same-spell HoT cross-caster coexists; -10 Blessing of Light list absent;
-11 CLOSED by the JEF-535 arm1 fix (different-spell scan arm
after the ranks gate with the spec-only !perCaster re-check
plus the `IsNoStackSpellDueToSpell` port (reading B) plus the
rank sub-veto; carve-outs stay open: group pre-check landed
with JEF-535 arm2 (EXC-AUR-12 closed), the `IsRank` disjunct
plus the periodic-damage cross-caster skip ride JEF-533,
the in-use skip stays EXC-AUR-16; goldens 0 flips 3 adds
(`apply-isnostack` s0-2), probe-pinned); -12 CLOSED by the
JEF-535 arm2 fix (group tables + scan arm + post-loop strip
+ `:868` pre-check + shared `HasMorePowerfulSpellActive`
lookup; the cast BOUNCED consumer stays with JEF-408
EXC-GAT-21; goldens 0 flips 12 adds, probe-pinned); -13
elixir specifics stay Normal; -14
passive/persistent self-stack exception absent (JEF-576
re-home: the `Unit.cpp:3339` persistent scan skip keeps 27
out of the same-spell guard; JEF-536 owns the skip); -15
area-aura caster
exception absent; -16 in-use parent-aura skip absent; -17 held-side
CHANNEL_DEATH_ITEM skip absent; -18 exclusive-aura system absent — CLOSED by the JEF-535 arm3 fix (per-effect `ComputeExclusive` flags + modifier-layer suppression with both holders persisting + `GetMostImportantAuraAfter` lookup + unapply restore + refresh `:319` skip; goldens 345 → 348, 0 flips, 3 adds (`apply-exclusive-suppress` s0-2); suppression probe-pinned, coexistence golden-pinned; residuals: C++ `:8219` unapplied-winner refusal + `IsInUse` guards unported, `TOTAL_AURAS` bound unchecked, Lean item-type/live-amount/DND+dur21 seams, druid-hurricane version arm out, no rig/atlas smoke); -19
weapon-buff coexistence + cast-item guid absent; -20 whole-holder-only
removal; -21 dispel removes whole holder; -22 mode vocabulary 4 vs 11,
displacements use Default not STACK; -23 CLOSED by the JEF-539 fix (limit eviction with buff/debuff scores; goldens 3 flips 0 adds);
-24 removal lacks channel-interrupt + triggered cleanup; -25 single-target
apply displacement absent (save filter heuristic); -26 interrupt-strip
drops proc/stealth/invis guards; -28 CLOSED by the JEF-575 fix
(trigger allow-set: PERIODIC_TRIGGER_SPELL struck from the
same-spell coexist list both sides, 11->10; goldens 0 flips 3
adds (`apply-trigger-displace` s0-2), probe-pinned; U3 residual
sub-pinned: Ex3-set default-arm names still replace where C++
coexists, no DBC census).

DRT pins (JEF-348 golden steps; every pin asserted non-empty by the
Rust test): -1 CLOSED (was `apply-refresh` s1/s3 +
`apply-refresh-fab` s2; the fresh-stack-1 assertion on every
landed apply stays — fresh holders still land at 1, the
dose only fires on reapply); -2 CLOSED and rewritten as
the dose pin: `apply-refresh-fab` s4 doses the both-shape
B3 reapply 1->2 under the `refresh` verdict (charges ride
untouched), pinned by `probe_532_refresh_stack_doses` with
at-cap and charges-ride legs (1 flip 0 adds); -3
`apply-separate` s4; -4 CLOSED (`apply-partial` s2 stays
fresh: the effect-less held holder coexists;
`apply-area-displace` s2: PARTY pair displaces); -5
CLOSED (`probe_532_refresh_takes_fresh_values` +
`fix_390_taunt_refresh_no_refire` full value; 0 flips 0 adds); -6
`apply-food` s5; -7
`apply-nonbuff-ranks` s2; -8 `apply-blessing` s3; -9
`apply-hot-samespell` s2; -10 `apply-blessing` s2; -11 CLOSED
(`apply-isnostack` s2: NS pair displaces with NS1 removed;
id=59 stays fresh); -12/-16 closed-verdict assertions on
every apply step (no other outcome exists); -18 CLOSED
(`apply-exclusive-suppress` s2: B2+EL1 coexist fresh+fresh,
suppression stat-pinned by the arm3 probes); -13 `apply-food` s8; -14 `apply-passive` s5; -15
`apply-area-refresh` s3; -17 `apply-single-target` s4 (held-side
absence is structural); -19 `save-rows` s10; -20 `remove-modes`
s3; -21 `dispel-order` s3; -22 `remove-modes` s3/s5/s7/s10; -23
CLOSED (`apply-slots-pos` s33 evicts 9470, `apply-slots-neg` s17
evicts 9510); -24 `channel-funnel` s1-2; -25
`apply-single-target` s2 + `save-rows` s10; -26 `interrupt-strip`
s4-5; -28 CLOSED (`apply-trigger-displace` s2: trigger pair
displaces). Finding: all match.

Unresolved: U-AUR-1 server-side cancelable enforcement [JEF-335 verdict JEF-469: SPLIT — enforcement core PIN, gates filed JEF-480]; U-AUR-2
victim-liveness gating upstream of apply [verdict: CLOSED by the JEF-486 fix — execute-time backstop in `apply_spell_aura` (post-duration, pre-refresh, so re-casts on dead victims neither refresh nor re-apply) over entry `can_target_dead_target`/`is_death_persistent_spell` (C++ `SpellEffects.cpp:1611`); Lean `applyAura` gains the liveness input + backstop arm and the false caller-side comment is retired; goldens 0 flips 5 adds (`apply-dead-victim` s1/s2 skip, s4 no-refresh placement pin; allow arms Rust-unit-pinned, Targets-mask arm a named Lean seam); C++ ghost-mode `PlayerLoading` waiver decided LOAD-BYPASS (the load path builds holders directly, so the waiver outcome holds structurally); the 478 fill half stays with JEF-478]; U-AUR-3 seal/elemental-shield
bodies [verdict: SPLIT — seal PIN, elemshield mask filed JEF-481; JEF-481 closed the elemshield half: mask 0x142→bit-10 0x400 family-blind per C++ IsElementalShield, seal half stays PIN]; U-AUR-4 C++ EffectDispel count/order [verdict: SPLIT — mask/faction/resist/count pins, order named EXC-AUR-27, count gaps filed JEF-482]; U-AUR-5
Creature.cpp:3807 AURA_BOUNCED context [verdict: confirmed PIN].

## Loot generation, rights, and rolls (JEF-326)

Inventory JEF-350 (t17s): 32 pins P-LOT-1..32, 17 divergences EXC-LOT-1..17
(EXC-LOT-1/2 already FIXED under JEF-203 per JEF-52 verdict, pinned by
loot_holes_tests.rs:320-412). Verdict: submodels over shared LootCore —
LootGen (pure template/group/ref/money expansion), LootRights
(predicates), LootRolls (vote machine + resolve), Window machine
(open/take/release/master-give/money). R = loot.rs unless noted; core =
corpse + GO group paths + rolls + money + solo windows. OUT: area loot
(custom WNL), item-container deep arms (U1), disenchant (U2),
skill-ups/binding/anticheat.

| ID | Rust | C++ | Lean def | Theorems | Axioms | DRT |
| P-LOT-1 | tap :408-446 | Unit.cpp:773-794 + Creature.cpp:1485-1514 | `AzerothSpec.LootRights.tapStep`, `affectingPlayer`, `isTappedBy` (`lean/AzerothSpec/LootRights.lean`) | `tapStep_first_wins_pin`, `tapStep_pet_replaced_pin`, `isTappedBy_pins` (`LootTheorems.lean`) | clean (`LootAxiomAudit.lean`) | `tap_solo` s1 (solo tap), `tap_group` s1 (group tap), `tap_pet` s1 (pet tap, recipient 201), `tap_noncreature` s1 (null tap), `copen_notap` s2 (`release`: no tap, no loot). Finding: match. |
| P-LOT-2 | recipient :556-575 | Creature.cpp:1456-1480 | `AzerothSpec.LootRights.lootRecipientPlayer`, `resolveBodyLooter` (`lean/AzerothSpec/LootRights.lean`) | `lootRecipientPlayer_fallback_pin`, `resolveBodyLooter_synthesize_pin` (`LootTheorems.lean`) | clean (`LootAxiomAudit.lean`) | `gen_creature_solo` s3 (solo recipient), `gen_creature_group` s3 (group looter), `gen_creature_pet` s2 (pet victim, no loot), `gen_creature_notap` s2 (no recipient), `gen_creature_far` s3. Finding: match. |
| P-LOT-3 | body gen :798-945 | Creature.cpp:1537-1553 + LootMgr.cpp:489-537 | `AzerothSpec.LootRights.bodyLootGenerated` + `AzerothSpec.LootWindow.freshWindowState`/`fillFromGenerated`/`lootAddItem` over `AzerothSpec.LootGen.generateLoot` | `bodyLootGenerated_iff`, `fillFromGenerated_none`, `lootAddItem_count_arms` (`LootTheorems.lean`) | clean (`LootAxiomAudit.lean`) | `gen_creature_*` s2-3 fills diffed item-by-item incl `gen_creature_disabled` s3 (no fill); every `copen` s4-5 fill/serve runs the real `handle_loot`. Finding: match. |
| P-LOT-4 | lootable-at-death :821-823 | Unit.cpp:1185-1187 | `AzerothSpec.LootRights.setsLootableFlag` | `setsLootableFlag_iff` (`LootTheorems.lean`) | clean (`LootAxiomAudit.lean`) | `rights_dynflags` s1/s3/s4 (flag before/after tap+kill) + lootable set by all 60 kill steps. Finding: match. |
| P-LOT-5 | money gen world-data/loot.rs:481-493 | LootMgr.cpp:736-747 | `AzerothSpec.LootGen.generateMoney` (`lean/AzerothSpec/LootGen.lean`) | `generateMoney_band_boundary`, `generateMoney_wide` (`LootTheorems.lean`) | clean (`LootAxiomAudit.lean`) | `gen_money` s1-3 (band draws), `gen_money_wide` s1-2 (`32700>>8` arm). Count witnesses range-checked (JEF-360). Finding: match. |
| P-LOT-6 | template/group/ref world-data/loot.rs:337-456 | LootMgr.cpp:258-271,1090-1127,1240-1274 | `AzerothSpec.LootGen.processTemplate`, `groupRoll`/`explicitWalk`, `itemRoll`/`rollChance`, `addItem`, `buildTemplate`/`templateAddEntry`, `hasQuestDrop`, `allowedForTeam` (EXC-LOT-12) (`lean/AzerothSpec/LootGen.lean`) | `explicitWalk_skips_blocked`, `buildTemplate_routing`, `itemRoll_ge_100` (`LootTheorems.lean`) | clean (`LootAxiomAudit.lean`) | `gen_loot_entries`/`groups`/`group_fall`/`quest`/`ref`/`missing` s1 (template/group/explicit-blocked/quest/ref/missing). Count witnesses range-checked (JEF-360); narrowed team gate per EXC-LOT-12. Finding: match. |
| P-LOT-7 | dependent fills :1623-1700 | LootMgr.cpp:550-663 | `AzerothSpec.LootWindow.fillDependent`, `fillQuestPart` (`lean/AzerothSpec/LootWindow.lean`) | `fillDependent_once`, `fillDependent_key_present` (`LootTheorems.lean`) | clean (`LootAxiomAudit.lean`) | `gen_questdrop` s1-3 + `take_quest` s5 (taken) vs `take_quest_denied` s5 (`already`). Finding: match. |
| P-LOT-8 | ladder :693-730 | Player.cpp:8005-8033 (Group.h:64-70) | `AzerothSpec.LootRights.lootPermission` | `lootPermission_ne_none_implies`, `lootPermission_owner_implies`, `lootPermission_all_implies` (`LootTheorems.lean`) | clean (`LootAxiomAudit.lean`) | `tap_solo` s2 (`owner`), `tap_group` s2-3 (`group`) + s6 (`all` after regroup), `take_master` s6-9 (blocked True/True/False/False across take kinds). Finding: match. |
| P-LOT-9 | open :2114-2247+:2257-2308 | Player.cpp:7872-8035 + :8049-8081 | `AzerothSpec.LootWindow.handleLootRoute` (EXC-LOT-15), `openCreatureGate`, `bodyBlock`, `joinWindow` (`lean/AzerothSpec/LootWindow.lean`) | `handleLootRoute_pins`, `openCreatureGate_pins`, `joinWindow_arms` (`LootTheorems.lean`) | clean (`LootAxiomAudit.lean`) | `copen_solo` s4 (proceed), `copen_empty` s3 (proceed on empty, perm owner), `copen_far` s5 (`toofar`), `copen_notap` s2 + `copen_disabled` s3 (`release`), `copen_second` s5 (second joiner, perm none); CMSG_LOOT-on-GO accepted per EXC-LOT-15. Finding: match. |
| P-LOT-10 | view :1914-2002 + :1807-1911 | LootMgr.cpp:841-1013 + :435-452 | `AzerothSpec.LootWindow.viewPlan`, `sharedPlan`, `personalPlan`, `sharedSlotType` | `viewPlan_none`, `sharedSlotType_pins` (`LootTheorems.lean`) | clean (`LootAxiomAudit.lean`) | View packet diffed on every open, e.g. `copen_solo` s4, `go_solo` s1, `fish_lake` s1, `bones_plain` s1. Finding: match. |
| P-LOT-11 | slot resolve :4000-4065 | LootMgr.cpp:749-810 | `AzerothSpec.LootWindow.slotResolve` (+ `itemSlotIn` container form) | `slotResolve_looted_none`, `slotResolve_ffa_no_mark_quirk`, `slotResolve_quest_pin` (`LootTheorems.lean`) | clean (`LootAxiomAudit.lean`) | `take_again` s6 (`already`: looted slot resolves none), `take_quest` s5 (quest pin), `take_go` s3 / `take_bones` s3 (`already`). Finding: match. |
| P-LOT-12 | take marks :4070-4134 | LootHandler.cpp:200-232 | `AzerothSpec.LootWindow.applyTakeMarks` (+ `markItemSlotTaken`) | `applyTakeMarks_plain`, `take_then_slotResolve_none`, `itemSlotIn_pins` (`LootTheorems.lean`) | clean (`LootAxiomAudit.lean`) | `pp_refill` s2-3 (marks [0] accumulate), `take_ffa` s5-6, `take_plain` s5. Finding: match. |
| P-LOT-13 | autostore :4203-4313 | LootHandler.cpp:42-184 | `AzerothSpec.LootWindow.creatureTakeVerdictFull`, `autostoreCreaturePermitted` (EXC-LOT-1 fixed), `masterBlocked` (EXC-LOT-6), `goTakeVerdict` (EXC-LOT-5a), `bonesTakeVerdict`, `itemTakeVerdict` | `creatureTakeVerdict_pins`, `autostoreCreaturePermitted_pins`, `masterBlocked_pins` (`LootTheorems.lean`) | clean (`LootAxiomAudit.lean`) | `take_grant` s5 (`grant` invfail path) + s6 (taken), `take_plain` s5; every take autostores through the real handler incl bagfill/unique/master-blocked arms (EXC-LOT-1 fixed behavior, EXC-LOT-6). Finding: match. |
| P-LOT-14 | release :3148-3275 | LootHandler.cpp:398-622 | `AzerothSpec.LootWindow.creatureRelease`, `bonesRelease` (EXC-LOT-16) | `creatureRelease_looted`, `creatureRelease_leaves`, `bonesRelease_looted` (`LootTheorems.lean`) | clean (`LootAxiomAudit.lean`) | `release_full` s7 (full clears + removes), `release_partial` s6 (partial keeps) + s8 (reopen serve), `release_none` s1 (no window), `release_bones` s2 (partial keeps flag) / s6 (full clears); window-emptying representational per EXC-LOT-16. Finding: match. |
| P-LOT-15 | money :3285-3367 | LootHandler.cpp:239-341 | `AzerothSpec.LootWindow.moneyAllowed`, `takeMoney` | `takeMoney_group_split_eq`, `takeMoney_group_per`, `takeMoney_twice_pays_zero` (`LootTheorems.lean`) | clean (`LootAxiomAudit.lean`) | `money_solo` s5 (30 solo) + s6 (second pays zero), `money_split` s5 (100 -> 33/33/33, 1 destroyed), `money_near` s5/s11 (near/far shares), `money_go` s2-3, `money_pp` s2 (120 solo). Finding: match. |
| P-LOT-16 | roll start :4544-4654 | Group.cpp:817-861 + :959-1004 | `AzerothSpec.LootRolls.planRollStarts`/`classifySlot`, `selectVoters`, `startOneRoll` (`lean/AzerothSpec/LootRolls.lean`) | `selectVoters_mem`, `startOneRoll_multi`, `planRollStarts_pin` (`LootTheorems.lean`) | clean (`LootAxiomAudit.lean`) | `copen_group_rolls` s4 (2-voter start), `copen_no_voters` s4 (`novoters`), `copen_voter_far` s5 (far voter excluded, collapses to singleWin), every `vote_*` s4. Finding: match. |
| P-LOT-17 | single-voter :4638-4645 | Group.cpp:1056-1085 | `AzerothSpec.LootRolls.startOneRoll` (`singleWin` arm, forced need at 100) | `startOneRoll_single_forced_need`, `startOneRoll_single_no_roll` (`LootTheorems.lean`) | clean (`LootAxiomAudit.lean`) | `copen_single_win` s4 (single voter forced-need win, no roll). Finding: match. |
| P-LOT-18 | resolve :4707-4764 | Group.cpp:1087-1203 | `AzerothSpec.LootRolls.resolveOutcome`, `pickWinner` (EXC-LOT-3), `applyResolve`, `awardRollItem` | `pickWinner_tie_first_wins`, `pickWinner_higher_later_wins`, `award_then_slotResolve_none` (`LootTheorems.lean`) | clean (`LootAxiomAudit.lean`) | `vote_need`/`greed`/`mixed` s6 (granted), `vote_tie` s6 (15/15 tie -> lowest-low 101 holds item; EXC-LOT-3), `vote_allpass` s6-7 (all-pass -> takeable), `vote_grantfail` s6/s8 (`grantfail`), `vote_protmissing` s6 (`noprot`), `vote_offline` s8 (`offneed`), `vote_offline_greed` s8 (`offnoop`). Finding: match. |
| P-LOT-19 | vote :4774-4845 | GroupHandler.cpp:410-436 + Group.cpp:896-957 | `AzerothSpec.LootRolls.castVote` (EXC-LOT-2 fixed), `findRollAtSlot` | `castVote_dedup`, `castVote_recorded_sum`, `castVote_twice_counts_once` (`LootTheorems.lean`) | clean (`LootAxiomAudit.lean`) | `vote_dedup` s6 (dup ignored; EXC-LOT-2 fixed behavior), `vote_bad` s5/s7/s9 (non-voter/left-group ignored), `vote_offline` s7-8 (leave then complete). Finding: match. |
| P-LOT-20 | timeout :4850-4868 | Group.cpp:1042-1054 (60s, Group.cpp:67) | `AzerothSpec.LootRolls.rollsDue`, `takeAllRolls` (+ `resolveOutcome` per roll) | `rollsDue_boundary`, `takeAllRolls_all`, `resolveOutcome_unemitted_all_passed` (`LootTheorems.lean`) | clean (`LootAxiomAudit.lean`) | `timeout_due` s7 (sweep: need winner die 40 granted + pass slot granted), `timeout_none` s6 (empty sweep). Finding: match. |
| P-LOT-21 | resend :4873-4896 | Group.cpp:1006-1039 | `AzerothSpec.LootRolls.pendingForPlayer` | `pendingForPlayer_pins` (`LootTheorems.lean`) | clean (`LootAxiomAudit.lean`) | `resend` s7 (none due) / s8 (slot pending, 59s left) / s10 (post-timeout empty). Finding: match. |
| P-LOT-22 | master give :4334-4439 | LootHandler.cpp:624-756 | `AzerothSpec.LootWindow.masterGiveVerdict` (EXC-LOT-4, EXC-LOT-10), `applyMasterGive` | `masterGiveVerdict_pins`, `applyMasterGive_fields`, `masterGive_then_slotResolve_none` (`LootTheorems.lean`) | clean (`LootAxiomAudit.lean`) | `master_given` s5-6 (`given`; s6 re-give fenced JEF-362), `master_gates` s5 (`nowindow`) / s7+s9 (`notfound`) / s11 (`didntkill` GO arm, EXC-LOT-4) / s14 (`toofar`) / s16 (`releasenotfound`), `master_grants` s5/s6/s9 (`other`) / s7 (`invfull`) / s8 (`unique`) / s10 (`given`); MASTER_LIST never sent per EXC-LOT-10. Finding: match + JEF-362 fence. |
| P-LOT-23 | pickpocket :991-1064 | Player.cpp:7904-7938 | `AzerothSpec.LootWindow.pickpocketAction`, `replaceWithFill` (+ `AzerothSpec.LootGen.pickpocketExtraMoney`) | `pickpocketAction_pins`, `pickpocketExtraMoney_pin` (`LootTheorems.lean`) | clean (`LootAxiomAudit.lean`) | `pp_first` s1 (fill + extra money), `pp_tapped` s2 (proceed on tapped), `pp_dead` s2 (`didntkill`), `pp_serve` s3 (serve, no draws), `pp_refill` s6 (quest-only refill), `money_pp` s2, `cast_pp` s1-5 (proceed/proceed/114/pet-10/missing-10). Finding: match. |
| P-LOT-24 | skinning :954-980 | Player.cpp:7985-8001 | `AzerothSpec.LootWindow.skinningFillNeeded`, `skinningBodyState`, `replaceWithFill`; `AzerothSpec.LootRights.isSkinnableBy` | `skinning_pins`, `skinningBodyState_arms`, `isSkinnableBy_pins` (`LootTheorems.lean`) | clean (`LootAxiomAudit.lean`) | `skin_fill` s4 (fill + relight), `skin_alive` s1 (`didntkill`), `skin_far` s5 (proceed: no range gate on skin open), `skin_reskin` s4/s6 (fill then serve keeps flag), `cast_skin_gates` s12 (112 unlooted) / s14 (proceed) / s15 (44 low skill) / s16 (116 unskinnable) / s17 (critter proceeds unlooted) / s18 (missing 10), `cast_skin_orange` s7 (122 try-again) / s8 (proceed), `cast_skin_deadline` s7 (112 stranger) / s8 (tapper proceeds). Finding: match. |
| P-LOT-25 | GO open :2430-2606 | Player.cpp:7726-7793 | `AzerothSpec.LootWindow.openGoAction` (EXC-LOT-13), `goAllowed` (EXC-LOT-5b, EXC-LOT-17), `goStateAfterOpen` | `openGoAction_pins`, `goAllowed_arms` (`LootTheorems.lean`) | clean (`LootAxiomAudit.lean`) | `go_solo`/`go_group_rules`/`go_noloot`/`go_nonchest` s1 (fresh), `go_overlevel` + `go_far` s1 (`release`), `go_second` s1/s3 (reopen); lazy fill per EXC-LOT-13, unfiltered allowed set per EXC-LOT-5b, skipped RR rotation per EXC-LOT-17. Finding: match. |
| P-LOT-26 | GO release+vein :2622-2811 | LootHandler.cpp:416-522 | `AzerothSpec.LootWindow.goRelease`, `veinReleaseState`, `goHoleRelease`, `goScheduleDeactivation` | `goRelease_ffa_exception`, `veinReleaseState_arms`, `goHoleRelease_arms` (`LootTheorems.lean`) | clean (`LootAxiomAudit.lean`) | `release_go` s3/s5 (chest deactivation/reactivation), `release_vein` s3 (vein band), `release_hole` s3 + `release_hole_static` s3 (hole use bands incl static re-arm), `release_node` s3 (bobber), `release_temp` s3 (transient GO). Finding: match. |
| P-LOT-27 | fish :2877-2948 | GameObject.cpp:848-863 | `AzerothSpec.LootWindow.fishChoice`, `openFishingAction` | `fishChoice_pins`, `openFishingAction_bypass` (`LootTheorems.lean`) | clean (`LootAxiomAudit.lean`) | `fish_lake`/`junk`/`hole`/`hole_empty`/`owned`/`far`/`sub` s1 + `fish_zone` s1 (zone-fallback `loot_id` fenced JEF-361). Finding: match + JEF-361 fence. |
| P-LOT-28 | bones :1464-1529 | Player.cpp:7837-7870 | `AzerothSpec.LootWindow.openBones`, `bonesRelease`; `AzerothSpec.LootGen.insigniaGold` | `openBones_pins`, `insigniaGold_pin` (`LootTheorems.lean`) | clean (`LootAxiomAudit.lean`) | `bones_plain` s1, `bones_insignia` s1 (insignia gold within 1e-6), `bones_reopen` s1/s5 (reopen serve), `take_bones` s2-3, `money_bones` s3/s5, `release_bones` s2/s6. Finding: match. |
| P-LOT-29 | may-loot :580-624 | Player.cpp:15144-15200 | `AzerothSpec.LootRights.isAllowedToLoot` over `AzerothSpec.LootCore.hasItemFor` (EXC-LOT-7)/`hasOverThresholdItem`/`isAllowedLooter` (EXC-LOT-8, EXC-LOT-14) | `isAllowedToLoot_true_necessary`, `isAllowedToLoot_solo`, `isAllowedLooter_append` (`LootTheorems.lean`) | clean (`LootAxiomAudit.lean`) | `tap_solo` s3 / `tap_group` s4 (`may_loot` False pre-gen), `rights_quest` s1/s3 (`has_quest` flip on status), `take_noperm` s5 + `take_cond_denied` s5 + `take_quest_denied` s5 (denials); marks-only `has_item_for` per EXC-LOT-7, shadowed personal arm per EXC-LOT-8, absent play-time per EXC-LOT-14. Finding: match. |
| P-LOT-30 | AllowedForPlayer :655-690 | LootMgr.cpp:370-400 | `AzerothSpec.LootRights.allowedForPlayer`, `hasQuestForItem` | `allowedForPlayer_mono_condition`, `allowedForPlayer_mono_hasQuest`, `allowedForPlayer_owner_lock` (`LootTheorems.lean`) | clean (`LootAxiomAudit.lean`) | `take_cond` s5 (taken) vs `take_cond_denied` s5 (`didntkill`), `take_quest` s5 vs `take_quest_denied` s5, `take_blocked` s5 (`didntkill`). Finding: match. |
| P-LOT-31 | RR release :3232-3243 | LootHandler.cpp:593-609 | `AzerothSpec.LootWindow.creatureRelease` (`rrCleared` arm, EXC-LOT-11) | `creatureRelease_rr` (`LootTheorems.lean`) | clean (`LootAxiomAudit.lean`) | `release_multi` s8 (full removal snapshots RR holder 101; SendLooter-missing quirk per EXC-LOT-11). Finding: match. |
| P-LOT-32 | loot.rs:735-745 (range, reach via motion.rs:2743-2755) + loot.rs:753-768 + xp.rs:268-293 (xp-dist); leeway motion.rs:2765-2782 + :2844-2846 (`leeway_bonus_range` + `reach_between_with_leeway`, `can_reach_melee` only) | range: Player.cpp:15202-15206 + Unit.cpp:10418-10435; xp-dist: Object.cpp:1396-1417 + Player.cpp:19787-19803; leeway: Unit.cpp:10437-10440 + Object.cpp:1752-1772 (auto-attack arm flags-only; speed gate :1754-1755 is the ability arm) | `AzerothSpec.LootRights.withinLootRange` (EXC-LOT-9), `withinLootXpDist`, `atGroupRewardDistance`, `reachBetween` + `flooredReach` (:10426 victim-absent zeroing), `leewayBonus` + `reachBetweenLeeway` (auto-attack arm) | `withinLootXpDist_strict_pin`, `withinLootXpDist_radii_pin`, `distSq2d_symm`, `withinLootRange_self`, `reachBetween_absent_victim_zeroes`, `reachBetween_present_pair_composes`, `leewayBonus_grants`, `leewayBonus_denies_creature_pair`, `leewayBonus_denies_stationary`, `reachBetweenLeeway_extends` (`LootTheorems.lean`) | clean (`LootAxiomAudit.lean`) | `copen_far` s5 + `take_far` s6 + `master_gates` s14 (`toofar`), `money_near` s5/s11 (near/far shares), `rights_xpdist` s1/s2/s4 (xp-dist flip on move) + s9/s11 (radii-band pins: 74.3 in / 75.5 out at 0.389 radii), `go_far` + `fish_far` s1 (`release`); ghost-corpse live-pos per EXC-LOT-9; `reachBetween` composition NOT-diffed (goldens plant reach as `F32Input`; no reach-composition vector exists — JEF-565 probe-pinned, 0 golden flips); leeway arm NOT-diffed (JEF-569 probe-pinned incl reach+2.65/+2.67 boundary, 0 golden flips); goldens 0 flips 7 adds. Finding: match (JEF-488 closed EXC-HON-2). |
| P-LOT-33 | combat-select COMBAT arm ai.rs:1426-1457 (:1442 via motion.rs:2876-2899 `can_reach_melee_spell`, strict 2D); ability leeway motion.rs:2814-2833 + XZ reader :2784-2812 + composition :2866-2874 | SpellEntry.cpp:1056-1086 (COMBAT :1076-1077) + Object.cpp:1737-1750 (2D-XY, no radii) + :1752-1772 (ability speed gate :1754-1755, player pairing :1761-1772) + Unit.cpp:7233-7260 (XZ reader) + :10426-10440 (ability composition) | `AzerothSpec.LootRights.leewayBonusAbility` + `reachBetweenLeewayAbility` | `leewayBonusAbility_grants`, `_grants_near_edge`, `_denies_edge` (strict), `_denies_below` (both orders), `_denies_creature_pair`, `_denies_stationary`, `reachBetweenLeewayAbility_extends` (`LootTheorems.lean`) | clean (`LootAxiomAudit.lean`) | JEF-572 probe-pinned (`probe_572_combat_range_speed_gated`: snared pairs deny both configs, fast grants, 4.96/4.97/4.98 boundary, stationary + creature-pair controls, white-grants control); ability arm NOT-diffed (goldens plant reach as `F32Input` — JEF-565 precedent); goldens 0 flips 0 adds. Finding: match. |

Loot named exceptions (JEF-350; never silent drift): EXC-LOT-1/2 JEF-52
FIXED (NONE-take refusal; vote dedup; loot_holes_tests.rs:320-412);
-3 roll order/ties (C++ hash-order nondeterministic, Rust BTreeMap
lowest-low wins); -4 GO master-give rejected (JEF-355); -5a GO take gate
added (JEF-356); -5b GO allowed set unfiltered (JEF-357); -6 cond master
takes blocked (JEF-358); -7 has_item_for marks-only (JEF-359); -8 personal
arm shadowed; -9 ghost-corpse live-pos; -10 MASTER_LIST never sent; -11 RR
SendLooter missing; -12 gen team gate narrowed; -13 GO lazy fill added;
-14 play-time absent; -15 CMSG_LOOT on GO accepted; -16 full-loot release
representationally equivalent; -17 GO RR rotation skipped.

Unresolved: U1 item-container window [JEF-335 verdict JEF-469: SPLIT — open/errors/gift/serve/release/view/money pins, remainder-preserve named EXC-LOT-18, takes gaps filed JEF-483]; U2 disenchant [verdict: unimplemented, filed JEF-484];
U3 extraction inputs [verdict: reconciled-close, JEF-467 CD-U4 precedent]; U4 loot-range
reach [verdict: SPLIT — composition pins, floor filed JEF-485]; U5 RNG distributions (irrelevant, explicit
inputs) [JEF-335 verdict: closed, mechanistically irrelevant — rolls are explicit model inputs]; U6 no C++ execution, static reads only [JEF-335 verdict: standing methodological caveat].

Slice JEF-347 (aura theorems) landed 259 theorems over that model in
`StackGateTheorems.lean` (173) and `RemovalFunnelTheorems.lean` (86).
Holder-set centerpieces: `scanOne_allows_shape` (an allowing scan
displaces nothing or exactly the scanned pair), `gateStep_landed_shape`,
and the exclusivity corollaries `gateStep_landed_no_conflict` /
`gateStep_landed_no_same_pair` / `applyAura_landed_no_conflict` /
`applyAura_landed_pair_unique` (after a landed application every other
holder is non-conflicting under `scanOne`, and exactly one holder
carries the application's pair). Strongest-wins is pinned at
`compareSpellSpecificAuras_*`, `scanOne_snare_pins`,
`scanOne_crossRank_pins`, and `stackGate_strongest_wins_pins`, including
the block-after-strip case (`gateStep_block_after_strip_pin`: the chain
lower stays removed under a later snare block). Removal totality:
`removeAtMode_survivors`/`_removed` (take/drop split + singleton),
index-sweep and predicate characterizations, whole-holder dispel
(EXC-AUR-21), the mode-blind funnel result (EXC-AUR-22), and CD-9
totality `funnel_conversions_all` (every public removal's conversions
are exactly the event fades of its own removed list). Save filter:
`savable_eq` conjunct form plus veto pins, including the
DO_NOT_DISPLAY gate-vs-save contrast (EXC-AUR-25). EXC-AUR-1..26 stay
named at their model definitions; none is closed here.
Axiom audit (`AuraStackAxiomAudit.lean`, `#print axioms` for all 259):
149 on [propext], 28 on [propext, Quot.sound], 32 on the full set
[propext, Classical.choice, Quot.sound], 50 on no axioms; zero
forbidden axioms. DRT traces and the gate leg are the following slices
(JEF-348, JEF-349).

Slice JEF-348 (aura stacking trace DRT) landed 319 golden steps over
47 traces (`lean/AzerothSpec/AuraStackGen.lean`, mode `aura-stack`,
`lean/goldens/aura_stack.jsonl`), replayed by the in-crate test
`vmangos-rs/crates/mangos-map/src/aura_stack_tests.rs` through the
real `Map` apply/remove paths. Vectors: apply-pipeline verdicts
(refresh, all five block reasons, displace, fresh, strongest-wins,
duration + construct suppression), `chain_rank_compare`, pair/spell/
all removals, each funnel mode path (default/cancel/dispel/expire),
dispel masks/skips/resists, interrupt strips, aura-kind removal, the
expiry sweep, death cleanup, CD-9 coupling on every path, the save
filter, and slot allocation incl. full-range null slots — with
scripted holder lists and cross-checked duration/mod/count
extractions. Expectation: every golden verdict, post-step holder
list, removed list, conversion list, save row, and cooldown-store
row agrees with the Rust replay. Finding: 319/319 match, all 16
P-AUR + 26 EXC-AUR pin lists non-empty, golden byte-stable.
Honest gaps: scan-level block reasons ride single-candidate
fixtures (Rust returns `bool`); cancel runs without a live channel
(holder loop only); dispel counts arrive via the `bp` override;
mid-range dispel-resist RNG is untested by construction (thresholds
0/200); landed-holder amounts/periods and kill/periodic side
effects are AU-seam scope, not diffed here. No new divergence.

## SRP6 logon handshake (JEF-327)

Inventory JEF-363 (t17y): 23 pins P-SRP-1..23, 6 divergences EXC-SRP-1..6.
Verdict: ONE model `lean/AzerothSpec/Srp.lean` — a single linear pipeline
over one `Nat`/bytes substrate with SHA-1 as an explicit oracle input;
uppercase and RNG bytes also enter as inputs and are never modeled.
Sections Encode/Verifier/Ephemeral/SessionKey/Proofs/Reconnect. Byte order
is explicit everywhere: integers feed and travel minimal little-endian
(P-SRP-1), wire fields pad little-endian (P-SRP-2), hex is big-endian text
(P-SRP-4), digests feed raw. SRP = `mangos-protocol/src/srp.rs`,
AUTH = `mangos-auth/src/main.rs`, PKT = `mangos-protocol/src/auth.rs`
unless noted. Theorems JEF-365, vector DRT JEF-366, gate JEF-367.

| ID | Rust | C++ | Lean def | Theorems | Axioms | DRT |
| P-SRP-1 | minimal-LE feed SRP:31-33 + :73-75 | `AsByteArray()` reverse BigNumber.cpp:138-158 via SHA1.cpp:47-51 | `AzerothSpec.Srp.toBytesLe` + `feed` (`lean/AzerothSpec/Srp.lean`) | `toBytesLeGo_spec`, `fromBytesLe_toBytesLe`, `toBytesLe_zero`/`_pins`, `mem_toBytesLe*_lt`, `feed_eq`/`feed_zero` in `lean/AzerothSpec/SrpTheorems.lean` (round trip, zero is empty, all bytes < 256, boundary pins) | clean (`SrpAxiomAudit.lean`) | JEF-366 green (12 `encode` vectors: zero-empty, 255/256/258, u32max-1/u32max, N-1/N/N+1, 2N; zero case fixed in Rust by JEF-374) |
| P-SRP-2 | padded-LE SRP:38-44 | `AsByteArray(minSize)` BigNumber.cpp:138-158 | `AzerothSpec.Srp.toBytesLePadded` | `toBytesLePadded_length`/`_length_ge`/`_zero`, `fromBytesLe_toBytesLePadded` in `lean/AzerothSpec/SrpTheorems.lean` (max-width length, decode round trip at every minimum) | clean (`SrpAxiomAudit.lean`) | JEF-366 green (19 `pad` vectors: widths 0/1/2/3/4/5/32/33/40/64, exact/grow/over-width, zero at 0/1/32) |
| P-SRP-3 | LE decode SRP:48-50 | `SetBinary` BigNumber.cpp:45-51 | `AzerothSpec.Srp.fromBytesLe` | `fromBytesLe_nil`/`_cons`/`_singleton`/`_append`/`_replicate_zero` + the P-SRP-1/2 round trips in `lean/AzerothSpec/SrpTheorems.lean` | clean (`SrpAxiomAudit.lean`) | JEF-366 green (12 `decode` vectors: empty, zero runs, trailing zeros incl N+[0], 2N) |
| P-SRP-4 | hex out/in SRP:54-63 | `AsHexStr`/`SetHexStr` BigNumber.cpp:160-166/:53 | `AzerothSpec.Srp.toHexNibbles`, `fromHexNibbles`, `parseHex` (U-SRP-2 qualifier) | `toHexGo_spec`, `fromHexNibbles_toHexNibbles`, `fromHexNibbles_append`/`_singleton`/`_cons_zero`, `mem_toHex*_lt`, `parseHex_pins`, `hexOrZero_*` in `lean/AzerothSpec/SrpTheorems.lean` (round trip; `hexOrZero_cons_zero` is the EXC-SRP-5 padding substrate) | clean (`SrpAxiomAudit.lean`) | JEF-366 green (16 `hex` vectors: canonical/zero/padded/lowercase/N-lower/FF32 agree on value; empty/garbage/`0x`/spaced/inner-garbage agree on None) |
| P-SRP-5 | N SRP:13, g SRP:15 | SRP6.cpp:31-32 | `AzerothSpec.Srp.primeN`, `generatorG` | `primeN_bounds`, `primeN_coprime_generator` in `lean/AzerothSpec/SrpTheorems.lean` (256-bit range, `g = 7` coprime) | clean (`SrpAxiomAudit.lean`) | JEF-366 green (`consts` srp vector: N hex, g=7, salt_bytes=32 vs N_HEX/G/SALT_BYTES) |
| P-SRP-6 | `sha_pass_hash` SRP:80-92 | `CalculateShaPassHash` AccountMgr.cpp:296-304 (+ :282-294, Util.cpp:512-529) | `AzerothSpec.Srp.shaPassHash` (uppercased inputs; EXC-SRP-1) | `shaPassHash_length`/`_length_of_digest20`, `shaPassHash_congr` (EXC-SRP-1 named: uppercased bytes as given), `bytesToHexNibbles_length` + `mem_bytesToHexNibbles_lt` in `lean/AzerothSpec/SrpTheorems.lean` | clean (`SrpAxiomAudit.lean`) | JEF-366 green (19 `sha_pass` vectors: 6 cred rows + empty + lower/upper case-triple + eszett/eacute/umlaut/dotless-i/euro upper maps asserted vs `to_uppercase` + 55/56/57/64/120-byte padding inputs) |
| P-SRP-7 | `calculate_verifier` SRP:111-124 | `CalculateVerifier` SRP6.cpp:97-125 | `AzerothSpec.Srp.mDigestOf`, `verifierX`, `calculateVerifier` (EXC-SRP-2) | `mDigestOf_length`/`_zero`/`_of_length_gt`/`_of_length_le`/`_fromBytesBe_of_le`, `verifierX_eq` (leading `feed 0` empty), `calculateVerifier_eq`/`_lt`/`_none_identity`/`_some_toHexNibbles`, `calculateVerifier_zero_salt` (EXC-SRP-2 compute-through), `passwordMatchesVerifier_iff`/`_self`/`_garbage_salt`/`_padded_stored` (EXC-SRP-5) in `lean/AzerothSpec/SrpTheorems.lean` | clean (`SrpAxiomAudit.lean`) | JEF-366 green (13 `verifier` vectors: 5 srp_golden + USER3 minimal-feed agree, USER3 vs dashboard 8818... must-trip divergence, identity 19/20/21/32 arms, garbage==zero identity, salt 1/0 compute-through; + 9 `ra_auth` + 5 `soap_auth` decision vectors incl padded/lower stored, garbage/zero salt) |
| P-SRP-8 | `B=(3v+g^b)%N` SRP:154-157 | SRP6.cpp:37-39 | `AzerothSpec.Srp.hostPublicB`, `hostEphemeralWithB`/`hostEphemeral`, `publicBBytes32`, `saltWireBytes` | `hostPublicB_eq`/`_lt`/`_modEq` (`B ≡ 3v + g^b`), `hostEphemeralWithB_fields`, `hostEphemeral_b`/`_publicB`, `publicBBytes32_roundtrip`/`_length`, `saltWireBytes_eq`/`_roundtrip` in `lean/AzerothSpec/SrpTheorems.lean` | clean (`SrpAxiomAudit.lean`) | JEF-366 green (8 `ephemeral` vectors: b in {test,0,1,N,N+1}, v/s zero arms, tiny; B32 + salt-wire bytes exact) |
| P-SRP-9 | `generate_salt` SRP:97-103 | `SetRand(256)` SRP6.cpp:92-93 | `AzerothSpec.Srp.generateSalt` over `forcedRandomValue` (EXC-SRP-6) | `generateSalt_eq`/`_odd` over `forcedRandomValue_odd` + `fromBytesBe_*`/`forceFirstByte_*`/`forceLastByte_*` substrate in `lean/AzerothSpec/SrpTheorems.lean` (EXC-SRP-6 named) | clean (`SrpAxiomAudit.lean`) | JEF-366 shape-sampled (forcing VALUE has no callable unit, srp.rs:100-102 inline: 64x `generate_salt` 32B/odd/top-bit + 8x `host_ephemeral` B below N; value math Lean-pinned, EXC-SRP-6 named) |
| P-SRP-10 | A-guard SRP:183-188 | SRP6.cpp:69-78 | `AzerothSpec.Srp.aAccepted` (+ `calculateSessionKey`) | `aAccepted_iff`/`_eq_mod_ne` (first test subsumed), `aAccepted_zero`/`_primeN`/`_mul_primeN` rejection edges, `aAccepted_of_pos_lt`, `aAccepted_clientPublicA`, `calculateSessionKey_rejected`/`_rejected_k`, `logonProofStep_rejectA` (EXC-SRP-3) in `lean/AzerothSpec/SrpTheorems.lean` | clean (`SrpAxiomAudit.lean`) | JEF-366 green (A in {empty,[0],32 zeros} reject; {N,N-pad32,2N,3N} reject; {1,7,2^176,2^184,2^192,N-1,N+1,honest min+pad32} accept; overlong [7,0] accepts as 7) |
| P-SRP-11 | `u=SHA1(A‖B)` SRP:189-191 | SRP6.cpp:80-83 | `AzerothSpec.Srp.scramblerU` | `scramblerU_eq` (+ `sha1Of_*` part-order lemmas) in `lean/AzerothSpec/SrpTheorems.lean` | clean (`SrpAxiomAudit.lean`) | JEF-366 green (u echoed on 10 accept vectors, checked vs independent sha1+bigint chain; feed totals pinned at 55/56/57 bytes) |
| P-SRP-12 | `S=(A·v^u)^b%N` SRP:192 | SRP6.cpp:85 | `AzerothSpec.Srp.sessionValueS` over `modPow` | `sessionValueS_eq_pow_mod`, `sessionValueS_lt` over `modPowGo_spec`/`modPow_eq_pow_mod`/`modPow_lt`, `session_agreement_core` in `lean/AzerothSpec/SrpTheorems.lean` | clean (`SrpAxiomAudit.lean`) | JEF-366 green (S echoed on 10 accept vectors, checked vs independent chain incl 31-byte S vector) |
| P-SRP-13 | K interleave SRP:250-266; key hex SRP:242-244 | SRP6.cpp:127-154; AuthSocket.cpp:704 | `AzerothSpec.Srp.hashSessionKey`, `sessionKeyHex` | `hashSessionKey_length` (= 40), `session_key_agreement` + `verifier_session_key_agreement` (both sides same `K`), `calculateSessionKey_client_agreement` + `_minimal`/`_padded32` variants, `sessionKeyHex_eq`/`_parse` in `lean/AzerothSpec/SrpTheorems.lean` | clean (`SrpAxiomAudit.lean`) | JEF-366 green (K bytes + Khex on 10 session + 7 proof vectors incl K-trailing-zero feed-strip and 31-byte S pad path) |
| P-SRP-14 | M1 SRP:198-215 | SRP6.cpp:44-67 | `AzerothSpec.Srp.proofT3`, `expectedProofM`, `calculateProof` | `proofT3_eq`, `expectedProofM_eq`, `calculateProof_m`/`_fields`, `xorBytes_length`/`_self`, `getByte_*` in `lean/AzerothSpec/SrpTheorems.lean` | clean (`SrpAxiomAudit.lean`) | JEF-366 green (7 `proof` vectors: canonical, mixed-case as-sent user, a in {test,1,136,176,210}; M1 exact incl M-trailing-zero) |
| P-SRP-15 | `proof_matches` SRP:219-221 + AUTH:1401 | `Proof` SRP6.cpp:156-164 (false-on-match) + AuthSocket.cpp:639 | `AzerothSpec.Srp.proofMatches` (characterized trap, observable identical) | `proofMatches_iff`/`_self`/`_false_of_ne`/`_calculateProof` in `lean/AzerothSpec/SrpTheorems.lean` | clean (`SrpAxiomAudit.lean`) | JEF-366 green (`proof-mismatch` vector: true M1 matches, bit-flipped M1 rejects) |
| P-SRP-16 | M2 SRP:225-231 | `Finalize` SRP6.cpp:168-175 | `AzerothSpec.Srp.serverProofM2` | `serverProofM2_eq` in `lean/AzerothSpec/SrpTheorems.lean` | clean (`SrpAxiomAudit.lean`) | JEF-366 green (M2 exact on all 7 `proof` vectors incl K/M trailing-zero feed strips) |
| P-SRP-17 | reconnect value + wire AUTH:1119-1125 (helper :932-942) | AuthSocket.cpp:874-876 | `AzerothSpec.Srp.randomBiguint`, `reconnectChallenge` (EXC-SRP-6 class) | `randomBiguint_eq`/`_odd` (EXC-SRP-6 class), `reconnectChallenge_fst`/`_snd`/`_snd_length` in `lean/AzerothSpec/SrpTheorems.lean` | clean (`SrpAxiomAudit.lean`) | JEF-366 NOT-diffed (value math inline random + packet inline AUTH:1119-1125, no callable unit; EXC-SRP-6 class named; shape covered by P-SRP-9 sampling) |
| P-SRP-18 | reconnect proof SRP:271-286; guards AUTH:1566-1574 | AuthSocket.cpp:901-914 | `AzerothSpec.Srp.reconnectGuard`, `verifyReconnectProof`, `reconnectProofStep` (EXC-SRP-4 at version arm) | `reconnectGuard_none`/`_some_iff` + `reconnectGuard_rejects_*`, `verifyReconnectProof_iff`/`_self`/`_false_of_ne`, `reconnectProofStep_guard`/`_guard_none`/`_invalid`/`_invalid_precedes_version`/`_version_silent` (EXC-SRP-4)/`_authenticated`/`_self_authenticates` in `lean/AzerothSpec/SrpTheorems.lean` | clean (`SrpAxiomAudit.lean`) | JEF-366 green on `verifyReconnectProof` (11 vectors: honest, r2/r1 flip, 55/56/57 totals, trail-zero R1, r1-zero empty feed, empty-login/zero-proof/zero-key compute-through) + reconnect-success tail; guards + `reconnectProofStep` orchestration NOT-diffed (AUTH:1566-1608 inline, no callable unit; EXC-SRP-4 named) |
| P-SRP-19 | challenge layout PKT:189-216 | AuthSocket.cpp:405-440 | `AzerothSpec.Srp.logonChallengeSuccess`, `challengeFailure`, `versionChallenge` | `logonChallengeSuccess_some`/`_none_ge`/`_none_lt`/`_length_*`, `challengeFailure_eq`/`_length`, `versionChallenge_length`, `command_and_result_bytes` + `result_bytes_distinct` in `lean/AzerothSpec/SrpTheorems.lean` | clean (`SrpAxiomAudit.lean`) | JEF-366 green (9 `challenge_pkt` vectors: builds 5427/5428/5875/6005/8089 x PIN none/some incl 5428 tail-0 edge + 1-byte and 31-byte salts; `consts` wire vector; 3 `challengeFailure` vectors) |
| P-SRP-20 | proof success PKT:237-252 | AuthSocket.cpp:156-195 | `AzerothSpec.Srp.logonProofSuccess`, `u32Le`/`u16Le` | `logonProofSuccess_*`, `u32Le_u16Le_length`/`_pins`, `logonFailure_eq`/`_length`/`_pins`, `logonProofStep_versionInvalid`/`_authenticated`/`_honest_client_authenticates` in `lean/AzerothSpec/SrpTheorems.lean` | clean (`SrpAxiomAudit.lean`) | JEF-366 green (7 `proof_success_pkt` vectors: builds 0/5875/6298/6299/8088/8089/65535 all three arms; `logonFailure` pairs via `failure_pkts`) |
| P-SRP-21 | wrong-password reply AUTH:1499-1503 | AuthSocket.cpp:761-769 | `AzerothSpec.Srp.wrongPasswordReply` (+ `logonProofStep`) | `wrongPasswordReply_*`, `logonProofStep_wrongPassword_*`, `logonProofStep_mismatch_precedes_version` in `lean/AzerothSpec/SrpTheorems.lean` | clean (`SrpAxiomAudit.lean`) | JEF-366 half (builder `build_logon_failure` diffed via `failure_pkts`; the `build > 6005` +[0,0] arm NOT-diffed, AUTH:1499-1503 inline, no callable unit) |
| P-SRP-22 | version `SHA1(A‖integrity)` AUTH:889-921 | AuthSocket.cpp:1390-1426 | OUT (adjacent; result enters `logonProofStep`/`reconnectProofStep` as a `Bool`) | — | — | — |
| P-SRP-23 | broken DB v/s AUTH:1205-1214 | AuthSocket.cpp:367-372 | `AzerothSpec.Srp.parseNonzeroHex`, `dbGate` (none → `challengeFailure wowFailFailNoaccess`) | `parseNonzeroHex_eq_some_iff`, `parseNonzeroHex_eq_none_iff`, `dbGate_eq_some_iff`, `dbGate_eq_none_iff`, `dbGate_some_nonzero`, `dbGate_rejects_*`, `challengeFailure_noaccess_pin` in `lean/AzerothSpec/SrpTheorems.lean` | clean (`SrpAxiomAudit.lean`) | JEF-366 half (`bn_from_hex` halves diffed via `hex` family incl None/zero arms; `dbGate` composition NOT-diffed, AUTH:1205-1214 inline, no callable unit; `challengeFailure` 0x0D shape diffed) |

SRP named exceptions (JEF-363; never silent drift; parity issues
JEF-368..373, all Backlog): EXC-SRP-1 Unicode uppercase (Rust full
`to_uppercase` SRP:83-84 vs C++ ASCII-only, Util.h:182-189,351); EXC-SRP-2
verifier zero/garbage-salt compute-through (SRP:112 vs SRP6.cpp:99-100
false-return; logon path recovered by P-SRP-23); EXC-SRP-3 `A`-reject close
(AUTH:1348-1357) vs C++ silent hang (AuthSocket.cpp:592-596); EXC-SRP-4
reconnect version-mismatch close (AUTH:1595-1601) vs C++ dead-packet hang
(AuthSocket.cpp:916-922); EXC-SRP-5 RA/SOAP integer compare with
garbage→0 (remote_admin.rs:105-110, soap.rs:112-119) vs C++ gated
exact-string compare (AccountMgr.cpp:271-273, SRP6.cpp:166) — diverges on
non-canonical DB hex only; EXC-SRP-6 randomness top-bit forcing
(SRP:100-101,146-147; AUTH:935-940) vs `BN_rand(·,0,1)`
(SRP6.cpp:37,92; AuthSocket.cpp:430,874) — observable impact gated on
U-SRP-1, production evidence favors agreement.

Unresolved: U-SRP-1 `BN_rand(top=0)` [JEF-335 verdict JEF-471: stays under filed EXC-SRP-6 — repo-wide SetRand census (all top=0/bottom=1) + version-pin sweep (no pin anywhere, deployed OpenSSL unpinned); host exec needed]; U-SRP-2 `BN_hex2bn`/`BN_bn2hex` edges [verdict: stays open as host check — gates + hex fns read both sides, risky partial/AsHexStr rows named, no EXC owns the logon-gate edges, nothing proven divergent, no issue]; U-SRP-3 no
C++ execution, static reads only (srp_golden computes both sides in Rust) [JEF-335 verdict: standing methodological caveat].

Slice JEF-364 (SRP model) landed `lean/AzerothSpec/Srp.lean`: total
definitions for all 22 in-model pins over a `Nat`/byte-list substrate with
SHA-1, uppercase, and random bytes as explicit inputs. EXC-SRP-1..6 stay
named at their exact definitions; P-SRP-22 stays OUT as an input. Theorems
(JEF-365), vector DRT (JEF-366), and the gate leg (JEF-367) follow.

## Opcode dispatch totality (JEF-328)

Inventory JEF-375 (t185): 10 pins P-OPC-1..10, 4 silent-drop arms
EXC-OPC-1..4, 3 divergences D1/D2/D3 (filed JEF-380..382, Backlog).
Verdict: ONE enumeration `lean/AzerothSpec/Opcode.lean` — a single
linear pure pipeline over one table substrate: header range check,
socket bypass, queue admission (chat type as extraction input),
flood gate, status filter (flood before status, as both codebases
order it), into a disposition enum (`execute`, logged/silent drop,
close, socket-handled). The table is DATA: pipeline steps take the
slot row as input and `opcodeTable` carries all 828 slots in
dispatch projection (status, processing, registered; names and
handlers OUT with handler behavior) for the slot-by-slot DRT.
Coverage and classification only; handler behavior stays OUT.
Table = `mangos-protocol/src/opcode_table.rs`, REG =
`mangos-protocol/src/opcodes.rs`, WIRE =
`mangos-protocol/src/world.rs`, CORE =
`mangosd/src/session_core.rs`, SOCK = `mangosd/src/socket.rs`,
TICK = `mangosd/src/world_actor/tick.rs` unless noted. Totality
theorems JEF-377, table DRT JEF-378, gate JEF-379.

| ID | Rust | C++ | Lean def | Theorems | Axioms | DRT |
| P-OPC-1 | census 828/826/525/276: WIRE:17, Table:841, census test REG:56-74; split Never 525 (521 maxType + 87/129/458/493), LoggedIn 290 (112 maxType), Authed 8, Transfer 1 (220), LROLO 2 (284/523), Unhandled 2 (512 Table:4427, 826 Table:6625) | `NUM_MSG_TYPES=828` Opcodes_1_12_1.h:830, gap 825→827 :828-829, 512 enum-only :515, registrations Opcodes.cpp, fallback Opcodes.h:190-196 + Opcodes.cpp:31 | `AzerothSpec.Opcode.opcodeTable`, `numMsgTypes`, `SessionStatus`/`statusCode`/`statusOfCode`, `PacketProcessing`/`processingCode`/`processingOfCode` + aliases, `OpcodeMeta`, `emptyOpcodeMeta`, `opcodeMeta`, `lookupOpcode` (`lean/AzerothSpec/Opcode.lean`) | `opcodeTable_length`, `count_*` + `status_counts_sum`/`processing_counts_sum` (828-slot partitions), `unregistered_slots`/`unhandled_slots`/`empty_row_slots`/`never_live_slots`/`authed_slots`, `opcodeMeta_eq_none_iff`/`_of_lt` + `lookupOpcode_eq_some_iff`/`_eq_none_iff`, `statusOfCode_statusCode`/`statusCode_statusOfCode`/`processingOfCode_processingCode`/`processingCode_processingOfCode` in `lean/AzerothSpec/OpcodeTheorems.lean` | clean (`OpcodeAxiomAudit.lean`) | JEF-378 green: all 828 `slot` vectors agree row-for-row vs `OPCODE_TABLE` (status/processing/registered); repo census test executed (`census_matches_cpp` + `spot_checks_and_gap_slot` pass); census pins re-asserted (never 525, maxType-silent 524, unreg 512/826, live-never 87/129/458/493, sole-112, authed-8, transfer-220, lrolo 284/523) |
| P-OPC-2 | socket bypass ping/auth SOCK:250-261 | WorldSocket.cpp:161-170 | `AzerothSpec.Opcode.cmsgPing`, `cmsgAuthSession`, `socketRoute`, `SocketRoute`, `inboundPacket` | `socketRoute_ping`/`_ping_iff`/`_auth_iff`/`_exhaustive`, `inboundPacket_ping`/`_auth`, `inboundPacket_ping_irrelevant`/`_auth_irrelevant` (table rows never consulted), `socketRoute_counts_with_session`/`_without_session`, `inbound_slot_census_with_session`/`_without_session` in `lean/AzerothSpec/OpcodeTheorems.lean` | clean (`OpcodeAxiomAudit.lean`) | JEF-378 half: ping/auth/chat constants diffed via `consts` (476/493/149); the route itself NOT-diffed (inline async `handle_packet`, no callable unit — SRP/CBT-18 precedent); bypass-row admission values in the `slot` goldens are counterfactual (rows never consulted, pinned by theorems) |
| P-OPC-3 | unauthed close SOCK:263-271 (+ re-auth close :253-259) | WorldSocket.cpp:171-175 (+ :164-168) | `AzerothSpec.Opcode.socketRoute` (`closeUnauthed`/`closeReauth`), `CloseReason`, `inboundPacket` close arms | `socketRoute_closeReauth_iff`/`_closeUnauthed_iff`/`_forward_iff`, `inboundPacket_reauth`/`_unauthed`, `inboundPacket_done_range`/`_ne_done_execute` in `lean/AzerothSpec/OpcodeTheorems.lean` | clean (`OpcodeAxiomAudit.lean`) | JEF-378 NOT-diffed: unauthed/re-auth closes are inline in `handle_packet` with no callable unit; constants covered under P-OPC-2; route structure by code pin (SOCK:250-271) + model theorems |
| P-OPC-4 | malformed predicate WIRE:287-304, log+close SOCK:186-197 | WorldSocket.cpp:105-108 (same predicate/text, D1 disposition) | `AzerothSpec.Opcode.headerCheck`, `MalformedHeader`, `malformedSize`, `malformedOpcode`, `maxClientPacketSize`, `payloadLen` (D1 at `inboundPacket`) | `headerCheck_eq_none_iff` + `headerCheck_sizeTooSmall_iff`/`_sizeTooLarge_iff`/`_opcodeOutOfRange_iff` (written priority), `headerCheck_some_fields`/`_boundary_pins`, `payloadLen_eq`/`_add_of_accepted`, `inboundPacket_malformed` (D1 named: Rust close pinned), `inbound_slot_census_malformed_size` in `lean/AzerothSpec/OpcodeTheorems.lean` | clean (`OpcodeAxiomAudit.lean`) | JEF-378 green on the predicate: 15 `header` vectors vs the real `ClientHeader::decode` (written priority small>large>range, 4/0x2800/828 boundaries, u16/u32 edges, `payload_len` on accept); D1 disposition (close vs stall) NOT-diffed — verdict only, model pins the Rust close |
| P-OPC-5 | queue admission + chat reroute CORE:27-49, Continue SOCK:273-274 | WorldSession.cpp:220-282; chat values SharedDefines.h:1207-1228,1301-1309 | `AzerothSpec.Opcode.queueAdmission`, `QueueAdmission`, `chatProcessing`, `chatTypeFromBytes`, `cmsgMessageChat` (EXC-OPC-1 at maxType arm) | `queueAdmission_dropSilently_iff`/`queueAdmission_maxType_drop` (EXC-OPC-1) + `queueAdmission_slot_census` (524 silent/304 queued), `queueAdmission_chat_rerouted`/`_queue_row`/`_queue_cases`/`_queue_ne_maxType`/`_ignore_chatType`, `chatProcessing_async_iff`/`_map_iff`/`_range`/`_ne_maxType`, `chatTypeFromBytes_mod_congr`/`_lt`/`_pins` in `lean/AzerothSpec/OpcodeTheorems.lean` | clean (`OpcodeAxiomAudit.lean`) | JEF-378 green: 828 empty-body admissions vs the real `queue_admission` (524 silent = EXC-OPC-1) + 21 `chat` vectors (11 async/3 map/7 world incl table neighbors) + 8 `chatbody` (reroute, short fallthrough, non-chat ignore, [1,2,3,4]→0x04030201 byte-order pin) |
| P-OPC-6 | status filter + log map CORE:179-226, TICK:803-831 | WorldSession.cpp:470-523 + :285 | `AzerothSpec.Opcode.statusStep`, `SessionFlags`, `Dispatch`, `UnexpectedReason`, `logLevelOfDispatch`, `dispositionOfDispatch`, `processPacket`, `Disposition`, `LogLevel` | `statusStep_*` branch family + `statusStep_execute_iff`/`_dropSilent_iff`/`_unexpected_*_iff`/`_dropNotAllowed_iff`/`_dropUnhandled_iff` + `statusStep_combo_census`/`_reason_census` (every status-by-flag combination exactly one verdict), `processPacket_fst_eq_iff`/`_execute_iff`/`_cases`, `logLevelOfDispatch_pins`/`_none_iff`, `dispositionOfDispatch_*` (`_dropLogged_iff` level agreement, `_injective`, `_ne_socket`) in `lean/AzerothSpec/OpcodeTheorems.lean` | clean (`OpcodeAxiomAudit.lean`) | JEF-378 green (session-gating): full 96 status×flag census vs the real `SessionCore::process` — verdict + full flag state on every combo; all 4 unexpected reasons with exact text; EXC-OPC-2 ×4, EXC-OPC-3 ×4; `silent-unexpected` unhit (no new silent arm); per-slot canonical verdicts (300 execute/525 notAllowed/2 unhandled/1 stillInWorld) |
| P-OPC-7 | authed clears recently-logged-out CORE:215-222 | WorldSession.cpp:500-512 (clear :510) | `AzerothSpec.Opcode.statusStep` authed arm | `statusStep_authed_execute`/`_authed_stillInQueue`, `statusStep_recentlyLoggedOut_false_iff`/`_flags_change_iff`/`_flags_preserved`/`_snd_eq_of_ne_authed` (authed execute is the only flag write), `processPacket_refusal_preserves_recentlyLoggedOut` (flood refusal cannot clear it) in `lean/AzerothSpec/OpcodeTheorems.lean` | clean (`OpcodeAxiomAudit.lean`) | JEF-378 green: authed clear proved on all 4 (recently-logged-out, out-of-queue) combos — verdict Execute + flags showing cleared bit, diffed directly via in-crate read; other 92 combos assert flags preserved; flood-refusal preservation by theorem + code path (refusal returns before the match) |
| P-OPC-8 | flood exempt10/very-slow11/slow5, 2/8/300, reset CORE:81-157,138-140, TICK:425; break consumes popped CORE:67-70, TICK:832-850 | WorldSession.cpp:1167-1231, :373-374, break :463-464 (D3 log/sanction) | `AzerothSpec.Opcode.allowPacket`, `FloodCounters`, `floodExemptList`/`floodVerySlowList`/`floodSlowList` + tests, `floodVerySlowLimit`/`floodSlowLimit`/`floodTotalLimit`, `floodKicks`, `SessionState`, `processPacket`, `drainFrom`, `drainPackets` (D3 at `allowPacket`/`floodKicks`) | `flood_range_census`/`flood_list_*` (10/11/5 pairwise disjoint), `allowPacket_exempt`/`_total`/`_slow`/`_verySlow`/`_verdict_iff`/`_refusal_counted`/`_counters_mono`/`_boundary_pins`, `floodKicks_eq_true_iff`/`_default` (D3), `processPacket_floodBreak_iff`/`_flood_counters`, `drainFrom_length_accounting`/`_cons_floodBreak`/`_floodKicked_implies`/`_no_flood_clean`, `drainPackets_cons_reset`/`_length_accounting` in `lean/AzerothSpec/OpcodeTheorems.lean` | clean (`OpcodeAxiomAudit.lean`) | JEF-378 green on the decision: 29 per-opcode probes (10 exempt/11 vslow/5 slow/3 neutral) + 8 boundary sequences (2/8/300 both ways, exempt non-count, vslow-counts-as-slow fallthrough, refusal-raised counters, `begin_update` reset) vs the real `allow_packet`; D3 kick bit NOT-diffed (private const + inline test — code pin world_actor.rs:218/tick.rs:846); sanction default 8 NOT-diffed (inline config default) |
| P-OPC-9 | dead arms: wrong-status never built CORE:66/TICK:825; unhandled unreachable (maxType rows); tick none-arm TICK:428; vacuous test CORE:319-324 | no registered `STATUS_UNHANDLED` row (Opcodes.cpp:31 only); nonexistent-opcode arm dead WorldSocket.cpp:146-150 | `AzerothSpec.Opcode.statusStepByCode`, `drainFrom` none arm + `DrainResult.skippedUnknown` (EXC-OPC-4), `emptyOpcodeMeta` | `statusStep_ne_dropWrongStatus`, `statusStepByCode_wrongStatus_iff`/`table_statusStepByCode_ne_wrongStatus` (wrong-status needs code from 6), `processPacket_ne_dropWrongStatus`/`drainFrom_dispatches_ne_wrongStatus`, `opcodeMeta_unhandled_cases`/`unhandled_never_queued`/`production_ne_dropUnhandled`, `drainFrom_skippedZero_of_all_lt`/`_skipped_pos_exists`/`production_skippedUnknown_zero` (EXC-OPC-4), `dispatch_reachability_pins` + `processPacket_cases` in `lean/AzerothSpec/OpcodeTheorems.lean` | clean (`OpcodeAxiomAudit.lean`) | JEF-378 green by construction: wrong-status never produced on any of the 1006 vectors (dead by closed-enum code pin + theorems); unhandled reached only via the slot-512 fallback row (status rep + slot vectors agree `DropUnhandled`); EXC-OPC-4 skip NOT-diffed (inline tick arm, unreachable — proven zero in theorems) |
| P-OPC-10 | single-FIFO fan-in: class discarded SOCK:275, push world_actor.rs:2186-2189, drain TICK:426 | 5 queues WorldSession.h:784, passes World.cpp:1954-1955/:2751, Maps/Map.cpp:865-866 (D2) | `AzerothSpec.Opcode.enqueuePacket`, `drainFrom`, `SocketStage` (D2 at `enqueuePacket`/`inboundPacket`) | `enqueuePacket_eq_append` (D2 named: class discarded, opcode only)/`_length`/`_mem_iff`/`_cons`/`_all_lt`, `inboundPacket_queued_of_admission`/`_queued_iff`/`_cases`, `drainFrom_cons_continue`/`drainFrom_length_accounting` (front-first, exact-once), `inbound_queued_status_census`/`inbound_chat_queued_census` in `lean/AzerothSpec/OpcodeTheorems.lean` | clean (`OpcodeAxiomAudit.lean`) | JEF-378 NOT-diffed on composition: fan-in push and the drain loop are inline (socket send + tick while-let); D2 named; every called unit IS diffed (admission/process/allow/reset); queue order by code pin + model drain theorems |

Opcode named exceptions (JEF-375; never silent drift; faithful/dead,
named not filed): EXC-OPC-1 maxType queue skip, 524 slots silent
(CORE:32-34 → SOCK:274; C++ log commented out
WorldSession.cpp:270-278); EXC-OPC-2 logged-in/no-player/
recently-logged-out silent drop (CORE:186-187 → TICK:810;
WorldSession.cpp:474-479); EXC-OPC-3 logged-in/in-player/
not-in-world silent drop (CORE:191-195 → TICK:810;
WorldSession.cpp:480-484); EXC-OPC-4 tick lookup-none silent
continue, unreachable, no C++ counterpart (TICK:428-429).
Divergences filed as parity issues: D1 malformed-header close vs
C++ bare-return stall (JEF-380); D2 queue-class collapse to one
FIFO (JEF-381); D3 flood log/sanction shape, counts identical
(JEF-382). All Backlog; modeled as Rust behaves.

Unresolved: U-OPC-1 sanction default [JEF-335 verdict JEF-471: SPLIT — default 8=KICK PIN both sides; mute/ban/immunity/log remainder stays under D3/JEF-382 filed]; U-OPC-2 malformed-stall aftermath [verdict: TRACED-CLOSE under D1/JEF-380 — pre-auth self-heals via 10s timeout, post-auth half-dead vs Rust close];
U-OPC-3 per-combo census counts (verified read-only by two
methods in JEF-375 and by full 828-slot parse-back in JEF-376;
repo census test EXECUTED in JEF-378: `census_matches_cpp` +
`spot_checks_and_gap_slot` pass, and the DRT re-asserts the
census slot-by-slot against `OPCODE_TABLE`) [JEF-335 verdict: closed, confirmed pin].

Slice JEF-376 (opcode model) landed `lean/AzerothSpec/Opcode.lean`:
the 828-slot table in dispatch projection plus total definitions
for the full pipeline — header check, socket route, queue
admission with the chat extraction input, flood gate, status
filter, dispositions, and the one-update drain. EXC-OPC-1..4 and
D1/D2/D3 stay named at their exact definitions; handler behavior
stays OUT. Totality theorems (JEF-377), table DRT (JEF-378), and
the gate leg (JEF-379) follow.

## Threat tables (JEF-329)

Inventory JEF-383 (t18b): 27 pins P-THR-1..27, 18 divergences
EXC-THR-1..18 (parity issues JEF-388..398, Backlog). Verdict: ONE
model `lean/AzerothSpec/Threat.lean` — one ordered-list state serves
transitions, victim selection, and the hated-by fan-outs, so there
are no submodels. Timer-core reuse is DENIED: no duration or timer
fields exist in the Rust crate or the C++ `Threat/` files, so taunt
is modeled as apply/fade EVENTS and the DRT will be UNTIMED op
sequences (no `now_ms` in this seam). Damage and healing AMOUNTS are
inputs; only their conversion into, division of, and accumulation
as threat is modeled. LIB/MGR/HB = `mangos-threat/src/lib.rs`,
`manager.rs`, `hated_by.rs`; AI = `mangos-map/src/ai.rs`,
DMG = `spells/damage.rs` unless noted. Theorems JEF-385, trace DRT
JEF-386, gate JEF-387.

| ID | Rust | C++ | Lean def | Theorems | Axioms | DRT |
| P-THR-1 | `calc_threat` LIB:166-186 | `CalcThreat` ThreatManager.cpp:35-52 | `AzerothSpec.Threat.calcThreat` (`lean/AzerothSpec/Threat.lean`) | `calcThreat_zero`, `calcThreat_no_spell`, `calcThreat_spell_no_crit`, `calcThreat_spell_crit`, `calcThreat_calcHost_pins`, `calcThreat_idHost_pins` (zero early-out before any modifier; spellmod then crit then total, in written order; calcHost census 61/21/11/0) in `lean/AzerothSpec/ThreatTheorems.lean` | clean (`ThreatAxiomAudit.lean`) | JEF-386 green: `calc-zero` s0 (zero early-out pre-modifier), `calc-no-spell`/`calc-spell-nocrit`/`calc-spell-crit` s0 (spellmod-then-crit-then-total order), `calc-modshape` s0-1; exact Rat↔f32 verdicts. Finding: match. |
| P-THR-2 | `entry_add_threat` MGR:164-193 (+ clamp :170-171, pet hook :187-192) | ThreatManager.cpp:92-114 | `entryAddThreat`, `entryAddCore`, `petRegisterGo`, `petOwnerToRegister`, `clampThreat` | `clampThreat_nonneg`, `clampThreat_of_nonneg`, `clampThreat_of_neg`, `clampThreat_zero`, `clampThreat_idem`, `clampThreat_eq_zero_or_self`, `clampThreat_eq_zero_iff`, `clampThreat_mono`, `clampThreat_add_neg_pin`, `updateFirstRef_length`, `updateFirstRef_of_missing`, `mem_updateFirstRef`, `updateFirstRef_threatsNonneg`, `updateLocatedRef_preserves_threatsNonneg`, `entryAdd_of_missing`, `entryAddThreat_eq_core_of_no_pet`, `entryAddCore_preserves_threatsNonneg_of_online`, `entryAddThreat_preserves_threatsNonneg_of_online_no_pet`, `entryAdd_clamp_and_add_pins`, `entryAdd_missing_pin`, `entryAdd_offline_refresh_pin`, `entryAdd_offline_stays_offline_pin`, `petOwnerToRegister_pins`, `petRegisterGo_stop_pins`, `entryAdd_pet_chain_pins` (stored sums clamp at exact zero; online entry adds preserve all-rows non-negative from a non-negative table; pet chain registers owners at zero on non-negative deltas only) in `lean/AzerothSpec/ThreatTheorems.lean` | clean (`ThreatAxiomAudit.lean`) | JEF-386 green: `entry-clamp` s1 (clamp-zero-survives pin), `entry-missing` (missing-noop arms), `entry-pet-chain` (pet-chain zeros), `entry-pet-negative`/`-self-stop`/`-gm`/`-reject`, `direct-create`/`direct-offline-row` creation paths. Finding: match. |
| P-THR-3 | dirty-on-change MGR:179-185 | ThreatManager.cpp:495-498 | `threatensOrder` (applied in `entryAddCore`) | `threatensOrder_current_loss`, `threatensOrder_current_gain`, `threatensOrder_other_gain`, `threatensOrder_other_loss`, `threatensOrder_zero`, `entryAddCore_dirty_pins` (full sign/current truth table through the entry core, zero delta inert) in `lean/AzerothSpec/ThreatTheorems.lean` | clean (`ThreatAxiomAudit.lean`) | JEF-386 green: `dirty-quadrants` (sign/current truth table), `online-dirty-clean` s5 (110-vs-100 stays clean), `online-dirty-mark` s5 (111-vs-100 dirties). Finding: match. |
| P-THR-4 | `add_threat_directly` MGR:296-327 (+ `container_add_threat` :276-294) | ThreatManager.cpp:407-427 (+ :223-232) | `addThreatDirectly`, `containerAddThreat` | `containerAddThreat_probe_pins`, `addThreatDirectly_self`, `addThreatDirectly_gate_false`, `addThreatDirectly_creation_pins`, `addThreatDirectly_gm_created_offline_pin` (negative first add creates at clamped zero; noNew; GM creation forced offline) in `lean/AzerothSpec/ThreatTheorems.lean` | clean (`ThreatAxiomAudit.lean`) | JEF-386 green: `direct-create` (negative first add creates at clamped zero), `direct-gates`, `direct-offline-row`. Finding: match. |
| P-THR-5 | `add_threat` MGR:329-358, `add_threat_simple` :360-364, host trait LIB:108-161; production host AI:921-995, wrappers AI:1692-1736, ensure AI:1083-1128 | ThreatManager.cpp:372-405, ThreatManager.h:205 | `addThreat`, `addThreatSimple`, `ThreatHost`, `AddDecision`; live: `liveThreatHost`, `LiveHostInputs`, `ensureManager`, `liveAddThreat`, `liveAddThreatFull` | `newManager_fields`, `threatsNonneg_newManager`, `addThreat_self_and_reject`, `addThreat_zeroed_assist_creates_zero_pin`, `addThreat_noThreat_spell_pins`, `addThreatSimple_eq`, `addThreatSimple_idHost_pins`, `live_spellmod_identity_exc9`, `live_total_and_crit`, `live_addGate_exc5`, `live_directGate_exc6`, `live_gm_and_refresh_exc7`, `live_pet_none_exc8`, `live_entryAddThreat_eq_core_exc8`, `live_area_and_valid_exc1_exc12`, `ensureManager_pins_exc11`, `liveAddThreat_pins` (live host stubs EXC-THR-9/5/6/7/8/1/12; EXC-THR-18 any-GUID owner; EXC-THR-11 any present row gets a table; zeroedAssist unreachable live) in `lean/AzerothSpec/ThreatTheorems.lean` | clean (`ThreatAxiomAudit.lean`) | JEF-386 green: `gated-reject`, `gated-zeroed-assist`, `gated-no-threat` s3 (nothreat-adds-existing 16.0), `gated-calc-compose`, `simple-defaults`; live `live-host-gates`/`-dead`/`-melee`/`-crit` probes, `live-add-basic`/`-dead`/`-gates`/`-full` (ensure-absent-noop, add-dead-reject, addfull-nothreat). Finding: match. |
| P-THR-6 | percent delta + either-container add MGR:366-391 | ThreatManager.h:60-64 | `percentDelta`, `addThreatPercentTo` | `percentDelta_neg100`, `percentDelta_of_ne`, `percentDelta_edges`, `percentDelta_raw_pins`, `addThreatPercentTo_of_missing`, `addThreatPercentTo_pins` (exact -100 negation arm; raw delta itself unclamped; either-container path never deletes) in `lean/AzerothSpec/ThreatTheorems.lean` | clean (`ThreatAxiomAudit.lean`) | JEF-386 green: `pct-basic`, `pct-neg100` (exact -100 arm), `pct-missing`. Finding: match. |
| P-THR-7 | `modify_threat_percent` MGR:393-409; script reset AI:1228-1251 | ThreatManager.cpp:236-248, :431 | `modifyThreatPercent`, `resetThreat` | `modifyThreatPercent_of_not_online`, `modifyThreatPercent_boundary_pins`, `modifyThreatPercent_offline_below_pin`, `resetThreat_pins` (offline and missing untouched at every percent; -100 keeps at zero, -101 deletes online only) in `lean/AzerothSpec/ThreatTheorems.lean` | clean (`ThreatAxiomAudit.lean`) | JEF-386 green: `modify-online-only`, `modify-delete` (-101 deletes online only); live `live-reset` (reset-mixed), `live-script-pct` script arm. Finding: match. |
| P-THR-8 | set/temp threat MGR:411-457 | ThreatManager.h:58, :76-95 | `setThreatOf`, `setTempThreatOf`, `setTempModifierOf`, `resetTempThreatOf` | `setThreatOf_pins`, `setTempThreatOf_pins`, `temp_zero_asymmetry_pins`, `setTempModifierOf_pin`, `resetTempThreatOf_of_zero_modifier`, `resetTempThreatOf_roundtrip_pin`, `resetTempThreatOf_clamped_no_restore_pin` (set-level clamps through the delta; stored temp modifier keeps its pre-clamp value; clamped reset lands on 15, not the original 10) in `lean/AzerothSpec/ThreatTheorems.lean` | clean (`ThreatAxiomAudit.lean`) | JEF-386 green: `set-level`, `set-temp-roundtrip`, `set-temp-clamped` (temp-clamped-15 pin), `temp-zero-asymmetry`, `reset-zero-noop`. Finding: match. |
| P-THR-9 | `taunt_apply`/`taunt_fade_out` MGR:459-480; ARM A: `ATTACK_ME` arm EFF:1527-1578 + `set_current_victim_if_can` wrapper AI:1710-1719; ARM E: none-arm gate AI:2321-2336; ARM BC: aura add arm AURA:2064-2077/:2112-2118, remove arm AURA:3425-3438/:3508-3517, `taunt_aura_apply`/`taunt_aura_fade` wrappers AI:1806-1926; ARM D: `select_taunt_target` TSEL:256-272 + consults AI:1463-1478/:2306-2320 + wrapper GM gates `:7550`/`:7580` | ThreatManager.cpp:458-477; ARM A: `EffectTaunt` SpellEffects.cpp:3254-3293; ARM E: `SelectHostileTarget` tail Unit.cpp:7691-7714; ARM BC: `HandleModTaunt` SpellAuras.cpp:3829-3857 + `TauntApply`/`TauntFadeOut` Unit.cpp:7546-7572/:7576-7612; ARM D: head Unit.cpp:7666-7670 over `GetTauntTarget` :7632-7645 (C'Thun filter boss_cthun.cpp:406) | `tauntApply`, `tauntFadeOut` (apply/fade events; no timer); ARM A: `effectTauntStep` (live permanent bump + instant switch); ARM E: `callerEvadeStep` (none + taunt-presence composition); ARM BC: `tauntAuraApplyStep`/`tauntAuraFadeStep` (wrapper gates + raise/fade-reselect-evict composition); ARM D: `liveSelectVictim` (taunt-first head over threat fallthrough) | `excThr3EffectTaunt_eq`, `tauntApply_of_no_online_row`, `tauntApply_of_no_victim`, `tauntApply_of_not_applicable`, `tauntApply_raises_pin`, `tauntApply_second_noop_pin`, `tauntApply_noop_pins`, `tauntApply_offline_current_level_pin`, `tauntFadeOut_of_not_online`, `taunt_fade_roundtrip_pin`, `taunt_fade_after_damage_pin`, `taunt_fade_after_clamped_loss_pin`, `tauntFadeOut_noop_pins`, `effectTauntStep_of_not_creature`, `effectTauntStep_of_dead_victim`, `effectTauntStep_of_absent_taunter`, `effectTauntStep_of_already`, `effectTauntStep_of_no_table`, `effectTauntStep_of_no_victim`, `effectTauntStep_raises_and_switches_pin`, `effectTauntStep_rowless_seats_row_pin`, `callerEvadeStep_of_some`, `callerEvadeStep_none_held`, `callerEvadeStep_none_unheld`, `callerEvadeStep_unheld_fresh`, `tauntAuraApplyStep_of_not_creature`, `tauntAuraApplyStep_of_dead_victim`, `tauntAuraApplyStep_of_dead_taunter`, `tauntAuraApplyStep_of_already`, `tauntAuraApplyStep_of_no_table`, `tauntAuraApplyStep_raises_pin`, `tauntAuraApplyStep_no_current_noop_pin`, `tauntAuraApplyStep_rowless_noop_pin`, `tauntAuraFadeStep_of_not_creature`, `tauntAuraFadeStep_of_dead_victim`, `tauntAuraFadeStep_of_dead_taunter`, `tauntAuraFadeStep_of_melee_ne`, `tauntAuraFadeStep_of_no_table`, `tauntAuraFadeStep_evicts_on_empty`, `tauntAuraFadeStep_evict_wipe_pin`, `tauntAuraFadeStep_fade_reselect_pin`, `tauntAuraFadeStep_fade_after_damage_pin`, `tauntAuraApplyStep_of_gm`, `tauntAuraFadeStep_of_gm`, `liveSelectVictim_of_no_casters`, `liveSelectVictim_head_pins`, `liveSelectVictim_skip_pin`, `liveSelectVictim_preempts_abort` (apply/fade as untimed events; fade subtracts the stored modifier so intervening damage survives; EXC-THR-3 ARM A closed — effect bump/switch/dont-report modeled; ARM E closed — none-arm suppress-on-held modeled; ARM BC closed — aura capture modeled; ARM D closed — taunt-first head + mirrored GM gates, EXC-THR-3 CLOSED; 391/EXC-4 re-masked on taunted ticks; fade-reselect-with-siblings stays a named residual) in `lean/AzerothSpec/ThreatTheorems.lean` | clean (`ThreatAxiomAudit.lean`) | JEF-386 green: `taunt-raise`, `taunt-second-noop` s5 (temp 60 kept), `taunt-noops`, `taunt-fade-roundtrip`/`-after-damage`/`-after-loss` (fade-after-loss-zero pin)/`-offline-noop`; ARM A green: `live-effect-taunt-raise`/`-rowless`/`-no-current`/`-player`/`-absent-victim`/`-absent-caster` (+15 lines append-only) + `probe_390_effect_taunt_switches_victim` + 5 `fix_390_` edge tests; ARM E green: `live-evade-check-held`/`-unheld`/`-selected` (+6 lines append-only) + `probe_390_taunt_suppresses_evade` + 3 `fix_390_evade_` edge tests; ARM BC green: `live-taunt-aura-apply-fade`/`-fade-evict` (+12 lines append-only) + `probe_390_taunt_aura_raises_temp` + `probe_390_taunt_fade_restores` + 7 `fix_390_taunt_` edge tests; ARM D: `live-select-taunt-preferred` (flipped from -ignored)/`-no-table`/`-dead` (+3 lines net, evade-check victim flips) + `probe_390_live_select_prefers_taunter` + 7 `fix_390_select_` edge tests + GM gates (`:7550`/`:7580` first, `!taunter` unreachable) + 2 `fix_390_taunt_gm_` pins + `gm` cross-check on the aura DRT arms. Finding: match. |
| P-THR-10 | online/offline + accessible + refresh + destroyed MGR:197-255 | ThreatManager.cpp:119-167, :487-517 | `setOnlineOfflineStateOf`, `setAccessibleStateOf`, `updateOnlineStatusOf`, `onTargetDestroyed` | `setAccessibleStateOf_preserves_threatsNonneg`, `setOnlineOfflineStateOf_of_missing`, `setOnlineOfflineStateOf_of_same`, `updateOnlineStatusOf_of_missing`, `setOnlineOffline_going_offline_pins`, `setOnlineOffline_offline_append_pin`, `setOnlineOffline_coming_online_pin`, `setOnlineOffline_online_dirty_boundary_pins`, `setAccessibleStateOf_pins`, `onTargetDestroyed_pins` (moves append at the receiving end; coming-online dirty test strict against 11/10 of current; destroyed rows kept offline) in `lean/AzerothSpec/ThreatTheorems.lean` | clean (`ThreatAxiomAudit.lean`) | JEF-386 green: `offline-move`/`-refresh`/`-stays`, `online-append`/`-same-noop`, `online-dirty-clean`/`-mark` strict 11/10 boundary, `refresh-flags`/`-missing`, `destroyed-kept`. Finding: match. |
| P-THR-11 | `remove_reference` MGR:257-274 | ThreatManager.cpp:173-179, :518-528 | `removeReference` | `mem_removeFirstRef`, `removeFirstRef_length_le`, `removeFirstRef_of_missing`, `removeFirstRef_cons_self`, `removeReference_preserves_threatsNonneg`, `removeReference_of_missing`, `removeReference_pins` (current-victim removal forgets and dirties even from the offline container) in `lean/AzerothSpec/ThreatTheorems.lean` | clean (`ThreatAxiomAudit.lean`) | JEF-386 green: `remove-effects` s9 (remove-offline-current: forget + dirty from offline). Finding: match. |
| P-THR-12 | stable sort + dirty update MGR:27-36, `update` :482-485 | ThreatManager.cpp:252-266, :437 | `sortDescending`, `insertDescending`, `containerUpdate`, `managerUpdate` | `insertDescending_nil`, `insertDescending_length`, `mem_insertDescending`, `insertDescending_head_of_lt`, `insertDescending_tail_of_le`, `insertDescending_sortedDesc`, `sortDescending_nil_singleton`, `sortDescending_pair`, `sortDescending_pair_eq`, `sortDescending_pair_lt`, `sortDescending_triple_eq`, `sortDescending_length`, `mem_sortDescending`, `sortDescending_sortedDesc`, `sortDescending_head_max`, `containerUpdate_dirty`, `containerUpdate_of_clean`, `containerUpdate_of_short`, `containerUpdate_entries_cases`, `containerUpdate_length`, `containerUpdate_sortedDesc_of_dirty`, `managerUpdate_fields` (membership and length preserved; pairwise descending with max head; equal-threat stability; clean or short containers untouched) in `lean/AzerothSpec/ThreatTheorems.lean` | clean (`ThreatAxiomAudit.lean`) | JEF-386 green: `sort-desc-stable` (equal-threat stability), `sort-clean-short` (clean/short untouched). Finding: match. |
| P-THR-13 | `select_next_victim` 110/130 two-pass MGR:487-543 | ThreatManager.cpp:272-353 | `selectNextVictim`, `scanEntries`, `ScanOutcome`, `meleeSwitchFactor`, `rangedSwitchFactor` | `switch_factors`, `scanEntries_nil`, `scanEntries_abort_of_out`, `scanEntries_skip_invalid_drop`, `scanEntries_skip_invalid_keep`, `scanEntries_skip_low_drop`, `scanEntries_found_current_of_le_melee`, `scanEntries_found_current_self`, `scanEntries_found_of_no_current`, `scanEntries_switch_ranged`, `scanEntries_switch_ranged_of_nonneg`, `scanEntries_switch_melee`, `scanEntries_continue_between`, `selectNextVictim_of_empty`, `selectNextVictim_ranged_threshold_pins`, `selectNextVictim_melee_threshold_pins`, `selectNextVictim_current_first_unsorted_pin`, `selectNextVictim_no_current_pins`, `selectNextVictim_invalid_pins`, `selectNextVictim_low_priority_pins`, `selectNextVictim_abort_pins`, `live_lowPriority_pass_eq_exc4`, `live_dead_front_aborts_exc1`, `live_same_kind_invalid_exc12` (stability at and below 11/10; middle band continues without switching; switch only strict past 13/10 or past 11/10 in melee reach; census 110/111/120/130/131 vs 100 current; abort precedes validity; dropped current stays dropped; EXC-THR-1/4/12 composed at the live host) in `lean/AzerothSpec/ThreatTheorems.lean` | clean (`ThreatAxiomAudit.lean`) | JEF-386 green: `select-ranged/melee-110/111/120/130/131` s4 census (10 keeps at/below, 11 switches strict-past), unsorted/no-current/invalid/low/abort arms; f32 trio `select-f32-116`/`-118` agree; `select-f32-130` DIVERGES (IDEAL-THR-1 (90,117): Lean keeps, Rust switches — named, allowlisted, fired exactly once); live `live-select-melee-111`, `live-select-far-130` keep. Finding: match except named IDEAL-THR-1. |
| P-THR-14 | `get_hostile_target` MGR:545-551; live head TSEL:256-272 + consults AI:1463-1478/:2306-2320 | ThreatManager.cpp:435-441 | `getHostileTarget`; live: `liveSelectVictim` (ARM D head) | `getHostileTarget_sorting_pins`, `getHostileTarget_remembers_none_pin`, `liveSelectVictim_of_no_casters`, `liveSelectVictim_head_pins`, `liveSelectVictim_skip_pin`, `liveSelectVictim_preempts_abort` (sort-when-dirty then select and remember, including none; ARM D retires the EXC-THR-3 no-taunt pin — head wins newest-first untouched, skips fall through, live taunter preempts the dead-front abort) in `lean/AzerothSpec/ThreatTheorems.lean` | clean (`ThreatAxiomAudit.lean`) | JEF-386 green: `hostile-switch`, `hostile-none`; live `live-select-basic`/`-taunt-preferred`/`-taunt-no-table`/`-taunt-dead`/`-missing`. Finding: match. |
| P-THR-15 | lookups + victim writes + clear MGR:71-152 (live delete AI:2281-2285) | ThreatManager.cpp:189-218, :363-368, :445-481, :532-538; ThreatManager.h:178-214 | `referenceByTarget`, `findReference`, `getThreat`, `mostHated`, `isThreatListEmpty`, `isDirty`, `setDirty`, `setCurrentVictim`, `setCurrentVictimIfCan`, `clearReferences` | `newHostileRef_fields`, `findRef_nil`, `findRef_cons_self`, `findRef_cons_ne`, `mem_of_findRef_eq_some`, `hasRef_of_mem`, `hasRef_eq_true_iff`, `mem_of_findReference_eq_some`, `setDirty_preserves_threatsNonneg`, `referenceByTarget_online_pin`, `referenceByTarget_offline_none_pin`, `findReference_online_priority_pin`, `findReference_offline_pin`, `findReference_missing_pin`, `getThreat_pins`, `mostHated_unsorted_head_pin`, `isThreatListEmpty_online_only_pin`, `dirty_flag_pins`, `setCurrentVictim_unchecked_exc15`, `setCurrentVictimIfCan_pins`, `clearReferences_pins` (online-first lookup, head-not-max mostHated, EXC-THR-15 unchecked victim store, EXC-THR-17 GUID rows, clear preserves dirty flags) in `lean/AzerothSpec/ThreatTheorems.lean` | clean (`ThreatAxiomAudit.lean`) | JEF-386 green: `query-pins`, `victim-unchecked` (EXC-THR-15 pin), `victim-if-can`, `clear-keeps-dirty`, `destroyed-kept`; live `live-delete-list` (dirty preserved). Finding: match. |
| P-THR-16 | `threat_assist` + `add_temp_threat_all` HB:72-142 (+ sync :58-70) | HostileRefManager.cpp:33-70 | `hatedByThreatAssist`, `addTempThreatAll`, `HatedBy`, `newHatedBy`, `noteHater`, `forgetHater`, `lookupManager`, `updateManager` | `newHatedBy_fields`, `lookupManager_pins`, `updateManager_first_only_pin`, `updateManager_of_missing`, `note_and_forget_hater_pins`, `hatedByThreatAssist_noop_gates`, `hatedByThreatAssist_divides_pin`, `hatedByThreatAssist_zero_links_pin`, `addTempThreatAll_lifecycle_pin` (first-key table resolution; EXC-THR-13/17 manual sync named; crate zero-assist links at zero; divided assist; temp lifecycle apply-inert-remove) in `lean/AzerothSpec/ThreatTheorems.lean` | clean (`ThreatAxiomAudit.lean`) | JEF-386 green: `hb-assist-divide`/`-gates`/`-empty`/`-missing-table`, `hb-assist-zero` (zero-link VC@0 pin), `hb-temp-lifecycle`, `hb-sync`. Finding: match. |
| P-THR-17 | percent/online/delete fan-outs HB:104-222 | HostileRefManager.cpp:74-183 | `addThreatPercentAll`, `setOnlineOfflineStateAll`, `setOnlineOfflineStateFor`, `updateThreatTables`, `deleteReferences`, `deleteReferenceFor`, `deleteReferencesForFaction` | `addThreatPercentAll_pin`, `setOnlineOfflineState_fanout_pins`, `updateThreatTables_pin`, `delete_fanout_pins` (faction keep-list; forget runs even without a table) in `lean/AzerothSpec/ThreatTheorems.lean` | clean (`ThreatAxiomAudit.lean`) | JEF-386 green: `hb-pct-all`, `hb-online`, `hb-update-tables`, `hb-del-refs`/`-del-ref-for`/`-del-ref-faction` (faction keep-list). Finding: match. |
| P-THR-18 | live `assist_threat` DMG:1440-1471 | HostileRefManager.cpp:56-70 | `liveAssistThreat`, `managersHolding` | `managersHolding_pin`, `liveAssistThreat_zero_no_link_exc13`, `liveAssistThreat_gate_pins`, `liveAssistThreat_divides_pins` (EXC-THR-13 live side: non-positive assist links nothing; dead hater counted in the divisor) in `lean/AzerothSpec/ThreatTheorems.lean` | clean (`ThreatAxiomAudit.lean`) | JEF-386 green: `live-assist-divide`, `live-assist-dead-hater` (dead counted in divisor), `live-assist-dead-victim`/`-dead-healer`, `live-assist-gates` (no zero-link live). Finding: match. |
| P-THR-19 | heal/periodic/damage amounts DMG:1393-1438, :1890-1901 | Spell.cpp:1510-1516; SpellAuras.cpp:5870, :5944, :6109, :6149; Unit.cpp:839-841 | `healThreatAmount`, `healClassModifier`, `periodicThreatAmount`, `spellDamageThreatAmount` | `threat_amount_shape_pins` (multiplier before spell-mod; paladin quarter vs half; periodic flat half with no class factor) in `lean/AzerothSpec/ThreatTheorems.lean` | clean (`ThreatAxiomAudit.lean`) | JEF-386 green: `live-heal-half`/`-paladin`/`-mult`/`-gates`/`-dead-caster`/`-dead-victim`, `live-periodic`/`-dead`, `live-dmg-white`/`-spell`/`-crit`/`-gates`/`-nonbasic`/`-dead`, `live-crit-*` (misc filter). Finding: match. |
| P-THR-20 | `total_threat_aura_fanout` AI:1738-1787; captures aura.rs:720-757, :1950-1986 | SpellAuras.cpp:3810-3827; HostileRefManager.cpp:33-49 | `totalThreatAuraFanout`, `totalThreatEffectsStep`, `totalThreatCapture` | `totalThreatCapture_pin`, `totalThreatAuraFanout_gate_pins`, `totalThreatAuraFanout_lifecycle_pin`, `totalThreatEffectsStep_pins` (holder-order capture; apply only where no modifier is active; remove restores) in `lean/AzerothSpec/ThreatTheorems.lean` | clean (`ThreatAxiomAudit.lean`) | JEF-386 green: `live-fanout-lifecycle`/`-nonplayer`/`-dead-caster`/`-dead-victim`, `live-aura-apply`/`-two` (holder-order capture), `live-aura-remove` (restore). Finding: match. |
| P-THR-21 | `total_threat_modifier` DMG:2325-2356 | Unit.cpp:7515-7526; SpellAuras.cpp:3777-3807 | `totalThreatModifier`, `modThreatAmountAtLevel`, `firstSchool`, `firstSchoolFrom`, `schoolBitSet`, `HolderEffect` | `modThreatAmountAtLevel_pins`, `totalThreatModifier_gates`, `totalThreatModifier_pins_exc16` (first school only; over-60 bumps; EXC-THR-16 first school at 7 returns one) in `lean/AzerothSpec/ThreatTheorems.lean` | clean (`ThreatAxiomAudit.lean`) | JEF-386 green: `live-totalmod-gates`/`-first-school`/`-shroud`/`-eye`/`-shroud61`/`-single`/`-multi`/`-nomatch`/`-nobump`/`-nobump-other`/`-wrongtype`. Finding: match. |
| P-THR-22 | spell facts DMG:1363-1371, :1702-1708; `ThreatSpell` LIB:29-40 | ThreatManager.cpp:404; HostileRefManager.cpp:58, :66 | `ThreatSpell`, `threatSpellFor`, `spellThreatFacts`, `hasFlagBit` (+ vocabulary constants) | `vocabulary_pins`, `excThr10_bit_eq`, `flag_and_school_bit_pins`, `threatSpellFor_pins_exc10`, `spellThreatFacts_eq` (EXC-THR-10 the 0x10 bit is recorded and never read) in `lean/AzerothSpec/ThreatTheorems.lean` | clean (`ThreatAxiomAudit.lean`) | JEF-386 green: `live-spell-facts` (facts-exc10), `live-threat-rows` (row-default), facts composed in heal/damage/bonus/add-full steps. Finding: match. |
| P-THR-23 | `handle_threat_spells` DMG:1480-1523 (+ entry :1347-1356) | Spell.cpp:5347-5404 | `handleThreatSpellsStep`, `bonusThreatAmount`, `spellThreatEntry`, `spellThreatMultiplier`, `SpellThreatEntry` | `spellThreatEntry_and_multiplier_pins`, `bonusThreatAmount_pins`, `handleThreatSpellsStep_gate_pins`, `handleThreatSpellsStep_arm_pins_exc14` (EXC-THR-14 whole-spell positive input named at the arm pin) in `lean/AzerothSpec/ThreatTheorems.lean` | clean (`ThreatAxiomAudit.lean`) | JEF-386 green: `live-bonus-pos`/`-neg`/`-mixed` (EXC-THR-14 arm)/`-gates`/`-dead`/`-ap`. Finding: match. |
| P-THR-24 | C'Thun taunt head cai_aq_temple.rs:6721-6731; casters target_select.rs:242-254; percent wrapper scripts.rs:3409-3423 | boss_cthun.cpp:398-438 | `cthunTauntHead`, `tauntAuraCasters`, `modifyThreatPercentOf` | `modifyThreatPercentOf_no_ensure_pin`, `tauntAuraCasters_pin`, `cthunTauntHead_basic_pins`, `cthunTauntHead_skip_zeroes_pins` (newest-first casters; skipped casters zeroed by the exact -100 arm with rows kept; script percent wrapper does not ensure a table) in `lean/AzerothSpec/ThreatTheorems.lean` | clean (`ThreatAxiomAudit.lean`) | JEF-386 green: `live-cthun-winner`/`-skip-far`/`-skip-dead`, `live-taunt-casters` (newest-first), `live-script-pct` (no-ensure pin). Finding: match. |
| P-THR-25 | evade wipe AI:2247-2248; BG purge battlegrounds.rs:1708-1717; kill `kill_unit` DMG:1940, :2061-2073 + `remove_all_auras` aura.rs:2035 | Unit.cpp:7542; HostileRefManager.cpp:118-128; kill cleanup Unit.cpp:1136, :1184 | `evadeThreatWipe`, `bgPurgePlayerThreat`, `killUnitThreatStep` over `dropManager` + survivor purge + P-THR-20 removal composition (EXC-THR-2 kill_unit tables, closed JEF-389) | `evade_and_bg_purge_pins`, `dropManager_lookup_none`, `dropManager_of_missing`, `killUnitThreatStep_eq_drop_purge`, `killUnitThreatStep_pins` (kill step is exactly owner drop + survivor purge; removal fan-outs dead-gated; survivor rows REMOVED) in `lean/AzerothSpec/ThreatTheorems.lean` | clean (`ThreatAxiomAudit.lean`) | JEF-386 + JEF-399 green, JEF-389 recomposed: `live-evade` (wipe), `live-purge` (multi), `live-kill-victim` (non-owner rows removed), `live-kill-owner` (owner table dropped + survivor row removed), `live-select-dead-front` (post-kill retarget to live P1; EXC-THR-1 abort no longer exercised here). Finding: match. |
| P-THR-26 | flat threat effect effects.rs:1505-1520 | SpellEffects.cpp:3401-3412 | `effectThreatStep`, `effectThreat` | `effectThreatStep_pins_exc9` (EXC-THR-9 no spell facts forwarded on the flat effect) + `effectThreatStep_dead_arms` over `ExecuteGate.threatGate` (JEF-564 victim/caster-alive gates, C++ :3403) in `lean/AzerothSpec/ThreatTheorems.lean` | clean (`ThreatAxiomAudit.lean`) | JEF-386 green: `live-flat-creature`, `live-flat-player` (no-op pin); JEF-564 adds `live-flat-deadvictim`, `live-flat-deadcaster` + `exec_gate` deny traces (`live-exec-deaddmg/deadheal/deadnrg`). Finding: match. |
| P-THR-27 | refresh writes accessible=false MGR:241-250 | ThreatManager.cpp:119-138 | `updateOnlineStatusOf` (flag write-only-false past creation; `HostileRef`, `newHostileRef`) | `updateOnlineStatusOf_accessible_false_pin` (refresh writes accessible=false even when the row stays online) in `lean/AzerothSpec/ThreatTheorems.lean` | clean (`ThreatAxiomAudit.lean`) | JEF-386 green: `refresh-flags` refresh op (refresh-accessible-false pin). Finding: match. |

Threat named exceptions (JEF-383; never silent drift; parity issues
JEF-388..398, Backlog; modeled as Rust behaves, named at the exact
definitions in `Threat.lean`): EXC-THR-1 out-of-area = not alive, so a
dead front row aborts selection into evade (`liveThreatHost`,
`selectNextVictim`); -2 CLOSED by JEF-389: kill drops the victim's
own table with its AI entry AND purges the victim's rows from
surviving tables; removal fan-outs still gated by the dead
victim (`killUnitThreatStep`, `dropManager`; DMG:1940,
:2062-2073; pet-victim own-list residual named at the model);
-3 CLOSED by JEF-390 arms A/E/BC/D: effect bump/switch (A),
none-arm suppress-on-held (E), aura capture (BC), taunt-first
head (D) + mirrored GM gates (D); fade-reselect-with-siblings +
charmer disjunct + attacker keep-out stay named residuals
(`effectTauntStep`, `callerEvadeStep`, `tauntAuraApplyStep`,
`tauntAuraFadeStep`, `liveSelectVictim`); -4 low-priority
constant false
(`liveThreatHost`); -5 add-gate victim-liveness only, `zeroedAssist`
unreachable live (`liveThreatHost`, `addThreat`); -6 direct-gate
position-existence only (`liveThreatHost`, `addThreatDirectly`); -7
no GM, refresh = position existence (`liveThreatHost`,
`updateOnlineStatusOf`); -8 pet-owner registration always none
(`liveThreatHost`, `petOwnerToRegister`); -9 crate spellmod identity
(`liveThreatHost`, `effectThreatStep`); -10 `NO_HARMFUL_THREAT` bit
absent (`excThr10SpellAttrEx4NoHarmfulThreat`, `ThreatSpell`,
`threatSpellFor`); -11 any present creature row gets a table
(`ensureManager`); -12 valid-target reduced to both-alive +
player-mismatch (`liveThreatHost`); -13 hated-by list dead live, live
assist adds positivity/liveness gates and drops zero-linking
(`HatedBy`, `hatedByThreatAssist`, `liveAssistThreat`); -14
whole-spell positive predicate vs C++ mixed-effect abort
(`handleThreatSpellsStep`); -15 `setCurrentVictim` stores any GUID
unchecked; -16 first school ≥7 returns 1 (`totalThreatModifier`);
-17 GUID-keyed `Vec` rows vs C++ linked-reference graph (`HostileRef`,
`HatedBy`); -18 C++ creature-owner assertion dropped (`newManager`,
`addThreat`).

Unresolved: U-THR-1 NaN ordering/clamp [JEF-335 verdict JEF-470: named EXC-THR-19, unreachable + substrate, no issue]; U-THR-2 crit-flag
provenance [verdict: confirmed PIN — C++ supplies crit via SpellCaster.cpp:1598-1600 to Unit.cpp:839-840, Rust damage.rs:1163-1183 roll to :1906 add_threat_full, both mult iff spell set + crit];
U-THR-3 missed-target skip [verdict: parity-fix issue filed JEF-487 — Rust handle_threat_spells pre-miss, C++ skips missed]; U-THR-4 C'Thun same-map
[verdict: confirmed PIN — same-map implied twice both sides]; U-THR-5 live hater scan
[verdict: confirmed PIN, reconciled — equal on reachable domain, invalidation window unreachable]; U-THR-6 school shift
[verdict: confirmed PIN — identical shift, domain 0..6 both].

Slice JEF-384 (threat model) landed `lean/AzerothSpec/Threat.lean`
(1974 lines): 115 defs + `ManagerTable` abbrev + 9 structures
(`ThreatSpell`, `HostileRef`, `Container`, `Manager`, `ThreatHost`,
`HatedBy`, `LiveHostInputs`, `HolderEffect`, `SpellThreatEntry`) + 2
inductives (`AddDecision`, `ScanOutcome`), exact `Rat` threat, damage
amounts as inputs, taunt as events. Ad-hoc axiom audit of every def
(116 printed): 61 on no axioms, 49 on [propext, Classical.choice,
Quot.sound], 6 on [propext, Quot.sound]; zero forbidden axioms.
EXC-THR-1..18 stay named at their exact definitions; none is closed
here. JEF-335 JEF-470 adds EXC-THR-19 (NaN threat ordering/clamp
unmodeled: clamps pass NaN through identically, sort diverges only
under NaN, no in-crate NaN source, `Rat` cannot form one — verdict
only, no fix and no issue). Theorems (JEF-385), untimed trace DRT
(JEF-386), and the gate leg (JEF-387) follow.

## Spell cast gating (JEF-330)

Inventory JEF-400 (t18k): 21 pins P-GAT-1..21 (explicit-unit arms
detailed under P-GAT-14), 34 divergences EXC-GAT-1..34 (parity issues
in the coordinator log), plus the cooldown-seam pair EXC-GATE-7/11 at
P-GAT-7. Verdict: ONE model `lean/AzerothSpec/Gate.lean` — one
ordered verdict pipeline (`Option` failure-code gates, three-way
`CheckVerdict`) over caster, spell entry, target, options, `now`, and
the cooldown store. No submodels. Geometry, LOS computation, facing
angles, and distances are explicit predicate inputs; the unit
range and dest measurements behind them are exact-`Rat` defs
(GAT-22/23 CLOSED by the 409-merge fix, GAT-24 CLOSED by the
409-24 fix, GAT-25 CLOSED by the 409-25 fix — skinning reuses
the unit-range model, resurrect range deleted), while facing/LOS
stay inputs; handler arms stay
OUT except as cited
pins (P-GAT-1/4/5/20); packet bytes stay OUT except code values
(GAT-29). P-GAT-7 composes the proven cooldown model verbatim. CAST =
`mangos-map/src/spells/cast.rs`, ENT = `mangos-spells/src/entry.rs`,
CD = `spells/cooldown.rs` unless noted. Theorems/audit JEF-402, trace
DRT and gate leg JEF-403.

| ID | Rust | C++ | Lean def | Theorems | Axioms | DRT |
| P-GAT-1 | unknown spell CAST:29-31 | SpellHandler.cpp:291-297 | `gateUnknownSpell`, `checkCast` (`lean/AzerothSpec/Gate.lean`) | `gateUnknownSpell_*` in `lean/AzerothSpec/GateTheorems.lean` (unknown exactly on `none`) + `checkCast_unknown_iff` | clean (`GateAxiomAudit.lean`) | JEF-403 green (smoke:1 req-0 unknown + no-packet; known trace unknown-known split) |
| P-GAT-2 | dead caster CAST:131-142 (bypass consts :27-30; EXC-GAT-2 CLOSED: after the slot check + spell-CD arm, before the GCD arm; EXC-GAT-9 CLOSED: passive/allow-dead bypass, dead byaura fails 23) | Spell.cpp:5489-5495 | `gateDeadCaster`, `casterAlive` | `gateDeadCaster_*` + `casterAlive_*` (`GateTheorems.lean`: dead/byaura iffs, passive/allow bypass, triggered non-byaura skip, 5-way pins; EXC-GAT-2 CLOSED by 405-GAT-2; EXC-GAT-9 CLOSED by 406-GAT-9, +4 thms) | clean (`GateAxiomAudit.lean`) | JEF-403 green (dead:0/1 deny 19 incl. beats-slot/gcd; precedence:0 beats control; triggered:2 dead skip starts) + 405-GAT-2 (2 oracle-true flips: dead:1 deny:19→deny:97, smoke:4 deny:19→deny:145 via absorbed known-before-dead + idx9 input fix; dead:0 stays deny:19) + 406-GAT-9 (0 flips on 7 dead rows; deadgate +3: :0 deny:23 byaura, :1/:2 allow passive/allow-dead; dead allows verdict-only — execute early-returns before the success send, residual) |
| P-GAT-3 | loss-of-control flags CAST:150-172 | Spell.cpp:6688-6697, :5856 | `gateLossOfControl` | `gateLossOfControl_*` (`GateTheorems.lean`: triggered-skip pin + stun/confuse/flee/silence/pacify order pins, code set; EXC-GAT-1/3 CLOSED by 405-C1) | clean (`GateAxiomAudit.lean`) | JEF-403 green (control trace 100/22/30/96/90 order; control:7 reads 60, smoke:6 allows, precedence:1 reads 145) |
| P-GAT-4 | known spell + passive handler drop + self-negative arm CAST:60-111 | SpellHandler.cpp:299-306, :316-328 | `gateKnownSpell` (caster+spell+opts; handler-miss marker 145), `gateSelfNegative` (caster+spell+target+victim+opts; deny-10 arm on the requested row), `failedNotKnown` (record: unused here), `checkCast` silent map | `gateKnownSpell_*` (`GateTheorems.lean`: EXC-GAT-10 unknown-drop CLOSED — `of_unknown` + triggered precond, `of_triggered` skip (+1), `ne_notKnown` narrowed; `checkCast_unknown_of_known` renamed, `unknown_iff` + known-miss, `known_before_control_pin` silent; Gate 434->435; EXC-GAT-10 passive half CLOSED — `of_passive` + `of_creature_passive` (+2), `of_known` narrowed to non-passive, `unknown_iff` match-on-req; Gate 435->437; EXC-GAT-10 self-negative half CLOSED — `gateSelfNegative_*` fire + triggered/skip/item/creature passes + positive/nonexplicit/other-unit/nonunit passes (+9), `checkCast_failed_of_selfneg` head (+1), `started_iff`/`started_all_gates` +conjunct with 13->14 gates; Gate 437->447) | clean (`GateAxiomAudit.lean`) | JEF-403 green (known trace 145 arms; itemcast:1 item skip starts; triggered:0 triggered no-skip 145; precedence:2 beats slot) + 407a (6 flips inputs-identical: id4 smoke:4 + id9 smoke:9 + id252 precedence:1 + id253 precedence:2 deny:145->unknown silent, id28 known:2 + id268 triggered:0 deny:145->allow; id157 explicit:31 holds deny:145 mode-99; L0 restaged to taught 76; self-res skip_known; 407b/c untouched) + 407b (4 flips inputs-identical: id38 gcdcd:8 deny:60->unknown silent, id79 reagent:4 allow->unknown silent, id116 downrank:2 allow->unknown silent, id273 deadgate:1 allow->unknown silent; L2 restaged to triggered passive-pet 76+silent with 414-suppression handoff; 406-GAT-9b/Q2 restaged to skip_known internal) + 407c (0 flips: 275 rows byte-identical; explicit:35/36 stay deny:10, now via the handler arm instead of the xor gate; the Started->deny:10 shape is probe-only per GAT-4b precedent — no golden stages a mode-25 self-negative, sequential ids forbid a churn-free insert; EXC-GAT-10 CLOSED in full) + 414-suppression (407b handoff landed: ARM2-L2 emits 76->wire-23, verdicts unchanged; EXC-GAT-29 CLOSED in full) |
| P-GAT-5 | downrank CAST:86-111, ENT:1143-1186 | SpellHandler.cpp:316-333, Spell.cpp:5630-5635, SpellMgr.cpp:1302-1342 | `resolveDownrank`, `selectAuraRankForLevel`, `selectRankWalk`, `rankShaped` | `rankShaped_*`, `selectRankWalk_*`, `selectAuraRankForLevel_*`, `resolveDownrank_*` (`GateTheorems.lean`: qualify/step/end boundaries, fast/passive/unranked keeps, swap + pending + self pins) | clean (`GateAxiomAudit.lean`) | JEF-403 green (downrank trace 12: r3-to-r1 swap, fast/passive/allow/unranked keeps, triggered/item/non-unit keeps, mid-walk; precedence:5 slot beats pending) |
| P-GAT-6 | cast slot CAST:113-118 | Spell.cpp:3477-3486, SpellCaster.cpp:1727-1745 | `gateCastSlot` | `gateCastSlot_*` (`GateTheorems.lean`: EXC-GAT-12 CLOSED by 408-GAT-12 — non-channeled occupancy pin, channeled/GO allows (+2 pins), triggered/free passes) | clean (`GateAxiomAudit.lean`) | JEF-403 green (slot trace incl. triggered skip; precedence:3/5, itemcast:4 slot runs for item/pending) + 408-GAT-12 (0 flips: 275 rows byte-identical; channeled/GO arms probe-only per GAT-4b precedent — no golden row, sequential ids forbid a churn-free insert) |
| P-GAT-7 | spell-CD arm CAST:120-122 + GCD arm CAST:143-154 (split around dead; EXC-GAT-2 CLOSED; spell-CD exempts passive :5482, GAT-13 passive half CLOSED) | Spell.cpp:5481-5486, :5497-5508; SpellCaster.cpp:2120-2129, :2202-2229 | `gateGcdCooldown` = `Cooldown.castGate` over `cooldownInfo` (joint form kept) + `gateSpellCooldown`/`gateGcd` sequencing its `hasCooldown`/`gcdActive` halves | `gateGcdCooldown_*` by composition (`GateTheorems.lean` over `CooldownTheorems.castGate_*`: `eq_castGate`, two codes + dontReport iff + on-event/byaura pins + GCD-half guard, EXC-GATE-7 CLOSED by 559, EXC-GATE-11 CLOSED — creature-cd + autorepeat-cd pins — + EXC-GAT-13 passive pins, 1499/1500 boundaries) + arm theorems `gateSpellCooldown_some_code`/`of_triggered`/`empty_store_pin`/`of_passive`/`of_creature`/`of_autorepeat`/`onEvent_pin`/`byAura_pin` + `gateGcd_some_code`/`of_triggered`/`boundary_pin`/`before_boundary_pin`/`onEvent_pin`/`byAura_gcd_only_pin` (7 new; Gate 376->386; +`of_passive` by 406-GAT-9, Gate 385->390 with the P-GAT-2 four; +`of_creature`/`of_autorepeat` + `creature_cd_pin`/`autorepeat_cd_pin` + `castGate_creature_pin`/`autorepeat_pin` by 560, Gate 596->600 with the Cooldown-seam two, Cooldown 138->140; +559 EXC-GATE-7 CLOSED, Gate 600->606, Cooldown 140->143) | clean (`GateAxiomAudit.lean`) | JEF-403 green (gcdcd trace 1499/1500 boundaries, plain denies code 60, by-aura/on-event denies code 60 pre-559; creature keying EXC-GATE-11; precedence:4/6/7, itemcast:2 GCD runs for item) + 405-GAT-2 (gcdcd trace byte-identical: no dead rows there; ordering covered by dead:0/1 + smoke:4) + 406-GAT-9 (passive spell-CD exemption, 0 flips; gcdcd:8 stays deny:60 — GCD arm keeps no exemption, matching C++) + 407b (gcdcd:8 deny:60->unknown silent via handler passive drop, inputs-identical; GCD no-exemption arm unchanged, pin now internal-only) + 560 (2 oracle-true probe flips inputs-identical: 560a creature + live spell CD deny:60->Started, 560b player autorepeat + live CD deny:60->Started with the success-shape packet; cd goldens 3 oracle-true moves: id56 deny:60->allow (player-only gate), id57 allow->deny:60 via the GCD the id56 cast armed (GCD arm gates every caster, `:5502`), id70 deny:60->allow (twocaster creature); gate.jsonl 275 rows byte-identical (no golden stages creature-with-CD or autorepeat); still 275 steps, 80 pins; EXC-GATE-11 CLOSED in full) + 559 (1 oracle-true golden flip inputs-identical: gcdcd:4 deny:60->deny:23 on-event GCD-led (`:5502`); gcdcd:5 holds deny:60 byaura non-on-event GCD-only (no byaura term, `:5502`); cd goldens 7 oracle-true moves deny:60->deny:23 on on-event rows (permanent-fade 4, cathold-fade 2, proc-overwrite 1); probes 559 + 414-L3/L3b flipped inputs-identical to Failed(23) + 6-byte shape (no `u32` tail — tail keys on 60 only, `:4546-4549`); still 275 steps, 80 pins; EXC-GATE-7 CLOSED in full) + 557-GCD2 (0 gate flips: 275 rows byte-identical; scalar as single-entry per-category map via `gcdStoreOf`; still 275 steps, 80 pins; EXC-GCD-2 CLOSED in full; Cooldown 143->148, Gate 606 unchanged) + 557-GCD3 (1 oracle-true probe flip inputs-identical: haste-0.5 until 3500->3000 via clamped 1000, haste-2.0 holds 1500; 0 gate flips: 275 rows byte-identical; 0 cd-golden flips: 98 rows byte-identical, no 133-category golden; still 275 steps, 80 pins; EXC-GCD-3 CLOSED in full; Cooldown 148->159, Gate 606 unchanged) + 558-CD5/GCD-4 (0 gate flips: 275 rows byte-identical; still 275 steps, 80 pins; cd moves tracked at GCD-2; EXC-CD-5 + EXC-GCD-4 CLOSED in full; Cooldown 159->179, Gate 606 unchanged) + 558-CD8 (0 gate flips: 275 rows byte-identical; still 275 steps, 80 pins; cd moves tracked at GCD-2; EXC-CD-8 CLOSED in full, EXC-CD-9 NARROWED to the spell half; Cooldown 179->184, Gate 606 unchanged) + 558-CD10 (0 gate flips: 275 rows byte-identical; still 275 steps, 80 pins; cd moves tracked at GCD-2; EXC-CD-10 CLOSED in full, item-path CD-5 tail landed; Cooldown 184->201, Gate 606 unchanged) |
| P-GAT-8 | shapeshift CD:878-934 | SpellEntry.cpp:1012-1054 | `gateShapeshift`, `shapeshiftCastError` | `shapeshiftCastError_*` + `gateShapeshift_*` (`GateTheorems.lean`: code set pass/61/86, talent/stance/unknown-form/ex2 arms, triggered skip) | clean (`GateAxiomAudit.lean`) | JEF-403 green (shape trace 11: mask hit/miss 61, unknown form, act-shifted 61/86, ex2 bypass, unshifted 86, talent bypass, triggered skip) |
| P-GAT-9 | power CAST:243-286, ENT:567-598 | Spell.cpp:7028-7100, :7102-7139 | `gatePower`, `powerCost` | `powerCost_*` + `gatePower_*` (`GateTheorems.lean`: EXC-GAT-14 rank-0 flat equation, use-all/pct/floor pins, two codes 77/23 (EXC-GAT-15 unknown-power half CLOSED by 406-GAT-15: `gatePower_some_code` replaced, +3 pins unknown/zero-cost/boundary, Gate 390->393), EXC-GAT-15 health/creature remainder CLOSED by 580 (three codes 77/23/18: `gatePower_some_code` replaced, health exact/short restaged to 18, +5 pins above/exempt-x2/pet/manapool, +`failedCasterAurastate_eq`, Gate 466->472), EXC-GAT-14 rank arm CLOSED by 410-GAT-14a (`powerCost_flat_eq` ranked rewrite + 7 pins: rank player/level/cap/below-cap + cost creature-40/player-20/cap-30, Gate 473->480), EXC-GAT-14 14b arm CLOSED by 410-GAT-14b (`powerCost_flat_eq` flat-mod rewrite + 4 pins: shift-150/negative-70/floor-0/use-all-77, Gate 480->484), EXC-GAT-14 14c arm CLOSED by 410-GAT-14c (`powerCost_flat_eq` scaling-gate rewrite + 4 pins: scale-47/trunc-49/level0-0/unset-100, Gate 484->488), EXC-GAT-14 14d arm CLOSED by 410-GAT-14d (`powerCost_flat_eq` zero-mult-gate rewrite + 4 pins: mult-150/trunc-103/floor-0/discount-50, Gate 488->492)) | clean (`GateAxiomAudit.lean`) | JEF-403 green (power trace 21: 99/100 + percent boundaries, use-all/health bases, per-level 19/20, zero floor, unknown type, COST flat/pct boundaries, item/triggered skips) + 405-GAT-4 (targets-first reorder, power after targets/items/range; power trace byte-identical, 0 flips) + 406-GAT-15 (1 oracle-true flip: power:13 deny:77→deny:23; zero-cost unknown probe-only per GAT-4b precedent — no golden row, sequential ids forbid a churn-free insert; named gap) + 580 (3 oracle-true flips inputs-identical: power:3/7 allow->deny:18, power:6 deny:77->deny:18; creature arms probe-only per GAT-4b precedent — no golden stages a short creature caster; EXC-GAT-15 CLOSED in full) + 410-GAT-14a (0 flips: 275 rows byte-identical; no golden stages a leveled creature caster with per-level cost — all 9 creature rows carry cost-0/perlvl-0 spells, players keep rank 0; probe RED-before Started then green Failed(77); power:10/11 hold deny:77/allow; EXC-GAT-14 narrowed, stays OPEN (14b/c/d)) + 410-GAT-14b (0 flips: 275 rows byte-identical; no golden stages a nonzero field — players zeroed at init, creatures default 0, no nonzero writer (aura maintenance is follow-up); probe RED-before Started then green Failed(77); power:14/15 hold (holder path); EXC-GAT-14 narrowed, stays OPEN (14c/d)) + 410-GAT-14c (0 flips: 275 rows byte-identical; no golden stages the scaling bit — 0/275 rows carry attr 0x80000 (two 524288 hits are ex2); probe RED-before Failed(77) then green Started; Rust f32 + int32-trunc port, Lean exact-Rat + ratTrunc; EXC-GAT-14 narrowed, stays OPEN (14d)) + 410-GAT-14d (0 flips: 275 rows byte-identical; no golden stages a nonzero field — unemitted key, players zeroed at init, creatures default 0.0, no nonzero writer (aura maintenance is follow-up); probe RED-before Started then green Failed(77) + wire 77; Rust f32 + int32-trunc port, Lean exact-Rat + ratTrunc with a documented zero-gate; EXC-GAT-14 CLOSED in full) |
| P-GAT-10 | reagents CAST:2483-2689 (`check_reagents`), :2459-2481 (`ignore_item_requirements`) | Spell.cpp:7181-7198, :7315-7366, :7327-7342, :7141-7156 | `gateReagents`, `ignoreItemRequirements`, `bumpedRequired` | `ignoreItemRequirements_*` + `gateReagents_*` (`GateTheorems.lean`: slot-0 master rule, 40/38/68 pins, code set; EXC-GAT-16 NARROWED by 410-GAT-16a — cast-item head CLOSED, remainder OPEN; Gate 492->499; EXC-GAT-16b consumable full-health/full-power scan MATCHES (class-0 cast item, unit target, pet-skip, full 1/2, open passes; +13 pins: 2 census, 2 cases, 9 scan; Gate 499->512); EXC-GAT-16b target-item + equipped MATCH (demand-scoped item arm: unresolvable 38, fit-fail 25, HELD off-main 45, triggered silent unless trade bit; equipped scan with attack-type ignore, triggered silent, EX3 main 26/offhand 27 else 25; +15: 11 pins, 4 arms/tail cases; Gate 512->527), EXC-GAT-16 16c focus MATCH (nonzero focus fails 94 unless a spawned focus GO with the same id sits within its own dist (strict <), zero focus skips silently; +9: focusDeny_cases + 7 pins (absent/present/wrong-id/strict-boundary/despawned/wrong-type/zero-skip) + failedRequiresSpellFocus_eq; Gate 527->536), EXC-GAT-16 16d create-item MATCH (idx0 non-triggered only, null-target skip, non-player 10, staged bag-fit pass / silent 23; +9: createItemDeny_cases + 8 pins (full/space/triggered/nonplayer/casteraimed/idx1/dest-skip/unit-player-full); Gate 536->545), EXC-GAT-16 16e enchant MATCH (permanent 53 / temporary 54 only, held 92 no-gate; missing or non-item target 38, permanent under-level (`item_level` < `base_level`) 43 with the temporary variant skipping, own-item-only trade 63 (present stands in for the trade slot — trade plumbing unmodeled), unknown misc id on trade 28, soulbound slot on trade 63 (Lean-faithful; Rust store carries no `slot`); demand-less enchant route into `check_reagents`; +12: `enchantTradeDeny_cases` + `enchantSlotDeny_cases` + `enchantDeny_cases` + 9 pins (missing/underlevel/temp-open/owned-EX2/trade-EX2/trade-unknown/trade-soulbound/trade-open/held-off); Gate 545->557; EXC-GAT-16 NARROWED by 410-GAT-16e — enchant CLOSED, remainder OPEN (disenchant gate + ammo + creature-dism)), EXC-GAT-16 16f disenchant MATCH (DISENCHANT 99 only; missing/non-item 12, loot-disabled 12, trade-slot 12, null-proto 12, missing ID/NO_DISENCHANT 12; gate only, handler JEF-484; +8: disenchantDeny_cases + 7 pins (missing/nonitem/loot/trade/no-id/no-flag/open); Gate 557->565; EXC-GAT-16 NARROWED by 410-GAT-16f — disenchant-gate CLOSED, remainder OPEN (ammo + creature-dism)), EXC-GAT-16 16g ammo MATCH (ranged-gated weapon-damage 58/17 only, non-ranged passes via `GetWeaponAttackType`; non-player `TARGET_NOT_PLAYER` unreachable (non-players return `OK` at `:7176-7178`); missing slot-17 weapon 24, thrown self-count 67, bow/gun/crossbow zero-ammo-id or null-proto 67, exotic-bit-without-flag 49, non-projectile class 67, weapon-vs-projectile mismatch (bow/crossbow-arrow, gun-bullet) 67, zero ammo count 67; wands + other subclasses open; after the disenchant arm, as in the oracle; +11: `ammoFireDeny_cases` + `ammoRowDeny_cases` + `ammoDeny_cases` + 8 pins (missing/wrong-class/wand-open/thrown-open/thrown-deny/exotic/compat-open/missing-weapon); Gate 565->576; EXC-GAT-16 NARROWED by 410-GAT-16g — ammo CLOSED, remainder OPEN (creature-dism)), EXC-GAT-16 16h creature-dism MATCH (creature + BASE weapon + disarmed + 58/17 fails 24, else passes with non-player OK; +5: `creatureDisarmDeny_cases` + 4 pins (deny/nonweapon-open/unarmed-open/undisarmed-open); Gate 576->581; EXC-GAT-16 CLOSED in full by 410-GAT-16a..h)) | clean (`GateAxiomAudit.lean`) | JEF-403 green (reagent trace 10: 40/38 arms, passive/creature/triggered-master skips; itemcast:0 item no-skip 40) + 405-GAT-4 (reagents between target arms and range tail, items-before-range preserved; reagent trace byte-identical, 0 flips; 4b pin 40→101 theorem-only) + round-trip (Started-arm coverage: resurrect/skin/insignia pins 40, 0 flips) + 410-GAT-16a (cast-item head + charge-bump: 3 banked probes RED Started/Started/left-1 then GREEN 40/68/kept-2; `gate.jsonl` EXACTLY 5 flips 26/40/72/121/260 allow->deny:40, 275 rows otherwise byte-identical, inputs-identical w/ per-row item proof; goldens re-emitted from the oracle) + 410-GAT-16b (consumable scan: 3 banked probes RED Started/Started/guard-allow then GREEN Failed(1)/Failed(2)/Started; `gate.jsonl` byte-identical, 275 rows, 0 flips) + 410-GAT-16b target-item+equipped (8 banked probes RED 10/Started/10/guard-10/10/Started/Started/Started then GREEN Failed(25)/Failed(23)/Failed(38)/Failed(10)/Failed(45)/Failed(25)/Failed(26)/Failed(27) + wire bytes; `gate.jsonl` byte-identical, 275 rows, 0 flips) + 410-GAT-16c (2 banked probes RED Started then GREEN Failed(94)/Started + wire byte 94; `gate.jsonl` byte-identical, 275 rows, 0 flips; no golden stages a focus spell — golden schema carries no focus key, grep 0 hits; EXC-GAT-16 narrowed, stays OPEN (create-item + enchant)) + 410-GAT-16d (2 banked probes RED Started/Started then GREEN Failed(23) silent + wire-silence/Started; `gate.jsonl` byte-identical, 275 rows, 0 flips; no golden stages an idx0 create-item spell — effect-24 grep 0 hits; EXC-GAT-16 narrowed, stays OPEN (enchant)) + 410-GAT-16e (4 banked probes RED 10/10/10 then GREEN Failed(38)/Failed(43)/Failed(63) + held Started green-both + wire bytes; demand-less enchant-effect route into `check_reagents` (mask passes item-targeted enchants); `gate.jsonl` byte-identical, 275 rows, 0 flips; no golden stages an enchant-effect spell — effect-53/54/92 grep 0 hits; EXC-GAT-16 NARROWED by 410-GAT-16e — enchant CLOSED, remainder OPEN (disenchant gate + ammo + creature-dism)) + 410-GAT-16f (2 banked probes RED Failed(10)/Failed(10) then GREEN Failed(12)/Failed(12) + wire bytes; demand-less disenchant-effect route into `check_reagents` (mask passes item-targeted disenchant); `gate.jsonl` byte-identical, 275 rows, 0 flips; no golden stages a disenchant-effect spell — effect-99 grep 0 hits; EXC-GAT-16 NARROWED by 410-GAT-16f — disenchant-gate CLOSED, remainder OPEN (ammo + creature-dism)) + 410-GAT-16g (3 banked probes RED Started pre-fix (missing + wrong-class fail, wand green-both) then GREEN Failed(67)/Failed(67)/Started + wire bytes; ammo arm into `check_reagents` after the disenchant arm, as in the oracle; `gate.jsonl` byte-identical, 275 rows, 0 flips; no golden stages a ranged weapon-damage spell — effect-58/17 grep 0 hits over spell/effect rows; EXC-GAT-16 NARROWED by 410-GAT-16g — ammo CLOSED, remainder OPEN (creature-dism)) |
| P-GAT-11 | combo CAST:177-223 | Spell.cpp:7108-7110, SpellEntry.h:265-280 | `gateCombo`, `needsComboPoints`, `isExplicitComboTarget` | `needsComboPoints_*`, `isExplicitComboTarget_census`, `gateCombo_*` (`GateTheorems.lean`: EXC-GAT-5 CLOSED by 410-GAT-5 (`!triggered`-only skip: wrong-victim restaged non-triggered, +2 pins triggered-skip/byaura-still-denies, Gate 472->474), EXC-GAT-6 CLOSED by 410-GAT-6 (conjunct dropped, timeless gate, expiry clearing; -3/+2 pins, Gate 474->473), warrior 10 vs 70 split) | clean (`GateAxiomAudit.lean`) | JEF-403 green (combo trace 12: creature/no-bit skips, explicit-A35, rogue 70, warrior 10s + reactive liveness, triggered 70, targets-first order (EXC-GAT-4 CLOSED)) + 405-GAT-4 (1 oracle-true flip: combo:11 deny:70→deny:10) + 410-GAT-5 (1 oracle-true flip inputs-identical: combo:10 deny:70→allow; combo:2/4 stay deny:70, warrior 10s hold; still 275 steps, 80 pins; EXC-GAT-5 CLOSED) + 410-GAT-6 (2 oracle-true flips inputs-identical: combo:7/8 deny:10->allow; combo:5/6/9 hold; still 275 steps, 80 pins; EXC-GAT-6 CLOSED) |
| P-GAT-12 | aura-state 20% CAST:288-313 (gate post-chain) + tick AI:2216-2221 + death DMG:1954-1957 + flag ENT:63-66/866-902 | Spell.cpp:5868-5876; Unit.cpp:312-313, :7463; Unit.h:823 | `gateAuraState20`, `hasHealthless20Flag`, `below20Pct` | `below20Pct_*` + `gateAuraState20_*` (`GateTheorems.lean`: EXC-GAT-7 CLOSED by 408-GAT-7 — maintained flag, 19%/20% boundary, dead deny (+2 pins), non-unit 9) | clean (`GateAxiomAudit.lean`) | JEF-403 green (aura20 trace 6: skip, 19 pass / 20-21-0max deny, self 9, triggered no-skip) + 408-GAT-7 (0 flips: 275 rows byte-identical; dead-0 probe-only per GAT-4b precedent — no golden row, sequential ids forbid a churn-free insert) |
| P-GAT-13 | behind CAST:681-720 (predicate+send), :802-831 ((G) non-explicit), :1223-1240 (explicit post-xor/bounce), ENT:904-915 | Spell.cpp:5772-5777, Unit.cpp:3025-3038 | `gateBehind`, `isBehind`, `isFromBehindOnly` | `isFromBehindOnly_*`, `isBehind_*`, `gateBehind_*` (`GateTheorems.lean`: exact-shape/custom arms, facing/incapacitation pins; EXC-GAT-8 CLOSED by 408-GAT-8: in-block `checkExplicitUnit_behind/xor_before_behind` + (G) `checkTarget_behind_*` x4, `gatesAfterSlot_first_behind` deleted, net +5) | clean (`GateAxiomAudit.lean`) | JEF-403 green (behind trace 11: arc deny/allow, melee deny, 4 incap allows, custom/ex2 arms, pre-target 51 over 10; triggered:1 triggered no-skip 51) + 408-GAT-8 (1 oracle-true flip: behind:10 deny:51→deny:10; behind:7 stays deny:51 via (G); triggered:1 stays deny:51, broadcast unguarded) |
| P-GAT-14 | mode dispatch + explicit-unit arm CAST:1090-1925 (dispatch :1090-1119, explicit arm :1400-1925; facing/range tail :1814-1923: generic modded-max+bonus+leeway vs 3D combat-dist (raw reaches, reuses `combat_distance`); min RAW; idx2 melee-reach w/ flat 1.0+diff; EXC-GAT-22/23 CLOSED, GO-target residual + EXC-GAT-33 CLOSED) | Spell.cpp:5576-5785, :6936-7030 | `spellMode`, `casterModes`, `destModes`, `explicitUnitModes`, `checkTarget`, `checkExplicitUnit`, `checkTargetCreatureType`, `isHostilePair`, `isPositiveSpellFor`, `isPositiveEffectFor`, `isAreaEffectTarget`, `strictRangeBonus`, `landingRangeBonus`, `combatDist`, `unitRangeExceeded`, `unitTooClose`, `meleeSpellReach`, `meleeSpellInReach`, `isDeathOnlySpell`, `canTargetAliveState` | `spellMode_*` + `firstExplicitMode_*`/`dispatchMode_*` (EXC-GAT-34 CLOSED; multi-explicit polarity residual), dispatch census 33/9/9 + `mode_lists_*`/`mode_total`, `checkTargetCreatureType_*`, `isHostilePair_*`, target censuses, `checkExplicitUnit_*` in order (EXC-GAT-17/19/20 CLOSED + EXC-GAT-18/21 incl. bounce/face tail; EXC-GAT-22/23 CLOSED; +6 pins: 5 arm + 110 eq, Gate 402->410 with the P-GAT-15 two; +4 pins: triggered/dest/item/friendly-self + nonunit rewrite, Gate 410->414; +4 pins: self/dispel-x2/passthrough + damage rewrite, Gate 414->418; +8 pins: 21-allow/53-x2/35-x3/pet-x2 + census 34/9/8->33/9/9 rewrite, Gate 418->426; +8 pins: group/neither/shift/mount/unflagged/order/nonpos-x2 + triggered rewrite, Gate 426->434; +5 pins: triggered/byaura range + triggered min + byaura face + triggered faces, Gate 446->455 with the P-GAT-18 four; +5 pins: dest LOS-before-range/min/reagents + reagents-before-range + triggered LOS, Gate 455->460 with the P-GAT-18 split (net 0 there: 4 LOS moves + non_dest pin, triggered-LOS re-homed here)), range-geometry pins `strictRangeBonus_*`, `combatDist_*`, `unitRangeExceeded_*`, `unitTooClose_*`, `meleeSpellReach_flat_pin`, `meleeSpellInReach_23_pin` (10 new; Gate 351->361), landing pins `landingRangeBonus_*` + 5 window/split pins (7 new; Gate 581->588), dispatch/per-effect pins `firstExplicitMode_*`/`dispatchMode_*`/collapse-x2/mixed-residual (8 new; Gate 588->596), `checkTarget_*` dispatch (`GateTheorems.lean`) | clean (`GateAxiomAudit.lean`) | JEF-403 green (explicit 37: script rows/rowless, dead 101, wall-LOS 42 + skips, ctype 10/109/match/8179/603, immunity 103 + bypasses, faces 54, xor census 6/21/25/45/57/61/38/53, non-unit 9s, dispatch 61/0/99/40/46, self-unit skips; range 11: face-first order, max/min, custom-face, skips; bounce 4: vote 7, triggered skip, xor order; modes 6: collapse, skip-NONE) + 409-merge (3 probes RED-before then green: 22-Z 89, 22-bonus Started, 23 Started; cast_los 3 stale-shape flips: facing-x2 geometry, min RAW rewrite; gate trace 272 steps replay on unmodified goldens, ZERO flips) + 408-GAT-8 (behind arm post-xor/bounce inside the arm; (G) pre-dispatch for other modes; 0 flips on explicit/range/bounce/modes traces) + 408-GAT-17 (EXC-GAT-17 CLOSED: `:5593` death-only-live 110 pre-LOS (probe-only, no golden stages death-only) + `:5706` alive-state 10 post-LOS replacing the 101 arm (dead plain -> 10, death-only/allow-dead pass the dead); 3 oracle-true flips explicit:2/resurrect:7/script:8 deny:101->deny:10, inputs byte-identical; pet:2 stays deny:101; 5 arm pins + `dead_pin`/`explicit_pin`/reagents-precedence rewrites) + 408-GAT-18 (EXC-GAT-18 narrowed, stays OPEN: non-triggered null-unit mask 10 (`:5515`, `:6798`), triggered skip with items next; 5 oracle-true flips explicit:26/27/28 + itemcast:6/8 deny:9->deny:10, inputs byte-identical; aura20:4 stays deny:9 via the `:302` aura arm; full `:5515` port stays GAT-30; `nonunit_pin` rewrite + 4 pins) + 408-GAT-19 (EXC-GAT-19 CLOSED: spell leg only, self runs, two-arg dispel-aware positivity; 0 flips, 275 rows byte-identical; explicit:12 stays deny:103; damage-only/self/dispel probe-only per GAT-4b precedent) + 408-GAT-20 (EXC-GAT-20 CLOSED: xor-proxy per explicit sets {6,53}/{21,35,45,57,61} + pet/charmed positivity rule, faction/duel/PvP/FFA/targetable residuals; 1 oracle-true flip modes:5 allow->deny:10, inputs byte-identical; explicit:19 stays deny:10; 35-hostile/pet probe-only per GAT-4b precedent) + 408-GAT-21 (EXC-GAT-21 CLOSED: chain vote UNION group-list lookup + triggered fires + shapeshift/mount interrupt arms in oracle order, 0-arg positivity on the bounce arm only (faithful to :5581); 1 oracle-true flip bounce:2 allow->deny:7, inputs byte-identical; bounce:1/3 hold 7/10; group/interrupt votes probe-only per GAT-4b precedent (21a/b/c + shapeshift + 535-held green); synthetic GROUP_H fixture, live-DB rank pairing a standing residual; aura goldens 0 flips, 56 sync echoes gain the group) + 577 (0 flips, 275 rows byte-identical; no golden stages triggered/byaura + range votes; 5 probes RED-before then green: generic-max/min + combat + dest triggered, generic-max byaura; faces 54 + dest LOS stay unguarded per :5780/:5797; JEF-577 closed, no EXC number) + 578 (0 flips, 275 rows byte-identical; all 8 dest goldens unset so the reorder is golden-vacuous; 5 order pins: LOS-before-range/min/reagents, reagents-before-range, triggered LOS; JEF-578 closed, no EXC number) + 415-GAT-33 (0 flips: 275 rows byte-identical; no golden stages a landing window — goldens replay prepare only, never advance a cast-time cast; landing max always clears strict max (give 5.0 > leeway 2.66); 5 Rust probes: static-35 deny-89 hold (prepare pin), player window dist-32 Started, player trip dist-38 deny-89 + FAILED_OTHER, creature window dist-31 Started, creature trip dist-34 deny; still 275 steps, 80 pins; EXC-GAT-33 CLOSED in full) + 416-GAT-34 (1 oracle-true flip inputs-identical: modes:0 allow->deny:10; modes:1 holds allow; 2 probes RED-before then green: 416a deny-89 range, 416b deny-42 LOS; no golden stages the 13278 hostile-range shape beyond the modes pair (probe-only per GAT-4b precedent); still 275 steps, 80 pins; EXC-GAT-34 CLOSED in dispatch, multi-explicit polarity residual named) |
| P-GAT-15 | spell-loot CAST:442-564 (skin range arm :465-491: modded-max+strict-bonus+leeway vs 3D combat-dist, reuses `combat_distance`; EXC-GAT-25 CLOSED shape (b)), loot.rs:1133-1232 | Spell.cpp:6069-6094, :6188-6198 | `checkSpellLootTarget`, `checkInsigniaTarget`, `checkPickpocketTarget`, `checkSkinningTarget`, `skinningCastError`, `pickpocketCastError`, `isDeathOnlySpell` | `skinning*`, `pickpocketCastError_*`, `check*Target_*`, `checkSpellLootTarget_*` (`GateTheorems.lean`: skill/roll boundaries, EXC-GAT-25 CLOSED shape (b) + na/nonunit pins (2 new; Gate 373->375 with the P-GAT-16 swap), EXC-GAT-26 insignia start, dispatch precedence, EXC-GAT-17 death-only arm + 2 pins (Gate 402->410 with the P-GAT-14 six)) | clean (`GateAxiomAudit.lean`) | JEF-403 green (loot 19: skin pass/116/rights-112/skill-44/skinned-112/unlooted-112/range-89/triggered-bypass/victim/caster; pick pass/10/114/loot-id/owned; insignia skip-all + dispatch order) + 409-25 (skin-B RED-before then green: Started→89 at Dz=50; loot idx6 ZERO moves on unmodified goldens, planted vote; skin-A char-pin untouched) + 408-GAT-17 (death-only alive-state arm ahead of the loot arm: live fails 110 non-triggered (`:5593`), 10 triggered (`:5706`); real 8613 `Targets=0x402` via MPQ read; loot trace ZERO moves — plain 91063 never fires the arm; restaged 17c RED 116 then GREEN 110) + JEF-411 KEPT (closeout: keep-as-named-exception — the filed 'skips ALL' is OVERSTATED, the skip applies in the target block only with pre/post-target gates running; real-22027 corpse-shape nuance recorded on the issue; Run-1 probe green at NOW-expect Started/Failed10-char; no commit, Backlog kept, no EXC number) |
| P-GAT-16 | resurrect CAST:615-640 (range arm deleted: no unit target + no dest flag, `CheckRange` cannot fire; EXC-GAT-25 CLOSED) | Spell.cpp:5907-5920 | `gateResurrectCorpse` | `gateResurrectCorpse_*` (`GateTheorems.lean`: N/A vs pass shapes, EXC-GAT-25 CLOSED (range-ignored pin swaps the range pin), LOS) | clean (`GateAxiomAudit.lean`) | JEF-403 green (resurrect 9: pass, missing 10, range 89, wall-LOS 42, unit fallthroughs, effect-113, dead-unit 101, non-resurrect pass) + 409-25 (res RED-before then green: 89→Started at 35yd clear LOS; gate trace 1 oracle-true flip resurrect idx2 89→42 via wall LOS) |
| P-GAT-17 | pet CAST:551-578, :639-647 | Spell.cpp:5676-5708 | `gatePetTarget` | `gatePetTarget_*` (`GateTheorems.lean`: EXC-GAT-27 no-pet pin, aura `DONT_REPORT` arms, dead/LOS) | clean (`GateAxiomAudit.lean`) | JEF-403 green (pet 9: 76/101/42 arms, by-aura 23s, any-effect shape, triggered 76, mode-5 pass; EXC-GAT-27 charm fallback theorems-only) + JEF-412 KEPT (closeout: all legs keep-as-exception, UNSTAGEABLE — no charm state in harness, source-only verdict; no commit, Backlog kept, no EXC number) |
| P-GAT-18 | destination arm CAST:747-833 (unset skip all-nonzero; modded-max+strict-bonus vs 3D center-dist-squares +radius; min literal `IsWithinDist3d`; LOS nonzero; EXC-GAT-24 CLOSED) | Spell.cpp:7017-7023, :5794-5800 | `gateDest`, `gateDestLos`, `destCoordsSet`, `destRangeExceeded`, `destTooClose` | `gateDest_*` + `gateDestLos_*` (unset/min/max-order/unset-LOS pins; +4 pins: triggered/byaura range + triggered min + triggered LOS, Gate 446->455 with the P-GAT-14 five; 578 split: 4 LOS pins move to `gateDestLos_*` + non_dest pin, triggered-LOS re-homed to `checkTarget_*`, row net 0) + dest-geometry pins `destCoordsSet_*`, `destRangeExceeded_*`, `destTooClose_*` (12 new; Gate 361->373; `GateTheorems.lean`) | clean (`GateAxiomAudit.lean`) | JEF-403 green (dest 9 shape) + 409-24 (2 probes RED-before then green: 24-min 118 after 434-class restage to nonzero dest, 24-unset Started; 7 new pins: partial-unset, point-blank 118, range-mod, max/min boundaries, 3D, min+radius window; cast_los 2 stale-shape restages to nonzero dests; gate trace 4 oracle-true flips to allow via unset-skip at dest ids 212/213/217/218, idx3 stays allow, min pinned by Rust probes — no dest+MIN5 row in shared driver stores) + 577 (dest max/min skip for triggered/byaura, LOS unguarded; 0 flips, 275 rows byte-identical; dest probe RED-before then green; JEF-577 closed, no EXC number) + 578 (oracle-verbatim LOS-first: LOS before reagents+range per :5797<:5826<:5837, reagents-vs-LOS fixed too; gateDestLos split + non_dest pin, row net 0; probe RED-before Failed(89) then Failed(42)+wire 42; JEF-578 closed, no EXC number) |
| P-GAT-19 | in-block LOWLEVEL CAST:1305-1307 + deferred fallback CAST:453-455 for non-unit-arm modes (EXC-GAT-11 CLOSED) | Spell.cpp:5630-5635 | inline arm of `checkExplicitUnit`, post-LOS/pre-alive (no separate def); the non-unit-arm fallback is Rust-only (outside the modeled explicit-unit surface, no golden stages non-8 pending) | `checkExplicitUnit_lowlevel_pin` + `checkExplicitUnit_lowlevel_before_hostile_pin` (`GateTheorems.lean`; replaces `gateLowlevel_pins` + `gatesAfterSlot_first_lowlevel`, net 0: Gate stays 385) + 4 order pins: `lowlevel_before_dead/ctype/immune/faces` (JEF-579 arm A; Gate 460->464, all propext) + 2 arming pins: `resolveDownrank_self_unit/swap` (JEF-579 arm B; Gate 464->466, both propext) | clean (`GateAxiomAudit.lean`) | JEF-403 green (downrank:9 LOWLEVEL 43 on pass) + 405-GAT-11 (1 oracle-true flip: downrank:10 deny:10→deny:43; downrank:9 stays deny:43) + round-trip (fallback pin mode-63 Unit+pending Started→43, 0 golden movement) + 579A (0 flips: 275 rows byte-identical; no golden stages pending + earlier-failing-gate; 4 probes RED-before 109/103/54/10 then green 43; `checkCast_reagents_before_target_pin` seeded — empty table would arm pending and confound the EXC-GAT-4 pin) + 579B (0 flips: 275 rows byte-identical; no golden stages self + pending; probe RED-before Failed(43) then green Started; JEF-579 closed with arm A, no EXC number) |
| P-GAT-20 | script hook CAST:304-306, check_cast.rs:9-45 | Spell.cpp:6568-6569 | `gateScriptHook`, `scriptCheckCastNames` | `gateScriptHook_eq`, `scriptCheckCastNames_length` = 15 (`GateTheorems.lean`; bodies OUT as verdict input) | clean (`GateAxiomAudit.lean`) | JEF-403 green (script 9: holy-shock 124/pass/friendly-skip, conflagrate 103/immolate-pass, healthstone pass/unique-23, targets-first 101; triggered:3 triggered 124) |
| P-GAT-21 | battleground CAST:258-287, bg_av.rs:1931-1956, defines.rs:693-696 | Spell.cpp:5833-5846, BattleGroundAV.cpp:1688-1710, BattleGround.h:90 | `gateBattleground` (ctx+caster+spell+opts; triggered/by-aura skip, exhaustive virtual `match`), `avAllowed`, `avTeamIndex`, `avStampedOwner`, `failedSpellUnavailable` | `avTeamIndex_*`, `avAllowed_*`, `avStampedOwner_*`, `gateBattleground_*` (`GateTheorems.lean`: EXC-GAT-28 CLOSED — blocked = 99 pin, triggered/by-aura skip iffs; `gatesAfterSlot_first_battleground` position 4 + `last_script` position 9; Gate 447->446) | clean (`GateAxiomAudit.lean`) | JEF-403 green (av 12: no-BG/BG passes, owner/pet/entry gates, team index both entries, triggered/by-aura skips, non-player + non-shredder passes; blocked code 99) + 413 (5 oracle-true flips inputs-identical: av:2/6/11 deny:47->deny:99, av:7/8 deny:47->allow; av:9/10 hold allow; still 275 steps, 80 pins; position golden-vacuous, pinned in written order; EXC-GAT-28 CLOSED in full) |
| pipeline | `cast_spell` CAST:21-413, `check_target` :996-1942 | `prepare` :3458-3550, `CheckCast` :5472-6573 | `checkCast`, `gatesAfterSlot`, `CheckVerdict`, `emitsFailurePacket` | Precedence totality in `GateTheorems.lean` (606 thms): `checkCast_exactly_one`/`cases`/`disjoint`, `checkCast_unknown/started/failed_iff` + `started_all_gates` (EXC-GAT-30..32; 14 prepare gates, reagents + LOWLEVEL miss + behind arms inside target; EXC-GAT-33 CLOSED by 415-GAT-33 — landing rides after, in execution), `gatesAfterSlot_first_*` x8 (GCD-arm-led, targets-first, BG mid-chain, aura-state post-control) incl. control-after-power/`none_iff`, head `checkCast_unknown_of_known` (known silent first) + `failed_of_*` (+`selfneg`, +`spellcd`, dead 5th, tail), code census `failed*_eq` + `emitsFailurePacket_*` (GAT-29 CLOSED: `iff` → `always`, triggered pin → `true`; Gate 492->492), baseline/dead/known-before-control/reagent precedence pins + `spellcd_before_dead`/`dead_before_gcd` seam pins (EXC-GAT-2 CLOSED by 405-GAT-2; EXC-GAT-4 CLOSED by 405-GAT-4; EXC-GAT-1/3 CLOSED by 405-C1; EXC-GAT-11 CLOSED by 405-GAT-11; EXC-GAT-7 CLOSED by 408-GAT-7; EXC-GAT-12 CLOSED by 408-GAT-12; EXC-GAT-17 CLOSED by 408-GAT-17; EXC-GAT-18 narrowed (mask half by 408-GAT-18), stays OPEN; EXC-GAT-19 CLOSED by 408-GAT-19; EXC-GAT-20 CLOSED by 408-GAT-20; EXC-GAT-21 CLOSED by 408-GAT-21; EXC-GAT-28 CLOSED by 413; EXC-GAT-15 CLOSED by 580; EXC-GAT-5 CLOSED by 410-GAT-5; EXC-GAT-6 CLOSED by 410-GAT-6; EXC-GAT-14 CLOSED in full by 410-GAT-14a/b/c/d; EXC-GAT-29 CLOSED in full by 414-suppression; EXC-GATE-11 CLOSED in full by 560 — player-only + autorepeat-exempt arms, GCD arm unchanged) | clean (`GateAxiomAudit.lean`: 104 none / 126 propext / 97 propext+Quot / 279 full) | JEF-403 green (272 steps, 80 pins all hit, oracle stability byte-identical: precedence 8 adjacent-pair orders, triggered 4, itemcast 9, packet shape every step, absence arms via full-pipeline allows; timed `cast_gate.jsonl` stays JEF-404 scope) + 405-C1 (3 oracle-true flips: smoke:6 deny:100→allow, control:7 deny:100→deny:60, precedence:1 deny:100→deny:145) + 405-GAT-2 (2 oracle-true flips: dead:1 deny:19→deny:97, smoke:4 deny:19→deny:145 via absorbed known-before-dead + idx9 `knows` input fix; dead:0 stays deny:19; still 272 steps, 80 pins) + 405-GAT-4 (1 oracle-true flip: combo:11 deny:70→deny:10; downrank:8 stays deny:77 via absorbed null-unit friendly-self skip (GAT-18 sub-item, mask-failure half stays JEF-408); 4b reagents pin 40→101 theorem-only, no golden; power/reagent traces byte-identical, 0 precedence flips; still 272 steps, 80 pins) + round-trip (loot/resurrect/insignia Started arms: reagents coverage, 3 pins green RED-before→40, 0 golden movement; retires residual 2, keeps GAT-18 mask-failure + dest-LOS named) + 405-GAT-11 (1 oracle-true flip: downrank:10 deny:10→deny:43; downrank:9 stays deny:43; EXC-GAT-20 friend leg re-homed to explicit:19; still 272 steps, 80 pins) + round-trip (deferred fallback restored for non-unit-arm Unit+pending, pin Started→43, goldens untouched) + 406-GAT-9 (deadgate trace +3, 0 flips on 272 prior rows; still 80 pins; 275 steps; EXC-GAT-9 CLOSED, GAT-15 stays open) + 406-GAT-15 (1 oracle-true flip: power:13 deny:77→deny:23; still 275 steps, 80 pins; EXC-GAT-15 SPLIT: unknown-power half CLOSED, health/creature remainder open) + 408-GAT-7 (0 flips; still 275 steps, 80 pins; EXC-GAT-7 CLOSED) + 408-GAT-8 (1 oracle-true flip: behind:10 deny:51→deny:10; behind:7 stays deny:51 via (G); still 275 steps, 80 pins; EXC-GAT-8 CLOSED) + 408-GAT-12 (0 flips; still 275 steps, 80 pins; EXC-GAT-12 CLOSED) + 408-GAT-17 (3 oracle-true flips: explicit:2/resurrect:7/script:8 deny:101->deny:10, inputs byte-identical; pet:2 stays deny:101; still 275 steps, 80 pins; EXC-GAT-17 CLOSED) + 408-GAT-18 (5 oracle-true flips: explicit:26/27/28 + itemcast:6/8 deny:9->deny:10, inputs byte-identical; aura20:4 stays deny:9; triggered null-unit skip probe-only, no golden; still 275 steps, 80 pins; EXC-GAT-18 narrowed, stays OPEN, GAT-30 owns the full :5515 port) + 408-GAT-19 (0 flips: 275 rows byte-identical; damage-only/self/dispel behavior probe-only per GAT-4b precedent — no golden stages the flipped shapes, sequential ids forbid a churn-free insert; explicit:12 stays deny:103; still 275 steps, 80 pins; EXC-GAT-19 CLOSED) + 408-GAT-20 (1 oracle-true flip: modes:5 allow->deny:10, inputs byte-identical; explicit:19 stays deny:10; still 275 steps, 80 pins; EXC-GAT-20 CLOSED) + 408-GAT-21 (1 oracle-true flip: bounce:2 allow->deny:7, inputs byte-identical; bounce:1 stays deny:7, bounce:3 stays deny:10 via xor; still 275 steps, 80 pins; EXC-GAT-21 CLOSED) + 407a (6 oracle-true flips inputs-identical: smoke:4/9 + precedence:1/2 deny:145->unknown silent, known:2/triggered:0 deny:145->allow; explicit:31 holds deny:145 mode-99; L0 restaged to taught 76; self-res skip_known; still 275 steps, 80 pins; EXC-GAT-10 unknown-drop CLOSED, passive + self-negative stay open) + 407b (4 oracle-true flips inputs-identical: gcdcd:8 deny:60->unknown, reagent:4/downrank:2/deadgate:1 allow->unknown; L2 to triggered 76+silent, 406 pair to skip_known; still 275 steps, 80 pins; EXC-GAT-10 passive half CLOSED, self-negative stays open) + 407c (0 flips: 275 rows byte-identical; explicit:35/36 stay deny:10 via the handler arm; still 275 steps, 80 pins; EXC-GAT-10 CLOSED in full) + 413 (5 oracle-true flips inputs-identical: av:2/6/11 deny:47->deny:99, av:7/8 deny:47->allow; av:9/10 hold allow; still 275 steps, 80 pins; EXC-GAT-28 CLOSED in full) + 577 (0 flips: 275 rows byte-identical; no golden stages triggered/byaura + range votes; still 275 steps, 80 pins; JEF-577 closed, no EXC number) + 578 (0 flips: 275 rows byte-identical; all 8 dest goldens unset; still 275 steps, 80 pins; JEF-578 closed, no EXC number) + 579A (0 flips: 275 rows byte-identical; no golden stages pending + earlier-failing-gate; still 275 steps, 80 pins; JEF-579 arm A closed, no EXC number) + 579B (0 flips: 275 rows byte-identical; no golden stages self + pending; still 275 steps, 80 pins; JEF-579 closed, arms A+B, no EXC number) + 580 (3 oracle-true flips inputs-identical: power:3/7 allow->deny:18, power:6 deny:77->deny:18; still 275 steps, 80 pins; EXC-GAT-15 CLOSED in full) + 410-GAT-5 (1 oracle-true flip inputs-identical: combo:10 deny:70->allow; still 275 steps, 80 pins; EXC-GAT-5 CLOSED in full) + 410-GAT-6 (2 oracle-true flips inputs-identical: combo:7/8 deny:10->allow; still 275 steps, 80 pins; EXC-GAT-6 CLOSED in full) + 410-GAT-14a (0 flips: 275 rows byte-identical; still 275 steps, 80 pins; EXC-GAT-14 narrowed, stays OPEN (14b/c/d)) + 410-GAT-14b (0 flips: 275 rows byte-identical; still 275 steps, 80 pins; EXC-GAT-14 narrowed, stays OPEN (14c/d)) + 410-GAT-14c (0 flips: 275 rows byte-identical; still 275 steps, 80 pins; EXC-GAT-14 narrowed, stays OPEN (14d)) + 410-GAT-14d (0 flips: 275 rows byte-identical; still 275 steps, 80 pins; EXC-GAT-14 CLOSED in full) + 414-suppression (7 packet flips inputs-identical, 0 verdict flips: id82 reagent:7 40, id102 aura20:5 10, id210 pet:8 76, id222 bounce:2 7, id269 triggered:1 51, id271 triggered:3 124, id272 deadgate:0 23 silent->emit; 18 triggered allows + unknowns stay silent; regen byte-identical, still 275 steps, 80 pins; ARM1 L0-L4 adopted, ARM2-L2 + 406-GAT-9a + 408-GAT-21b flipped to emit; EXC-GAT-29 CLOSED in full) + 410-GAT-16b (0 flips: 275 rows byte-identical; still 275 steps, 80 pins; EXC-GAT-16 narrowed, stays OPEN) + 410-GAT-16c (0 flips: 275 rows byte-identical; still 275 steps, 80 pins; EXC-GAT-16 narrowed, stays OPEN (create-item + enchant)) + 410-GAT-16d (0 flips: 275 rows byte-identical; still 275 steps, 80 pins; EXC-GAT-16 narrowed, stays OPEN (enchant)) + 410-GAT-16e (0 flips: 275 rows byte-identical; still 275 steps, 80 pins; EXC-GAT-16 NARROWED by 410-GAT-16e — enchant CLOSED, remainder OPEN (disenchant gate + ammo + creature-dism)) + 410-GAT-16f (0 flips: 275 rows byte-identical; still 275 steps, 80 pins; EXC-GAT-16 NARROWED by 410-GAT-16f — disenchant-gate CLOSED, remainder OPEN (ammo + creature-dism)) + 410-GAT-16g (0 flips: 275 rows byte-identical; still 275 steps, 80 pins; EXC-GAT-16 NARROWED by 410-GAT-16g — ammo CLOSED, remainder OPEN (creature-dism)) + 410-GAT-16h (0 flips: 275 rows byte-identical; still 275 steps, 80 pins; EXC-GAT-16 CLOSED in full by 410-GAT-16a..h) + 415-GAT-33 (0 flips: 275 rows byte-identical, oracle emission byte-identical; still 275 steps, 80 pins; EXC-GAT-33 CLOSED in full) + 416-GAT-34 (1 oracle-true flip inputs-identical: modes:0 allow->deny:10; modes:1 holds allow; still 275 steps, 80 pins; EXC-GAT-34 CLOSED) + 560 (0 gate flips: 275 rows byte-identical; cd-golden moves tracked at P-GAT-7; still 275 steps, 80 pins; EXC-GATE-11 CLOSED in full) + 559 (1 oracle-true gate flip inputs-identical: gcdcd:4 deny:60->deny:23 on-event GCD-led; gcdcd:5 holds deny:60 byaura GCD-only per `:5502` no-byaura-term; cd-golden moves tracked at P-GAT-7; probes 559 + 414-L3/L3b to Failed(23) + 6-byte shape; still 275 steps, 80 pins; EXC-GATE-7 CLOSED in full) + 557-GCD2 (0 gate flips: 275 rows byte-identical; still 275 steps, 80 pins; EXC-GCD-2 CLOSED in full) + 558-CD5/GCD-4 (0 gate flips: 275 rows byte-identical; still 275 steps, 80 pins; EXC-CD-5 + EXC-GCD-4 CLOSED in full) + 558-CD8 (0 gate flips: 275 rows byte-identical; still 275 steps, 80 pins; EXC-CD-8 CLOSED in full, EXC-CD-9 NARROWED to the spell half) + 558-CD10 (0 gate flips: 275 rows byte-identical; still 275 steps, 80 pins; EXC-CD-10 CLOSED in full, item-path CD-5 tail landed) + 561 (0 gate flips: 275 rows byte-identical; still 275 steps, 80 pins; swing reset MAIN/OFF only, ranged residual; 0 cd/tmr moves; no EXC closed) + 557-GCD3 (0 gate flips: 275 rows byte-identical; still 275 steps, 80 pins; EXC-GCD-3 CLOSED in full) + 562 (0 gate flips: 275 rows byte-identical; still 275 steps, 80 pins; throttle gate/arm/tick, switch-spell GCD half skipped; 0 cd/tmr moves; no EXC closed) + 495 (0 gate flips: 275 rows byte-identical; still 275 steps, 80 pins; tmr moves tracked at SW-2; EXC-TMR-5 CLOSED for fresh entry; Timer 340->341, Gate 606 unchanged) + 496 (0 gate flips, 275 rows byte-identical; still 275 steps, 80 pins; tmr moves tracked at SW-2; EXC-TMR-6 NARROWED for out-of-range, Gate 606 unchanged) + 493 (0 gate flips: 275 rows byte-identical; still 275 steps, 80 pins; tmr moves tracked at SW-2; EXC-TMR-3 NARROWED for the Rust arm, Lean unmodeled) + 542 (0 gate flips: 275 rows byte-identical; still 275 steps, 80 pins; tmr moves tracked at SW-2; EXC-TMR-2 CLOSED in full; 495 residual (1) CLOSED (switch now delays off-hand); Timer 343->344, Gate 606 unchanged) + 494 (0 gate flips: 275 rows byte-identical; still 275 steps, 80 pins; tmr moves tracked at SW-2; EXC-TMR-4 NARROWED for the Rust drain, Lean unmodeled; Timer 344 unchanged, Gate 606 unchanged) + 474 (0 gate flips: 275 rows byte-identical; still 275 steps, 80 pins; tmr 155 rows byte-identical; Lean unmodeled, no census change; Timer 344 unchanged, Gate 606 unchanged) + 492 (0 gate flips: 275 rows byte-identical; still 275 steps, 80 pins; tmr 155 rows byte-identical; Lean unmodeled (EXC-TMR-1 stays open, no auto-shot machine), no census change; Timer 344 unchanged, Gate 606 unchanged) + 544 (probe 4 vectors GREEN-after inputs-identical 4800/2500/8000/5500; 0 tmr flips: re-emission byte-identical, neutral rank-0/factor-1 trace inputs; 0 gate flips: 275 rows byte-identical, no cast-time terms in GateGen; EXC-TMR-9/10/12/14 CLOSED, EXC-TMR-11/13 kept; no census change; Timer 344 unchanged, Gate 606 unchanged) + 545 (probe RED-before charges-3→2 GREEN-after inputs-identical; 0 tmr flips: re-emission byte-identical, 155 rows, no zero-base flat cast-time mod staged (78 cast_step rows, 0 with base 0); 0 cd flips: 98 rows re-emission byte-identical, none zero-base-with-mods; 0 gate flips: 275 rows byte-identical; EXC-TMR-13 CLOSED in full, EXC-TMR-11 kept; no census change; Timer 344 unchanged, Gate 606 unchanged) + 473 (triggered-exemption slice: 0 gate flips, 275 rows byte-identical; tmr 155 rows byte-identical; 0 cd moves; Lean unmodeled (no motion-cancel surface), no census change; Timer 344 unchanged, Gate 606 unchanged; channeled/flag/drift/timer arms stay open) + 547 (verify-pins close, NO prod change: arm1 restaged real-cast GREEN-by-construction — pushback/dynobj harness-unobservable, named residual; arm2 restaged to kill_unit GREEN with zero code change — pre-existing kill_unit death-ends-channel quiet-close arm already removes slot + zeroes fields, banked RED was a set_unit_life-bypass artifact (lane's duplicate early arm REVERTED); arm3 restaged real-cast GREEN-correct — no bug; 0 gate flips, 275 rows byte-identical; tmr 155 rows byte-identical; Lean unmodeled, no census change; Timer 344 unchanged, Gate 606 unchanged) + 477 (pins-only close fork A, NO prod change: cooldown-start engagement pin GREEN (charges [2] kept, Started, coordinator-verified) — stays OPEN, exactly: (1) GCD consumption still replaces by GCD category rather than the unmodified cooldown; (2) spellmod charges: only this cooldown-start pin consumed one charge, GCD-start charges not examined; (3) duration-start, cancel-sweep, Grace arms still unverified, engine probes never staged. No fix; fix sites untouched; 0 flips; Lean unmodeled, no census change; Timer 344 unchanged, Gate 606 unchanged) |

Exceptions EXC-GAT-1..34 are named in `Gate.lean` at their exact
definitions: -1 triggered control flags + -3 control
position (both CLOSED by the 405-C1 fix: post-power
`!triggered` gate, now post-target with power via 405-GAT-4)
(`gateLossOfControl`); -2 CLOSED by 405-GAT-2 (split
slot → spell-CD arm → dead → GCD arm, matching C++
:5481-5502; known-before-dead absorbed per handler
:299-306; dead+GCD stays 19 as the seam's other half),
-4 CLOSED by 405-GAT-4 (targets-first: reagents between
target arms and range tail, power/control/combo after
targets; combo:11 70→10, reagents pin 40→101, null-unit
friendly-self skip absorbed); -5 CLOSED by 410-GAT-5
(`!triggered`-only skip, matching the C++ :7105-7106
early-out; no by-aura half — C++ checks
`m_IsTriggeredSpell` alone; combo:10 70→allow; by-aura
pin model-only, no golden stages by-aura + combo)
(`gateCombo`); -6 CLOSED by 410-GAT-6
(combo-target-only gate, no cast-time reactive read;
window enforced by `UpdateReactives` expiry clearing
`Unit.cpp:9496-9537`; combo:7/8 10→allow)
(`gateCombo`); -7 CLOSED by 408-GAT-7 (maintained
flag + post-chain position, matching C++ :5868-5876
after :5851/:5856; dead denies via `:7463` clear)
(`gateAuraState20`); -8 CLOSED by 408-GAT-8 (explicit-unit arm post-xor/bounce + (G) pre-dispatch gate for non-explicit modes, matching C++ :5772-5777 after :5755-5770; `SendInterrupted(2)` broadcast unguarded; behind:10 51→10, behind:7 stays 51; (G) pre-immunity + skinning/insignia-swallow residuals) (`gateBehind`);
-9 dead bypasses (`gateDeadCaster`); -10 CLOSED by 407a + 407b + 407c
(unknown-drop + passive silent drops, then the self-negative
deny-10 arm, matching C++ :299-306 before :316-328; nothing
stays open) (`gateKnownSpell`, `gateSelfNegative`); -11 CLOSED by 405-GAT-11
(in-block LOWLEVEL miss before the hostile-pair gate, matching
C++ :5630-5635 before :5728-5766; downrank:10 10→43, downrank:9
stays 43; non-unit-arm Unit+pending keeps the deferred fallback)
(`checkExplicitUnit`); -12 CLOSED by 408-GAT-12 (non-channeled occupancy + GO exemption, matching C++ :3477-3486 + :1727-1745 channeled skip + :3480 GO arm; triggered skip matches `!m_IsTriggeredSpell`; autorepeat/melee/delayed exclusions vacuous, no such Rust state; smoke:11 stays deny:97, 275 rows byte-identical) (`gateCastSlot`); -13 readiness
shape beyond EXC-GATE-7/11 (`gateGcdCooldown`); -14 CLOSED
(rank arm CLOSED by 410-GAT-14a: creature level capped
`maxLevel * 5`, player 0 in the base equation (:7051);
91026 shape 40-vs-20, probe-only — no golden stages a
leveled creature caster with per-level cost; 14b arm
CLOSED by 410-GAT-14b: signed field read at the spell's
school (:7080), probe-only — no golden stages a nonzero
field; 14c arm CLOSED by 410-GAT-14c: attr-gated f32
divide + int32 trunc (:7088-7089), probe-only — 0/275
golden rows carry the bit; 14d arm CLOSED by 410-GAT-14d:
school pct multiplier (:7093), probe-only — unemitted
key, no golden stages a nonzero field; nothing stays
open) (`powerCost`); -15 CLOSED (unknown-power half by 406-GAT-15: `≠HEALTH ∧ ≥5` denies 23 before any amount check, power:13 77→23; health/creature remainder by 580: health `≤` fails CASTER_AURASTATE 18 else passes outright (:7113-7118), non-pet creatures skip unheld powers (:7128-7131), power:3/7 allow->18 + power:6 77->18, creature arms probe-only) (`gatePower`); -16 CheckItems remainder
(`gateReagents`); -17 CLOSED by 408-GAT-17 (`:5593` 110 pre-LOS + `:5706` 10 post-LOS replacing the 101 arm (101 stays the pet arm's); death-only/allow-dead pass the dead; skinning death-only arm 110/10 ahead of the loot arm; explicit:2/resurrect:7/script:8 101->10, pet:2 stays 101; residuals: non-explicit-mode `:5593`, plain-shape dead skinning) (`checkExplicitUnit`, `checkSkinningTarget`); -18 NARROWED (friendly-self
null-unit skip ported by 405-GAT-4; mask-failure half CLOSED by
408-GAT-18 (non-triggered null-unit 10, triggered skip,
explicit:26/27/28 + itemcast:6/8 9->10; full `:5515` port
stays GAT-30) (`checkExplicitUnit`); -19 CLOSED by 408-GAT-19
(spell leg only, self runs, two-arg dispel-aware positivity;
damage-only starts instant, explicit:12 stays 103; delayed
`:1724` recheck + dispel execution skew named residuals)
(`checkExplicitUnit`, `SpellInfo`); -20 CLOSED by 408-GAT-20
(xor-proxy per explicit sets {6,53}/{21,35,45,57,61} +
pet/charmed positivity rule; faction/duel/PvP/FFA/targetable
residuals; self helpful passes, self attack denies; modes:5
allow->deny:10, explicit:19 stays deny:10)
(`checkExplicitUnit`, `isHostilePair`); -21 CLOSED by 408-GAT-21
(vote UNION group lookup + triggered fires + shapeshift/mount
interrupt arms, positivity on bounce only; bounce:2 allow->deny:7,
bounce:1/3 hold 7/10; group/interrupt votes probe-only, synthetic
GROUP_H with live-DB pairing residual)
(`checkExplicitUnit`); -22 range predicates, -23 combat-range
arm (both CLOSED by the 409-merge fix: oracle tail + geometry
defs/pins, GO-target residual); -24 dest arm (`gateDest`); -25 added
range gates (CLOSED by the 409-25 fix: skinning corrected to the
generic max, resurrect range deleted) (`checkSkinningTarget`,
`gateResurrectCorpse`); -26
insignia extension (`checkInsigniaTarget`); -27 charm fallback
(`gatePetTarget`); -28 CLOSED by 413 (code 99, triggered/by-aura
skips, mid-chain post-target/pre-power position,
exhaustive virtual dispatch; AV is the sole C++
override so the match is behavior-preserving; nothing
stays open) (`gateBattleground`, `failedSpellUnavailable`);
-29 CLOSED by 414-suppression (triggered failures send;
`Spell.cpp:4522-4533` silences ONLY `OK + triggered`) + packet
shape (CLOSED by the 414-shape fix: `u32 id + u8 status + u8
problem` + on-event `u32`, `Spell.cpp:4536-4576`)
(`emitsFailurePacket`; all other code values verified by enum
count, SpellDefines.h:350-526); EXC-GAT-30, EXC-GAT-31, EXC-GAT-32 unmodeled C++ state/effect/aura arms KEPT OUT (JEF-417 closeout scope report: no faithful minimal slice for any family — options/costs/recommendation recorded on the issue, fix assumption refused; no commit, Backlog kept), -33 CLOSED (landing re-check, 415-GAT-33)
(`checkCast`); -34 single-mode collapse (`spellMode`).

Unresolved: U-GAT-1 caster-source exemption [JEF-335 verdict JEF-470: confirmed PIN — arm modes {6,21,25,45,57,61,38,53} disjoint from caster-source set, flag needs ALL nonzero A/B]; U-GAT-2 GAT-34 DBC witness
[verdict: EXC-owned open-data, stays under filed EXC-GAT-34, needs data machine]; U-GAT-3 valid-target bodies
[verdict: stays under existing filed EXC-GAT-20, bodies now read, no new issue; retired with the 408-GAT-20 close]; U-GAT-4 overpower region
[verdict: stays under existing filed EXC-GAT-6, region now read, no new issue; retired with the 410-GAT-6 close (the :8966-8973 region is the dodge→mark+timer arming producer, already modeled; the cast-time read is deleted as oracle-false)]; U-GAT-5 no C++ execution (file header) [JEF-335 verdict: standing methodological caveat].

Slice JEF-401 (gate model, t18u) landed `lean/AzerothSpec/Gate.lean`
(2065 lines): 170 defs + 7 structures (`EffectInfo`, `SpellInfo`,
`CastOptions`, `CasterInfo`, `UnitTargetInfo`, `ChainNode`,
`GateContext`) + 3 inductives (`CastTarget`, `CheckVerdict`,
`LootArm`); `lake build` green (6470 jobs). Ad-hoc axiom audit of
every def (170 printed): 134 on no axioms, 33 on [propext], 3 on
[propext, Classical.choice, Quot.sound] (`gatePower`,
`gatesAfterSlot`, `checkCast` via spell-mod composition); zero
forbidden axioms. EXC-GAT-1..34 + EXC-GATE-7/11 stay named at their
exact definitions; none is closed here. Theorems (JEF-402), timed
trace DRT over four boundary pairs, target census, and the gate leg
(JEF-403) follow. The `AzerothSpec.Gate` pre-import keeps the
release-class census unchanged until JEF-403 lands the Rust side and
same-commit bump.

## Honor, DK, and rank points (JEF-331)

Inventory JEF-418 (t18r): 26 pins P-HON-1..26, 20 divergences
EXC-HON-1..20, unresolved U-HON-1..4. Verdict: shared core + 4
families, NOT one model — `HonorCore` (CP rows/totals/game-day)
+ `HonorGain` (P-HON-1..4 pure fns, vector DRT like XP) +
`RankBands` (P-HON-5/6/21 pure fns) + `WeeklyScores`
(P-HON-16..20/22 set-oriented) + KillDistribution
(P-HON-7..15/24 stateful, trace DRT). This slice (JEF-419,
model) covers the JEF-331 pure-formula scope P-HON-1..9 +
P-HON-16..22; P-HON-7..9 land in the core/RankBands as pure
record/update math, and the call-site shape pins P-HON-10..15/24
plus P-HON-23/25/26 stay OUT as trace-DRT/call-site inputs.
MGMT = `mangos-map/src/honor.rs`, ENT =
`mangos-entities/src/honor.rs`, DB = `mangos-db/src/honor.rs`
unless noted. Theorems JEF-420, DRT JEF-421, gate JEF-422.

| ID | Rust | C++ | Lean def | Theorems | Axioms | DRT |
| P-HON-1 | `honor_gain_full` MGMT:41-83 | `GetHonorGain` Formulas.h:198-237 (diff via XP-3; penalty 10 iff patch ≥ 10 = WOW_PATCH_112, Progression.h.in:76, or !accurate; exp 157.4 iff patch < 6 = WOW_PATCH_108 + accurate) | `AzerothSpec.HonorGain.honorGainFull` + `levelCoeff`, `sameVictimFactor`, `expFactor`, `rankExpArg`/`victimRankU32` (exp as oracle factor input; XP-3 `baseGainLevelFactor` reused) (`lean/AzerothSpec/HonorGain.lean`) | `honorGainFull_*`, `levelCoeff_*`, `sameVictimFactor_*`/`sameVictimPenaltySteps_*`, `expFactor_*`, `victimRankU32_*`, `rankExpArg_*` in `lean/AzerothSpec/HonorTheorems.lean` (gain bounds, victim mono via XP-3, diminishing antitonicity + exact zeros, coeff bands/mono, wrap pins; rounding helpers `floorRat*`/`truncRat*`) | clean (`HonorAxiomAudit.lean`) | GREEN (JEF-421): 60 `honor_gain` vectors vs real `honor_gain_full` — gray cutoffs, 6 killer bands, 0..11 diminishing chains (10/4 steps), exp patch arms, group max(1), 6 oracle factors (max rel 8.4e-8) |
| P-HON-2 | `honorable_kill_points` MGMT:293-316 | `HonorableKillPoints` HonorMgr.cpp:977-988 | `AzerothSpec.HonorGain.honorableKillPoints` over `HonorCore.totalKillsToday` extraction | `honorableKillPoints_*`, `excHon3_group_zero_contrast` in `lean/AzerothSpec/HonorTheorems.lean` (wrapper zeroes, eq-to-gain, EXC-HON-3 contrast, nonneg, gray zero via XP-3) | clean (`HonorAxiomAudit.lean`) | PARTIAL (JEF-421): gain core pinned via P-HON-1; wrapper presence/group-zero arms NOT-diffed (need live Map) |
| P-HON-3 | `honor_total_kills_today` ENT:203-211 | `CalculateTotalKills` HonorMgr.cpp:876-903 (count half; key extraction call-site) | `AzerothSpec.HonorCore.totalKillsToday` (`lean/AzerothSpec/HonorCore.lean`) | `totalKillsToday_*` in `lean/AzerothSpec/HonorTheorems.lean` (cons equations, append additivity, self-row/kind/day pins) | clean (`HonorAxiomAudit.lean`) | NOT-diffed (JEF-421): Player-state filter count, no vector harness this slice |
| P-HON-4 | `dishonorable_kill_points` ENT:152-168 | `DishonorableKillPoints` HonorMgr.cpp:960-975 | `AzerothSpec.HonorGain.dishonorableKillPoints` | `dishonorableKillPoints_*` in `lean/AzerothSpec/HonorTheorems.lean` (band equations, threshold pins, `[10, 100]` bounds, monotonicity through the level-60 cap) | clean (`HonorAxiomAudit.lean`) | GREEN (JEF-421): 22 `dk_points` vectors, all bands + 59/60/61 cap crossing |
| P-HON-5 | rank init/info/calculate ENT:54-147 | HonorMgr.cpp:867-874/905-924/926-958 + HonorMgr.h:133-135 (totalHK ignored) | `AzerothSpec.RankBands.rankInfoInit`, `calculateInfo`, `calculateRank` (+ `rankOfPoints`) (`lean/AzerothSpec/RankBands.lean`) | `rankOfPoints_*`, `calculateInfo_*`, `calculateRank_*`, `visualOfRank_*`, `highestRankInfo_*` in `lean/AzerothSpec/HonorTheorems.lean` (exact threshold characterizations incl. `calculateRank_eq_init_iff`, band-width census + containment to 65000, −15000 reset witnesses, nonneg-side visual mono) | clean (`HonorAxiomAudit.lean`) | GREEN (JEF-421): 30 `rank_calc` vectors vs entities `calculate` — exact rank/visual/sign + exact-rounding bands |
| P-HON-6 | `calculate_rank` + `visual_of_rank` DB:282-321 | same C++ as P-HON-5 (lockstep duplicate, DB:4-7) | `AzerothSpec.RankBands.calculateRankDb`, `visualOfRank` (independent defs; agreement is a JEF-420 obligation) | `calculateRankDb_eq_calculateRank` (+ `_fst`/`_eq_pair`) in `lean/AzerothSpec/HonorTheorems.lean` — agreement on every input, obligation discharged | clean (`HonorAxiomAudit.lean`) | GREEN (JEF-421): 30 `rank_calc_db` + 20 `visual_of_rank` vectors vs DB duplicate (bytes 0..19; bytes ≥ 132 wrap out of scope) |
| P-HON-7 | `honor_add` ENT:216-244 + `honor_add_player` MGMT:184-225 | `Add` HonorMgr.cpp:719-766 (victim (4,counter)/(3,entry)/(0,self) = TYPEID_PLAYER/UNIT ObjectGuid.h:38-39) | `AzerothSpec.HonorCore.honorAdd`, `cpRowVictim` + `AzerothSpec.RankBands.honorAddPlayer` (composition) | `honorAdd_*`, `cpRowVictim_*`, `honorAddPlayer_*` in `lean/AzerothSpec/HonorTheorems.lean` (zero-CP reject, DK subtraction floor, row append, no-composition arms, DK credit sign) | clean (`HonorAxiomAudit.lean`) | NOT-diffed (JEF-421): trace shape (Player/Map state), out of vector scope |
| P-HON-8 | `send_pvp_credit` MGMT:137-179 | `SendPVPCredit` HonorMgr.cpp:990-1029 (raw GUID; leader 19; rank-0 → 5 = (19−15)+1) | `AzerothSpec.HonorCore.pvpCredit` (field values; packet bytes out; EXC-HON-10 `rankWritten`) | `pvpCredit_*`, `creditLeaderRank_eq` in `lean/AzerothSpec/HonorTheorems.lean` (per-shape field equations; `rankWritten` always true = EXC-HON-10 shape) | clean (`HonorAxiomAudit.lean`) | NOT-diffed (JEF-421): needs live Map + packet decode, out of vector scope |
| P-HON-9 | `honor_totals` ENT:249-302 + `honor_update` ENT:314-411 | `Update` HonorMgr.cpp:768-865 | `AzerothSpec.HonorCore.honorTotals` + `AzerothSpec.RankBands.honorUpdate` (`HonorFields` values; EXC-HON-6 clamps) | `honorTotals_*`/`totalsStep_*`, `honorUpdate_*` in `lean/AzerothSpec/HonorTheorems.lean` (fold bounds, lifetime = stored + this-week, EXC-HON-6 clamps, `honorUpdate_bar_denominator`, highest visual mono; `round1_*`/`saturateU8_*` helpers) | clean (`HonorAxiomAudit.lean`) | NOT-diffed (JEF-421): Player-state update math, no vector harness this slice |
| P-HON-10 | system+DK gates MGMT:100-102,241-253 | `RewardHonor` Player.cpp:21543-21579 | OUT (call-site shape; trace-DRT input) | — | — | OUT (JEF-421: not covered — call-site shape) |
| P-HON-11 | civilian-DK (killer level) + 488 leader MGMT:240-272 | Player.cpp:21556-21577 + HonorMgr.h:140-144 (488 arm; 1.12.1 pinned) | OUT (call-site; `racialLeaderHonor` constant in `HonorCore`) | — | — | OUT (JEF-421: not covered — call-site shape) |
| P-HON-12 | `is_honor_or_xp_target` MGMT:117-134 | Player.cpp:19699-19710 (gray via XP-1) | OUT (call-site predicate; EXC-HON-1/18) | — | — | OUT (JEF-421: not covered — call-site shape) |
| P-HON-13 | death distribution MGMT:321-425 | `RewardHonorOnDeath` Player.cpp:21581-21652 | OUT (stateful history drain; trace DRT) | — | — | OUT (JEF-421: not covered — call-site shape) |
| P-HON-14 | reward distance MGMT:280-300, xp.rs:268-293 | Player.cpp:19787-19803 + Object.cpp:1396-1417 | OUT (geometry input; EXC-HON-2 CLOSED by JEF-488 — band +r1+r2 on all 6 Rust sites, loot DRT pins the widened band) | — | — | OUT (JEF-421: not covered — call-site shape) + radii band diffed via loot `rights_xpdist` s9/s11 (JEF-488 closed EXC-HON-2) |
| P-HON-15 | kill call structure xp.rs:355/:431 | Player.cpp:19712-19718 + Group.cpp:2305-2352 | OUT (call-site shape) | — | — | OUT (JEF-421: not covered — call-site shape) |
| P-HON-16 | weekly-score SQL DB:331-365 | `LoadWeeklyScores` HonorMgr.cpp:61-107 (4-union; DK arm 0 CP) | `AzerothSpec.WeeklyScores.weeklyScores` + `weeklyAggregate` (`lean/AzerothSpec/WeeklyScores.lean`) | `weeklyAggregate_*`/`aggStep_bounds`, `weeklyScores_*` in `lean/AzerothSpec/HonorTheorems.lean` (fold bounds, singleton arms incl. DK zero-CP, presence pins, fresh-field zeroes) | clean (`HonorAxiomAudit.lean`) | NOT-diffed (JEF-421): SQL load, no harness this slice |
| P-HON-17 | standings+minKills DB:368-393 | `LoadStandingLists` HonorMgr.cpp:109-139 (minHK 15/25 default World.cpp:622-631) | `effectiveMinHonorKills`, `loadStandingLists`, `sortStandingsDesc`, `raceIsAlliance` (EXC-HON-8/19) | `effectiveMinHonorKills_*`, `raceIsAlliance_*`, `insertStandingDesc_*`/`sortStandingsDesc_*`, `loadStandingLists_*` in `lean/AzerothSpec/HonorTheorems.lean` (CP-desc sortedness, EXC-HON-8 stability, EXC-HON-19 iff, boundary pins, length sum) | clean (`HonorAxiomAudit.lean`) | PARTIAL (JEF-421): 12 `race_team` vectors GREEN; standing-list build (inline + sort) NOT-diffed |
| P-HON-18 | breakpoints+FX/FY DB:169-226 | `GenerateScores` HonorMgr.cpp:403-501 | `generateScores` + `brkFractions`, `fyTable`, `standingCpByPosition`, `fxStep` | `generateScores_*`, `brkFractions_*`, `fyTable_*`/`ratAt_*`, `standingCpByPosition_*`, `fxStep_*`/`fxFold_*` in `lean/AzerothSpec/HonorTheorems.lean` (exact tables + adjacent orderings, pool-100 censuses, FX length + FX[0] = 0, scaffold pins) | clean (`HonorAxiomAudit.lean`) | GREEN (JEF-421): 11 `gen_scores` vectors — pre/post tables, top-fill + no-fill arms, 15/15/14 exact-rounding |
| P-HON-19 | RP earning DB:229-239 | HonorMgr.cpp:503-516 | `rpEarning` + `earningIndex` (EXC-HON-4 guard) | `earningIndex_*`, `rpEarning_*` in `lean/AzerothSpec/HonorTheorems.lean` (index ≤ 14, EXC-HON-4 scan stops, interpolation sandwich, `[0, 13000]` on generated scaffolds, midpoint/top pins) | clean (`HonorAxiomAudit.lean`) | GREEN (JEF-421): 17 `rp_earning` vectors through real scaffolds — neg-CP guard, exact-FX hits, tops |
| P-HON-20 | RP decay DB:242-252 (+ inactive :414-419) | HonorMgr.cpp:518-532 + :175-187 | `rpDecay`, `inactiveDecay` (`finiteRat` wrap) | `rpDecay_*`, `inactiveDecay_*` in `lean/AzerothSpec/HonorTheorems.lean` (−2500 floor, earning monotonicity, exact-boundary pins) | clean (`HonorAxiomAudit.lean`) | GREEN (JEF-421): 13 `rp_decay` vectors (delta-0/halving/−2500 boundaries); inactive loop shape NOT-diffed (inline) |
| P-HON-21 | level RP cap DB:256-273 | HonorMgr.cpp:534-549 | `AzerothSpec.RankBands.maximumRpAtLevel` | `maximumRpAtLevel_*` in `lean/AzerothSpec/HonorTheorems.lean` (7 band equations, thresholds, `[6500, 65000]`, monotonicity; shared `monotoneRat_of_le_succ`) | clean (`HonorAxiomAudit.lean`) | GREEN (JEF-421): 17 `max_rp` vectors, all 7 bands exact |
| P-HON-22 | distribute+flush+city DB:395-412,439-508 | HonorMgr.cpp:141-173/189-222/224-249 + `DoMaintenance` :251-284 (city before flush) | `distributeRankPoints`, `flushUpdateFor`, `cityProtectorGuids`, `retainedCpRows` (SQL writes out; EXC-HON-5 at `HonorCore.round1`) | `updateScoreByGuid_*`/`hasScore_iff`, `distributeRankPoints_*`, `flushUpdateFor_*`, `cityProtector*`, `retainedCpRows_*` in `lean/AzerothSpec/HonorTheorems.lean` (length/guid traces, counter pins, `flushUpdateFor_highestRank_eq_calculateRank`, EXC-HON-5 rounding) | clean (`HonorAxiomAudit.lean`) | PARTIAL (JEF-421): building blocks GREEN via P-HON-18/19/20/21 + `round1`; distribute/flush/city loops + SQL NOT-diffed |
| P-HON-23 | game-day/week/boot/marker MGMT:94-96, DB:55-68,605-640 | World.cpp/World.h + HonorMgr.cpp:585-600 | OUT except `HonorCore.gameDay`/`yesterdayOf` pure day arithmetic (EXC-HON-9/17 scheduling) | — | — | GREEN day-math (JEF-421): 8 `game_day` + 5 `yesterday` vectors; scheduling stays OUT |
| P-HON-24 | BG bonus battlegrounds.rs:1542-1568 | BattleGround.cpp:1261-1263 | OUT (call-site; EXC-HON-7) | — | — | OUT (JEF-421: not covered — call-site shape) |
| P-HON-25 | CP persistence character_load.rs:122-128, character_save.rs:449-466 | `HonorCP` HonorMgr.h:108-116 + `Save` HonorMgr.cpp:633-681 | OUT (persistence; row shape at `HonorCore.CpRow`) | — | — | — |
| P-HON-26 | login refresh map.rs:1369 | Player.cpp:16248 `Update()` | OUT (call-site of `honorUpdate`) | — | — | — |

Honor named exceptions (JEF-418; never silent drift; in-model
ones are named at their exact definitions, the rest at the
family headers): EXC-HON-1 pet victims count as targets (P-HON-12,
own-issue candidate); -2 CLOSED by the JEF-488 fix (r1+r2
on all 6 sites; goldens 0 flips 7 adds); -3
group-size-0 `max(1)` vs C++ wrapper 0 (`honorGainFull`); -4
earning `i=0` OOB read guarded in Rust (`rpEarning`); -5 one-decimal
rounding half-away vs `%.1f` (`round1`, ties differ); -6 session-kills
`u16` clamp vs wrap (`honorUpdate`); -7 BG bonus truncation
(P-HON-24); -8 standing tie order stable vs unstable sort
(`sortStandingsDesc`; plus hash-map feed order on both sides); -9
weekday offset-derived vs host-localtime (P-HON-23); -10 credit
other-victim rank written vs absent (`pvpCredit`); -11 level > 255
representations (HonorCore header); -12 HCR report float formatting
(cosmetic, out); -13 honor log lines have no Rust sink (HonorCore
header); -14 AV kill rep absent from honor path (pending U-HON-1);
-15 quest honor spell effect absent; -16 GM honor add absent; -17
auto-restart logs only (ops); -18 no-kill-reward arm missing
(P-HON-12, same gap as XP); -19 unknown-race team hardcoded Horde vs
DBC (`raceIsAlliance`); -20 float-precision idealization
(HonorCore/HonorGain headers — exact `Rat` + DRT tolerance, XP IDEAL
precedent).

Unresolved: U-HON-1 AV-rep BG-side [JEF-335 verdict JEF-491: CONFIRM EXC-HON-14 — av_on_kill_player only decrements score, no Rust path records AV +1 rep (stronger: absent from every Rust path); honor.rs header claim contradicted by BG-side bodies both sides]; U-HON-2 `%.1f` ties [verdict: SPLIT — (a) 309-396 PIN decidable-from-code (no %.1f there; default ostream vs Display, cosmetic, EXC-HON-12); (b) real %.1f SQL sites host/exec verdict under filed EXC-HON-5, no libc pin governs vsnprintf]; U-HON-3 ChrRaces TeamID bytes
[verdict: conditional agreement PIN on races 1-8, corrupt arms diverge by design; stays under EXC-HON-19]; U-HON-4 bounding radii
[verdict: EXC-HON-2 owns + quantitative bound [74,74+r1+r2); filed JEF-488 — EXC-HON-2 was unfiled until now; JEF-488 fix CLOSED EXC-HON-2 (r1+r2 on all 6 sites, loot DRT pins, goldens 0 flips 7 adds)].

Slice JEF-419 (honor model) landed the family model:
`HonorCore.lean` (378 lines: casts/rounding, `CpRow`, totals,
`honorAdd`, credit fields), `RankBands.lean` (324: rank math +
DB duplicate + RP cap + `honorUpdate`/`honorAddPlayer`),
`HonorGain.lean` (179: gain/DK pure fns, XP-3 reuse, `exp` as
oracle factor input with the exact exponent argument modeled),
`WeeklyScores.lean` (474: aggregation, standings, breakpoints,
earning/decay, distribute/flush/city/retention) — 73 defs + 13
structures + 2 inductives, no Mathlib imports. `lake build`
green (6484 jobs); ad-hoc axiom audit of every declaration (88
printed): 49 on no axioms, 29 on [propext, Classical.choice,
Quot.sound], 10 on [propext, Quot.sound]; zero forbidden axioms.
76 hand-computed evaluation probes agree (Rust db unit tests +
independent arithmetic from the C++ bodies, incl. the 100-player
FX/FY scaffold and interpolation midpoints). EXC-HON-3/4/5/6/8/10/
11/19/20 stay named at their exact definitions; the remaining
EXCs sit on out-of-model surfaces and are named in the family
headers. Theorems (JEF-420), DRT (JEF-421), and the gate leg
(JEF-422) follow.

Slice JEF-420 (honor theorems) landed 353 theorems + 6 helper
definitions in `HonorTheorems.lean` (3810 lines) + one
`#print axioms` per theorem in `HonorAxiomAudit.lean`.
Theorems/Axioms cells for P-HON-1..9/16..22 are filled above;
DRT cells are unchanged for JEF-421. The JEF-419 theorems-slice
obligations are discharged: `calculateRankDb_eq_calculateRank`
proves the DB lockstep duplicate agrees with the entity
calculator on every input, and `calculateRank_band_width_ne_zero`
(via the rank 0..18 census) proves the `honorUpdate` honor-bar
denominator never zero. Rank thresholds are exact, including
the modeled −15000 reset (`calculateRank_eq_init_iff`, visual
witnesses at −15001/−15000/−14999: monotonicity is claimed
only on non-negative points, `calculateRank_visual_mono_nonneg`),
with positive band containment to the 65000 cap. EXP-facing
pieces compose with the proven XP-3 factor verbatim (victim
monotonicity, gray zeros); scaffold tables are exact with
adjacent orderings, pool-100 censuses, `FX[0] = 0`, the
interpolation sandwich, and `[0, 13000]` earnings on generated
scaffolds. Zero stub proofs anywhere. Axiom audit (353
printed, gate wiring rides with JEF-422): 24 on no axioms, 286
on [propext, Classical.choice, Quot.sound], 30 on [propext,
Quot.sound], 13 on [propext]. `lake build` green (6488 jobs);
`lean/ci.sh` untouched — the honor audit unit, pins, and
the two new files' warning pins ride with the gate slice
(JEF-422); DRT follows at JEF-421. EXC-HON-1..20 all stay
named at their theorems or in the file header, none closed
(contrast pins at `excHon3_group_zero_contrast`,
`earningIndex_eq_zero_of_cp_lt_fx0`, `round1_ties`,
`honorUpdate_today_clamps`, `sortStandingsDesc_pair_eq`/
`_stability_pin`, `pvpCredit_rankWritten`, `raceIsAlliance_iff`).

Slice JEF-421 (honor vector DRT) landed `HonorGen.lean` (~490 lines:
`honor` oracle mode, f64 `exp` oracle factors as honest bits, CP-list
and scaffold arrays) + `goldens/honor.jsonl` (267 vectors, ids
sequential: 121 `side = map` + 146 `side = db`) + two Rust harnesses:
`mangos-map/tests/honor_lean_oracle.rs` (integration, public fns) and
`mangos-db/src/honor_oracle_tests.rs` (in-crate child module, one
`#[cfg(test)]` mod line, private weekly fns). Map side: 60
`honor_gain` (gray cutoffs, 6 killer bands, 0..11 diminishing chains
under 10/4 steps, exp patch arms, group max(1); oracle factor pinned
separately within libm wobble, drift 0.0 here), 9 `rank_arg` (incl.
the negative-rank `u32` wrap), 22 `dk_points`, 30 `rank_calc` — 44/44
branches, max rel 8.4e-8, 60/60 exact-rounding. DB side: 30
`rank_calc_db`, 20 `visual_of_rank` (bytes 0..19), 17 `max_rp`, 13
`rp_decay`, 13 `round1`, 12 `race_team`, 8 `game_day`, 5 `yesterday`,
11 `gen_scores` (pre/post tables, top-fill + cps200 no-fill arms),
17 `rp_earning` through real scaffolds — 67/67 branches, max rel
2.3e-8, 501/501 exact-rounding. Both harnesses re-emit the oracle and
require byte-identical output. New named exclusions (generator-side
predicates, UNDERFLOW-1 precedent): HON-EXP-1 (negative visual ranks
in gains — Rust `exp` overflows to +inf/NaN, model takes finite
factors; wrap pinned by `rank_arg`) and ROUND1-KNIFE (`123.45f32`:
Rust 123.5 vs model 123.4, verified with `rustc`). No divergences:
every vector agrees with the real Rust fns. Honest NOT-diffed (no
vector harness this slice, never smoothed): P-HON-2 wrapper arms,
P-HON-3/7/9 Player-state math, P-HON-8 credit bytes, P-HON-16/17-list/
22-loop SQL/inline shapes, P-HON-10..15/24 call-site pins. `lake
build` green (6490 jobs, zero new warnings); `cargo clippy -D
warnings` + `cargo fmt --check` clean; no-cheat grep clean. Gate leg
+ warning pins ride with JEF-422; `lean/ci.sh` untouched.

## Spell coefficients and proc chances (JEF-332)

Inventory JEF-425 (t18x): 35 pins P-COE-1..35, 10 divergences
EXC-COE-1..10 filed as JEF-430..439 (EXC-COE-4 SEVERE: PPM
speed reads the `f32` field bits as ms), unresolved
U-COE-1..5. JEF-335 JEF-471 adds EXC-COE-11 (ALWAYS_PROC
GM-cheat substrate unmodeled: C++ 0x080 flag + GM command +
3 bypasses, zero Rust counterpart incl. no cheat-option
substrate — verdict only, no production path, no issue). JEF-573 adds P-COE-36 (swim-speed aura id pin: `aura::MOD_INCREASE_SWIM_SPEED` 58, oracle `SpellAuraDefines.h:196`). Verdict: shared atoms + 3 families —
`CoeffCore` (entry-side pure math) + `BonusCombine`
(Done/Taken x Damage/Heal, melee Taken, custom dispatch)
+ `ProcChance` (aura vs item vs enchant ladders); DRT is
golden vectors with rolls explicit, not traces. Damage
amounts, RNG draws, and proc gating stay out; aura sums,
benefits, percent products, and spell-mod sums are
extraction inputs. ENT = `mangos-spells/src/entry.rs`,
DEF = `mangos-spells/src/defines.rs`, DMG =
`mangos-map/src/spells/damage.rs`, PRC =
`mangos-map/src/procs.rs`, STM =
`mangos-world-data/src/spell_template.rs`, PEV =
`mangos-world-data/src/proc_events.rs` unless noted.
Theorems JEF-427, DRT JEF-428, gate JEF-429.

| ID | Rust | C++ | Lean def | Theorems | Axioms | DRT |
| P-COE-1 | `cast_time_ms` ENT:315 | `GetCastTime(nullptr)` SpellEntry.cpp:454-512 (rank term 0 :480-482) | `AzerothSpec.CoeffCore.castTimeMs` + `CastTimeRow` (EXC-TMR-10/12 ride along) (`lean/AzerothSpec/CoeffCore.lean`) | `castTimeMs_*` (`castTimeMs_none`, `castTimeMs_some`, `castTimeMs_instant_row`, `castTimeMs_ge_min`, `castTimeMs_pins`) in `lean/AzerothSpec/CoeffTheorems.lean` (cast source exact: missing row 0, per-level term, row-minimum floor; EXC-TMR-10/12 ride at the def) | clean (`CoeffAxiomAudit.lean`) | GREEN (JEF-428): 8 `cast_time_ms` vectors vs real fn — missing row 0, per-level term, minimum floor, instant rows |
| P-COE-2 | clamp ENT:410 | SpellEntry.cpp:518-521 | `clampBonusCastTime` | `clampBonusCastTime_*` (`clampBonusCastTime_bounds`, `clampBonusCastTime_idem`, `clampBonusCastTime_mono`, `clampBonusCastTime_of_mem`) (clamp lands in `[1500, 7000]`, identity inside the band) | clean (`CoeffAxiomAudit.lean`) | GREEN (JEF-428): clamp pinned inside 59 `cast_time_for_bonus` vectors vs real fn — sub-band, band, ceiling arms |
| P-COE-3 | channeled uses duration ENT:405-409 | SpellEntry.cpp:516 (-1 carved to EXC-COE-1) | `castTimeForBonus` base + `durationMsOf` | `durationMsOf_*` (`durationMsOf_neg_one`, `durationMsOf_abs`, `durationMsOf_ge_neg_one`, `durationMsOf_eq_zero_iff`), `castTimeForBonus_channeled_bounds`, `excCoe1_channeled_infinite_contrast` + `excCoe1CppChanneledBase_bounds` (EXC-COE-1 named: Rust `-1` bases 1500 vs C++ 7000) | clean (`CoeffAxiomAudit.lean`) | GREEN (JEF-428): 7 `is_channeled` + 5 `duration_ms` + channeled `cast_time_for_bonus` vectors vs real fns — both attribute bits, -1/negative/zero durations |
| P-COE-4 | DOT non-channeled 3500 ENT:411-413 | SpellEntry.cpp:523-524 | `castTimeForBonus` | `castTimeForBonus_dot_3500` (row-independent), `castTimeForBonus_channeled_dot_not_3500` (the arm is non-channeled only) | clean (`CoeffAxiomAudit.lean`) | GREEN (JEF-428): DOT `cast_time_for_bonus` vectors vs real fn — non-channeled 3500, channeled exclusion |
| P-COE-5 | area set ENT:357-362, halving :459-461 | SpellEntry.h:374-398; cpp:599-600 | `isAreaEffectTarget`, `areaEffect` + halving in `castTimeForBonus` | `isAreaEffectTarget_iff`/`_pins`, `areaEffect_iff`, `castTimeForBonus_area_halves` (integer halving, 3001 prints 1500) | clean (`CoeffAxiomAudit.lean`) | GREEN (JEF-428): 24 `is_area_target` + area `cast_time_for_bonus` vectors vs real fns — all four targets, integer halving |
| P-COE-6 | direct 6-effect set ENT:423-428 | SpellEntry.cpp:539-546 | `isDirectDamageEffect`, `hasDirectDamageEffect` | `isDirectDamageEffect_iff` (the six effects exactly), `hasDirectDamageEffect_iff`, `scan_spell_pins`, `scans_nil` | clean (`CoeffAxiomAudit.lean`) | GREEN (JEF-428): direct-effect scan pinned inside `default_coefficient`/`cast_time_for_bonus` vectors vs real fns |
| P-COE-7 | periodic overTime ENT:430-437 | SpellEntry.cpp:550-555 | `overTimeMs`, `isPeriodicAuraName` | `isPeriodicAuraName_iff`, `overTimeMs_of_zero`, `overTimeMs_of_no_periodic`, `overTimeMs_of_periodic`, `overTimeMs_mem`, `overTimeMs_pos_iff` | clean (`CoeffAxiomAudit.lean`) | GREEN (JEF-428): periodic scan pinned inside `default_coefficient` dot vectors vs real fn |
| P-COE-8 | penalty counts ENT:438-442 | SpellEntry.cpp:557-568 | `penaltyOfEffect`, `penaltyEffectCount` | `penaltyOfEffect_le_two`, `penaltyOfEffect_weight_one`, `penaltyOfEffect_weight_two`, `penaltyOfEffect_of_not_apply`, `penaltyEffectCount_eq_sum`, `penaltyEffectCount_le`, `penaltyEffectCount_pin` (sum form; count ≤ twice the slots), `penaltyListSum_append` | clean (`CoeffAxiomAudit.lean`) | GREEN (JEF-428): penalty `cast_time_for_bonus` vectors vs real fn — weight-1/2 effects, summed counts |
| P-COE-9 | PtOT split ENT:447-458 | SpellEntry.cpp:579-596 | `ptOt` + split in `castTimeForBonus` | `ptOt_eq`, `ptOt_pos`, `ptOt_le_one`, `ptOt_lt_one`, `ptOt_add_complement`, `ptOt_mono_over`, `one_sub_ptOt`, `splitShares_sum_bounds` (truncated shares sum into `[N-1, N]`), `castTimeForBonus_combined_split_pins` (450/2450), `castTimeForBonus_split_sum_exact` (1750+1750), `castTimeForBonus_split_sum_lossy` (2019+1480=3499) | clean (`CoeffAxiomAudit.lean`) | GREEN (JEF-428): split `cast_time_for_bonus` vectors vs real fn — PtOT shares, exact and lossy splits |
| P-COE-10 | leech halving ENT:462-468 | SpellEntry.cpp:603-610 | `hasLeechEffect` + halving in `castTimeForBonus` | `hasLeechEffect_iff`, `castTimeForBonus_leech_halves` (area plus leech quarters to 875) | clean (`CoeffAxiomAudit.lean`) | GREEN (JEF-428): leech `cast_time_for_bonus` vectors vs real fn — halving, area+leech quartering |
| P-COE-11 | 0.95 truncating loop ENT:469-471 | SpellEntry.cpp:613-614 | `applyEffectPenalty`, `effectPenaltyStep` | `effectPenaltyStep_*` (`effectPenaltyStep_le`, `effectPenaltyStep_lt`, `effectPenaltyStep_mono`), `applyEffectPenalty_*` (`applyEffectPenalty_le`, `applyEffectPenalty_anti_step`, `applyEffectPenalty_drains`, `applyEffectPenalty_eq_zero_of_ge`, `applyEffectPenalty_pin`) (10000 to 9025 in two truncating steps), `castTimeForBonus_penalty_pin` | clean (`CoeffAxiomAudit.lean`) | GREEN (JEF-428): penalty-loop `cast_time_for_bonus` vectors vs real fn — truncating 0.95 steps |
| P-COE-12 | default coeff ENT:478-489 | `CalculateDefaultCoefficient` SpellEntry.cpp:619-636 | `defaultCoefficient`, `dotFactor` | `defaultCoefficient_eq`, `defaultCoefficient_direct`, `defaultCoefficient_direct_bounds`, `defaultCoefficient_bounds_of_dotFactor`, `defaultCoefficient_boundary_pins` (instant 3/7, ceiling 2), `defaultCoefficient_dot_pins`, `defaultCoefficient_channeled_pins`, `dotFactor_channeled`, `dotFactor_nonchanneled`, `dotFactor_bounds_nonchanneled`, `ticks_mul_dotFactor_nonchanneled`, `ticks_mul_defaultCoefficient` (per-tick split sums restore the total) | clean (`CoeffAxiomAudit.lean`) | GREEN (JEF-428): 12 `default_coefficient` vectors vs real fn — instant 3/7, ceiling 2, dot/channeled arms |
| P-COE-13 | aura max ticks ENT:366-396 | `GetAuraMaxTicks` SpellEntry.cpp:752-773 | `auraMaxTicks`, `firstPeriodicTicks` (`u16` wrap modeled) | `firstPeriodicTicks_*` (`firstPeriodicTicks_first_wins`, `firstPeriodicTicks_zero_amp_stops`, `firstPeriodicTicks_some_le` u16 bound), `auraMaxTicks_eq`, `auraMaxTicks_of_duration_zero`, `auraMaxTicks_le`, `auraMaxTicks_clamp_pin` (30000 clamp), `auraMaxTicks_neg_one_rust` (Rust signed 0 at `-1`; unnumbered C++ contrast stays at the def) | clean (`CoeffAxiomAudit.lean`) | GREEN (JEF-428): 10 `aura_max_ticks` vectors vs real fn — first-wins, zero-amp, 30000 clamp, -1 zero |
| P-COE-14 | level penalty ENT:539-545 | `CalculateLevelPenalty` SpellCaster.cpp:1528-1534 | `levelPenalty` | `levelPenalty_*` (`levelPenalty_formula`, `levelPenalty_pins`, `levelPenalty_bounds` [23/80, 1], `levelPenalty_eq_one_iff` (1 exactly at 0 and from 20 up), `levelPenalty_mono_from_one`, `levelPenalty_step_pin`) | clean (`CoeffAxiomAudit.lean`) | GREEN (JEF-428): 9 `level_penalty` vectors vs real fn — 0/20+ unity, formula band |
| P-COE-15 | template>=0 wins DMG:61-69 | `SpellBonusWithCoeffs` SpellCaster.cpp:1470-1478 | `AzerothSpec.BonusCombine.spellBonusWithCoeffs` (`lean/AzerothSpec/BonusCombine.lean`) | `spellBonusWithCoeffs_template` in `lean/AzerothSpec/CoeffTheorems.lean` (template ≥ 0 wins, penalty skipped), `_template_boundary_pins` (template 0 wins over the default) | clean (`CoeffAxiomAudit.lean`) | GREEN (JEF-428): template-wins pinned by template `damage_done`/`heal_done` vectors vs real combine (incl. template-0 boundary) |
| P-COE-16 | benefit==0 passthrough DMG:57-59 | SpellCaster.cpp:1465 | `spellBonusWithCoeffs` head | `spellBonusWithCoeffs_benefit_zero` | clean (`CoeffAxiomAudit.lean`) | GREEN (JEF-428): benefit-0 passthrough pinned by zero-benefit combine vectors vs real combines (out == amount) |
| P-COE-17 | x100 spellmod sandwich DMG:71-80 | SpellCaster.cpp:1484-1492 | sandwich in `spellBonusWithCoeffs` over `CoeffCore.moddedValue` (victim-subject Taken quirk kept) | `spellBonusWithCoeffs_sandwich_pins`, `spellModApply_*` (`spellModApply_closed`, `spellModApply_flat`, `spellModApply_pct`, `spellModApply_mono_base`), `moddedValue_*` (`moddedValue_player`, `moddedValue_zero_mods`, `moddedValue_mono`), `excCoe8_fixed_moddedValue_creature` + `excCoe8_fixed_moddedValue_summon` + `excCoe8_fixed_moddedValue_pet_totem` + `excCoe8_fixed_spellBonusWithCoeffs_creature` (EXC-COE-8 closed: pet/totem subjects take owner mods, creature/summon pin base) | clean (`CoeffAxiomAudit.lean`) | GREEN (JEF-428 + JEF-571 fix): 12 `spell_mod_apply` + 17 `apply_spell_mod` + 7 `apply_spell_mod_subject` + combine mod-echo probes vs real fns — flat/pct/mask/charge/ledger arms, owner-resolved gate |
| P-COE-18 | total + benefit*coeff*penalty DMG:81 | SpellCaster.cpp:1494 | `spellBonusWithCoeffs` tail | `spellBonusWithCoeffs_template`/`_default` (both closed forms of `total + benefit*coeff*penalty`), sandwich and boundary pins | clean (`CoeffAxiomAudit.lean`) | GREEN (JEF-428): tail closed form pinned by every combine `out` vs real combines |
| P-COE-19 | Seal of Command ENT:517-523 | SpellEntry.cpp:665-668 | `customCoefficient` paladin arm (1/5 done, 29/100 taken) | `customCoefficient_soc` (1/5 Done, 29/100 Taken at any incoming coefficient), `spellBonusWithCoeffs_soc_pin` | clean (`CoeffAxiomAudit.lean`) | GREEN (JEF-428): SoC `custom_coefficient` vectors vs real fn — 1/5 done, 29/100 taken |
| P-COE-20 | chain mask/multiplier/loop ENT:524-531 | SpellEntry.h:686; cpp:678,692-693 | `customCoefficient` shaman arm, `chainScale` (arm dead at the wired call site, EXC-COE-3) | `chainScale_*` (`chainScale_first`, `chainScale_succ`, `chainScale_le`, `chainScale_zero_mult`), `customCoefficient_chain`, `customCoefficient_chain_slot0_pin` (effect-0 multiplier quirk), `excCoe3_chain_dead_at_caller_pin` (EXC-COE-3 named: the wired caller passes one target) | clean (`CoeffAxiomAudit.lean`) | GREEN (JEF-428): chain `custom_coefficient` vectors vs real fn — mask, multiplier loop, slot-0 quirk, wired single-target shape |
| P-COE-21 | family/class ids ENT:514-515, DMG:157, DEF:532-535 | DBCEnums.h:197,204,205; SpellDefines.h:188-191; SpellClassMask.h:52 | `familyMage/Paladin/Shaman`, `dmgClass*`, `igniteFlagBit` (`CoeffCore`/`BonusCombine`) | `family_pins`, `dmgClass_pins`, `effect_aura_id_pins`, `spellmod_attr_pins` (all dispatch ids and the Ignite bit pinned and distinct) | clean (`CoeffAxiomAudit.lean`) | GREEN (JEF-428): dispatch ids ride in every vector's fixtures; family/dmg/effect-gated vectors pin each arm vs real fns |
| P-COE-22 | gates DMG:136,152,157-159,260,771-792 | SpellDefines.h:925,941,953; SpellCaster.cpp:1194-1197,1298-1299 | `customFixedDamage`, `attrEx3IgnoreCasterModifiers`, `attrEx4IgnoreTaken`, `attrPassive` + gate arms in the four combines | `spellDamageBonusDone_of_fixed`, `spellDamageBonusDone_of_ignores`, `spellDamageBonusDone_ignite`, `spellDamageBonusTaken_of_ex4`, `meleeDamageBonusTaken_gates`, `spellHealingBonusDone_gate_shape`, `moddedValue_ignores`; bit values in `spellmod_attr_pins` | clean (`CoeffAxiomAudit.lean`) | GREEN (JEF-428): fixed/ex3/ex4/ignite gate vectors on all four combines vs real fns |
| P-COE-23 | combines+clamps DMG:236,245,274-288,826,835,904-919 | SpellCaster.cpp:1419,1427,1242,1251; Unit.cpp:5359-5366,5545-5552 | `spellDamageBonusDone`, `spellDamageBonusTaken`, `spellHealingBonusDone`, `spellHealingBonusTaken` (+ override folds, `hunterPetHappinessFactor`, `healingPctFactor`, `healingWayFactor`, `blessingOfLightAdds`) | `nonneg_ite_pos`/`_neg` substrate, `spellDamageBonusDone_nonneg_of_ungated`, `spellDamageBonusDone_pins`, `spellDamageBonusTaken_nonneg_of_ungated`, `spellDamageBonusTaken_ge_half` (dampen clamp keeps ≥ damage/2), `spellDamageBonusTaken_pins`, `meleeDamageBonusTaken_pins`, `spellHealingBonusDone_nonneg`, `spellHealingBonusDone_pins`, `spellHealingBonusTaken_nonneg`, `spellHealingBonusTaken_none_eq`, `spellHealingBonusTaken_none_pin`, `spellHealingBonusTaken_pins`, `overrideDamageTerm_pins`, `overrideDamageAdds_nil_append`, `overrideHealTerm_pins`, `overrideHealAdds_append`, `hunterPetHappinessFactor_*` (`hunterPetHappinessFactor_thresholds`, `hunterPetHappinessFactor_bounds`, `hunterPetHappinessFactor_mono`), `healingPctFactor_pins`, `healingPctFactor_min_only`, `healingWayFactor_pins`, `healingWayFactor_append`, `blessingOfLightAdds_pins`, `blessingOfLightAdds_of_not_paladin` | clean (`CoeffAxiomAudit.lean`) | GREEN (JEF-428 + JEF-442 fix): 233 map vectors (141 combines incl gates, overrides, rank, school/versus/flat arms, dampen, positivity, healing pct/way/blessing + hunter-pet happiness bands) vs real fns; happiness type-4 arm added in JEF-442 |
| P-COE-24 | totem delegation DMG:751-756,140-151,776-786 | SpellCaster.cpp:1189-1191,1304-1307 | `bonusSubject` (bundles are post-delegation; gate-order note at the def) | `bonusSubject_some`, `bonusSubject_none` (owner when supplied, else the caster) | clean (`CoeffAxiomAudit.lean`) | GREEN (JEF-428): totem delegation + ownerless fallback vectors vs real combine (owner-holder flow, no-delegation shape) |
| P-COE-25 | melee Taken DMG:302-376 | Unit.cpp:5837-5909 spell path | `meleeDamageBonusTaken` (weapon-based test, SoC/SoR exception, no dampen clamp) | `meleeDamageBonusTaken_gates`, `meleeDamageBonusTaken_no_clamp_contrast` (flat −300 zeroes here vs 50 on the magic arm — no dampen clamp), `meleeDamageBonusTaken_pins` (weapon-based unscaled 115, scaled 215/2, ranged sums 125), `meleeDamageBonusTaken_nonneg_of_ungated`; EXC-COE-9 mask named at `schoolMask_pins` (P-COE-28) | clean (`CoeffAxiomAudit.lean`) | GREEN (JEF-428): 20 `melee_taken` vectors vs real fn — ex4/SoC gates, weapon-based test, ranged sums, no-clamp contrast |
| P-COE-26 | bonus_coefficient column STM:98 | SpellMgr.cpp:3711-3713 | `bonusCoefficientColumn` (loader shape; field consumed in `SpellEffectLite`) | `bonusCoefficientColumn_eq` (80+i), `loader_column_pins` | clean (`CoeffAxiomAudit.lean`) | NOT-diffed (JEF-428): loader column shape unexercised — vectors install effect rows directly |
| P-COE-27 | is_channeled ENT:884-886 | SpellEntry.h:956; SpellDefines.h:819,823 | `isChanneled`, `channeledMask` | `isChanneled_pins` (either bit alone decides), `isChanneled_eq_bitTest` | clean (`CoeffAxiomAudit.lean`) | GREEN (JEF-428): 7 `is_channeled` vectors vs real fn — either bit alone decides |
| P-COE-28 | school mask DMG:161; ProcEventEntry ENT:1006-1017; loader PEV:24-44 | SpellDefines.h:754; SpellMgr.h:43-53; SpellMgr.cpp:308 | `schoolMask`; `AzerothSpec.ProcChance.ProcEventLite`, `ppmRateColumn`, `customChanceColumn` (`lean/AzerothSpec/ProcChance.lean`) | `schoolMask_pins`, `schoolMask_pos`, `schoolMask_strictMono` (EXC-COE-9 named: the proto mask is the modeled read), `loader_column_pins` (ppmRate 8, customChance 9) | clean (`CoeffAxiomAudit.lean`) | PARTIAL (JEF-428): school masks GREEN — mask flows through every combine/proc-mask vector vs real fns; loader columns NOT-diffed, rows installed directly |
| P-COE-29 | aura chance ladder PRC:1089-1103 | UnitAuraProcHandler.cpp:463-474 | `auraProcChance` (PPM overwrites custom; victim-side never PPM) | `auraProcChance_*` (`auraProcChance_none`, `auraProcChance_some_eq`, `auraProcChance_ppm_overwrites`, `auraProcChance_victim`, `auraProcChance_custom_zero_fallback`, `auraProcChance_ladder_pins`, `auraProcChance_negative_pins`, `auraProcChance_nonneg`) in `lean/AzerothSpec/CoeffTheorems.lean` | clean (`CoeffAxiomAudit.lean`) | GREEN (JEF-428): 37 `proc_ladder` vectors vs real raise — DBC/custom/negative arms, victim exclusion, pre-roll gates |
| P-COE-30 | PPM formula PRC:1101 (speed source PRC:1274-1299) | `GetPPMProcChance` Unit.cpp:5949-5955; `GetAttackTime` Unit.h:421 | `ppmProcChance`; speed enters decoded and de-hasted via `unitBaseAttackTimeMs` (EXC-COE-4/5/6 closed) | `ppmProcChance_*` (`ppmProcChance_formula`, `ppmProcChance_of_nonpos`, `ppmProcChance_nonneg`, `ppmProcChance_pins`, `ppmProcChance_mono_speed` (every rate), `ppmProcChance_strictMono_speed`, `ppmProcChance_mono_ppm`, `ppmProcChance_double_speed`), `unitBaseAttackTimeMs_*` (`unitBaseAttackTimeMs_zero`, `unitBaseAttackTimeMs_decode_pins`, `unitBaseAttackTimeMs_saturation_pins`), `excCoe4_fixed_no_auto_pass` (EXC-COE-4 closed: 2000 ms, 10/3, roll 99 fails), `excCoe5_fixed_dehastes` (EXC-COE-5 closed: 3000.0/1.5x is 2000, 1.0 passthrough, off-hand slot, zero-pct overflow), `excCoe6_fixed_ranged_reads_ranged` (EXC-COE-6 closed: ranged reads its own field at 9999, off-hand keeps 3500, junk-99 keeps main-hand) | clean (`CoeffAxiomAudit.lean`) | GREEN (JEF-428 + JEF-433 fix + JEF-434 fix + JEF-435 fix): PPM `proc_ladder` vectors vs real raise — overwrite, main/off/ranged selection, zero-word zero-chance pins, realistic-word pin (id 352: 20/3), hasted main/off pins (ids 391-394: 20/3 + 10/3 twins at 1.5x), ranged-own-field pin (ids 348/349: speed 9999, 3333/100 twins) |
| P-COE-31 | roll direction PRC:2027-2029,1114-1116 | `roll_chance_f` Util.h:109 | `rollChanceF` (strict-below; roll = chance fails) | `rollChanceF_*` (`rollChanceF_iff`, `rollChanceF_boundary` (roll = chance fails), `rollChanceF_zero`, `rollChanceF_of_gt_100`, `rollChanceF_mono`, `rollChanceF_pins`) | clean (`CoeffAxiomAudit.lean`) | GREEN (JEF-428): strict-below pinned by every ok/rollFailed twin (seed intervals straddle the threshold from both sides) |
| P-COE-32 | Wrath of Cenarius PRC:824-840 | UnitAuraProcHandler.cpp:287-296 | `wrathOfCenariusPreSection`, `WrathGate` (flat DBC chance, no spellmod) | `wrathGateOk_iff`, `wrath_of_wrong_id`, `wrath_gate_fail_fallthrough`, `wrath_verdict_pins`, `wrath_never_failed` (no spell-mod on the arm; flat DBC chance) | clean (`CoeffAxiomAudit.lean`) | GREEN (JEF-428): 11 `proc_wrath` vectors vs real raise — gate-pass roll, spe-independence, fallthrough per conjunct |
| P-COE-33 | Omen of Clarity PRC:843-854 | UnitAuraProcHandler.cpp:306-316 | `omenOfClarityPreSection` (flat 10, spells fail unrolled) | `omen_coverage`, `omen_spell_failed_unrolled` (spell events fail without consuming a roll), `omen_melee_pins` (flat-10 boundary) | clean (`CoeffAxiomAudit.lean`) | GREEN (JEF-428): 6 `proc_omen` vectors vs real raise — spell events fail unrolled, flat-10 roll both sides |
| P-COE-34 | CHANCE_OF_SUCCESS position PRC:1104-1113 | UnitAuraProcHandler.cpp:477-482 | `auraProcRolls` (EXC-COE-8 closed: owner-resolved) | `auraProcRolls_eq`, `auraProcRolls_zero_mods`, `auraProcRolls_sandwich_pins`, `excCoe8_fixed_auraProcRolls_creature` (EXC-COE-8 closed at the roll; creature arm stays a pin) | clean (`CoeffAxiomAudit.lean`) | GREEN (JEF-428): 8 `proc_modded` vectors vs real raise — modded chance, creature/ex3 no-scan twins, sums probed |
| P-COE-35 | routing EFF:1796-1814, AUR:2541-2573, DMG:947-979 | (dispatch shape; C++ call sites per arm) | `directDamageBonus`, `applySnapshotDamageDone`/`applySnapshotHealingDone`, `snapshotRoute`, `periodicTickBonus` | `directDamageBonus_eq`, `directDamageBonus_pin`, `applySnapshotDamageDone_eq`, `applySnapshotHealingDone_eq`, `applySnapshot_pins`, `snapshotRoute_*` (`snapshotRoute_melee`, `snapshotRoute_damage`, `snapshotRoute_heal`, `snapshotRoute_other`, `snapshotRoute_pins`), `periodicTickBonus_melee`, `periodicTickBonus_magic`, `periodicTickBonus_pins` (forced dot drops the weapon-based test: tick 100, not 115) | clean (`CoeffAxiomAudit.lean`) | GREEN (JEF-428): 13 route vectors vs real combine compositions — direct chain, snapshot forcing, tick arm selection |
| P-COE-36 | swim aura id DEF:195 + swim fold `refresh_speed` `spells/aura.rs:3304` | `SPELL_AURA_MOD_INCREASE_SWIM_SPEED` SpellAuraDefines.h:196; routed SpellAuras.cpp:122 `HandleAuraModIncreaseSwimSpeed` :3887-3894 `UpdateSpeed(MOVE_SWIM)` | `auraModIncreaseSwimSpeed` (`lean/AzerothSpec/CoeffCore.lean`) | `auraModIncreaseSwimSpeed_pin` (58 pinned) in `lean/AzerothSpec/CoeffTheorems.lean` | clean (`CoeffAxiomAudit.lean`) | JEF-573 probe-pinned (`probe_573_swim_aura58_multiplies` x1.5 / `probe_573_swim_aura107_ignores` flat vs real `refresh_speed`); id-only, no golden vectors |

Coefficient named exceptions (JEF-425; never silent drift;
each is named at its exact definition): EXC-COE-1 channeled
infinite duration wraps to 7000 in C++ vs 1500 in Rust
(`castTimeForBonus`, contrast `excCoe1CppChanneledBase`;
JEF-430); -2 Seal of Righteousness custom coefficient
absent in Rust (`customCoefficient`, contrast
`excCoe2SealOfRighteousnessCoeff`/`sealOfRighteousnessGate`;
JEF-431); -3 chain scaling dead at the sole wired caller
(`spellBonusWithCoeffs` passes targets 1; JEF-432); -4
CLOSED by the JEF-433 fix (was SEVERE: PPM speed read
the `f32` bit pattern as ms; now decoded via
`unitBaseAttackTimeMs`); -5 CLOSED by the JEF-434 fix
(was: PPM speed not de-hasted, over-firing under
haste; now divided back by the attack-speed pct word
via `unitBaseAttackTimeMs`, with the 2400.0/1.2→1999
`f32` fidelity pin in Rust); -6 CLOSED by the JEF-435 fix
(was: PPM ranged read the main-hand field; now reads
the ranged-field word via `unitBaseAttackTimeMs`,
with unknown attack types keeping main-hand);
-7 `CastItemCombatSpell` has no Rust
runtime — the item and enchant ladders model the C++
math as the fix spec (`itemCombatSpellChance`,
`enchantProcChance`; JEF-436); -8 CLOSED by the JEF-571
fix (was: pet casters/owners miss spell-mods; now
pet/totem subjects resolve to the player owner via
`spell_mod_owner`/`ModSubject`, summons never redirect);
-9 Taken school mask is proto-only in Rust (`CoeffCore.
schoolMask`; JEF-438); -10 paladin-to-shaman switch
fallthrough absent in Rust (`customCoefficient`;
JEF-439).

Unresolved: U-COE-1 data scans [JEF-335 verdict JEF-471: predicates ready (channeled AND duration -1; family 10 AND flags&0x142), owned by filed EXC-COE-1/JEF-430 + EXC-COE-10/JEF-439]; U-COE-2 live-mask trigger [verdict: TRACED — sole writer Spell.cpp:282 wand override + 5 live consumers, zero Rust counterpart; stays under filed EXC-COE-9/JEF-438]; U-COE-3 ranged-PPM trace [verdict: confirmed PIN — end-to-end matches except filed EXC-COE-4/5/6 arms]; U-COE-4 ALWAYS_PROC [verdict: named EXC-COE-11, GM-cheat substrate unmodeled, no production path, no issue]; U-COE-5 mask literals [verdict: confirmed PIN — all six masks match SpellClassMask.h + usage both sides] (named at
`chainFamilyMask`, `blessingOfLightTerm`, and the Healing
Way gate).

Slice JEF-426 (coefficients model) landed the family
model: `CoeffCore.lean` (600 lines: ids/masks, truncating
casts, spell-mod atoms, cast-time/duration sources, bonus
cast-time derivation, default coefficient, ticks, level
penalty), `BonusCombine.lean` (707: custom dispatch,
`spellBonusWithCoeffs`, override folds, the four combines
plus melee Taken, P-COE-35 routing), `ProcChance.lean`
(301: proc-event record, PPM atom with the raw speed
source, roll boundary, aura ladder, Wrath/Omen
pre-sections, EXC-COE-7 item/enchant ladders) — 116 defs
+ 11 structures + 2 inductives, no Mathlib imports.
`lake build` green with zero new warnings; ad-hoc axiom
audit of every new declaration (129 printed): 79 on no
axioms, 39 on [propext, Classical.choice, Quot.sound], 7
on [propext, Quot.sound], 4 on [propext]. 103
hand-computed evaluation probes agree (independent
arithmetic from the Rust/C++ bodies: combined-spell
splits, per-tick DoT shares, dampen-clamp boundaries,
PPM overwrite order, the EXC-COE-4 bit-pattern chance
48218112/25). EXC-COE-1..10 all stay named at their exact
definitions, none closed. Theorems (JEF-427), vector DRT
(JEF-428), and the gate leg (JEF-429) follow.

Slice JEF-427 (coefficient theorems) landed 287 theorems
+ 11 test-bundle definitions in `CoeffTheorems.lean`
(3350 lines, namespace `AzerothSpec.Coeff`) + one
`#print axioms` per theorem in `CoeffAxiomAudit.lean`
(audit set equal to the theorem set both directions, in
source order). Theorems/Axioms cells for P-COE-1..35 are
filled above; DRT cells are unchanged for JEF-428.
Centerpieces: the bonus cast time never exceeds 7000
through every arm (`castTimeForBonus_le_7000`), so the
direct default coefficient lies in `[0, 2]`
(`defaultCoefficient_direct_bounds`, and
`defaultCoefficient_bounds_of_dotFactor` for genuine DoT shares); split
sums are exact at the `Rat` level
(`ptOt_add_complement`) and lose at most one
millisecond under the truncating casts
(`splitShares_sum_bounds`, pinned at both ends by
`castTimeForBonus_split_sum_exact` 1750+1750 and
`castTimeForBonus_split_sum_lossy` 2019+1480), with the per-tick shares
multiplying back to the unsplit product
(`ticks_mul_defaultCoefficient`); instant (1500, hence
3/7) and channeled (duration through the clamp, 3500
arm excluded) boundaries are exact pins, including the
EXC-COE-1 contrast at infinite duration; PPM chance is
monotone in weapon speed at every rate and strict at a
positive rate (`ppmProcChance_mono_speed`,
`ppmProcChance_strictMono_speed`), composed through the raw speed
source and the dealer ladder arm. Zero stub proofs
anywhere, and no statement assumes anything about Rust
or C++ code (model only). Axiom audit (287 printed,
gate wiring rides with JEF-429): 10 on no axioms, 15 on
[propext], 18 on [propext, Quot.sound], 244 on [propext,
Classical.choice, Quot.sound]. `lake build` green (6500
jobs); `lean/ci.sh` untouched — the coeff audit unit and
the two new files' warning pins ride with the gate slice
(JEF-429); vector DRT follows at JEF-428. EXC-COE-1..10
all stay named at their theorems, none closed (contrast
pins at `excCoe1_channeled_infinite_contrast`,
`excCoe2_sor_spell_passthrough`,
`excCoe3_chain_dead_at_caller_pin`,
`excCoe4_bit_pattern_auto_pass`,
`excCoe5_cpp_attack_time`,
`excCoe6_ranged_reads_mainhand`,
`excCoe8_moddedValue_nonplayer` and its combine/roll
forms, `schoolMask_*` for EXC-COE-9,
`excCoe10_paladin_no_chain`). The EXC-COE-7 item and
enchant ladders carry no P-COE row of their own; their
theorems (`excCoe7_item_*`, `excCoe7_enchant_*`) stay
theorems-only pins of the modeled C++ math until
JEF-436 lands a Rust runtime. No new parity candidates.

## Derived stats, armor, resistance mitigation (JEF-333)

Inventory JEF-443 (t192): 27 pins P-DRV-1..27, 32 divergences
EXC-DRV-1..32 incl 2 SEVERE (negatives reach vuln arm
EXC-DRV-3; vuln victim-vs-caster level EXC-DRV-4), 7 unresolved
U-DRV-1..7. Verdict: shared core `DerivedCore` + 3 families
(`PlayerStats`/`CreatureStats`/`Mitigation`); E-operator new
Lean math over CBT-9 table; talents arrive as auras/spellmods.
The inventory's CBT-8 prose flag (pin prose +
`Combat.spellResistChance` doc claimed victimSkillMax for C++
too) adjudicated at bodies by JEF-449: code says caster
(`SpellCaster.cpp:622` on `this` = caster; the `:621` comment
is stale), so the prose now reads caster-effective.
Average mitigation has NO C++ function: Tier-1
truth is the CBT-9 table+roll+chance. DRT = golden vectors
(pure fns, no time), all aura sums/levels/records explicit
extraction inputs. Aura content + lifecycle stay with the AUR
seam; CBT-8/9/10/11/15 formulas reused by reference, never
re-pinned. Rust shorthands: `unit.rs`/`player.rs`/`creature.rs`
= `mangos-entities/src/`, `aura.rs`/`damage.rs` =
`mangos-map/src/spells/`, `entry.rs` = `mangos-spells/src/`,
`ai.rs`/`spells.rs`/`procs.rs`/`inventory.rs` =
`mangos-map/src/` unless noted. Theorems JEF-445 (landed, below), DRT
JEF-446, gate JEF-447.

| ID | Rust | C++ | Lean def | Theorems | Axioms | DRT |
| P-DRV-1 | `apply_percent_mod_float_var` unit.rs:281-289 (-100->-99.99, mul/div) | `ApplyPercentModFloatVar` Util.h:167-172 (EXACT) | `AzerothSpec.DerivedCore.applyPercentModFloatVar` (`lean/AzerothSpec/DerivedCore.lean`) | 15 thms | 15 on [propext, Classical.choice, Quot.sound] | JEF-446 NOT-diffed: pure free fn but JEF-446 scopes vectors to mitigation (P-DRV-22..27); register math covered by theorems |
| P-DRV-2 | `total_stat_value` unit.rs:842-852 (total_pct<=0->0; ((create+item_base+base_value)*base_pct+total_value)*total_pct) | `GetTotalStatValue` Unit.cpp:7990-8004 (EXACT modulo input mapping; EXC-DRV-31) | `totalStatValue` + `StatModGroup`, `handleStatModifier` (`DerivedCore.lean`) | 19 thms | 18 on [propext, Classical.choice, Quot.sound], 1 on [propext, Quot.sound] | JEF-446 NOT-diffed: `Unit` method over live registers + item base; no pure-callable unit this slice |
| P-DRV-3 | stat aura routing aura.rs:423-514 (29 misc -2..4 TotalValue+display; 80 players-only misc -1..4 BasePct no display; 137 misc -1..4 TotalPct+percent display) + scorpid call sites :3864-3928 (trigger) + :3332-3341 (unsting strip) + :4000-4021 (refresh re-fire) + spells.rs:92-103 (family/STR consts) | SpellAuras.cpp:4507-4566/4568-4585/4616-4644 (EXACT; EXC-DRV-27 CLOSED) | `statAuraApplies`, `statAuraKind`, `applyStatAuraToGroup`, `statAuraDisplay`, `scorpidTalentPct`, `scorpidStaminaCut`, `scorpidStingTriggers`, `scorpidUnstingStrips` (`DerivedCore.lean`) | 24 thms | 9 on [propext, Classical.choice, Quot.sound], 11 on [propext], 4 on no axioms | JEF-446 NOT-diffed: aura routing over live holder state; extraction inputs explicit, dispatch by code pin; DRV-27 branch over live Map (talent scan + triggered apply + spell-wide strip), pinned by adopted Rust probe probe_456_scorpid_casts_19486 (RED 0 vs 1 holders, GREEN one 19486 cutting 20) + refresh probe probe_456_scorpid_refresh_resets_19486 (RED 15000 vs 20000, GREEN full reset) + theorems |
| P-DRV-4 | display halves aura.rs:353-364/:367-379; load seed player.rs:1883-1891 | Player.h:1538-1543; Player.cpp:6989-7006 (EXACT) | `applyStatBuffMod`, `applyStatPercentBuffMod` (`DerivedCore.lean`); seed halves in `EquippedBonuses.posStat/negStat` | 8 thms | 8 on [propext, Classical.choice, Quot.sound] | JEF-446 NOT-diffed: display halves over live Player state + item-split seed; halves pinned by theorems |
| P-DRV-5 | `stat()` u32->float unit.rs:802-808 | `GetStat` Unit.h:390 (EXACT) | `statRead` (`DerivedCore.lean`) | 3 thms | 2 on [propext, Classical.choice, Quot.sound], 1 on [propext, Quot.sound] | JEF-446 NOT-diffed: `Unit::stat` method over the live stat word; one-line read, no harness this slice |
| P-DRV-6 | item accumulation player.rs:636-731 (equip/broken/zero skips, types 0/1/3/4/5/6/7, armor, block, 6 resists, class-2 weapon routing) + equip-spell dispatch player.rs:895-923 (desired trigger-1 set), :2019 + :2087-2137 (minimal-holder reconcile at materialize + refresh), aura.rs:764-872 (map post-refresh: validity + form gate + upgrade via the funnels), inventory.rs:1106-1108 (post-refresh call) + set-threshold dispatch player.rs:904-944 (per-set counts), :964-1001 (desired set both arms), :2196 (skills-fed reconcile call), aura.rs:814-819 (skills snapshot into the shared desired set), item_set.rs (ItemSet DBC store nested in ItemPrototypes), main.rs:2142-2180 + :2960 (ItemSet.dbc boot load + install) + enchant dispatch player.rs:950-1007 (7-slot per-row effects), :1126-1153 (desired set enchant arm), :2336-2353 (refresh display delta), :3571-3581 (all-slot parse), unit.rs:973-983 (TOTAL-position composition), item_enchantment.rs (SpellItemEnchantment DBC store nested in ItemPrototypes), main.rs:2183-2230 + :3014 (SpellItemEnchantment.dbc boot load + install) + weapon-row loop player.rs:933-945 (reset/break-zero-max/floor-1), :2574-2577 (rows/school/count to unit), unit.rs:434-443 (rows/school/count stores), :1238-1256 (indexed calc, AP-term zero past row 0), ai.rs:2920-3037 (melee count loop + feral clamp + schools), :3512-3545 (send count + per-row schools) + ammo arm player.rs:820-828 (compat map), :2381-2449 (ammo-DPS recompute + early-out), :2304 (materialize seed) + :2469 (equip hook), unit.rs:451 (ammo store), :1267 (ranged-idx0 term), inventory.rs:1870 + :1944 (set_ammo remove/set refresh) | Player.cpp:6916-6923/:6968-7135; ItemPrototype.h:29-35 (STRUCTURAL; EXC-DRV-16a/16b/16c/16d/17 CLOSED) + :7228-7319 (equip-spell apply/remove/form gate, EXACT modulo desired-set dedup) + Item.cpp:32-137 (set add/remove/count/skill gate/thresholds, EXACT modulo recompute-vs-event skill re-read + cross-set dedup) + Player.cpp:11665-11815 (enchant all-slot/stat/damage arms incl DAMAGE per-hand + TOTEM Rockbiter, EXACT modulo recompute-vs-event display delta; the DRV-18 seam CLOSED by the DRV-18 fix) + :7044-7070 (weapon rows/count/floor, EXACT) + Unit.cpp:1319-1349 (count loop incl feral clamp, EXACT modulo DRV-23 armor gate + unmodeled per-row immunity) + :2420-2458 (indexed roll, EXACT modulo the pre-existing row-0 clamp order; the DRV-18 TOTAL/phys seam CLOSED by the DRV-18 fix) + :4542-4554 (send count/school, EXACT) + :7596-7618 (ammo DPS recompute, EXACT modulo recompute-vs-event refresh + load-gate convergence) + :7620-7651 (compat map, EXACT) + StatSystem.cpp:431-435 (ranged-idx0 ammo term, EXACT; the DRV-18 ammo sub-arm, covered here) | `AzerothSpec.PlayerStats.equippedBonusesOf` + `ItemRow`, `applyItemStat`, `weaponAttackSlot`, `equipSpellsDesired`, `addEquipSpell`, `reconcileEquipSpells`, `stanceVetoes`, `setPieceCount`, `equipSpellsDesiredFull`, `sortSetsById`, `enchantBonusesOf`, `totalStatValueExtra`, `equipSpellsDesiredAll`, `liveDamageRows`, `setWeaponRows`, `attackerStateShape`, `ammoCompatible`, `ammoDpsOf`, `ammoDamageTerm`, `calculateMinMaxDamageAmmo` (`lean/AzerothSpec/PlayerStats.lean`) | 55 thms | 46 on [propext, Classical.choice, Quot.sound], 3 on [propext, Quot.sound], 1 on [propext], 5 on no axioms | JEF-454 NOT-diffed: dispatch over the live prototype table + equip/broken state + live holders; rows + allowed set are extraction inputs; desired-set gates/dedup + reconcile end-state + veto arm pinned by theorems + adopted Rust probes (equip-spell dispatch + real-holder/stat, unequip-remove/restore, form-gate) + set thresholds over the live set table + skill rows (counts + gates + sorted dispatch + cross-arm dedup pinned by theorems + adopted Rust pin leg_454_set_threshold_dispatches: 2pc grant + real upgrade + 1pc drop) + enchants over the live enchant table + row-text ids (gates + TOTAL-position + display split + Kings-additivity + cross-arm dedup pinned by theorems + adopted Rust pin leg_454_enchant_stats_apply: proto+enchant total + pos seed + EQUIP_SPELL stage) + weapon rows over the live prototype damage table (loop break + floor + per-row schools + count + send shape pinned by theorems + adopted Rust probe probe_454_multirow_count_school: count 2 + schools [0, 2] + indexed-calc unit pin) + ammo over the live ammo id + ranged slot + prototype table (compat + avg + idx0 gating pinned by theorems + adopted Rust probe probe_454_ammo_applies: bow+arrow moves ranged + ranged-idx0 unit pin) |
| P-DRV-7 | stat totals write player.rs:1877-1882 truncating i32 | StatSystem.cpp:89-96 (EXACT) | `playerStatField`, `composedStatField` (`PlayerStats.lean`) | 20 thms | 18 on [propext, Classical.choice, Quot.sound], 2 on [propext, Quot.sound] | JEF-446 NOT-diffed: field writes over live Player totals; truncation characterized by theorems |
| P-DRV-8 | player armor apply_stat_bonuses player.rs:2786-2790 (armor_base+enchant+agi*2.0+182 term) as i32 + resist_of_stat_armor :2725 (live intellect x NORMAL-masked 182 hundredths) + 182 apply/remove refresh gate aura.rs:874/:2023/:2168/:3309/:3416/:3477 | StatSystem.cpp:127-146 (EXACT; EXC-DRV-12 CLOSED) | `playerArmorField` + `resistOfStatArmor` (`PlayerStats.lean`) | 7 thms | 7 on [propext, Classical.choice, Quot.sound] | JEF-446 NOT-diffed: armor write over live Player fields; post-write-agility order + 182 term pinned by theorems + adopted Rust probes (intellect-term RED moved-0, GREEN +10 at refresh; apply/remove hook lands+lifts with no manual refresh) |
| P-DRV-9 | read unit_resistance damage.rs:2282-2310 (((field+83)*142%+22+143excl)*101% + TOTAL_PCT<=0->0 floor + 1.9 clamp) + total_aura_pct_guarded :2378 + exclusive_resist_modifier :2406 + player resistances player.rs:2791-2799 holy->0 else trunc + display (dispatch arms aura.rs:591-598 + route :356-358 + halves aura.rs:397-408/:425-433 + zeroing player.rs:2121-2126) | Unit.cpp:8006-8033 (EXACT composition + floor; EXC-DRV-12 CLOSED) + StatSystem.cpp:116-125 (EXACT write; EXC-DRV-3) + SpellAuras.cpp:4372-4418/:4420-4447/:4452-4501 (EXACT slots 143/22/101/83/142) + :4415/:4436/:4469 + Player.cpp:3382-3389 (EXACT display; EXC-DRV-28 CLOSED) | `playerResistanceField` + `applyResistBuffMod`, `resistBuffModsZero` (`DerivedCore.lean`) (EXC-DRV-28 CLOSED) + `composedResistRead`, `resistPctProduct`, `exclusiveResistMax` (`Mitigation.lean`) (EXC-DRV-12 CLOSED) | 19 thms | 15 on [propext, Classical.choice, Quot.sound], 3 on [propext, Quot.sound], 1 on no axioms | JEF-446 NOT-diffed: resistance write over live Player fields + display halves over live aura state; read half diffed under P-DRV-26; halves pinned by targeted Rust tests (probe_drv28 adopted + 7 drv28_* arms: pos/neg land, remove clears, materialize zeroes, pct/exclusive record, refresh preserves, roll independence) + theorems. JEF-455 NOT-diffed: read composition over live holders (golden seam plants identity slots, zero flips); 244-compose + 101-floor + 143-exclusive pinned by adopted Rust probes (slots RED 120-vs-244, floor RED 100-vs-0, exclusive RED 100-vs-150, all GREEN) + theorems |
| P-DRV-10 | maxima player.rs:552-555/:559-561/:1839-1851/:1856-1869 + adjust aura.rs:1323-1468/:1474-1566 (23782 arms, min-1 floors, flat-power blocks, 23783 cast, kill checks) | StatSystem.cpp:148-191 (EXACT; EXC-DRV-24) + Unit.cpp:8232-8238/:8180-8184 (floor+clamp) + SpellAuras.cpp:4770-4791/:4831-4832/:4798-4807 (23782/kill/power; EXC-DRV-26 CLOSED) | `healthBonusFromStamina`, `manaBonusFromIntellect`, `playerMaxHealth`, `playerMaxPower` over `DerivedCore.healthModifierGroups`/`powerModifierGroups` + `preservePercentTrunc`, `lifegivingHeal`, `healthPctKills`, `flatPowerAdjust` (EXC-DRV-26 CLOSED) | 54 thms | 41 on [propext, Classical.choice, Quot.sound], 1 on [propext, Quot.sound], 1 on [propext], 11 on no axioms | JEF-446 NOT-diffed: maxima over live Player/Unit state + aura sums; floor/saturation pinned by theorems. JEF-455 NOT-diffed: adjust arms over live Map state (apply/remove paths + kill + triggered 23783 cast; golden seam is mitigation-only, no adjust DRT); floor + 3 arm defs pinned by theorems + 4 adopted Rust probes (lifegiving RED 100-vs-540, max-1 RED survives, min-1 RED 0-vs-1, dead-power RED 35-vs-5, all GREEN) |
| P-DRV-11 | AP from stats unit.rs:1216-1256 every class arm + druid CAT/BEAR/DIRE/caster + predMult input; unit.rs:409/:537 (mult register) + aura.rs:901-918 (1563 recompute) + :1229 (refresh feed) + :763/:1780/:3046 (has_pred add/remove gate) | StatSystem.cpp:193-306 (EXACT; EXC-DRV-19 CLOSED) | `attackPowerFromStats` (form + predMult inputs) | 12 thms | 12 on [propext, Classical.choice, Quot.sound] | JEF-455 NOT-diffed: `Unit` method over live class/level/stats/form + scanned mult; every class arm pinned by theorems + adopted Rust probes (CAT 284 + ranged-0 leg, no-talent 260 control + caster 180/70 pins, decoy-gated recompute, CAT refresh e2e, apply/remove gate round-trip) |
| P-DRV-12 | AP fields+total aura.rs:334-444; unit.rs:359-372/:1215-1239 | Unit.cpp:7845-7892/:8137-8162; StatSystem.cpp:308-351 (EXACT; EXC-DRV-10/11 CLOSED) | `applyAttackPowerMod`, `ApState`, `apMultField`, `apModFields`, `totalAttackPower` | 25 thms | 21 on [propext, Classical.choice, Quot.sound], 4 on [propext, Quot.sound] | JEF-446 NOT-diffed: AP buckets/fields over live aura + Player state; totals pinned by theorems. JEF-455: all four AP arms + wand gate + spellmod input landed; aura-100 wrong-id pin + priest control in `s9x2_gap_tests` |
| P-DRV-13 | min/max damage unit.rs:1421-1518 (groups + form/disarm/offhand/index arms, compose) | StatSystem.cpp:353-446 (EXACT; EXC-DRV-18 CLOSED) + SpellCaster.cpp:1549-1556 (AP multiplier arm) | `calculateMinMaxDamage` | 14 thms | 14 on [propext, Classical.choice, Quot.sound] | JEF-446 NOT-diffed: `Unit` method over live AP/weapon/group/form/disarm state; group inputs are extraction inputs (aura dispatch + enchant refresh maintain them); identity shape + group compose + form/disarm/offhand/index-1/pct-floor pinned by theorems + adopted Rust probes (flat-aura +50, CAT base+weapon, broken-offhand, disarmed-mainhand) |
| P-DRV-14 | offhand latch player.rs:553 (field) + :1409/:1561-1565 (seed) + :1581-1582 (learn) + :2818 (damage gate A) + ai.rs:4486 (damage gate B) + inventory.rs:833-834 (equip gate C) + talents.rs:173-176 + world_actor.rs:7124-7125 (learn/create seed) | StatSystem.cpp:345-347; SpellEffects.cpp:2549-2553; Player.cpp:9701-9709 equip + :3758-3767 login re-cast (STRUCTURAL; U-DRV-1, EXC-DRV-32 CLOSED) | `playerOffhandGate`, `botOffhandGate`, `dualWieldSeed`, `dualWieldLatchNext`, `dualWieldSpellId` | 6 thms | 2 on [propext], 4 on no axioms | JEF-446 NOT-diffed: spell-knowledge reads over the live learned list / bot spellbook; gates pinned by theorems. JEF-456: all three gates read the sticky latch (set on 674-learn, seeded at materialize from stored rows + defaults); golden seam stays mitigation-only (zero offhand vectors), still NOT-diffed; pinned by adopted Rust probes (inactive-674 agreement, unlearn-keeps-offhand) + defaults-only pin + theorems |
| P-DRV-15 | combat pct cascade player.rs:1827-1914 + tables :735-771 (bases, (lvl1,lvl60) lerp /59, 0.04/pt skill deltas, aura totals, parry/block gates; triggers :1022/:1229/:1994/:2046/:2462) + production (dispatch pct arms aura.rs:470-511 + fit aura.rs:562-595 + recompute aura.rs:605-651 + stored totals unit.rs:372-376 + `produced_pct_totals` player.rs:1796-1804) + spell-crit store (update unit.rs:853-915 + `spell_crit_chance` unit.rs:389 + roll damage.rs:2549-2570 + save character_save.rs:279; EXC-DRV-14 CLOSED, CBT-5 inputs kept) + block reader ai.rs:2661-2726 (latch + live shield/Block/broken gates, then the field) | Player.cpp:5187-5273; StatSystem.cpp:505-631; Unit.cpp:2736-2775 (EXACT arms; EXC-DRV-5 CLOSED, EXC-DRV-6 CLOSED w/ sheath + feral-form residuals, EXC-DRV-13 CLOSED w/ crit-weapon residuals (creature half open), U-DRV-1) | `combatPercentages` + `skillDelta`, `CombatPctAuras`, `pctAuraDelta`, `pctAuraAdd`, `blockChanceRead`, `pctClassBase`, `dodgeRate`, `critRate`, `agiInterp`, `spellCritStoreEntry`, `updateSpellCritStore`, `spellCritSaveRead` (EXC-DRV-13 CLOSED, EXC-DRV-14 CLOSED) | 35 thms | 28 on [propext, Classical.choice, Quot.sound], 7 on [propext, Quot.sound] | JEF-446 NOT-diffed, still no golden vectors: live cascade pinned by targeted Rust tests (probe_drv5 adopted + drv5_level_up/agi_equip/defense_gain/aura_totals) + block reader pinned by targeted Rust tests (probe_drv6 adopted + 6 drv6_* gating arms) + production pinned by targeted Rust tests (probe_drv13 adopted + 7 drv13_* arms: parry/block/crit land, restricted fit + crit split, remove clears, refresh preserves) + spell-crit store pinned by targeted Rust tests (save-bytes leg + raw-int roll leg, both RED-before; 8 store/refresh arms; 52-dispatch apply/remove; combat DRT 51 crit vectors replay through the store, goldens byte-identical) + theorems |
| P-DRV-16 | block value ai.rs:2735-2756 (player (flat+str/20-1)*pct; creature lvl/2+str/20; read fix :2767-2773) + production (dispatch 150 arm aura.rs:516-527 + route :355 + recompute :665-667 + stored total unit.rs:386 + const defines.rs:273; has_pct gate untouched — oracle refreshes nothing for this group) | Player.cpp:5178-5185; Creature.h:229-232 (EXACT; EXC-DRV-15 CLOSED) | `PlayerStats.playerBlockValue`; `CreatureStats.creatureBlockValue` | 10 thms | 10 on [propext, Classical.choice, Quot.sound] | JEF-446 NOT-diffed: Map method over the live unit (player flat + stat reads + pct register); formulas pinned by theorems (pct identity + pct mono + read-fix pin) + targeted Rust tests (probe_drv15 adopted + exact-multiply 29->31 + remove-restores + creature read-fix pin 60/100->35) |
| P-DRV-17 | level-up player.rs:2366-2443 (`give_level`: gains :2382-2407, creates re-base, reported :2433-2440; refill gate :2013-2020; pet sync pets.rs:1257-1275 via xp.rs:254-261) | Player.cpp:3195-3251 (STRUCTURAL; EXC-DRV-30 CLOSED) | `levelUpHealthGain`, `levelUpManaGain`, `reportedManaGain`, `levelUpStatGain`, `levelUpHealthRefill`, `levelUpPowerRefill`, `levelUpPetSyncLevel` | 13 thms | 5 on [propext, Classical.choice, Quot.sound], 1 on [propext, Quot.sound], 3 on [propext], 4 on no axioms | JEF-453 NOT-diffed: level-up over live class-level rows + create values + live pet state (golden seam is mitigation-only; no level-up DRT); gains + alive-gated HP refill + ungated power refill + SUMMON-always/HUNTER-cap sync pinned by theorems + adopted Rust probes (dead-HP, SUMMON sync, powers-refill + hunter-cap controls) |
| P-DRV-18 | refresh topology player.rs:2026-2062, inventory.rs:1077-1093, aura.rs:843-851/:959-981/:2191/:2262 | Unit.cpp:7917-7971; Player.cpp:6916-6965 (STRUCTURAL; EXC-DRV-5 CLOSED, EXC-DRV-14 CLOSED) | `playerRefreshOrder` (topology as data) | 2 thms | 1 on no axioms, 1 on [propext] | JEF-446 NOT-diffed: topology as data, no callable unit; seven-phase order (cascade second, spell-crit third) pinned by code pin + theorems |
| P-DRV-19 | creature create init creature.rs:772-883/:918-962 | Creature.cpp:1669-1735/:542-548 (EXACT non-pet; U-DRV-2/3) | `AzerothSpec.CreatureStats.spawnMaxHealth`/`createHealth`/`spawnMaxMana`/`spawnCurrent`/`weaponRange`/`offhandRange`/`createArmor`/`spawnPowerType` (`lean/AzerothSpec/CreatureStats.lean`) | 27 thms | 21 on [propext, Classical.choice, Quot.sound], 3 on [propext, Quot.sound], 1 on [propext], 2 on no axioms | JEF-446 NOT-diffed: spawn init over live class-level rows + template multipliers; rounding pinned by theorems; JEF-490 holy force, no golden moves (DRT vectors inject field/aura directly, DRT templates default holy 0) |
| P-DRV-20 | creature refresh + pet gate creature.rs:1024-1076 (refresh), :648-663 (pet AP), :678-718 (creature AP stat-delta), :476 (pet mark), :485-515 (pet resist projection), :1013-1019 (armor hunter mult), :1112-1140 (spawn armor projection) | StatSystem.cpp:684-718/:755-764/:766-797/:830-853/:995-1001/:1003-1011/:1014-1042 (EXACT; EXC-DRV-7/8/9 CLOSED; EXC-DRV-25 pet path CLOSED) | `creatureStatField`, `creatureMaxHealth`, `creatureMaxMana`, `creatureArmorField`, `creatureApAfterRefresh`, `clsAttackPowerField`, `petAttackPowerField`, `petResistanceField`, `creatureApStatDelta`, `creatureApDeltaHalves` | 24 thms | 17 on [propext, Classical.choice, Quot.sound], 2 on [propext, Quot.sound], 2 on [propext], 3 on no axioms | JEF-453 NOT-diffed: refresh over live creature bases + aura state + pet gate (golden seam is mitigation-only; no creature DRT); pet AP both arms + fix pins pinned by theorems + adopted Rust probes (strength-formula, entry-416, STR-refresh); pet-holy force + closure + fire/frost passthrough pinned by theorems + adopted Rust probes (pet-holy, other-schools control); EXC-DRV-7 create+agi/hunter-x2 + spawn-refresh agreement pinned by theorems + adopted Rust probes (follows-agility, hunter-doubles); EXC-DRV-9 stat-delta + split pinned by theorems + adopted Rust probes (follows-strength, negative-half, class-byte + class-0 control) |
| P-DRV-21 | creature 30pct rule + pet happiness + disarm ai.rs:4339-4408 (0.7+0.3*now/base over the field-read AP total, then hunter-pet x1.25/x0.75, then BASE-only x0.4 when weaponed + flagged) + aura.rs:1602-1617 (flag recompute) + :1492/:2760 (flag-before-damage order) | StatSystem.cpp:872-947 (MATCH shape; EXC-DRV-21 CLOSED — now feeds `GetTotalAttackPowerValue` incl mult + floor, Unit.cpp:8137-8161; EXC-DRV-20 CLOSED at :904-909) + :1078-1096 (EXC-DRV-29 CLOSED) | `creatureApNow`, `creatureApFactor`, `scaledRange`, `petHappinessMult`, `disarmMult` | 22 thms | 22 on [propext, Classical.choice, Quot.sound] | JEF-453 NOT-diffed: 30% rule + happiness + disarm over live creature AP/range fields + pet state + aura holders (golden seam is mitigation-only; no creature DRT); factor shape + applied AP total + closure/fix pins + 3 happiness arms + threshold edges + disarm cut/clean/control/truth-table pinned by theorems + adopted Rust probes (follows-happiness, CONTENT-baseline, SUMMON-control, disarm-cut + unarmed-control + removal-restores, mult-plant + neg-sum-floor) |
| P-DRV-22 | armor formula entry.rs:734-746 | SpellCaster.cpp:850-874 (MATCH formula; EXC-DRV-1 CLOSED, EXC-DRV-2) | `AzerothSpec.Mitigation.armorReducedDamage` + `armorFraction` (`lean/AzerothSpec/Mitigation.lean`) | 32 thms | 32 on [propext, Classical.choice, Quot.sound] | JEF-446 green + JEF-450 fix: 51 `armor_reduced` vs the real entry fn (45 pre-fix at pen 0, lean outputs byte-identical, zero moves; 6 new pen ids 45-50: probe 5000-2000, exact-zero, floor, positive, zero-floor, cap-wipe; max rel 2.2e-7; 14/14 branches; later map ids shift +6) |
| P-DRV-23 | melee armor site ai.rs:3008-3076 (roll->armor-if-NORMAL(attacker lvl)->dither, per-row gate :3063, school thread :2959-2968) | Unit.cpp:1336-1347 (MATCH order; gate :1341 per-row; EXC-DRV-2 + EXC-DRV-23 CLOSED) | `meleeArmorStep` + `excDrv23CppMeleeArmors` | 5 thms | 4 on [propext, Classical.choice, Quot.sound], 1 on no axioms | JEF-455 NOT-diffed: formula arm = `armorReducedDamage`, diffed via P-DRV-22 vectors; gate+site over live Map (`melee_row_damages`, ai.rs:3008-3076), school gate pinned by adopted Rust probes probe_455_elemental_melee_bypasses_armor (RED fire 422 vs phys 422, GREEN fire bypasses) + probe_455_elemental_pet_still_armors (pet carve-out `Pet.cpp:1292`; RED pet 500 vs fire 500, GREEN pet armors == phys) + theorems. JEF-450 pen arm pinned by adopted probe_450 (RED 52 vs 64-65, GREEN penetrates) + masked-misc/zero/floor pins |
| P-DRV-24 | spell armor site damage.rs:1196-1216 (NORMAL + direct + >0 + no-0x020, caster lvl) | SpellCaster.cpp:951-1010 + :1005 0x020 conjunct; SpellAuras.cpp:5675-5765 armor-free (MATCH; EXC-DRV-22 CLOSED) | `spellArmorApplies`, `spellArmorStep` | 5 thms | 4 on [propext, Classical.choice, Quot.sound], 1 on [propext, Quot.sound] | JEF-455 NOT-diffed: armor arm shared with P-DRV-22 at caster level; gate+site over live Map (ignore arm pinned by adopted Rust probe probe_455_ignore_armor_flag_bypasses: RED flagged 84 vs control 84, GREEN flagged bypasses + theorems) |
| P-DRV-25 | reconstitution procs.rs:2164-2178/:2415-2424 (Execute 26654 arm)/:2658-2666 | UnitAuraProcHandler.cpp:619/628/635/:948 (EXACT shape modulo EXC-DRV-2) | `armorReduced100`, `reconstitutedAmount`, `executeTakesTriggered` | 9 thms | 7 on [propext, Classical.choice, Quot.sound], 1 on [propext, Quot.sound], 1 on no axioms | JEF-446 PARTIAL: divisor/amount arms share `armorReducedDamage` (P-DRV-22); reconstitution sites + Execute gate NOT-diffed (live map + rng, procs.rs inline) |
| P-DRV-26 | chance-table chain spells.rs:547-621 + gate damage.rs:1220-1241 + signed rounding | Unit.cpp:1798-1828/:2536-2605/:1831-1870 (EXACT = CBT-9; EXC-DRV-3/4 closed, EXC-CBT-2 by ref, EXC-CBT-6 closed on the CBT-8 side with DRV extraction still fixing 0; boss-caster remainder named) | `rustResistanceRead`, `rustResistChance` (CBT-8/10 by reference), `partialResistApplies`, `expectedResistFraction` (E-operator, new math), `averageMitigatedDamage` | 46 thms | 43 on [propext, Classical.choice, Quot.sound], 1 on [propext, Quot.sound], 2 on no axioms | JEF-446 green + JEF-448 fix + JEF-449 fix + JEF-450 id shift: 45 `resist_chance` (mirror 2.8e-17; gaps low/equal/high, vuln slope/floor, innate matrix, skill floor, clamp zero/mid/hi; id86/id91 pins preserved; id87-89 flip -1/2 -> -1/6, id90 -3/4 -> -1/3, caster sweep id92-95 -> -1/2 x3 + -3/4 floor-bind; JEF-449 shifted +4, JEF-450 shifts +6 more) + 158 `resist_outcome` (explicit rolls vs real outcome fn + exact buckets, 3-way) + 14 `resist_expectation` + 10 `average_mitigated` (exact sums/products + folded real outcomes; max rel 4.0e-8; 44/44 map branches); CBT-8/9 formula-vs-Rust owned by combat DRT (by ref); gate + `resistedProduct` inline NOT-diffed (damage.rs:1220-1241, live Map) |
| P-DRV-27 | level caps (armor 75%+min1; chance [0,.75], vuln -.75; skill max(.,100); innate creature-only trunc; A=255L+1200, R=5L) | SpellCaster.cpp:603-646/:850-874 (CAP INVENTORY for JEF-445) | `armorCapFraction`, `vulnerabilityFloor`, `skillFloor`, `armorForCap`, `resistForCap` | 11 thms | 8 on [propext, Classical.choice, Quot.sound], 2 on [propext], 1 on no axioms | JEF-446 PARTIAL: armor 75% cap + min-1 pinned via P-DRV-22 cap vectors; vuln floor + skill max pinned via P-DRV-26 vectors; `armorForCap`/`resistForCap`/`skillFloor` inventory data NOT-diffed (no Rust fn; characterized by theorems) |

Derived-stats named exceptions (JEF-443; never silent drift;
each is named at its exact definition): EXC-DRV-1 CLOSED by
the JEF-450 fix (was: pen armor-term absent; now the
penetration input reaches `armorReducedDamage`, added before
the floor at all three sites, proved equal to the kept
contrast `excDrv1CppArmorReducedDamage`); -2 armor float
pipeline vs
C++ u32 trunc (same def, contrast `excDrv2CppArmorReducedU32`);
-3 CLOSED by the JEF-448 fix (was SEVERE: curse-driven
negatives reached the vuln arm; now the patch-1.9 floor zeroes
them at `rustResistanceRead`, contrast
`excDrv3CppClampedResistance`); -4 CLOSED by the JEF-449 fix
(was SEVERE: vuln divisor victim-raw vs caster-effective;
now raw caster level at `rustCasterSkillMax` /
`rustResistChance`, C++ adjudicated caster-effective at bodies;
world-boss caster remainder stays a named gap adjacent to
EXC-CBT-2); -5 CLOSED by the cascade fix (was:
pct fields frozen after materialize; now
`update_combat_percentages` re-runs all five arms —
class base + agility lerp + 0.04/pt skill deltas +
aura totals under the parry/block gates — at
materialize and every stat/skill/equip/aura refresh,
`player.rs:1811-1898`, modeled by
`combatPercentages` + `skillDelta` + `CombatPctAuras`,
ordered second in `playerRefreshOrder`); -6 CLOSED by
the reader fix (was: outcome-table reader hard-0;
now `unit_block_chance` + `offhand_block_shield`,
`ai.rs:2661-2726`, run the `canBlock` latch + live
unbroken `Block`-valued offhand shield gates, then
the field; modeled by `blockChanceRead`; residuals:
C++ sheath gate unsensed, feral-form `OFF_ATTACK`
arm unsensed);
-7 CLOSED by the JEF-453 DRV-7 fix
(was: creature/pet armor agi absent; now refresh +
spawn/pet-init projections write create armor + full
agility at the hunter 2x, `creatureArmorField`);
-8 CLOSED by the DRV-8 fix
(was: pet AP CLS verbatim; now `update_pet_attack_power`
computes 2*str-20 / entry-416 str-10 from the STR word at
init and every refresh under the pet gate,
`petAttackPowerField`); -9 CLOSED by the DRV-9 fix
(was: creature AP stat-delta absent; now
`update_creature_attack_power_mods` reconciles the
current-minus-create class-table delta into the mods
halves on the pet-gate `None` side,
`creatureApStatDelta` + `creatureApDeltaHalves`);
-10 CLOSED by the DRV-10 fix
(was: ranged-AP + AP-PCT auras absent; now 124/166/167
dispatch arms maintain `ranged_attack_power_mods` +
`attack_power_mult` under the wand gate, modeled by
`ApState` + `applyAttackPowerMod` + `apMultField`);
-11 CLOSED by the DRV-11(ii) correction (was:
SPELLMOD_ATTACK_POWER absent; now the collected
flat/pct totals scale the landing amount via
`CoeffCore.spellModApply`, all four arms; residual:
pet/totem-caster mod-owner resolution stays open
under JEF-571); -12 CLOSED by the DRV-12 fix
(was: resist slots 83/142/101 + 182 term unmodeled;
now the 83/142/101/143 slots compose at the
`unit_resistance` read with the guarded PCT products,
the exclusive-max 143 fold, and the TOTAL_PCT floor,
and the 182 intellect term lands in the player armor
write with an apply/remove refresh hook; residuals:
the JEF-517 holy-half + field-refresh-path
architecture + DBC usage stay open there; the C++
`misc == NORMAL` 182 trigger guard collapses to the
sum gate; `f32`-vs-`Rat` sub-ulp boundary
truncations); -13 CLOSED by the
production fix (was: pct aura production unmodeled; now 47/49/51/52
dispatch arms maintain `pct_aura_*`, read via `produced_pct_totals`
at every cascade site; creature half stays open under EXC-CBT-10/11,
crit-weapon residuals named); -14 CLOSED by the
store fix (was: no per-school spell-crit store, save hardcoded
0.0; now `[f32;7]` maintained on stat/level/equip refresh plus
aura-52 add/remove, read by both crit rolls and the Holy save
slot; EXC-CBT-5 stays open — 57/71 inputs unchanged — and the
stat-word read is corrected in-slice as a DRV-14 finding, no
new issue: `unit_stat` + save stat columns + DRT plantings now
read int words via `float(u32)` per `GetStat`); -15 CLOSED by
the DRV-15 fix (was: block PCT absent; now the type-150
dispatch arm maintains `pct_aura_shield_blockvalue`
players-only and `unit_block_value` multiplies
`(100+sum)/100`, single-aura exact; DRV-14-finding
remainder landed in-slice, no new issue: `unit_stat_f32`
now reads int words via `float(u32)` per `GetStat`);
-16a CLOSED by the 16a fix (was: enchant absent;
now 7-slot effects + TOTAL-position dispatch with
display seed/delta through the shared desired set,
`enchantBonusesOf` + `equipSpellsDesiredAll` +
`totalStatValueExtra`);
-16b CLOSED by the 16b fix (was: equip-spell absent;
now trigger-1 dispatch at refresh + map post-refresh
with remove funnel + form gate, `equipSpellsDesired` +
`reconcileEquipSpells`); -16c CLOSED by the
DRV-16c fix (was: ammo absent; now the ammo DPS
re-derives from the ammo id + ranged-slot weapon
through the compat map at every equip refresh +
materialize + set_ammo, and ranged row 0 adds DPS ×
speed, `ammoCompatible` + `ammoDpsOf` +
`ammoDamageTerm` + `calculateMinMaxDamageAmmo`; also
covers the DRV-18 ammo sub-arm — the 16-family is
fully closed);
-16d CLOSED by the 16d fix (was: set absent;
now per-set counts + threshold dispatch through
the 16b reconcile with skill gate, `setPieceCount` +
`equipSpellsDesiredFull`); -17 CLOSED by the
DRV-17 fix (was: weapon row-0-only; now per-slot
rows/school/count via the break-zero-max loop with
floor-1, indexed calc with AP-term zero past row 0,
melee count loop with feral clamp, and count/school
send, `liveDamageRows` + `setWeaponRows` +
`attackerStateShape`; the DRV-23 armor-gate seam
CLOSED by the DRV-23 fix, the DRV-18 TOTAL/phys
zeroing seam CLOSED by the DRV-18 fix);
-18 CLOSED by the DRV-18 fix (was: damage groups
identity-only; now live per-hand/physical groups with
generic + weapon-fit 13/79 arms, 122 offhand arm,
enchant DAMAGE/TOTEM, feral override, disarm fists,
offhand gate, and past-row-0 zeroing land in
`calculateMinMaxDamage`, pinned by the group theorems
+ adopted Rust probes; the ammo sub-arm stays covered
by the 16c fix, not reduplicated); -19 CLOSED by
the DRV-19 fix (was: druid forms absent; now the
feral ranged-0 arm, the CAT/BEAR/DIREBEAR melee arms,
and the Predatory Strikes mult input land in
`attackPowerFromStats`, fed by the map-layer 1563
recompute, pinned by the druid arm theorems + form
pins + the adopted Rust probes); -20 CLOSED by
the DRV-20 fix (was: disarm x0.4 absent; now the BASE
range takes the factor times `disarmMult`, x2/5 iff
weaponed + flagged, offhand/ranged uncut);
-21 CLOSED by the DRV-21 fix
(was: 30pct omitted AP mult; now the creature arm feeds
the field-read `total_attack_power` incl mult + floor,
proved equal to the kept contrast `excDrv21CppApNow`);
-22 CLOSED by the DRV-22 fix
(was: IGNORE_ARMOR absent; now the 0x020 conjunct gates
`spellArmorApplies` via the `ignoreArmor` extraction input,
pinned by `spellArmorStep_ignoreArmor_pin` + the adopted
Rust probe); -23 CLOSED by the DRV-23 fix
(was: elemental melee armored; now the per-row NORMAL
gate skips armor on elemental rows via the
`schoolIsNormal` extraction input through the kept
`excDrv23CppMeleeArmors` contrast, pinned by the
bypass pin + the adopted Rust probe); -24 max-power
saturate vs wrap (`playerMaxPower`); -25 CLOSED by
the JEF-490 fix
(was: creature holy not forced 0; now the spawn
projection forces holy to `0` at `creatureResistanceField`,
proved equal to the C++ contrast
`excDrv25CppResistanceField`; pet-path residual closed by the
JEF-453 DRV-25pet fix — `init_pet_stats_for_level` forces
holy to `0` at `petResistanceField`, proved equal to the
same contrast); -26 CLOSED by the DRV-26 fix
(was: increase-HP/power specials unmodeled; now the 23782
Lifegiving Gem arm with the 15% heal, the aura-133 kill-at-1,
the SetHealthPercent min-1 floor, and the unconditional
flat-power adjust on apply/remove, pinned by the floor/arm
pins + 4 adopted Rust probes); -27 CLOSED by the DRV-27 fix
(was: Scorpid branch deferred; now the sting-family
strength leg triggers 19486 with the ranked
2388/2389/2390 -> 10/20/30 cut at the apply call site
and unsting strips 19486 spell-wide, pinned by the
trigger/strip pins + the adopted Rust probe); -28
CLOSED by the DRV-28 fix
(was: resist display stores unwritten; now the 22/101/143
dispatch arms write the pos/neg halves per the oracle sign
rule and materialize zeroes them, roll path untouched);
-29 CLOSED by the JEF-453 DRV-29 fix
(was: pet happiness melee absent; now hunter-pet melee
ranges scale x5/4 HAPPY / x3/4 UNHAPPY at
`petHappinessMult`, CONTENT x1, SUMMON untouched);
-30 CLOSED by the JEF-453 DRV-30 fix
(was: level-up refill/sync absent; now the HP refill
is alive-gated and pet levels sync SUMMON-always /
HUNTER-cap); -31 base_value register dead
(`totalStatValue`); -32 CLOSED by the DRV-32 fix
(was: dual-wield 674 sources disagree; now the sticky
latch feeds all three gates, seeded from stored rows +
defaults, proved agreeing).

Unresolved: U-DRV-1 spell IDs 3127/674 [JEF-335 verdict JEF-471: stays open as data check (no DBC/DB in tree; stickiness census + materialize-once proven); mechanism sides owned by EXC-DRV-5/JEF-479 + EXC-DRV-32]; U-DRV-2 pet create oracle [verdict: refinement RESOLVED by the DRV-8 fix — Rust computes the C++ post-update value (2*str-20/entry-416) directly at init and refresh; closed with EXC-DRV-8]; U-DRV-3 power-type [verdict: SPLIT — non-pet 3-arm PIN; non-mana-pet ENERGY/RAGE gap filed JEF-489]; U-DRV-4 holy_res scan [verdict: WITNESS + filed JEF-490 — entry 35013 holy_res=-100 bites EXC-DRV-25 live, no data machine needed]; U-DRV-5 skill-value bodies CBT-owned
(extraction inputs) [JEF-335 verdict: owned elsewhere, CBT seam]; U-DRV-6 mana regen out of scope [JEF-335 verdict: retired-superseded, JEF-334 regen seam landed]; U-DRV-7
melee-spell crit-bonus amounts left to damage-bonus seam [JEF-335 verdict: owned elsewhere, forward to damage-bonus seam].

Slice JEF-444 (derived-stats model) landed the family model:
`DerivedCore.lean` (390 lines: trunc/clamp atoms, percent
register, 4-register group + total formula, stat-aura routing +
display halves, modifier sums, percent preserve),
`PlayerStats.lean` (798: item accumulation, field writes,
maxima, AP/damage, offhand gates, percentages, block, level-up
gains, refresh order), `CreatureStats.lean` (301: spawn create,
refresh over spawn bases, 30% rule, creature block),
`Mitigation.lean` (367: armor formula + sites + reconstitution,
CBT-8/10 by-reference wrappers, partial-resist gate,
E-operator, cap inventory) — 144 defs + 9 structures + 3
inductives, no Mathlib imports (Mitigation imports
`AzerothSpec.Combat` for CBT-8/9/10 by reference). `lake build`
green (6510 jobs, zero warnings from the new files); ad-hoc
axiom audit of every new declaration (156 printed): 66 on no
axioms, 70 on [propext, Classical.choice, Quot.sound], 20 on
[propext, Quot.sound]; zero forbidden axioms. 78 hand-computed
evaluation probes agree (Rust unit-test composition values
48/58/62.8/12, warrior AP 360, armor cap 16500->25, E-operator
11/16 at chance 3/4 and 3/40 on the DoT arm by independent
bucket counting, EXC-DRV-3 amplification -1/4 vs C++ clamp 0).
EXC-DRV-1..32 all stay named at their exact definitions, none
smoothed or closed. Vector DRT (JEF-446) and the gate leg
with warning pins + audit unit (JEF-447) follow;
`lean/ci.sh` untouched.

Slice JEF-445 (derived-stats theorems) landed 368 theorems
in `lean/AzerothSpec/DerivedTheorems.lean` (4200 lines;
Mathlib proofs importing CombatTheorems so CBT-8/9/10 results
are reused by reference, never re-proven) with the
matching-per-theorem `#print axioms` audit in
`lean/AzerothSpec/DerivedAxiomAudit.lean` (383 lines), both
wired into lean/AzerothSpec.lean. Centerpieces: percent
apply/remove exact inverses (`applyPercentModFloatVar_undo`;
the -100->-99.99 rewrite is what keeps the remove division
defined, `percentDenominator_ne_zero`); 4-register modifier
order pinned register by register with the swap-changes-
value witness 62 vs 60 (`totalStatValue_order_matters`);
rounding characterized at every truncation point (stat/
armor/resistance field writes within <1 of their exact
rational values on the toward-zero side, armor reads the
post-write truncated agility `playerArmorField_after_stat_write_pin`
120 vs 121, maxima truncate only after percent scaling,
spawn rounding within 1/2); bounds/caps everywhere (health
maxima >= 1, mana saturation to 0, i16 saturation monotone,
armor fraction in [0,3/4) raw and [0,3/4] clamped, reduced
damage in [max(d/4,1)..max(d,1)] envelope); cap-inventory
pins `armorFraction_eq_cap_iff` (cap iff armor >=
255L+1200, raw curve hits 3/4 exactly at tmp=3) and
`rustResistChance_at_resistForCap` (5L resistance - 300
at 60 - gives exactly 3/4 through CBT-8); E-operator
exact values (11/16 at cap direct, 3/40 DoT at coefficient
5/6 between table rows 2-3, -11/16 at the vulnerability
floor by proven sign symmetry `partialResistOutcome_neg`;
E in [-3/4,3/4] and sign-preserving; monotonicity in
the chance is FALSE - row-28 bucket-sum dip pinned by
`partialResistOutcome_not_mono_pin`, roll 99 resists a
quarter at chance 7/10 but nothing at 3/4). Both SEVERE
divergences closed as fix pins: EXC-DRV-3
`excDrv3_amplify_pin` (JEF-448: curse shape reads 0
through the patch-1.9 floor; clamp non-negativity proven
on the unapplied contrast), EXC-DRV-4
`excDrv4_victim_irrelevant` (JEF-449: negative arm
provably independent of victim level; caster-divisor pins
-1/2 vs -1/6). EXC-DRV-25 closes alongside them:
`excDrv25_closure` (JEF-490: model equals the C++
contrast on every school; witness pin -100 -> 0,
off-holy passthrough kept) + `excDrv25_pet_closure`
(JEF-453: pet re-init equals the same contrast; -100
-> 0, fire/frost passthrough). EXC-DRV-1..32 each named
at their theorem(s),
the two still-divergent unapplied C++ contrasts
(`excDrv1*`, `excDrv2*`) given direction
theorems + numeric divergence pins, and the four kept
contrasts (`excDrv3*`, `excDrv21*`, `excDrv23*`,
`excDrv25*`) carried as closure pins by the
448/490/453/DRV-23 fixes; no new exception opened.
Tally check: 522 theorems ==
522 audit prints (both directions, same source order)
== audited theorems; 427 on [propext, Classical.choice,
Quot.sound], 31 on [propext, Quot.sound], 24 on [propext],
40 axiom-free; no `sorryAx`, nothing outside the
allowlist; per-pin allocations in the table sum to 522
exactly (shared substrate allocated by primary consumer:
floor/trunc-integer -> P-DRV-7, trunc-nat -> P-DRV-10,
round -> P-DRV-19, clamp + armor-curve helpers ->
P-DRV-22; fold lemmas -> P-DRV-26). The 16d
re-elaboration corrects a pre-existing P-DRV-20 bucket
skew (`excDrv25_pet_holy_pin` elaborates triple, not
pair): old true split 366/29/23/18, plus the 16d delta
(+6 triple, +2 axiom-free). The DRV-17 delta (+5
triple) re-elaborates `equippedBonusesDefault_fields`
from triple to pair on its extended rfl tuple, net +4
triple +1 pair. The DRV-16c delta (+5 triple) touches
no existing proof, net +5 triple. The DRV-22 delta (+1
triple) re-elaborates the 4 P-DRV-24 theorems on the
extended gate (buckets unchanged: 3 triple + 1 pair)
and adds the ignore-armor pin, net +1 triple. The
DRV-10/11 delta (+9 triple) extends the AP model to
all four arms with the spellmod input (2 theorems
re-signed, buckets unchanged), net +9 triple. The
DRV-19 delta (+3 triple) re-elaborates the 9
P-DRV-11 theorems plus the P-DRV-20 call-site theorem
on the extended table (buckets unchanged: all
triple), replaces the druid arm with 3 form arms,
and adds the form pins, net +3 triple. The DRV-18
delta (+7 triple) extends the damage model to live
groups + form/disarm/offhand/index arms (6 P-DRV-13
theorems re-signed at identity, buckets unchanged:
all triple; the Ammo probe re-signed, bucket
unchanged) and adds phys-additivity, group-compose,
form, disarm, offhand, index-1, and pct-floor pins,
net +7 triple. The DRV-23 delta (+2 triple)
re-elaborates the melee site on the school-gated step
(the `meleeArmorStep_eq` triple splits into
`of_applies`/`of_not`, both triple through the
armor-formula unfold; the kept contrast stays
axiom-free; the site pin re-signed, bucket unchanged)
and adds the bypass pin, net +2 triple. The DRV-27
delta (+2 triple, +2 propext, +4 axiom-free) adds the
scorpid trigger/strip model beside the unchanged
routing gate (no existing proof touched: the `decide`
pins evaluate the new defs directly, and the shared
`drv_eval` macro is untouched — its unfold list sits
at the parse recursion cliff), net +8. The DRV-32
delta (-1 propext, +3 axiom-free) collapses the
offhand gate model to the sticky latch (the disagree
pins replaced by the agreement pin; no existing proof
touched: the iff pair and the no-weapon pin re-signed
at identical statements, buckets unchanged), net +2. The
DRV-26 delta (+1 triple, +1 pair, +11 axiom-free)
replaces the 5 preserve theorems (all triple by base
capture) with 6 floored preserve theorems (pin flip,
Nat full, side-conditioned le, split zero_max; all
triple) and adds 12 arm pins (lifegiving 2 free + 1
pair, kill 4 free, power 5 free), net +13. The DRV-12
delta (+10 triple, +1 axiom-free) re-signs the 3
P-DRV-8 armor theorems on the extended field
(buckets unchanged: all triple) and adds 4 armor/182
pins (all triple) + 7 read-composition pins (6
triple, 1 axiom-free), net +11; the shared `drv_eval`
macro is untouched (a +4-name growth attempt hit the
parse recursion cliff the DRV-27 slice named, so the
new pins unfold-then-evaluate instead). The JEF-450
delta (+1 triple) re-signs the 7 P-DRV-22 formula
theorems plus the 5 EXC-DRV-1/2 contrast theorems and
the 13 P-DRV-23/24/25 site theorems on the penetration
input (buckets unchanged; the `excDrv1_cpp_ge_rust`
direction re-signed as `excDrv1_pen_ge_zero`, still
triple) and adds the `excDrv1_closure` equality (triple),
net +1. Zero
sorry/admit/native_decide/axiom declarations; `lake build`
green, 6514 jobs (6510 base + 4). New-file warning
inventory for the JEF-447 pin: DerivedTheorems carries
only 1 module-system import line and 1 file-head doc
comment (the 32 `show` readability lints its first build
produced were converted in source to `change`, the
linter-suggested form, statements untouched),
DerivedAxiomAudit 1 file-head doc comment; no long-line,
unused-variable, deprecation, or other lint from either
file. Model files, `lean/ci.sh`, and all Rust files
untouched; no Rust DRT to regenerate (JEF-446 builds it);
no rustc/test run owed. Remaining for the seam: vector
DRT (JEF-446) and the ci.sh hygiene leg with warning
pins + audit count unit (JEF-447).

## Regeneration and resource ticks (JEF-334)

Inventory JEF-458 (t198): 25 player pins P-REG-1..25 +
6 creature pins C-REG-1..6, 11 divergences EXC-REG-1..11
(1 SEVERE food-dead; 6/7/8 creature cadence/combat-mana/
controlled; 2 channeled five-second hold; 3 polymorph
overlap; 4 negative-power truncation; 5 anger-management
rage; 9 creature flags/totem/evade; 10 gate conf; 11
negative-rate clamp), 4 unresolved U-REG-1..4. Verdict:
ONE model `Regen.lean` (single tick loop; sections
SpiritTables/ManaUpdate/HealthApply/PowerApply/Gates/
TickSteps/CreatureStub), reuse `Timer.tickInt`/
`firedInt`/`tickNat`/`readyNat`/`truncToNat`/`diffScope`
plus new atoms `rearmRegen`/`fiveSecClear`/
`creatureRearm`; intellect drops out (no in-scope Rust
body reads it). DRT is MIXED: traces for P-REG-1/2/3,
the P-REG-7 flip, P-REG-19/20, and C-REG-1; vectors for
the rest (JEF-461 emits both). Rust shorthands:
`regen.rs`/`ai.rs`/`map.rs` = `mangos-map/src/`,
`unit.rs`/`player.rs`/`aura.rs` (entities) =
`mangos-entities/src/`, `cast.rs`/`aura.rs` (spells) =
`mangos-map/src/spells/`, `defines.rs` =
`mangos-spells/src/` unless noted. Theorems JEF-460,
DRT JEF-461, gate JEF-462.

| ID | Rust | C++ | Lean def | Theorems | Axioms | DRT |
| P-REG-1 | tick order regen.rs:161-179 (last-mana :167 first, alive :168-171, countdown :172-176, rearm :177-178) MATCH | Player.cpp:1116 `Unit::Update` first (Unit.cpp:229-248) then :1236-1245 | `AzerothSpec.Regen.playerRegenStep` (`lean/AzerothSpec/Regen.lean`) | `playerRegenStep_fiveSec_first` (countdown-first in every arm), `playerRegenStep_fired_state`/`not_fired`/`dead` step equations, `playerRegenStep_dead_pins` in `lean/AzerothSpec/RegenTheorems.lean` | clean (`RegenAxiomAudit.lean`) | JEF-461 green (traces: countdown-first incl. dead-arm advance + revive, `regen_step` full-state diffs) |
| P-REG-2 | gate i32 saturating_sub/fire<=0/+=2000 regen.rs:172-178 MATCH | int32 -=diff/>0 return/+=2000 Player.cpp:1238,2312-2313,2326 | `regenFired`, `rearmRegen` over `Timer.tickInt`/`Timer.firedInt` (`Regen.lean`) | `regenFired_iff`/`regenFired_tickInt_iff` (fire iff diff reaches timer; Timer core by reference), `regen_tick_boundary_pair`, `rearmRegen_phase`/`bounds_of_moderate`/`still_fired_of_deep`, periodicRearm contrast + moderate agreement, `playerRegenStep_boundary_pred`/`at`, deep-overshoot refire pin (`RegenTheorems.lean`) | clean (`RegenAxiomAudit.lean`) | JEF-461 green (traces: 1999-hold / exact-zero fire, deep-overshoot refire from -500 with phase kept) |
| P-REG-3 | dead arm timer=0 no regen regen.rs:168-171 MATCH | Player.cpp:1242-1245 | `playerRegenStep` dead arm | `playerRegenStep_dead` + `playerRegenStep_dead_pins` (timer zeroed, pools untouched, countdown still advances 5000 to 4900) (`RegenTheorems.lean`) | clean (`RegenAxiomAudit.lean`) | JEF-461 green (traces: dead arm zeroes timer, pools untouched, countdown still advances) |
| P-REG-4 | RegenerateAll routing regen.rs:184-203 MATCH-exact | Player.cpp:2310-2327 | `regenerateAll`, `healthGate`, `rageGate` | `healthGate_iff`/`rageGate_iff` + pins, `regenerateAll_health_gate_false`/`rage_gate_false`, `regenerateAll_mana`/`energy` (always run), `regenerateAll_health_bounds`, `playerRegenStep_combat_pins` (`RegenTheorems.lean`) | clean (`RegenAxiomAudit.lean`) | JEF-461 green (`regen_all` vectors: combat x during x bonus x poly matrix + interrupt rage gate, live gate-input wiring) |
| P-REG-5 | rage -20*loss floor 0 regen.rs:239,268-272 MATCH | Player.cpp:2351-2356,2385-2391 | `powerBaseAdd`, `applyPowerRegen` via `regeneratePower` | `powerBaseAdd_rage`, `applyPowerRegen_rage` (zero floor), `regeneratePower_rage_default_pin` (100 to 80), `regeneratePower_rage_pct_pin` (50 to 10) (`RegenTheorems.lean`) | clean (`RegenAxiomAudit.lean`) | JEF-461 green (`power_step` rage vectors: default decay, exact floor 20 to 0 / 21 to 1, misc-routed pct, half + negative loss rates) |
| P-REG-6 | energy +20*rate clamp max regen.rs:240,263-267 MATCH | Player.cpp:2357-2362,2379-2384 | `powerBaseAdd`, `applyPowerRegen` via `regeneratePower` | `powerBaseAdd_energy`, `applyPowerRegen_gain` cap, `regeneratePower_energy_pins` (+20, capped at max) (`RegenTheorems.lean`) | clean (`RegenAxiomAudit.lean`) | JEF-461 green (`power_step` energy vectors: +20, cap at max, 2.5 rate, misc-routed pct) |
| P-REG-7 | mana 5s branch interrupt-vs-full x rate x 2 regen.rs:232-236 MATCH | Player.cpp:2340-2348 | `manaTickAdd` | `manaTickAdd_full`/`interrupt`; general flip `playerRegenStep_mana_full_of_cleared` (the clearing diff already pays full) vs `playerRegenStep_mana_interrupt_of_armed`; pins `fiveSecond_first_full_rate_at_expiry_pin` (timer 100 diff 100 pays 37) vs `fiveSecond_interrupt_one_ms_before_pin` (timer 101 pays 18) (`RegenTheorems.lean`) | clean (`RegenAxiomAudit.lean`) | JEF-461 green (traces: 100-expiry pays full 37 vs 101-hold pays interrupt 18 + interrupt-zero chain; `power_step` mana vectors both arms) |
| P-REG-8 | mana update live regen.rs:215-230 MATCH (live-vs-cached verified equivalent) | StatSystem.cpp:633-652 (writers UpdateStats:74/UpdateAllStats:108, SpellAuras:4707,4720,4874) | `manaRegenPair`, `manaRegenInterruptPct` | `manaRegenPair_fst`/`snd` (order: percent product, MP5 fifths, capped interrupt percent), `manaRegenInterruptPct_eq_min` (top-only cap, negatives pass through), `manaRegenPair_no_effects` (interrupt defaults to 0), `manaRegenPair_snd_eq_fst_of_pct_full`, `manaRegenPair_snd_le_fst`, pair pins 306/5 vs 96/5 (`RegenTheorems.lean`) | clean (`RegenAxiomAudit.lean`) | JEF-461 green (`mana_pair` vectors vs validated f64 mirror on LIVE f32 base/mult; cap 150 to 100 + negative pct passthrough; pool effect via `power_step` mana) |
| P-REG-9 | non-mana pct fold regen.rs:246-255 MATCH | Player.cpp:2371-2377 | `nonManaPctFold` | `nonManaPctFold_mana` (mana skips), `nonManaPctFold_eq_mul`, misc-routing pins (rage misc doubles rage only) (`RegenTheorems.lean`) | clean (`RegenAxiomAudit.lean`) | JEF-461 green (`power_step` vectors: mana skips fold, rage/energy/focus misc routing incl. mismatch arms) |
| P-REG-10 | power clamp regen.rs:261-273 MATCH-except-EXC-REG-4 | Player.cpp:2379-2392 | `applyPowerRegen` (EXC-REG-4 at the def) | `applyPowerRegen_gain`/`rage`, cap/floor/non-positive no-op bounds, sub-one truncation no-op; EXC-REG-4 agreement on non-negative amounts + negative contrast pins (gain: cur vs max; rage: cur vs 0), named not closed (`RegenTheorems.lean`) | clean (`RegenAxiomAudit.lean`) | JEF-461 green (`power_step` vectors: caps, rage floor, negative adds saturate to no-op EXC-REG-4) |
| P-REG-11 | HP spirit table unit.rs:966-980 MATCH branch-for-branch | Unit.cpp:6403-6442 (class ids SharedDefines.h:82-92; unsigned read Unit.h:390/unit.rs:803-808) | `regenHpPerSpirit` | per-class branch equations `regenHpPerSpirit_*`, `regenHpPerSpirit_nonneg` (floor at 0), `regenHpPerSpirit_mono_spirit`, warrior zero-crossing 17/18, spirit-100 table pins (`RegenTheorems.lean`) | clean (`RegenAxiomAudit.lean`) | JEF-461 green (`spirit_hp` vectors: 9 classes x {0,100}, floor crossings 17/18 15/16 12/13, unknown-class zeros, 2e-6) |
| P-REG-12 | MP table incl /2 unit.rs:985-994 MATCH | Unit.cpp:6444-6479 | `regenMpPerSpirit` | `regenMpPerSpirit_*` branch equations incl the halving (`regenMpPerSpirit_priest_halved`), non-negative and monotone on reachable spirit, table + zero-spirit pins (`RegenTheorems.lean`) | clean (`RegenAxiomAudit.lean`) | JEF-461 green (`spirit_mp` vectors: 9 classes x {0,100} incl. halving, warrior/rogue zeros, unknown zeros, 2e-6) |
| P-REG-13 | poly max/10 else spiritXrate regen.rs:289-294 MATCH | Player.cpp:2407-2413 | `polyHealthAdd`, `healthAddValue` | `polyHealthAdd_*` (tenth, bounds, mono), `healthAddValue_poly` arm (bonus added, sitting/food excluded) (`RegenTheorems.lean`) | clean (`RegenAxiomAudit.lean`) | JEF-461 green (`health_step` poly vectors: max/10, sitting/food excluded + bonus added; `poly-tick` trace in situ) |
| P-REG-14 | pct OOC / during-combat scale regen.rs:295-307 MATCH | Player.cpp:2414-2421 | `healthPctFold`, `duringCombatScale` | `healthPctFold_eq_mul`/`cons_step`/`append`, `duringCombatScale_*` (amount sum not per-aura product, two +50 scale by 100/100), exclusive arm equations in `healthAddValue_ooc`/`combat_during` (`RegenTheorems.lean`) | clean (`RegenAxiomAudit.lean`) | JEF-461 green (`health_step` vectors: OOC pct fold, during-combat sum-scale 100/100, exclusive arms via `regen_all`) |
| P-REG-15 | sitting x1.5 regen.rs:309-311, is_standing_up 0\|7 unit.rs:918-920 MATCH | Player.cpp:2423-2424, Unit.cpp:9351-9355 (STAND=0 DEAD=7 UnitDefines.h:102-109) | `isStandingUp`, `sittingScale` | `isStandingUp_iff` (exactly 0 and 7) + pins, `sittingScale_*`, sitting-scales-spirit-only pin (gain 15/2; food and bonus unscaled) (`RegenTheorems.lean`) | clean (`RegenAxiomAudit.lean`) | JEF-461 green (`health_step` vectors: sit 1.5x on spirit only (45.9 pin), stand-7 counts standing) |
| P-REG-16 | food guarded sum regen.rs:324-334 MATCH (guard totality-only, EXC-REG-1 closed) | Player.cpp:2427-2432 + SpellAuras.cpp:4682-4683 | `foodAdd` (EXC-REG-1 closed at the def) | `foodAdd_*` shift/cons/append laws + period-scaling pins (amount times 2000/period); EXC-REG-1 closed: fresh-food 40 equality pin + agreement closure, totality-guard pin on degenerate 0 (`RegenTheorems.lean`) | clean (`RegenAxiomAudit.lean`) | JEF-461 green (`health_step` vectors: period scaling 2000/4000) + JEF-463 fix (id146 fresh-food per0->per5000: total 82/5->282/5, hp 16->56, carry 2/5; exc-reg-1 coverage retargeted to contributing food) |
| P-REG-17 | in-combat bonus rateX2X(sum/5) regen.rs:328-330 MATCH | Player.cpp:2435-2437 | `healthInCombatBonus` | `healthInCombatBonus_eq` + pin (rate times 2 times total/5, added on every arm incl polymorph) (`RegenTheorems.lean`) | clean (`RegenAxiomAudit.lean`) | JEF-461 green (`health_step`/`regen_all` vectors: bonus on poly + combat arms (104 / 504 pins)) |
| P-REG-18 | carry+neg-clamp+apply regen.rs:332-352 MATCH incl carry-before-clamp | Player.cpp:2439-2446 + Unit.cpp:6341-6370 ModifyHealth | `applyHealthRegen`, `regenerateHealthStep` | `applyHealthRegen_*` (carry always in (-1,1), joined before the clamp so negative totals still rewrite it, whole-only heal, cap, never damages), `regenerateHealthStep_full` early return + composed bounds (`RegenTheorems.lean`) | clean (`RegenAxiomAudit.lean`) | JEF-461 green (`health_step` vectors: full-health early return w/ untouched carry, cap w/ carry update, carry-before-clamp negatives; carry tol scales by tick total) |
| P-REG-19 | 5s countdown unit.rs:950-960 MATCH-except-EXC-REG-2 | Unit.cpp:229-248 | `fiveSecClear` over `Timer.tickNat` (EXC-REG-2 at the def) | `fiveSecClear_*` (diff t-1 leaves 1, diff t clears, sub-expiry steps compose), `underLastManaUse_fiveSecClear_iff` (armed after the step iff diff < timer); EXC-REG-2 channeled hold contrast + below-expiry agreement, named not closed (`RegenTheorems.lean`) | clean (`RegenAxiomAudit.lean`) | JEF-461 green (traces: 5000-chains to clear, over-expiry clear EXC-REG-2 shape, stale-spell passthrough; `five_sec_tick` boundary vectors) |
| P-REG-20 | arm pred+set 5000+spell unit.rs:935-944 MATCH | Unit.h:874-879 | `armFiveSec`, `underLastManaUse` over `Timer.readyNat` | `armFiveSec_eq` (5000 + spell), `underLastManaUse_iff`/`underLastManaUse_arm`, spell-companion keep/clear laws incl the stale-spell unarmed passthrough (`RegenTheorems.lean`) | clean (`RegenAxiomAudit.lean`) | JEF-461 green (`five_sec_arm`/`five_sec_read` vectors exact; arm-in-situ via armed `power_step`/`regen_all` setups) |
| P-REG-21 | take-power gate mana&&cost>0&&!DONT_BLOCK cast.rs:2002-2008 MATCH (cost value extraction input) | Spell.cpp:5252-5254, flag SpellDefines.h:878 (CalculatePowerCost Spell.cpp:7028-7100 vs entry.rs:567-598 owned by cast/gating seam; visual/cheat moot U-REG-3) | `takePowerArmsFiveSec` | `takePowerArmsFiveSec_iff` + bit pins (neighbor bits pass, the dont-block bit blocks even among others) (`RegenTheorems.lean`) | clean (`RegenAxiomAudit.lean`) | JEF-461 green (`take_power` vectors: 4 live casts (arm / flag / zero-cost / non-mana), cost cross-checked vs mana paid) |
| P-REG-22 | poly any-holder scan regen.rs:97-119 PARTIAL+EXC-REG-3 | Unit.cpp:9376 + SpellEntry.cpp:66-76 (DBCEnums.h:197, SpellDefines.h:196-198) | `isPolymorphed` (EXC-REG-3 at the def) | `rustPolyRow_iff`, `isPolymorphed_*` (scan iff with row witness, append split), EXC-REG-3 armor-row contrast + C++ single-slot apply/remove pins, agreement with no armor bits, named not closed (`RegenTheorems.lean`) | clean (`RegenAxiomAudit.lean`) | JEF-461 green (`poly` vectors: poly / no-transform / missing / each-row-field-wrong / armor-row-T / multi / empty + store drift checks; scan in situ via traces + `regen_all`) |
| P-REG-23 | aura sums raw regen.rs:38-77 MATCH (fold-order idealization) | Unit.cpp:3201-3221,3292-3318,4231 | `hasAuraType`, `totalAuraModifier`, `totalAuraModifierByMisc`, `totalAuraMultiplierByMisc` | fold shift laws for every sum/product (`*_foldl_add`/`foldl_mul`; appends add/multiply, so percent order is irrelevant over exact Rat), `pctFactor_pos_iff` (positive iff above -100), probe pins (total 6, multiplier 3) (`RegenTheorems.lean`) | clean (`RegenAxiomAudit.lean`) | JEF-461 green (`aura_sums` vectors: presence/total/bymisc exact, percent product 2e-6, presence-vs-misc split, empty list) |
| P-REG-24 | gate cadence map.rs:218,358,989,2846 + regen.rs:83-91 MATCH@default +EXC-REG-10 | World.cpp:950 + Map.cpp:888-919 | `playersGateStep` (EXC-REG-10 at the def) | `playersGateStep_below`/`at_or_above`, boundary pins (99 accumulates, 100 fires), single-fire overshoot pin (340 delivered, 240 banked), cadence invariant; EXC-REG-10 interval records at `gate_interval_records`, named (`RegenTheorems.lean`) | clean (`RegenAxiomAudit.lean`) | harness-n/a confirmed (JEF-461): players-gate cadence runs on live map ticks, no DRT |
| P-REG-25 | rates map.rs:302-325, mangosd lib.rs:300-308,733-737, world_actor.rs:8057-8063 MATCH keys/defaults +EXC-REG-11 (focus dead both) | World.cpp:471-477, World.h:388-399 | `RegenRates`, `defaultRates` (EXC-REG-11 at the def) | `defaultRates_fields`, `powerBaseAdd_dead_powers` + `regeneratePower_focus_dead`/`happiness_dead` (dead end to end); EXC-REG-11 clamp arms (health/mana/rageLoss only, income/energy pass) vs modeled unclamped negative-rate pin, named not closed (`RegenTheorems.lean`) | clean (`RegenAxiomAudit.lean`) | inputs-n/a confirmed (JEF-461): config load not diffed; rates as f32-bit inputs, EXC-REG-11 unclamped behavior pinned via `neg-rate` trace + negative-rate vectors |
| C-REG-1 | tick/cadence u32 saturating/reset=1000 ai.rs:62-63,140,898,2331-2348, call sites :2107-2122 DIVERGENT EXC-REG-6 | int32 countdown/5000 + skipCombatCheck Creature.cpp:997-1010, UnitDefines.h:66, init 200 :198 | `creatureRegenStep`, `creatureRearm`, `creatureRegenCalled` (EXC-REG-6 at the defs) | `creatureRegenStep_fired_iff` (pays iff diff reaches timer), hold/fired equations, boundary pair 999/1000, flat `creatureRearm_const` (overshoot discarded), cadence invariant; EXC-REG-6 period records 1000 vs 5000/init 200, named (`RegenTheorems.lean`) | clean (`RegenAxiomAudit.lean`) | JEF-461 green (creature traces via live `update_ai`: 999-hold / 1000-fire, flat rearm, pet/totem/null routing frozen-vs-evolved) |
| C-REG-2 | OOC uncontrolled max/3 ai.rs:2349-2362 MATCH-on-formula | Creature.cpp:1032,1067 | `creatureThirdApply` | `creatureThirdApply_*` (below/at-above, cap, monotone, integer-division truncation pins 33/83) (`RegenTheorems.lean`) | clean (`RegenAxiomAudit.lean`) | JEF-461 green (creature steps through live path: thirds pay, cap 89/90 to 90, integer-division truncation 91/61) |
| C-REG-3 | controlled OOC same max/3 DIVERGENT EXC-REG-8 | controlled spirit + poly max/10 Creature.cpp:1051-1063 | `creatureRegenStep` (EXC-REG-8 at the def, contrast `excReg8CppControlledHealthAdd`) | same thirds through `creatureRegenStep_ooc_fired` (no controlled input exists in the step); EXC-REG-8 controlled contrast (truncate before the times-4: 59/10 pays 20), named not closed (`RegenTheorems.lean`) | clean (`RegenAxiomAudit.lean`) | JEF-461 green (`creature-pet` step: controlled pet pays same thirds 30/20, EXC-REG-8 modeled side) |
| C-REG-4 | combat mana early return ai.rs:2336-2338 DIVERGENT EXC-REG-7 | m_manaRegen gated !last-mana-use Creature.cpp:1026-1030, StatSystem.cpp:799-809 (0.6*sqrt(int)/5 :802, Util.h:142-149) | `creatureRegenStep` combat arm (EXC-REG-7 at the def, contrasts `excReg7CppManaRegen`/`excReg7CppCombatManaAdd`) | `creatureRegenStep_combat_frozen` (identity, timer frozen); EXC-REG-7 chance-rounding strict boundary (roll 29 rounds up, 30 does not) + combat-mana contrast (frozen mana vs rounded 11), named not closed (`RegenTheorems.lean`) | clean (`RegenAxiomAudit.lean`) | JEF-461 green (`creature-freeze` steps: combat freezes timer + pools incl. mana, post-peace refire; post combat flag fenced, live loop evades) |
| C-REG-5 | flags/totem/evade none DIVERGENT EXC-REG-9 | IsRegenerating Creature.cpp:1014,1039 (Creature.h:474-475, :527-536), Totem.cpp:66-82, evade :967,1004 | `creatureRegenCalled`, `creatureRegenStep` (EXC-REG-9 at the defs) | `creatureRegenCalled_iff` + pins (non-pet totem skips regen); EXC-REG-9 no-combat-pay + no-automatic-regen flag record with on-schedule pay pin, named (`RegenTheorems.lean`) | clean (`RegenAxiomAudit.lean`) | JEF-461 green (routing pins: totem/null freeze, pet/normal run; `called` echo is a wiring check, behavior via frozen-vs-evolved) |
| C-REG-6 | health-in-combat skip ai.rs:2336-2338 MATCH | Creature.cpp:1004 (C++ :1070 dead check; Rust JustAlived never constructed) | `creatureRegenStep` combat arm | `creatureRegenStep_combat_frozen` + `creatureRegenStep_combat_pins` (health skip matches; the frozen timer phase after combat differs, under EXC-REG-7) (`RegenTheorems.lean`) | clean (`RegenAxiomAudit.lean`) | JEF-461 green (shared with C-REG-4 pin: health skip in combat) |

Regen named exceptions (JEF-458; never silent drift;
each is named at its exact definition): EXC-REG-1 CLOSED
by the JEF-463 fix (was SEVERE food dead; now
`MOD_REGEN` in both periodic lists with the 0-to-5000
default at apply and reload, guard totality-only;
`foodAdd`, closed reference `excReg1CppFoodAdd`); -2
channeled five-second hold missing (`fiveSecClear`,
contrast `excReg2CppFiveSecClear`); -3 polymorph overlap
(`isPolymorphed`, contrasts `excReg3CppPolyRow`/
`excReg3CppTransformApply`/`excReg3CppTransformRemove`);
-4 negative power truncation (`applyPowerRegen`,
contrast `excReg4CppPowerValue`); -5 anger-management
rage missing (`regeneratePower`, contrast
`excReg5CppAngerTickAmount`); -6 creature cadence
1000 vs 5000 + init (`creatureRegenTimeRustMs`,
`creatureRegenStep`); -7 creature combat mana absent
(`creatureRegenStep`, contrasts `excReg7CppManaRegen`/
`excReg7CppCombatManaAdd`); -8 creature controlled
formula (`creatureRegenStep`, contrast
`excReg8CppControlledHealthAdd`); -9 creature
flags/totem/evade (`creatureRegenCalled`,
`creatureRegenStep`); -10 gate conf ignored + no
inactive-skip (`playersGateStep`); -11 negative rate
clamp absent (`RegenRates`, contrast
`excReg11CppClampedRates`).

Unresolved: U-REG-1 negative-mana-regen scan [JEF-335 verdict JEF-471: predicate ready (negative MOD_POWER_REGEN / <=-100 pct / negative interrupt), pair+apply pinned both sides; stays under EXC-REG-4 family]; U-REG-2 food amplitude [verdict: CLOSED by JEF-463 — bite proven structural, amplitude data cannot exonerate]; U-REG-3 ritual-helper cost [verdict: confirmed PIN — 5s exactness holds COST-INDEPENDENTLY (helpers both-skip, caster both-arm, TakePower-before-effects)];
U-REG-4 f32-vs-Rat tolerance bound measured in JEF-461 [JEF-335 verdict: closed, confirmed pin]
(carry error scales with tick total, max scaled 1.5e-6;
float op order matches everywhere).
Tried and verified equivalent, no exception:
live-vs-cached mana, i32-vs-float aura sums, f32 fold
order, JustAlived/cheat arms, C++ Creature.cpp:1070
dead check.

Slice JEF-459 (regen model) landed the one-file model:
`Regen.lean` (1497 lines: shared atoms and rates,
spirit tables, aura sums and the live mana pair, health
amount with carry apply, generic power apply, gates
with `rearmRegen`/`fiveSecClear`, the composed player
step, and the creature stub with `creatureRearm`) —
97 defs + 6 structures, no Mathlib imports (imports
`AzerothSpec.Timer` only, for the shared countdown
atoms). `lake build` green (6518 jobs, zero warnings
from the new file, so no model-file warning pin is
owed); ad-hoc audit of every new declaration (103
printed): 71 on no axioms, 25 on [propext,
Classical.choice, Quot.sound], 5 on [propext,
Quot.sound], 2 on [propext]; zero forbidden axioms.
151 hand-computed evaluation probes agree (Rust
unit-test values: priest 16.4/18.75, warrior 103.4/0,
shaman 18.5, aura sum 6, multiplier 3, five-second
5000->1->clear at diffs 4999/1/6000; fresh priest tick
health 16 with carry 2/5, mana 37, energy 20, rage 80,
timer 1900; five-second flip mana 37 full vs 18
interrupt; `rearmRegen` -2500->-500 against
`Timer.periodicRearm` 0; food 0 in Rust vs 40 in the
C++ contrast; creature thirds 30/20 with the combat
timer frozen). EXC-REG-1..11 all stay named at their
exact definitions, none smoothed or closed. Theorems
(JEF-460), mixed trace/vector DRT (JEF-461), and the
gate leg with its audit unit (JEF-462) follow;
`lean/ci.sh` untouched (leg1/leg2 re-run green over
the new file).

Slice JEF-460 (regen theorems) landed 326 theorems in
`lean/AzerothSpec/RegenTheorems.lean` (3863 lines;
Mathlib proofs importing `TimerTheorems` so the shared
countdown boundaries are reused by reference, never
re-proven) with the matching-per-theorem `#print
axioms` audit in `lean/AzerothSpec/RegenAxiomAudit.lean`
(342 lines), both wired into `lean/AzerothSpec.lean`.
Theorems == prints == audited 326 in both directions:
222 on [propext, Classical.choice, Quot.sound], 47 on
[propext, Quot.sound], 43 on [propext], 14 on none;
zero forbidden axioms. Centerpieces: the five-second
boundary EXACTLY — the countdown runs before the tick
reads it (P-REG-1 order,
`playerRegenStep_fiveSec_first` +
`underLastManaUse_fiveSecClear_iff`: still armed after
the step iff diff < timer), so the first full-rate
mana tick is the tick whose diff clears the countdown,
not the next one (`playerRegenStep_mana_full_of_cleared`
in general; pin pair 37 at timer 100/diff 100 vs 18 at
timer 101); tick scheduling and rearm phase (fire iff
the diff reaches the signed timer, one short leaves
exactly 1, `rearmRegen` keeps overshoot so -2500
rearms to -500 and refires at diff 0, agreeing with
`Timer.periodicRearm` exactly on moderate overshoot;
the creature reset discards overshoot); per-tick gains
(fresh priest health 16 carry 2/5, mana 37, energy
+20 capped, rage 100 to 80, creature thirds 30/20);
modifier order (health: spirit base, percent fold or
in-combat total scale as exclusive arms, sitting —
scales the spirit part only — food, always-on bonus;
mana: percent product, MP5 fifths, capped interrupt
percent, with interrupt defaulting to 0 and coinciding
with full at cap 100; percent products are append-
multiplicative, so held order is irrelevant over exact
Rat); rounding at the truncation points (health heals
whole toward-zero points only and carries the signed
fraction in (-1, 1), joined before the negative clamp;
power truncates once, 75/2 to 37, sub-one and negative
amounts no-op; creature thirds truncate in division);
caps everywhere (health/gains never pass max, rage
floors at 0, interrupt caps at 100 top-only, spirit
health floors at 0 with the warrior crossing between
spirit 17 and 18). EXC-REG-1..11 are each named at
their theorem(s), none closed and none smoothed: the
Rust side is pinned with exact values and the
unapplied C++ contrasts differ on reachable inputs
(food 0 vs 40 with agreement once periods are positive;
the channeled five-second hold; armor-row polymorph;
negative-power wrap cur vs max/0; no anger grant;
1000 vs 5000 cadence; frozen combat mana vs the
chance-rounded rate with its strict roll boundary;
controlled truncate-before-times-4; totem skip with no
flag or evade arm; gate interval records; unclamped
negative rates). No new parity candidates surfaced
while proving. Remaining for the seam: the mixed
trace/vector DRT (JEF-461; DRT cells stay as marked)
and the gate leg (JEF-462: Regen audit unit + leg16 +
the two new 1:1 copyright warning pins for
RegenTheorems/RegenAxiomAudit, the only new build
warnings); `lean/ci.sh` untouched by this slice.

## Offhand equip gating (JEF-563) + weapon-change throttle (JEF-562)

Inventory (fixer slice): 2 pins P-EQP-1..2, 0 divergences
(check-order residual (b) and 2H-`!swap` code residual (c)
ride the JEF-563 close-note, not numbered exceptions;
dual-wield auto-learn U2 out of slice; the 562 GCD-half
residual rides the JEF-562 close-note). Verdict: ONE
mini-model `Equip.lean` (offhand demand predicate +
outcome function over caller-side facts + throttle
gate/arm/tick), 16 theorems, NOT-diffed (no equip-trace
generator exists; judged not cheap — the composed arms
are pinned by eight Rust tests (the six 563 pins plus
the 562 throttle RED-then-green and its non-weapon
control), instead). Rust shorthand: `inventory.rs` =
`mangos-map/src/`.

| ID | Rust | C++ | Lean def | Theorems | Axioms | DRT |
| P-EQP-1 | offhand dual-wield demand weapons-only inventory.rs:960-965 (`matches! 13 \| 22`, MATCH) + kept two-hand arm :931-933 (MATCH) | Player.cpp:9701-9712 (dual-then-2Hused; WEAPON=13/WEAPONOFFHAND=22 gated, SHIELD=14/HOLDABLE=23 bypass, 2H mainhand-only Item.cpp:628-630) | `needsDualWield`, `offhandGate` (`lean/AzerothSpec/Equip.lean`; Rust check order; type-13 Rust slot pre-filter + order residual (b) named at the defs) | `needsDualWield_pins` (13/22 true, 14/23/17 false), `offhandGate_shield_bypass`/`holdable_bypass` (= 0 w/o 674), `offhandGate_weaponoffhand_deny`/`allow` (= 14/0), `offhandGate_weapon_deny` (gate-level 14), `offhandGate_twohand_shield`/`twohand_order` (= 13; C++ yields 14 on the order pin) (`EquipTheorems.lean`) | clean (`EquipAxiomAudit.lean`) | NOT-diffed (no equip-trace generator): 6 Rust pins green (`probe_563_shield_equips_without_dual_wield` RED Err(14) vs Ok(16) then green + holdable/weaponoffhand-x2/2H/shield-vs-2H arms), 0 golden flips (no equip goldens exist) |
| P-EQP-2 | weapon-change throttle gate inventory.rs (in-combat class-2 + timer != 0 -> 39, MATCH) + arm `apply_weapon_throttle` at the 6 equip sites (weapon-or-relic, timer == 0 -> rogue 1000 else 1500, MATCH) + tick `update_weapon_change_timer` in `update_players` (MATCH); switch-spell GCD half skipped (named residual at the Rust def) | `CanEquipItem` Player.cpp:9658 (gate) + `EquipItem` :10286-10307 (arm) + `Player::Update` :1203-1209 (tick) + `Player.h:1459`/`:143` (member/init) | `weaponThrottleBlocks`, `weaponThrottleArm`, `weaponThrottleTick` (`lean/AzerothSpec/Equip.lean`) | `weaponThrottleBlocks_pins`, `weaponThrottleArm_rogue/nonrogue/relic/running/calm/nonweapon`, `weaponThrottleTick_pins` (`EquipTheorems.lean`) | clean (`EquipAxiomAudit.lean`) | NOT-diffed (no equip-trace generator): 2 Rust pins green (`probe_t1kh_562_throttle` RED allowed then green, second swap refused 39 with W1 staying, + `probe_t1kh_562_control_nonweapon` non-weapon control), 0 golden flips (no equip goldens exist) |

## PvE fly-hack arm (JEF-566)

Motion (fixer slice): 1 pin P-ACH-1, 0 divergences
(:240-cadence call LANDED by JEF-568 (set-target arm +
timing probe), not a numbered
exception; :10426 zeroing LANDED by JEF-565
(`reach_between` victim-absent 0.0 + `reachBetween`
+ 2 pins, P-LOT-32); :332-335
placement site + Creature.cpp:929 evade path + transport
case out of slice). Verdict: ONE mini-model
`Anticheat.lean` (allowed function + fire predicate over
caller-side facts), 5 theorems, NOT-diffed (no
fly-hack-trace generator exists; judged not cheap — the
check is pinned by the flipped Rust probe,
`target_select_tests.rs`
`probe_485_anticheat_allowed_keeps_raw`, instead). Rust
shorthand: `motion.rs` = `mangos-map/src/`.

| ID | Rust | C++ | Lean def | Theorems | Axioms | DRT |
| P-ACH-1 | fly-hack allowed pure :240 shape motion.rs:717 (`combat_reach_of` + `combat_reach_of` + 5.0, MATCH; `reach_between_raw` deleted) + set-target arm motion.rs:2113 (`push_unreachable_if_flying` post-launch in `chase_set_target_location`, MATCH :237-244; no :235 timer reset in Rust — named, not ported) | TargetedMovementGenerator.cpp:240 (raw+raw+5.0, `GetCombatReach(false)` both endpoints Unit.cpp:10418-10422; :242 `player_z - allowed - 5.0 > dest.z`) | `flyHackAllowed`, `flyHackFires` (`lean/AzerothSpec/Anticheat.lean`; no melee offset, no `ATTACK_DISTANCE` floor; cadence counterpart landed, timing itself unmodeled; placement/exemption/transport residuals named at the file) | `flyHackAllowed_bite_pair` (= 17/2), `flyHackFires_iff` (:242 inequality), `flyHackFires_far`/`edge` (z 16/14 true), `flyHackFires_quiet` (z 12 false) (`AnticheatTheorems.lean`) | clean (`AnticheatAxiomAudit.lean`) | NOT-diffed (no fly-hack-trace generator): 2 Rust probes green (`probe_485_anticheat_allowed_keeps_raw` RED z-14-quiet vs must-fire then green with z-12-quiet leg; `probe_568_set_target_checks_flyhack` RED absent-with-zero-ticks then green), 0 golden flips (no anticheat goldens exist) |

## Creature aggro range (JEF-570)

AI (fixer slice): 1 pin P-AGG-1, 0 divergences
(detect/detected-range auras + aggro rate + min-5 clamp
+ detection-below-1 zero + disabled-pet/owner-level arms
+ symmetric-vs-one-sided level clamp + caller
size-factor mismatches all out of slice, named at the
def and riding the close-note, not numbered
exceptions). Verdict: ONE mini-model `Aggro.lean`
(branch equations + outcome pins over caller-side
facts), 5 theorems, NOT-diffed (no aggro-trace
generator exists; judged not cheap — the arms are
pinned by two Rust tests,
`target_select_tests.rs`
`probe_570_attack_distance_no_reach_term` /
`attack_distance_uses_detection_range`, instead). Rust
shorthand: `ai.rs` = `mangos-map/src/`.

| ID | Rust | C++ | Lean def | Theorems | Axioms | DRT |
| P-AGG-1 | aggro range returns bare `distance` ai.rs:1521-1540 (detection branch :1534-1535 + 25-minus-leveldiff fallback :1537, MATCH; `+ 2R` / `.max(R)` migration drift removed) | Creature.cpp:2063-2110 (no reach term; detection minus leveldif :2085-2092; one-sided floor :2081-2082 vs Rust symmetric :1529-1532 named, untouched) | `attackDistance` (`lean/AzerothSpec/Aggro.lean`; no reach parameter by construction; aura/rate/min-1/zero/pet/clamp/size-factor residuals named at the file) | `attackDistance_of_detection_pos`/`nonpos` (branch equations), `attackDistance_detection_pin` (= 25), `attackDistance_detection_ignores_level` (25 both ways), `attackDistance_fallback_pins` (20/30 slope) (`AggroTheorems.lean`) | clean (`AggroAxiomAudit.lean`) | NOT-diffed (no aggro-trace generator): 2 Rust pins green (`probe_570_attack_distance_no_reach_term` RED 28 vs 25.0 then green + flipped `attack_distance_uses_detection_range`), 0 golden flips (no aggro goldens exist) |

## Named exceptions

- EXC-1 CLOSED by W2a (JEF-314): victim-IsPet 0.75 factor
  (Formulas.h:165-166) is now threaded as `victim_is_pet`
  (`Map::is_pet` at every `creature_xp_gain` call site, xp.rs:126)
  and applied after the elite step in C++ order (xp.rs:154-158).
  Proven pin: `creatureXpGain_pet_baseline` (= 71) + pet goldens
  (xp.jsonl ids 243-251) + 48/48 DRT. History kept via the
  `exc1PetVictimFactor` name in `Xp.lean`/`XpTheorems.lean`.
- `Gain` partial gaps (documented in Rust xp.rs:5-9): (a) NO_KILL_REWARD state
  (Formulas.h:126) never set in Rust; (b) damage-origin modifier
  (Formulas.h:169) hardcoded 1.0; (c) pet-gainer owner/unit split +
  WOW_PATCH_107 gate (Formulas.h:134-149) unmodeled, Rust passes gainer level
  twice (:146); (d) C++ `IsElite` is false for pets (Creature.h:197-204)
  while Rust `is_elite` (xp.rs:115) is rank-only, so elite-rank pet
  victims earn elite scaling x 0.75 (composed behavior pinned by
  `creatureXpGain_pet_elite_tie`/`_dungeon` + goldens 244-245;
  residual for coordinator adjudication, out of W2a scope).
- Rounding equivalence assumed: Rust `round_ties_even` (:152-155) ==
  C++ `nearbyint` (:172) under default mode (slice 5 to confirm via goldens).
- Extra: `GetColorCode` (Formulas.h:53) has no Rust counterpart in xp.rs.
