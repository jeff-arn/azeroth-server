/-
Execute-time per-arm dead gates — Lean 4 model (parity slice
JEF-564).

Pins: each predicate is pinned in its doc comment to the Rust
arm (`vmangos-rs/crates/mangos-map/src/spells/effects.rs`) and
to the C++ parity oracle (VMaNGOS is Tier 1 truth; see
`docs/spec-mapping.md`, combat U1 execute-time pins). This file
models the RUST arms branch-for-branch: one gate predicate per
gated effect arm over caller-side liveness facts. The effect
value still computes above every gate (C++ `Spell.cpp:5419`
`HandleEffects`); only the arm body is gated. Where Rust and
C++ diverge, the divergence stays a named exception recorded at
the exact definition it touches; nothing is smoothed toward
either side.

JEF-478 extension point: victim SELECTION (group-fill
liveness, `FillRaidOrPartyTargets`, `Spell.cpp:8215-8252`)
extends this file with fill predicates over the same liveness
vocabulary (`victimAlive`, `casterAlive`, target-attribute
bits) once the 478 fill lands. These execute gates are that
fill's backstop: fill may list a dead member, and the arm still
skips it.

Theorems over these predicates live in
`AzerothSpec.ExecuteGateTheorems`. The DRT golden traces that
pin the composed arms live in `lean/goldens/threat.jsonl`
(`flat_effect` dead-arm steps + `exec_gate` deny steps).
-/

namespace AzerothSpec.ExecuteGate

/-- SCHOOL_DAMAGE arm gate (Rust `effects.rs` `SCHOOL_DAMAGE`
arm; C++ `EffectSchoolDMG`, SpellEffects.cpp:295-302): the arm
runs only on a living victim. The effect value still computes
above the gate (C++ `Spell.cpp:5419`); the damage pipeline
(`school_damage`, combat flags, damage-taken record, rage,
kill/threat) does not run for corpses. -/
def schoolDamageGate (victimAlive : Bool) : Bool :=
  victimAlive

/-- HEAL arm gate (Rust `effects.rs` `HEAL` arm; C++
`EffectHeal`, SpellEffects.cpp:1746-1768): the arm runs only on
a living victim. The gate sits above the bonus pipeline like
the oracle's, so no spellmod charges drop and no heal log,
threat assist, or procs fire for corpses. -/
def healGate (victimAlive : Bool) : Bool :=
  victimAlive

/-- ENERGIZE arm gate (Rust `effects.rs` `ENERGIZE` arm; C++
`EffectEnergize`, SpellEffects.cpp:1954-1980): the arm runs
only on a living victim. Misc-range, value, and max-power
checks below the gate are unchanged. -/
def energizeGate (victimAlive : Bool) : Bool :=
  victimAlive

/-- THREAT arm gate (Rust `effects.rs` `THREAT` arm; C++
`EffectThreat`, SpellEffects.cpp:3401-3412): flat threat lands
only on a creature victim that is alive, from a caster unit
that is alive. The `victimIsCreature` conjunct is the Rust
arm's `victim.is_creature()` (the C++ `CanHaveThreatList`
projection, unchanged by this slice). A dead caster runs no
arm body at all — in particular no threat-state
`ensure_ai` side effect. -/
def threatGate (victimIsCreature victimAlive casterAlive : Bool) : Bool :=
  victimIsCreature && victimAlive && casterAlive

end AzerothSpec.ExecuteGate
