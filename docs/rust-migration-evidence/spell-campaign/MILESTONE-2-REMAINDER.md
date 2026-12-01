# Milestone 2 · Spell-engine seams remainder — coordination state

Epic: Linear JEF-7 (Epic 2 Spell-engine seams behind BLOCKED rows, milestone
`2 · Spell-engine seams`).
In scope (serial, shared tree — one child per slice, next spawns after prior
slice verifies): JEF-25, JEF-21, JEF-22, JEF-23.
Out of scope for this run (do not touch): JEF-19 G4 script-effect indexing
(gets its own coordinator next), JEF-24 demand-driven checklist (stays open),
JEF-26 (closed), JEF-17/18/20 (Done).

Coordinator: hc terminal (this session), epic spell-seams role.
Parent: hc terminal `t5`. Report done/stuck via `hc send t5`.
State lives in this doc, not in memory.

## Rules

- Serial order on the shared tree: one child per slice; next spawns only
  after the prior slice verifies.
- Children never commit, push, amend, rebase, reset, or write Linear.
- Coordinator reviews every diff and batch-commits after central verification.
- Verification (tests) runs per slice before moving on (if a handoff update
  is missing, the coordinator derives it from what the child reported and
  notes the gap).
- Evidence standard: inspect the actual source, test, and config bodies
  cited; search output only locates candidates.
- Blocked/error, or stuck after two attempts on the same failure: do not
  loop the child and do not start the next slice — report to the parent
  with `hc send t5` and stop.
- Code contradicting binding docs: stop and report the contradiction.

## Binding docs (all slices)

- `docs/rust-migration-evidence/PARITY-LONG-TAIL.md` §2 (spell-engine seams)
- `docs/rust-migration-evidence/TIER4-PROGRESS.md`
- `docs/rust-migration-evidence/spell-campaign/` evidence (`manifest.json`,
  `results-*.jsonl`, `summary.md` where present)
- Fork C++ sources in `vmangos/src/` for the ported behavior (semantic oracle)
- Rust engine/harness under `vmangos-rs/` (`crates/mangos-map/src/spells/`,
  `crates/mangos-map/src/spell_scripts/`, `crates/mangos-entities/src/`,
  `scripts/spell_campaign.py`, `scripts/two_client_smoke.py`)

## Slices

| Slice | Issue | Model | Child terminal | Status | Diff reviewed | Verified |
|---|---|---|---|---|---|---|
| Script target bounds filtering (`spell_script_target` bounds in target collection + regression on a bounds-exercising row) | JEF-25 | Spark high | `jef-25-bounds` (hc `t1f`) | DONE | yes | yes |
| Party scenario in spell harness (invited-party leg reusing two-client machinery; re-run no-party BLOCKED rows to verdicts) | JEF-21 | Ember medium | `jef-21-party` (hc `t1g`) | DONE | yes | yes |
| Seal/aura exclusivity (same-family strongest-aura replacement + seal swapping incl. Judgement consumption; fork-exact; swap + consumption regressions) | JEF-22 | Spark high | `jef-22-seal` (hc `t1h`) | DONE | yes | yes |
| Holder script state / GDR (aura-holder state storage for scripted auras; periodic suites stay green; blocked script-aura tail to verdicts or named remainders) | JEF-23 | Spark high | `jef-23-holder` (hc `t1j`) | DONE | yes | yes |

## Log

- 2026-12-01: coordination opened; four slices scoped in serial order
  JEF-25 → JEF-21 → JEF-22 → JEF-23; starting JEF-25.
- 2026-12-01: JEF-25 child spawned (`jef-25-bounds`, Spark high, hc `t1f`);
  first task delivered, child working; awaiting handoff before verification.
- 2026-12-01: JEF-25 DONE — mode-7 script-AoE bounds filter + cast-gate arm,
  2 regression tests (32061 listed-only, 26373 mask), fork-exact vs
  `Spell.cpp` unit loop confirmed by coordinator from source. Central
  verification: fmt clean, clippy `-D warnings` clean on 4 touched crates,
  mangos-map lib 132/0, world-data 42/0, spells 8/8, all live targets
  compile. Accepted nuance: fork `break`s on first entry-matching row,
  Rust `.any()` on any — equivalent on shipped data (0 DEAD rows). Named
  remainders: single-select modes 38/40/46, dest/cone/GO script modes
  8/60/51/52 arms, non-7 B-slot modes, nonzero-condition rows kept by
  loader (AoE-identical). Uncommitted; batch-commit at close-out.
