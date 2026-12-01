# Epic 4-systems remainder + Epic 5 tooling batch — coordination doc

Goal: implement the Epic 4-systems remainder plus Epic 5 tooling batch in the
Rust Migration Parity Long-Tail project (Linear). Coordinator role: the
coordinator does NOT implement; one hc child per slice, strictly serial —
next slice spawns only after the prior slice verifies.

Binding docs per slice: `docs/rust-migration-evidence/PARITY-LONG-TAIL.md`
§§4–5, `TIER4-PROGRESS.md`, `TIER4-CANARY-RUNBOOK.md` (waivers + deploy
recipe), fork sources under `vmangos/` where behavior is ported.

Evidence standard: inspect the actual source, test, and config bodies cited;
search output only locates candidates.

Child rules (in every slice task):
- Work in `/Users/jeffarn/Programming/azeroth-server` (shared tree, serial
  slices — no worktree isolation needed).
- NEVER commit, push, amend, rebase, reset, or write Linear. Leave changes
  uncommitted in the working tree; the coordinator reviews every diff and
  batch-commits after central verification.
- NEVER print or record credentials (DB passwords, tokens, connection
  strings). Config/trainer diffs are key names + normalized values, or
  names/counts only.
- Slices 2–3 droplet access: read-only, and ONLY via the runbook-documented
  method (`TIER4-CANARY-RUNBOOK.md` Gate 1); prefer already-committed droplet
  records in `TIER4-PROGRESS.md` / evidence docs first. Never write, never
  touch services. If unreachable, record BLOCKED with evidence and stop —
  do not stall the run.
- PRODUCTION PHASE (slice 4): player/character data is append-only. Any
  schema touch goes through `vmangos/sql/migrations/` with `IF NOT EXISTS`
  guards; never edit a shipped migration; never DROP or narrow player-data
  columns.
- If code contradicts binding docs, stop and report the contradiction.
- If blocked or error, report BLOCKED with evidence; do not loop more than
  twice on the same failure.

Coordinator verification before moving on: run the relevant gates personally
(fmt, clippy `-D warnings` on touched crates, affected tests green; ruff on
touched Python), check claimed artifacts against done criteria. If a doc
update is missing, make it from what the child reported and note the gap.

Escalation: if a child reports blocked/error, or is stuck after two attempts
on the same failure, do NOT loop it and do NOT start the next slice — report
to the parent with `hc send t5` and stop.

## Slice order + state

