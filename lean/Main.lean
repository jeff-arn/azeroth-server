/-
Oracle JSONL emitter (slice 5 wiring).

`lake exe oracle [gen]` prints the T1 XP golden vectors — one JSON
object per line — to stdout. The Rust differential shim
(`vmangos-rs/crates/mangos-map/tests/xp_lean_oracle.rs`) drives this
executable over pipes and diffs its lines against `xp.rs`; the
checked-in copy lives at `lean/goldens/xp.jsonl`.

Exe-over-pipes/JSON only: no `@[extern]` FFI anywhere on this path.
-/

import AzerothSpec.Gen

def main (args : List String) : IO Unit := do
  match args with
  | [] => emit
  | ["gen"] => emit
  | _ => throw (IO.userError "usage: oracle [gen]")
where
  emit : IO Unit := do
    for line in AzerothSpec.Gen.goldenLines do
      IO.println line
