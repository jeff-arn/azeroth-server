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

Exe-over-pipes/JSON only: no `@[extern]` FFI anywhere on this path.
-/

import AzerothSpec.Gen
import AzerothSpec.CooldownGen

def main (args : List String) : IO Unit := do
  match args with
  | [] => emitGen
  | ["gen"] => emitGen
  | ["trace"] => emitTrace
  | _ => throw (IO.userError "usage: oracle [gen|trace]")
where
  emitGen : IO Unit := do
    for line in AzerothSpec.Gen.goldenLines do
      IO.println line
  emitTrace : IO Unit := do
    for line in AzerothSpec.CooldownGen.traceGoldenLines do
      IO.println line
