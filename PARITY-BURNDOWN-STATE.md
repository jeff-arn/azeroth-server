# Parity burndown state — Lean Verification Pilot bug queue

Coordinator: hc terminal t19q (`parity-burndown`, child of t168). Parent: t168.
This file is the durable checklist. Update before every `hc wait`; re-read after
every wait and every /compact.

## Instance (launch task slots)

- Tracker queue: Linear team Jeff Arn (JEF), project P-JEF-11 Lean Verification
  Pilot. Queue = every Backlog pilot parity issue team-wide, including
  no-project items (adopted + project set by coordinator; parent-authorized).
  Exclude JEF-457 (expansion harness, not a bug). Open-data/host-exec
  remainders get triage verdicts, not forced fixes.
- Repo/branch/base: azeroth-server worktree
  `/Users/jeffarn/.herdr/worktrees/azeroth-server/lean-verification`,
  branch `lean-verification`, base `8dc5321ac578b6c058b97d9964154e3ae82323d9`
  (verified `git status` clean at start).
- Binding rules: AGENTS.md + .agents/rules (rust, testing, commits, security).
  C++ `vmangos/` is Tier-1 truth, read-only. Every fix = Rust + Lean
  model/theorems + goldens/traces + spec-mapping in one commit, with
  failing-then-passing proof (DRT must-trip before / green after, or a
  targeted test failing on old code).
- State location: this file (worktree root, committed in docs commits).
- Child templates: `evidence-slice` (read-only triage), `reproduction-worker`
  (runtime repro where needed), `design-impl` (fix writers),
  `review-verifier` (independent checks). Triage cap: 3 parallel
  (coordinator's reason: single shared checkout + cargo/Lean cache
  contention; writers strictly 1 at a time).
- Shared resources: this single working tree, the Lean gate, cargo. No client
  rig or atlas use unless first reported to parent as needing in-game
  judgment. Rig scheduling is coordinator-only and serial.
- Gates: baseline `bash lean/ci.sh` (elan bin on PATH), expect 16 GATE PASS
  lines + exit 0 at base. Per fix: targeted cargo tests + full `bash
  lean/ci.sh` + pre-commit hooks at commit. Issue-reproduction commands are
  per-issue (each triage drafts baseline + case + exact observable + evidence
  location + discriminating outcomes in advance).
- Oracle: VMaNGOS C++ in `vmangos/` (Tier-1 truth, read-only).
- Commits: Conventional Commits, project scopes (rust/docs/ci),
  tracker-agnostic (no JEF ids), one issue per commit unless triage proves a
  shared root. Coordinator owns local commits + Linear; never push (parent
  pushes at batch milestones).
- Escalation: NONE pre-authorized. No wonder-full anywhere. A slice stuck
  after two attempts on the same failure stops and is reported to parent.
- Batch 1 (task-mandated, after inventory): JEF-433, JEF-448, JEF-449,
  JEF-463 — triage each from bodies against current code at 8dc5321a.
- Intentional Rust-safer divergences (e.g. JEF-441, EXC-LOT-18 in JEF-483):
  verdict + parent gate before any close-as-intentional.

## Phase 0 inventory snapshot (all 90 read in full, comments checked)

Enumeration (3-way cross-check, all agree):
- P-JEF-11 Backlog list: 73 issues, minus JEF-457 (excluded) = 72.
- Team Backlog full list: same 73 + 18 no-project pilot issues + non-pilot
  issues from other projects (out of queue).
- EXC scan of docs/spec-mapping.md: every filed issue maps to its EXC/U-item;
  many named EXCs stay intentionally unfiled (kept exceptions, not bugs).

Queue total: 99 (72 project + 18 adopted no-project + 9 G1 filings
JEF-492..500). Zero comments on all 28 activity-checked issues (24 with
updatedAt > createdAt + Batch 1); the others have no activity since
filing.

### Per-seam groups

