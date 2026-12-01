# G4 · Script-effect indexing — coordination state

Epic: Linear JEF-7 (Epic 2 Spell-engine seams), slice `G4 script-effect
indexing` (JEF-19 follow-through).
In scope (serial, shared tree — one child per script body, next spawns
after prior slice verifies): all 16 committed `script-evidence-unknown`
rows, in 4 body slices below.
Out of scope: every other BLOCKED bucket (dispel-ally, marker-only,
threat-only, reagent/fixture, no-party, form/dummy legs) — those belong
to their own seams/slices, not G4.

Coordinator: hc terminal (this session, `epic2-g4`), G4 role.
Parent: hc terminal `t5`. Report done/stuck via `hc send t5`.
State lives in this doc, not in memory.

## Rules

- Serial order on the shared tree: one child per slice; next spawns only
  after the prior slice verifies.
- Children never commit, push, amend, rebase, reset, or write Linear.
- Coordinator reviews every diff and batch-commits after central verification.
- Verification runs per slice before moving on (if a handoff update
  is missing, the coordinator derives it from what the child reported and
  notes the gap).
- Evidence standard: inspect the actual fork source, Rust engine/harness,
  and test bodies cited; search output only locates candidates.
- Observable outcomes only, never SPELL_GO alone.
- Fix shared roots test-first.
- Blocked/error, or stuck after two attempts on the same failure: do not
  loop the child and do not start the next slice — report to the parent
  with `hc send t5` and stop.
- Code contradicting binding docs: stop and report the contradiction.

## Binding docs (all slices)

- `docs/rust-migration-evidence/PARITY-LONG-TAIL.md` §2 (spell-engine seams;
  G4 entry records the first 17-row pass as DONE — this run generalizes it)
- `docs/rust-migration-evidence/TIER4-PROGRESS.md`
- `docs/rust-migration-evidence/spell-campaign/` evidence (`manifest.json`,
  `results-*.jsonl`, `summary.md`)
- Prior G4 oracles (already committed, subset paths): `results-Mage-g4.jsonl`
  (14/14 PASS), `results-Paladin-g4.jsonl` (8/8 PASS),
  `results-Warlock-g4.jsonl` (2/2 PASS) — landed in `663076a2`
- Fork C++ sources in `vmangos/src/` for the ported behavior (semantic oracle)
- Rust engine/harness under `vmangos-rs/` (`crates/mangos-map/src/spells/`,
  `crates/mangos-map/src/spell_scripts/`, `scripts/spell_campaign.py`)

## Phase 1 census — true committed inventory (2026-12-01)

Rebuilt from all 93 committed `results-*.jsonl` (audited class runs plus
JEF-36 rotation plus JEF-37..40 second sweeps): exact-match filter on the
`script-evidence-unknown` evidence tag. **16 rows**, all verdict BLOCKED.

The task brief estimated "Paladin 9, Druid small, Warlock 2, growing with
Priest/Mage density". True census: **Paladin 8 + Mage 6 + Warlock 2 = 16**;
Druid 0, Priest 0 (their BLOCKEDs are dispel-ally, marker-only,
threat-only, and reagent buckets — not script rows). The Paladin 9
reconciles: 8 still-BLOCKED rows plus Flash of Light R1 (19750), already
PASS in the committed `results-Paladin-g4.jsonl` subset.

No other wording variant hides further G4 rows: a broader sweep for
`SCRIPT_EFFECT` / `script body` / `script chain` / `spell scripts` in
evidence returns exactly the same 16 rows.

### Per-body inventory

