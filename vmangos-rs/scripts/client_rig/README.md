# Nautilus real-client smoke rig

This rig lets an agent working on the Rust server on **nautilus** smoke-test
its own build with the stock World of Warcraft 1.12.1 client, without using
the client machine on atlas for every iteration.

It replaces the lost OrbStack `wow-rig-arm` VM. The new shape is reproducible
from files in this directory:

- A Docker image on the dedicated Colima `wowvm` profile (4 CPUs, 6 GiB,
  Rosetta available) provides Box64, Wine WoW64, Xvfb, Mesa llvmpipe,
  `xdotool`, and ImageMagick. The default 2 GiB Colima VM is deliberately
  not used: its kernel OOM-killed `WoW.exe` during startup and could choose
  unrelated co-resident workers as collateral victims.
- `rig.py` stages and drives the real client in that headless display.
- `server.py` starts this worktree's `realmd` and `mangosd` against the local
  bench fixture databases on throwaway ports.
- `scenario_golden.py` runs login → world entry → `/say` → logout and writes
  an evidence bundle.

The automated result does **not** rest on pixel matching. Screenshots are
evidence for an agent or human to inspect; the pass/fail assertions are client
process liveness, screenshot production, the fixture character's
`characters.online` state changing at the right points, and a unique `/say`
token landing in the collected client chat log.

## Prerequisites

Run everything below from the repository root on nautilus.

1. **The `wowvm` Colima profile exists.** `rig.py` and `server.py`
   auto-start it without changing the active Docker context
   (`colima start -p wowvm --activate=false --save-config=false`) and then
   address it explicitly as Docker context `colima-wowvm`. Override with
   `RIG_COLIMA_PROFILE` / `RIG_DOCKER_CONTEXT` only if you know the target
   VM has comparable memory headroom.

   ```bash
   colima list
   docker --context colima-wowvm info
   ```

2. **Build the rig image in that profile.**

   ```bash
   DOCKER_CONTEXT=colima-wowvm docker build \
     -t azeroth/wow-rig vmangos-rs/scripts/client_rig
   ```

   Box64 is installed from prebuilt arm64 packages. A source build of Box64
   OOM-killed `cc1` while compiling generated code in the default 2 GB Colima
   VM, even at low parallelism.

3. **Provision one golden client copy.**

   Default location:

   ```text
   ~/azeroth-dev-fixtures/client-1.12.1/
   ```

   That directory, or exactly one directory directly below it, must contain
   `WoW.exe` and the `Data/*.MPQ` files from build 5875. Keep this copy clean;
   each new rig container stages its own disposable client copy from it.
   Override the location with `RIG_CLIENT_DIR`.

   On nautilus this copy was cloned from the sibling client project's
   extracted stock installer; its `WoW.exe` self-reports
   `Version 1.12.1 (5875) (Release) Sep 19 2006` and hashes to SHA-256
   `b4756d38ef207c02ed651f4952bd89a70b4857b73a33413339e1b285b28d2dc7`.
   When the fixture copy is absent and `RIG_CLIENT_DIR` is unset, `rig.py`
   falls back to that sibling path
   (`~/Programming/wow-custom-client/.local-client/WoW-1.12.1`). Staging
   moves non-`Blizzard_*` addons out of the *staged* copy so the baseline is
   the stock client; set `RIG_KEEP_ADDONS=1` for an addon run. Do not commit
   the client to this repo.

4. **Local fixture databases are loaded.** The local MySQL bench needs working
   `realmd`, `characters`, `logs`, and populated world (`mangos`) databases,
   a `TESTUSER` account, and usable fixture characters. Server configuration
   is copied from the known local bench template when present; otherwise it
   is generated from the examples plus `vmangos-rs/.env.test`. On `start`,
   any repo migration files missing from a fixture DB are applied first, so
   the Rust boot census matches the worktree being tested.

   Check without starting daemons:

   ```bash
   python3 vmangos-rs/scripts/client_rig/server.py check
   ```

5. **Build the server binaries whose changes are under test.**

   ```bash
   cargo build --manifest-path vmangos-rs/Cargo.toml -p mangosd -p mangos-auth
   ```

## Golden-path smoke

```bash
python3 vmangos-rs/scripts/client_rig/scenario_golden.py
```

Success prints:

```text
CLIENT-SMOKE-PASS
```

The scenario:

1. Syncs missing fixture migrations, resets only the fixture account's
   `online` flags, and points realm 1 at the ephemeral world endpoint.
2. Starts `realmd` and `mangosd` from `vmangos-rs/target/debug/` by default.
3. Auto-starts `wowvm`, starts or reuses the `wow-rig` container there, and
   stages the client with a Windows XP Wine personality, intro movie off,
   and realm preselected.
4. Launches `WoW.exe -opengl`, captures the login screen, logs in as
   `TESTUSER`, completes the first-login realm picker if it appears, and
   enters the world.
5. Confirms a character became `online=1`, enables `/chatlog`, sends a
   unique `/say` token, then uses `/camp` and confirms the character is
   offline again and the token reached `WoWChatLog.txt`.
6. Collects screenshots, client logs, Wine tail, server logs, binary hashes,
   generated configs, and `result.json` in a fresh timestamped
   `.rig-runs/run-*/` directory.
7. Stops the client container and server stack unless `--keep-rig` or
   `--keep-server` is supplied. The `wowvm` VM itself stays running for the
   next iteration.

Generated server configs under `.rig-runs/` contain the local development DB
password copied from the bench configuration. `.rig-runs/` is gitignored and
must never be committed.

## Adaptive spell smokes (RigPilot)

Screenshot-steering (agent looks, nudges, looks again) does not scale to
closing distance or casting. The RigPilot addon in `addons/RigPilot/`
moves sensing into the client and keeps actuation on real input:

```bash
python3 vmangos-rs/scripts/client_rig/scenario_pilot.py
```

How it works, as measured on build 5875:

- **Arrange by SQL, not by walking.** The scenario places the fixture
  character and its stationary dummy on fixed GM Island arena
  geometry (mage 24 yd, warrior 3.5 yd rays; verified anchor,
  read-back validated), grants the spell under
  test, and puts it on its action slot before login. Rust GM command
  handlers for teleport/spawn do not exist yet (only `help`/`commands`
  and the bot families are wired), and `TESTUSER` is gmlevel 0.
- **Sense in-client.** `/rig sensor <spell>` watches target existence,
  `IsActionInRange` on the arranged action slot (an exact spell-range
  oracle), `CheckInteractDistance` bands, spellcast events, and target
  health/debuffs. It reports through a solid-colour strip
  (black/red/yellow/green/magenta) that the host decodes from a
  1-pixel crop — no model screenshot reads in the loop — plus
  structured `RIG|...` lines in SavedVariables/chat log.
- **Actuate from the host.** Addon-called movement/cast functions are
  blocked or silent no-ops from slash/`OnUpdate` contexts on this
  client (measured: map position unchanged, no spellcast events, and
  the blocked-action popup), while `TargetNearestEnemy` does work
  from addon code. So the host drives Tab, walk keys, and action-bar
  clicks — the same hardware path a player uses — in a closed loop
  over the colour strip: red = walk forward, yellow = stop and cast,
  black = re-acquire, green/magenta = terminal.
- **Assert on events.** Success is the addon's `RESULT|PASS` line
  (spellcast stop, charge debuff, target health drop, or target
  gone after a started cast — the one-shot-kill verdict, backed
  by an interact band or in-range reading), the chat-log
  `RIGRESULT` say line, DB online/offline transitions, and checkpoint
  screenshots for eyes.

Verified 2026-12-07 in `.rig-runs/pilot-20261207-021109`
(`PILOT-SPIKE-PASS`, relog era) and again in
`.rig-runs/pilot-20261207-043556` (`PILOT-SPIKE-PASS`, no-relog
era, JEF-262): the default four-case batch (Fireball,
Frostbolt, Fire Blast, Pyroblast) against a temporary
stationary dummy spawn (an arena-anchored row with movement
disabled, deleted in teardown), in one client session and one
world session with no camp/re-enter. Fireball, Frostbolt,
and Fire Blast `PASS` by target-health-drop; Pyroblast (rank 1
hits 141–187 on the 100-HP dummy) `PASS`es by
`target-gone-after-band` as the ordered-last kill blow. `SPELLCAST_START`
reaches the addon for all three timed casts (instants like
Fire Blast fire no `START` on 5875). No `SPELLCAST_STOP`
is observed for successful timed casts on this client, so
completion is asserted by health/debuff/vanish, not STOP.
Batch wall time: 118 s with the relog reset (044003) vs 96 s
in-session (043556) — the win is robustness (no session
restarts), not speed.

JEF-274 STOP correction: Frostbolt R1 fires a genuine
`SPELLCAST_STOP` on 5875 (run 115029 passed xpwatch vacuously
on a mid-kill STOP with no XP rise — caught only by the
`kill=true` gate), so the addon's generic STOP completion now
passes sensor (damage) mode only; watcher families
(xpwatch/buffwatch/manawatch/deathwatch) never pass on STOP.
Multi-cast kills inside one case use the flag-gated mid-case
release (`recast_release`: Escape + `/rig release` + name
re-target before every reclick — `no_tab` cases never Tab).

Since JEF-271 the arrangement is a fixed GM Island arena
(map 1, verified anchor `game_tele` 412 at
16226.2,16257,13.20,o1.65): mage dummy Timber Wolf (entry
69) at (16224,16256,13.02) with the player 24 yd south;
warrior dummy Stonetusk Boar (entry 113) at
(16224,16268,13.12) with Groktar 3.5 yd south. Both dummies
are unique-name entries with a preflight same-name count of
exactly 1 plus coordinate read-back, and every damage row
asserts target-name+range identity. Proof runs from the
island: `pilot-20261207-094002` (Fireball PASS, yellow at
spawn), `pilot-20261207-094245` (Rend red-with-identity:
gate passed, bands/identity green, wedge unchanged — stays
opt-in), and two consecutive full default batches
`pilot-20261207-094627` + `pilot-20261207-095045` (exit 0,
all flushed).

JEF-260 arrange lessons (all measured, all in `CASES` now;
slots below describe the starter-zone era that motivated
them — current geometry is the fixed GM Island arena above,
which answers each lesson by construction). Dummies are
unique-name entries — mage Timber Wolf (entry 69), warrior
Stonetusk Boar (entry 113) — with no same-name ambiguity,
enforced by a preflight count of exactly 1. Same-name targeting was a coin flip (a
trogg and live-wolf grabs were recorded). Offsets into
unvalidated terrain bury the dummy (a run watched its dummy
recede out of range without ever taking damage) — hence the
coordinate read-back on every arrange. The mage arranges
24 yd out: yellow (`IsActionInRange`) proves distance, not
cast initiation — the old starter-zone 28 yd spot sat ~1-2 yd
outside the initiation envelope for 30-35 yd spells.
ActionButton5 must be clicked near its measured center
(`click_x=196`); the stock `24+38*N` formula lands in its dead
left edge (five silent zero-`START` runs, no tooltip on 60 s
of hover). Same-name ranks are avoided on purpose:
`findActionSlot` resolves by spell name, so a rank-2 case
would oracle rank 1's slot.

