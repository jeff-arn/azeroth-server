# F7 rig/harness slice — JEF-291 provenance (nautilus)

Writer: F7. Checkout: gap-filling worktree, branch `gap-filling`.
Scope: JEF-291 items D40, D15, D13, D28, D3, D18. Rig-side only; no game-code
changes. One test-only server change: `mangosd/tests/loopback.rs` (D18).

## Changed files (uncommitted — for coordinator to batch)

- `vmangos-rs/scripts/client_rig/scenario_pilot.py` — D40 wolf arrange (19 yd),
  keypress casting path, `los-wall` + `zone-read` cases, `loswatch`/`zonewatch`/
  `actstate` sensors, trigger-cast attempt counting.
- `vmangos-rs/scripts/client_rig/server.py` — `vmap.enableLOS=1` rig fixture,
  dynamic-GO insert/delete helpers.
- `vmangos-rs/scripts/client_rig/addons/RigPilot/RigPilot.lua` — `loswatch`,
  `zonewatch`, `actstate`, keypress cast support.
- (D28: no server files changed — see limitation record below.)

## Proof runs (evidence dirs, all under `.rig-runs/`, git-ignored)

| Run dir | Case(s) | Verdict |
|---|---|---|
| `pilot-20261209-113416` | fire-blast solo | PASS — `Fire Blast\|target-health-drop` (D40 geometry proof) |
| `pilot-20261209-121537` | chatcast-pyro | PASS — `Pyroblast\|target-gone-after-band` (server-innocent control) |
| `pilot-20261209-123124` | keypress-pyro | PASS — `Pyroblast\|target-gone-after-band` (keypress control) |
| `pilot-20261209-123503` | batch: fireball, frostbolt, fire-blast, pyroblast | PASS 4/4 incl `Pyroblast\|target-gone-after-band` (D40 gate) |
| `pilot-20261209-124122` | los-wall | PASS — 13 attempts, SPELLCAST_START=0, health-drops=0, wall present pre-start (D13 gate) |
| `pilot-20261209-124914` | zone-read | PASS — `ZONE\|zone=GM Island\|sub=\|mini=GM Island\|rest=1` (D15 area-flag proof) |
| `pilot-20261209-125145` | scorch (keypress) | PASS — `Scorch\|target-gone-after-band` (closes JEF-260 scorch thread) |
| `pilot-20261209-113725/114501` | batch (pre-keypress) | superseded: pyro silent on mouse clicks |
| `pilot-20261209-115142/115633` | pyro/scorch solo (mouse) | superseded by keypress runs |
| `pilot-20261209-120656/122006/122440` | actstate/hover forensics | diagnostic only: hover tooltips unreliable, dropped |

Each run dir holds `result.json` (per-step ok/detail), screenshots, client logs
(incl. `RigPilot-SavedVariables.lua` with RIG verdict lines), `mangosd.conf`,
`mangosd.stdout.log`.

## Non-rig evidence (session-observed)

- D28: NOT implemented — no navmesh fixtures or chase harness exist in this
  checkout (verified: no matches for true-arm/reachable-chase fixtures; no
  D28 commits anywhere). Recorded as permanent limitation (see below).
  `live_motion` (waypoint/wander movement under ticks) green in the D3 rerun
  proves motion runs, not chase. `mangos-db` unit 27 + live 16, all green
  first-hand.
- D3: env-gated rerun with fixtures — DONE first-hand on current tree
  (guid=1/Ruikanis oracle character; fixture env from `~/azeroth-dev-fixtures`,
  password via `RIG_MAIN_CHECKOUT/vmangos-rs/.env.test` at runtime, never
  printed). GREEN: mangos-db unit 27 + live 16/16; mangos-world-data live
  11/11; live_motion, live_map, live_aura_apply (2), live_xp,
  live_reputation_kill, live_deadmines, entities live (materialize+spawn),
  live_char_enum, gridmap/vmap(4)/mmap parities, asset-gate, DBC 158-file
  headers. FINDINGS for server lane (gameplay-adjacent; not touched):
  (1) live_ai deterministic — Battle Stance (2457) reports Started but no
  aura holder after 40 ticks (`live_ai.rs:486`); (2) live_spells
  bench_spells_and_auras deterministic — Rend returns Failed(124), consistent
  with the stance-aura root cause (stance-gated spell fails when stance never
  applies); (3) mangos-dbc all_48_stores_produced_values deterministic —
  49 stores produce values vs 48 expected (`production_dbc.rs:85`), likely an
  added store the count was not bumped for; (4) live_eventai
  bench_eventai_pillager INTERMITTENT (~4/17) — flee-distance bar 12.0 sits
  inside natural variance (fail 11.914 vs pass 12.1; `live_eventai.rs:507`),
  one movement tick decides it. None quarantined or retried-green.
- D18: parallel-load timing flake — root-caused, fixed with bounded retry in
  `loopback.rs` (mirrors the same file's hunter-trap pattern); loopback 72/72.
- `vmangos-rs/ci.sh`: green (exit 0) on final tree.
- `ruff check` + `ruff format --check` (0.17.6): clean on both rig .py files.
- `check_rig_lua.py`: `ok RigPilot.lua`.

## Permanent evidence-limitation records

- D15 GO placement: no arena-suitable GO gives a client-observable verdict;
  `insert_dynamic_go` helper ships for future use. Recorded as limitation.
- D15 tavern travel: all 42 rest triggers are map 0; no GM-Isard tavern run.
  The tavern-relevant flag IS proven readable (`rest=1`, zone-read run).
- D13 wall render: Factory Door (entry 13965/display 394) verified
  inserted+read-back, boot-loaded (server reads `gameobject` at boot), filed
  into the dynamic tree (TYPE_DOOR/state-1/model rule), and behaviorally
  blocking (13/13 refused, unblocked control 4/4 PASS) — but not visibly
  rendered in screenshots. Rendering is not load-bearing for the block proof;
  noted as an observation, mechanism unknown (suspect client-side
  scale/visibility culling of a 9.5-yd 7-yd-tall door).
- D28 navmesh fixtures / D24 reachable-chase proof: PERMANENT limitation for
  this close-out. Rationale: map data is present on nautilus
  (`~/azeroth-dev-fixtures/datadir` holds maps, vmaps, mmaps, DBC), so data is
  not the blocker — the missing piece is the scenario itself. No rig chase
  scenario exists (RigPilot has no position/chase sensors; arena wolves are
  passive dummies that never aggro) and no harness chase-behind-fixture test
  exists. Remaining coverage: the D24 gate formula pinned by unit test,
  wiring review-carried (per JEF-291), plus `live_motion` green (motion ticks
  run, wander/waypoint move — not chase). Lifting this needs a hostile-chase
  rig scenario (aggro mechanics on the rig server + position/chase sensors) or
  a navmesh-loaded harness chase test — a multi-hour build, not faked here.
- Atlas: `hc` reports machine `atlas` unknown — all atlas-owed judgment
  (desktop/GPU feel) recorded as owed, nothing faked.

## JEF-260 scorch thread (bonus close)

Mouse-click casts on bar button 5 are silently lost client-side (no SPELLCAST
event at all); `/cast` and keypress-5 both kill the wolf. Server and spell
proven innocent; Scorch works end-to-end. Remaining unknown: the true button-5
mouse hitbox/mapping cause — keypress bypasses but does not explain it.