| Body | Fork source | Rows (count) | Harness oracle already in subset path |
|---|---|---|---|
| Paladin Judgement seal-release + JoC dummy chain | `SpellEffects.cpp` `EffectScriptEffect` `SPELLFAMILY_PALADIN`: icon-242 Flash arm vs `CF_PALADIN_JUDGEMENT` seal-find/release arm (`Unit.cpp`-verified seal dummy eff2 → `spellId2` → `CastSpell` + seal cancel); JoC damage via Seal of Command dummy-aura body `SpellAuras.cpp:~6417` (per-rank 20425→20467, 20962→20963, 20961→20964, 20967→20965, 20968→20966, stunned-target gated) | 20271 Judgement + 20425/20961/20962/20967/20968 JoC (6) | `judgement_seal_setup` + hostile leg with seal-consumed + health-delta evidence (g4 6/6 PASS) |
| Paladin heal script (Flash) + scriptless no-op (Holy Light) | `EffectScriptEffect` Paladin arm icon-242 → `CastCustomSpell(19993, heal, spellid)` with Libram of Divinity/Light bumps. 25292 Holy Light R9 takes **no** arm (icon 70, family flags 0x80000000 match neither 242 nor Judgement mask) and falls through to `ScriptsStart` (`SpellEffects.cpp:4466`) with zero DB script rows → fork cast heals nothing; engine already fork-exact, no engine change. Named remainder, not an engine gap (agrees with TIER4-PROGRESS scriptless-no-op note) | 19943 Flash of Light (verifies) + 25292 Holy Light (remainder) (2). Committed g4 2/2 PASS pair was 19750 + 19943 — 25292 never passed in any results file | regen-baselined jump + bound GO + SMSG_SPELLHEALLOG 336 from triggered 19993 |
| Mage city teleports | `EffectTeleportUnits` (`SpellEffects.cpp:1536`) + near-transfer latch | 3561/3562/3563/3565/3566/3567 (6) | `teleport_leg` / `ack_teleports` bound-GO + teleport observed (g4 6/6 PASS) |
| Warlock healthstone create-item | `DoCreateItem` explicit-id seam (`SpellEffects.cpp:1820`) | 6201 Minor + 11730 Major (2) | `item_created` leg with Unique-creation purge, bag-delta (g4 2/2 PASS; Conjure rows likewise PASS as reference) |

### Standing question for the slices

The g4 subsets already PASS these spells through special legs, but the
default-matrix audited rows still emit `classify_only`. Each slice's job:
generalize its body's oracle into the main campaign path (test-first where
engine changes are needed) so the 16 rows verify over the wire there too —
or return the row as an individually named remainder with the wire-level
reason. Expected shape per prior commit: teleports/healthstone mostly
harness-generalization; Judgement/JoC composition and heal attribution may
need engine touch-ups with regressions.

## Slices

| Slice | Body (rows) | Issue | Model | Child terminal | Status | Diff reviewed | Verified |
|---|---|---|---|---|---|---|---|
| 1. Judgement + JoC chain | seal-release + dummy damage (6) | JEF-19 | Spark high | `jef-19-judgement` (hc `t1m`) | DONE | yes | yes |
| 2. Paladin heal script | Flash 19943 (verifies) + Holy Light 25292 (remainder) (2) | JEF-19 | Spark high | `jef-19-heal` (hc `t1n`) | DONE | yes | yes |
| 3. Mage teleports | city teleports (6) | JEF-19 | Ember medium | `jef-19-teleport` (hc `t1p`) | DONE | yes | yes |
| 4. Healthstone create-item | 6201 + 11730 (2) | JEF-19 | Ember medium | `jef-19-healthstone` (hc `t1q`) | DONE | yes | yes |

## Log

- 2026-12-01: coordination opened; Phase 1 census rebuilt from committed
  evidence (16 rows, 4 bodies — Druid/Priest estimate came back empty, Paladin
  9 reconciled as 8 BLOCKED + 19750 already PASS in g4 subset). Starting
  slice 1.
- 2026-12-01: slice 1 DONE — 6/6 PASS live through the default-matrix
  hostile leg (20271 health 100→84 + seal 21084 setup-verified then
  consumed; 5 JoC ranks health 100→0 with no seal claim). Honesty fix:
  hostile_leg no longer emits the vacuous hardcoded-20154 consumed clause
  (which also tainted committed results-Paladin-g4.jsonl JoC rows); the
  consumed note now names only a seal present-before and gone-after
  (`seal_consumed_note` + `JUDGEMENT_SEAL_IDS`, failing-first honesty
  asserts). Central verification: independent 6/6 tally from
  results-Paladin-g4s1.jsonl matches handoff, ruff check + format clean,
  campaign self-test PASS, audited artifacts untouched. No remainders.
  Uncommitted; batch-commit at close-out. Spawning slice 2.
