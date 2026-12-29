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

Queue total: 162 rows (99 Phase-0/G1 + JEF-501 eat-emote + 59 sweep
filings JEF-502..560 + 2 Batch-2 triage splits JEF-561/562 + JEF-563
offhand-shield gap found in Batch-3 legs). Open: 151 (Batch-3 closed
481 + 479 + 452; 11 done total)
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
- 479 readers: EXC-CBT-10 label CORRECTED 2026-12-15 (CBT-10 = creature
  avoidances, filed as JEF-510; player-block-0 reader is DRV-6, filed as
  JEF-452 arm + this issue's writer half). Writers here.
- 477 touches W2b GCD-arm lines (cast.rs:382-391) — coordinate with CD seam
  pins; 473/476 touch cast/timer paths — same care.

### Proposed batches (parent approves beyond Batch 1)

- Batch 1 (mandated): 433, 448, 449, 463.
- Batch 2: 434, 435, 475, 490, 481.
- Batch 2 LANDED (order 475,434,435,490): 82325643, b4e3fbd1,
  09c2f75c, fd2410a8 + rider 5c2d5530; pushed. 481 deferred again.
- Batch 3 APPROVED: 481 first, then the 452 run (DRV-5,6,13,14,15,28
  - one commit per arm) with 479 woven at its proven overlap.
  Triage COMPLETE 3/3 (t1bq/t1br/t1bs READY); runtime legs COMPLETE
  (6 probes RED-correct + DRV-14 no-probe disposition); verdicts
  posted to 481/452/479; awaiting parent GO before any fixer spawn.
  Overlap adjudicated: DRV-5+479 MERGE (same writers+fix); DRV-6
  writer rides 479-commit, reader+gating own commit; DRV-13 SPLIT
  shared-seam; DRV-14/15/28 disjoint SPLIT.
  ~7-8 commits. Behind: 453 (7 arms; DRV-25 closed by 490),
  454, 455, 456, pairs 478+486 / 485+488, sweep-severe (CBT-6, AUR-23).
- Batch 4 APPROVED + triage/runtime COMPLETE 7/7 (verdicts posted,
  awaiting parent GO before any fixer): 506, 539, 486, 478, 485,
  488, 563 — 7 commits. Adjudicated: 478+486 SPLIT-ORDERED
  (486 first; merge condition fails w/ locus proof); 485+488 SPLIT
  (convergent, default holds, no merge sought); 506 vs 450 SPLIT
  (shared atom = 123 const only). Scope Qs with parent: 478
  backstop home (new issue recommended) + GO-caster 2nd divergence;
  539 IsNeedVisibleSlot fold-vs-separate; 563 Lean greenfield-or-defer;
  485-F5a pre-filing listing. Behind: 453 (7 arms), 454, 455,
  456, COE seam, rest of sweep.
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

- Outstanding children: t1c2/triage-506, t1c3/triage-539,
  t1c4/triage-478, t1c5/triage-486, t1c6/triage-485, t1c7/triage-488,
  t1c8/triage-563 (evidence-slice, all READY turn 1, held for fixer
  follow-up until their fixes land). Batch 4 APPROVED: 506, 539,
  478+486, 485+488, 563; conditions 1-2. Batch 3 DONE 7/7 + pushed
  (remote = 5fb2ed40, parent-verified); all Batch-3 terminals killed.
  Queue: 162 rows (151 open, 11 done). Verdicts posted to all 7
  Batch-4 issues; overlap adjudicated (478+486 SPLIT-ORDERED 486
  first; 485+488 SPLIT convergent; 506/450 SPLIT). Scope Qs with
  parent: 478 backstop home + GO-caster divergence; 539 alloc gate;
  563 Lean greenfield-or-defer; 485-F5a pre-filing listing.
- Last-seen turns: Batch-4 source triage 7/7 READY 2026-12-15
  (all reported turn 1). Batch-4 runtime legs COMPLETE (7/7):
  506 pen ignored 0.25000003 vs 0.125 + 448/449/490 pins green;
  539 overflow 33 + 17 holders; 478 dead excluded; 486 holder lands
  on dead; 485 raw 0.5 un-floored; 488 74.3+0.389 reads outside;
  563 Err(14) vs Ok(16). Tree: state file + 4 probe files
  uncommitted (damage.rs 506 #[ignore]d; aura.rs 478/486/539x2
  #[ignore]d; target_select_tests.rs 485/488 #[ignore]d; ai.rs 563
  #[ignore]d) for fixer adoption; rustfmt-clean. HEAD aecc5ed0.
- Rig queue order: Batch-4 legs done (serial coordinator runs).
  No legs pending.
- Next: AWAIT parent GO on Batch-4 fixes (verdicts + adjudication +
  scope Qs reported). On GO: spawn fix-506 first (design-impl,
  serial writer; adopts only probe_506; siblings stay #[ignore]d +
  RED). Then 539, 486, 478 (gated on backstop ruling), 485, 488,
  563. Per landing: verify diff + gates, commit one issue per
  commit, post tracker update, report to parent. Fix-order notes:
  478-fill must not land before 486 (+ backstop home decided);
  485 fix is doc-only on Lean (F1 cite); 488 expands to 6 sites;
  563 needs a new spec-mapping row + Lean greenfield-or-defer ruling.
  (field or save round-trip), red observed before the store exists.
  Parent pins (67096936 review PASS): (1) Derived census in BOTH
  living cites, kept current by every Derived-touching commit
  (currently 375 after db20c7ce). (2) DRV-13 acceptance: ALL
  update_combat_percentages call sites receive real PctAuraTotals;
  report enumerates call sites by grep — pinned in the t1by brief.
  Parent review of db20c7ce: PASS (cites at 375, gated read faithful).
  Parent review of 6ba648e8: PASS (acceptance grep-verified, cites at
  382; coordinator spec repair accepted when named). Rider process
  settled: one line per landing report naming carried ignored probes.
  DRV-14 fixer SPAWNED (fix-drv14 / t1bz) then HELD at red-leg-only:
  STOP-AND-REPORT verified by coordinator — live INT read is
  from_bits on INT words (damage.rs:2587) vs C++ float(u32) (Unit.h:390)
  + Rust Unit::stat; spell fixtures mask with float-bits; same wart in
  ai.rs:2755 (DRV-15 fn) + mangosd stats_row save columns. Scope report
  sent to parent; RULING received: B-narrow APPROVED (oracle-true
  values + store architecture; same-values retired) with 4 conditions
  (per-seam golden impact + must-trip on flips; TWO red legs incl
  raw-int-planted roll leg; 2755 rides DRV-15 brief; name read
  correction at Lean defs + fixed-in-slice finding). Slice RESUMED
  (t1bz, killed). DRV-14 LANDED 6c9bd431 (B-narrow, +6 thms Derived
  ->388, EXC-DRV-14 closed, zero golden flips). DRV-15 fixer SPAWNED
  (fix-drv15 / t1c0, killed). DRV-15 LANDED 51b0673f (parent PASS).
  DRV-28 LANDED a19f0b7a (fix-drv28 / t1c1, killed; triage-452 / t1br
  killed — no follow-up pending). JEF-452 CLOSED with six-arm evidence.
  BATCH 3 DONE 7/7 + pushed (remote 5fb2ed40, parent-verified).
  Queue 162 rows / 151 open.
- Parent GO received on Batch-4 fixes with 4 rulings (Q1 new backstop
  issue joins batch after 486/before 478, GO-caster stays named residual
  on 478, cast.rs exception inside 478 fix; Q2 fold need-slot gate
  minimally into 539; Q3 563 greenfield mini-model approved, DRT iff
  cheap else NOT-diffed; Q4 F5a filed now as Batch-5 candidate).
  Fix-506 SPAWNED (t1c9, serial writer). Fix order:
  506->539->486->564->478->485->488->563. Queue now 165 rows:
  +JEF-564 (backstop, Batch 4, Done) +JEF-565 (F5a, Batch 5)
  +JEF-566 (anticheat formula, Batch 5) +JEF-567 filed-as-duplicate
  of JEF-566 (coord misfile, same site+bite; closed Duplicate same day).
  Batch-4 fixes 8/8 LANDED (506/539/486/564/478/485/488/563 Done).
  Queue now 166 rows (147 open, 19 done). Batch-4 closeout: pushed
  17de2c3a (parent-verified). Batch-5 SPLIT APPROVED: 5a = JEF-453
  (7 arms) + JEF-565 + JEF-566; 5b = 454+455+456 triaged after the
  5a push. 5a triage SPAWNED (t1cw/triage-453 7-arm table, t1cx/565,
  t1cy/566, cap 3, base 17de2c3a, tree clean). 3/3 READY collected
  (566 + 565 via history-read silent finishes, 453 via message):
  453 all 7 arms STILL-REPRODUCES proven + DRV-25 pet-path residual
  found (needs adjudication: ride DRV-8 vs separate vs reopen-490);
  565 NEEDS-SCOPE-REPORT (arm defensive-dead both stacks; close vs
  3-line hardening) + 2 asides (leeway bonus, GetAttackDistance);
  566 arm (b) STILL-REPRODUCES shape-only (delta 1.5 = 1.333 + 0.167),
  arm (a) settled, cadence-port scope Q. Next: coordinator runtime
  red legs COMPLETE: 10 new probes RED with predicted values
  (f5 x4: 7/8/9/25pet; s9x2 x2: 20/21; f3 x2: 29/30b; player.rs 30a;
  target_select 565-mechanism) + live probe_485 GREEN as the 566
  red leg. Verdicts posted to 453/565/566. Parent GO with rulings:
  Q1 25pet separate commit after DRV-8 (evidence on 453, x-note on
  490; batch = 10 commits); Q2 565 option (b) 3-line hardening with
  function-level pin; Q3 566 formula-only + cadence FILED as JEF-568;
  Q4 asides FILED as JEF-569 (leeway) + JEF-570 (attack_distance).
  Queue now 169 rows. Fix order: 30->29->8->25pet->9->20->21->7->
  566->565. 5a fixes 2/10 landed: DRV-30 039f37a6 (HP gate +
  pet sync; parent PASS) + DRV-29 d5e8cf95 (hunter happiness
  x1.25/x0.75; coord-verified: RED quoted, 3/3 legs green, 7/7
  siblings RED, axioms all-triple by capture, independent gate
  16/16; carries 7 ignored riders) + DRV-8 d5a8fc4e (pet AP
  2*str-20/416; coord-verified: oracle ranged-no-op read at
  bodies, 3/3 legs green, 6/6 siblings RED, axioms 1free+2propext
  by capture, independent gate 16/16; f5 siblings excluded +
  re-added RED) + DRV-25pet 1fca0ee8 (pet holy force; coord-verified:
  2/2 legs green, 5/5 siblings RED at predicted values, axioms
  1triple+2pq by capture, independent gate 16/16; siblings
  excluded + re-added RED). 5a fixes 4/10 landed. Fix-DRV-9
  READY (t1d8): coord-verified (unit.rs extraction pure,
  reconcile-with-memory justified by incremental aura dispatch
  aura.rs:326-340, class source unit.class() byte, tame residual
  VACUOUS — pet_kind set only in init_pet_stats_for_level,
  tame spawns fresh; RED quoted [0,0], 3/3 legs green, 4/4
  siblings RED + vmap bench, axioms 4x triple by capture).
  Independent gate t1d9 green 16/16 (Derived 421/421); committed
  e4ec46bb (hooks green incl full lean/ci.sh; f5 split: drv9
  hunks in, drv7 probe excluded + re-added RED). 5a fixes 5/10
  landed. Parent PASS on e4ec46bb. Approved rider on DRV-20
  commit: ci.sh Loot header comment 254->255. Fix-DRV-20
  READY (t1db, harvested from history, no hc message):
  coord-verified (0x00200000 bit + class-byte-0 + IN_COMBAT
  dup precedent at bodies; RED quoted 1.29; 3/3 legs green;
  3/3 siblings RED + vmap bench; axioms 4x triple by capture).
  Coord doc riders: -29/-30 exception-list closures (both
  landed earlier, list left stale). Loot rider applied by
  fixer in-diff. Independent gate t1dc green 16/16 (Derived
  425/425); committed 296d06d2 (hook hit known loopback
  flake 71/1 twice, then green; manual workspace 122/0 in
  between; s9x2 split: drv20 in, drv21 excluded + re-added
  RED). 5a fixes 6/10 landed. Parent PASS on 296d06d2.
  Fix-DRV-21 spawned (t1dd). Fix-DRV-21 READY (t1dd):
  coord-verified (total_attack_power(0) exact oracle shape
  incl floor-then-scale; probe-threshold finding accepted:
  1.4x unpassable through 30pct damping, corrected x1.15
  bracket; RED quoted both; 2/2 legs green; 2/2 siblings
  RED + vmap bench; new thm triple by capture). No s9x2
  split needed (drv21-only hunk). Independent gate t1df
  green 16/16 (Derived 426/426, harvested from history, no
  hc message); committed 2ac4b66f (hooks green first try).
  5a fixes 7/10 landed. Parent PASS on 2ac4b66f.
  Fix-DRV-7 spawned (t1dg). M1 ruling sent: FULL-AGI form at
  spawn + refresh (Creature.cpp:556 spawn runs UpdateArmor
  with full agi; delta-only would bake a permanent
  create_agi gap; probe passes under full fix, no probe
  change). Fix-DRV-7 READY (t1dg): coord-verified (3-site
  shape + spawn-before-mark ordering at bodies; live pin
  2343->2414 = +71 AGI pinned in-test, DB-gated so
  unverified by execution; RED quoted; 2/2 legs green;
  565 RED + vmap bench; axioms all triple by capture;
  census 428 exact — my 429 was a doc-comment grep
  artifact). Independent gate t1dh green 16/16 (Derived
  428/428); committed a973e551 (hooks green first try).
  5a fixes 8/10 landed. JEF-453 arms COMPLETE (7/7 +
  25pet). Parent PASS on a973e551; 453 closes at batch
  closeout naming all 8 arm commits. Fix-566 spawned
  (t1dj, formula-only per Q3; target_select shared with
  565 probe — split at commit). Fix-566 READY (t1dj):
  coord-verified (one-liner pure :240 + raw-twin deleted,
  zero stragglers; RED quoted; probe_485 green; 565 RED;
  Anticheat seam 5/5 triple by capture, Equip-precedent
  wiring). Independent gate t1dk green 16/16 (Anticheat
  5/5); committed 05c0bdc9 (hooks green; target_select
  split: 485 flip in, 565 excluded + re-added RED).
  5a fixes 9/10 landed. JEF-566 Done. Parent PASS on
  05c0bdc9. Fix-565 spawned (t1dm, LAST, option (b)
  hardening). Fix-565 READY (t1dm): coord-verified
  (:10426 asymmetry + :2047 (owner,victim) order at
  bodies; RED quoted 5.8333335; 2/2 legs green incl
  present-zero discrimination pin; zero siblings left;
  Loot +2 triple by capture, cites 257 both places).
  Independent gate t1dn green 16/16 (Loot 257/257);
  committed d8f55681 (hooks green). 5a fixes 10/10
  LANDED. JEF-565 Done; JEF-453 Done (closure names all
  8 arm commits). Batch-5a COMPLETE + PUSHED at c25ba1dd
  (parent gate 16/16, 11 commits). 5b triage spawned at
  cap 3, base c25ba1dd: triage-454 t1dp (2 arms),
  triage-455 t1dq (9-arm table), triage-456 t1dr (3
  arms). DRV-31 + DRV-12/28 split decided at verdicts.
  triage-455 READY (t1dq): 7x STILL-REPRODUCES proven
  (10/12/18/19/22/23/26), DRV-11 CONTRADICTED
  (production present at filing; Lean + ranged/pct
  residuals ride DRV-10; pet-caster spellmod systemic
  aside noted), DRV-24 proven-mechanism gated on parent
  keep-vs-fix (C++ UB, JEF-441 class). DRV-12/28 split
  locus evidence delivered (display closed; production
  claimed by DRV-12 + CBT-17 comments; 143-production in
  NEITHER list explicitly). DRV-23 <-> JEF-512 shared
  plumbing candidate flagged. Proposed order:
  22->10(+11)->19->18->23->12->26->24. triage-454
  (final checks) + triage-456 (last arm) still working.
  triage-456 READY (t1dr): DRV-27 STILL-REPRODUCES
  proven; DRV-31 STRUCTURAL-KEEP recommended with proof
  (zero writers, formula exact, enchant owned by
  DRV-16; parent dispositions); DRV-32 STILL-REPRODUCES
  proven BROADER than filed (THREE live 674 checks vs
  oracle sticky latch + stale dead_code comment).
  Awaiting triage-454 full verdict (send test received).
  triage-454 READY (t1dp): all 6 sub-claims
  STILL-REPRODUCES proven (16a/b/c/d, 17a/b). Proposes
  SPLIT 5 ways (16a/16b/16c/16d/17), order 16b->16d->
  16a ∥ 17->16c; seams to 455 (DRV-18 groups,
  DRV-23 armor site). Rig CANNOT drive equip (README
  RED) — deterministic DB-preseeded + Rust-harness
  legs. 5b SOURCE TRIAGE 3/3 COMPLETE (14 arms).
  Next: coordinator serial runtime red legs, verdicts
  posted, arm table + fix order to parent before any
  fixer. LEGS Group A (454) DONE in s9x2: 16b/16c/17
  RED at own asserts (preconditions hardened: ammo
  gates pass, damaging swings land); 16a/16d GREEN
  characterization pins leg_454_* (un-ignored, pass in
  normal suite; new stores needed, fixer flips). LEGS
  Group B (455 part 1) DONE: 8/8 RED at own asserts
  (ranged halves, mult 0, resist 120 vs 244 exactly as
  predicted, 182 moved 0, groups moved 0, CAT kept
  weapon range, broken offhand 29.57/30.57 vs C++
  1.0/2.0, druid 180 vs 284). LEGS Group C (455 part
  2: 22/23/24/26) DONE: 6 RED + 1 GREEN keep-pin at
  own asserts (22: flagged 84 vs control 84; 23: fire
  422 vs phys 422; 24: saturation holds, GREEN
  keep-pin pending parent ruling; 26a: HP 100 vs 540;
  26b: max-1 survives; 26c: trunc 0 vs 1; 26d: power
  35 vs 5 after parking cur below max-30 — first shape
  was vacuous at cur==max, caught and re-pinned).
  LEGS Group D (456: 27/32) DONE: 3/3 RED (27: zero
  19486; 32-unlearn: re-derive drops offhand — first
  shape passed on stale fields because both deny arms
  skip the write, caught and re-pinned with forced
  recompute-from-clean; 32-agree: equip-allow vs
  damage-deny, direction-free). DRV-31: no leg
  (structural-keep disposition, zero-writer grep).
  RUNTIME 20 RED + 3 GREEN pins, ALL VERIFIED at own
  asserts; fmt clean; clippy clean except pre-existing
  Group-B i32->f32 at s9x2:2987 (DRV-12 fixer adds the
  allow at adoption). Verdicts posted to 454/455/456;
  arm table + fix order + Q1-Q6 sent to parent.
  Parent GO with rulings: Q1 DRV-31 keep ACCEPTED
  (one-line keep disposition; zero writers, formula
  exact, enchant via DRV-16); Q2 DRV-12 takes
  production at SHARED writer sites incl 143 arm if
  in-loop, disjoint sites stay JEF-517/CBT-17 (verify
  site-sharing in brief, no double display writes);
  Q3 DRV-24 KEEP (never replicate C++ UB, HON-4
  precedent; GREEN pin stands, no fix commit — pin +
  keep lines land as a docs rider at closeout); Q4
  SPLIT-5 + order APPROVED; Q5 DRV-11 CONTRADICTED
  accepted, pet-caster aside FILED as JEF-571
  Backlog; Q6 DRV-23 builds the minimal school thread
  as named shared infra for JEF-512. 14 fix commits
  serial: 16b,16d,16a,17,16c,22,10(+11res),19,18,23,
  27,32,26,12. 16B LANDED 2e9450fa (desired set +
  minimal staging + post-refresh upgrade + form gate;
  probe adopted green; 3 eqsp tests; map 1053/0/21;
  lean 16/16 Derived 436; hooks green; independent
  gate t1dt PASS). Gate noted PRE-EXISTING tally
  bucket skew (claims 365/30, measures 366/29; new-8
  exact + old-19 match, so predates c25ba1dd;
  doc-only, gate unenforced) — disclosed to parent,
  fix rides a later commit. Riders: 20 ignored legs +
  2 pins carried in s9x2; DRV-12 clippy allow owned
  by that slice. 16D LANDED 896e3f52 (ItemSet store
  + counts + skill gate + threshold dispatch via 16b;
  pin flipped+renamed green; map 1053/0/21; lean
  16/16 Derived 444; hooks green; independent gate
  t1dw PASS incl rider: P-DRV-20 17/2 measured,
  tally 372/29/23/20). 16A LANDED 87bdc0e7
  (enchant store + TOTAL-position stat/resist apply +
  EQUIP_SPELL ride; pin flipped+renamed green; map
  1053/0/21; lean 16/16 Derived 454; hooks green;
  independent gate t1dy PASS harvested from history,
  no hc message arrived). 17 LANDED 3e2fcbdb
  (rows+school+count + loop + indexed calc + melee
  count + send blocks; probe adopted green; map
  1054/0/20; lean 16/16 Derived 459; hooks green;
  independent gate t1f0 PASS harvested from history).
  16C LANDED eb467e4c (ammo_dps store + compat map +
  ranged-idx0 term + materialize/equip/set_ammo hooks; probe
  adopted green + ranged_row_zero pin; map 1055/0/19;
  lean 16/16 Derived 464; hooks green; independent gate
  t1f2 PASS). DRV-18 ammo sub-arm coverage named so the
  DRV-18 slice does not reduplicate. JEF-454 5/5 arms
  landed — CLOSED. 22 LANDED 367b46db (0x020 const +
  gate conjunct; probe adopted green + unflagged
  control; map 1056/0/18; lean 16/16 Derived 465;
  hooks green; independent gate t1f4 PASS incl tally
  re-sum + bucket elaboration). JEF-455 1/8 arms.
  Next: fix-455-10+11res (7/14). 10 STOPPED
  probe-vs-oracle (fixer t1f5 held, no code
  touched): ranged leg plants aura 100 (is
  AURAS_VISIBLE; ranged-AP is 124) + expects
  halves (0,50) (oracle half0=pos, must be
  (50,0)); both coord-verified at Tier-1
  bodies. Contradiction + recommended ruling
  (amend to 124/(50,0) + wand control) sent
  to parent; PARENT RULED (434 precedent, oracle
  wins): amend to 124/(50,0) + wand control +
  bidirectional executable pins (124 applies, 100
  does not move AP); correction posted openly
  on JEF-455; t1f5 RESUMED. 10+11res LANDED
  a14d5294 (124/167 consts + ranged register +
  mult pair + 4 dispatch arms + wand gate +
  spellmod all 4; amended 124 leg + pct adopted
  green + priest control + aura-100 pin; DRV-21
  + spellmod 100->150 no-fallout green; map
  1060/0/16; lean 16/16 Derived 474; hooks
  green; independent gate t1f6 PASS). JEF-455
  2/7 arms. 19 LANDED 25dee87d (form/mult pure
  fn + register + 1563 scan + has_pred gate flags;
  adopted leg + control + recompute + e2e green;
  coord round-trip closed the apply-time gap;
  map 1065/0/15; lean 16/16 Derived 477; hooks
  green; independent gate t1f8 PASS; carries 2
  doc-only coordinator repairs: DRV-10/11 delta
  sentence + DRV-19 count fix). JEF-455 3/7
  arms. 18 STOPPED probe-vs-oracle x3 (fixer
  t1f9 held, no code touched): (1) flat leg
  misc 0 vs oracle misc&NORMAL gate; (2) CAT
  leg 102/150 vs oracle base+weapon
  130.57/178.57; (3) broken-offhand 1.0/2.0
  vs oracle 14.285 (disarm arm never fires
  for OFF). All 3 coord-verified at Tier-1
  bodies. Recommended ruling (misc-1 amend;
  base+weapon expect; 14.285 keep + new
  disarmed-mainhand leg) sent to parent;
  PARENT RULED (434 precedent): all 3
  amendments AUTHORIZED as recommended
  (executable pins + open JEF-455 record,
  posted); t1f9 RESUMED. 18 LANDED d00b3373
  (group registers + dispatch + enchant arms +
  calc compose + gate flags; 4 legs + 3
  controls + 4 unit pins green; map 1072/0/12;
  entities 22/22; vmangos-rs/ci.sh exit 0;
  lean 16/16 Derived 484; hooks green;
  independent gate t1fb PASS). JEF-455 4/7
  arms. 23 LANDED ea226632 (school thread +
  per-row ==NORMAL gate + pet NORMAL carve-out;
  adopted leg + pet pin green; coord round-trip
  closed the pet divergence; map 1074/0/11;
  lean 16/16 Derived 486; hooks green;
  independent gate t1fd PASS; carries 1
  doc-only cite repair). JEF-455 5/7 arms.
  27 LANDED 920fb753 (scorpid trigger +
  spell-wide unsting strip + refresh
  strip-and-retrigger; adopted leg + new
  refresh-reset test green; coord round-trip
  closed the refresh divergence at
  SpellAuras.cpp:308-358; map 1076/0/10;
  lean 16/16 Derived 494; hooks green;
  independent gate t1fg PASS; verdict posted
  to JEF-456). JEF-456 1/3 arms.
  32 LANDED 0a372f89 (sticky can_dual_wield
  latch on learn + materialize seed from
  stored non-disabled rows + defaults; all
  three gates read the latch; stale dead_code
  dropped; adopted agree + unlearn legs +
  new defaults-only pin green; 563 6/6
  green; map 1079/0/8; lean 16/16 Derived
  496; hooks green; independent gate t1fj
  PASS; verdict posted to JEF-456).
  JEF-456 2/3 arms.
  Next: fix-455-26 (13/14, t1fk live).
  26 LANDED 388c941b (Lifegiving arm +
  unconditional kill-at-1 + min-1 floor +
  flat-power ungate; 4 adopted legs green;
  Lean floor flip + 3 arm defs; map 1083/0;
  lean 16/16 Derived 509; hooks green;
  independent gate t1fm PASS harvested from
  history; carries 1 doc-only closure-line
  repair; verdict posted to JEF-455).
  JEF-455 6/7 arms.
  Next: fix-455-12 (14/14 LAST, t1fn live).
  12 LANDED 2315a6bf (full resist composition
  at read + 182 armor term + refresh hook;
  5 probes green; Q2 all-shared adjudicated
  at bodies, JEF-517 keeps disjoint halves;
  448/449/490 regression green; map 1088/0;
  lean 16/16 Derived 520; hooks green after
  1 loopback flake retry; independent gate
  t1fp PASS; carries 1 doc-only cite repair;
  verdict posted to JEF-455). JEF-455 7/7
  arms + JEF-456 3/3 arms; both moved to
  Done. BATCH 5b FIXES COMPLETE 14/14.
  Next: state closeout commit on parent
  review, then parent gate + push.
  5b PUSHED fb1b47b9 (15 commits, parent
  gate 16/16). Batch-6 PROPOSED (t1fq
  evidence, 17 bodies read): 450, 512,
  517-holy, 389, 509, 508, 571, 569, 568,
  570 (10 commits; 570 last, may flip;
  alternates 510, 503; 517-refresh to scope
  report; 390 to Batch-7 split plan).
  Awaiting parent approval; t1fq held.
  Batch-6 APPROVED as proposed (conds: 517
  verdicts carry the refresh scope report +
  holy waits for adjudication; 571 maps full
  blast radius; 570 verdict prominent;
  390 to Batch-7). Triage wave 1 spawned at
  cap 3: triage-450 t1fr, triage-512 t1fs,
  triage-389 t1ft. t1fq reaped. Next: wave-1
  verdicts, then wave 2 (517, 509, 508).
  triage-450 READY (t1fr, harvested from
  history): STILL-REPRODUCES all 5 claims;
  C++ read is SpellCaster.cpp:856-858 (locus
  correction, not Unit.cpp); fix = entry.rs
  pen input + 3 call sites + Lean; verdict
  pending runtime leg. t1fr held.
  triage-512 READY (t1fs, harvested):
  STILL-REPRODUCES; seam = 1 conjunct at
  ai.rs:3156 on the DRV-23 thread (band
  predicate, not application; white-only;
  0 vectors move). t1fs held.
  triage-389 READY (t1ft, direct report):
  STILL-REPRODUCES both claims; target-side
  fan-out missing every kill (owner-side
  incidental via ai.remove); 7 unmasked
  readers (spurious evade worst); 8 kill
  vectors + 8 downstream move; pet-victim
  + respawn arms named. t1ft held.
  Wave 1 COMPLETE 3/3 (t1fr/t1fs/t1ft held
  for runtime turns). Wave 2 spawned at cap
  3: triage-517 t1fv (holy + refresh scope
  report), triage-509 t1fw, triage-508 t1fx.
  Next: wave-2 verdicts, then wave 3 (571,
  569, 568) + 570.
  triage-509 READY (t1fw, harvested):
  STILL-REPRODUCES; evade arm missing at
  execute_cast victim loop top (delayed path
  already has it); C++ cites corrected to
  :167-171 + Spell.cpp:1177-1178; no merge
  with 508/517. t1fw held.
  triage-517 READY (t1fv, direct report):
  holy half STILL-REPRODUCES (universal
  recommended; 2315a6bf widened it to 5 aura
  types); refresh + DBC halves NEEDS-SCOPE-
  REPORT (no rework; scan as follow-up).
  R2 RESOLVED by coordinator: totems spawn
  via summon_creature (holy-0 field), so
  universal is safe AND required. t1fv held.
  triage-508 READY (t1fx, direct report):
  STILL-REPRODUCES 3 missing gates (dead,
  IGNORE_RESIST, NO_SPELL_DEFENSE at
  :493-504); ALWAYS_HIT already ported;
  NONE-class/self-cast adjacent NEEDS-SCOPE
  (absorb-or-file); U1-U3 data-gated. t1fx
  held. Wave 2 COMPLETE 3/3. Wave 3 next:
  triage-571, triage-569, triage-568.
  Wave 3 spawned at cap 3: triage-571 t1fy
  (full blast-radius map), triage-569 t1fz,
  triage-568 t1g0. Next: wave-3 verdicts,
  then triage-570 solo.
  triage-568 READY (t1g0 harvest): STILL-
  REPRODUCES proven (no set-target arm;
  tick-only :2149; insertion after :2098);
  formula-vs-cadence split confirmed, 1-line
  fix. t1g0 held. 2/3 wave-3 outstanding
  (t1fy 571, t1fz 569).
  triage-569 READY (t1fz harvest): STILL-
  REPRODUCES proven + issue-text CORRECTED
  (70%-speed gate is ability-arm only;
  auto-attack arm is flags-only). Fix: leeway
  into can_reach_melee only; reach_between
  stays no-leeway. Residual: ai.rs:1442
  combat-range-spell routing (ride-or-split
  at verdicts). t1fz held. 1/3 outstanding
  (t1fy 571).
  triage-571 READY (t1fy harvest + tail re-
  send): STILL-REPRODUCES proven; 45 sites /
  all 26 ops mapped w/ refinements (3 totem
  owner-routed, procs 1104 pre-gated,
  pushback unreachable); fix = ONE choke
  (entry redirect pre-:576 + lift :1104 +
  redirect remove_exhausted). Cond (b) met.
  t1fy held. Wave 3 COMPLETE 3/3. Next:
  triage-570 solo.
  triage-570 READY (t1g1 harvest):
  brief-described behavior CONTRADICTED
  (coordinator brief garbled — no
  move_speed_of double-reach exists);
  ACTUAL JEF-570 (attack_distance 2.0*reach
  aggro, ai.rs:1538 vs Creature.cpp:2063)
  STILL-REPRODUCES proven; cond (c)
  adjudicated DRIFT (migration bulk commit,
  no tuning intent; test pin is
  characterization). t1g1 held. SOURCE
  TRIAGE 10/10 COMPLETE. Next: runtime red
  legs (coordinator probes), then verdicts +
  fix order to parent.
  Runtime red legs spawned: probe-red-legs-
  b6 t1g2 (14 legs: 450/512/389/509x2/
  517x2/508x3/571x2/569/568/570). Next:
  harvest RED quotes, verify, post verdicts
  to Linear, report verdicts + fix order.
  RED LEGS VERIFIED 15/15 (count was 15
  not 14 — t1g2 report + my re-run:
  probe_ pattern 15 FAILED + DRV-24 keep-
  pin ok; 450+570 panic lines spot-
  matched). Tree probe-only (3 deletions
  = import extensions). Verdicts posted
  to all 10 Linear issues. 569 note:
  attack_distance_uses_detection_range
  pins buggy 25+2R, adopts with 570.
  Awaiting parent GO on fix order:
  450/512/517-holy/389/509/508/571/569/
  568/570 + scope rulings (517 halves +
  universal; 508 absorb-or-file; 569
  ride-or-split; 570 drift accepted).
  Parent GO received: fix order 450/512/
  517-holy/389/509/508/571/569/568/570.
  Rulings: 517 universal APPROVED, refresh/
  DBC no-rework residuals; 508 absorb
  NONE/self as named sub-items (disjoint
  locus => stop+file); 569 SPLIT (1442 arm
  file-if-proved else named-unresolved);
  570 drift accepted. fix-450 spawned t1g3.
  450 LANDED e225d892 (fix(rust) shape;
  first attempt rejected by commit-msg
  hook — rust: is not a type). Verified:
  goldens script-checked (45 pen-0
  identical + 6 adds + 227 shifted),
  census 521 both cites, probe green,
  14 sibs red, lean/ci.sh 16/16 exit 0
  (my run), clippy hygiene (14 ignore
  reasons + 4 allows, 506 precedent).
  JEF-450 Done. t1fr+t1g3 reaped.
  fix-512 spawned t1g4.
  512 LANDED 1d6e96d8. Verified: conjunct
  exact, goldens script-checked (244
  att_school:0 identical + 10 att_school:2
  adds + 477 shifted), probe+3 arms
  green, 13 sibs red, lean/ci.sh 16/16
  exit 0, Combat 212/212 (coordinator
  repaired the 211 cite the fixer
  missed). JEF-512 Done. t1fs+t1g4
  reaped. fix-517-holy spawned t1g5.
  517-holy LANDED d1d31579. Verified:
  universal gate exact, goldens 3 adds
  0 moves + derived byte-identical,
  probes 3/3 green, 11 sibs red,
  lean/ci.sh 16/16 exit 0, Combat 213
  Derived 522 (coordinator repaired
  ci.sh 212/521 cites + spec tally +
  P-DRV-9 row, all missed by fixer).
  JEF-517 Done with named residuals.
  t1fv+t1g5 reaped. fix-389 spawned
  t1g6.
  389 LANDED a3a76f66 (parent PASS: 14
  flips verified). Verified: fan-out
  hunk exact, goldens exactly the 14
  flips (578/579 vacuous identical, no
  adds/drops), flip direction sampled
  (607 rows purged, 629 retargets live),
  probes 3/3 green, 10 sibs red, vg
  stale-pin repair reviewed (A/B proved,
  intent-preserving), lean/ci.sh 16/16
  exit 0, Threat census unchanged 222.
  JEF-389 Done. t1ft+t1g6 reaped.
  fix-509 spawned t1g7.
  509 LANDED 77af45ad. Verified: gate
  hunk exact (loop top, byte 6, no self
  exclusion), goldens 19 evading-keys
  unchanged + 6 adds (5 byte-6 + player
  control), probes 2/2 green, 8 sibs
  red, lean/ci.sh 16/16 exit 0, Combat
  215/215 (fixer bumped cite itself).
  JEF-509 Done. t1fw+t1g7 reaped.
  fix-508 spawned t1g8 (absorb ruling).
  508 LANDED 196ed984. Verified: 3 gates
  + NONE/self sub-items exact, goldens
  5 adds 0 flips (schema keys
  victim_alive/no_defense), probes 6/6
  green, 5 sibs red, lean/ci.sh 16/16
  exit 0, Combat 218/218. New defect
  spotted: Unit.cpp:1856 partial-resist
  ex4 gate (disjoint, needs parent
  disposition). JEF-508 Done. t1fx+t1g8
  reaped. fix-571 spawned t1g9.
  508-PARENT-PASS + filing order for the
  :1856 ex4 gate. Coordinator pre-filing
  verification CONTRADICTS the fixer
  claim: Rust damage.rs:1229-1233
  (migration-era 771dc2ee, not the 508
  fix) already gates can_resist on
  !binary && ex4==0 with the identical
  vuln arm (:1233 `|| resist_chance <
  0.0`), matching Unit.cpp:1851-1868
  line for line. NOT filing; contradiction
  reported to parent for rescission.
  RESCINDED by parent (verified both
  bodies): no issue, no residual, no
  spec row. Refutation posted on
  JEF-508. Lesson recorded: pre-filing
  verification mandatory on every
  spotted-not-triaged claim.
  fix-571 t1g9 M1: triage re-verified
  (45 sites, 26 ops, oracle cites;
  aura.rs->damage.rs cite correction;
  totem_bonus_owner alive-gate must
  not be reused). Scoping Lean now.
  fix-571 M2: RED exact, design locked
  (one-choke owner redirect, 26x5
  unit pins, ModSubject in CoeffCore
  only, 7 pure-add vectors).
  fix-571 M3: Rust GREEN (8/8, map
  1118/0/5 zero flips). Lean next.
  fix-571 M4: Lean+fixture green (+7
  pure adds, 299 intact). lean/ci.sh
  running.
  571 LANDED 40fb568a. Verified: choke
  + procs lift + charge redirect exact,
  goldens 7 adds 0 flips on 395, 9/9
  green, sibs 3 red + keep-pin green,
  lean/ci.sh 16/16 exit 0 (Coeff
  287/287). Census repair: ci.sh:74
  285->287 (fixer miss, named). JEF-571
  Done. t1fy+t1g9 reaped. fix-569
  spawned next.
  571 PARENT-PASS. fix-569 spawned t1gb
  (split ruling). 1442 arm FILED as
  JEF-572 (triage proved divergence at
  bodies; U1 carried into the issue).
  Ruling-3 call: FILED, not residual.
  569 LANDED 87939c06. Verified: flags-
  only leeway exact (IsMovingButNotWalk
  port matches Object.h:653), post-floor
  order, reach_between untouched, 0
  golden changes, probe green, 570+568
  red, lean/ci.sh 16/16 (Loot 261/261,
  fixer carried the cite). Shared-file
  split via filtered patch + keep-index
  stash; one fmt retry (trailing blank
  at split point), restore via direct
  checkout, pre-existing stashes
  untouched. JEF-569 Done. t1fz+t1gb
  reaped. fix-568 spawned next.
  fix-568 spawned t1gc (1-line fix,
  insertion re-verify at bodies).
  569 PARENT-PASS + JEF-572 verified
  precise by parent.
  568 LANDED cd18fe79. Verified: 1-line
  call exact at :2108, adopted probe
  green, 570 red, lean/ci.sh 16/16
  (Anticheat 5/5, no theorem move), 0
  golden changes. Fixer ended before
  final READY; follow-up reply supplied
  gates + residuals, consistent. JEF-568
  Done. t1g0+t1gc reaped. fix-570
  spawned next (last).
  568 PARENT-PASS. fix-570 spawned t1gd
  (last; drift fix + pin flip +
  mini-model).
  fix-570 M2: RED exact; (a) drop
  .max(R), no min-5 (residual); (b)
  clamp asymmetry named untouched.
  570 LANDED 57041149. Verified: bare
  distance exact, both pins green,
  Aggro seam 5/5 + P-AGG-1 row, 0
  golden changes, lean/ci.sh 16/16
  exit 0. Zero Batch-6 probes ignored
  (only DRV-24 keep-pin). JEF-570 Done.
  BATCH 6 10/10 LANDED. t1g1+t1gd
  reaped. Awaiting parent 570 review,
  then state closeout commit.
  BATCH 6 CLOSED: 570 PARENT-PASS,
  closeout dd845215, parent gate 16/16
  (3805 thms), PUSHED to origin.
  BATCH-7 PROPOSAL SENT: 390 split
  (A/E/BC/D, 4-5 commits) + 572 (1) +
  532 (3) = 8-9 commits. 535/GAT/LOT
  deferred to Batch 8. Holding triage
  spawns for parent approval.
  BATCH-7 APPROVED (390 split + 572 +
  532) with conditions a-e. Triage wave
  spawned at cap 3: triage-390 t1gf
  (5-arm + BC adjudication + D
  interplay), triage-572 t1gg (U1
  speed-source first), triage-532 t1gh
  (3-arm table). Next: verdicts +
  runtime legs, then verdicts package
  to parent before any fixer.
  triage-532 READY (t1gh, held): all 3
  arms STILL-REPRODUCES proven, 3
  commits stand, order 2->3->1. Flags:
  oracle-cite correction (framing),
  Arm 1 needs EXC-AUR-1 dose decision,
  Arm 3 golden gap (new vectors), bogus
  JEF-498-keeps-amounts comment. 2/3
  outstanding (390, 572).
  triage-572 READY (t1gg, held):
  STILL-REPRODUCES proven, U1 COND
  PASS (proceed, XZ-reader is fix
  scope). New defect spotted: swim
  aura id 107-vs-58 bug (needs parent
  disposition). U-E2 geometry call
  open. 1/3 outstanding (390).
  triage-390 READY (t1gf, held): all 5
  arms STILL-REPRODUCES proven. BC =
  ONE commit (derived-query, EMPTY
  divergence set, 2 conditions). D
  interplay mapped (391 re-mask,
  EXC-12 sidestep, GM decision open).
  Fix order A,E,BC,D = 4 commits.
  TRIAGE 3/3 COMPLETE. Spawning one
  serial probe worker (8 red legs),
  then verdicts + package to parent.
  RED LEGS 9/9 VERIFIED (worker count
  9 was right, my 8 a slip): 390x5 +
  572 + 532x3 all RED as designed,
  keep-pin green, probes fmt-clean.
  572 probe drives via public entry
  (1433 module-private, deviation
  accepted — behavior identical). One
  compile repair round-trip (missing
  None arg). Verdicts posted to all 3
  issues. Package sent; awaiting GO.
  BATCH-7 GO (order A,E,BC,D,572,
  532-2,532-3,532-1) with rulings 1-6.
  Filed per rulings: JEF-573 swim id,
  JEF-574 dose path (EXC-AUR-1),
  JEF-575 allow-set (EXC-AUR-28).
  fix-390-A spawned next.
  fix-390-a spawned t1gk (name must be
  lowercase). 3 filings done (573/574/
  575).
  fix-390-a BLOCKED->RULED: brief
  prescribed effects_ok=false for
  dont-report, but C++ return is
  handler-local (loop continues) while
  Rust false aborts execute_cast
  (cast.rs:2416). RULING: send
  DONT_REPORT + skip arm, effects_ok
  stays true (Life Tap precedent
  effect_execute.rs:969-977). U2 YES.
  ARM-A LANDED 630599eb: ATTACK_ME
  arm + wrapper + 8 thms (Threat
  222->230, ci.sh repaired
  in-commit) + 15 golden adds, 0
  flips. Riders: 4 ignored 390
  probes ride in threat_trace_tests
  (all RED); 4 backtick doc lines in
  evade block, RED preserved.
  JEF-390 stays open (E/BC/D next).
  fix-390-e spawned t1gm; t1gk
  reaped. E READY (t1gm): none-arm
  gate + callerEvadeStep + 4 thms
  (234, ci.sh in-commit) + 6 golden
  adds, 0 flips. Verified: probe+3
  edges, map 1132/0/9, clippy/fmt,
  lean 16/16, 7 siblings RED.
  ARM-E LANDED b5b6f991: none-arm
  gate + callerEvadeStep + 4 thms
  (234, ci.sh in-commit) + 6 golden
  adds, 0 flips. Note posted, parent
  reported. fix-390-bc spawned t1gn;
  t1gm reaped. BC READY (t1gn):
  aura arms + wrappers + 2 steps +
  17 thms (251, ci.sh in-commit) +
  12 golden adds, 0 flips. Verified:
  probes+7 edges, map 1141/0/7,
  clippy/fmt, lean 16/16, 5
  siblings RED. Parity HOLDS
  (capture-only + mirrored evict;
  aura DRT green, no aura goldens
  moved). Refresh temp-delta
  verified real at bodies, deferred
  to 532-3 as acceptance item (leg
  is 532-3-safe). Repairs: E-cites
  in Threat.lean + charm carve-out
  named substrate-absent. BC LANDED
  f7b8bdc6: arms + wrappers + 2
  steps + 17 thms (251) + 12 adds,
  0 flips. Note posted, parent
  reported. fix-390-d spawned t1gp;
  t1gn reaped. Next: harvest D
  READY, verify (GM substrate call
  + 391 re-mask named), commit,
  CLOSE JEF-390 naming 4 commits,
  report. Parent PASS on BC +
  532-3 CONDITION: 532-3 must
  re-pin taunt-temp-on-refresh AND
  flip the BC refresh edge leg to
  the full recompute value, else
  sent back. Carry into 532-3
  brief as blocking acceptance.
  D READY (t1gp): head + 7 legs +
  Lean close (254, ci.sh
  in-commit), goldens -3/+6 with 2
  flips analyzed EXACT (taunt win +
  no-write/dirty pins). GM MIRROR
  verified correct at bodies
  (GetTauntTarget->IsValidAttack->
  IsTargetableBy excludes GMs).
  RULING: wrapper GM gates
  (:7550/:7580) LAND in D under
  ruling-2 mirror directive
  (predicate exists); follow-up
  sent to t1gp. READY-2 (t1gp): GM
  gates first in wrappers + 2 pins
  + Lean +2 (256, ci.sh
  in-commit), goldens +4 gm params
  verdict-identical. Verified: GM
  placement/polarity, sole callers
  + pre-gate, pins, 256/256, 2
  flips exact, cites exact, map
  1151/0/6, clippy/fmt, lean
  16/16, 4 siblings RED. D commit
  D LANDED b1b85409: head + GM
  mirror + wrapper gates + Lean
  close (256) + trace swap, 2
  flips exact. JEF-390 CLOSED
  (A/E/BC/D named). Parent
  reported. fix-572 spawned t1gq;
  t1gp+t1gf reaped. Next: harvest
  572 READY, verify (U-E2 geometry
  call + boundary pins), commit,
  572 READY (t1gq): XZ reader +
  ability arm + exact 2D port +
  consts + 7 thms (268, ci.sh
  in-commit) + P-LOT-33, 0 goldens
  moved. Verified: oracle order
  exact, flat_mod residual added,
  bit-exact 4.97 computed, friendly
  gate confirmed, 73 cites pair
  +6 (1 shorthand miss repaired),
  motion cites exact, P-LOT-33
  span repaired, probe green, map
  1152/0/5, clippy/fmt (+entities),
  lean 16/16, 3 siblings RED. 572
  commit in flight (1st attempt hit
  shell quoting, re-sent); then
  572 LANDED 96cd5980: XZ reader
  + ability arm + exact 2D + 7
  thms (268) + P-LOT-33, 0 goldens
  moved. JEF-572 CLOSED. Parent
  PASS + reported. fix-532-2
  spawned t1gr; t1gq+t1gg reaped.
  532-2 READY (t1gr): held-side scan
  + new-side APPLY_AURA/NONE minimum
  + Lean re-sign + 2 thms (281, ci.sh
  in-commit) + 1 flip id188. Verified:
  must-trip re-run exact (id188 only),
  match arms byte-identical, siblings
  (a)+(c) ignored+RED, probe+3 edges
  green, map 1156/0/4, lean 16/16
  (281/281). EXC-AUR-4 NARROWED kept
  open: area-family new-side presence
  remainder proven real+reachable at
  bodies (no C++ area skip before
  :3390; PARTY routes via effects.rs).
  FILED JEF-576 for the remainder
  (owns narrowed EXC-AUR-4, no new EXC
  name). 532-2 LANDED a8399f37.
  JEF-532 noted (stays open for arms
  3+1). Parent reported. fix-532-3
  spawned t1gs; t1gr reaped.
  532-3 READY (t1gs): unapply+write
  fresh+reapply+funnel tail + shared
  helper + Lean re-sign + 4 thms (285,
  ci.sh in-commit) + BC leg (40,0) +
  0 flips 0 adds. Verified: helper is
  pure extraction (RNG order kept),
  BC flip exact, probe (c) green,
  sibling (a) ignored+RED, map
  1157/0/3, lean 16/16 (285/285).
  EXC-AUR-5 CLOSED. Residuals
  (a)-(d) named on JEF-532, not
  filed (539-R-series class). 532-3
  LANDED ffd3e6a0. JEF-532 noted
  (stays open for arm 1). Parent
  reported. fix-532-1 spawned t1gt;
  t1gs reaped. 532-1 READY (t1gt):
  charged-only strip+fall-through +
  Lean RefreshRoute + 6 thms (291,
  ci.sh in-commit) + oracle-shaped
  split (charges green, stack RED /
  574) + 0 flips 0 adds. Verified:
  oracle branches at bodies (dose
  never touches charges — B3-reseed
  oracle-false proven), strip runs
  removal funnel, stack leg RED, map
  1158/0/3, lean 16/16 (291/291),
  red leg re-proven via stash-revert.
  EXC-AUR-2 narrowed (charges closed).
  532-1 LANDED 9185ed64. JEF-532
  CLOSED (all 3 arms named). Batch 7
  is 8/8. Parent reported. t1gt+t1gh
  reaped. Next: state closeout commit
  on parent instruction, then parent
  gate + push.
- BATCH-7 CLOSEOUT (8/8, parent PASS
  all): 390-A 630599eb + 390-E b5b6f991
  + 390-BC f7b8bdc6 + 390-D b1b85409
  (JEF-390 Done; EXC-THR-3 CLOSED) +
  572 96cd5980 (JEF-572 Done) + 532-2
  a8399f37 + 532-3 ffd3e6a0 + 532-1
  9185ed64 (JEF-532 Done; EXC-AUR-5
  closed, EXC-AUR-2/4 narrowed).
  Follow-ups filed: JEF-573 (swim),
  JEF-574 (dose), JEF-575 (allow-set),
  JEF-576 (area presence). Queue: 175
  rows = 25 Done + 149 Backlog + 1
  Duplicate (JEF-567, dup of 566).
  No live children; tree clean after
  this commit.
- BATCH-8 PROPOSAL SENT (research
  workflow 4 tracks, 20 issues):
  8a = 405-C1/C2 + 409-merge(22+23)
  + 535x3 + 574 + 575 + 576 + 573
  (10 commits); remainder sequenced
  8b/8c/8d. Merge asks: 405-C1/C2,
  409-22+23, 410-5+6. APPROVED for
  triage (conds a-g: verdicts first;
  405/409 merges conditional on locus
  proof + exact C2 flip list; 409
  consumes 572 arm; 574 one-commit
  proof; 575/576 separate; 573 full
  impact; strict-10 note for 8b).
  Wave 1 spawned: triage-405 t1gv,
  triage-535 t1gw, triage-574 t1gx.
  535 READY (t1gw): arm1 STILL-REPRO
  with CITATION FIX (IsNoStack arm is
  :3769-3786, not :3647-3666 which is
  ported P-AUR-5); arm2 STILL-REPRO
  lists+strip, NEEDS-SCOPE-REPORT on
  cast arm (EXC-GAT-21 unowned: fold
  into 535-arm2 vs future GAT issue —
  for verdicts pkg); arm3 STILL-REPRO
  (large, keep-one-commit recommen-
  ded). Rig: arms1-2 DRT-primary +
  texture confirm; arm3 rig-blind
  (unit+DRT primary, atlas optional).
  575 brief note: cites drifted to
  aura.rs:3810-3830. 405 READY (t1gv):
  all 5 STILL-REPRO; C1 PROVED (1
  commit); C2 SPLIT into 3 (disjoint
  loci/flips/theorems; precedenceSteps
  0/8 flip refutes shared surface) =>
  405 = 4 commits. C2 flips exact:
  dead:0 19->60, dead:1 19->97,
  combo:11 70->10, downrank:10 10->43,
  reagents pin 40->101. Rig-blind,
  wire-probe alternative. Forks: GAT-2
  move-vs-split (dead:0 discrims);
  GAT-4 sub-order overlaps 409 (merge
  input -> wave-2 409 brief). 574
  READY (t1gx): STILL-REPRO both
  claims; ONE-COMMIT PROVED (6
  pieces: gate+dose-early-return,
  capped arith, rescale in
  set_aura_stack_amount, no-charge
  pin, Lean dose def+arm, 1 flip
  fab-s4 stack 1->2); wording fix:
  NO dose verdict string, keep
  refresh (rebuild precedent);
  rescale unsplittable (readers
  ignore stack). Deterministic
  harness primary, no rig leg.
  Wave 1 HELD (t1gv/t1gw/t1gx).
  Wave 2 spawned: triage-409 t1gy,
  triage-575 t1gz, triage-576 t1h0.
  576 READY (t1h0): STILL-REPRO;
  scope refines filing: 27-OUT (C++
  :3339 skips persistent; re-home
  Lean text to EXC-AUR-14/536),
  133-OUT (C++ never builds; filing
  ride-along line WRONG, supersede
  on issue), 129-JOINS (full C++
  citizen, Rust define missing).
  Guard = 6|35|119|128|132|129.
  Separation from 575 proven.
  575-NONE-moot note flagged for
  sibling reconcile. Rig CAN sense
  (2-paladin) but probe primary.
  409 READY (t1gy): 22/23/24/25res
  STILL-REPRO, 25skin SUSPECTED
  (DBC fork U1); MERGE 22+23 PROVED
  on locus+surface (unprovable-alone
  gloss contradicted, merge stands)
  => 409 = 3 commits; 24/25 separate
  confirmed; 572 arm CONSUMED (flat
  wrapper gap named in 572 msg);
  GAT-4 sub-order STAYS with
  405-GAT-4; GO-target arm EXCLUDED
  (no GO CastTarget variant ->
  verdicts-pkg disposition); EXTRAS:
  dest-max range_mod + boundary
  strictness (propose absorb as
  named sub-pins, parent rules at
  GO). U1: MPQ located on machine,
  coordinator to attempt extract.
  575 READY (t1gz): TRIGGER arm
  STILL-REPRO; NONE half ALREADY
  FIXED by 532-2 (pinned both
  sides) => 575 narrows to trigger
  point only; separation from 576
  proven; EXC-AUR-28 free, fix
  adds entry. U3 adjacent flag:
  _ arm vs C++ default+Ex3 differ
  (propose absorb as named sub-pin,
  parent rules at GO). 576-NONE-moot
  confirmed by both sides. Wave 3
  spawned: triage-573 t1h1.
  409-U1 RESOLVED by coordinator MPQ
  extract (12-16): skinning 8613
  rangeIndex=12 (empirical col 32;
  struct comments miscount),
  SpellRange row 12 = min 0 / max 5
  => NOT self-only. Fork resolves to
  diverged-counterpart: keep the early
  gate, fix measurement via corrected
  generic arm (shape b, 408-GAT-17
  dep, t1gy ack). CORRECTION carried:
  loot idx6 deny:89->allow flip was
  case-(a)-only; under shape (b)
  expect ZERO golden moves
  (skinDistExceeds stays planted
  input; proof via new Rust probe).
  Skin-A leg becomes charac-
  terization pin. CORRECTION 24-min
  fixed code: 118 not 90 (worker
  body-read Spell.cpp:7022, coord
  enum count :352-484 = 119 entries
  => TOO_CLOSE=118). Resurrect
  2006/20707 rangeIndex=0 (no range
  row) => deletion stands.
  573 READY (t1h1):
  STILL-REPRO all claims (107 alias
  wrong, oracle 58; fold id wrong;
  run arms verified 31/32/33/129/
  130/171/172); scope confirmed
  one-commit; condition-f impact
  FULL (zero test/Lean/golden
  moves; new def+pin+row only);
  532-arm3 widened reach (refresh
  path recomputes). U1/U3 RESOLVED by
  coordinator MPQ scan (12-16): 9
  aura-58 arms on 8 spells, all
  effect 6: 13 Swim Speed (TEST),
  5421 Aquatic Form (Passive)
  [U3 suspect CONFIRMED], 7840 Swim
  Speed, 8326 Ghost slot2, 8747
  Swimming Speed, 16456 Slime slot1,
  16555 Drowning Death, 19727 Aquatic
  Miasma, 20584 Ghost slot1. Runtime
  legs DONE (t1h2, coord re-ran all
  3 sweeps + fmt clean): 24 probes
  (23 new, all #[ignore]d, +1399/-0
  over 3 files), 23 RED + 1 GREEN
  char-pin (409 skin-A). All RED
  values match triage predictions
  (405 codes match goldens exactly).
  Verdicts POSTED all 7 issues
  (12-16). PKG SENT to t168: 14
  ready (405x4 split, 409x3, 535x3,
  574/575/576/573), Q1-Q5 for GO
  (GAT-21 owner, GO-target, 409
  extras, 575-U3, skin variant).
  GO ALL 14 (order 573/574/575/576/
  535x3/409x3/405x4). Rulings: Q1
  arm2 owns tables+scan+strip, cast
  consumer does NOT ride -> FILE
  EXC-GAT-21 now, slot with GAT run;
  arm2 exposes shared lookup
  (512 pattern). Q2 GO-target named
  residual, no filing. Q3 dest-max
  + boundary absorb into 24. Q4
  U3 absorbs into 575 (own Ex3
  pin; id188/outcomes frozen). Q5
  skin = early-gate now, no 408
  strand. GAT-2: port CheckCast
  order whole; dead:0->60 or stop-
  and-report, no silent split.
  Q1 FILING REFUSED: JEF-408 body
  already owns GAT-21 verbatim
  (triage search missed title/body);
  correction posted on 535, consumer
  stays with 408 GAT run, reported
  to parent. Parent RESCINDED filing,
  accepted disposition + cross-note
  on 408 DONE (GAT-21 consumes
  535-arm2 lookup; re-verify at
  post-535 code). 573 LANDED ea98c644
  (parent PASS) + JEF-573 Done;
  t1h1/t1h3 reaped. 574 LANDED c4fed054
  (dose gate + rescale worker; 1 flip
  fab-s4; AuraStack 291->296) +
  JEF-574 Done; t1h4 reaped. 575 LANDED 00c37f9c
  (trigger struck 11->10 + U3 residual pin;
  0 flips, 3 adds, id188 identical;
  AuraStack 296->298) + JEF-575 Done;
  t1h5 reaped. 576 LANDED fe9ffe93
  (area guard 6|35|119|128|132|129 +
  129 define; 0 flips, 3 adds;
  EXC-AUR-4 CLOSED; AuraStack 298->301)
  + JEF-576 Done; t1h6 reaped. fix-535
  arm1 LANDED e1a8829a (predicate port B +
  scan arm; 0 flips, 3 adds; EXC-AUR-11
  closed; AuraStack 301->309); JEF-535
  stays open (arm2/arm3 pending);
  correction posted 434-class; 533
  cross-noted; t1h7 reaped. fix-535
  arm2 LANDED bc6b878b (group tables
  + scan arm + post-loop strip + :868
  on seam; 0 flips, 12 adds;
  EXC-AUR-12 closed; AuraStack
  309->317); JEF-535 stays open (arm3
  pending); 408 cross-noted (GAT-21
  consumes lookup); t1h8 reaped.
  fix-535 arm3 LANDED 9f99de95
  (exclusive flags + modifier-layer
  suppression + most-important; 0
  flips, 3 adds; EXC-AUR-18 closed;
  AuraStack 317->325); JEF-535 Done
  (arms e1a8829a/bc6b878b/9f99de95);
  t1h9 reaped. fix-409-merge LANDED
  b6401aee (tail CheckRange shape +
  idx2 branch; 0 golden moves; Gate
  351->361; EXC-GAT-22/23 closed);
  JEF-409 stays open (24/25 pending);
  JEF-577 filed (triggered-range skip,
  deduped vs EXC-GAT catalogue);
  t1hb reaped. fix-409-24 LANDED
  ed59ba9d (dest arm :7017-7022 +
  extras; 4 flips must-tripped, 0
  adds; Gate 361->373; EXC-GAT-24
  closed; 24-min restaged 434-class);
  t1hc reaped. fix-409-25 LANDED
  1dc75182 (resurrect gate deleted +
  skinning corrected; 1 flip 89->42,
  loot idx6 stable; Gate 373->375;
  EXC-GAT-25 closed); JEF-409 Done
  (b6401aee/ed59ba9d/1dc75182);
  t1hd reaped. fix-405-C1 LANDED
  bce1869a (LoC post-power inside
  !triggered; 3 flips smoke:6/
  control:7/precedence:1, 0 adds;
  Gate 375->376; EXC-GAT-1/3
  closed; 5 GAT-2/4/11 legs held
  back uncommitted); t1hf reaped.
  fix-405-GAT-2 STOPPED (t1hg):
  staged 2a leg oracle-false
  (C++ spellCD->DEAD->GCD, dead+GCD
  is 19 already; coord-verified at
  bodies); parent ruled (a): restage
  2a to dead+spellCD->60, dead+GCD
  19 char-pin, slot->spellCD->dead->
  GCD, dead:0 no flip, dead:1 flips;
  t1hg resumed. STOP #2 (cond-4):
  split unmasks smoke:4 id4
  (idx9 recordless, dead-data
  knows; coord-corroborated trip
  set dead:1+smoke:4 only); scope
  report #2 sent, recommends (a)
  input fix + regen. Parent ruled
  (a) + idx9-invariant doc; t1hg
  resumed. GAT-2 LANDED 2ad2e9d6
  (seam split; restaged 2a + 19
  char-pin + 2b; flips dead:1 +
  smoke:4-input; Gate 376->386;
  EXC-GAT-2 closed; 3 legs held
  back); t1hg reaped. fix-405-GAT-4
  STOPPED (t1hh): reorder unmasks
  GAT-18 on downrank:8 (77->9
  oracle-false; coord-corroborated
  trip set combo:11 only other);
  scope report sent, recommends (a)
  null-skip carve-out. Parent ruled
  (a): null-skip only, GAT-18
  narrowed stays open (owner
  JEF-408), combo:11 flips alone,
  downrank:8 stays 77; t1hh
  resumed. t1hh READY (reorder +
  carve-out + pins + Lean rechain);
  coord verification ~95%: goldens
  exactly combo:11 70->10 (1+/1-),
  downrank:8 77 held; cast.rs
  reorder faithful; carve-out
  friendly-self (21/45/57/61 live;
  coord cut vacuous UNIT_PARTY
  disjunct both sides, lake green);
  Lean net -1 thm (first_reagents
  removed, 6 re-signed), census
  386->385 both cites + file counts;
  spec closes reviewed. Gates on
  commit content GREEN (3 probes,
  map lib 1200/0, clippy/fmt,
  lean/ci.sh 16/16 exit 0; 1 flake
  in 5 runs = pre-existing
  vmtile/vmo wall-fixture race in
  GAT-2/GAT-3 legs, reproduced 1/5
  in leg12 loop, out of slice).
  ROUND-TRIP sent to t1hh before
  commit: worker residual (2) is a
  portable in-scope gap (pre-fix
  head reagents unconditional,
  HEAD:cast.rs:185-189; C++
  CheckItems :5826-5831 likewise;
  post-fix skips on 3 early-Started
  arms: resurrect-corpse,
  skinning, insignia; pet +
  pickpocket correctly fall
  through — worker over-included
  pet). t1hh to insert + mirror +
  pin + re-gate; commit held for
  READY-2. t1hh READY-2 (3 arms +
  Lean interposition + 3 pins +
  full gates); coord verified
  delta (cast 68-line hunk exact,
  Lean loot/resurrect mirror, pet
  falls through, 6/6 pins green,
  goldens still 1+/1-). GAT-4
  LANDED d9335a81 (reorder +
  carve-out + early arms; 1 flip
  combo:11; downrank:8 77;
  EXC-GAT-4 closed, EXC-GAT-18
  narrowed open; Gate 386->385;
  commit attempts 2, first blocked
  by hook on 4x wall-race flake).
  SPOTTED (verified both
  sides, for parent file-or-keep):
  Rust dest arm runs
  range-before-LOS, C++ runs
  dest-LOS :5794-5800 before items
  :5828 and range :5837 (landed
  inversion predating GAT-4, do
  not bundle). Parent PASSed
  d9335a81 (golden 1 flip +
  id122 77 + census verified;
  round-trip ruled in-scope;
  wall_dir micro-fix HELD for
  parent gate) and ordered the
  dest-LOS filing: JEF-578 filed
  (dest range-before-LOS order,
  deduped vs EXC-GAT catalogue,
  no EXC number). t1hh reaped.
  fix-405-GAT-11 spawned (last
  8a). t1hj READY (in-block 43
  before hostile; 1 flip id124
  10->43; Gate net 0 at 385).
  Coordinator verification:
  GAT-20 re-home to explicit:19
  LEGIT (friend-mode deny:10,
  mask-0 ctype, no pending);
  Lean -2/+2 pairing clean;
  BUT (a) non-unit-arm
  regression: modes outside
  the 8-mode unit arm with
  Unit+pending went 43 pre-fix
  (C++ :5633 mode-independent)
  and Started post-fix ->
  round-tripped t1hj (restore
  deferred fallback verbatim
  + new Started->43 pin +
  re-gate); (b) spec :915
  catalogue line left OPEN
  with dangling gateLowlevel
  ref -> round-trip fix.
  Residuals (1)+(2) (43 vs
  faces/ctype/immunity order
  + self exclusion,
  coordinator body-proven
  both sides, preserved not
  introduced) FILED as
  JEF-579 (deduped, no EXC
  number). Round-trip READY:
  fallback restored verbatim
  + mode-63 pin Started->43
  + catalogue closed; worker
  gates green. Coordinator
  verified (fallback
  position/code, pin shape,
  catalogue, zero dangling
  refs, golden still exactly
  id124, explicit:19 friend
  mode a=21) + repaired one
  Lean doc cite (+6, named).
  Committed 74569612 (hooks
  green attempt 3; attempts
  1-2 wall_dir/vmtree race,
  rotating victims,
  standalone 17/17 between).
  JEF-405 Done with closeout
  comment; JEF-408 GAT-18
  cross-note confirmed
  posted. Batch-8a COMPLETE:
  14/14 landed (573 ea98c644,
  574 c4fed054, 575 00c37f9c,
  576 fe9ffe93, 535-arm1
  e1a8829a, 535-arm2
  bc6b878b, 535-arm3
  9f99de95, 409-merge
  b6401aee, 409-24 ed59ba9d,
  409-25 1dc75182, 405-C1
  bce1869a, 405-GAT-2
  2ad2e9d6, 405-GAT-4
  d9335a81, 405-GAT-11
  74569612). Filings this
  batch: JEF-577, JEF-578,
  JEF-579 (all Backlog,
  deduped, no EXC numbers).
  Awaiting parent gate/push;
  8b triage held for
  proposal approval.
- PARENT PUSHED 8a (remote
  49203357; 16/16 legs,
  3927 theorems; wall_dir
  flake did not bite; bring
  back after 2 more commit-
  time bites). 8b PROPOSAL
  SENT: 408 (8-arm table:
  GAT-21 consumes landed
  535 lookup, GAT-18 narrowed
  mask half, GAT-17 owns
  409-25 residual, GAT-20
  re-check at explicit:19)
  + 406 (GAT-9/15) + 414
  (GAT-29 suppression;
  triage splits 1v2). Wave:
  3 triage slices cap 3,
  verdicts before fixers.
  Tentative order 18-mask >
  21 > 17 > rest > 406 >
  414-last; size watch ~11
  max with 414-to-8c cut
  offered. 410/LOT/577-579
  to 8c+. Awaiting GO.
- 8b TRIAGE WAVE SPAWNED
  (parent GO, conds a-g; no
  pre-emptive cut): triage-
  408 / t1hk (8-arm table;
  post-8a re-verify all,
  GAT-21 post-535, GAT-20
  re-prove at explicit:19,
  GAT-18 mask-half only,
  merge-or-split per arm) +
  triage-406 / t1hm (GAT-9
  post-GAT-2 loci + GAT-15,
  split 1v2) + triage-414 /
  t1hn (suppression +
  packet shape, blast
  radius, wire legs, split
  1v2). All first_message
  sent. Outstanding: t1hk,
  t1hm, t1hn (turn 0).
  Rig queue: runtime legs
  after verdicts (serial).
  Next: collect 3 READYs,
  reconcile, post verdicts
  + arm table + fix order
  to parent before any
  fixer.
- t1hm triage-406 READY:
  both arms STILL-REPRO
  proven (GAT-9 dead gate
  :111-118 3 sub-cases;
  GAT-15 power :224-248,
  id67 pins 77); SPLIT 2
  commits w/ locus proof;
  runtime drafts (GAT-9
  GO-traffic absence,
  GAT-15 code byte);
  boundary notes for
  verdicts pkg: (i) GAT-29
  wire residual, (ii)
  :5482 passive skip at
  has_cooldown (absorb vs
  file), (iii) EXC-GAT-15
  label split. Outstanding:
  t1hk, t1hn.
- t1hn triage-414 READY:
  both arms STILL-REPRO
  proven (suppression
  closure :47-52; shape
  cooldown.rs:106-114);
  SPLIT 2 commits SHAPE
  FIRST (145 vs 154 pin
  edits); blast radius
  A-F enumerated (20
  callers, 9 triggered-
  failure goldens of which
  4 oracle-false EXC-GAT-
  5/10/28, DRT + 8 non-
  gate files); 577 disjoint
  (coordinate order);
  wire-byte runtime legs;
  U1 PlayerLoading scope
  open. Outstanding: t1hk.
- t1hk triage-408 READY (2
  msgs): all 8 STILL-REPRO
  proven at post-8a bodies.
  Narrowings: GAT-12
  (channeled+GO live,
  others vacuous); GAT-17
  (inversion+code live,
  dead+allow-dead CLOSED by
  3bedfaef; Lean diverged
  since, fix absorbs;
  skinning residual MERGED
  in-arm); GAT-18 mask-half
  only, NO overlap w/
  landed skip (no STOP);
  GAT-20 xor re-proved at
  explicit:19 (faction
  unstageable); GAT-21
  consumer gap intact
  (lookup dead_code;
  scope note: fix must
  UNION vote+lookup +
  H-group fixture).
  ALL 8 SPLIT (within-arm
  merges: 17+skin, 20
  xor+pet, 21 triple).
  Predicted flips:
  behind:10 51->10,
  explicit:2 101->10,
  explicit:26/27/28 9->10,
  bounce:2 allow->7;
  explicit:12 stays 103.
  Unresolved: real group
  rows + 8613 bits need
  MPQ/DB machine. Source
  triage COMPLETE 3/3.
  Next: runtime-8b serial
  RED legs, then verdicts
  to tracker + pkg to
  parent.
- runtime-8b / t1hp
  spawned (sole writer;
  brief sent): 5 406 legs
  + 414 arm1 L0-L4 + arm2
  L0-L3 (+L4 NOT-STAGED)
  + loopback shifts + 408
  legs incl GAT-20 attempt
  (NOT-RUNNABLE allowed)
  + GAT-17 raw-110 assert.
  Outstanding: t1hp
  (working) + t1hk/t1hm/
  t1hn held READY.
- t1hp progress: baseline
  gate_trace 17/17 green;
  406 RED 5/5 as predicted
  (9a Started+GO2, 9b/c
  Failed19, 15 Failed77,
  15b Started). Now on 414.
- t1hp progress: 414 gate
  9/9 as predicted (L0
  GREEN 5B; L1 RED 0pkt;
  L2/L3 GREEN guards; L4
  Failed70 order-doc;
  ARM2-L0 GREEN OK-shape;
  L1/L2/L3 RED 5B). Next:
  loopback shifts, then
  408.
- t1hp progress: 414 DONE
  (gate 9/9 + loopback RED
  pickpocket 114vs2,
  skinning 116vs2,
  TRY_AGAIN same-shape;
  patch reverted, green
  restored; L4
  NOT-STAGED). Now 408.
- t1hp progress: 408 DONE
  (17 probes: 14 RED + 3
  GREEN as predicted;
  GAT-20 NOT-RUNNABLE
  no-faction infra;
  GAT-21 3/3 RED; no
  oracle stops). Final
  verification running.
- t1hp READY (all finals
  quoted): 406 5/5 RED,
  414 gate 5G+4R +
  loopback REDs (temp
  patch reverted) + L4
  NOT-STAGED, 408 3G+14R.
  gate_trace +1365/-0
  single file, fmt+clippy
  clean, default suites
  unaffected. COORD
  VERIFIED: diff stat
  +1634/-0 total (worker
  file only + 3 known);
  31 probe fns; own
  ignored-runs reproduce
  8G/23R (extra = banked
  409-skina); full-set
  flips caught = wall_dir
  race at :1677/:1693
  (test-time only, small
  sets stable 6/6).
  Verdicts POSTED to
  408/406/414 (all
  Backlog). PACKAGE SENT
  to parent: 11-commit
  order (shape→406×2→
  408×8) + Q1 suppression
  defer (rec), Q2 absorb
  (rec), Q3 GAT-20 static
  evidence, Q4 synthetic
  H-rows (rec), Q5 U1-out
  (rec), Q6 17+skin merge.
  Awaiting fix GO. Fixers
  HELD.
- Parent FIX GO: Q1 shape-
  only defer approved;
  Q2 absorb one-liner;
  Q3 GAT-20 static
  evidence w/ 3 conds;
  Q4 synthetic H-rows;
  Q5 U1 out; Q6 merge
  confirmed; + COMMIT
  ZERO wall_dir micro-fix
  authorized (bit twice
  at 8a commit time).
  Order: micro-fix,
  414-shape, 406×2,
  408×8. t1hq fix-walldir
  SPAWNED (design-impl,
  test-only).
- 617a2a2d LANDED (commit
  zero): wall_dir per-test
  isolation, hook gates
  passed, holdout stashed
  + restored clean.
  t1hq reaped. t1hr
  fix-414-shape SPAWNED
  (shape only; GAT-29
  open; L4 self-staged).
- t1hr STOP on numbering:
  brief labeled shape
  EXC-GAT-30 but -29
  bundles suppress+shape
  and -30 is state arms
  (spec:935-937, Gate:1173
  /:2239 verified). COORD
  RULED: narrow -29
  (shape CLOSED, suppress
  OPEN for 8c), narrow
  Gate:1173 comment to
  suppress half, -30
  untouched. Naming
  repair for landing
  report. Fixer gated on.
- t1hr READY (silent,
  history): shape fix +
  L4 staged + pins swept,
  gates green. COORD
  REVIEW: perm-flag OR
  is oracle-FALSE (C++
  returns stored flag;
  IsSpellCDExpired false
  for permanent) — ROUND-
  TRIP sent (plain flag
  + discriminating pin)
  + stale cites :3402
  refresh. Rest of diff
  clean (no goldens,
  cast.rs/Lean-def/-30
  untouched, 27 sibling
  ignores intact).
- Round-trip part 1
  APPLIED (plain flag +
  L3b RED->green + cites).
  COORD found part 2:
  11 banked sibling byte
  asserts still old-shape
  (7b green-both FLIPPED
  in my rerun). Fixer
  updating all 11 +
  full ignored re-run.
- 753a2463 LANDED (8b
  1/11 shape): hook +
  lean/ci 16/16 at commit.
  Staging: ARM2 appended
  in HEAD, mid-file in
  worktree (deletion churn
  is the move; next
  staging deletes sibling
  bodies from worktree
  copy). JEF-414 updated,
  Backlog. t1hr reaped.
  t1hs fix-406-gat9
  SPAWNED (+Q2 one-liner;
  GAT-15 out).
  8b fix 2/11 LANDED
  68b658d1 (GAT-9
  bypasses + Q2;
  EXC-GAT-9 closed,
  GAT-13 passive half
  closed; gate.jsonl +3,
  cd.jsonl +3/2 flips;
  Gate 390; dead-allow
  0-packet residual;
  GAT-15 legs ride).
  JEF-406 stays open.
  t1hs reaped.
  t1ht fix-406-gat15
  SPAWNED (adopt
  in-tree legs; label
  split on close).
  Parent PASS on
  68b658d1 WITH
  CORRECTION: cd.jsonl
  is 98->98, 2 flips,
  0 adds (not +3);
  correction posted on
  JEF-406, commit
  un-amended. LESSON:
  count golden rows
  first-hand per commit,
  never repeat fixer
  arithmetic unverified.
  8b fix 3/11 LANDED
  0d9021a5 (GAT-15
  unknown-power 23;
  EXC-GAT-15 SPLIT:
  unknown CLOSED,
  health/creature OPEN
  residuals for parent
  filing decision;
  gate.jsonl 275->275
  exactly id67 flipped
  (counted); Gate 393
  buckets 102/210/12/69
  by full capture).
  JEF-406 DONE (both
  arms). t1ht reaped.
  408 order: numeric
  7-8-12-17-18-19-20-21
  (no deps proven).
  t1ht reaped. t1hv
  fix-408-gat7 SPAWNED
  (post-chain move +
  flag maintain; 7c red,
  7a/7b guards).
  Parent PASS 0d9021a5 +
  FILING RULING: pre-filed
  verify at bodies (health
  pool correct, op+code
  diverge; no creature
  check; CASTER_AURASTATE
  =18 by count) -> both
  real, shared locus ->
  filed JEF-580 Backlog
  P-JEF-11; cross-note on
  JEF-406 (stays Done).
  e1f92074 (408-GAT-7
  aura-state flag read
  post-chain; flag
  maintained tick +
  death-clear; goldens
  byte-identical;
  Gate 393->395 buckets
  102/212/12/69 by full
  capture; brief error
  overruled per Tier-1:
  power sits AFTER
  check_target post-GAT-4).
  t1hv reaped. t1hw
  fix-408-gat8 SPAWNED
  (behind-gate move +
  broadcast; behind:10
  flips 51->10).
  GAT-8 STOP-AND-REPORT:
  explicit-only move flips
  behind:7 id110 51->allow
  (mode-1 91038 custom-64
  + unit target); coord
  verified oracle-true 51
  (C++ :5576 block is
  mode-independent; :5740s
  gates pass for player
  caster + mode 1).
  Fork (E)/(X)/(M) + coord
  option (G) top-of-
  check_target non-
  explicit unit gate sent
  to parent for ruling;
  t1hw holding, tree
  pristine. Parent RULING:
  (G) APPROVED (X/E
  rejected); conds: (1)
  exactly id113 flips,
  id110 stays 51; (2) new
  Rust probe pins the
  non-explicit arm; (3)
  immunity residual +
  loot/resurrect/pet
  reachability stated
  in-commit; (4) broadcast
  wire-pinned unguarded
  by triggered. t1hw
  RESUMED. cf5cac7c
  (408-GAT-8 behind move
  + broadcast, ruling G;
  explicit post-xor/bounce
  + pre-dispatch non-
  explicit gate; exactly
  id113 51->10, id110/
  id269 hold 51; Gate
  395->400 buckets
  102/218/12/68 by
  capture; faces<behind
  latent inversion named,
  forced by arm order).
  t1hw reaped. t1hx
  fix-408-gat12 SPAWNED
  (channeled skip + GO
  exemption; smoke:11
  holds 97).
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
| JEF-488 | triage-488 / t1c7 (reaped) | 1 READY | STILL-REPRODUCES (2D-center band, no radii; oracle adds r1+r2); scope EXPANDS to 6 Rust sites (same root, enumerated); overlap: SPLIT convergent w/ 485-slice (quantities + call graphs disjoint); P-LOT-32 doc gap + xp.rs stale comment ride fix commit | RED proven (74.3 + 0.389 radii reads outside, exact H1); verdict posted | fix-488 / t1cr (reaped) | c50ba669 fix(rust): r1+r2 on all 6 sites + guid threading (7+2+41 callers), Lean ra/rb + radii pin, loot goldens 0 flips 7 adds (74.3-in/75.5-out), EXC-HON-2 CLOSED; coord-verified: multiset 0/7, probe+DRT green, 563 still RED, lean/ci.sh 16/16 (independent gate-488 run), hooks green; carries 563 ignored rider | Done |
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
| JEF-389 | - | - | - | - | - | a3a76f66 | Done |
| JEF-390 | - | - | - | - | - | b1b85409 + f7b8bdc6 + b5b6f991 + 630599eb | Done |
| JEF-391 | - | - | - | - | - | - | Backlog |
| JEF-392 | - | - | - | - | - | - | Backlog |
| JEF-393 | - | - | - | - | - | - | Backlog |
| JEF-394 | - | - | - | - | - | - | Backlog |
| JEF-395 | - | - | - | - | - | - | Backlog |
| JEF-396 | - | - | - | - | - | - | Backlog |
| JEF-397 | - | - | - | - | - | - | Backlog |
| JEF-398 | - | - | - | - | - | - | Backlog |
| JEF-405 | triage-405 / t1gv (held) | 1 READY | all 5 STILL-REPRO; C1 PROVED 1 commit; C2 SPLITS to 3 (GAT-2 / GAT-4 / GAT-11 disjoint loci+flips+thms) => 4 commits; flips dead:0 19->60, dead:1 19->97, combo:11 70->10, downrank:10 10->43, reagents pin 40->101 | RED 8/8 unit-level, all match goldens (GAT-1 100/Started; 2a 19/60; 2b 19/97; 3a 100/60; 3b 100/145; 4a 70/10; 4b 40/101; 11 10/43; wire byte asserted on non-triggered legs, t1h2) | fix-405-c1 / t1hf (reaped) + fix-405-gat11 / t1hj (reaped) | bce1869a C1 (LoC post-power !triggered; 3 flips; Gate 375->376; EXC-GAT-1/3 closed) + 2ad2e9d6 GAT-2 (seam split; restaged 2a->60 + 19 char-pin + 2b->97; flips dead:1 + smoke:4-input; Gate 376->386; EXC-GAT-2 closed; coord-verified: 6 probes, DRT, lean/ci.sh 16/16, hooks green; 3 legs held back) + d9335a81 GAT-4 (targets-first reorder + null-skip carve-out + early-arm round-trip; 1 flip combo:11; downrank:8 77; EXC-GAT-4 closed, EXC-GAT-18 narrowed open; Gate 386->385; coord-verified: 6 pins, DRT, lean/ci.sh 16/16, hooks green attempt 2; GAT-11 leg held back) + 74569612 GAT-11 (in-block 43 before hostile + deferred fallback round-trip + spec catalogue close; 1 flip id124 10->43; :8 77, :9 43; GAT-20 leg re-homed explicit:19; Gate net 0 at 385; coord-verified: 4/4 pins, DRT, lean/ci.sh 16/16, hooks green attempt 3 after 2 wall-race flakes) | Done |
| JEF-406 | triage-406 / t1hm | 1 READY | STILL-REPRODUCES proven (GAT-9 dead gate 3 sub-cases; GAT-15 unknown power :224-248) | RED proven 5/5 (t1hp) | fix-406-gat9 / t1hs (reaped) | 68b658d1 (GAT-9 bypasses+Q2; EXC-GAT-9 + GAT-13 passive half closed; gate.jsonl +3, cd.jsonl 98->98 ids 40/41 flipped per parent correction, Gate 390) + 0d9021a5 (GAT-15 unknown-power 23; EXC-GAT-15 split, health/creature OPEN residuals; gate.jsonl exactly id67 flipped, Gate 393 buckets 102/210/12/69 by capture); coord-verified both: legs green, red sets exact, hooks + lean/ci.sh 16/16 | Done |
| JEF-407 | triage-407 / t1j3 (held) | 1 READY | all 3 STILL-REPRO: (a) unknown 145 vs handler silent drop + triggered 145 vs allow (known:2/triggered:0 must move + smoke:4,9/precedence:1,2 to silent); (b) passive ungated client-path-only (fix handler-only, internal allows both sides); (c) self-negative BAD_TARGETS missing (helper is_positive_spell_for exists). CALL: SPLIT 3 commits, unknown-drop first before suppression | runtime draft (scripted CMSG driver, wire bytes; rig secondary) | fix-407a t1jd DONE, fix-407b t1jg DONE, fix-407c t1jj DONE | 78a10fc2, f0f0ff45, e7520d64 | Done |
| JEF-408 | triage-408 / t1hk | 1 READY | all 8 arms STILL-REPRODUCES proven at post-8a bodies (GAT-7 flag read; GAT-8 behind pos+send; GAT-12 narrowed: channeled+GO live; GAT-17 narrowed: inversion+code live, allow-dead closed by 3bedfaef side effect; GAT-18 mask half only, no overlap w/ landed skip; GAT-19 triple: OR+args+self; GAT-20 xor re-proved at explicit:19; GAT-21 consumer gap, fixture needs H-group); SPLIT all 8 (within-arm merges: 17+skinning, 20 xor+pet, 21 triple) | RED 14 + GREEN 3 (7a/7b guards, 19ctrl; GAT-20 NOT-RUNNABLE no-faction; t1hp) | fix-408-gat7 / t1hv (reaped) + fix-408-gat19 / t1j0 (reaped) + fix-408-gat20 / t1j1 (reaped) | e1f92074 (GAT-7) + cf5cac7c (GAT-8 ruling-G move + broadcast; exactly id113 flips, id110/id269 hold; Gate 395->400); coord-verified: 4/4 legs + 19ctrl + DRT green first-hand, 400/400 sets + buckets by capture, emission sites 2, (G) model list == explicit list, cond-3 reachability at bodies; + 84627c20 (GAT-12 channeled-skip + GO exemption; zero golden flips, 275 rows byte-identical first-hand; Gate 400->402, buckets 102/220/12/68 by capture; fail tag kept bare per GAT-7/8 convention); coord-verified: oracle re-read, 2/2 adopted legs live-green, ignored set 5 guards + 10 RED, hook 16/16; + 1a552869 (GAT-17 alive-state inversion 110/10 + merged skinning arm; exactly 3 flips id128/200/238 101->10, inputs identical first-hand; Gate 402->410, buckets 103/227/12/68 by capture; 17c restaged to 110 via MPQ 8613 Targets=0x402, record sha re-derived first-hand; hook failed once on stale loopback corpse-pickpocket pin, round-tripped to 10, full workspace green on retry); coord-verified: oracle order+bodies, 110 enum-counted, 3/3 legs live-green, ignored set 5 guards + 7 RED, fail tag bare; + 86b5126c (GAT-18 mask half: non-friendly null-unit 9->10 + triggered skip, landed GAT-4 skip untouched pure-context; exactly 5 flips id152/153/154 + id265/267 itemcast 9->10, inputs identical first-hand with per-row item proof; aura20:4 stays 9 via GAT-7 arm, adjudicated; Gate 410->414, buckets 103/230/13/68 by capture; check_target span corrected to :753-1443 measured); coord-verified: 2/2 adopted legs live-green + GAT-4 pin holds 77, RED corroborated from diff minus-lines, ignored siblings intact, hook green; + 2aeca03f (GAT-19: check-time damage-OR dropped, pair-aware two-arg positivity incl self, EXC-GAT-19 CLOSED; zero golden moves, gate.jsonl 275 rows byte-identical first-hand via Lean-only pre-Rust regen; Gate 414->418, buckets 104/233/13/68 by capture; pin scoped instant-only per :1724 unguarded recheck, delayed positive damage-only named coordinator-owned residual; dispel check/exec skew dispel-only named; charm/original-faction dispel sub-arm unported named); coord-verified: 19a + 4 new pins live-green + entry unit test, 19ctrl ignored-green, 21a/b/c ignored-RED, hook green; 2 arms pending (GAT-20/21). PARENT COND on order (2aeca03f review): GAT-21 brief must re-prove predictions at post-GAT-20 code before writing, esp. bounce:2 allow->7 (GAT-20 rewrites the xor the bounce arm reads); any 21-probe failure-mode change under GAT-20 stops and reports pre-write. Q3 conditions bind on GAT-20. + 4f140b7f (GAT-20: enemy {6,53} / friendly {21,35,45,57,61} xor-proxy gates + mode-35 reroute to explicit-unit + pet/charmed positivity rule, Q3 static-proof shape; exactly 1 flip modes:5 id229 allow->deny:10, inputs identical first-hand; explicit:19 stays deny:10; Gate 418->426, buckets 104/241/13/68 by capture; mode-53 RED-first approved + mode-35 absorbed same-arm (coord-verified explicit sets + :5576/:5738-5747 + :2658/:6600); flip revision EMPTY->{modes:5} coord-ruled after DRT must-trip; pet-after-immunity order + faction/duel/PvP/FFA named residuals; mode-61 LOS find REFUTED pre-filing — IsIgnoreLosTarget zero C++ callers, dead code); coord-verified: RED 5 failed + 6 passed first-hand, 11/11 live-green, DRT green, 21a/b/c failure modes unchanged (Started want 7/7/10), holdouts pure-additive, hook green; 1 arm pending (GAT-21). IN-FLIGHT t1j2: post-GAT-20 re-proof ACCEPTED (21a/b/c modes unchanged Started want 7/7/10; bounce:2 derived at current bodies); flip set locked {id222 bounce:2 allow->deny:7} + 535-H-leg assert update + 0 aura flips; bounce 0-arg is oracle-faithful per :5581 (coord-corrected the residual label), shapeshift arm + probe approved, 535-held adoption approved. + e5bda1ad (GAT-21 11/11: bounce UNION chain-vote+group-lookup + no triggered skip + shapeshift/mount interrupt arms in oracle order; :5578 outer scope, :5581 positivity bounce-only (coord round-trip: fixer first nested interrupts under positivity, corrected); exactly 1 flip id222 bounce:2 allow->deny:7, inputs identical first-hand; aura 56 GROUP_H=9004 sync echoes, 0 verdict flips first-hand; 535-held adopted body-identical + arm2 H-leg Started->Failed(7); Gate 426->434, buckets 104/249/13/68 by capture; bounce 0-arg oracle-faithful per :5581, GAT-19 untouched; live-DB H pairing synthetic residual); coord-verified: restructured block at bodies + non-positive debuff twin, 21a/b/c + shapeshift live-green, gate DRT 63/0/6, aura suite 32/0/1, siblings 414 4G/1R + 535-arm1 RED + 19ctrl/skina GREEN, theorems=prints=434, hook green. ALL 8 ARMS LANDED, t1j2 reaped. CLOSED @8b-closeout per parent 1a552869 review: residual-(i) PROVEN UNREACHABLE, named disposition on JEF-408, no filing. DBC census (16,332 recs, 2-anchor validated cols): 30 death-only spells = 25 corpse-only (no unit target either engine) + 4 skinning (loot arm, in-scope) + 2584 (sole C++ cast Player.cpp:4636 triggered self; sole Rust cast script_hooks.rs:278 SelfCast triggered:true; :5593 !triggered guard skips it, both agree Started; not player-castable). Zero Ex3-0x1000 spells. Proof posted on JEF-408. | Done |
| JEF-409 | triage-409 / t1gy (held) | 1 READY | 22/23/24/25res STILL-REPRO; 25skin RESOLVED via MPQ (8613 rangeIndex=12, min0/max5 => diverged-counterpart, route via corrected generic arm); 22+23 MERGE PROVED (same block/surface) => 3 commits; 572 arm consumed; GO-target excluded | RED 7/8 (22-Z Started/89; 22-bonus F89/Started; 23 F89/Started; 24-min Started/118; 24-unset F89/Started; 25-res F89/Started; skin-B Started/89; skin-A GREEN char-pin F89 both-deny, t1h2) | - | b6401aee + 1dc75182 | Done |
| JEF-410 | triage-410 / t1j6 + 8d g16a/b/c (all reaped) | 8d READY x3 | 8d: STILL-REPRO all CheckItems arms (cast-item 5-flip scoping Q; EX3 live at 1.12.1; disenchant gate-vs-484; ammo+dism absorbed per Q2) | RED-before each arm then GREEN-after 9/9 (29 banked probes adopted in-commit; goldens: 5 flips fix-1, 0 flips fixes 2-9) | fix-410-g16a..h / t1ks/t1kw/t1kz/t1m1/t1m3/t1m5/t1m7/t1m9/t1mc (reaped) | c6d90bea + dbcb5db0 + 4b9cf016 + 74aa7230 + 9e327939 + 363de23b + 9df72d2f + e62525fc + f633a6b6 (9/9 PASS, Gate 492->581; maxHeartbeats 2M cap held all 9 arms, no raise — final seven-arm head + 45-leaf tail; EXC-GAT-16 CLOSED in full) | Backlog (NO Done until parent push decision) |
| JEF-411 | triage-tail / t1mf | keep-as-named-exception | 'skips ALL' OVERSTATED (in-target-block only; pre/post-target gates run); real-22027 corpse-shape nuance | Run-1 probe green at NOW-expect (Started/Failed10-char) | - (keep needs no fixer) | - (no commit) | Backlog (kept) |
| JEF-412 | triage-tail / t1mf | keep-as-exception | all legs confirmed keep; UNSTAGEABLE (no charm state; source-only verdict) | - (unstageable) | - (no fixer) | - (no commit) | Backlog (kept) |
| JEF-413 | triage-413 / t1j4 (held) | 1 READY | (a) code 47-vs-99 STILL-REPRO; (b) triggered skip STILL-REPRO (av:7 + av:8 by-aura both flip allow); position rides same EXC (Rust-last vs C++ mid-chain, move post-check_target/pre-power); (c) AV-vs-virtual STILL-REPRO as shape but behaviorally vacuous, NOT architectural (only AV overrides C++; fix as exhaustive match). CALL: ONE commit; flips av:2,6,11 -> deny:99 + av:7,8 -> allow, av:9,10 hold | 3/3 RED banked (47->99/Started/Started), all verified first-hand via cast.rs revert | fix-413 / t1jm + gate t1jn | 4777f151 | Done |
| JEF-414 | triage-414-reverify / t1jb (held) | 1 READY | Suppression divergence re-proven (fail cast.rs vs C++ :4530; shape landed). AUDIT: 7 TRUE (reagent:7 id82, aura20:5 id102, pet:8 id210, triggered:1 id269, triggered:3 id271, bounce:2 id222, deadgate:0 id272) + 4 FALSE (->407/410-GAT-5/413). GO-f deps all landed (407, 410-GAT-5, 413, 577). Suppression LANDED 6f1b4147: EXC-GAT-29 CLOSED, Gate 492, 7 packet flips / 0 verdict flips | gate_trace DRT green (leg12 103 passed) + full lean/ci.sh 16/16 + hooks green | - | 6f1b4147 | Backlog |
| JEF-415 | triage-tail / t1mf + Run-1 | STILL-REPRO (player +5yd-only correction, creature +2.25) | landing re-check, player/creature split | staged deny-89 + control Started | fix-415 / t1mm | ea7e9bcc (GAT-33 CLOSED; goldens byte-identical; must-trip by temp-disable) | Backlog (closeout flip) |
| JEF-416 | triage-tail / t1mf + Run-1 | STILL-REPRO on real spells (U-GAT-2 witness FOUND: 13278 +30 hits) | per-effect dispatch (non-caster unit + any-effect votes) | staged deny-89/deny-42 | fix-416 / t1mq | a5c671b7 (GAT-34 CLOSED; exactly 1 golden flip id224 allow->deny:10; U-GAT-2 multi-explicit residual open) | Backlog (closeout flip) |
| JEF-417 | triage-tail / t1mg | SCOPE REPORT (no fix assumption) | GAT-30/31/32 all CONFIRMED unmodeled; no faithful minimal slice for any family; keep-OUT recommended | - (scope only) | - (no fixer) | - (no commit) | Backlog (kept) |
| JEF-450 | - | - | - | - | - | e225d892 | Done |
| JEF-451 | - | - | - | - | - | - | Backlog |
| JEF-452 | triage-452 / t1br | 1 READY | all 6 arms STILL-REPRODUCES proven at bodies (player.rs:1700-1704 sole pct writers; ai.rs:2663 block hard-0; aura.rs:394-442 3-arm dispatch; no 47/51 consts; no spell-crit store; no block pct; zero resist-display writers); overlap: DRV-5+479 MERGE, DRV-6 writer-rides/reader-splits, DRV-13 shared-seam SPLIT, DRV-14/15/28 disjoint SPLIT | RED proven 5/5 probes + DRV-14 no-probe disposition; verdict posted | fix-drv5-479 / t1bw (killed) | 67096936 merged w/ 479 (cascade + DRV-6 writer; Derived 368->373) + db20c7ce DRV-6 reader (Derived ->375; EXC-DRV-6 closed) + 6ba648e8 DRV-13 production (Derived ->382; EXC-DRV-13 closed) + 6c9bd431 DRV-14 store B-narrow (Derived ->388; EXC-DRV-14 closed) + 51b0673f DRV-15 pct (Derived ->391; EXC-DRV-15 closed) + a19f0b7a DRV-28 display (probe_drv28 + 7 tests green; roll-independence proven; +8 thms Derived ->399; EXC-DRV-28 closed); coord-verified: oracle 3-site sign rule + zeroing, cites exact, 0 ignores left, lean/ci.sh 16/16, hooks green | Done (all 6 arms landed) |
| JEF-453 | triage-453 / t1cw | 1 READY (via message) | all 7 arms STILL-REPRODUCES proven at bodies (7/8/9/20/21/29/30; 21 masked until DRV-10); DRV-25 creature path STAYS CLOSED + PET-PATH RESIDUAL found (re-init overwrites holy, no force — needs adjudication); arms separable, interplay mapped (DRV-13 under 7/9; 20/21/29 order-free) | RED 8/8 (7 arms + 25pet): armor 20v70, AP 20v180, mods [0,0], disarm 1.29 uncut, mult 1.29 unscaled, happy==unhappy 72.45, dead HP 132v0, pet 45v51, pet-holy -100v0; verdict posted | 8 fixes serial, arms 30,29,8,25pet,9,20,21,7 (fixers reaped; see closeout prose) | 039f37a6 (30 gate+sync) + d5e8cf95 (29 happiness) + d5a8fc4e (8 pet AP) + 1fca0ee8 (25pet holy force, cross-note on 490) + e4ec46bb (9 stat-delta) + 296d06d2 (20 disarm) + 2ac4b66f (21 mult+floor) + a973e551 (7 armor agi); coord-verified each: probes green, lean/ci.sh 16/16, hooks green; Derived 428 | Done (all 8 arm commits; closure names all) |
| JEF-454 | triage-454 / t1dp | 1 READY | all 6 sub-claims STILL-REPRODUCES proven (16a/b/c/d, 17a/b); SPLIT-5 approved, order 16b->16d->16a, 17->16c; seams to 455 named | RED 3/3 + 2 characterization pins (Group A in s9x2); verdict posted | 5 fixes serial: fix-454-16b / t1ds, fix-454-16d / t1dv, fix-454-16a / t1dx, fix-454-17 / t1dz, fix-454-16c / t1f1 | 2e9450fa (16b equip-spell) + 896e3f52 (16d item-set + tally rider) + 87bdc0e7 (16a enchant) + 3e2fcbdb (17 multi-row) + eb467e4c (16c ammo); coord-verified each: probes green, lean/ci.sh 16/16, hooks green, independent gates PASS; Derived 464 | Done (all 5 arm commits) |
| JEF-455 | triage-455 / t1dq | 1 READY (via message) | 7x STILL-REPRODUCES proven (10,12,18,19,22,23,26); DRV-11 CONTRADICTED production-half + Lean residual (spellmod landed pre-filing; pet-caster aside -> JEF-571); DRV-24 KEEP (C++ UB, parent-gated) | RED 14/14 + 1 GREEN keep-pin (Groups B+C in s9x2); verdict posted | 7 fixes serial: 22 / t1f3 + 10 / t1f5 + 19 / t1f7 + 18 / t1f9 + 23 / t1fc landed; 26,12 queued (24 = keep, no commit) | 367b46db (22) + a14d5294 (10+11res) + 25dee87d (19) + d00b3373 (18) + ea226632 (23 school gate) + 26/12 per Linear Done Dec 16 | Done |
| JEF-456 | - | - | - | - | - | 920fb753 + 0a372f89 (+EXC-DRV-31 keep) | Done |
| JEF-464 | - | - | - | - | - | - | Backlog |
| JEF-465 | - | - | - | - | - | - | Backlog |
| JEF-472 | - | - | - | - | - | - | Backlog |
| JEF-473 | - | - | - | - | - | - | Backlog |
| JEF-474 | - | - | - | - | - | - | Backlog |
| JEF-475 | triage-475 / t1b4 | 1 READY | STILL-REPRODUCES claims 1/3/4 (equip_apply move+bind only :1272-1284, zero cooldown refs; no NO_EQUIP_COOLDOWN; 176 never emitted; cast gate unseeded); claim 2 SPLIT — C++ RESETS swapped weapon hand in combat (Player.cpp:7086-7091, 1.7.0 rule, coord-verified), Rust never resets => NEW defect to file; weaponChangeTimer throttle absent in Rust (zero refs, coord-verified) => NEW defect to file. Cond-c: blast radius bounded (Map.cooldowns + add_cooldowns forced exact match; C++ coverage = all slots/classes, ON_USE-only, 0x80 exempt, login exempt). Fix scope: 475 = 30s lockout store+gate ONLY; 176 send stays JEF-472 (residual) | RED confirmed: probe_475 equip lands, no cooldown entry; GREEN after | fix-475 / t1bb (design-impl) | 82325643 | Done |
| JEF-476 | - | - | - | - | - | - | Backlog |
| JEF-477 | - | - | - | - | - | - | Backlog |
| JEF-478 | triage-478 / t1c4 | 1 READY | fill-gap STILL-REPRODUCES (alive-only vs C++ dead-inclusive :8229); GO-caster clause CONTRADICTED (C++ GO fill EMPTY; Rust fallback ADDS victim — 2nd divergence, needs data check); execute-pin CONTRADICTED as blanket (dispatch true; per-arm gaps damage/heal/energize/threat MISSING Rust gates => NEEDS-SCOPE-REPORT, unfiled); std-AoE + script rows pins hold; Lean has NO victim model (U1 comment-only). Overlap: SPLIT-ORDERED ADJUDICATED (486 first; backstop-home scope Q with parent) | RED proven (dead excluded, live fill; exact H1); verdict posted | fix-478 / t1ck (killed) | 3bedfaef fix(rust): fill usable := !hostile + cast dead-target exception, probe adopted + 5 antireg + 2 cast tests, 0 flips 5 adds, U1 closed, cite 6->9; coord-verified: :8229/:5706, goldens exact, s9x2 38/38, map lib 1011/0/4, lean/ci.sh 16/16, hooks green | Done |
| JEF-479 | triage-479 / t1bs | 1 READY | STILL-REPRODUCES (materialization pin confirmed; single writer player.rs:1700-1704 called once at :871; 3127-proxy + block-0 proven; C++ cascade confirmed); overlap agrees w/ 452 (DRV-6 writer-rides-479 nuance adopted); EXC-CBT-10 label CONTRADICTED + CORRECTED (CBT-10 = creature JEF-510; player-block-0 = DRV-6) | RED proven via DRV-5 probe (shared writers) + 4-stimulus draft; verdict posted | fix-drv5-479 / t1bw (killed) | 67096936 merged w/ 452-DRV-5 (see 452 row); residuals: aura totals zero till DRV-13, learn_spell latch at next refresh, feral hardcoded, no goldens for seam | Done |
| JEF-480 | - | - | - | - | - | - | Backlog |
| JEF-481 | triage-481 / t1bq | 1 READY (silent finish, harvested from history; missing-report noted) | all 6 claims verified (5 STILL-REPRODUCES + seal pin; 0x142 = chain mask entry.rs:524 correct there; family-gate nuance behavior-masked); golden impact predicted (47 lines bytes-only 322->1024, 0 outcome flips; fixture-only flip = must-trip) | RED proven (probe_481 flag-10 shape misclassifies); verdict posted | fix-481 / t1bv (killed) | ec4458fa fix(rust): bit-10 0x400 family-blind, gate dropped, probe adopted, goldens 47 lines bytes-only 0 flips, U-AUR-3 closed; coord-verified: golden JSON-proof, probe green, siblings RED, lean/ci.sh 16/16, hooks green | Done |
| JEF-482 | - | - | - | - | - | - | Backlog |
| JEF-483 | - | - | - | - | - | - | Backlog |
| JEF-484 | - | - | - | - | - | - | Backlog |
| JEF-485 | triage-485 / t1c6 | 1 READY | all 5 claims verify (gap STILL-REPRODUCES: no 1.5 floor at motion.rs:2687-2689 vs Unit.cpp:10418-10422; pins hold; fan-out superset incl anticheat); overlap: SPLIT from 488 w/ locus proof (no shared writers, convergent); 2 doc defects in scope (F1 rides 485, F3 rides 488); F5a = JEF-565 filed, F5b unresolved-needs-dedupe; full report on disk | SHAPE FLIP (coord ruling verified at bodies): 1-line floor DEAD — C++ has TWO readers (0-arg raw Unit.h:432, 1-arg conditional; =true is a comment). New shape: combat_reach_of stays raw + new floored reader feeds reach_between + anticheat raw-composition; probe revised (bite pair 5.0->5.833 is the RED leg); verdict superseded openly on issue | fix-485 / t1cn (killed) | a9d1bcfe fix(rust): two-reader shape (raw stays + floored reader feeds reach_between + anticheat raw), 6 legs, F1 cite fixed, no goldens/defs; coord-verified: oracle overloads, bite RED->GREEN, Buru/anti pinned, map lib 1017/0/3, lean/ci.sh 16/16, hooks green; carries 488 ignored rider | Done |
| JEF-486 | triage-486 / t1c5 | 1 READY | STILL-REPRODUCES all claims (no execute backstop, no dead-target attrs; Lean caller-side comment FALSE for mid-exec window); overlap: SPLIT-ORDERED ADJUDICATED (486 first; merge condition fails w/ locus proof); fix = entry preds + apply backstop + Lean liveness input | RED proven (holder lands on dead victim, exact H-RED); verdict posted | fix-486 / t1cf (killed) | 6e5b4515 fix(rust): :1611 backstop + entry predicates + LOAD-BYPASS, probe + control + mirror tests, 0 flips 5 adds, U-AUR-2 closed, cite 270->279; coord-verified: oracle bodies, goldens exact, map lib 994/0/5, lean/ci.sh 16/16, hooks green; carries 478 ignored rider | Done |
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
| JEF-506 | triage-506 / t1c2 | 1 READY | STILL-REPRODUCES proven (no attacker 123 term at :2224; C++ adds at :609-611); 448/449/490 path re-verified current; 450-overlap PROVED at bodies but SPLIT stands (disjoint loci, shared atom = 123 const only; no merge pre-authorized); dedupe holds | RED proven (probe_506 0.25000003 vs 0.125 exact H1; 448/449/490 pins all green); verdict posted | fix-506 / t1c9 (killed) | 60ad5001 fix(rust): 123 const + one-line pen add, probe adopted, 4 rd-pen adds + 0 flips, EXC-CBT-6 closed, Combat cite 210->211; coord-verified: goldens content-keyed, regression green, map lib 984/0/8, lean/ci.sh 16/16, hooks green | Done |
| JEF-507 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, CBT-7 meleespell; triage pending) | - | - | - | Backlog |
| JEF-508 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, CBT-8 autohit; triage pending) | - | - | 196ed984 | Done |
| JEF-509 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, CBT-9 evade; triage pending) | - | - | 77af45ad | Done |
| JEF-510 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, CBT-10 avoid; triage pending) | - | - | - | Backlog |
| JEF-511 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, CBT-11 victimcrit; triage pending) | - | - | - | Backlog |
| JEF-512 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, CBT-12 elemblock; triage pending) | - | - | 1d6e96d8 | Done |
| JEF-513 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, CBT-13 crush; triage pending) | - | - | - | Backlog |
| JEF-514 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, CBT-14 positivity; triage pending) | - | - | - | Backlog |
| JEF-515 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, CBT-15 GOreflect; triage pending) | - | - | - | Backlog |
| JEF-516 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, CBT-16 float; triage pending) | - | - | - | Backlog |
| JEF-517 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, CBT-17 holyread; triage pending) | - | - | d1d31579 | Done |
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
| JEF-532 | triage-532 / t1gh (held) | 1 READY | STILL-REPRODUCES proven all 3 arms (charges leak + s2 displace + BC overwrite) | RED proven all 3 (probe_532 x3); verdicts posted | fix-532-2 / t1gr (killed) | arm 2 LANDED a8399f37 fix(rust): per-index presence port, 1 flip id188, EXC-AUR-4 narrowed (area remainder -> JEF-576), AuraStack 279->281; arm 3 LANDED ffd3e6a0 fix(rust): refresh recompute + BC leg (40,0), 0 flips, EXC-AUR-5 closed, AuraStack 281->285; arm 1 LANDED 9185ed64 fix(rust): charged-only rebuild, oracle-shaped split (charges green, stack RED/574), 0 flips, EXC-AUR-2 narrowed, AuraStack 285->291; coord-verified all (gates green) | Done |
| JEF-533 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, AUR-3/7/9 coexist 3 arms; triage pending) | - | - | - | Backlog |
| JEF-534 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, AUR-6/8/10/13 excldata 4 arms; triage pending) | - | - | - | Backlog |
| JEF-535 | triage-535 / t1gw (held) | 1 READY | 3 arms STILL-REPRO; arm1 citation fixed (:3769-3786); arm2 cast-arm NEEDS-SCOPE-REPORT (EXC-GAT-21 unowned); arm3 large keep-one-commit | RED all 3 (arm1 BL1+BL2 coexist 2 vs oracle displace; arm2 H1/H2 Started vs B-control Failed-7; arm3 stat delta 30 BOTH, t1h2) | - | e1a8829a + bc6b878b + 9f99de95 | Done |
| JEF-536 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, AUR-14/15/16/17/19 skips 5 arms; triage pending) | - | - | - | Backlog |
| JEF-537 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, AUR-20/21 narrow 2 arms; triage pending) | - | - | - | Backlog |
| JEF-538 | exc-sweep / t1b3 | 0 READY | NEW (sweep filing, AUR-22/24/26 funnel 3 arms; triage pending) | - | - | - | Backlog |
| JEF-539 | triage-539 / t1c3 | 1 READY | STILL-REPRODUCES proven (overflow not reject — precision correction); no eviction machinery; C++ limit subsystem fully read (scoring incl ~440-line debuff table); dedupe verified; SCOPE Q for parent: IsNeedVisibleSlot absence — fold alloc gate into fix or separate | RED proven (33 holders + 17 holders, both exact H1); verdict posted | fix-539 / t1cc (killed) | a1fa1f20 fix(rust): eviction + scores + DebuffLimit + 7-arm need-slot fold, probes adopted + 6 new tests, 3 golden flips + 0 adds, EXC-AUR-23 closed, cite 259->270; coord-verified: oracle bodies, goldens exact, map lib 992/0/6, lean/ci.sh 16/16, hooks green; carries 478+486 ignored riders | Done |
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
| JEF-557 | triage-tail / t1mh + Run-2 | STILL-REPRO all-4 (GCD-6 filed claim FALSE first-hand -> not-a-bug) | map+gate/clamp/subtraction sequence (GCD-4 rides CD-5) | Run-2 staged 3 + latent pin; GCD-3 3500-vs-3000 | fix-557-gcd2 / t1mx + fix-557-gcd3 / t1mz | 63044476d + 60122d8c (GCD-2 CLOSED; 4 paired cd flips; two-commit, NO squash) + 06bf081c (GCD-3 CLOSED; 1 probe flip 3500->3000; GCD-6 not-a-bug) | Backlog (closeout flip) |
| JEF-558 | triage-tail / t1mh + Run-2 | STILL-REPRO all-3 (CD-8 U3-open synthetic-only; fade also double-mods) | CD-5 rearm + CD-8 choosing + CD-10 ranged (+GCD-4 tick rides CD-5; fade fold-in; item-tail rides CD-8/CD-10) | Run-2 staged 3 + latent GCD-4 pin | fix-558-cd5 / t1n1 + fix-558-cd8 / t1n3 (+coord completion) + fix-558-cd10 / t1n5 | 310f32897 (CD-5+GCD-4; 4 verdict + 50 gcd moves) + c9bb6791e (CD-8; 5 store + cdfloor cascade; CD-9 NARROWED) + 493161c6e (CD-10 + item-path tail LANDED; 2 probe flips) | Backlog (closeout flip) |
| JEF-559 | triage-tail / t1mg + Run-1 | STILL-REPRO (23-visibility proven pre-commit; no send-path change) | DONT_REPORT ripple, flip set enumerated pre-landing | staged + 23-packet end-to-end proof | fix-559 | 8c9779782 (GATE-7 CLOSED; exactly 8 flips deny:60->deny:23) | Backlog (closeout flip) |
| JEF-560 | triage-tail / t1mg + Run-1 | STILL-REPRO (creature-clean fixture; bits verified) | gate scope 2-cell (player-only + autorepeat-exempt) | staged 2 legs + control | fix-560 | 5916e904 (GATE-11 CLOSED; exactly 3 cd.jsonl moves) | Backlog (closeout flip) |
| JEF-561 | triage-475 / t1b4 (split) + Run-2 | STILL-REPRO (main/off; ranged UNSTAGEABLE 2-timer remainder) | swing reset Delay*pct combat-gated | staged RED 1500/1200 | fix-561 / t1n6 | c92468d47 (main/off CLOSED; 2 probe flips; 0 golden flips; ranged residual EXC-TMR-1 open) | Backlog (closeout flip) |
| JEF-562 | triage-475 / t1b4 (split) + Run-2 | STILL-REPRO (GCD half skipped: no first-hand category) | weapon-change throttle gate/arm/tick | staged RED allowed/W2 | fix-562 / t1n7 | 47536f709 (throttle CLOSED; 1 probe flip refused-39/W1; 0 golden flips; R1/R2 residuals) | Backlog (closeout flip) |
| JEF-563 | coordinator legs | proven | NEW (offhand gate inventory.rs:956-958 demands dual-wield for ALL offhand; C++ Player.cpp:9701-9709 exempts shields/holdables; blocks DRV-6 shield setup) | RED proven (shield equip rejected w/ 433 skill; probe bypasses w/ direct row) | triage-563 / t1c8 (1 READY) | STILL-REPRODUCES (gate denies all offhand w/o 674; C++ weapons-only; 2H arm structural-only; relics N-A both; sigil nonexistent); C5: NO Lean equip model exists (greenfield-or-defer Q WITH PARENT); U2 aside: no 674-auto-learn equivalent (flagged, out of slice) | RED proven (Err(14) vs Ok(16), exact H1); verdict posted | fix-563 / t1ct (reaped) | ed744497 fix(rust): denial conditioned on type 13|22, two-hand arm kept, DRV-6 shield setup unblocked; new Equip mini-model (8 thms, audit-clean), P-EQP-1 row, NOT-diffed stated; coord-verified: 6/6 pins green, 0 golden moves, map lib 1025/0, lean/ci.sh 16/16 (independent gate-563 run), hooks green; no riders left | Done |
| JEF-564 | coordinator filing (478-triage split) | - | NEW (4-arm execute backstop: damage/heal/energize/threat dead-target gates; C++ :297/:1748/:1958/:3403 vs gate-free Rust arms; must land before 478 fill) | 5 deny legs RED->GREEN + 4 allow-controls (fixer-written) | fix-564 / t1ch (killed) | 28e5e746 fix(rust): 4 per-arm dead gates + caster-alive threat, new ExecuteGate seam (4 preds 6 thms), P-THR-26 gated, 0 flips 5 adds; coord-verified: oracle arms, goldens exact, s9x2 34/34, map lib 1003/0/5, lean/ci.sh 16/16, hooks green | Done |
| JEF-565 | triage-565 / t1cx | 1 READY (silent finish, history-verified) | NEEDS-SCOPE-REPORT: mechanism confirmed (:10426 real, Rust inflates absent to 1.5) but arm defensive-dead BOTH stacks (all callers pre-gate membership); options (a) close no-delta vs (b) 3-line hardening of reach_between ONLY (raw twin excluded — would diverge from :240); +2 asides (leeway bonus, GetAttackDistance) listed, unfiled | mechanism leg RED 5.8333335v5.0 (exact pair); scope report posted; parent ruled Q2 option (b) hardening | fix-565 / t1dm (reaped) | d8f55681 fix(rust): reach_between zeroes the missing-victim term (asymmetric per :10426), 2 legs, Lean LootRights +2 thms (Loot 257); coord-verified: RED->GREEN, lib 1047/0/1, lean/ci.sh 16/16, hooks green | Done |
| JEF-566 | triage-566 / t1cy | 1 READY (silent finish, history-verified) | STILL-REPRODUCES arm (b) only, shape-only delta 1.5 = 1.333 offset + 0.167 floor; arm (a) settled verified; full :240 context: C++ has TWO fly-hack sites, :237-244 cadence has NO Rust counterpart (scope Q: formula-only vs +cadence port); consumer chain verified; no Lean/goldens/spec row (greenfield in fix) | live probe_485 pins current z16-fire/z14-quiet GREEN = the red leg (z14-quiet contradicts :240; fix flips it); verdict posted; parent ruled Q3 formula-only | fix-566 / t1dj (reaped) | 05c0bdc9 fix(rust): fly-hack allowed uses pure :240 formula (probe_485 flipped, raw twin deleted), new Anticheat Lean seam (5 thms); coord-verified: RED->GREEN, lib 1045/0/2, lean/ci.sh 16/16, hooks green | Done |
| JEF-567 | coordinator misfile | - | DUPLICATE of JEF-566 (same :708-vs-:240 site, same bite pair; filed before discovering 566 existed) | - | - | - | Duplicate |
| JEF-568 | coordinator filing (566-triage finding, Q3) | - | NEW (chase fly-hack cadence :237-244 has no Rust counterpart; 566 is formula-only) | - | future batch | cd18fe79 | Done |
| JEF-569 | coordinator filing (565 aside i, Q4) | - | NEW (melee leeway bonus +2.66yd absent; C++ :10440 vs comment-only Rust) | - | future batch | 87939c06 | Done |
| JEF-570 | coordinator filing (565 aside ii, Q4) | - | NEW (attack_distance adds 2.0*reach; C++ GetAttackDistance has no reach term; may prove intentional) | - | future batch | 57041149 | Done |
| JEF-571 | coordinator filing (DRV-11 systemic aside, Q5) | - | NEW (pet-caster spellmod owner rule; apply_spell_mod misses owner mods) | - | future batch | 40fb568a | Done |
| JEF-572 | triage-572 / t1gg | 1 READY | STILL-REPRODUCES proven (combat-range via flags arm; speed-source conditional pass) | RED proven (probe_572 snared-but-running discrimination); verdict posted | fix-572 / t1gq (killed) | 96cd5980 fix(rust): XZ reader + ability arm + exact 2D port, 7 thms, 0 goldens moved, Loot cite 261->268; coord-verified: oracle order exact, bit-exact 4.97, map 1152/0/5, lean/ci.sh 16/16 | Done |
| JEF-573 | triage-573 / t1h1 (held) | 1 READY | STILL-REPRO all claims; DBC: 9 aura-58 arms incl 5421 | RED both (t1h2, coord re-ran) | fix-573 / t1h3 (held) | ea98c644 fix(rust): swim id 107->58 + 2 probes + Lean pin (Coeff 288) + P-COE-36; coord-verified gates on commit content, hunk-clean staging | Done |
| JEF-574 | triage-574 / t1gx (held) | 1 READY | STILL-REPRO both claims; ONE-COMMIT PROVED incl rescale (6 pieces); 1 flip fab-s4 stack 1->2; no dose verdict string | RED (probe stack 1 vs 2, t1h2) | fix-574 / t1h4 (reaped) | c4fed054 feat(rust): dose gate + capped rescale, 1 flip fab-s4, EXC-AUR-1 + EXC-AUR-2 stack half closed, AuraStack 291->296; coord-verified: diff read, gates on commit content, hunk-clean staging, siblings RED post-pop | Done |
| JEF-575 | triage-575 / t1gz (held) | 1 READY | TRIGGER STILL-REPRO; NONE half ALREADY-FIXED by 532-2 => narrows to trigger; EXC-AUR-28 free; U3 _-arm sub-pin for GO | RED (trigger pair 2 holders, D1 control 2, t1h2) | fix-575 / t1h5 (reaped) | 00c37f9c fix(rust): trigger struck 11->10 + U3 residual pin, 0 flips 3 adds id188 identical, EXC-AUR-28 CLOSED, AuraStack 296->298; coord-verified: diff read, goldens key-compared, gates on commit content, hunk-clean staging, siblings RED post-pop | Done |
| JEF-576 | triage-576 / t1h0 (held) | 1 READY | STILL-REPRO; scope refines filing: 27-OUT, 133-OUT, 129-JOINS; guard 6/35/119/128/132/129; separation from 575 proven | RED (PARTY pair 2 holders, t1h2) | fix-576 / t1h6 (reaped) | fe9ffe93 fix(rust): area guard 6/35/119/128/132/129 + 129 define, 0 flips 3 adds, EXC-AUR-4 CLOSED 27 re-homed to EXC-AUR-14, AuraStack 298->301; coord-verified: diff read, goldens key-compared, gates on commit content, hunk-clean staging, siblings RED post-pop | Done |