- SEVERE Batch 1 (4): JEF-433 (COE f32 bits), JEF-448 (DRV neg resist),
  JEF-449 (DRV vuln divisor), JEF-463 (REG food dead).
- Coefficients/proc (12): JEF-430,431,432,434,435,436,437,438,439,440,441
  (+433 in Batch 1). All no-project at adopt.
- Honor (4): JEF-423,424 (no-project) + JEF-488 (U-HON-4, no-project).
  (3 adopted; EXC-HON-14 confirmed under JEF-471 with no separate issue.)
- Derived stats (9): JEF-450,451,452,453,454,455,456 (+448,449 in Batch 1)
  + JEF-489 (U-DRV-3b), JEF-490 (U-DRV-4 witness).
- Regen (2): JEF-464,465 (+463 in Batch 1).
- Threat (12): JEF-388..398 (11) + JEF-487 (U-THR-3, no-project).
- Gating (13): JEF-405..416 (12 parity) + JEF-417 (coverage, future-seam).
- SRP (6): JEF-368..373. JEF-373 gated on host U-SRP-1 (droplet libssl).
- Opcode (3): JEF-380,381,382. JEF-381 architectural (per-class port).
- Combat (6): JEF-341..344 + JEF-478 (U1) + JEF-479 (U5 writers).
- Loot (11): JEF-355..360 (6) + JEF-361 (inconsistency) + JEF-362
  (divergence) + JEF-483 (U1 takes) + JEF-484 (U2 disenchant) + JEF-485
  (U4 reach floor).
- Cooldown/timer (6): JEF-472 (CD-U1), JEF-473 (TMR-U4), JEF-474 (TMR-U5),
  JEF-475 (TMR-U8 exploit-class), JEF-476 (U-R1), JEF-477 (U-R2).
- Aura (4): JEF-480 (U-AUR-1), JEF-481 (U-AUR-3), JEF-482 (U-AUR-4),
  JEF-486 (U-AUR-2 backstop).
- G1 timer/honor (9, filed 2026-12-14): swing JEF-492..496 (TMR-1,3,4,5,6),
  aura-duration JEF-497 (TMR-19+22), aura-refresh JEF-498 (TMR-21),
  death-aura JEF-499 (TMR-24), honor-AV JEF-500 (HON-14).

Count check: 4+12+3+9+2+2+12+13+6+3+6+11+6+4 = 93? No: Batch-1 four are
counted inside their seams above (433 in COE, 448/449 in DRV, 463 in REG).
Seam sums without double-count: COE 13 (incl 433), honor 3, DRV 11 (incl
448/449: 448,449,450,451,452,453,454,455,456,489,490), REG 3 (incl 463),
threat 12, gating 13, SRP 6, opcode 3, combat 6, loot 11, cd/timer 6,
aura 4 = 13+3+11+3+12+13+6+3+6+11+6+4 = 91. Minus JEF-457 excluded? 457 was
never in seams. Recount project items: 72 = ? COE-in-project: 0 (all 13
no-project? 433,430-432,434-441 = 13, all no-project). DRV in-project:
448,449,450,451,452,453,454,455,456 = 9; no-project: 489,490 = 2 (11).
REG in-project: 463,464,465 = 3. Honor in-project: 0; no-project: 423,424,488
= 3. Threat in-project: 388-398 = 11; no-project: 487 = 1 (12). Gating 13,
SRP 6, opcode 3, combat 6, loot 11, cd/timer 6, aura 4 — all in-project.
In-project total: 0+9+3+0+11+13+6+3+6+11+6+4 = 72. ✓
No-project total: 13+2+3+1 = wait COE 13 + DRV 2 + honor 3 + threat 1 = 19?
COE no-project: 430,431,432,433,434,435,436,437,438,439,440,441 = 12 (not
13). 12+2+3+1 = 18. ✓ Total 72+18 = 90. ✓

### Severity order

1. SEVERE Batch 1: 433, 448, 449, 463 (task order).
2. Exploit-class: JEF-475 (equip-swap on-use rotation unimpeded).
3. Masked-by-433 pair: JEF-434 (de-haste), JEF-435 (RANGED field) — fix
   after/with 433.
