/-
Oracle JSONL emitter (slice 5 wiring + slice CD4 traces).

`lake exe oracle [gen]` prints the T1 XP golden vectors — one JSON
object per line — to stdout. The Rust differential shim
(`vmangos-rs/crates/mangos-map/tests/xp_lean_oracle.rs`) drives this
executable over pipes and diffs its lines against `xp.rs`; the
checked-in copy lives at `lean/goldens/xp.jsonl`.

`lake exe oracle trace` prints the CD golden-trace steps (one JSON
object per line) for the Rust trace DRT
(`vmangos-rs/crates/mangos-map/src/cooldown_trace_tests.rs`); the
checked-in copy lives at `lean/goldens/cd.jsonl`.

`lake exe oracle timer-trace` prints the timer golden-trace steps
(one JSON object per line) for the Rust timer trace DRT
(`vmangos-rs/crates/mangos-map/src/timer_trace_tests.rs`); the
checked-in copy lives at `lean/goldens/tmr.jsonl`.

`lake exe oracle combat` prints the combat golden vectors (one JSON
object per line) for the Rust combat DRT
(`vmangos-rs/crates/mangos-map/src/combat_oracle_tests.rs`); the
checked-in copy lives at `lean/goldens/combat.jsonl`.

`lake exe oracle aura-stack` prints the aura stacking golden-trace
steps (one JSON object per line) for the Rust aura stacking DRT
(`vmangos-rs/crates/mangos-map/src/aura_stack_tests.rs`); the
checked-in copy lives at `lean/goldens/aura_stack.jsonl`.

`lake exe oracle loot` prints the loot golden-trace steps (one JSON
object per line) for the Rust loot trace DRT
(`vmangos-rs/crates/mangos-map/src/loot_trace_tests.rs`); the
checked-in copy lives at `lean/goldens/loot.jsonl`.

`lake exe oracle srp` prints the SRP6 handshake golden vectors (one
JSON object per line) for the Rust SRP vector DRTs
(`vmangos-rs/crates/mangos-protocol/tests/srp_lean_oracle.rs` and
`vmangos-rs/crates/mangosd/tests/srp_ra_lean_oracle.rs`); the
checked-in copy lives at `lean/goldens/srp.jsonl`.

`lake exe oracle opcode` prints the opcode dispatch golden vectors
(one JSON object per line: all 828 table slots plus the status,
chat, header, and flood families) for the Rust table DRT
(`vmangos-rs/crates/mangosd/src/opcode_table_tests.rs`); the
checked-in copy lives at `lean/goldens/opcode.jsonl`.

`lake exe oracle threat` prints the threat golden-trace steps (one
JSON object per line, untimed op sequences) for the Rust trace DRTs
(`vmangos-rs/crates/mangos-threat/tests/threat_lean_oracle.rs` for
the `side = crate` lines and
`vmangos-rs/crates/mangos-map/src/threat_trace_tests.rs` for the
`side = live` lines); the checked-in copy lives at
`lean/goldens/threat.jsonl`.