- 2026-12-01: slice 2 DONE — 1 PASS + 1 named remainder live on the
  default-matrix path (results-Paladin-g4s2.jsonl: 19943 PASS bound GO +
  regen-baselined jump 376 with SMSG_SPELLHEALLOG 336 from triggered
  19993; 25292 BLOCKED effect-marker-only, never cast). 25292 is a
  scriptless no-op remainder, not an engine gap: fork icon-242 arm
  confirmed at SpellEffects.cpp:4381, fall-through to ScriptsStart at
  :4466 confirmed by coordinator from source; zero DB script rows for
  any Holy Light rank; engine falls through identically. Census
  correction recorded in the inventory table (g4 pair was 19750+19943;
  25292 never passed anywhere). Diff is self-test routing asserts only
  (slice-1 seal asserts untouched and green). Central verification:
  independent 1/1 tally matches handoff, ruff check + format clean,
  both self-tests PASS, audited artifacts untouched. Uncommitted;
  batch-commit at close-out. Spawning slice 3.
- 2026-12-01: slice 3 DONE — 6/6 PASS live on the main campaign path
  (results-Mage-g4s3.jsonl, packet shapes match committed
  results-Mage-g4.jsonl row-for-row: bound GO 306 + observed transfer,
  reseeded to bench map). Real shared-root fix: `pre_dispatch` had no
  teleport arm, so default-matrix teleport rows dispatched to
  ("cast","item") while run_class routes kind=="teleport" to
  teleport_leg — failing-first asserts caught it (('cast','item') vs
  ('cast','teleport')); arm placed before ground_area mirroring run-class
  precedence, plus Druid 18960 Moonglade mirror entry fixed ground→
  teleport. Oracle pin: all six rows effect_ids [5,77,0], target_b
  [17,0,0] — Effect 5 takes fork TARGET_LOCATION_DATABASE arm
  (SpellEffects.cpp:1536); Effect 77 has no script_name, inert; Rust
  teleport_units_effect mirrors the arm. No engine change, no remainders.
  Central verification: independent 6/6 tally matches handoff, ruff
  check + format clean, both self-tests PASS, audited artifacts and Rust
  untouched. Uncommitted; batch-commit at close-out. Spawning slice 4.
- 2026-12-01: slice 4 DONE — 2/2 PASS live on the default-matrix path
  (results-Warlock-g4s4.jsonl: 6201 Minor and 11730 Major, bag delta
  0->1 each; 6201 packets match committed results-Warlock-g4.jsonl
  exactly, 11730 has one extra 169 update-object timing event).
  Oracle pin: fork WarlockCreateHealthstoneScript::OnEffectExecute
  (spell_warlock.cpp:327) GetItemId 5x3 rank table → DoCreateItem
  explicit-id seam (SpellEffects.cpp:1820); 6201→row 0 (5512+),
  11730→row 4 (9421+); Rust ports both halves already, no engine change.
  Current on-disk matrix already derived item_created for these rows
  (committed BLOCKEDs predate 663076a2), so the diff is self-test
  routing asserts only (slices 1–3 asserts untouched and green). No
  remainders. Central verification: independent 2/2 tally matches
  handoff, ruff check + format clean, both self-tests PASS, audited
  artifacts and Rust untouched.
- 2026-12-01: close-out — all four slices DONE and centrally verified.
  Census outcome: 15/16 verify over the wire on the default-matrix
  path; 1 named remainder (25292 Holy Light R9, scriptless no-op —
  fork cast heals nothing, engine already fork-exact, restoring it
  would diverge from the fork and pre-empt the owner's shared-data
  question). Notable honesty fix carried in slice 1: hostile_leg no
  longer claims a vacuous hardcoded-20154 seal consumption (which had
  tainted committed results-Paladin-g4.jsonl JoC rows); consumed note
  now names only a seal present-before and gone-after. All diffs
  batch-committed below; children committed nothing.
