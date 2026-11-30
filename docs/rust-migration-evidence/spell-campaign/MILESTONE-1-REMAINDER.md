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
| Passive differential (with/without on observable fields) | JEF-37 | Spark high | t9 `jef-37-passive-diff` | IN PROGRESS | no | no |
| Modifier isolation (Improved-X deltas) | JEF-38 | Spark high | — | QUEUED | no | no |
| Rank residuals (aura bounce/replacement, downranking, per-rank mana) | JEF-39 | Spark high | — | QUEUED | no | no |
| DoT depth (Paladin/Druid backfill to Warlock-onward depth) | JEF-40 | Ember medium | — | QUEUED | no | no |

## Log

- 2026-11-30: milestone coordination opened; five slices scoped; starting JEF-36.
- 2026-11-30: JEF-36 child spawned (t8 `jef-36-build-rotation`, Ember medium); awaiting handoff before verification.
