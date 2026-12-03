# Milestone 1 · Spell fan-out remainder — coordination state

Epic: Linear JEF-6 (Epic 1 Spell fan-out remainder).
Nine class audits JEF-27..35: Done (0 FAIL each at close; counts in
`PARITY-LONG-TAIL.md` §1 and `spell-campaign/summary.md`).
Remaining: five Backlog second-sweep children, coordinated here.

Coordinator: hc terminal `t7` (`epic1-remainder`), milestone-fanout role.
Parent: hc terminal `t5`. Report done/stuck via `hc send t5`.
State lives in this doc, not in memory.

## Rules

- One child per slice; never two on the same slice.
- Children never commit, push, amend, rebase, reset, or write Linear.
- Coordinator reviews every diff and batch-commits after central verification.
- Verification (tests) runs per slice before moving on.
- Evidence standard: inspect the actual source, test, and config bodies
  cited; search output only locates candidates.
- Blocked/error, or stuck after two attempts on the same failure: do not
  loop — report to the parent with `hc send t5` and stop.
- Code contradicting binding docs: stop and report the contradiction.

## Binding docs (all slices)

- `docs/rust-migration-evidence/PARITY-LONG-TAIL.md` §1 (second sweep)
- `docs/rust-migration-evidence/TIER4-PROGRESS.md`
- `docs/rust-migration-evidence/spell-campaign/manifest.json`,
  `results-*.jsonl`, `summary.md`
- Spell engine: `vmangos-rs/crates/mangos-spells/`
- Campaign harness: `vmangos-rs/scripts/spell_campaign.py`,
  `vmangos-rs/scripts/spell_campaign_matrix*.json`,
  `vmangos-rs/scripts/spell_campaign_talent_builds.json`

## Slices

| Slice | Issue | Model | Child terminal | Status | Diff reviewed | Verified |
|---|---|---|---|---|---|---|
| Build rotation (talent actives from unselected trees) | JEF-36 | Ember medium | t8 `jef-36-build-rotation` | DONE | yes | yes |
| Passive differential (with/without on observable fields) | JEF-37 | Spark high | t9 `jef-37-passive-diff` | DONE | yes | yes |
| Modifier isolation (Improved-X deltas) | JEF-38 | Spark high | t13 `jef-38-modifier-isolation` | DONE | yes | yes |
| Rank residuals (aura bounce/replacement, downranking, per-rank mana) | JEF-39 | Spark high | t14 `jef-39-rank-residuals` | DONE | yes | yes |
| DoT depth (Paladin/Druid backfill to Warlock-onward depth) | JEF-40 | Ember medium | t15 `jef-40-dot-depth` | DONE | yes | yes |

## Log

