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

Queue total: 161 rows (99 Phase-0/G1 + JEF-501 eat-emote + 59 sweep
filings JEF-502..560 + 2 Batch-2 triage splits JEF-561/562). Open: 153
(8 done: 433/448/449/463/475/434/435/490). Zero comments
on all 28 activity-checked issues at Phase 0 (24 with updatedAt >
createdAt + Batch 1); the others have no activity since filing.
Sweep delta (2026-12-15, parent-ordered EXC-without-issue sweep t1b3):
242 EXCs enumerated; 94 covered; 87 claimed gaps + 50 ambiguous
adjudicated by coordinator at bodies/Linear into 59 filings (94 EXCs)
+ 16 keeps (see By-design kept section); 38 ambiguous resolved to
covered via group-issue bodies (DRV 450-456, REG 464-465).

### Per-seam groups

- SEVERE Batch 1 (4): JEF-433 (COE f32 bits), JEF-448 (DRV neg resist),
  JEF-449 (DRV vuln divisor), JEF-463 (REG food dead).
- Coefficients/proc (12): JEF-430,431,432,434,435,436,437,438,439,440,441
  (+433 in Batch 1). All no-project at adopt.
- Honor (4): JEF-423,424 (no-project) + JEF-488 (U-HON-4, no-project).
  (3 adopted; HON-14 now JEF-500 via G1 — stale "no separate issue" note
  corrected per sweep caveat 7.)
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
- Sweep CBT (19, filed 2026-12-15): JEF-502 (CBT-1 skill), 503 (CBT-2 boss),
  504 (CBT-3/4 white), 505 (CBT-5 spellcrit), 506 (CBT-6 pen123),
  507 (CBT-7 meleespell), 508 (CBT-8 autohit), 509 (CBT-9 evade),
  510 (CBT-10 avoid), 511 (CBT-11 victimcrit), 512 (CBT-12 elemblock),
  513 (CBT-13 crush), 514 (CBT-14 positivity), 515 (CBT-15 GOreflect),
  516 (CBT-16 float), 517 (CBT-17 holyread), 518 (CBT-18 mech),
  519 (CBT-19 wskill), 520 (CBT-20 virtfit).
- Sweep HON (10): JEF-521 (HON-1/18 eligibility), 522 (HON-3 grpsize),
  523 (HON-5 rounding), 524 (HON-6 kills), 525 (HON-7 BGbonus),
  526 (HON-9 weekly), 527 (HON-10 pvpcredit), 528 (HON-11 lvl255 low),
  529 (HON-13 logsink low), 530 (HON-15 questhonor).
- Sweep AUR (11): JEF-531 (AUR-1 dose), 532 (AUR-2/4/5 refresh),
  533 (AUR-3/7/9 coexist), 534 (AUR-6/8/10/13 excldata),
  535 (AUR-11/12/18 veto), 536 (AUR-14/15/16/17/19 skips),
  537 (AUR-20/21 narrow), 538 (AUR-22/24/26 funnel), 539 (AUR-23 slots),
  540 (AUR-25 single), 541 (AUR-27 dispelorder).
- Sweep TMR (9): JEF-542 (TMR-2 separation), 543 (TMR-7/8 swinggate),
  544 (TMR-9/10/11/12 casttime), 545 (TMR-13 charges), 546 (TMR-14 rhaste),
  547 (TMR-15/16/17 channel), 548 (TMR-18/20/23 ticktime),
  549 (TMR-25/26 duration), 550 (TMR-27 combo).
- Sweep LOT (6): JEF-551 (LOT-8/12/14 elig), 552 (LOT-9 ghost),
  553 (LOT-10/11 packets), 554 (LOT-13 GOtiming), 555 (LOT-15 opcode),
  556 (LOT-17 RR).
- Sweep CD (4): JEF-557 (GCD-2/3/4/6), 558 (CD-5/8/10), 559 (GATE-7),
  560 (GATE-11).
- Eat emote (1): JEF-501 (cosmetic, 463 aside).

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
- Batch 2 LANDED (order 475,434,435,490): 82325643, b4e3fbd1,
  09c2f75c, fd2410a8 + rider 5c2d5530; pushed. 481 deferred again.
- Batch 3 PROPOSED (parent approval pending; no triage spawned):
  481 + 452 (all six arms DRV-5/6/13/14/15/28) + 479
  (shared root w/ DRV-5, maybe DRV-6/13; triage proves merge-or-split).
  ~7-8 commits. Behind: 453 (7 arms; DRV-25 closed by 490),
  454, 455, 456, pairs 478+486 / 485+488, sweep-severe (CBT-6, AUR-23).
