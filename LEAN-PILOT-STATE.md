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
- t16b lean-slice1-toolchain (JEF-302, design-impl): DONE turn 1. elan 4.5.0 + leanprover/lean4:v4.36.0 (lake 5.0.0, Mathlib v4.36.0, cache fetched). Scaffold: lean/ package AzerothSpec (lake init, since 'lean' is a reserved package name), Main.lean oracle stub + [[lean_exe]] oracle. Verified by coordinator: `lake build` exit 0 ("Build completed successfully"). Diff footprint: only new untracked lean/ (no tracked files touched). No Linear writes. Note: template Basic.lean hello-world left as-is for slice 3.
- t16c lean-slice2-oracle-pins (JEF-303, evidence-slice read-only): DONE turn 1. Pin table verified read-only (report read from history; no hc send arrived — noted gap):
  exact: gray_level:49->GetGrayLevel:43; zero_difference:61->GetZeroDifference:67; base_gain_level_factor:81->BaseGainLevelFactor:94; base_gain:96->BaseGain:115; xp_in_group_rate:104->xp_in_group_rate:175.
  partial: creature_xp_gain:122->Gain:121 with 3 documented gaps (NO_KILL_REWARD state, damage-origin modifier, pet-gainer split) + 1 UNMODELED DRIFT: victim-IsPet 0.75 factor (Formulas.h:165-166) has NO Rust counterpart — must become named exception in docs/spec-mapping.md (flag for slices 3-6).
  exploration_xp:168 oracle is Player.cpp:6271-6290 (not Formulas.h); Rust matches.
  reward_quest_xp:1084 OUT of T1 formula scope (GiveXP call-site from RewardQuest Player.cpp:13049-13052).
  Extra: GetColorCode (Formulas.h:53) has no Rust counterpart. Next: coordinator lands pins in docs/spec-mapping.md before slice 3.