- 2026-11-30: milestone coordination opened; five slices scoped; starting JEF-36.
- 2026-11-30: JEF-36 child spawned (t8 `jef-36-build-rotation`, Ember medium); awaiting handoff before verification.
- 2026-11-30: JEF-36 DONE — 17 builds, 190 rows: 30 PASS / 152 PASSIVE-VERIFIED / 8 BLOCKED / 0 FAIL. Central verification: self-tests PASS, ruff clean, rotation-only tally matches handoff, audited artifacts untouched. Committed `bb6f257f` (harness) + `9e66af94` (evidence). Reviewer fix: collapsed duplicated `or` operand in `talent_known_spells`. Named remainders: 8 BLOCKED (Holy Shock JEF-19 dual-leg, Holy Shield fixture-gear, marker-only rows) + phase3_scripted_login.py PONG assert mismatch flagged (login passes; harness unaffected). JEF-37 spawned (t9 `jef-37-passive-diff`, Spark high).
- 2026-11-30: JEF-37 DONE — 265 rows: 254 PASS / 11 BLOCKED / 0 FAIL (phase-1 talent passives 254/254; phase-2 form legs live-green).
- 2026-11-30 (parent decisions on JEF-38 flags): (1) SMSG_SPELLNONMELEEDAMAGELOG byte divergence is a parity bug by default (fork-exact goal) — fix fork-exact test-first inside JEF-38/39 scope if small and contained; if large/risky, named remainder with byte-level evidence, no sprawl. Assigned to JEF-39 (t14) as first task: size it, then fix or record. Fixed fork-exact in JEF-39 (central `non_melee_damage_body`, layout regression tests, harness parser updated). (2) 17803 Shadow Bolt stays BLOCKED as named remainder — no bigger cast budget; rate-gated 0/12 latches with budget rationale noted.
- 2026-11-30: JEF-39 DONE — 23/23 PASS / 0 FAIL (9 bounce + 4 downrank + 9 per-rank mana + 1 damage-layout).
- 2026-11-30: JEF-40 DONE — ticks+expiry 14/14 PASS; dispel 4 PASS / 1 FAIL / 2 BLOCKED (R1 Rip 1079 reason-89 OUT_OF_RANGE staging geometry, ticks PASS; R2 Rake carrier dies under its own ticks; R3 Hurricane channel==aura lifetime, no dispel window). Central verification: independent 4-file tally matches handoff; new harness reviewed (delegates to campaign legs, float-band rounding documented in-script); ruff clean; all five harness self-tests PASS; no engine changes (no cargo gate needed); audited artifacts untouched. Remainder: matrix float band 16914 generator fix recommended (oracle artifact, out of slice). Coordinator stopped the tail per the two-attempt rule (retry + approach fix spent). Milestone complete: all five second-sweep slices DONE with evidence committed; named remainders carried per slice. Central verification: independent 23-file tally, engine diff reviewed (damage-layout builder + tests, SPELL_HIT_TYPE_CRIT u16→u32, SelectAuraRankForLevel port + unit tests, cast-spell downrank/LOWLEVEL/bounce gates, chain_rank_compare replacement, wire parser fork-exact), ruff clean, all three harness self-tests PASS, cargo fmt clean, clippy `-D warnings` clean, full workspace 550/0 (546+4, early 546 readings were mid-flight cache). Audited artifacts untouched. Named remainders: LOWLEVEL wire path unit-tested only (MinTargetLevel/CheckTarget gates not ported — Slice 5 gap); seal/group stacking still unmodeled (pre-existing seam, chain subset only); no-downrank-scenario classes by design (self casters are 60); observations only (display lag, junk aura slots, post-Bloodrage regen, flat 6 s Slice). Bench note: t14's bench stops with its session; final binary built in target/release. JEF-40 spawned (t15 `jef-40-dot-depth`, Ember medium). One slice left.
- 2026-11-30: JEF-38 DONE — 69 rows: 46 PASS / 23 BLOCKED / 0 FAIL per committed files (handoff said 47/22; all 23 BLOCKED carry substantive reasons and every claimed fix re-verified PASS from file evidence — files authoritative). Root fix: central SPELLMOD_ALL_EFFECTS in `effect_value_bp` (fork SpellCaster.cpp:921-924) + direct-heal crit x1.5 (fork Spell.cpp:1453-1459, EX2/EX3 gates). Previously-dead deltas now green: Fortitude +16 exact, Moonfire 1.128, Rejuvenation 1.140, Rend 5→6 truncated, Regrowth crit 0.05→0.45, Fireball/Flamestrike/Frostbolt, Wisdom 1014→1062, SoR 1.144 (no double-apply, matches fork). Central verification: independent tally, dead→fixed rows evidence-checked, ruff clean, self-test 69 pairs PASS, cargo fmt clean, clippy `-D warnings` clean, 8 new regression tests green, full workspace 546/0 (538+8). Audited artifacts untouched. Named remainders: 20500 Berserker Rage (proc-dead-data, engine matches fork), 17803 Shadow Bolt underpowered (rate-gated; bigger cast budget is a coordinator option, left BLOCKED), pre-existing seam blockeds unchanged (Hunter pet/mark, Mage pushback/Blizzard, Paladin Devotion/RF, Priest PW:S, Rogue Poisons, Warlock Healthstone/Imp, Warrior Pummel/Revenge/Challenging, Druid Grasp). Out-of-slice findings (not acted on): SMSG_SPELLNONMELEEDAMAGELOG byte layout differs from fork sender (client-visible, needs slice decision); pet casters get no spell mods + NONE-class casts raise no procs (pre-existing, no JEF-38 row affected). Bench note: t13's bench stops with its session; fixed binary built in target/release (unignored build dir, not committed). JEF-39 spawned (t14 `jef-39-rank-residuals`, Spark high). Central verification: independent tally matches; 4 scripts ruff clean with self-tests green; cargo fmt clean; clippy `-D warnings` clean on touched crates; targeted unit tests green; full workspace 538 passed / 0 failed; audited artifacts untouched; stash@{0} intact. Engine fix: `HandleShapeshiftBoosts` transcribed in `aura.rs` (+167) with `IsNeedCastSpellAtFormApply`/`IsRemovedOnShapeLostSpell` predicates in `entry.rs` (+56) and failing-first `form_boost_tests.rs`. Named remainders: R1 Reincarnation (engine gap + unleannable, BLOCKED x2), R2 6-7 phantom rows (generator should require a learn path), R3 container rebuild OOM (fix verified on native bench, deploy pending), R4 attack-speed rewrite (prior TIER2-6.3 remainder). Notes: form-boost fix not yet deployed to any bench (container restarted pre-fix); JEF-36 regenerated Druid matrix no longer reproduces audited balance seed — worked around via manifest-driven seeds, audited artifacts intact. JEF-38 next (Spark high).