4. Live-witness tiny fixes: JEF-490 (entry 35013), JEF-481 (mask + fixture).
5. Multi-arm groups (each arm own commit per bodies): 452,453,454,455,456,
   464,465,405,408,409,410,482,483,392,398.
6. Transport close-vs-hang/shape (likely scope-gate; Rust arguably safer):
   370,371,380,382,368,369,372.
7. Architectural/future-seam (scope report before fix): 381 (queue classes),
   417 (unmodeled arm families, explicitly not current divergences),
   436 (CastItemCombatSpell wholly unmodeled — feature-scale),
   474 (next-swing queue — new slot), 484 (disenchant chain — new handler).
8. Intentional-safer gate before close: 441 (zero-divisor guard), 483
   EXC-LOT-18 arm (kept deviation; other 6 arms still fix), 356 (Rust
   stricter GO take gate — fix-or-keep), 424 (corrupt-data class).
9. Host/data-gated (verdict, don't force): 373 (U-SRP-1 droplet libssl),
   430/439/440 (U-COE-1 reachability scans), 416 (U-GAT-2 DBC scan),
   456-partial (U-DRV-1 spell 674, no spell DBC in worktree).
   NOTE: vmangos/sql ships in-tree (490 witness found there), so some scans
   may be doable without another machine — triage decides per issue.

### Shared roots / dependencies (triage must prove or retire)

- 433 -> 434,435 (masked by bits bug; order 433 first).
- 448 + 449: same vuln-arm neighborhood (damage.rs:2223-2254) but distinct
  fixes (clamp vs divisor level). Separate commits unless triage proves one.
- 452/EXC-DRV-5 vs 479: SAME locus (player.rs:1700-1704 sole writers,
  frozen post-materialize). Shared-root candidate — may merge to one commit
  with triage proof.
- 478 vs 486: fill-time (party/raid) vs execute-time backstop liveness.
  486 closes with evidence if 478's fix covers it.
- 485 vs 488: reach floor (1.5/endpoint) vs bounding radii; distinct
  sub-gaps per 488 body, shared distance neighborhood (motion/honor/xp).
- 490 refines 453/EXC-DRV-25 (live witness; 490 fix may close that arm).
- 472 vs 475: equip cooldown neighborhood (176 send vs 30s lockout).
- 476 vs 389: same death event, different tables (casts/GCD vs threat).
- 487 vs 397: same function (handle_threat_spells) — miss-gating vs
  positivity predicate; adjacent arms.
- 450 vs EXC-CBT-6 (penetration aura 123, unfiled standalone).
- 479 readers covered by EXC-CBT-10 (player-block-0); writers here.
- 477 touches W2b GCD-arm lines (cast.rs:382-391) — coordinate with CD seam
  pins; 473/476 touch cast/timer paths — same care.

### Proposed batches (parent approves beyond Batch 1)

- Batch 1 (mandated): 433, 448, 449, 463.
- Batch 2: 434, 435, 475, 490, 481.
- Batch 3 (COE seam): 430,431,432,436,437,438,439,440 (+441 gate).
- Batch 4 (DRV+REG groups): 450,451,452(+479?),453,454,455,456,464,465,489.
- Batch 5 (threat+gating): 388-398,487,405-416 (+417 scope report).
- Batch 6 (transport+misc): 368-373,380-382,341-344,478,479,472-477,
  480,482,483,484,485,486,355-362,423,424,488.

### Gaps (reported, not guessed)

- G1 RESOLVED 2026-12-14 (parent-ordered filing): timer candidates
  TMR-1,3,4,5,6,19,21,22,24 + EXC-HON-14 deduped against the 90 by
  g1-evidence (t19x) at bodies — ZERO covered by existing (474 distinct
  from TMR-4 per its body; 476 excludes TMR-24 per its body; TMR-5
  distinct locus from Done JEF-321; TMR-3 mechanism-disjoint from
  341..344 per coordinator full-body reads; HON-14 absent from
  423/424/488). Filed 9, all coordinator-verified Rust+C++ before
  filing: swing JEF-492 (TMR-1, architectural), JEF-493 (TMR-3),
  JEF-494 (TMR-4), JEF-495 (TMR-5), JEF-496 (TMR-6); aura
  JEF-497 (TMR-19+22 shared root), JEF-498 (TMR-21); death
  JEF-499 (TMR-24 two halves); honor JEF-500 (HON-14, GROUP arm
  only). Queue 90 -> 99 (+9). R1 (TMR-3 vs 341..344 direct check)
  closed by coordinator from full bodies already read.
- G2: many named EXCs stay unfiled by design (GCD/CD, TMR, CBT, AUR, LOT
  remainder, HON remainder, GAT-30/31/32 future seam). Not a gap per se —
  queue = filed issues. Listed so the cross-check is explicit.
- G3: launch-task "why" for triage cap 3 was coordinator-filled (single
  checkout + cache contention), not task-quoted. No blocking slot gaps.

## Baseline

- Gate: `export PATH="$HOME/.elan/bin:$PATH" && bash lean/ci.sh`, terminal
  t19r (`baseline-gate`), log /tmp/baseline-gate-base.log.
- Expect: 16 GATE PASS lines + exit 0 at base 8dc5321a.
- Result: PASS 2026-12-14 — 16/16 GATE PASS (leg1 sorry-grep over 78
  .lean files … leg16 regen mixed DRT), t19r exit 0, log
  /tmp/baseline-gate-base.log. No prerequisite failures.

## Loop checklist (update before every wait)

- Outstanding children: NONE (Batch 1 COMPLETE 4/4: 62be8b5d,
  f91f3ba8, 05fd90b7, 01249ef4; all triage + fix terminals killed; no
  live children remain).
  Parent review of f91f3ba8: PASS (golden multiset delta exact, pins
  flipped in place, 449 hygiene right); JEF-448 closure accepted pending
  parent Linear check.
  READY-idle: t19t/triage-448, t19v/triage-449, t19w/triage-463
  (t19x/g1-evidence killed per parent housekeeping: filings recorded,
  no follow-up pending). Parent review of 62be8b5d: PASS; JEF-433
  parent-verified Done. Queued: fix-448, fix-449, fix-463
  (serial, parent-approved order 433->448->449->463).
- Last-seen turns: fix-433 turn 1 READY (all gates green, report
  delivered). JEF-433 LANDED as 62be8b5d. Batch-1 runtime legs COMPLETE
  (4/4 red, exact predicted values, t19y removed): 433 got 1157234688 vs
  2000; 448 got -0.25 vs 0; 449 got -0.5 vs -1/6; 463 got 0 vs 5000.
  Verdicts posted to all 4 tracker issues; 433 fix comment posted and
  issue moved to Done. Tree: 2 probe files uncommitted (448/449 in
  damage.rs #[ignore]d, 463 in aura_stack_tests.rs #[ignore]d; 433 probe
  landed in 62be8b5d un-ignored as regression). JEF-448 LANDED as
  f91f3ba8 (fix comment posted, issue Done). HEAD f91f3ba8. Tree: 2 probe
  files uncommitted (449 in damage.rs #[ignore]d, byte-identical re-add
  post-commit, still red -0.5; 463 in aura_stack_tests.rs #[ignore]d).
  JEF-449 LANDED as 05fd90b7 (fix comment posted, issue Done). HEAD
  05fd90b7. Tree: state file + 463 probe (#[ignore]d) uncommitted.
  JEF-463 LANDED as 01249ef4 (fix comment posted with eat-emote aside
  disposition, issue Done). HEAD 01249ef4. Tree: state file only
  uncommitted; no probes pending. BATCH 1 DONE 4/4. Next: propose Batch 2
  to parent (must include the EXC-without-issue sweep per standing
  requirement) and await parent batch order before spawning triage.
  Parent review of 05fd90b7: PASS (multiset compares confirm both golden
  deltas; divisor + CBT-8 adjudication match parent body read). Standing
  Batch-2 requirement: proposal must include an EXC-without-issue sweep
  (named EXCs in spec-mapping with no tracker issue, deduped against the
  queue; EXC-CBT-2 is a known example with no Backlog issue) so
  owned-by-reference gaps cannot slip the queue.
  Fix-order notes: 448 fix MUST be faithful port (raw<0 and field>=0 ->
  0), not naive max(0): protects innate-vuln (C++ :619-628, JEF-490,
  rd-vuln goldens) and 449 scope. 448/449 confirmed distinct arms by
  both slices; separate commits stand. U3.3 outcome (433): 0->2000
  DROPPED, 0.0 unreachable (player.rs:717/:605, creature_template
  0 fix-up).
- Rig queue order: none yet (runtime triage legs scheduled after source
  triage Batch 1).
- Next: wait children; reconcile every return; spawn triage-463 on first
  completion; report Batch-1 verdicts + fix order to parent before any
  fixer (parent order).
- Tracker fix-ups done: project P-JEF-11 set on all 18 adopted no-project
  issues (423,424,430-441,487,488,489,490) 2026-12-14.

## Queue rows

Columns: issue | triage child / terminal | last turn | source verdict |
runtime verdict | fix child | commit | tracker state.
Verdicts: `-` = not started.

| issue | triage child / terminal | last turn | source verdict | runtime verdict | fix child | commit | tracker |
|-------|-------------------------|-----------|----------------|-----------------|-----------|--------|---------|
| JEF-433 | triage-433 / t19s (killed) | 1 READY | STILL-REPRODUCES proven claims 1-5 (procs.rs:1098/:1259 raw u32, Unit.h:421 float/pct, golden id 352 encodes bug, excCoe4 pin); claim 6 SPLIT (unit-test gap stands, suite no-coverage CONTRADICTED by bug-encoding DRT) | RED proven (probe 1157234688 vs 2000, t19y) | fix-433 / t19z (killed) | 62be8b5d fix(rust): decode PPM attack-time field as f32 ms (from_bits+as-u32, 0->2000 dropped per writer trace, Lean Ms model + fixed pins, goldens 350/351/352 flip, EXC-COE-4 closed); coord-verified: 5/5 probes, lean/ci.sh 16/16, must-trip [340..362] exact, hooks green | Done |
| JEF-448 | triage-448 / t19t (killed) | 1 READY | STILL-REPRODUCES proven all claims (unit_resistance:2247-2254 unclamped; C++ clamp :8029-8030 w/ vuln exception :8016; pen-only zeroing :613-616; amplify entry :1215/:1231; innate negatives DO amplify in C++ too). Fix shape: faithful port only. | RED proven (probe -0.25 vs 0, t19y) | fix-448 / t1b0 (killed) | f91f3ba8 fix(rust): patch-1.9 floor at read (raw<0+field>=0->0, innate passes); Lean unitResistance+rustResistanceRead clamp, excDrv3 fix pins, goldens id80 flip + id85 add +1 shift, EXC-DRV-3 closed; coord-verified: probes green, 449 still red -0.5, lean/ci.sh 16/16, hooks green | Done |
| JEF-449 | triage-449 / t19v (killed) | 1 READY | STILL-REPRODUCES proven (:2230 victim*5; C++ :622 caster via h:320; excDrv4 pins exist; :621 comment stale) | RED proven (probe -0.5 vs -1/6 + mirror, t19y) | fix-449 / t1b1 (killed) | 05fd90b7 fix(rust): vuln divisor victim->caster; Lean caster-skill rewire, excDrv4 replaced by victim-irrelevant, CBT-8 prose adjudicated, goldens id604 + 4 flips + 4 adds, EXC-DRV-4 closed; coord-verified: probes green both pairs, 448 intact, lean/ci.sh 16/16, hooks green | Done |
| JEF-463 | triage-463 / t19w (killed) | 1 READY | STILL-REPRODUCES proven (periodic list lacks 84; else-arm seeds 0; is_periodic lacks 84; guard :316; always-add Player.cpp:2429-2431; id 146 food=0). Claim 6 SPLIT (Unit.cpp:2431 citation wrong file). Stronger: ALL food dead incl reloaded. | RED proven (probe 0 vs 5000, t19y) | fix-463 / t1b2 (killed) | 01249ef4 fix(rust): MOD_REGEN both lists + 0->5000 at apply+reload, guard kept totality-only; Lean food arm + EXC-REG-1 fix pins, golden id146 +40, EXC-REG-1+U-REG-2 closed; coord-verified: 4/4 tests, 433/448/449 green, lean/ci.sh 16/16 (Timer 333), hooks green | Done |
| JEF-423 | - | - | - | - | - | - | Backlog |
| JEF-424 | - | - | - | - | - | - | Backlog |
| JEF-430 | - | - | - | - | - | - | Backlog |
| JEF-431 | - | - | - | - | - | - | Backlog |
| JEF-432 | - | - | - | - | - | - | Backlog |
| JEF-434 | - | - | - | - | - | - | Backlog |
| JEF-435 | - | - | - | - | - | - | Backlog |
| JEF-436 | - | - | - | - | - | - | Backlog |
| JEF-437 | - | - | - | - | - | - | Backlog |
| JEF-438 | - | - | - | - | - | - | Backlog |
| JEF-439 | - | - | - | - | - | - | Backlog |
| JEF-440 | - | - | - | - | - | - | Backlog |
| JEF-441 | - | - | - | - | - | - | Backlog |
| JEF-487 | - | - | - | - | - | - | Backlog |
| JEF-488 | - | - | - | - | - | - | Backlog |
| JEF-489 | - | - | - | - | - | - | Backlog |
| JEF-490 | - | - | - | - | - | - | Backlog |
| JEF-341 | - | - | - | - | - | - | Backlog |
| JEF-342 | - | - | - | - | - | - | Backlog |
| JEF-343 | - | - | - | - | - | - | Backlog |
| JEF-344 | - | - | - | - | - | - | Backlog |
| JEF-355 | - | - | - | - | - | - | Backlog |
| JEF-356 | - | - | - | - | - | - | Backlog |
| JEF-357 | - | - | - | - | - | - | Backlog |
| JEF-358 | - | - | - | - | - | - | Backlog |
| JEF-359 | - | - | - | - | - | - | Backlog |
| JEF-360 | - | - | - | - | - | - | Backlog |
| JEF-361 | - | - | - | - | - | - | Backlog |
| JEF-362 | - | - | - | - | - | - | Backlog |
| JEF-368 | - | - | - | - | - | - | Backlog |
| JEF-369 | - | - | - | - | - | - | Backlog |
| JEF-370 | - | - | - | - | - | - | Backlog |
| JEF-371 | - | - | - | - | - | - | Backlog |
| JEF-372 | - | - | - | - | - | - | Backlog |
| JEF-373 | - | - | - | - | - | - | Backlog |
| JEF-380 | - | - | - | - | - | - | Backlog |
| JEF-381 | - | - | - | - | - | - | Backlog |
| JEF-382 | - | - | - | - | - | - | Backlog |
| JEF-388 | - | - | - | - | - | - | Backlog |
| JEF-389 | - | - | - | - | - | - | Backlog |
| JEF-390 | - | - | - | - | - | - | Backlog |
| JEF-391 | - | - | - | - | - | - | Backlog |
| JEF-392 | - | - | - | - | - | - | Backlog |
| JEF-393 | - | - | - | - | - | - | Backlog |
| JEF-394 | - | - | - | - | - | - | Backlog |
| JEF-395 | - | - | - | - | - | - | Backlog |
| JEF-396 | - | - | - | - | - | - | Backlog |
| JEF-397 | - | - | - | - | - | - | Backlog |
| JEF-398 | - | - | - | - | - | - | Backlog |
| JEF-405 | - | - | - | - | - | - | Backlog |
| JEF-406 | - | - | - | - | - | - | Backlog |
| JEF-407 | - | - | - | - | - | - | Backlog |
| JEF-408 | - | - | - | - | - | - | Backlog |
| JEF-409 | - | - | - | - | - | - | Backlog |
| JEF-410 | - | - | - | - | - | - | Backlog |
| JEF-411 | - | - | - | - | - | - | Backlog |
| JEF-412 | - | - | - | - | - | - | Backlog |
| JEF-413 | - | - | - | - | - | - | Backlog |
| JEF-414 | - | - | - | - | - | - | Backlog |
| JEF-415 | - | - | - | - | - | - | Backlog |
| JEF-416 | - | - | - | - | - | - | Backlog |
| JEF-417 | - | - | - | - | - | - | Backlog |
| JEF-450 | - | - | - | - | - | - | Backlog |
| JEF-451 | - | - | - | - | - | - | Backlog |
| JEF-452 | - | - | - | - | - | - | Backlog |
| JEF-453 | - | - | - | - | - | - | Backlog |
| JEF-454 | - | - | - | - | - | - | Backlog |
| JEF-455 | - | - | - | - | - | - | Backlog |
| JEF-456 | - | - | - | - | - | - | Backlog |
| JEF-464 | - | - | - | - | - | - | Backlog |
| JEF-465 | - | - | - | - | - | - | Backlog |
| JEF-472 | - | - | - | - | - | - | Backlog |
| JEF-473 | - | - | - | - | - | - | Backlog |
| JEF-474 | - | - | - | - | - | - | Backlog |
| JEF-475 | - | - | - | - | - | - | Backlog |
| JEF-476 | - | - | - | - | - | - | Backlog |
| JEF-477 | - | - | - | - | - | - | Backlog |
| JEF-478 | - | - | - | - | - | - | Backlog |
| JEF-479 | - | - | - | - | - | - | Backlog |
| JEF-480 | - | - | - | - | - | - | Backlog |
| JEF-481 | - | - | - | - | - | - | Backlog |
| JEF-482 | - | - | - | - | - | - | Backlog |
| JEF-483 | - | - | - | - | - | - | Backlog |
| JEF-484 | - | - | - | - | - | - | Backlog |
| JEF-485 | - | - | - | - | - | - | Backlog |
| JEF-486 | - | - | - | - | - | - | Backlog |
| JEF-492 | g1-evidence / t19x | 0 READY | NEW (G1 filing, TMR-1 swing; triage pending) | - | - | - | Backlog |
| JEF-493 | g1-evidence / t19x | 0 READY | NEW (G1 filing, TMR-3 swing; triage pending) | - | - | - | Backlog |
| JEF-494 | g1-evidence / t19x | 0 READY | NEW (G1 filing, TMR-4 swing; triage pending) | - | - | - | Backlog |
| JEF-495 | g1-evidence / t19x | 0 READY | NEW (G1 filing, TMR-5 swing; triage pending) | - | - | - | Backlog |
| JEF-496 | g1-evidence / t19x | 0 READY | NEW (G1 filing, TMR-6 swing; triage pending) | - | - | - | Backlog |
| JEF-497 | g1-evidence / t19x | 0 READY | NEW (G1 filing, TMR-19+22 aura; triage pending) | - | - | - | Backlog |
| JEF-498 | g1-evidence / t19x | 0 READY | NEW (G1 filing, TMR-21 aura; triage pending) | - | - | - | Backlog |
| JEF-499 | g1-evidence / t19x | 0 READY | NEW (G1 filing, TMR-24 death; triage pending) | - | - | - | Backlog |
| JEF-500 | g1-evidence / t19x | 0 READY | NEW (G1 filing, HON-14 honor; triage pending) | - | - | - | Backlog |