| # | Linear | Slice | State | Child terminal | Notes |
|---|---|---|---|---|---|
| 1 | JEF-56 | Recreate lost extractors for `commands_table.rs` and `class_spells_table.rs`; commit both extractors in-repo; regenerated tables must match byte-identically (or every diff explained). Unfreezes GM-command and class-spell data flow — goes first. | VERIFIED DONE | `epic45-slice1-jef56` | done 2026-12-01: generators `vmangos-rs/scripts/commands_table_gen.py` + `class_spells_table_gen.py`, regen byte-identical (hashes match, tables unmodified), ruff/fmt/clippy/tests green (237 passed, 0 failed). Uncommitted, awaiting central batch-commit. |
| 2 | JEF-53 (+closes JEF-51) | Config-key parity tail: read-only diff of droplet `mangosd.conf` non-defaults (key names + normalized values, never credentials) against fork-default constants and `TIER4-PROGRESS.md` config records; every divergence fixed or recorded as expected. DynamicRespawn stays off unless the diff proves otherwise. | IN PROGRESS | `epic45-slice2-jef53` | spawned 2026-12-01 (ember-scout) |
| 3 | JEF-60 | G5 trainer equivalence: read-only diff of production trainer rows against the bench/Rust-read set (names/counts only); divergences fixed or recorded. | VERIFIED DONE | `epic45-slice3-jef60` | done 2026-12-01: EQUIVALENT, zero divergences. 4671/263 + 1382/34 rows identical prod vs bench; 6053/6053 pairs identical; 264/264 creature-template gates; Rust replication 6051 = committed boot figure. Unmodeled gates (IsSpellValid, talent-wrapper skip) proven benign (0 rejects). Prod read read-only via BatchMode SSH, no secrets. No code changes. |
| 4 | JEF-49 | GM tickets: restore reduced surface (table validation + handlers). Append-only schema discipline applies. | VERIFIED DONE | `epic45-slice4-jef49` | done 2026-12-01: player ticket opcodes restored fork-exactly (create/update/get/delete/systemstatus/survey-submit) + `gm_tickets` 20-col shape validation at load; no migration (characters.sql already matches; shipped migration untouched). Tests: mangos-db 25/25, mangosd lib 123/123, loopback 27/27, robustness 3/3 — all rerun centrally green. fmt + clippy `-D warnings` clean. New files `mangos-db/src/ticket.rs`, `mangosd/src/ticket.rs`; additive JEF-49 note in PARITY-LONG-TAIL §4. Waiver-6 impact: GM-ticket surface now PARTIALLY restored — remaining reduced: `.ticket` commands, assignment/escalation flows, toggle/status no-ops, clock sync. Uncommitted, awaiting batch-commit. |
| 5 | JEF-50 | Anticheat completeness: non-movement detectors + ban-bit policy reassessment + whatever implementation it calls for. Warden out of scope. | VERIFIED DONE | `epic45-slice5-jef50` | done 2026-12-01: 5 of 6 remaining fork detectors PORTED (PVE_FLYHACK 10, EXPLORE 27, EXPLORE_HIGH_LEVEL 28, FORBIDDEN_AREA 29, BOTTING 30); PENDING_ACK_DELAY 26 ABSENT-DELIBERATE (no trigger runtime; config row still read). Ban-bit reassessment: fork-exact defaults per-row (WorldSession.cpp:1093-1122 SEC_PLAYER gates, BanDuration 86400 — both corroborated centrally); recorded deviations: bans degrade to disconnect (no ban writer; auth reads only), chase launch-site check partial (safe-direction under-detect), victim-combat/casting + water/knockback/charmer exemptions omitted (log-only defaults). Tests: mangosd lib 135/135, mangos-map lib 147/147, loopback 27/27 (slice-4 ticket test still green), robustness 3/3 — all rerun centrally. fmt + clippy clean. Warden still waived. Uncommitted, awaiting batch-commit. |
| 6 | JEF-59 | G3 `IsSpellValid` full replay: generator replays `IsSpellValid` (or equivalence of the current derivation proven for all nine classes); record any inventory delta. | VERIFIED DONE | `epic45-slice6-jef59` | done 2026-12-01: equivalence PROVEN (option b), ZERO inventory deltas. Fork `SpellMgr.cpp:2163` 4 arms replayed offline over real world-DB content + prod DBCs across all nine class domains (union/known/seed/cast counts pinned, 0 rejects in-domain; 16 global A0 + 16 global A2 rejects all out-of-domain). Pure `is_spell_valid_replay()` + per-arm self-test asserts landed in `spell_matrix_gen.py` (+84); ruff + self-test green (rerun centrally). Coordinator refreshed the two stale pilot-manifest strings (g3 equivalence, g5 trainer) — string-only, gates re-green. Named next step (not blocking): wire replay into `validate_row` + re-run `--full` against bench. Uncommitted, awaiting batch-commit. |
| 4 | JEF-49 | GM tickets: restore reduced surface (table validation + handlers). Append-only schema discipline applies. | QUEUED | — | |
| 5 | JEF-50 | Anticheat completeness: non-movement detectors + ban-bit policy reassessment + whatever implementation it calls for. Note: `Anticheat.*` rows are constructed dynamically in `mangosd/src/anticheat.rs`, so literal-absence is not proof. | QUEUED | — | |
| 6 | JEF-59 | G3 `IsSpellValid` full replay: generator replays `IsSpellValid` (or equivalence of the current derivation proven for all nine classes); record any inventory delta. | QUEUED | — | |

## Close-out (2026-12-01, all six slices verified)

- Full workspace gate `vmangos-rs/ci.sh` green (fmt, workspace clippy
  `-D warnings`, workspace build + tests; env-gated live suites skipped,
  none configured here). Hooks path `.githooks` confirmed.
- Batch-commit (central, scoped, no push): (1) `feat(scripts)` JEF-56 +
  JEF-59, (2) `feat(vmangos)` JEF-49 + JEF-50, (3) `docs` JEF-53 record +
  JEF-49 long-tail note + this coordination doc.