`lake exe oracle gate` prints the cast-gating golden-trace steps
(one JSON object per line: one scripted cast attempt pinned to the
model's allow/deny/unknown verdict) for the Rust trace DRT
(`vmangos-rs/crates/mangos-map/src/gate_trace_tests.rs`); the
checked-in copy lives at `lean/goldens/gate.jsonl`.

`lake exe oracle honor` prints the honor golden vectors (one JSON
object per line) for the Rust vector DRTs
(`vmangos-rs/crates/mangos-map/tests/honor_lean_oracle.rs` for the
`side = map` lines and
`vmangos-rs/crates/mangos-db/src/honor_oracle_tests.rs` for the
`side = db` lines); the checked-in copy lives at
`lean/goldens/honor.jsonl`.

`lake exe oracle coeff` prints the coefficient golden vectors (one
JSON object per line) for the Rust vector DRTs
(`vmangos-rs/crates/mangos-spells/tests/coeff_lean_oracle.rs` for
the `side = spells` lines and
`vmangos-rs/crates/mangos-map/src/coeff_oracle_tests.rs` for the
`side = map` lines); the checked-in copy lives at
`lean/goldens/coeff.jsonl`.

`lake exe oracle derived` prints the derived-stats mitigation golden
vectors (one JSON object per line) for the Rust vector DRTs
(`vmangos-rs/crates/mangos-spells/tests/derived_lean_oracle.rs` for
the `side = spells` lines and
`vmangos-rs/crates/mangos-map/src/derived_oracle_tests.rs` for the
`side = map` lines); the checked-in copy lives at
`lean/goldens/derived.jsonl`.

`lake exe oracle regen` prints the regen golden-trace steps and
vectors (one JSON object per line) for the Rust mixed DRT
(`vmangos-rs/crates/mangos-map/src/regen_oracle_tests.rs`); the
checked-in copy lives at `lean/goldens/regen.jsonl`.

Exe-over-pipes/JSON only: no `@[extern]` FFI anywhere on this path.
-/

import AzerothSpec.Gen
import AzerothSpec.CooldownGen
import AzerothSpec.TimerGen
import AzerothSpec.CombatGen
import AzerothSpec.AuraStackGen
import AzerothSpec.LootTraceGen
import AzerothSpec.SrpGen
import AzerothSpec.OpcodeGen
import AzerothSpec.ThreatGen
import AzerothSpec.GateGen
import AzerothSpec.HonorGen
import AzerothSpec.CoeffGen
import AzerothSpec.DerivedGen
import AzerothSpec.RegenGen

def main (args : List String) : IO Unit := do
  match args with
  | [] => emitGen
  | ["gen"] => emitGen
  | ["trace"] => emitTrace
  | ["timer-trace"] => emitTimerTrace
  | ["combat"] => emitCombat
  | ["aura-stack"] => emitAuraStack
  | ["loot"] => emitLoot
  | ["srp"] => emitSrp
  | ["opcode"] => emitOpcode
  | ["threat"] => emitThreat
  | ["gate"] => emitGate
  | ["honor"] => emitHonor
  | ["coeff"] => emitCoeff
  | ["derived"] => emitDerived
  | ["regen"] => emitRegen
  | _ => throw (IO.userError "usage: oracle [gen|trace|timer-trace|combat|aura-stack|loot|srp|opcode|threat|gate|honor|coeff|derived|regen]")
where
  emitGen : IO Unit := do
    for line in AzerothSpec.Gen.goldenLines do
      IO.println line
  emitTrace : IO Unit := do
    for line in AzerothSpec.CooldownGen.traceGoldenLines do
      IO.println line
  emitTimerTrace : IO Unit := do
    for line in AzerothSpec.TimerGen.timerGoldenLines do
      IO.println line
  emitCombat : IO Unit := do
    for line in AzerothSpec.CombatGen.combatGoldenLines do
      IO.println line
  emitAuraStack : IO Unit := do
    for line in AzerothSpec.AuraStackGen.auraStackGoldenLines do
      IO.println line
  emitLoot : IO Unit := do
    for line in AzerothSpec.LootTraceGen.lootGoldenLines do
      IO.println line
  emitSrp : IO Unit := do
    for line in AzerothSpec.SrpGen.srpGoldenLines do
      IO.println line
  emitOpcode : IO Unit := do
    for line in AzerothSpec.OpcodeGen.opcodeGoldenLines do
      IO.println line
  emitThreat : IO Unit := do
    for line in AzerothSpec.ThreatGen.threatGoldenLines do
      IO.println line
  emitGate : IO Unit := do
    for line in AzerothSpec.GateGen.gateGoldenLines do
      IO.println line
  emitHonor : IO Unit := do
    for line in AzerothSpec.HonorGen.honorGoldenLines do
      IO.println line
  emitCoeff : IO Unit := do
    for line in AzerothSpec.CoeffGen.coeffGoldenLines do
      IO.println line
  emitDerived : IO Unit := do
    for line in AzerothSpec.DerivedGen.derivedGoldenLines do
      IO.println line
  emitRegen : IO Unit := do
    for line in AzerothSpec.RegenGen.regenGoldenLines do
      IO.println line