- Later sketch (Phase-0 order, placement TBD): COE seam
  430,431,432,436,437,438,439,440 (+441 gate).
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

- Outstanding children: t1b4/triage-475, t1b5/triage-434-435,
  t1b6/triage-490 (evidence-slice, cap 3/3; t1b3 killed per condition e).
  Batch 2 APPROVED in order 475->434->435->490 with conditions a-f.
  Batch 1
  COMPLETE 4/4 + pushed (remote = 6c6d7033, parent-verified); all
  Batch-1 terminals killed. Queue: 100 rows (99 + JEF-501 eat-emote,
  parent-ordered filing); open = 96 (4 done). Parent decisions
  recorded: (1) eat-emote filed as JEF-501; (2) EXC-without-issue sweep
  runs NOW as its own read-only slice before Batch-2 triage; then
  Batch-2 proposal + wait for approval (no fixer spawns until approved).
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
  SWEEP DONE 2026-12-15 (t1b3 READY, held): 242 EXCs -> 59 filings
  JEF-502..560 (94 EXCs) + 16 keeps (By-design section) + 38 ambiguous
  resolved covered via 450-456/464-465 bodies; 12 ambiguous filed
  (CBT-5/7/10/11/12/13/14/16/17, HON-5/6/10). Queue now 159 rows, 155
  open. G2 blanket SUPERSEDED by per-EXC adjudication (parent-ordered).
  Next: send Batch-2 proposal to parent and WAIT for approval; no triage
  or fixer spawns until approved.
  Fix-order notes: 448 fix MUST be faithful port (raw<0 and field>=0 ->
  0), not naive max(0): protects innate-vuln (C++ :619-628, JEF-490,
  rd-vuln goldens) and 449 scope. 448/449 confirmed distinct arms by
  both slices; separate commits stand. U3.3 outcome (433): 0->2000
  DROPPED, 0.0 unreachable (player.rs:717/:605, creature_template
  0 fix-up).
- Rig queue order: none yet (runtime triage legs scheduled after source
  triage Batch 1).