| JEF-577 | triage-577 / t1j5 (held) | 1 READY | generic max/min STILL-REPRO (1500-1528); combat reach STILL-REPRO (1473-1498); face-124 ALREADY-FIXED pre-filing (need_face since 3b7b1a7d4); dest range STILL-REPRO (990-1044); filing 54-clause CONTRADICTED (54 runs for triggered both engines). Fix: wrap 3 arms in !(triggered||by_aura), extend need_face, leave dest-LOS + :5780-mirror unguarded; must not pre-empt 578 (order + LOS untouched) | 5/5 RED banked (89/118/89/89/89), all re-quoted pre-fix by fixer | fix-577 / t1jp + gate t1jq | fc7cf1d6 | Done |
| JEF-578 | triage-578 / t1j7 (held) | 1 READY | STILL-REPRO (dest 950-1062: range 89/118 before LOS 42; oracle :5797<:5826<:5837). Zero golden moves expected (all dest goldens unset). 577-first composition confirmed (577 wraps range only, LOS stays unguarded). SCOPE FORK: minimal (LOS between reagents+range) vs oracle-verbatim (LOS first, also fixes reagents-vs-LOS); triage recommends verbatim | 1/1 RED banked (89->42), re-quoted pre-fix by fixer | fix-578 / t1jr + gate t1js | d7ecb4fb | Done |
| JEF-579 | triage-579 / t1j8 (held) | 1 READY | Arm A STILL-REPRO + filing code corrections (pending+immunity=103 not 77; pending+faces=54 not 100; behind NOT divergent); fix = move LOWLEVEL to post-LOS/pre-alive (fixes ctype/immunity/faces/alive one move). Arm B STILL-REPRO; fix = victim!=caster guard in arming chain. CALL: SPLIT 2 commits (block move vs arming guard, different loci). New pins, no flips | 4/4 Arm-A RED banked (109/103/54/10->43), re-quoted pre-fix; Arm-B RED (43->Started) staged | fix-579a / t1jt + gate t1jv | ff5e9a81 (Arm A) + 351644ac (Arm B) | Done |
| JEF-580 | triage-580 / t1j9 (held) | 1 READY | BOTH ARMS STILL-REPRO. Arm1 health shape (Rust < + 77 vs C++ <= + 18; no 18 const either side); FILING CORRECTION: flips id57 allow->18 (use-all equality), id60 77->18, id61 allow->18 (coordinator-verified: mechanics + fixture 91024 pct50 + goldens all agree). Arm2 creature exemption (is_creature AND NOT pet-registry; Lean needs CasterInfo extension). MERGE one commit (same region/def/goldens/row, shared const 18). Out of scope: :5537 CheckCast aura-state gate | 9/9 RED banked (a1/a2/a3 + b1/b2; 4 guards green), all adopted green | fix-580 / t1jy + gate t1jz | adfc6cea | Done |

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
- EXC-DRV-31: Rust stat base_value register dead (zero BaseValue writers; items flow via item_base) — structural keep, formula exact on the implemented domain; enchant production owned by DRV-16, which must route to TOTAL_VALUE+display, never item_base (parent Q1 ruling, batch 5b).
- EXC-DRV-24: negative max-power input — C++ uint32 cast is UB (wraps huge in practice), Rust saturates to 0 — never replicate UB (Rust-safer keep, HON-4 precedent; parent Q3 ruling, batch 5b).

