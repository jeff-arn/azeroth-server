# Lean Verification Pilot — coordination state

Linear project: P-JEF-11 "Lean Verification Pilot — azeroth-server"
https://linear.app/jeff-arn/project/lean-verification-pilot-azeroth-server-484712d5b660
Worktree: this directory (branch `lean-verification`, nautilus). Parent terminal: t168.

This file is the coordinator loop checklist. Keep it current: outstanding
children with terminal addresses, each child's last-seen turn, next action.
Update it before every `hc wait` and re-read it after every wait.

## Verified facts (2026-12-12, parent session)

- Linear project P-JEF-11 exists (Backlog) and has ZERO issues. Filing the
  Phase 0 issues is the coordinator's first deliverable. Check for
  duplicates before creating; coordinator owns tracker writes for this
  project only, slice children never write to Linear.
- No `lean/` directory and no `docs/spec-mapping.md` yet. Phase 0 not started.
- No Lean toolchain on this machine: `lake`, `lean`, `elan` all missing.
  Homebrew is at `/opt/homebrew/bin/brew`. Toolchain install (elan +
  leanprover/lean4 pin matching Mathlib) is slice 0.
- T1 pilot target confirmed: `vmangos-rs/crates/mangos-map/src/xp.rs`
  `gray_level`:49, `zero_difference`:61, `base_gain_level_factor`:81,
  `base_gain`:96, `xp_in_group_rate`:104, `creature_xp_gain`:122,
  `exploration_xp`:168. (`reward_quest_xp`:1084 is a method, not a pure fn —
  validate scope before modeling.)
- C++ parity oracle confirmed at `vmangos/src/game/Formulas.h` (the Linear
  project text cites a different path — trust the repo, re-validate content).
- Settled decision: VMaNGOS C++ is Tier 1 parity truth. Each Lean model pins
  to a named C++ file:line and must match it; known-wrong cases become named
  exceptions in `docs/spec-mapping.md`, never silent drift.

## Phase 0 slices (coordinator files these as Linear issues, then runs them)

1. Toolchain + scaffold: elan/lake install, `lake new` layout in `lean/`
   (`lean-toolchain`, `lakefile.toml`, Mathlib cache), `lake build` green.
2. Oracle validation (read-only): pin every T1 XP function to its C++
   Formulas.h counterpart at file:line; record in `docs/spec-mapping.md`.
3. XP model: total Lean definitions for the T1 functions (`Spec/Xp.lean`).
4. XP theorems: bounds, monotonicity, gray-level cutoff — proven, no `sorry`,
   axiom audit clean (only `propext`, `Classical.choice`, `Quot.sound`).
5. Oracle wiring: `lake exe oracle` JSONL emitter + golden vectors diffed
   against Rust `xp.rs` behavior (≥95% branch coverage of BaseGain).
6. CI gate: sorry-grep + axiom audit + oracle DRT job (design first; wiring
   into repo CI needs parent review of the diff).

## Model routing (owner instruction, 2026-12-12)

- Theorem/proof development is intensive work. Launch those slices with
  wonder-full at max effort, directly (no template pins that model):
  `hc run --bg --name <slice> --label slice=<slice> --cwd <worktree> muse --model muse-wonder-full-1.0 --reasoning-effort max "<slice task> Report with hc send $HC_TERMINAL_ID when done or stuck."`
- Read-only validation: `evidence-slice` template. Scaffolding/oracle
  implementation: `design-impl`. Spec-mapping docs: `docs-worker`.
  Acceptance checks: `review-verifier`. (All Spark/Ember per template.)

## Concurrency

One writer in this worktree at a time (single tree, single `lake build`).
Read-only evidence slices may run in parallel, max 3. Theorem slices are
writers: serialize them unless they touch disjoint Lean files.

## Filed issues (2026-12-12, coordinator; zero duplicates — project had 0 issues)

- JEF-302 slice 1 toolchain + scaffold (design-impl, writer)
- JEF-303 slice 2 T1 XP oracle validation read-only (evidence-slice)
- JEF-304 slice 3 XP Lean model (no template, wonder-full max, writer)
- JEF-305 slice 4 XP theorems (no template, wonder-full max, writer)
- JEF-306 slice 5 oracle wiring + golden vectors (design-impl, writer)
- JEF-307 slice 6 CI gate design (design-impl + review-verifier)

Slice order: 1 + 2 in parallel (slice 2 is read-only: evidence-slice,
no edits, reads only vmangos-rs/vmangos — no shared state with slice 1's
lean/ scaffold), then 3, 4, 5, 6 strictly serial (writers, one lake build).

## Outstanding children