- Next: Batch-2 proposal sent; WAIT for parent approval. No spawns until
  approved. On approval: spawn Batch-2 source triage per approved order
  (cap 3), then runtime legs, verdicts, serial fixes.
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
| JEF-434 | triage-434-435 / t1b5 | 1 READY | STILL-REPRODUCES proven (no /pct at :1265-1278, doc defers; writer keeps fields hasted :503-523; in-tree pattern :2782-2799; 433 unmasked) | RED confirmed then GREEN (3000/1.5 headline; 1999 fidelity pin executable) | fix-434 / t1bg (design-impl) | b4e3fbd1 | Done |
| JEF-435 | triage-434-435 / t1b5 | 1 READY | STILL-REPRODUCES proven (RANGED->mainhand :1267-1271; end-to-end flow read; C++ :421 +2 offset; U-COE-3 sub-claim retired by triage) | RED confirmed then GREEN (2800; DRT 348/349 must-trip + flip) | fix-435 / t1bm (design-impl) | 09c2f75c | Done |
| JEF-436 | - | - | - | - | - | - | Backlog |
| JEF-437 | - | - | - | - | - | - | Backlog |
| JEF-438 | - | - | - | - | - | - | Backlog |
| JEF-439 | - | - | - | - | - | - | Backlog |
| JEF-440 | - | - | - | - | - | - | Backlog |
| JEF-441 | - | - | - | - | - | - | Backlog |
| JEF-487 | - | - | - | - | - | - | Backlog |
| JEF-488 | - | - | - | - | - | - | Backlog |
| JEF-489 | - | - | - | - | - | - | Backlog |
| JEF-490 | triage-490 / t1b6 | 1 READY | STILL-REPRODUCES proven C1-C5,C7 (witness 35013 holy-100; C++ HOLY arm :744-753; Rust passthrough :918/:945-952; amplified-holy chain; blast-radius mechanism); C6 fix-shape Lean list CORRECTED (CreatureStats/DerivedTheorems, not Mitigation; no goldens move). Cond-d: create vs read loci distinct (proven); no-448-golden-moves proven (DRTs template-free, coord-verified) | RED confirmed then GREEN (field 0, chance 0; zero golden moves) | fix-490 / t1bp (design-impl) | fd2410a8 | Done |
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
| JEF-475 | triage-475 / t1b4 | 1 READY | STILL-REPRODUCES claims 1/3/4 (equip_apply move+bind only :1272-1284, zero cooldown refs; no NO_EQUIP_COOLDOWN; 176 never emitted; cast gate unseeded); claim 2 SPLIT — C++ RESETS swapped weapon hand in combat (Player.cpp:7086-7091, 1.7.0 rule, coord-verified), Rust never resets => NEW defect to file; weaponChangeTimer throttle absent in Rust (zero refs, coord-verified) => NEW defect to file. Cond-c: blast radius bounded (Map.cooldowns + add_cooldowns forced exact match; C++ coverage = all slots/classes, ON_USE-only, 0x80 exempt, login exempt). Fix scope: 475 = 30s lockout store+gate ONLY; 176 send stays JEF-472 (residual) | RED confirmed: probe_475 equip lands, no cooldown entry; GREEN after | fix-475 / t1bb (design-impl) | 82325643 | Done |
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
| JEF-501 | coordinator-filed (parent order) | - | NEW (eat-emote aside from 463 fix; 84 ticks into default no-op; C++ emote arm :6211-6217; triage pending) | - | - | - | Backlog |
| JEF-502 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, CBT-1 skill system; triage pending) | - | - | - | Backlog |
| JEF-503 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, CBT-2 boss miss; triage pending) | - | - | - | Backlog |
| JEF-504 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, CBT-3/4 white 2 arms; triage pending) | - | - | - | Backlog |
| JEF-505 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, CBT-5 spellcrit; triage pending) | - | - | - | Backlog |
| JEF-506 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, CBT-6 pen123 resist; triage pending) | - | - | - | Backlog |
| JEF-507 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, CBT-7 meleespell; triage pending) | - | - | - | Backlog |
| JEF-508 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, CBT-8 autohit; triage pending) | - | - | - | Backlog |
| JEF-509 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, CBT-9 evade; triage pending) | - | - | - | Backlog |
| JEF-510 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, CBT-10 avoid; triage pending) | - | - | - | Backlog |
| JEF-511 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, CBT-11 victimcrit; triage pending) | - | - | - | Backlog |
| JEF-512 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, CBT-12 elemblock; triage pending) | - | - | - | Backlog |
| JEF-513 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, CBT-13 crush; triage pending) | - | - | - | Backlog |
| JEF-514 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, CBT-14 positivity; triage pending) | - | - | - | Backlog |
| JEF-515 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, CBT-15 GOreflect; triage pending) | - | - | - | Backlog |
| JEF-516 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, CBT-16 float; triage pending) | - | - | - | Backlog |
| JEF-517 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, CBT-17 holyread; triage pending) | - | - | - | Backlog |
| JEF-518 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, CBT-18 mech; triage pending) | - | - | - | Backlog |
| JEF-519 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, CBT-19 wskill; triage pending) | - | - | - | Backlog |
| JEF-520 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, CBT-20 virtfit; triage pending) | - | - | - | Backlog |
| JEF-521 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, HON-1/18 eligibility 2 arms; triage pending) | - | - | - | Backlog |
| JEF-522 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, HON-3 grpsize; triage pending) | - | - | - | Backlog |
| JEF-523 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, HON-5 rounding; triage pending) | - | - | - | Backlog |
| JEF-524 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, HON-6 kills; triage pending) | - | - | - | Backlog |
| JEF-525 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, HON-7 BGbonus; triage pending) | - | - | - | Backlog |
| JEF-526 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, HON-9 weekly; triage pending) | - | - | - | Backlog |
| JEF-527 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, HON-10 pvpcredit; triage pending) | - | - | - | Backlog |
| JEF-528 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, HON-11 lvl255 low; triage pending) | - | - | - | Backlog |
| JEF-529 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, HON-13 logsink low; triage pending) | - | - | - | Backlog |
| JEF-530 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, HON-15 questhonor; triage pending) | - | - | - | Backlog |
| JEF-531 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, AUR-1 dose; triage pending) | - | - | - | Backlog |
| JEF-532 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, AUR-2/4/5 refresh 3 arms; triage pending) | - | - | - | Backlog |
| JEF-533 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, AUR-3/7/9 coexist 3 arms; triage pending) | - | - | - | Backlog |
| JEF-534 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, AUR-6/8/10/13 excldata 4 arms; triage pending) | - | - | - | Backlog |
| JEF-535 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, AUR-11/12/18 veto 3 arms; triage pending) | - | - | - | Backlog |
| JEF-536 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, AUR-14/15/16/17/19 skips 5 arms; triage pending) | - | - | - | Backlog |
| JEF-537 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, AUR-20/21 narrow 2 arms; triage pending) | - | - | - | Backlog |
| JEF-538 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, AUR-22/24/26 funnel 3 arms; triage pending) | - | - | - | Backlog |
| JEF-539 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, AUR-23 slots; triage pending) | - | - | - | Backlog |
| JEF-540 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, AUR-25 single; triage pending) | - | - | - | Backlog |
| JEF-541 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, AUR-27 dispelorder; triage pending) | - | - | - | Backlog |
| JEF-542 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, TMR-2 separation; triage pending) | - | - | - | Backlog |
| JEF-543 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, TMR-7/8 swinggate 2 arms; triage pending) | - | - | - | Backlog |
| JEF-544 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, TMR-9/10/11/12 casttime 4 arms; triage pending) | - | - | - | Backlog |
| JEF-545 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, TMR-13 charges; triage pending) | - | - | - | Backlog |
| JEF-546 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, TMR-14 rhaste; triage pending) | - | - | - | Backlog |
| JEF-547 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, TMR-15/16/17 channel 3 arms; triage pending) | - | - | - | Backlog |
| JEF-548 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, TMR-18/20/23 ticktime 3 arms; triage pending) | - | - | - | Backlog |
| JEF-549 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, TMR-25/26 duration 2 arms; triage pending) | - | - | - | Backlog |
| JEF-550 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, TMR-27 combo; triage pending) | - | - | - | Backlog |
| JEF-551 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, LOT-8/12/14 elig 3 arms; triage pending) | - | - | - | Backlog |
| JEF-552 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, LOT-9 ghost; triage pending) | - | - | - | Backlog |
| JEF-553 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, LOT-10/11 packets 2 arms; triage pending) | - | - | - | Backlog |
| JEF-554 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, LOT-13 GOtiming; triage pending) | - | - | - | Backlog |
| JEF-555 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, LOT-15 opcode; triage pending) | - | - | - | Backlog |
| JEF-556 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, LOT-17 RR; triage pending) | - | - | - | Backlog |
| JEF-557 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, GCD-2/3/4/6 4 arms; triage pending) | - | - | - | Backlog |
| JEF-558 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, CD-5/8/10 3 arms; triage pending) | - | - | - | Backlog |
| JEF-559 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, GATE-7 DONT_REPORT; triage pending) | - | - | - | Backlog |
| JEF-560 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, GATE-11 gatescope; triage pending) | - | - | - | Backlog |
| JEF-561 | triage-475 / t1b4 (split) | 1 proven | NEW (weapon-swap swing reset; C++ :7086-7091 RESET_ATTACK_TIME; Rust never resets; deduped vs 492-496/543) | - (split of 475 triage) | - | - | Backlog |
| JEF-562 | triage-475 / t1b4 (split) | 1 proven | NEW (weaponChangeTimer throttle; C++ :9658/:10286-10308/:1203-1209; Rust zero refs; 308 send stays 472) | - (split of 475 triage) | - | - | Backlog |