- Waiver impacts: runbook waiver 6 (anticheat/Warden/admin) now PARTIALLY
  narrowed — player ticket opcodes restored, 5/6 remaining anticheat
  detectors ported; still reduced: `.ticket` commands, assignment/
  escalation flows, toggle/status no-ops, clock sync, Warden, ban-writer
  (degrades to disconnect), PENDING_ACK_DELAY hook. Waiver 7
  (DynamicRespawn) stands permanently off. No migrations shipped this run
  (JEF-49 needed none). No secrets printed or recorded at any point.
- Named next steps (not blocking): wire `is_spell_valid_replay` into
  `validate_row`/derive + `--full` bench re-run (JEF-59); real-client
  smoke stays owner-side per runbook gates.

## Log

- 2026-12-01: coordination doc created; slice 1 (JEF-56) spawned as
  `epic45-slice1-jef56` (spark-builder, `muse-spark-1.3` high). Launch task
  confirmed delivered via `hc get` (task in child argv, status working).
  Sent one clarification: "commit IN-REPO" = write files in tree, do NOT git
  commit. Central verification: regen byte-identical (hashes
  `c37d522b…ca111`, `f75d90b1…e8619a2`), ruff + `cargo fmt --check` + clippy
  `-D warnings` clean, `cargo test -p mangosd -p mangos-bots` 237 passed /
  0 failed. Generators verified, uncommitted, awaiting batch-commit.
- 2026-12-01: slice 2 (JEF-53, closes JEF-51) spawned as
  `epic45-slice2-jef53` (ember-scout, `muse-ember-1.0` medium). Launch
  confirmed live via `hc get`. Central verification: doc
  `JEF-53-config-parity-tail.md` (~49 class-(3) keys, no secrets);
  fork defaults spot-checked (`World.cpp:473-495,978,1005-1014`); Rust
  reads confirmed (`lib.rs:716,757-763`); zero `DynamicRespawn` literals
  in `vmangos-rs/crates` (own grep); independent read-only SSH
  corroboration of decisive live keys (DynamicRespawn off,
  `Rate.XP.Kill=1.4`, `Rate.Reputation.LowLevel.Kill=0.2`,
  `Spell.EffectDelay=400`, OutdoorPvP enables) — exact match. No code
  changes, no gates triggered. JEF-53 + JEF-51 VERIFIED DONE.
- 2026-12-01: slice 3 (JEF-60) spawned as `epic45-slice3-jef60`
  (ember-scout, `muse-ember-1.0` medium). Central verification: no tracked
  files modified; `/tmp` dumps secret-free; committed boot figure
  (`Loaded 6051 trainer spells`) matches Rust replication 6051;
  `trainer_spells.rs:18-23` confirms the two recorded UNMODELED gates the
  child proved benign. JEF-60 VERIFIED DONE (equivalent, recorded in this
  doc; raw dumps remain in `/tmp`, key counts above).
- 2026-12-01: slice 4 (JEF-49) spawned as `epic45-slice4-jef49`
  (spark-builder, `muse-spark-1.3` high). Central verification: change set
  matches claim (2 new `ticket.rs` + 5 modified + additive doc note, no
  `vmangos/sql` touch); 20-col `TICKET_COLUMNS` confirmed, no secrets;
  reran fmt (clean), clippy `-D warnings` (clean), full files
  (25/25 + 123/123 + 27/27 + 3/3, exact match). JEF-49 VERIFIED DONE.
- 2026-12-01: slice 5 (JEF-50) spawned as `epic45-slice5-jef50`
  (spark-builder, `muse-spark-1.3` high). Central verification: change set
  is slice-4 hunks + 5 anticheat files (map.rs, motion.rs, xp.rs,
  anticheat.rs, world_actor.rs); reran fmt (clean), clippy `-D warnings`
  on mangosd+mangos-map+mangos-db (clean), full files (mangosd lib
  135/135, mangos-map lib 147/147, loopback 27/27, robustness 3/3 —
  exact match, slice-4 ticket test unregressed). Fork ban evidence
  corroborated (`WorldSession.cpp:1093-1122`, `World.cpp:1090`).
  JEF-50 VERIFIED DONE.
- 2026-12-01: slice 6 (JEF-59) spawned as `epic45-slice6-jef59`
  (spark-builder, `muse-spark-1.3` high). Launch confirmed live via
  `hc get`. Awaiting verification.