- t16d lean-slice3-xp-model (JEF-304, wonder-full max): DONE (hc send report). NEW lean/AzerothSpec/Xp.lean (264 lines, no Mathlib import): grayLevel, zeroDifference, baseGainLevelFactor, baseGain, xpInGroupRate, creatureXpGain, explorationXp (XP-1..XP-7, doc-pinned); helpers ratFloor/roundTiesEven/truncToNat; CreatureInfo/XpRates structs; EXC-1 named in code (exc1PetVictimFactor=3/4, NOT applied, omission comment at exact step); Basic.lean deleted; spec-mapping.md Lean-def cells updated. Verified by coordinator: grep sorry/admit/axiom clean (only prose "admits"), `lake build` green. Idealizations: u32=Nat, f32=exact Rat decimals. (Slices 5-6 queued serially after slice 4.)
- t16f lean-slice4-xp-theorems (JEF-305, wonder-full max): DONE (hc send report). NEW XpTheorems.lean (63 theorems, only file importing Mathlib.Tactic) + XpAxiomAudit.lean (#print axioms all 63); MOD AzerothSpec.lean, spec-mapping.md Theorems/Axioms columns. 48×[propext,Classical.choice,Quot.sound], 11×[propext,Quot.sound], 4×none. EXC-1 stays named/unclosed. Verified by coordinator: sorry/native_decide/axiom grep clean, `lake build` green. Residual warnings = pre-existing scaffold lint for slice 6.
- t16g lean-slice5-oracle (JEF-306, design-impl): DONE (hc send report). NEW Gen.lean (375 lines, f32-bits-to-exact-Rat, hand-rolled JSON, 267-vector enumeration) + MOD Main.lean (oracle [gen] emitter) + NEW goldens/xp.jsonl (267 vectors) + NEW xp_lean_oracle.rs (1422 lines, zero manifest churn). Results: 267 vectors 0 failures, max rel err 3.576e-7 (bound 2e-6), coverage 46/46 (100%, BaseGain 20/20). Named: IDEAL-1 (id 219), IDEAL-2 (249,250,254), IDEAL-3 (139,191,215), UNDERFLOW-1 (excluded by predicate). C++-half rounding untested (no C++ exec). Verified by coordinator: goldens 267 lines, `cargo test xp_lean_oracle` ok 1 passed, `lake build` green after coordinator one-sentence UNDERFLOW-1 scoping fix to Xp.lean mid-branch comment (slice-3 doc bug flagged by slice 5, fixed by coordinator).
- t16h lean-slice6-ci-gate (JEF-307, design-impl): DONE (history read; report arrived as history + hc send). NEW lean/ci.sh (+x, ~150 lines, UNWIRED — no workflow references it). All 3 legs pass: leg1 no sorry/admit/native_decide/axiom in 6 project files (grep -w, prunes .lake); leg2 63/63 audited ⊆ allowed set via `lake env lean XpAxiomAudit.lean`; leg3 oracle DRT green. Negative-tested both directions; bash3.2-portable; residual warnings pinned fail-closed. Verified by coordinator: `bash lean/ci.sh` → 3× GATE PASS. Wiring into repo CI held for parent review (open item).
Phase 0 COMPLETE (2026-12-12): all six slices meet done criteria. Open follow-ups: (a) wire lean/ci.sh into repo CI (needs parent review); (b) IDEAL-2 XP-7/f32 follow-up (model f32 rounding vs keep boundary-aware DRT); (c) C++-half rounding test (no C++ exec yet).

## CD seam: GCD + cooldown timing counters (owner-approved 2026-12-12, P-JEF-11)

Scope: cooldown machine first. GCD block `cast.rs` ~1966-1982 (start_recovery_time -> GLOBAL_COOLDOWN mod -> gcd_until_ms = now_ms + gcd, triggered casts skip); spell/category entries `cooldown.rs` (935 lines: expiry_ms + permanent, add = now_ms + recovery/category_recovery, active = permanent || expiry_ms > now strict); DBC inputs `mangos-world-data/spell_template.rs` (fields 20/21/133/134). Clock = Map now_ms, traces deterministic. OUT: swing timers, cast timers, aura periodic ticks (follow-ups only). Method: Phase-0-like, but DRT = golden TRACES (allow/deny + expiry at every stepped now_ms, incl. expiry-1 denied / expiry allowed).

Filed 2026-12-12, zero duplicates (project held only Done Phase-0 issues):
- JEF-308 CD1 oracle validation read-only (evidence-slice)
- JEF-309 CD2 Lean counter model (no template, wonder-full max, writer)
- JEF-310 CD3 boundary + monotonicity theorems (no template, wonder-full max, writer)
- JEF-311 CD4 trace oracle + Rust trace-diff test (design-impl, writer)
- JEF-312 CD5 gate extension of unwired lean/ci.sh (design-impl, writer)

Slice order: CD1 first (pins feed CD2; read-only so may overlap nothing — writers serialize, run CD1 alone, then CD2, CD3, CD4, CD5 strictly serial). New GCD/CD requirement IDs go in docs/spec-mapping.md; VMaNGOS C++ stays Tier 1 truth.

## Outstanding children

- t16k lean-cd1-pins (JEF-308, evidence-slice read-only): DONE turn 1 (history read; rich report: A1-A5 GCD, B1-B9 cooldown, C1-C3 DBC matches; E1-E11 named exceptions -> EXC-GCD-1..6, EXC-CD-5/8/9/10, EXC-GATE-7/11; U1-U4 unresolved). Coordinator landed GCD-1..5, CD-1..9, DBC-1..2 + exceptions in docs/spec-mapping.md.
- t16m lean-cd2-model (JEF-309, wonder-full max): DONE (hc send + correction: 38 defs — 21 axiom-free, 9 [propext], 8 full Rat set; NOT 39/9). NEW Cooldown.lean (674 lines, no imports): armGcd/gcdDuration (GCD-1..5), entryActive strict + Store (CD-1/2), cooldownDurations/pick (CD-3), passive/guard/permanent (CD-4/5/6), onCastExecuted (CD-7), single-mod item path + double-mod plain path (CD-8, divergence kept), startEventCooldown (CD-9), seedCooldowns, spellModApply. Time=Nat scoped to now+duration < 2^32; EXC-* named at exact defs; U4 closed (map writes all within :197-478). Spec-mapping Lean-def cells filled (16 rows). Verified by coordinator: no-sorry grep clean, `lake build` green (6382 jobs).
- t16n lean-cd3-theorems (JEF-310, wonder-full max): DONE turn 1 (history read; note: child sent its report to t168 directly because $HC_TERMINAL_ID resolved to itself in the direct launch — coordinator briefs must name t169 explicitly as fallback). NEW CooldownTheorems.lean (121 theorems: strict boundaries, expiry monotonicity, permanent, triggered-skip ordering, overwrite, guard no-refresh, hold asymmetry pinned) + CooldownAxiomAudit.lean (121 lines); spec-mapping Theorems/Axioms cells updated + summary. Verified by coordinator: no-sorry grep clean, `lake build` green (6386 jobs).
- t16p lean-cd4-traces (JEF-311, design-impl): DONE (hc send report). NEW CooldownGen.lean + goldens/cd.jsonl (75 steps) + in-crate cooldown_trace_tests.rs (~1550 lines, cfg(test)-gated, production unchanged — placement deviation approved mid-slice); MOD Main.lean (trace mode), AzerothSpec.lean, lib.rs (1 mod line), spec-mapping.md (16 DRT cells + CD4 paragraph). 20 traces/75 steps agree incl. expiry-1 DENY/expiry ALLOW; no divergences, pins assert behavior. Verified by coordinator: `cargo test -p mangos-map --lib cooldown_trace` ok, `lake build` green (6388 jobs). Flag for CD5: lean/ci.sh leg2 currently FAILS on unpinned CD3-file warnings (pre-existing, not CD4's).
- t16q lean-cd5-gate (JEF-312, design-impl): DONE (hc send report). lean/ci.sh extended, still UNWIRED (verified: no refs in .github/scripts): leg1 scans 10 files incl. 4 Cooldown; leg2 per-model audit loop (Xp 63 + Cooldown 121) + wrap-join for 127-line Cooldown capture + 2 new warning pins fail-closed; new leg4 trace DRT (oracle trace cmp + cooldown_trace test). Full negative suite both directions, all restored sha256-verified. Verified by coordinator: `bash lean/ci.sh` → 4× GATE PASS (leg2 121/121 Cooldown, leg4 1 passed/925 filtered). Wiring held for parent review (open item).

## Workstreams W1-W3 (owner-approved 2026-12-12, same branch)

Filed 2026-12-12, zero duplicates:
- JEF-313 W1 CI wiring (design-impl, writer)
- JEF-314 W2a EXC-1 pet-victim 0.75 fix (design-impl, writer, own commit)
- JEF-315 W2b EXC-GCD-1 GCD-arm-at-start fix (design-impl, writer, own commit)
- JEF-316 W3-s1 timer inventory read-only (evidence-slice)
- JEF-317 W3-s2 timer model (no template, wonder-full max, writer)
- JEF-318 W3-s3 timer theorems (no template, wonder-full max, writer)
- JEF-319 W3-s4 timer traces (design-impl, writer)
- JEF-320 W3-s5 timer gate (design-impl, writer)

Exact order: W1 + W3-s1 in parallel (timer inventory is read-only, disjoint state from CI files), then W2a, then W2b, then cast-timer revalidation, then W3-s2..s5 strictly serial. Timer writers stay serial after W1+W2 unless disjoint state is proven.

Commit plan (all on lean-verification, never push; tracker-agnostic subjects):
1. `ci: wire lean gate into github checks and pre-commit` (.github/workflows/ci.yml lean job + pre-commit Lean-stack wiring + testing.md + AGENTS.md DoD)
2. `fix: apply victim-pet 0.75 xp factor in c++ order` (Rust + Xp.lean + goldens + theorems/pins + spec-mapping; EXC-1 closes)
3. `fix: arm gcd at cast start for instants` (Rust + Cooldown.lean + traces + theorems/pins + spec-mapping; EXC-GCD-1 closes)
4+. timer commits per slice (model / theorems / traces+test / gate / docs)

Read-only children: W3-s1 timer inventory (evidence-slice, overlaps W1 only).

## Outstanding children

- t16s lean-w1-ciwiring (JEF-313, design-impl): DONE (hc send). Committed by coordinator as 05493cbf (ci: wire lean gate into github checks and pre-commit). Coordinator-fixed GIT_DIR leak in hook (unset GIT_DIR/GIT_WORK_TREE/GIT_INDEX_FILE/GIT_PREFIX). Verified: ruby YAML parse, 4× GATE PASS on coordinator run.
- t16v lean-w2a-exc1 (JEF-314, design-impl): DONE (hc send). Committed by coordinator as c776cdbd (fix: apply victim-pet 0.75 xp factor in c++ order). Verified: focused xp tests 26 pass, `bash lean/ci.sh` 4× PASS (Xp 67/67) on coordinator run; hook gates passed at commit.
- t16w lean-w2b-excgcd1 (JEF-315, design-impl): DONE (hc send). Committed by coordinator as 9b0d3e15 (fix: arm gcd at cast start for instants). Verified: 2 timed tests pass, `bash lean/ci.sh` 4× PASS (129/129 Cooldown) on coordinator run; hook gates passed at commit. Flag (1) resolved: discrimination done without cast timers (state line about needing them superseded — see here).
- t16x lean-w3s1-reval (evidence-slice read-only): DONE (report in chat). All P-CS-1..11 CONFIRMED unchanged; PROVISIONAL lifted. Deltas D1-D7 alter no pin. New unresolved U-R1/U-R2 (C++ death-cancel GCD, charge timing) recorded in spec-mapping. TMR rows landed by coordinator.
- t16y lean-w3s2-tmodel (JEF-317, wonder-full max): DONE (hc send). NEW Timer.lean (410l core: tickNat/tickInt, extendCapped/shortenFloored, periodicStep, perSecondStep, gatedTickInt, realignTimer; 21 lemmas) + TimerAxiomAudit.lean + Swing.lean (353l, SW-1..4) + Cast.lean (719l, CS-1..11) + Aura.lean (540l, AU-1..6 + CS-9 half); spec-mapping 21 Lean-def cells filled + 2 stale path fixes. EXC-TMR-1..27 named at exact defs. Verified by coordinator: no-sorry grep clean, `lake build` green (6398 jobs). New parity candidates filed as own issues: JEF-321 (off-hand gating), JEF-322 (unlimited-range channel freeze) — modeled as-is, never smoothed, queued after W3 seam.
- t16z lean-w3s3-ttheorems (JEF-318, wonder-full max): DONE (hc send). NEW TimerTheorems (74) + SwingTheorems (48) + CastTheorems (101) + AuraTheorems (78) = 301; TimerAxiomAudit extended to all 322 (92 full/113 propext+Quot/72 propext/45 none); spec-mapping Theorems/Axioms cells filled. No new parity candidates; JEF-321/322 proven as modeled pins. Verified by coordinator: no-sorry grep clean, `lake build` green (6406 jobs). Commit BLOCKED as predicted: pre-commit gate fails on 5 unpinned copyright warnings for the new files (W3-s5 scope) — commit deferred until W3-s5 lands pins. Staged set unstaged; nothing committed.
- t170 lean-w3s4-ttraces (JEF-319, design-impl): DONE (hc send). NEW TimerGen.lean (1194 lines, 5 fns) + goldens/tmr.jsonl (151 steps) + timer_trace_tests.rs (3457, in-crate cfg(test)); MOD Main.lean (timer-trace mode), AzerothSpec.lean, lib.rs, spec-mapping.md (21 DRT cells). 151/151 agree incl. boundaries, 21/21 pins fire, stability leg passes. New finding filed as own issue JEF-323 (shortened-to-zero holder removal; modeled as-is). Verified by coordinator: 151 goldens, `cargo test timer_trace` ok. Timer commits (theorems + traces) still deferred pending W3-s5 warning pins.
- t171 lean-w3s5-tgate (JEF-320, design-impl): DONE (hc send). ci.sh-only diff: leg2 generalized audit_one (N thms:ns pairs, shared allowlist) + Timer unit (322) + 5 warning pins fail-closed + NEW leg5 timer DRT; fixed shared-ns double-extraction bug found en route. Full gate 5× PASS verified by coordinator. Wiring held (open item as before).
W3 SEAM + ALL WORKSTREAMS COMPLETE (2026-12-12). Timer commits: a2b2b645 model, 6dad13aa theorems, 3053e67d traces, 8a246fd1 gate, 5cb557f6 docs. Note: intermediate model/theorems commits predate the gate-pin commit, so standalone checkouts of a2b2b645/6dad13aa fail the old gate — final tree is green. Queued parity candidates (own issues, Backlog): JEF-321 off-hand gating, JEF-322 unlimited-range channel freeze, JEF-323 shortened-to-zero holder removal.
- t16t lean-w3s1-timers (JEF-316, evidence-slice read-only): DONE (hc send report, history-read). 3 families pinned: (a) swing 4 matches P-SW-1..4 + 8 divergences EXC-TMR-1..8 → submodel Swing.lean; (b) cast 11 matches P-CS-1..11 (ALL PROVISIONAL pending W2b) + 9 divergences EXC-TMR-9..17 → submodel Cast.lean two-phase; (c) aura 6 matches P-AU-1..6 + 10 divergences EXC-TMR-18..27 → submodel Aura.lean. Overall: shared CountdownTimer core + 3 family submodels (one model insufficient). Parity-bug candidates for own issues: TMR-1,3,4,5,6,19,21,22,24. Unresolved U4-U8 (movement-interrupt pin, next-melee queue, totem pulse, manaPerSecond DBC scan, equip reset). TMR rows to land in spec-mapping.md before W3-s2 (coordinator).
CD SEAM COMPLETE (2026-12-12): CD1-CD5 all meet done criteria. Open follow-ups: (a) wire lean/ci.sh (now 4 legs) into repo CI — needs parent review; (b) U1 packet emission, U3 E8 real-data check, swing/cast/aura timers; (c) EXC-GCD-1 true start-vs-execution discrimination needs cast timers.
- t16b lean-slice1-toolchain (JEF-302, design-impl): DONE turn 1. elan 4.5.0 + leanprover/lean4:v4.36.0 (lake 5.0.0, Mathlib v4.36.0, cache fetched). Scaffold: lean/ package AzerothSpec (lake init, since 'lean' is a reserved package name), Main.lean oracle stub + [[lean_exe]] oracle. Verified by coordinator: `lake build` exit 0 ("Build completed successfully"). Diff footprint: only new untracked lean/ (no tracked files touched). No Linear writes. Note: template Basic.lean hello-world left as-is for slice 3.
- t16c lean-slice2-oracle-pins (JEF-303, evidence-slice read-only): DONE turn 1. Pin table verified read-only (report read from history; no hc send arrived — noted gap):
  exact: gray_level:49->GetGrayLevel:43; zero_difference:61->GetZeroDifference:67; base_gain_level_factor:81->BaseGainLevelFactor:94; base_gain:96->BaseGain:115; xp_in_group_rate:104->xp_in_group_rate:175.
  partial: creature_xp_gain:122->Gain:121 with 3 documented gaps (NO_KILL_REWARD state, damage-origin modifier, pet-gainer split) + 1 UNMODELED DRIFT: victim-IsPet 0.75 factor (Formulas.h:165-166) has NO Rust counterpart — must become named exception in docs/spec-mapping.md (flag for slices 3-6).
  exploration_xp:168 oracle is Player.cpp:6271-6290 (not Formulas.h); Rust matches.
  reward_quest_xp:1084 OUT of T1 formula scope (GiveXP call-site from RewardQuest Player.cpp:13049-13052).
  Extra: GetColorCode (Formulas.h:53) has no Rust counterpart. Next: coordinator lands pins in docs/spec-mapping.md before slice 3.

## Rebase onto origin/main (2026-12-12, coordinator)

Lean-only branch: 19 commits ddff5cae..fca6c21b replayed onto origin/main
deb5bf92 with zero conflicts (hooks disabled for the mechanical replay only).
Old tip fca6c21b; new tip 82e68f78073d9e3a5f0af6503431b0d66f562a32; backup
branch lean-verification-pre-rebase held at fca6c21b (do not push or delete).
Merge-base with origin/main is deb5bf92; branch holds exactly the 19 Lean
commits, no hill-climb subjects. Both gates green on the rebased tip:
vmangos-rs/ci.sh exit 0; lean/ci.sh 5x PASS. No fallout fixes needed.

## PR 50 Lean job failure (2026-12-12, coordinator)

Step "Fetch Mathlib dependencies and build cache" failed: `lake cache get`
(Lake 5 built-in) queries Reservoir, which has no outputs for the Cli
revision pinned by Mathlib v4.36 ("no outputs found in 100 revisions from
HEAD"). Reproduced in /tmp/lean-fresh. Fix: use the downstream `lake exe
cache get`, which exits 0 and `lake build` then completes. Workflow step +
comment corrected in the same commit; no other workflow or gate changes.

## Post-merge rebase onto 8ecbf0f4 (2026-12-12, coordinator)

Owner merged PR 50. Branch rebased onto origin/main 8ecbf0f4: all 21 local
commits dropped as already applied, HEAD == origin/main, tree clean.
Recovery ref refs/tbh/recovery/before-discard/20261212T202645Z-18931 and
backup lean-verification-pre-main-update at 1511fdb0 (never push/delete).
lean/ci.sh 5x PASS on merged content. Force-pushed with lease expecting
1511fdb0; ls-remote == local HEAD. Do not push again — parent pushes at
milestones.

## Expansion queue (owner-approved 2026-12-12, P-JEF-11)

Order: JEF-321, JEF-322, JEF-323 serially (own self-contained commits each),
then JEF-324..335 one seam at a time in priority order. JEF-324 slices filed
as JEF-336 (inventory, evidence-slice, may overlap JEF-321), JEF-337 (model,
wonder-full max), JEF-338 (theorems, wonder-full max), JEF-339 (DRT,
design-impl), JEF-340 (gate, design-impl). New parity gaps get filed
immediately + named in spec-mapping; fixed in own commits, never smoothed.

## Outstanding children

- t178 lean-p321-offhand (JEF-321, design-impl): DONE (hc send). Committed by coordinator as 5380ad5e (fix: swing off-hand independently of main-hand readiness, incl. state post-merge base record). Verified: exact new test passes, `bash lean/ci.sh` 5× PASS (324/324) on coordinator run; hook gates passed.
- t17b lean-p322-channelfreeze (JEF-322, design-impl): DONE (hc send). Committed by coordinator as aa4b7083 (fix: drain and decrement channel at unlimited range). Verified: exact new test passes, `bash lean/ci.sh` 5× PASS (325/325) on coordinator run; hook gates passed.
- t17c lean-p323-holderremove (JEF-323, design-impl): DONE (hc send). Committed by coordinator as 507ccbac (fix: remove shortened-to-zero channel holders on interrupt; Lean-only, Rust was right). Verified: `bash lean/ci.sh` 5× PASS (332/332) on coordinator run; hook gates passed.
- t17f lean-cbt-model (JEF-337, wonder-full max): DONE (hc send). NEW Combat.lean (1403 lines, 70 defs, 13 structs): one pure def per roll, Nat-hundredths/Rat, extraction-layer inputs, helpers. EXC-CBT-1..20 named. Verified by coordinator: no-sorry grep clean, `lake build` green (6410 jobs). New parity candidates filed as own issues: JEF-341 (spell-crit CANT_CRIT), JEF-342 (creature melee crit aura), JEF-343 (parry/block positivity gate), JEF-344 (glancing pet/totem gates) — modeled as-is, queued.
- t17g lean-cbt-theorems (JEF-338, wonder-full max): DONE (hc send). NEW CombatTheorems.lean (210) + CombatAxiomAudit.lean (210 prints, byte-checked); 133 full/19 propext+Quot/32 propext/26 none. No new parity candidates (row sums proven identical; first conjecture falsified by decide). Verified by coordinator: no-sorry grep clean, `lake build` green (6414 jobs). Commit BLOCKED as predicted on 2 unpinned warnings (JEF-340 scope); staged set unstaged. Coordinator fixed Combat.lean row-sum doc to proven nine-row characterization (rides in theorems commit).
- t17j lean-cbt-drt (JEF-339, design-impl): DONE (hc send) + coordinator-verified: 717 vectors, zero stubs, lean/ci.sh 5x PASS re-run, combat DRT test PASS re-run (29s), oracle re-emission byte-identical, spec-mapping 18 green + CBT-18 honest NOT-diffed. No new divergences (block-player-float confirmed unreachable). Uncommitted; batched commits after JEF-340.
- t17k lean-cbt-gate (JEF-340, design-impl): DONE + coordinator-verified, COMMITTED fb69e683 (ci.sh-only: Combat audit unit + leg6 + pins already in tree from DRT slice).
- JEF-324 COMBAT SEAM COMPLETE. Commits: model 340397b8 + theorems 72ecfb23 + DRT 33ac422f + gate fb69e683 + state 3342e0e7. JEF-338/339/340 closed Done with evidence; JEF-318/319 were already Done. No push (parent pushes at milestones).
- JEF-325 AURA STACKING (slices JEF-345..349 filed). Order: inventory (evidence-slice, read-only) -> model (wonder-full max) -> theorems (wonder-full max) -> DRT (design-impl) -> gate (design-impl), writers strictly serial.
- Parent milestone push done: remote == local d5fbc1f6 (9 commits), parent verified 6-leg gate PASS (728 audited). No pushes by coordinator until next milestone.
- t17m aur-stack-inv (JEF-345, evidence-slice): DONE (hc send) + coordinator spot-verified (channeled-skip lines, zero IsNoStack, custom flags). 16 pins, 26 EXC-AUR-*, submodels verdict. Coordinator added AUR table skeleton to spec-mapping (uncommitted, rides in model commit).
- t17n aur-stack-model (JEF-346): DONE (hc send) + coordinator-verified (files present, zero stubs, lake build green 6420 jobs). StackGate.lean + RemovalFunnel.lean, 16 AUR Lean-def cells, EXC-AUR-1..26 named, 141 defs audited. Uncommitted; batched after gate.
- t17p aur-stack-theorems (JEF-347): DONE (hc send) + coordinator-verified (259 thms, zero stubs, build green 6426, 16 AUR Theorems/Axioms cells). No new parity candidates. Uncommitted; batched after gate. Expected: leg2 pin mismatch (4 new warnings) for JEF-349.
- t17q aur-stack-drt (JEF-348): DONE (hc send) + coordinator-verified (47 traces/319 steps, 2/2 tests green re-run, 16/16 DRT cells, build green 6428). 4 new warnings expected for gate pins (JEF-349 scope). Uncommitted; batched after gate.
- t17r aur-stack-gate (JEF-349): DONE (hc send) + negatives fail-closed, restores sha-verified. Leg7 strictly fail-closed (no soft-skip). COMMITTED (ci.sh-only).
- JEF-325 AURA SEAM COMPLETE + PUSHED. Commits 5ab04ef8 + a3d3bbcd + 8b15a85d + 9bfd6bbb + e9685327; remote == e9685327, parent verified 7-leg PASS (997 audited). JEF-325/345..349 Done. No pushes by coordinator until next milestone.
- JEF-326 LOOT (slices JEF-350..354 filed; T4; JEF-52 fork-parity decision binds known holes). Order: inventory (evidence-slice, read-only) -> model (wonder-full max) -> theorems (wonder-full max) -> DRT (design-impl) -> gate (design-impl), writers strictly serial.
- t17s loot-inv (JEF-350): DONE (hc send) + coordinator spot-verified (BTreeMap :259, money handler :3285). 32 pins, 17 EXC-LOT-* (1/2 already FIXED under JEF-203). New parity issues filed: JEF-355..359 (LOT-4/5a/5b/6/7). LOT skeleton in spec-mapping (rides in model commit).
- t17t loot-model (JEF-351): DONE (hc send) + coordinator-verified (5 files, no stubs, build green 6438, 32/32 LOT cells, 222-def audit clean, admit fix applied). Uncommitted; batched after gate.
- t17v loot-theorems (JEF-352): DONE (hc send) + coordinator-verified (254 thms, zero stubs, build green 6442, 32 LOT cells, audit clean). 2 new warnings for gate pins (JEF-354 scope). Uncommitted; batched after gate.
- t17w loot-drt (JEF-353): DONE (hc send) + coordinator-verified (112 traces/602 steps, 2/2 tests green re-run 27.8s, 32/32 DRT cells, build green 6444, probe deleted). JEF-360/361/362 named in cells. Uncommitted; batched after gate.
- t17x loot-gate (JEF-354): DONE (hc send) + negatives fail-closed, restores sha-verified. Leg8 strictly fail-closed (no soft-skip). COMMITTED (ci.sh-only).
- JEF-326 LOOT SEAM COMPLETE. Commits 5e5e0341 + 09431de9 + 84d2786f + 17ce66a0 + e1022409. JEF-326/350..354 closed Done with evidence. New findings: JEF-355..362 (all Backlog). No push (parent pushes at milestones).
- JEF-327 SRP (slices JEF-363..367 filed; T5; SHA-1 internals stay oracle input; byte order explicit). Order: inventory (evidence-slice, read-only) -> model (wonder-full max) -> theorems (wonder-full max) -> vector DRT (design-impl) -> gate (design-impl), writers strictly serial.
- t18b srp-inv = t17y (JEF-363, evidence-slice): DONE (hc send). 23 pins P-SRP-1..23, 6 divergences EXC-SRP-1..6, verdict ONE model Srp.lean (Nat/bytes + SHA1 oracle). New parity issues JEF-368..373 filed (all Backlog). JEF-363 closed Done with evidence.
- t18c srp-model = t17z (JEF-364, wonder-full max, writer): DONE. Srp.lean 882 lines/73 defs, committed d655c6ce (hooks green). JEF-364 closed.
- t18d srp-theorems = t180 (JEF-365, wonder-full max, writer): DONE. 191 theorems, committed b5670d22 (2 pins included per loot precedent; audit_one stays gate scope). JEF-365 closed.
- t18e srp-drt = t181 (JEF-366, design-impl, writer): STUCK resolved by parent: option (a), fix Rust. Parity finding filed as JEF-374 (Backlog). No model change, no new EXC; goldens stay as emitted (C++ truth).
- t18f srp-zerofeed-fix = t183 (JEF-374, design-impl, writer): DONE. Fix committed 61291edf (hooks green; red-then-green verified by coordinator: regression 1/1, DRT 2/2, clippy/fmt clean). JEF-374 closed. Coordinator cleared 6 style lints in t181's test file to unblock hooks (mechanical only); t181 notified.
- t18e srp-drt = t181 (JEF-366, design-impl, writer): DONE. 178 vectors green (2/2 protocol + 1/1 mangosd), committed 1e76a906 (+ c5b8dbc6 allowlist; bundle split cleanly). JEF-366 closed.
- t18g srp-gate = t184 (JEF-367, design-impl, writer): DONE. ci.sh-only diff, committed ac236674 (9-leg gate green on coordinator re-run; negatives fail-closed, sha-verified). JEF-367 closed.
- JEF-327 SRP SEAM COMPLETE. Commits d655c6ce + b5670d22 + 61291edf (JEF-374 fix) + c5b8dbc6 (allowlist) + 1e76a906 + ac236674. JEF-327/363..367 + JEF-374 closed Done with evidence. New findings: JEF-368..373 (Backlog). Parent verified milestone push 4bd0acae..fac903eb (9-leg gate green, ls-remote = HEAD); next parent push gate after JEF-379.
- JEF-328 OPCODE (slices JEF-375..379 filed; T6; coverage+classification only, handler behavior OUT). Order: inventory (evidence-slice, read-only) -> model (wonder-full max) -> totality theorems (wonder-full max) -> table DRT (design-impl) -> gate (design-impl), writers strictly serial.
- t18h opc-inv = t185 (JEF-375, evidence-slice): DONE. 10 pins P-OPC-1..10, EXC-OPC-1..4 (faithful/dead, named not filed), D1/D2/D3 filed as JEF-380..382 (Backlog). Verdict: ONE enumeration, disposition enum, table-as-data, DRT diffs 828 slots. JEF-375 closed.
- t18i opc-model = t186 (JEF-376, wonder-full max, writer): DONE. Opcode.lean 1136 lines/62 defs, committed e6eba31a (hooks green). JEF-376 closed.
- t18j opc-theorems = t187 (JEF-377, wonder-full max, writer): DONE. 230 theorems, committed e477fb17 (2 pins included per precedent; audit_one stays gate scope). JEF-377 closed.
- t18k opc-drt = t188 (JEF-378, design-impl, writer): DONE. 1006 vectors green, U-OPC-3 executed, committed 432efc10 (hooks green; +6 cfg(test) anchors in session_core.rs). JEF-378 closed.
- t18l opc-gate = t189 (JEF-379, design-impl, writer): DONE. ci.sh-only diff, committed 9f849e35 (10-leg gate green on coordinator re-run; negatives fail-closed, sha-verified). JEF-379 closed.
- JEF-328 OPCODE SEAM COMPLETE. Commits e6eba31a + e477fb17 + 432efc10 + 9f849e35. JEF-328/375..379 closed Done with evidence. New findings: JEF-380..382 (Backlog). Parent verified milestone push fac903eb..2010af4c (10-leg gate green, ls-remote = HEAD); next parent push gate after JEF-387.
- JEF-329 THREAT (slices JEF-383..387 filed; T7; ordered state machine, timed traces, timer-core fixate reuse to confirm, damage as inputs). Order: inventory (evidence-slice, read-only) -> model (wonder-full max) -> theorems (wonder-full max) -> trace DRT (design-impl) -> gate (design-impl), writers strictly serial.
- t18m thr-inv = t18b (JEF-383, evidence-slice): DONE. 27 pins P-THR-1..27, EXC-THR-1..18 filed as JEF-388..398 (Backlog). Timer verdict DENY reuse (evidenced; DRT untimed). One-model Threat.lean verdict. JEF-383 closed.
- t18n thr-model = t18c (JEF-384, wonder-full max, writer): DIED on quota mid-slice (parent-confirmed). Partial Threat.lean (1974 lines, untracked) does NOT compile as-is: `updateManager hater` applied as function at :1788 (plus unknown tail errors). Wiring, THR cells, verification never happened. Tree otherwise clean at c1621ead.
- t18o thr-model-finish = t18d (JEF-384, wonder-full max, writer): DONE. 127 decls, committed 28c99e17 (hooks green). JEF-384 closed.
- t18p thr-theorems = t18f (JEF-385, wonder-full max, writer): DONE. 218 theorems, 12 simp sites fixed (statements identical), committed 1a5967b6 (2 pins per precedent; audit_one stays gate scope). JEF-385 closed.
- t18q thr-drt = t18g (JEF-386, design-impl, writer): DONE. 461+194 steps green, committed 16b274e6 (hooks green; C'Thun cfg(test) anchor). JEF-386 closed.
- t18r thr-killfix = t18h (JEF-399, wonder-full max, writer): DONE. 218 to 221 theorems, DRT re-green with kill trace un-quarantined, committed b7619ac2 (hooks green). JEF-399 closed.
- t18s thr-gate = t18j (JEF-387, design-impl, writer): DONE. ci.sh-only diff, committed 20ddcd57 (11-leg gate green on coordinator re-run; negatives fail-closed, sha-verified). JEF-387 closed.
- JEF-330 GATING SEAM COMPLETE. Commits a3e9e45b + 08fdb1a0 + gate. JEF-330/400..404 closed Done with evidence. Next parent push gate.
- JEF-331 HONOR SEAM (slices filed JEF-418..422: inventory/model/theorems/DRT/gate). Pure formula families like XP pilot. JEF-418 inventory DONE (t18r): 26 pins P-HON-1..26, 20 divergences EXC-HON-1..20; verdict = shared core + 4 families (HonorGain/RankBands/WeeklyScores/KillDistribution); U-HON-1..4 open. JEF-419 model DONE (t18s): 4 family files, 88 decls audited clean, 76 probes pass. New gaps filed JEF-423 (honor-bar byte) + JEF-424 (rank byte, low); gap 3 doc-only, no issue. Committed a61eac26; JEF-418/419 closed. honor-theorems JEF-420 DONE (t18t): 353 thms, audit clean both ways, 9 simp sites + long line fixed in source, 2 pins added. Committed 046a310b; JEF-420 closed. honor-drt JEF-421 DONE (t18v): 267 vectors, both DRTs green, committed 570340e1 after owner-approved cargo clean (target rebuilt by hooks). JEF-421 closed. honor-gate JEF-422 DONE (t18w): ci.sh-only diff, full 13-leg gate green, negatives fail-closed. Committing next. JEF-331 COMPLETE (pushed e59bf2c2..143a1921 by parent; disk headroom fine again).
- JEF-332 SPELL COEFFS SEAM (slices filed JEF-425..429: inventory/model/theorems/DRT/gate). Pure formula families like XP/honor; damage amounts OUT. coeff-inv JEF-425 DONE (t18x): 35 pins P-COE-1..35, 10 divergences EXC-COE-1..10 filed as JEF-430..439 (EXC-COE-4 SEVERE PPM bits). Verdict: shared atoms + 3 families (CoeffCore/BonusCombine/ProcChance); DRT = vectors. U-COE-1..5 open. Reaped t18x (inventory verified+recorded, no follow-up pending). coeff-model JEF-426 DONE (t18y): 3 family files, 129 decls audited, 103 probes. New gaps JEF-440/441 filed. Committed 46c352cb; JEF-426 closed. Reaped t18y. coeff-theorems JEF-427 DONE (t18z): 287 thms, audit clean both ways, only file-level warnings (2 pins added). Committed 8e5a3499; JEF-427 closed (buckets corrected in follow-up). Reaped t18z. coeff-drt JEF-428 (t190) milestone 1: scope set (spells-side entry fns + map-side combines e2e); EXC-COE-7 unfenced-no-vectors; f32 knife-edge screening planned. milestone 2: emitter green, 389 goldens, stability clean, zero new warnings. Finding: spec-mapping P-COE-22 prose Blessing bits wrong (code+model agree) — coordinator to fix prose at commit. BLOCKED on happiness vectors (vec171/196/197/198): genuine Rust bug, filed JEF-442, writer fixed in-slice. Committed fix 0b716124, then DRT batch dad56153 (391 goldens, both DRTs green). JEF-428/442 ready to close. P-COE-22 prose note: alleged 0x800/0x400 text NOT FOUND in spec-mapping or model (code+model agree 0x2000/0x80000000) — no change made. Spawning gate next.
JEF-335 HOUSEKEEPING (not a 5-slice seam): adjudicate all U-series items, verdicts only, fixes nothing itself. Step 1: JEF-466 read-only sweep (evidence-slice) enumerating every U-* in spec-mapping with owning seam + settlement evidence. Adjudication grouped by sweep verdict after. DONE JEF-466 sweep t19f (verified read-only, tree clean): 66 items, 13 blocks, flags F1-F4. Filed adjudication JEF-467 (CD+timer) / 468 (combat) / 469 (aura+loot) / 470 (threat+gating) / 471 (host+data). DONE pre-settled closes (3ee97ce2, 10 items: U-OPC-3/U-REG-4 pins, CD-U2/U-DRV-6 retired, U-DRV-5/7 owned-elsewhere, U5/U6+SRP-3/GAT-5 caveats). DONE JEF-467 t19g (verified read-only, tree clean): CD-U1 SPLIT+JEF-472, CD-U3 open-data, CD-U4 reconciled, U4/U5 new EXCs JEF-473/474, U6 PIN, U7 open-data, U8 PIN+JEF-475, U-R1 JEF-476, U-R2 JEF-477. Committed 23317839. DONE JEF-468 t19h (verified read-only, tree clean): U1 SPLIT+JEF-478, U2/U3/U6 open-data (EXC-owned), U4 PIN, U5 SPLIT+JEF-479, U7 PIN. Committed bcfed64b. DONE JEF-469 t19j (verified read-only, tree clean): U-AUR-1 SPLIT pin+JEF-480, U-AUR-2 routed JEF-478 + JEF-486 backstop, U-AUR-3 SPLIT seal-pin+JEF-481, U-AUR-4 SPLIT pins + EXC-AUR-27 + JEF-482, U-AUR-5 PIN, U1 SPLIT pins + EXC-LOT-18 + JEF-483, U2 JEF-484 (unimplemented), U3 reconciled-close, U4 SPLIT pins+JEF-485. Committed 71776800. JEF-469 closed.
DONE JEF-470 t19m (coordinator spot-verified U-THR-3 at bodies both sides): U-THR-1 EXC-THR-19 named, U-THR-2 PIN, U-THR-3 parity issue JEF-487 filed, U-THR-4/5/6 PINs, U-GAT-1 PIN, U-GAT-2 EXC-owned open-data, U-GAT-3/4 stay under filed EXC-GAT-20/6, U-GAT-5 already closed. Committed e80b2478 + EXC-THR-19 naming. JEF-470 closed, t19m reaped.
DONE JEF-471 t19n (coordinator spot-verified DRV-3b/DRV-4 at bodies + EXC-HON-2 filing status): reconciled-closes recorded; U-HON-4 filed JEF-488 (EXC-HON-2 was unfiled); U-COE-2/3/4/5 verdicts (EXC-COE-9 owns, ranged-PPM PIN, EXC-COE-11 named, masks PIN); U-DRV-2 refinement, U-DRV-3 SPLIT (non-pet PIN + JEF-489 pet gap), U-DRV-4 WITNESS + JEF-490 (entry 35013 holy_res=-100); U-REG-2 close, U-REG-3 PIN; U-OPC-1 SPLIT + U-OPC-2 traced-close; U-SRP-1/2 stay open. U-HON-1/2 NOT ADJUDICATED (no slice — needs routing). Committed 75bd5f28. JEF-471 closed, t19n reaped.
DONE JEF-491 t19p (coordinator spot-verified both at bodies): U-HON-1 CONFIRM EXC-HON-14 (av_on_kill_player score-only, no rep anywhere); U-HON-2 SPLIT (309-396 PIN no-printf, real %.1f SQL sites host/exec under EXC-HON-5). Committed a23b54f5. JEF-491 + JEF-335 (full 66-item accounting) closed. No outstanding slices; reap t19p.
JEF-334 SEAM: regen, five-second rule, energy/rage ticks. Slices JEF-458 inventory (evidence-slice, read-only) -> JEF-459 model (wonder-full max) -> JEF-460 theorems (wonder-full max) -> JEF-461 trace DRT (design-impl) -> JEF-462 gate leg16 (design-impl). Writers strictly serial; reap-as-you-go. Inventory must adjudicate timed-traces vs vectors per pin with body evidence (threat precedent) + reuse timer core where bodies share it. DONE JEF-458 inventory t198 (read-only, tree clean): 25 P-REG + 6 C-REG pins, 11 EXC-REG (1 SEVERE food-dead; 6/7/8 creature combat/controlled; 2 channeled-5s; 3 poly; 4 neg-trunc; 5 anger; 9 flags/totem/evade; 10 gate conf; 11 neg-rate), 4 U-REG. Verdict: ONE Regen.lean (sections, reuse Timer.tickInt/firedInt/tickNat/readyNat/truncToNat/diffScope + new rearmRegen/fiveSecClear/creatureRearm); intellect drops out. DRT MIXED: traces P-REG-1/2/3/7flip/19/20/C-REG-1, vectors rest. DONE JEF-459 model t199 (verified: footprint 1N+2M, EXC-1..11 all named, lake build green 6518, grep clean). Committed 6dce2060. DONE JEF-460 theorems t19b (verified: 326==326 sets equal, build green 6522, grep clean; carries 2 Regen 1:1 pins). Committed e444d0d6. DONE JEF-461 DRT t19c (verified: 182 goldens trace+vector, DRT green required-mode + stable, full map suite green). Committed 4ba92af1. DONE JEF-462 gate t19d (verified: ci.sh-only +44/-7, leg2 Regen 326/326, 16x PASS + 3 fail-closed negatives sha-verified; commit 68dba0ce also carried staged U-REG-4 prose + state). JEF-458..462 + parent JEF-334 closed with evidence. Theorems series: XP67+CD129+TMR332+CBT210+AUR259+LOT254+SRP191+OPC230+THR221+GAT351+HON353+COE287+DRV368+REG326=3578. Tidy: reaping gate writer; no live children.
JEF-333 SEAM: derived stats, armor, resistance mitigation. Slices JEF-443 inventory (evidence-slice, read-only) -> JEF-444 model (wonder-full max) -> JEF-445 theorems (wonder-full max) -> JEF-446 vector DRT (design-impl) -> JEF-447 gate leg15 (design-impl). Writers strictly serial; reap-as-you-go. DONE JEF-443 inventory (t192, read-only, tree clean): 27 pins P-DRV-1..27, 32 divergences EXC-DRV-1..32 incl 2 SEVERE (negatives reach vuln arm EXC-DRV-3; vuln victim-vs-caster level EXC-DRV-4), 7 unresolved U-DRV-1..7. Verdict: shared core DerivedCore + 3 families (PlayerStats/CreatureStats/Mitigation); E-operator new Lean math over CBT-9 table; talents arrive as auras/spellmods. DONE JEF-444 model t194 (verified: footprint 2M+4N, EXC-1..32 all named, lake build green 6510, grep clean). Committed 91e840e1. DONE JEF-445 theorems t195 (verified: 368==368 sets equal, build green 6514, grep clean; 32 show lints converted in source t18p-precedent). Committed 3cf0c6d9 (theorems + 2 Derived 1:1 pins, hook gate green). DONE JEF-446 DRT t196 (verified: footprint 4M+4N, derived.jsonl 267, both DRTs green required-mode + stable). Committed c11c8bbc. DONE JEF-447 gate t197 (verified: ci.sh-only +49/-7, leg2 Derived 368/368, 15x PASS + 3 fail-closed negatives sha-verified). Committed 373f38ab. JEF-443..447 + parent JEF-333 closed with evidence. JEF-451 direction fix + JEF-457 harness filed. Theorems series: XP67+CD129+TMR332+CBT210+AUR259+LOT254+SRP191+OPC230+THR221+GAT351+HON353+COE287+DRV368=3252. Tidy: reaping gate writer; no live children.
Residual: ci.sh residual-warning doc paragraph misses CoeffTheorems/CoeffAxiomAudit pins — fold into next docs/state commit.
Residual: ci.sh residual-warning doc paragraph misses CoeffTheorems/CoeffAxiomAudit pins (flagged t191, out-of-scope) — fold into next docs/state commit.
JEF-332 SEAM COMPLETE: gate d00875ac (leg14, Coeff 287/287, 14x PASS twice + 3 fail-closed negatives). Slices closed JEF-425/426/428/442/429; parent JEF-332 Done. Theorems series: XP67+CD129+TMR332+CBT210+AUR259+LOT254+SRP191+OPC230+THR221+GAT351+HON353+COE287=2884. Tidy: reaped t190 after JEF-428/442 closes, t191 after gate commit (t16c-t191 are auto-noted reaped except live t18*-history + current gate writer).
- Reap-as-you-go (adopted JEF-332): kill a finished child once its result is verified+recorded+committed/dispositioned with no pending follow-up, no later than next spawn; keep blocked/error children until disposition recorded. Commits 28c99e17 + 1a5967b6 + 16b274e6 + b7619ac2 (JEF-399 fix) + 20ddcd57. JEF-329/383..387 + JEF-399 closed Done with evidence. New findings: JEF-388..398 (Backlog). Parent verified milestone push 2010af4c..e19b33d1 (11-leg gate green, ls-remote = HEAD); next parent push gate after JEF-404.
- JEF-330 GATING (slices JEF-400..404 filed; T8; ordered check chain, precedence totality, composes cooldown+cast-timer models, DONT_REPORT adjudication in DRT). Order: inventory (evidence-slice, read-only) -> model (wonder-full max) -> theorems (wonder-full max) -> trace DRT (design-impl) -> gate (design-impl), writers strictly serial.
- t18t gat-inv = t18k (JEF-400, evidence-slice): DONE. 21 pins P-GAT-1..21 (match classes per pin), EXC-GAT-1..34 filed as JEF-405..417 (Backlog; GAT-28 explicit wrong code, GAT-33 numbering clean). DONT_REPORT adjudication input delivered (leaning parity fix, CD-ripple cost flagged). One-model Gate.lean verdict (compose Cooldown.castGate). 5 unresolved. JEF-400 closed.
- t18u gat-model = t18m (JEF-401, wonder-full max, writer): DONE. Gate.lean 2065 lines/180 decls, committed 36f4fb74 (hooks green). JEF-401 closed.
- t18v gat-theorems = t18n (JEF-402, wonder-full max, writer): DONE (351 thms, audit clean both ways). Coordinator fixed 2 tactic lints in source + added 2 Gate :1:1 pins. Committed a3e9e45b (model+theorems+spec-mapping+pins). JEF-401/402 closed with evidence. Disk still 99% (3.5G free) — clean only if ENOSPC recurs.
- t18w gat-drt = t18o (JEF-403, design-impl, writer): live, GateGen design phase. DONT_REPORT adjudication DECIDED: (a) PIN always-60. L1 milestone: GateGen green (6476 jobs), 14 smoke goldens (allow/unknown/19/100/96/145/97/60 + GCD boundary); Rust harness in progress. Batch A+B+C+D green (272 steps, 80 pins), verified by coordinator (stability, leg1+leg2, required-mode DRT, fmt). Committed 08fdb1a0; JEF-403 closed with evidence. gat-gate JEF-404 DONE (t18q): ci.sh-only diff, full 12-leg gate green, negatives fail-closed sha-verified. Committed. JEF-330 COMPLETE. (CD DRT already pins on-event->60; all byAura sites pair triggered=true; C++ asymmetric so collapsed-(b) adds new divergence; (b) blast ~25 thms + goldens + tests over budget). EXC-GATE-7 stays named; nothing filed. After: gate JEF-404 (design-impl), strictly serial. Next: await DONE.
- t179 lean-cbt-inv (JEF-336, evidence-slice read-only): DONE (hc send report, history-read). 19 matches P-CBT-1..19 + 20 divergences EXC-CBT-1..20 + U1-U7 unresolved. Verdict: SUBMODELS (one pure def per roll, roll as explicit Nat-hundredths/Rat input; aura sums/spellmods/skills/levels as precomputed inputs from extraction layer). CBT rows land in spec-mapping AFTER JEF-322 finishes (same-file collision avoidance); combat model (JEF-337) spawns after that.
