# Bot AI rules

The bot stack is the unique thing about this project, and most of the gotchas below come from specific bugs that shipped and had to be reverted. The running implementation is Rust: behavior definitions and islands in `vmangos-rs/crates/mangos-bots/`, host integration and dispatch in `vmangos-rs/crates/mangosd/src/world_actor.rs`. The C++ original in `vmangos/src/game/PlayerBots/` is the deprecated oracle — read it to learn intended behavior, change only the Rust. The full architecture (written against the C++, semantics carried over) lives in [docs/ARCHITECTURE.md](../../docs/ARCHITECTURE.md); this file is the rules digest.

## Behavior layer architecture

Bot AI uses three layers: **situation context → scored behaviors → execute with fallthrough**. The per-class if/else chains that preceded this design are gone — do not bring them back in any language.

The runner:

1. A situation snapshot is filled once per tick (HP, mana, threat, target, party state, formation slot, flee target) — `context.rs` in `mangos-bots`.
2. Each behavior's score returns 0–100 urgency, multiplied by the role weight from `role_config.rs`.
3. The runner sorts by score and tries each in descending order until one's execute succeeds.
4. Execute fails (spell on cooldown, out of range, etc.) → the runner falls through to the next scorer.

### Adding behaviors

- Shared behaviors go in `behaviors_shared.rs`; class-specific ones in `behaviors_class.rs`. Register with a sensible role weight.
- **Scoring must check preconditions, not just execution.** A behavior that scores >0 but always fails to execute dominates the sort order and starves lower-scoring behaviors. This is the single most common bug in this system.
- Execute reports success only when it actually issued the action.

### Pre-steps (free actions before scoring)

Some actions are "free" — they happen before behavior scoring, every tick:

- Pet attack command (warlock imp Phase Shift strip, hunter pet)
- Dispel check
- Hunter Auto Shot autorepeat maintenance
- Caster ranged positioning (25yd chase for ranged DPS / healer roles)

If you find yourself wanting to score a "free action" as a behavior, it's probably a pre-step instead.

## Absolute deadlines, never countdowns (critical)

Anything deferred in the bot social/chat system must be scheduled against an **absolute deadline** (epoch seconds / instant), never a remaining-ms countdown. The chat update tick runs every 60s; a countdown collapses every queued line of a conversation chain into one burst on the next tick. This bug shipped once (`chain/debate messages all firing at once`) — do not reintroduce it in the port.

Applies to: general-chat threading (topic pools, chains, debates, keyword hooks), trade-chat service whisper-after-delay, and any new deferred message in the chat system (`chat.rs`, `chat_pools.rs`).

## Spell-kit abstraction

`spell_kit.rs` is the only way new behaviors should reference class-specific spells. It maps generic capabilities (interrupt, filler, taunt, dispel, …) to per-class spells. Direct per-class spell references from a shared behavior re-introduce the coupling the layer exists to remove. When you add a capability, wire it for every class that has one — behaviors must not know which class they are running on.

## Movement and formation

Formation (`breadcrumb.rs`, `formation.rs`) places bots in role-ordered slots on the leader's breadcrumb trail (ring buffer, arc-length interpolation), replacing random-angle follow.

- One-shot pathfinding moves are for slot-based formation, kite destinations, and behind-target positioning. Continuous chase is for combat positioning (25yd ranged/healer, ~1yd melee/tank). The chase angle parameter is a pathfinding hint, not a positional constraint — for a precise spot (e.g. behind a target), compute a coordinate and move to it.
- **Formation must not fire during combat.** Formation data is consumed only when the bot has no current target; in combat, chase distances apply. Known regression source: bots pulled to their trail slot mid-fight stack on mobs.
- Lateral offsets need two safety checks: navmesh walkability from trail center to the candidate (collapse to center if the walk result drifts >3yd) **and** a hostile scan within 12yd of the candidate (collapse if hostiles found). Walkability is not safety.
- Clear the breadcrumb trail on teleport (>100yd jump), or bots try to walk back through the gap.

## Role and tank detection

One canonical tank-detection path, in priority order:

1. Explicit `.partyrole` assignment
2. Bot AI tank role (for bots)
3. Heuristics: Bear Form or shield equipped

**Critical**: a human player with an explicit non-tank role skips the heuristics entirely — otherwise a paladin DPS with a shield gets misidentified as tank. Preserve this gate in any new detection path. A role change must trigger a behavior-set rebuild, or the bot keeps stale role weights.

## Class- and role-specific rules

### Healers
- Follow at 12–18yd during combat (not 3–6yd).
- Positioning/filler behaviors fall back to the **tank's target** when the healer has no victim.

### Casters
- Suppress melee auto-attack every tick, or casters walk into melee between spells.
- Never clear the victim/attacking state before the situation snapshot is taken — the context will read a stale state.

### Rogues (stealth opener)
- Attack-start must not break stealth: skip the auto-attack flag while stealthed.
- The opener moves to a computed point behind the target and verifies behind-target before opening. Follow logic is skipped while stealthed with a target set.

### Priests (PW:S rules)
- **Never** cast Power Word: Shield on warrior tanks above 15% HP — the shield's threat modifier starves the warrior of threat and rage.
- The emergency exception must agree in all shield-target paths (pre-pull, in-combat critical threshold, target selection).

### Warlocks
- Pet grimoire spells are taught with auto-cast enabled; pet summoning runs out-of-combat so tank presence is known (Voidwalker excluded when a tank is present).
- Only one curse per warlock per target; the curse behavior scores 0 if any curse is already up. Priority: Tongues > Elements > Shadow > Agony. Curse of Recklessness is banned (buffs the mob); Fear is banned in dungeons.

### Hunters
- Pet attack is a pre-step; the warlock imp's Phase Shift aura is stripped and its auto-cast disabled before the pet is sent in.

## Talent and spell population

Bot specs come from the 26 PvE talent builds (9 classes × 2–3 specs) — generated data, not hand-edited tables. On spawn: pick a build matching the bot's role, apply its ordered talent points, learn trainer spells for the bot's level, then populate spell data. Regenerate build tables with `scripts/generate_talent_builds.py` (and the Rust-side generator in `vmangos-rs/scripts/`) instead of editing generated arrays. The old DB premade-spell templates are gear-only.

## Player vs bot identification

`account ID < 100` = human, `>= 100` = bot. Specific bot accounts:

- 97 — CrowdBot
- 98 — GuildBot
- 99 — AHBot simulated sellers
- 100+ — PartyBot, DynamicBot

Allocate a fresh account ID for a new bot category and document it in [docs/ARCHITECTURE.md](../../docs/ARCHITECTURE.md). Don't reuse IDs.

## Debugging

`.partybot debug` toggles per-tick behavior logging for the selected bot (non-zero scores + winning behavior). Use it before assuming a behavior is broken — often the answer is "another behavior scored higher."

## Anti-patterns (these have shipped and been reverted)

- Per-class branching inside shared behaviors. Use the spell kit.
- Continuous follow for formation positioning. Move to a calculated slot.
- Countdown timers for deferred chat. Use absolute deadlines.
- Scoring a free action as a behavior instead of a pre-step.
- Casting PW:S on the warrior tank above 15% HP.
- Hand-editing generated talent-build tables.
- Patching the C++ PlayerBots tree. It is the frozen oracle; the fix belongs in Rust.