- 2026-12-01: JEF-21 DONE — real invited-party leg in `spell_campaign.py`
  (+149/-8: invite→accept→both-sides list, ally-socket aura verify,
  disband; PASS needs wire + bound 306 + ally aura), self-tests green.
  All 5 old no-party rows re-run to verdicts from wire evidence: Paladin
  1038/10278/20729 PASS (friendly/target-57 in current matrix, routed via
  blessing leg), Warlock 2947/11771 FAIL phase=apply (party forms, 306
  binds, ally aura=False). Central verification: ruff check + format
  clean, both self-tests PASS, independent tally 3 PASS / 2 FAIL matches
  handoff, summary.md only appended. Named remainder: Fire Shield FAIL is
  an engine gap — effects.rs fills UNIT_PARTY victims as caster-only
  ("Party system not built"); fix shape is the adjacent UNIT_RAID_AND_CLASS
  group_id expansion, small isolated follow-up for the Rust owner. JEF-25
  files untouched. Uncommitted; batch-commit at close-out.
- 2026-12-01: JEF-22 DONE — family exclusivity ported fork-exact:
  `SpellSpecific` classifier + `compare_aura_ranks`/`compare_spell_specific_auras`
  + single-from predicates in `mangos-spells/entry.rs` (+532), and
  `exclusivity_allows` + `remove_aura_by_caster_spell` hooked into
  `apply_spell_aura` after the chain-rank pass in `mangos-map/aura.rs`
  (+801), with 8 regression tests (seal swap, Judgement consumption of the
  correct seal, strongest-aura replacement; 6/8 failed pre-fix). Judgement
  consume arm in `effect_script_effect.rs` already equivalent, untouched —
  determinism comes from exclusivity. Fork pins confirmed by coordinator
  from source (`Unit.cpp:3568-3789`, `SpellEffects.cpp:4398-4424`).
  Central verification: fmt clean, clippy `-D warnings` clean, map lib
  140/0, spells 13/13. Named remainders: spell-group rules +
  ListLessPowerfulSpells, hunter aspects (activeIconID), potion/elixir
  specifics, area-aura caster exception, Internal-flag passive nuance,
  ALLOW_STACK_BETWEEN_CASTER as stack. Pre-merge recommendation (child):
  JEF-21 harness re-run on Paladin seal/judgement rows — deferred to
  close-out. JEF-25/JEF-21 files untouched. Uncommitted; batch-commit at
  close-out.
- 2026-12-01: JEF-23 DONE — per-holder `AuraScriptState` (`gdr_accum`,
  `origin`) on `AuraHolder`, runtime-only/never persisted; 6 script arms
  live (GDR value-calc/tick-accum/after-apply expire payout + five-finger
  init/trigger-27676/tick-end self-remove), 7 new tests. Tail 6/6 wired
  with tests. Fork pins confirmed by coordinator from source
  (`spell_item.cpp:243-269` GDR trio verbatim,
  `blackrock_depths.cpp:2276-2299` five-finger verbatim); AuraScript
  member survey supports the "no other member state" claim (Sweeping
  Strikes = OnHolderInit only, Blood Fury = enum + OnBeforeApply, both
  named remainders). Central verification: fmt clean, clippy
  `-D warnings` clean, entities 9/9, map lib 147/147 (140 + 7), holder
  subset 7/7, full workspace 635 passed / 0 failed. Named remainders:
  Sweeping Strikes OnHolderInit + shape-lost strip + DBC Stances, Blood
  Fury OnBeforeApply, darkmoon tonk pet pair, channeled
  OnSuccessfulFinish. Uncommitted; batch-commit at close-out.
- 2026-12-01: close-out — all four slices DONE and centrally verified.
  Epic-level named remainders: (1) Warlock Fire Shield 2947/11771 FAIL
  apply — UNIT_PARTY victims filled caster-only (small isolated engine
  follow-up, UNIT_RAID_AND_CLASS group_id shape); (2) JEF-22 live
  follow-up — Paladin seal/judgement harness re-run before merge;
  (3) single-select modes 38/40/46, dest/cone/GO script modes 8/60/51/52,
  non-7 B-slot modes, nonzero-condition loader rows (JEF-25);
  (4) JEF-22 stacking remainders (spell-group rules, aspects,
  potion/elixir, area-aura caster exception, Internal passive,
  ALLOW_STACK_BETWEEN as stack). Batch-committing reviewed diffs now.