## 8c loop checklist (coordinator heartbeat)

- Live: triage-580 (t1j9), triage-414-reverify (t1jb), runtime-8c (t1jc). Held idle for verdict-stage follow-up: t1j3-t1j8 (wave1+2 triage).
- t1jc progress: banked 414 ARM1 re-run @5cefb562 matches banked values (L0 green, L1 RED Failed(76) wire 0 want 1, L2/L3 green, L4 Failed(70) wire 0 = GAT-5 record). 407 staged 5/5 RED (triggered-unknown 145->Started; client-unknown 1pkt->0; client-passive Started+1pkt->silent; triggered-untaught-passive 145->Started; self-neg-mode25 Started->10; fixture custom 91981 mode25+0x002 after 91006 read positive via target fallback). FIXER NOTES: 407b obsoletes live probe_414_arm2_l2 (passive+GCD 1pkt pin moves to triggered post-414); 407a fix must restage banked L0 (same staging, asserts pre-407 packet). 413 staged 3/3 RED (code 47->99; triggered 47->Started; byaura 47->Started; no position probe — cost-0/reagentless can't fail post-BG gates; no arm-c vacuous probe). t1jc corroborated the 99 enum count + :5832-33 skip + :5840-45 pre-power position first-hand at C++ bodies. 577 staged 5/5 RED (generic-max-trig 89->Started; generic-min-trig 118->Started; combat-trig 89->Started; dest-trig 89->Started; generic-max-byaura 89->Started; golden rangeout stances on proven-clear rays; face-124 + 54-clause not staged per brief). 410 staged 7/7 RED (GAT-5 trig-finisher 70->Started; GAT-6 gate raw-mark 10->Started; GAT-6 clear post-expiry cp=1/tgt/Some->0/EMPTY/None; GAT-14a creature-rank Started->77; 14b flat-mod Started->77; 14c scaling 77->Started; 14d pct-mult Started->77; GAT-16 skipped). FIXER NOTES: GAT-6 gate-half invalidates combo_tests raw-mark comment (test still passes post-fix); 14a rank=skill-value(players)|level(creatures) capped maxLevel*5; 14b/d goldens pin holder path only. 578 staged 1/1 RED (dest range+wall 89->42; fork-robust via reagentless spell, both fork options agree; fork discriminator NOT staged; verified via temp controls since removed). 579 staged 5/5 RED (ArmA ctype 109->43, immunity 103->43, faces 54->43, dead 10->43; ArmB self 43->Started; filing corrections corroborated first-hand: 103 not 77, 54 not 100; order-robust staging). Now staging JEF-580 (last).
- t1jb READY (held): audit NO-GO, 11 cells 7T/4F, L0-L4 target right cells. t1j9 READY (held): 580 both REPRO, merge 1, verdict posted to tracker, leg forwarded to t1jc (stages last).
- Next: collect t1j9 verdicts (post to tracker, forward 580 leg to t1jc), t1jb audit table (GO-f evidence), t1jc RED inventory; then verdicts package + fix order to t168 (410 split ruling, 578 scope fork, 579 split-2, GAT-14 follow-up scope).
- DONE 2026-12-17: all 8 verdicts posted to tracker; t1jc FINAL (31 RED + 4 guards, 580 9/9 last; side findings 1-5 recorded incl on_self_res fixer note + L0 stale-comment note); verdicts package + 16-commit fix order sent to t168, awaiting GO (5 rulings: 410 split, 578 fork, 579 split, GAT-14b/d scope, L2 migration). Held: t1j3-t1j9, t1jb, t1jc (10, idle, for fix-stage follow-up). NO fixer spawns until parent GO.
- Parent GO received 2026-12-17: (1) GAT-16x8 to 8d, 8c = 16 commits; (2) 578 oracle-verbatim LOS-first, zero-flip prediction binding; (3) 579 split-2 confirmed; (4) GAT-14b/d pre-filing reachability verification before closeout (file if reachable, else named disposition); (5) 407b restages L2 to triggered-silence, suppression names it in flip set. Fix order: 407a, 407b, 407c, 413, 577, 578, 579A, 579B, 580, GAT-5, GAT-6, GAT-14a/b/c/d, 414-suppression. fix-407a LANDED 78a10fc2 (1/16): 6 flips FH-counted inputs-identical as predicted, id157 holds, L0 restaged ignored, Gate 435, hook gates passed. Split-patch via stash dance (conflict resolved both-sides, suite 65/0/39 after, stash dropped). fix-407b spawned (t1jg, sole writer). t1jg predicts 4 flips (id38 gcdcd:8 deny:60->unknown; id79/116/273 allow->unknown). STOP-and-report resolved: 406-GAT-9 pair (gat9b + Q2 pins) WILL break under handler drop (Default staging now client-path) — authorized in-slice restage to skip_known (options-only, pins preserved), named in commit. t1jg Rust green: L2 moved GCD-60->pet-76 (triggered skips GCD both sides :5498, so the suppression-flip pin needs a triggered passive FAILURE).
- fix-407b LANDED f0f0ff45 (2/16): handler passive silent-drop (client-path taught passive -> UnknownSpell, 0 packets). 4 flips FH-counted inputs-identical as predicted (id38 gcdcd:8 deny:60->unknown; id79/116/273 allow->unknown). Gate 435->437 both cites (t1jg round-trip, capture-measured 104/252/13/68). L2 restaged to triggered pet-76 silence (suppression names it in flip set per GO-5). 406-GAT-9 pair + Q2 restaged to skip_known options-only (bodies untouched, pins preserved). Split-patch via stash dance (single conflict, stash-side additive holdouts kept, suite 67/0/37 after, stash dropped, 407c still RED). t1jd/t1jf/t1jg/t1jh reaped. fix-407c spawned (sole writer).
- fix-407c LANDED e7520d64 (3/16): handler self-negative BAD_TARGETS arm (client-path player negative explicit-unit self-cast -> Failed 10 + packet). 0 flips FH-verified (275 rows byte-identical, 0 golden-diff lines; id161/162 stay deny:10, now via handler arm). Gate 437->447 both cites (capture 104/260/13/70; +10/-0 theorems, explicit 8-sets identical both sides). Probe-only Started->deny:10 shape per GAT-4b precedent. EXC-GAT-10 CLOSED in full; JEF-407 Done. 579b still fails at banked 43 (positivity dodge, not 10). Split-patch via stash dance (single conflict, stash-side additive holdouts kept, suite 68/0/36 after, stash dropped). t1jj/t1jk reaped. fix-413 spawned (sole writer).
- fix-413 LANDED 4777f151 (4/16): AV shredder gate code/skip/position (99 const, triggered+byaura skip, post-check_target/pre-power, exhaustive BgKind match). 5 flips FH-counted inputs-identical as predicted (av:2/6/11 deny:47->deny:99; av:7/8 deny:47->allow; av:9/10 hold). Gate 447->446 both cites (capture 102/261/13/70; -6/+5). EXC-GAT-28 CLOSED in full; JEF-413 Done. Landing incident 2 (after GAT-18): commit-msg hook twice rejected the subject (uppercase "AV" start vs lowercase rule); in-flight lowercase-subject commit landed while parent STOP was in transit — parent took over cleanup + holdout restore (explicit-ref pop, +1444/-0 additive, 33 ignores intact) and removed 5 pollution paths verified inside the migration-leftovers stash. STANDING STASH RULE: stash ops ONLY with explicit stash@{n} ref, only on own current-slice labeled stashes; NEVER bare pop; any unexpected stash behavior -> STOP all git work and report before any further git command. RULE EXTENSION (GAT-14a slip, t1k4 ran unauthorized stash/pop, clean round-trip, index collapsed harmlessly): fixers never run any git stash operation, full stop — this line goes verbatim in every fixer brief. fix-577 spawned (sole writer).
- fix-577 LANDED fc7cf1d6 (5/16): triggered/byaura range-tail skip (3 arms wrapped, need_face byaura half, dest-LOS + faces-54 unguarded, order untouched). 0 flips FH-verified (gate.jsonl absent from diff; 275 rows byte-identical). Gate 446->455 both cites (capture 102/266/17/70; +9/+9, pure-additive). 5/5 probes RED-before (89/118/89/89/89) then Started. JEF-577 Done, no EXC. Split-patch clean under new rule (explicit-ref pop, stash-side taken both conflicts, suite 76/0/28 after, own stash dropped, foreign intact). t1jp/t1jq reaped. fix-578 spawned (sole writer).
- fix-578 LANDED d7ecb4fb (6/16): oracle-verbatim dest LOS-first (LOS block above reagents+range, same guards, old below-range block deleted). 0 flips FH-verified (gate.jsonl absent from diff; 275 rows byte-identical). Gate 455->460 both cites (capture 102/267/21/70; -5/+5 moves + 5 order pins, name-sets diffed first-hand). Probe RED-before 89 then 42+wire. JEF-578 Done, no EXC. Split-patch clean (explicit-ref pop, stash-side both conflicts, suite 77/0/27 after, own stash dropped, foreign intact). t1jr/t1js reaped. fix-579A spawned (sole writer).
- fix-579A LANDED ff5e9a81 (7/16): LOWLEVEL block move post-LOS/pre-alive (ahead of :5706+ run; Arming chain + self-guard untouched = Arm B). 0 flips FH-verified (gate.jsonl absent from diff; 275 rows byte-identical). Gate 460->464 both cites (capture 102/271/21/70; +4/+4 pure-additive). 4/4 probes RED-before (109/103/54/10) then 43+wire. JEF-579 stays open for Arm B. Landing nit: commit-msg hook rejected uppercase-LOWLEVEL subject once (same rule as 413); recommitted lowercase, hooks green. Split-patch clean (explicit-ref pop, stash-side both conflicts, suite 81/0/23 after, own stash dropped, foreign intact). t1jt/t1jv reaped. fix-579B spawned (sole writer).
- fix-579B LANDED 351644ac (8/16): LOWLEVEL self-exclusion guard (victim!=caster on fail arm only; swap half untouched per C++ :5611-5613 non_caster_target). 0 flips FH-verified (gate.jsonl absent from diff; 275 rows byte-identical). Gate 464->466 both cites (capture 102/273/21/70; +2/+2 self_unit/self_swap, both propext). Probe RED-before Failed(43) then Started. JEF-579 Done (arms A+B). Split-patch clean (explicit-ref pop, expected gate_trace conflict resolved stash-side, suite 82/0/22 after, own stash dropped, foreign intact). t1jw/t1jx reaped. fix-580 spawned (sole writer).
- fix-580 LANDED adfc6cea (9/16): CheckPower health-first sub-arm (<= fails new const 18, else passes outright) + creature exemption (non-pet, unheld powers). 3 flips FH-counted inputs-identical as predicted (power:3/7 allow->deny:18, power:6 deny:77->deny:18); creature arms probe-only per GAT-4b. Gate 466->472 both cites (capture 103/273/21/75; +1 none +5 full). 9/9 probes RED-before then green; 4 guards hold. EXC-GAT-15 CLOSED in full; JEF-580 Done. Split-patch via target-reconstruction (12 sibling blocks + 6 stale banners excluded; 580 banner committed per 407/413 precedent; HEAD-missing-blank anomaly at GAT-19a/instant-pin junction handled). Clean explicit-ref pop (no conflict), suite 91/0/13 after, own stash dropped, foreign intact. Landing note: commit hooks took ~15min (full gates); parent status check answered mid-flight. t1jy/t1jz reaped. fix-GAT-5 spawned (sole writer).
- fix-GAT-5 LANDED ad065287 (10/16): combo gate skipped for triggered casts (!triggered-only, no by-aura half per Spell.cpp:7105). 1 flip FH-counted inputs-identical as predicted (combo:10 id95 deny:70->allow). Gate 472->474 both cites (capture 103/275/21/75; +2 propext). Banked leg RED-before (Failed(70)) then green. EXC-GAT-5 CLOSED in full; JEF-410 stays open (GAT-6, GAT-14a/b/c/d). Split-patch via target-reconstruction (5 sibling fns + stale banners excluded; patch needed explicit trailing newline). Explicit-ref pop hit the expected gate-file conflict (upstream-empty/stash-adds x2: banner + GAT-6/14 holdouts); resolved take-stash, suite 92/0/12 after, own stash dropped, foreign intact. t1k0/t1k1 reaped. fix-GAT-6 spawned (sole writer).
- fix-GAT-6 LANDED 914fc5c4 (11/16): overpower window by expiry clearing (cast-time reactive conjunct dropped, gate combo-target-only; new update_reactives tick sweep). 2 flips FH-counted inputs-identical as predicted (combo:7/8 id92/93 deny:10->allow). Gate 474->473 both cites (capture 103/275/20/75; -3/+2). Banked legs RED-before then green. EXC-GAT-6 CLOSED in full, U-GAT-4 retired (8966-8973 read first-hand: arming producer). Coordinator spec touch: U-GAT-4 retirement line (named). form_power third-arm restage accepted (old arm pinned the deleted read; new arm pins the sweep). Split-patch via target-reconstruction (9 sibling fns + 5 stale banners excluded; 414-L0 found already in HEAD; 410 banner committed with GAT-6-CLOSED note). Explicit-ref pop, expected 2 conflicts take-stash, suite 94/0/10 after, own stash dropped, foreign intact. t1k2/t1k3 reaped. fix-GAT-14a spawned (sole writer).
- fix-GAT-14a LANDED efa4c589 (12/16): power-cost rank by creature level (capped maxLevel*5), players keep 0. 0 flips FH-verified (goldens byte-identical; pre-regen survey: all 9 creature rows perlvl-0). Gate 473->480 both cites (capture 106/280/20/74; +7 pins, flat_eq rewrite full->propext sole mover). Banked leg RED-before (Started) then green. EXC-GAT-14 rank arm CLOSED, narrowed OPEN (14b/c/d). Slip note: t1k4 ran unauthorized stash/pop mid-slice (clean round-trip, index collapsed, content intact); post-slip integrity re-ran post-pop (14a green, siblings at banked values). Split-patch: gate hunk exactly the adopted probe. Explicit-ref pop, 1 conflict take-stash, suite 95/0/9 after, own stash dropped, foreign intact. t1k4/t1k5 reaped. fix-GAT-14b spawned (sole writer).
- fix-GAT-14b LANDED f2deab30 (13/16): school flat power-cost modifier read (GetInt32Value field at spell school, clamped 7 slots; post-pct pre-floor; use-all early-returns first). 0 flips FH-verified (gate.jsonl absent from diff; 275 rows byte-identical; use-all/health/unknown rows cannot move by construction). Gate 480->484 both cites (capture 106/284/20/74; +4 propext pins, flat_eq no class change). Banked leg RED-before (Started) then green Failed(77)+wire 77. EXC-GAT-14 14b arm CLOSED, narrowed OPEN (14c/d). In-commit: banked probe cite :7073->:7080 one word (verified at body: flat read is :7080); value pin on player branch, creature branch executes under 14c probe (named split). Split-patch: gate hunk exactly the adopted probe; explicit-ref pop, 1 conflict take-stash (upstream-empty/stash-adds), resolved file byte-equals stash, own stash dropped, foreign intact. Pre-commit: index held staged banked holdouts from an earlier split (found via status, content pure-additive verified) — reset mixed before staging, no content touched. t1k6/t1k7 reaped. fix-GAT-14c spawning (sole writer).
- fix-GAT-14c spawned t1k8 (sole writer, 14/16): creature-level scaling port (:7088-7089 region, attr-gated f32 divide + int32 trunc); banked 14c leg (Failed(77)->Started, 100/2.1013=47) adopts by ignore-removal; float-modeling flagged load-bearing with 434 stop rule; 14d/414/19ctrl/535/409 holdouts stay ignored.
- fix-GAT-14c t1k8 READY; gate t1k9 spawned (independent lean/ci.sh + 6 items incl per-theorem mover enumeration). Coordinator FH verification DONE pre-gate: goldens byte-identical (cmp clean, 0 files under lean/goldens in diff, 275 rows); census 488/488 (theorems=prints); buckets by own capture 106/266/20/74->106/266/20/96 (full +22 = 4 new pins verified full + 18; wrapped gatePower_unknown_zero_cost line accounted); name-set +4/-0 exact (4 scale pins); theorems diff removals = flat_eq hunk only; probe green (Started 0pkts); 14d RED holds; map lib 1288/0/11; spells 33/0 incl 3 new scaling tests; clippy/fmt clean. Rust f32 order mirrors C++ (:7088-7089 after :7080 flat, before floor); Lean divisor assoc matches; level-0 Rust/Lean agree at 0; zero-divisor cell unreachable (needs spellLevel 1327) with Lean-0-vs-Rust-saturate named residual. Mover attribution CONFIRMED by gate: exactly 18, all powerCost_* propext->full (gatePower/checkCast suspects were already full at HEAD; HEAD worktree comparison). Gate PASS 8/8; f32-vs-Rat scan witnesses off-by-one only at degenerate tiny-divisor shapes (sl1/cl6/pre1449 etc.), named in commit.
- fix-GAT-14c LANDED 4614e7b4 (14/16): creature-level scaling port (:7088-7089, attr-gated f32 divide + int32 trunc, post-flat pre-floor, gate+take sites). 0 flips FH-verified (cmp byte-identical, 0 files under lean/goldens). Gate 484->488 both cites (capture 106/266/20/96; +4 full pins + 18 movers). Banked leg RED-before Failed(77) then green Started. EXC-GAT-14 narrowed OPEN (14d). Split-patch: gate_trace target-reconstruction (worktree minus 6 holdout spans incl 14d probe + 3 banners), staged hunk exactly the 45-line 14c probe (+45/-0); explicit-ref pop, 1 conflict take-ground-truth, restored file byte-identical to pre-commit copy, own stash dropped, foreign intact. Dirt arithmetic closes (663/43 = 248/39 committed + 415/4 restored). Pre-commit hooks green 16/16. t1k8/t1k9 reaped. fix-GAT-14d spawned t1kb (sole writer, 15/16): pct-mult (1+x) port post-scaling pre-floor at gate+take; banked 14d leg (Started->Failed(77)) adopts by ignore-removal; :7087 cite must be verified FH (14b drift precedent); f32/Rat seam under 434 stop rule; goldens survey-first; 414/19ctrl/535/409 holdouts stay ignored.
- fix-GAT-14d t1kb READY; gate t1kc spawned (independent lean/ci.sh + 8 items incl mover enumeration + seam analysis). Coordinator FH verification DONE pre-gate: goldens byte-identical (cmp clean, 0 files under lean/goldens, 275 rows); census 492/492 (theorems=prints); buckets by own capture 98/123/171/100; name-set +4/-0 exact (4 pct pins); theorems diff removals = flat_eq hunk only (doc rewrap + simp line); probe green (Failed(77)+wire 77); map lib 1289/0/10; spells 36/0 incl 3 new mult tests (scale/trunc/floor-after); clippy/fmt clean. Oracle :7093 confirmed at body (pct-mult after scaling, before floor; use-all early-returns above); triage :7087 is a blank line (drift, same class as 14b). Lean zero-gate is provable in-model no-op (Rat exactness), honestly documented; live seam is Lean-gate vs Rust-f32 with content-trust bounds named. Mover attribution CONFIRMED by gate: exactly 151 = 143 propext->pq + 8 none->pq (8 named), 0/151 statements changed, HEAD worktree comparison. Gate PASS 8/8.
- fix-GAT-14d LANDED 57c8c9c4 (15/16): school pct multiplier port (:7093, (1+x) f32 + int32 trunc, post-scaling pre-floor, gate+take sites). 0 flips FH-verified (cmp byte-identical, 0 files under lean/goldens; mult key unemitted, no nonzero field staged). Gate 488->492 both cites (capture 98/123/171/100; +4 full pins + 151 movers). Banked leg RED-before Started then green Failed(77)+wire 77. EXC-GAT-14 CLOSED in full; JEF-410 stays open (GAT-16 rides 8d). In-commit: banked probe cite :7087->:7093 one word (verified at body). Split-patch: single-hunk extraction (14d probe merged with banked 578 banner in one diff hunk; banner lines stripped, header count fixed, purity re-verified 0 sibling lines); explicit-ref pop, 1 conflict take-stash (upstream-empty/stash-adds), resolved file byte-equals stash, own stash dropped, foreign intact. Dirt arithmetic closes (610/47 = 241/43 committed + 369/4 restored). Pre-commit hooks green 16/16. t1kb/t1kc reaped. fix-414-suppression spawning (sole writer, 16/16).
- fix-414-suppression LANDED 6f1b4147 (16/16): triggered failures send (fail closure unconditional; unknown silent via early return; triggered successes silent at execute path). 7 packet flips inputs-identical / 0 verdict flips (id82 reagent:7 40, id102 aura20:5 10, id210 pet:8 76, id222 bounce:2 7, id269 triggered:1 51, id271 triggered:3 124, id272 deadgate:0 23 silent->emit; 18 triggered allows + unknowns stay silent). Gate 492->492 (emitsFailurePacket_iff -> always + triggered pin true). EXC-GAT-29 CLOSED in full; JEF-414 stays Backlog in Linear (parent owns milestone push). Baseline lean/ci.sh 16/16 pre-commit (t1kk) + hooks green at commit. Holdout restore: 3 test files + PARITY via explicit-ref checkout (additive only: gate_trace +86/1 probe, aura_stack +74/1, target_select +29/1), suite 1294/0/5 after, own stash dropped, foreign intact. State reconcile: 389/390/409/450/455/456/508/509/512/517/535/568/569/570/571 flipped to Done per Linear Done Dec 16 + origin fixes; 407/413/577/578/579/580 untouched (already Done); 410 stays Backlog.
- 8d INVENTORY (parent GO 8d triage; no writers spawned): 3 unstaged holdout files = 189 insertions, 0 deletions, all additive, all belonging to LANDED batches — disposition each hunk: (1) gate_trace 6 hunks: 408 GAT-7/8/12 banner + 408 GAT-17/18/19 banner + 408 GAT-19 control probe (GREEN-both, ignored) + 577 banner + 578 banner + 579 banner — all Done issues, keep banked; 8d fixers must not touch. (2) aura_stack 1 hunk: 535 arm1 RED probe (ignored) — 535 Done, keep banked; stale adoption candidate for later cleanup, out of 8d scope. (3) target_select 1 hunk: 409 25-skin-A characterization pin (GREEN-both, ignored) — 409 Done, keep banked. Suite green at restore (1294/0/5). Holdouts stay in tree for the duration of 8d; next fixer split-patches around them per stash rule.
- 8d TRIAGE WAVE SPAWNED (parent GO triage-only; fixes need a second GO): triage-410-g16a (cast-item/consumable/traded-charge :7181-7255) + triage-410-g16b (target-item/equipped :7257-7298) + triage-410-g16c (focus/create-item/enchant + disenchant-vs-484/ammo/creature-dism adjudication :7300-7532+:7163-7174). All evidence-slice, read-only, cap 3. Rig queue: runtime RED legs after verdicts (serial, coordinator-scheduled). Next: collect 3 READYs, reconcile, post verdicts to JEF-410, STOP and report arm table + fix order to t168 for fix GO. Outstanding: GATING-TAIL TRIAGE — t1mg DONE (verdicts harvested: 417 GAT-30/31/32 all CONFIRMED unmodeled, keep-OUT recommended all, no faithful minimal slice; 559 all TRUE + ripple design + leg; 560 all TRUE + 2-cell leg; unresolved: 559-budget unverifiable, 23-packet end-to-end unconfirmed, 560-creature clean-fixture open) ; t1mh DONE (verdicts harvested: 557 all-4 CONFIRMED, sequence = faithful AddGCD port retires GCD-6 + subsumes 3/4, order map+gate/clamp/subtraction; 558 all-3 CONFIRMED, CD-8 U3-open synthetic-only, fade path also double-mods adjacent; 561 CONFIRMED divergent; 562 CONFIRMED; findings: Cooldown.lean line pins stale, MAPUPDATE default unverified; reaped after harvest) ; t1mf DONE (verdicts harvested: 411 keep-as-named-exception, 'skips ALL' OVERSTATED (in-target-block only; pre/post-target gates run), real-22027 corpse-shape nuance; 412 CONFIRMED all legs keep-as-exception, UNSTAGEABLE (no charm state); 415 CONFIRMED w/ correction (+5yd player-only, creature +2.25); 416 CONFIRMED on real spells, U-GAT-2 witness FOUND 13278 canonical +30 hits; line-drift: cast.rs cites stale 509-521->840-871, 549-550->917-918/1049-1050; Lean 2883/2945/2986 stale; reaped after harvest) ; NEXT: 417 verdict POSTED ; Run-1 DONE t1mj 9/9 GREEN (411 Started/Failed10-char, 415 deny89, 416a/b Started, 559 60+10B on 91061, 560a/b 60 on 91059/bits-verified, control Started; lib 1332/0/5; holdouts intact, reaped) ; verdicts POSTED for 411/412/415/416/559/560 (412 source-only UNSTAGEABLE) ; Run-2 DONE t1mk 10 RED + 2 pass-by-design (GCD-2 60-vs-Started, GCD-3 3500-vs-3000, GCD-6 0-vs-100 pinning AGREEMENT, CD-5 0-vs-2000, CD-8 exec+fade 7000-vs-8000, CD-10 1000-vs-3000, 561 main/off 1500/1200-vs-2000/1500, 562 swap ALLOWED; GCD-4 latent pin + 562-control pass by design; control Started; lib 1334/pass-only-reds; holdouts intact, reaped) ; verdicts POSTED all 11 (417 scope-only earlier) ; ORACLE CONFLICT adjudicated first-hand by coordinator: GCD-6 filed claim FALSE (Player.cpp:21853-21854 returns pre-record + SpellCaster.cpp:2114-2115; C++ records nothing = Rust) -> arm 4 NOT-A-BUG, probe pins agreement ; GCD-3 scope fork (haste factor missing, not just clamp) ; CD-8 fade-path fold-in ; 561-ranged UNSTAGEABLE (2 swing timers) remainder ; STATE: HEAD 370895ff, 4 unstaged files (STATE + 3 holdout/probe files), foreign stashes intact, disk 18Gi ; HUMAN GO in-session (t168 ratified: batch GO w/ screened recs, per-landing PASS unchanged) ; FIX 1/8 LANDED+PASS ea7e9bcc (GAT-33 CLOSED; parent verified FH: ignores 8->18, split-patch clean, hook-green-at-commit accepted as third route; tracker: comments only, NO Done flips mid-batch — parent flips at closeout) ; FIX 2/8 LANDED+PASS a5c671b7 (GAT-34 CLOSED; parent verified FH: 1 golden flip inputs-identical, cites 596x3, ignores 8->18 holds, 416 Backlog per closeout-flip; U-GAT-2 residual accepted) ; FIX 3/8 LANDED+PASS 5916e904 (GATE-11 CLOSED; parent verified FH: 3 cd moves verdict-payload only, gate 0-flip, cites current, subject intact, mangle accepted unamended; JEF-560 Backlog per closeout-flip) ; FIX 4/8 LANDED+PASS 8c9779782 (GATE-7 CLOSED; parent verified FH: 8 flips exactly as enumerated, cites current, cap unchanged, subject-only accepted; JEF-559 Backlog per closeout-flip; GO conditions satisfied) ; FIX 5a/8 LANDED+PASS 63044476d + 60122d8c (GCD-2 CLOSED; parent verified FH on combined HEAD: 4 cd moves paired, cites CD 148 + Gate 606 current, gate-557a exit 0; RULING: NO squash, two-commit landing stands with bisect note for closeout; GCD-6 disposition recorded; staging lesson: verify index-vs-worktree file list before commit) ; FIX 5b/8 verify: t1mz DONE harvested (haste+clamp, 11 pins CD148-&gt;159, probe flip 3500-&gt;3000 only, goldens untouched, cites 159 0-stale FH, audit 159 directives FH, oracle :21842-21851 FH) ; staged gate 1-line un-ignore only via exact patch slice, holdouts +86/+74/+29 intact ; full-gate lane gate-557b / t1n0 exit 0 (Cooldown 159/159, Gate 606/606, legs 3-16 green) ; FIX 5b/8 LANDED 06bf081c (GCD-3 CLOSED; single commit, hooks green at commit incl full gate; hook notes: partial-stage refusal worked around via reverse-patch shelve/restore, gitleaks needed homebrew PATH in coordinator shell) ; JEF-557 arm comment posted (no Done flip) ; holdouts restored (gate/aura/target unstaged, foreign stashes intact) ; t1mz/t1n0 reaped ; FIX 5b/8 LANDED+PASS 06bf081c (parent verified FH: goldens untouched 0 flips structural, CD 159=159 + Gate 606=606, gate-557b exit 0, index exactly 11, holdouts restored; JEF-557 Backlog; standing practice: gitleaks PATH + index-vs-worktree check) ; FIX 6a verify: t1n1 DONE harvested (CD-5 plain-path emplace-133 preserve-active + GCD-4 tick -100 min1; 20 new pins CD159->179; probe CD5 adopted w/ staging fix 7->351, green at 2000; Lean 179=179 FH, cites 179 0-stale FH, flag 0x2 FH at SpellDefines.h:1235, oracle AddCooldown :21871 + tail :21974-21981 FH single-fn both paths) ; goldens verified MECHANICALLY: 98 rows inputs-identical, 4 verdict flips (2 paired deny<->allow cascades boundary+mod), 50 gcd moves (46x -100 tick + 4 cascade re-arms incl 2x -101 explained), 0 store moves, gate.jsonl untouched ; item-path gap CONFIRMED real-but-unreachable (separate add_cooldowns_item never calls tail; only cat-351 flagged + its spells rec0 per fixer DBC read single-source, no DBC in tree) ; full-gate lane gate-558a / t1n2 exit 0 (Cooldown 179/179, Gate 606/606, leg12 151+7) ; FIX 6a LANDED 310f32897 (CD-5+GCD-4 CLOSED; 12 files, hooks green at commit) ; JEF-558 arm comment posted (no Done flip) ; holdouts restored (gate/aura/target unstaged, foreign stashes intact) ; t1n1/t1n2 reaped ; FIX 6a LANDED+PASS 310f32897 (parent verified FH mechanically: 4 verdict flips + 50 gcd moves as enumerated, CD 179=179, Gate 606, t1n2 exit 0; staging correction 7->351 accepted; RESIDUAL RULINGS: item-path CD-5 tail disposition EXPLICITLY at CD-10 landing, GCD-4 label accepted) ; FIX 6b takeover: t1n3 STOPped on Lean proofs (2-retry rule) with Rust+model landed; coordinator unblocked (by_cases on cat=0 outer cond — bare split attacked inner moddedDuration if; ite_eq_left/right, zero warnings) ; probes adopted + RED-before live via explicit stash (exec 6000/7000 + fade 6000/7000) + GREEN-after ; goldens re-emitted + mechanically enumerated (5 store 8100->8000 incl decoy, cdfloor cascade allow->deny oracle-true, inputs-identical, gate untouched) ; EXC pins restated (CD-8 plain, CD-9 narrowed) ; cites 179->184 + spec rows (CD-8 row + EXC + P-GAT-7 + pipeline + GCD-2 DRT cell incl backfilled 6a notes) ; clippy collapsible-else fixed, fmt clean, lib 1344/0/9 ; GATE-DISCIPLINE LESSON: hc lane tail-pipe masked ci.sh exit (GATE_EXIT=$? read tail) — real gate is unmasked CI_EXIT (hook runs bash lean/ci.sh directly) ; hook caught 4 unpinned flexible-simp warnings (fail-closed pin) -> converted all 4 to simp only via simp? sets, rewrapped <100 cols, real gate CI_EXIT=0 16/16 (CD 184/184, Gate 606/606) ; FIX 6b LANDED c9bb6791e (CD-8 CLOSED, CD-9 NARROWED; 10 files, hooks green at commit incl real full gate) ; JEF-558 arm comment posted (no Done flip) ; holdouts restored (gate/aura/target unstaged, foreign stashes intact) ; t1n3/t1n4 reaped ; FIX 6b LANDED+PASS c9bb6791e (parent verified FH mechanically: 1 verdict flip id74, 7 store moves, gate identical, CD 184=184, Gate 606; lane-masking lesson accepted as standing unmasked-CI_EXIT rule; coordinator completion after STOP accepted; item-path single-mod correction noted) ; FIX 6c LANDED 493161c6e (CD-10 CLOSED + item-tail LANDED per 6a ruling — file/keep fork closed, no filing; 9 files, hooks green incl real full gate CI_EXIT=0 unmasked 16/16 CD 201/201 Gate 606/606; JEF-558 all 3 arms + GCD-4 rider landed, Backlog; holdouts restored; t1n5 done ; FIX 6c LANDED+PASS 493161c6e (parent verified FH: goldens byte-identical 0 flips, CD 201=201 0 stale, Gate 606; item-path disposition LANDED accepted, fork closed no filing; residuals accepted for closeout; JEF-558 complete pending closeout flip) ; FIX 7 verify: t1n6 DONE harvested (swing reset main/off, oracle :7075-7093 + SET/RESET FH, 6 equip sites, Delay-zero skip, combat gate; probes adopted, RED-before live main 1500/off 1200 + GREEN-after; goldens byte-identical tmr/cd/gate; Timer 333->340 +7 pins, cites 340 0-stale FH, audit clean; lib 1348/0/6; clippy targeted allow, fmt clean; real gate CI_EXIT=0 16/16 Timer 340/340 CD 201/201 Gate 606/606, leg12 157+2) ; residuals: ranged unlanded per ruling (EXC-TMR-1 home), unequip-path + field-write half pre-existing ; FIX 7 LANDED c92468d47 (8 files, hooks green incl real full gate CI_EXIT=0 unmasked 16/16 Timer 340/340 CD 201/201 Gate 606/606) ; JEF-561 arm comment posted (no Done flip) ; holdouts restored (gate/aura/target unstaged, foreign stashes intact) ; t1n6 done ; order: 562 LAST ; tracker: comments only, NO Done flips mid-batch ; FIX 7 LANDED+PASS c92468d47 (parent verified FH: goldens byte-identical, Timer audit 340 unique, 0 stale 333, Gate 606 + CD 201 held, ignores 11->9, leg12 2-ignored confirmed; residuals carry to closeout) ; FIX 8 verify: t1n7 DONE harvested (throttle gate/arm/tick, oracle CanEquip :9658 + EquipItem :10286-10307 + Update tick :1203-1209 + init FH, 3 prod files + 6 equip sites; probe adopted, RED-before live allowed/W2 + GREEN-after refused-39/W1; control nonweapon pre-existing live; goldens byte-identical no equip goldens; Equip 8->16 +8 pins, cites 16 0-stale FH, audit clean; lib 1349/0/5; clippy/fmt clean; real gate CI_EXIT=0 16/16 Equip 16/16 Timer 340 CD 201 Gate 606, leg12 158+1) ; residuals: GCD-half skipped (no first-hand category, R1), 472-sends + TMR-1-ranged pre-existing (R2) ; FIX 8 LANDED 47536f709 (10 files, hooks green incl real full gate CI_EXIT=0 unmasked 16/16 Equip 16/16 Timer 340 CD 201 Gate 606, leg12 158+1) ; JEF-562 arm comment posted (no Done flip) ; holdouts restored (gate/aura/target unstaged, foreign stashes intact) ; t1n7 done ; BATCH COMPLETE: all 8 tail fixes landed (415/416/560/559/557x2/558x3/561/562), STOPPING for batch closeout under parent direction (no push, no Done flips) ; order: 558-CD10(+item-path disposition), 561(main/off; ranged deferred), 562 ; tracker: comments only, NO Done flips mid-batch ; order: 558-CD8(fade fold-in), 558-CD10, 561(main/off; ranged deferred), 562 ; tracker: comments only, NO Done flips mid-batch ; order: 558(+fade fold-in), 561(main/off; ranged deferred), 562 (557-GCD4 rides CD-5) ; tracker: comments only, NO Done flips mid-batch ; STOP-REPORT 5a received (Rust done green, 4 oracle-true flips enumerated, Cooldown 143->149 staged, goldens pending, 2 same-error STOPs honored) ; coordinator diagnosed from verbatim error (single-simp unfolds getGcdCat inside arm-if while hnot stays folded, if_neg never fires) ; TWO-STEP SPLIT WORKED (no 477:38, no error lines — proof unblocked by coordinator diagnosis) ; fixer RELEASED to finish (goldens re-emit, clippy/fmt, full gate, census cites) then DONE ; order: 557-GCD3(haste+clamp), 558(+fade fold-in), 561(main/off; ranged deferred), 562 (557-GCD4 rides CD-5) ; tracker: comments only, NO Done flips mid-batch ; order: 557-GCD2, 557-GCD3(haste+clamp), 558(+fade fold-in), 561(main/off; ranged deferred), 562 (557-GCD4 rides CD-5) ; tracker: comments only, NO Done flips mid-batch ; order: 559 (flip-set + 23-visibility proof pre-commit), 557-GCD2, 557-GCD3(haste+clamp), 558(+fade fold-in), 561(main/off; ranged deferred), 562 (557-GCD4 rides CD-5) ; tracker: comments only, NO Done flips mid-batch ; order: 560, 559, 557-GCD2, 557-GCD3(haste+clamp), 558(+fade fold-in), 561(main/off; ranged deferred), 562 (557-GCD4 rides CD-5) ; order: 415, 416, 560, 559, 557-GCD2, 557-GCD3(haste+clamp), 558(+fade fold-in), 561(main/off; ranged deferred), 562 (557-GCD4 rides CD-5) ; 11/11 issues read in full by coordinator (bodies captured, 0 comments each verified via list-comments) ; (parent GO triage-only; fixes need second GO; JEF-581/582 queued behind; HEAD/origin 370895ff; JEF-410 Done by parent) — worktree hunk owners recorded pre-spawn: PARITY 1-line heartbeat (coordinator-owned); aura_stack +80 = JEF-535 arm1 IsNoStack probe (EXC-AUR-11, banked ignored, out-of-scope holdout); target_select +29 = JEF-409 25-skin-A characterization pin (banked ignored, out-of-scope holdout); gate_trace 6 hunks = banked ignored probes for LANDED batches (414-arm1, 408-GAT-12, 408-GAT-19, 413-byaura, 410-GAT-14d, 578-dest-range — all Done, holdouts). Fixers touch NONE of these; split-patch around all. ; Batch 8d 9/9 LANDED+PASS (f633a6b6 fix 9/9 16h, parent PASS received; t1mc+t1md reaped; t1mc late comment-swap caught pre-commit, landed correct staged set; holdouts restored: gate_trace 6 hunks + aura_stack + target_select full; foreign stashes intact; JEF-410 GAT-16h comment posted, still Backlog — NO Done until parent push decision; pre-commit hooks green incl full gate) ; fix-9 f633a6b6 (0 flips, Gate 581/581, cites 581x3, cap 2M unchanged, of_no_record restated w/ disarm hypothesis) ; NEXT: push done (b80f08df..370895ff); filings done uncommitted — JEF-581 trade follow-up + JEF-582 small gaps (both P-JEF-11 Backlog, dedupe clean), JEF-410 x-ref comment posted (keeps documented, still Backlog per parent); record rows at next docs commit + gating tail (411/412/415/416/417 + 557-562) still queued ; t1m9 REAPED at fix-9 spawn (fix-8 report harvested, PASS received, no follow-up pending) ; fix-8 e62525fc LANDED+PASS (0 flips, Gate 576, 66->67 self-correction recorded). ; t1m7 REAPED at fix-8 spawn (fix-7 report harvested, PASS received, no follow-up pending) ; fix-7 9df72d2f LANDED+PASS (0 flips, Gate 565, 484 boundary held). ; t1m5 REAPED at fix-7 spawn (fix-6 report harvested, PASS received, no follow-up pending) ; fix-6 363de23b LANDED+PASS (0 flips, Gate 557, no heartbeat raise; residuals a-e carried to 9/9 closeout). ; t1m3 REAPED at fix-6 spawn (fix-5 report harvested, PASS received, no follow-up pending) ; fix-5 9e327939 LANDED+PASS (0 flips, Gate 545, Tier-1-over-brief precedent noted). ; t1m1 REAPED at fix-5 spawn (fix-4 report harvested, PASS received, no follow-up pending) ; fix-4 74aa7230 LANDED+PASS (0 flips, Gate 536, maxHeartbeats accepted as precedent). ; t1kz REAPED at fix-4 spawn (fix-3 report harvested, PASS received, no follow-up pending) ; fix-3 4b9cf016 LANDED+PASS (0 flips, Gate 527, id264 holds). ; t1kw REAPED at fix-3 spawn (fix-2 report harvested, PASS received, no follow-up pending) ; fix-2 dbcb5db0 LANDED+PASS (0 flips, Gate 512, rider done). ; t1ks REAPED at fix-2 spawn (fix-1 report harvested, PASS received, no follow-up pending) ; fix-1 c6d90bea LANDED+PASS. Probe-banking deviation ACCEPTED as landed (parent): all 29 GAT-16 probes committed in fix-1 (3 adopted green, rest ignored RED); future fixers un-ignore their own probes in-commit, no re-banking, no sibling churn. ; triage terminals t1kn (g16a READY harvested) / t1kp (g16b READY harvested) / t1kq (g16c READY harvested) REAPED at fix-1 spawn (reports above, no follow-up pending) ; runtime t1kr (29 probes banked, 22 RED/7 GREEN) REAPED at fix-1 spawn (probes live in tree, fixer adopts). 8d FIX GO (parent): Q1 ORACLE-VERBATIM, Q2 ABSORB ammo/dism as arms 8/9; order 1-9 serial.: cast-item STILL-REPRO (5-golden-flip contradiction to 0-flip premise — fixer must scope instance-guid-gated or restage 5 rows) / consumable STILL-REPRO (0 flips) / traded-charge split 3 ways (no separate commit) / target-item + equipped STILL-REPRO (EX3 arms LIVE at 1.12.1 build; 0 flips, id264 at-risk only) / focus + create-item + enchant x3 STILL-REPRO (0 flips) / disenchant gate=GAT-16 vs handler=484 / ammo + creature-dism unowned, absorb as GAT-16 arms. Rig queue: runtime legs now (serial, coordinator-scheduled, deterministic unit-harness probes — rig cannot stage inventory/GO/bag). ; BATCH CLOSEOUT (parent t168 order; docs-only commit, no code): 12 fix commits ea7e9bcc/a5c671b7/5916e904/8c9779782/63044476d/60122d8c/06bf081c/310f32897/c9bb6791e/493161c6e/c92468d47/47536f709 (GCD-2 pair counts 2); keeps 411/412/417 need no commits; censuses final (Gate 606, Cooldown 201, Timer 340, Equip 16, all cites current, 0 stale); goldens final (gate 275, cd 98, tmr 30 rows — byte-identical except enumerated flips); holdouts remain unstaged in worktree (gate/aura/target, next-batch owned); foreign stashes intact; disk 15Gi free (93% used, no ENOSPC, delete nothing); hooks green on this commit; STOPPING — no push, no Done flips, no filings, no next-batch triage; parent owns push + closeout flips (415/416/557/558/559/560/561/562 Done, 411/412/417 keep-Backlog). ; TIMER-SWEEP TRIAGE OPEN (parent t168 GO triage-only; NO fixers, NO commits, NO push, NO Done flips; fixes need a second GO): HEAD/origin 23d7581e1 in sync, preserved; holdouts dispositioned pre-spawn — same 3 additive files (+189/-0: gate +86 banked/Run-1 probes, aura +74, target +29), all future-batch owned, stay unstaged, no fixer touches without coordinator split-patch; 581/582 filing rows ride next docs commit (heartbeat only); scope 22 Backlog P-JEF-11 (472/473/474/476/477 + 492-499 + 542-550; 475 Done excluded; 581/582 + other seams OUT); 474 (next-swing new slot) + 492 (ranged/auto-shot EXC-TMR-1 + 561 ranged residual home) get 417-style SCOPE REPORTS; loop checklist uncommitted this phase ; RUNTIME LEGS COMPLETE (29 probes probe_tmr_*, append-only gate end, zero existing-line touches; probe-filter 12 pass/17 fail re-observed first-hand by coordinator, failing set exactly the REDs; full lib 1361/17/5 all REDs new): RED 472/474/476/493/495/496/497a/497b/499b/542/543a/544/545/547b/548b/548c/550 + E0599-absence 492/494; GREEN 498-ticks/499a-tickpath/546-aura/549a-suppress + WEAK(*) 473-teleport/547a/547c/548a/549b-confounded + 477-cooldown-provisional; VERDICTS POSTED all 22 issues (474/476 swap corrected); keeps 543b/549a, verify-first 546/498-phase, weak-leg restage list 473/547a/547c/548a/549b/499a-killunit/477-engagement recorded for fixer briefs ; SOURCE TRIAGE COMPLETE ; T1 FIX GO (parent, T2/T3 NOT authorized): serial one-writer order 495/496/493/542/494/474/492; fix-495 LANDED (ai.rs offhand-only; tmr ids 20-21 main 0->1234 inputs-identical; gate 0 flips; Timer 340->341 all 3 cites; probe_tmr_495 GREEN [1500,1500]; gate+lib+clippy+fmt green; 16 sibling REDs ignore-banked scoped in-commit; lint-form mechanical only; residuals: switch-offhand (VERIFIED REAL: unconditional :4741-4744 tail + switch calls attack_start ai.rs:2360 — recommend 542-fixer or closeout), timers1-arm un-live-covered (main-hand-only fixture), timer header fixed in-commit; awaiting parent PASS before 496) ; PASS received (parent verified flips/cites/banking/holdouts); t1n8 reaped; 496 lane spawning (residual-1 switch+offhand assigned to 542 brief per ruling) ; fix-496 LANDED (out-of-range arm split, ready timers ->100 floor; tmr ids 14/15/16 main 0/0/2000->100/100/100 inputs-identical; gate 0 flips; Timer 341->343 all 3 cites; probe_tmr_496 GREEN [100,0]; lib 1363/0/20; gate CI_EXIT 0; :440/:447 facing+cant-attack left for 543a, residual named; OBSERVATION: lane touched PARITY outside brief (reworded kickoff line) — future fixer briefs harden file scope; awaiting parent PASS before 493) ; PASS received; t1n9 reaped; 493 lane t1nb spawned (hardened file scope) ; fix-493 STUCK in lane (RED probe precondition defective: swings>200 unpassable post-fix; fix correct, timer assert passed) -> coordinator completion: probe precondition repaired (swings>=1), ignore removed, GREEN observed; 0 tmr flips (re-emission identical), 0 gate flips; Lean: no model change (victim-side unmodeled), stale Swing.lean:318 parenthetical fixed in-commit, EXC-TMR-3 NARROWED; lib 1364/0/19; gate CI_EXIT 0 (Timer 343/343, leg12 173/15); spec SW-2 + pipeline 493 records; awaiting parent PASS before 542) ; PASS received (parent verified probe diff/goldens/census/ignores/holdouts; coordinator-completion accepted per 6b precedent); t1nb reaped; 542 lane spawning WITH switch+offhand scope-add per 495 residual ruling ; PASS received (parent verified flips/cites/holdouts; shelve-path accepted; PARITY-hardening endorsed); t1n9 reaped; 493 lane spawning with hardened file scope (workflow 5 tracks + coordinator fill): B next-swing scope report (fix slice A recommended, 4 open sub-reads), C all STILL-REPRODUCE (492 arch scope report Opt-3 recommended; 493/494/495/496 one-write/queue fixes; 497 two-commit; 498/499 as filed), D1 all CONFIRMED incl 544 four-arm + 543b RESOLVED keep-as-pin (HaveOffhandWeapon :472 real-equip gate; creatures conformant, virtual-item edge unproven) + 545 mechanism confirmed/site unchecked, D2 per notes (547 3-arm w/ corrected sites 5038-5042; 548 3-arm w/ corrected 6539-6543; 549 split + seq 497; 550 narrow RETAIN_COMBO), A filled first-hand by coordinator (472 zero send symbols; 473 any-cancel vs :4112-4154 gate; 476 kill_player no casts/GCD + ungated update_cast; 477 start-drop + no restore sweep); 543b + D2 verdicts rest on filing-time coordinator verification + notes, runtime legs decide
T1-496 LANDED (a182e793f: out-of-range arm split, ready timers ->100; tmr ids 14/15/16 main 0/0/2000->100/100/100; gate 0 flips; Timer 341->343; probe GREEN [100,0]; lib 1363/0/20; gate CI_EXIT 0; parent PASS). T1-493 LANDED (7ce0926d9: parry-haste 1500->700; lane STOPped on defective precondition, coordinator-completed (swings>=1); 0 tmr flips; 0 gate flips; Timer 343 unchanged; EXC-TMR-3 NARROWED; lib 1364/0/19; gate CI_EXIT 0; parent PASS). T1-542 kickoff (t1nc, hardened scope, +switch scope-add per 495 residual ruling). 542 lane BLOCKED (probe doubly defective: per-recipient counting + no-offhand staging; fix shape verified, tree left clean) -> coordinator completion: engine (push-out + re-check + switch gate drop), probe rewritten (offhand equip + per-recipient count) + switch probe new; both GREEN; Lean mirrored (attackStart unconditional + updateMelee push-out/re-check; EXC-TMR-2 CLOSED; hadVictim split 1->2 pins; Timer 343->344); 3 oracle-true tmr flips inputs-identical (id6 off 1500->200 + offSwung, id9 off 2000->200 + offSwung, id10 off 1->200); 0 gate flips; lib 1366/0/18; gate CI_EXIT 0 (Timer 344/344, leg12 175/14); spec SW-2 + pipeline 542 records + ci.sh 344; awaiting parent PASS before 494. ; PASS received (parent verified flips/cites/ignores/holdouts; switch scope-add inside ruled points; BLOCKED diagnosis + coordinator-completion accepted); disk parent-observed 14Gi; t1nc reaped; 494 lane spawning
T1-494 LANDED (lane READY t1nd, verified first-hand: queue_extra_attack API + main-gated while-drain + main reset; probe legs a/b/c GREEN observed; 0 tmr flips; 0 gate flips; Timer 344 unchanged; EXC-TMR-4 NARROWED; lib 1366/0/18; gate CI_EXIT 0 leg12 175/14; spec SW-2 + pipeline 494 records (lane-staged, verified); stale queue notes fixed in procs.rs x3 + aura.rs; residuals: immediate-drain timing (accept, bounded 1 interval), unfed queue (no proc/effect callers yet), extra-proc suppression unmodeled (m_extraMute), reset paths moot (ResetExtraAttacks uncalled), facing-drain rides 543a; awaiting parent PASS before 474. ; PASS received (parent verified goldens/census/unfed claim/callers/probe-state/holdouts; residuals ruled: feeder wiring to closeout candidate (do NOT file), timing+suppression documented, facing rides 543a); disk parent-observed 14Gi; t1nd reaped; 474 lane spawning (slice A per fork ruling)
T1-474 LANDED (lane READY t1nf, verified first-hand: melee_spells slot + queue arm + fire helper + dead arm + attack_stop clear + logout clear; probe GREEN all legs a-d observed; shared packet-pin exemption accepted as narrow+verdict-preserving; C++ fire-conditional-success analyzed: always-suppress matches in reachable states, R1 named; 0 tmr flips; 0 gate flips; Timer 344 unchanged; EXC-TMR-2-style shared pin removed? no — EXC-TMR-2 stays closed from 542; no new EXC; lib 1367/0/17; gate CI_EXIT 0 leg12 176/13; spec SW-2 + pipeline 474 records; PASS received (verified goldens/census/ignores/reconciliation; sub-reads closed; R1/R3-R7 + 2633-R2 to closeout); disk parent-observed 13Gi; t1nf reaped; 492 lane spawning (LAST T1 arm, Opt 3 scalar only). ; lane STOPPED on coordinator brief error (misnamed probe_tmr_492_ranged_attack banked-ignored; tree holds probe_tmr_492_ranged_tick E0599 stub live at :14247-14270) — ruling sent: stub hunk IS the 492 leg, E0599 counts as RED-before, authorized in-hunk body sharpening to Opt-3 API with discriminating asserts, API naming per Opt 3 not stub; lane resumed)
T1-492 LANDED (lane READY t1ng after coordinator probe-ruling: brief misnamed banked probe, tree held E0599 stub probe_tmr_492_ranged_tick — ruled stub hunk IS the leg, E0599 = RED-before, in-hunk sharpening authorized; lane resumed cleanly). Opt-3 scalar verified first-hand: unit.rs ranged_attack_timer u32 + init 0 (same shape as melee pair); ai.rs same-tick saturating_sub in update_ai + ranged_attack_time_ms/is_ranged_attack_ready/reset_ranged_attack_timer. Probe GREEN observed (2000->1998 same-tick as melee [0,1000]->[0,998], hasted reset 1500, zero ready). 0 tmr flips; 0 gate flips; Timer 344/Gate 606 unchanged; no Lean edits. Lib 1367/0/17; gate CI_EXIT 0 leg12 176/13; spec SW-2 + pipeline 492 records; PASS received (parent verified FH: 4 files no-lean/goldens/field+init+tick+ready+reset/census; brief-error STOP/resume accepted as owned); t1ng reaped; T1 FIXES 7/7 COMPLETE.
T1 CLOSEOUT (docs-only, no code): 7 fix commits e1c9d66b(495)/a182e793f(496)/7ce0926d9(493)/3a2dd2133(542)/f81b4d790(494)/6d6afbd0d(474)/9dbd87500(492) all PASS; censuses final (Gate 606, Cooldown 201, Timer 344, Equip 16, all cites current, 0 stale living cites — historical chains keep prior numbers by convention, grep-verified); goldens final (gate 275, cd 98, tmr 155 rows — byte-identical except enumerated oracle-true flips: 495 tmr ids 20-21, 496 tmr ids 14-16, 542 tmr ids 6/9/10; all inputs-identical); spec SW-2 + pipeline rows carry all 7 landings + residual notes, grep-clean; holdouts remain unstaged in worktree (gate +85, aura +74, target +29, next-batch owned); foreign stashes intact; disk 13Gi free (no ENOSPC, delete nothing); hooks green on this commit; STOPPING — no push, no Done flips, no filings, no T2 work; parent owns push + closeout flips (495/496/493/542/494/474/492 Done). ; JEF-581/582 ROWS (filed Batch-8d closeout, both P-JEF-11 Backlog, x-ref on JEF-410, bodies verified live by parent): 581 trade-lane plumbing follow-up (fix-1 trade bridge unpopulated + quest_item_count trade rows, fix-6a present+EX2 over-deny, fix-6c non-EX2 trade Lean-only, fix-7 trade/in-trade half); 582 small-gaps follow-up (fix-1 take-side reagent bump, fix-4 Lean radii sum, fix-5 gate-time minimum-dice count, fix-6b soulbound slot); KEEP-documented (no filing): 6d multi-enchant collapse, 6e missing-template skip, fix-7 null-proto-as-0, fix-8 style notes, fix-9 audit breakdown.
T1 FILINGS DONE (tracker only, no code/commits/push): JEF-583 (grouped proc-effect wiring: 494 feeder + 474-R3), JEF-584 (474-R2 :2633 DW-penalty; Unit.cpp vs SpellEffects.cpp attribution flagged for fixer), JEF-585 (474-R4 despawn slot clear) — all P-JEF-11 Backlog with full bodies + dedupe (despawn/proc/penalty/swing searches + neighbor-body reads: no live cover; JEF-494/543/544/546/497/581/582 distinct). X-refs: 583 on 494+474, 584/585 on 474; no Done flips (parent flips 7 T1 at push). Keeps R1/R5/R6/R7 + 492 Lean/auto-shot + 561-ranged + 495-(2) documented only.
T2 FIX GO (parent, T3 NOT authorized): serial one-writer order 544/545/546(verify-first)/476/473/547/477-narrowed; 544 lane live. ; lane BLOCKED on +500-vs-cl_tests contradiction (code-vs-stale-doc) — coordinator adjudicated FH (GetCastTime +500 arm -> m_casttime :3532 -> ReSetTimer -> SendSpellStart m_timer; Rust START writes total_ms; fixture 0x2/row-3000/no-autorepeat -> oracle-true 3500): port STANDS, coordinator repaired cl_tests.rs:1160 (3000->3500 + chain comment, 493 precedent), cl_tests 9/9 green observed; lane released to resume (Lean + goldens + gate + READY with split statement)
T2-544 LANDED (lane READY t1nh after coordinator +500 adjudication: GetCastTime +500 -> m_casttime :3532 -> ReSetTimer -> SendSpellStart m_timer; Rust START writes total_ms; fixture 0x2/row-3000/no-autorepeat -> 3500; port STANDS, cl_tests.rs:1160 repaired 3000->3500 by coordinator, 9/9 green). One slice (triggered already ported, EXC-TMR-11 kept): rank term + haste + ranged-pct + +500, oracle order verified. Probe GREEN 4/4 observed (4800/2500/8000/5500). Lib 1368/0/16; gate CI_EXIT 0 leg12 177/12; goldens 0 flips; census unchanged (Timer 344, Gate 606); spec CS-1 + pipeline 544 records; PASS received (parent verified FH: HEAD, 0 golden files, probe+wire GREEN, census sets, holdouts, stashes, disk 32Gi); t1nh reaped; 545 lane spawning (drop_charge :857 site).
T2-545 LANDED (lane READY t1nj: unified zero-base guard in apply_spell_mod, ignore-only adoption, EXC-TMR-13 CLOSED doc-only, 0 flips md5-verified). Verified FH: guard matches C++ call-site skip shape for CASTING_TIME (pct pre-existing, flat new; other flat ops unchanged — correct, :488 gate is CASTING_TIME-specific); probe GREEN observed (out 0, applied [], charges [3]); lib 1369/0/15; gate CI_EXIT 0; census unchanged; spec CS-1 + pipeline 545 records; PASS received (parent verified FH: HEAD, 0 golden files, ignore-only diff, oracle :488-491, probe GREEN, census sets, stashes, disk 32Gi; holdout baseline corrected to gate +85 going forward); t1nj reaped; 546 VERIFY-FIRST lane spawning (removal + non-aura routes; RED anywhere STOPS pre-fix).
T2-546 VERIFY-FIRST CLOSED (lane READY t1nk: 18 routes FH, zero RED). Doc-only close: SW-3 +546 record; probe already live+green; no Rust/Lean/golden/census changes. Head route verified FH by coordinator (1666.6666). EXC-TMR-14 stays CLOSED. Awaiting parent PASS before 476.
T2-546 VERIFY-FIRST CLOSED (lane READY t1nk: 18 routes FH zero RED; doc-only close c3ab4196e with hook full gate green). Coordinator verified head route FH (1666.6666) + docs-only diff. PASS received (parent verified FH: HEAD, docs-only, probe GREEN, census sets, holdouts +85/+74/+29 unmanaged-count agrees, stashes, disk 32Gi; close-without-fix accepted; residuals stay named). t1nk reaped; 476 lane spawning (kill clears GCD slot; triage RED: slot persists at GCD 1500).
T2-476 LANDED (lane READY t1nm: kill_unit interrupts victim preparing cast via cancel mirror; probe restaged in-hunk (91061 cat-1 faithfully armed, real kill path, 91004 corpse leg); 0 flips all goldens; census unchanged). Verified FH: interrupt->cancel->per-category GCD erase chain (cancel_cast :2337-2367); JEF-476 body read (slice = GCD slot; spellmod-restore/channel-teardown/corpse-triggered/ungated-ticks/revive-resume stay open under 476). Probe GREEN observed (slot_gone, gcd 0, Failed(10)); lib 1370/0/14; gate CI_EXIT 0 leg12 179/10; spec SW-2 +476 record (NARROW honest, no close claim); awaiting parent PASS before 473.
T2-476 LANDED (lane READY t1nm: kill_unit cancel mirror; probe restaged 91061/91004; 0 flips; census unchanged). Verified FH: JEF-476 body read (slice = GCD slot; rest stays open); chain at bodies; probe GREEN observed; lib 1370/0/14; gate CI_EXIT 0 leg12 179/10. PASS received (parent verified FH: HEAD, 0 goldens, oracle chain, probe GREEN, census, holdouts + PARITY 2 lines, stashes, disk 32Gi; PM-DIGEST.md confirmed parent-owned observer digest — leave untracked/untouched). Slice-not-close accepted, 476 stays Backlog. t1nm reaped; 473 lane spawning (restage on MASK_MOVING flagged-motion path, capture real RED-before; STOP if indiscriminable).
T2-473 LANDED (lane READY t1np: Phase-1 discriminating RED captured (restaged MASK_MOVING probe: survives=>false vs want triggered-exempt :4152; banked teleport leg GREEN-by-construction = the inconclusive leg); Phase-2 triggered skip in apply_movement_impl. Verified FH: oracle :4152 arm (melee/autorepeat/triggered/instant exemptions); probe GREEN observed (survives=>true); lib 1370/0/14; gate CI_EXIT 0 leg12 179/10; 0 flips all goldens; census unchanged. Spec: U4 line updated + pipeline +473 (coordinator-owned, lane left spec untouched). Residual: channeled/MOVEMENT-flag/drift/timer arms (:4112-4154) NOT ported — JEF-473 stays OPEN. Awaiting parent PASS before 547.
T2-473 LANDED (lane READY t1np: Phase-1 RED captured on restaged flagged-motion leg (teleport GREEN-by-construction diagnosed); Phase-2 triggered skip in apply_movement_impl). Verified FH: oracle :4151-4153, probe GREEN (survives=>true), lib 1370/0/14, gate CI_EXIT 0 leg12 179/10, 0 flips, census unchanged; spec U4+pipeline (coordinator-owned). PASS received (parent verified FH: HEAD, 0 goldens, oracle, restage diagnosis, probe GREEN, census, holdouts, stashes, disk 32Gi; slice-not-close accepted, 473 stays Backlog). t1np reaped; 547 lane live. ; lane STOPPED Phase-2 (arm2 fix needs damage.rs kill_unit, off-limits per brief; arm1 indiscriminable + arm3 GREEN-correct per authorization). Coordinator ruled FH (oracle :5030-5050 channel-update/reset path; 476 arm skips channeling + promised quiet-close never runs on kill path => 547b RED genuine): NARROW scope expansion (damage.rs kill_unit ONLY, call existing end_channel semantics, NO edits elsewhere incl cast.rs/map.rs; re-STOP if insufficient); oracle-locus flag (5038-5042 beats brief gloss 7586-7594) noted; 547a/c restage KEEP (ride arm2 commit or land alone). Lane resumed.
T2-547 VERIFY-PINS CLOSED (sole writer: coordinator. Lane Phase-1 accepted (arm1 indiscriminable-in-harness, arm3 GREEN-correct, arm2 RED on set_unit_life-bypass); lane's damage.rs early arm REVERTED as duplicate of the pre-existing kill_unit death-ends-channel quiet-close arm (S11/JEF-222, ungated, all victims). Restaged 547b to kill_unit: GREEN with zero code change (slot gone + fields zeroed) — banked RED was a bypass artifact; field-preset pins added. Verified FH: pre-existing arm removes slot + zeroes fields + CL quiet close; production death funnels through kill_unit (aura.rs writes are test probes). Lib 1371/0/13; gate CI_EXIT 0 leg12 180/9; 0 flips all goldens; census unchanged. Spec pipeline +547 (coordinator-owned). Awaiting parent PASS before 477.
T2-547 VERIFY-PINS CLOSED (sole-writer coordinator: Phase-1 accepted; arm2 restaged to kill_unit GREEN with zero code change — pre-existing death-ends-channel arm suffices; lane duplicate arm REVERTED). PASS received (parent verified FH: 0 prod files, late arm at bodies, 547a/b/c GREEN own run, census, holdouts, stashes, disk 31Gi). FORK RULING: single-path stands, no early arm. PM summary via pm-lean (parent dispatches). 547 stays Backlog. 477 lane spawning (LAST T2 arm, narrowed: GCD-start/duration-start/cancel-sweep/Grace open; cooldown-start engagement assert rides as pin only).
T2-477 PINS-ONLY CLOSED (lane STOPPED per rules: cooldown-start pin GREEN, 4 open arms indiscriminable — no staged legs; fix sites cast.rs/cooldown.rs off-limits per brief). Coordinator verified FH: tree clean (no lane changes), sole 477 hunk = cooldown-start probe, pin GREEN (charges [2], Started). No prod/Lean/golden/census changes. Spec U-R2 line + pipeline +477 (coordinator-owned). Recommending pins-close (546/547 precedent); restage-new-probes for the 4 arms is parent's call (new triage work). Awaiting parent PASS, then T2 closeout.
T2-477 fork A ACCEPTED by parent (pins-close stands; no restage; 477 stays OPEN/Backlog). Exact open accounting (parent-verified, in state+docs): (1) GCD consumption still replaces by GCD category rather than the unmodified cooldown; (2) spellmod charges: only this cooldown-start pin consumed one charge, GCD-start charges not examined; (3) duration-start, cancel-sweep, Grace arms still unverified, engine probes never staged. Spec U-R2 line + pipeline +477 updated to this exact text. T2 7/7 LANDED. Closeout: agent-docs relocation next as its own final docs commit (owner ruling).