## By-design kept exceptions (no issue, one line each)

Sweep-adjudicated 2026-12-15 (parent-ordered): open EXCs that will never
be filed. Overturnable by parent only; a fix slice must never pick these
up without a Batch proposal naming them.

- EXC-COE-11: GM-cheat substrate, zero Rust counterpart, no production path (spec-mapping U-COE-4).
- EXC-THR-19: NaN-only divergence, no in-crate NaN source, verdict-only (U-THR-1).
- EXC-OPC-1: faithful (C++ log commented out, WorldSession.cpp:270-278).
- EXC-OPC-2: faithful (C++ silent drop, WorldSession.cpp:474-479).
- EXC-OPC-3: faithful (C++ silent drop, WorldSession.cpp:480-484).
- EXC-OPC-4: dead arm, unreachable, proven zero in theorems.
- EXC-LOT-3: C++ hash-order nondeterministic, Rust deterministically lowest-low-wins; unreproducible oracle (judgment call).
- EXC-LOT-16: full-loot release representationally equivalent, no observable divergence (judgment call).
- EXC-CD-9: Rust post-mod .max(0.0) strictly safer than C++ (no floor there).
- EXC-HON-12: HCR float formatting cosmetic, out of scope (judgment call).
- EXC-HON-20: IDEAL-class float idealization, never parity (judgment call).
- EXC-HON-4: C++ performs i=0 OOB read; Rust guards — never replicate OOB (Rust-safer keep, 441 class).
- EXC-HON-8: C++ unstable standings sort + hash feed order; unreproducible oracle, Rust stable (judgment call).
- EXC-HON-16: GM honor add; no GM command substrate in Rust at all, no production path (COE-11 class).
- EXC-HON-17: scheduled auto-restart log-only; ops scope, not game parity (judgment call).
- EXC-HON-19: corrupt-race team hardcoded; U-HON-3 verdict diverges by design on corrupt arms.
