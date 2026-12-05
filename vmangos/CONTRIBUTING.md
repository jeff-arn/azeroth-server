# Contributing / reporting (legacy tree)

This directory is the deprecated C++ server. Do not land changes here — the Rust server in [`../vmangos-rs/`](../vmangos-rs/) is production, and project rules live in [`../AGENTS.md`](../AGENTS.md) plus [`../.agents/rules/`](../.agents/rules/). Work is tracked in Linear, not in an upstream bug tracker.

## Verifying vanilla behavior

When a mechanic looks wrong, confirm the intended 1.12.1 behavior from primary sources before changing anything (full list in [`../.agents/rules/wow-domain.md`](../.agents/rules/wow-domain.md)):

* Official patch notes and blue posts (BlueTracker, Wayback Machine snapshots of the official site)
* Client data files (`Spell.dbc`, `Talent.dbc`, …) — authoritative when present
* wowhead-classic, the vanilla wiki archive, period gameplay footage
* Wayback Machine captures of Thottbot / Allakhazam for obscure quests and items

Private-server forum posts are not a reliable source: they mix eras freely and presuppose whatever that server implemented.

## Reporting a bug

File it in Linear with: current behavior, expected behavior, and the primary source that shows the expected behavior. Account/character issues unrelated to server development go through an in-game GM ticket instead.