JEF-259 root cause (2026-12-06): the missing STOP is not a
server wire gap. `SMSG_SPELL_GO` is emitted exactly once per
timed cast with a 1.12.1-oracle-faithful layout (guid, guid, u32
spell, u16 flags, hit/miss lists, targets — pinned by the
`spell_start_go_wire_layout_matches_1_12_1` test and confirmed
byte-for-byte on the live wire by a temporary hex probe in
`.rig-runs/pilot-20261206-221246`), over the same session and
TCP stream as the `START` the client demonstrably processes.
Build 5875 still never fires a completion `SPELLCAST_STOP` for
these casts: across 15+ batches the count is 0 for every
successful timed cast, the stock cast bar holds full after
`PASS` (`01-fireball-after.png`, `02-frostbolt-after.png` in the
run dirs), and the client blocks recasts ("Another action is in
progress" — hence the old relog reset between cases). The rare
`STOP` lines in old runs carry an empty spell name and land
tens of seconds from any cast (relog/login/channel edges):
state-cleanup artifacts, never completion signals. So
completion stays asserted by target-health-drop/debuff, and the
`jef232-spellcast-events` leg records — but does not assert —
STOP counts.

JEF-262 mechanism (2026-12-07): the wedge is a stuck client
cast bar/flag, and the reset that clears it is `SpellStopCasting`
from addon context. Measured in `.rig-runs/pilot-20261207-033348`
(reset v1, no release): transition 2 wedged 21x with every gate
green — host `Escape` moved neither the stuck bar (still shown
1 s later) nor the target (frame still held), `IsCurrentAction`
read false through the wedge, cooldown 0, mana full. The stock
bar screenshot proves the bar is what sticks (Frostbolt bar
held full minutes after its `PASS`). `/rig release`
(addon-context `SpellStopCasting` + `ClearTarget`, both probed
present on 5875) summons an empty-name `SPELLCAST_STOP` 2 ms
later and the bar hides (`.rig-runs/pilot-20261207-035356`
escape-vs-release shots); the next cast then `START`s. The
in-session reset is therefore: `Escape` (harmless, kept) +
`/rig release` + `/rig resetwatch <next-spell> [target]`
(action-clear via `IsCurrentAction`, `GetSpellCooldown`
remainder, mana ≥ 95%, plus a live-target-in-range gate for
the kill transition) — proven by zero `Another action`
`UI_ERROR`s across 7 in-session transitions (033028, 035039,
035356, 043556) and the generalized per-case segment verifier
(`START` + terminal + zero-blocked per case, with
START-to-START clear latencies). The old camp/re-enter path
survives only behind `--relog-reset` (baseline + fallback)
and for character switches (a fresh session needs char
select). In-session the dummy does NOT regen between cases
(it stays in combat): measured 100→56→16→dead across the
batch, so Fire Blast (3rd) kills the remainder and the kill
blow runs against the respawn — the target-gated resetwait
covers the respawn window (90 s bound, ~17 s observed).
Post-kill extra clicks can log empty `SPELLCAST_FAILED`s
(benign race, recorded-not-asserted like `STOP`).

An opt-in multi-cast case (`--case multi-cast`) casts Fireball,
Frostbolt, then Fireball in one world session with no relog
between spells. It is the regression for the stuck cast state:
in `.rig-runs/pilot-20261206-225928` the first Fireball passes,
then Frostbolt never starts while repeated clicks return
"Another action is in progress" and the stock bar still reads
Fireball. It stays opt-in (its no-reset inter-cast pacing is
the wedge detector); the per-cast segment machinery it built
now also verifies every plain damage case in a shared session. An opt-in Arcane Missiles case (`--case arcane-missiles`)
channels start-to-stop against that dummy and spends mana but
deals no damage (`pilot-20261206-170955`). The server
channel-tick gap is fixed; the remaining live blocker is the
client sending mask-0 SelfCast, so the target never reaches
the server. It stays out of the default gate.
Earlier Warrior runs additionally proved the red→yellow close
loop; Charge itself is marker-only in the spell matrix today,
so it is a poor pilot spell.
Damage-only legs not in the default batch, with reasons. Scorch
R1 (`--case scorch`, opt-in) never initiated a cast in three
runs — but all three predate the B5-coordinate fix and two
targeted live wanderers, so it was never honestly tested. The
JEF-272 disposition run on the corrected `click_x=196`
(`pilot-20261207-103941`) is GREEN: `START` 1, zero blocked
errors, kill by `target-gone-after-band` with LOS evidence —
single run, so it stays opt-in pending a reproduction plus
coordinator disposition for any default move. Hamstring R1
(`--case hamstring`, opt-in, unrun) is the next melee leg after
Rend and shares its 5875 never-clearing action-state wedge
risk (`pilot-20261207-004142`). Self-AoE damage (Frost Nova,
Arcane Explosion) stays out: `IsActionInRange` behavior for
self-centered AoE on this client is unmeasured, so no
walk-in/click policy is proven for it. Same-name higher ranks
(Fireball/Frostbolt R2+) stay out: the sensor would oracle the
rank-1 slot (see above).

Migrating an existing screenshot smoke to this shape: add a `CASES`
entry (key, spell, spell id, action button), arrange
character/spell/target in SQL against the fixed arena
coordinates, and assert on addon events
instead of screenshots. Keep one screenshot per case as evidence.
Wire probes stay as regressions — this runner replaces the
screenshot-steering supplement, not packet-level assertions.
Behaviors with no sensor (heals, loot windows, tooltip
layout, a second client) stay manual/atlas until a
sensor exists.

Editing the addon itself: there is no `luac` on nautilus, so
the pre-commit hook runs the stdlib-only
`check_rig_lua.py` balanced-block gate on staged
`addons/*.lua` instead of a real parse. It catches missing or
extra `end`s, unclosed strings/long brackets, and unbalanced
parens — wrong-arity and nil-global mistakes still need eyes
on the run's client log, which stays the backstop.

## Visual cast-bar gate (JEF-264)

The sensor legs above prove casts land, but not that the stock
cast bar fills or that anything renders. `--case castbar`
(Fireball on the proven mage geometry, opt-in) adds a cheap
visual gate with no screenshot-steering: the walk/click loop
still runs off the addon colour strip, but around the first
click the host captures a fixed in-container burst (6 full-screen
frames, back-to-back — each `import -window root` costs ~1 s, so
no added sleeps are needed) and, post-logout, decodes the
cast-bar fill band locally with the stdlib-only
`castbar_probe.py` (no PIL/numpy/ImageMagick on the host).

The probe reads the amber fill band at x 420-612, y 704-712 on
the fixed 1024x768 display and asserts fill OVER TIME, not a
single frame: the pre-click frame is a negative control (chrome
at most), the last frame must read substantially full, and the
series must not dip. Verified 2026-12-07 in
`.rig-runs/pilot-20261207-053746` (`PILOT-SPIKE-PASS`):
`castbar-fill-over-time fill rose 0.117->0.619 over 6 frames
fractions=[0.117, 0.268, 0.438, 0.619, 0.619, 0.619]` alongside
the sensor `PASS` (`SPELLCAST_START` 1, `STOP` 0 per JEF-259).
The burst PNGs stay in the run dir as evidence.

False-positive/negative behavior on llvmpipe, as measured: the
only static amber in the band is a yellow "!" chrome pair
(~0.08 floor in barless shots), which the rise (+0.30) and
monotone design cancel — a false PASS needs a growing amber
region, i.e. the bar. A missing/unrendered bar reads flat and
fails honestly (attempt-1 pacing bug proved the shape: 3 frames
`[0.117, 0.533, 0.619]` failed only the 4-frame minimum, never
the rise). The 2D bar renders reliably under llvmpipe; the
3D projectile does not have a stable measured signature (the
frames carry diagonal streak artifacts even with no cast in
flight), so projectile presence is evidence-for-eyes only and
stays unasserted — as does any rendering judgment needing a
real GPU, which stays on atlas. The case stays opt-in: it is a
rendering proof, not a protocol gate.

## Non-damage sensors (JEF-261)

Four opt-in sensor families extend the damage legs above. All new
cases run solo (`--case <key>`) and stay out of the default batch.

**Addon commands** (`/rig ...`):

- `buffwatch [expected-texture]` — baselines the player buff
  list. With an expected texture basename, `PASS`es only when
  the gained buffs contain it (JEF-272: a wrong-buff gain is
  watched past, never passed); without one, `PASS`es on any
  addition. No target, no range. Detail names the match
  (`buffwatch|gain|base=...|now=...|expect=...|matched=1`).
- `manawatch` — 8 s regen-slope baseline (strip black), then
  yellow; `PASS`es only when mana beats the extrapolated
  baseline by 150 (gain) AND `SPELLCAST_CHANNEL_START` was
  observed (channel — the 5875 channel signal per JEF-259,
  never timed `START`/`STOP`) AND the channel start shows no
  cast drain vs READY (cost; Evocation costs nothing, so a
  misclick on a damage spell reads low). A `MANA|` line every
  5 s carries the facts for timeouts
  (`manawatch|rise=<n>|channeled=true|costok=true`).
- `xpwatch <spell> [band]` — same strip/range behavior as
  `sensor`, but `PASS`es only on a `UnitXP` rise tied to kill
  credit (JEF-272): a target-clearing kill starts a 15 s grace
  window instead of the target-gone verdict and records the
  credit; a rise with no credit is logged once
  (`XPWATCH|RISE-NOCREDIT`), never passed. Missing `UnitXP`
  fails fast (`xpwatch|no-xp-api`).
- `deathwatch` — no target. Strip black alive, red dead, green
  `PASS` on ghost (`deathwatch|ghost|cpos=<x,y>`). Immediate
  `PASS` when started already a ghost (relog proof). The
  watcher tracks the victim's HP while targeted: `STATE|death`
  rows carry `target`/`thp`/`pullhit`, and a timeout finishes
  with the discriminating facts (`deathwatch|timeout|
  pullhit=<bool>|pdead=<0/1>|victim=<name>`) — no HP drop is a
  miss (aim/coordinate), a drop with no death is
  non-retaliation (mob AI). Missing `UnitIsGhost` fails fast
  (`deathwatch|no-ghost-api`).
- `questlog` — one-shot `QUEST|` dump (count, titles, leader
  boards). No verdict. Unrun: no questgiver stands within safe
  arrange range of the proven ground.
- `release` — addon-context `SpellStopCasting` + `ClearTarget`
  (JEF-262 reset). Emits `RELEASE|stopcasting=|cleartarget=`.
  The stop call summons the empty-name `SPELLCAST_STOP` that
  clears the stuck 5875 cast bar; host `Escape` does not.
  JEF-274: release also forgets the targeting session
  (`hadTarget`/`sawBand`/`sawRange`), so a mid-case
  release-clear cannot mint sensor PASS or xpwatch grace —
  only a post-release kill counts (nil-safe: between-case
  resets release with no active job).
- `resetwatch <spell> [target]` — one-shot readiness gate
  between cases (JEF-262). Strip red = stuck action
  (`IsCurrentAction` on the spell's slot), yellow = cooling
  down or regening (or, with `target`, no live in-range
  target), green = ready. `PASS`es
  (`resetwatch|ready|spell=|slot=|current=|cd=|mana=|target=`)
  when action-clear, cooldown 0, mana ≥ 95%, and — with
  `target` — a live in-range target. No verdict on the cast
  itself; the following case's segment verifier proves that.

**`STATE|sensor` family fields** (all additive; old rows still
parse): player absolutes `hp`, `hpmax`, `mana`, `manamax`;
`xp`, `xpmax` (`?` when the API is missing); player buff texture
bases `buffs` (max 8, comma-joined); target debuff base `debuff`;
player `pdead`, target `dead`/`corpse`, player `pghost`;
`loot` (`GetNumLootItems`, `?` when missing); `cpos`
(`GetCorpseMapPosition` `x,y`, `?` when unknown). `deathwatch`
also emits `STATE|death` (`pdead`, `pghost`, `cpos`) every
second. New events recorded: `PLAYER_DEAD`, `PLAYER_ALIVE`,
`PLAYER_UNGHOST`, `QUEST_LOG_UPDATE`, `LOOT_OPENED`,
`LOOT_CLOSED`, `UNIT_AURA` (buffwatch only — it fires
constantly and `SavedVariables` caps at 300 lines).

**Family dispositions** (all evidence under `.rig-runs/`):

- Aura (`--case frost-armor`, Frost Armor R1 168 self-buff,
  button 1 at the proven x=62): migration GREEN, opt-in — the
  first run passed vacuously (0.09 s, empty-vs-empty; cause
  unexplained, guarded so it cannot recur: gains to/from empty
  never pass, and the host requires a non-empty `now=`), then
  two honest reds (a previous click had genuinely applied the
  aura across sessions, baselined `Spell_Frost_FrostArmor02`;
  then a harness bug — the offline aura purge never ran for
  `kind=buff` — fixed). JEF-272 hardened the gate (expected
  texture `Spell_Frost_FrostArmor02`, host requires
  `matched=1`) and the confirm run is GREEN, exit 0:
  `pilot-20261207-103705`; JEF-274 re-confirmed GREEN
  (`pilot-20261207-111854`, second consecutive green —
  default candidacy proposed, NOT flipped). Evidence:
  `pilot-20261207-022710`, `-023227`, `-023549`, `-103705`,
  `-111854`.
- Mana (`--case evocation`, Evocation R1 12051, pool drained to
  100): GREEN in `pilot-20261207-024009` (`rise=365`,
  `channeled=true`, flushed `PASS`). Note the Evocation
  cooldown: a rerun ~17 min later failed with `Spell is not
  ready yet` (`pilot-20261207-024258`) — space repeats past the
  cooldown. Ally-heal legs (Druid 5187) stay wire-only: they
  need a second simultaneous client (JEF-263).
- XP (`--case xp-kill`): GREEN since JEF-274 (was RED — the
  one-cast kill blocked three ways, all superseded). The case
  now multi-casts native Frostbolt R1 at de-level 5 with a
  flag-gated mid-case release; JEF-274 evidence is
  `pilot-20261207-115422` (`PASS xpwatch|xp-rise|base=395|
  kill=true`, exit 0). Historical blockers, kept for the
  record: stuck-bar wedge (`pilot-20261207-024717`);
  `health_percent` ignored at spawn (dead-or-zero check only,
  `-025216`); de-level talent-strip (`slot=nil` for 11366 at
  login while trainer spells survive, save diff deletes the
  row — `-025643`, reconfirmed `-114128`); vacuous mid-kill
  STOP PASS (`-115029`, fixed by sensor-only STOP completion).
  Quest accept/progress and loot windows stay manual: no
  questgiver within 80 yd of the proven ground, and no
  deterministic host path opens a corpse loot window.
- Corpse/ghost (`--case death`): RED (JEF-274, at retry bound).
  `deathwatch` streams correctly (JEF-272 victim-HP tracking
  distinguishes miss from non-retaliation), but retaliation
  never engages for the arena dummy: 24-yd pull lands
  (`START` 1, thp 61, `pilot-20261207-112428`) and melee pull
  lands (`START` 1, thp 65, `pilot-20261207-113208`), both
  with zero swings in 90 s and frozen wolf HP. Live map-0
  spawns (incl. movement_type-0) DO retaliate in the scripted
  death probe, so the gap is the arena-dummy setup — needs
  engine-side tracing (P-JEF-6 candidate). Corpse reclaim past
  the 30 s delay stays in the scripted death probe.
- Trainer (`--case trainer-learn`): GREEN since JEF-274
  (new family). Spawned Stormwind mage trainer (entry 198) on
  the arena; DB-grade verdict (taught row + exact tuition).
  Interact path is the 3D-model right-click — portrait
  right-click never greets on 5875 (tooltip only). Evidence:
  `pilot-20261207-122835`, `-123539` (exploratory `-120842`,
  `-121142`, `-121632`, `-122003`).

## Two-client smoke (JEF-263)

```bash
python3 vmangos-rs/scripts/client_rig/scenario_two_client.py
```

One `wow-rig` container hosts TWO stock 1.12.1 clients on TWO Xvfb
heads in that container: `/rig/client` on `:99` (A) and `/rig/client2`
on `:100` (B). Success prints `TWOCLIENT-SMOKE-PASS`; evidence lands in
one run dir (`.rig-runs/two-client-*/`) with per-client screenshots
(`a-*` / `b-*`), per-client Logs (`client-a-logs/` / `client-b-logs/`),
wine tails, server logs, and `result.json`.

The scenario: A=`TESTUSER`/`Groktar`, B=`TESTUSER2`/`Probesecond` (the
second account + character row are created idempotently via offline SQL
before server start; the SRP verifier follows
`mangos-protocol/src/srp.rs`). Both log in, both enter the world
(rendezvous = both `online=1` in one DB read), A `/say`s, B `/say`s, A
whispers B, B whispers A, then both `/camp`. The whisper legs only pass
with two live clients in one world: each token must land in the
RECEIVING client's `WoWChatLog.txt`, and both accounts must read
`online=1` simultaneously and offline afterwards.

Why two heads (measured, not stylistic): with two Wine windows on one
head, `xdotool windowactivate` cannot reliably move focus (XGetInputFocus
misreports under this Xvfb, so B's keystrokes landed in A's window and B
never left the login screen) and `import -window` fails on the first
window (229-byte 1-bit capture). One head per client gives each an
independent focusable root window. B's `Data` tree is a symlink to the
golden source (the client only reads MPQs); WTF/Logs/WDB stay private
per client. Logins are serialized (A fully through the realm picker
before B boots): a second client's wine/llvmpipe startup pegs the VM's
CPUs, and keystrokes landing in that window get misdelivered (observed
while driving run `two-client-20261207-050727` — password typed into
the account field; that run's step record still shows both logins
submitted, so the durable pre-auth-failure evidence is the
`two-client-20261207-051635` / `-052207` pair, both `login-a-submit`
False with A never past the login screen).

Resource budget on `wowvm` (6 GiB profile, all measured 2026-12-07):

- Idle VM: ~5.5 GiB available. One in-world client: WoW.exe RSS ~650 MB
  (login screen ~500 MB). Two login-screen clients: ~503 + ~503 MB RSS,
  4.1 GiB still available, zero OOM.
- The old 2 GiB default profile OOM-killed `WoW.exe` at startup — two
  llvmpipe clients are out of the question there; the rig refuses it by
  design (see the `wowvm` prerequisite at the top).
- Disk: one staged copy is ~5.4 GB; the second copy reuses `Data` via
  symlink, so it adds only tens of MB. VM disk headroom was 12 GB free
  at measurement time.

Teardown and under-pressure behavior: on every exit path the script kills
both clients, removes the container, and stops the server stack (flags
`--keep-rig` / `--keep-server` preserve for follow-up, mirroring the
golden path); the `wowvm` VM itself stays running. The VM has no swap,
so under memory pressure the kernel OOM-killer picks the biggest RSS —
a `WoW.exe` — first: the symptom is one client's window dying
(`client_alive_count` drops, per-head `import` goes blank) while the
other continues. A run that loses a client fails at the next DB/sync
assertion with the surviving client's evidence intact, never a pass.
If OOM recurs, do not retry into it: record the cgroup/RSS numbers and
fall back to single-client legs or atlas.

Status: design + implementation landed; two-client coexistence and
per-head capture proven with numbers, A driven login→world in a shared
run on the one-head design (`two-client-20261207-045720`,
`enter-world-a` True) — not yet repeated on two-head (`-050727` reached
only the A world screenshot with `online=[]`, `-051635` / `-052207`
lost A at login submit) — full synchronized green pending
(login-serialization fix in place, awaiting one confirmation run).

## Smoke inventory — final disposition (JEF-265)

Re-walked 2026-12-07 over every script in `vmangos-rs/scripts/`,
the testing-rules smoke section, all deferred atlas items, and the
harnesses the first inventory missed (`login_train_audit.py`,
`update_burst_validator.py`, `character_state_dump.py`). No silent
omissions: every item below carries exactly one disposition —
(a) migrated to RigPilot (case + passing run dir), (b) stays
wire-level (packet/DB assertions are the right layer), or
(c) stays manual/atlas (no sensor exists, reason recorded).

Tracking notes, not code: **JEF-256 is still OPEN** — the
game-testing→main PR is the parent's step; do not mark it done.
`scenario_two_client.py` stays **untracked**: the two-head design is
unproven (both confirm runs died pre-auth), so it must not land as
if it were a passing gate; this README section is its honest
record. (The section itself landed in `0bbd4e9c`; the runner did
not.)

### (a) Migrated to RigPilot

Default gate first — this batch runs green with in-session reset,
no relog (`PILOT-SPIKE-PASS`):

| Case | Verdict | Evidence run |
|---|---|---|
| `fireball` (Fireball 133) | Default PASS, health-drop | `pilot-20261207-021109`, `pilot-20261207-043556` |
| `frostbolt` (Frostbolt 116) | Default PASS, health-drop | same two batches |
| `fire-blast` (Fire Blast 2136, instant) | Default PASS, health-drop, START-exempt | same two batches |
| `pyroblast` (Pyroblast 11366, kill blow, `no_tab`) | Default PASS, target-gone-after-band | same two batches |

Opt-in cases — sensor exists, each with its terminal state:

| Case | Verdict | Evidence run |
|---|---|---|
| `multi-cast` (Fireball/Frostbolt/Fireball, no reset) | Opt-in wedge regression; JEF-259 STOP documented, never asserted | `pilot-20261206-225928` |
| `arcane-missiles` (5143) | Opt-in; engine channel-tick fix LANDED, live blocker is client mask-0 SelfCast (JEF-258) | `pilot-20261206-170955` |
| `rend` (6546, warrior) | Opt-in RED — 5875 never-clearing action wedge with full identity (JEF-257) | `pilot-20261207-004142`, `pilot-20261206-235401`, `pilot-20261207-001718`, island-era `pilot-20261207-094245` |
| `scorch` (2948) | Opt-in GREEN — single honest run on the corrected `click_x=196` (JEF-272): `START` 1, zero blocked errors, kill by `target-gone-after-band`, LOS evidence `target=Timber Wolf with arange/band`; stays opt-in pending a reproduction run + coordinator disposition for any default move | `pilot-20261207-103941` (prior RED x3 on the dead-B5 coordinate: pair + solo + solo+LOS-adjust, JEF-260) |
| `hamstring` (1715, warrior) | Opt-in UNRUN — shares Rend's wedge risk | wedge risk per `pilot-20261207-004142` |
| `frost-armor` (168, buffwatch) | Opt-in GREEN — hardened texture gate (JEF-272): `RESULT\|PASS\|buffwatch\|gain\|...\|now=Spell_Frost_FrostArmor02\|...\|matched=1`, exit 0; re-confirmed JEF-274 (second consecutive green, default candidacy proposed, NOT flipped) | `pilot-20261207-103705`, `pilot-20261207-111854` (prior REDs: `pilot-20261207-022710` vacuous, `-023227`, `-023549` honest) |
| `evocation` (12051, manawatch) | Opt-in GREEN (`rise=365`, channeled — case PASS; run exit 1 on the pre-fix jef232 START gate, channels now exempt in-tree) | `pilot-20261207-024009` |
| `xp-kill` (xpwatch) | Opt-in GREEN (JEF-274) — redesigned off the dead one-shot: native Frostbolt R1 multi-cast at de-level 5 with flag-gated mid-case release (`recast_release`: Escape + `/rig release` + name re-target before every reclick) and an addon targeting-session forget on release (no false kill credit); `PASS xpwatch\|xp-rise\|base=395\|kill=true` with genuine grace-after-kill, exit 0. The defects it replaces: 114128 reconfirmed `slot=nil` (the level-20 talent spell 11366 leaves the book at de-level login while trainer spells survive; save diff deletes the row), and 115029 passed vacuously on a mid-kill STOP (generic STOP completion is now sensor-mode-only). Stays opt-in pending coordinator disposition for any default move | `pilot-20261207-115422` (prior REDs: `pilot-20261207-024717`, `-025216`, `-025643`, `pilot-20261207-114128`, vacuous `pilot-20261207-115029`) |
| `death` (deathwatch) | Opt-in RED (JEF-274, at retry bound) — retaliation never engages for the arena dummy: 24-yd pull lands (`START` 1, thp 61) but the stationary movement_type-0 dummy never closes 24 yd in 90 s (`pilot-20261207-112428`); melee arrange (2.5 yd, explicit pull-spell grant) also lands (`START` 1, thp 65) with zero swings in 90 s (`pilot-20261207-113208`); wolf HP frozen in both. Live map-0 spawns (incl. movement_type-0) DO retaliate in the scripted death probe, so the gap is the arena-dummy setup, not the whole combat engine — needs engine-side tracing (P-JEF-6 candidate). Side findings: the melee spot renders as void-fall client-side (server ground 12.8 exists per map oracle), and the 10-HP portrait bar pixel-reads full at case start (the fixture has no health read-back gate) | `pilot-20261207-030312`, `-030817`, `-031311`, `pilot-20261207-112428`, `-113208` |
| `trainer-learn` (1459, DB verdict) | Opt-in GREEN (JEF-274, 2 consecutive greens) — spawned Stormwind mage trainer (entry 198) on the arena; name-target + 3D-model right-click (portrait right-click never greets on 5875) + measured gossip option (165,255) + first trainer row + Train + spellbook; verdict is DB-grade (`new=['1459'] want=1459`, `spent=10 want=10`) with the client learned-line and spellbook shots. Arrange deletes the taught row pre-start so every run re-learns deterministically. Stays opt-in pending coordinator disposition | `pilot-20261207-122835`, `pilot-20261207-123539` (exploratory: `pilot-20261207-120842`, `-121142`, `-121632`, `-122003`) |
| `castbar` (Fireball visual) | Opt-in GREEN — bar fill 0.117→0.619 over 6 frames (JEF-264) | `pilot-20261207-053746` |
| `equip-stat` (Blood Ring +5 STA, gearwatch) | Opt-in RED (JEF-275, at retry bound) — sensor proven (bagscan grounds Lua (0,9) = server slot 31; gearprobe reads both APIs callable), but host-typed `/script` equip sends nothing observable: no Lua-error dialog (scriptErrors on), no `UI_ERROR`, no DB move, no link/hpmax change. Either the typed special characters or the client's real bag byte never reach the server path the hand-crafted loopback probe exercises — needs a packet-capture follow-up, not another blind run | `pilot-20261207-125048`, `pilot-20261207-125915` |

Superseded driver: `vmangos-rs/scripts/orb_client_drive.py` (lost
OrbStack VM) — its drive verbs live on in `rig.py` (`click`,
`type`, `key`, `hold`, `shot`, `login`, `status`), so nothing it
did is uncovered.

### (b) Stays wire-level

Packet/DB assertions are the right layer for these — a graphical
client adds no signal, only flake:

- `scenario_golden.py` — the automated nautilus baseline itself:
  asserts are client liveness, screenshot production,
  `characters.online` transitions, and the `/say` token in
  `WoWChatLog.txt` (`CLIENT-SMOKE-PASS`, `run-20261206-104222`).
  Screenshots stay evidence-only. No sensor migration needed.
- `login_train_audit.py` — ordered login-train milestones
  (verify-world, account-data MD5, friend/ignore, MOTD, rest,
  bindpoint) against the C++ oracle sequence; per-packet
  assertions by construction.
- `update_burst_validator.py` — strict parse of the world-login
  `UpdateData` burst (mask widths, trailing bytes, DBC display
  fields); the real-client-facing counterpart to the
  opcode tally, still asserted as bytes.
- `character_state_dump.py` — Phase 6 differential save oracle:
  two dumps around login/logout diff cleanly; DB-diff is the
  assertion layer (backs the ghost-save legs).
- Scripted wire probes — `death_wire_probe.py` (death loop incl.
  corpse reclaim past the 30 s delay, spirit-healer and
  ghost-logout paths), `starter_quest_wire_probe.py` (Coldridge
  loop incl. the save-diff mail-grant regression), plus
  `default_gossip`, `default_spell_cast`, `go_quest`, `gossip`,
  and `projectile_spell_wire_probe` (Fireball flight): all
  packet/DB asserted, no pixel content.
- Spell differential harnesses — `spell_campaign.py` (matrix
  campaign), `spell_dot_depth.py`, `spell_form_boost_diff.py`,
  `spell_modifier_isolation*.py`, `spell_passive_diff*.py`,
  `spell_rank_residuals.py`, `spell_reincarnation_diff.py`:
  with/without talent deltas measured on the wire.
- `phase3_scripted_login.py` / `phase4_scripted_world.py` —
  scripted bench e2e (char-enum oracle compare, negative-login
  kick, heartbeat-accepted movement, logout-complete flags).
- `two_client_smoke.py` — session/socket visibility + movement
  relay over real sockets (the in-process map test's
  counterpart, plus AuthCrypt both directions). The
  real-client group/relay UX is the separate (c) item below.
- Frameworks and shims — `logon_client.py` (stdlib SRP6),
  `scripted_driver.py` (protocol movement/combat driver),
  `world_client.py` (Rust-realmd → C++-mangosd shadow run).
- Data generators — every `*_oracle_gen.py` / `*_table_gen.py`
  (char-enum, character-load, DBC, detour, gridmap, opcode,
  spell-math, spell-matrix, spline, update-fields, vmap,
  class-spells, commands, talents): test the generator, not
  the output, per test hygiene. Not smokes.

### (c) Stays manual/atlas

No sensor exists; each reason reuses the slice verdict that
proved it:

- Two-client group play + whisper UX (JEF-263 RED): one-head
  focus unfixable under this Xvfb (measured), two-head design
  unproven pre-auth. Scripted relay stays covered by
  `two_client_smoke.py` above; anything needing two eyes stays
  here. Design files stay uncommitted per above.
- Bot-AI 5-man Deadmines (tank survival, healer mana, caster
  range discipline, formation stacking/jitter, clean pulls):
  judgment with no sensor; stays on atlas per testing rules.
- Movement feel, frame-rate/timing, and rendering judgment
  llvmpipe cannot answer: atlas by definition (rig renders
  via llvmpipe; never a frame-rate test).
- Real-GPU rendering + 3D projectile presence (JEF-264):
  deliberately unasserted — burst frames are evidence-for-eyes
  only; no stable llvmpipe signature exists.
- WNL greeted-addon features (achievements, dual-spec): stock
  silence is covered by the nautilus default (no addons
  staged); greeted behavior needs the addon provisioned in
  the client under test plus human judgment — atlas.
- Rend landing as melee proof (JEF-257): the opt-in case above
  documents the wedge; a green melee kill needs atlas eyes.
- Aura confirm, XP one-shot (JEF-261 REDs, both GREEN since
  JEF-274): the opt-in cases above carry them now; default
  moves are the coordinator's disposition.
- Death-by-aggro (JEF-261 RED, JEF-274 RED at retry bound):
  sensor proven, arena-dummy retaliation absent — ghost legs
  are covered at the wire level by `death_wire_probe.py`;
  anything needing a watched aggro/kill stays manual.
- Vendor buy-sell-repair (JEF-274 manual-atlas): server
  implements list/buy/sell/repair opcodes (dispatched,
  `vendor.rs`), but no vendor stands on the arena (only the
  Spirit Healer in range) and the multi-window choreography
  (merchant + bag + character sheet, repair-mode clicks) has
  no measured click path — the portrait-interact lesson
  (portrait never greets; 3D only) was learned on the trainer
  after this disposition. Nearest friendly vendors are inn
  rows (e.g. entry 2352, vendor 100) spawnable like the
  trainer when the choreography is measured.
- Quest accept-kill-loot-turn-in (JEF-274 manual-atlas): server
  accept/kill/turn-in paths are proven by the Coldridge wire
  probes, but the arena has no quest content (custom
  `quest_template` + relation rows would be needed), the
  gossip-chain choreography is unmeasured, and the loot step
  has no deterministic corpse-click path (measured across
  JEF-261/274). Kill-only objectives would skip loot but were
  not built in this slice.
- Gameobject use (JEF-274 manual-atlas): the arena's only
  interactables are chairs and one mailbox; no lootable chest
  stands in range, and `/target`-by-name for gameobjects is
  unverified on 5875 (the portrait-interact pattern needs a
  unit target frame).
- Teleport / area-trigger ACK (JEF-274 manual-atlas): no
  trigger or teleport exists near the arena (nearest
  `areatrigger_template` rows are 300+ yd away over unmapped
  terrain); walking there is not deterministic. Graveyard
  teleport legs ride the death case when it goes green.
- AM live damage (JEF-258): engine fix landed; the remaining
  mask-0 SelfCast block is client behavior, provable only by
  watching a real client — atlas if ever re-driven.

Out of smoke scope (noted so the walk is complete):
top-level `scripts/generate_*` (talent builds, achievement
catalogue) are data-gen covered by ruff/pytest, and
`scripts/*.sh` are ops — neither asserts client behavior.

## Interactive driving

For a bug that needs exploratory checks rather than the fixed scenario:

```bash
python3 vmangos-rs/scripts/client_rig/server.py start
python3 vmangos-rs/scripts/client_rig/rig.py up            # add --pilot for RigPilot
python3 vmangos-rs/scripts/client_rig/rig.py launch
python3 vmangos-rs/scripts/client_rig/rig.py shot 01-login
python3 vmangos-rs/scripts/client_rig/rig.py login
python3 vmangos-rs/scripts/client_rig/rig.py status
```

Other drive verbs intentionally mirror `orb_client_drive.py`:

```text
click <x> <y>       rclick <x> <y>
type <text>         key <keysym...>
hold <key> <secs>   kill-client
exec <cmd...>       down
```

Always inspect the newest screenshot before and after a meaningful interaction;
coordinates are for the fixed 1024×768 rig display. Stop the stack when done:

```bash
python3 vmangos-rs/scripts/client_rig/rig.py down
python3 vmangos-rs/scripts/client_rig/server.py stop
```

## Important implementation notes

- The database fixture reset resolves `host.docker.internal` inside Docker
  to its IP literal before updating `realmlist`. Rust `realmd` rejects a
  hostname realm address when it parses the realm endpoint.
- Configs generated from old bench templates also normalize Docker host
  aliases in `*.Database.Info` to loopback, because these server daemons and
  the MySQL client run natively on macOS.
- The client runs windowed at 1024×768 through Wine's OpenGL path and Mesa
  llvmpipe. This is sufficient for protocol-visible behavior, UI/addon checks,
  client crashes, and gross rendering failures. It is not a frame-rate or
  frame-timing test.
- All rig Docker commands pin their context explicitly. A bare `docker ...`
  in an agent shell still talks to whichever context is active (usually the
  default Colima VM), which is the wrong VM for this rig.
- Verified end to end on nautilus on 2026-12-06:
  `.rig-runs/run-20261206-101412/` records `CLIENT-SMOKE-PASS` with login,
  realm/character select, in-world, `/say`, and post-logout screenshots,
  `Groktar` observed `online=1` then offline again, and token
  `RIGSMOKE-da67c9c1` found in `client-logs/WoWChatLog.txt`.
- Atlas remains the right target when a change needs a normal desktop/GPU
  client session or human judgment about movement feel and rendering quality.
